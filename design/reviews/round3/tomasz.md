# Tomasz Kowal (AV technician / installer): Lumencast, round 3

Same rules as before. MacBook, no projector, about 40 minutes. I used screenshots 29–53, the renders, guide pages 03, 05, 07, 10, 15–18 and troubleshooting, and `lumencast-cli` in my scratch folder. I didn't open the editor or read any code. Anything that needs a real wall is marked "not tested".

Persona card, short: 42, freelance AV tech. Resolume Arena and MadMapper on Windows towers, Panasonic Geo Manager, Watchout when the rider asks. For this job I own a MacBook, an Android phone, clamps, stands and gaffer tape. The client pays for rentals. My fears haven't changed: a show that won't start, a calibration I can't get back, and kit that only works in the demo. "There are no 'take-backs' in mapped systems." New question this round: would I let this software decide where light lands on the public's faces at Tinker Space on 15 Dec?

---

## 1. 10-second first impression (46_people_mask.png, locked)

- **Gut:** "Plain words, which I like: 'Don't light people', Grow, Feather, Black/Dim. But the projector popover is now a long scroll, and the bottom is cut off mid-sentence."
- **Three words:** obvious, cluttered, fragile.
- **First click:** **Align webcam to projector…**. It's the only button in the People block.
- **Survives a real show?** Unsure. Nothing here has been on a real wall with real people.
- **Score: 3 / 5 (locked).** Round 2 was 4. The popover where I route outputs is now also the place for a dozen people settings.

---

## 2. Round-2 scorecard

| # | Round-2 ask | Status | Evidence |
|---|---|---|---|
| 1 | Edge blending, auto from overlap | **Not fixed** | Guide 03 still says: "Lumencast does not blend the edges of overlapping projectors." The new **Soft edges** and **Projector edge fade** (52, 53) fade one surface, or one projector, to black. That isn't blending. In MadMapper "soft edge" *means* blending, so this name will trip up installers. |
| 2 | Video file playback | **Partly** (big step) | Guide 05: MP4/MOV, H.264/HEVC/ProRes decoded in hardware on macOS, with loop, pingpong, speed and seek, and cues crossfade video. "Windows and Linux builds say video is not supported yet." No HAP. CLI: `source 2 video nothere.mp4` warns "can't be found; the surface shows the test card". Good. Playback itself not tested. |
| 3 | Installers / portable app | **Not fixed** | Guide 01 line 3: "There is no installer yet". README lists installers under "Later". |
| 4 | Show state tells the truth, player lock | **Partly** | Editor Show is fixed on paper (guide 10): Health lists closed outputs, Blackout and unsaved work. **Save before going live?** prompt. "Guides: off during the show" replaces the switch. Esc on an output does nothing in Show. **Restore and go back to Show** exists. Player: `run --help` still says "Press Esc or close a window to stop." Editor Map view: 46/49 show "Preview closed" with a green "All good". |
| 5 | Log file + docs that match the build | **Not fixed** | No log path anywhere. Troubleshooting still says "send the log". The docs-vs-build problem came back the other way round: see confusion #1. |
| DB | No edge blending | **Not fixed** | As #1. |
| DB | No video | **Partly** | Mac yes; Windows towers, where most of my shows run, no. |
| DB | Compile to install | **Not fixed** | As #3. |
| DB | No log file | **Not fixed** | As #5. |
| DB | Player quits on Esc | **Not fixed** | `run --help`, line 3. |

Smaller round-2 items, now fixed:
- `blackout on 1` prints "(runtime only, not saved)".
- Masks have grow and feather: `mask 1 feather 20` → ok.
- The ⌘L path is described as "Hold Unlock (or press ⌘L twice)".

Still open: the missing-display warning doesn't list what *is* connected. In my sandbox `displays` said "no displays found", so I can't check it.

---

## 3. Task walkthrough (think-aloud)

### Task 1: Don't light people + shadow outline, Tinker Space, with what I own (~15 min)

- Guide 15, "How it works": the camera has to sit **next to the lens**. Right. Everything else depends on that.
- What I own: the MacBook webcam or the phone. The MacBook is my operator machine at FOH, so it can't sit at the lens. The founder's live test shows what happens when it tries: 6 of 9 dots, 6.3 px, light fit 40% (poor). The webcam saw the person, not the wall.
- So: phone at the lens. Guide 18: clamp on a stand, charger, battery saver off, the page must stay in front, back camera, 480p. Hotel and venue Wi-Fi often isolate clients, so use the phone's hotspot. Founder's test: "Phone: sending", 13 fps, first time. That's the one bit of real hardware evidence I trust.
- Parallax check, using guide 15 "Limits" (camera-to-lens distance × person-to-wall distance / projector-to-wall distance):
  - Phone 10 cm from the lens, person 3 m off the wall, projector 6 m back: about 5 cm offset. Fine.
  - MacBook at FOH, 1 m from the lens: about 50 cm. Useless. The guide gives the formula but no number like that, and a first-timer will put the laptop where they sit.
- Latency, my own sums (not tested):
  - Phone 13 fps is about 77 ms between pictures, plus the 38 ms Wi-Fi example from guide 18, plus "60 to 120 ms" for the model (guide 15). Call it 150–250 ms.
  - At walking pace (1.4 m/s) that's 20–35 cm of travel.
  - Grow defaults to 40 px. On a 4 m wide image, someone halfway down the throw gets about 1 mm per px, so 40 px is about 4 cm.
  - The guide says the mask is "pushed further ahead by how fast that edge moves". It would have to make up most of 30 cm. On a walk-through crowd I expect the leading shoulder and face to get lit. **Not tested, and it's the whole point of the feature.**
- 46: Grow, Feather, Black/Dim, Show mask. Clear. The status line reads `people mask P1 working (At P1 (SIM), 0 masks/s, 1.98 ms, covers 34%…`. **Confusion #2:** "working" at 0 masks/s. Which do I believe?
- 50 and **Ignore the projection**: amber "Needs light calibration", **Learn how the projection looks…**, Hold people for 1.00 s. Guide: under 10% good, up to 25% usable. The only real number we have is 40%, so on today's evidence this feature failed its own bar. Guide's fix: "dim the room". Tinker Space has a drawing workshop in it. People need light to draw.
- The dark trap, guide 15 "Where the camera cannot tell": once the mask blacks someone out in a dark room, the camera can't see them. The guide answers with Hold and Dim. **Confusion #3:** what happens after Hold runs out? Does the light come back on the face, the person get found again and the light go off, round and round? On a face that's a strobe. Not tested.
- The founder's view also says the learned light is kept "in Lumencast's data folder… not in the project". **Confusion #4.** I copy project folders to the spare machine. Backups are project files. So the spare machine has the alignment but not the light, and I find out at the venue.
- Shadow outline (49, renders): Contours with Cycle colours look good in the render. But in 49 the shoulder line is a **staircase**: square steps, the mask's coarse grid. Guide: "the mask's grid is coarse, so the outline is smoothed". It isn't smooth in 49. Neon on a 4 m wall will show those steps. Glow hides them. I'd pick Glow.
- The outline sits "outside the body, past… Grow", so it never lands on people. Good thinking. It still depends on the mask keeping up, see above.
- CLI attempt: `people-mask 1 on`, `shadow-outline 1 sparks`, `people-hold 1.5`, `soft-edges 1 on`. Every one: **"unknown command 'people-mask' (try 'help')"**. `help` lists none of them. **Confusion #1 (critical incident).** More below.
- The IR route (guide 15, "The hardware way"): a NoIR webcam, an 850 nm flood and an IR-pass filter, aligned with **Click 4 corners** or **Touch the dots**. That's the setup I'd actually rent for the client. It's a short paragraph at the bottom of a long page. It should be the first recommendation for a venue show.

**Outcome:** I could plan it on paper. I could not do any of it with the CLI I was given, and nothing about it is tested on a real wall.

### Task 2: Drawing/graffiti wall with bare hands (~10 min)

- Guide 16: camera "close to the wall, looking along it", on a stand about 30 cm out. Phone on a mic stand at the end of the wall. Fine.
- 47, Touch the dots: big numbered targets, a gold ring that closes, a chime, **Undo last touch**, **Retry**, **4 targets**, **Use dots instead**. This is the best thing in the update. Alone at 2 a.m. I can do it without a second person at the laptop, and it works in a bright room where the dots fail.
- **Confusion #5:** 47 says "Touch target 2 of 9 · Target 1 touched" *and* "Saved: aligned with 4 points, 0.0 px". Is the old alignment still live while I redo it? Also, guide 16 admits "with 4 the error always reads 0". 50 shows "aligned (4 points, 0.0 px)". To a tech, 0.0 px reads as perfect. It should say "not checked".
- **Confusion #6 (real-wall physics, not in the guide):** at Tinker Space the projector is at the far end, projecting *across* the room onto the drawing wall. Someone drawing faces the wall with their back to the projector, so their own body shadows exactly where their hand is. The cursor ring and the fresh stroke land in their own shadow. A smart board uses a short-throw from above for this reason. Guide 16 talks about camera placement and never about where the projector is. With Don't light people on, Grow 40 px makes that dark patch bigger still.
- Several people: "Each hand of each person draws its own stroke", up to 9 cursors. With a camera looking along the wall from one end, the person nearest the camera hides everyone behind them. Guide 15 "Limits" admits one camera can't see people behind others. Guide 16 doesn't repeat it for the grazing camera, and that's where it bites hardest. Six kids at a wall: I'd expect the far ones to stop drawing. Not tested.
- CLI: `fx 1 draw-camera default` → "unknown setting 'draw-camera' (use camera, mirror, …)". Same stale-binary problem as #1.

**Outcome:** I'd run it as a supervised workshop with 2–3 people at the wall, the drawing area off to the side of the beam, and someone watching. I wouldn't promise "smart board".

### Task 3: Music reacts to people walking in and out (~6 min)

- Guide 17 is the clearest page in the update: Settings ▸ Events out ▸ **Send people events**, the virtual **Lumencast** MIDI port, note 36 for enter, 37 for leave, zones from note 60, and the OSC address table. **Test** sends one of everything with nobody in the room. That's how I like to commission things.
- **Confusion #7:** "enter" means entering *the camera's view*, not the room. With the camera at the lens, the camera sees the beam, not the door. "Floor zones need calibrated cameras", so for a 2D job I only get projector zones. That's people in the beam, not people coming through the door. The page says the word "room" a lot.
- **Confusion #8:** Don't light people blacks someone out, the camera loses them in the dark, and after 1 s missing that's a `/person/leave`, then an enter again. Every flicker from #3 becomes a drum hit. The page's troubleshooting doesn't link the two features.
- Count CC is `count × 16`, capped at 127, so it tops out at 8 people. A busy room pins it. Use OSC `/lumencast/people`.
- The music laptop will be a second machine. OSC defaults to 127.0.0.1, so it needs the other machine's IP over UDP on venue Wi-Fi. That's the same client-isolation trap as the phone. Virtual MIDI is macOS-only. On my Windows tower: loopMIDI.
- CLI: `events osc 127.0.0.1 9000` and `zone add door floor 0 0 1 2` → "unknown command". Same as #1.

**Outcome:** clear on paper. Wiring not tested.

### Task 4: Show day, what goes wrong and what the app does (~8 min)

| Failure | What the app does (guide) | My problem with it |
|---|---|---|
| Phone screen locks, battery saver, overheats by the projector exhaust, Wi-Fi drops | After 2 s: "Phone camera "Stage left" stopped sending", the picture freezes on the last frame, the mask fades out, people get lit (guide 15/18) | **Confusion #9:** during those 2 s, does the mask hold a frozen black blob where someone *was*? Failing to "light people" is the right call for the show and the wrong one for eyes. Let me choose: hold, dim the whole projector, or light people. |
| Camera at the lens gets bumped | Ignore the projection: Health "camera seems to have moved: align again". Plain mask: no warning; runbook says re-align in a break | Re-aligning shows 9 dots on the projector for 10 s, in front of the audience. Touch the dots means walking into the beam mid-show. |
| House lights up for the workshop part | "Paused: most of the picture differs from the learned light" | Only one learned light per projector/camera. Show lighting and workshop lighting are two states. Re-learning takes 3 s of coloured flashes on the wall. |
| Crowd near the projector, mask jumps past 60% | Mask fades out, people lit, Health says paused | Sensible against a black show. But a school group in front of the lens is exactly when people get lit. |
| Spare machine | Alignment is in the project; learned light isn't (data folder) | #4 again. |
| Projector choice not saved, project in a temp folder (founder's live test) | Show now asks **Save before going live?** | That trap was found live today. Good that it's caught. The temp-folder default should go too. |
| Afterwards the client asks what happened | Nothing | Still no log (#5). |

Things the app does right:
- **People mask and Shadow outline on/off are the only changes allowed in Show**, by `send` too. Anything else stays locked.
- Blackout wins over everything.
- Simulated people never reach Show unless ticked.

Those are the right decisions.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | CLI `exec show.ron "people-mask 1 on"` etc.; guide 15/16/17 Commands | Every new command (people-mask, people-hold, shadow-outline, soft-edges, events, zone, align-camera, phone-camera, fx draw-camera/draw-when/cursor) → "unknown command"; `help` lists none. The CLI binary is dated 5 Dec, the editor 6 Dec, and both say 0.1.0 | information | defeated | 5 | No. I can't tell which build matches which guide |
| 2 | 46 status line | "people mask P1 working (… 0 masks/s …)" | understanding | unsure | 3 | No |
| 3 | Guide 15 "Where the camera cannot tell" | What happens to a blacked-out person in a dark room after Hold runs out? Possible on/off strobe on a face | understanding | anxious | 4 | No, not tested |
| 4 | Guide 15 "saved in Lumencast's data folder… not in the project" | Learned light isn't in the project or backups; spare machine won't have it | information | annoyed | 4 | No |
| 5 | 47, 50 | "aligned with 4 points, 0.0 px" reads as perfect, but 4 points always gives 0; old alignment shown during a new run | understanding | unsure | 3 | Guide 16 explains the 0 |
| 6 | Guide 16 vs the Tinker Space layout | Projector across the room: the drawer stands in their own shadow; the guide never mentions projector placement | design | anxious | 4 | No |
| 7 | Guide 17 | "Enter/leave the room" really means the camera's view; floor zones need full calibration | understanding | unsure | 3 | Projector zones |
| 8 | Guide 15 + 17 | Mask-induced tracking dropouts become false leave/enter notes | coordination | annoyed | 3 | No |
| 9 | Guide 18 "freezes on the last frame" | During the 2 s freeze, does the mask hold a stale blob? | information | unsure | 3 | No |
| 10 | 46, 50, 53 | Projector popover is a long scroll; bottom cut off ("covers 34%, strength 1.00)" half-hidden, Revert calibration clipped); Remove projector sits just below | design | annoyed | 3 | Scroll, presumably |
| 11 | 52, 53, guide 03 | "Soft edges on all surfaces" turned on over the test card fades out its coloured corner blocks, the ones I align by | use | annoyed | 3 | Turn soft edges off while aligning |
| 12 | 49 | Neon/contours outline has square steps at the shoulder | understanding | unsure | 2 | Use Glow |

- **Most confusing moment:** #1. I typed the exact lines from guide 15's Commands table and the tool told me the commands don't exist. I can't tell whether that's a stale build or a guide written ahead of the code. Last round the guide was behind the app. This round the app I can reach is behind the guide.
- **Best moment:** 47, Touch the dots. Alone, in a lit room, from any camera angle, with undo per touch and a pink ring to check after 4 touches. Second: the phone camera working first time at 13 fps on real hardware.
- **Undo / fear:** exec is still atomic ("nothing was saved" on every failed line). The new fear is about people's faces, not my files.

---

## 4. New problems this update introduced

1. **The projector popover is overloaded.** Send to, resolution, Identify, blackout, Edges, ~15 People controls, Revert and Remove, all in one scrolling popover, cut off at the bottom in 46 and 50. It used to be my routing panel. People needs its own panel or tab.
2. **"Soft edges" isn't edge blending,** but it's the industry word for it. Rename it ("Fade surface edges") and keep "edge blend" for the real thing.
3. **Soft edges eat the test card's corner markers** (53). Alignment aids should never be faded.
4. **Calibration data is split:** alignment in the project, learned light in the data folder. That breaks backup and handover.
5. **The only real-hardware number fails the app's own bar** (fit 40% vs "up to 25% usable"), and the default camera (laptop webcam) can't physically sit at the lens while it's your operator machine.
6. **The default failure mode lights people.** Camera lost or mask paused means faces get lit, and nothing in the Show view section of guide 10 says the mask is off. Its Health list should name "people mask paused" like it names Blackout.
7. **The drawing wall ignores where the projector is** (#6). On a cross-room throw it can't feel like a smart board.
8. **Feature interactions aren't documented:** mask dropouts → music events (#8), mask + drawing (#6), soft edges + test card (#11).
9. **Status lines contradict themselves:** "working, 0 masks/s"; "0.0 px" with 4 points.
10. **CLI and guide out of step again** (#1). The version number doesn't change between builds.

---

## 5. Targeted competitor check: keeping light off a presenter, and touch walls

The feature that matters most to me here is "don't light people". It's an old idea, which helps, because the old work says what fails:

- Patents from around 2000 describe exactly this, a camera that finds the presenter and inhibits the projected image over them, and most use an **infrared camera plus IR illumination** so the projection doesn't confuse the camera: US6361173B1 https://patents.google.com/patent/US6361173 . Microsoft Research did a camera-projector version too: https://www.microsoft.com/en-us/research/uploads/prod/2016/12/Eliminating-the-Blinding-Light-from-Projectors.pdf
- "Dream Beamer" (2014) was software that blacks out the person in the beam using a 3D sensor. Its inventor said precise tracking "is still tough but now possible". I found no sign it shipped: https://personalprojector.co.uk/blogs/blog/dream-beamer-protect-your-eyes-from-projection-rays
- For touch walls, the installer standard is an **IR laser curtain** a few mm off the wall plus an IR-pass camera, with touch-the-corners calibration. It sees touch, not hover, and doesn't care about shadows or projected colour on hands: https://patents.google.com/patent/US8952894B2/de

What this tells me:
- Lumencast's software-only "Ignore the projection" is the hard path. Its own "hardware way" paragraph (NoIR camera, 850 nm, IR-pass) is what the field settled on 20 years ago.
- Touch the dots is nicer calibration than the curtain kits I've used, because it works from any angle.
- But bare hands from a pose model, with a front camera, can't tell touch from hover (guide 16 says so). A €150 laser curtain can. Supporting a laser curtain or IR pen would be the honest route for a workshop wall. Guide 16: "A pen… is not supported yet."

Resolume and MadMapper do none of this out of the box. I'd need TouchDesigner plus a depth camera, which means a programmer on site.

---

## 6. Peak–end retrospective and message to a friend

The peak was Touch the dots (47). The end was the CLI refusing every command in the guide, after reading three pages of how the mask fails safe. I'll remember this round as "clever people features, all tested on mannequins; my installer list barely moved".

**To a friend (WhatsApp):**
> Had another look at Lumencast. They've added a mode where a camera at the lens blacks out the projector on people walking through, plus outlines round their shadows, a touch-the-dots calibration that's genuinely nice, and OSC/MIDI out when people walk in. Phone as a camera over Wi-Fi worked first time for them. But it's all tested on fake people, the laptop webcam test came out "poor", and if the camera drops it goes back to lighting faces. Still no edge blend and no installer. I'd only run the people stuff with an IR camera at the lens and someone on the off switch.

---

## 7. Pay / switch / recommend

- **Use it for 15 Dec?** For the mapping, yes, single projector, with Resolume on the laptop as backup.
  - People mask: only with the phone or an IR camera clamped at the lens, a full rehearsal with real people walking at speed, and an operator ready with `people-mask 1 off`.
  - Drawing wall: as a supervised corner, not the headline.
  - Music events: yes, after **Test**. That's low risk.
- **Pay?** Client pays and it's free. I'd still pay for support, and I'd want a signed installer first. No change.
- **Switch from Resolume/MadMapper?** Not for multi-projector work. Single change that flips it: edge blending. Unchanged. For interactive one-projector rooms it's now something my usual tools can't do without a TouchDesigner programmer. That's new.
- **Recommend: 5 / 10** (round 2: 5).
  - Up: video on Mac, honest Show view, real interactive features.
  - Down: none of the interactive side tested on a wall, the CLI doesn't match the guide, and the people mask fails by lighting people.

---

## 8. Rubric scores

| Dimension | Round 2 | Round 3 | Evidence (round 3) |
|---|---|---|---|
| First impression (locked) | 4 | **3** | §1: plain labels, but the popover is overloaded and cut off (46, 50) |
| Clarity | 3 | **3** | Plain names (Don't light people, Touch the dots, Hold people for). Against: "working, 0 masks/s" (#2), "0.0 px" with 4 points (#5), soft edges ≠ blending, help lists no new commands (#1) |
| Learnability (initial) | 4 | **2** | Every new command failed in the CLI (#1); all four tasks done on paper only |
| Efficiency / power | 2 | **3** | People mask, OSC/MIDI events, phone camera and video on Mac: things Resolume/MadMapper can't do alone. Still no blend (guide 03) |
| Sense of control and safety | 4 | **3** | Show allows only mask/outline on/off, Blackout wins, safety pause. But the failure mode lights faces, learned light isn't in backups (#4), player still quits on Esc |
| Feedback / responsiveness | 4 | **3** | Status lines with ms, coverage, fit %. But contradictory (#2), and the 150–250 ms camera chain is my estimate, not measured |
| Delight / expressiveness | 3 | **3** | Touch the dots chime and ring (47) and the shadow outline renders are good. Staircase outline in 49 (#12) |
| Trust / show-readiness | 3 | **2** | Interactive side: only the phone feed is proven on hardware; webcam fit 40% (poor) is below the app's own 25% bar; nothing tested with real people on a wall |
| Results worth effort | 3 | **3** | Music events and Touch the dots are a fair trade. Don't light people needs a camera at the lens, a light calibration per lighting state and rehearsal with people |
| Likelihood to recommend | 5/10 | **5/10** | §7 |

---

## 9. Top 5 changes now (ranked)

1. **Real-wall test with real people before anyone relies on Don't light people. Publish the numbers.** *(Before 15 Dec)*
   - Phone or IR camera at the lens. People walking at normal pace and running. Measure light on leading edges, flicker in the dark (#3), fit %, and end-to-end delay.
   - Include the drawing wall on the actual cross-room throw (#6).
   - Fixed when: a video from the audience side at Tinker Space shows no light on faces at walking pace, and guide 15 states the measured delay and the camera used.
2. **Choose the failure mode, and show it in Show.** *(Before 15 Dec)*
   - Camera lost or mask paused → **Hold last mask / Dim whole projector / Light people**, set per show.
   - Show-view Health names "People mask P1 paused/camera lost" next to Blackout.
   - Fixed when: I pull the phone's Wi-Fi mid-walk and the chosen behaviour happens and the Show view says so within a second.
3. **Keep all calibration with the show.** *(Before 15 Dec)*
   - Learned light goes in the project folder or the backup bundle, with named light states (show lights / workshop lights) that a cue can switch.
   - Fixed when: I copy the project folder to the spare Mac and the mask works without re-learning, and a backup restores it.
4. **One build, one truth.** *(Before 15 Dec)*
   - `--version` shows build date and commit for both apps.
   - `exec … help` lists every command the guide documents (generate the guide's tables from the binary).
   - Status lines don't contradict themselves (no "working, 0 masks/s"; 4-point alignment says "not checked", not "0.0 px").
   - Fixed when: every line in guide 15/16/17's Commands tables runs on the CLI I'm handed.
5. **The installer basics, still.** *(After 15 Dec, except the first two, which are before)*
   - Rename "Soft edges" and stop it fading the test card. *(Before)*
   - Lock Esc in the player, `run --locked`. *(Before, if the player is used)*
   - Edge blending with auto-overlap.
   - A log file at a known path.
   - A signed installer.
   - Move People out of the projector popover into its own panel.
   - Fixed when: two projectors overlap with no bright band, I can email the client a timestamped log, and the spare machine runs it without a compiler.

---

## 10. Deal-breakers left today

- No edge blending (guide 03).
- No installer, compile from source (guide 01).
- No log file (troubleshooting "send the log").
- The player quits on Esc (`run --help`).
- Video on Windows/Linux not supported (guide 05). My towers are Windows.
- **New, for the interactive show:** people masking fails by lighting people, and is unproven on a real wall. I won't put the public's eyes on it without the IR/phone-at-lens setup, a rehearsal with real people, and an operator on the off switch.

Gone from the list: Show saying "All good" with an output dark, the CLI blackout claiming "saved", hard-edged masks, and no video at all (on Mac).
