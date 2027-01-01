use crate::canvas::{Canvas, Rgb, SIZE};

#[derive(Clone, Copy)]
struct TierPalette {
    outline: Rgb,
    dark: Rgb,
    mid: Rgb,
    light: Rgb,
    accent: Rgb,
}

const WOOD_PAL: TierPalette = TierPalette {
    outline: Rgb(68, 44, 22),
    dark: Rgb(118, 82, 44),
    mid: Rgb(164, 122, 72),
    light: Rgb(196, 154, 98),
    accent: Rgb(212, 174, 118),
};

const STONE_PAL: TierPalette = TierPalette {
    outline: Rgb(56, 58, 62),
    dark: Rgb(104, 106, 112),
    mid: Rgb(146, 148, 154),
    light: Rgb(186, 188, 194),
    accent: Rgb(206, 208, 214),
};

const LEATHER_PAL: TierPalette = TierPalette {
    outline: Rgb(68, 36, 18),
    dark: Rgb(118, 62, 32),
    mid: Rgb(162, 92, 48),
    light: Rgb(196, 124, 72),
    accent: Rgb(216, 152, 96),
};

const COPPER_PAL: TierPalette = TierPalette {
    outline: Rgb(86, 38, 22),
    dark: Rgb(148, 72, 44),
    mid: Rgb(206, 114, 72),
    light: Rgb(242, 158, 114),
    accent: Rgb(106, 188, 156),
};

const IRON_PAL: TierPalette = TierPalette {
    outline: Rgb(64, 68, 76),
    dark: Rgb(138, 144, 154),
    mid: Rgb(198, 204, 212),
    light: Rgb(236, 240, 246),
    accent: Rgb(252, 254, 255),
};

const GOLD_PAL: TierPalette = TierPalette {
    outline: Rgb(108, 68, 12),
    dark: Rgb(186, 132, 20),
    mid: Rgb(242, 200, 48),
    light: Rgb(255, 236, 116),
    accent: Rgb(255, 250, 188),
};

const DIAMOND_PAL: TierPalette = TierPalette {
    outline: Rgb(18, 78, 88),
    dark: Rgb(34, 168, 182),
    mid: Rgb(76, 226, 232),
    light: Rgb(156, 248, 252),
    accent: Rgb(232, 255, 255),
};

/// Dispatches food, crop items, 30 tiered tools/weapons, 20 armor pieces, and 5 utility tools.
pub fn generate(filename: &str) -> Option<Canvas> {
    if let Some(stem) = filename.strip_suffix(".png") {
        if let Some(canvas) = try_tiered_equipment(stem) {
            return Some(canvas);
        }
    }

    let canvas = match filename {
        "wheat_seeds.png" => wheat_seeds(),
        "wheat.png" => wheat_item(),
        "bread.png" => bread(),
        "carrot.png" => carrot(false),
        "golden_carrot.png" => carrot(true),
        "potato.png" => potato(PotatoKind::Raw),
        "baked_potato.png" => potato(PotatoKind::Baked),
        "poisonous_potato.png" => potato(PotatoKind::Poisonous),
        "apple.png" => apple(),

        "shears.png" => shears(),
        "flint_and_steel.png" => flint_and_steel(),
        "bucket.png" => bucket(BucketFill::Empty),
        "water_bucket.png" => bucket(BucketFill::Water),
        "lava_bucket.png" => bucket(BucketFill::Lava),
        _ => return None,
    };
    Some(canvas)
}

fn try_tiered_equipment(stem: &str) -> Option<Canvas> {
    let (tier, kind) = stem.split_once('_')?;
    let pal = match tier {
        "wooden" => WOOD_PAL,
        "stone" => STONE_PAL,
        "leather" => LEATHER_PAL,
        "copper" => COPPER_PAL,
        "iron" => IRON_PAL,
        "golden" => GOLD_PAL,
        "diamond" => DIAMOND_PAL,
        _ => return None,
    };
    let canvas = match kind {
        "sword" => tool_sprite(&SWORD_MASK, pal),
        "pickaxe" => tool_sprite(&PICKAXE_MASK, pal),
        "axe" => tool_sprite(&AXE_MASK, pal),
        "shovel" => tool_sprite(&SHOVEL_MASK, pal),
        "hoe" => tool_sprite(&HOE_MASK, pal),
        "helmet" => armor_sprite(&HELMET_MASK, pal),
        "chestplate" => armor_sprite(&CHESTPLATE_MASK, pal),
        "leggings" => armor_sprite(&LEGGINGS_MASK, pal),
        "boots" => armor_sprite(&BOOTS_MASK, pal),
        _ => return None,
    };
    Some(canvas)
}

const SWORD_MASK: [&str; SIZE] = [
    "................",
    "............OO..",
    "...........OAAO.",
    "..........OALMO.",
    ".........OALMO..",
    "........OALMO...",
    ".......OALMO....",
    "...OO.OALMO.....",
    "...ODLALMO......",
    "....ODLMO.......",
    "....SSDD........",
    "...SWSDDO.......",
    "..SWS..OO.......",
    ".OGS............",
    "..O.............",
    "................",
];

const PICKAXE_MASK: [&str; SIZE] = [
    "................",
    "......OOOOOO....",
    "....OOALLLMMO...",
    "...OALMMMDDMMO..",
    "...OOD....OMMO..",
    ".........OSMMO..",
    "........OS.OMO..",
    ".......OS..OMO..",
    "......OS....O...",
    ".....OS.........",
    "....OS..........",
    "...OS...........",
    "..OS............",
    "..O.............",
    "................",
    "................",
];

const AXE_MASK: [&str; SIZE] = [
    "................",
    ".......OOOO.....",
    "......OALLMO....",
    ".....OALMMMO....",
    ".....OAMMMDO....",
    "......OMMSSO....",
    ".......OSS......",
    ".......OS.......",
    "......OS........",
    ".....OS.........",
    "....OS..........",
    "...OS...........",
    "..OS............",
    "..O.............",
    "................",
    "................",
];

const SHOVEL_MASK: [&str; SIZE] = [
    "................",
    "..........OOO...",
    ".........OALMO..",
    "........OALMMO..",
    "........OLMMDO..",
    "........OMMDO...",
    ".......OSOO.....",
    "......OS........",
    ".....OS.........",
    "....OS..........",
    "...OS...........",
    "..OS............",
    "..O.............",
    "................",
    "................",
    "................",
];

const HOE_MASK: [&str; SIZE] = [
    "................",
    ".....OOOOOO.....",
    "....OALLLMMO....",
    "....ODDDMMMO....",
    ".........OSO....",
    "........OS......",
    ".......OS.......",
    "......OS........",
    ".....OS.........",
    "....OS..........",
    "...OS...........",
    "..OS............",
    "..O.............",
    "................",
    "................",
    "................",
];

const HELMET_MASK: [&str; SIZE] = [
    "................",
    "................",
    ".....OOOOOO.....",
    "...OOALLLMMOO...",
    "..OALMMMMMMMDO..",
    "..OLMMMMMMMMDO..",
    "..OMMDDDDDDMDO..",
    "..OMDOOOOOODMO..",
    "..OMDO....ODMO..",
    "..ODDO....ODDO..",
    "...OO......OO...",
    "................",
    "................",
    "................",
    "................",
    "................",
];

const CHESTPLATE_MASK: [&str; SIZE] = [
    "................",
    "..OOO......OOO..",
    ".OALMO....OMMDO.",
    ".OLMMOOOOOOMMDO.",
    ".OMMALLLLLMMMDO.",
    ".OMMMLMMMMMMMDO.",
    "..OOMMMMMMMMOO..",
    "...OMMLMMMMDO...",
    "...OMMMMMMMDO...",
    "...OMMMMMMDDO...",
    "...OMMDDDDMDO...",
    "...ODDDDDDDDO...",
    "....OOOOOOOO....",
    "................",
    "................",
    "................",
];

const LEGGINGS_MASK: [&str; SIZE] = [
    "................",
    "...OOOOOOOOOO...",
    "...OALLLLLMMO...",
    "...OLMMMMMMDO...",
    "...OMMD..DMDO...",
    "...OMDO..ODMO...",
    "...OMDO..ODMO...",
    "...OMDO..ODMO...",
    "...OMDO..ODMO...",
    "...OMDO..ODMO...",
    "...ODDO..ODDO...",
    "...ODDO..ODDO...",
    "....OO....OO....",
    "................",
    "................",
    "................",
];

const BOOTS_MASK: [&str; SIZE] = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "...OOO....OOO...",
    "...OLMO..OLMO...",
    "...OMDO..OMDO...",
    "...OMDO..OMDO...",
    "..OAMDO..OAMDO..",
    ".OALMDO..OALMDO.",
    ".ODDDDO..ODDDDO.",
    "..OOOO....OOOO..",
    "................",
    "................",
    "................",
];

fn tool_sprite(mask: &[&str; SIZE], pal: TierPalette) -> Canvas {
    let mut c = Canvas::transparent();
    c.stamp(mask, |ch| match ch {
        b'O' => Some(pal.outline.opaque()),
        b'D' => Some(pal.dark.opaque()),
        b'M' => Some(pal.mid.opaque()),
        b'L' => Some(pal.light.opaque()),
        b'A' => Some(pal.accent.opaque()),
        b'S' => Some(Rgb(126, 86, 46).opaque()),
        b'W' => Some(Rgb(168, 122, 70).opaque()),
        b'G' => Some(pal.dark.opaque()),
        _ => None,
    });
    c
}

fn armor_sprite(mask: &[&str; SIZE], pal: TierPalette) -> Canvas {
    let mut c = Canvas::transparent();
    c.stamp(mask, |ch| match ch {
        b'O' => Some(pal.outline.opaque()),
        b'D' => Some(pal.dark.opaque()),
        b'M' => Some(pal.mid.opaque()),
        b'L' => Some(pal.light.opaque()),
        b'A' => Some(pal.accent.opaque()),
        _ => None,
    });
    c
}

fn wheat_seeds() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        "......OO........",
        ".....OGLO..OO...",
        ".....ODGO.OGLO..",
        "......OO..ODGO..",
        "...OO......OO...",
        "..OGLO..OO......",
        "..ODGO.OGLO.....",
        "...OO..ODGO.....",
        "........OO......",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(54, 78, 28).opaque()),
        b'L' => Some(Rgb(168, 212, 86).opaque()),
        b'G' => Some(Rgb(118, 166, 54).opaque()),
        b'D' => Some(Rgb(82, 122, 36).opaque()),
        _ => None,
    });
    c
}

fn wheat_item() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "..........OO....",
        ".........OYYO...",
        "........OYWYYO..",
        ".......OYWYYO...",
        "......OYWYYO....",
        ".....OYWYYO.....",
        "....OGWWYO......",
        "....OGGGO.......",
        "...ORRRRO.......",
        "...OGGGO........",
        "..OGDGO.........",
        "..OGDO..........",
        "..OOO...........",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(112, 86, 26).opaque()),
        b'Y' => Some(Rgb(236, 204, 78).opaque()),
        b'W' => Some(Rgb(252, 232, 132).opaque()),
        b'G' => Some(Rgb(186, 152, 48).opaque()),
        b'D' => Some(Rgb(142, 112, 36).opaque()),
        b'R' => Some(Rgb(176, 54, 42).opaque()),
        _ => None,
    });
    c
}

fn bread() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        ".......OOOOO....",
        ".....OOHHLLMO...",
        "....OHLLMDLLMO..",
        "...OHLMDLLMDDMO.",
        "..OLLMLLMDMMDO..",
        "..OMMMMMMMMDDO..",
        "..ODMMMMMMDDDO..",
        "...ODDDDDDDDO...",
        "....OOOOOOOO....",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(88, 52, 20).opaque()),
        b'H' => Some(Rgb(242, 198, 116).opaque()),
        b'L' => Some(Rgb(218, 162, 78).opaque()),
        b'M' => Some(Rgb(184, 122, 48).opaque()),
        b'D' => Some(Rgb(138, 84, 30).opaque()),
        _ => None,
    });
    c
}

fn carrot(golden: bool) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "...........GG...",
        "..........GLLG..",
        ".........GGGD...",
        "........OOOO....",
        ".......OHLLMO...",
        "......OHLMMMO...",
        ".....OHLMMDO....",
        "....OHLMMDO.....",
        "...OHLMMDO......",
        "...OMMMDO.......",
        "..OMMDO.........",
        "..OMDO..........",
        "..OO............",
        "................",
        "................",
    ];
    let (outline, hi, light, mid, dark, leaf, leaf_hi) = if golden {
        (
            Rgb(118, 76, 12),
            Rgb(255, 248, 172),
            Rgb(252, 224, 88),
            Rgb(236, 186, 36),
            Rgb(178, 122, 16),
            Rgb(142, 198, 58),
            Rgb(218, 242, 118),
        )
    } else {
        (
            Rgb(118, 50, 14),
            Rgb(255, 188, 98),
            Rgb(246, 146, 46),
            Rgb(226, 108, 26),
            Rgb(176, 74, 18),
            Rgb(64, 148, 46),
            Rgb(118, 196, 72),
        )
    };
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(outline.opaque()),
        b'H' => Some(hi.opaque()),
        b'L' => Some(light.opaque()),
        b'M' => Some(mid.opaque()),
        b'D' => Some(dark.opaque()),
        b'G' => Some(leaf.opaque()),
        _ => Some(leaf_hi.opaque()),
    });
    c
}

enum PotatoKind {
    Raw,
    Baked,
    Poisonous,
}

fn potato(kind: PotatoKind) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        "......OOOOO.....",
        "....OOHLLMMO....",
        "...OHLLSSMMMO...",
        "..OHLMMSSMMMDO..",
        "..OMMMMMMMMMDO..",
        "..OMMSSSSMMDDO..",
        "...OMMMMMMDDO...",
        "....ODDDDDDO....",
        ".....OOOOOO.....",
        "................",
        "................",
        "................",
        "................",
    ];
    let (o, h, l, m, d, s) = match kind {
        PotatoKind::Raw => (
            Rgb(96, 68, 34),
            Rgb(228, 192, 126),
            Rgb(206, 166, 98),
            Rgb(182, 138, 74),
            Rgb(138, 98, 48),
            Rgb(146, 108, 56),
        ),
        PotatoKind::Baked => (
            Rgb(78, 44, 18),
            Rgb(198, 134, 62),
            Rgb(166, 104, 44),
            Rgb(138, 82, 34),
            Rgb(104, 58, 22),
            Rgb(252, 232, 126),
        ),
        PotatoKind::Poisonous => (
            Rgb(58, 74, 28),
            Rgb(168, 184, 88),
            Rgb(144, 158, 74),
            Rgb(126, 134, 66),
            Rgb(88, 102, 42),
            Rgb(84, 146, 48),
        ),
    };
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(o.opaque()),
        b'H' => Some(h.opaque()),
        b'L' => Some(l.opaque()),
        b'M' => Some(m.opaque()),
        b'D' => Some(d.opaque()),
        b'S' => Some(s.opaque()),
        _ => None,
    });
    c
}

fn apple() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "........TT......",
        ".......TGG......",
        ".....OOOTOOO....",
        "....ORRWWRRRO...",
        "...ORWWRRRRRDO..",
        "...ORRRRRRRRDO..",
        "...ORRRRRRRRDO..",
        "...ORRRRRRRDDO..",
        "...ORRRRRRRDDO..",
        "....ORRRRRDDO...",
        ".....ODDDDDO....",
        "......OO.OO.....",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(96, 16, 16).opaque()),
        b'W' => Some(Rgb(255, 196, 188).opaque()),
        b'R' => Some(Rgb(218, 38, 34).opaque()),
        b'D' => Some(Rgb(156, 20, 22).opaque()),
        b'T' => Some(Rgb(106, 68, 34).opaque()),
        b'G' => Some(Rgb(84, 168, 52).opaque()),
        _ => None,
    });
    c
}

fn shears() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        ".........OOO....",
        "........OALLO...",
        ".......OALMMO...",
        "......OALMMO....",
        "....OOALMMO.....",
        "...OALMRMOO.....",
        "...OMMRMMO......",
        "..OOMMOO.OO.....",
        "..O..O..O..O....",
        "..O..O..O..O....",
        "...OO....OO.....",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(62, 66, 74).opaque()),
        b'A' => Some(Rgb(242, 246, 252).opaque()),
        b'L' => Some(Rgb(206, 212, 220).opaque()),
        b'M' => Some(Rgb(148, 154, 164).opaque()),
        b'R' => Some(Rgb(192, 46, 40).opaque()),
        _ => None,
    });
    c
}

fn flint_and_steel() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        ".....OOOOO......",
        "....OALLLMO.....",
        "...OALOOOMMO....",
        "...OMO...OMO....",
        "...OMO...OO.....",
        "...OMO....FF....",
        "....OM...FKKF...",
        "....OO..FKKKDF..",
        "........FKKDDF..",
        ".........FDDDF..",
        "..........FFF...",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(58, 62, 70).opaque()),
        b'A' => Some(Rgb(242, 246, 252).opaque()),
        b'L' => Some(Rgb(198, 204, 212).opaque()),
        b'M' => Some(Rgb(138, 144, 154).opaque()),
        b'F' => Some(Rgb(26, 26, 30).opaque()),
        b'K' => Some(Rgb(84, 86, 94).opaque()),
        b'D' => Some(Rgb(48, 50, 56).opaque()),
        _ => None,
    });
    c
}

enum BucketFill {
    Empty,
    Water,
    Lava,
}

fn bucket(fill: BucketFill) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "....OOOOOOOO....",
        "...OALLLLLMMO...",
        "..OAFGGGGGGFMO..",
        "..OAFGGHHGGFMO..",
        "..OOMMFFFFMMOO..",
        "...OLMMMMMMDO...",
        "...OLMMMMMMDO...",
        "...OMMMMMMDDO...",
        "....OMMMMMDO....",
        "....OMMMMMDO....",
        ".....ODDDDO.....",
        "......OOOO......",
        "................",
        "................",
    ];
    let (rim_fill, mid_fill, hi_fill) = match fill {
        BucketFill::Empty => (Rgb(84, 88, 96), Rgb(56, 58, 66), Rgb(72, 76, 84)),
        BucketFill::Water => (Rgb(44, 108, 218), Rgb(62, 138, 242), Rgb(146, 208, 255)),
        BucketFill::Lava => (Rgb(226, 76, 18), Rgb(248, 146, 26), Rgb(255, 232, 92)),
    };
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(62, 66, 74).opaque()),
        b'A' => Some(Rgb(244, 248, 252).opaque()),
        b'L' => Some(Rgb(208, 214, 222).opaque()),
        b'M' => Some(Rgb(166, 172, 182).opaque()),
        b'D' => Some(Rgb(118, 124, 134).opaque()),
        b'F' => Some(rim_fill.opaque()),
        b'G' => Some(mid_fill.opaque()),
        b'H' => Some(hi_fill.opaque()),
        _ => None,
    });
    c
}
