use glam::Vec2;

use super::*;
use crate::projection_testkit::{flat, truth, Scene, CAM};

#[test]
fn fitting_recovers_the_light_response() {
    let mut scene = Scene::default();
    let model = scene.learn();
    assert!(model.check().is_ok());
    assert!((model.gamma - 1.15).abs() < 0.08, "the tone curve: {}", model.gamma);
    assert!(model.fit_error < 0.1, "white and grey are predicted: {}", model.fit_error);
    assert!((0.6..0.8).contains(&model.footprint), "the projector lights the middle: {}", model.footprint);
    // Inside the footprint, the response matches the truth (block averages, so a few percent).
    for uv in [Vec2::new(0.5, 0.5), Vec2::new(0.3, 0.4), Vec2::new(0.7, 0.7)] {
        let (m, ambient) = truth(uv);
        let (a, got) = model.at(uv);
        for c in 0..3 {
            assert!((a[c] - ambient[c]).abs() < 0.01, "ambient at {uv}: {a:?} vs {ambient:?}");
            for k in 0..3 {
                let want = m[c][k];
                assert!(
                    (got[c * 3 + k] - want).abs() < 0.03 + 0.08 * want,
                    "M[{c}][{k}] at {uv}: {} vs {want}",
                    got[c * 3 + k]
                );
            }
        }
    }
    // Crosstalk is kept: projector green shows in the camera's red.
    let (_, m) = model.at(Vec2::splat(0.5));
    assert!(m[1] > 0.05, "green into red: {}", m[1]);
}

#[test]
fn fitting_undoes_the_camera_brightening_on_black() {
    let mut scene = Scene::default();
    let truth_model = scene.learn();
    let mut caps = Vec::new();
    for p in LightPattern::ALL {
        // Automatic exposure: brighter on the black pattern, darker on white.
        scene.exposure = [match p {
            LightPattern::Black => 1.5,
            LightPattern::White => 0.8,
            _ => 1.0,
        }; 3];
        let pic = scene.picture(&flat(p.rgb()), &[]);
        caps.push((p, GridPicture::of(CAM.0, CAM.1, &pic, false, LIGHT_GRID, 1)));
    }
    let m = LightModel::fit(1, None, &caps, &scene.to_projector).unwrap();
    let (a0, _) = truth_model.at(Vec2::splat(0.5));
    let (a1, _) = m.at(Vec2::splat(0.5));
    assert!((a1[1] - a0[1]).abs() < 0.2 * a0[1], "ambient corrected: {a1:?} vs {a0:?}");
}

#[test]
fn fitting_refuses_a_camera_that_does_not_see_the_projection() {
    let mut scene = Scene::default();
    let pic = scene.picture(&flat([0, 0, 0]), &[]);
    let g = GridPicture::of(CAM.0, CAM.1, &pic, false, LIGHT_GRID, 1);
    let caps: Vec<(LightPattern, GridPicture)> = LightPattern::ALL.iter().map(|p| (*p, g.clone())).collect();
    assert!(LightModel::fit(1, None, &caps, &scene.to_projector).unwrap_err().contains("did not see"));
    assert!(LightModel::fit(1, None, &caps[..1], &scene.to_projector).unwrap_err().contains("red"));
}

#[test]
fn latency_is_the_first_picture_half_way_there() {
    let samples = [(1.00, 0.10), (1.03, 0.10), (1.07, 0.12), (1.10, 0.40), (1.13, 0.80), (1.17, 0.81)];
    let l = latency_of(1.0, &samples, 0.1, 0.8).unwrap();
    assert!((l - 0.13).abs() < 1e-9, "{l}");
    assert_eq!(latency_of(1.0, &samples, 0.1, 0.11), None, "too small a change to time");
    let down = [(2.0, 0.8), (2.1, 0.7), (2.2, 0.2)];
    assert!((latency_of(2.0, &down, 0.8, 0.1).unwrap() - 0.2).abs() < 1e-9, "darkening counts too");
    assert_eq!(median(&[0.2, 0.1, 0.15]), Some(0.15));
    assert_eq!(median(&[]), None);
}

#[test]
fn models_round_trip_and_name_their_file() {
    let mut scene = Scene::default();
    let m = scene.learn();
    let text = ron::to_string(&m).unwrap();
    assert_eq!(ron::from_str::<LightModel>(&text).unwrap(), m);
    assert_eq!(LightModel::file_name(2, Some("FaceTime HD"), 0xab), "P2-facetime-hd-00000000000000ab.ron");
    let mut bad = m.clone();
    bad.ambient.pop();
    assert!(bad.check().is_err());
    let k = alignment_key(&scene.to_projector);
    assert_eq!(k, alignment_key(&scene.to_projector), "stable");
    assert_ne!(k, alignment_key(&(scene.to_projector * 1.01)), "changes with the alignment");
}
