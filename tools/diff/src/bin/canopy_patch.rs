use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use serde::Serialize;
use tracing::info;

use canopy_diff::{apply_diff, compute_hash};

#[derive(Parser)]
#[command(name = "canopy-patch", about = "Apply binary diffs to Flutter AOT snapshots")]
struct Cli {
    /// Path to the old (base) file
    old_file: PathBuf,

    /// Path to the patch file
    patch_file: PathBuf,

    /// Path to write the output file
    output_file: PathBuf,
}

#[derive(Serialize)]
struct PatchStats {
    output_size: u64,
    output_hash: String,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();

    let old_data = fs::read(&cli.old_file)
        .with_context(|| format!("failed to read old file: {}", cli.old_file.display()))?;
    let patch_data = fs::read(&cli.patch_file)
        .with_context(|| format!("failed to read patch file: {}", cli.patch_file.display()))?;

    info!(
        old_size = old_data.len(),
        patch_size = patch_data.len(),
        "applying patch"
    );

    let output = apply_diff(&old_data, &patch_data)
        .context("failed to apply patch")?;

    fs::write(&cli.output_file, &output)
        .with_context(|| format!("failed to write output: {}", cli.output_file.display()))?;

    let stats = PatchStats {
        output_size: output.len() as u64,
        output_hash: compute_hash(&output),
    };

    println!("{}", serde_json::to_string_pretty(&stats)?);

    Ok(())
}
