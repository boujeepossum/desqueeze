use anyhow::{Context, Result};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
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

    // Create multi-progress for showing multiple concurrent operations
    let multi_progress = MultiProgress::new();

    // Main progress bar
    let main_pb = multi_progress.add(ProgressBar::new(total));
    main_pb.set_style(
        ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})",
            )
            .unwrap()
            .progress_chars("#>-"),
    );

    // Mutex for thread-safe writes to imported.txt
    let imported_file_mutex = Mutex::new(());

    // Mutex for unique path generation (avoid race conditions on dest files)
    let dest_mutex = Mutex::new(());

    // Atomic counters for results
    let imported_count = AtomicUsize::new(0);
    let skipped_count = AtomicUsize::new(0);

    // Style for individual file progress bars
    let file_style = ProgressStyle::default_spinner()
        .template("  {spinner:.blue} {msg}")
        .unwrap();

    // Process photos in parallel
    photos_to_import.par_iter().for_each(|entry| {
        let path = entry.path();
        let file_name = path.file_name().unwrap();
        let file_name_str = file_name.to_string_lossy().to_string();

        // Create a spinner for this file
        let file_pb = multi_progress.add(ProgressBar::new_spinner());
        file_pb.set_style(file_style.clone());
        file_pb.set_message(file_name_str.to_string());
        file_pb.enable_steady_tick(std::time::Duration::from_millis(100));

        let canonical_path = path
            .canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_string();

        // Determine unique destination path under lock to avoid race conditions
        let final_dest = {
            let _lock = dest_mutex.lock().unwrap();
            let dest_path = dest_folder.join(file_name);
            if dest_path.exists() {
                find_unique_path(&dest_path)
            } else {
                dest_path
            }
        };

        let result = if let Some(ratio) = desqueeze {
            crate::metadata::desqueeze_and_save(path, &final_dest, ratio)
        } else {
            fs::copy(path, &final_dest)
                .map(|_| ())
                .map_err(|e| e.into())
        };

        match result {
            Ok(_) => {
                // Record this file as imported (thread-safe)
                {
                    let _lock = imported_file_mutex.lock().unwrap();
                    if let Err(e) = append_to_imported_file(&canonical_path) {
                        file_pb.set_message(format!("{} - Warning: {}", file_name_str, e));
                    }
                }
                imported_count.fetch_add(1, Ordering::Relaxed);
                file_pb.finish_and_clear();
            }
            Err(e) => {
                file_pb.set_message(format!("{} - Failed: {}", file_name_str, e));
                file_pb.finish();
                skipped_count.fetch_add(1, Ordering::Relaxed);
            }
        }

        main_pb.inc(1);
    });

    main_pb.finish_with_message("done");

    let final_imported = imported_count.load(Ordering::Relaxed);
    let final_skipped = skipped_count.load(Ordering::Relaxed);

    println!("\nImport complete!");
    println!("  Imported: {} photos", final_imported);
    if already_imported_count > 0 {
        println!(
            "  Already imported: {} photos (skipped)",
            already_imported_count
        );
    }
    if final_skipped > 0 {
        println!("  Failed: {} files", final_skipped);
    }

    Ok(())
}

fn is_photo_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| PHOTO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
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
