use anyhow::{Context, Result};
use clap::Parser;
use filetime::{set_file_mtime, FileTime};
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

/// rsync
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Source directory
    #[arg(short, long)]
    source: String,

    /// Destination directory
    #[arg(short, long)]
    destination: String,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let source_path = Path::new(&args.source);
    let dest_path = Path::new(&args.destination);

    // Ensure source exists
    if !source_path.exists() {
        anyhow::bail!("Source directory does not exist: {:?}", source_path);
    }

    // Create destination if it doesn't exist
    if !dest_path.exists() {
        fs::create_dir_all(dest_path)
            .context("Failed to create destination root")?;
    }

    // Walk through the source directory recursively
    for entry in WalkDir::new(source_path) {
        let entry = entry?;
        let src_file_path = entry.path();

        // Calculate the relative path to preserve structure
        // e.g., if source is "src/" and file is "src/subdir/a.txt", relative is "subdir/a.txt"
        let relative_path = src_file_path.strip_prefix(source_path)?;
        let dest_file_path = dest_path.join(relative_path);

        if src_file_path.is_dir() {
            // Ensure directory structure exists in destination
            if !dest_file_path.exists() {
                fs::create_dir_all(&dest_file_path)?;
                if args.verbose {
                    println!("Created directory: {:?}", dest_file_path);
                }
            }
        } else {
            // It's a file; handle synchronisation
            sync_file(src_file_path, &dest_file_path, args.verbose)?;
        }
    }

    Ok(())
}

fn sync_file(src: &Path, dest: &Path, verbose: bool) -> Result<()> {
    let src_metadata = fs::metadata(src)?;
    
    // Check if we can skip this file
    if dest.exists() {
        let dest_metadata = fs::metadata(dest)?;

        // 1. Compare file sizes
        let size_match = src_metadata.len() == dest_metadata.len();
        
        // 2. Compare modification times
        // We use the filetime crate for precise comparison across FS types
        let src_mtime = FileTime::from_last_modification_time(&src_metadata);
        let dest_mtime = FileTime::from_last_modification_time(&dest_metadata);
        let time_match = src_mtime == dest_mtime;

        if size_match && time_match {
            // No changes needed
            return Ok(());
        }
    }

    // If we are here, we need to copy
    if verbose {
        println!("Syncing: {:?}", src);
    }

    // Copy the file content
    fs::copy(src, dest).with_context(|| format!("Failed to copy {:?} to {:?}", src, dest))?;

    // Update the destination's modification time to match source.
    // If we don't do this, the 'time_match' check will fail next run, 
    // causing us to re-copy files unnecessarily.
    let src_mtime = FileTime::from_last_modification_time(&src_metadata);
    set_file_mtime(dest, src_mtime)?;

    Ok(())
}