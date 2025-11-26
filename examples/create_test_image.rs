use image::{Rgb, RgbImage};

fn main() {
    std::fs::create_dir_all("/tmp/test-photos-in").unwrap();
    let img = RgbImage::from_fn(300, 400, |_, _| Rgb([0u8, 0u8, 255u8]));
    img.save("/tmp/test-photos-in/test.jpg").unwrap();
    println!("Created 300x400 test image at /tmp/test-photos-in/test.jpg");
}
