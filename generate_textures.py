#!/usr/bin/env python3
"""
Standalone 16x16 RGBA PNG block texture generator for VoxelCraft.
Uses only Python standard library (zlib + struct) — zero pip installs required.
Leaves existing PNGs in assets/block-textures/ untouched.
"""

import os
import random
import struct
import zlib

OUT_DIR = "assets/block-textures"
SIZE = 16


def write_png(path: str, pixels: list[list[tuple[int, int, int, int]]]) -> None:
    raw = bytearray()
    for row in pixels:
        raw.append(0)  # Filter type 0 (None)
        for r, g, b, a in row:
            raw.extend((
                max(0, min(255, int(r))),
                max(0, min(255, int(g))),
                max(0, min(255, int(b))),
                max(0, min(255, int(a))),
            ))

    def chunk(ctype: bytes, data: bytes) -> bytes:
        return (
            struct.pack(">I", len(data))
            + ctype
            + data
            + struct.pack(">I", zlib.crc32(ctype + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)  # 8-bit RGBA
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def make_grid(color=(0, 0, 0, 255)):
    return [[color for _ in range(SIZE)] for _ in range(SIZE)]


def noise_tex(base_rgb, spread=12, seed=0, alpha=255):
    rng = random.Random(seed)
    g = make_grid()
    for y in range(SIZE):
        for x in range(SIZE):
            d = rng.randint(-spread, spread)
            g[y][x] = (base_rgb[0] + d, base_rgb[1] + d, base_rgb[2] + d, alpha)
    return g


def overlay_ore(base_grid, ore_rgb, hi_rgb, seed=0):
    rng = random.Random(seed)
    g = [row[:] for row in base_grid]
    # Place 4-5 small organic ore clusters
    centers = [(3, 4), (11, 3), (6, 10), (12, 12), (3, 12)]
    rng.shuffle(centers)
    for cx, cy in centers[:4]:
        for dy, dx in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)]:
            if rng.random() < 0.72:
                px, py = (cx + dx) % SIZE, (cy + dy) % SIZE
                c = hi_rgb if (dx == 0 and dy == 0 and rng.random() < 0.5) else ore_rgb
                d = rng.randint(-8, 8)
                g[py][px] = (c[0] + d, c[1] + d, c[2] + d, 255)
    return g


def make_log_side(bark_rgb, stripe_rgb, seed=0):
    rng = random.Random(seed)
    g = make_grid()
    for y in range(SIZE):
        for x in range(SIZE):
            is_stripe = (x % 3 == 0) or (x % 5 == 0 and rng.random() < 0.4)
            base = stripe_rgb if is_stripe else bark_rgb
            d = rng.randint(-10, 10)
            g[y][x] = (base[0] + d, base[1] + d, base[2] + d, 255)
    return g


def make_birch_side(seed=42):
    rng = random.Random(seed)
    g = noise_tex((218, 214, 204), spread=8, seed=seed)
    for y in range(SIZE):
        if rng.random() < 0.45:
            start = rng.randint(0, SIZE - 4)
            length = rng.randint(2, 5)
            for dx in range(length):
                x = (start + dx) % SIZE
                d = rng.randint(-12, 12)
                g[y][x] = (46 + d, 44 + d, 42 + d, 255)
    return g


def make_log_top(bark_rgb, ring_a, ring_b, seed=0):
    rng = random.Random(seed)
    g = make_grid()
    for y in range(SIZE):
        for x in range(SIZE):
            edge = x == 0 or x == SIZE - 1 or y == 0 or y == SIZE - 1
            if edge:
                base = bark_rgb
            else:
                dist = max(abs(x - 7.5), abs(y - 7.5))
                base = ring_a if int(dist) % 2 == 0 else ring_b
            d = rng.randint(-8, 8)
            g[y][x] = (base[0] + d, base[1] + d, base[2] + d, 255)
    return g


def make_planks(base_rgb, seam_rgb, seed=0):
    rng = random.Random(seed)
    g = make_grid()
    for y in range(SIZE):
        for x in range(SIZE):
            row = y // 4
            is_seam = (y % 4 == 0) or (x == (8 if row % 2 == 0 else 4))
            base = seam_rgb if is_seam else base_rgb
            d = rng.randint(-8, 8)
            g[y][x] = (base[0] + d, base[1] + d, base[2] + d, 255)
    return g


def make_leaves(rgb_a, rgb_b, seed=0, hole_prob=0.28):
    rng = random.Random(seed)
    g = make_grid((0, 0, 0, 0))
    for y in range(SIZE):
        for x in range(SIZE):
            if rng.random() < hole_prob:
                g[y][x] = (0, 0, 0, 0)
            else:
                base = rgb_a if rng.random() < 0.55 else rgb_b
                d = rng.randint(-12, 12)
                g[y][x] = (base[0] + d, base[1] + d, base[2] + d, 255)
    return g


def make_glass():
    g = make_grid((0, 0, 0, 0))
    border = (210, 238, 248, 255)
    glint = (235, 250, 255, 255)
    for y in range(SIZE):
        for x in range(SIZE):
            if x == 0 or x == SIZE - 1 or y == 0 or y == SIZE - 1:
                g[y][x] = border
            elif (x + y in (5, 6)) or (x in (2, 3) and y in (2, 3)):
                g[y][x] = glint
    return g


def make_water():
    g = make_grid()
    for y in range(SIZE):
        for x in range(SIZE):
            wave = ((x + y * 2) % 6 == 0) or ((x * 2 - y) % 9 == 0)
            if wave:
                g[y][x] = (72, 138, 235, 175)
            else:
                g[y][x] = (42, 102, 212, 160)
    return g


def make_deepslate_side(seed=10):
    rng = random.Random(seed)
    g = noise_tex((78, 78, 84), spread=9, seed=seed)
    for y in range(SIZE):
        for x in range(SIZE):
            if y % 4 == 0:
                r, gr, b, _ = g[y][x]
                g[y][x] = (r - 12, gr - 12, b - 12, 255)
            elif rng.random() < 0.15:
                r, gr, b, _ = g[y][x]
                g[y][x] = (r + 8, gr + 8, b + 10, 255)
    return g


def make_farmland(wet: bool, seed=20):
    rng = random.Random(seed)
    base = (78, 48, 28) if wet else (136, 98, 62)
    furrow = (52, 30, 16) if wet else (102, 70, 42)
    g = make_grid()
    for y in range(SIZE):
        for x in range(SIZE):
            is_furrow = y % 4 == 1
            c = furrow if is_furrow else base
            d = rng.randint(-8, 8)
            g[y][x] = (c[0] + d, c[1] + d, c[2] + d, 255)
    return g


def make_crafting_top():
    g = make_planks((168, 122, 72), (104, 70, 38), seed=30)
    # 3x3 crafting grid lines
    dark = (68, 44, 24, 255)
    for y in range(2, 14):
        for x in range(2, 14):
            if x in (2, 6, 10, 13) or y in (2, 6, 10, 13):
                g[y][x] = dark
    return g


def make_crafting_front():
    g = make_planks((162, 116, 68), (98, 66, 36), seed=31)
    # Simple tool silhouette (dark iron + handle)
    for y in range(4, 12):
        g[y][4] = (90, 90, 96, 255)
        g[y][5] = (140, 140, 148, 255)
    for x in range(9, 13):
        g[5][x] = (180, 184, 192, 255)
    for y in range(6, 12):
        g[y][10] = (118, 76, 42, 255)
    return g


def make_crafting_side():
    g = make_planks((156, 112, 66), (94, 62, 34), seed=32)
    for y in range(5, 11):
        for x in range(5, 11):
            if x in (5, 10) or y in (5, 10):
                g[y][x] = (72, 48, 28, 255)
    return g


def make_sugarcane():
    g = make_grid((0, 0, 0, 0))
    for y in range(SIZE):
        for x in (3, 4, 8, 9, 12, 13):
            if y % 5 == 0:
                g[y][x] = (92, 152, 54, 255)
            else:
                g[y][x] = (132, 198, 78, 255)
    return g


def make_obsidian(seed=99):
    rng = random.Random(seed)
    g = noise_tex((22, 16, 34), spread=8, seed=seed)
    for y in range(SIZE):
        for x in range(SIZE):
            if rng.random() < 0.18:
                g[y][x] = (54, 34, 82, 255)
            elif rng.random() < 0.08:
                g[y][x] = (86, 56, 128, 255)
    return g


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    stone_base = noise_tex((126, 128, 132), spread=10, seed=1)
    deepslate_base = make_deepslate_side(seed=10)

    ores = [
        ("coal",     (38, 38, 42),   (64, 64, 70)),
        ("iron",     (208, 174, 146),(232, 204, 178)),
        ("gold",     (238, 196, 48), (255, 232, 112)),
        ("diamond",  (76, 224, 234), (168, 248, 252)),
        ("redstone", (212, 34, 28),  (255, 92, 74)),
        ("lapis",    (38, 86, 196),  (86, 136, 242)),
        ("emerald",  (32, 198, 88),  (112, 242, 148)),
        ("copper",   (202, 108, 68), (118, 178, 146)),
    ]

    textures = {
        "sand.png": noise_tex((218, 202, 154), spread=10, seed=2),
        "gravel.png": noise_tex((132, 128, 126), spread=18, seed=3),
        "deepslate.png": deepslate_base,
        "deepslate_top.png": noise_tex((88, 88, 96), spread=10, seed=11),
        "bedrock.png": noise_tex((72, 72, 76), spread=34, seed=4),
        "oak_log_side.png": make_log_side((108, 82, 52), (82, 60, 36), seed=5),
        "oak_log_top.png": make_log_top((108, 82, 52), (178, 142, 92), (146, 112, 68), seed=5),
        "oak_leaves.png": make_leaves((62, 132, 42), (48, 108, 32), seed=6),
        "oak_planks.png": make_planks((176, 136, 86), (116, 84, 48), seed=7),
        "birch_log_side.png": make_birch_side(seed=8),
        "birch_log_top.png": make_log_top((214, 210, 200), (206, 186, 138), (178, 156, 112), seed=8),
        "birch_leaves.png": make_leaves((102, 146, 62), (78, 122, 44), seed=9),
        "birch_planks.png": make_planks((204, 188, 136), (148, 134, 92), seed=12),
        "spruce_log_side.png": make_log_side((62, 42, 26), (42, 28, 16), seed=13),
        "spruce_log_top.png": make_log_top((62, 42, 26), (126, 92, 58), (98, 70, 42), seed=13),
        "spruce_leaves.png": make_leaves((46, 86, 56), (34, 68, 42), seed=14),
        "spruce_planks.png": make_planks((118, 84, 48), (74, 50, 28), seed=15),
        "crafting_table_top.png": make_crafting_top(),
        "crafting_table_front.png": make_crafting_front(),
        "crafting_table_side.png": make_crafting_side(),
        "farmland_dry_top.png": make_farmland(wet=False, seed=20),
        "farmland_wet_top.png": make_farmland(wet=True, seed=21),
        "sugarcane.png": make_sugarcane(),
        "obsidian.png": make_obsidian(seed=99),
        "glass.png": make_glass(),
        "water.png": make_water(),
    }

    for i, (name, ore_rgb, hi_rgb) in enumerate(ores):
        textures[f"{name}_ore.png"] = overlay_ore(stone_base, ore_rgb, hi_rgb, seed=100 + i)
        textures[f"deepslate_{name}_ore.png"] = overlay_ore(deepslate_base, ore_rgb, hi_rgb, seed=200 + i)

    created = 0
    skipped = 0
    for filename, grid in textures.items():
        path = os.path.join(OUT_DIR, filename)
        if os.path.exists(path):
            skipped += 1
            continue
        write_png(path, grid)
        created += 1

    print(f"Done: created {created} PNG(s), skipped {skipped} existing file(s) in {OUT_DIR}/")


if __name__ == "__main__":
    main()
