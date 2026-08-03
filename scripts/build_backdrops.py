"""Готовит фоны ведущих для лаунчера.

Заставка Минечки приходит в 4444×2500 и весит около восьми мегабайт. В окне
лаунчера она никогда не показывается крупнее полутора тысяч пикселей по ширине,
поэтому в сборку кладётся вариант под экран: разница на глаз незаметна, а вес
установщика отличается на порядок.

Прозрачности в исходнике нет — значит и хранить его как PNG незачем.
"""
import os
import shutil

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "public", "images", "hosts")

# Ширина, до которой уменьшаем. Запас к типовому окну взят двойной — на экранах
# с высокой плотностью пикселей фон растягивается на физические пиксели.
TARGET_W = 2560
QUALITY = 92

SOURCES = (
    # роль, откуда, во что
    ("cinaminnie", os.path.join(ROOT, "Minechka_Zastavka.png"), "cinaminnie.jpg"),
)

# Фон Мелоди остаётся прежним: его не просили менять, и пересжатие только
# ухудшило бы то, что уже устраивает.
KEEP = (
    ("meowlody_note", "meowlody_note_background.png"),
)


def main():
    os.makedirs(OUT, exist_ok=True)

    for role, src, dst_name in SOURCES:
        if not os.path.exists(src):
            print(f"  [ПРОПУСК] {role}: нет {src}")
            continue
        im = Image.open(src).convert("RGB")
        w, h = im.size
        if w > TARGET_W:
            im = im.resize((TARGET_W, round(h * TARGET_W / w)), Image.LANCZOS)
        dst = os.path.join(OUT, dst_name)
        im.save(dst, "JPEG", quality=QUALITY, optimize=True, progressive=True)
        print(f"  [OK] {role}: {w}x{h} -> {im.size[0]}x{im.size[1]}, "
              f"{os.path.getsize(src) // 1024} КБ -> {os.path.getsize(dst) // 1024} КБ")

    for role, name in KEEP:
        src = os.path.join(ROOT, "design", "assets", "images", name)
        if not os.path.exists(src):
            print(f"  [ПРОПУСК] {role}: нет {src}")
            continue
        dst = os.path.join(OUT, name)
        shutil.copyfile(src, dst)
        print(f"  [OK] {role}: скопирован без изменений ({os.path.getsize(dst) // 1024} КБ)")


if __name__ == "__main__":
    main()
