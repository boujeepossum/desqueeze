use img_parts::jpeg::Jpeg;
use img_parts::ImageEXIF;
use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: check_exif <path_to_jpeg>");
        std::process::exit(1);
    }
    
    let path = &args[1];
    let bytes = fs::read(path).expect("Failed to read file");
    
    match Jpeg::from_bytes(bytes.into()) {
        Ok(jpeg) => {
            match jpeg.exif() {
                Some(exif) => {
                    println!("EXIF found! {} bytes", exif.len());
                    // Print hex dump of first 50 bytes
                    let preview: Vec<String> = exif.iter().take(50).map(|b| format!("{:02X}", b)).collect();
                    println!("First bytes: {}", preview.join(" "));
                    
                    // Try to find orientation tag
                    if exif.len() > 20 {
                        println!("Looking for orientation...");
                        // Simple search for orientation tag (0x0112)
                        for i in 0..exif.len()-1 {
                            if (exif[i] == 0x01 && exif[i+1] == 0x12) || 
                               (exif[i] == 0x12 && exif[i+1] == 0x01) {
                                println!("  Found orientation tag marker at offset {}", i);
                            }
                        }
                    }
                }
                None => {
                    println!("No EXIF data found in {}", path);
                }
            }
        }
        Err(e) => {
            eprintln!("Failed to parse JPEG: {}", e);
        }
    }
}
