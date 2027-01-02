use super::*;
use crate::{BLOCK_STONE, GameMode};

fn load_items() -> ItemRegistry {
    ItemRegistry::new()
}

#[test]
fn slot_stack_durability_wear_and_breaking() {
    assert_eq!(std::mem::size_of::<SlotStack>(), 8);
    let items = load_items();
    let mut pools = crate::WorldColdPools::new();
    let gold_pick = ItemKind::Item(items.id_by_name("golden_pickaxe").unwrap());
    let stack = SlotStack::new(gold_pick, 1).unwrap();

    assert_eq!(stack.extra, None);
    assert_eq!(pools.durability.len(), 0);
    assert_eq!(stack.damage(&pools), 0);
    assert!(!stack.is_damaged());
    assert_eq!(stack.durability_fraction(&pools, &items), Some(1.0));

    let half = stack.apply_wear(&mut pools, 16, &items).unwrap();
    assert!(half.is_damaged());
    assert_eq!(pools.durability.len(), 1);
    assert_eq!(half.damage(&pools), 16);
    let frac = half.durability_fraction(&pools, &items).unwrap();
    assert!((frac - 0.5).abs() < 1e-6);

    let almost_broken = half.apply_wear(&mut pools, 15, &items).unwrap();
    assert_eq!(almost_broken.damage(&pools), 31);
    assert!(almost_broken.apply_wear(&mut pools, 1, &items).is_none());
    // Breaking frees the cold-pool durability handle automatically.
    assert_eq!(pools.durability.len(), 0);

    // Non-durable items remain undamaged, unallocated, and never break on wear.
    let stone = SlotStack::new(ItemKind::Block(BLOCK_STONE), 8).unwrap();
    assert_eq!(stone.durability_fraction(&pools, &items), None);
    assert_eq!(stone.apply_wear(&mut pools, 10, &items), Some(stone));
    assert_eq!(pools.durability.len(), 0);
}

#[test]
fn damaged_items_do_not_stack_with_differently_damaged_items() {
    let items = load_items();
    let mut pools = crate::WorldColdPools::new();
    let iron_pick = ItemKind::Item(items.id_by_name("iron_pickaxe").unwrap());
    let coal = ItemKind::Item(items.id_by_name("coal").unwrap());

    let fresh_pick = SlotStack::new(iron_pick, 1).unwrap();
    let worn_pick = SlotStack::with_damage(&mut pools, iron_pick, 1, 25).unwrap();
    let heavier_worn_pick = SlotStack::with_damage(&mut pools, iron_pick, 1, 100).unwrap();

    assert!(!fresh_pick.can_stack_with(&worn_pick));
    assert!(!worn_pick.can_stack_with(&heavier_worn_pick));

    // Left-clicking a worn pickaxe onto a fresh pickaxe swaps them while preserving handle.
    let mut inv = PlayerInventory::new();
    inv.set_slot(0, Some(fresh_pick));
    inv.set_cursor(Some(worn_pick));
    let (changed, _) = inv.click_slot(0, SlotClickAction::Left, GameMode::Survival, &items);
    assert!(changed);
    assert_eq!(inv.slot(0), Some(worn_pick));
    assert_eq!(inv.cursor(), Some(fresh_pick));

    // Returning a damaged cursor item to inventory keeps its cold-pool handle intact.
    inv.set_cursor(Some(heavier_worn_pick));
    let (overflow, _, returned) = inv.return_cursor_to_inventory(&items);
    assert!(returned);
    assert!(overflow.is_none());
    assert_eq!(inv.slot(1), Some(heavier_worn_pick));

    // Even for stackable items, undamaged inserts do not merge into a damaged stack.
    let mut inv2 = PlayerInventory::new();
    let damaged_coal = SlotStack::with_damage(&mut pools, coal, 4, 2).unwrap();
    inv2.set_slot(0, Some(damaged_coal));
    let (leftover, _) = inv2.insert_stack(coal, 3, &items);
    assert_eq!(leftover, 0);
    assert_eq!(inv2.slot(0), Some(damaged_coal));
    assert_eq!(inv2.slot(1), SlotStack::new(coal, 3));
}
