use img_parts::jpeg::Jpeg;
use img_parts::{Bytes, ImageEXIF};
use std::fs;
use std::io::Cursor;

fn main() {
    // Create a simple test image
    let img = image::RgbImage::from_fn(300, 400, |_, _| image::Rgb([0u8, 100u8, 200u8]));

    // Save it first
    let mut jpeg_bytes = Cursor::new(Vec::new());
    img.write_to(&mut jpeg_bytes, image::ImageFormat::Jpeg)
        .unwrap();

    // Now add fake EXIF data to it
    let mut jpeg = Jpeg::from_bytes(Bytes::from(jpeg_bytes.into_inner())).unwrap();

    // Create minimal EXIF with orientation tag (portrait = 6, landscape = 1)
    // This is a minimal valid EXIF segment with orientation = 6 (90° CW rotation = portrait)
    let exif_data: Vec<u8> = vec![
        0x45, 0x78, 0x69, 0x66, 0x00, 0x00, // "Exif\0\0"
        0x4D, 0x4D, // Big endian
        0x00, 0x2A, // TIFF magic
        0x00, 0x00, 0x00, 0x08, // Offset to first IFD
        0x00, 0x01, // Number of directory entries (1)
        0x01, 0x12, // Tag: Orientation (0x0112)
        0x00, 0x03, // Type: SHORT
        0x00, 0x00, 0x00, 0x01, // Count: 1
        0x00, 0x06, 0x00, 0x00, // Value: 6 (rotated 90° CW = portrait)
        0x00, 0x00, 0x00, 0x00, // Next IFD offset (none)
    ];

    jpeg.set_exif(Some(Bytes::from(exif_data)));

    // Write to file
    std::fs::create_dir_all("/tmp/test-exif-in").unwrap();
    let mut output = Cursor::new(Vec::new());
    jpeg.encoder().write_to(&mut output).unwrap();
    fs::write("/tmp/test-exif-in/portrait_photo.jpg", output.into_inner()).unwrap();

    println!("Created test JPEG with EXIF orientation=6 (portrait) at /tmp/test-exif-in/portrait_photo.jpg");
}
