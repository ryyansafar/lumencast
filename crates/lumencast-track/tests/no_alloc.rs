//! After warm-up, processing a frame allocates nothing (checked with a counting allocator on
//! this thread, over frames with walking, crossing, appearing and disappearing people).

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{at, person, Scene, H, W};
use lumencast_track::{DetectMode, PeopleTracker, TrackConfig};

struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: forwarded unchanged to the system allocator.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System.alloc` with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: as for `alloc` / `dealloc`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn frames() -> Vec<Vec<u8>> {
    let mut scene = Scene::new(W, H, 3);
    (0..240)
        .map(|i| {
            let t = (i % 120) as f32 / 119.0;
            let mut shapes = vec![person(0.15 + 0.7 * t, 0.5), person(0.85 - 0.7 * t, 0.55)];
            if (i / 40) % 2 == 0 {
                shapes.push(person(0.5, 0.3));
            }
            scene.render(if i < 30 { &[] } else { &shapes }, 1.0, 6)
        })
        .collect()
}

#[test]
fn processing_allocates_nothing_after_warm_up() {
    let frames = frames();
    for mode in [DetectMode::Background, DetectMode::Motion] {
        let mut tracker = PeopleTracker::new(TrackConfig { mode, ..Default::default() }).unwrap();
        let mut found = 0;
        for (i, f) in frames.iter().chain(&frames).enumerate() {
            let warm = i >= frames.len();
            COUNTING.with(|c| c.set(warm));
            let people = tracker.process(f, W as u32, H as u32, at(i as u32)).unwrap().people.len();
            COUNTING.with(|c| c.set(false));
            found += people;
        }
        assert!(found > 0);
        assert_eq!(ALLOCATIONS.load(Ordering::Relaxed), 0, "{mode:?} allocated after warm-up");
    }
}
