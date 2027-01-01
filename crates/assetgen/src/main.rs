mod canvas;
mod migrate;

use canvas::{Canvas, Rgb, Rgba, SIZE};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Debug, Default)]
struct CliOptions {
    force: bool,
    migrate_only: bool,
    blocks_only: bool,
    items_only: bool,
    show_help: bool,
}

#[derive(Debug, Default)]
struct GenStats {
    moved: usize,
    created: usize,
    overwritten: usize,
    skipped: usize,
}

#[derive(Deserialize)]
struct BlocksFile {
    blocks: Vec<BlockEntry>,
}

#[derive(Deserialize)]
struct BlockEntry {
    textures: TextureEntry,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TextureEntry {
    Unique {
        right: String,
        left: String,
        top: String,
        bottom: String,
        front: String,
        back: String,
    },
    TopBottomSide {
        top: String,
        bottom: String,
        side: String,
    },
    All {
        all: String,
    },
    Single(String),
}

#[derive(Deserialize)]
struct ItemsFile {
    items: Vec<ItemEntry>,
}

#[derive(Deserialize)]
struct ItemEntry {
    name: String,
    texture: String,
}

fn parse_args() -> Result<CliOptions, String> {
    let mut opts = CliOptions::default();
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--force" | "-f" => opts.force = true,
            "--migrate-only" => opts.migrate_only = true,
            "--blocks-only" => opts.blocks_only = true,
            "--items-only" => opts.items_only = true,
            "--help" | "-h" => opts.show_help = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if opts.blocks_only && opts.items_only {
        return Err("cannot combine --blocks-only and --items-only".to_owned());
    }
    Ok(opts)
}

fn print_help() {
    println!("assetgen — deterministic 16x16 PNG texture generator for VoxelCraft");
    println!();
    println!("USAGE:");
    println!("  cargo run -p assetgen -- [OPTIONS]");
    println!();
    println!("OPTIONS:");
    println!("  -f, --force         Overwrite existing PNG files (default: skip existing)");
    println!("  --migrate-only      Only move legacy assets/textures/*.png into blocks/");
    println!("  --blocks-only       Only generate block textures");
    println!("  --items-only        Only generate item textures");
    println!("  -h, --help          Show this help text");
}

/// Locates the workspace root containing `assets/blocks.json` starting from the current directory.
fn find_workspace_root() -> Result<PathBuf, String> {
    let mut dir = env::current_dir().map_err(|e| format!("failed to read cwd: {e}"))?;
    loop {
        if dir.join("assets").join("blocks.json").is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            return Err("could not locate workspace root containing assets/blocks.json".to_owned());
        }
    }
}

fn collect_block_textures(path: &Path) -> Result<BTreeSet<String>, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    let parsed: BlocksFile = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse '{}': {e}", path.display()))?;

    let mut out = BTreeSet::new();
    for b in parsed.blocks {
        match b.textures {
            TextureEntry::Single(f) | TextureEntry::All { all: f } => {
                out.insert(f);
            }
            TextureEntry::TopBottomSide { top, bottom, side } => {
                out.insert(top);
                out.insert(bottom);
                out.insert(side);
            }
            TextureEntry::Unique {
                right,
                left,
                top,
                bottom,
                front,
                back,
            } => {
                out.insert(right);
                out.insert(left);
                out.insert(top);
                out.insert(bottom);
                out.insert(front);
                out.insert(back);
            }
        }
    }
    Ok(out)
}

fn collect_item_entries(path: &Path) -> Result<Vec<ItemEntry>, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    let parsed: ItemsFile = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse '{}': {e}", path.display()))?;
    Ok(parsed.items)
}

/// Writes a generated 16x16 canvas respecting `--force` overwrite protection.
pub fn emit_png(
    dir: &Path,
    filename: &str,
    canvas: &Canvas,
    force: bool,
    stats: &mut GenStats,
) -> Result<(), String> {
    let path = dir.join(filename);
    let existed = path.exists();
    if existed && !force {
        stats.skipped += 1;
        return Ok(());
    }
    canvas.save_png(&path)?;
    if existed {
        stats.overwritten += 1;
    } else {
        stats.created += 1;
    }
    Ok(())
}

/// Deterministic fallback tile used only for JSON entries that lack a bespoke generator.
fn fallback_tile(label: &str, opaque: bool) -> Canvas {
    let hash = label
        .bytes()
        .enumerate()
        .fold(0u64, |acc, (i, b)| acc.wrapping_add((i as u64 + 1) * b as u64));
    let base = Rgb(
        80 + ((hash.wrapping_mul(37)) % 150) as u8,
        80 + ((hash.wrapping_mul(73)) % 150) as u8,
        80 + ((hash.wrapping_mul(113)) % 150) as u8,
    );
    let accent = base.shift(36);
    let border = base.shift(-36);

    let mut c = if opaque {
        Canvas::new(base.opaque())
    } else {
        Canvas::transparent()
    };
    let margin = if opaque { 0 } else { 2 };
    for y in margin..(SIZE - margin) {
        for x in margin..(SIZE - margin) {
            let color = if x == margin || x == SIZE - 1 - margin || y == margin || y == SIZE - 1 - margin
            {
                border.opaque()
            } else if (x + y) % 5 == 0 {
                accent.opaque()
            } else {
                base.opaque()
            };
            c.set(x, y, color);
        }
    }
    let _ = Rgba(0, 0, 0, 255);
    c
}

fn run() -> Result<(), String> {
    let opts = parse_args()?;
    if opts.show_help {
        print_help();
        return Ok(());
    }

    let root = find_workspace_root()?;
    let assets_dir = root.join("assets");
    let tex_root = assets_dir.join("textures");
    let blocks_dir = tex_root.join("blocks");
    let items_dir = tex_root.join("items");

    let block_files = collect_block_textures(&assets_dir.join("blocks.json"))?;
    let item_entries = collect_item_entries(&assets_dir.join("items.json"))?;

    let mut stats = GenStats::default();
    stats.moved = migrate::migrate_legacy_block_textures(&tex_root, &blocks_dir, &block_files)?;

    if opts.migrate_only {
        println!(
            "assetgen: moved {} legacy texture(s) into {}",
            stats.moved,
            blocks_dir.display()
        );
        return Ok(());
    }

    let do_blocks = !opts.items_only;
    let do_items = !opts.blocks_only;

    // WIP: Turn 2 plugs modular block & item art generators in before this safety-net fallback pass.
    if do_blocks {
        fs::create_dir_all(&blocks_dir)
            .map_err(|e| format!("failed to create '{}': {e}", blocks_dir.display()))?;
        for fname in &block_files {
            if !blocks_dir.join(fname).exists() {
                let c = fallback_tile(fname, true);
                emit_png(&blocks_dir, fname, &c, false, &mut stats)?;
            } else {
                stats.skipped += 1;
            }
        }
    }

    if do_items {
        fs::create_dir_all(&items_dir)
            .map_err(|e| format!("failed to create '{}': {e}", items_dir.display()))?;
        for item in &item_entries {
            if !items_dir.join(&item.texture).exists() {
                let c = fallback_tile(&item.name, false);
                emit_png(&items_dir, &item.texture, &c, false, &mut stats)?;
            } else {
                stats.skipped += 1;
            }
        }
    }

    println!(
        "assetgen: moved={}, created={}, overwritten={}, skipped={}",
        stats.moved, stats.created, stats.overwritten, stats.skipped
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("assetgen error: {err}");
            ExitCode::FAILURE
        }
    }
}
