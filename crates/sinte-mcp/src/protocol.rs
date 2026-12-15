//! JSON-RPC 2.0 y MCP sobre stdio (research R1, R4): un mensaje por línea, lectura acotada a
//! [`MAX_MESSAGE_BYTES`], saludo `initialize`, `ping`, `tools/list` y `tools/call`.

use crate::tools::{self, TOOLS};
use crate::workspace::Workspace;
use serde_json::{Map, Value, json};
use std::io::{self, BufRead, Write};
use std::time::Instant;

/// Tamaño máximo de un mensaje (una línea), en bytes.
pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
/// Versiones del protocolo MCP que el servidor habla, de la más nueva a la más vieja.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// Nombre del servidor en `serverInfo`.
pub const SERVER_NAME: &str = "sinte-mcp";

/// JSON no válido.
pub const PARSE_ERROR: i64 = -32_700;
/// Mensaje que no es una petición JSON-RPC válida.
pub const INVALID_REQUEST: i64 = -32_600;
/// Método desconocido.
pub const METHOD_NOT_FOUND: i64 = -32_601;
/// Parámetros inválidos (incluye herramienta desconocida).
pub const INVALID_PARAMS: i64 = -32_602;

/// Lo que el servidor le cuenta al asistente al saludar.
const INSTRUCTIONS: &str = "Servidor de Sinte: cuatro programas de música (Sinte Osc, \
sintetizador; Sinte Drums, caja de ritmos; Sinte Sampler, sampler; Sinte Studio, estudio de \
pistas). Trabaja sobre archivos de una carpeta: guarda presets, kits y proyectos que los \
programas abren, y renderiza audio a WAV. No controla programas abiertos. Empieza con \
list_files para ver qué hay y list_parameters para conocer los parámetros. Los tiempos van en \
negras (pulsos) y las notas en MIDI (60 = C4). Nada se sobrescribe sin overwrite = true.";

/// Por qué terminó la sesión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// La entrada se cerró.
    Eof,
}

/// Una línea leída.
enum Line {
    Eof,
    Message,
    TooLong,
}

/// Lee una línea (sin el `\n`) de como mucho [`MAX_MESSAGE_BYTES`]; si es más larga, la descarta
/// hasta el siguiente salto.
fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<Line> {
    line.clear();
    let mut too_long = false;
    loop {
        let chunk = match input.fill_buf() {
            Ok(chunk) => chunk,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if chunk.is_empty() {
            return Ok(match (too_long, line.is_empty()) {
                (true, _) => Line::TooLong,
                (false, true) => Line::Eof,
                (false, false) => Line::Message,
            });
        }
        let (taken, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (chunk.get(..i).unwrap_or_default(), Some(i + 1)),
            None => (chunk, None),
        };
        if !too_long {
            if line.len() + taken.len() > MAX_MESSAGE_BYTES {
                too_long = true;
                line.clear();
            } else {
                line.extend_from_slice(taken);
            }
        }
        let consumed = done.unwrap_or(chunk.len());
        input.consume(consumed);
        if done.is_some() {
            return Ok(if too_long {
                Line::TooLong
            } else {
                Line::Message
            });
        }
    }
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn success(id: &Value, result: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn bad_message(reason: &str) {
    tracing::warn!(event = "mcp_bad_message", reason);
}

/// Resultado MCP de una herramienta: un texto con el JSON, o el error con `isError`.
fn tool_result(outcome: Result<Value, String>) -> Value {
    match outcome {
        Ok(value) => {
            let text = serde_json::to_string_pretty(&value).unwrap_or_default();
            json!({ "content": [{ "type": "text", "text": text }], "isError": false })
        }
        Err(message) => {
            json!({ "content": [{ "type": "text", "text": message }], "isError": true })
        }
    }
}

/// Sesión MCP sobre una carpeta de trabajo.
#[derive(Debug)]
pub struct Server {
    workspace: Workspace,
}

impl Server {
    /// Servidor sobre `workspace`.
    pub const fn new(workspace: Workspace) -> Self {
        Self { workspace }
    }

    /// Atiende mensajes de `input` hasta el fin de la entrada y escribe las respuestas en
    /// `output`, una por línea.
    ///
    /// # Errors
    /// Errores de E/S de `input` u `output`.
    pub fn serve(&self, mut input: impl BufRead, mut output: impl Write) -> io::Result<Stop> {
        let mut line = Vec::new();
        loop {
            let reply = match read_line(&mut input, &mut line)? {
                Line::Eof => return Ok(Stop::Eof),
                Line::TooLong => {
                    bad_message("too_long");
                    Some(error(&Value::Null, PARSE_ERROR, "mensaje demasiado largo"))
                }
                Line::Message => self.handle_bytes(&line),
            };
            if let Some(reply) = reply {
                let text = serde_json::to_string(&reply).unwrap_or_default();
                output.write_all(text.as_bytes())?;
                output.write_all(b"\n")?;
                output.flush()?;
            }
        }
    }

    /// Atiende un mensaje en bytes; `None` si no lleva respuesta (notificación, línea vacía).
    pub fn handle_bytes(&self, bytes: &[u8]) -> Option<Value> {
        let trimmed = bytes.trim_ascii();
        if trimmed.is_empty() {
            return None;
        }
        if let Ok(message) = serde_json::from_slice::<Value>(trimmed) {
            self.handle(message)
        } else {
            bad_message("parse");
            Some(error(&Value::Null, PARSE_ERROR, "JSON no válido"))
        }
    }

    /// Atiende un mensaje ya decodificado.
    pub fn handle(&self, message: Value) -> Option<Value> {
        let Value::Object(message) = message else {
            bad_message("invalid_request");
            return Some(error(
                &Value::Null,
                INVALID_REQUEST,
                "se esperaba un objeto JSON-RPC (no se admiten lotes)",
            ));
        };
        let id = message.get("id").cloned();
        let valid_id = matches!(id, None | Some(Value::String(_) | Value::Number(_)));
        let method = message.get("method").and_then(Value::as_str);
        let is_v2 = message.get("jsonrpc").and_then(Value::as_str) == Some("2.0");
        let Some(method) = method.filter(|_| is_v2 && valid_id) else {
            // Una respuesta del cliente (no hacemos peticiones): se ignora.
            if method.is_none() && (message.contains_key("result") || message.contains_key("error"))
            {
                return None;
            }
            bad_message("invalid_request");
            let id = id.filter(|_| valid_id).unwrap_or(Value::Null);
            return Some(error(&id, INVALID_REQUEST, "petición JSON-RPC no válida"));
        };
        let Some(id) = id else {
            // Notificación (`notifications/initialized`, `notifications/cancelled`…): sin respuesta.
            return None;
        };
        let params = match message.get("params") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(params)) => params.clone(),
            Some(_) => return Some(error(&id, INVALID_PARAMS, "«params» debe ser un objeto")),
        };
        Some(match method {
            "initialize" => success(&id, &initialize(&params)),
            "ping" => success(&id, &json!({})),
            "tools/list" => success(
                &id,
                &json!({ "tools": TOOLS.iter().map(tools::Tool::descriptor).collect::<Vec<_>>() }),
            ),
            "tools/call" => match self.call(&params) {
                Ok(result) => success(&id, &result),
                Err(message) => error(&id, INVALID_PARAMS, &message),
            },
            _ => error(
                &id,
                METHOD_NOT_FOUND,
                &format!("método desconocido: {method}"),
            ),
        })
    }

    /// `tools/call`: errores de protocolo (herramienta desconocida, argumentos que no son un
    /// objeto) como `Err`; errores de la herramienta dentro del resultado.
    fn call(&self, params: &Map<String, Value>) -> Result<Value, String> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "falta «name»".to_owned())?;
        let tool = tools::find(name).ok_or_else(|| format!("herramienta desconocida: {name}"))?;
        let args = match params.get("arguments") {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(args)) => args.clone(),
            Some(_) => return Err("«arguments» debe ser un objeto".to_owned()),
        };
        let started = Instant::now();
        let outcome = (tool.run)(&self.workspace, &args).map_err(|e| e.to_string());
        tracing::info!(
            event = "mcp_tool_called",
            tool = tool.name,
            ok = outcome.is_ok(),
            elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        );
        Ok(tool_result(outcome))
    }
}

/// Respuesta a `initialize`: la versión del cliente si la hablamos, si no la más nueva.
fn initialize(params: &Map<String, Value>) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .and_then(|v| PROTOCOL_VERSIONS.iter().find(|s| **s == v))
        .copied()
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    let client = params
        .get("clientInfo")
        .and_then(|c| c.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("desconocido");
    tracing::info!(
        event = "mcp_initialized",
        protocol_version = version,
        client
    );
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> (tempfile::TempDir, Server) {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        (dir, Server::new(ws))
    }

    fn session(server: &Server, input: &[u8]) -> Vec<Value> {
        let mut out = Vec::new();
        assert_eq!(server.serve(input, &mut out).unwrap(), Stop::Eof);
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn initialize_echoes_supported_version_or_latest() {
        let (_d, s) = server();
        let r = s
            .handle(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}))
            .unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r["result"]["serverInfo"]["name"], "sinte-mcp");
        let r = s
            .handle(json!({"jsonrpc":"2.0","id":2,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}))
            .unwrap();
        assert_eq!(r["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
    }

    #[test]
    fn errors_follow_json_rpc() {
        let (_d, s) = server();
        let parse = s.handle_bytes(b"{nope").unwrap();
        assert_eq!(parse["error"]["code"], PARSE_ERROR);
        assert_eq!(parse["id"], Value::Null);
        let batch = s
            .handle(json!([{"jsonrpc":"2.0","id":1,"method":"ping"}]))
            .unwrap();
        assert_eq!(batch["error"]["code"], INVALID_REQUEST);
        let unknown = s
            .handle(json!({"jsonrpc":"2.0","id":"a","method":"nope"}))
            .unwrap();
        assert_eq!(unknown["error"]["code"], METHOD_NOT_FOUND);
        assert_eq!(unknown["id"], "a");
        let no_version = s.handle(json!({"id":3,"method":"ping"})).unwrap();
        assert_eq!(no_version["error"]["code"], INVALID_REQUEST);
        assert_eq!(no_version["id"], 3);
        let tool = s
            .handle(json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope"}}))
            .unwrap();
        assert_eq!(tool["error"]["code"], INVALID_PARAMS);
        assert!(
            s.handle(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
                .is_none()
        );
        assert!(
            s.handle(json!({"jsonrpc":"2.0","id":9,"result":{}}))
                .is_none()
        );
    }

    #[test]
    fn tool_errors_are_results_with_is_error() {
        let (_d, s) = server();
        let r = s
            .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"osc_render","arguments":{"preset":"No existe","notes":[]}}}))
            .unwrap();
        assert_eq!(r["result"]["isError"], true);
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert_ne!(text, "");
    }

    #[test]
    fn serve_reads_lines_and_skips_long_ones() {
        let (_d, s) = server();
        let mut input = Vec::new();
        input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\n");
        input.extend(std::iter::repeat_n(b'x', MAX_MESSAGE_BYTES + 10));
        input.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}");
        let replies = session(&s, &input);
        assert_eq!(replies.len(), 3);
        assert_eq!(replies[0]["id"], 1);
        assert_eq!(replies[1]["error"]["code"], PARSE_ERROR);
        assert_eq!(
            replies[2]["result"]["tools"].as_array().unwrap().len(),
            TOOLS.len()
        );
    }
}
