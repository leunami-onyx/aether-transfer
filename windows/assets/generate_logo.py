#!/usr/bin/env python3
"""Build transparent Aether Transfer pixel-logo assets from logo-source.png.

Chosen mark: Folder Orbit pixel art. The black cosmic background in the
source is removed by flood-filling dark pixels connected to the border,
so the folder's dark outline, blue orbit, orange planet, and stars keep
real alpha transparency instead of a black square.
"""
from collections import deque
import pathlib
from PIL import Image

HERE = pathlib.Path(__file__).parent
GRID = 96
CROP = (200, 200, 1400, 1400)  # square crop around folder + orbit


def transparent_mark(grid=GRID):
    src = Image.open(HERE / "logo-source.png").convert("RGB")
    im = src.crop(CROP).resize((grid, grid), Image.BOX)
    px = im.load()

    def is_background(x, y):
        r, g, b = px[x, y]
        return r < 42 and g < 42 and b < 55

    seen = set()
    queue = deque()
    for x in range(grid):
        for y in (0, grid - 1):
            if is_background(x, y) and (x, y) not in seen:
                seen.add((x, y)); queue.append((x, y))
    for y in range(grid):
        for x in (0, grid - 1):
            if is_background(x, y) and (x, y) not in seen:
                seen.add((x, y)); queue.append((x, y))
    while queue:
        x, y = queue.popleft()
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, ny = x + dx, y + dy
            if 0 <= nx < grid and 0 <= ny < grid and (nx, ny) not in seen \
                    and is_background(nx, ny):
                seen.add((nx, ny)); queue.append((nx, ny))

    out = Image.new("RGBA", (grid, grid), (0, 0, 0, 0))
    op = out.load()
    for y in range(grid):
        for x in range(grid):
            if (x, y) not in seen:
                r, g, b = px[x, y]
                op[x, y] = (r, g, b, 255)
    return out


def resize_rgba(im, size):
    """Resize RGBA without dark halos: premultiply, resize, unpremultiply."""
    if im.size == (size, size):
        return im.copy()
    # Pixel-art sizes that divide evenly stay crisp with NEAREST.
    if size % im.width == 0 or im.width % size == 0:
        return im.resize((size, size), Image.NEAREST)
    data = []
    for r, g, b, a in im.getdata():
        data.append((r * a // 255, g * a // 255, b * a // 255, a))
    pre = Image.new("RGBA", im.size)
    pre.putdata(data)
    small = pre.resize((size, size), Image.LANCZOS)
    out = []
    for r, g, b, a in small.getdata():
        if a == 0:
            out.append((0, 0, 0, 0))
        else:
            out.append((min(255, r * 255 // a), min(255, g * 255 // a),
                        min(255, b * 255 // a), a))
    result = Image.new("RGBA", (size, size))
    result.putdata(out)
    return result


if __name__ == "__main__":
    mark = transparent_mark()
    # 768 = 96*8 keeps chunky pixels exact; icon 256 for general use.
    logo = resize_rgba(mark, 768)
    logo.save(HERE / "logo.png")
    icon = resize_rgba(mark, 256)
    icon.save(HERE / "icon.png")
    sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
    # Build ICO from individually resized transparent frames.
    frames = [resize_rgba(mark, s) for s in sizes]
    frames[-1].save(HERE / "icon.ico", format="ICO",
                    sizes=[(s, s) for s in sizes], append_images=frames[:-1])
    small = resize_rgba(mark, 64)
    (HERE / "icon-64.rgba").write_bytes(small.tobytes())
    # Header texture for egui (128 RGBA, no decoder needed).
    header = resize_rgba(mark, 128)
    (HERE / "logo-128.rgba").write_bytes(header.tobytes())
    print("transparent logo.png, icon.png, icon.ico, icon-64.rgba, logo-128.rgba written")
