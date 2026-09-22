"""Bake Segoe UI Bold percentage masks; runtime does not need a font install.

Requires Pillow. Regenerate on Windows with:
    python scripts/generate-tray-font.py
Only rendered number images are embedded, not the font file itself.
"""

import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

SIZE = 32
SCALE = 4
ROOT = Path(__file__).resolve().parents[1]


def render_label(text: str, font_path: str) -> Image.Image:
    # Fit the real ink bounds with a single font size, never stretch either axis.
    available = (SIZE - 2) * SCALE
    for size in range(SIZE * SCALE * 2, 0, -1):
        font = ImageFont.truetype(font_path, size)
        left, top, right, bottom = font.getbbox(text)
        if right - left <= available and bottom - top <= available:
            break
    mask = Image.new("L", (SIZE * SCALE, SIZE * SCALE))
    x = (mask.width - (right - left)) // 2 - left
    y = (mask.height - (bottom - top)) // 2 - top
    ImageDraw.Draw(mask).text((x, y), text, font=font, fill=255)
    return mask.resize((SIZE, SIZE), Image.Resampling.LANCZOS)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--font", default="C:/Windows/Fonts/segoeuib.ttf")
    args = parser.parse_args()
    labels = [str(value) for value in range(101)] + ["--"]
    output = ROOT / "src-tauri/icons/tray-percent-alpha.bin"
    output.write_bytes(b"".join(render_label(text, args.font).tobytes() for text in labels))
    print(f"Wrote {len(labels)} {SIZE}x{SIZE} masks to {output}")


if __name__ == "__main__":
    main()
