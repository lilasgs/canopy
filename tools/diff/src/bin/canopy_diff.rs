use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use serde::Serialize;
use tracing::info;

use canopy_diff::{compute_hash, generate_diff};

#[derive(Parser)]
#[command(name = "canopy-diff", about = "Generate binary diffs between Flutter AOT snapshots")]
struct Cli {
    /// Path to the old (base) file
    old_file: PathBuf,

    /// Path to the new (target) file
    new_file: PathBuf,

    /// Path to write the output patch file
    output_patch: PathBuf,
}

#[derive(Serialize)]
struct DiffStats {
    old_size: u64,
    new_size: u64,
    patch_size: u64,
    compression_ratio: f64,
    old_hash: String,
    new_hash: String,
    patch_hash: String,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();

    let old_data = fs::read(&cli.old_file)
        .with_context(|| format!("failed to read old file: {}", cli.old_file.display()))?;
    let new_data = fs::read(&cli.new_file)
        .with_context(|| format!("failed to read new file: {}", cli.new_file.display()))?;

    info!(
        old_size = old_data.len(),
        new_size = new_data.len(),
        "generating diff"
    );

    let patch = generate_diff(&old_data, &new_data)
        .context("failed to generate diff")?;

    fs::write(&cli.output_patch, &patch)
        .with_context(|| format!("failed to write patch: {}", cli.output_patch.display()))?;

    let stats = DiffStats {
        old_size: old_data.len() as u64,
        new_size: new_data.len() as u64,
        patch_size: patch.len() as u64,
        compression_ratio: patch.len() as f64 / new_data.len() as f64,
        old_hash: compute_hash(&old_data),
        new_hash: compute_hash(&new_data),
        patch_hash: compute_hash(&patch),
    };

    println!("{}", serde_json::to_string_pretty(&stats)?);

    Ok(())
}
