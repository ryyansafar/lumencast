# Round 4 — Kenji (TouchDesigner power user, drives everything by command)

Simulation-driven functional test. Own offscreen instance, data dir `/tmp/lumencast-r4/kenji`,
control port **7914**. No `cargo build`. Everything below is a real run on this build, driven by
`lumencast-cli send` and judged off the PNGs I snapshotted. Where it's sim-only I say so.

**Headline up front:** the thing that blocked me in round 3 — the shipped CLI/control surface not
knowing the people features — is **gone**. This round I drove people-mask, shadow-outline, drawable
wall, soft-edges, events and `simulate` end to end from the command line, and I could finally *see*
the masks on simulated people headless. That's a real jump. But the moment I stacked the two features
my persona cares about on one projector, they fight, and the camera-loss hold-then-fade that this
round was supposed to add does not render.

---

## 1. What I ran (commands + snapshots)

Boot: `lumencast-cli new show.ron`, then the app offscreen with `LUMENCAST_CONTROL_PORT=7914
LUMENCAST_TEST_HIDE=offscreen`. `status` answered in ~4 s (672 fps editor, 698 fps output).

Core adversarial workflow — **drawable wall AND people-mask on the same projector P1**:
- `source 1 drawing` → `fx 1 brush-style spray` → `fx 1 spread 0.6` → `fx 1 palette on`
  → `fx 1 palette colors #ffffff #000000 #ff2222 #22ff44 #2244ff` → `fx 1 drips on`
- `simulate at-projector 1` → `simulate on 3 touch` → `people-mask 1 on`
- Snapshots: `01_baseline_p1.png` (test card), `02_draw+mask_3touch.png`,
  `03_mask_on_painted.png`, `04_mask_off_painted.png` (A/B over identical paint).

Camera-loss hold-then-fade (task 3), on a bright full-frame solid-white surface so the mask holes show:
- `05_cameraloss_masked.png` (3 people, clean black body silhouette punched out)
- `simulate off` → `06_hold_0_3s.png` (~0.3 s), `07_faded_2_5s.png` (~2.5 s)
- re-run with a ~0.14 s snapshot: `08_pre_drop.png` (silhouette) → `09_hold_fast.png`

Stacked features (task 2): `people-mask ignore-projection on` + `shadow-outline 1 on/style neon`
+ `soft-edges 1 on/width 120` + `events on` + `events osc 127.0.0.1 9000` + `zone add` + `events test`
→ `10_stacked.png`. Then `simulate on 6 jump`→`crouch` → `11_six_crouch.png`. Blackout → `12_blackout.png`.

Stress: `people-hold 0/3/1`, malformed-command battery (18 bad commands), rapid on/off toggles x5,
`simulate on 2 stand` recovery, `blackout on/off`, `cues`/`go`, `lock 1 on`, `phone-camera`.

---

## 2. Per-feature functional verdicts (snapshot = evidence)

| Feature | Verdict | Evidence |
|---|---|---|
| Drawable wall / spray + drips + palette | **PASS** | `02`,`03`: real airbrush clouds (cyan+pink), heavy paint runs as drips, five palette swatches render on the wall bottom. Looks great. |
| People-mask (don't light people) | **PASS (alone)** | `05`: crisp, feathered, body-shaped black silhouette cut out of a white wall from 3 sim people. Grows/feathers as advertised. |
| **Drawable wall + people-mask together** | **FAIL (conflict)** | `03` vs `04`: with the mask ON the green palette swatch is eaten down to a sliver and the blue one is half-gone — the mask blacks out the on-wall palette exactly where a body stands. A hand reaching for a colour kills the swatch it's reaching for. See bug #1. |
| Camera-loss **hold-then-fade** | **FAIL (doesn't render)** | `08`→`09`: 0.14 s after `simulate off` the frame is fully white, no held silhouette. `06` at 0.3 s also white. Expected a ~0.6 s hold. See bug #2. |
| Shadow outline (neon) | **PASS** | `10`: glowing cyan/purple neon edges around the shadow shapes, composes with the mask. |
| Soft edges | **PASS** | `11`: clean feathered black vignette at the frame border, width honoured. |
| Ignore-projection | **UNTESTABLE in sim** | Accepted but status: "Align the camera to this projector first". Inert without a real align-camera light pass. GUI/real-wall only. |
| Music events (OSC / zones) | **PARTIAL** | `events on/osc/zone add/test` all `ok`. Can't verify a listener headless, and the fused person count it would emit is wrong (bug #3). No port-9000 health warning surfaced over the control port. |
| Error handling / robustness | **PASS (excellent)** | 18 malformed commands → 18 clear range-named errors, zero crash, `status` still answered. Best part of the whole surface. |
| Blackout | **PASS visually / status wrong** | `12`: full black. But `status` still said "0 blacked out" and "people mask working strength 1.00" during the blackout. See bug #4. |
| Cues / lock / phone-camera over control | **PASS** | `cues`, `go` (clean "no cues yet"), `lock 1 on`, `phone-camera` all reachable from the CLI now. |

---

## 3. Bugs & surprises (numbered)

1. **People-mask erases the drawable wall's own UI (and would erase the paint).** `03` vs `04`
   over identical paint: mask ON bites the green + blue palette swatches into body-shaped slivers.
   The palette is content on the wall; the mask overlays and blacks it wherever a participant stands.
   The two features my persona most wants on one surface are mutually destructive: you literally can't
   pick a spray colour with your hand because your body blacks out the swatch. This is the headline.

2. **Hold-then-fade does not render on camera loss (the new round-4 behaviour).** `simulate off`
   drops the sim camera; control falls to the empty Default camera which instantly reports 0 people,
   so the mask snaps off in <0.14 s with **no hold** (`09` fully white). Meanwhile `status` at that
   instant lied: "covers 38%, strength 1.00". The fade-off at 2.5 s is correct, but the HOLD half is
   invisible. Whether a *same-camera* person dropout holds correctly I can't tell in sim — `simulate
   off` is the only drop lever and it swaps the camera. Either way, by the brief's own test it fails.

3. **Multi-camera fusion over-counts people — badly, and it scales.** 4 sim people seen by 2 sim
   cameras → the room tracker lists **6**. 6 people → it lists **10–12** (`status`: "12 people seen").
   Each camera sees the right count; fusion doesn't dedup overlapping views. For music events that fire
   per-person / per-zone, this means phantom triggers and double notes. (`people` output is the proof.)

4. **Status telemetry diverges from the actual output in at least three places.** During a full
   blackout, `status` reports "0 blacked out" and mask "working strength 1.00". During camera-loss
   hold, "strength 1.00 covers 38%" while the frame is white. The "0 blacked out" counter clearly only
   tracks per-projector blackout, not global. I don't trust the one-line `status` as ground truth —
   I had to snapshot to know what was really on the wall.

5. **A crowd defeats "don't light people".** At 6 crouching people the mask auto-paused —
   "people mask P1 paused (covers too much)", strength 0.00 — and `11` is fully lit white. Good that
   it won't black the whole room; bad that the exact feature meant to keep light off faces gives up
   precisely when the most faces are present. It does recover (2 people → 20% coverage, working again).

6. **The "covers too much" threshold is inconsistent.** 4 waving people at **74%** coverage ran fine
   ("working", strength 1.0); 6 crouching at **66%** was paused. 66% paused but 74% didn't — the pause
   isn't a simple coverage cutoff, or it latches on a momentary spike. Confusing for a show operator.

7. **Mask compute occasionally blows its 200 ms budget and reuses stale masks.** Log:
   "the people masks took longer than 200 ms; using the last ones" (several times). On this machine the
   ONNX silhouette runs on CPU. A stale mask on a moving person = light leaking onto them for a frame.

8. **Port-9000 health warning never surfaced.** Brief flagged it; `events osc 127.0.0.1 9000` was
   accepted silently and nothing in the log warned. If that warning exists it's GUI-only — a power
   user wiring OSC from the CLI won't see it.

---

## 4. Does the simulation convince me — and what still needs a real wall?

**Convinced the feature *logic* works:** drawable spray/drips/palette, the mask silhouette shape and
feather, shadow-outline look, soft edges, blackout, error handling, and the CLI reach. I watched all of
these render correctly on simulated people. That's a genuine step up from round 3, where I couldn't see
a single person headless.

**Not convinced / can't be, in sim:**
- The drawable-wall + mask conflict (#1) is a *design* failure the sim proved, not a hardware caveat —
  that one's real regardless of the wall.
- Hold-then-fade (#2): sim can't separate "person left" from "camera died" because `simulate off` does
  both. Needs a real single-camera dropout, or a sim lever that drops people while keeping the camera.
- Fusion over-count (#3): two *sim* cameras at the same lens may exaggerate it; a real two-camera rig
  could be better or worse. Needs real cameras + aligned homographies.
- `ignore-projection`: fully untestable without a real align-camera light pass (#, section 2).
- Latency/accuracy on real moving people, phone-camera dropout, the >200 ms stalls under real load,
  OSC into Ableton, MIDI, GPU contention with TD on the same card: all still unverified.

I will not claim any of this works on real hardware. It works in simulation, with the holes above.

---

## 5. Rubric vs round 3

| Criterion | R3 | R4 | Why it moved |
|---|---|---|---|
| Clarity | 3 | **4** | Malformed-command errors are now excellent (named ranges, exact bad value). Docked: `status` telemetry lies (#4). |
| Learnability (initial) | 2 | **4** | R3: all four tasks died at the CLI on step 1. R4: the control surface reaches every people feature; I ran the whole workflow from the command line. |
| Efficiency / power | 2 | **4** | `simulate` + `snapshot` + full command reach = I can script and verify a people show headless. Big win for my workflow. |
| Sense of control & safety | 4 | **3** | Crowd auto-pause and blackout-wins are safe, but the mask still fails *light-on* (crowd #5, hold #2) and `status` can't be trusted (#4). |
| Feedback & responsiveness | 3 | **3** | I can finally see masks headless (up), but telemetry diverges from output and 200 ms stalls appear (flat). |
| Delight / expressiveness | 3 | **4** | Spray+drips+palette on a wall is genuinely fun (`02`,`03`); neon outlines look good stacked. |
| Trust / show-readiness | 2 | **2** | The two headline features destroy each other on one projector (#1), hold-then-fade doesn't render (#2), person count is wrong (#3). Core works; the combination isn't show-ready. |
| Likelihood to recommend | 6 | **7** | The fallback/CLI path is real now, so it's no longer a dead end for me — but I wouldn't run a mask show in a crowd on it yet. |

---

## 6. Top 3 fixes before production

1. **Make the drawable wall and people-mask coexist on one projector.** Composite order must put the
   palette strip and the fresh paint *above* the mask, or exclude a person's own drawing hand region
   from their mask. Right now the mask eats the exact UI the hand needs (#1). This is the whole point
   of putting both on one wall, and today it's broken.
2. **Fix / honestly report camera-loss.** Make the hold actually render when the active camera drops
   (hold the last silhouette for ~0.6 s, then fade), and stop `status` reporting "strength 1.00 /
   covers 38%" when the output is fully lit (#2, #4). A mask operator needs `status` to equal the wall.
3. **Dedup people across cameras before counting / emitting events.** 4 real → 6 shown, 6 → 12 is a
   phantom-trigger generator for anyone wiring OSC/MIDI off person counts (#3). Also reconcile the
   "covers too much" threshold so 66% isn't paused while 74% runs (#6).

---

## 7. One blunt line to a friend

"The command line finally drives the whole people show and the spray wall is a blast to watch — but
turn the don't-light-people mask on over it and it blacks out your own paint palette, and the new
camera-loss hold just... doesn't; I'd script a demo with it, not run a crowded room yet."
