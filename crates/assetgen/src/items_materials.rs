use crate::canvas::{Canvas, Rgb, SIZE};

/// Dispatches raw ores, gems, ingots, nuggets, refined alchemy items, and stationery sprites.
pub fn generate(filename: &str) -> Option<Canvas> {
    let canvas = match filename {
        // Upgraded raw ore & mineral sprites (fixes original placeholder/flat ore items).
        "coal.png" => coal_chunk(Rgb(36, 36, 42), Rgb(62, 64, 72), Rgb(18, 18, 22)),
        "charcoal.png" => coal_chunk(Rgb(52, 44, 38), Rgb(82, 70, 58), Rgb(26, 22, 18)),
        "raw_iron.png" => raw_ore_cluster(
            Rgb(198, 162, 134),
            Rgb(236, 212, 188),
            Rgb(136, 108, 88),
            Rgb(106, 102, 104),
            None,
        ),
        "raw_gold.png" => raw_ore_cluster(
            Rgb(242, 192, 44),
            Rgb(255, 240, 136),
            Rgb(186, 124, 18),
            Rgb(118, 82, 24),
            None,
        ),
        "raw_copper.png" => raw_ore_cluster(
            Rgb(212, 114, 68),
            Rgb(246, 162, 116),
            Rgb(148, 72, 40),
            Rgb(104, 64, 48),
            Some(Rgb(86, 188, 152)),
        ),
        "diamond.png" => diamond(),
        "redstone.png" => dust_pile(Rgb(212, 26, 20), Rgb(255, 92, 68), Rgb(134, 12, 10)),
        "lapis_lazuli.png" => lapis_lazuli(),
        "emerald.png" => emerald(),

        // Ingots & nuggets.
        "iron_ingot.png" => ingot(Rgb(216, 220, 226), Rgb(248, 250, 252), Rgb(142, 148, 156)),
        "gold_ingot.png" => ingot(Rgb(244, 202, 52), Rgb(255, 242, 138), Rgb(178, 124, 18)),
        "copper_ingot.png" => ingot(Rgb(208, 116, 74), Rgb(244, 166, 126), Rgb(138, 68, 42)),
        "brick.png" => ingot(Rgb(176, 86, 62), Rgb(212, 118, 88), Rgb(118, 52, 38)),
        "iron_nugget.png" => nugget(Rgb(208, 212, 218), Rgb(244, 248, 252), Rgb(128, 134, 142)),
        "gold_nugget.png" => nugget(Rgb(240, 196, 46), Rgb(255, 238, 132), Rgb(172, 118, 18)),
        "copper_nugget.png" => nugget(Rgb(204, 112, 70), Rgb(242, 162, 122), Rgb(134, 66, 38)),

        // Refined & alchemy materials.
        "stick.png" => stick(),
        "flint.png" => flint(),
        "clay_ball.png" => clay_ball(),
        "blaze_rod.png" => blaze_rod(),
        "blaze_powder.png" => dust_pile(Rgb(242, 132, 24), Rgb(255, 226, 88), Rgb(176, 62, 12)),
        "glass_bottle.png" => glass_bottle(),

        // Books, paper & workstation crafting materials.
        "paper.png" => paper(),
        "leather.png" => leather(),
        "book.png" => book(false),
        "book_and_quill.png" => book(true),
        "feather.png" => feather(),
        "ink_sac.png" => ink_sac(),
        "string.png" => string_item(),
        _ => return None,
    };
    Some(canvas)
}

fn coal_chunk(mid: Rgb, hi: Rgb, dark: Rgb) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "......OOOO......",
        "....OOHHMHOO....",
        "...OHHHMMMMOO...",
        "..OHHMMMMMMDOO..",
        "..OHMMMDMMMMDO..",
        "..OMMMDMMMMDDO..",
        "..OMMMMMMMMDDO..",
        "..ODMMMDMMMDDO..",
        "...ODMMMMMDDO...",
        "....ODDDDDDO....",
        ".....OOOOOO.....",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(dark.shift(-10).opaque()),
        b'D' => Some(dark.opaque()),
        b'M' => Some(mid.opaque()),
        b'H' => Some(hi.opaque()),
        _ => None,
    });
    c
}

/// Chunky, recognizable raw ore cluster with metallic glints and stone matrix crevices.
fn raw_ore_cluster(mid: Rgb, hi: Rgb, shadow: Rgb, rock: Rgb, accent: Option<Rgb>) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "......OOOO......",
        "....OOHMMHOO....",
        "...OHHMMSSMMO...",
        "..OHHMRRHHMMMO..",
        "..OMMRRHHMMAAO..",
        "..OSMMMHMMMSAO..",
        "..ORSMMMMMSSMO..",
        "..ORRSMMMMSRO...",
        "...OORSSSSROO...",
        "....OORRRROO....",
        "......OOOO......",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(rock.shift(-36).opaque()),
        b'R' => Some(rock.opaque()),
        b'S' => Some(shadow.opaque()),
        b'M' => Some(mid.opaque()),
        b'H' => Some(hi.opaque()),
        b'A' => Some(accent.unwrap_or(hi).opaque()),
        _ => None,
    });
    c
}

fn diamond() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        ".....OOOOOO.....",
        "...OOWWLLLLOO...",
        "..OWWLLCCCCMOO..",
        "..OWLCCCCCMMDO..",
        "..OLCCCCCCMMDO..",
        "..OCCCCCCMMMD...",
        "...OCCCMMMMDO...",
        "....OCMMMMDO....",
        ".....OMMMDO.....",
        "......OMDO......",
        ".......OO.......",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(16, 78, 92).opaque()),
        b'W' => Some(Rgb(236, 255, 255).opaque()),
        b'L' => Some(Rgb(148, 248, 250).opaque()),
        b'C' => Some(Rgb(66, 224, 232).opaque()),
        b'M' => Some(Rgb(34, 178, 194).opaque()),
        b'D' => Some(Rgb(22, 126, 146).opaque()),
        _ => None,
    });
    c
}

fn dust_pile(mid: Rgb, hi: Rgb, dark: Rgb) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        ".......OO.......",
        "......OHMO......",
        ".....OHMMMO.....",
        "....OHMMHMDO....",
        "...OHMMMMMMDO...",
        "..OHMMHMMMMDDO..",
        "..OMMMMMMMMDDO..",
        ".ODMMMHMDDDMMDO.",
        "..ODDDDDDDDDDO..",
        "...OOOOOOOOOO...",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(dark.shift(-28).opaque()),
        b'D' => Some(dark.opaque()),
        b'M' => Some(mid.opaque()),
        b'H' => Some(hi.opaque()),
        _ => None,
    });
    c
}

fn lapis_lazuli() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "......OOOO......",
        "....OOLLBBBO....",
        "...OLLBBBBMBO...",
        "..OLLBBGMBBMDO..",
        "..OLBBBBMBBMDO..",
        "..OBBBBMBBMDDO..",
        "..OBBBMBBMMDDO..",
        "...OBBMMMMDDO...",
        "....OBDDDDDO....",
        ".....OOOOOO.....",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(14, 26, 78).opaque()),
        b'L' => Some(Rgb(104, 152, 250).opaque()),
        b'B' => Some(Rgb(42, 86, 206).opaque()),
        b'M' => Some(Rgb(28, 62, 162).opaque()),
        b'D' => Some(Rgb(18, 42, 118).opaque()),
        b'G' => Some(Rgb(234, 212, 112).opaque()),
        _ => None,
    });
    c
}

fn emerald() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "......OOOO......",
        ".....OWLLGO.....",
        "....OWLGGGGMO...",
        "...OWLGGGGGGMO..",
        "...OLGGWGGGGMO..",
        "...OGGGGGGGDMO..",
        "...OGGGGGGGDMO..",
        "...OGGGGGGGDMO..",
        "...OGGGGGGGDMO..",
        "...OOGGGGGDMO...",
        "....OOGGGDMO....",
        ".....OODDDMO....",
        "......OOOO......",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(12, 68, 30).opaque()),
        b'W' => Some(Rgb(216, 255, 224).opaque()),
        b'L' => Some(Rgb(118, 246, 152).opaque()),
        b'G' => Some(Rgb(36, 206, 88).opaque()),
        b'D' => Some(Rgb(22, 152, 62).opaque()),
        b'M' => Some(Rgb(16, 114, 46).opaque()),
        _ => None,
    });
    c
}

fn ingot(mid: Rgb, hi: Rgb, shadow: Rgb) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        ".........OOOO...",
        ".......OOHHHMO..",
        ".....OOHHHMMMSO.",
        "....OHHHMMMMSSO.",
        "...OHHMMMMMSSSO.",
        "..OHMMMMMMSSSO..",
        "..OMMMMMMSSSO...",
        "..OMMMMSSSOO....",
        "..OSSSSSOO......",
        "...OOOOO........",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(shadow.shift(-48).opaque()),
        b'H' => Some(hi.opaque()),
        b'M' => Some(mid.opaque()),
        b'S' => Some(shadow.opaque()),
        _ => None,
    });
    c
}

fn nugget(mid: Rgb, hi: Rgb, shadow: Rgb) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        "................",
        "......OOOO......",
        ".....OHHMO......",
        "....OHMMMSO.....",
        "....OMMMSSO.....",
        "....OMMSSSO.....",
        ".....OSSSO......",
        "......OOO.......",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(shadow.shift(-48).opaque()),
        b'H' => Some(hi.opaque()),
        b'M' => Some(mid.opaque()),
        b'S' => Some(shadow.opaque()),
        _ => None,
    });
    c
}

fn stick() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "............OO..",
        "...........OLO..",
        "..........OLMO..",
        ".........OLMO...",
        "........OLMO....",
        ".......OLMO.....",
        "......OLMO......",
        ".....OLMO.......",
        "....OLMO........",
        "...OLMO.........",
        "..OLMO..........",
        "..OMO...........",
        "..OO............",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(62, 40, 20).opaque()),
        b'L' => Some(Rgb(166, 122, 72).opaque()),
        b'M' => Some(Rgb(118, 82, 44).opaque()),
        _ => None,
    });
    c
}

fn flint() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "........OO......",
        ".......OLMO.....",
        "......OLMMO.....",
        ".....OLMMMDO....",
        "....OLMMMMDO....",
        "...OLMMMMMDDO...",
        "...OMMMMMMDDO...",
        "...ODMMMMDDDO...",
        "....ODDDDDDO....",
        ".....ODDDDO.....",
        "......OOOO......",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(24, 24, 28).opaque()),
        b'L' => Some(Rgb(126, 128, 136).opaque()),
        b'M' => Some(Rgb(78, 80, 88).opaque()),
        b'D' => Some(Rgb(48, 50, 56).opaque()),
        _ => None,
    });
    c
}

fn clay_ball() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "................",
        ".....OOOOOO.....",
        "....OHHMMMMO....",
        "...OHHMMMMMDO...",
        "...OHMMMMMMDO...",
        "...OMMMMMMDDO...",
        "...OMMMMMDDDO...",
        "....ODDDDDDO....",
        ".....OOOOOO.....",
        "................",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(86, 92, 108).opaque()),
        b'H' => Some(Rgb(198, 204, 218).opaque()),
        b'M' => Some(Rgb(162, 168, 184).opaque()),
        b'D' => Some(Rgb(124, 130, 148).opaque()),
        _ => None,
    });
    c
}

fn blaze_rod() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "............OO..",
        "...........OWYO.",
        "..........OWYYO.",
        ".........OWYYO..",
        "........OWYYO...",
        ".......OWYYO....",
        "......OWYYO.....",
        ".....OWYYO......",
        "....OWYYO.......",
        "...OWYYO........",
        "..OWYYO.........",
        "..OYYO..........",
        "..OO............",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(198, 82, 16).opaque()),
        b'Y' => Some(Rgb(248, 186, 36).opaque()),
        b'W' => Some(Rgb(255, 246, 152).opaque()),
        _ => None,
    });
    c
}

fn glass_bottle() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "......OOOO......",
        "......OCCO......",
        ".....OOGGOO.....",
        "......OGGO......",
        ".....OGWWGO.....",
        "....OGW..BGO....",
        "...OGW....BGO...",
        "...OGW....BGO...",
        "...OGW....BGO...",
        "...OGB....BGO...",
        "....OGBBBBGO....",
        ".....OOOOOO.....",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(96, 124, 136).opaque()),
        b'C' => Some(Rgb(154, 108, 62).opaque()),
        b'G' => Some(Rgb(186, 224, 236).opaque()),
        b'W' => Some(Rgb(242, 252, 255).opaque()),
        b'B' => Some(Rgb(152, 196, 212).opaque()),
        _ => None,
    });
    c
}

fn paper() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "......OOOOOO....",
        ".....OWWWWWWO...",
        "....OWWLLLLWWO..",
        "....OWWWWWWWWO..",
        "...OWWLLLLWWWO..",
        "...OWWWWWWWWO...",
        "..OWWLLLLWWWO...",
        "..OWWWWWWWWO....",
        "..OWWSSWWWO.....",
        "...OSSSSOO......",
        "....OOOO........",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(118, 114, 106).opaque()),
        b'W' => Some(Rgb(242, 238, 226).opaque()),
        b'L' => Some(Rgb(206, 200, 186).opaque()),
        b'S' => Some(Rgb(186, 180, 166).opaque()),
        _ => None,
    });
    c
}

fn leather() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "...OOO....OOO...",
        "..OLMMOOOOLLMO..",
        "..OMMMMMMMMMDO..",
        "...OMMMMMMMDO...",
        "...OLMMMMMMDO...",
        "...OMMMMMMDDO...",
        "..OMMMMMMMMDDO..",
        "..OMMMMMMMMDO...",
        "..OOMMM..MMDO...",
        "...OOO....OO....",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(74, 38, 18).opaque()),
        b'L' => Some(Rgb(192, 116, 66).opaque()),
        b'M' => Some(Rgb(156, 84, 42).opaque()),
        b'D' => Some(Rgb(116, 58, 28).opaque()),
        _ => None,
    });
    c
}

fn book(with_quill: bool) -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "......OOOOOO....",
        ".....OBBBBBBO...",
        "....OBLBBBBBBO..",
        "...OBLBBBBBBBO..",
        "..OBLBBBBGGGBO..",
        "..OBBBBBBBBBBO..",
        "..OBBBBBBBBWO...",
        "..OOBBBBBWWWO...",
        "...OOBBWWWWO....",
        "....OOWWWOO.....",
        ".....OOOO.......",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(56, 32, 18).opaque()),
        b'L' => Some(Rgb(166, 108, 62).opaque()),
        b'B' => Some(Rgb(126, 74, 38).opaque()),
        b'G' => Some(Rgb(226, 192, 78).opaque()),
        b'W' => Some(Rgb(236, 228, 206).opaque()),
        _ => None,
    });
    if with_quill {
        let quill: [&str; SIZE] = [
            "................",
            "...........WW...",
            "..........WWSW..",
            ".........WWSS...",
            "........WWS.....",
            ".......WWQ......",
            "......QQ........",
            ".....QK.........",
            "....K...........",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
        ];
        c.stamp(&quill, |ch| match ch {
            b'W' => Some(Rgb(248, 248, 246).opaque()),
            b'S' => Some(Rgb(198, 202, 208).opaque()),
            b'Q' => Some(Rgb(166, 152, 134).opaque()),
            b'K' => Some(Rgb(28, 28, 38).opaque()),
            _ => None,
        });
    }
    c
}

fn feather() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        ".........OOO....",
        "........OWWWO...",
        ".......OWWSSWO..",
        "......OWWWSSWO..",
        ".....OWWWSSWO...",
        "....OWWWSSWO....",
        "....OWWSSWO.....",
        "...OWWSSOO......",
        "...OWQOO........",
        "..OOQO..........",
        "..OQO...........",
        ".OQO............",
        "..O.............",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(118, 122, 128).opaque()),
        b'W' => Some(Rgb(248, 248, 246).opaque()),
        b'S' => Some(Rgb(204, 208, 214).opaque()),
        b'Q' => Some(Rgb(168, 158, 146).opaque()),
        _ => None,
    });
    c
}

fn ink_sac() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "......OOOO......",
        ".....OMMMMO.....",
        "......OOMO......",
        ".....OLLMDO.....",
        "....OLMMMMDO....",
        "...OLMMMMMDDO...",
        "...OMMMMMMDDO...",
        "...OMMMMMDDDO...",
        "....ODDDDDDO....",
        ".....OOOOOO.....",
        "................",
        "................",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(14, 14, 24).opaque()),
        b'L' => Some(Rgb(86, 92, 124).opaque()),
        b'M' => Some(Rgb(38, 40, 58).opaque()),
        b'D' => Some(Rgb(22, 24, 36).opaque()),
        _ => None,
    });
    c
}

fn string_item() -> Canvas {
    let mut c = Canvas::transparent();
    let mask: [&str; SIZE] = [
        "................",
        "................",
        "......OOOO......",
        "....OOWWWWOO....",
        "...OWWSSSSWWO...",
        "...OWO....OWO...",
        "...OWO....OWO...",
        "....OOWWWWO.....",
        "......OOWWO.....",
        ".......OWWO.....",
        "......OWSO......",
        ".....OWSO.......",
        "....OWSO........",
        "....OOO.........",
        "................",
        "................",
    ];
    c.stamp(&mask, |ch| match ch {
        b'O' => Some(Rgb(136, 134, 128).opaque()),
        b'W' => Some(Rgb(242, 240, 234).opaque()),
        b'S' => Some(Rgb(196, 194, 186).opaque()),
        _ => None,
    });
    c
}
