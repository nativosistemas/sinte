# Política de seguridad

## Versiones soportadas

Solo la última versión publicada recibe parches de seguridad.

## Reportar una vulnerabilidad

No abras un issue público. Usa **GitHub → Security → Report a vulnerability** (avisos privados).
Respuesta inicial en 72 h; parche o mitigación objetivo en 30 días.

## Medidas aplicadas

- `#![forbid(unsafe_code)]` en todos los crates del workspace; `sinte-plugin` usa `deny` solo por las macros
  que exportan los símbolos C del plugin (Constitución 1.2.0) y no escribe `unsafe` propio.
- Validación de toda entrada externa en la frontera (CLI, MIDI, GUI) con tipos de dominio.
- Límites de recursos: render ≤ 60 s, colas de eventos de capacidad fija, pila de 16 notas.
- El render nunca sobrescribe archivos sin `--force` y crea el archivo de forma atómica (`create_new`).
- Presets: nombres validados (sin rutas ni dispositivos reservados de Windows, incluidos `COM0`/`LPT0` y
  las variantes `¹ ² ³`), lectura acotada a 64 KiB sobre el
  descriptor ya abierto y guardado atómico con temporal exclusivo (nunca a través de un enlace simbólico).
- Los nombres de dispositivo de audio y de puerto MIDI se sanean antes de mostrarse.
- Cadena de suministro: `Cargo.lock` versionado, toolchain fijada, `cargo-deny`, `cargo-audit`,
  Dependabot, escaneo de secretos (gitleaks), SBOM CycloneDX y attestation de build en cada release.
- CI: acciones de terceros fijadas por SHA de commit, permisos mínimos (`contents: read`), checkout sin
  credenciales persistentes y límite de tiempo en cada job.
- Binarios de release sin información de depuración (`strip = "debuginfo"`); el paquete de Windows
  compilado en local (`make windows`) verifica ASLR de alta entropía y DEP en cada binario.
