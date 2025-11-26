use anyhow::{Context, Result};
use image::imageops::FilterType;
use image::GenericImageView;
use indicatif::{ProgressBar, ProgressStyle};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Known photo file extensions
const PHOTO_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp", "heic", "heif", "raw", "cr2", "cr3",
    "nef", "arw", "dng", "orf", "rw2", "pef", "srw",
];

fn get_imported_file_path() -> Result<PathBuf> {
    let home = dirs::home_dir().context("Could not find home directory")?;
    Ok(home.join(".desqueeze").join("imported.txt"))
}

fn load_imported_files() -> Result<HashSet<String>> {
    let path = get_imported_file_path()?;

    if !path.exists() {
        return Ok(HashSet::new());
    }

    let file = fs::File::open(&path)
        .with_context(|| format!("Failed to open imported file: {:?}", path))?;

    let reader = BufReader::new(file);
    let mut imported = HashSet::new();

    for line in reader.lines().flatten() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            imported.insert(trimmed.to_string());
        }
    }

    Ok(imported)
}

fn append_to_imported_file(path: &str) -> Result<()> {
    let imported_path = get_imported_file_path()?;

    // Create the directory if it doesn't exist
    if let Some(parent) = imported_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {:?}", parent))?;
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&imported_path)
        .with_context(|| {
            format!(
                "Failed to open imported file for writing: {:?}",
                imported_path
            )
        })?;

    writeln!(file, "{}", path)?;

    Ok(())
}

pub fn run(
    input_dir: PathBuf,
    output_dir: PathBuf,
    import_name: String,
    desqueeze: Option<f64>,
) -> Result<()> {
    // Load already imported files
    let imported_files = load_imported_files()?;
    println!("Loaded {} previously imported files", imported_files.len());

    // Create the destination folder: <output-dir>/<today's date>-<import-name>
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let dest_folder = output_dir.join(format!("{}-{}", today, import_name));

    fs::create_dir_all(&dest_folder)
        .with_context(|| format!("Failed to create destination folder: {:?}", dest_folder))?;

    println!("Importing photos from {:?}", input_dir);
    println!("Destination: {:?}", dest_folder);
    if let Some(ratio) = desqueeze {
        println!("Desqueezing with ratio: {}", ratio);
    }

    // First pass: collect all photo files to import
    let photos_to_import: Vec<_> = WalkDir::new(&input_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| is_photo_file(e.path()))
        .filter(|e| {
            let canonical_path = e
                .path()
                .canonicalize()
                .unwrap_or_else(|_| e.path().to_path_buf())
                .to_string_lossy()
                .to_string();
            !imported_files.contains(&canonical_path)
        })
        .collect();

    let already_imported_count = WalkDir::new(&input_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| is_photo_file(e.path()))
        .filter(|e| {
            let canonical_path = e
                .path()
                .canonicalize()
                .unwrap_or_else(|_| e.path().to_path_buf())
                .to_string_lossy()
                .to_string();
            imported_files.contains(&canonical_path)
        })
        .count();

    let total = photos_to_import.len() as u64;

    if total == 0 {
        println!("\nNo new photos to import.");
        if already_imported_count > 0 {
            println!(
                "  Already imported: {} photos (skipped)",
                already_imported_count
            );
        }
        return Ok(());
    }

    // Create progress bar
    let pb = ProgressBar::new(total);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")
            .unwrap()
            .progress_chars("#>-"),
    );

    let mut imported_count = 0;
    let mut skipped_count = 0;

    for entry in photos_to_import {
        let path = entry.path();
        let file_name = path.file_name().unwrap();

        pb.set_message(format!("{}", file_name.to_string_lossy()));

        let canonical_path = path
            .canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_string();

        let dest_path = dest_folder.join(file_name);

        // Handle duplicate filenames by appending a number
        let final_dest = if dest_path.exists() {
            find_unique_path(&dest_path)
        } else {
            dest_path
        };

        let result = if let Some(ratio) = desqueeze {
            desqueeze_and_save(path, &final_dest, ratio)
        } else {
            fs::copy(path, &final_dest)
                .map(|_| ())
                .map_err(|e| e.into())
        };

        match result {
            Ok(_) => {
                // Record this file as imported
                if let Err(e) = append_to_imported_file(&canonical_path) {
                    pb.suspend(|| {
                        eprintln!("  Warning: Failed to record import: {}", e);
                    });
                }
                imported_count += 1;
            }
            Err(e) => {
                pb.suspend(|| {
                    eprintln!("  Failed to process {:?}: {}", path, e);
                });
                skipped_count += 1;
            }
        }

        pb.inc(1);
    }

    pb.finish_with_message("done");

    println!("\nImport complete!");
    println!("  Imported: {} photos", imported_count);
    if already_imported_count > 0 {
        println!(
            "  Already imported: {} photos (skipped)",
            already_imported_count
        );
    }
    if skipped_count > 0 {
        println!("  Failed: {} files", skipped_count);
    }

    Ok(())
}

/// Extensions that the image crate can read and write
const DESQUEEZABLE_EXTENSIONS: &[&str] =
    &["jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp"];

fn is_photo_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| PHOTO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn can_desqueeze(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| DESQUEEZABLE_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn desqueeze_and_save(src: &Path, dest: &Path, ratio: f64) -> Result<()> {
    // For formats we can't process, just copy
    if !can_desqueeze(src) {
        fs::copy(src, dest)?;
        return Ok(());
    }

    let img = image::open(src).with_context(|| format!("Failed to open image: {:?}", src))?;

    let (width, height) = img.dimensions();
    let new_width = (width as f64 * ratio).round() as u32;

    let resized = img.resize_exact(new_width, height, FilterType::Lanczos3);

    resized
        .save(dest)
        .with_context(|| format!("Failed to save desqueezed image: {:?}", dest))?;

    Ok(())
}

fn find_unique_path(path: &Path) -> PathBuf {
    let stem = path.file_stem().unwrap().to_str().unwrap();
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let parent = path.parent().unwrap();

    let mut counter = 1;
    loop {
        let new_name = if extension.is_empty() {
            format!("{}_{}", stem, counter)
        } else {
            format!("{}_{}.{}", stem, counter, extension)
        };
        let new_path = parent.join(new_name);
        if !new_path.exists() {
            return new_path;
        }
        counter += 1;
    }
}
