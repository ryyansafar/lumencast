//! Writes the printable sheet of tap-mode AprilTags (36h11, tags 0 to 3, 80 mm wide).
//!
//! `cargo run -p lumencast-camera --example apriltag_sheet [out.svg]` (default:
//! docs/guide/apriltag-36h11.svg).

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/guide/apriltag-36h11.svg").to_string());
    match lumencast_camera::tags::sheet_svg(&[0, 1, 2, 3], 80.0) {
        Some(svg) => {
            std::fs::write(&out, svg).unwrap_or_else(|e| panic!("could not write {out}: {e}"));
            println!("wrote {out}");
        }
        None => eprintln!("AprilTags are not available in this build"),
    }
}
