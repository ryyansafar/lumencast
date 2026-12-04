# Helen Brandt reviews Lumencast, round 2

Persona D: museum head of exhibitions and AV. I sign off; I don't operate. Two days after my first look, a friend said "they shipped a big update, look again".
Method, same as last time: screenshots 01–28 plus `guides/` and `scenes/`, the user guide (README, 01, 08, 09, 10-show-day, 12, troubleshooting), and the command-line tool. I don't type commands. Our IT assistant ran them while I watched. Files are in our scratch folder `reviews2/helen/`: `show.ron`, `a.png`, `room.png`, `after_blackout.png`, `first_impression.txt`. I gave it the same 30 minutes as any vendor demo.

---

## 1. 10-second first impression (01_default.png, written before rereading my old verdict)

- Gut reaction: "Oh. **Map / Room / Show** across the top. Someone listened. And the corner says **All good** instead of '4 fps'."
- Three words: **clean, professional, obvious.** The leftover negative is "generic". It's still dark grey like every tool in this category.
- First click: **Show**. Then **Room**.
- Survives a real show? **Unsure.** The Source row says Pattern / Image / Camera / Scene. Where is Video?
- First-impression score: **4/5** (locked; round 1 was 3). It now looks like a tool with a "run the show" mode, not a student project.

---

## 2. Round-1 scorecard

| # | My round-1 ask | Verdict | Evidence |
|---|---|---|---|
| 1 | Play video files, looped, in sync | **Not fixed** | Guide README: "**Later:** video playback". `source 1 video film.mp4` returned "expected pattern, image <file> or camera [name], or scene <scene>; nothing was saved". The Source tabs in 01 have no Video. |
| 2 | Documented unattended mode (start on power-up, open show, fullscreen, wait for projectors, relaunch on crash, cold-start test) | **Partly** | Real gains: it reopens the most recent project by itself (01-install, "First run"). It has autosave, backups and a "Restore your work from 21:07?" bar (10-show-day). The projector window goes fullscreen again when a cable returns (runbook). But there is nothing about starting on boot or relaunching after a crash. The runbook says "Open Lumencast again", and "Lumencast always starts unlocked", so a person has to press **Show**. There's no cold-start test button. |
| 3 | Blackout never persists; lock the keyboard in show mode | **Fixed** | 10-show-day: "Blackout is never saved in the project… Lumencast always starts with the light on, even after a crash." IT ran `blackout on`, then a fresh `status` said "0 blacked out", there's no blackout line in `show.ron`, and `after_blackout.png` is lit. In Show, "Pressing **Esc** on a projector's output does nothing, and its window cannot be closed". Closing the editor asks "Stop the show and quit?". |
| 4 | Real signed installer, no Rust | **Not fixed** | 01-install: "There is no installer yet (installers are **Later**). You build Lumencast from source." The macOS bundle script still needs a compiled build and is "signed ad hoc". |
| 5 | Someone to call | **Not fixed** | Guide README ends with the same portfolio, Buy Me a Coffee, PayPal and Razorpay links. `lumencast-cli 0.1.0`. No support page, partners or maintenance period. |
| 6 | Board-ready previs | **Partly** | The room has a grey floor and walls now, not a void (04, 21). It says "**Image on the wall: 4.67 m × 2.62 m**" (04). There's a view from the visitor's eye (21), and IT made `room.png` with one command. Still missing: typing my room's size, a person for scale, PDF or video export. Own room models are still `.glb`, behind Advanced (09). |
| 7 | Health, logs, plain errors; AI off statement | **Partly (mostly)** | 07: "Panasonic PT-RZ is not connected. Projector 1 is showing in a preview window." with **Choose display**. The CLI now warns about an unconnected display. "All good" replaces "4 fps". The Settings window says "AI: off. Nothing leaves this computer." (12). Still no log file or "last 7 days" history that I could find. |
| DB | Can't play our film | **Still a deal-breaker** | Same as #1. |
| DB | No unattended start / crash recovery | **Softened** | Recovery exists. Auto-start doesn't. |
| DB | Nobody to contract | **Still a deal-breaker** | Same as #5. |
| DB | Build from source | **Still a deal-breaker** | Same as #4. |
| DB | Blackout remembered, Esc quits | **Gone** | Same as #3. |

Two fixed or mostly fixed, three partly, three untouched. The untouched three are the ones my board will ask about first.

---

## 3. Task walkthrough

### Task 1. Map a wall and a box with the projector guides (time: about 8 minutes, watching)

This is the integrator's job, so I judged it as the person standing on the gallery floor at handover.

1. **01_default.** The hint says "Drag a coloured corner to fit · drag inside to move · Tab picks a point · arrows nudge". Plain. The surfaces are named Wall, Box front, Box top. I could read this list to my registrar.
2. **14_projector_guides.** This is what the wall itself shows: a red **TL**, a green **TR**, a yellow **BL** and a blue **BR** at the corners, with dashed crosshair lines. I like this a lot. At handover I can say "BR is two centimetres short" and the integrator knows which one I mean. The guide says the labels are readable from about 5 m (04-surfaces). I didn't test that on a real wall.
3. **23_projector_corner_drag.** The wall shows "X 1205 Y 1000" next to the corner being dragged. Those are pixel numbers. They mean nothing to me, but they mean something to him. Fine.
4. **guides/ folder.** The labels stay readable on white, yellow, noise and plasma backgrounds. Good. Our content will be busy.
5. Does the audience ever see these labels? I worried about that, because "Guides on projector" is switched on in every screenshot, including the locked Show (10). 04-surfaces answered it: "Guides never appear in the Show view, during Blackout, or in exported snapshots." Good, and I had to go and find that out.

Outcome: done. As far as a non-operator can judge, mapping now reads as something I could stand next to and check.

### Task 2. A "window" illusion on the wall, with a masked object in front (about 10 minutes)

1. **I read 08-trompe-loeil.md first**, because that's what the README tells me to do. It opens with: "**Coming before the show.** Depth illusions are planned, not in the app yet." The README also says "It is a plan, not a feature yet." So I nearly stopped here.
2. Then I looked at **18_look_scene**: Source → **Scene** → "Window to space", with Depth, Punch, Light, Speed, two colours, and a **Viewer** box ("wall 3.0 m", "you", Wall size 3.00 m × 1.70 m, Distance 4.0, Eye height 1.30). Under it: "You stand 4.0 m away, eyes 1.3 m high, offset 0.0 m. The illusion is right from there." So it exists. The docs are wrong about their own product. **That is the most worrying thing in this round for me** (see section 4).
3. IT ran `source 1 scene window`, `size 1 3 1.7` and `viewer 1 4 1.6`. All three said "ok". `list` printed it back in plain words: "wall 3.00 x 1.70 m; viewer 4.00 m away, eyes 1.60 m". I can paste that line into a handover pack.
4. Masked object: IT tried `rename 1 Gallery wall`. The reply was "unknown command 'rename'… nothing was saved". The editor can rename; the command line can't. Then he ran `add-quad 1 Plinth`, set its points over where our plinth would be, and ran `role 2 mask`. The reply: "a mask: pure black over every content surface of its projector". The panel text in 19 is just as clear: "Draw it round anything in front of the wall so it gets no light." That's exactly the problem we had with a bench in Gallery 2.
5. **a.png** shows a starfield with a ringed planet in a pale frame, and a black notch where the plinth is. Honestly it looks good. I would put this in front of the board as an idea.
6. **21_room_from_viewer** shows the same scene in the 3D room from where a visitor stands, next to a **Free view** button. **This was my peak.** It's the picture that answers "what will visitors actually see?".
7. Then **room.png** from the command line. The planet wall is there, plus a **box I never added**, and planets and rings are painted on that box. The box I masked on the map doesn't seem to be the box in the room. I couldn't tell whether that's our mistake or the tool's. Either way, the map and the room disagree, and I'd have to explain that to a board.

Outcome: done, and faster than I expected. The 2D result was good, the "from the viewer" view was better, and the docs said none of it existed.

### Task 3. Show day: lock, blackout, recovery (about 10 minutes)

1. **10_show_locked.** Big "SHOW", "Locked", "Running 00:00:02". Two thumbnails. P1 is green: "LIVE · EPSON PJ · 1920×1080". There's a single **Hold to unlock** button. This is close to the screen I drew in round 1. My front-of-house lead could read it.
2. In the same screenshot, P2 says "PREVIEW CLOSED · This screen", with a dim teal shape in its thumbnail, while the bottom bar says "**All good**". Is P2 meant to be off? Is it broken? My staff will phone me about exactly this.
3. Also in 10: the title says "**Untitled •**" and the **Save** button is lit. The show is running from a file that was never saved. Nothing in Show tells you. I learned from 10-show-day that entering Show autosaves, but an untitled project's autosave "goes in the app's data folder". In other words, not with the project.
4. **11_blackout.** Red line at the top, "BLACKOUT ON", "Blackout is on. Press B to bring the light back." The projector chip says **Blackout**. You can't miss it. IT checked that it isn't stored in the file (section 2, #3). That fixes my round-1 nightmare.
5. But it's a single key. In a locked Show, **B** still blacks out every projector, with no hold and no confirm (10-show-day: "It works in every view, including a locked Show"). It's no longer saved, so a restart fixes it. Still, one bump on a keyboard in a cabinet gives a black wall until somebody who knows to press B walks past.
6. **Missing projector (07).** The amber bar, in plain words, plus **Choose display**. The runbook says it goes back to full screen "by itself" within about 10 seconds of reconnecting. That's my "PCs boot faster than projectors" case. Not tested on hardware.
7. **Recovery.** I read the runbook for "The app crashed": "1. Open Lumencast again… 2. … press **Restore**. 3. Press **Show** again." That's three human steps. Step 4 says "Keep a plain black desktop background, so the audience sees black, not your desktop." That's honest, and it tells me the gallery shows the Windows desktop or black until a person arrives. I searched every guide page for "autostart", "boot", "startup", "power cut", "kiosk" and "unattended". The only hit was the recovery paragraph.
8. **Revert calibration…** (10-show-day): put one projector's corners back from last night's backup, with **Undo**. My integrators charge a call-out for exactly this after a cleaner bumps a projector. Not tested.

Outcome: show-day *safety while someone is there* is now good. Show day *when nobody is there* is still not covered.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | 08-trompe-loeil.md + guide README vs 18/21 screenshots | The docs say the illusion is "planned, not in the app yet". The screenshots and CLI do it. | information | alarmed | 4 | Yes, by trying it. A handover reader wouldn't. |
| 2 | 08 "planned default for the eye is 1.6 m" vs 18 "Eye height 1.30" | The docs and the app disagree on a number I'd put in a brief | information | uneasy | 2 | No |
| 3 | 10_show_locked, P2 "PREVIEW CLOSED · This screen" + "All good" | Can't tell whether P2 should be lit | understanding | unsure | 3 | No |
| 4 | 10_show_locked, "Untitled •" + Save lit | Show running unsaved, no warning in Show | information | uneasy | 3 | Partly: 10-show-day explains autosave |
| 5 | 10-show-day, Blackout | **B** alone blacks out in a locked Show | design | wary | 3 | Not saved, so a restart brings light back |
| 6 | runbook "The app crashed" | Three manual steps; "always starts unlocked" | information | anxious | 4 | No |
| 7 | CLI `source 1 video film.mp4` | No video. Same as round 1 | selection | defeated | 5 | No |
| 8 | CLI `rename` | Unknown command; editor can rename | coordination | irritated | 1 | Yes: named it with `add-quad 1 Plinth` |
| 9 | room.png | A box I didn't add, lit with planets; my mask isn't on it | understanding | confused | 3 | No |
| 10 | CLI `blackout on` | Replies "saved show.ron", yet blackout is (correctly) not saved | information | confused | 2 | Yes, `status` showed 0 blacked out |
| 11 | 12-ai-agents-mcp, agent chip | "Agents: off" in Simple mode, but the guide says "the control port is still listening", with "no password" | information | wary | 4 | Only by starting with `--no-control`, a programmer's switch |
| 12 | 01-install | Still Rust, git and cargo | use | annoyed | 4 | No |

- **Most confusing moment (critical incident):** #1. I opened the page the README sent me to and it said the feature doesn't exist. Two screenshots later it does. If the docs are wrong about the newest feature, which other pages are wrong? The show-day page is the one I'd hand to staff.
- **Best moment:** Task 2 step 6. In 21_room_from_viewer, the planet hangs behind the wall in the 3D room, seen from where a visitor stands.
- **Undo / fear:** I feared nothing about the file this time. Blackout isn't saved, there are backups, and Revert calibration has Undo. I still fear 9:55 on a Saturday with nobody in the building.
- **Lag:** Not tested on a projector.
- **Mode confusion:** Much better. Map / Room / Show is one segmented control, and Show clearly says Locked. The leftover is the "Guides on projector" toggle, still visible and live in the top bar in Show (10), even though the guides don't show there.
- **Abandonment point:** none inside this half hour, which is new. I'd still stop at the procurement step, for the same reasons as last time: film, installer, support.

---

## 4. New problems this update introduced

1. **The docs contradict the app.** 08-trompe-loeil and the guide README call the Scene illusion "a plan", but it ships (18, 19, 21, CLI `source … scene window`). The eye height is 1.6 m in the docs and 1.30 in the app. Docs are my handover pack. Docs that are wrong are worse than none.
2. **"Agents: off" means the port is still listening** (12-ai-agents-mcp). For my board's "what can reach this computer?" question, a label that says off while something is listening is a trust problem, even if it's local-only.
3. **More things in the top bar.** Guides on projector, ?, Advanced, Blackout, plus Map/Room/Show. Show mode still shows Guides, Advanced and Save in the top bar (10). My staff screen should have one thing on it.
4. **The map and the room tell different stories.** room.png lit a box that my masked "Plinth" doesn't cover. The same object lives in two places.
5. **Show doesn't flag an unsaved or untitled project, and "All good" sits next to a projector reading "PREVIEW CLOSED"** (10). The health summary hides things a supervisor needs.
6. **The command line and the editor drift apart.** No `rename` in the CLI. `blackout on` says "saved". Small things, but my IT assistant noticed both.

---

## 5. Targeted competitor check: unattended auto-start

This is the one thing between "nice" and "signed". Lumencast now recovers once a person opens it. I checked what a comparable tool documents for nobody-there starts.

- **Millumin** (Mac, used in museums): on their own support forum, the advice is to set a "default project" in Preferences and tick "Open Millumin at startup" from the Dock icon. A reply also says an auto-launched project goes fullscreen on its output by itself. There's a beta "ignore save warning" option so a quit prompt doesn't block an unattended machine. Sources: [Automatic show start](https://forum.millumin.com/discussion/comment/2201/), [Kiosk Mode](https://forum.millumin.com/discussion/comment/5518), [Auto start / play a timeline?](https://forum.millumin.com/discussion/comment/3891/). These are old forum posts, not a manual, so menu names may have changed.
- **WATCHOUT 7** (from round 1, unchanged): once set up, servers "will always run the last loaded show" ([KB](https://knowledge.dataton.com/knowledge/how-to-autostart-the-show-with-watchout-7)).
- I also searched for MadMapper's startup options and found nothing official in the results ([search results were generic kiosk how-tos, e.g. SiteKiosk](https://www.sitekiosk.com/how-tos/automatically-start-application-and-display-in-full-screen/)). I'm not claiming it has or lacks the feature.

Verdict: Lumencast already has the hard half that Millumin users ask for: it reopens the last project, the projector window comes back fullscreen, and the show is locked. It lacks the easy half: one "open at startup and go straight into Show" switch. Even a forum-grade answer like Millumin's would move me.

---

## 6. Peak–end retrospective, and what I'd tell a friend

- **Peak:** the window-to-space illusion seen from the visitor's eye in the 3D room (21).
- **End:** the crash runbook. "Open Lumencast again… press Restore… press Show", and keep a black desktop so visitors see black. It ended on an honest answer, not a scary one. That's better than last time's ending, but it's still not the answer I need.
- **In a week I'll remember:** "They fixed the blackout and gave it a proper Show screen. Still no film, still nobody to call."

**Message to a friend:**
> Looked at Lumencast again. Big jump: there's a locked Show screen with LIVE per projector, Blackout is no longer remembered after a restart, and it now does a 3D "window into space" on a wall that you can preview from where visitors stand. Genuinely nice for pitching an idea. But it still can't play a video file, doesn't start itself after a power cut, has no installer, and support is a Buy Me a Coffee link. OK for a one-night opening with a tech in the room, not a gallery that runs for months.

---

## 7. Pay / switch / recommend

- **Use it next week?** Yes, for two things now, not one. (1) A rough room and throw check before integrator pitches, as before. (2) A trompe-l'œil mock-up for a board paper (a.png and the view from the viewer), to see if the idea flies before we commission content.
- **What changed:** I'd now consider it for a **staffed, one-night event**, like a launch party projection with our tech present, using its own Scene looks. Last time I wouldn't have let it near any audience. The lock, Blackout and recovery work is why.
- **Pay?** Still not for the software. I'd still pay €1,500–3,000 a year for a support and maintenance contract with a named provider and a response time. That provider still doesn't exist.
- **Switch from Watchout or BrightSign for a permanent gallery?** No. What would flip it: video playback **and** "start on power-up straight into Show". Same two as last time, though the second is now much smaller work than it was.
- **Recommend (0–10):** **5** (round 1: 3). Still a detractor for production use, but now I'd say "look at it" for planning and for short staffed events.

---

## 8. Rubric scores, side by side

| Dimension | R1 | R2 | Evidence for R2 |
|---|---|---|---|
| First impression (locked) | 3 | **4** | Section 1: Map/Room/Show and "All good" read as show-grade at a glance. Source row without Video kept it off 5. |
| Clarity | 3 | **4** | Plain missing-display bar (07), unmissable Blackout signals (11), LIVE states in Show (10). Dragged down by P2 "PREVIEW CLOSED" next to "All good" (#3) and docs that contradict the app (#1). |
| Learnability (initial) | 2 | **3** | All three tasks done in about 28 minutes. The illusion plus mask took 5 commands. The docs nearly stopped me (#1), and the film task still fails (#7). |
| Efficiency / power | 1 | **2** | Does an illusion Watchout doesn't do out of the box, with no content studio (a.png). Still can't play our film (#7), still no edge blending that I saw. |
| Sense of control & safety | 2 | **4** | Blackout not saved (CLI status "0 blacked out"), Esc does nothing in Show, quit confirm, backups, Revert calibration with Undo. Single-key B in a locked Show (#5) keeps it off 5. |
| Feedback & responsiveness | 3 | **3** (not tested live) | Renders matched screenshots (a.png vs 18). No projector test. |
| Delight / expressiveness | 3 | **4** | Logged peak: 21_room_from_viewer, planet behind the wall from the visitor's eye. |
| Trust / show-readiness | 1 | **2** | Real lock and recovery (10-show-day). But no auto-start (#6), build from source (#12), donation-only support, v0.1.0, docs wrong about features (#1), "Agents: off" while the port listens (#11). |
| Results worth effort | 2 | **3** | Thirty minutes got me a board-worthy mock-up and real show-day answers. Procurement answers are still missing. |
| Likelihood to recommend | 3 | **5** | Section 7. |

---

## 9. Top 5 changes now, ranked

1. **Play video files**, looped and in sync across projectors.
   *Why:* `source 1 video film.mp4` was refused. Guide README says "Later". Our deliverable is still a 12-minute film. Also, 08 notes that sweet-spot content from 3D tools needs video playback.
   *Fixed when:* the studio's file plays on both projectors for 8 hours, loops without a visible jump, and Show shows its time code.

2. **"When this computer starts" switch**: launch at login, open the last show, restore the autosave automatically, go straight into locked Show, wait for projectors, relaunch after a crash. Add a **Test cold start** button.
   *Why:* runbook "The app crashed" needs three human steps, and "Lumencast always starts unlocked". My grep for autostart, boot and kiosk found nothing. Millumin's forum answer is two settings.
   *Fixed when:* IT pulls the plug with no programmer present and, a few minutes later, the wall is lit and the screen says SHOW · Locked with nobody touching it.

3. **Signed installers** for Windows and macOS.
   *Why:* 01-install: "There is no installer yet… You build Lumencast from source." Our IT won't put a compiler on show PCs.
   *Fixed when:* IT installs it from a download page in five minutes on a locked-down PC, and macOS doesn't ask whether we trust it.

4. **Someone to call**: a support page naming paid partners or a company, how long each version is maintained, and a release calendar.
   *Why:* the guide README still ends in donation links. Version 0.1.0.
   *Fixed when:* I can write a provider and a response time into a contract.

5. **Docs and labels that tell the truth, plus a sign-off export.** Fix 08 and the README ("plan" vs shipped). Make "Agents: off" actually off, or say "listening locally". Flag unsaved or untitled and non-live projectors in Show. Add a room from typed measurements, a person for scale, and a one-page PDF of projector positions and image sizes.
   *Why:* #1, #2, #3, #4, #11. room.png is close but has a mystery box and no scale.
   *Fixed when:* I hand the guide to my registrar and nothing in it is contradicted by the app, and the PDF goes straight into a board paper.

---

## 10. Plan feedback (interactive space and cues; plans, not shipped)

- **Plan feedback: cameras watching visitors is a privacy question before it's a technical one.** INTERACTIVE_SPACE.md covers pose detection, silhouettes and multiple cameras, but says nothing about whether images are stored, logged or sent anywhere. I need one line I can give our data protection officer, like "AI: off. Nothing leaves this computer.", for people tracking too.
- **Plan feedback: ESP32 sensors "over Wi-Fi" with a captive portal** will be a fight with museum IT. Say whether they can run on an isolated network or wired, and what happens to the show when a sensor goes "Silent".
- **Plan feedback: LiDAR scan import (Polycam/RoomPlan to GLB)** answers my "our architect sends DWG" problem better than a converter would. If it gives me real room dimensions and a person for scale in the Room view, previs becomes board-ready.
- **Plan feedback: the cue list (Record cue, Space = GO, crossfades)** is for operated shows. For a gallery I need the opposite: a playlist that loops all day and starts itself (see change #2). Don't let GO become one more thing staff must press after a power cut.
- **Plan feedback: MIDI/phone remote** is fine for events. For a permanent room I'd want it off by default and read-only in Show, the way agents already are (12-ai-agents-mcp, "Agents: read-only").

---

## 11. Deal-breakers left today

- **It can't play our film.** Unchanged. This alone still ends a museum evaluation.
- **It doesn't start itself.** Recovery is now real, but someone has to open it, press Restore and press Show. I won't sign off a permanent piece that needs a person at 9:55.
- **Nobody to contract for support.** Unchanged.
- **Installing means building from source.** Unchanged.

Gone since round 1: blackout surviving a restart, and Esc quitting the show. Those were the two that scared me most, and they're properly fixed.
