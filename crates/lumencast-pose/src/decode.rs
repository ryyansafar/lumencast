//! Model outputs → [`PersonPose`]s in normalized picture coordinates.

use glam::Vec2;

use crate::letterbox::Letterbox;
use crate::{Keypoint, PersonPose, PoseError, Rect, KEYPOINTS};

/// Thresholds applied while decoding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub score: f32,
    pub keypoint: f32,
    pub nms_iou: f32,
    pub max_people: usize,
}

fn keypoint(lb: &Letterbox, model_px: Vec2, score: f32, threshold: f32) -> Keypoint {
    let p = lb.to_normalized(model_px);
    Keypoint { x: p.x, y: p.y, score: if score >= threshold { score.min(1.0) } else { 0.0 } }
}

fn bbox(lb: &Letterbox, min: Vec2, max: Vec2) -> Rect {
    Rect::new(lb.to_normalized(min).clamp(Vec2::ZERO, Vec2::ONE), lb.to_normalized(max).clamp(Vec2::ZERO, Vec2::ONE))
}

fn dims(shape: &[i64], want: &[Option<i64>], what: &str) -> Result<usize, PoseError> {
    let ok = shape.len() == want.len() && shape.iter().zip(want).all(|(&d, w)| d >= 0 && w.is_none_or(|w| w == d));
    if ok {
        Ok(shape.get(1).copied().unwrap_or(0) as usize)
    } else {
        Err(PoseError::UnexpectedOutput(format!("{what} has shape {shape:?}, expected {want:?}")))
    }
}

/// RTMO (OpenMMLab end-to-end export): `dets [1, N, 5]` (x1, y1, x2, y2, score) and
/// `keypoints [1, N, 17, 3]` (x, y, score), in model input pixels. The export already ran NMS
/// on the boxes; [`finish`] still drops leftover overlaps.
pub(crate) fn rtmo(
    dets: (&[i64], &[f32]),
    kpts: (&[i64], &[f32]),
    lb: &Letterbox,
    limits: Limits,
    out: &mut Vec<PersonPose>,
) -> Result<(), PoseError> {
    out.clear();
    let n = dims(dets.0, &[Some(1), None, Some(5)], "dets")?;
    let nk = dims(kpts.0, &[Some(1), None, Some(KEYPOINTS as i64), Some(3)], "keypoints")?;
    if n != nk || dets.1.len() < n * 5 || kpts.1.len() < n * KEYPOINTS * 3 {
        return Err(PoseError::UnexpectedOutput(format!("{n} boxes but {nk} keypoint sets")));
    }
    let boxes = dets.1.as_chunks::<5>().0;
    let sets = kpts.1.as_chunks::<{ KEYPOINTS * 3 }>().0;
    for (d, k) in boxes.iter().zip(sets).take(n) {
        let score = d[4];
        if score.is_nan() || score < limits.score {
            continue;
        }
        let mut pose = PersonPose {
            bbox: bbox(lb, Vec2::new(d[0], d[1]), Vec2::new(d[2], d[3])),
            score: score.min(1.0),
            ..Default::default()
        };
        for (kp, v) in pose.keypoints.iter_mut().zip(k.as_chunks::<3>().0) {
            *kp = keypoint(lb, Vec2::new(v[0], v[1]), v[2], limits.keypoint);
        }
        out.push(pose);
    }
    finish(out, limits);
    Ok(())
}

/// MoveNet MultiPose: `output_0 [1, 6, 56]`: per person 17 × (y, x, score) then (ymin, xmin,
/// ymax, xmax, score), normalized to the model input.
pub(crate) fn movenet(
    output: (&[i64], &[f32]),
    lb: &Letterbox,
    limits: Limits,
    out: &mut Vec<PersonPose>,
) -> Result<(), PoseError> {
    out.clear();
    let n = dims(output.0, &[Some(1), None, Some(56)], "output_0")?;
    let size = Vec2::new(lb.dst.0 as f32, lb.dst.1 as f32);
    for d in output.1.as_chunks::<56>().0.iter().take(n) {
        let score = d[55];
        if score.is_nan() || score < limits.score {
            continue;
        }
        let mut pose = PersonPose {
            bbox: bbox(lb, Vec2::new(d[52], d[51]) * size, Vec2::new(d[54], d[53]) * size),
            score: score.min(1.0),
            ..Default::default()
        };
        for (kp, v) in pose.keypoints.iter_mut().zip(d[..KEYPOINTS * 3].as_chunks::<3>().0) {
            *kp = keypoint(lb, Vec2::new(v[1], v[0]) * size, v[2], limits.keypoint);
        }
        out.push(pose);
    }
    finish(out, limits);
    Ok(())
}

/// Best first, overlapping duplicates removed, at most `max_people`.
fn finish(people: &mut Vec<PersonPose>, limits: Limits) {
    nms(people, limits.nms_iou);
    people.truncate(limits.max_people);
}

/// Greedy non-maximum suppression in place: sorts best first, then drops every person whose
/// box overlaps a better one by more than `iou`. Allocation-free.
pub(crate) fn nms(people: &mut Vec<PersonPose>, iou: f32) {
    people.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept = 0;
    for i in 0..people.len() {
        let candidate = people[i];
        if people[..kept].iter().all(|k| k.bbox.iou(&candidate.bbox) <= iou) {
            people[kept] = candidate;
            kept += 1;
        }
    }
    people.truncate(kept);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits { score: 0.3, keypoint: 0.3, nms_iou: 0.65, max_people: 8 };

    fn person(x0: f32, y0: f32, x1: f32, y1: f32, score: f32) -> PersonPose {
        PersonPose { bbox: Rect::new(Vec2::new(x0, y0), Vec2::new(x1, y1)), score, ..Default::default() }
    }

    #[test]
    fn nms_keeps_the_best_of_overlapping_people() {
        let mut v = vec![
            person(0.0, 0.0, 0.2, 0.5, 0.6),
            person(0.01, 0.0, 0.21, 0.5, 0.9),
            person(0.5, 0.0, 0.7, 0.5, 0.7),
            person(0.1, 0.0, 0.3, 0.5, 0.8),
        ];
        nms(&mut v, 0.65);
        let scores: Vec<f32> = v.iter().map(|p| p.score).collect();
        // 0.6 overlaps 0.9 almost completely; 0.8 overlaps it by a third, so it stays.
        assert_eq!(scores, vec![0.9, 0.8, 0.7]);
        let mut none: Vec<PersonPose> = Vec::new();
        nms(&mut none, 0.5);
        assert!(none.is_empty());
    }

    #[test]
    fn rtmo_outputs_are_unletterboxed_and_thresholded() {
        // A 1280x720 picture in a 640x640 input: scale 0.5, picture starts at y = 140.
        let lb = Letterbox::fit((1280, 720), (640, 640));
        let mut dets = vec![100.0, 160.0, 300.0, 480.0, 0.9];
        dets.extend([0.0, 0.0, 10.0, 10.0, 0.1]); // below the person threshold
        let mut kpts = vec![0.0; 2 * KEYPOINTS * 3];
        for (j, v) in kpts.as_chunks_mut::<3>().0.iter_mut().take(KEYPOINTS).enumerate() {
            *v = [320.0, 140.0 + 20.0 * j as f32, if j == 3 { 0.1 } else { 0.8 }];
        }
        let mut out = Vec::new();
        rtmo((&[1, 2, 5], &dets), (&[1, 2, 17, 3], &kpts), &lb, LIMITS, &mut out).unwrap();
        assert_eq!(out.len(), 1);
        let p = out[0];
        assert!((p.bbox.min - Vec2::new(200.0 / 1280.0, 40.0 / 720.0)).length() < 1e-6);
        assert!((p.bbox.max - Vec2::new(600.0 / 1280.0, 680.0 / 720.0)).length() < 1e-6);
        assert!((p.keypoints[0].pos() - Vec2::new(0.5, 0.0)).length() < 1e-6);
        assert!((p.keypoints[1].pos() - Vec2::new(0.5, 40.0 / 720.0)).length() < 1e-6);
        assert_eq!(p.keypoints[3].score, 0.0, "below the keypoint threshold");
        assert_eq!(p.keypoints[4].score, 0.8);
    }

    #[test]
    fn movenet_outputs_swap_yx_and_unletterbox() {
        // A 512x256 picture in a 256x256 input: scale 0.5, picture starts at y = 64.
        let lb = Letterbox::fit((512, 256), (256, 256));
        let mut d = vec![0.0f32; 6 * 56];
        let p = &mut d[..56];
        for v in p[..51].as_chunks_mut::<3>().0 {
            *v = [0.5, 0.25, 0.9]; // y, x, score
        }
        p[51..56].copy_from_slice(&[0.25, 0.0, 0.75, 0.5, 0.8]);
        let mut out = Vec::new();
        movenet((&[1, 6, 56], &d), &lb, LIMITS, &mut out).unwrap();
        assert_eq!(out.len(), 1, "the five empty slots score 0");
        let k = out[0].keypoints[0];
        // Model (64, 128) → picture (128, 128) → normalized (0.25, 0.5).
        assert!((k.pos() - Vec2::new(0.25, 0.5)).length() < 1e-6, "{k:?}");
        assert!((out[0].bbox.min - Vec2::new(0.0, 0.0)).length() < 1e-6);
        assert!((out[0].bbox.max - Vec2::new(0.5, 1.0)).length() < 1e-6);
    }

    #[test]
    fn wrong_shapes_are_errors_not_panics() {
        let lb = Letterbox::fit((10, 10), (32, 32));
        let mut out = Vec::new();
        assert!(rtmo((&[1, 2, 4], &[0.0; 8]), (&[1, 2, 17, 3], &[0.0; 102]), &lb, LIMITS, &mut out).is_err());
        assert!(rtmo((&[1, 2, 5], &[0.0; 10]), (&[1, 3, 17, 3], &[0.0; 153]), &lb, LIMITS, &mut out).is_err());
        assert!(movenet((&[1, 6, 55], &[0.0; 330]), &lb, LIMITS, &mut out).is_err());
        rtmo((&[1, 0, 5], &[]), (&[1, 0, 17, 3], &[]), &lb, LIMITS, &mut out).unwrap();
        assert!(out.is_empty());
    }
}
