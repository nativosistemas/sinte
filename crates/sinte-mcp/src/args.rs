//! Lectura tipada de los argumentos de una herramienta (un objeto JSON). Toda entrada se valida
//! aquí, en la frontera (Principio III): un argumento desconocido o de otro tipo es un error.

use crate::error::{ToolError, ToolResult};
use serde_json::{Map, Value};

/// Argumentos de una llamada.
pub type Args = Map<String, Value>;

/// Falla si `args` tiene alguna clave que no esté en `allowed`.
///
/// # Errors
/// [`ToolError`] que nombra la clave y las válidas.
pub fn only(args: &Args, allowed: &[&str]) -> ToolResult<()> {
    match args.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(key) => Err(ToolError::new(format!(
            "argumento desconocido «{key}»; los válidos son: {}",
            allowed.join(", ")
        ))),
        None => Ok(()),
    }
}

/// Texto obligatorio.
///
/// # Errors
/// Si falta o no es texto.
pub fn text<'a>(args: &'a Args, key: &str) -> ToolResult<&'a str> {
    opt_text(args, key)?.ok_or_else(|| ToolError::new(format!("falta «{key}»")))
}

/// Texto opcional.
///
/// # Errors
/// Si está y no es texto.
pub fn opt_text<'a>(args: &'a Args, key: &str) -> ToolResult<Option<&'a str>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(ToolError::new(format!("«{key}» debe ser texto"))),
    }
}

/// Booleano opcional (`default` si falta).
///
/// # Errors
/// Si está y no es booleano.
pub fn flag(args: &Args, key: &str, default: bool) -> ToolResult<bool> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(ToolError::new(format!("«{key}» debe ser true o false"))),
    }
}

/// Número finito opcional dentro de `min..=max`.
///
/// # Errors
/// Si está y no es un número finito dentro del rango.
pub fn opt_number(args: &Args, key: &str, min: f64, max: f64) -> ToolResult<Option<f64>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => number(value, key, min, max).map(Some),
    }
}

/// Número finito dentro de `min..=max`.
///
/// # Errors
/// Si no es un número finito dentro del rango.
pub fn number(value: &Value, key: &str, min: f64, max: f64) -> ToolResult<f64> {
    value
        .as_f64()
        .filter(|v| v.is_finite() && (min..=max).contains(v))
        .ok_or_else(|| ToolError::new(format!("«{key}» debe ser un número entre {min} y {max}")))
}

/// Entero opcional dentro de `min..=max`.
///
/// # Errors
/// Si está y no es un entero dentro del rango.
pub fn opt_integer(args: &Args, key: &str, min: u64, max: u64) -> ToolResult<Option<u64>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => integer(value, key, min, max).map(Some),
    }
}

/// Entero dentro de `min..=max`.
///
/// # Errors
/// Si no es un entero dentro del rango.
pub fn integer(value: &Value, key: &str, min: u64, max: u64) -> ToolResult<u64> {
    value
        .as_u64()
        .filter(|v| (min..=max).contains(v))
        .ok_or_else(|| ToolError::new(format!("«{key}» debe ser un entero entre {min} y {max}")))
}

/// Objeto opcional.
///
/// # Errors
/// Si está y no es un objeto.
pub fn opt_object<'a>(args: &'a Args, key: &str) -> ToolResult<Option<&'a Args>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(map)) => Ok(Some(map)),
        Some(_) => Err(ToolError::new(format!("«{key}» debe ser un objeto"))),
    }
}

/// Objeto obligatorio de una lista o de un campo.
///
/// # Errors
/// Si no es un objeto.
pub fn as_object<'a>(value: &'a Value, what: &str) -> ToolResult<&'a Args> {
    value
        .as_object()
        .ok_or_else(|| ToolError::new(format!("{what} debe ser un objeto")))
}

/// Lista opcional con como mucho `max` elementos.
///
/// # Errors
/// Si está y no es una lista, o si tiene más de `max` elementos.
pub fn opt_array<'a>(args: &'a Args, key: &str, max: usize) -> ToolResult<Option<&'a [Value]>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) if items.len() <= max => Ok(Some(items)),
        Some(Value::Array(_)) => Err(ToolError::new(format!(
            "«{key}» tiene más de {max} elementos"
        ))),
        Some(_) => Err(ToolError::new(format!("«{key}» debe ser una lista"))),
    }
}

/// Lista obligatoria con entre `min` y `max` elementos.
///
/// # Errors
/// Si falta, no es una lista o su largo está fuera de rango.
pub fn array<'a>(args: &'a Args, key: &str, min: usize, max: usize) -> ToolResult<&'a [Value]> {
    let items = opt_array(args, key, max)?.unwrap_or_default();
    if items.len() < min {
        return Err(ToolError::new(format!(
            "«{key}» necesita al menos {min} elemento(s)"
        )));
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(value: Value) -> Args {
        match value {
            Value::Object(map) => map,
            _ => Args::new(),
        }
    }

    #[test]
    fn unknown_keys_are_rejected_with_the_valid_ones() {
        let a = args(json!({"name": "x", "nmae": "y"}));
        let error = only(&a, &["name", "overwrite"]).unwrap_err().0;
        assert!(error.contains("«nmae»") && error.contains("name, overwrite"));
        assert!(only(&args(json!({"name": "x"})), &["name"]).is_ok());
    }

    #[test]
    fn typed_reads() {
        let a = args(json!({"t": "hola", "b": true, "n": 2.5, "i": 3, "o": {}, "l": [1, 2]}));
        assert_eq!(text(&a, "t").ok(), Some("hola"));
        assert!(text(&a, "falta").is_err());
        assert!(text(&a, "n").is_err());
        assert_eq!(flag(&a, "b", false).ok(), Some(true));
        assert_eq!(flag(&a, "nada", true).ok(), Some(true));
        assert!(flag(&a, "t", false).is_err());
        assert_eq!(opt_number(&a, "n", 0.0, 3.0).ok(), Some(Some(2.5)));
        assert!(opt_number(&a, "n", 0.0, 2.0).is_err());
        assert_eq!(opt_integer(&a, "i", 1, 3).ok(), Some(Some(3)));
        assert!(opt_integer(&a, "n", 1, 3).is_err(), "2.5 no es entero");
        assert!(opt_object(&a, "o").ok().flatten().is_some());
        assert!(opt_object(&a, "l").is_err());
        assert_eq!(array(&a, "l", 1, 2).map(<[Value]>::len).ok(), Some(2));
        assert!(array(&a, "l", 3, 9).is_err());
        assert!(array(&a, "l", 0, 1).is_err());
        assert!(array(&a, "nada", 1, 9).is_err());
    }
}
