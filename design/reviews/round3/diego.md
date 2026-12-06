# Diego "DMNTR" Ramírez reviews Lumencast, round 3

Persona card (same as rounds 1–2): 31, club and festival VJ, 8 years. Resolume Arena on a Windows RTX gaming laptop, APC40, DXV loops, TouchDesigner sketches over Spout. Small mapping jobs on the side. Paid €799 for Arena, would pay about €300 once, hates subscriptions. What I own for this job: the Windows laptop (built-in webcam), an Android phone, the APC40. I'd spend €30–50 on a USB webcam and a USB extension, not more. Budget: 20 minutes.

The job here: Tinker Space, 15 Dec. Projector at one end, throwing across the room. People walk through the beam. Drawing workshop on the wall. Music reacting to people. I'm the visuals guy in that room.

Evidence: screenshots 29–53 (mainly 30, 46–50, 53), renders `people_mask_after`, `shadow_outline_sparks`, guide README, 05, 10, 14, 15, 16, 17, 18, the CLI in my scratch folder, and the founder's live-test notes. I did not run the editor, `run`, `send` or `mcp`. Nothing here was tested by me on a real wall, a real projector or a real camera. Hot-plug, drag lag and frame time under load: still **not tested**.

---

## 1. 10-second first impression (locked)

- Gut: "Sparks around a black shadow, that looks like something I'd put in a set (`shadow_outline_sparks.png`). Then the projector popover (49) is a scrolling wall of toggles: Don't light people, Ignore the projection, Hold people for, Shadow outline, Style, Colour, and it keeps going below the fold."
- Three words: **powerful, cluttered, fragile.**
- First click: the P1 chip, then **Don't light people**.
- Survives a real show? **Unsure.** The mapping part, yes with a backup. The people part, no idea, and nobody has seen it on a wall.
- Score: **3/5** (locked).

---

## 2. Round-2 scorecard

### My round-2 top 5

| # | Round-2 ask | Verdict | Evidence |
|---|---|---|---|
| 1 | Spout/Syphon (then NDI) as a Source | **Not fixed** | `source 1 spout` → "expected pattern, image <file>, video <file>, camera [name], scene <scene>, silhouette [style], follow-spot, footsteps or drawing; nothing was saved". README: "**Later:** Spout / Syphon / NDI, installers." |
| 2 | MIDI learn, Blackout and cues included | **Partly** | Guide 14: Settings ▸ MIDI, **Learn** next to GO, Back, Release, **Blackout**, plus "Key for cue". Saved per computer, works with the editor in the background, reconnects within 2 s after unplug. That's my APC40 pad for Blackout. But there's no learn for any parameter: no knob on Brightness, Speed, shadow outline strength. `midi learn` on the CLI is still "unknown command". Not tested by me (no Settings screenshot). |
| 3 | Windows installer and Windows-native UI | **Not fixed** | Still "build from source", Windows "less rehearsed" (guide 01). Worse for me: video on Windows "says video is not supported yet" (05), and the virtual "Lumencast" MIDI port "is macOS-only" (17). The new stuff is Mac-first. |
| 4 | Video file playback on loop | **Partly** (fixed on Mac) | `source 1 video waves.mp4`, `video 1 loop pingpong`, render 0.6 s, the clip is on the wall (a.png). H.264, HEVC, ProRes on macOS. No HAP/DXV. On my Windows laptop: not supported. |
| 5 | Tempo: tap, Link or MIDI clock | **Not fixed** | `bpm 128` → unknown command. Nothing in 05 or 14. |

### Cheap round-2 asks

| Ask | Verdict | Evidence |
|---|---|---|
| Docs match the app | **Made worse, on the CLI** | Guide 15/16/17/18 list `people-mask`, `shadow-outline`, `soft-edges`, `events`, `zone`, `align-camera`, `phone-camera`, `people-hold`. Every single one in the CLI I was given: "unknown command '…' (try 'help')". `help` lists none of them. The binary is dated 5 Dec 18:26, the guide pages 6 Dec. As a user I don't care why. The guide's command tables don't work on the tool I have. |
| ⌘L skips Hold to unlock | **Fixed** | Guide 10: "press **⌘L twice** within 2 seconds … or hold **⌘L** for a second". "**L** alone … never unlocks the show." |
| Dead output amber/red in Show | **Fixed** | 30: "PREVIEW CLOSED · This screen" in amber, "2 warnings" top right, "Not saved: this project has no file yet (Untitled)". The Guides switch reads "Guides: off during the show". That's an honest Show screen. |

### Round-2 deal-breakers

| Deal-breaker | Verdict | Evidence |
|---|---|---|
| No Spout/Syphon/NDI | **Still there** | as #1 |
| No MIDI | **Downgraded to partial** | GO/Back/Blackout/cue keys learnable (14). No parameter control. |
| No tempo/audio sync | **Still there** | as #5 |
| No installer, Windows second-class | **Still there**, wider gap | as #3 |
| Hot-plug unverified | **Still unverified** | Nothing new. MIDI controller reconnect is documented (14), not the projector. |

---

## 3. Task walkthrough

### Task 1: don't light people + shadow outline, with my kit (budget 7 min)

**Min 0–1.** Guide 15, "How it works": the camera has to sit "right next to the projector's lens". The projector is at the far end of the room, my laptop is at my table. So my laptop webcam is out. The founder's own test says it: built-in webcam got "6 of 9 dots found, 6.3 px", light calibration "fit 40% (poor)", because it "mostly saw the person, not the wall". Guide 15 says under 10% is good, up to 25% usable. 40% is neither. So Ignore the projection with a laptop webcam is dead on arrival. (#1)

**Min 1–2.** Options I own: my Android phone taped on top of the projector (guide 18), or a €30 USB webcam plus a 5 m active USB extension. Phone first, because it's free. 48: Cameras panel → **Add phone camera**, QR, PIN 4821, "Open in Chrome, tap Advanced → Proceed the first time". Founder's test: "Phone: sending", 13 fps, worked first time. Good. But guide 18 also says a warm phone slows down, keep it "away from the projector's exhaust". I'm literally taping it next to the exhaust. (#2)

**Min 2–3.** 13 fps is a frame every 77 ms, plus Wi-Fi (guide 18 example: 38 ms), plus the model. Guide 15 says the usual camera delay is "60 to 120 ms" and Grow (40 px) covers it. With a phone I'm probably above that. The guide's answer is "raise Grow". Fine, but nobody has measured it with a person walking. (#3)

**Min 3–4.** P1 chip → **Align webcam to projector…**, 9 dots, aim for "under 3 px". The Camera picker is there now (46: Camera dropdown "Default camera"). That was a live bug yesterday. With a phone on the projector, dots should be easy. Then **Ignore the projection** → "Needs light calibration" in amber (50) → **Learn how the projection looks…**, 3 s of flashes with the house lights as they'll be at the show. At Tinker Space during a drawing workshop the lights will change. Then I re-learn. Mid-show I can't: Settings and edits are locked (guide 10). (#4)

**Min 4–5.** **Don't light people** on. 46: Grow 40 px, Feather 20 px, Black / Dim, Show mask. The status line at the bottom is cut off by the popover edge and says "people mask P1 working (At P1 (SIM), **0 masks/s**, 1.98 ms, covers 34%…)". Working at zero masks a second? (#5) `people_mask_after.png`: the body is a clean black hole with a soft edge. That's the render. On a wall, untested.

**Min 5–6.** **Shadow outline** on, style Contours, Colour Cycle (49). Sparks render: blue-pink glints thrown off two black silhouettes. That's the one I'd actually want in a set. "From picture" colour, so the outline takes the colour of whatever's playing: nice. Outline drawn outside Grow so it doesn't hit faces: smart.

**Min 6–7, CLI.** `people-mask 1 on` → "unknown command 'people-mask'". `shadow-outline 1 sparks` → unknown. `soft-edges 1 on` → unknown. Every command the guide gave me fails. (#6)

Outcome: **set up on paper in about 7 minutes**, through screenshots and the guide. Nothing I could run. With only my laptop webcam it would fail. With my phone on the projector it might work.

### Task 2: drawing wall, bare hands (budget 5 min)

**Min 7–8.** Guide 16: one camera "close to the wall, looking along it", about 30 cm out. That's a second camera. My phone is already on the projector. So I buy the €30 webcam, or borrow a second Android. A Drawable wall surface, **Drawing camera** set to that camera, then **Touch the dots…**.

**Min 8–9.** 47: "Touch target 2 of 9 · 1 hand seen", a mannequin with a pink "hand" ring, **Undo last touch / Retry / 4 targets / Use dots instead / Done**. Good buttons. But the line under it says "Saved: aligned with 4 points, **0.0 px**". 0.0 reads as perfect. Guide 16 admits "with 4 the error always reads 0". Then don't show me a number. (#7)

**Min 9–10.** "Left hands paint in colour A, right hands in colour B", up to 9 cursors. Hands only, "A pen … is not supported yet". For a kids' graffiti session, hands are fine.

**Min 10–11.** The thing nobody wrote down: Task 1 has Don't light people on the same projector. A kid at the wall gets blacked out with a 40 px margin. Their paint lands "exactly under their fingers", which is inside the black. So do they see their stroke only after they step back? Is the hand cursor ring masked too? Guide 15 says the mask is the last step before the guides. Guide 16 doesn't mention the mask at all. I'd have to test it in the room. (#8)

Outcome: **understood in about 4 minutes**, needs hardware I don't own, and one big open question about the mask eating the drawing.

### Task 3: music reacts when people walk in and out (budget 4 min)

**Min 11–12.** Guide 17 is written for Ableton. Settings ▸ **Events out (music)**, **Send people events**, MIDI to **Lumencast (virtual)**. Enter = note 36, leave = note 37, zones from note 60, count on CC 20. Clear table. Short, readable. Best page in this update.

**Min 12–13.** My music isn't Ableton, it's the DJ's. What I control is Resolume. Resolume's OSC addresses are fixed (see section 5), so `/lumencast/person/enter` can't hit a clip directly. MIDI can: Resolume MIDI-maps anything. On Windows there's no virtual port, so I need loopMIDI (17). On a Mac it's built in. OK: note 36 → a Resolume shortcut, flash a clip on every entrance. Zone "door" → note 60 holds a layer while someone's in the door. That works, on paper.

**Min 13–14.** Port check. Events out default: `127.0.0.1:9000` (17). OSC cue input in guide 14: "OSC on UDP 9000". Same port, same machine. If I turn on OSC cues and events out, Lumencast is sending to itself, and TouchDesigner can't listen on 9000 while Lumencast holds it. (#9) `events osc 127.0.0.1 9000` on the CLI → unknown command anyway.

**Min 14–15.** **Test** button sends one of everything without people. **Simulate people** walks mannequins through zones. That's how I'd wire it at home. Entrances need 0.3 s, exits 1 s missing, so tracking flicker doesn't machine-gun the kick. Thought through.

Outcome: **plausible in 4 minutes**, via MIDI into Resolume. Not tested.

### Task 4: show day, what goes wrong live (budget 4 min)

**Min 15–16, what the app does.** Guide 15 "During the show":
- Camera lost → mask fades out over a second, Health says `People mask on P1: camera lost`, people get lit again, show keeps playing. Right call.
- Mask jumps past 60% in half a second or covers 90% → it pauses instead of blacking out the wall. Right call.
- Ignore the projection: "Paused: most of the picture differs from the learned light" when house lights change, and "camera seems to have moved: align again". Good.
- Simulated people never reach Show unless ticked. Good.
- Show screen is honest now (30).

**Min 16–17, what worries me.**
- The only way to switch the mask or the outline off in a locked show is `lumencast-cli send "people-mask 1 off"`. A typed command, in a terminal, mid-show. No button in Show, no MIDI Learn for it. My panic button for "it's blacking out the wrong spot" is typing. (#10)
- Phone camera stops → "its picture freezes on the last frame" (18). Does the mask then hold a black hole where someone stood 2 s ago, or count as "camera lost" and fade? The guides don't say. (#11)
- The phone sits at the projector, on venue Wi-Fi. Guide 18: venue Wi-Fi often isolates devices, use the phone's hotspot. Then my laptop is on a phone hotspot during a show. And a battery saver or a screen lock "stops the page", and it needs **Start camera** again, up a ladder.
- People mask on + drawing wall on the same projector: unknown (#8).
- The editor's projector choice "wasn't saved until the user pressed Save; the project file had been living in a temp folder" (founder's test). That's the kind of thing that eats a load-in.

**Min 17–18.** `source 1 spout`, `bpm 128`. Refused. Same abandon point for club work as rounds 1 and 2.

### Confusion / incident log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | Founder test, guide 15 | Laptop webcam: light fit 40% (poor). Guide calls 25% the usable limit. My own laptop webcam is useless for this | design | defeated | 4 | Switched plan to phone |
| 2 | Guide 18 | Phone has to sit at the projector, guide says keep it away from the projector's exhaust and heat | design | annoyed | 2 | Plan a clamp to the side |
| 3 | Guide 15 vs founder's 13 fps | Latency budget stated for webcams (60–120 ms). Nothing for a 13 fps phone over Wi-Fi | information | anxious | 3 | "Raise Grow" |
| 4 | 50, guide 10 | Light learned once for one lighting state. Workshop lights will change, re-learning is locked in Show | design | anxious | 3 | No |
| 5 | 46 | "people mask P1 working (… 0 masks/s …)", and the line is cut off at the popover's bottom edge | understanding | unsure | 2 | No |
| 6 | CLI vs guides 15–18 | Every new command → "unknown command"; `help` lists none of them | information | annoyed | 4 | Fell back to screenshots |
| 7 | 47 | "aligned with 4 points, 0.0 px" looks perfect, means nothing | understanding | unsure | 2 | Guide 16 explains |
| 8 | Guides 15 + 16 | Don't light people and Drawable wall on one projector: does the mask black out the paint under the hand? Not covered | information | anxious | 4 | No |
| 9 | Guides 14 vs 17 | OSC cues listen on UDP 9000; events out send to 127.0.0.1:9000 by default | coordination | unsure | 3 | Would change one port |
| 10 | Guide 15 "During the show" | Mask/outline off in a locked show = typed `lumencast-cli send` only | use | anxious | 4 | Hack: a cue with an On-enter command on an APC key (guide 14) |
| 11 | Guide 18 vs 15 | Phone stops → last frame frozen. Mask behaviour on a frozen frame not stated | information | anxious | 3 | No |
| 12 | 49/50/53 | Projector popover now holds Send to, Edges, People, Ignore projection, Hold, Outline, Revert. Scrolls, bottom items cut off | selection | annoyed | 2 | Scroll |
| 13 | 46/49/53 Map view | Chip says "Preview closed", Health pill says "All good". Show view fixed (30), Map not | information | unsure | 1 | Show view is right |
| 14 | 53 | "Soft edges on all surfaces" fades the test card's corner squares I map with | understanding | unsure | 1 | Turn it on after mapping |
| 15 | a.png | `mask 3 feather 30` still renders a hard-edged notch | understanding | unsure | 1 | Ignored (render may differ from live) |
| D1 | `shadow_outline_sparks.png`, 49 | Sparks and contours around shadows. Looks like content, not a tech demo | n/a | delighted | 4 | n/a |
| D2 | Guide 17 | Events out table: note 36/37, zones from 60, CC 20, Test button, 0.3 s/1 s debounce | n/a | confident | 4 | n/a |
| D3 | 30 | Show view lists "preview window closed" and "Not saved" in amber | n/a | confident | 3 | n/a |
| D4 | Guide 15 safety | Camera lost → fade out; 60%/90% jump → pause instead of a black wall | n/a | confident | 4 | n/a |
| D5 | a.png | waves.mp4 playing on a mapped quad with a mask notch, 0.6 s | n/a | confident | 3 | n/a |

- **Most confusing moment:** #8. Two headline features for the same room, the same projector, the same night (don't light people, draw on the wall) and no page says what happens when both are on. The guess is that the kid's own paint is under their black cut-out. That's a show problem, not a docs problem.
- **Best moment:** D1, the sparks render. Then D2, because it's the first time this app talks to music at all.
- **Undo / fear:** CLI errors still say "nothing was saved". In the app, the mask fades out instead of blacking out the wall when it goes wrong (D4). What I fear is the opposite case: it's working, but wrong, and my off switch is a terminal (#10).
- **Lag:** render 0.6 s with video. Mask latency on a real person: not tested by anyone.
- **Mode confusion:** Default camera / Drawing camera / Auto / the camera of a people effect / the people mask camera. Five places a camera gets picked.
- **Abandonment:** for club sets, min ~18, Spout and tempo, same as before. For Tinker Space, I'd go ahead with a phone on the projector and a plan to switch the people stuff off.

---

## 4. New problems this update introduced

- **The projector popover became a settings dump.** One chip now holds output target, resolution, Identify, Black out this projector, Edges (3 controls), People (alignment, Don't light people with 6 controls, Ignore the projection, learn button, Hold, Shadow outline with 6+ controls), Revert, Remove. 46/49/50 all cut off at the bottom.
- **Camera hardware is assumed.** The design needs a camera at the lens, a second camera along the wall, and ideally an infrared camera with an 850 nm light (15). The founder's own test shows the default laptop webcam fails. "A webcam is enough" (16) is true only if it's in the right place.
- **The CLI and the guide split.** 8 new command families documented, 0 work in the shipped CLI.
- **Port clash** between OSC cue input and events out (both 9000).
- **More Mac-only.** Virtual MIDI port, video, and "the show is planned on macOS". On Windows I'd need loopMIDI and get no video.
- **Show-time control is thin for the risky stuff.** Mask and outline toggles only via `send`. Zones and events in Settings, which is locked in Show.
- **Status jargon.** "masks/s", "strength 1.00", "fit 6%", "homography" in the guide's how-it-works. Fine for me, rough for a workshop helper.
- **Real-wall risk.** Every one of these features has only met simulated mannequins and synthetic images. One live result exists, and it was "poor".

---

## 5. Targeted competitor check

The feature that matters to me against this update: getting people's shadows into my visuals and people's movement into the show. In my world that's TouchDesigner + a depth camera, piped into Resolume.

- Resolume forum: teams use TouchDesigner to get a clean silhouette and send it into Resolume over Spout for effects: https://resolume.com/forum/viewtopic.php?p=63377
- TouchDesigner has Kinect Azure TOP/CHOP for the image and the skeleton (SDK install first): https://wiki.cci.arts.ac.uk/books/dark-lab/page/microsoft-kinect-body-motion-sensor-depth-camera
- Resolume OSC input defaults to port 7000, and "The addresses are all fixed and set up already". So Lumencast's `/lumencast/person/enter` can't trigger a Resolume clip without a translator. MIDI into Resolume is the way: https://resolume.com/support/en/osc

Verdict: the TD + depth camera route costs a Kinect/Orbbec and a node network, and the depth camera doesn't care about projector light. Lumencast does mask + outline + events in one app with a webcam or phone, but a webcam sees the projection, which is exactly why "Ignore the projection" exists, and its only real-world reading was poor. Lumencast still can't take TD's Spout silhouette in, which would let me use the depth camera I'd trust.

---

## 6. Peak–end retrospective and message to a friend

Peak: the sparks render and the events-out table. End: `people-mask 1 on` → "unknown command", then `source 1 spout` refused for the third time. Plus the founder's "fit 40% (poor)". The end left me with "clever, unproven". In a week I'll remember: "they built the Kinect-style shadow stuff into a mapper, but nobody's walked through it on a real wall yet."

> "lumencast got wild. it blacks out the projector where people stand (camera next to the lens), draws neon/sparks around ppl's shadows, kids can finger-paint on the wall, and it sends MIDI notes when ppl walk in or out so u can trigger stuff in resolume. also video files now (mac only) and the apc can do GO + blackout. BUT: laptop webcam basically failed their own test, u need a cam stuck to the projector (phone works over wifi), the CLI doesn't know any of the new commands, and the only way to kill the mask mid-show is typing a command. still no spout, no bpm. would i use it at an art space with a backup? yeah. at a club? no."

---

## 7. Pay / switch / recommend

- **Use again next week?** Yes, for Tinker Space-type gigs: an art room, a workshop, a lobby. Shadow outline is the first feature in this app I'd want for my own visuals.
- **Pay?** Still nothing today. I'd tip €50 for the shadow stuff. €100–150 once the day Spout input lands and I can MIDI-learn knobs.
- **Switch from Resolume?** No. Run next to Resolume? Closer: MIDI out into Resolume works on paper (via loopMIDI on Windows). Single change that flips it: **Spout input on a surface** so my Resolume output gets mapped and masked by Lumencast.
- **Recommend: 6/10** (was 5). Up for MIDI GO/Blackout, video on Mac, events out, and the shadow outline. Held back because none of the people stuff has worked on a real wall yet, and the one live reading was "poor".
- **What changed:** this is the first update that gives me something Resolume can't do on its own. It's also the first update where the risk went up, not down.

---

## 8. Rubric scores, rounds 1–3

| Dimension | R1 | R2 | R3 | Evidence for R3 |
|---|---|---|---|---|
| First impression (locked) | 2 | 3 | **3** | Sparks render looks like content (D1); popover is a scrolling toggle wall (#12) |
| Clarity | 3 | 4 | **3** | "working … 0 masks/s" (#5), "0.0 px" (#7), five camera pickers, mask + drawing interaction not explained (#8). Show view honest (D3) |
| Learnability (initial) | 3 | 4 | **3** | All four tasks understood in budget, but only through the guide: every CLI command failed (#6), and two tasks need hardware I don't own (#1, task 2) |
| Efficiency / power | 1 | 2 | **3** | Does what I'd need TD + Kinect for (mask, outline, events); MIDI GO/Blackout (14); video on Mac (D5). No Spout, no tempo, no parameter MIDI |
| Sense of control / safety | 2 | 4 | **4** | Fades out on camera loss, pauses on floods (D4), ⌘L fixed, sim kept out of Show. Not 5: mask kill switch is a typed command (#10), frozen phone frame unclear (#11) |
| Feedback / responsiveness | 3 | 4 | **3** | Status lines exist for everything, Health names failures. Real mask latency unknown; phone at 13 fps (#3). Render 0.6 s |
| Delight / expressiveness | 2 | 3 | **4** | Sparks/contours/echo around shadows, colour "From picture" (D1); events into music (D2) |
| Trust / show-readiness | 1 | 3 | **3** | Base mapping and Show view: with a backup (D3). People features: only simulated, one live reading "fit 40% (poor)" (#1). I'd run them only as an extra I can kill, and killing it means typing (#10) |
| Results worth effort | 2 | 3 | **3** | Strong results on paper; real effort includes a second camera, a phone at the projector, re-learning light when lights change (#4) |
| Likelihood to recommend | 3/10 | 5/10 | **6/10** | Section 7 |

---

## 9. Top 5 changes now (ranked)

1. **A real show kill switch for Don't light people and Shadow outline.** **Before 15 Dec.**
   - Why: guide 15, the only way in a locked Show is `lumencast-cli send "people-mask 1 off"` (#10).
   - Fixed when: the Show view has a "People mask: on/off" and "Outline: on/off" button, and both appear in Settings ▸ MIDI with **Learn**. I hit an APC40 pad in a locked show and the mask fades off.
2. **Walk through the beam at Tinker Space with the real camera position, and publish the numbers.** **Before 15 Dec.**
   - Why: everything people-related has only met mannequins. The one live reading: 6 of 9 dots, light fit 40% (poor), webcam saw the person not the wall (#1). Phone latency is unknown (#3).
   - Fixed when: a phone or webcam clamped at the lens, alignment under 3 px, light fit under 10%, and a filmed walk at normal pace with no light on the face and Health quiet for 30 minutes. Same test with house lights changed once (#4).
3. **Say and test what happens when Don't light people and the Drawable wall share a projector.** **Before 15 Dec.**
   - Why: guide 16 never mentions the mask. With Grow 40 px the paint under a kid's hand is probably blacked out (#8).
   - Fixed when: either the mask leaves the drawing surface alone (a per-surface "don't mask this"), or the guide says "turn the mask off on the drawing wall" and the setup does it for you. Verified with a real hand on the wall.
4. **Ship a CLI that knows the new commands, and fix the port clash.** **Before 15 Dec.**
   - Why: `people-mask`, `shadow-outline`, `soft-edges`, `events`, `zone`, `align-camera`, `phone-camera`, `people-hold` all "unknown command" (#6). OSC cues listen on 9000 and events out send to 9000 by default (#9).
   - Fixed when: `exec show.ron help` lists them and `exec show.ron "people-mask 1 on"` says ok. Events out defaults to a port nothing else in Lumencast uses, and Settings warns if both match.
5. **Spout/Syphon input, then parameter MIDI learn.** After the show.
   - Why: `source 1 spout` still refused (README "Later"). MIDI learn covers GO/Back/Blackout only (14).
   - Fixed when: Source has a Spout tab listing "Arena - Composition", and I can Learn an APC40 knob onto Brightness and Shadow outline strength, surviving a restart.

Not top 5 but cheap: hide the error number for 4-point alignments (#7); don't say "working" at 0 masks/s (#5); say what a frozen phone frame does to the mask (#11); turn "Preview closed" into a Health warning in Map too (#13); make the projector popover collapsible per section (#12).

---

## 10. Deal-breakers left today

- **For club sets:** no Spout/Syphon/NDI, no tempo/BPM, no parameter MIDI. Same as round 2, minus the GO/Blackout part.
- **For my rig:** Windows gets no video and no virtual MIDI port, and still no installer.
- **For Tinker Space on 15 Dec:** not a deal-breaker yet, but a hard condition. I'd only switch on the people features if (a) someone has walked through the beam on that wall with that camera, and (b) I can kill them from a pad or a button, not a terminal. Without both, I'd run the night as plain mapping + video and leave the camera stuff off.
