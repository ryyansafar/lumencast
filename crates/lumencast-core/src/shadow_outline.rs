//! "Shadow outline": a per-projector effect that draws around the shadows people cast on the
//! wall, live: a glow, a neon line, rippling contours, sparks or an echo of past outlines.
//!
//! It lives next to "Don't light people" ([`crate::people_mask`]) because it uses the very same
//! mask: the camera's person mask mapped onto this projector's image, held and pushed ahead by
//! `people_mask_fx`. The outline is drawn **outside** the body, past the mask's Grow margin, so
//! the outline itself never lands on people. It works with the mask on (the shadow is black
//! inside) or off (the picture still lands on people), and can fill the shadow with its colour.

use serde::{Deserialize, Serialize};

use crate::surface::check_range;

/// Thickness in projector pixels at 1080 lines.
pub const THICKNESS_RANGE: (f32, f32) = (1.0, 80.0);
/// Speed (a multiplier of the style's own motion).
pub const SPEED_RANGE: (f32, f32) = (0.0, 4.0);

/// How the outline looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutlineStyle {
    /// A soft coloured halo just outside the shadow's edge.
    #[default]
    Glow,
    /// A crisp bright line on the edge.
    Neon,
    /// Rings rippling outward from the edge.
    Contours,
    /// Sparks thrown off the edge, more when people move.
    Sparks,
    /// Fading copies of the outlines of the last moments.
    Echo,
}

impl OutlineStyle {
    pub const ALL: [OutlineStyle; 5] =
        [OutlineStyle::Glow, OutlineStyle::Neon, OutlineStyle::Contours, OutlineStyle::Sparks, OutlineStyle::Echo];

    pub fn label(self) -> &'static str {
        match self {
            OutlineStyle::Glow => "Glow",
            OutlineStyle::Neon => "Neon",
            OutlineStyle::Contours => "Contours",
            OutlineStyle::Sparks => "Sparks",
            OutlineStyle::Echo => "Echo",
        }
    }

    /// The command word (`glow`, `neon`, ...).
    pub fn word(self) -> &'static str {
        match self {
            OutlineStyle::Glow => "glow",
            OutlineStyle::Neon => "neon",
            OutlineStyle::Contours => "contours",
            OutlineStyle::Sparks => "sparks",
            OutlineStyle::Echo => "echo",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        let w = word.to_ascii_lowercase();
        let w = w.as_str();
        Self::ALL.into_iter().find(|s| s.word() == w).or(match w {
            "line" | "neon-line" => Some(OutlineStyle::Neon),
            "rings" | "ripples" => Some(OutlineStyle::Contours),
            "particles" => Some(OutlineStyle::Sparks),
            "echoes" | "trail" => Some(OutlineStyle::Echo),
            _ => None,
        })
    }

    /// The number the shader switches on.
    pub fn index(self) -> u32 {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as u32
    }
}

/// Where the outline's colour comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutlineColor {
    /// [`ShadowOutline::rgb`].
    Fixed,
    /// A gradient of deep neon colours that cycles over time.
    #[default]
    Cycle,
    /// The projected picture just outside the edge.
    Content,
}

impl OutlineColor {
    pub const ALL: [OutlineColor; 3] = [OutlineColor::Fixed, OutlineColor::Cycle, OutlineColor::Content];

    pub fn label(self) -> &'static str {
        match self {
            OutlineColor::Fixed => "Colour",
            OutlineColor::Cycle => "Cycle",
            OutlineColor::Content => "From picture",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            OutlineColor::Fixed => "fixed",
            OutlineColor::Cycle => "cycle",
            OutlineColor::Content => "content",
        }
    }

    pub fn index(self) -> u32 {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0) as u32
    }
}

/// One projector's shadow outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShadowOutline {
    pub projector: u32,
    pub enabled: bool,
    pub style: OutlineStyle,
    pub color: OutlineColor,
    /// The fixed colour (linear 0..1), and the fallback where the picture is black.
    pub rgb: [f32; 3],
    /// 0..1.
    pub strength: f32,
    /// Line width, halo size or spark size, in projector pixels at 1080 lines.
    pub thickness: f32,
    /// How fast it moves: ripples, colour cycling, sparks (0 holds it still).
    pub speed: f32,
    /// Wash the shadow itself with the outline's colour. That light lands on people.
    pub fill: bool,
}

impl Default for ShadowOutline {
    fn default() -> Self {
        Self {
            projector: 1,
            enabled: false,
            style: OutlineStyle::Glow,
            color: OutlineColor::Cycle,
            rgb: [0.1, 0.8, 1.0],
            strength: 0.9,
            thickness: 8.0,
            speed: 1.0,
            fill: false,
        }
    }
}

impl ShadowOutline {
    pub fn new(projector: u32) -> Self {
        Self { projector, ..Self::default() }
    }

    pub fn check(&self) -> Result<(), String> {
        let what = format!("P{} shadow outline", self.projector);
        check_range(&format!("{what} strength"), self.strength, 0.0, 1.0)?;
        check_range(&format!("{what} thickness"), self.thickness, THICKNESS_RANGE.0, THICKNESS_RANGE.1)?;
        check_range(&format!("{what} speed"), self.speed, SPEED_RANGE.0, SPEED_RANGE.1)?;
        for c in self.rgb {
            check_range(&format!("{what} colour"), c, 0.0, 1.0)?;
        }
        Ok(())
    }

    /// One line for `list` and replies: `P1 shadow outline on: glow, cycle, 8 px, strength 0.90`.
    pub fn describe(&self) -> String {
        let on = if self.enabled { "on" } else { "off" };
        let color = match self.color {
            OutlineColor::Fixed => format!("colour {:.2} {:.2} {:.2}", self.rgb[0], self.rgb[1], self.rgb[2]),
            other => other.word().to_string(),
        };
        let fill = if self.fill { ", fills the shadow" } else { "" };
        format!(
            "P{} shadow outline {on}: {}, {color}, {:.0} px, strength {:.2}, speed {:.2}{fill}",
            self.projector,
            self.style.word(),
            self.thickness,
            self.strength,
            self.speed
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_parse_and_settings_check() {
        for s in OutlineStyle::ALL {
            assert_eq!(OutlineStyle::parse(s.word()), Some(s));
            assert_eq!(OutlineStyle::ALL[s.index() as usize], s);
        }
        assert_eq!(OutlineStyle::parse("Ripples"), Some(OutlineStyle::Contours));
        assert_eq!(OutlineStyle::parse("plaid"), None);
        let mut o = ShadowOutline::new(2);
        assert!(o.check().is_ok());
        assert!(o.describe().starts_with("P2 shadow outline off: glow, cycle, 8 px"), "{}", o.describe());
        o.thickness = 0.0;
        assert!(o.check().is_err());
        o.thickness = 8.0;
        o.rgb = [2.0, 0.0, 0.0];
        assert!(o.check().is_err());
        let text = ron::to_string(&ShadowOutline::new(3)).unwrap();
        assert_eq!(ron::from_str::<ShadowOutline>(&text).unwrap(), ShadowOutline::new(3));
        assert_eq!(ron::from_str::<ShadowOutline>("(projector: 4)").unwrap(), ShadowOutline::new(4));
    }
}
