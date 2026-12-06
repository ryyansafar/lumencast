//! The last steps of one camera's people each frame: its person mask fused from segmentation,
//! the projection-aware mask ("Ignore the projection") and the tracker's mask
//! (`lumencast_core::people_fusion`), then people the camera just lost held for a moment with
//! their silhouette (`lumencast_core::people_hold`).

use lumencast_core::people::{CameraPeople, Mask};
use lumencast_core::people_fusion::{fuse_masks, ProjectionMask};
use lumencast_core::people_hold::PeopleHold;

/// What a camera's people go through after its workers.
#[derive(Default)]
pub struct CameraState {
    pub hold: PeopleHold,
    /// The last fusion: (base mask counter, projection-aware counter) → the fused mask.
    fused: Option<(u64, u64, Mask, bool)>,
}

/// The masks a camera's workers made, in the tracking picture.
pub struct WorkerMasks {
    pub seg: Option<Mask>,
    /// Only when there is no segmentation (the fallback).
    pub tracker: Option<Mask>,
}

impl CameraState {
    /// The fused mask (fused again only when an input is new) and whether it rests on the
    /// tracker rather than the segmentation.
    pub fn fuse(&mut self, masks: &WorkerMasks, projection: Option<&ProjectionMask>) -> Option<(Mask, bool)> {
        let Some(p) = projection else {
            self.fused = None;
            return fuse_masks(masks.seg.as_ref(), masks.tracker.as_ref(), None);
        };
        let base = masks.seg.as_ref().or(masks.tracker.as_ref()).map_or(0, |m| m.counter);
        if let Some((b, c, m, fallback)) = &self.fused {
            if *b == base && *c == p.mask.counter {
                return Some((m.clone(), *fallback));
            }
        }
        let out = fuse_masks(masks.seg.as_ref(), masks.tracker.as_ref(), Some(p));
        self.fused = out.as_ref().map(|(m, f)| (base, p.mask.counter, m.clone(), *f));
        out
    }

    /// Holds the people the camera lost (and their silhouettes) for `hold_s` seconds.
    pub fn hold(&mut self, now: f64, view: CameraPeople, hold_s: f32) -> CameraPeople {
        let (people, mask) = self.hold.update(now, view.people, view.mask, hold_s);
        CameraPeople { people, mask, ..view }
    }
}
