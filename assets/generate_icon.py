"""Generate the Rustgex application icon assets.

Run with Pillow installed:
    python assets/generate_icon.py

The master is rendered at 1024px and downsampled with Lanczos for the PNG
preview and the multi-resolution Windows ICO (16–256px).
"""

from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent
SIZE = 1024

BG_TOP = (52, 123, 168)
BG_BOTTOM = (28, 76, 117)
GOLD = (231, 196, 119, 255)
GOLD_EDGE = (201, 166, 91, 255)
GOLD_LIGHT = (245, 230, 192, 255)
NAVY = (12, 26, 41, 255)
INK = (23, 60, 94, 255)
MAGENTA = (213, 68, 213, 255)


def lerp(a: int, b: int, t: float) -> int:
    return round(a + (b - a) * t)


def background() -> Image.Image:
    gradient = Image.new("RGB", (SIZE, SIZE))
    pixels = gradient.load()
    for y in range(SIZE):
        t = y / (SIZE - 1)
        # A slight diagonal-ish sheen: the top-left stays a touch brighter.
        for x in range(0, SIZE, 4):
            u = min(1.0, t + 0.06 * (1.0 - x / SIZE))
            colour = (
                lerp(BG_TOP[0], BG_BOTTOM[0], u),
                lerp(BG_TOP[1], BG_BOTTOM[1], u),
                lerp(BG_TOP[2], BG_BOTTOM[2], u),
            )
            pixels[x, y] = colour
            if x + 4 < SIZE:
                pixels[x + 1, y] = colour
                pixels[x + 2, y] = colour
                pixels[x + 3, y] = colour
    image = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, SIZE - 1, SIZE - 1), radius=232, fill=255)
    image.paste(gradient, (0, 0), mask)
    return image


def shade_layer() -> Image.Image:
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    draw.line((162, 530, 858, 530), fill=(5, 22, 38, 120), width=66)
    draw.rounded_rectangle((304, 414, 660, 652), radius=58, fill=(5, 22, 38, 120))
    draw.ellipse((66, 432, 258, 624), fill=(5, 22, 38, 110))
    draw.ellipse((770, 426, 950, 606), fill=(5, 22, 38, 110))
    return layer.filter(ImageFilter.GaussianBlur(18))


def text_layer() -> Image.Image:
    layer = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    font = None
    for candidate in (
        Path(r"C:\Windows\Fonts\consolab.ttf"),
        Path("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"),
    ):
        if candidate.exists():
            font = ImageFont.truetype(str(candidate), 330)
            break
    if font is None:
        font = ImageFont.load_default()
    draw = ImageDraw.Draw(layer)
    text = ".*"
    left, top, right, bottom = draw.textbbox((0, 0), text, font=font)
    x = 481 - (right - left) / 2 - left
    y = 508 - (bottom - top) / 2 - top
    draw.text((x, y), text, font=font, fill=INK)
    return layer


def render() -> Image.Image:
    image = background()
    draw = ImageDraw.Draw(image)
    # A soft inset rim keeps the tile readable on both dark and light taskbars.
    draw.rounded_rectangle(
        (25, 25, SIZE - 26, SIZE - 26),
        radius=212,
        outline=(210, 234, 248, 62),
        width=10,
    )

    image.alpha_composite(shade_layer())
    draw = ImageDraw.Draw(image)
    # Railroad rail behind the token.
    draw.line((162, 512, 858, 512), fill=GOLD, width=58)

    # Start node: dark circle with a gold ring.
    draw.ellipse((76, 426, 248, 598), fill=NAVY, outline=(232, 199, 122, 255), width=24)
    # A small gold highlight dot makes the start node feel active.
    draw.ellipse((133, 480, 177, 524), fill=GOLD)

    # Active regex token: warm cream rounded box, navy monospace `.*`.
    draw.rounded_rectangle(
        (302, 390, 660, 634),
        radius=58,
        fill=GOLD_LIGHT,
        outline=GOLD_EDGE,
        width=16,
    )
    draw.rounded_rectangle(
        (322, 410, 640, 614),
        radius=42,
        outline=(255, 249, 231, 150),
        width=5,
    )
    image.alpha_composite(text_layer())
    draw = ImageDraw.Draw(image)

    # Accepting state: magenta ring echoing the app's active-state marker.
    draw.ellipse((778, 432, 938, 592), fill=MAGENTA, outline=NAVY, width=24)
    draw.ellipse((833, 482, 883, 532), fill=(244, 207, 245, 255))
    return image


def main() -> None:
    master = render()
    master.resize((512, 512), Image.Resampling.LANCZOS).save(ROOT / "icon.png")
    ico_base = master.resize((256, 256), Image.Resampling.LANCZOS)
    ico_base.save(
        ROOT / "icon.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    # Small preview strip used while reviewing crispness at taskbar sizes.
    strip = Image.new("RGBA", (16 + 24 + 32 + 48 + 64 + 40, 72), (240, 242, 245, 255))
    x = 8
    for size in (16, 24, 32, 48, 64):
        small = master.resize((size, size), Image.Resampling.LANCZOS)
        strip.alpha_composite(small, (x, (72 - size) // 2))
        x += size + 8
    strip.save(ROOT / "icon-preview.png")


if __name__ == "__main__":
    main()
