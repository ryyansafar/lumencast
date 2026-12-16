# Automated QA pass — 2026-12-17

Branch `qa/automated-testing` (cut from `main` @ `c08db55`). Baseline before this pass:
**915 passed, 0 failed, 5 ignored** (the 5 are pre-existing perf/benchmark `#[ignore]`s).

Scope: find what the existing suite misses and what is actually broken, focusing on input
robustness, the people/interactive pipeline, CLI/MCP/control/sensors, render correctness, and
determinism. Headless/unit tests only; no GUI driven.

## Headline

The codebase is unusually well tested and defensive. A broad parse/apply fuzz found **no panics**;
the command parser rejects NaN/inf/out-of-range at the boundary (`check_range` gates every ranged
number), the control server already handles oversized/partial/non-UTF-8/EOF input, and the
safety-critical mask pipeline (fail-open fade, coverage caps, hysteresis) is thoroughly covered.

No new bugs were fixed because none low-risk-and-clearly-correct were found. The one real design
footgun (**port 9000**) is documented with tests and a pure helper, and left for a founder decision
rather than silently changing a default. The **fail-open-on-camera-loss** safety posture is correct
and tested, but is a deliberate safety trade-off the founder should confirm.

## Findings

| Sev | Area | What | Repro | Fixed? | Test |
|-----|------|------|-------|--------|------|
| MED | sensors / events-out | **Port-9000 self-loop.** events-out default OSC target is `127.0.0.1:9000`; the sensor bus's OSC input (`OSC_PORT`/`DEFAULT_OSC_PORT`) also defaults to 9000. With events enabled + bus running on one machine with defaults, the app UDP-sends its own `/lumencast/*` events into its own listener. | Enable events, run sensor bus, both default; app sends `/lumencast/people` (+others) to 9000. | No — needs decision. Added pure `EventsConfig::loopback_warning()` helper (not yet wired into UI, to avoid false positives for legit TouchDesigner-on-9000 users). | `people_events::tests::loopback_warning_flags_the_sensor_bus_port`; `osc::tests::people_events_output_never_drives_the_bus_input` |
| LOW→info | people_mask_fx / render | **Fail-OPEN on camera loss.** When the camera stops, the mask `envelope` fades to 0 over `FADE_S` (1 s) and the projection resumes over where people were. Same on `COVERAGE_CAP`/`COVERAGE_HARD_CAP` (fades out "so the show stays lit"). This is correct for "don't black out the show", but means a bright projector *can* re-illuminate a person when the camera drops. | — | No change — correct & tested. Flagged for founder's confirmation of the safety posture. | Existing: `a_lost_camera_fades_the_mask_out_over_a_second`, `a_mask_covering_most_of_the_image_is_capped_not_blacked_out` |
| LOW | app / autosave tests | `autosave_tests` use two fixed `sleep(20ms)` to order file mtimes (recovery = "autosave newer than project"). Reliable on APFS (ns mtime) with a 20 ms margin, but is wall-clock dependent. | — | No — low risk, rewriting needs mtime injection. Noted only. | — |
| — | command parsing | No parse/apply panic found across a wide adversarial cross-product (verbs × nasty args incl. NaN/inf/huge ints/unicode/emoji/ragged point lists). Numbers that should be rejected (non-finite, out-of-range, folded/collapsed quads, bad ids) are rejected with clear errors. | — | n/a | New regression net: `parsing_and_applying_adversarial_commands_never_panics` |
| — | drawing palette | `DrawPalette::hit` boundaries (x=0, x=1 overflow, band edges, non-finite, off, empty, >MAX_SWATCHES, Top vs Bottom) were untested. All behave correctly (no out-of-bounds; `x=1` clamps to last swatch; non-finite → None). | — | n/a | New: `draw_palette_hit_test_boundaries` |

## Port-9000 verdict

Real footgun, not a catastrophic loop. The bus **rejects every address events-out emits**
(`/lumencast/person/*`, `/lumencast/count`, `/lumencast/zone/*`, `/lumencast/empty`,
`/lumencast/first`) as unknown, and the one shared name `/lumencast/people` is rejected because the
bus requires a leading device *string* while events-out sends a bare `Float` count. So the output
can **never actuate the input** — it just floods the bus with malformed packets (log/error-counter
noise) and the intended music software hears nothing.

**Founder decision needed** — pick one:
1. Change the events-out default target port away from 9000 (e.g. 9100-avoiding, or a dedicated
   out port), so defaults never collide. Cleanest, but 9000 is also the TouchDesigner/Max
   convention, so some users *want* 9000.
2. Keep 9000 and wire `EventsConfig::loopback_warning()` into the editor Health panel / CLI
   warnings. Risk: false positive for users who legitimately send to TD on `127.0.0.1:9000` and
   don't run the bus. Could be narrowed to only warn when the bus is actually listening on 9000.
3. Keep the helper unused as documentation. (Current state.)

## Fail-open verdict (founder decision)

`people_mask_fx` deliberately fades the "Don't light people" mask **out** when the camera is lost or
the mask floods — prioritising "never black out the whole show" over "never dazzle a person". This
is sensible for a running show but is a genuine safety trade-off: confirm it is the intended
posture, and consider whether `CameraLost` should instead hold the last mask briefly before fading
(the leading-edge hold already does this for ≤`HOLD_S`; the fade is the longer-horizon behaviour).

## What was added

4 new tests (all green):
- `lumencast-core people_events`: `loopback_warning_flags_the_sensor_bus_port`
- `lumencast-core effects`: `draw_palette_hit_test_boundaries`
- `lumencast-core tests`: `parsing_and_applying_adversarial_commands_never_panics` (fuzz net)
- `lumencast-sensors osc`: `people_events_output_never_drives_the_bus_input`

1 new pure helper: `EventsConfig::loopback_warning() -> Option<String>` + `SENSOR_BUS_OSC_PORT`.

## What was fuzzed / exercised

- `Command::parse` + `Command::apply` over ~55 verbs × ~37 args (two arities each) plus pathological
  raw lines (5000-point polygons, 2000-word opacity, u64-overflow ids, NaN/inf/1e40, unicode/emoji,
  mismatched quotes). No panic; parser still works afterward.
- `DrawPalette::hit` across every boundary.
- Sensor-bus OSC parsing of every events-out address (no actuation).

## Coverage gaps that remain (not addressed — higher risk / lower value)

- `projection_subtract` / `light_model` / `people_fusion`: deep CV; existing tests are good but
  adversarial camera frames (all-NaN, all-saturated, size changes mid-stream) could get more
  property-style coverage. Left alone — easy to write a test that asserts the wrong invariant here.
- Control server `MAX_CLIENTS` (32) rejection path is untested (needs 33 live sockets; mildly flaky).
- Render GPU: existing pixel tests cover Blackout/guides/soft-edges; adding more pixel asserts is
  possible but the current ones already encode the key invariants. Not expanded this pass.

## Verification

- `cargo fmt --all -- --check`: clean
- raw `rtk proxy cargo clippy --workspace --all-targets -- -D warnings`: clean
- raw `rtk proxy cargo test --workspace`: 919 passed, 0 failed, 5 ignored (pre-existing benchmarks).

Nothing left red or newly ignored.
