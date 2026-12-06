# Kenji Watanabe reviews Lumencast, round 3

Same guy. TD on Windows towers, Orbbec/ZED depth cameras, MediaPipe, OSC everywhere, a Python watchdog on every box. I don't know or care who makes this. 30-minute budget. This round is "interactive, people-aware projection", which is literally my day job, so I'm the wrong person to impress with a toggle.

Scratch folder: `/private/tmp/claude-501/-Users-rybosafar-proj-remote/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews3/kenji/`

Round-2 baggage I walked in with:
- Top 5: (1) Spout/Syphon/NDI as a Stream source, (2) a real unattended player plus distinct `send` exit codes, (3) OSC in for the command language, (4) one command language across `exec` and the socket, (5) docs generated from the binary and checked in CI.
- Deal-breakers: no texture input, no OSC, the headless player isn't unattended-ready, docs contradicting the binary (on watch).

---

## 1. 10-second first impression (locked)

(46_people_mask.png, no clicks)

- Gut: "Same skin. A pink blob over a plasma, and a long People block in the projector popover. Status line says `people mask P1 working (… 0 masks/s …)`. Working at zero masks a second?"
- Three words: **powerful, cluttered, fragile**. Cluttered because the popover now holds Send to, resolution, Identify, Blackout, People, Edges and Revert, and it gets cut off (50: "Revert calibration" is half off the bottom; 46: the status line is clipped mid-word). Fragile because the chip says "Preview closed" and the corner says "All good" at the same moment.
- First click: the **Camera** dropdown, to see if my Orbbec or an NDI feed is in it.
- Survives a real show? **Unsure.** Nothing here has seen a real wall yet.
- First-impression score: **3/5** (locked). Down from 4. The mapping UI didn't get worse; the new stuff got bolted into one popover.

---

## 2. Round-2 scorecard

| # | Round-2 item | Verdict | Evidence |
|---|---|---|---|
| 1 | Spout / Syphon / NDI as a Stream source, with crop | **Not fixed** | `exec show.ron "source 1 stream spout TDOut"` → "expected pattern, image <file>, video <file>, camera [name], scene <scene>, silhouette [style], follow-spot, footsteps or drawing; nothing was saved". Guide README: "**Later:** Spout / Syphon / NDI, installers." Video got in; streams didn't. |
| 2 | Unattended player + `send` exit codes | **Partly** | `send --help` now documents "0 done; 1 … error; 2 refused; 3 no answer in time; 4 nothing is listening". That's exactly what I asked for. But `run --help` is unchanged (`--control`, `--no-stdin`, `--watch`). No `--log-file`, no `--start-blacked-out`, no fade. 10-show-day.md still: "Lumencast always starts with the light on, even after a crash." Guide 11 still: "the player … has no Show lock." |
| 3 | OSC in for the command language | **Partly** | OSC in exists now, but only for cues: `/lumencast/go`, `back`, `cue`, `release`, `blackout` on UDP 9000 (14-cues.md). People can come in over the sensor bus on UDP 9100 (07, "Listen for sensors"). No geometry over OSC, no OSCQuery. |
| 4 | One command language (`get-project`, `batch` in `exec`) | **Made worse** | `exec show.ron get-project` and `batch` → "unknown command". Worse: the release CLI rejects every new command family the guide documents for it. `people-mask`, `shadow-outline`, `soft-edges`, `projector-fade`, `events`, `zone`, `align-camera`, `phone-camera`, `people-hold`, `fx 1 draw-camera`, `fx 1 draw-when` all return "unknown command" or "unknown setting". See section 3, step 1. |
| 5 | Docs generated from the binary, checked in CI | **Partly, and it bit me again** | 11-command-line.md now has `<!-- BEGIN GENERATED HELP -->` markers, and 08 no longer says "not in the app yet". Good. But the generated block lists commands that `target/release/lumencast-cli exec show.ron help` does not print (116 lines, no people-mask, no events). The CLI is dated Dec 5 18:26, the editor binary Dec 6 06:02, the guide Dec 6 06:00. So the help was generated from a newer build than the CLI I'm handed. Round 2: the docs lagged the binary. Round 3: the binary lags the docs. Same smell. |
| DB1 | No texture input | **Still a deal-breaker** | See #1. It matters more now; see section 4, item 1. |
| DB2 | No OSC | **Downgraded to "half"** | OSC out for people events (17) and OSC in for cues (14) are real. Geometry and effect params still can't be driven over OSC. |
| DB3 | Headless player not unattended-ready | **Still there** | See #2. On top of that, every new interactive feature is documented for the running editor only. |
| DB4 (watch) | Docs vs binary | **Now a deal-breaker for CI** | See #4 and #5. |

One fixed (send exit codes, as half of #2), three partly, one made worse. The fix I care about most (#1) didn't move.

---

## 3. Task walkthrough

### Task 1: don't light people + shadow outline at Tinker Space, with what I own (about 10 min)

What I'd actually bring: a Femto Bolt or ZED, a Windows tower running TD, my MacBook, an Android phone. Budget isn't the problem; plumbing is.

1. I read docs first, then the CLI. I want this in a file so my CI can render and diff it. `exec show.ron "people-mask 1 on"` → `unknown command 'people-mask' (try 'help')`. Same for `shadow-outline 1 sparks`, `soft-edges 1 on`, `people-hold 1.5`. `exec help` doesn't list any of them. 11-command-line.md says this list is the program's own help and that `exec … help` prints the first group, which includes `people-mask`. The binary disagrees with the manual. Last round I trusted the binary. This round the binary is the stale one. I can't trust either.
2. So I can only set this up in the editor. 15-keep-light-off-people.md: "Mount the camera next to the projector's lens." Projector chip → People → **Align webcam to projector…**. Clear enough.
3. **Camera** dropdown (46): "Default camera". What can go in there? 48 (Cameras panel): **Add camera**, **Add video as camera…**, **Add phone camera**, an MJPEG URL, virtual cameras. No depth camera, no NDI, no Spout. My Femto's depth/IR stream isn't a UVC webcam. My actual sensor kit doesn't plug in.
4. Next idea: TD does the segmentation (I already have a player-index mask there) and sends it in. The sensor bus on UDP 9100 takes people *positions*, and 15 says plainly: "Radar people … do not draw a body mask." So TD can tell Lumencast where people are, but can't give it the mask that Don't light people needs. To feed my mask I'd need a texture input. That's deal-breaker #1, coming back through a new door.
5. Fine, play by its rules. The MacBook webcam can't face the wall while it's on the operator desk. The founder hit exactly that today: 6 of 9 dots, 6.3 px, light fit "40% (poor)" because the webcam mostly saw the person. The guide's own bar is "under 10% is good, up to 25% usable" (15). So the only real-hardware run of **Ignore the projection** failed its own threshold.
6. The phone, then. 18-phone-camera.md: QR code, PIN, Chrome, "Proceed (unsafe)". The founder got "Phone: sending" at 13 fps on the first try today. That's the best news in this round. Clamp the phone on the projector next to the lens, on a charger, out of the exhaust (18 even says so). For Tinker Space that's my setup: projector at one end, phone taped beside the lens, laptop on a long HDMI run or sitting next to the projector.
7. Align: dots, `Aligned with 9 of 9 dots: 1.2 px error (good)` in the guide. On a real wall, not tested. The 4-point fallback reads **0.0 px** (50: "Default camera: aligned (4 points, 0.0 px)"). 16 admits it: "with 4 the error always reads 0". A zero that means "unchecked" next to a zero that means "perfect" is a bad readout.
8. **Learn how the projection looks…** (50). 3 seconds of black/white/RGB/grey. Command: `align-camera 1 default light`, "running editor" only. I can't script that preshow from my watchdog without the editor up.
9. **Don't light people** on. Grow 40, Feather 20, Black/Dim (46). Grow in "projector pixels at 1080 lines". Fine, I like units. The latency paragraph (60–120 ms, keep 150 ms of masks, push the leading edge ahead) is the most honest text in the guide. But a phone at 13 fps is a frame every 77 ms *plus* Wi-Fi *plus* the model. The guide quotes typical latency for a webcam, not for this phone path.
10. **Shadow outline** → Contours, Cycle (49). The render looks good. Look closer: the contour has stair-steps at the top (49, top right). The guide says why: "the mask's grid is coarse, so the outline is smoothed rather than following every finger." On a 4 m wall those steps are hand-sized. The neon render (`shadow_outline_neon.png`) hides it better than contours.
11. Headless check: `render show.ron --out a.png` takes 0.11 s, but "`render` is a still frame without simulated people". So I can't produce a CI image of the mask or the outline at all, and `exec` can't even switch them on.

Outcome: on paper, done in the editor with a phone. By CLI: **failed at step 1**. With my own sensors: **not possible**.

### Task 2: bare-hands graffiti wall for a workshop (about 7 min)

12. 16-draw-on-the-wall.md. Drawing camera per projector, **Touch the dots**, **Draw when** Auto/Touching wall/Pointer held, up to 9 cursors. The model is right: one camera owns the wall, so the audience can't paint. Hands come from keypoints plus the body outline, "never from dark areas, so shadows on the wall do not matter". Good call. That's where most hobby touch walls fail.
13. Camera placement: "close to the wall, looking along it … about 30 cm out" is the good option. That's a phone on a stand again. A laptop webcam can't do it.
14. **Touch the dots** (47, render `touch_the_dots.png`): 9 targets. The top row sits about 15% down from the top edge. On a 3 m tall projection that's about 2.5 m up. Most workshop kids can't reach it, and neither can I. The guide never mentions reach height. "4 targets" doesn't help either, because the corners are also in the top row.
15. 47 again: the window says "Touch target 2 of 9 · Target 1 touched." and directly under it "**Saved: aligned with 4 points, 0.0 px**". That's the *old* alignment shown during a new run. I'd read it as "it already saved after one touch".
16. Touching vs hovering from a front camera "cannot be measured from one picture" (16, Limits). With a front camera it falls back to Pointer held (hold 0.3 s). Honest, but a workshop with "hold still to start" is not a smart board. A real touch wall uses a 2D LiDAR along the wall (Modulo Kinetic documents three Hokuyo UST-10LX for exactly this; see section 5). There's no way to feed one into Lumencast as touches. The sensor bus carries people, not touch points.
17. CLI: `fx 1 draw-camera default` → "unknown setting 'draw-camera'". `source 1 drawing` works. I can make the surface but can't configure it from a file.
18. The cursor colour: 16 says "magenta, cyan or orange, whichever is furthest from your paint colours". `drawing_cursor.png` is a yellow-orange ring. Fine, that's orange. Not a bug, just me checking.

Outcome: on paper, done in the editor. On a real wall, the top-row targets are a reach problem, and "touching" needs a camera position the guide prefers but my kit for it (LiDAR) can't connect.

### Task 3: music reacts to people walking in and out (about 5 min)

19. 17-events-out-music.md. OSC to `127.0.0.1:9000`: `/lumencast/person/enter i:id`, `leave`, `count`, `zone/<name>/enter|leave|count`, `empty`, `first`, `/lumencast/people f:n`. The schema is clean, the debounce is stated (0.3 s in, 1 s out), and there's a `Test` button and `events test`. An OSC In DAT in TD would light up in a minute. This is the part of the update I'd actually use.
20. What's missing for me: positions. No `/lumencast/person/<id>/pos x z`, so I'd still run my own tracker for anything spatial. There's no version or hello message either (my round-2 plan note about versioning the `people` schema applies to this outbound one too).
21. **Port 9000 is used three times** in the guide. Events out defaults to *send to* 127.0.0.1:9000 (17). OSC cues *listen* on UDP 9000 (14). The sensor bus lists "OSC 9000" (07). On a single box with cues on, Lumencast sends its own events to its own cue listener. And 17 tells me to point TD's OSC In at 9000 on the same machine, which Lumencast may already hold. Not tested (I'm not binding ports), but that's how it reads from the docs.
22. MIDI: virtual "Lumencast" port, macOS only. CC20 = `count × 16`, capped at 127, so it saturates at 8 people. At a busy Tinker Space opening that's a flat line within minutes.
23. CLI: `events osc 127.0.0.1 9000`, `zone add door floor 0 0 1 2`, `events on` → all "unknown command". Floor zones need calibrated cameras anyway ("Floor zones do not react" in 17's troubleshooting). Projector zones need the alignment. So the zone only works after the step that scored "poor" today.

Outcome: on paper, done in Settings. The best-designed piece of the update. Not configurable headless with the CLI I have.

### Task 4: show day, what goes wrong live (about 6 min)

24. **Camera lost:** the mask fades out over a second, Health says `People mask on P1: camera lost`, people get lit again (15, "During the show"). Fail-light, gracefully. For a show that's right. For a "don't dazzle people" feature I want the choice.
25. **Mask jumps past 60% in half a second:** it *pauses*, meaning full light (15). At Tinker Space someone stepping sideways in front of the lens at the projector end covers most of the frame fast. That's the exact moment a person is closest to the lens, and the moment this feature turns the light back on into their face. "Someone walking up to the lens grows the mask gradually and stays masked" only covers walking straight up slowly. I want a per-projector **fail dark / fail light** setting.
26. **Phone drops off Wi-Fi:** "its picture freezes on the last frame" for 2 seconds before "stopped" (18). If the mask keeps using that frozen frame, the black hole stays where the person was while they walk into the light. Not tested. It reads like a hold-last-frame policy built for a viewer, now feeding a safety mask.
27. **Venue Wi-Fi client isolation:** 18 says use the phone's hotspot and rescan, since the address changes. Then the cert "Proceed" again. Do that before doors, not during.
28. **Something in the editor breaks:** fallback per 10-show-day.md is `lumencast-cli run show.ron`. That player has none of the people features documented, and this CLI doesn't even parse the commands. Whether it can load a file the new editor saved with people-mask settings in it: **not tested**. I couldn't produce such a file with the CLI. That's the first thing I'd check before trusting the fallback.
29. **Editor project in a temp folder, projector choice not saved until Save** (today's live test). Every screenshot (46–50) says "Untitled". If the machine reboots before someone hits Save, the alignment "saved in the project" is gone. The light calibration lives in the data folder, so it survives but points at a project that doesn't.
30. **What's good:** on/off for people mask and shadow outline are the only changes allowed in locked Show, over `send` too (15). Blackout wins over everything. Health names each failure in plain words. With the new `send` exit codes my watchdog can tell "locked" (2) from "hung" (3) from "not running" (4). That I can build on.

Time used: about 28 of 30 minutes.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | `exec show.ron "people-mask 1 on"` vs 11-command-line.md generated help | The release CLI rejects 10+ documented command families | information | annoyed → defeated | 5 | No. GUI-only for me. |
| 2 | 48 Cameras panel / 15 Camera dropdown | No depth camera, NDI or Spout; my sensors can't feed the mask | selection (missing) | defeated | 5 | No |
| 3 | 07 + 15, sensor bus | TD can send people positions but not a body mask | coordination | annoyed | 4 | No |
| 4 | 46 status line | "working" at "0 masks/s"; line clipped | understanding | unsure | 2 | Partly. Probably sim-only. |
| 5 | 50 and 47, "4 points, 0.0 px" | A zero that means unchecked; shown again mid-touch-run as "Saved" | understanding | unsure | 3 | Yes, via 16 Limits |
| 6 | 49 contours | Stair-step outline from the coarse mask grid | understanding | neutral | 2 | Yes, guide explains |
| 7 | 47 / touch_the_dots.png | Top-row targets roughly 2.5 m up on a 3 m wall | design | anxious | 3 | No |
| 8 | 14 / 17 / 07, port 9000 | Events out, cue OSC in and sensor OSC all on 9000 | understanding | anxious | 3 | No (not tested) |
| 9 | 15 "During the show" | Mask pauses into full light exactly when someone fills the lens | understanding | anxious | 4 | No |
| 10 | 18 phone stop | Frozen last frame for 2 s while feeding a safety mask | understanding | anxious | 3 | No (not tested) |
| 11 | `render` | No people in renders, so no CI artifact for mask/outline | use | annoyed | 3 | No |
| 12 | 14-cues.md | The WebSocket format lives in `crates/lumencast-sensors/PROTOCOL.md`, a path in the source tree a binary user doesn't have | information | annoyed | 2 | No |
| 13 | 50 popover | "Revert calibration" cut off; one popover holds everything | use | annoyed | 2 | Scroll, presumably |

- **Most confusing moment:** #1. I had the guide's command table open in one window (`people-mask <projector> camera <name>|default | grow <0..200>`) and the release `lumencast-cli` in the other, saying `unknown command 'people-mask'`. The help block has GENERATED markers, so somebody built the generator. It just wasn't run against the binary in `target/release/`.
- **Best moment:** #19. The events-out OSC table. Flat addresses, stated debounce, a Test button. Plus the phone camera working first time at 13 fps on real Wi-Fi.
- **Undo / fear:** never feared losing work in a file. Did fear the mask turning the light *on* when someone fills the lens (#9).
- **Lag:** not tested live. The guide's 60–120 ms figure isn't for the phone path.
- **Mode confusion:** #5, old alignment status shown during a new run.
- **Abandonment point:** step 4. When I learned I can't hand Lumencast my own mask, it stopped being something I'd put in my pipeline. Same root as round 1 and 2: no texture in.

---

## 4. New problems this update introduced

1. **Interactive features without a texture input are a closed box.** Everyone I work with already has a better person mask (depth camera, player index, MediaPipe on a GPU box). Lumencast can only see people through a webcam, a phone, an MJPEG URL or a video file. Spout/NDI in would make Don't light people *my* mask plus *its* warp. It's still "Later".
2. **The CLI fell behind the editor.** 10+ command families documented for `exec`, all rejected by the shipped CLI. For a protocol person this is worse than missing features: the docs claim one language and ship two.
3. **Everything new is editor-only at runtime.** Align, light learning, touch-the-dots, events test: "running editor". The headless player gets none of it, and the fallback player in 10-show-day is the one with no people features.
4. **Safety policy is one-size.** Camera lost or mask too big → fade to *light*. Right for a gig, wrong for "don't dazzle". No fail-dark option.
5. **Port 9000 overload** across events out, cue OSC in and sensor OSC (from the docs).
6. **Popover sprawl.** The projector chip popover is now the whole interactive control surface: People, Ignore, Hold, Outline (style, colour, strength, thickness, speed, fill), Edges, Revert. It clips (50). 46 and 50 also reorder depending on which toggles are on.
7. **Readouts that look good while saying nothing:** "0.0 px" for 4 points, "working" at 0 masks/s, "All good" next to "Preview closed" (46, 47, 49).
8. **Reach and room geometry aren't in the docs.** Top-row touch targets, a person near the lens covering 35% (46: "covers 34%"), parallax with a phone a few cm from the lens. All the formulas are there for parallax, none for reach.
9. **Real-wall evidence is thin and the one real number is bad.** Light fit 40% (poor) on the only real run. Mask on real people, outline, touch drawing, music and soft edges: synthetic only.

---

## 5. Targeted competitor check

What matters most to me against this update: doing people masks and touch walls in TD with real sensors, versus Lumencast's webcam-only path.

- **TD + depth camera for the body mask.** Derivative's Orbbec TOP page: the native Orbbec TOP gives colour, depth and point cloud, but body tracking (Player Index) needs the Kinect Azure TOP path, and the Player Index "may have additional hardware requirements (CUDA capable graphics card)". https://derivative.ca/UserGuide/Orbbec_TOP and https://derivative.ca/UserGuide/Kinect_Azure_TOP . Forum and Orbbec threads report player index stutter or breakage after firmware updates: https://3dclub.orbbec3d.com/t/touchdesigner-player-index-color-broken/4519 . So TD's path is more capable (depth sees people regardless of projected light, so no "Ignore the projection" hack is needed), but it's GPU-bound and brittle. Lumencast's phone-plus-learned-light path is cheaper and slower to break, and weaker. The winner for me is TD's mask *into* Lumencast's warp, which needs Spout/NDI in.
- **Touch walls with 2D LiDAR.** Modulo Kinetic documents interactive walls with Hokuyo UST-10LX 2D LiDARs, with calibration and hand detection per wall plane: https://support.modulo-pi.com/modulo-kinetic-manual/v6/en/topic/interactivity-with-2d-lidars . UAL's lab has an RPLidar-to-TD workflow: https://lab.arts.ac.uk/books/projection-mapping/page/interactive-projections . A Derivative forum thread notes a person touching the projection blocks the image unless you use an ultra-short-throw: https://forum.derivative.ca/t/hardware-for-td-interactive-projections/292259 . Lumencast's camera-only "Pointer held" is a workshop toy next to a LiDAR touch line. Its strengths: no hardware, and it ignores shadows. I didn't run Modulo or TD for this; this is from their docs.

Bottom line: for the Tinker Space show, Lumencast's webcam/phone approach is the right *cheap* answer. For my jobs I'd keep sensing in TD, and Lumencast still can't take TD's output.

---

## 6. Peak–end retrospective and message to a friend

Peak: the events-out OSC table, and reading that the phone camera worked first time at 13 fps over real Wi-Fi. End: the guide's command table saying `people-mask` while the shipped CLI says "unknown command", ten times in a row. It ended on "the docs and the binary disagree again, the other way round this time". In a week I'll remember: "Built a whole people pipeline, clever ignore-the-projector trick, still can't take my mask or my texture, and the CLI doesn't know any of it."

Studio Slack:

> lumencast did an "interactive" drop: projector goes black on people via a webcam/phone next to the lens, shadow outlines, bare-hands drawing wall, OSC/MIDI events out (osc schema is actually clean, /lumencast/person/enter etc). phone-as-camera over a QR code worked first try for them. BUT the release cli doesn't know any of the new commands even though the docs list them, everything is editor-only, and you can't feed it a depth cam mask or spout/ndi. fine for a one-night webcam gig, not for our rigs.

---

## 7. Pay / switch / recommend

- **Use next week?** Same CI render check as before. Plus I'd point TD's OSC In at its events out for a quick audience-count prototype. That's new.
- **Pay?** Still free. I'd contribute, and the PR I'd write changed: "Stream" source (Spout/NDI) *and* "mask from stream" for Don't light people. One feature, two wins.
- **Switch?** No. Same single flip as rounds 1–2, Spout/Syphon/NDI in. This round adds a second: let an external mask drive Don't light people.
- **Recommend:** **6/10**, unchanged. `send` exit codes and OSC events out push up. The stale CLI and editor-only runtime push down.

What changed in my answer: from "nice CLI, good editor show-day story, can't take input" to "good editor show-day story, real interactive features for webcam users, can't take input, and the CLI is now behind the editor."

---

## 8. Rubric scores

| Dimension | R2 | R3 | Cited evidence (R3) |
|---|---|---|---|
| First impression (locked) | 4 | **3** | Section 1: one clipped popover, "working" at 0 masks/s, "Preview closed" with "All good". |
| Clarity | 4 | **3** | Guide help vs CLI (#1), "0.0 px" readouts (#5), port 9000 triple use (#8). Docked up: the latency and Limits sections in 15 are the clearest technical writing in the guide. |
| Learnability (initial) | 4 | **2** | All four tasks failed by CLI at step 1 (steps 1, 17, 23). GUI path only on paper. |
| Efficiency / power | 2 | **2** | Can't use my depth cameras or TD mask (steps 3–4). Events out is quicker than writing my own OSC tracker for counts (step 19), which keeps it off 1. |
| Sense of control and safety | 4 | **4** | `send` exit codes 0–4 (scorecard #2), on/off allowed in locked Show, Blackout wins (step 30). Docked: no fail-dark option (step 25), light-on player restart. |
| Feedback and responsiveness | 4 | **3** | Render still 0.11 s, but renders have no people, so mask and outline can't be checked headless (step 11). Live latency not tested; the phone path isn't covered by the stated figures (step 9). |
| Delight / expressiveness | 3 | **3** | Contours and neon outlines look good (49), stair-stepped up close (step 10). The OSC events schema is a small grin (step 19). |
| Trust / show-readiness | 3 | **2** (interactive layer) | The only real run of Ignore the projection scored 40% (poor) against its own 25% bar (step 5). Fails to light when someone fills the lens (step 25). Fallback player has no people features (step 28). Mapping-only trust stays at 3. |
| Results worth effort | 3 | **3** | In the editor these are toggles; the result is a real effect. For me the effort is a dead end at step 4. |
| Likelihood to recommend | 6 | **6** | Section 6 message: "fine for a one-night webcam gig, not for our rigs." |

---

## 9. Top 5 changes now (ranked)

1. **Ship a CLI built from the same commit as the editor, and fail CI when `exec x help` differs from the guide's generated block.** **Before 15 Dec.**
   *Why:* #1, steps 1, 17, 23. The show-day fallback player is this CLI (10-show-day). If it can't parse the people commands, the fallback isn't real.
   *Fixed when:* `target/release/lumencast-cli exec show.ron "people-mask 1 on" "shadow-outline 1 neon" "events osc 127.0.0.1 9001" "zone add door projector 1 0 0 0.3 1"` replies ok and saves. `validate` prints the people settings. A file saved by the editor with all new features loads in `run` without dropping fields.
2. **Fail-dark option and a phone-dropout policy for Don't light people.** **Before 15 Dec.**
   *Why:* steps 25–26. The feature exists to keep light off faces, and its two safety fallbacks turn the light back on.
   *Fixed when:* a per-projector "If unsure: Light / Dim / Dark" setting exists. On phone or camera loss the mask grows to cover the last-known people plus margin (or dims the projector) instead of freezing the old mask. A test with the phone's Wi-Fi switched off mid-walk shows no light on the walker.
3. **Spout / Syphon / NDI as a Stream source, plus "mask from stream" for Don't light people and Shadow outline.** Not before 15 Dec; first thing after.
   *Why:* deal-breaker since round 1, now also blocking every serious sensor rig (steps 3–4). Depth cameras don't see projected light, which makes Ignore the projection unnecessary.
   *Fixed when:* TD's player-index TOP over Spout/NDI drives the people mask on a projector, aligned with the existing homography, and `source S1 stream ndi TD` works in `exec` and over `send`.
4. **One real-wall test pass with a phone at the lens, written down with numbers.** **Before 15 Dec.**
   *Why:* section 4 item 9, step 5. Today's only real number is "fit 40% (poor)".
   *Fixed when:* the guide or a test log has: dot error, light-learning fit, mask latency measured with a phone at 13–15 fps (person edge vs mask edge, in ms), touch-to-paint offset in cm, events-out latency. And the top-row touch target height is checked on a 3 m wall, with targets placed within reach or a "lower targets" option.
5. **Clean up ports and readouts.** Before 15 Dec for the ports.
   *Why:* #8, #4, #5.
   *Fixed when:* events out defaults to a port Lumencast doesn't listen on, and Health warns if events out targets one of Lumencast's own listening ports. 4-point alignment reads "4 points (no error check)" instead of "0.0 px". "working" isn't shown at 0 masks/s. The WebSocket protocol doc ships in `docs/guide/`, not `crates/`. OSC events also carry `/lumencast/person/<id>/pos` and a version message.

---

## 10. Deal-breakers left today

1. **No texture input (Spout / Syphon / NDI).** Unchanged, and now it also blocks feeding my own people mask.
2. **The shipped CLI doesn't match the documented language.** New this round. My whole integration is `exec` plus `render` plus `send`, and the CLI knows none of the new features.
3. **Headless player still isn't unattended-ready.** No log file, light-on start after a crash, no fade, no Show lock, no people features. The `send` exit codes are fixed, which is the one piece that moved.
4. **On watch:** Don't light people's fail-to-light behaviour. If it dazzles one visitor at Tinker Space, that's the review everyone remembers.

Not tested, not guessing: mask latency and accuracy on real people, phone dropout behaviour, port 9000 conflicts, outline quality on a real wall, touch drawing with real hands, MIDI into Ableton, GPU load with TD fullscreen on the same card, Windows/Linux builds.
