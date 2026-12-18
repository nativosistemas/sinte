//! Bancos de voz grabados para Sinte Voz (spec 023): lectura del formato de UTAU.

pub mod cache;
pub mod files;
pub mod frq;
pub mod load;
pub mod oto;
pub mod prefix;
pub mod synthetic;
pub mod text;

pub use cache::load_bank_shared;
pub use files::{BankFiles, DirFiles, MemFiles};
pub use load::{BankError, BankReport, BankWarning, LoadedBank, load_bank, load_from};
pub use synthetic::write_synthetic_bank;
