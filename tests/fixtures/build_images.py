"""Draw the original cartoon figures embedded in the Word fixtures.

Run `python tests/fixtures/build_images.py` (needs Pillow) to rewrite the PNGs in `images/`. Everything
is drawn from scratch; no photographs or third-party artwork are used.
"""

from __future__ import annotations

from itertools import pairwise
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).parent / "images"
SCALE = 2  # draw large, then downsample for smooth edges

NAVY = (22, 38, 74)
TEAL = (15, 163, 163)
RED = (214, 69, 65)
SKIN = (242, 198, 160)
HAIR = (60, 42, 36)
CREAM = (255, 246, 232)
WHITE = (255, 255, 255)
INK = (43, 52, 69)
SLATE = (91, 107, 130)

FONT_CANDIDATES = [
    Path.home() / "Library/Fonts/Impact.ttf",
    Path("/System/Library/Fonts/Supplemental/Impact.ttf"),
    Path("/usr/share/fonts/truetype/msttcorefonts/Impact.ttf"),
    Path("/System/Library/Fonts/Supplemental/Arial Bold.ttf"),
]


def font(size: int) -> ImageFont.FreeTypeFont:
    for path in FONT_CANDIDATES:
        if path.exists():
            return ImageFont.truetype(str(path), size * SCALE)
    return ImageFont.load_default()


def s(*values: float) -> tuple[int, ...]:
    return tuple(int(v * SCALE) for v in values)


def outlined_text(
    draw: ImageDraw.ImageDraw, xy: tuple[float, float], text: str, size: int, fill=WHITE, anchor="mm"
) -> None:
    x, y = xy
    f = font(size)
    draw.multiline_text(
        s(x, y),
        text,
        font=f,
        fill=fill,
        anchor=anchor,
        align="center",
        stroke_width=4 * SCALE,
        stroke_fill=INK,
        spacing=4 * SCALE,
    )


def box(draw: ImageDraw.ImageDraw, x: float, y: float, label: str, fill=NAVY) -> None:
    draw.rounded_rectangle(s(x, y, x + 210, y + 100), radius=18 * SCALE, fill=fill)
    draw.text(s(x + 105, y + 50), label, font=font(34), fill=WHITE, anchor="mm")


def arrow(draw: ImageDraw.ImageDraw, x0: float, x1: float, y: float, color=SLATE) -> None:
    draw.line([s(x0, y), s(x1 - 6, y)], fill=color, width=6 * SCALE)
    draw.polygon([s(x1, y), s(x1 - 22, y - 14), s(x1 - 22, y + 14)], fill=color)


def figure_pipeline() -> Image.Image:
    img = Image.new("RGB", (1200 * SCALE, 560 * SCALE), CREAM)
    draw = ImageDraw.Draw(img)
    draw.text(s(600, 40), "THE DELIVERY PIPELINE", font=font(34), fill=NAVY, anchor="mm")
    xs = [50, 340, 630, 920]
    for x, label in zip(xs, ["PLAN", "REVIEW", "TEST", "DEPLOY"], strict=True):
        box(draw, x, 100, label, fill=TEAL if label == "DEPLOY" else NAVY)
    for a, b in pairwise(xs):
        arrow(draw, a + 218, b - 8, 150)
    draw.text(s(600, 250), "what the process says", font=font(24), fill=SLATE, anchor="mm")
    # the shortcut
    draw.line([s(155, 215), s(155, 400), s(1025, 400), s(1025, 215)], fill=RED, width=8 * SCALE, joint="curve")
    draw.polygon([s(1025, 205), s(1005, 232), s(1045, 232)], fill=RED)
    # tiny charging figure
    cx, cy = 330, 400
    draw.ellipse(s(cx - 26, cy - 92, cx + 26, cy - 40), fill=SKIN, outline=INK, width=3 * SCALE)
    draw.pieslice(s(cx - 30, cy - 98, cx + 30, cy - 52), 180, 360, fill=HAIR)
    draw.rounded_rectangle(s(cx - 30, cy - 40, cx + 30, cy + 20), radius=12 * SCALE, fill=RED)
    draw.line([s(cx + 24, cy - 28), s(cx + 70, cy - 52)], fill=SKIN, width=14 * SCALE)
    draw.line([s(cx - 12, cy + 18), s(cx - 30, cy + 56)], fill=INK, width=12 * SCALE)
    draw.line([s(cx + 12, cy + 18), s(cx + 36, cy + 50)], fill=INK, width=12 * SCALE)
    outlined_text(draw, (600, 470), "LEEEEEROOOOY JENKINS!", 52, fill=WHITE)
    return img.resize((1200, 560), Image.LANCZOS)


def main() -> None:
    OUT.mkdir(exist_ok=True)
    figure_pipeline().save(OUT / "figure_pipeline.png", optimize=True)
    print(f"Wrote figure to {OUT}")


if __name__ == "__main__":
    main()
