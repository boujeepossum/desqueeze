use image::GenericImageView;

fn main() {
    let orig = image::open("/tmp/test-photos-in/test.jpg").unwrap();
    println!("Original: {}x{}", orig.width(), orig.height());
    
    let dest = image::open("/tmp/test-photos-out/2025-11-26-desqueeze-test/test.jpg").unwrap();
    println!("Desqueezed: {}x{}", dest.width(), dest.height());
    println!("Ratio: {:.2}", dest.width() as f64 / orig.width() as f64);
}
