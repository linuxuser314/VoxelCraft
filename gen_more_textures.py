
#!/usr/bin/env python3
"""
Stdlib-only asset organizer for VoxelCraft:
- Moves existing block PNGs from assets/textures/ -> assets/textures/blocks/
- Ensures assets/textures/items/ exists and writes sugarcane.png (16x16 RGBA)
- Optionally creates fallback PNGs for any other entries in assets/items.json
"""

import json
import shutil
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent
TEX_ROOT = ROOT / "assets" / "textures"
BLOCKS_DIR = TEX_ROOT / "blocks"
ITEMS_DIR = TEX_ROOT / "items"
BLOCKS_JSON = ROOT / "assets" / "blocks.json"
ITEMS_JSON = ROOT / "assets" / "items.json"


def write_png_rgba(path: Path, width: int, height: int, pixels: list[tuple[int, int, int, int]]) -> None:
    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack("!I", len(data)) + tag + data + struct.pack("!I", crc)

    raw = bytearray()
    for y in range(height):
        raw.append(0)  # filter type 0 (None)
        row = pixels[y * width : (y + 1) * width]
        for r, g, b, a in row:
            raw.extend((r, g, b, a))

    ihdr = struct.pack("!IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=9)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png)


def make_sugarcane_sprite(size: int = 16) -> list[tuple[int, int, int, int]]:
    px = [(0, 0, 0, 0)] * (size * size)
    for y in range(size):
        for x in range(size):
            # Stalk centered around x=7..9 with subtle leaf stubs
            in_stalk = 6 <= x <= 9
            leaf_left = (y in (4, 5) and x in (4, 5)) or (y in (10, 11) and x in (3, 4, 5))
            leaf_right = (y in (7, 8) and x in (10, 11))
            if not (in_stalk or leaf_left or leaf_right):
                continue
            is_node = y in (5, 11) and in_stalk
            if is_node:
                color = (92, 158, 62, 255)
            elif x == 6:
                color = (145, 214, 98, 255)
            elif x == 9:
                color = (82, 148, 56, 255)
            else:
                color = (118, 190, 78, 255)
            px[y * size + x] = color
    return px


def make_placeholder_item(name: str, size: int = 16) -> list[tuple[int, int, int, int]]:
    h = sum((i + 1) * ord(ch) for i, ch in enumerate(name))
    base = (80 + (h * 37) % 150, 80 + (h * 73) % 150, 80 + (h * 113) % 150, 255)
    px = [(0, 0, 0, 0)] * (size * size)
    for y in range(2, size - 2):
        for x in range(3, size - 3):
            if (x + y) % 5 == 0:
                px[y * size + x] = (255, 255, 255, 255)
            else:
                px[y * size + x] = base
    return px


def migrate_block_textures() -> int:
    BLOCKS_DIR.mkdir(parents=True, exist_ok=True)
    moved = 0
    if BLOCKS_JSON.exists():
        data = json.loads(BLOCKS_JSON.read_text(encoding="utf-8"))
        names = set()
        for b in data.get("blocks", []):
            tex = b.get("textures", {})
            if isinstance(tex, str):
                names.add(tex)
            elif isinstance(tex, dict):
                names.update(v for v in tex.values() if isinstance(v, str))
        for fname in sorted(names):
            src = TEX_ROOT / fname
            dst = BLOCKS_DIR / fname
            if src.is_file() and not dst.exists():
                shutil.move(str(src), str(dst))
                moved += 1
                print(f"[MOVED] {src.relative_to(ROOT)} -> {dst.relative_to(ROOT)}")
    return moved


def ensure_item_textures() -> int:
    ITEMS_DIR.mkdir(parents=True, exist_ok=True)
    created = 0

    sugarcane_path = ITEMS_DIR / "sugarcane.png"
    if not sugarcane_path.exists():
        write_png_rgba(sugarcane_path, 16, 16, make_sugarcane_sprite(16))
        created += 1
        print(f"[CREATED] {sugarcane_path.relative_to(ROOT)}")

    if ITEMS_JSON.exists():
        data = json.loads(ITEMS_JSON.read_text(encoding="utf-8"))
        for item in data.get("items", []):
            fname = item.get("texture")
            if not fname:
                continue
            dst = ITEMS_DIR / fname
            if not dst.exists():
                write_png_rgba(dst, 16, 16, make_placeholder_item(item.get("name", fname), 16))
                created += 1
                print(f"[CREATED] {dst.relative_to(ROOT)} (placeholder)")
    return created


def main() -> None:
    moved = migrate_block_textures()
    created = ensure_item_textures()
    print(f"Done. Moved {moved} block texture(s), created {created} item texture(s).")


if __name__ == "__main__":
    main()