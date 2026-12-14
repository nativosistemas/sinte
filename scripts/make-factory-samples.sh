#!/usr/bin/env bash
# Genera los 4 samples de fábrica de Sinte Sampler (spec 014, research R10, tarea T054) en
# assets/samples/. Cada uno sale de `sinte-osc render` (el `sinte render` de la documentación)
# y se convierte a mono, 48 kHz, PCM de 16 bits, con el pico normalizado a -1 dBFS.
#
#   sine.wav   Init con onda senoidal, nota 60 (C4), 1 s.                 Raíz del preset: 60.
#   pluck.wav  Preset «Pluck Bass» (COARSE −12), nota 72 ⇒ suena C4, 1,2 s. Raíz del preset: 60.
#   pad.wav    Preset «Warm Pad», nota 60 (C4), 2,5 s, sin cola.          Raíz del preset: 60.
#   bass.wav   Sierra con paso bajo a 500 Hz, nota 36 (C2), 1,5 s.        Raíz del preset: 36.
#
# El render es determinista: volver a ejecutar el script da los mismos bytes. Total < 1 MiB.
# Requiere cargo y python3 (solo la biblioteca estándar).
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -q -p sinte-app --bin sinte-osc
BIN=target/debug/sinte-osc
OUT=assets/samples
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

# Estéreo f32 → mono PCM 16 bits, pico a -1 dBFS.
to_mono16() {
    python3 - "$1" "$2" <<'PY'
import struct, sys, wave
src, dst = sys.argv[1], sys.argv[2]
data = open(src, "rb").read()
assert data[:4] == b"RIFF" and data[8:12] == b"WAVE"
pos, fmt, samples = 12, None, None
while pos + 8 <= len(data):
    cid, size = data[pos:pos + 4], struct.unpack("<I", data[pos + 4:pos + 8])[0]
    body = data[pos + 8:pos + 8 + size]
    if cid == b"fmt ":
        fmt = struct.unpack("<HHIIHH", body[:16])
    elif cid == b"data":
        samples = struct.unpack("<%df" % (len(body) // 4), body)
    pos += 8 + size + (size & 1)
tag, channels, rate, _, _, bits = fmt
assert tag in (3, 0xFFFE) and (channels, rate, bits) == (2, 48000, 32), fmt
mono = [(samples[i] + samples[i + 1]) / 2 for i in range(0, len(samples), 2)]
peak = max(abs(x) for x in mono) or 1.0
gain = 10 ** (-1 / 20) / peak
pcm = b"".join(struct.pack("<h", max(-32768, min(32767, round(x * gain * 32767)))) for x in mono)
with wave.open(dst, "wb") as w:
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(48000)
    w.writeframes(pcm)
PY
}

render() {
    local name=$1
    shift
    "$BIN" --log-level warn render --force --sample-rate 48000 "$@" "$TMP/$name.wav" >/dev/null
    to_mono16 "$TMP/$name.wav" "$OUT/$name.wav"
}

render sine --waveform sine --note 60 --seconds 1 --tail 0
render pluck --preset "Pluck Bass" --note 72 --seconds 1.2 --tail 0
render pad --preset "Warm Pad" --note 60 --seconds 2.5 --tail 0
render bass --waveform saw --filter lp --cutoff 500 --resonance 0.2 --note 36 --seconds 1.5 --tail 0

ls -l "$OUT"
