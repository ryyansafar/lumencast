//! Cross-platform list of connected displays (macOS, Windows, Linux X11/Wayland).

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Display {
    /// Stable-ish name used to remember which display is the projector.
    pub name: String,
    /// Position and size in logical points, in the OS's global desktop coordinates.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub primary: bool,
}

impl Display {
    pub fn label(&self) -> String {
        format!(
            "{} — {}x{}{}",
            self.name,
            (self.width as f32 * self.scale) as u32,
            (self.height as f32 * self.scale) as u32,
            if self.primary { " (main)" } else { "" }
        )
    }
}

/// Lists displays. Returns an empty list (never panics) if the OS refuses.
pub fn list() -> Vec<Display> {
    match display_info::DisplayInfo::all() {
        Ok(all) => all
            .into_iter()
            .enumerate()
            .map(|(i, d)| Display {
                name: if d.friendly_name.trim().is_empty() {
                    if d.name.trim().is_empty() {
                        format!("Display {}", i + 1)
                    } else {
                        d.name.clone()
                    }
                } else {
                    d.friendly_name.clone()
                },
                x: d.x,
                y: d.y,
                width: d.width,
                height: d.height,
                scale: d.scale_factor,
                primary: d.is_primary,
            })
            .collect(),
        Err(e) => {
            log::warn!("could not list displays: {e}");
            Vec::new()
        }
    }
}

/// Finds a display by its remembered name.
pub fn find<'a>(displays: &'a [Display], name: &str) -> Option<&'a Display> {
    displays.iter().find(|d| d.name == name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn listing_displays_does_not_panic() {
        for d in super::list() {
            println!("{d:?}");
        }
    }
}
