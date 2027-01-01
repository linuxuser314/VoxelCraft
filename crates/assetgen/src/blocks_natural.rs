use crate::canvas::{Canvas, Rgb, Rgba, Rng, SIZE, TRANSPARENT};

pub const STONE_RGB: Rgb = Rgb(128, 130, 134);
pub const DEEPSLATE_RGB: Rgb = Rgb(78, 78, 84);
pub const DIRT_RGB: Rgb = Rgb(134, 96, 67);

/// Dispatches natural terrain, ore, mineral, and raw-ore storage block textures.
pub fn generate(filename: &str) -> Option<Canvas> {
    if let Some(stem) = filename.strip_suffix("_ore.png") {
        if let Some(ore) = stem.strip_prefix("deepslate_") {
            return ore_spec(ore).map(|(c, hi, seed)| {
                overlay_ore(&deepslate_side(10), c, hi, 200 + seed)
            });
        }
        return ore_spec(stem).map(|(c, hi, seed)| {
            overlay_ore(&stone_base(), c, hi, 100 + seed)
        });
    }

    let canvas = match filename {
        "stone.png" => stone_base(),
        "cobblestone.png" => cobblestone(),
        "smooth_stone.png" => smooth_stone(),
        "dirt.png" => dirt(1),
        "grass_top.png" => grass_top(),
        "grass_side.png" => grass_side(),
        "sand.png" => sand(),
        "gravel.png" => gravel(),
        "brick.png" => brick(),
        "deepslate.png" => deepslate_side(10),
        "deepslate_top.png" => Canvas::noise(Rgb(88, 88, 96), 10, 11),
        "bedrock.png" => bedrock(),
        "obsidian.png" => obsidian(),
        "glass.png" => glass(),
        "water.png" => water(),
        "coal_block.png" => coal_block(),
        "iron_block.png" => metal_block(Rgb(218, 222, 226), Rgb(168, 174, 180), 301),
        "gold_block.png" => metal_block(Rgb(246, 208, 62), Rgb(198, 146, 24), 302),
        "copper_block.png" => copper_block(),
        "diamond_block.png" => metal_block(Rgb(96, 232, 226), Rgb(42, 176, 178), 304),
        "emerald_block.png" => emerald_block(),
        "lapis_block.png" => lapis_block(),
        "redstone_block.png" => redstone_block(),
        "raw_iron_block.png" => raw_ore_block(
            Rgb(186, 152, 126),
            Rgb(224, 198, 174),
            Rgb(118, 96, 82),
            None,
            310,
        ),
        "raw_gold_block.png" => raw_ore_block(
            Rgb(234, 186, 44),
            Rgb(255, 234, 116),
            Rgb(154, 102, 18),
            None,
            311,
        ),
        "raw_copper_block.png" => raw_ore_block(
            Rgb(198, 108, 68),
            Rgb(236, 148, 104),
            Rgb(126, 64, 40),
            Some(Rgb(92, 176, 144)),
            312,
        ),
        _ => return None,
    };
    Some(canvas)
}

fn ore_spec(name: &str) -> Option<(Rgb, Rgb, u64)> {
    Some(match name {
        "coal" => (Rgb(38, 38, 42), Rgb(64, 64, 70), 0),
        "iron" => (Rgb(208, 174, 146), Rgb(232, 204, 178), 1),
        "gold" => (Rgb(238, 196, 48), Rgb(255, 232, 112), 2),
        "diamond" => (Rgb(76, 224, 234), Rgb(168, 248, 252), 3),
        "redstone" => (Rgb(212, 34, 28), Rgb(255, 92, 74), 4),
        "lapis" => (Rgb(38, 86, 196), Rgb(86, 136, 242), 5),
        "emerald" => (Rgb(32, 198, 88), Rgb(112, 242, 148), 6),
        "copper" => (Rgb(202, 108, 68), Rgb(118, 178, 146), 7),
        _ => return None,
    })
}

pub fn stone_base() -> Canvas {
    let mut c = Canvas::noise(STONE_RGB, 10, 1);
    let mut rng = Rng::new(101);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if rng.chance(1, 9) {
                c.shade(x, y, -10);
            }
        }
    }
    c
}

/// Interlocking stone cobbles with dark mortar seams and upper-left stone highlights.
pub fn cobblestone() -> Canvas {
    let mut c = Canvas::noise(Rgb(124, 126, 128), 12, 42);
    let mortar = Rgb(74, 76, 80).opaque();
    // Staggered stone cells so the tile wraps seamlessly in 16x16.
    let rects: [(usize, usize, usize, usize); 10] = [
        (0, 0, 6, 4),
        (6, 0, 5, 5),
        (11, 0, 5, 4),
        (0, 4, 5, 4),
        (5, 5, 6, 4),
        (11, 4, 5, 5),
        (0, 8, 6, 4),
        (6, 9, 5, 4),
        (11, 9, 5, 4),
        (0, 12, 16, 4),
    ];
    for (i, (x0, y0, w, h)) in rects.into_iter().enumerate() {
        let mut rng = Rng::new(420 + i as u64);
        let tone = Rgb(126, 128, 130).shift(rng.range_i16(-12, 12));
        for y in y0..(y0 + h).min(SIZE) {
            for x in x0..(x0 + w).min(SIZE) {
                let d = rng.range_i16(-7, 7);
                c.set_rgb(x, y, tone.shift(d));
            }
        }
        c.hline(x0, (x0 + w - 1).min(SIZE - 1), y0, mortar);
        c.vline(x0, y0, (y0 + h - 1).min(SIZE - 1), mortar);
        if y0 + 1 < SIZE {
            for x in (x0 + 1)..(x0 + w).min(SIZE) {
                c.shade(x, y0 + 1, 14);
            }
        }
    }
    // Split bottom row into three cobbles.
    c.vline(5, 12, 15, mortar);
    c.vline(10, 12, 15, mortar);
    c
}

pub fn smooth_stone() -> Canvas {
    let mut c = Canvas::noise(Rgb(162, 164, 166), 5, 43);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(124, 126, 130).opaque());
    c.bevel(1, 14, -12);
    c
}

pub fn dirt(seed: u64) -> Canvas {
    let mut c = Canvas::noise(DIRT_RGB, 12, seed);
    let mut rng = Rng::new(seed + 50);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if rng.chance(1, 14) {
                c.set_rgb(x, y, Rgb(154, 146, 138));
            } else if rng.chance(1, 10) {
                c.shade(x, y, -16);
            }
        }
    }
    c
}

fn grass_top() -> Canvas {
    let mut c = Canvas::noise(Rgb(106, 164, 68), 12, 2);
    let mut rng = Rng::new(22);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if rng.chance(1, 6) {
                c.set_rgb(x, y, Rgb(86, 142, 52).shift(rng.range_i16(-6, 6)));
            }
        }
    }
    c
}

fn grass_side() -> Canvas {
    let mut c = dirt(202);
    let mut rng = Rng::new(203);
    let fringe = [4, 5, 3, 6, 5, 4, 3, 5, 6, 4, 5, 3, 4, 6, 5, 4];
    for x in 0..SIZE {
        let depth = fringe[x];
        for y in 0..depth {
            let base = if y == depth - 1 {
                Rgb(82, 136, 48)
            } else {
                Rgb(104, 162, 64)
            };
            c.set_rgb(x, y, base.shift(rng.range_i16(-9, 9)));
        }
        if depth < SIZE {
            c.shade(x, depth, -18);
        }
    }
    c
}

fn sand() -> Canvas {
    let mut c = Canvas::noise(Rgb(218, 202, 154), 9, 2);
    let mut rng = Rng::new(20);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if (x + y) % 5 == 0 && rng.chance(1, 2) {
                c.shade(x, y, 8);
            }
        }
    }
    c
}

fn gravel() -> Canvas {
    let mut c = Canvas::noise(Rgb(132, 128, 126), 18, 3);
    let mut rng = Rng::new(33);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if rng.chance(1, 6) {
                let pebble = if rng.chance(1, 2) {
                    Rgb(166, 162, 158)
                } else {
                    Rgb(92, 90, 92)
                };
                c.set_rgb(x, y, pebble);
            }
        }
    }
    c
}

fn brick() -> Canvas {
    let mut c = Canvas::noise(Rgb(152, 82, 68), 9, 4);
    let mortar = Rgb(186, 182, 174).opaque();
    for y in 0..SIZE {
        let row = y / 4;
        let offset = if row % 2 == 0 { 0 } else { 4 };
        for x in 0..SIZE {
            if y % 4 == 0 || (x + offset) % 8 == 0 {
                c.set(x, y, mortar);
            } else if y % 4 == 1 {
                c.shade(x, y, 12);
            } else if y % 4 == 3 {
                c.shade(x, y, -12);
            }
        }
    }
    c
}

fn deepslate_side(seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::noise(DEEPSLATE_RGB, 9, seed);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if y % 4 == 0 {
                c.shade(x, y, -12);
            } else if rng.chance(3, 20) {
                let p = c.get(x, y);
                c.set(
                    x,
                    y,
                    Rgb(p.0, p.1, p.2).shift_rgb(8, 8, 10).opaque(),
                );
            }
        }
    }
    c
}

fn bedrock() -> Canvas {
    let mut c = Canvas::noise(Rgb(68, 68, 72), 28, 4);
    let mut rng = Rng::new(404);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if rng.chance(1, 5) {
                c.set_rgb(x, y, Rgb(36, 36, 40));
            }
        }
    }
    c
}

pub fn obsidian() -> Canvas {
    let mut rng = Rng::new(99);
    let mut c = Canvas::noise(Rgb(22, 16, 34), 8, 99);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if rng.chance(18, 100) {
                c.set_rgb(x, y, Rgb(54, 34, 82));
            } else if rng.chance(8, 100) {
                c.set_rgb(x, y, Rgb(86, 56, 128));
            }
        }
    }
    c
}

fn glass() -> Canvas {
    let mut c = Canvas::transparent();
    let border = Rgb(206, 236, 246).opaque();
    let glint = Rgb(238, 252, 255).opaque();
    c.stroke_rect(0, 0, SIZE, SIZE, border);
    for &(x, y) in &[(2, 2), (3, 2), (2, 3), (4, 2), (3, 3), (2, 4), (11, 12), (12, 11)] {
        c.set(x, y, glint);
    }
    c
}

fn water() -> Canvas {
    let mut c = Canvas::new(TRANSPARENT);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let wave = (x + y * 2) % 6 == 0 || (x * 2 + SIZE - y) % 9 == 0;
            let color = if wave {
                Rgba(72, 138, 235, 178)
            } else {
                Rgba(42, 102, 212, 162)
            };
            c.set(x, y, color);
        }
    }
    c
}

/// Preserves the existing ore-block aesthetic while keeping clusters crisp on stone/deepslate.
fn overlay_ore(base: &Canvas, ore_rgb: Rgb, hi_rgb: Rgb, seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = base.clone();
    let mut centers = [(3usize, 4usize), (11, 3), (6, 10), (12, 12), (3, 12)];
    for i in (1..centers.len()).rev() {
        let j = rng.range_usize(0, i + 1);
        centers.swap(i, j);
    }
    let offsets = [(0i32, 0i32), (1, 0), (0, 1), (-1, 0), (0, -1)];
    for &(cx, cy) in &centers[..4] {
        for (dx, dy) in offsets {
            if rng.chance(72, 100) {
                let px = (cx as i32 + dx).rem_euclid(SIZE as i32) as usize;
                let py = (cy as i32 + dy).rem_euclid(SIZE as i32) as usize;
                let col = if dx == 0 && dy == 0 && rng.chance(1, 2) {
                    hi_rgb
                } else {
                    ore_rgb
                };
                c.set_rgb(px, py, col.shift(rng.range_i16(-8, 8)));
            }
        }
    }
    c
}

fn coal_block() -> Canvas {
    let mut c = Canvas::noise(Rgb(30, 30, 34), 8, 300);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(18, 18, 22).opaque());
    c.bevel(1, 10, -10);
    for y in 2..14 {
        for x in 2..14 {
            if (x * 3 + y * 5) % 11 == 0 {
                c.shade(x, y, 16);
            }
        }
    }
    c
}

fn metal_block(face: Rgb, trim: Rgb, seed: u64) -> Canvas {
    let mut c = Canvas::noise(face, 5, seed);
    c.stroke_rect(0, 0, SIZE, SIZE, trim.opaque());
    c.stroke_rect(1, 1, SIZE - 2, SIZE - 2, face.shift(18).opaque());
    c.bevel(1, 14, -18);
    // Diagonal metallic specular sheen.
    for i in 2..14 {
        c.shade(i, 15 - i, 18);
        if i + 1 < 14 {
            c.shade(i + 1, 15 - i, 10);
        }
    }
    c
}

fn copper_block() -> Canvas {
    let mut c = Canvas::noise(Rgb(196, 110, 74), 6, 303);
    let groove = Rgb(134, 68, 44).opaque();
    let rivet = Rgb(232, 154, 114).opaque();
    c.stroke_rect(0, 0, SIZE, SIZE, groove);
    c.hline(0, 15, 8, groove);
    c.vline(8, 0, 15, groove);
    c.bevel(1, 14, -14);
    for &(rx, ry) in &[(2, 2), (6, 2), (10, 2), (13, 2), (2, 10), (13, 13)] {
        c.set(rx, ry, rivet);
    }
    // Subtle verdigris patina corner flecks.
    c.set_rgb(13, 6, Rgb(92, 174, 142));
    c.set_rgb(2, 13, Rgb(92, 174, 142));
    c
}

fn emerald_block() -> Canvas {
    let mut c = Canvas::noise(Rgb(36, 198, 92), 6, 305);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(18, 126, 54).opaque());
    c.stroke_rect(2, 2, 12, 12, Rgb(88, 238, 138).opaque());
    c.stroke_rect(4, 4, 8, 8, Rgb(24, 156, 70).opaque());
    c.fill_rect(5, 5, 6, 6, Rgb(62, 224, 118).opaque());
    c.bevel(5, 24, -18);
    c.set_rgb(6, 6, Rgb(176, 255, 202));
    c.set_rgb(7, 6, Rgb(146, 248, 180));
    c
}

fn lapis_block() -> Canvas {
    let mut c = Canvas::noise(Rgb(36, 76, 176), 10, 306);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(22, 48, 122).opaque());
    c.bevel(1, 14, -14);
    let mut rng = Rng::new(360);
    for y in 2..14 {
        for x in 2..14 {
            if (x + y * 2) % 7 == 0 {
                c.set_rgb(x, y, Rgb(76, 124, 226));
            } else if rng.chance(1, 20) {
                c.set_rgb(x, y, Rgb(212, 192, 112));
            }
        }
    }
    c
}

fn redstone_block() -> Canvas {
    let mut c = Canvas::noise(Rgb(186, 24, 18), 9, 307);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(118, 12, 10).opaque());
    c.bevel(1, 18, -18);
    for i in 2..14 {
        c.set_rgb(i, i, Rgb(246, 66, 48));
        if i % 3 == 0 {
            c.set_rgb(15 - i, i, Rgb(255, 112, 86));
        }
    }
    c.stroke_rect(4, 4, 8, 8, Rgb(228, 42, 32).opaque());
    c
}

fn raw_ore_block(base: Rgb, hi: Rgb, crevice: Rgb, accent: Option<Rgb>, seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::noise(crevice, 6, seed);
    let nodules: [(usize, usize, usize, usize); 9] = [
        (1, 1, 5, 4),
        (7, 1, 4, 5),
        (11, 2, 4, 4),
        (1, 6, 5, 4),
        (6, 6, 5, 4),
        (11, 7, 4, 4),
        (1, 11, 4, 4),
        (6, 11, 5, 4),
        (11, 11, 4, 4),
    ];
    for (x0, y0, w, h) in nodules {
        for y in y0..(y0 + h).min(SIZE) {
            for x in x0..(x0 + w).min(SIZE) {
                let d = rng.range_i16(-10, 10);
                c.set_rgb(x, y, base.shift(d));
            }
        }
        c.set_rgb(x0 + 1, y0, hi);
        if w > 2 {
            c.set_rgb(x0 + 2, y0 + 1, hi.shift(-8));
        }
        if let Some(patina) = accent {
            if rng.chance(2, 3) {
                c.set_rgb(x0 + w - 1, y0 + h - 1, patina);
            }
        }
    }
    c
}
