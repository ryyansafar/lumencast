//! Tries the ways nokhwa can open the first camera and prints what each one says.
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};

fn main() {
    let tries: Vec<(&str, RequestedFormatType)> = vec![
        ("None", RequestedFormatType::None),
        ("AbsoluteHighestFrameRate", RequestedFormatType::AbsoluteHighestFrameRate),
        ("AbsoluteHighestResolution", RequestedFormatType::AbsoluteHighestResolution),
    ];
    for (name, t) in tries {
        let req = RequestedFormat::new::<RgbFormat>(t);
        match nokhwa::Camera::new(CameraIndex::Index(0), req) {
            Ok(mut cam) => {
                println!("{name}: opened as {}", cam.camera_format());
                match cam.compatible_camera_formats() {
                    Ok(f) => println!(
                        "  {} formats, first few: {:?}",
                        f.len(),
                        f.iter().take(6).map(|x| x.to_string()).collect::<Vec<_>>()
                    ),
                    Err(e) => println!("  formats error: {e}"),
                }
            }
            Err(e) => println!("{name}: {e}"),
        }
    }
}
