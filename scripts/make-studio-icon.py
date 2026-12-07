#!/usr/bin/env python3
"""Genera assets/sinte-studio.ico (16, 32, 48 y 256 px, PNG dentro del ICO) sin dependencias.

Mismo estilo que sinte-osc.ico y sinte-drums.ico: círculo con degradado vertical, aro claro y glifo
blanco. El glifo del estudio son tres faders de mezclador.

Uso: python3 scripts/make-studio-icon.py [salida.ico]
"""

import struct
import sys
import zlib

# Degradado (arriba → abajo) y aro, sobre el acento violeta del tema (ACCENT_FX).
TOP = (186, 156, 250)
BOTTOM = (112, 78, 206)
RING = (222, 212, 248)
WHITE = (255, 255, 255)
SUPERSAMPLE = 4  # muestras por eje y píxel


def lerp(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def rounded_rect(x, y, cx, cy, w, h, r):
    """¿(x, y) dentro del rectángulo redondeado centrado en (cx, cy)? (unidades de 256)."""
    dx = max(abs(x - cx) - (w / 2 - r), 0.0)
    dy = max(abs(y - cy) - (h / 2 - r), 0.0)
    return dx * dx + dy * dy <= r * r


# Faders: (x del carril, y del mando).
FADERS = [(86.0, 150.0), (128.0, 98.0), (170.0, 128.0)]
SLOT_TOP, SLOT_BOTTOM = 66.0, 190.0


def shade(x, y):
    """Color RGBA (0–1) de un punto del icono en coordenadas de 256 × 256."""
    dx, dy = x - 128.0, y - 128.0
    d2 = dx * dx + dy * dy
    if d2 > 124.0 ** 2:
        return (0.0, 0.0, 0.0, 0.0)
    if d2 > 112.0 ** 2:
        return (*RING, 1.0)
    color = lerp(TOP, BOTTOM, (y - 16.0) / 224.0)
    for fx, fy in FADERS:
        if rounded_rect(x, y, fx, fy, 40.0, 20.0, 6.0):
            return (*WHITE, 1.0)
    for fx, _ in FADERS:
        if rounded_rect(x, y, fx, (SLOT_TOP + SLOT_BOTTOM) / 2, 9.0, SLOT_BOTTOM - SLOT_TOP, 4.5):
            return (*lerp(color, WHITE, 0.45), 1.0)
    return (*color, 1.0)


def render(size):
    """Imagen RGBA de `size` px con supermuestreo (alfa premultiplicado al promediar)."""
    scale = 256.0 / size
    rows = []
    n = SUPERSAMPLE
    for py in range(size):
        row = bytearray()
        for px in range(size):
            acc = [0.0, 0.0, 0.0, 0.0]
            for sy in range(n):
                for sx in range(n):
                    x = (px + (sx + 0.5) / n) * scale
                    y = (py + (sy + 0.5) / n) * scale
                    r, g, b, a = shade(x, y)
                    acc[0] += r * a
                    acc[1] += g * a
                    acc[2] += b * a
                    acc[3] += a
            alpha = acc[3] / (n * n)
            if alpha > 0:
                rgb = [c / acc[3] for c in acc[:3]]
            else:
                rgb = [0.0, 0.0, 0.0]
            row += bytes(min(255, round(c)) for c in rgb) + bytes([round(alpha * 255)])
        rows.append(bytes(row))
    return rows


def png(size, rows):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    raw = b"".join(b"\x00" + r for r in rows)
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def ico(images):
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries, data = b"", b""
    for size, blob in images:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset + len(data))
        data += blob
    return out + entries + data


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "assets/sinte-studio.ico"
    images = [(s, png(s, render(s))) for s in (16, 32, 48, 256)]
    with open(path, "wb") as f:
        f.write(ico(images))
    if len(sys.argv) > 2:
        with open(sys.argv[2], "wb") as f:
            f.write(images[-1][1])
    print(f"{path}: {len(images)} tamaños")


if __name__ == "__main__":
    main()
