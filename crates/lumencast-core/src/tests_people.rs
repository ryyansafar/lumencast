//! Tests of the video and people commands, their validation and serde back-compat.

use crate::command_people::{PeopleCmd, NEEDS_EDITOR};
use crate::effects::{Backdrop, Palette, SilhouetteStyle, SpotAt, VideoLoop};
use crate::people_setup::SimMotion;
use crate::source::ReactInput;
use crate::{Command, CoreError, Project, SourceKind};

fn run(p: &mut Project, line: &str) -> Result<String, CoreError> {
    Command::parse(line)?.apply(p)
}

fn first(p: &Project) -> u32 {
    p.projectors[0].surfaces[0].id
}

#[test]
fn video_sources_parse_check_and_set_speed_and_loop() {
    let mut p = Project::default();
    let id = first(&p);
    run(&mut p, &format!("source {id} video clips/My Waves.mp4")).unwrap();
    let kind = &p.surface(id).unwrap().source.kind;
    assert_eq!(*kind, SourceKind::Video { path: "clips/My Waves.mp4".into(), loop_mode: VideoLoop::Loop, speed: 1.0 });
    run(&mut p, &format!("video {id} speed 2.5")).unwrap();
    run(&mut p, &format!("video {id} loop pingpong")).unwrap();
    assert!(matches!(
        p.surface(id).unwrap().source.kind,
        SourceKind::Video { speed, loop_mode: VideoLoop::PingPong, .. } if speed == 2.5
    ));
    assert!(run(&mut p, &format!("video {id} speed 9")).is_err(), "4x at most");
    assert!(run(&mut p, &format!("source {id} video poster.png")).unwrap_err().to_string().contains("MP4"));
    assert_eq!(p.surface(id).unwrap().source.describe(), "Video My Waves.mp4");
    assert!(p.validate().is_ok());
}

#[test]
fn live_commands_never_mutate_and_need_an_editor() {
    let mut p = Project::default();
    for line in [
        "people",
        "phone-camera",
        "phone-camera on",
        "phone-camera off",
        "learn-background",
        "learn-background FaceTime HD Camera",
        "clear 1",
        "play 1",
        "pause S1",
        "seek 1 3.5",
        "video 1 restart",
    ] {
        let c = Command::parse(line).unwrap();
        assert!(c.is_live() && !c.mutates(), "{line}");
        assert_eq!(c.apply(&mut p), Err(CoreError::Invalid(NEEDS_EDITOR.into())), "{line}");
    }
    assert_eq!(Command::parse("phone-camera ON").unwrap(), Command::People(PeopleCmd::PhoneCamera { on: Some(true) }));
    assert!(Command::parse("phone-camera maybe").is_err());
    assert_eq!(
        Command::parse("learn-background Desk cam").unwrap(),
        Command::People(PeopleCmd::LearnBackground { camera: Some("Desk cam".into()) })
    );
}

#[test]
fn sensors_switch_the_sensor_bus_and_are_refused_in_show() {
    let mut p = Project::default();
    assert_eq!(run(&mut p, "sensors").unwrap(), "sensors off");
    assert!(!Command::parse("sensors").unwrap().mutates(), "the report changes nothing");
    let on = run(&mut p, "sensors on").unwrap();
    assert!(on.starts_with("ok sensors on: people from radars") && on.contains("OSC 9000"), "{on}");
    assert!(p.people.sensors);
    assert!(Command::parse("sensors on").unwrap().mutates());
    assert!(!Command::parse("sensors off").unwrap().allowed_in_show(), "a people setting: refused while locked");
    assert!(Command::parse("sensors maybe").is_err());
    run(&mut p, "sensors off").unwrap();
    assert!(!p.people.sensors);
}

#[test]
fn silhouette_settings_are_parsed_ranged_and_applied() {
    let mut p = Project::default();
    let id = first(&p);
    assert!(run(&mut p, &format!("silhouette {id} glow 0.5")).is_err(), "not a silhouette yet");
    run(&mut p, &format!("source {id} silhouette neon")).unwrap();
    for line in [
        format!("silhouette {id} style ripples"),
        format!("silhouette {id} palette lava"),
        format!("silhouette {id} wave-speed 0.8"),
        format!("silhouette {id} echo on"),
        format!("silhouette {id} outline on"),
        format!("silhouette {id} lines 3"),
        format!("silhouette {id} trail 2.5"),
        format!("silhouette {id} threshold 0.3"),
        format!("silhouette {id} backdrop video clips/aurora.mp4"),
    ] {
        run(&mut p, &line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    let SourceKind::Silhouette(fx) = &p.surface(id).unwrap().source.kind else { panic!() };
    assert_eq!((fx.style, fx.palette, fx.lines), (SilhouetteStyle::Ripples, Palette::Lava, 3));
    assert!(fx.echo && fx.outline && fx.wave_speed == 0.8 && fx.trail == 2.5 && fx.threshold == 0.3);
    assert_eq!(fx.backdrop, Backdrop::Video { path: "clips/aurora.mp4".into() });
    assert!(run(&mut p, &format!("silhouette {id} glow 1.5")).is_err());
    assert!(run(&mut p, &format!("silhouette {id} threshold 0.99")).is_err());
    assert!(run(&mut p, &format!("silhouette {id} lines 4")).is_err());
    assert!(run(&mut p, &format!("silhouette {id} wobble 0.5")).unwrap_err().to_string().contains("unknown"));
    assert!(run(&mut p, &format!("source {id} silhouette disco")).is_err());
}

#[test]
fn fx_settings_follow_the_source_and_keep_the_project_valid() {
    let mut p = Project::default();
    let id = first(&p);
    run(&mut p, &format!("source {id} follow-spot")).unwrap();
    run(&mut p, &format!("fx {id} size 0.8")).unwrap();
    run(&mut p, &format!("fx {id} at head")).unwrap();
    run(&mut p, &format!("fx {id} camera Desk cam")).unwrap();
    run(&mut p, &format!("fx {id} mirror off")).unwrap();
    run(&mut p, &format!("fx {id} crop 0.1 0 0.9 1")).unwrap();
    let SourceKind::FollowSpot(fx) = &p.surface(id).unwrap().source.kind else { panic!() };
    assert_eq!((fx.size, fx.at), (0.8, SpotAt::Head));
    assert_eq!(fx.view.camera.as_deref(), Some("Desk cam"));
    assert!(!fx.view.mirror && fx.view.crop == [0.1, 0.0, 0.9, 1.0]);
    assert!(run(&mut p, &format!("fx {id} spacing 0.5")).unwrap_err().to_string().contains("no 'spacing'"));
    let before = p.clone();
    assert!(run(&mut p, &format!("fx {id} crop 0.5 0 0.52 1")).is_err(), "too thin a crop");
    assert_eq!(p, before, "a refused setting leaves the surface alone");
    run(&mut p, &format!("source {id} footsteps")).unwrap();
    run(&mut p, &format!("fx {id} spacing 0.4")).unwrap();
    run(&mut p, &format!("source {id} drawing")).unwrap();
    run(&mut p, &format!("fx {id} brush 0.1")).unwrap();
    run(&mut p, &format!("fx {id} fade 0")).unwrap();
    run(&mut p, &format!("fx {id} camera Desk cam")).unwrap();
    assert!(p.validate().is_ok());
    assert_eq!(p.cameras_in_use(), vec![Some("Desk cam".to_string())], "people sources run their camera");
}

#[test]
fn spray_style_spread_palette_and_drips_parse_apply_and_are_refused_elsewhere() {
    use crate::effects::{BrushStyle, PalettePos};
    let mut p = Project::default();
    let id = first(&p);
    run(&mut p, &format!("source {id} drawing")).unwrap();
    run(&mut p, &format!("fx {id} brush-style spray")).unwrap();
    run(&mut p, &format!("fx {id} spread 0.8")).unwrap();
    run(&mut p, &format!("fx {id} drips on")).unwrap();
    run(&mut p, &format!("fx {id} palette on")).unwrap();
    run(&mut p, &format!("fx {id} palette position top")).unwrap();
    run(&mut p, &format!("fx {id} palette colors #ffffff #000 #ff0066")).unwrap();
    let SourceKind::Drawing(fx) = &p.surface(id).unwrap().source.kind else { panic!() };
    assert_eq!(fx.style, BrushStyle::Spray);
    assert!((fx.spread - 0.8).abs() < 1e-6 && fx.drips);
    assert!(fx.palette.on && fx.palette.position == PalettePos::Top);
    assert_eq!(fx.palette.colors.len(), 3);
    assert_eq!(fx.palette.colors[0], [1.0, 1.0, 1.0], "#ffffff");
    assert_eq!(fx.palette.colors[1], [0.0, 0.0, 0.0], "#000 short form");
    assert!((fx.palette.colors[2][0] - 1.0).abs() < 1e-6, "#ff0066 red channel");
    // Bad inputs are refused and leave the surface alone.
    assert!(run(&mut p, &format!("fx {id} brush-style felt")).unwrap_err().to_string().contains("brush style"));
    assert!(run(&mut p, &format!("fx {id} spread 9")).is_err());
    assert!(run(&mut p, &format!("fx {id} palette colors nope")).unwrap_err().to_string().contains("colour"));
    // The settings belong to the Drawable wall only.
    run(&mut p, &format!("source {id} follow-spot")).unwrap();
    assert!(run(&mut p, &format!("fx {id} brush-style spray")).unwrap_err().to_string().contains("Drawable wall"));
    assert!(run(&mut p, &format!("fx {id} palette on")).unwrap_err().to_string().contains("Drawable wall"));
    assert!(p.validate().is_ok());
}

#[test]
fn tracking_simulation_react_input_and_follow_viewer() {
    let mut p = Project::default();
    let id = first(&p);
    run(&mut p, "tracking FaceTime HD Camera on").unwrap();
    run(&mut p, "pose off").unwrap();
    assert!(p.people.camera(Some("FaceTime HD Camera")).tracking);
    assert!(!p.people.camera(None).pose);
    run(&mut p, "simulate on 4 wave").unwrap();
    assert!(p.people.sim.enabled && p.people.sim.people == 4 && p.people.sim.motion == SimMotion::Wave);
    assert!(run(&mut p, "simulate on 9").is_err());
    assert!(run(&mut p, &format!("react-input {id} people")).is_err(), "React is off");
    run(&mut p, &format!("react {id} on")).unwrap();
    run(&mut p, &format!("react-input {id} nearest")).unwrap();
    assert_eq!(p.surface(id).unwrap().react.as_ref().unwrap().input, ReactInput::Nearest);
    let reply = run(&mut p, &format!("follow-viewer {id} on")).unwrap();
    assert!(reply.contains("calibrate"), "{reply}");
    assert!(p.surface(id).unwrap().world.follow_viewer);
    assert!(p.validate().is_ok());
}

#[test]
fn older_files_and_new_sources_round_trip() {
    let mut p = Project::default();
    let id = first(&p);
    let text = ron::to_string(&p).unwrap();
    assert!(!text.contains("people"), "an untouched people setup is not written");
    for line in [format!("source {id} silhouette echoes"), "simulate on 2".into()] {
        run(&mut p, &line).unwrap();
    }
    let back: Project = ron::from_str(&ron::to_string(&p).unwrap()).unwrap();
    assert_eq!(back, p);
    // A React block from before React inputs existed reads as movement.
    let react: crate::React = ron::from_str("(target: Brightness, sensitivity: 0.5, rest: 0.2, device: None)").unwrap();
    assert_eq!(react.input, ReactInput::Movement);
    // A Silhouette written with only a style gets the defaults for everything else.
    let kind: SourceKind = ron::from_str("Silhouette((style: Neon))").unwrap();
    assert!(matches!(kind, SourceKind::Silhouette(fx) if fx.style == SilhouetteStyle::Neon && fx.view.mirror));
}

#[test]
fn simulated_people_and_virtual_cameras_centre_on_the_wall() {
    use crate::people_setup::{SimSetup, VirtualCamera};
    use crate::people_sim::Crowd;
    use crate::space::{room_target, world_from_room, Space, DEFAULT_ROOM_WALL};
    // Without a measured wall everything assumes the wall the 3D room centres.
    let space = Space::default();
    assert_eq!(space.wall_width(), DEFAULT_ROOM_WALL);
    assert!(world_from_room(glam::Vec3::new(DEFAULT_ROOM_WALL / 2.0, 0.0, 0.0)).x.abs() < 1e-6, "the room's middle");
    let cam = VirtualCamera::default();
    assert_eq!(cam.position.x, DEFAULT_ROOM_WALL / 2.0, "the default camera faces the wall's middle");
    for width in [DEFAULT_ROOM_WALL, 5.0] {
        let setup = SimSetup { people: 6, ..SimSetup::default() };
        let crowd = Crowd::new(&setup, width);
        let xs: Vec<f32> = (0..200).flat_map(|i| crowd.at(i as f32 * 0.37)).map(|p| p.feet().x).collect();
        let mean = xs.iter().sum::<f32>() / xs.len() as f32;
        assert!((mean - width / 2.0).abs() < 0.1 * width, "people centre on a {width} m wall: mean x {mean}");
        assert_eq!(room_target(width).x, width / 2.0);
        let first = VirtualCamera::for_wall("Cam 1".into(), width, 0);
        assert_eq!(first.position.x, width / 2.0);
        let uv = first.calibration().project(room_target(width)).unwrap();
        assert!((uv - glam::Vec2::splat(0.5)).length() < 1e-3, "aimed at the room: {uv}");
        let xs: Vec<f32> = (1..3).map(|i| VirtualCamera::for_wall(format!("Cam {i}"), width, i).position.x).collect();
        assert_eq!(xs, [width / 2.0 - 1.0, width / 2.0 + 1.0], "more cameras to each side in turn");
    }
}

#[test]
fn a_mirrored_camera_is_calibrated_and_tracked_in_the_same_picture() {
    use crate::calib::{self, LensPrior, Match};
    use crate::people::{person_in_room, Keypoint, Person2D, KEYPOINTS, LEFT_ANKLE, RIGHT_ANKLE};
    use crate::people_setup::CameraSetup;
    use crate::space::{CameraCalibration, Intrinsics, Pose};
    use glam::{DVec2, Vec2, Vec3};
    let (w, h) = (1280u32, 720u32);
    let truth = CameraCalibration {
        intrinsics: Intrinsics::from_hfov(w, h, 70.0),
        pose: Some(Pose::look_at(Vec3::new(1.4, 2.2, 5.0), Vec3::new(1.5, 0.8, 1.0))),
        ..CameraCalibration::new("Phone", w, h)
    };
    // The phone streams its selfie view: every picture point arrives flipped left to right.
    let delivered = |p: Vec3| {
        let uv = truth.project(p).unwrap();
        Vec2::new(1.0 - uv.x, uv.y)
    };
    let setup = CameraSetup { camera: Some("Phone".into()), mirror: true, ..CameraSetup::default() };
    // Calibration points clicked in the delivered picture, flipped back for the solve.
    let room: Vec<Vec3> = (0..10)
        .map(|i| {
            Vec3::new(0.3 + 0.3 * i as f32, 0.15 * (i % 4) as f32 + 0.4 * (i % 2) as f32, 0.6 + 0.25 * (i % 5) as f32)
        })
        .collect();
    let px = |uv: Vec2| DVec2::new(uv.x as f64 * w as f64, uv.y as f64 * h as f64);
    let matches: Vec<Match> =
        room.iter().map(|p| Match { room: p.as_dvec3(), px: px(setup.tracking_point(delivered(*p))) }).collect();
    let s = calib::solve_auto(&matches, &LensPrior::camera((w, h), 70.0)).expect("solves in the tracking picture");
    assert!(s.rms_px < 0.5, "a true pinhole once flipped back: {} px", s.rms_px);
    let solved = CameraCalibration {
        intrinsics: Intrinsics::from_lens(w, h, &s.lens),
        pose: Some(Pose {
            rotation: glam::Quat::from_mat3(&s.rotation.as_mat3()).normalize(),
            position: s.position.as_vec3(),
        }),
        ..CameraCalibration::new("Phone", w, h)
    };
    // A person standing at `feet`, found by tracking in the delivered (mirrored) picture.
    let feet = Vec3::new(2.1, 0.0, 1.7);
    let mut kps = [Keypoint::new(0.0, 0.0, 0.0); KEYPOINTS];
    for (j, dx) in [(LEFT_ANKLE, 0.1), (RIGHT_ANKLE, -0.1)] {
        let uv = delivered(feet + Vec3::new(dx, crate::people::ANKLE_HEIGHT, 0.0));
        // In a mirror image the person's left ankle shows where the right one would be.
        let k = if j == LEFT_ANKLE { RIGHT_ANKLE } else { LEFT_ANKLE };
        kps[k] = Keypoint::new(uv.x, uv.y, 0.9);
    }
    let at = delivered(feet);
    let seen = Person2D {
        id: 1,
        centroid: at,
        feet: at,
        bbox: [at - Vec2::splat(0.05), at + Vec2::splat(0.05)],
        velocity: Vec2::ZERO,
        keypoints: Some(kps),
        confidence: 0.9,
    };
    let tracked = setup.tracking_person(seen);
    let r = person_in_room(&solved, &tracked).expect("placed");
    assert!(r.feet.distance(feet) < 0.02, "Mirror on: the feet land where they are ({:?})", r.feet);
    assert_eq!(setup.tracking_point(setup.tracking_point(at)), at, "its own inverse");
    // Calibrating on the picture as delivered (the old way) disagrees with the tracking.
    let raw: Vec<Match> = room.iter().map(|p| Match { room: p.as_dvec3(), px: px(delivered(*p)) }).collect();
    let off = calib::solve_auto(&raw, &LensPrior::camera((w, h), 70.0)).map_or(true, |s| {
        let cal = CameraCalibration {
            intrinsics: Intrinsics::from_lens(w, h, &s.lens),
            pose: Some(Pose {
                rotation: glam::Quat::from_mat3(&s.rotation.as_mat3()).normalize(),
                position: s.position.as_vec3(),
            }),
            ..CameraCalibration::new("Phone", w, h)
        };
        s.rms_px > 2.0 || person_in_room(&cal, &tracked).is_none_or(|r| r.feet.distance(feet) > 0.2)
    });
    assert!(off, "the unflipped calibration does not fit the tracked people");
}

#[test]
fn the_drawing_camera_is_kept_per_projector() {
    use crate::draw_setup::DrawWhen;
    let mut p = Project::default();
    let id = p.projectors[0].surfaces[0].id;
    let run = |p: &mut Project, line: &str| Command::parse(line).and_then(|c| c.apply(p));
    assert!(run(&mut p, &format!("fx {id} draw-camera Wall cam"))
        .unwrap_err()
        .to_string()
        .contains("not a Drawable wall"));
    run(&mut p, &format!("source {id} drawing")).unwrap();
    let reply = run(&mut p, &format!("fx {id} draw-camera Wall cam")).unwrap();
    assert!(
        reply.contains("P1 drawing camera: Wall cam") && reply.contains("align-camera 1 Wall cam touch"),
        "{reply}"
    );
    run(&mut p, &format!("fx {id} draw-when touching")).unwrap();
    run(&mut p, &format!("fx {id} cursor off")).unwrap();
    let d = p.people.draw(1).unwrap();
    assert_eq!((d.camera.as_deref(), d.when, d.cursor), (Some("Wall cam"), DrawWhen::Touching, false));
    assert!(run(&mut p, "list").unwrap().contains("P1 drawing camera: Wall cam, draw when touching wall"));
    run(&mut p, &format!("fx {id} draw-camera default")).unwrap();
    assert_eq!(p.people.draw(1).unwrap().camera, None);
    run(&mut p, &format!("fx {id} draw-camera auto")).unwrap();
    assert!(p.people.drawing.is_empty(), "auto: no drawing camera");
    assert!(run(&mut p, &format!("fx {id} draw-when sometimes")).is_err());
    let text = ron::to_string(&p).unwrap();
    assert!(!text.contains("drawing:"), "nothing saved while Auto");
}

#[test]
fn ignoring_the_projection_and_holding_people_are_saved_settings() {
    let mut p = Project::default();
    assert_eq!(p.people.hold_s, 1.0, "people are held a second by default");
    assert!(run(&mut p, "people-hold").unwrap().contains("1.0 s"));
    assert!(!Command::parse("people-hold").unwrap().mutates(), "a report");
    run(&mut p, "people-hold 0.4").unwrap();
    assert_eq!(p.people.hold_s, 0.4);
    assert!(run(&mut p, "people-hold 0").unwrap().contains("dropped at once"));
    assert!(run(&mut p, "people-hold 9").is_err(), "3 s at most");
    run(&mut p, "people-mask 1 ignore-projection on").unwrap();
    assert!(p.people.mask(1).unwrap().ignore_projection);
    assert!(p.people.mask(1).unwrap().describe().contains("ignores the projection"));
    assert!(run(&mut p, "people-mask 1 ignore-projection maybe").is_err());
    assert!(!Command::parse("people-mask 1 ignore-projection off").unwrap().allowed_in_show());
    // Learning the light is live: it needs the editor and never changes the project.
    let light = Command::parse("align-camera 1 Desk cam light").unwrap();
    assert!(light.is_live() && !light.mutates());
    assert!(light.apply(&mut p).unwrap_err().to_string().contains(NEEDS_EDITOR));
    // Older projects have neither; saving the defaults writes neither.
    let fresh = ron::to_string(&Project::default().people).unwrap();
    assert!(!fresh.contains("hold_s") && !fresh.contains("ignore_projection"));
    let back: crate::people_setup::PeopleSetup = ron::from_str("(sensors: true)").unwrap();
    assert_eq!(back.hold_s, 1.0);
}
