use std::path::Path;

use super::*;
use crate::{
    BLOCK_BIRCH_PLANKS, BLOCK_CRAFTING_TABLE, BLOCK_DIRT, BLOCK_GLASS, BLOCK_OAK_LOG,
    BLOCK_OAK_PLANKS, BLOCK_SAND, BLOCK_STONE, BlockRegistry,
};

fn test_recipes() -> RecipeRegistry {
    let planks_tag = Ingredient::AnyOf(vec![
        ItemKind::Block(BLOCK_OAK_PLANKS),
        ItemKind::Block(BLOCK_BIRCH_PLANKS),
    ]);
    RecipeRegistry::from_recipes(vec![
        // Positionless shapeless: 1 oak_log -> 4 oak_planks
        Recipe {
            id: "oak_planks".into(),
            pattern: RecipePattern::Shapeless(vec![Ingredient::Exact(ItemKind::Block(
                BLOCK_OAK_LOG,
            ))]),
            output: SlotStack {
                kind: ItemKind::Block(BLOCK_OAK_PLANKS),
                count: 4,
                flags: 0,
                extra: None,
            },
        },
        // Multi-ingredient shapeless with overlapping tag + exact item
        Recipe {
            id: "mixed_tag".into(),
            pattern: RecipePattern::Shapeless(vec![
                planks_tag.clone(),
                Ingredient::Exact(ItemKind::Block(BLOCK_OAK_PLANKS)),
            ]),
            output: SlotStack {
                kind: ItemKind::Block(BLOCK_GLASS),
                count: 1,
                flags: 0,
                extra: None,
            },
        },
        // Shaped 2x2 using tag -> crafting_table
        Recipe {
            id: "crafting_table".into(),
            pattern: RecipePattern::Shaped(ShapedPattern {
                width: 2,
                height: 2,
                cells: vec![
                    Some(planks_tag.clone()),
                    Some(planks_tag.clone()),
                    Some(planks_tag.clone()),
                    Some(planks_tag),
                ],
                mirror: true,
            }),
            output: SlotStack {
                kind: ItemKind::Block(BLOCK_CRAFTING_TABLE),
                count: 1,
                flags: 0,
                extra: None,
            },
        },
        // Asymmetric 2x2 shaped (mirrored)
        Recipe {
            id: "asym_mirror".into(),
            pattern: RecipePattern::Shaped(ShapedPattern {
                width: 2,
                height: 2,
                cells: vec![
                    Some(Ingredient::Exact(ItemKind::Block(BLOCK_STONE))),
                    Some(Ingredient::Exact(ItemKind::Block(BLOCK_SAND))),
                    None,
                    Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                ],
                mirror: true,
            }),
            output: SlotStack {
                kind: ItemKind::Block(BLOCK_SAND),
                count: 2,
                flags: 0,
                extra: None,
            },
        },
        // 3x1 shaped (requires 3x3 table)
        Recipe {
            id: "three_wide".into(),
            pattern: RecipePattern::Shaped(ShapedPattern {
                width: 3,
                height: 1,
                cells: vec![
                    Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                    Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                    Some(Ingredient::Exact(ItemKind::Block(BLOCK_DIRT))),
                ],
                mirror: true,
            }),
            output: SlotStack {
                kind: ItemKind::Block(BLOCK_STONE),
                count: 3,
                flags: 0,
                extra: None,
            },
        },
    ])
}

#[test]
fn shapeless_matches_any_position_and_overlapping_tags() {
    let recipes = test_recipes();
    // Single oak log in bottom-right of 3x3
    let mut slots = [None; 9];
    slots[8] = Some(SlotStack {
        kind: ItemKind::Block(BLOCK_OAK_LOG),
        count: 2,
        flags: 0,
        extra: None,
    });
    let matched = recipes.match_grid(3, 3, &slots).expect("should match");
    assert_eq!(matched.id, "oak_planks");
    assert_eq!(matched.output.count, 4);

    // Overlapping tag + exact: oak_planks placed before birch_planks
    let mut tag_slots = [None; 4];
    tag_slots[0] = Some(SlotStack {
        kind: ItemKind::Block(BLOCK_OAK_PLANKS),
        count: 1,
        flags: 0,
        extra: None,
    });
    tag_slots[3] = Some(SlotStack {
        kind: ItemKind::Block(BLOCK_BIRCH_PLANKS),
        count: 1,
        flags: 0,
        extra: None,
    });
    let matched = recipes.match_grid(2, 2, &tag_slots).expect("should match");
    assert_eq!(matched.id, "mixed_tag");
}

#[test]
fn shaped_translates_across_3x3_and_mirrors_horizontally() {
    let recipes = test_recipes();
    // 2x2 crafting table placed in bottom-right corner of 3x3
    let mut slots = [None; 9];
    for idx in [4, 5, 7, 8] {
        slots[idx] = Some(SlotStack {
            kind: ItemKind::Block(BLOCK_BIRCH_PLANKS),
            count: 1,
            flags: 0,
            extra: None,
        });
    }
    assert_eq!(
        recipes.match_grid(3, 3, &slots).map(|r| r.id.as_str()),
        Some("crafting_table")
    );

    // Mirrored asymmetric pattern in 2x2: [SAND, STONE / DIRT, None]
    let mirrored = [
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_SAND),
            count: 1,
            flags: 0,
            extra: None,
        }),
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_STONE),
            count: 1,
            flags: 0,
            extra: None,
        }),
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_DIRT),
            count: 1,
            flags: 0,
            extra: None,
        }),
        None,
    ];
    assert_eq!(
        recipes.match_grid(2, 2, &mirrored).map(|r| r.id.as_str()),
        Some("asym_mirror")
    );

    // 3-wide recipe only matches in 3x3
    let mut row3 = [None; 9];
    row3[6] = Some(SlotStack {
        kind: ItemKind::Block(BLOCK_DIRT),
        count: 1,
        flags: 0,
        extra: None,
    });
    row3[7] = row3[6];
    row3[8] = row3[6];
    assert_eq!(
        recipes.match_grid(3, 3, &row3).map(|r| r.id.as_str()),
        Some("three_wide")
    );
}

#[test]
fn shift_craft_respects_inventory_capacity_and_never_dupes() {
    let recipes = test_recipes();
    let items = ItemRegistry::empty();
    let mut inv = PlayerInventory::new();
    // Fill all 36 slots except slot 0 (which has room for only 6 oak_planks).
    for i in 1..INVENTORY_SLOTS {
        inv.set_slot(
            i,
            Some(SlotStack {
                kind: ItemKind::Block(BLOCK_STONE),
                count: 64,
                flags: 0,
                extra: None,
            }),
        );
    }
    inv.set_slot(
        0,
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_OAK_PLANKS),
            count: 58,
            flags: 0,
            extra: None,
        }),
    );

    let mut grid = CraftingGrid::new_2x2();
    grid.slots[0] = Some(SlotStack {
        kind: ItemKind::Block(BLOCK_OAK_LOG),
        count: 5,
        flags: 0,
        extra: None,
    });
    grid.recompute_output(&recipes);
    assert_eq!(grid.output().map(|s| s.count), Some(4));

    // Only 1 craft (4 planks -> 62) can fit; 2nd craft needs 4 more (66 > 64) so must stop.
    let res = grid.click_output_slot(
        SlotClickAction::ShiftLeft,
        &mut inv,
        GameMode::Survival,
        &items,
        &recipes,
    );
    assert!(res.crafting_changed && res.inventory_changed);
    assert_eq!(inv.slot(0).map(|s| s.count), Some(62));
    assert_eq!(grid.slot(0).map(|s| s.count), Some(4));
}

#[test]
fn drag_distribute_even_split_across_2x2_crafts_table() {
    let recipes = test_recipes();
    let items = ItemRegistry::empty();
    let mut inv = PlayerInventory::new();
    let mut grid = CraftingGrid::new_2x2();

    // 10 planks split across all 4 slots -> 2 per slot, 2 left on cursor, crafting_table output.
    inv.set_cursor(Some(SlotStack {
        kind: ItemKind::Block(BLOCK_OAK_PLANKS),
        count: 10,
        flags: 0,
        extra: None,
    }));
    let targets = [
        ContainerSlot::CraftingInput(0),
        ContainerSlot::CraftingInput(1),
        ContainerSlot::CraftingInput(2),
        ContainerSlot::CraftingInput(3),
        // Duplicate target must be ignored.
        ContainerSlot::CraftingInput(1),
    ];
    let res = grid.apply_drag_distribute(
        DragDistributeMode::EvenSplit,
        &targets,
        &mut inv,
        GameMode::Survival,
        &items,
        &recipes,
    );
    assert!(res.crafting_changed && res.inventory_changed);
    for i in 0..4 {
        assert_eq!(grid.slot(i).map(|s| s.count), Some(2));
    }
    assert_eq!(inv.cursor().map(|s| s.count), Some(2));
    assert_eq!(
        grid.output(),
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_CRAFTING_TABLE),
            count: 1,
            flags: 0,
            extra: None,
        })
    );
}

#[test]
fn drag_distribute_single_each_conserves_items_and_skips_ineligible() {
    let recipes = test_recipes();
    let items = ItemRegistry::empty();
    let mut inv = PlayerInventory::new();
    let mut grid = CraftingGrid::new_2x2();

    // Slot 0 has an incompatible block (stone); slot 1 is nearly full (63 planks).
    inv.set_slot(
        0,
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_STONE),
            count: 12,
            flags: 0,
            extra: None,
        }),
    );
    inv.set_slot(
        1,
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_OAK_PLANKS),
            count: 63,
            flags: 0,
            extra: None,
        }),
    );
    inv.set_cursor(Some(SlotStack {
        kind: ItemKind::Block(BLOCK_OAK_PLANKS),
        count: 4,
        flags: 0,
        extra: None,
    }));

    let targets = [
        ContainerSlot::Inventory(0),
        ContainerSlot::Inventory(1),
        ContainerSlot::CraftingInput(0),
        ContainerSlot::CraftingInput(1),
    ];
    let res = grid.apply_drag_distribute(
        DragDistributeMode::SingleEach,
        &targets,
        &mut inv,
        GameMode::Survival,
        &items,
        &recipes,
    );
    assert!(res.crafting_changed && res.inventory_changed);
    // Stone slot untouched; slot 1 topped to 64; 2 crafting slots got 1 each; 1 left on cursor.
    assert_eq!(
        inv.slot(0).map(|s| s.kind),
        Some(ItemKind::Block(BLOCK_STONE))
    );
    assert_eq!(inv.slot(1).map(|s| s.count), Some(64));
    assert_eq!(grid.slot(0).map(|s| s.count), Some(1));
    assert_eq!(grid.slot(1).map(|s| s.count), Some(1));
    assert_eq!(inv.cursor().map(|s| s.count), Some(1));
}

#[test]
fn assets_recipes_json_loads_and_matches_core_progression() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let blocks = BlockRegistry::load_from_file(root.join(crate::BLOCKS_JSON_PATH));
    let items = ItemRegistry::load_from_file(root.join(crate::ITEMS_JSON_PATH));
    let recipes = RecipeRegistry::load_from_dir(root.join(RECIPES_DIR_PATH), &blocks, &items);

    let stick = ItemKind::Item(items.id_by_name("stick").unwrap());
    let iron_ingot = ItemKind::Item(items.id_by_name("iron_ingot").unwrap());
    let iron_pickaxe = ItemKind::Item(items.id_by_name("iron_pickaxe").unwrap());
    let iron_helmet = ItemKind::Item(items.id_by_name("iron_helmet").unwrap());
    let cobble = ItemKind::Block(blocks.id_by_name("cobblestone").unwrap());
    let furnace = ItemKind::Block(blocks.id_by_name("furnace").unwrap());
    let s = |kind| Some(SlotStack { kind, count: 1, flags: 0, extra: None });

    // 3x3 iron pickaxe
    let pick_grid = [
        s(iron_ingot),
        s(iron_ingot),
        s(iron_ingot),
        None,
        s(stick),
        None,
        None,
        s(stick),
        None,
    ];
    assert_eq!(
        recipes.match_grid(3, 3, &pick_grid).map(|r| r.output.kind),
        Some(iron_pickaxe)
    );

    // 3x2 iron helmet inside 3x3
    let helmet_grid = [
        s(iron_ingot),
        s(iron_ingot),
        s(iron_ingot),
        s(iron_ingot),
        None,
        s(iron_ingot),
        None,
        None,
        None,
    ];
    assert_eq!(
        recipes
            .match_grid(3, 3, &helmet_grid)
            .map(|r| r.output.kind),
        Some(iron_helmet)
    );

    // 3x3 cobblestone ring -> furnace
    let furnace_grid = [
        s(cobble),
        s(cobble),
        s(cobble),
        s(cobble),
        None,
        s(cobble),
        s(cobble),
        s(cobble),
        s(cobble),
    ];
    assert_eq!(
        recipes
            .match_grid(3, 3, &furnace_grid)
            .map(|r| r.output.kind),
        Some(furnace)
    );
}
