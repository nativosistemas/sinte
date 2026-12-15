//! # sinte-mcp
//!
//! Servidor MCP de Sinte (spec 020): cuarta raíz de composición. Habla el Model Context Protocol
//! por stdio y ofrece herramientas para crear presets de Sinte Osc, kits de Sinte Drums, presets de
//! Sinte Sampler y proyectos de Sinte Studio, y para renderizarlos a WAV. Solo trabaja sobre
//! archivos dentro de una carpeta de trabajo ([`Workspace`]); no abre audio ni ventanas.
#![forbid(unsafe_code)]

pub mod args;
pub mod error;
pub mod notes;
pub mod params;
pub mod protocol;
pub mod render;
pub mod tools;
pub mod workspace;

pub use error::ToolError;
pub use protocol::Server;
pub use workspace::{FileKind, Workspace, WorkspaceError};
