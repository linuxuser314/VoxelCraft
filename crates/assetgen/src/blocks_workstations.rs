use crate::blocks_natural::{cobblestone, obsidian, smooth_stone, stone_base};
use crate::blocks_wood_crops::{
    BIRCH_PLANK_RGB, BIRCH_SEAM_RGB, OAK_PLANK_RGB, OAK_SEAM_RGB, SPRUCE_PLANK_RGB,
    SPRUCE_SEAM_RGB, log_side, planks,
};
use crate::canvas::{Canvas, Rgb, Rng, SIZE};

/// Dispatches opaque workstation, utility, and storage container block textures.
/// WHY: All faces stay fully opaque (solid stone/wood backing) because the current renderer
/// draws full-cube geometry without custom non-cubic block models.
pub fn generate(filename: &str) -> Option<Canvas> {
    let canvas = match filename {
        "crafting_table_top.png" => crafting_table_top(),
        "crafting_table_front.png" => crafting_table_front(),
        "crafting_table_side.png" => crafting_table_side(),
        "bookshelf.png" => bookshelf(),

        "chest_top.png" => chest_top(),
        "chest_front.png" => chest_front(),
        "chest_side.png" => chest_side(),

        "furnace_top.png" => furnace_top(),
        "furnace_front.png" => furnace_front(),
        "furnace_side.png" => furnace_side(),

        "enchanting_table_top.png" => enchanting_table_top(),
        "enchanting_table_side.png" => enchanting_table_side(),

        "anvil_top.png" => anvil_top(),
        "anvil_base.png" => anvil_base(),
        "anvil_side.png" => anvil_side(),

        "brewing_stand_top.png" => brewing_stand_top(),
        "brewing_stand_side.png" => brewing_stand_side(),

        "blast_furnace_top.png" => blast_furnace_top(),
        "blast_furnace_front.png" => blast_furnace_front(),
        "blast_furnace_side.png" => blast_furnace_side(),

        "smoker_top.png" => smoker_top(),
        "smoker_bottom.png" => furnace_top(),
        "smoker_front.png" => smoker_front(),
        "smoker_side.png" => smoker_side(),

        "cartography_table_top.png" => cartography_table_top(),
        "cartography_table_side1.png" => cartography_table_side1(),
        "cartography_table_side2.png" => cartography_table_side2(),
        "cartography_table_side3.png" => cartography_table_side3(),

        "fletching_table_top.png" => fletching_table_top(),
        "fletching_table_front.png" => fletching_table_front(),
        "fletching_table_side.png" => fletching_table_side(),

        "grindstone_top.png" => grindstone_top(),
        "grindstone_side.png" => grindstone_side(),

        "lectern_top.png" => lectern_top(),
        "lectern_front.png" => lectern_front(),
        "lectern_side.png" => lectern_side(),

        "loom_top.png" => loom_top(),
        "loom_front.png" => loom_front(),
        "loom_side.png" => loom_side(),

        "smithing_table_top.png" => smithing_table_top(),
        "smithing_table_bottom.png" => planks(Rgb(86, 46, 44), Rgb(56, 28, 28), 580),
        "smithing_table_front.png" => smithing_table_front(),
        "smithing_table_side.png" => smithing_table_side(),

        "stonecutter_top.png" => stonecutter_top(),
        "stonecutter_bottom.png" => smooth_stone(),
        "stonecutter_side.png" => stonecutter_side(),

        "barrel_top.png" => barrel_top(),
        "barrel_bottom.png" => barrel_bottom(),
        "barrel_side.png" => barrel_side(),

        "composter_top.png" => composter_top(),
        "composter_bottom.png" => planks(Rgb(144, 102, 58), Rgb(94, 64, 34), 610),
        "composter_side.png" => composter_side(),

        "cauldron_top.png" => cauldron_top(),
        "cauldron_bottom.png" => cauldron_bottom(),
        "cauldron_side.png" => cauldron_side(),
        _ => return None,
    };
    Some(canvas)
}

fn crafting_table_top() -> Canvas {
    let mut c = Canvas::noise(Rgb(176, 128, 74), 5, 370);
    // Warm dark oak outer rim with brass corner pins.
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(92, 58, 30).opaque());
    c.stroke_rect(1, 1, 14, 14, Rgb(134, 92, 50).opaque());
    c.bevel(1, 12, -12);
    // Recessed 3x3 crafting grid with crisp 3x3 squares and dark grooves.
    let groove = Rgb(76, 48, 24).opaque();
    let slot = Rgb(192, 146, 88);
    let mut rng = Rng::new(371);
    for gy in 0..3 {
        for gx in 0..3 {
            let x0 = 2 + gx * 4;
            let y0 = 2 + gy * 4;
            for y in y0..(y0 + 3) {
                for x in x0..(x0 + 3) {
                    c.set_rgb(x, y, slot.shift(rng.range_i16(-6, 6)));
                }
            }
            c.shade(x0, y0, 12);
            c.shade(x0 + 1, y0, 8);
        }
    }
    for i in 2..14 {
        c.set(5, i, groove);
        c.set(9, i, groove);
        c.set(13, i, groove);
        c.set(i, 5, groove);
        c.set(i, 9, groove);
        c.set(i, 13, groove);
    }
    for &(px, py) in &[(1, 1), (14, 1), (1, 14), (14, 14)] {
        c.set_rgb(px, py, Rgb(206, 174, 92));
    }
    c
}

fn crafting_table_front() -> Canvas {
    let mut c = planks(Rgb(166, 120, 70), Rgb(102, 68, 36), 372);
    // Dark tabletop overhang and framed legs.
    c.fill_rect(0, 0, SIZE, 3, Rgb(104, 66, 34).opaque());
    c.hline(0, 15, 0, Rgb(138, 92, 48).opaque());
    c.hline(0, 15, 3, Rgb(72, 44, 22).opaque());
    c.vline(0, 3, 15, Rgb(92, 58, 30).opaque());
    c.vline(15, 3, 15, Rgb(92, 58, 30).opaque());
    c.hline(0, 15, 15, Rgb(86, 54, 28).opaque());

    // Hanging iron handsaw (left) and blacksmith hammer (right).
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        "................",
        "...WW......III..",
        "..W..W....ILLLI.",
        "...WW......IHI..",
        "...II.......H...",
        "...IL.......H...",
        "...II.......H...",
        "...IL.......H...",
        "...II.......H...",
        "...I........H...",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'W' => Some(Rgb(118, 68, 34).opaque()),
        b'I' => Some(Rgb(112, 118, 126).opaque()),
        b'L' => Some(Rgb(186, 192, 200).opaque()),
        b'H' => Some(Rgb(108, 70, 38).opaque()),
        _ => None,
    });
    c
}

fn crafting_table_side() -> Canvas {
    let mut c = planks(Rgb(162, 116, 68), Rgb(98, 66, 34), 373);
    c.fill_rect(0, 0, SIZE, 3, Rgb(104, 66, 34).opaque());
    c.hline(0, 15, 0, Rgb(138, 92, 48).opaque());
    c.hline(0, 15, 3, Rgb(72, 44, 22).opaque());
    c.vline(0, 3, 15, Rgb(92, 58, 30).opaque());
    c.vline(15, 3, 15, Rgb(92, 58, 30).opaque());
    c.hline(0, 15, 15, Rgb(86, 54, 28).opaque());

    // Hanging iron tongs and square ruler.
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        "................",
        "....II....LLLL..",
        "...I..I...L..I..",
        "....II....L.....",
        "...I..I...L.....",
        "...I..I...L.....",
        "...L..L...L.....",
        "....LL....L.....",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'I' => Some(Rgb(96, 102, 110).opaque()),
        b'L' => Some(Rgb(176, 182, 190).opaque()),
        _ => None,
    });
    c
}

fn bookshelf() -> Canvas {
    let mut c = planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 44);
    let cavity = Rgb(44, 30, 18).opaque();
    let palette = [
        Rgb(164, 42, 38),
        Rgb(48, 86, 152),
        Rgb(54, 128, 66),
        Rgb(186, 134, 44),
        Rgb(124, 58, 126),
        Rgb(152, 82, 48),
    ];
    for &(row_y, seed) in &[(2usize, 441u64), (9usize, 442u64)] {
        c.fill_rect(1, row_y, 14, 5, cavity);
        let mut rng = Rng::new(seed);
        let mut x = 1;
        while x < 15 {
            let w = if x + 2 <= 15 && rng.chance(1, 2) {
                2
            } else {
                1
            };
            let tall = rng.chance(2, 3);
            let top = if tall { row_y } else { row_y + 1 };
            let col = palette[rng.range_usize(0, palette.len())];
            for yy in top..(row_y + 5) {
                for xx in x..(x + w).min(15) {
                    let shade = if xx == x { 10 } else { -12 };
                    c.set_rgb(xx, yy, col.shift(shade));
                }
            }
            // Gold spine band.
            c.set_rgb(x, top + 1, Rgb(224, 196, 98));
            x += w;
        }
    }
    c
}

fn chest_top() -> Canvas {
    let mut c = planks(Rgb(174, 124, 62), Rgb(118, 78, 36), 460);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(78, 50, 22).opaque());
    c.stroke_rect(1, 1, 14, 14, Rgb(106, 70, 32).opaque());
    c.bevel(2, 12, -12);
    c
}

fn chest_side() -> Canvas {
    let mut c = planks(Rgb(166, 118, 58), Rgb(112, 74, 34), 461);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(74, 48, 22).opaque());
    c.hline(0, 15, 5, Rgb(56, 36, 16).opaque());
    c.hline(1, 14, 6, Rgb(192, 142, 76).opaque());
    c
}

fn chest_front() -> Canvas {
    let mut c = chest_side();
    // Iron/silver clasp latch over lid seam.
    c.fill_rect(6, 4, 4, 4, Rgb(176, 180, 186).opaque());
    c.stroke_rect(6, 4, 4, 4, Rgb(78, 82, 88).opaque());
    c.set_rgb(7, 5, Rgb(232, 236, 240));
    c.set_rgb(7, 6, Rgb(44, 44, 48));
    c.set_rgb(8, 6, Rgb(44, 44, 48));
    c
}

fn furnace_top() -> Canvas {
    let mut c = Canvas::noise(Rgb(132, 134, 138), 8, 470);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(78, 80, 84).opaque());
    c.stroke_rect(2, 2, 12, 12, Rgb(96, 98, 102).opaque());
    c.bevel(1, 12, -12);
    c
}

fn furnace_side() -> Canvas {
    let mut c = cobblestone();
    c.hline(0, 15, 0, Rgb(86, 88, 92).opaque());
    c.hline(0, 15, 8, Rgb(78, 80, 84).opaque());
    c.hline(0, 15, 15, Rgb(72, 74, 78).opaque());
    c
}

fn furnace_front() -> Canvas {
    let mut c = furnace_side();
    // Upper arched cooking chamber.
    c.fill_rect(3, 2, 10, 5, Rgb(30, 30, 34).opaque());
    c.set_rgb(3, 2, Rgb(82, 84, 88));
    c.set_rgb(12, 2, Rgb(82, 84, 88));
    c.stroke_rect(2, 1, 12, 7, Rgb(76, 78, 82).opaque());
    // Lower fuel chamber.
    c.fill_rect(3, 10, 10, 4, Rgb(26, 26, 30).opaque());
    c.stroke_rect(2, 9, 12, 6, Rgb(74, 76, 80).opaque());
    c.hline(4, 11, 13, Rgb(56, 46, 44).opaque());
    c
}

fn enchanting_table_top() -> Canvas {
    let mut c = obsidian();
    // Crimson velvet cloth with gold border and cyan diamond corners.
    c.fill_rect(1, 1, 14, 14, Rgb(148, 28, 38).opaque());
    c.stroke_rect(1, 1, 14, 14, Rgb(218, 178, 62).opaque());
    c.stroke_rect(3, 3, 10, 10, Rgb(114, 20, 28).opaque());
    // Subtle center rune motif.
    c.stroke_rect(5, 5, 6, 6, Rgb(192, 152, 54).opaque());
    for &(dx, dy) in &[(0, 0), (14, 0), (0, 14), (14, 14)] {
        c.fill_rect(dx, dy, 2, 2, Rgb(78, 228, 232).opaque());
        c.set_rgb(dx, dy, Rgb(168, 250, 252));
    }
    c
}

fn enchanting_table_side() -> Canvas {
    let mut c = obsidian();
    // Draped crimson velvet overhang + diamond trim corners.
    c.fill_rect(0, 0, SIZE, 4, Rgb(142, 26, 36).opaque());
    c.hline(0, 15, 4, Rgb(214, 174, 58).opaque());
    c.fill_rect(0, 0, 2, 3, Rgb(78, 228, 232).opaque());
    c.fill_rect(14, 0, 2, 3, Rgb(78, 228, 232).opaque());
    // Carved rune dots on obsidian base.
    for &rx in &[4usize, 7, 8, 11] {
        c.set_rgb(rx, 9, Rgb(98, 68, 152));
    }
    c
}

fn anvil_top() -> Canvas {
    let mut c = Canvas::noise(Rgb(74, 76, 80), 6, 490);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(44, 46, 50).opaque());
    c.fill_rect(2, 3, 12, 10, Rgb(102, 106, 112).opaque());
    c.bevel(2, 18, -16);
    c.fill_rect(4, 5, 8, 6, Rgb(122, 126, 132).opaque());
    c
}

fn anvil_base() -> Canvas {
    let mut c = Canvas::noise(Rgb(58, 60, 64), 6, 491);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(36, 38, 42).opaque());
    c.bevel(1, 10, -10);
    c
}

fn anvil_side() -> Canvas {
    let mut c = Canvas::noise(Rgb(54, 56, 62), 5, 492);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(34, 36, 40).opaque());
    // Solid forged-iron anvil silhouette embossed onto the dark steel block.
    let mask: [&str; SIZE] = [
        "................",
        "................",
        ".LLLLLLLLLLLLLL.",
        ".MMMMMMMMMMMMMM.",
        "..DDDDDDDDDDDD..",
        "....DDDDDDDD....",
        ".....MMMMMM.....",
        ".....MMMMMM.....",
        ".....DDDDDD.....",
        "....MMMMMMMM....",
        "...MMMMMMMMMM...",
        "..LLLLLLLLLLLL..",
        "..MMMMMMMMMMMM..",
        "..DDDDDDDDDDDD..",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'L' => Some(Rgb(138, 142, 148).opaque()),
        b'M' => Some(Rgb(96, 100, 106).opaque()),
        b'D' => Some(Rgb(68, 72, 78).opaque()),
        _ => None,
    });
    c
}

fn brewing_stand_top() -> Canvas {
    let mut c = cobblestone();
    c.stroke_rect(1, 1, 14, 14, Rgb(86, 88, 92).opaque());
    // Golden blaze rod cap & 3 iron bottle cradles on top of the stone block.
    c.fill_rect(6, 6, 4, 4, Rgb(238, 182, 44).opaque());
    c.set_rgb(7, 7, Rgb(255, 236, 126));
    for &(bx, by) in &[(3, 3), (11, 3), (7, 11)] {
        c.fill_rect(bx, by, 2, 2, Rgb(176, 82, 184).opaque());
    }
    c
}

fn brewing_stand_side() -> Canvas {
    // Solid stone/cobblestone backing with a crisp brewing stand emblem painted onto the face.
    let mut c = cobblestone();
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(78, 80, 84).opaque());
    let mask: [&str; SIZE] = [
        "................",
        ".......YY.......",
        ".......YO.......",
        "....II.YO.II....",
        "...I..IYOI..I...",
        "...I...YO...I...",
        "..GGG..YO..BBB..",
        "..GMG..YO..BCB..",
        "..GMG..YO..BCB..",
        "..GGG..YO..BBB..",
        ".......YO.......",
        ".....SSYOSS.....",
        "....SSSSSSSS....",
        "...DDDDDDDDDD...",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'Y' => Some(Rgb(250, 212, 64).opaque()),
        b'O' => Some(Rgb(218, 118, 28).opaque()),
        b'I' => Some(Rgb(166, 172, 178).opaque()),
        b'G' => Some(Rgb(202, 228, 236).opaque()),
        b'M' => Some(Rgb(206, 62, 168).opaque()),
        b'B' => Some(Rgb(202, 228, 236).opaque()),
        b'C' => Some(Rgb(58, 188, 222).opaque()),
        b'S' => Some(Rgb(102, 106, 112).opaque()),
        b'D' => Some(Rgb(66, 68, 74).opaque()),
        _ => None,
    });
    c
}

fn blast_furnace_top() -> Canvas {
    let mut c = smooth_stone();
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(62, 64, 68).opaque());
    c.hline(0, 15, 8, Rgb(74, 76, 80).opaque());
    c.vline(8, 0, 15, Rgb(74, 76, 80).opaque());
    c
}

fn blast_furnace_side() -> Canvas {
    let mut c = smooth_stone();
    c.fill_rect(0, 0, SIZE, 8, Rgb(86, 88, 94).opaque());
    c.hline(0, 15, 8, Rgb(48, 50, 54).opaque());
    c.stroke_rect(0, 0, SIZE, 8, Rgb(56, 58, 62).opaque());
    // Rivets across upper iron band.
    for &rx in &[2usize, 6, 9, 13] {
        c.set_rgb(rx, 2, Rgb(142, 146, 152));
        c.set_rgb(rx, 6, Rgb(142, 146, 152));
    }
    c
}

fn blast_furnace_front() -> Canvas {
    let mut c = blast_furnace_side();
    c.fill_rect(2, 9, 12, 6, Rgb(26, 26, 30).opaque());
    c.stroke_rect(1, 8, 14, 7, Rgb(58, 60, 66).opaque());
    // Vertical iron grate bars over dark smelter hearth.
    for &gx in &[4usize, 7, 10, 12] {
        c.vline(gx, 9, 14, Rgb(92, 96, 102).opaque());
    }
    c.hline(3, 12, 13, Rgb(118, 48, 28).opaque());
    c
}

fn smoker_top() -> Canvas {
    let mut c = log_side(Rgb(82, 58, 36), Rgb(62, 42, 24), 520);
    c.fill_rect(3, 3, 10, 10, Rgb(96, 98, 102).opaque());
    c.stroke_rect(3, 3, 10, 10, Rgb(54, 56, 60).opaque());
    c.fill_rect(5, 5, 6, 6, Rgb(34, 34, 38).opaque());
    c
}

fn smoker_side() -> Canvas {
    let mut c = cobblestone();
    // Wooden corner posts & top/bottom log trim.
    c.fill_rect(0, 0, SIZE, 3, Rgb(86, 60, 36).opaque());
    c.fill_rect(0, 13, SIZE, 3, Rgb(76, 52, 30).opaque());
    c.fill_rect(0, 0, 2, SIZE, Rgb(76, 52, 30).opaque());
    c.fill_rect(14, 0, 2, SIZE, Rgb(76, 52, 30).opaque());
    c.hline(2, 13, 3, Rgb(52, 36, 22).opaque());
    c.hline(2, 13, 12, Rgb(52, 36, 22).opaque());
    c
}

fn smoker_front() -> Canvas {
    let mut c = smoker_side();
    c.fill_rect(3, 4, 10, 8, Rgb(32, 30, 30).opaque());
    c.stroke_rect(3, 4, 10, 8, Rgb(68, 70, 74).opaque());
    c.hline(4, 11, 10, Rgb(96, 62, 38).opaque());
    c
}

fn cartography_table_top() -> Canvas {
    let mut c = planks(SPRUCE_PLANK_RGB, SPRUCE_SEAM_RGB, 530);
    // Pinned parchment map with green continent, blue ocean, and red X.
    c.fill_rect(2, 2, 12, 12, Rgb(224, 206, 158).opaque());
    c.stroke_rect(2, 2, 12, 12, Rgb(146, 124, 82).opaque());
    c.fill_rect(3, 3, 5, 4, Rgb(106, 158, 78).opaque());
    c.fill_rect(8, 7, 5, 5, Rgb(86, 138, 188).opaque());
    c.fill_rect(4, 8, 3, 4, Rgb(118, 168, 86).opaque());
    for &(rx, ry) in &[(10, 4), (12, 4), (11, 5), (10, 6), (12, 6)] {
        c.set_rgb(rx, ry, Rgb(192, 46, 38));
    }
    c
}

fn cartography_table_side1() -> Canvas {
    let mut c = planks(SPRUCE_PLANK_RGB, SPRUCE_SEAM_RGB, 531);
    c.fill_rect(0, 0, SIZE, 3, Rgb(86, 58, 34).opaque());
    // Hanging parchment scroll & brass compass.
    c.fill_rect(3, 5, 5, 7, Rgb(222, 204, 154).opaque());
    c.stroke_rect(3, 5, 5, 7, Rgb(134, 112, 74).opaque());
    c.fill_rect(10, 6, 4, 4, Rgb(198, 166, 72).opaque());
    c.fill_rect(11, 7, 2, 2, Rgb(232, 232, 224).opaque());
    c.set_rgb(11, 7, Rgb(196, 42, 36));
    c
}

fn cartography_table_side2() -> Canvas {
    let mut c = planks(SPRUCE_PLANK_RGB, SPRUCE_SEAM_RGB, 532);
    c.fill_rect(0, 0, SIZE, 3, Rgb(86, 58, 34).opaque());
    // Rolled paper tubes in shelf cubby.
    c.fill_rect(2, 5, 12, 6, Rgb(62, 42, 24).opaque());
    for &tx in &[4usize, 7, 10] {
        c.fill_rect(tx, 6, 2, 4, Rgb(226, 212, 172).opaque());
    }
    c
}

fn cartography_table_side3() -> Canvas {
    let mut c = planks(SPRUCE_PLANK_RGB, SPRUCE_SEAM_RGB, 533);
    c.fill_rect(0, 0, SIZE, 3, Rgb(86, 58, 34).opaque());
    c.stroke_rect(2, 5, 12, 9, Rgb(68, 46, 26).opaque());
    c
}

fn fletching_table_top() -> Canvas {
    let mut c = planks(BIRCH_PLANK_RGB, BIRCH_SEAM_RGB, 540);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(138, 122, 82).opaque());
    // Crisp target concentric inlay on top.
    c.stroke_rect(3, 3, 10, 10, Rgb(178, 52, 44).opaque());
    c.stroke_rect(5, 5, 6, 6, Rgb(234, 226, 206).opaque());
    c.fill_rect(7, 7, 2, 2, Rgb(186, 46, 38).opaque());
    c
}

fn fletching_table_front() -> Canvas {
    let mut c = planks(BIRCH_PLANK_RGB, BIRCH_SEAM_RGB, 541);
    c.fill_rect(0, 0, SIZE, 3, Rgb(156, 138, 94).opaque());
    // Target plaque with arrow.
    c.fill_rect(4, 5, 8, 8, Rgb(234, 226, 206).opaque());
    c.stroke_rect(4, 5, 8, 8, Rgb(178, 52, 44).opaque());
    c.fill_rect(7, 8, 2, 2, Rgb(186, 46, 38).opaque());
    c
}

fn fletching_table_side() -> Canvas {
    let mut c = planks(BIRCH_PLANK_RGB, BIRCH_SEAM_RGB, 542);
    c.fill_rect(0, 0, SIZE, 3, Rgb(156, 138, 94).opaque());
    // Two diagonal feathered arrows hanging on the pale birch side.
    for i in 0..7 {
        c.set_rgb(3 + i, 12 - i, Rgb(118, 82, 46));
        c.set_rgb(6 + i, 12 - i, Rgb(118, 82, 46));
    }
    c.set_rgb(10, 5, Rgb(176, 182, 188));
    c.set_rgb(13, 5, Rgb(176, 182, 188));
    c.set_rgb(3, 12, Rgb(236, 234, 228));
    c.set_rgb(6, 12, Rgb(236, 234, 228));
    c
}

fn grindstone_top() -> Canvas {
    let mut c = smooth_stone();
    c.fill_rect(0, 0, 3, SIZE, Rgb(138, 98, 58).opaque());
    c.fill_rect(13, 0, 3, SIZE, Rgb(138, 98, 58).opaque());
    c.fill_rect(4, 2, 8, 12, Rgb(118, 120, 124).opaque());
    c.bevel(4, 16, -16);
    c
}

fn grindstone_side() -> Canvas {
    let mut c = smooth_stone();
    // Wooden A-frame leg & circular stone grinding wheel embossed onto the block.
    c.fill_rect(0, 12, SIZE, 4, Rgb(126, 88, 50).opaque());
    c.fill_rect(3, 4, 10, 10, Rgb(114, 116, 122).opaque());
    c.stroke_rect(3, 4, 10, 10, Rgb(76, 78, 84).opaque());
    c.fill_rect(7, 8, 2, 2, Rgb(118, 82, 46).opaque());
    c
}

fn lectern_top() -> Canvas {
    let mut c = planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 560);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(106, 72, 38).opaque());
    // Open cream book pages with crimson bookmark.
    c.fill_rect(2, 3, 12, 10, Rgb(234, 224, 198).opaque());
    c.stroke_rect(2, 3, 12, 10, Rgb(124, 68, 36).opaque());
    c.vline(7, 3, 12, Rgb(168, 152, 124).opaque());
    c.vline(8, 3, 12, Rgb(186, 44, 40).opaque());
    for &ly in &[5usize, 7, 9, 11] {
        c.hline(4, 6, ly, Rgb(126, 116, 102).opaque());
        c.hline(10, 12, ly, Rgb(126, 116, 102).opaque());
    }
    c
}

fn lectern_front() -> Canvas {
    let mut c = planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 561);
    c.fill_rect(0, 0, SIZE, 3, Rgb(134, 94, 52).opaque());
    c.fill_rect(3, 4, 10, 9, Rgb(118, 82, 44).opaque());
    c.stroke_rect(4, 5, 8, 7, Rgb(168, 128, 78).opaque());
    c.fill_rect(1, 13, 14, 3, Rgb(116, 80, 44).opaque());
    c
}

fn lectern_side() -> Canvas {
    let mut c = planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 562);
    c.fill_rect(0, 0, SIZE, 3, Rgb(134, 94, 52).opaque());
    c.stroke_rect(2, 4, 12, 10, Rgb(98, 68, 36).opaque());
    c
}

fn loom_top() -> Canvas {
    let mut c = planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 570);
    c.fill_rect(2, 2, 12, 12, Rgb(76, 52, 32).opaque());
    for x in (3..13).step_by(2) {
        c.vline(x, 2, 13, Rgb(228, 222, 206).opaque());
    }
    c.hline(2, 13, 7, Rgb(178, 52, 46).opaque());
    c.hline(2, 13, 8, Rgb(56, 98, 168).opaque());
    c
}

fn loom_front() -> Canvas {
    let mut c = planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 571);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(102, 70, 38).opaque());
    c.fill_rect(2, 2, 12, 10, Rgb(62, 44, 28).opaque());
    for x in (3..13).step_by(2) {
        c.vline(x, 2, 11, Rgb(224, 218, 202).opaque());
    }
    c.fill_rect(2, 8, 12, 4, Rgb(176, 52, 48).opaque());
    c.hline(2, 13, 10, Rgb(228, 194, 86).opaque());
    c
}

fn loom_side() -> Canvas {
    let mut c = planks(OAK_PLANK_RGB, OAK_SEAM_RGB, 572);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(102, 70, 38).opaque());
    c.hline(0, 15, 4, Rgb(92, 62, 34).opaque());
    c.hline(0, 15, 11, Rgb(92, 62, 34).opaque());
    c
}

fn smithing_table_top() -> Canvas {
    let mut c = Canvas::noise(Rgb(66, 68, 76), 6, 581);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(42, 44, 50).opaque());
    c.bevel(1, 14, -14);
    // Embossed smithing hammer silhouette.
    c.fill_rect(4, 4, 6, 3, Rgb(118, 122, 132).opaque());
    c.fill_rect(6, 7, 2, 5, Rgb(102, 74, 48).opaque());
    c
}

fn smithing_table_front() -> Canvas {
    let mut c = planks(Rgb(88, 46, 44), Rgb(58, 28, 28), 582);
    c.fill_rect(0, 0, SIZE, 4, Rgb(62, 64, 72).opaque());
    c.hline(0, 15, 4, Rgb(42, 44, 50).opaque());
    // Hanging forged hammer and tongs.
    c.fill_rect(3, 6, 4, 2, Rgb(164, 170, 178).opaque());
    c.vline(4, 8, 13, Rgb(124, 86, 52).opaque());
    c.vline(10, 6, 12, Rgb(146, 152, 160).opaque());
    c.vline(12, 6, 12, Rgb(146, 152, 160).opaque());
    c.hline(10, 12, 8, Rgb(146, 152, 160).opaque());
    c
}

fn smithing_table_side() -> Canvas {
    let mut c = planks(Rgb(84, 44, 42), Rgb(54, 26, 26), 583);
    c.fill_rect(0, 0, SIZE, 4, Rgb(62, 64, 72).opaque());
    c.hline(0, 15, 4, Rgb(42, 44, 50).opaque());
    c.stroke_rect(2, 6, 12, 8, Rgb(54, 26, 26).opaque());
    c
}

fn stonecutter_top() -> Canvas {
    let mut c = smooth_stone();
    // Dark blade slot & gleaming circular saw teeth along center.
    c.fill_rect(2, 7, 12, 2, Rgb(36, 38, 42).opaque());
    for x in 3..13 {
        let col = if x % 2 == 0 {
            Rgb(216, 222, 228)
        } else {
            Rgb(154, 160, 168)
        };
        c.set_rgb(x, 7, col);
    }
    c
}

fn stonecutter_side() -> Canvas {
    let mut c = stone_base();
    c.fill_rect(0, 0, SIZE, 5, Rgb(168, 170, 174).opaque());
    c.hline(0, 15, 5, Rgb(86, 88, 92).opaque());
    // Sawblade crescent peaking in upper center on solid stone backing.
    c.fill_rect(5, 1, 6, 4, Rgb(186, 192, 198).opaque());
    c.set_rgb(5, 1, Rgb(168, 170, 174));
    c.set_rgb(10, 1, Rgb(168, 170, 174));
    c.fill_rect(7, 3, 2, 2, Rgb(92, 96, 102).opaque());
    c.fill_rect(4, 9, 8, 5, Rgb(94, 96, 100).opaque());
    c
}

fn barrel_top() -> Canvas {
    let mut c = planks(Rgb(146, 106, 64), Rgb(94, 66, 38), 600);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(76, 52, 28).opaque());
    c.stroke_rect(2, 2, 12, 12, Rgb(68, 46, 26).opaque());
    // Recessed dark handle notch.
    c.fill_rect(6, 5, 4, 2, Rgb(44, 30, 18).opaque());
    c
}

fn barrel_bottom() -> Canvas {
    let mut c = planks(Rgb(138, 98, 58), Rgb(88, 62, 34), 601);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(72, 48, 26).opaque());
    c
}

fn barrel_side() -> Canvas {
    let mut rng = Rng::new(602);
    let mut c = Canvas::new(Rgb(144, 104, 62).opaque());
    for y in 0..SIZE {
        for x in 0..SIZE {
            let col = if x % 4 == 0 {
                Rgb(92, 64, 36)
            } else {
                Rgb(144, 104, 62)
            };
            c.set_rgb(x, y, col.shift(rng.range_i16(-7, 7)));
        }
    }
    // Two forged dark iron hoops.
    for &hy in &[3usize, 12usize] {
        c.hline(0, 15, hy, Rgb(68, 70, 76).opaque());
        c.hline(0, 15, hy + 1, Rgb(46, 48, 54).opaque());
    }
    c
}

fn composter_top() -> Canvas {
    let mut c = Canvas::noise(Rgb(74, 52, 32), 12, 611);
    // Wooden rim around rich dark compost interior.
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(148, 104, 58).opaque());
    c.stroke_rect(1, 1, 14, 14, Rgb(116, 78, 42).opaque());
    c.set_rgb(5, 6, Rgb(92, 124, 52));
    c.set_rgb(10, 9, Rgb(114, 146, 62));
    c
}

fn composter_side() -> Canvas {
    let mut c = barrel_side();
    // Wooden hoops instead of iron for a rustic composter.
    for &hy in &[3usize, 12usize] {
        c.hline(0, 15, hy, Rgb(102, 70, 38).opaque());
        c.hline(0, 15, hy + 1, Rgb(74, 48, 24).opaque());
    }
    c
}

fn cauldron_top() -> Canvas {
    let mut c = Canvas::noise(Rgb(46, 48, 54), 5, 620);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(86, 90, 98).opaque());
    c.stroke_rect(1, 1, 14, 14, Rgb(64, 68, 74).opaque());
    c.fill_rect(3, 3, 10, 10, Rgb(34, 36, 42).opaque());
    c
}

fn cauldron_bottom() -> Canvas {
    let mut c = Canvas::noise(Rgb(56, 58, 64), 6, 621);
    c.stroke_rect(0, 0, SIZE, SIZE, Rgb(38, 40, 46).opaque());
    c
}

fn cauldron_side() -> Canvas {
    let mut c = Canvas::noise(Rgb(64, 68, 74), 6, 622);
    c.hline(0, 15, 0, Rgb(96, 100, 108).opaque());
    c.hline(0, 15, 1, Rgb(82, 86, 94).opaque());
    c.hline(0, 15, 2, Rgb(44, 46, 52).opaque());
    c.hline(0, 15, 13, Rgb(44, 46, 52).opaque());
    // Rivets along cast-iron rim and subtle shadow between cauldron feet.
    for &rx in &[2usize, 6, 9, 13] {
        c.set_rgb(rx, 4, Rgb(106, 110, 118));
    }
    c.fill_rect(5, 14, 6, 2, Rgb(36, 38, 44).opaque());
    c
}
