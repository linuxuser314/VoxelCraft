use super::*;
use crate::{BLOCK_COBBLESTONE, BLOCK_STONE, BlockRegistry, ContainerSlot, DragDistributeMode};
use std::path::Path;

const ITEM_COAL: ItemKind = ItemKind::Item(1);
const ITEM_RAW_IRON: ItemKind = ItemKind::Item(2);
const ITEM_IRON_INGOT: ItemKind = ItemKind::Item(9);
const ITEM_BUCKET: ItemKind = ItemKind::Item(91);
const ITEM_LAVA_BUCKET: ItemKind = ItemKind::Item(93);

fn test_smelting() -> SmeltingTable {
    SmeltingTable::from_entries(
        [
            (
                ITEM_RAW_IRON,
                SmeltRecipe {
                    output: SlotStack {
                        kind: ITEM_IRON_INGOT,
                        count: 1,
                        flags: 0,
                        extra: None,
                    },
                    cook_ticks: 200,
                    xp: 2,
                },
            ),
            (
                ItemKind::Block(BLOCK_COBBLESTONE),
                SmeltRecipe {
                    output: SlotStack {
                        kind: ItemKind::Block(BLOCK_STONE),
                        count: 1,
                        flags: 0,
                        extra: None,
                    },
                    cook_ticks: 200,
                    xp: 1,
                },
            ),
        ],
        [(ITEM_COAL, 1600), (ITEM_LAVA_BUCKET, 20_000)],
        Some(ITEM_LAVA_BUCKET),
        Some(ITEM_BUCKET),
    )
}

#[test]
fn chest_shift_and_drag_conserve_items() {
    let items = ItemRegistry::empty();
    let smelting = test_smelting();
    let mut inv = PlayerInventory::new();
    let mut chest = ContainerData::new(ContainerKind::Chest);

    inv.set_slot(
        0,
        Some(SlotStack {
            kind: ItemKind::Block(BLOCK_COBBLESTONE),
            count: 12,
            flags: 0,
            extra: None,
        }),
    );

    let (moved, res) =
        chest.quick_insert_from_player(0, &mut inv, GameMode::Survival, &items, &smelting);
    assert!(moved && res.container_changed && res.inventory_changed);
    assert_eq!(inv.slot(0), None);
    assert_eq!(chest.slot(0).map(|s| s.count), Some(12));

    // Drag-split 10 cobblestone across chest slots 1, 2, 3 -> 3 each, 1 left on cursor.
    inv.set_cursor(Some(SlotStack {
        kind: ItemKind::Block(BLOCK_COBBLESTONE),
        count: 10,
        flags: 0,
        extra: None,
    }));
    let res = chest.apply_drag_distribute(
        DragDistributeMode::EvenSplit,
        &[
            ContainerSlot::Container(1),
            ContainerSlot::Container(2),
            ContainerSlot::Container(3),
        ],
        &mut inv,
        GameMode::Survival,
        &items,
        &smelting,
    );
    assert!(res.container_changed && res.inventory_changed);
    assert_eq!(chest.slot(1).map(|s| s.count), Some(3));
    assert_eq!(chest.slot(2).map(|s| s.count), Some(3));
    assert_eq!(chest.slot(3).map(|s| s.count), Some(3));
    assert_eq!(inv.cursor().map(|s| s.count), Some(1));
}

#[test]
fn furnace_smelts_consumes_fuel_and_awards_xp_on_take() {
    let items = ItemRegistry::empty();
    let smelting = test_smelting();
    let mut inv = PlayerInventory::new();
    let mut furnace = ContainerData::new(ContainerKind::Furnace);

    inv.set_slot(
        0,
        Some(SlotStack {
            kind: ITEM_RAW_IRON,
            count: 2,
            flags: 0,
            extra: None,
        }),
    );
    inv.set_slot(
        1,
        Some(SlotStack {
            kind: ITEM_COAL,
            count: 1,
            flags: 0,
            extra: None,
        }),
    );

    let (m1, _) =
        furnace.quick_insert_from_player(0, &mut inv, GameMode::Survival, &items, &smelting);
    let (m2, _) =
        furnace.quick_insert_from_player(1, &mut inv, GameMode::Survival, &items, &smelting);
    assert!(m1 && m2);

    // Run 400 ticks (2 full smelts at 200 ticks each).
    for _ in 0..400 {
        furnace.tick_one(&smelting, &items);
    }

    assert_eq!(furnace.slot(FURNACE_SLOT_INPUT), None);
    assert_eq!(furnace.slot(FURNACE_SLOT_FUEL), None);
    assert_eq!(
        furnace.slot(FURNACE_SLOT_OUTPUT),
        Some(SlotStack {
            kind: ITEM_IRON_INGOT,
            count: 2,
            flags: 0,
            extra: None,
        })
    );
    assert_eq!(furnace.stored_xp(), 4);

    // Taking the output awards stored XP to the player.
    let res = furnace.click_slot(
        FURNACE_SLOT_OUTPUT as u8,
        SlotClickAction::ShiftLeft,
        &mut inv,
        GameMode::Survival,
        &items,
        &smelting,
    );
    assert!(res.container_changed && res.inventory_changed);
    assert_eq!(furnace.stored_xp(), 0);
    assert_eq!(inv.xp_total(), 4);
    assert_eq!(
        inv.slot(0),
        Some(SlotStack {
            kind: ITEM_IRON_INGOT,
            count: 2,
            flags: 0,
            extra: None,
        })
    );
}

#[test]
fn furnace_lava_bucket_returns_empty_bucket_and_blocks_invalid_slots() {
    let items = ItemRegistry::empty();
    let smelting = test_smelting();
    let mut inv = PlayerInventory::new();
    let mut furnace = ContainerData::new(ContainerKind::Furnace);

    // Non-fuel rejected from fuel slot.
    inv.set_cursor(Some(SlotStack {
        kind: ITEM_RAW_IRON,
        count: 1,
        flags: 0,
        extra: None,
    }));
    let res = furnace.click_slot(
        FURNACE_SLOT_FUEL as u8,
        SlotClickAction::Left,
        &mut inv,
        GameMode::Survival,
        &items,
        &smelting,
    );
    assert!(!res.container_changed);

    // Output slot rejects placement.
    let res = furnace.click_slot(
        FURNACE_SLOT_OUTPUT as u8,
        SlotClickAction::Left,
        &mut inv,
        GameMode::Survival,
        &items,
        &smelting,
    );
    assert!(!res.container_changed);

    // Place raw iron into input and lava bucket into fuel.
    furnace.click_slot(
        FURNACE_SLOT_INPUT as u8,
        SlotClickAction::Left,
        &mut inv,
        GameMode::Survival,
        &items,
        &smelting,
    );
    inv.set_cursor(Some(SlotStack {
        kind: ITEM_LAVA_BUCKET,
        count: 1,
        flags: 0,
        extra: None,
    }));
    furnace.click_slot(
        FURNACE_SLOT_FUEL as u8,
        SlotClickAction::Left,
        &mut inv,
        GameMode::Survival,
        &items,
        &smelting,
    );

    furnace.tick_one(&smelting, &items);
    assert_eq!(
        furnace.slot(FURNACE_SLOT_FUEL),
        Some(SlotStack {
            kind: ITEM_BUCKET,
            count: 1,
            flags: 0,
            extra: None,
        })
    );
}

#[test]
fn transient_container_returns_items_on_clear() {
    let items = ItemRegistry::empty();
    let smelting = test_smelting();
    let mut inv = PlayerInventory::new();
    let mut table = ContainerData::new(ContainerKind::EnchantingTable);

    inv.set_cursor(Some(SlotStack {
        kind: ItemKind::Block(BLOCK_COBBLESTONE),
        count: 5,
        flags: 0,
        extra: None,
    }));
    table.click_slot(
        ENCHANT_SLOT_TARGET as u8,
        SlotClickAction::Left,
        &mut inv,
        GameMode::Survival,
        &items,
        &smelting,
    );
    assert_eq!(table.slot(ENCHANT_SLOT_TARGET).map(|s| s.count), Some(5));

    let (overflow, deltas, changed) = table.clear_into_inventory(&mut inv, &items);
    assert!(overflow.is_empty() && !deltas.is_empty() && changed);
    assert_eq!(table.slot(ENCHANT_SLOT_TARGET), None);
    assert_eq!(inv.slot(0).map(|s| s.count), Some(5));
}

#[test]
fn assets_smelting_json_loads_cleanly() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let blocks = BlockRegistry::load_from_file(root.join(crate::BLOCKS_JSON_PATH));
    let items = ItemRegistry::load_from_file(root.join(crate::ITEMS_JSON_PATH));
    let smelting = SmeltingTable::load_from_file(root.join(SMELTING_JSON_PATH), &blocks, &items);

    let raw_iron = ItemKind::Item(items.id_by_name("raw_iron").unwrap());
    let iron_ingot = ItemKind::Item(items.id_by_name("iron_ingot").unwrap());
    let lava_bucket = ItemKind::Item(items.id_by_name("lava_bucket").unwrap());
    let bucket = ItemKind::Item(items.id_by_name("bucket").unwrap());
    let oak_log = ItemKind::Block(blocks.id_by_name("oak_log").unwrap());
    let charcoal = ItemKind::Item(items.id_by_name("charcoal").unwrap());

    assert_eq!(
        smelting.recipe(raw_iron).map(|r| r.output.kind),
        Some(iron_ingot)
    );
    assert_eq!(
        smelting.recipe(oak_log).map(|r| r.output.kind),
        Some(charcoal)
    );
    assert_eq!(smelting.fuel_ticks(lava_bucket), 20_000);
    assert_eq!(smelting.fuel_remainder(lava_bucket), Some(bucket));
    assert!(smelting.lapis_lazuli().is_some());
    assert!(smelting.blaze_powder().is_some());
}
