//! Constantes del dominio. Cada nombre incluye su unidad (Principio VII).

/// Frecuencia de referencia de A4 en Hz.
pub const A4_FREQUENCY_HZ: f64 = 440.0;
/// Número MIDI de A4.
pub const A4_MIDI_NOTE: f64 = 69.0;
/// Semitonos por octava.
pub const SEMITONES_PER_OCTAVE: f64 = 12.0;
/// Cents por semitono.
pub const CENTS_PER_SEMITONE: f64 = 100.0;

/// Frecuencia mínima que puede producir el oscilador, en Hz.
pub const MIN_FREQUENCY_HZ: f64 = 1.0;
/// Frecuencia máxima como fracción de la frecuencia de muestreo (por debajo de Nyquist).
pub const MAX_FREQUENCY_RATIO: f64 = 0.45;

/// Ciclo de trabajo de la forma de onda de pulso (fracción del periodo en alto).
pub const PULSE_DUTY_CYCLE: f32 = 0.25;
/// Ciclo de trabajo mínimo de la onda de pulso (y mínimo de la perilla PW), spec 012.
pub const MIN_PULSE_DUTY: f32 = 0.05;
/// Ciclo de trabajo máximo de la onda de pulso con PWM.
pub const MAX_PULSE_DUTY: f32 = 1.0 - MIN_PULSE_DUTY;
/// Desviación máxima del ciclo de trabajo con LFO PWM al 100 %.
pub const MAX_PWM_SWING: f32 = 0.45;
/// Ganancia de la forma SAW+PULSE: `ganancia · (sierra + pulso)` queda en `[-1, 1]`.
pub const SAW_PULSE_MIX_GAIN: f32 = 0.5;
/// Normalización de la mezcla oscilador + sub: `1 / (1 + SUB_MIX_NORMALIZE · SUB)`.
pub const SUB_MIX_NORMALIZE: f32 = 0.5;

/// Frecuencia mínima de la cuerda pulsada (spec 021), en Hz: fija el largo de su línea de retardo.
pub const PLUCK_MIN_HZ: f64 = 20.0;
/// Peso de la muestra anterior en el promedio del lazo con TONE al 0 % (cuerda oscura).
pub const PLUCK_DAMPING_DARK: f64 = 0.5;
/// Peso de la muestra anterior en el promedio del lazo con TONE al 100 % (cuerda brillante).
pub const PLUCK_DAMPING_BRIGHT: f64 = 0.1;
/// Caída (T60) de la fundamental con TONE al 0 %, en segundos.
pub const PLUCK_DECAY_DARK_S: f64 = 1.5;
/// Caída (T60) de la fundamental con TONE al 100 %, en segundos.
pub const PLUCK_DECAY_BRIGHT_S: f64 = 8.0;
/// Coeficiente del paso bajo de la púa con TONE al 0 % (púa blanda).
pub const PLUCK_PICK_DARK: f32 = 0.2;
/// Coeficiente del paso bajo de la púa con TONE al 100 % (púa dura, sin filtrar).
pub const PLUCK_PICK_BRIGHT: f32 = 1.0;
/// Cota de lo que circula por la línea de la cuerda.
pub const PLUCK_LIMIT: f32 = 2.0;
/// Ganancia de salida de la cuerda.
pub const PLUCK_OUTPUT_GAIN: f32 = 1.0;
/// Valor por defecto de TONE (0..1).
pub const DEFAULT_PLUCK_TONE: f32 = 0.5;

/// Duración del ataque anti-clic en milisegundos (mínimo y valor por defecto de ATTACK).
pub const DECLICK_ATTACK_MS: f32 = 5.0;
/// Ataque máximo ajustable con la perilla ATTACK, en milisegundos.
pub const MAX_ATTACK_MS: f32 = 5_000.0;
/// Decay mínimo (perilla DECAY), en milisegundos.
pub const MIN_DECAY_MS: f32 = 5.0;
/// Decay máximo (perilla DECAY), en milisegundos.
pub const MAX_DECAY_MS: f32 = 5_000.0;
/// Decay por defecto, en milisegundos (inaudible con el sustain por defecto al 100 %).
pub const DEFAULT_DECAY_MS: f32 = 300.0;
/// Tiempo (de 0 a 1) con que el nivel de sustain se desliza si se mueve la perilla
/// mientras suena una nota, en milisegundos.
pub const SUSTAIN_SLEW_MS: f32 = 30.0;
/// Duración del release anti-clic en milisegundos (mínimo y valor por defecto de RELEASE).
pub const DECLICK_RELEASE_MS: f32 = 30.0;
/// Release máximo ajustable con la perilla RELEASE, en milisegundos.
pub const MAX_RELEASE_MS: f32 = 5_000.0;
/// Constante de tiempo del suavizado de parámetros en milisegundos.
pub const PARAM_SMOOTHING_MS: f32 = 10.0;
/// Diferencia por debajo de la cual un suavizador salta a su destino.
pub const SMOOTHER_SNAP_EPSILON: f32 = 1e-6;

/// Número máximo de notas pulsadas que recuerda la pila monofónica.
pub const MAX_HELD_NOTES: usize = 16;
/// Capacidad de cada cola SPSC de eventos de nota.
pub const EVENT_QUEUE_CAPACITY: usize = 256;

/// Frecuencias de muestreo admitidas, en Hz.
pub const SUPPORTED_SAMPLE_RATES_HZ: [u32; 4] = [44_100, 48_000, 88_200, 96_000];
/// Frecuencia de muestreo mínima aceptada de un dispositivo en vivo, en Hz.
pub const MIN_DEVICE_SAMPLE_RATE_HZ: u32 = 8_000;
/// Frecuencia de muestreo máxima aceptada de un dispositivo en vivo, en Hz.
pub const MAX_DEVICE_SAMPLE_RATE_HZ: u32 = 384_000;

/// Umbral de carga DSP (en por mil) a partir del cual se emite un aviso.
pub const DSP_OVERLOAD_THRESHOLD_PERMILLE: u32 = 800;

/// Frecuencia de corte mínima del filtro (perilla CUTOFF y tras modular), en Hz.
pub const MIN_CUTOFF_HZ: f32 = 20.0;
/// Frecuencia de corte máxima de la perilla CUTOFF, en Hz.
pub const MAX_CUTOFF_HZ: f32 = 20_000.0;
/// Corte efectivo máximo como fracción de la frecuencia de muestreo (por debajo de Nyquist).
pub const MAX_CUTOFF_RATIO: f64 = 0.45;
/// Q del filtro con RESONANCE a 0 (Butterworth, sin pico).
pub const MIN_FILTER_Q: f32 = core::f32::consts::FRAC_1_SQRT_2;
/// Q del filtro con RESONANCE al 100 % (pico de ≈ +21,6 dB, sin autooscilación).
pub const MAX_FILTER_Q: f32 = 12.0;
/// Recorrido del corte con ENV AMT al ±100 % y la envolvente al máximo, en octavas.
pub const MAX_FILTER_ENV_OCTAVES: f32 = 8.0;
/// Nota MIDI en la que KEY TRK no desplaza el corte (C4).
pub const KEY_TRACK_CENTER_NOTE: f32 = 60.0;
/// Nivel a partir del cual la saturación suave de la salida del filtro empieza a comprimir.
pub const FILTER_SATURATION_KNEE: f32 = 1.0;
/// Margen de la saturación por encima de la rodilla (asíntota = rodilla + margen = 1,4:
/// con el pan centrado, 1,4 · 0,707 < 1, así que ni a volumen máximo hay recorte duro).
pub const FILTER_SATURATION_HEADROOM: f32 = 0.4;
/// Valor absoluto por debajo del cual el estado del filtro se anula (evita denormales).
pub const FILTER_DENORMAL_FLOOR: f32 = 1e-20;
/// Release por defecto de la envolvente del filtro, en milisegundos.
pub const DEFAULT_FILTER_RELEASE_MS: f32 = 300.0;

/// Número de voces del modo POLY (preasignadas; nunca se reservan en el hilo de audio).
pub const MAX_VOICES: usize = 8;
/// Ganancia lineal de cada voz en modo POLY (−6 dB de margen para acordes).
pub const POLY_VOICE_GAIN: f32 = 0.5;
/// Nivel a partir del cual el limitador suave de la salida empieza a comprimir (asíntota 1).
pub const MASTER_LIMITER_KNEE: f32 = 0.9;

/// Velocidad mínima del LFO (perilla RATE), en Hz.
pub const MIN_LFO_RATE_HZ: f32 = 0.05;
/// Velocidad máxima del LFO, en Hz.
pub const MAX_LFO_RATE_HZ: f32 = 20.0;
/// Velocidad por defecto del LFO (vibrato natural), en Hz.
pub const DEFAULT_LFO_RATE_HZ: f32 = 5.0;
/// Profundidad máxima del vibrato (pico), en cents.
pub const MAX_LFO_PITCH_CENTS: f32 = 200.0;
/// Recorrido del corte con LFO FILTER al 100 % (pico), en octavas.
pub const MAX_LFO_FILTER_OCTAVES: f32 = 4.0;
/// Suavizado de la salida del LFO (redondea saltos de SQR / S&H), en milisegundos.
pub const LFO_OUTPUT_SMOOTHING_MS: f32 = 2.0;

/// Tiempo mínimo del delay (perilla TIME), en milisegundos.
pub const MIN_DELAY_MS: f32 = 10.0;
/// Tiempo máximo del delay (dimensiona su búfer), en milisegundos.
pub const MAX_DELAY_MS: f32 = 2_000.0;
/// Tiempo por defecto del delay (corchea con puntillo a 120 BPM), en milisegundos.
pub const DEFAULT_DELAY_MS: f32 = 375.0;
/// Realimentación máxima del delay (por debajo de 1: siempre estable).
pub const MAX_DELAY_FEEDBACK: f32 = 0.9;
/// Corte del paso bajo en la realimentación del delay, en Hz.
pub const DELAY_DAMP_HZ: f32 = 5_000.0;
/// Suavizado del tiempo de delay (desliz tipo cinta), en milisegundos.
pub const DELAY_TIME_SMOOTHING_MS: f32 = 60.0;
/// Nivel por debajo del cual la cola de un efecto se considera silencio (−120 dB).
pub const EFFECT_SILENCE_THRESHOLD: f32 = 1e-6;

// --- Chorus estilo Juno (spec 012) ---

/// Retardo máximo de la línea del chorus (dimensiona su búfer), en milisegundos.
pub const CHORUS_MAX_DELAY_MS: f32 = 8.0;
/// Velocidad del modo I, en Hz.
pub const CHORUS_I_RATE_HZ: f32 = 0.5;
/// Velocidad del modo II, en Hz.
pub const CHORUS_II_RATE_HZ: f32 = 0.83;
/// Velocidad del modo I+II, en Hz.
pub const CHORUS_BOTH_RATE_HZ: f32 = 8.0;
/// Retardo central de los modos I y II, en milisegundos.
pub const CHORUS_CENTER_MS: f32 = 3.5;
/// Retardo central del modo I+II, en milisegundos.
pub const CHORUS_BOTH_CENTER_MS: f32 = 3.5;
/// Desviación del retardo en el modo I, en milisegundos.
pub const CHORUS_I_DEPTH_MS: f32 = 1.5;
/// Desviación del retardo en el modo II, en milisegundos.
pub const CHORUS_II_DEPTH_MS: f32 = 2.0;
/// Desviación del retardo en el modo I+II, en milisegundos.
pub const CHORUS_BOTH_DEPTH_MS: f32 = 0.25;
/// Corte del paso bajo del húmedo (ancho de banda del BBD), en Hz.
pub const CHORUS_LOWPASS_HZ: f32 = 9_000.0;
/// Ganancia de `seco + húmedo` con el chorus encendido (−3 dB: potencia similar al seco).
pub const CHORUS_WET_GAIN: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// Fundido al encender / apagar / cambiar de modo, en milisegundos.
pub const CHORUS_FADE_MS: f32 = 30.0;

// --- Caja de ritmos (spec 009) ---

/// Pistas (instrumentos) de la caja de ritmos.
pub const DRUM_TRACKS: usize = 8;
/// Pasos por patrón (un compás de semicorcheas en 4/4).
pub const DRUM_STEPS: usize = 16;
/// Patrones del banco.
pub const DRUM_PATTERNS: usize = 16;
/// Fundido al re-disparar una pista o al cortar el hat abierto (choke), en milisegundos.
pub const DRUM_DECLICK_MS: f32 = 3.0;
/// Velocidad MIDI con la que disparan los pasos del secuenciador y el teclado.
pub const DRUM_SEQ_VELOCITY: u8 = 100;
/// Rango dinámico de la velocidad (de 1 a 127), en dB.
pub const DRUM_VELOCITY_RANGE_DB: f32 = 36.0;
/// Primera nota MIDI que elige patrón (C0 con C4 = 60); las 16 siguientes eligen 1–16.
pub const DRUM_PATTERN_NOTE_FIRST: u8 = 12;
/// Tempo mínimo del secuenciador, en BPM.
pub const MIN_TEMPO_BPM: f32 = 40.0;
/// Tempo máximo del secuenciador, en BPM.
pub const MAX_TEMPO_BPM: f32 = 300.0;
/// Swing mínimo (sin swing): fracción de la pareja de semicorcheas que dura la impar.
pub const MIN_SWING: f32 = 0.5;
/// Swing máximo: fracción de la pareja de semicorcheas que dura la impar.
pub const MAX_SWING: f32 = 0.75;
/// Ráfagas de ruido del CLAP antes de su cola.
pub const CLAP_BURSTS: usize = 4;
/// Osciladores cuadrados del sonido metálico de los hats.
pub const HAT_PARTIALS: usize = 6;
/// Constante de tiempo del barrido de tono del KICK, en milisegundos.
pub const KICK_PITCH_ENV_MS: f32 = 30.0;
/// Duración del barrido de tono de los TOM, en milisegundos.
pub const TOM_SWEEP_MS: f32 = 20.0;

// --- Sinte Studio (spec 010) ---

/// Pistas (ranuras) del estudio.
pub const STUDIO_MAX_TRACKS: usize = 8;
/// Divisiones (ticks) por negra.
pub const TICKS_PER_BEAT: u64 = 960;
/// Negras por compás (4/4 fijo).
pub const BEATS_PER_BAR: u64 = 4;
/// Ticks por compás.
pub const TICKS_PER_BAR: u64 = TICKS_PER_BEAT * BEATS_PER_BAR;
/// Compases máximos de una canción.
pub const STUDIO_MAX_BARS: u64 = 512;
/// Tick máximo (fin del último compás permitido).
pub const STUDIO_MAX_TICKS: u64 = STUDIO_MAX_BARS * TICKS_PER_BAR;
/// Clips máximos por proyecto.
pub const STUDIO_MAX_CLIPS: usize = 256;
/// Notas máximas por proyecto.
pub const STUDIO_MAX_NOTES: usize = 65_536;
/// Capacidad de la cola de mensajes de grabación (audio → GUI).
pub const STUDIO_RECORDER_QUEUE_CAPACITY: usize = 4_096;
/// Capacidad de las colas de canciones compiladas (ida y vuelta).
pub const STUDIO_SONG_QUEUE_CAPACITY: usize = 4;
/// Duración del clic del metrónomo, en milisegundos.
pub const METRONOME_CLICK_MS: f32 = 25.0;
/// Frecuencia del clic del primer tiempo del compás, en Hz.
pub const METRONOME_ACCENT_HZ: f32 = 1_760.0;
/// Frecuencia del clic de los demás tiempos, en Hz.
pub const METRONOME_BEAT_HZ: f32 = 880.0;
/// Nivel del clic del metrónomo (ganancia lineal).
pub const METRONOME_LEVEL: f32 = 0.35;
/// Ganancia máxima de VOLUME de pista y MASTER (≈ +6 dB).
pub const STUDIO_MAX_GAIN: f32 = 2.0;
/// Semilla fija de la exportación (determinista).
pub const STUDIO_RENDER_SEED: u64 = 0x5EED_0010;
/// Puntos de automatización máximos por proyecto (spec 011).
pub const STUDIO_MAX_AUTOMATION_POINTS: usize = 131_072;

// --- Sinte Sampler (spec 014) ---

/// Tamaño máximo de un archivo de sample, en bytes (64 MiB, FR-1412).
pub const MAX_SAMPLE_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Duración máxima de un sample, en segundos (FR-1412).
pub const MAX_SAMPLE_SECONDS: u32 = 60;
/// Frecuencia de muestreo mínima admitida de un sample, en Hz (FR-1411).
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
/// Frecuencia de muestreo máxima admitida de un sample, en Hz (FR-1411).
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
/// Frames máximos de un sample (60 s a 192 kHz, research R2).
pub const MAX_SAMPLE_FRAMES: u32 = MAX_SAMPLE_SECONDS * MAX_SAMPLE_RATE_HZ;
/// Longitud máxima de la ruta de un sample guardada en un preset, en bytes (research R9).
pub const MAX_SAMPLE_PATH_BYTES: usize = 4096;
/// Samples que la versión web guarda en memoria durante la sesión, por nombre de archivo; al
/// pasarse se olvida el más antiguo (spec 017, research R3).
pub const BROWSER_SAMPLE_SLOTS: usize = 4;
/// Longitud máxima del nombre de un sample cargado en el navegador, en bytes (spec 017).
pub const MAX_BROWSER_SAMPLE_NAME_BYTES: usize = 255;
/// Frecuencia de los WAV que exporta Sinte Studio en el navegador, como en escritorio (spec 018).
pub const WEB_EXPORT_SAMPLE_RATE_HZ: u32 = 48_000;
/// Cola tras el último clip al exportar en el navegador, en segundos (spec 018).
pub const WEB_EXPORT_TAIL_SECONDS: u32 = 2;
/// Duración máxima (canción + cola) de una exportación en el navegador, en segundos: el WAV se
/// arma entero en memoria antes de descargarlo (spec 018, research R3).
pub const WEB_EXPORT_MAX_SECONDS: u32 = 300;
/// Relación de velocidad mínima de reproducción (2⁻¹⁰, research R5).
pub const MIN_PLAYBACK_RATIO: f64 = 1.0 / 1024.0;
/// Relación de velocidad máxima de reproducción (2⁶, research R5).
pub const MAX_PLAYBACK_RATIO: f64 = 64.0;
/// Frames mínimos de una región o de un loop (data-model).
pub const MIN_REGION_FRAMES: u32 = 64;
/// Fundido anti-clic del sampler, en milisegundos (research R7).
pub const SAMPLER_DECLICK_MS: f32 = 3.0;
/// Rango de la velocidad con VELOCITY al 100 %, en dB (research R12).
pub const SAMPLER_VELOCITY_RANGE_DB: f32 = 36.0;
/// Capacidad de la cola de samples nuevos (no-RT → audio).
pub const SAMPLE_SWAP_QUEUE: usize = 4;
/// Capacidad de la cola de samples retirados (audio → no-RT).
pub const SAMPLE_RETIRE_QUEUE: usize = 4;
/// Intervalo con el que el hilo `sample-loader` vacía la cola de retiro, en milisegundos.
pub const SAMPLE_RETIRE_POLL_MS: u64 = 100;
/// Pares mínimo/máximo de la vista de la forma de onda.
pub const SAMPLE_OVERVIEW_POINTS: usize = 512;
/// Release por defecto del sampler, en milisegundos (data-model de la spec 014).
pub const SAMPLER_DEFAULT_RELEASE_MS: f32 = 150.0;

// --- Versión web (spec 015) ---

/// Canales del stream de Web Audio (estéreo, como el motor).
pub const WEB_AUDIO_CHANNELS: u16 = 2;
/// Frecuencia de muestreo que se pide al navegador, en Hz (todos admiten 48 kHz).
pub const WEB_AUDIO_SAMPLE_RATE_HZ: u32 = 48_000;
/// Tamaño de cada búfer de Web Audio, en frames: ≈ 21 ms a 48 kHz (research R3 de la spec 015).
pub const WEB_AUDIO_BUFFER_FRAMES: u32 = 1_024;

// --- Sinte Voz (spec 022) ---

/// Caracteres máximos de una letra.
pub const MAX_LYRIC_CHARS: usize = 4096;
/// Sílabas máximas de una letra.
pub const MAX_SYLLABLES: usize = 2048;
/// Fonemas máximos de una sílaba (tamaño fijo de `Syllable`).
pub const MAX_PHONES_PER_SYLLABLE: usize = 8;
/// Bytes UTF-8 máximos del texto de una sílaba que se guarda para el panel.
pub const SYLLABLE_TEXT_BYTES: usize = 16;
/// Notas máximas de una partitura.
pub const MAX_SCORE_NOTES: usize = 2048;
/// Periodo del control de la voz (`VoiceFrame`), en frames.
pub const SINGER_CONTROL_FRAMES: usize = 32;
/// Capacidad de la agenda de notas de la voz.
pub const SINGER_SCHEDULE_CAPACITY: usize = 16;
/// Anticipación con la que el Studio agenda las notas de una pista VOZ, en milisegundos.
pub const SINGER_LOOKAHEAD_MS: f32 = 500.0;
/// Adelanto máximo de las consonantes de ataque respecto de la nota, en milisegundos.
pub const MAX_ONSET_LEAD_MS: f32 = 250.0;
/// Duración máxima del ataque comprimido al cantar en vivo, en milisegundos.
pub const LIVE_ONSET_MAX_MS: f32 = 40.0;
/// Vocal mínima que se deja a una nota, en milisegundos.
pub const MIN_VOWEL_MS: f32 = 30.0;
/// Duración de una semivocal dentro del núcleo, en milisegundos.
pub const GLIDE_MS: f32 = 40.0;
/// Transición entre dos vocales, en milisegundos.
pub const TRANSITION_VV_MS: f32 = 60.0;
/// Transición de los formantes de una consonante a una vocal, en milisegundos.
pub const TRANSITION_CV_MS: f32 = 40.0;
/// Transición de una vocal a una consonante, en milisegundos.
pub const TRANSITION_VC_MS: f32 = 30.0;
/// Rampa del nivel (voz y ruido) al pasar de un fonema a otro, en milisegundos. Más corta que
/// la de los formantes, pero no de golpe: en la comparación de escucha, 6 ms sonaba peor que 20.
pub const SINGER_LEVEL_RAMP_MS: f32 = 20.0;
/// Golpes de la vibrante múltiple /r/.
pub const TRILL_TAPS: usize = 3;
/// Duración de cada golpe de la vibrante, en milisegundos.
pub const TAP_MS: f32 = 20.0;
/// Vocal neutra entre los golpes de la vibrante múltiple, en milisegundos.
pub const TRILL_GAP_MS: f32 = 25.0;
/// Resonadores de la cascada de formantes.
pub const FORMANT_COUNT: usize = 5;
/// Frecuencia fundamental mínima de la voz, en Hz.
pub const VOICE_MIN_HZ: f64 = 50.0;
/// Frecuencia fundamental máxima de la voz, en Hz.
pub const VOICE_MAX_HZ: f64 = 1600.0;
/// Cociente de apertura de la glotis con TENSION al 100 %.
pub const GLOTTAL_OQ_TENSE: f32 = 0.40;
/// Cociente de apertura de la glotis con TENSION al 0 %.
pub const GLOTTAL_OQ_LAX: f32 = 0.80;
/// Variación aleatoria del periodo glotal (jitter), fracción del periodo.
pub const GLOTTAL_JITTER_RATIO: f64 = 0.004;
/// Variación aleatoria de la amplitud glotal (shimmer), en dB.
pub const GLOTTAL_SHIMMER_DB: f32 = 0.3;
/// Corte de la inclinación espectral con TENSION al 100 %, en Hz.
pub const GLOTTAL_TILT_TENSE_HZ: f64 = 6000.0;
/// Corte de la inclinación espectral con TENSION al 0 %, en Hz.
pub const GLOTTAL_TILT_LAX_HZ: f64 = 1500.0;
/// Entrada gradual del vibrato, en milisegundos.
pub const VIBRATO_FADE_MS: f32 = 200.0;
/// Rango de la velocidad con VEL SENS al 100 %, en dB.
pub const SINGER_VELOCITY_RANGE_DB: f32 = 24.0;
/// Aumento máximo de la tensión con la velocidad.
pub const VEL_TENSION_BOOST: f32 = 0.2;
/// Capacidad de la cola de letras de la voz en vivo (ida y retiro).
pub const SINGER_LYRIC_QUEUE_CAPACITY: usize = 2;
/// Release por defecto de la voz, en milisegundos.
pub const SINGER_DEFAULT_RELEASE_MS: f32 = 120.0;
/// Ataque por defecto de la voz, en milisegundos.
pub const SINGER_DEFAULT_ATTACK_MS: f32 = 10.0;
/// Semilla del ruido de la voz al empezar un render.
pub const SINGER_NOISE_SEED: u64 = 0x5EED_0022;

// --- Sinte Voz con bancos de voz grabados (spec 023) ---

/// Bytes máximos de WAV que se leen de un banco.
pub const MAX_BANK_WAV_BYTES: u64 = 512 * 1024 * 1024;
/// Fragmentos (alias) máximos de un banco.
pub const MAX_BANK_FRAGMENTS: usize = 20_000;
/// Tonos máximos de un banco multitono (`prefix.map`).
pub const MAX_BANK_PITCHES: usize = 8;
/// Bytes máximos de una línea de `oto.ini`.
pub const MAX_OTO_LINE_BYTES: usize = 2048;
/// Duración máxima de un fragmento, en milisegundos.
pub const MAX_FRAGMENT_MS: f64 = 30_000.0;
/// Grupos de ataque distintos de la tabla de unidades.
pub const MAX_ONSET_CLUSTERS: usize = 64;
/// Grupos de coda distintos de la tabla de unidades.
pub const MAX_CODA_CLUSTERS: usize = 16;
/// Capacidad de la cola de bancos hacia el motor.
pub const BANK_SWAP_QUEUE: usize = 2;
/// Capacidad de la cola de bancos retirados.
pub const BANK_RETIRE_QUEUE: usize = 4;
/// Fundido al cambiar de motor o de banco, en milisegundos.
pub const ENGINE_CROSSFADE_MS: f32 = 20.0;
/// Adelanto mínimo del ataque con el motor de banco, en ms (los fragmentos empiezan antes de la
/// vocal, en su pre-ataque).
pub const BANK_ONSET_LEAD_MS: f32 = 200.0;
/// Unidades (ataques, codas y finales) que el articulador recuerda.
pub const UNIT_TIMELINE_CAPACITY: usize = 32;
/// Separación de los granos en las zonas sordas, en milisegundos.
pub const PSOLA_UNVOICED_HOP_MS: f32 = 5.0;
/// Altura mínima que se analiza en un banco, en Hz.
pub const PSOLA_MIN_F0_HZ: f32 = 60.0;
/// Altura máxima que se analiza en un banco, en Hz.
pub const PSOLA_MAX_F0_HZ: f32 = 1200.0;
/// Tramo final estable de un fragmento que se repite para sostener una nota larga, en ms.
pub const PSOLA_HOLD_MS: f32 = 80.0;
/// Distancia máxima a la que el banco mira el próximo fragmento o el Note Off para estirar
/// la vocal. Menor que `SINGER_LOOKAHEAD_MS`: así el render no depende del tamaño de bloque.
pub const BANK_AIM_HORIZON_MS: u32 = 400;
/// RMS al que se lleva la parte con sonido de un banco al cargarlo: así canta tan fuerte como
/// el motor de formantes, sea cual sea el nivel de grabación.
pub const BANK_TARGET_RMS: f32 = 0.35;
/// Umbral de «con sonido» al medir el RMS de un banco (−60 dBFS).
pub const BANK_ACTIVE_THRESHOLD: f32 = 0.001;
/// Ganancia máxima (y su inversa, la mínima) de la normalización de un banco.
pub const BANK_MAX_GAIN: f32 = 16.0;
/// Nivel de la envolvente por debajo del cual la voz con banco se considera apagada (−80 dB).
pub const BANK_SILENT_LEVEL: f32 = 0.0001;
/// Nivel por debajo del cual un ataque tras silencio empieza una frase nueva con banco y corta
/// lo que quedaba de la anterior (−26 dB; en legato el nivel está muy por encima).
pub const BANK_PHRASE_LEVEL: f32 = 0.05;
