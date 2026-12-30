#!/usr/bin/env python3
"""Render the OBSBOT4Windows icon source (icon.svg) into app, installer and tray assets."""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1] / "packaging" / "windows"
S = 4
BASE = 512
CANVAS = BASE * S

STATE_COLORS = {
    "connected": ((0xE5, 0x48, 0x4D), (0xFF, 0x4D, 0x57)),
    "disconnected": ((0x98, 0xA2, 0xB3), (0xBB, 0xC3, 0xD0)),
    "asleep": ((0xE0, 0xA8, 0x4C), (0xFF, 0xC4, 0x6A)),
    "onair": ((0x45, 0xC4, 0x8C), (0x67, 0xE8, 0xB5)),
    "error": ((0xE5, 0x64, 0x5E), (0xFF, 0x7B, 0x75)),
}


def scaled(points):
    return [int(round(v * S)) for v in points]


def render(accent, led):
    image = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    mask = Image.new("L", (CANVAS, CANVAS), 0)
    ImageDraw.Draw(mask).rounded_rectangle(scaled((24, 24, 488, 488)), radius=112 * S, fill=255)
    grad = Image.new("RGBA", (CANVAS, CANVAS))
    pixels = grad.load()
    for y in range(CANVAS):
        for x in range(CANVAS):
            t = (x / CANVAS + y / CANVAS) * 0.5
            r = round(0x25 + (0x07 - 0x25) * t)
            g = round(0x2B + (0x09 - 0x2B) * t)
            b = round(0x34 + (0x0D - 0x34) * t)
            pixels[x, y] = (r, g, b, 255)
    image.paste(grad, (0, 0), mask)
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle(scaled((312, 168, 372, 382)), radius=29 * S, fill=(0xAA, 0xB3, 0xC2, 255))
    draw.rounded_rectangle(scaled((88, 88, 334, 308)), radius=68 * S, fill=(0xF2, 0xF5, 0xFA, 255))
    draw.ellipse(scaled((137, 124, 285, 272)), fill=(0x0C, 0x11, 0x1A, 255))
    draw.ellipse(scaled((169, 156, 253, 240)), fill=(*accent, 255))
    draw.ellipse(scaled((217, 164, 243, 190)), fill=(0xE8, 0xEE, 0xF8, 255))
    draw.ellipse(scaled((110, 110, 134, 134)), fill=(*led, 255))
    draw.rounded_rectangle(scaled((92, 318, 420, 434)), radius=46 * S, fill=(0xDC, 0xE2, 0xEB, 255))
    draw.rounded_rectangle(scaled((138, 357, 374, 374)), radius=9 * S, fill=(*accent, 255))
    return image


def downsample(image, size):
    return image.resize((size, size), Image.Resampling.LANCZOS)


def main():
    master = render(*STATE_COLORS["connected"])
    icns = {}
    for size in (16, 24, 32, 48, 64, 128, 256):
        icns[size] = downsample(master, size)
    icns[256].save(ROOT / "icon-app-256.png")
    icns[32].save(ROOT / "icon-app-32.png")
    icns[256].save(ROOT / "icon.ico", format="ICO", sizes=[(s, s) for s in sorted(icns)])
    for state, (accent, led) in STATE_COLORS.items():
        raw = downsample(render(accent, led), 32).tobytes()
        (ROOT / f"icon-tray-{state}.rgba").write_bytes(raw)
    print("rendered icon.svg -> icon-app-*.png, icon.ico, icon-tray-*.rgba")


if __name__ == "__main__":
    main()
