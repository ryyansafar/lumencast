# Round 6 — Fable adversarial swarm (spray / shadow / mask / sim / control)

Five adversarial reviewers read `main` @ the round-5 merge (43024cc) across the spray
wall, shadow-outline, people-mask/projection-subtract, multi-person sim/vision, and the
control/command surface. All findings came from code reading, not a live rig. Everything
below was re-verified against the code before being acted on; agent reports are untrusted
until checked.

## Fixed this round

### Spray / drawing (`drawing.rs`) — regressions in the round-5 fixes
- **Eviction skips active strokes.** At the `MAX_STROKES` cap, eviction now removes the
  oldest stroke *no hand is still painting*, instead of dropping the hand on the oldest
  stroke. No active hand loses its stroke or is aliased. (spray #5)
- **`clear()` resets pick and highlight together.** It now clears `current` and `seen` as
  well as `selected`, so a hand does not keep painting a now-hidden pick with no swatch
  lit. (spray #6)
- **Held mode resumes without re-holding after a render gap.** The stale-stroke drop now
  starts a fresh stroke at once for a held hand, so a frame hitch mid-stroke no longer
  forces the person to hold still for `hold` seconds to resume. (spray #4)
- **`lifted` map is pruned.** It is now tied to `seen`, so a hand that lifts and then
  vanishes no longer leaves an entry behind forever. (spray #8)
- **`PICK_HELD` raised 2 s → 8 s.** In Held mode a hand resting by the side is not sampled
  at all, so a 2 s window dropped a present person's pick during an arm-rest. 8 s covers a
  realistic rest. *The exact fix is to key forgetting on the tracked person's presence, not
  on hand samples — deferred below.* (spray #2)

### Control / core
- **`remove_projector` prunes all orphans.** Added the `At P<id>` simulation camera (which
  otherwise stayed the default sim camera), the space calibration, and the touch
  alignments for the removed projector, on top of the mask/outline/drawing settings pruned
  in round 5. (sim #1, mask #8, control LOW)
- **`simulate at-projector` can no longer corrupt a save.** `aim_at` clamps pitch to ±89°
  (a floor-pointing projector used to give ±90°, which fails `VirtualCamera::check`), and
  the command validates the camera before inserting it. (sim #2)
- **Camera count cap (`MAX_CAMERAS` = 64).** `PeopleSetup::check` rejects more than 64
  named cameras, so a looping `tracking cam-N on` client can no longer grow the project —
  and the threads/decoders each named camera opens — without bound. (control #1)
- **Orphan healing on load.** `Project::from_ron` prunes masks/outlines/drawing/sim-camera/
  alignments/calibration that name a projector no longer present, so a file saved before
  round 5 (or hand-edited) can no longer load an orphan that shows in `list` and keeps a
  camera open. (shadow #3, mask #8)
- **Locked show refuses disruptive live commands.** Generalised `clear`'s lock-gate into
  `disrupts_locked_show`: `clear`, `learn-background`, `phone-camera on|off`, and
  `events test` are refused while locked, matching what the editor already disables in its
  UI. The report-only `phone-camera` form still works. (control #2, #3, #4)

All fixes carry regression tests; `cargo clippy --workspace -D warnings` and
`cargo test --workspace` are green.

## Deferred — need a live/visual rig or deeper design work

These are plausible and specific but touch shaders, the projection-subtract model, or the
compositor, where a code-only change cannot be verified without seeing it run. The headless
harness does not drive a minimised window in the current session, so they are logged rather
than changed blind.

### Spray
- **#1 A faded cue between two Drawable looks wipes the wall** (`compositor.rs` `interpolates`
  / `retire_layers`). Real; needs a compositor change (treat `Drawing↔Drawing` as
  interpolable, or move `fx` into the incoming layer).
- **#3 Drips with fade show as vertical stripes** (`people.wgsl`): the `up` sample is
  undecayed while `c` is decayed. Shader one-liner (`* u.counts.w`), needs visual check.
- **#7 picks survive the palette being turned off/edited; #9 a swatch is picked without
  touching (hover-pick); #10 thin Marker lines go sub-texel.** Minor / shader.

### Shadow-outline (shaders)
- **#1 Contours/wide Glow light the whole wall where the distance field saturates** (incl.
  empty room). Real; needs the `far = 1 - smoothstep(...)` guard and a visual check.
- **#2 Changing Speed jumps every time-based style** (absolute uptime × speed). Fix is to
  integrate phase on the CPU.
- **#4 stale sparks pop back after a camera dropout; #5 spark rate sticks during a feed
  stall; #6 Grow beyond the field range washes the wall with Fill.**

### People-mask / projection-subtract (deep model, fail-open risks)
- **#1 still person in a dark room re-lit ~1.5 s; #2 wrong-model/large-person empty mask
  overrides the tracker; #3 one camera's alignment applied to another; #5 unmodelled
  projector's spill makes a false-person strip; #6 `detail` normalisation drift; #7 grid
  change resets the envelope.** These are the highest-value *behavioural* finds but each
  changes the subtract/fusion model and must be validated on a real camera rig.
- **#4 camera-loss fails open after ~2.2 s** — flagged by the module doc as intentional
  ("the show never blacks out"); a per-mask "on camera loss: hold/dim" setting is a product
  decision.
- LOW: `was_low`/`recent` pruning order, history length caps, negative-prediction clamp,
  mask-thread timeout age limit.

### Sim / vision
- **#3 two different people, each feet-cut-off in one camera, fuse into one** (`people.rs`
  `floor_meeting`/`group_distance`). Real; moderate (require b's along-ray param > 0, bound
  the crossing, return a real cost).
- **#4 the real default camera keeps feeding the room while the sim claims the default**, so
  `count()` can be N+1 and a real person can show as sim.
- **#5/#6 touch-align accepts the first four holds unvalidated / grazing cameras can't
  finish; #7 virtual cameras rendered at 16:9 regardless of aspect; #8 `at_projector`
  geometry approximations; #9–11 degenerate calibration reports confident garbage;
  #12 TouchWall leg-motion cosmetics.**

### Control
- **#6 `gate()`/dispatch classify a batch all-or-nothing by class**, so mixed batches
  misbehave (e.g. `batch blackout on ; people-mask 1 on` refused though both halves are
  allowed while locked; live batches not atomic). Moderate refactor to per-command gating.
- **#7 live commands never run from a cue on-enter line or the editor console** (both go
  through `host::apply`, which has no `apply_live` path).
- **#8 `status` people wording is misleading when simulating with real cameras attached**
  (one count + "seen by M cameras" merges sim and real). Concrete wording proposed; a clean
  split needs per-source counts from the frame.
- LOW: alignment count uncapped; `console::run` ignores `Gate::Refuse` (unreachable today).

## Follow-up batch (shipped after the round-6 merge)

Five more fixes, each verified by code-read + a unit test (no live rig this session):

- **Sim #3 (partial)** — `floor_meeting` now requires the crossing to be in front of *both*
  cameras (`tb > 0`), not just ray a. A crossing behind camera b (which cannot see a person
  behind it) no longer fuses two unrelated cut-off people. Test
  `two_cut_off_views_crossing_behind_a_camera_are_not_one_person`. The remaining part — the
  `group_distance` meeting cost is still a flat `0.0`, so two genuinely-crossing-in-front
  cut-off people can still tie on the wrong group — is left as a tie-break refinement.
- **Control #8** — `status` now names the virtual and real sides apart while simulating:
  "N simulated people (M virtual camera(s)); R real seen by K camera(s)", from per-source
  room/camera counts, instead of one merged total with a "(simulated)" tag.
- **Caps** — camera touch alignments are capped at `MAX_ALIGNMENTS = 128` at the scriptable
  `align-camera … point` path, parity with the surface/camera caps. Test
  `a_project_caps_its_camera_alignments`.
- **Spray #9** — a swatch pick now needs a touch: a hand known not to be touching the wall
  (Touching mode) passing over the palette no longer changes anyone's colour; Held mode
  (touch unknown) still hover-picks. Test `a_hand_not_touching_the_wall_does_not_pick_a_swatch`.
- **Sim #10** — `solve_auto` only runs the coplanarity eigensolve on finite points; a NaN/inf
  match now falls through to the full-lens solve, where `check_points` returns a clean error
  instead of reaching nalgebra's `SymmetricEigen` first.

Still deferred (need a live/visual rig or a larger refactor): Control #6 (per-command batch
gating), Sim #3 cost tie-break, Sim #9/#11 (degenerate-but-confident calibration rejection),
and the shader/mask/compositor items.

## Verified clean / refuted
- `MAX_PROJECTORS` is enforced on every path; event zones (32), cues (999), batches (64),
  lines (4096 B) are all capped; masks/outlines are bounded by projector count.
- `save`, `reload`, `quit`, `exit` are gated correctly; `apply_blackout` validates ids first.
- Mutate-before-validate in the command appliers is **safe**: the control path applies on a
  clone and commits only if `validate()` passes, so an invalid state is discarded.
- Drawing: the eviction index arithmetic is correct; `seen`/`current`/`selected` are bounded;
  no reachable panic; palette hit and shader band agree; the canvas is `Rgba16Float`.
- Shadow: spark/echo buffers are capped; no NaN/÷0 on finite inputs; style switches clear
  stale state; the black-picture fallback is correct.
- Sim: people-count clamp 1..6 has no off-by-one; sim/room id spaces do not collide; a
  missing camera resolves to `None` and never grabs another camera's mask.
