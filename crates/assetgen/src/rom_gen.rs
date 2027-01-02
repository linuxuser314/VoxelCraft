use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

const ATLAS_TILE_SIZE: u32 = 16;
const ATLAS_TILE_BYTES: usize = (ATLAS_TILE_SIZE as usize) * (ATLAS_TILE_SIZE as usize) * 4;

#[derive(Deserialize)]
struct RawBlocksFile {
    blocks: Vec<RawBlock>,
}

#[derive(Deserialize)]
struct RawBlock {
    name: String,
    #[serde(default)]
    hardness: f32,
    #[serde(default)]
    preferred_tool: Option<String>,
    #[serde(default)]
    min_tier: u8,
    #[serde(default = "default_render")]
    render: String,
    #[serde(default)]
    cull_same: Option<bool>,
    #[serde(default)]
    interact: Option<String>,
    #[serde(default)]
    drop: Option<String>,
    #[serde(default)]
    drop_count: Option<u16>,
    #[serde(default)]
    drop_xp: Option<u16>,
    textures: RawTextureEntry,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawTextureEntry {
    Single(String),
    All {
        all: String,
    },
    TopBottomSide {
        top: String,
        bottom: String,
        side: String,
    },
    Unique {
        right: String,
        left: String,
        top: String,
        bottom: String,
        front: String,
        back: String,
    },
}

impl RawTextureEntry {
    /// Returns `[+X, -X, +Y, -Y, +Z, -Z]` matching `BlockRomEntry::face_textures`.
    fn faces(&self) -> [&str; 6] {
        match self {
            Self::Single(f) | Self::All { all: f } => [f, f, f, f, f, f],
            Self::TopBottomSide { top, bottom, side } => [side, side, top, bottom, side, side],
            Self::Unique {
                right,
                left,
                top,
                bottom,
                front,
                back,
            } => [right, left, top, bottom, front, back],
        }
    }
}

#[derive(Deserialize)]
struct RawItemsFile {
    items: Vec<RawItem>,
}

#[derive(Deserialize)]
struct RawItem {
    name: String,
    texture: String,
    #[serde(default = "default_max_stack")]
    max_stack: u8,
    #[serde(default)]
    tool_type: Option<String>,
    #[serde(default)]
    harvest_tier: u8,
    #[serde(default = "default_mining_speed")]
    mining_speed: f32,
    #[serde(default)]
    max_durability: u16,
}

fn default_render() -> String {
    "opaque".to_owned()
}

fn default_max_stack() -> u8 {
    64
}

fn default_mining_speed() -> f32 {
    1.0
}

struct BlockRecord {
    id: u16,
    slug: String,
    hardness: f32,
    preferred_tool: Option<String>,
    min_tier: u8,
    render: String,
    cull_same: bool,
    interact: Option<String>,
    face_textures: [u16; 6],
    drop_rom: Option<u16>,
    drop_count: u16,
    drop_xp: u16,
}

struct ItemRecord {
    id: u16,
    slug: String,
    texture_layer: u16,
    max_stack: u8,
    tool_type: Option<String>,
    harvest_tier: u8,
    mining_speed: f32,
    max_durability: u16,
    places_block: Option<u16>,
}

struct SmeltingRecord {
    input_rom: u16,
    output_rom: u16,
    cook_ticks: u16,
    xp: f32,
    comment: String,
}

pub struct RomModel {
    block_textures: Vec<String>,
    item_textures: Vec<String>,
    blocks: Vec<BlockRecord>,
    items: Vec<ItemRecord>,
    slug_index: Vec<(String, u16)>,
    smelting: Vec<SmeltingRecord>,
}

impl RomModel {
    pub fn load(assets_dir: &Path) -> Result<Self, String> {
        let blocks_raw = fs::read_to_string(assets_dir.join("blocks.json"))
            .map_err(|e| format!("failed to read assets/blocks.json: {e}"))?;
        let blocks_file: RawBlocksFile = serde_json::from_str(&blocks_raw)
            .map_err(|e| format!("failed to parse assets/blocks.json: {e}"))?;

        let items_raw = fs::read_to_string(assets_dir.join("items.json"))
            .map_err(|e| format!("failed to read assets/items.json: {e}"))?;
        let items_file: RawItemsFile = serde_json::from_str(&items_raw)
            .map_err(|e| format!("failed to parse assets/items.json: {e}"))?;

        if blocks_file.blocks.len() > 0x7FFE {
            return Err("block count exceeds 15-bit RomId capacity".to_owned());
        }

        let mut block_tex_set = BTreeSet::new();
        for blk in &blocks_file.blocks {
            for face in blk.textures.faces() {
                block_tex_set.insert(face.to_owned());
            }
        }
        let block_textures: Vec<String> = block_tex_set.into_iter().collect();
        let block_tex_idx: BTreeMap<&str, u16> = block_textures
            .iter()
            .enumerate()
            .map(|(i, s)| (s.as_str(), i as u16))
            .collect();

        let mut item_tex_set = BTreeSet::new();
        for it in &items_file.items {
            item_tex_set.insert(it.texture.clone());
        }
        let item_textures: Vec<String> = item_tex_set.into_iter().collect();
        let item_tex_base = block_textures.len() as u16;
        let item_tex_idx: BTreeMap<&str, u16> = item_textures
            .iter()
            .enumerate()
            .map(|(i, s)| (s.as_str(), item_tex_base + i as u16))
            .collect();

        // Assign item RomIds: 0x8000 | idx for standalone items, followed by placeable block-items.
        let mut items = Vec::with_capacity(items_file.items.len() + blocks_file.blocks.len());
        let mut pure_item_ids: BTreeMap<String, u16> = BTreeMap::new();

        for (idx, it) in items_file.items.iter().enumerate() {
            let rom_id = 0x8000 | (idx as u16);
            if pure_item_ids.insert(it.name.clone(), rom_id).is_some() {
                return Err(format!("duplicate item slug in items.json: '{}'", it.name));
            }
            let texture_layer = *item_tex_idx
                .get(it.texture.as_str())
                .ok_or_else(|| format!("missing item texture index for '{}'", it.texture))?;
            items.push(ItemRecord {
                id: rom_id,
                slug: it.name.clone(),
                texture_layer,
                max_stack: it.max_stack,
                tool_type: it.tool_type.clone(),
                harvest_tier: it.harvest_tier,
                mining_speed: it.mining_speed,
                max_durability: it.max_durability,
                places_block: None,
            });
        }

        let mut block_item_ids: BTreeMap<String, u16> = BTreeMap::new();
        for (i, blk) in blocks_file.blocks.iter().enumerate() {
            let block_rom_id = (i + 1) as u16;
            let item_idx = items.len();
            if item_idx > 0x7FFF {
                return Err("item count exceeds 15-bit RomId capacity".to_owned());
            }
            let item_rom_id = 0x8000 | (item_idx as u16);
            if block_item_ids.insert(blk.name.clone(), item_rom_id).is_some() {
                return Err(format!("duplicate block slug in blocks.json: '{}'", blk.name));
            }
            let faces = blk.textures.faces();
            // Use +Z front face for the holdable block-item icon layer.
            let front_layer = *block_tex_idx
                .get(faces[4])
                .ok_or_else(|| format!("missing block texture index for '{}'", faces[4]))?;
            // Disambiguate collisions such as `brick` (item) vs `brick` (block).
            let slug = if pure_item_ids.contains_key(&blk.name) {
                format!("{}_block", blk.name)
            } else {
                blk.name.clone()
            };
            items.push(ItemRecord {
                id: item_rom_id,
                slug,
                texture_layer: front_layer,
                max_stack: 64,
                tool_type: None,
                harvest_tier: 0,
                mining_speed: 1.0,
                max_durability: 0,
                places_block: Some(block_rom_id),
            });
        }

        // Assign Block RomIds: 0x0000 = air, 0x0001..=N = blocks.json sequential entries.
        let mut blocks = Vec::with_capacity(blocks_file.blocks.len() + 1);
        blocks.push(BlockRecord {
            id: 0x0000,
            slug: "air".to_owned(),
            hardness: 0.0,
            preferred_tool: None,
            min_tier: 0,
            render: "opaque".to_owned(),
            cull_same: false,
            interact: None,
            face_textures: [0; 6],
            drop_rom: None,
            drop_count: 0,
            drop_xp: 0,
        });

        for (i, blk) in blocks_file.blocks.iter().enumerate() {
            let block_rom_id = (i + 1) as u16;
            let raw_faces = blk.textures.faces();
            let mut face_textures = [0u16; 6];
            for (slot, fname) in raw_faces.iter().enumerate() {
                face_textures[slot] = *block_tex_idx
                    .get(*fname)
                    .ok_or_else(|| format!("missing block texture index for '{fname}'"))?;
            }
            let cull_same = blk.cull_same.unwrap_or_else(|| blk.render == "opaque");
            let (drop_rom, drop_count) = match blk.drop.as_deref() {
                None => (
                    Some(block_item_ids[&blk.name]),
                    blk.drop_count.unwrap_or(1),
                ),
                Some("none") => (None, 0),
                Some(spec) if spec.starts_with("block:") => {
                    let target = &spec["block:".len()..];
                    let target_id = *block_item_ids.get(target).ok_or_else(|| {
                        format!("block '{}' references unknown drop '{spec}'", blk.name)
                    })?;
                    (Some(target_id), blk.drop_count.unwrap_or(1))
                }
                Some(spec) if spec.starts_with("item:") => {
                    let target = &spec["item:".len()..];
                    let target_id = *pure_item_ids.get(target).ok_or_else(|| {
                        format!("block '{}' references unknown drop '{spec}'", blk.name)
                    })?;
                    (Some(target_id), blk.drop_count.unwrap_or(1))
                }
                Some(other) => {
                    return Err(format!(
                        "block '{}' has unrecognized drop spec '{other}'",
                        blk.name
                    ));
                }
            };

            blocks.push(BlockRecord {
                id: block_rom_id,
                slug: blk.name.clone(),
                hardness: blk.hardness,
                preferred_tool: blk.preferred_tool.clone(),
                min_tier: blk.min_tier,
                render: blk.render.clone(),
                cull_same,
                interact: blk.interact.clone(),
                face_textures,
                drop_rom,
                drop_count,
                drop_xp: blk.drop_xp.unwrap_or(0),
            });
        }

        // Build lexicographically sorted SLUG_INDEX with item slugs taking precedence.
        let mut slug_map: BTreeMap<String, u16> = BTreeMap::new();
        for it in &items {
            if slug_map.insert(it.slug.clone(), it.id).is_some() {
                return Err(format!("duplicate slug in SLUG_INDEX: '{}'", it.slug));
            }
        }
        for blk in &blocks {
            slug_map.entry(blk.slug.clone()).or_insert(blk.id);
        }
        let slug_index: Vec<(String, u16)> = slug_map.into_iter().collect();

        // Parse assets/smelting.json flexibly (supports wrapper keys or top-level array).
        let smelting = parse_smelting(assets_dir, &pure_item_ids, &block_item_ids)?;

        Ok(Self {
            block_textures,
            item_textures,
            blocks,
            items,
            slug_index,
            smelting,
        })
    }
}

fn parse_smelting(
    assets_dir: &Path,
    pure_item_ids: &BTreeMap<String, u16>,
    block_item_ids: &BTreeMap<String, u16>,
) -> Result<Vec<SmeltingRecord>, String> {
    let path = assets_dir.join("smelting.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    let root: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse '{}': {e}", path.display()))?;

    let list = root
        .as_array()
        .or_else(|| root.get("recipes").and_then(Value::as_array))
        .or_else(|| root.get("smelting").and_then(Value::as_array))
        .or_else(|| root.get("smelting_recipes").and_then(Value::as_array))
        .ok_or_else(|| "assets/smelting.json missing recipe array".to_owned())?;

    let mut out = Vec::with_capacity(list.len());
    for entry in list {
        let Some(input_spec) = extract_ref(entry.get("input").or_else(|| entry.get("ingredient")))
        else {
            continue;
        };
        let Some(output_spec) = extract_ref(entry.get("output").or_else(|| entry.get("result")))
        else {
            continue;
        };
        let Some(input_rom) = resolve_item_ref(&input_spec, pure_item_ids, block_item_ids) else {
            eprintln!("assetgen: [WARN] skipping smelting recipe with unknown input '{input_spec}'");
            continue;
        };
        let Some(output_rom) = resolve_item_ref(&output_spec, pure_item_ids, block_item_ids) else {
            eprintln!("assetgen: [WARN] skipping smelting recipe with unknown output '{output_spec}'");
            continue;
        };
        let cook_ticks = entry
            .get("cook_ticks")
            .or_else(|| entry.get("cook_time"))
            .or_else(|| entry.get("cooking_time"))
            .or_else(|| entry.get("ticks"))
            .and_then(Value::as_u64)
            .unwrap_or(200)
            .min(u16::MAX as u64) as u16;
        let xp = entry
            .get("xp")
            .or_else(|| entry.get("experience"))
            .or_else(|| entry.get("drop_xp"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32;

        out.push(SmeltingRecord {
            input_rom,
            output_rom,
            cook_ticks,
            xp,
            comment: format!("{input_spec} -> {output_spec}"),
        });
    }
    Ok(out)
}

fn extract_ref(val: Option<&Value>) -> Option<String> {
    let val = val?;
    if let Some(s) = val.as_str() {
        return Some(s.to_owned());
    }
    if let Some(obj) = val.as_object() {
        if let Some(item) = obj.get("item").and_then(Value::as_str) {
            return Some(format!("item:{item}"));
        }
        if let Some(block) = obj.get("block").and_then(Value::as_str) {
            return Some(format!("block:{block}"));
        }
        if let Some(name) = obj.get("name").and_then(Value::as_str) {
            if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
                return Some(format!("{kind}:{name}"));
            }
            return Some(name.to_owned());
        }
    }
    None
}

fn resolve_item_ref(
    spec: &str,
    pure_item_ids: &BTreeMap<String, u16>,
    block_item_ids: &BTreeMap<String, u16>,
) -> Option<u16> {
    if let Some(name) = spec.strip_prefix("item:") {
        return pure_item_ids.get(name).copied();
    }
    if let Some(name) = spec.strip_prefix("block:") {
        return block_item_ids.get(name).copied();
    }
    pure_item_ids
        .get(spec)
        .copied()
        .or_else(|| block_item_ids.get(spec).copied())
}

fn fmt_tool(tool: Option<&str>) -> Result<&'static str, String> {
    match tool {
        None => Ok("None"),
        Some("pickaxe") => Ok("Some(TK::Pickaxe)"),
        Some("axe") => Ok("Some(TK::Axe)"),
        Some("shovel") => Ok("Some(TK::Shovel)"),
        Some("hoe") => Ok("Some(TK::Hoe)"),
        Some("sword") => Ok("Some(TK::Sword)"),
        Some("shears") => Ok("Some(TK::Shears)"),
        Some(other) => Err(format!("unknown tool kind '{other}'")),
    }
}

fn fmt_render(render: &str) -> Result<&'static str, String> {
    match render {
        "opaque" => Ok("RM::Opaque"),
        "cutout" => Ok("RM::Cutout"),
        "translucent" => Ok("RM::Translucent"),
        other => Err(format!("unknown render mode '{other}'")),
    }
}

fn fmt_interact(interact: Option<&str>) -> Result<&'static str, String> {
    match interact {
        None => Ok("BI::None"),
        Some("crafting_table") => Ok("BI::CraftingTable"),
        Some("chest") => Ok("BI::Chest"),
        Some("furnace") => Ok("BI::Furnace"),
        Some("enchanting_table") => Ok("BI::EnchantingTable"),
        Some("anvil") => Ok("BI::Anvil"),
        Some("brewing_stand") => Ok("BI::BrewingStand"),
        Some(other) => Err(format!("unknown block interaction '{other}'")),
    }
}

fn fmt_opt_hex(val: Option<u16>) -> String {
    match val {
        Some(v) => format!("Some(0x{v:04X})"),
        None => "None".to_owned(),
    }
}

fn fmt_faces(faces: [u16; 6]) -> String {
    if faces.iter().all(|&v| v == faces[0]) {
        format!("[{}; 6]", faces[0])
    } else {
        format!(
            "[{}, {}, {}, {}, {}, {}]",
            faces[0], faces[1], faces[2], faces[3], faces[4], faces[5]
        )
    }
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    if fs::read(path).is_ok_and(|prev| prev == bytes) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("failed to write '{}': {e}", path.display()))?;
    Ok(true)
}

pub fn emit_rom(root: &Path, model: &RomModel) -> Result<bool, String> {
    let mut out = String::with_capacity(64 * 1024);
    out.push_str(
        "// @generated by `cargo run -p assetgen -- --emit-rom`. Do not edit by hand.\n\
         // Source of truth: assets/blocks.json, assets/items.json, assets/smelting.json.\n\n\
         use crate::{\n\
             BlockInteraction as BI, BlockRomEntry, ItemRomEntry, RenderMode as RM, RomId,\n\
             ToolKind as TK,\n\
         };\n\n\
         #[allow(clippy::too_many_arguments)]\n\
         const fn blk(\n\
             id: u16,\n\
             slug: &'static str,\n\
             hardness: f32,\n\
             preferred_tool: Option<TK>,\n\
             min_tier: u8,\n\
             render: RM,\n\
             cull_same: bool,\n\
             interact: BI,\n\
             face_textures: [u16; 6],\n\
             drop_rom: Option<u16>,\n\
             drop_count: u16,\n\
             drop_xp: u16,\n\
         ) -> BlockRomEntry {\n\
             BlockRomEntry {\n\
                 id: RomId(id),\n\
                 slug,\n\
                 hardness,\n\
                 preferred_tool,\n\
                 min_tier,\n\
                 render,\n\
                 cull_same,\n\
                 interact,\n\
                 face_textures,\n\
                 drop_rom: match drop_rom {\n\
                     Some(v) => Some(RomId(v)),\n\
                     None => None,\n\
                 },\n\
                 drop_count,\n\
                 drop_xp,\n\
             }\n\
         }\n\n\
         #[allow(clippy::too_many_arguments)]\n\
         const fn itm(\n\
             id: u16,\n\
             slug: &'static str,\n\
             texture_layer: u16,\n\
             max_stack: u8,\n\
             tool_type: Option<TK>,\n\
             harvest_tier: u8,\n\
             mining_speed: f32,\n\
             max_durability: u16,\n\
             places_block: Option<u16>,\n\
         ) -> ItemRomEntry {\n\
             ItemRomEntry {\n\
                 id: RomId(id),\n\
                 slug,\n\
                 texture_layer,\n\
                 max_stack,\n\
                 tool_type,\n\
                 harvest_tier,\n\
                 mining_speed,\n\
                 max_durability,\n\
                 places_block: match places_block {\n\
                     Some(v) => Some(RomId(v)),\n\
                     None => None,\n\
                 },\n\
             }\n\
         }\n\n\
         /// Static `.rodata` block table indexed directly by `rom_id.0 as usize` (`0..=block_count`).\n\
         #[rustfmt::skip]\n\
         pub const BLOCK_ROM: &[BlockRomEntry] = &[\n",
    );

    for b in &model.blocks {
        let tool = fmt_tool(b.preferred_tool.as_deref())?;
        let render = fmt_render(&b.render)?;
        let interact = fmt_interact(b.interact.as_deref())?;
        let faces = fmt_faces(b.face_textures);
        let drop_rom = fmt_opt_hex(b.drop_rom);
        let _ = writeln!(
            out,
            "    blk(0x{:04X}, {:?}, {:?}, {}, {}, {}, {}, {}, {}, {}, {}, {}),",
            b.id,
            b.slug,
            b.hardness,
            tool,
            b.min_tier,
            render,
            b.cull_same,
            interact,
            faces,
            drop_rom,
            b.drop_count,
            b.drop_xp
        );
    }
    out.push_str(
        "];\n\n\
         /// Static `.rodata` item table indexed directly by `(rom_id.0 & 0x7FFF) as usize`.\n\
         #[rustfmt::skip]\n\
         pub const ITEM_ROM: &[ItemRomEntry] = &[\n",
    );

    for it in &model.items {
        let tool = fmt_tool(it.tool_type.as_deref())?;
        let places = fmt_opt_hex(it.places_block);
        let _ = writeln!(
            out,
            "    itm(0x{:04X}, {:?}, {}, {}, {}, {}, {:?}, {}, {}),",
            it.id,
            it.slug,
            it.texture_layer,
            it.max_stack,
            tool,
            it.harvest_tier,
            it.mining_speed,
            it.max_durability,
            places
        );
    }
    out.push_str(
        "];\n\n\
         /// Lexicographically sorted `(slug, RomId)` index for `O(log N)` binary search.\n\
         /// Placeable block slugs resolve to their holdable item `RomId`.\n\
         #[rustfmt::skip]\n\
         pub const SLUG_INDEX: &[(&'static str, RomId)] = &[\n",
    );

    for (slug, rid) in &model.slug_index {
        let _ = writeln!(out, "    ({slug:?}, RomId(0x{rid:04X})),");
    }
    out.push_str(
        "];\n\n\
         /// Static `.rodata` furnace smelting recipes: `(input_item, output_item, cook_ticks, xp)`.\n\
         #[rustfmt::skip]\n\
         pub const SMELTING_ROM: &[(RomId, RomId, u16, f32)] = &[\n",
    );

    for r in &model.smelting {
        let _ = writeln!(
            out,
            "    (RomId(0x{:04X}), RomId(0x{:04X}), {}, {:?}), // {}",
            r.input_rom, r.output_rom, r.cook_ticks, r.xp, r.comment
        );
    }
    out.push_str(
        "];\n\n\
         #[cfg(test)]\n\
         mod tests {\n\
             use super::*;\n\
             use crate::lookup_slug;\n\n\
             #[test]\n\
             fn block_rom_direct_indexing_and_air() {\n\
                 assert_eq!(BLOCK_ROM[0].id, RomId::AIR);\n\
                 assert_eq!(BLOCK_ROM[0].slug, \"air\");\n\
                 for (idx, entry) in BLOCK_ROM.iter().enumerate() {\n\
                     assert_eq!(entry.id.0 as usize, idx);\n\
                     assert!(entry.id.is_block());\n\
                 }\n\
             }\n\n\
             #[test]\n\
             fn item_rom_direct_indexing_and_placeable_links() {\n\
                 for (idx, entry) in ITEM_ROM.iter().enumerate() {\n\
                     assert!(entry.id.is_item());\n\
                     assert_eq!(entry.id.item_index(), Some(idx));\n\
                     if let Some(block_id) = entry.places_block {\n\
                         assert!(block_id.is_block() && !block_id.is_air());\n\
                         assert!((block_id.0 as usize) < BLOCK_ROM.len());\n\
                     }\n\
                 }\n\
             }\n\n\
             #[test]\n\
             fn slug_index_strictly_sorted_and_unique() {\n\
                 for pair in SLUG_INDEX.windows(2) {\n\
                     assert!(\n\
                         pair[0].0 < pair[1].0,\n\
                         \"SLUG_INDEX out of order or duplicate: {:?} >= {:?}\",\n\
                         pair[0].0,\n\
                         pair[1].0\n\
                     );\n\
                 }\n\
                 let cobble = lookup_slug(SLUG_INDEX, \"cobblestone\").expect(\"cobblestone slug\");\n\
                 assert!(cobble.is_item());\n\
                 let entry = &ITEM_ROM[cobble.item_index().unwrap()];\n\
                 assert_eq!(entry.places_block, Some(RomId(0x002A)));\n\
                 assert!(lookup_slug(SLUG_INDEX, \"coal\").is_some_and(RomId::is_item));\n\
                 assert_eq!(lookup_slug(SLUG_INDEX, \"air\"), Some(RomId::AIR));\n\
             }\n\n\
             #[test]\n\
             fn smelting_rom_references_valid_items() {\n\
                 for &(input, output, cook_ticks, _xp) in SMELTING_ROM {\n\
                     assert!(input.is_item());\n\
                     assert!(output.is_item());\n\
                     assert!(input.item_index().unwrap() < ITEM_ROM.len());\n\
                     assert!(output.item_index().unwrap() < ITEM_ROM.len());\n\
                     assert!(cook_ticks > 0);\n\
                 }\n\
             }\n\
         }\n",
    );

    let dest = root.join("crates/world/src/generated_rom.rs");
    write_if_changed(&dest, out.as_bytes())
}

pub fn emit_atlas(
    root: &Path,
    model: &RomModel,
    blocks_dir: &Path,
    items_dir: &Path,
) -> Result<(bool, bool), String> {
    let layer_count = model.block_textures.len() + model.item_textures.len();
    let mut atlas_bytes = Vec::with_capacity(layer_count * ATLAS_TILE_BYTES);

    for fname in &model.block_textures {
        append_png_layer(&blocks_dir.join(fname), &mut atlas_bytes)?;
    }
    for fname in &model.item_textures {
        append_png_layer(&items_dir.join(fname), &mut atlas_bytes)?;
    }

    let atlas_path = root.join("assets/baked/atlas.rgba");
    let atlas_changed = write_if_changed(&atlas_path, &atlas_bytes)?;

    let mut out = String::with_capacity(16 * 1024);
    out.push_str(
        "// @generated by `cargo run -p assetgen -- --emit-atlas`. Do not edit by hand.\n\
         // KEEP: Phase 2 baked `.rodata` render LUT & embedded RGBA atlas; consumed in Phase 3.\n\
         #![allow(dead_code)]\n\n\
         use world::RenderMode as RM;\n\n\
         /// Compile-time `.rodata` render specification indexed by block `RomId(0..=block_count)`.\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct RenderSpec {\n\
             /// Per-face texture array layer indices `[+X, -X, +Y, -Y, +Z, -Z]`.\n\
             pub face_textures: [u16; 6],\n\
             pub render_pass: RM,\n\
             pub cull_same: bool,\n\
             pub emissive: u8,\n\
         }\n\n\
         const fn spec(face_textures: [u16; 6], render_pass: RM, cull_same: bool, emissive: u8) -> RenderSpec {\n\
             RenderSpec {\n\
                 face_textures,\n\
                 render_pass,\n\
                 cull_same,\n\
                 emissive,\n\
             }\n\
         }\n\n",
    );

    let _ = writeln!(out, "pub const ATLAS_TILE_SIZE: u32 = {ATLAS_TILE_SIZE};");
    out.push_str(
        "pub const ATLAS_TILE_BYTES: usize = (ATLAS_TILE_SIZE as usize) * (ATLAS_TILE_SIZE as usize) * 4;\n",
    );
    let _ = writeln!(
        out,
        "pub const BLOCK_TEXTURE_COUNT: usize = {};",
        model.block_textures.len()
    );
    let _ = writeln!(
        out,
        "pub const ITEM_TEXTURE_COUNT: usize = {};",
        model.item_textures.len()
    );
    out.push_str(
        "pub const ATLAS_LAYER_COUNT: u32 = (BLOCK_TEXTURE_COUNT + ITEM_TEXTURE_COUNT) as u32;\n\
         pub const ATLAS_EXPECTED_BYTES: usize = (ATLAS_LAYER_COUNT as usize) * ATLAS_TILE_BYTES;\n\n\
         /// Deterministic packed 16x16 RGBA texture atlas (`0..BLOCK_TEXTURE_COUNT` block faces,\n\
         /// `BLOCK_TEXTURE_COUNT..ATLAS_LAYER_COUNT` item icons) for zero-`std::fs` WASM/native loads.\n\
         pub const ATLAS_RGBA: &[u8] = include_bytes!(\"../../../../assets/baked/atlas.rgba\");\n\n\
         /// Returns `true` once `assets/baked/atlas.rgba` has been populated by `assetgen`.\n\
         #[inline]\n\
         pub const fn is_atlas_baked() -> bool {\n\
             ATLAS_RGBA.len() == ATLAS_EXPECTED_BYTES\n\
         }\n\n\
         /// Returns the raw `16x16x4` RGBA slice for `layer`, or `None` if unbaked/out of bounds.\n\
         #[inline]\n\
         pub fn atlas_layer_rgba(layer: u16) -> Option<&'static [u8]> {\n\
             if !is_atlas_baked() || (layer as u32) >= ATLAS_LAYER_COUNT {\n\
                 return None;\n\
             }\n\
             let start = (layer as usize) * ATLAS_TILE_BYTES;\n\
             Some(&ATLAS_RGBA[start..start + ATLAS_TILE_BYTES])\n\
         }\n\n\
         /// Static `.rodata` block render table indexed directly by `rom_id.0 as usize`.\n\
         #[rustfmt::skip]\n\
         pub const RENDER_LUT: &[RenderSpec] = &[\n",
    );

    for b in &model.blocks {
        let faces = fmt_faces(b.face_textures);
        let render = fmt_render(&b.render)?;
        let _ = writeln!(
            out,
            "    spec({faces}, {render}, {}, 0), // 0x{:04X} {}",
            b.cull_same, b.id, b.slug
        );
    }
    out.push_str(
        "];\n\n\
         #[cfg(test)]\n\
         mod tests {\n\
             use super::*;\n\n\
             #[test]\n\
             fn render_lut_matches_block_rom() {\n\
                 assert_eq!(RENDER_LUT.len(), world::BLOCK_ROM.len());\n\
                 for (spec, blk) in RENDER_LUT.iter().zip(world::BLOCK_ROM.iter()) {\n\
                     assert_eq!(spec.face_textures, blk.face_textures);\n\
                     assert_eq!(spec.render_pass, blk.render);\n\
                     assert_eq!(spec.cull_same, blk.cull_same);\n\
                     for &layer in &spec.face_textures {\n\
                         assert!((layer as usize) < BLOCK_TEXTURE_COUNT);\n\
                     }\n\
                 }\n\
             }\n\n\
             #[test]\n\
             fn item_texture_layers_fit_atlas() {\n\
                 for item in world::ITEM_ROM {\n\
                     assert!((item.texture_layer as u32) < ATLAS_LAYER_COUNT);\n\
                 }\n\
             }\n\
         }\n",
    );

    let rs_path = root.join("crates/client/src/render/generated_assets.rs");
    let rs_changed = write_if_changed(&rs_path, out.as_bytes())?;
    Ok((atlas_changed, rs_changed))
}

fn append_png_layer(path: &Path, out: &mut Vec<u8>) -> Result<(), String> {
    let img = image::open(path)
        .map_err(|e| format!("failed to open PNG '{}': {e}", path.display()))?
        .to_rgba8();
    if img.width() != ATLAS_TILE_SIZE || img.height() != ATLAS_TILE_SIZE {
        return Err(format!(
            "texture '{}' has dimensions {}x{}, expected {}x{}",
            path.display(),
            img.width(),
            img.height(),
            ATLAS_TILE_SIZE,
            ATLAS_TILE_SIZE
        ));
    }
    out.extend_from_slice(img.as_raw());
    Ok(())
}
