use super::*;

const W: u32 = 160;
const H: u32 = 90;

fn person(id: u32, x: f32, vx: f32) -> Person2D {
    Person2D {
        id,
        centroid: Vec2::new(x, 0.55),
        feet: Vec2::new(x, 0.9),
        bbox: [Vec2::new(x - 0.05, 0.2), Vec2::new(x + 0.05, 0.9)],
        velocity: Vec2::new(vx, 0.0),
        keypoints: None,
        confidence: 0.9,
    }
}

/// A mask with the people's boxes filled.
fn mask_of(people: &[Person2D], counter: u64) -> Mask {
    let alpha = (0..W * H)
        .map(|i| {
            let uv = Vec2::new(((i % W) as f32 + 0.5) / W as f32, ((i / W) as f32 + 0.5) / H as f32);
            let on = people.iter().any(|p| uv.cmpge(p.bbox[0]).all() && uv.cmple(p.bbox[1]).all());
            if on {
                255
            } else {
                0
            }
        })
        .collect();
    Mask { width: W, height: H, alpha: Arc::new(alpha), counter }
}

#[test]
fn a_vanished_person_is_held_where_they_were_heading_then_dropped() {
    let mut hold = PeopleHold::new();
    let walking = person(3, 0.3, 0.2);
    let (_, m) = hold.update(0.0, vec![walking.clone()], Some(mask_of(std::slice::from_ref(&walking), 1)), 1.0);
    assert!(m.unwrap().at(Vec2::new(0.3, 0.5)) > 0.9);
    // Gone from the camera (the projection camouflages them).
    let (people, m) = hold.update(0.5, Vec::new(), Some(mask_of(&[], 2)), 1.0);
    assert_eq!(people.len(), 1, "held");
    let held = &people[0];
    let travelled = held.centroid.x - 0.3;
    assert!(travelled > 0.05 && travelled < 0.2 * 0.5, "moving on, slowing down: {travelled}");
    assert!(held.confidence < walking.confidence, "less sure");
    let m = m.unwrap();
    assert!(m.at(held.centroid) > 0.9, "their silhouette is carried along");
    assert!(m.at(Vec2::new(0.26, 0.5)) < 0.1, "and has left where they were");
    assert_ne!(m.counter, 2, "a new mask");
    assert_eq!(hold.held(0.5), 1);
    // After the hold they are dropped.
    let (people, m) = hold.update(1.1, Vec::new(), Some(mask_of(&[], 3)), 1.0);
    assert!(people.is_empty());
    assert!(m.unwrap().alpha.iter().all(|a| *a == 0));
}

#[test]
fn a_held_person_found_again_is_not_doubled() {
    let mut hold = PeopleHold::new();
    let p = person(1, 0.5, 0.0);
    hold.update(0.0, vec![p.clone()], Some(mask_of(std::slice::from_ref(&p), 1)), 1.0);
    // The tracker finds them again under a new id.
    let again = person(9, 0.51, 0.0);
    let (people, _) = hold.update(0.2, vec![again.clone()], Some(mask_of(&[again], 2)), 1.0);
    assert_eq!(people.len(), 1);
    assert_eq!(people[0].id, 9);
}

#[test]
fn a_tracked_person_whose_silhouette_goes_missing_is_filled_in() {
    let mut hold = PeopleHold::new();
    let p = person(2, 0.4, 0.0);
    hold.update(0.0, vec![p.clone()], Some(mask_of(std::slice::from_ref(&p), 1)), 1.0);
    // The keypoints still see them a little further on; the mask does not.
    let moved = person(2, 0.45, 0.0);
    let (people, m) = hold.update(0.1, vec![moved.clone()], Some(mask_of(&[], 2)), 1.0);
    assert_eq!(people.len(), 1);
    assert!(m.unwrap().at(Vec2::new(0.45, 0.5)) > 0.9, "filled in at their box");
}

#[test]
fn no_hold_changes_nothing() {
    let mut hold = PeopleHold::new();
    let p = person(2, 0.4, 0.0);
    let m = mask_of(std::slice::from_ref(&p), 1);
    let (people, out) = hold.update(0.0, vec![p.clone()], Some(m.clone()), 0.0);
    assert_eq!(people, vec![p]);
    assert_eq!(out, Some(m));
    let (people, _) = hold.update(0.1, Vec::new(), None, 0.0);
    assert!(people.is_empty());
    // With a hold, an unchanged mask passes through untouched too.
    let mut hold = PeopleHold::new();
    let m = mask_of(&[person(1, 0.5, 0.0)], 4);
    let (_, out) = hold.update(0.0, vec![person(1, 0.5, 0.0)], Some(m.clone()), 1.0);
    assert_eq!(out, Some(m));
}
