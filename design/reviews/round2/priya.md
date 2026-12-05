# Priya Nair, round 2: Lumencast two days later

Persona card (same as round 1): 21, final-year interaction design student. Figma, a bit of p5.js, lots of TouchDesigner tutorials watched, never mapped anything for real. Open day in about 3 weeks: white boxes plus the wall behind them, and the visuals should change when people walk past a webcam. Borrowed 3,000-lumen projector, MacBook Air with its built-in webcam. €0 for software. I give a tool 20–30 minutes. I don't read docs until something breaks. I don't know NDI, Spout, edge blend, "raster", "throw ratio". My fear: a black screen, or a webcam popup behind fullscreen, in front of my tutors.

What I used: screenshots 01–28, `guides/`, `scenes/`, the user guide, and the CLI in my scratch folder. I did **not** run the editor, a real projector or a real webcam. Anything live is marked **not tested**.

---

## 1. 10-second first impression (01_default, locked before reading my old verdict)

- Gut: "Whoa. BLACKOUT is a big red button now, there are Image / Camera / Scene tabs and a 'React to movement' switch, and it opened a 'Boxes and wall' sample on its own. That's literally my project. No more '4 fps', it says 'All good'."
- Three words: **inviting, obvious, a bit cluttered**.
- First click: the **Camera** tab, then **React to movement**.
- Would it survive a real show? **Unsure, leaning yes.** One worry: "Guides on projector" is switched on. Guides on my real projector, in front of people?
- Score: **4/5** (locked). Round 1 was 3.

---

## 2. Round-1 scorecard

| # | My round-1 ask | Now | Evidence |
|---|---|---|---|
| 1 | Bring my own content: drag an image or video onto a surface | **Partly** | PNG/JPG drop onto a surface works (09_look_image; guide 05-looks "Drop a PNG or JPG file… onto the canvas"). CLI `source 1 image poster.png` works and warns when the file is missing. **Video is still "Later"** (README, 05-looks "Video (later)"). `source 1 video intro.mp4` is refused. |
| 2 | Webcam "React to people" toggle, no plugins, no nodes | **Fixed (not tested live)** | **React to movement** switch on every Look (01). It has a meter, Sensitivity, Rest level, and Brightness/Speed/Size (06 tutorial). There's a Camera source with Mirror (08). The camera-prompt failure gets a real message (15). There's no latency number on screen, only "camera … 30 fps" in the bottom bar. |
| 3 | A downloadable Mac app | **Not fixed (a bit worse)** | 01-install: "There is no installer yet… You build Lumencast from source." Rust 1.95 and `cargo run` are still there. **New:** for the camera I also need `scripts/bundle-macos.sh` with `codesign`, `iconutil`, `sips` and `plutil`, or "the camera prompt may never appear". |
| 4 | Honest projector output: real displays, warn on missing/mirrored | **Fixed** | First run lists "EPSON PJ 1920×1200 Projector" and "This screen" as cards (12). Missing display gives an amber chip, the banner "EPSON PJ is not connected… Choose display" and "1 warning" (13/07). CLI: `output 1 display EPSON` → "ok, but display 'EPSON' is not connected right now", and `validate` repeats the warning. Mirrored warning per guide 03 (**not tested**). |
| 5 | Stop making me juggle IDs | **Partly** | Surfaces are S1/S2 and projectors P1/P2, numbered separately. `pattern 1 plasma` now works on a fresh file, and the console hint is "pattern S1 plasma" (08). But `pattern Wall plasma` → "'Wall' is not a valid surface id", and there's no `rename` in the CLI. |
| 6 | Show-day safety: visible Blackout, meaningful fps, Lock show, checklist | **Fixed** | Red **BLACKOUT [B]** top right (01). Blackout state is impossible to miss: red top line, "BLACKOUT ON", "Blackout is on. Press B to bring the light back." (11). fps only shows in Advanced, as "60 fps" in the chip (08). Show view: "Locked", "Hold to unlock", LIVE per projector (10). Printable checklist plus Health pill (10-show-day). The checklist doesn't tick itself, but Health covers what the app can check. |
| 7 | Beginner-proof 3D room and starter template | **Partly** | The "Boxes and wall" sample is the template (12 → 01). "throw ratio" became **Lens: Custom (1.20)** plus "Image on the wall: 4.67 m × 2.62 m" (20). Still no box-size field, the room is still dim grey, and in the sample the box faces float off the room's box (04, 20). |
| s | Status bar matches the tool (#6) | Partly | It's now a last-event log ("Opened sample Boxes and wall" while drawing, 05). It's not wrong any more, just not useful. |
| s | Warn on folded polygons, CLI undo/confirm (#12) | **Not fixed (worse)** | `points 1 0.1 0.1 0.4 0.4 0.4 0.1 0.1 0.4` → "ok surface 1". The wall then **disappeared completely** from the render (fold.png). No warning. `undo` is still an "unknown command". |
| s | Warn on clamped values (#10) | **Fixed** | `color 1 255 0 128` → "red must be between 0 and 1, got 255; nothing was saved". `speed 1 50` is rejected the same way. |
| s | Only show colour swatches when used (#4) | **Fixed** | Test card has no swatches (01). Rings has them (16). |
| DB | No webcam interaction | **Fixed (not tested live)** | See #2. |
| DB | No video/image input | **Partly** | Image yes, video no. |
| DB | Install needs Rust | **Not fixed** | See #3. |
| DB | Can't trust output to the projector | **Fixed** | See #4. |

---

## 3. Task walkthrough (think-aloud)

Budget: 30 minutes, same as round 1. Elapsed times are rough.

### Task 1: map a wall and a box with the projector guides (≈ 0–10 min)

- First run (12): "Where should the light go?" with an EPSON PJ card already selected. I press Start. This is the screen I drew in round 1. Good.
- It lands on 01: three surfaces, Wall / Box front / Box top, with the coloured rings on the test card. The guide (01-install) says a three-step guidance line should appear above the canvas. In 01 I only see the usual hint, "Drag a coloured corner to fit…". Maybe the screenshot was taken after the steps, so I can't tell.
- I go to the wall and look at the projector (14_projector_guides). There are rings labelled **TL / TR / BL / BR** and a dashed crosshair across the whole picture. When I drag BR (23_projector_corner_drag), the crosshair follows and a dark pill reads `X 1205 Y 1000`. "Oh, I can actually line it up with the edge of my box by looking at the wall, not the laptop." That's the HeavyM thing I wanted.
- Edge drag (25): the middle dot moves the whole side. Surface drag (24): the box front turns teal with a crosshair at its centre. Clear.
- Doubt: the rings on the projector are small. In 14 they're about 20 px on a 1080p picture, and my studio is never dark. The guide says to use Settings → Guide size → Large. I'd only find that by reading. **Not tested** on a real wall.
- In 24 the box front, moved up, overlaps the box top and covers its stripes. It doesn't warn or snap. Fine, that's what I asked it to do.
- CLI: `new show.ron` gives **one** surface called "Surface 1", not the Boxes and wall sample. I add `add-quad 1 Box front` and `add-quad 1 Box top`, then type points. That works, and every command says "ok … saved".
- I mistype the wall's point order on purpose (the same mistake as round 1). It says "ok surface 1" and the wall is **gone** from the render (fold.png). That's worse than round 1's notch: at least the notch was visible.

### Task 2: trompe-l'œil "window" on the wall, with a masked object in front (≈ 10–20 min)

- The README says trompe-l'œil is "a plan, not a feature yet". Page 08 starts with "**Coming before the show.** Depth illusions are planned, not in the app yet." So I nearly skip this task.
- Then 18_look_scene shows a **Scene** tab with **Window to space**, a ringed planet, and Depth / Punch / Light / Speed. There's a "Viewer" diagram with "wall 3.0 m" and "you", plus Wall size, Distance, Eye height. "Wait, so it IS in the app?"
- CLI: `source 1 scene window`, `viewer 1 4 1.6`, `size 1 3 1.7` all say ok. `render --out a.png` took 1.5 s wall time: a starfield and a pink-white frame, very clean, nothing like the 2010 screensaver plasma. **Best moment of the session.**
- "Punch" and "Light 135°": the CLI help explains them ("extra contrast for cheap projectors", "degrees the light comes from"). The editor panel doesn't. I'd move the sliders and see what happens.
- Mask: the left panel has **Mask: "Keeps light off objects"** (01). In 19 the Box front turns hatched, with the text "Mask: pure black over every surface of this projector, whatever the list order. Draw it round anything in front of the wall so it gets no light." Plain English. In the CLI, `role 2 mask` → "a mask: pure black over every content surface of its projector". In a.png the box front cuts a clean black hole out of the planet. Exactly what I wanted.
- "Make content" button under the mask (19): I guessed it turns the mask back into a normal surface. It's the opposite of "Make mask" in the right-click menu (16), but "content" is a weird word for that.
- Room: `render --room` (room.png) shows the planet on the wall and my stripes. But my made-up box points don't land on the room's box, and nothing tells me they're off. In 20 (the sample's own room) the rings show **twice**, once on the box and once floating to the right of it. "Which one is my box?"
- 21 "View from viewer" (eye on the sweet spot): the window reads as a flat picture with a frame, and the room's grey wash makes it dull. From a still image I can't judge whether the depth works. **Not tested** with a moving head.

### Task 3: get ready for show day: lock, blackout, recovery (≈ 20–28 min)

- 10-show-day is the one page I'd actually print. The checklist has things I'd never think of: "keystone is off", "Extended, not mirrored", "notifications off", "accept the camera prompt there". That last one is my p5 crit freeze, written down.
- Show (10): big **SHOW / Locked / Running 00:00:02**, a thumbnail per projector, "LIVE · EPSON PJ" in green, **Hold to unlock**. I like that holding is needed, so I can't fat-finger it.
- But in 10 the top bar still shows **Guides on projector** switched **on**. The guide says "Guides never appear in the Show view", but the switch says otherwise. During a show I'd believe the switch and panic.
- Also in 10, the title is "Untitled •" (unsaved) while it's live. The guide says a backup is made on entering Show only "if the project has a file". It let me go live on an unsaved Untitled project without a word. P2 says "PREVIEW CLOSED" and the bottom bar still says "All good".
- Blackout (11): a red bar across the top, "BLACKOUT ON", a big BLACKOUT word on the canvas. "Lumencast always starts with the light on, even after a crash." Good. The big red word sits off-centre, over the right half of the wall. That's cosmetic.
- Recovery: "Restore your work from 21:07?" plus backups and **Revert calibration…** (13 popover) restoring just one projector's corners from a backup. That's thoughtful. Read in the guide only, **not tested**.
- CLI `exec t.ron "blackout on"` → "blackout on: all projectors / saved t.ron", but nothing about blackout is in the file (by design, per the guide). So the CLI says "saved" for something it didn't save. I only get it because I read the show-day page.
- Camera on show day (15): "macOS didn't show the camera prompt. Open Lumencast from its app icon, or allow it in System Settings → Privacy & Security → Camera." Honest and specific. But the two buttons under it, "Open system settings" and "Try again", are **cut off by the bottom bar**. That's the exact moment I'd be panicking.

Time used: about 28 min. I didn't abandon this time.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | 01-install | Still Rust + `cargo run`. The camera also needs `scripts/bundle-macos.sh` with codesign | selection | defeated | 5 | Only because a build existed. A real me asks the one CS friend |
| 2 | README + 08-trompe-loeil vs 18 + CLI | Docs say trompe-l'œil is "not in the app yet". The app and CLI have it | information | unsure | 4 | Yes, by trying `source 1 scene window` anyway |
| 3 | 05-looks | Says Source has "three choices: Pattern, Image, Camera". The app shows four | information | unsure | 2 | Ignored the docs |
| 4 | CLI `points` with a crossed order | "ok", and the wall vanishes from the render. No warning | use | annoyed | 4 | Only by opening the PNG |
| 5 | CLI `pattern Wall plasma`, `rename` | Names still not accepted, no rename command | use | annoyed | 2 | Used numbers |
| 6 | 10_show_locked | Guides toggle shows ON while locked. Guide says guides never show in Show | understanding | anxious | 3 | Partly, after reading 04-surfaces |
| 7 | 10_show_locked | Went live as "Untitled •" with no prompt to save. P2 preview closed, still "All good" | information | anxious | 3 | No |
| 8 | 15_camera_no_prompt | Fix buttons clipped under the bottom bar | design | anxious | 3 | Would have to scroll the panel, I guess |
| 9 | 18 Scene panel | "Punch", "Light 135°" unexplained in the editor | understanding | unsure | 2 | CLI help explains them |
| 10 | 19 "Make content", 28 "Fit to Raster", "Convert to Polygon" | New jargon. The right-click menu (16) adds "(reset shape)", the Surface menu (28) doesn't | understanding | unsure | 2 | Guessed |
| 11 | 04 / 20 room | Sample box faces render twice: on the room's box and floating beside it | understanding | unsure | 3 | No |
| 12 | 14 projector guides | Rings about 20 px on a 1080p wall. Guide size is hidden in Settings | information | unsure | 2 | Found it in the 02 tutorial tips |
| 13 | CLI `blackout on` on a file | Says "saved", but blackout is never saved | information | unsure | 2 | Read 10-show-day |

- **Most confusing moment:** #2. I open the trompe-l'œil page, it tells me it's "planned, not in the app yet", and I nearly drop the task. Then the screenshot and the CLI both do it perfectly. I don't know which to believe for open day.
- **Best moment:** a.png. Three commands and there's a ringed planet behind a window frame on my wall, with a clean black hole where my box is.
- **Undo/safety:** in the editor, "Every drag, nudge and slider move can be undone", plus autosave every 30 s, 30 backups and a hold-to-unlock (guide, **not tested** live). CLI: still no undo, but out-of-range values are now rejected with "nothing was saved". The folded shape (#4) is the only time I felt I could break something without knowing.
- **Mode confusion:** Show view with the guides switch on (#6).
- **Abandonment:** none. Round 1 I quit at 25 minutes.

---

## 4. New problems this update introduced

1. **Docs contradict the app.** README "Start here" and 08 say trompe-l'œil is a plan, 05-looks says three sources, yet Scene is in the app (18) and the CLI (`source … scene window|tunnel|cubes|room|bricks`). A beginner trusts the guide first.
2. **Install got harder for the camera part.** You build from source and also run a bundle script with Xcode command line tools, or the camera prompt may never come. Camera is the whole point of my project.
3. **Show view shows "Guides on projector" ON** (10). It's the wrong signal at the scariest moment.
4. **Clipped recovery buttons** in the camera error state (15).
5. **Jargon creeping back:** Fit to Raster, Convert to Polygon, Make content, Punch, Raster. The glossary defines "Raster", but I'd never open the glossary.
6. **Clutter:** the right-click menu now has about 20 items (16). The Scene look panel needs scrolling, and React to movement sits below the fold (18). The left panel used to fit on one screen.
7. **Room view and mapping don't agree** (20: the same box face rendered twice). Before, the room was dim. Now it's dim and confusing.
8. **CLI says "ok" when things go wrong:** the folded quad vanishes, and `blackout on` says "saved".

---

## 5. Targeted competitor check: TouchDesigner + MediaPipe (webcam people-tracking)

This is the one feature that decides my open day: reacting to people from a laptop webcam.

- MediaPipe for TouchDesigner (https://github.com/torinmb/mediapipe-touchdesigner) is MIT-licensed and "runs on Mac and PC with no installation". Setup is 3 steps (download release, open the .toe, pick the webcam). It gives pose, hands, face, segmentation and object detection. Limits from that page: webcam input capped at 720p, and at least 3 frames of delay inside TouchDesigner.
- Lumencast's React to movement (06 tutorial) gives **one movement number for the whole picture**. It "does not know where a person is, how many there are". No hands, no silhouettes yet (planned in INTERACTIVE_SPACE.md).
- For my brief ("visuals change when people walk past") the Lumencast way is enough, and it's one switch versus a TouchDesigner network plus Kantan's 8 steps. If I wanted "wave your hand to paint", TouchDesigner still wins. TD Non-Commercial's 1280 px cap is still a catch (round-1 source: https://forum.derivative.ca/t/bad-image-quality-with-kantan-mapper/8594).

---

## 6. Peak–end retrospective and message to a friend

- **Peak:** the Window to space render with a black masked hole where my box is.
- **End:** reading the show-day page and the locked Show screen. Mostly reassuring, but it ended on two small doubts: the guides switch still on, and going live unsaved. The session ended on a "mostly yes", not a failure like last time.
- **In a week I'll remember:** "the free one where you can see the guides on the wall, it does webcam and a fake window into space now, but you still have to build it with Rust."

**Message to my friend:**
> ok lumencast got way better. it opens a boxes+wall sample, there's a big red blackout button, the projector draws TL/TR corner labels and a crosshair on the wall so you line it up looking at the wall, and there's a webcam "react to movement" switch. it even has a fake window-into-space effect + masks that cut your boxes out, looked sick in the render. BUT still no download, you build it with rust and need a script for the camera to even ask permission, and no video yet. if your CS flatmate builds it for you it's honestly easier than kantan

---

## 7. Pay / switch / recommend

- **Use again next week?** Yes, for the actual open day piece. Plan: patterns and the window scene on the wall, the box masked or on stripes, React to movement on brightness. I'd rehearse the boxes in the 3D room.
- **Pay?** It's free. I'd buy-me-a-coffee €5 after the open day works. Same as round 1, but now I can picture actually doing it.
- **Switch from TouchDesigner for this project?** **Yes, conditionally**: if my CS friend builds the app bundle and the camera prompt works on my Air. Round 1 was a flat no.
- **Single change that would make it an easy yes:** a downloadable, signed Mac app where the camera prompt just works.
- **Recommend (0–10): 7** (round 1: 5). What changed: it can now do my actual brief (webcam, image, masks, an illusion) and it tells the truth about the projector. What stops a 9: install, plus the docs contradicting the app.

---

## 8. Rubric scores, round 1 vs round 2

| Dimension | R1 | R2 | Evidence for R2 |
|---|---|---|---|
| First impression (locked) | 3 | **4** | §1: red BLACKOUT, the Boxes and wall sample, Camera/Scene tabs, "All good" instead of "4 fps" (01) |
| Clarity | 3 | **4** | Canvas empty state "Draw your first surface" (06), missing-display banner (13), blackout states (11), mask explanation (19). Minus: docs contradiction #2, Show guides switch #6, new jargon #10 |
| Learnability (initial) | 2 | **3** | Finished all three tasks in about 28 min, but with stalls: install #1, docs #2, folded shape #4 |
| Efficiency / power | 2 | **3** | Webcam react, image drop, 5 scenes, masks. Still no video, and whole-frame motion only vs MediaPipe body tracking (§5). Live camera **not tested** |
| Sense of control & safety | 3 | **4** | Range errors "nothing was saved", autosave, backups, Revert calibration, hold-to-unlock (10-show-day). Minus: folded quad vanishes silently #4, no CLI undo |
| Feedback & responsiveness | 3 | **4** | Projector crosshair plus `X 1205 Y 1000` readout (23), "not connected" warnings in the CLI and editor, 60 fps in Advanced. Minus: "ok"/"saved" when nothing happened (#4, #13). Live drag **not tested** |
| Delight / expressiveness | 3 | **4** | a.png Window to space with masked box: I wanted to try the tunnel next. Delight event logged |
| Trust / show-readiness | 2 | **3** | Missing display handled (13), blackout (11), lock (10), recovery. Would use with a backup plan. Minus: camera depends on a bundle script (15), live while unsaved (#7), not tested on a real projector |
| Results worth effort | 2 | **3** | The result is great for the effort once it's installed (a.png in 3 commands), but install plus the bundle is still the biggest cost |
| Likelihood to recommend | 5 | **7** | §7. Passive now, not a detractor |

---

## 9. Top 5 changes now (ranked)

1. **A signed, downloadable Mac app where the camera prompt just works.**
   Why: 01-install "no installer yet", plus the bundle script for the camera. The 15 message "Open Lumencast from its app icon" assumes I have one. Camera is my whole brief.
   Fixed when: a .dmg link is at the top of the README, I double-click it, turn on React to movement, and macOS asks for the camera.
2. **Make the guide match the app (Scene / trompe-l'œil).**
   Why: #2 and #3. The README and 08 say "not in the app yet", 05-looks lists three sources, but 18 and the CLI have Scene with 5 presets.
   Fixed when: 08 is a how-to with the real labels (Scene → Window to space, Depth, Punch, Viewer, Wall size), and README "Start here" no longer calls it a plan.
3. **Show view should look show-safe.**
   Why: #6 the guides switch is ON in 10. #7 it goes live as "Untitled •" with P2 closed and still says "All good". #8 the camera fix buttons are clipped in 15.
   Fixed when: in Show the guides switch is hidden or reads "Guides off during show". Entering Show unsaved asks "Save first?". Health flags a projector that's closed. The 15 buttons are fully visible.
4. **Catch my shape mistakes and let me use names.**
   Why: #4 crossed points → "ok" and the wall vanishes (fold.png). #5 `pattern Wall plasma` is refused, no `rename`, no `undo`.
   Fixed when: a crossing shape turns red in the editor, the CLI says "shape crosses itself", `pattern "Box top" plasma` works, and there's `undo`.
5. **A room that matches my real boxes.**
   Why: #11, the sample's box faces render twice (20, 04). Still no box-size field. room.png showed my surfaces not landing on the room box with no hint.
   Fixed when: I type my box W×D×H in cm, the sample's surfaces sit exactly on the room box, and the room is light enough to read.

(Just outside the top 5: video loops, a latency readout next to the movement meter, and plain-English labels for Punch / Light / Fit to Raster / Make content.)

---

## 10. Plan feedback (in progress, not shipped)

- **Interactive space, scan-first with iPhone LiDAR:** I don't have a LiDAR iPhone, just a MacBook Air webcam. Keep the one-webcam, no-scan path first-class, or this plan skips students entirely.
- **Silhouettes and footsteps:** that's exactly the "wow" for an open day. Give me one switch with a preset ("Silhouette trail on the wall"), not a calibration wizard first.
- **Calibration wizard / tap dots:** fine if it's under 5 minutes and tells me the error in centimetres in plain words ("off by 3 cm, good enough").
- **ESP32 sensors, sensor bus:** not for me. Keep it out of the simple view.
- **Cues (Record cue, Space = GO, crossfades, phone remote):** I'm not running cues by hand at an unattended open day. I need "loop these 3 looks every 2 minutes" or "auto-advance on a timer". A phone remote would be nice for walking around the hall.

---

## 11. Deal-breakers left today

- **Install still needs Rust**, and the camera needs a bundle script with Xcode tools. Without a CS friend I can't start. (#1)
- **Camera and projector not proven live:** everything I liked about the webcam and output is from screenshots and docs. Until I see the prompt appear and the wall react on my Air, my tutors' black-screen fear stays.
- (No longer deal-breakers: webcam interaction exists, image input exists, and missing projectors are reported honestly. Video is still missing, but I can do this open day without it.)
