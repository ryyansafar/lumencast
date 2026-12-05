use std::time::Duration;

use crate::cue::{format_number, parse_number, CueList, Look, DEFAULT_FADE};
use crate::cue_player::{blend, ease, interpolates, Blend, CuePlayer};
use crate::{Command, CoreError, Pattern, Project, ReactTarget, ScenePreset, Shape, SourceKind, NEEDS_PLAYER};

const OLD_FILE: &str = include_str!("fixtures/format2_patterns_only.ron");
const BEFORE_SCENES: &str = include_str!("fixtures/format2_before_scenes.ron");

fn run(p: &mut Project, line: &str) -> Result<String, CoreError> {
    Command::parse(line).and_then(|c| c.apply(p))
}

/// Two surfaces on one projector, S1 and S2, both plain solid colours.
fn two_surfaces() -> Project {
    let mut p = Project::default();
    let pid = p.projectors[0].id;
    p.add_quad(pid, "Right", Shape::default_quad_corners()).unwrap();
    for line in ["pattern 1 solid", "pattern 2 solid", "color 1 1 0 0", "color 2 0 1 0"] {
        run(&mut p, line).unwrap();
    }
    p
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn colour(p: &Project, id: u32) -> [f32; 3] {
    p.surface(id).unwrap().source.color_a
}

/// The project the outputs show at `now`.
fn frame(player: &CuePlayer, p: &Project, now: f64) -> (Project, Vec<crate::Layer>) {
    let mut out = p.clone();
    let layers = player.apply_frame(&mut out, now);
    (out, layers)
}

#[test]
fn a_look_never_holds_geometry() {
    let mut p = two_surfaces();
    run(&mut p, "lock 1 on").unwrap();
    run(&mut p, "role 2 mask").unwrap();
    run(&mut p, "viewer 1 6 1.5").unwrap();
    let looks = p.capture_looks(None);
    let text = ron::to_string(&looks).unwrap();
    for word in ["corners", "points", "shape", "locked", "role", "world", "viewer", "Quad"] {
        assert!(!text.contains(word), "a look must not store '{word}': {text}");
    }
    // Firing a cue after the mapping moved leaves the new mapping alone.
    run(&mut p, "cue-record 1 Start").unwrap();
    run(&mut p, "corner 1 0 0.2 0.25").unwrap();
    run(&mut p, "color 1 0 0 1").unwrap();
    let shape = p.surface(1).unwrap().shape.clone();
    let mut player = CuePlayer::default();
    player.jump(&p.cues, &p, 1.0, 0.0).unwrap();
    let (out, _) = frame(&player, &p, 10.0);
    assert_eq!(out.surface(1).unwrap().shape, shape, "geometry is never part of a cue");
    assert!(out.surface(1).unwrap().locked && out.surface(2).unwrap().is_mask());
    assert_eq!(colour(&out, 1), [1.0, 0.0, 0.0], "the look comes back");
    assert!(player.commit(&mut p));
    assert_eq!((colour(&p, 1), &p.surface(1).unwrap().shape), ([1.0, 0.0, 0.0], &shape));
}

#[test]
fn only_selected_surfaces_are_captured() {
    let p = two_surfaces();
    let looks = p.capture_looks(Some(&[2, 99]));
    assert_eq!(looks.keys().copied().collect::<Vec<_>>(), [2]);
    assert_eq!(looks[&2], Look::of(p.surface(2).unwrap()));
}

#[test]
fn go_back_and_jump_step_through_the_list() {
    let mut p = two_surfaces();
    run(&mut p, "cue-record 1 Red").unwrap();
    run(&mut p, "color 1 0 0 1").unwrap();
    run(&mut p, "cue-record 2 Blue").unwrap();
    run(&mut p, "color 1 1 1 0").unwrap();
    run(&mut p, "cue-record 2.5 Yellow").unwrap();
    for n in [1.0, 2.0, 2.5] {
        run(&mut p, &format!("cue-fade {} 0", format_number(n))).unwrap();
    }
    let mut pl = CuePlayer::default();
    assert!(pl.back(&p.cues, &p, 0.0).is_err(), "nothing to go back to");
    assert_eq!(pl.go(&p.cues, &p, 0.0).unwrap().label, "Cue 1 'Red'");
    assert_eq!(colour(&frame(&pl, &p, 0.0).0, 1), [1.0, 0.0, 0.0]);
    assert_eq!(pl.go(&p.cues, &p, 1.0).unwrap().label, "Cue 2 'Blue'");
    assert_eq!(colour(&frame(&pl, &p, 1.0).0, 1), [0.0, 0.0, 1.0]);
    pl.go(&p.cues, &p, 2.0).unwrap();
    assert!(pl.go(&p.cues, &p, 3.0).unwrap_err().contains("last cue"));
    assert_eq!(pl.back(&p.cues, &p, 4.0).unwrap().label, "Cue 2 'Blue'");
    assert_eq!(pl.jump(&p.cues, &p, 1.0, 5.0).unwrap().label, "Cue 1 'Red'");
    assert!(pl.jump(&p.cues, &p, 7.0, 5.0).unwrap_err().contains("no cue 7"));
    assert_eq!(pl.current, p.cues.by_number(1.0).map(|c| c.id));
    assert_eq!(pl.previous, p.cues.by_number(2.0).map(|c| c.id));
    assert_eq!(pl.next_cue(&p.cues), p.cues.by_number(2.0).map(|c| c.id));
    // Deleting the current cue: GO still knows where it was.
    let one = p.cues.by_number(1.0).unwrap().id;
    p.cues.remove(one);
    assert_eq!(pl.go(&p.cues, &p, 6.0).unwrap().label, "Cue 2 'Blue'");
}

#[test]
fn follow_timers_advance_by_themselves_until_released() {
    let mut p = two_surfaces();
    for n in 1..=3 {
        run(&mut p, &format!("cue-record {n}")).unwrap();
    }
    let ids: Vec<u32> = p.cues.cues.iter().map(|c| c.id).collect();
    p.cues.get_mut(ids[0]).unwrap().follow = Some(Duration::from_secs(5));
    p.cues.get_mut(ids[1]).unwrap().follow = Some(Duration::from_secs(3));
    let mut pl = CuePlayer::default();
    pl.go(&p.cues, &p, 10.0).unwrap();
    assert_eq!(pl.follow_remaining(&p.cues, 12.0), Some(3.0));
    assert_eq!(pl.tick(&p.cues, &p, 14.9), None);
    let fired = pl.tick(&p.cues, &p, 15.0).expect("follow after 5 s");
    assert_eq!((fired.cue, pl.current), (ids[1], Some(ids[1])));
    pl.release();
    assert_eq!(pl.follow_remaining(&p.cues, 15.0), None);
    assert_eq!(pl.tick(&p.cues, &p, 30.0), None, "released: no follow");
    pl.back(&p.cues, &p, 31.0).unwrap();
    assert!(pl.following(), "a manual Back starts the timers again");
    assert_eq!(pl.tick(&p.cues, &p, 36.0).map(|f| f.cue), Some(ids[1]));
    assert_eq!(pl.tick(&p.cues, &p, 39.0).map(|f| f.cue), Some(ids[2]));
    assert_eq!(pl.follow_remaining(&p.cues, 40.0), None, "the last cue has nothing to follow");
}

#[test]
fn surfaces_a_cue_does_not_mention_keep_their_look() {
    let mut p = two_surfaces();
    // Cue 1 only knows S1 (recorded from a selection).
    let looks = p.capture_looks(Some(&[1]));
    p.cues.record(Some(1.0), "S1 only", looks).unwrap();
    run(&mut p, "color 1 0 0 1").unwrap();
    run(&mut p, "color 2 1 1 1").unwrap();
    let mut pl = CuePlayer::default();
    pl.go(&p.cues, &p, 0.0).unwrap();
    let (out, _) = frame(&pl, &p, 100.0);
    assert_eq!(colour(&out, 1), [1.0, 0.0, 0.0], "S1 takes the cue's look");
    assert_eq!(colour(&out, 2), [1.0, 1.0, 1.0], "S2 tracks: it keeps what it had");
}

#[test]
fn numbers_interpolate_in_linear_light_on_an_eased_curve() {
    assert_eq!((ease(0.0), ease(0.5), ease(1.0)), (0.0, 0.5, 1.0));
    assert!(ease(0.25) < 0.25 && ease(0.75) > 0.75, "slow in, slow out");
    assert!(ease(0.1) < ease(0.2) && ease(-1.0) == 0.0 && ease(2.0) == 1.0 && ease(f32::NAN) == 1.0);

    let mut p = two_surfaces();
    run(&mut p, "cue-record 1").unwrap();
    for line in ["color 1 0 0 1", "speed 1 3", "scale 1 2", "opacity 1 0.5"] {
        run(&mut p, line).unwrap();
    }
    run(&mut p, "cue-record 2").unwrap();
    let mut pl = CuePlayer::default();
    pl.jump(&p.cues, &p, 1.0, 0.0).unwrap();
    pl.go(&p.cues, &p, 100.0).unwrap(); // a 2 s fade
    let (mid, layers) = frame(&pl, &p, 101.0);
    assert!(layers.is_empty(), "only numbers change: no second layer");
    let s = mid.surface(1).unwrap();
    // Stored colours are linear values (the renderer writes them as linear), so the midpoint
    // of red and blue is 0.5 / 0.5 in linear light.
    assert!(approx(s.source.color_a[0], 0.5) && approx(s.source.color_a[2], 0.5), "{:?}", s.source.color_a);
    assert!(approx(s.source.speed, 2.0) && approx(s.source.scale, 1.5) && approx(s.opacity, 0.75));
    let (quarter, _) = frame(&pl, &p, 100.5);
    let k = ease(0.25);
    assert!(approx(quarter.surface(1).unwrap().source.color_a[2], k), "eased, not linear");
    assert_eq!(frame(&pl, &p, 102.0).0.surface(1).unwrap(), p.surface(1).unwrap(), "exactly the cue at the end");
}

#[test]
fn scene_numbers_and_react_interpolate_the_light_takes_the_short_way() {
    let mut from = Look::of(two_surfaces().surface(1).unwrap());
    from.source.kind = SourceKind::Scene { preset: ScenePreset::Tunnel, depth: 0.2, punch: 0.0, light: 350.0 };
    from.react = Some(crate::React { sensitivity: 0.2, ..Default::default() });
    let mut to = from.clone();
    to.source.kind = SourceKind::Scene { preset: ScenePreset::Tunnel, depth: 0.8, punch: 1.0, light: 10.0 };
    to.react.as_mut().unwrap().sensitivity = 0.6;
    let Blend::Single(mid) = blend(&from, &to, 0.5) else { panic!("numbers only") };
    let SourceKind::Scene { depth, punch, light, .. } = mid.source.kind else { panic!() };
    assert!(approx(depth, 0.5) && approx(punch, 0.5) && (approx(light, 0.0) || approx(light, 360.0)), "{light}");
    assert!(approx(mid.react.unwrap().sensitivity, 0.4));
}

#[test]
fn a_change_of_kind_crossfades_two_layers() {
    let base = Look::of(two_surfaces().surface(1).unwrap());
    let with = |f: &dyn Fn(&mut Look)| {
        let mut l = base.clone();
        f(&mut l);
        l
    };
    let layered = [
        with(&|l| l.source.pattern = Pattern::Plasma),
        with(&|l| l.source.kind = SourceKind::Image { path: "a.png".into() }),
        with(&|l| l.source.kind = SourceKind::camera()),
        with(&|l| l.source.kind = SourceKind::scene(ScenePreset::Cubes)),
        with(&|l| l.react = Some(crate::React::default())),
    ];
    for to in &layered {
        assert!(!interpolates(&base, to), "{to:?}");
        assert!(matches!(blend(&base, to, 0.3), Blend::Layered { mix, .. } if approx(mix, 0.3)));
    }
    let mut speed = base.clone();
    speed.react = Some(crate::React::default());
    let mut target = speed.clone();
    target.react.as_mut().unwrap().target = ReactTarget::Speed;
    assert!(!interpolates(&speed, &target), "another React target is not a number");
    for to in [with(&|l| l.source.color_b = [0.0; 3]), with(&|l| l.enabled = false), with(&|l| l.opacity = 0.1)] {
        assert!(interpolates(&base, &to) && matches!(blend(&base, &to, 0.3), Blend::Single(_)));
    }
    // Hiding fades out through the opacity, and is exact at the end.
    let hidden = with(&|l| l.enabled = false);
    let Blend::Single(half) = blend(&base, &hidden, 0.5) else { panic!() };
    assert!(half.enabled && approx(half.opacity, 0.5));
    assert_eq!(blend(&base, &hidden, 1.0), Blend::Single(hidden.clone()));
    assert_eq!(blend(&base, &hidden, 0.0), Blend::Single(base.clone()));
}

#[test]
fn the_player_layers_only_surfaces_that_change_kind() {
    let mut p = two_surfaces();
    run(&mut p, "cue-record 1").unwrap();
    run(&mut p, "pattern 1 plasma").unwrap();
    run(&mut p, "color 2 0 0 1").unwrap();
    run(&mut p, "cue-record 2").unwrap();
    let mut pl = CuePlayer::default();
    pl.jump(&p.cues, &p, 1.0, 0.0).unwrap();
    pl.go(&p.cues, &p, 10.0).unwrap();
    let (out, layers) = frame(&pl, &p, 11.0);
    assert_eq!(layers.len(), 1, "S2 interpolates, S1 crossfades");
    assert_eq!((layers[0].surface, layers[0].mix), (1, 0.5));
    assert_eq!(layers[0].incoming.source.pattern, Pattern::Plasma);
    assert_eq!(out.surface(1).unwrap().source.pattern, Pattern::Solid, "the frame holds the outgoing look");
    assert!(frame(&pl, &p, 12.0).1.is_empty(), "nothing is drawn twice after the fade");
    assert!(pl.fading(11.0) && !pl.fading(12.0));
    pl.tick(&p.cues, &p, 12.0);
    assert!(pl.transition.is_none());
}

#[test]
fn go_during_a_fade_starts_from_where_the_outputs_are() {
    let mut p = two_surfaces();
    run(&mut p, "cue-record 1").unwrap();
    run(&mut p, "color 1 0 0 1").unwrap();
    run(&mut p, "cue-record 2").unwrap();
    run(&mut p, "color 1 0 1 0").unwrap();
    run(&mut p, "cue-record 3").unwrap();
    let mut pl = CuePlayer::default();
    pl.jump(&p.cues, &p, 1.0, 0.0).unwrap();
    pl.go(&p.cues, &p, 10.0).unwrap();
    let before = colour(&frame(&pl, &p, 11.0).0, 1);
    pl.go(&p.cues, &p, 11.0).unwrap();
    let after = colour(&frame(&pl, &p, 11.0).0, 1);
    assert_eq!(before, after, "no jump when GO is pressed mid-fade");
    assert_eq!(colour(&frame(&pl, &p, 13.0).0, 1), [0.0, 1.0, 0.0]);
}

#[test]
fn a_blackout_cue_fades_to_black_and_back() {
    let mut p = two_surfaces();
    run(&mut p, "cue-record 1").unwrap();
    run(&mut p, "cue-record 2 Dark").unwrap();
    run(&mut p, "cue-record 3").unwrap();
    let dark = p.cues.by_number(2.0).unwrap().id;
    p.cues.get_mut(dark).unwrap().blackout = true;
    let mut pl = CuePlayer::default();
    pl.go(&p.cues, &p, 0.0).unwrap();
    assert_eq!(pl.master_at(5.0), 1.0);
    pl.go(&p.cues, &p, 10.0).unwrap();
    assert!(approx(pl.master_at(11.0), 0.5));
    let (half, _) = frame(&pl, &p, 11.0);
    assert!(approx(half.surface(1).unwrap().opacity, 0.5));
    assert_eq!(pl.master_at(12.0), 0.0);
    assert_eq!(frame(&pl, &p, 12.0).0.surface(2).unwrap().opacity, 0.0, "black");
    pl.tick(&p.cues, &p, 12.0);
    assert!(pl.active(), "a cue blackout keeps the outputs different from the project");
    pl.go(&p.cues, &p, 20.0).unwrap();
    assert!(approx(pl.master_at(20.5), ease(0.25)));
    assert_eq!(pl.master_at(22.0), 1.0);
    assert!(p.validate().is_ok());
}

#[test]
fn a_cut_has_no_fade() {
    let mut p = two_surfaces();
    run(&mut p, "cue-record 1").unwrap();
    run(&mut p, "pattern 1 rings").unwrap();
    run(&mut p, "cue-record 2").unwrap();
    run(&mut p, "cue-fade 2 0").unwrap();
    let mut pl = CuePlayer::default();
    pl.go(&p.cues, &p, 0.0).unwrap();
    pl.go(&p.cues, &p, 10.0).unwrap();
    assert!(pl.transition.is_none() && pl.fade_progress(10.0).is_none());
    let (out, layers) = frame(&pl, &p, 10.0);
    assert!(layers.is_empty() && out.surface(1).unwrap().source.pattern == Pattern::Rings);
}

#[test]
fn cue_lists_load_save_and_old_files_still_open() {
    for old in [OLD_FILE, BEFORE_SCENES] {
        let p = Project::from_ron(old).unwrap();
        assert!(p.cues.is_empty());
    }
    let mut p = two_surfaces();
    assert!(!p.to_ron().unwrap().contains("cues"), "projects without cues are written as before");
    run(&mut p, "cue-record 1 Opening").unwrap();
    let id = p.cues.cues[0].id;
    let cue = p.cues.get_mut(id).unwrap();
    cue.notes = "Wait for the band".into();
    cue.follow = Some(Duration::from_millis(4500));
    cue.on_enter = vec!["blackout off".into()];
    cue.fade = Duration::from_millis(1250);
    let text = p.to_ron().unwrap();
    assert!(text.contains("fade: 1.25") && text.contains("follow: Some(4.5)"), "{text}");
    let back = Project::from_ron(&text).unwrap();
    assert_eq!(back, p);
    // A cue written by hand with only a number gets the defaults.
    let typed: CueList = ron::from_str("(cues: [(id: 3, number: 7.0)])").unwrap();
    assert_eq!((typed.cues[0].fade, typed.cues[0].follow, typed.next_id), (DEFAULT_FADE, None, 0));
}

#[test]
fn invalid_cue_lists_are_refused() {
    let mut p = two_surfaces();
    run(&mut p, "cue-record 1").unwrap();
    run(&mut p, "cue-record 2").unwrap();
    assert!(run(&mut p, "cue-record 2").unwrap_err().to_string().contains("already a cue 2"));
    let mut bad = p.clone();
    bad.cues.cues[1].number = 1.0;
    assert!(bad.validate().is_err(), "duplicate numbers");
    let mut bad = p.clone();
    bad.cues.cues[0].fade = Duration::from_secs(31);
    assert!(bad.validate().unwrap_err().to_string().contains("fade"));
    let mut bad = p.clone();
    bad.cues.cues[0].looks.get_mut(&1).unwrap().opacity = 2.0;
    assert!(bad.validate().unwrap_err().to_string().contains("opacity"));
    let mut bad = p.clone();
    bad.cues.cues[0].on_enter = vec!["go\ngo".into()];
    assert!(bad.validate().is_err());
    assert!(run(&mut p, "cue-fade 1 31").is_err());
    assert!(run(&mut p, "cue-fade 9 1").unwrap_err().to_string().contains("no cue 9"));
    assert!(Command::parse("cue -1").is_err() && Command::parse("cue two").is_err());
    assert!(Command::parse("go now").is_err());
    assert_eq!(parse_number("Q2.5"), Ok(2.5));
}

#[test]
fn cue_commands_edit_the_list_and_playback_needs_a_show() {
    let mut p = two_surfaces();
    assert_eq!(run(&mut p, "cue-record").unwrap(), "recorded Cue 1 (2 surfaces)");
    assert_eq!(run(&mut p, "cue-record Big finish").unwrap(), "recorded Cue 2 'Big finish' (2 surfaces)");
    assert_eq!(run(&mut p, "cue-record 1.5 In between").unwrap(), "recorded Cue 1.5 'In between' (2 surfaces)");
    assert_eq!(p.cues.cues.iter().map(|c| c.number).collect::<Vec<_>>(), [1.0, 1.5, 2.0]);
    run(&mut p, "color 1 0 0 1").unwrap();
    assert_eq!(run(&mut p, "cue-update 1").unwrap(), "updated Cue 1 (2 surfaces)");
    assert_eq!(p.cues.by_number(1.0).unwrap().looks[&1].source.color_a, [0.0, 0.0, 1.0]);
    assert_eq!(run(&mut p, "cue-fade 2 4.5").unwrap(), "Cue 2 'Big finish' fades in 4.5 s");
    assert!(run(&mut p, "cues").unwrap().contains("Big finish"));
    for line in ["go", "back", "cue 2", "release"] {
        let c = Command::parse(line).unwrap();
        assert!(c.is_cue_playback() && !c.mutates(), "{line}");
        assert_eq!(c.apply(&mut p), Err(CoreError::Invalid(NEEDS_PLAYER.into())));
    }
    for line in ["cue-record", "cue-update 1", "cue-fade 1 2"] {
        assert!(Command::parse(line).unwrap().mutates(), "{line} changes the project");
    }
    assert!(!Command::parse("cues").unwrap().mutates());
    assert_eq!(Command::parse("cue 2.5").unwrap(), Command::CueJump { number: 2.5 });
}

#[test]
fn reorder_duplicate_and_renumber() {
    let mut list = CueList::default();
    for n in [1.0, 2.0, 3.0] {
        list.record(Some(n), &format!("c{n}"), Default::default()).unwrap();
    }
    let ids: Vec<u32> = list.cues.iter().map(|c| c.id).collect();
    list.move_to(ids[2], 0);
    assert_eq!(
        list.cues.iter().map(|c| (c.id, c.number)).collect::<Vec<_>>(),
        [(ids[2], 0.5), (ids[0], 1.0), (ids[1], 2.0)]
    );
    list.move_to(ids[2], 3);
    assert_eq!(list.cues.last().map(|c| (c.id, c.number)), Some((ids[2], 3.0)));
    let copy = list.duplicate(ids[0]).unwrap();
    assert_eq!(list.get(copy).map(|c| c.number), Some(1.5));
    assert_eq!(list.get(copy).unwrap().name, "c1");
    list.renumber(copy, 9.0).unwrap();
    assert_eq!(list.cues.last().unwrap().id, copy);
    assert!(list.renumber(copy, 2.0).is_err());
    list.renumber_all();
    assert_eq!(list.cues.iter().map(|c| c.number).collect::<Vec<_>>(), [1.0, 2.0, 3.0, 4.0]);
    // Neighbours too close for a number between them: the list is renumbered.
    let mut tight = CueList::default();
    tight.record(Some(1.0), "", Default::default()).unwrap();
    tight.record(Some(1.001), "", Default::default()).unwrap();
    let last = tight.record(Some(5.0), "", Default::default()).unwrap();
    tight.move_to(last, 1);
    assert_eq!(tight.cues.iter().map(|c| c.number).collect::<Vec<_>>(), [1.0, 2.0, 3.0]);
    assert!(tight.validate().is_ok() && list.validate().is_ok());
    assert!(list.remove(copy) && !list.remove(copy));
    assert_eq!(format_number(2.5), "2.5");
    assert_eq!(format_number(3.0), "3");
}

#[test]
fn committing_live_looks_writes_only_looks() {
    let mut p = two_surfaces();
    run(&mut p, "cue-record 1").unwrap();
    run(&mut p, "color 1 0 0 1").unwrap();
    run(&mut p, "move 1 0.05 0").unwrap();
    let moved = p.surface(1).unwrap().shape.clone();
    let mut pl = CuePlayer::default();
    pl.go(&p.cues, &p, 0.0).unwrap();
    assert!(pl.active());
    let untouched = p.clone();
    let _ = frame(&pl, &p, 0.5);
    assert_eq!(p, untouched, "playing a cue never edits the project");
    assert!(pl.commit(&mut p));
    assert!(!pl.commit(&mut p), "nothing left to commit");
    assert_eq!(colour(&p, 1), [1.0, 0.0, 0.0]);
    assert_eq!(p.surface(1).unwrap().shape, moved);
}
