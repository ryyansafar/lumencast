# Priya Nair, round 3: Lumencast, the people-aware update

Persona card (same as rounds 1 and 2): 21, final-year interaction design student. Figma, a bit of p5.js, lots of TouchDesigner tutorials, never mapped for real before this. Borrowed 3,000-lumen projector, MacBook Air with its built-in webcam, TouchDesigner Non-Commercial. €0 for software, €0–50 for cables and bits. I give a tool 20–30 minutes and only read docs when something breaks. I don't know "homography", "segmentation", "keypoints", "OSC", "UDP". My phone is an iPhone. I don't own Ableton. My fear is the same: a blank wall, or a wall doing something weird, in front of people.

This round the brief is the Tinker Space show on 15 Dec: projector at one end of a room, people walking through the beam, a drawing workshop on the wall, music reacting to people. I'm treating it like my own piece in that room.

What I used: screenshots 15, 30, 39, 46–50, 53; renders `people_mask_after`, `shadow_outline_sparks`, `touch_the_dots`, `drawable_wall`, `drawing_cursor`; guide README, 01, 05, 07, 09, 10, 15, 16, 17, 18, troubleshooting; the CLI in my scratch folder. I did **not** run the editor, a projector, a camera or a phone. Anything live is **not tested**.

---

## 1. 10-second first impression (46_people_mask, locked)

- Gut: "Oh, there's a switch literally called **Don't light people**. That's the thing that always ruins projection pieces. Then underneath it there's a slider wall and a line that says 'At P1 (SIM): from the room calibration (people 1.8 m out)'. What?"
- Three words: **powerful, intimidating, cluttered**.
- First click: **Align webcam to projector…**, because it's the only button in the People block.
- Would it survive a real show? **Unsure, leaning no.** Every picture of it working is a mannequin or a grey blob.
- Score: **3/5** (locked). Round 2 was 4, but that was the whole app's first screen. This is the people popover, and it reads like a settings page, not a toggle.

---

## 2. Round-2 scorecard

| # | My round-2 ask | Now | Evidence |
|---|---|---|---|
| 1 | Signed, downloadable Mac app where the camera prompt just works | **Not fixed** | 01-install still opens with "There is no installer yet… You build Lumencast from source." Rust 1.95, `cargo run`, then `scripts/bundle-macos.sh` with codesign for the camera. README "Later: … installers". This update adds *more* things that need a real app (camera picker, virtual MIDI port, phone server). |
| 2 | Make the guide match the app (Scene / trompe-l'œil) | **Fixed, then a new mismatch** | README "Start here" now sends me to 08 as a real feature. 05 lists six sources: Pattern, Image, Video, Camera, Scene, People. **But** the CLI I was given knows none of the new commands in guides 15–18 (see §3, confusion #6). |
| 3 | Show view should look show-safe | **Fixed** | 30_show_cues: the top bar says "Guides: off during the show". Show lists "2 warnings: P1 Projector 1: preview window closed… · Not saved: this project has no file yet (Untitled)". 10-show-day says entering Show unsaved asks "Save before going live?". 15: "Open system settings" and "Try again" are fully visible now. Leftover: in the editor, 46/47/49 still say "Preview closed" next to "All good". |
| 4 | Catch shape mistakes, let me use names | **Partly** | Crossed points now say "ok surface 1 (warning: the outline crosses itself (folded), so part of it may not show)" and `validate` repeats it. `add-quad 1 Draw wall` took a two-word name. But `pattern "Draw wall" plasma` → "unknown pattern 'wall"'". That error makes no sense. `rename` and `undo` are still "unknown command". |
| 5 | A room that matches my real boxes | **Fixed per guide (not checked)** | 09: "Box in the room" with Width, Height, Depth in metres. I didn't open the Room view this round. |
| s | Video loops | **Fixed (macOS)** | 05: MP4/MOV with hardware decode on macOS. CLI `source 1 video x.mp4` → ok, plus "video 'x.mp4' can't be found; the surface shows the test card". Honest. |
| s | CLI says "saved" for blackout | **Fixed** | `blackout on` → "blackout on (runtime only, not saved)". |
| DB | Install needs Rust | **Not fixed** | See #1. |
| DB | Camera and projector not proven live | **Partly** | Founder's test today: phone camera "Phone: sending", 13 fps, first time. Webcam alignment 6 of 9 dots, 6.3 px. Light learning "fit 40% (poor)". Mask, outline, drawing and music: only simulated people. So: cameras connect, nothing proven on a wall. |

---

## 3. Task walkthrough (think-aloud)

Budget: 30 minutes. Times are rough.

### Task 1: don't light people + a shadow outline, with what I own (≈ 0–12 min)

- README: "People walk through the projection and get dazzled. Turn on Don't light people." Good, that's my words. Click.
- Guide 15 is 22 KB. The first section says "a homography for the wall" and "the segmentation model's soft body mask, or the tracker's coarser mask". I skip to **Setting it up**.
- Step 1: "Mount the camera next to the projector's lens… A laptop webcam on top of the projector works." My only camera is the MacBook Air lid. If the lid faces the wall I can't see the screen. The founder hit exactly this today: light calibration "fit 40% (poor)" because "the webcam mostly saw the person, not the wall". The guide says over 25% means do it again. So the guide's own example setup failed in the founder's hands.
- Plan B, the phone. Guide 18: "An Android phone". "iPhone. Safari may work but is not tested." I have an iPhone. I'd have to borrow a flatmate's Android.
- With a borrowed Android (reading only): scan the QR (48), then Chrome says "connection is not private" and I'm told to tap "Proceed to 192.168.1.20 (unsafe)". My uni drilled "never click unsafe". The PIN 4821 is big and clear. If the venue Wi-Fi isolates devices I switch to a hotspot and get a new address and a new warning. The founder's test got 13 fps first time, which is the best news in this round.
- Plan C: a €20–30 USB webcam taped next to the lens. It fits my €0–50, just, if I skip the adapter. Nothing in guide 15 says "buy this", it just assumes I have a second camera.
- Popover (46): **Align webcam to projector…**, then **Don't light people**, **Camera: Default camera**, **Grow 40 px**, **Feather 20 px**, **Black / Dim**, **Show mask**. The pink tint shows a staircase-edged person shape. The status line at the bottom is cut off by the popover edge: "people mask P1 working (At P1 (SIM), 0 masks/s, 1.98 ms, covers 34%…". "Working" and "0 masks/s" in the same line. Which is it?
- **Ignore the projection** (50): turning it on gives an amber "Needs light calibration" and a **Learn how the projection looks…** button. That's clear. Then "Default camera: aligned (4 points, 0.0 px)". 0.0 px reads as perfect. Guide 16 says "with 4 the error always reads 0". So the number that looks best means nothing. And **Revert calibration…** is half-clipped at the bottom of the popover.
- **Shadow outline** (49): a switch plus Style "Contours" and Colour "Cycle". The rest (Strength, Thickness, Speed, Fill) is below the popover's edge. I'd scroll, probably.
- Renders. `shadow_outline_sparks.png` is genuinely pretty: cyan and violet sparks off two black figures. **Best moment.** But look at the figures: rounded tombstones, no arms or head shape, bigger than a person. `people_mask_after.png` has stair-step edges. On a wall that reads as "a black blob follows you", not "your shadow glows". Guide 15 admits it: "The outline follows the mask, not the body… a little larger and rounder than the person".
- CLI, to try it for real in my scratch folder: `people-mask 1 on` → "unknown command 'people-mask' (try 'help')". Same for `people-mask 1 grow 60`, `people-hold 1.5`, `shadow-outline 1 on`, `shadow-outline 1 sparks`, `soft-edges 1 on`, `align-camera 1 default clear`. `help` lists none of them. The binary is dated 5 Dec 18:26, the guide is newer. **I couldn't switch on a single new feature.**
- Outcome: I know what to do on paper. I can't do it with what I own (one webcam that faces me, an iPhone). I couldn't try it at all from the CLI. **Not completed.**

### Task 2: drawing / graffiti wall with bare hands (≈ 12–20 min)

- Guide 16 is short and starts with "like a smart board, but with bare hands". I get it immediately.
- "One camera that sees the wall… Close to the wall, looking along it… Best for a workshop." That's a second camera again, on a stand at the end of the wall. With my one camera in front I get **Pointer held**: "hold a hand still for 0.3 s". Fine for adults, chaos for kids who wave.
- **Touch the dots** (47, `touch_the_dots.png`): big numbered targets, a gold ring closes while you hold. Nice idea, and it doesn't care about the camera angle. But in 47 the window says "Touch target 2 of 9 · 1 hand seen", "Target 1 touched.", then "Saved: aligned with 4 points, 0.0 px". Saved after one touch? With 4 points? The guide says the pink ring appears "after 4 touches", but the render shows the pink ring after target 1. And the numbers run 1, 6, 2 across the top row, so I'd walk back and forth along the wall.
- Troubleshooting in 16: "With no body outline (the segmentation model missing)… run `scripts/fetch-models.sh`". Another script. I'd never know I needed it until the ring is "a few centimetres off" on the day.
- Renders `drawable_wall.png` (one pink stroke on black) and `drawing_cursor.png` (one yellow ring on black) don't show me what a workshop wall looks like after ten minutes.
- CLI: `source 2 drawing` → ok. `fx 1 draw-when auto` → "unknown setting 'draw-when'". `fx 1 cursor on` → "unknown setting 'cursor'". These are the exact lines in guide 16's Commands block.
- Outcome: **not completed**. Only the surface type works in the CLI I have.

### Task 3: music reacts when people walk in and out (≈ 20–26 min)

- Guide 17 is titled "let the audience play the music". Lovely. Then "Quick start with Ableton Live". I don't have Ableton. GarageBand isn't mentioned.
- The other route is TouchDesigner: "an OSC In CHOP with network port 9000". So for music I'm back to building a node network, which is the thing I came here to avoid.
- Zones: "Floor zone: metres in the room… exact when cameras or sensors are calibrated". I'm not calibrated, so "Projector zone… 0..1 coordinates". `zone add Left projector 1 0 0 0.5 1`: I can guess left half. OK.
- **Test** / `events test` sends one of everything with nobody in the room. Smart, if it worked: CLI `events on`, `events osc 127.0.0.1 9000`, `events midi virtual`, `zone add door floor 0 0 1 2` → all "unknown command".
- Outcome: **not completed**. Even if it ran, the "music" half needs software I don't own or a TouchDesigner patch.

### Task 4: show day, what could go wrong (≈ 26–30 min)

Read from 10-show-day and 15 "During the show". What the app does about it:

| Goes wrong | What the app does | My worry |
|---|---|---|
| Camera unplugged or lost | Mask fades out over a second, Health says `People mask on P1: camera lost`, show keeps playing | Good. Fails into a normal projection, not a black wall. |
| Room lights switched on | Mask pauses instead of blacking out: "covered most of the image, so it is paused" | Good. |
| Someone bumps the camera | Health says "camera seems to have moved" **only under Ignore the projection** | Without that switch the mask just sits in the wrong place: people lit, black holes on empty wall. Nobody tells me. |
| Phone screen locks or someone opens another app | Camera stops, Health says the phone stopped, someone presses **Start camera** on the phone | A visitor touching the phone kills it. |
| Venue Wi-Fi isolates devices | Use the phone hotspot, new address, new "unsafe" warning to accept | On show day, with doors open. |
| Kids running | 60–120 ms lag, so light lands on the edges. Raise Grow | Then the black blob gets bigger still. |
| I need to switch the mask off mid-show | `lumencast-cli send "people-mask 1 off"`, or MCP | That's a terminal command. Is there a button in Show? The guide doesn't show one, and my CLI doesn't know `people-mask`. |
| MacBook Air gets hot | Nothing. Costs are quoted "on an Apple M2" | Fanless laptop running body tracking, pose, projector output and a phone server for 3 hours. No guidance at all. |
| Drawing wall and Don't light people both on | Not documented | If the mask blacks out the body plus 40 px, is the paint under my fingertip blacked out too while I draw? **Not tested**, and the guide doesn't say. |
| Lost setup | Show now warns "Not saved" (30). Founder found the projector choice wasn't kept until Save and the project lived in a temp folder | Fixed for Show, but that's the kind of thing that bites at 6 pm. |

Time used: 30 minutes. I didn't quit, but I finished zero of the three build tasks.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | Guide 15 "How it works" | "homography", "segmentation model's soft body mask", "tracker's background model" in the first screen of text | understanding | unsure | 3 | Skipped to Setting it up |
| 2 | Guide 15 step 1 vs founder's test | "A laptop webcam on top of the projector works", but the laptop webcam scored "fit 40% (poor)" today because it faced the person | information | defeated | 5 | No. Needs a second camera I don't own |
| 3 | Guide 18 | Phone camera is Android + Chrome. "iPhone… not tested" | selection | annoyed | 4 | Borrow an Android |
| 4 | Guide 18 / 48 | Told to tap "Proceed… (unsafe)" | understanding | anxious | 3 | I'd do it, nervously |
| 5 | 46 status line | "working" next to "0 masks/s", line cut off by the popover edge | information | unsure | 3 | No |
| 6 | CLI `people-mask`, `shadow-outline`, `soft-edges`, `events`, `zone`, `phone-camera`, `align-camera`, `people-hold`, `fx draw-when`, `fx cursor` | All "unknown command" / "unknown setting". `help` lists none of them. The guide has a Commands table for each | information | defeated | 5 | No. The CLI is from 5 Dec 18:26 |
| 7 | 50 / 47 | "aligned (4 points, 0.0 px)" looks perfect but means nothing with 4 points | understanding | unsure | 3 | Only after reading guide 16 |
| 8 | 47 Touch the dots | "Target 1 touched" and "Saved: aligned with 4 points" at the same time. Pink ring after 1 touch, guide says after 4 | understanding | unsure | 3 | No |
| 9 | 49 / 50 popover | Shadow outline settings and **Revert calibration…** below the popover edge | design | annoyed | 2 | Scroll, I guess |
| 10 | 39 Cameras panel | "Through the real models", "0 fps · 3 people", overlapping "#2 SIM"/"#3 SIM" and "2.2, 1.6 m" labels | understanding | unsure | 2 | Ignored |
| 11 | Guide 17 | Quick start is Ableton only. Otherwise a TouchDesigner OSC patch | selection | annoyed | 3 | No |
| 12 | Guide 16 troubleshooting | `scripts/fetch-models.sh` needed for the body outline | information | anxious | 3 | Only if a CS friend runs it |
| 13 | CLI `pattern "Draw wall" plasma` | "unknown pattern 'wall"'" | use | annoyed | 2 | Used `S2` |
| 14 | Renders | Mask and outline shapes are blobs/tombstones with staircase edges, not people | understanding | unsure | 3 | Guide admits it's "larger and rounder" |

- **Most confusing moment:** #6. Guide 15 has a neat Commands table: `people-mask 1 on`, `shadow-outline 1 sparks`. I type exactly that and get "unknown command 'people-mask' (try 'help')". I try `help`. It's not there. Round 2's lesson was "docs contradict the app". This round the docs are newer than the tool I was handed.
- **Best moment:** `shadow_outline_sparks.png`. Sparks drifting off two shadows on a pink-blue wash. That's an open-day crowd-pleaser.
- **Undo/safety:** the people features fail safe: they fade out instead of blacking out (15 "During the show"). Blackout still wins. Show only allows mask and outline on/off. CLI: errors say "nothing was saved". Still no CLI `undo` or `rename`.
- **Mode confusion:** simulation versus real camera. "At P1 (SIM)" appears in the real popover (46) and the Touch the dots text (47). "Allow simulation in Show" sits next to "Through the real models" (39). I'd worry I'm looking at fake people during setup.
- **Abandonment:** none, but I ended the session with nothing switched on.

---

## 4. New problems this update introduced

1. **The CLI is behind the guide.** Every new command in guides 15–18 fails, and `help` doesn't list them. The show-day runbook leans on `lumencast-cli send "people-mask 1 off"`.
2. **It quietly assumes a second camera.** The mask wants a camera at the lens. The drawing wall wants one along the wall. The founder's own laptop-webcam test failed for exactly this reason. Nothing in the guide says "budget €25 for a USB webcam".
3. **Jargon is back, worse.** Homography, segmentation model, body keypoints, tracker ids, UDP, "Through the real models", "At P1 (SIM): from the room calibration (people 1.8 m out)". Round 2 was getting rid of words like Raster. This round added ten.
4. **Numbers that mislead.** "0.0 px" from 4 points. "working… 0 masks/s". "Saved: aligned with 4 points" after one touch. "0 fps · 3 people".
5. **The projector popover is now a long scroll.** Send to, resolution, blackout, Edges, People, mask settings, Ignore the projection, Hold, Shadow outline, style, colour, Revert calibration, Remove projector. Status lines and buttons get clipped (46, 49, 50).
6. **Real-wall risk.** Coarse blob masks, 60–120 ms lag, a bigger black hole when you raise Grow to hide the lag, unknown behaviour when the drawing wall and the mask are on together, no word about a fanless laptop running all of it.
7. **Phone camera excludes iPhones** and asks beginners to accept an "unsafe" certificate.

---

## 5. Targeted competitor check: shadows and a bare-hand wall on a student budget

The feature that matters most to me is "people walking through the beam become part of it" with one cheap camera.

- **TouchDesigner + MediaPipe** (free, Mac and PC): https://github.com/torinmb/mediapipe-touchdesigner/releases mentions GPU-accelerated image segmentation. Derivative has a beginner background-removal tutorial: https://derivative.ca/community-post/tutorial/background-removal-and-custom-webcam-effects-touchdesigner-tutorial/65790. I didn't find a ready-made "keep light off people + align camera to projector" component. In TD I'd build mask → warp → composite myself, which is the node network I can't finish in 3 weeks. UAL's webcam projection guide is blob/colour tracking, not segmentation: https://lab.arts.ac.uk/books/touchdesigner/page/tracking.
- **Commercial interactive walls:** EyeClick wall systems from $5,796 (https://eyeclick.com/surface/interactive-wall-projectors). A Bare Conductive kit uses painted touch sensors, not hands on a projection (https://bareconductive.com/collections/interactive-wall-kit). All of it is way past €0–50.
- **Verdict:** on paper Lumencast is the only free thing I've seen where "don't light people", a shadow outline and a bare-hand drawing wall are switches plus a dots wizard. That's a real lead over TD for someone like me, **if it works on a wall**. Nobody has shown that yet.

---

## 6. Peak–end retrospective and message to a friend

- **Peak:** the sparks render.
- **End:** typing `people-mask 1 on` and `events on` and getting "unknown command" every time, then re-reading the founder's "fit 40% (poor)". The session ended on doubt, not failure, but I built nothing.
- **In a week I'll remember:** "the free one with a 'Don't light people' switch and sparkly shadows, but you need an extra camera and I never got to try any of it."

**Message to my friend:**
> lumencast added the people stuff. there's literally a "don't light people" switch that blacks out the projector where someone stands, and a shadow outline thing with sparks that looks sick in the pics. also a bare-hands drawing wall + it can send midi when people walk in. BUT you need a camera right next to the projector (your laptop cam faces you, the dev's own test came out "poor"), the phone-camera thing is android only, and the command line they gave me didn't know any of the new commands. would not bet a show on it until someone's tried it on an actual wall

---

## 7. Pay / switch / recommend

- **Use again next week?** Yes, for the projection itself (patterns, scene, video now, masks). For the people features, only if I can borrow a USB webcam and test in the studio first.
- **Pay?** Still free. Still a €5 coffee after a show that works. Nothing changed there.
- **Switch from TouchDesigner?** For the mapped wall and "react when people walk past": yes, as in round 2. For the shadow show: **conditionally**, if the mask works with a €25 webcam. For music: **no**, I'd still need TD or Ableton on the other end.
- **Single change that flips it to an easy yes:** a video of the mask and outline on a real wall with a real person, filmed with a cheap webcam, plus the exact €-cheap camera to buy. Round 2's single change (a signed Mac app) still stands behind it.
- **Recommend: 7** (round 2: 7). Video, Show honesty and the visible camera buttons pushed it up. The CLI mismatch, the second-camera assumption and zero real-wall proof pulled it back.

---

## 8. Rubric scores, round 2 vs round 3

| Dimension | R2 | R3 | Evidence for R3 |
|---|---|---|---|
| First impression (locked) | 4 | **3** | §1: "Don't light people" is plain English, but 46 is a slider wall with "At P1 (SIM)…" |
| Clarity | 4 | **3** | Plain button labels (Don't light people, Touch the dots, Learn how the projection looks…), but confusion #1, #5, #7, #8, #10: jargon and misleading numbers |
| Learnability (initial) | 3 | **2** | Finished 0 of 3 build tasks in 30 min. The CLI refused every new command (#6), and the setup assumes hardware I don't have (#2) |
| Efficiency / power | 3 | **4** | Mask, outline, drawing wall, MIDI/OSC as switches versus a TD mask-warp-composite network (§5). **Not tested** live |
| Sense of control & safety | 4 | **4** | Fails safe: camera lost → fade, "paused" instead of blackout, Blackout wins, only on/off in Show (15). Folded-shape warning now. Minus: no undo/rename, mask off needs a terminal command |
| Feedback & responsiveness | 4 | **3** | Good status lines and "Needs light calibration" (50). But "0 masks/s", "0.0 px", "Saved… 4 points" after one touch (#5, #7, #8), and CLI `help` silent about new commands |
| Delight / expressiveness | 4 | **4** | `shadow_outline_sparks.png`: I wanted to see Echo and Neon next. Delight logged |
| Trust / show-readiness | 3 | **2** | The only real camera-on-wall evidence is "fit 40% (poor)" and 6 of 9 dots. Mask, outline, drawing, music: simulated only. Nine days to the show |
| Results worth effort | 3 | **3** | If it works, a shadow show for €25 of webcam is amazing. Today the effort is a second camera, an Android, a certificate warning, a models script and a CLI that doesn't match |
| Likelihood to recommend | 7 | **7** | §7 |

---

## 9. Top 5 changes now (ranked)

1. **Prove it on a real wall, with a real person, before 15 Dec.** (**Before 15 Dec**)
   Why: the founder's test is the only real evidence, and it's "fit 40% (poor)", 6 of 9 dots. Everything else is mannequins (46, 49) and synthetic renders with blob shapes.
   Fixed when: the guide has a short video or photo set from a real room: the mask on someone walking, the outline, a hand drawing. Measured numbers next to it (dots found, px error, fit %, how far the mask lags at walking speed).
2. **Solve "my only camera is my laptop".** (**Before 15 Dec**)
   Why: guide 15 says a laptop webcam on the projector "works". The founder's own test says it doesn't, because the lid faces you. The drawing wall wants yet another camera along the wall. iPhones are out for the phone camera.
   Fixed when: guide 15 and 16 open with a "what you need" box ("one €20–30 USB webcam taped next to the lens; it can also be your drawing camera with Pointer held"). The Align and Touch the dots progress also shows **on the projector** ("found 6 of 9"), so I can set up without seeing the laptop screen. Safari on iPhone tested or clearly ruled out.
3. **Ship a CLI that matches the guide.** (**Before 15 Dec**)
   Why: #6. Every command in the Commands tables of 15, 16, 17, 18 is "unknown" in the CLI I was given, and `help` doesn't list them. The show-day runbook depends on `send "people-mask 1 off"`.
   Fixed when: `exec show.ron "people-mask 1 on"`, `shadow-outline 1 sparks`, `events test`, `zone add …`, `fx 1 draw-when auto` all say ok, and `help` lists them. Also add an on-screen **mask off / outline off** button in the Show view so nobody needs a terminal mid-show.
4. **Plain words, honest numbers, a popover that fits.** (**Before 15 Dec**, it's cheap)
   Why: #1, #5, #7, #8, #9, #10. "0.0 px" from 4 points, "working… 0 masks/s", "Saved: aligned with 4 points" after one touch, "At P1 (SIM)…", "Through the real models". Clipped status lines and Revert calibration (46, 49, 50).
   Fixed when: 4-point results say "4 points, can't measure error, use 9 to check". Status lines read like "Mask on: 2 people covered". The People block moves into its own panel or a "Shadow show" preset (align → mask → outline in one flow) that fits on screen.
5. **A signed, downloadable Mac app.** (After 15 Dec is OK for the show, not for me.)
   Why: 01-install is unchanged. This update adds a camera picker, a virtual MIDI port, a phone server and `scripts/fetch-models.sh`, all of which assume someone built it right.
   Fixed when: a .dmg at the top of the README, the camera prompt appears, models are included, and the Lumencast MIDI port shows up without a terminal.

(Just outside the top 5: say what happens when the drawing wall and Don't light people are both on; a GarageBand or "no music software" route for events; detect a bumped camera without Ignore the projection; heat guidance for a fanless MacBook Air; `rename` and `undo` in the CLI.)

---

## 10. Deal-breakers left today

- **Install still needs Rust plus a bundle script**, and now a models script for the drawing wall. Without a CS friend I can't start.
- **Nothing people-aware is proven on a real wall.** The one real alignment test came out "poor". I won't put visitors in a beam on the strength of renders of mannequins.
- **My hardware doesn't fit the setup it assumes:** a laptop webcam that faces me and an iPhone. I'd need to buy or borrow a camera before I can even try.
- (No longer deal-breakers: Show view honesty, clipped camera buttons, missing video, silent folded shapes.)
