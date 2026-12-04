//! PeopleMerger: association across sources, stable ids, confirm and linger, weighting,
//! prediction and primary-viewer hysteresis, all on made-up clocks.

use std::time::{Duration, Instant};

use lumencast_sensors::{MergerConfig, PeopleFrame, PeopleMerger, RoomPerson, SourceId, SourceKind, Vec2, Vec3};

const DT: Duration = Duration::from_micros(16_667);

fn src(kind: SourceKind, name: &str) -> SourceId {
    SourceId::new(kind, name)
}

fn frame(source: &SourceId, at: Instant, people: &[(u64, f32, f32)]) -> PeopleFrame {
    PeopleFrame {
        source: source.clone(),
        received: at,
        frame: None,
        people: people.iter().map(|&(id, x, z)| RoomPerson::at(id, source.clone(), Vec3::new(x, 0.0, z))).collect(),
    }
}

/// Runs `steps` 60 fps updates; `feed(t, i, merger)` returns the frames current at step `i`.
fn run(
    m: &mut PeopleMerger,
    t0: Instant,
    steps: u32,
    mut feed: impl FnMut(Instant, u32, &PeopleMerger) -> Vec<PeopleFrame>,
) -> Instant {
    let mut now = t0;
    for i in 0..steps {
        now = t0 + DT * i;
        let frames = feed(now, i, m);
        m.update(&frames, now);
    }
    now
}

#[test]
fn one_person_seen_by_radar_and_camera_is_one_id() {
    let mut m = PeopleMerger::default();
    let radar = src(SourceKind::Radar, "radar-1");
    let cam = src(SourceKind::Tracker, "webcam");
    let t0 = Instant::now();
    // Radar at 10 Hz, camera at 30 fps, 12 cm apart, the person walking along the wall.
    let (mut r_frame, mut c_frame) = (None, None);
    run(&mut m, t0, 180, |now, i, _| {
        let x = 1.0 + 0.8 * (i as f32 * DT.as_secs_f32());
        if i.is_multiple_of(6) {
            r_frame = Some(frame(&radar, now, &[(1, x + 0.06, 2.0)]));
        }
        if i.is_multiple_of(2) {
            c_frame = Some(frame(&cam, now, &[(9, x - 0.06, 2.0)]));
        }
        r_frame.iter().chain(&c_frame).cloned().collect()
    });
    let people = m.people();
    assert_eq!(people.len(), 1, "{people:?}");
    assert_eq!(people[0].id, 1);
    let x_now = 1.0 + 0.8 * 179.0 * DT.as_secs_f32();
    assert!((people[0].feet.x - x_now).abs() < 0.12, "{} vs {x_now}", people[0].feet.x);
    assert!((people[0].velocity.x - 0.8).abs() < 0.15, "velocity {}", people[0].velocity);
    assert!(people[0].confidence > 0.85, "two sources: {}", people[0].confidence);
}

#[test]
fn two_people_keep_their_ids_while_walking_past_each_other() {
    let mut m = PeopleMerger::default();
    let radar = src(SourceKind::Radar, "r");
    let t0 = Instant::now();
    let mut ids_at_start = Vec::new();
    run(&mut m, t0, 300, |now, i, m| {
        let s = i as f32 * DT.as_secs_f32();
        // A walks right, B walks left, 0.9 m apart in depth so they never meet.
        let f = vec![frame(&radar, now, &[(1, 0.5 + 0.7 * s, 1.5), (2, 4.0 - 0.7 * s, 2.4)])];
        if i == 30 {
            ids_at_start = m.people().iter().map(|p| (p.id, p.feet.z > 2.0)).collect();
        }
        f
    });
    let ids_now: Vec<(u64, bool)> = m.people().iter().map(|p| (p.id, p.feet.z > 2.0)).collect();
    assert_eq!(ids_at_start.len(), 2);
    assert_eq!(ids_now, ids_at_start, "each id stayed with its person");
}

#[test]
fn blips_never_get_an_id_and_new_people_need_confirming() {
    let cfg = MergerConfig { confirm: 3, ..MergerConfig::default() };
    let mut m = PeopleMerger::new(cfg);
    let s = src(SourceKind::External, "td");
    let t0 = Instant::now();
    m.update(&[frame(&s, t0, &[(1, 1.0, 1.0)])], t0);
    assert!(m.people().is_empty(), "one observation is not a person yet");
    m.update(&[frame(&s, t0 + DT, &[(1, 1.0, 1.0)])], t0 + DT);
    assert!(m.people().is_empty());
    m.update(&[frame(&s, t0 + DT * 2, &[(1, 1.0, 1.0)])], t0 + DT * 2);
    assert_eq!(m.people().len(), 1, "confirmed on the third");
    // The same frame again is not a new observation.
    let f = [frame(&s, t0 + DT * 3, &[(1, 1.0, 1.0), (2, 3.0, 1.0)])];
    for k in 3..10 {
        m.update(&f, t0 + DT * k);
    }
    assert_eq!(m.people().len(), 1, "a person seen once (in a repeated frame) is not confirmed");
}

#[test]
fn people_linger_then_go_and_ids_are_never_reused() {
    let mut m = PeopleMerger::default();
    let s = src(SourceKind::Radar, "r");
    let t0 = Instant::now();
    let end = run(&mut m, t0, 30, |now, _, _| vec![frame(&s, now, &[(1, 1.0, 2.0)])]);
    assert_eq!(m.people()[0].id, 1);
    // Nobody for 0.4 s: still there, coasting, less confident.
    let gone = end + DT;
    let mut now = gone;
    while now < gone + Duration::from_millis(400) {
        m.update(&[frame(&s, gone, &[])], now);
        now += DT;
    }
    assert_eq!(m.people().len(), 1, "lingers");
    assert!(m.people()[0].confidence < 0.9);
    while now < gone + Duration::from_millis(900) {
        m.update(&[frame(&s, now, &[])], now);
        now += DT;
    }
    assert!(m.people().is_empty(), "gone after linger");
    let t1 = now;
    run(&mut m, t1, 10, |now, _, _| vec![frame(&s, now, &[(1, 1.0, 2.0)])]);
    assert_eq!(m.people()[0].id, 2, "a new id, never a reused one");
}

#[test]
fn weights_follow_source_kind_and_confidence() {
    let mut m = PeopleMerger::default();
    let radar = src(SourceKind::Radar, "r");
    let cam = src(SourceKind::Tracker, "c");
    let t0 = Instant::now();
    run(&mut m, t0, 240, |now, _, _| vec![frame(&radar, now, &[(1, 1.0, 2.0)]), frame(&cam, now, &[(1, 1.3, 2.0)])]);
    // Radar 0.8, tracker 0.5: (0.8 * 1.0 + 0.5 * 1.3) / 1.3.
    let want = (0.8 * 1.0 + 0.5 * 1.3) / 1.3;
    let x = m.people()[0].feet.x;
    assert!((x - want).abs() < 0.01, "{x} vs {want}");
    // A low-confidence observation counts for less.
    let mut m = PeopleMerger::default();
    run(&mut m, t0, 240, |now, _, _| {
        let mut c = frame(&cam, now, &[(1, 1.3, 2.0)]);
        c.people[0].confidence = 0.2;
        vec![frame(&radar, now, &[(1, 1.0, 2.0)]), c]
    });
    let want = (0.8 * 1.0 + 0.1 * 1.3) / 0.9;
    assert!((m.people()[0].feet.x - want).abs() < 0.01);
}

#[test]
fn prediction_runs_ahead_along_the_velocity() {
    let mut m = PeopleMerger::default();
    let s = src(SourceKind::Depth, "lidar");
    let t0 = Instant::now();
    let speed = 1.2;
    let end =
        run(&mut m, t0, 180, |now, i, _| vec![frame(&s, now, &[(1, 0.5 + speed * i as f32 * DT.as_secs_f32(), 2.0)])]);
    let truth_now = 0.5 + speed * 179.0 * DT.as_secs_f32();
    let p = &m.people()[0];
    assert!((p.velocity.x - speed).abs() < 0.05, "{}", p.velocity);
    let ahead = &m.predicted()[0];
    assert!((ahead.feet.x - p.feet.x - speed * 0.08).abs() < 0.01, "80 ms ahead");
    let later = &m.predict(Duration::from_millis(200))[0];
    assert!((later.feet.x - (truth_now + speed * 0.2)).abs() < 0.08, "{} vs {}", later.feet.x, truth_now + speed * 0.2);
    assert!(m.people()[0].age >= end - t0 - DT);
}

#[test]
fn the_primary_viewer_does_not_flip() {
    let cfg =
        MergerConfig { sweet_spot: Vec2::new(2.0, 2.0), dwell: 1.0, switch_margin: 0.3, ..MergerConfig::default() };
    let mut m = PeopleMerger::new(cfg);
    let s = src(SourceKind::Depth, "d");
    let t0 = Instant::now();
    // A stands 0.5 m from the spot; B 1.5 m away.
    let end = run(&mut m, t0, 60, |now, _, _| vec![frame(&s, now, &[(1, 2.5, 2.0), (2, 3.5, 2.0)])]);
    let a = m.primary_id().unwrap();
    assert!((m.primary_viewer().unwrap().feet.x - 2.5).abs() < 0.05);
    // B steps to 0.4 m: barely closer, within the margin, never takes over.
    let end = run(&mut m, end + DT, 180, |now, _, _| vec![frame(&s, now, &[(1, 2.5, 2.0), (2, 2.0, 2.4)])]);
    assert_eq!(m.primary_id(), Some(a));
    // B moves onto the spot: takes over only after the dwell time.
    let t1 = end + DT;
    let mut flipped_at = None;
    run(&mut m, t1, 120, |now, _, m| {
        if flipped_at.is_none() && m.primary_id() != Some(a) {
            flipped_at = Some(now);
        }
        vec![frame(&s, now, &[(1, 2.5, 2.0), (2, 2.0, 2.05)])]
    });
    let after = flipped_at.expect("B became the primary viewer").duration_since(t1);
    assert!(after >= Duration::from_millis(950) && after <= Duration::from_millis(1300), "{after:?}");
    assert_ne!(m.primary_id(), Some(a));
    // The primary viewer leaves: the other person takes over straight away.
    let b = m.primary_id().unwrap();
    let t2 = t1 + DT * 121;
    run(&mut m, t2, 60, |now, _, _| vec![frame(&s, now, &[(1, 2.5, 2.0)])]);
    assert_eq!(m.primary_id(), Some(a));
    assert_ne!(a, b);
    // Nobody within range: no primary viewer.
    let t3 = t2 + DT * 61;
    run(&mut m, t3, 120, |now, _, _| vec![frame(&s, now, &[(1, 9.0, 9.0)])]);
    assert_eq!(m.primary_id(), None);
}

#[test]
fn hands_and_heads_are_fused_too() {
    let mut m = PeopleMerger::default();
    let s = src(SourceKind::Pose, "pose");
    let t0 = Instant::now();
    run(&mut m, t0, 120, |now, _, _| {
        let mut f = frame(&s, now, &[(1, 1.0, 0.4)]);
        f.people[0].head = Some(Vec3::new(1.0, 1.7, 0.4));
        f.people[0].hands = [Some(Vec3::new(0.8, 1.2, 0.05)), None];
        vec![f]
    });
    let p = &m.people()[0];
    assert!((p.head.unwrap().y - 1.7).abs() < 1e-3);
    assert!((p.hands[0].unwrap() - Vec3::new(0.8, 1.2, 0.05)).length() < 1e-3);
    assert!(p.hands[1].is_none());
    assert_eq!(p.source.kind, SourceKind::Pose);
}

#[test]
fn a_track_started_by_each_source_is_merged_into_the_older_id() {
    let mut m = PeopleMerger::new(MergerConfig { gate: 0.5, ..MergerConfig::default() });
    let radar = src(SourceKind::Radar, "r");
    let cam = src(SourceKind::Tracker, "c");
    let t0 = Instant::now();
    // The camera first sees the person 0.7 m off (outside the gate), then gets it right.
    let end =
        run(&mut m, t0, 30, |now, _, _| vec![frame(&radar, now, &[(1, 1.0, 2.0)]), frame(&cam, now, &[(1, 1.7, 2.0)])]);
    assert_eq!(m.people().len(), 2);
    run(&mut m, end + DT, 60, |now, i, _| {
        let x = 1.7 - (i as f32 * 0.02).min(0.7);
        vec![frame(&radar, now, &[(1, 1.0, 2.0)]), frame(&cam, now, &[(1, x, 2.0)])]
    });
    assert_eq!(m.people().len(), 1, "{:?}", m.people());
    assert_eq!(m.people()[0].id, 1);
}

#[test]
fn ids_survive_two_people_crossing_close_together() {
    let mut m = PeopleMerger::default();
    let s = src(SourceKind::Radar, "r");
    let t0 = Instant::now();
    let mut start_ids = Vec::new();
    // Radar at 10 Hz: A walks right, B walks left, passing 0.35 m apart at x = 2.
    let mut last = None;
    run(&mut m, t0, 360, |now, i, m| {
        let t = i as f32 * DT.as_secs_f32();
        if i.is_multiple_of(6) {
            last = Some(frame(&s, now, &[(1, 0.5 + 0.5 * t, 2.0), (2, 3.5 - 0.5 * t, 2.35)]));
        }
        if i == 60 {
            start_ids = m.people().iter().map(|p| (p.id, p.feet.z > 2.17)).collect();
        }
        last.iter().cloned().collect()
    });
    let end_ids: Vec<(u64, bool)> = m.people().iter().map(|p| (p.id, p.feet.z > 2.17)).collect();
    assert_eq!(start_ids.len(), 2);
    assert_eq!(end_ids, start_ids, "each id kept its person through the crossing");
    let a = m.people().iter().find(|p| p.feet.z < 2.17).unwrap();
    assert!(a.feet.x > 3.0, "A is now on the right: {}", a.feet.x);
}
