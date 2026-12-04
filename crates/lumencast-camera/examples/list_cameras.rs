//! Prints the cameras Lumencast can see: `cargo run -p lumencast-camera --example list_cameras`.

fn main() {
    match lumencast_camera::list_devices() {
        Ok(found) if found.is_empty() => println!("no cameras found"),
        Ok(found) => found.iter().for_each(|d| println!("{d:?}")),
        Err(e) => println!("error: {e}"),
    }
    println!("permission: {:?}", lumencast_camera::permission());
}
