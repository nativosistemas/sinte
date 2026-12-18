# Contract: API de `sinte-core` (cambios)

```rust
// singer::bank
pub struct VoiceBank { /* data-model */ }
impl VoiceBank {
    pub fn new(parts: BankParts) -> Result<Self, BankBuildError>; // valida invariantes
    pub fn unit(&self, pitch: u8, key: UnitKey) -> Option<&Fragment>;
}
pub enum AliasScheme { EsVccv, JaVcv, Cv }
pub fn bank_link() -> (BankSender, BankLink);
pub struct BankBackend;      // impl VoiceBackend
pub struct DualBackend;      // impl VoiceBackend

// singer::engine
impl Singer<DualBackend> {
    pub fn with_bank(sample_rate: SampleRate, shared: Arc<SingerShared>,
                     lyrics: LyricLink, bank: BankLink) -> Self;
}
```

La construcción de la tabla de unidades a partir de alias (`UnitTableBuilder`) está en `sinte-core` como
función pura sobre `&[(&str, FragmentIndex)]`: recibe alias ya decodificados, sin E/S, y se prueba allí.
