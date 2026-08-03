"""Готовит иконку лаунчера в нескольких размерах из оригинала 2048x2048.

Одна большая картинка, ужатая браузером до 26 пикселей, теряет тонкие линии —
иконка выглядела рваной. Здесь каждый размер получается ступенчатым
уменьшением, а интерфейс подбирает ближайший через srcset.
"""
import os
import sys

from PIL import Image

SOURCE = r"C:/Users/milky/Desktop/image.png"
OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                       "public", "images")
SIZES = (32, 64, 128, 256, 512)


def downscale(image, target):
    current = image
    while current.width // 2 > target:
        half = max(target, current.width // 2)
        current = current.resize((half, half), Image.LANCZOS)
    return current.resize((target, target), Image.LANCZOS)


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else SOURCE
    if not os.path.exists(src):
        print("нет файла:", src)
        return 1

    original = Image.open(src).convert("RGBA")
    print(f"источник: {original.width}x{original.height}")
    os.makedirs(OUT_DIR, exist_ok=True)

    for size in SIZES:
        out = os.path.join(OUT_DIR, f"notebuns_icon_{size}.png")
        downscale(original, size).save(out, optimize=True)
        print(f"  [OK] {size}px — {os.path.getsize(out) // 1024} КБ")

    main_icon = os.path.join(OUT_DIR, "notebuns_icon.png")
    downscale(original, 256).save(main_icon, optimize=True)
    print(f"  [OK] основная 256px — {os.path.getsize(main_icon) // 1024} КБ")
    return 0


if __name__ == "__main__":
    sys.exit(main())
