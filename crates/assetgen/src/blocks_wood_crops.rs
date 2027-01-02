use crate::canvas::{Canvas, Rgb, Rng, SIZE};

pub const OAK_PLANK_RGB: Rgb = Rgb(176, 136, 86);
pub const OAK_SEAM_RGB: Rgb = Rgb(116, 84, 48);
pub const BIRCH_PLANK_RGB: Rgb = Rgb(204, 188, 136);
pub const BIRCH_SEAM_RGB: Rgb = Rgb(148, 134, 92);
pub const SPRUCE_PLANK_RGB: Rgb = Rgb(118, 84, 48);
pub const SPRUCE_SEAM_RGB: Rgb = Rgb(74, 50, 28);

/// Dispatches wood, stripped logs, foliage, saplings, farmland, hay, and crop block textures.
pub fn generate(filename: &str) -> Option<Canvas> {
    let canvas = match filename {
        "wood_planks.png" | "oak_planks.png" => planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 7),
        "birch_planks.png" => planks(BIRCH_PLANK_RGB, BIRCH_SEAM_RGB, 12),
        "spruce_planks.png" => planks(SPRUCE_PLANK_RGB, SPRUCE_SEAM_RGB, 15),

        "oak_log_side.png" => log_side(Rgb(108, 82, 52), Rgb(82, 60, 36), 5),
        "oak_log_top.png" => log_top(Rgb(108, 82, 52), Rgb(178, 142, 92), Rgb(146, 112, 68), 5),
        "birch_log_side.png" => birch_log_side(8),
        "birch_log_top.png" => log_top(
            Rgb(214, 210, 200),
            Rgb(206, 186, 138),
            Rgb(178, 156, 112),
            8,
        ),
        "spruce_log_side.png" => log_side(Rgb(62, 42, 26), Rgb(42, 28, 16), 13),
        "spruce_log_top.png" => log_top(Rgb(62, 42, 26), Rgb(126, 92, 58), Rgb(98, 70, 42), 13),

        "stripped_oak_log_side.png" => stripped_log_side(Rgb(178, 142, 90), Rgb(154, 118, 70), 74),
        "stripped_oak_log_top.png" => {
            log_top(Rgb(162, 126, 78), Rgb(184, 148, 96), Rgb(152, 118, 72), 74)
        }
        "stripped_birch_log_side.png" => {
            stripped_log_side(Rgb(206, 186, 128), Rgb(184, 164, 108), 75)
        }
        "stripped_birch_log_top.png" => log_top(
            Rgb(190, 170, 116),
            Rgb(212, 194, 142),
            Rgb(182, 164, 114),
            75,
        ),
        "stripped_spruce_log_side.png" => stripped_log_side(Rgb(126, 92, 56), Rgb(102, 72, 42), 76),
        "stripped_spruce_log_top.png" => {
            log_top(Rgb(110, 78, 46), Rgb(134, 98, 62), Rgb(104, 74, 44), 76)
        }

        "oak_leaves.png" => leaves(Rgb(62, 132, 42), Rgb(48, 108, 32), 6, 28),
        "birch_leaves.png" => leaves(Rgb(102, 146, 62), Rgb(78, 122, 44), 9, 28),
        "spruce_leaves.png" => leaves(Rgb(46, 86, 56), Rgb(34, 68, 42), 14, 24),

        "oak_sapling.png" => oak_sapling(),
        "birch_sapling.png" => birch_sapling(),
        "spruce_sapling.png" => spruce_sapling(),

        "sugarcane.png" => sugarcane(),
        "farmland_dry_top.png" => farmland_top(false, 20),
        "farmland_wet_top.png" => farmland_top(true, 21),
        "hay_block_side.png" => hay_block_side(),
        "hay_block_top.png" => hay_block_top(),

        "wheat_crop.png" => wheat_crop(),
        "carrot_crop.png" => carrot_crop(),
        "potato_crop.png" => potato_crop(),
        _ => return None,
    };
    Some(canvas)
}

pub fn planks(base: Rgb, seam: Rgb, seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::new(base.opaque());
    for y in 0..SIZE {
        let row = y / 4;
        let joint_x = if row % 2 == 0 { 8 } else { 4 };
        for x in 0..SIZE {
            let is_seam = y % 4 == 0 || x == joint_x;
            let col = if is_seam { seam } else { base };
            let mut d = rng.range_i16(-7, 7);
            if y % 4 == 1 && !is_seam {
                d += 7;
            }
            c.set_rgb(x, y, col.shift(d));
        }
    }
    c
}

pub fn log_side(bark: Rgb, stripe: Rgb, seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::new(bark.opaque());
    for y in 0..SIZE {
        for x in 0..SIZE {
            let is_stripe = x % 3 == 0 || (x % 5 == 0 && rng.chance(2, 5));
            let base = if is_stripe { stripe } else { bark };
            c.set_rgb(x, y, base.shift(rng.range_i16(-10, 10)));
        }
    }
    c
}

fn birch_log_side(seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::noise(Rgb(218, 214, 204), 8, seed);
    for y in 0..SIZE {
        if rng.chance(45, 100) {
            let start = rng.range_usize(0, SIZE - 3);
            let len = rng.range_usize(2, 6);
            for dx in 0..len {
                let x = (start + dx) % SIZE;
                c.set_rgb(x, y, Rgb(46, 44, 42).shift(rng.range_i16(-12, 12)));
            }
        }
    }
    c
}

fn log_top(bark: Rgb, ring_a: Rgb, ring_b: Rgb, seed: u64) -> Canvas {
    let mut rng = Rng::new(seed + 100);
    let mut c = Canvas::new(bark.opaque());
    for y in 0..SIZE {
        for x in 0..SIZE {
            let edge = x == 0 || x == SIZE - 1 || y == 0 || y == SIZE - 1;
            let base = if edge {
                bark
            } else {
                let dx = (x as i32 * 2 - 15).abs() / 2;
                let dy = (y as i32 * 2 - 15).abs() / 2;
                if dx.max(dy) % 2 == 0 { ring_a } else { ring_b }
            };
            c.set_rgb(x, y, base.shift(rng.range_i16(-7, 7)));
        }
    }
    c
}

fn stripped_log_side(light: Rgb, grain: Rgb, seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::new(light.opaque());
    for y in 0..SIZE {
        for x in 0..SIZE {
            let is_grain = x % 4 == 1 || (x % 4 == 3 && rng.chance(1, 3));
            let base = if is_grain { grain } else { light };
            c.set_rgb(x, y, base.shift(rng.range_i16(-6, 6)));
        }
    }
    c
}

fn leaves(rgb_a: Rgb, rgb_b: Rgb, seed: u64, hole_pct: u32) -> Canvas {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::transparent();
    for y in 0..SIZE {
        for x in 0..SIZE {
            if rng.chance(hole_pct, 100) {
                continue;
            }
            let base = if rng.chance(55, 100) { rgb_a } else { rgb_b };
            c.set_rgb(x, y, base.shift(rng.range_i16(-12, 12)));
        }
    }
    c
}

fn farmland_top(wet: bool, seed: u64) -> Canvas {
    let mut rng = Rng::new(seed);
    let base = if wet {
        Rgb(78, 48, 28)
    } else {
        Rgb(136, 98, 62)
    };
    let furrow = if wet {
        Rgb(50, 28, 14)
    } else {
        Rgb(100, 68, 40)
    };
    let mut c = Canvas::new(base.opaque());
    for y in 0..SIZE {
        let is_furrow = y % 4 == 1;
        for x in 0..SIZE {
            let col = if is_furrow { furrow } else { base };
            c.set_rgb(x, y, col.shift(rng.range_i16(-8, 8)));
        }
    }
    c
}

fn hay_block_side() -> Canvas {
    let mut rng = Rng::new(45);
    let mut c = Canvas::new(Rgb(198, 166, 58).opaque());
    for y in 0..SIZE {
        for x in 0..SIZE {
            let col = if x % 3 == 0 {
                Rgb(172, 138, 42)
            } else if x % 3 == 1 {
                Rgb(216, 186, 74)
            } else {
                Rgb(194, 160, 54)
            };
            c.set_rgb(x, y, col.shift(rng.range_i16(-8, 8)));
        }
    }
    // Red twine straps around the bale.
    for &band_y in &[4usize, 11usize] {
        for x in 0..SIZE {
            let strap = if x % 2 == 0 {
                Rgb(168, 42, 34)
            } else {
                Rgb(142, 32, 26)
            };
            c.set_rgb(x, band_y, strap);
            c.shade(x, band_y + 1, -18);
        }
    }
    c
}

fn hay_block_top() -> Canvas {
    let mut rng = Rng::new(450);
    let mut c = Canvas::noise(Rgb(192, 158, 52), 14, 451);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if (x + y * 3) % 4 == 0 {
                c.set_rgb(x, y, Rgb(222, 192, 82).shift(rng.range_i16(-6, 6)));
            } else if (x * 2 + y) % 5 == 0 {
                c.set_rgb(x, y, Rgb(154, 122, 38));
            }
        }
    }
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(146, 116, 36).opaque());
    c
}

fn sugarcane() -> Canvas {
    let mut c = Canvas::transparent();
    for y in 0..SIZE {
        for &x in &[3usize, 4, 8, 9, 12, 13] {
            let color = if y % 5 == 0 {
                Rgb(92, 152, 54)
            } else if x % 2 == 0 {
                Rgb(142, 208, 86)
            } else {
                Rgb(118, 184, 68)
            };
            c.set_rgb(x, y, color);
        }
    }
    c
}

fn oak_sapling() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "......LLG.......",
        "....LLGGGD......",
        "...LGGGLLGD.....",
        "...GGLLGGGD.....",
        "..LGGGGDGGD.....",
        "...DGGTDGD......",
        "....DDTDD.......",
        "......TT........",
        "......TB........",
        "......TB........",
        "......TB........",
        "......TB........",
        ".....TTB........",
        ".....T.B........",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'L' => Some(Rgb(114, 184, 66).opaque()),
        b'G' => Some(Rgb(74, 146, 46).opaque()),
        b'D' => Some(Rgb(48, 102, 30).opaque()),
        b'T' => Some(Rgb(124, 88, 52).opaque()),
        b'B' => Some(Rgb(86, 60, 34).opaque()),
        _ => None,
    });
    c
}

fn birch_sapling() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "......LL........",
        ".....LGGD.......",
        "....LGGGLD......",
        "....GGLGGD......",
        "...LGGWDGD......",
        "....DGWDD.......",
        "......W.........",
        "......WK........",
        "......W.........",
        ".....KW.........",
        "......W.........",
        "......WK........",
        "......W.........",
        ".....WW.........",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'L' => Some(Rgb(142, 184, 86).opaque()),
        b'G' => Some(Rgb(102, 148, 60).opaque()),
        b'D' => Some(Rgb(68, 108, 40).opaque()),
        b'W' => Some(Rgb(224, 220, 210).opaque()),
        b'K' => Some(Rgb(52, 50, 48).opaque()),
        _ => None,
    });
    c
}

fn spruce_sapling() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        ".......L........",
        "......LGD.......",
        ".....LGGGD......",
        "......DGD.......",
        "....LLGGGD......",
        "...LGGGDGGD.....",
        "....DDDGD.......",
        "...LGGGDGGD.....",
        "..LGGGDGGGGD....",
        "...DDDDTDDD.....",
        ".......TB.......",
        ".......TB.......",
        "......TTB.......",
        "......T.B.......",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'L' => Some(Rgb(68, 118, 82).opaque()),
        b'G' => Some(Rgb(46, 88, 58).opaque()),
        b'D' => Some(Rgb(28, 58, 38).opaque()),
        b'T' => Some(Rgb(74, 50, 30).opaque()),
        b'B' => Some(Rgb(48, 32, 18).opaque()),
        _ => None,
    });
    c
}

fn wheat_crop() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "..Y....Y....Y...",
        ".YG...YG...YG...",
        ".YG...YG...YG...",
        "..Y...GY...GY...",
        "..W...WY...WY...",
        ".GW..GWW..GWW...",
        "..G...GW...GW...",
        "..G..GGW..GGW...",
        ".GG...G....G....",
        "..G...G...GG....",
        "..D..GD...GD....",
        "..D...D....D....",
        ".DD..DD...DD....",
        "..D...D....D....",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'Y' => Some(Rgb(234, 202, 86).opaque()),
        b'W' => Some(Rgb(198, 168, 62).opaque()),
        b'G' => Some(Rgb(118, 168, 58).opaque()),
        b'D' => Some(Rgb(78, 122, 40).opaque()),
        _ => None,
    });
    c
}

fn carrot_crop() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        "................",
        "...L.......L....",
        "..LGL..L..LGL...",
        ".LGGD.LGL.GGD...",
        "..DGD.GGD.DGD...",
        "...G..DGD..G....",
        "...D...G...D....",
        "..OO..GD..OO....",
        "..RO..OO..RO....",
        "..OR..RO..OR....",
        "...O..OR...O....",
        "......O.........",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'L' => Some(Rgb(116, 188, 64).opaque()),
        b'G' => Some(Rgb(74, 148, 44).opaque()),
        b'D' => Some(Rgb(48, 102, 30).opaque()),
        b'O' => Some(Rgb(236, 128, 36).opaque()),
        b'R' => Some(Rgb(192, 88, 22).opaque()),
        _ => None,
    });
    c
}

fn potato_crop() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        "................",
        "....L....W......",
        "...LGL..LGL.....",
        "..LGGD.LGGD.L...",
        ".WGGGD.DGGDLGL..",
        "..DGD...GD.GGD..",
        "...G....D...G...",
        "..PP...PP..GD...",
        ".PTPP.PTPP.PP...",
        "..PP...PP.PTPP..",
        "...........PP...",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'L' => Some(Rgb(112, 178, 66).opaque()),
        b'G' => Some(Rgb(72, 138, 44).opaque()),
        b'D' => Some(Rgb(48, 96, 30).opaque()),
        b'W' => Some(Rgb(238, 232, 198).opaque()),
        b'P' => Some(Rgb(196, 152, 88).opaque()),
        b'T' => Some(Rgb(154, 112, 58).opaque()),
        _ => None,
    });
    c
}
