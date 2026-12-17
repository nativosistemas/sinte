//! Raíces de composición de Sinte (`sinte`), de Sinte Drums (`sinte-drums`, spec 009) y de
//! Sinte Studio (`sinte-studio`, spec 010):
//! CLI, logging, render offline a WAV y modo en vivo. Los tres binarios comparten este código.
#![forbid(unsafe_code)]

pub mod cli;
pub mod drums;
pub mod logging;
pub mod render;
pub mod run;
pub mod sampler;
pub mod singer;
pub mod studio;
