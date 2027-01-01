use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Moves any legacy block PNGs sitting directly in `assets/textures/<file>` into
/// `assets/textures/blocks/<file>` without clobbering existing files.
pub fn migrate_legacy_block_textures(
    tex_root: &Path,
    blocks_dir: &Path,
    block_filenames: &BTreeSet<String>,
) -> Result<usize, String> {
    fs::create_dir_all(blocks_dir)
        .map_err(|e| format!("failed to create '{}': {e}", blocks_dir.display()))?;

    let mut moved = 0usize;
    for fname in block_filenames {
        let src = tex_root.join(fname);
        let dst = blocks_dir.join(fname);
        if src.is_file() && !dst.exists() {
            fs::rename(&src, &dst).map_err(|e| {
                format!(
                    "failed to move '{}' -> '{}': {e}",
                    src.display(),
                    dst.display()
                )
            })?;
            println!("[MOVED] {} -> {}", src.display(), dst.display());
            moved += 1;
        }
    }
    Ok(moved)
}
