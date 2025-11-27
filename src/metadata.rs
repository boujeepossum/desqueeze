//! Image processing and metadata preservation utilities.
//!
//! This module handles:
//! - Desqueezing anamorphic images
//! - Preserving EXIF metadata during image transformations
//! - Detecting supported image formats

use anyhow::{Context, Result};
use image::imageops::FilterType;
use image::GenericImageView;
use img_parts::jpeg::Jpeg;
use img_parts::{Bytes, ImageEXIF};
use std::fs;
use std::io::Cursor;
use std::path::Path;

/// Extensions that the image crate can read and write (suitable for desqueezing)
const DESQUEEZABLE_EXTENSIONS: &[&str] =
    &["jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp"];

/// Check if a file can be desqueezed (processed by the image crate)
pub fn can_desqueeze(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| DESQUEEZABLE_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Check if a file is a JPEG (supports EXIF preservation)
fn is_jpeg(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_lowercase().as_str(), "jpg" | "jpeg"))
        .unwrap_or(false)
}

/// Extract EXIF metadata from a JPEG file
fn extract_exif(path: &Path) -> Option<Bytes> {
    if !is_jpeg(path) {
        return None;
    }

    fs::read(path)
        .ok()
        .and_then(|bytes| Jpeg::from_bytes(bytes.into()).ok())
        .and_then(|jpeg| jpeg.exif().map(|e| e.clone()))
}

/// Inject EXIF metadata into a JPEG file
fn inject_exif(path: &Path, exif: Bytes) -> Result<()> {
    let dest_bytes = fs::read(path)
        .with_context(|| format!("Failed to read image for EXIF injection: {:?}", path))?;

    let mut jpeg = Jpeg::from_bytes(dest_bytes.into())
        .map_err(|e| anyhow::anyhow!("Failed to parse JPEG: {}", e))?;

    jpeg.set_exif(Some(exif));

    let mut output = Cursor::new(Vec::new());
    jpeg.encoder()
        .write_to(&mut output)
        .with_context(|| "Failed to encode JPEG with EXIF")?;

    fs::write(path, output.into_inner())
        .with_context(|| format!("Failed to write JPEG with EXIF: {:?}", path))?;

    Ok(())
}

/// Desqueeze an anamorphic image by stretching it horizontally.
///
/// This function:
/// 1. Extracts EXIF metadata from the source (if JPEG)
/// 2. Resizes the image by the given ratio
/// 3. Re-injects the EXIF metadata into the output
///
/// For unsupported formats, the file is simply copied.
pub fn desqueeze_and_save(src: &Path, dest: &Path, ratio: f64) -> Result<()> {
    // For formats we can't process, just copy
    if !can_desqueeze(src) {
        fs::copy(src, dest)?;
        return Ok(());
    }

    // Extract EXIF from source before processing (will be None for non-JPEGs)
    let original_exif = extract_exif(src);

    // Process the image
    let img = image::open(src).with_context(|| format!("Failed to open image: {:?}", src))?;

    let (width, height) = img.dimensions();
    let new_width = (width as f64 * ratio).round() as u32;

    let resized = img.resize_exact(new_width, height, FilterType::Lanczos3);

    // Save the resized image
    resized
        .save(dest)
        .with_context(|| format!("Failed to save desqueezed image: {:?}", dest))?;

    // Re-inject EXIF metadata if we had it
    if let Some(exif_data) = original_exif {
        // Don't fail the whole operation if EXIF injection fails
        if let Err(e) = inject_exif(dest, exif_data) {
            eprintln!("Warning: Failed to preserve EXIF metadata: {}", e);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_can_desqueeze() {
        assert!(can_desqueeze(Path::new("photo.jpg")));
        assert!(can_desqueeze(Path::new("photo.JPEG")));
        assert!(can_desqueeze(Path::new("photo.png")));
        assert!(!can_desqueeze(Path::new("photo.cr2")));
        assert!(!can_desqueeze(Path::new("photo.arw")));
    }

    #[test]
    fn test_is_jpeg() {
        assert!(is_jpeg(Path::new("photo.jpg")));
        assert!(is_jpeg(Path::new("photo.JPEG")));
        assert!(!is_jpeg(Path::new("photo.png")));
        assert!(!is_jpeg(Path::new("photo.gif")));
    }
}
