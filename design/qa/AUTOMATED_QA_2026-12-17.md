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

No new bugs were fixed because none low-risk-and-clearly-correct were found. The two things that
needed a judgement call — the **port-9000** footgun and the **fail-open-on-camera-loss** posture —
were escalated and then implemented per the coordinator's decisions (see "Decisions implemented").

## Findings

| Sev | Area | What | Repro | Fixed? | Test |
|-----|------|------|-------|--------|------|
| MED | sensors / events-out | **Port-9000 self-loop.** events-out default OSC target is `127.0.0.1:9000`; the sensor bus's OSC input (`OSC_PORT`/`DEFAULT_OSC_PORT`) also defaults to 9000. With events enabled + bus running on one machine with defaults, the app UDP-sends its own `/lumencast/*` events into its own listener. | Enable events, run sensor bus, both default; app sends `/lumencast/people` (+others) to 9000. | **Yes (Decision 1)** — default kept at 9000; narrowed `loopback_warning(bus_osc_port)` now wired into editor Health + the `status` reply, warns only when the bus is actually bound to the same port. | `loopback_warning_fires_only_on_a_real_overlap`; `people_events_output_never_drives_the_bus_input` |
| LOW→info | people_mask_fx / render | **Fail-OPEN on camera loss.** When the camera stops, the mask `envelope` fades to 0 over `FADE_S` (1 s) and the projection resumes over where people were. Same on `COVERAGE_CAP`/`COVERAGE_HARD_CAP` (fades out "so the show stays lit"). Correct for "don't black out the show", but a bright projector *can* re-illuminate a person when the camera drops. | — | **Yes (Decision 2)** — added `LOST_HOLD_S = 0.6 s`: a lost camera now holds the mask at full strength for that window before the 1 s fade, so a brief dropout never re-lights. Fade still completes if the camera stays gone; coverage-cap path unchanged. | `a_lost_camera_fades_the_mask_out_over_a_second` (updated), `a_brief_dropout_within_the_hold_never_lowers_the_mask` (new), `a_mask_covering_most_of_the_image_is_capped_not_blacked_out` (unchanged) |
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

## Decisions implemented (per coordinator)

**Decision 1 — port 9000 (keep the default, warn only on a real overlap).** The events-out default
target stays `127.0.0.1:9000` (the TouchDesigner/Max convention). `EventsConfig::loopback_warning`
was narrowed to take the bus's **live** OSC input port — `loopback_warning(bus_osc_port: Option<u16>)`
— and warns only when events-out targets a loopback host on the port the bus is actually bound to.
No warning when the bus is off (`None`) or listening elsewhere, so sending to TD on 9000 without the
bus is silent. Wired into:
- the editor **Health** panel (`outputs_strip.rs`, chained into the `events_out` warnings), and
- the **`status`** reply (`control.rs`), which the CLI `lumencast-cli status` receives.
The live port comes from a new `Remote::osc_input_port()` (`remote.rs`), reading the bus's bound OSC
listener. Exact warning text (parameterised by the live port):
> `Music events are being sent to port 9000, which Lumencast's own sensor input is also using — your music app won't receive them. Change the events port or the sensor port.`
Guide `17-events-out-music.md` gained one troubleshooting line.

**Decision 2 — camera loss (hold then fade).** New constant **`LOST_HOLD_S = 0.6 s`** in
`people_mask_fx`. When the camera is `CameraLost`, the mask is now held at full strength for
`LOST_HOLD_S` (on top of the `LOST_AFTER_S = 0.6 s` before loss is even declared, and the
leading-edge `HOLD_S = 0.15 s`) before the existing `FADE_S = 1 s` fade begins — so a brief webcam
dropout never re-lights a person. The fade still completes if the camera stays gone (the show never
permanently blacks out). The coverage-cap / flood path (`TooMuch`) is unchanged: it still fades at
once, since there the camera is live and the mask is wrong, not stale. Total camera-loss-to-dark is
now `0.6 + 0.6 + 1.0 = 2.2 s`. Guide `15-keep-light-off-people.md` gained one line.

## What was added

6 new/updated tests (all green):
- `lumencast-core people_events`: `loopback_warning_fires_only_on_a_real_overlap` (narrowed)
- `lumencast-core people_mask_fx`: `a_brief_dropout_within_the_hold_never_lowers_the_mask` (new),
  `a_lost_camera_fades_the_mask_out_over_a_second` (updated for the hold-then-fade timeline)
- `lumencast-core effects`: `draw_palette_hit_test_boundaries`
- `lumencast-core tests`: `parsing_and_applying_adversarial_commands_never_panics` (fuzz net)
- `lumencast-sensors osc`: `people_events_output_never_drives_the_bus_input`

New API: `EventsConfig::loopback_warning(Option<u16>)` + `SENSOR_BUS_OSC_PORT`;
`Remote::osc_input_port()`; `people_mask_fx::LOST_HOLD_S`.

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
- raw `rtk proxy cargo clippy --workspace --all-targets -- -D warnings`: clean (the only "warning" is a
  transitive-dep future-incompat note about `block v0.1.6`, not a lint on our code; clippy exits 0)
- raw `rtk proxy cargo test --workspace`: **920 passed, 0 failed, 5 ignored** (the 5 are pre-existing
  perf benchmarks).

Nothing left red or newly ignored.
