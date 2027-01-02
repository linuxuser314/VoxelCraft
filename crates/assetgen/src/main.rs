//! Minimal CLI entrypoint verifying in-memory atlas synthesis without JSON or `serde`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let atlas = assetgen::build_atlas();
    println!(
        "assetgen: synthesized {} layers ({}x{}, {} bytes) in memory",
        atlas.layers,
        atlas.width,
        atlas.height,
        atlas.rgba.len()
    );
    ExitCode::SUCCESS
}
