//! What a provider can produce. A tiny bitflags-style set without the
//! `bitflags` dependency.

use std::fmt;
use std::ops::{BitAnd, BitOr, BitOrAssign};

/// A set of capabilities, combined with `|`.
///
/// ```
/// use lumencast_ai::Capabilities;
/// let caps = Capabilities::TEXT | Capabilities::IMAGE;
/// assert!(caps.contains(Capabilities::TEXT));
/// assert!(!caps.contains(Capabilities::VIDEO));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Capabilities(u32);

impl Capabilities {
    pub const NONE: Self = Self(0);
    /// Text / chat completion.
    pub const TEXT: Self = Self(1 << 0);
    /// Tool / function calling.
    pub const TOOLS: Self = Self(1 << 1);
    /// Image generation.
    pub const IMAGE: Self = Self(1 << 2);
    /// Video generation.
    pub const VIDEO: Self = Self(1 << 3);
    /// 3D model generation.
    pub const MODEL3D: Self = Self(1 << 4);
    /// Depth estimation.
    pub const DEPTH: Self = Self(1 << 5);
    /// Segmentation / masking.
    pub const SEGMENTATION: Self = Self(1 << 6);

    const NAMES: [(Self, &'static str); 7] = [
        (Self::TEXT, "text"),
        (Self::TOOLS, "tools"),
        (Self::IMAGE, "image"),
        (Self::VIDEO, "video"),
        (Self::MODEL3D, "model3d"),
        (Self::DEPTH, "depth"),
        (Self::SEGMENTATION, "segmentation"),
    ];

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// True if every flag in `other` is also set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// True if at least one flag of `other` is set in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    /// Lower-case names of the set flags, in declaration order.
    pub fn names(self) -> Vec<&'static str> {
        Self::NAMES.iter().filter(|(flag, _)| self.contains(*flag)).map(|(_, name)| *name).collect()
    }
}

impl BitOr for Capabilities {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Capabilities {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for Capabilities {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl fmt::Debug for Capabilities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Capabilities({})", self.names().join(" | "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_operations() {
        let mut c = Capabilities::TEXT | Capabilities::TOOLS;
        assert!(c.contains(Capabilities::TEXT | Capabilities::TOOLS));
        assert!(!c.contains(Capabilities::IMAGE));
        c.insert(Capabilities::IMAGE);
        c.remove(Capabilities::TOOLS);
        assert_eq!(c.names(), ["text", "image"]);
        assert!(c.intersects(Capabilities::IMAGE | Capabilities::VIDEO));
        assert!(Capabilities::NONE.is_empty());
        assert_eq!(format!("{c:?}"), "Capabilities(text | image)");
    }
}
