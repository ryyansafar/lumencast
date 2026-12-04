# Diego "DMNTR" Ramírez reviews Lumencast, round 2

Persona card (same as round 1): 31, club and festival VJ, 8 years. Resolume Arena on a Windows RTX laptop, APC40, DXV loops, TouchDesigner over Spout. Small mapping jobs on the side (booth fronts, box stacks). Paid €799 for Arena. Would pay about €300 once, hates subscriptions. Dark, loud booths, 15-minute changeovers, house projectors I've never seen. Biggest fear: output freezing mid-set ("Fear my friends, fear."). No Rust, never touched cargo, still don't care what ".ron" is. Budget again: 20 minutes.

Evidence base: screenshots 01–28, `guides/`, `scenes/`, guide pages README, 01, 08, 10, 11, shortcuts, and the CLI in my scratch folder. I didn't run the editor or `run`. Hot-plug, live drag lag and frame time under load are **not tested**.

---

## 1. 10-second first impression (01_default.png, locked before re-reading my old verdict)

- Gut: "OK, the '4 fps' is gone, and there's a real red BLACKOUT with a B key top right. Looks like a grown-up app now. Source still says Pattern / Image / Camera / Scene. Where's Video? Where's Spout?"
- Three words: **clean, professional, obvious.** Negative side: the content is still **toy-like**.
- First click: grab a coloured corner, then open Source hunting for Video.
- Survives a real show? **Unsure.** Up from "no".
- First-impression score: **3/5** (locked).

---

## 2. Round-1 scorecard

### Top 7 changes

| # | Round-1 ask | Verdict | Evidence |
|---|---|---|---|
| 1 | Spout/Syphon/NDI and video-file input | **Not fixed** | `source 1 spout` → "expected pattern, image <file> or camera [name], or scene <scene>". `pattern 1 video loop.mov` → "unknown pattern 'video'". Guide README: "Later: video playback, Spout / Syphon / NDI". They added PNG/JPEG images and a webcam. Neither one is my content. |
| 2 | MIDI / OSC learn | **Not fixed** | `midi learn` → unknown command. MIDI isn't even on the README's "Later" list; OSC is "Later". There's a plain-text TCP port (guide 11) that TouchDesigner could talk to. That's a coder's workaround, not MIDI learn. |
| 3 | BPM / audio-reactive patterns | **Not fixed** | `bpm 128` → unknown command. What they added is "React to movement" from a camera (01, Look panel). In a club with haze, lasers and strobes, a webcam reacting to "movement" is noise. |
| 4 | Honest output status (missing display, real fps) | **Fixed**, fps only behind Advanced | 07/13: amber "Panasonic PT-RZ is not connected. Projector 1 is showing in a preview window." with **Choose display**. Chip says **Missing**. `output 1 display EPSON` now replies "ok, but display 'EPSON' is not connected right now", and `validate` warns too. Guide 03: chip states incl. "Slow · 41 fps"; frame rate shows only with Advanced on. The bare "4 fps" is gone. |
| 5 | Downloadable builds | **Not fixed** | Guide 01: "There is no installer yet (installers are Later)". Still `cargo run --release -p lumencast-app`. And for my OS: "Treat the other systems as less rehearsed." |
| 6 | Big Blackout, Lock mode, destructive buttons moved away | **Fixed** (no MIDI mapping for it) | 01: red BLACKOUT in the top bar with a **B** badge. 11: BLACKOUT ON, red line along the top, canvas says BLACKOUT. 10: Show view, "Locked", **Hold to unlock**. 13: **Remove projector** is greyed and sits at the bottom of a popover, away from everything else. I can't put Blackout on an APC40 pad because there's no MIDI. |
| 7 | CLI undo and out-of-range warnings | **Partly** | `corner 1 0 5 5` → "x must be between -0.5 and 1.5, got 5; nothing was saved". `speed 1 99` → rejected, "nothing was saved". `undo` → still "unknown command". With bad input now rejected, missing undo matters much less. |

### Round-1 deal-breakers

| Deal-breaker | Verdict | Evidence |
|---|---|---|
| Can't play my clips, no Spout/NDI | **Still there** | Same as #1 |
| No MIDI mapping | **Still there** | Same as #2 |
| No tempo or audio reaction | **Still there** | Same as #3 |
| No installer | **Still there** | Guide 01 |
| Projector hot-plug unverified | **Partly**, now documented, still not tested by me | Guide 01: the first-run list "refreshes every few seconds, so you can plug in now". Guide 10 runbook: "Reconnect the cable... the picture should go full screen again by itself". My machine has only `'Built-in Retina Display'` (`lumencast-cli displays`), so I can't check it. |

### Smaller round-1 gripes

| Gripe | Verdict | Evidence |
|---|---|---|
| "4 fps" unexplained | Fixed | Gone from 01 |
| "Reopen virtual window" | Fixed | 13: "Preview window (this screen)", chip says "Preview closed" |
| "Room only" unexplained | Fixed | 13: "3D room only" |
| Empty projector says "drag a corner" | Fixed | 06: "Draw your first surface", **Rectangle R** / **Draw shape P** |
| Unlabeled checkbox next to a surface | Fixed | 01: eye icons |
| No rig overview | Partly | 10: Show view has thumbnails of both projectors. 03: Map still shows one projector at a time. |

---

## 3. Task walkthrough

### Task 1: map a wall and a box with the projector guides (budget 7 min)

**Min 0–1.** 12_first_run: "Where should the light go?" with an EPSON PJ card already picked, plus "This screen". That's what I wanted in round 1. Start opens the "Boxes and wall" sample (01).

**Min 1–3, guides.** Top bar has **Guides on projector**, already on. 23_projector_corner_drag is the shot of what lands on the wall: corners labelled **TL / TR / BL / BR** in the same colours as the editor handles, a dashed crosshair across the whole output, and a readout "X 1205 Y 1000" next to the corner I'm dragging. 25_projector_edge_drag: drag an edge, crosshair follows, "X 1216 Y 529". This is the thing I do with a laser pointer and a mate shouting "left, LEFT" in Resolume. Standing at the wall I can now see which corner I've got, right on the brick. Best moment of the session.

**Min 3–4.** guides/ backgrounds: on white, yellow and plasma the crosshair has a black-and-white dash and stays readable. But in guides_white / guides_yellow only **TL** has a label, and the readout "X 1152 Y 972" floats near the bottom right while the crosshair is at about x 795, y 400 of a 1920×1080 frame. Which point is that number for? (confusion #3)

**Min 4–6, same job on the CLI.** `new show.ron`, `points 1 ...` for the wall, `add-quad 1 BoxFront`, `points 2 ...`, `add-surface 1 quad ... BoxTop`, `pattern 2 rings`, `pattern 3 stripes`. Every line said ok and "saved show.ron". `render --out a.png` took 0.18 s. Box and wall are done in about 2 minutes. There's no rename in the CLI, so the wall stays "Surface 1" in `list` (#9).

Outcome: **done, about 6 minutes, no real stall.** Round 1 the corners were nice. Now the projector side is nice too.

### Task 2: trompe-l'œil "window" on the wall, masked object in front (budget 6 min)

**Min 6–7.** README "Start here": "I want depth illusions... Read Trompe-l'œil. **It is a plan, not a feature yet.**" Guide 08 opens with "**Coming before the show.** Depth illusions are planned, not in the app yet." OK, so I skip it... except 18_look_scene shows a **Scene** tab, "Window to space", Depth/Punch/Light sliders and a VIEWER box. And the CLI `help` lists `source <surface> ... scene <scene>`. So the docs say no and the app says yes. (#2)

**Min 7–8.** I trust the app. `source 1 scene window`, `size 1 3 2`, `viewer 1 4 1.6`, `scene 1 punch 0.6`. All ok. Guessing a preset name, `source 1 scene portal`, got "unknown scene 'portal' (use window, tunnel, cubes, room or bricks); nothing was saved". Good error: it gave me the list and saved nothing.

**Min 8–9, mask.** In front of my wall there's a speaker stack. `add-surface 1 quad 0.25 0.55 0.38 0.55 0.38 0.9 0.25 0.9 Speaker`, then `role 4 mask` → "a mask: pure black over every content surface of its projector". In the GUI it's the **Mask** button, "Keeps light off objects" (01), or M. 19_canvas_mask shows a masked surface hatched, with the text "pure black over every surface of this projector, whatever the list order". Clear.

**Min 9–10, check.** b.png: ringed planet in a frame, starfield, and a clean black notch where the speaker is (it cuts the frame too, which is right). This looks like something I'd actually show a bar owner. `viewer 1 40 1.6` → rejected, "must be between 0.3 and 30". Fine.

**Min 10–11, room.** `render --room --out room.png`: yellow frustum, the window on the back wall. My box faces get smeared over the room's own default boxes and the floor, because the room doesn't know my box (#10). 21_room_from_viewer has a "Free view" button and a Projector-in-the-room panel. I'd skip all of this at a gig.

Outcome: **done, about 5 minutes.** The only stall was the docs telling me the feature doesn't exist.

### Task 3: show day, lock, blackout, recovery (budget 5 min)

**Min 11–12, blackout.** 11_blackout: top button turns solid red **BLACKOUT ON**, red line along the window top, chip says "Blackout", hint "Blackout is on. Press B to bring the light back." Guide 10: B, or ⌘B even while typing, works from the projector window and in a locked Show; "Lumencast always starts with the light on, even after a crash." That's the panic button I asked for. On the same screen the outputs strip still says **All good** (#6), and the big BLACKOUT word is jammed against the Wall's right edge instead of centred.

**Min 12–13, lock.** 10_show_locked: "SHOW", "Locked", "Running 00:00:02", one thumbnail per projector: "LIVE · EPSON PJ · 1920×1080" in green, "PREVIEW CLOSED · This screen" in grey (#11). **Hold to unlock** at the bottom. Guide 10 lists what's locked: editing, Delete, Undo, Open, New, closing the output window, Esc on the output. Agents become read-only. Good. Then: "Leave: hold Hold to unlock for about a second, or press **⌘L**." So the hold is there to stop accidents, and a one-shot shortcut skips it (#5). The **Guides on projector** toggle is still sitting live in the top bar in Show (#4). Guide 11 says guides never appear in Show, so it's harmless, but it looks armed.

**Min 13–15, recovery.** Guide 10: autosave every 30 s beside the file, a backup on every Save and every entry to Show (30 kept), "Restore your work from 21:07?" after a crash, and **Revert calibration…** per projector from a backup (13 popover). "Corners are off after a knock" has its own runbook entry. Someone kicks the stand mid-set? Revert, or nudge with arrows. That's real show-day thinking. None of this is tested live.

**Min 15–16, wrap.** CLI `blackout on/off` works, and per guide 11 `send "blackout on"` works even while locked. So TouchDesigner could fire Blackout over TCP. Not something I'd build for a gig.

Outcome: **done, about 5 minutes.** First time I'd call this app show-aware.

**Min 16–17, the real test, again.** `source 1 spout`, `source 1 ndi`, `pattern 1 video loop.mov`, `bpm 128`, `midi learn`. All refused, same as two days ago. Abandon point for real gig use: **same place as round 1.**

### Confusion / incident log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | 01, Source row | Looked for Video / Spout. Only Pattern, Image, Camera, Scene | selection | defeated | 5 | No |
| 2 | Guide README + 08 vs 18 / CLI `source ... scene` | Docs say trompe-l'œil is "a plan, not a feature yet"; the app has it working | information | unsure | 4 | Trusted the app |
| 3 | guides_white / guides_yellow | Only TL labelled; "X 1152 Y 972" readout is nowhere near the crosshair | understanding | unsure | 3 | No |
| 4 | 10, top bar in Show | Guides on projector toggle still live-looking while locked | understanding | anxious | 2 | Guide 11 says guides never show in Show |
| 5 | 22 / 28 / guide 10 | Surface **Lock L** vs show unlock **⌘L**; ⌘L skips Hold to unlock | understanding / use | anxious | 3 | Read the guide |
| 6 | 11 | BLACKOUT ON, but outputs strip says "All good"; BLACKOUT word crammed at the Wall's right edge | information | unsure | 2 | n/a |
| 7 | 03 | Hint "Drag a coloured corner" on a polygon with white numbered handles | understanding | unsure | 1 | Obvious anyway |
| 8 | 27, Windows/Linux menu bar | Edit menu shows ⌘Z / ⌘C / ⌘D. I'm on Windows | understanding | annoyed | 2 | Guide says ⌘ = Ctrl |
| 9 | CLI `list` | No rename command; wall stays "Surface 1" | use | annoyed | 1 | Named the others on add |
| 10 | room.png | Box looks get smeared over the room's default boxes and floor | understanding | unsure | 2 | Ignored the room |
| 11 | 10, P2 thumbnail | "PREVIEW CLOSED" in grey during a show. A dead output should be amber or red | information | anxious | 3 | No |
| 12 | 19, "Make content" button on a mask | Took a second to read it as "turn this back into a normal surface" | understanding | unsure | 1 | Surface menu (28) |
| D1 | 23/25_projector_* | TL/TR/BL/BR labels, crosshair and pixel readout **on the projector output** | n/a | delighted | 5 | n/a |
| D2 | CLI errors | "got 99; nothing was saved", "use window, tunnel, cubes, room or bricks" | n/a | confident | 3 | n/a |
| D3 | b.png | Window to space with a clean mask notch rendered in 0.18 s | n/a | delighted | 4 | n/a |
| D4 | 01 / 11, BLACKOUT + B | The panic button finally looks like one | n/a | confident | 4 | n/a |

- **Most confusing moment:** #2. The guide's front page tells me the depth illusion "is a plan, not a feature yet". Then the app lets me pick "Window to space" and set a viewer, and it renders fine. When the docs and the app disagree, I stop trusting the docs, and the docs are where the show-day runbook lives.
- **Best moment:** D1, the labelled corners and crosshair on the actual projector output.
- **Undo / fear:** CLI typos are now rejected with "nothing was saved", so I never broke the file. There's still no CLI undo. In the GUI, backups plus Revert calibration mean I'm not scared of a bad drag.
- **Lag:** render 0.18 s. Live drag not tested.
- **Mode confusion:** the two "locks" (#5). Map / Room / Show is otherwise clear.
- **Abandonment:** for real gigs, min ~17, `source 1 spout`. Same reason as round 1.

---

## 4. New problems this update introduced

- **Docs out of sync with the app.** README and guide 08 call trompe-l'œil "Coming before the show... not in the app yet", but Scene, viewer, presets and room "Free view" are all there (18, 21, CLI). The rest of the guide is good, so this one stands out.
- **Two kinds of lock.** Surface **Lock / Unlock L** (16, 28) and the Show lock with **⌘L** to leave (22). One letter apart, totally different consequences. And ⌘L makes "Hold to unlock" optional.
- **⌘ glyphs on the Windows/Linux menu bar** (27). The Windows build is already "less rehearsed" (guide 01). Mac symbols in Windows menus make that obvious.
- **Panel growth.** The Scene Look is about 13 controls deep, so the Look column scrolls (18). The Room adds a projector-pose panel (21). The right-click menu is 20 items (16). For a booth front I need maybe four of them.
- **Camera stuff everywhere.** "React to movement" / "Movement seen by the camera drives this surface." sits on every Look, even on a test card (01). In my world that's clutter.
- **State colours not consistent.** "All good" during Blackout (11). "PREVIEW CLOSED" in neutral grey inside a locked show (10).

---

## 5. Targeted competitor check: MadMapper's MIDI learn and Spout input

The feature that matters most to me against this update is still "can it take my Resolume/TD output and can my APC40 drive it". So one check, on MadMapper:

- MIDI learn: there's a Learn toggle that highlights every mappable control in green, plus right-click "Add Control", and it picks up class-compliant USB MIDI gear automatically: https://docs.madmapper.com/madmapper/6/11.-live-performance-and-control
- Spout (Windows) / Syphon (macOS) sources from TouchDesigner etc. are detected automatically in the media bin: same page.
- Price: perpetual "from 399 excl tax" for 6.x, rental also available: https://madmapper.com/madmapper/software

So for €399 I can plug Arena in and map knobs today. Lumencast is free and now its **projector-side guides** match what I'd want from MadMapper's setup flow. The live half (Spout, MIDI, clips) is still zero.

---

## 6. Peak–end retrospective and message to a friend

Peak: the TL/TR/BL/BR labels and the crosshair on the projector itself, plus the window-to-space render with a clean mask notch. End: `source 1 spout` refused, same as last time, followed by reading that installers and Spout are "Later" and MIDI isn't on the list at all. The end was softer this time, because I'd just seen a real Blackout, a real lock and a crash-recovery runbook. In a week I'll remember: "the free mapper that got show-safe, still can't take Spout."

> "ok lumencast update is legit better. big red blackout on B, a locked show mode, autosave + backups, it tells u when the projector isnt plugged in, and the guides show TL/TR corners + a crosshair ON the wall while u drag. also does a fake 3D window-into-space thing with a mask for stuff in front, looks sick for a bar. BUT still no spout, no video, no midi, no bpm, and still build-it-yourself with rust. for a static install, sure. for a club set, nope."

---

## 7. Pay / switch / recommend

- **Use again next week?** Yes, now for something real: a bar or lobby job with the window illusion or a still image, no music sync, from a Mac. Round 1 I'd only have used it to render a PNG for a promoter.
- **Pay?** Still nothing for what's here. I'd drop €100–150 once (or a coffee every release) the day Spout input and MIDI learn land. Same condition as last time.
- **Switch from Resolume?** No. The single change that flips it to "runs next to Arena" is still **Spout/Syphon input on a surface plus MIDI learn**.
- **Recommend: 5/10** (was 3). Up for show safety and the projector guides. I'd now send it to a theatre kid or an installation friend, not a VJ.
- **What changed:** trust went from "never" to "with a backup plan" for static jobs. The live-performance answer didn't move at all.

---

## 8. Rubric scores, round 1 vs round 2

| Dimension | R1 | R2 | Evidence for R2 |
|---|---|---|---|
| First impression (locked) | 2 | **3** | 01: no fps scare, red BLACKOUT with B, but the content row is still toy-like (section 1) |
| Clarity | 3 | **4** | Chip states Live / Missing / Preview closed (07, 10, 13), empty state (06), CLI errors list valid values (D2). Docs vs app conflict (#2), two locks (#5) |
| Learnability (initial) | 3 | **4** | All three tasks finished inside budget with no significant stall: wall + box in ~6 min, window + mask in ~5, show prep in ~5. The one hiccup (#2) didn't stop me |
| Efficiency / power | 1 | **2** | Setup is faster than Resolume now thanks to projector-side guides (D1). Still no clips, Spout, MIDI or BPM for the actual set (#1, section 3 min 16–17) |
| Sense of control / safety | 2 | **4** | Bad CLI input rejected, "nothing was saved" (D2). Backups, Revert calibration, Hold to unlock, Remove projector moved (13). Not 5: no CLI undo, ⌘L skips the hold (#5) |
| Feedback / responsiveness | 3 | **4** | Render 0.18 s and the PNG matched (D3). Pixel readout on the output (D1). Missing-display banner (07). Live drag still not tested; readout mismatch (#3) |
| Delight / expressiveness | 2 | **3** | Window illusion looked good (D3), guides delighted me (D1). Patterns still don't move to music (#3 round-1 ask) |
| Trust / show-readiness | 1 | **3** | Blackout everywhere incl. locked Show, autosave, crash restore, missing-display handling (guide 10, 11). Hot-plug and frame time under load not tested. I'd run it with a backup plan, on a static job |
| Results worth effort | 2 | **3** | 15 minutes got me a mapped wall, box and illusion that looks finished (b.png). Still a cargo build for that (guide 01) |
| Likelihood to recommend | 3/10 | **5/10** | Section 7 |

---

## 9. Top 5 changes now (ranked)

1. **Spout/Syphon (then NDI) as a Source tab.**
   - Why: `source 1 spout` refused, README says "Later". Every one of my clips lives in Arena or TD.
   - Fixed when: Source shows a **Spout** tab that lists "Arena - Composition" and my TD sender, and the warped picture follows it with no visible extra latency.
2. **MIDI learn, Blackout and cues included.**
   - Why: `midi learn` unknown, and MIDI isn't even on the README's "Later" list.
   - Fixed when: I click Learn, click Brightness, turn an APC40 knob, and it still works after a restart. A pad toggles Blackout, including in a locked Show.
3. **A Windows installer and a Windows-native UI.**
   - Why: guide 01, "no installer yet", "less rehearsed". ⌘ glyphs in the Windows menu bar (27).
   - Fixed when: a release page has a .exe I double-click, and the menus say Ctrl+Z.
4. **Video file playback (HAP/DXV ideally, H.264 at least) on loop.**
   - Why: `pattern 1 video loop.mov` → unknown pattern. Guide 08 even admits rendered illusions from 3D tools need video.
   - Fixed when: I drag a .mov onto a surface and it loops without a hitch.
5. **Tempo: tap, Ableton Link or MIDI clock driving pattern and Scene speed.**
   - Why: `bpm 128` unknown. The only "reactive" option is camera movement.
   - Fixed when: Pulse hits on the kick with tap tempo, and Scene "Speed" can be set in beats.

Not top-5 but cheap: make the docs match the app (#2), make ⌘L respect the hold or drop it (#5), and turn a dead output amber or red in Show (#11).

---

## 10. Plan feedback (interactive space and cues; plans, not shipped)

- **Plan feedback, cues:** Record cue + GO is exactly how I'd want to run a mapping set, **if GO and every cue are MIDI-mappable on day one**. A phone remote is a nice backup. My hands are on the APC40, not a phone.
- **Plan feedback, cues:** "Space = GO" on a booth laptop next to "B = Blackout" is risky. GO should work while Show is locked, edits should not. Crossfade times should be settable in beats, not only seconds.
- **Plan feedback, interactive:** the sensor bus already plans to accept OSC on UDP 9100. Open that same port to **any parameter** (brightness, scene depth, cue GO) and you've shipped my OSC for nearly free.
- **Plan feedback, interactive:** webcam pose tracking, LiDAR scans and ESP32 radar are for installations. In a club, haze, lasers and strobes kill a webcam (the plan's own "Honest limits" says projector light confuses cameras). Please don't let this jump ahead of Spout and MIDI.
- **Plan feedback, interactive:** Silhouettes would be great if I could feed the mask in from TouchDesigner over Spout instead of Lumencast's camera.

---

## 11. Deal-breakers left today

- No Spout/Syphon/NDI and no video files. I can't bring my content.
- No MIDI. Not even on the roadmap list.
- No tempo or audio sync. Free-running patterns die in a club.
- No installer, and Windows is "less rehearsed". I'm not compiling Rust on my gig laptop.
- Downgraded, no longer a hard no: projector hot-plug. There's a documented recovery path now (guide 10), but nobody has shown me it working.
