# Round 5 — QA swarm (spray wall + shadows + multi-person simulation)

Six agents reviewed the interactive drawable-wall / shadow-outline / people-mask / simulation
code against the live scenario "several simulated people spray-paint a wall while their shadows
are outlined." Findings were cross-checked against live runs of the real binary (headless, 55 fps
minimise harness, control port 7901) before anything was fixed. Agent reports are untrusted until
verified — two of the top claims were **refuted** by direct checking (below).

## Fixed in this pass (branch `fix/qa-swarm`)

### CRITICAL — one control command crashes the whole show
`crates/lumencast-core/src/command_people.rs` `parse_hex` sliced a byte string on a non-char
boundary. `fx <S> palette colors €€` (or any multi-byte char in a 6-"char" colour) panicked on the
egui UI thread; with no `catch_unwind`/`panic=abort`, the editor **and its projector outputs** die.
Reachable from the control port, in-app console and MCP, even on a locked show, even for a surface
that doesn't exist.
**Reproduced live** — one command killed the running instance (`panic ... end byte index 2 is not
a char boundary; it is inside '€'`).
**Fix** — reject anything that isn't ASCII hex before slicing (also closes Rex's `+f+f+f` nit).
Regression test added (`hex_tests`).

### HIGH — "drips" render as fixed glitch bars, not organic runs
`crates/lumencast-render/src/shaders/people.wgsl` `fs_draw` drip block. Four compounding defects:
drip columns keyed only on `x` (fixed banding), trigger `up.a>0.3` fires under essentially all
spray, the run baked permanently (~25 % of canvas height at the default `fade=0`), and colour was
washed (rgb blended by a different factor than alpha). Matches the vertical magenta streaks seen
live in the 5-person run.
**Fix** — far fewer/narrow columns, trigger only on genuinely pooled paint (`up.a>0.55`), a <1
per-texel taper that self-limits run length regardless of canvas fade, and the same blend factor
for colour and alpha so a run keeps its hue.

## Verified and REFUTED (no change — agent claims that did not survive checking)

- **"Palette strip + cursors vanish without a people-mask" (Tomas, HIGH/CRITICAL).** The
  `masks.contains_key` gate on `draw_overlays` (engine.rs:181) is real, but the palette and cursors
  are also drawn in the wall **content** pass; the gated overlay is only a re-draw *above the mask*
  so a hand reaching for a swatch isn't blacked out (people_fx.rs:131). Live shots with mask **off**
  (and shadow off) show the palette fine, and snapshots use the same render path as the real
  projector (engine.rs:2). Gate is correct.
- **"Simulated people are double-counted per camera" (Priya, (A)).** `PeopleFrame::count()` is a MAX
  over sources, not a per-camera sum; `simulate at-projector` dedups cameras by name. No leak.

## Positive confirmations

- **Input validation is robust** (Rex + live): `opacity 5`, `grow 99999`, `simulate on 99`,
  `depth -7`, bad styles, odd coord counts — all cleanly rejected, no clamping, no crash. Batches
  are atomic (validate-then-swap); server caps line length, client and batch counts. `parse_hex`
  was the one hole.
- **Per-hand spray colour is sound** (Maya): the prior `SWATCH_BASE` slot-clobber fix holds; two
  hands never share colour state; segment/palette slots are disjoint.
- **Shadow-outline camera-loss honesty is coherent** (Tomas): it inherits the mask's hold-then-fade
  envelope and shared status; no instant relight, no false "working". The earlier round-4 fix holds.
- **Core lifecycle is clean** (Lena): `remove <surface>` frees GPU state + strokes; `simulate
  on/off` has no growing Vec and drops virtual-camera workers; mask/outline off→on fully rebuild
  with no stale held/fading step.

## Backlog (real, not fixed this pass — mostly edge cases / product decisions)

Severity, then location, then the trigger.

- **MED — live commands bypass the show lock** (Rex #2): `control.rs:119-123,249-252` — `clear`,
  `pause`, `seek`, `learn-background`, `events test` run while locked. Partly a product decision.
- **MED — unbounded growth** (Rex #3): surfaces (`project.rs:310`), camera entries
  (`people_setup.rs:418` via `tracking cam-N on`), alignments (`space.rs:411`) have no cap; the
  per-command project clone/diff slows as they grow.
- **MED — count conflates sim + real people** (Priya (A')): a calibrated real camera's phantom
  blobs add to the simulated N in one number; "N people seen by M cameras" wording misleads. Report
  sim vs real separately.
- **MED — sim+vision freeze when the editor is covered with no visible output window** (Priya (B)):
  simulation stepping + people vision run only in the `ui` pass, not `logic`. Intended headless path
  is a visible projector-output window; there is no logic-only stepping. Hurts automated/headless QA
  (worked around here with minimise mode, which keeps ~55 fps).
- **MED — cue fade between two drawable-wall looks wipes the wall** (Lena #1): `cue_player.rs:52-58`
  treats differing `Drawing(fx)` as non-interpolable → fresh `FxState` replaces strokes at fade end.
  Fade 0 and colour-only changes are safe.
- **MED — stale active strokes draw a straight line after a render gap** (Lena #2): `hide`/`opacity
  0`/`blackout` → people move → `show`/`blackout off` joins each hand's old point to the new one.
- **MED — drawing camera dangles after its wall is gone** (Lena #3), and **remove-projector orphans
  its mask/outline/draw-camera/sim camera** (Lena #4).
- **MED — `draw-camera default` while simulating uses the real camera's homography** (Lena #5): sim
  hands are warped; auto/default/`sim:At P1` place the same people three ways.
- **MED — people state not freed when source leaves a people kind** (Lena #6): `source 1 drawing →
  pattern → drawing` brings old strokes back; textures stay allocated.
- **MED — shadow/people-mask auto-pause "covers too much"** when people fill the frame (seen live at
  69–88 % coverage, strength 0). Confirm the coverage threshold is what the operator wants.
- **LOW — MAX_STROKES(400) eviction can alias an active hand's stroke** (Maya/Lena #11): index-0
  active stroke merges with another hand's after 400 strokes.
- **LOW — palette picks never pruned / every picked swatch stays highlighted forever**, across
  clears (Maya/Lena #7).
- **LOW — each `snapshot` steps the drawing 1–2 extra frames**, adding spray stamps (Lena #15).
- **LOW — misc** (Rex #4-7, Lena #12-14): align tool overwrites an open Space tool; snapshot writes
  arbitrary paths while locked; OSC DNS per-packet on an unresolvable host; several `unreachable!`
  correct-by-construction today but fragile to new `Command` variants.
