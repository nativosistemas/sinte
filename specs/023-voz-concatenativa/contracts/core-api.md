# Contract: API de `sinte-core` (cambios)

```rust
// singer::bank
pub struct VoiceBank { /* data-model */ }
impl VoiceBank {
    pub fn new(parts: BankParts) -> Result<Self, BankBuildError>; // valida invariantes y arma la tabla
    pub fn fragment_for(&self, pitch: u8, key: UnitKey) -> [Option<&Fragment>; 2];
    pub fn report(&self) -> &UnitReport;                           // cobertura y sustituciones
}
pub enum AliasScheme { EsVccv, JaVcv, Cv }
pub fn detect_scheme(aliases: &[&str]) -> AliasScheme;
pub struct BankSender;  // lado no-RT: send(Arc<VoiceBank>) / clear() / drain_retired()
pub struct BankBackend; // impl VoiceBackend
pub struct DualBackend; // impl VoiceBackend; motor predeterminado de Singer

// singer::engine
pub struct Singer<B: VoiceBackend = DualBackend>;
impl Singer<DualBackend> {
    pub fn take_bank_sender(&mut self) -> Option<BankSender>; // una sola vez
    pub fn set_bank_immediate(&mut self, bank: Option<Arc<VoiceBank>>); // antes de sonar (render)
}

// singer::bank::pitch (se usa al cargar, fuera del audio)
pub fn yin_f0(samples: &[f32], rate_hz: u32, hop: usize) -> Vec<f32>;
pub fn period_marks(samples: &[f32], rate_hz: u32, f0: &[f32], hop: usize) -> Vec<Mark>;
```

`BankParts` trae alias ya decodificados (`&str`), muestras y marcas: `sinte-core` no lee archivos.
`Singer::new` no cambia de firma: con ENGINE = formantes y sin banco, suena igual que en la 022.
