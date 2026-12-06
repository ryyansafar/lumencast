# Helen Brandt reviews Lumencast, round 3

Persona D: museum head of exhibitions and AV. I sign off; I don't operate. This time the job is not my gallery. It's a one-night show at Tinker Space on 15 Dec: a projector at one end of the room throwing across it, visitors walking through the beam, a drawing workshop on the wall, music reacting to people. Same rules as before. I look at the screenshots, renders and guide, and our IT assistant runs the command-line tool while I watch. Files are in our scratch folder `reviews3/helen/` (`show.ron`, `a.png`). Thirty minutes, like any vendor demo.

What our side owns for this: a MacBook with its built-in webcam, my Android phone, and a budget. I can buy a €150 camera if someone tells me which one. I can't buy a technician's time to debug it on the night.

---

## 1. 10-second first impression (46_people_mask.png, before reading anything)

- Gut reaction: "**Don't light people.** Finally a label I could read to a fire officer. Then a wall of sliders under it, and a grey line of numbers at the bottom that's cut off."
- Three words: **obvious** (the switch names), **cluttered** (the projector panel now scrolls), **fragile** (the status line reads "0 masks/s" while it says "working").
- First click: the **Don't light people** switch. Then I'd look for what happens when the camera fails.
- Survives a real show? **Unsure.** The top bar still says **Untitled**, the projector chip says **Preview closed**, and the right corner says **All good**. That's the exact combination I complained about last round, in every new screenshot (46, 47, 49, 53).
- First-impression score: **3/5** (locked; round 2 was 4). The words got better. The panel got longer and the health corner still says "All good" next to things that aren't.

---

## 2. Round-2 scorecard

| # | My round-2 ask | Verdict | Evidence |
|---|---|---|---|
| 1 | Play video files, looped, in sync | **Partly (big step)** | The Source row now has **Video** (47, 48). Guide 05: MP4/MOV, "Loop (no gap)", "Two surfaces showing the same file share one player". IT ran `source 1 video film.mp4`: "ok surface 1 … video 'film.mp4' can't be found; the surface shows the test card". So the command exists and fails safe. But 05 also says "**Sound is ignored**" and "Windows and Linux builds say video is not supported yet". Our films have sound. Not tested: 8 hours of looping. |
| 2 | "When this computer starts" switch + cold-start test | **Partly (better)** | 10-show-day: after a crash during Show the bar's first button is now **Restore and go back to Show**, and with nothing unsaved, **Go back to Show**. That's one click instead of three. Still no launch at login. My grep of the whole guide for "login", "autostart", "kiosk" and "unattended" found nothing. The runbook still says "Open Lumencast again" and "Lumencast always starts unlocked". |
| 3 | Signed installers | **Not fixed** | Guide README: "**Later:** Spout / Syphon / NDI, installers." |
| 4 | Someone to call | **Not fixed** | Guide README still ends with portfolio, Buy Me a Coffee, PayPal, Razorpay. Troubleshooting ends with "Open an issue" on GitHub. `lumencast-cli 0.1.0`, same as round 2. |
| 5 | Docs and labels tell the truth; sign-off export | **Partly** | Fixed: entering Show asks "**Save before going live?**", and Health in Show now lists Blackout, unsaved and "preview window closed, not on any projector" (10-show-day). Not fixed: "Agents: off" still means "the control port is still listening" (guide page 12, agents). New drift: the command-line tool on this machine refuses **every** new command the guides list (section 4, #1). No PDF, typed room size or person for scale that I could find. |
| DB | Can't play our film | **Softened** | Plays on macOS now, silently. For Tinker Space, where music is separate, silent video is fine. For a gallery film it isn't. |
| DB | Doesn't start itself | **Softened** | One-click Restore and go back to Show. Still a person at the keyboard. |
| DB | Nobody to contract | **Still a deal-breaker** (for a permanent piece) | Same as #4. |
| DB | Build from source | **Still a deal-breaker** (for a permanent piece) | Same as #3. |
| Round-2 confusion | Single-key **B** blacks out a locked Show | **Not fixed** | 10-show-day: "What still works: Blackout (button, B, ⌘B)". ⌘L unlock now needs two presses, which is good, but B is still one key. |

Video moved. The recovery bar moved. The three paperwork items (installer, support, autostart) didn't.

---

## 3. Task walkthrough

### Task 1. "Don't light people" plus a shadow outline at Tinker Space, with what we own (about 12 minutes)

1. **Guide README** sends me to 15 with "People walk through the projection and get dazzled. Turn on Don't light people." Good. That's my sentence.
2. **15, "How it works."** First paragraph: plain. Second: "the segmentation model's soft body mask", "a homography for the wall". I don't know either word. I skip. My integrator will know.
3. **15, "Setting it up," step 1:** "Mount the camera next to the projector's lens… A laptop webcam on top of the projector works." Our laptop is the show computer. If it sits on top of the projector at the back of the room, nobody can operate it. The founder's own test today said the same thing: the MacBook webcam "mostly saw the person, not the wall". So with what we own, it's my phone on a clamp next to the lens, or I buy a webcam.
4. **48_phone_camera.** QR code, an address, PIN **4821**. Guide 18 says the founder's phone worked first time today at 13 fps. Good. Then 18, step 3: "Chrome warns that the connection is not private… Tap Advanced, then **Proceed to 192.168.1.20 (unsafe)**." And if that fails, open `chrome://flags/#unsafely-treat-insecure-origin-as-secure`. My IT assistant actually laughed. We tell staff never to press "unsafe". I'd accept it for one night on our own hotspot. I wouldn't write it into a handover pack.
5. **18, "Troubleshooting":** "Venue and hotel Wi-Fi often keep devices apart: use the phone's hotspot." So at Tinker Space the show computer joins my phone's hotspot. Then the phone is both the camera and the network. If it overheats next to the projector exhaust (18 warns about exactly that), I lose both.
6. **15, step 3–4:** the projector shows 9 dots, and you aim for "Under 3 px is good, up to 8 px usable". Founder's real result today: **6 of 9 dots, 6.3 px**. Usable, not good, on the first real try.
7. **50_ignore_the_projection.** "Needs light calibration" in amber, and the corner now says "**1 warning**". Good: the health corner noticed. 15 says "fit 6% (good)… Under 10% is good, up to 25% usable". Founder's real result: "**fit 40% (poor)**". So on the only real test, the feature that keeps people found inside the projection was not usable. I also stumbled on the word: a fit of 40% sounds better than 6%, and it's worse.
8. **46_people_mask** and **people_mask_after.png**: black where the person is, a clean cut-out. It looks exactly like what I'd want. It's a synthetic image.
9. **15, "During the show":** "The camera stops… the mask fades out over a second… people are lit again until the camera is back." That's the right call for the show (no black wall). It's the wrong call if I'd sold it to the venue as "nobody gets dazzled". Nowhere does the guide say this is not an eye-safety device. I need that sentence before anyone puts it in a risk assessment.
10. **49_shadow_outline** and **shadow_outline_sparks.png.** Two black shadows with sparks drifting off their edges. **This was my peak.** The shadow stops being a mistake and becomes the piece. 15: "The outline is always drawn outside the body… so the outline itself never lands on anyone." Thoughtful. Not tested on a wall.
11. **15, "During the show":** to turn the mask off in Show, the guide gives `lumencast-cli send "people-mask 1 off"`, and the show-day checklist says "Know that `people-mask 1 off` switches it off during the show". My front-of-house lead doesn't type commands. I saw no on-screen switch for it in the Show view.
12. IT tried it on our test file: `people-mask 1 on` → "unknown command 'people-mask' (try 'help')". Same for `shadow-outline 1 sparks`, `people-hold 1.5`, `align-camera`, `simulate at-projector 1` ("expected on or off"). The `help` list has none of them. Both builds say `0.1.0`. IT noticed that the command-line tool's file is dated 5 Dec and the editor's 6 Dec. So the tool on this machine is probably just older than the guide. Nothing in the tool tells you that.

Outcome: **on paper, yes.** With what we own: a phone on a clamp, our own hotspot, and click-through on a security warning. The one real test of "Ignore the projection" came out "poor". I'd budget for the infrared camera the guide recommends ("850 nm infrared flood light… infrared-pass filter") and then ask who has tested that. The guide doesn't say anyone has.

### Task 2. Bare-hand drawing wall for the workshop (about 8 minutes)

1. **README → 16.** "like a smart board, but with bare hands." Clear promise.
2. **16, step 1:** two camera positions. "Close to the wall, looking along it… on a stand at one end of the wall, about 30 cm out." That's a second camera on a stand in the workshop area. Gaffer tape, a barrier, and a volunteer who stops children kicking it. I can plan for that.
3. **47_touch_the_dots.** "Touch each numbered target on the wall with your hand and hold still for a second." A grey mannequin with a "hand" ring on target 1. Buttons: **Undo last touch**, **Retry**, **4 targets**, **Use dots instead**, **Done**. I like this one. A workshop leader can do it without me, and it doubles as a rehearsal of the gesture.
4. Small print in 47: "Exact for hands touching the wall, whatever the camera's angle; bodies away from the wall land only roughly." Honest.
5. **16, "Several people":** left hands paint colour A, right hands colour B, up to 9 cursors. Good for a workshop of ten.
6. **16, "Limits":** "**Strokes last for the session (Save as PNG keeps them).**" The workshop's drawing *is* the output. Participants will want it. If the app crashes at 21:40, or someone hits Clear, an hour of the public's work is gone unless the leader remembered to press Save as PNG. I saw nothing about automatic saving of drawings.
7. **16, "Troubleshooting":** "run `scripts/fetch-models.sh`". That's a programmer's step. The guide says the app bundle includes the models. I'll believe it when I see it on the show Mac.
8. IT ran `source 1 drawing` (ok) and `fx 1 draw-camera default` → "unknown setting 'draw-camera'". Same old-tool problem as Task 1.
9. **drawable_wall.png** is one pink stroke on black. It shows the stroke style. It doesn't show anything about hands. Every drawing image here is synthetic.

Outcome: **plausible.** The setup (Touch the dots) is the best-designed screen in this update. The loss of drawings on a crash is the gap I'd fix first.

### Task 3. Music reacts when people walk in and out (about 5 minutes)

1. **17, "Quick start with Ableton":** Settings → Events out (music) → Send people events → MIDI to **Lumencast (virtual)**. Entering plays note 36, leaving 37. Our sound artist will understand this in one read. I mostly do.
2. **17, "Zones":** "Floor zones… exact when cameras or sensors are calibrated against the room." "Use a projector zone in a 2D-only setup." I don't know which we are. I'd ask the integrator.
3. **17, "Test it":** a **Test** button that sends one of every message with nobody in the room. Good. That's a sound check I can witness.
4. **17, "Limits":** "OSC is UDP… not guaranteed." Fine for music.
5. **10-show-day:** "the **Settings…** window" is locked in Show. All the music settings live in Settings. If the sound artist's laptop restarts and MIDI has to be re-picked, someone unlocks the show in front of the audience.
6. IT tried `events osc 127.0.0.1 9000`, `events on` and `zone add door floor 0 0 1 2`: all "unknown command". Not testable here.
7. Founder's note: music has only been tested with simulated people.

Outcome: **looks simple, can't verify.** The Test button is the right idea.

### Task 4. Show day: what could go wrong, and what the app does (about 6 minutes)

| What fails | What the app does (from the guide) | My verdict |
|---|---|---|
| Camera unplugged or lost | Mask fades out in a second, people are lit again, Health: `People mask on P1: camera lost`; it fades back in by itself (15) | Right for the show. Tell staff it's not eye protection. |
| Camera sees the projection, room lights change | Mask pauses instead of blacking out: `it covered most of the image, so it is paused` (15) | Good. That's my black-wall fear handled. |
| Camera knocked | Health: `camera seems to have moved: align again` (15) | Good message. Fixing it means unlocking and touching dots in front of people. |
| Phone camera stops (screen locks, battery saver, someone opens another app) | Picture freezes, Health: `Phone camera "Stage left" stopped sending.` (18) | Honest. A volunteer has to walk to the phone and press Start camera. |
| Venue Wi-Fi isolates devices | Use the phone's hotspot (18) | The phone becomes a single point of failure. |
| Simulated people leak into the show | "never reach the locked Show view unless Allow simulation in Show is ticked" (15) | Good. |
| Anyone on the network | OSC GO has "no password… anyone on the network can GO" (14), and Blackout works from OSC (10-show-day). The phone camera shares its PIN with the phone remote (18). | Whoever I give the camera PIN to can also fire cues. On a shared venue network, so can anyone. |
| App crash | **Restore and go back to Show** (10-show-day) | Big improvement. The workshop drawings are still lost. |
| Project living in a temp folder | Founder's live test: the projector choice wasn't saved until Save, and the file sat in a temp folder. The guide now asks "Save before going live?" | It happened for real, today. The prompt is the right fix. Our checklist should say "check the file path". |
| Mask, outline, drawing or music don't work on the real wall | Only simulated people and synthetic images so far (founder) | **This is the risk.** Nobody knows yet. |

The runbook in 10-show-day has an entry for the people mask. It has nothing for the phone camera, the drawing wall or the music. Troubleshooting has the phone and the mask only.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | CLI, every new command in guides 15–17 | "unknown command" for people-mask, shadow-outline, soft-edges, zone, events, phone-camera, align-camera, people-hold; `help` lists none of them; both builds say 0.1.0 | coordination | alarmed | 4 | No. IT guessed the tool was older (file date 5 Dec vs editor 6 Dec) |
| 2 | 46, 47, 49, 53: top bar | "Untitled" + "Preview closed" + "All good", again | information | irritated | 3 | Partly: 10-show-day says Show itself is now honest |
| 3 | 18, step 3 and troubleshooting | Told to tap "Proceed… (unsafe)", then to enable a Chrome flag called "unsafely-treat-insecure-origin-as-secure" | use | uneasy | 4 | Only by accepting it for one night on our own hotspot |
| 4 | 15 "During the show" + show-day checklist | The only off switch for the mask in Show is a typed command | design | anxious | 4 | No |
| 5 | 15 "Ignore the projection": "fit 6% (good)", "fit 40% (poor)" | Lower is better; reads backwards | understanding | confused | 2 | Yes, after rereading |
| 6 | 46 status line | "At P1 (SIM): from the room calibration (people 1.8 m out)" and "0 masks/s, 1.98 ms, covers 34%, strength 1.00", cut off at the bottom | understanding | lost | 3 | No |
| 7 | 15 "How it works" | "homography", "segmentation model", "tracker's background model" | understanding | detached | 2 | Skipped it |
| 8 | 16 "Limits" | Drawings last only for the session unless someone presses Save as PNG | information | worried | 4 | No |
| 9 | 18 "In Lumencast" + 14 phone remote | Camera PIN = remote PIN, and the remote can fire cues | information | wary | 3 | No |
| 10 | 10-show-day: Settings locked in Show | All music settings live in Settings | design | uneasy | 2 | Only by unlocking |
| 11 | Every guide page about people | Cameras film visitors; nothing says whether pictures are stored, kept or sent | information | anxious | 4 | No |
| 12 | 50: projector panel | "Revert calibration…" half-hidden under the People block; panel scrolls | design | annoyed | 2 | Yes, by scrolling |

- **Most confusing moment (critical incident):** #1. The guide I'd hand to an operator lists 40-odd commands for the new features. IT typed them into the tool on this machine and every single one came back "unknown command". Same version number on both. Last round the docs were behind the app. This round the tool is behind the docs. Either way, I can't tell which build I'm looking at.
- **Best moment:** Task 1, step 10. The sparks render: two black shadows with light drifting off them. Close second: Touch the dots (47), because a workshop leader can do it alone.
- **Undo / fear:** I feared nothing about the project file. I feared for the public's drawings (#8) and for the moment someone has to type `people-mask 1 off` during the show (#4).
- **Lag:** not tested. The guide is frank about 60–120 ms of camera delay and Grow to cover it.
- **Mode confusion:** Simulated people versus real ones is handled well (SIM badges, never in Show). The projector panel now mixes output, edges, people, alignment and calibration in one long column.
- **Abandonment point:** none inside the half hour. I'd stop before the interactive layer goes in the contract, until I've seen it on a real wall with real people.

---

## 4. New problems this update introduced

1. **The command-line tool and the guide disagree again**, the other way round this time. Every new command in guides 15–17 was refused by the tool we have, and nothing says it's out of date. Both say `0.1.0`. I need a build number or date on the app, the tool and the guide.
2. **Fail-open safety with no warning label.** "Don't light people" turns itself off when the camera is lost, and people are lit again (15). That's right for the show. Without a line saying "this is a comfort feature, not an eye-safety device", someone will write it into a risk assessment as a control.
3. **More things listening on the network, and weak locks.** Phone camera on port 9103, sensors on UDP 9100, the control port 7878 (still "Agents: off" while listening), OSC GO with no password, and a 4-digit PIN shared between the camera and the cue remote (18, 14, 12). I asked last round for one page listing "what can reach this computer". There are now more answers and still no page.
4. **Privacy is now a real question, and the guide is silent.** Cameras film members of the public. Machine-learned body models run on them (07: "a pose model (RTMO)… a segmentation model (Robust Video Matting)"). The "learned light" from a camera is saved in the data folder (15). Phone video crosses Wi-Fi. Nothing says, in one sentence, "pictures are processed on this computer, never stored, never sent". One competitor product says it in exactly that many words (section 5). Our data protection officer will ask on day one, and Tinker Space will need a sign at the door.
5. **The show needs more volunteers, not fewer.** A phone to babysit, a wall camera to guard, someone at the wall for Touch the dots, a workshop leader who must remember Save as PNG. Each is fine on its own. Together that's a technician's night, not a producer's.
6. **The projector panel is getting long** (46, 49, 50). People settings push **Revert calibration…**, the show-day safety button from last round, half off the bottom. Status lines are cut off.
7. **Jargon creep in status lines.** "At P1 (SIM): from the room calibration (people 1.8 m out)", "0 masks/s", "strength 1.00", "fit 40%". Last round's text was plain. These lines are written for the developer.
8. **Untested on a real wall.** By the founder's own account, only the phone camera and the alignment touched real hardware, and the alignment came back usable, not good, with the light calibration "poor". Everything I'd sell to Tinker Space (the mask on real people, the outline, the hands, the music) has only met simulated people.

Things I looked for and didn't find a problem with: **soft edges** (off by default, "existing shows look exactly as before", 05; the projector edge fade hides the grey frame, 53), simulated people kept out of Show, and the mask pausing instead of blacking out.

---

## 5. Targeted competitor check: a turnkey interactive wall with a privacy line and someone to call

The feature that matters most to me in this update isn't the effect itself. It's whether I can put cameras on the public and buy it as a product. I checked the closest thing I know of in that market, plus one camera product that states its privacy position plainly.

- **LUMOplay** (interactive floors and walls, software on hardware you supply): "Real humans, real support, whenever you need it", custom app development on request, and a full new system (computer, projector, 3D camera, mounts) estimated at about $2,000–2,500, with a paid subscription for the app library. Its home page has no privacy statement that I could see. [lumoplay.com](https://www.lumoplay.com/). A reseller page says Intel RealSense depth cameras are standard in many LUMOplay setups (in my search results; the page itself refused to load for me: [snuc.com/lumo-play](https://snuc.com/lumo-play)).
- **Nex Playground** (a camera-based motion game, a different market) puts the line I need on one page: "No video or audio is saved or stored", and says video is not processed in the cloud and motion tracking runs on the device. [nexplayground.com/safety-privacy](https://www.nexplayground.com/safety-privacy).

Verdict: on effects, Lumencast looks ahead of what LUMOplay advertises. Shadow outlines and keeping light off people aren't things I saw there. On procurement it's behind. LUMOplay sells support and a hardware list. Nex sells a one-sentence privacy promise. Lumencast has neither, and the privacy sentence costs nothing to write.

---

## 6. Peak–end retrospective, and what I'd tell a friend

- **Peak:** shadow_outline_sparks.png. People's shadows throwing off light.
- **End:** the founder's live-test notes. "fit 40% (poor)", 6 of 9 dots, a project file in a temp folder, and "everything else… only tested with simulated people". It ended on honesty, which I respect, and on a question mark, which I can't sign.
- **In a week I'll remember:** "They can black out people and draw on shadows, and it finally plays video. Nobody has tried it on a real wall yet."

**Message to a friend:**
> Looked at Lumencast again for the Tinker Space night. It now plays video (Mac only, no sound) and has a lovely trick where the projector goes black on people and draws sparks round their shadows, plus a bare-hands drawing wall you calibrate by touching dots. All of it so far tested on fake people only, and the one real camera test came back "poor". I'd do it with a tech in the room and a plain video loop as plan B. Ask them where the camera footage goes, because the docs don't say.

---

## 7. Pay / switch / recommend

- **Use it next week?** Yes, for a rehearsal at Tinker Space with the real projector and a proper camera next to the lens. That rehearsal decides whether the interactive layer goes into the show or stays a nice-to-have.
- **What changed:** I'd now let it **run** the Tinker Space night, with video, a locked Show and one-click recovery, as long as the interactive parts are a layer we can drop without anyone typing a command. Last round I'd only allow it with its own Scene looks.
- **Pay?** Still not for the software. For this event I'd pay an integrator a fixed fee (I'd budget €600–1,000) to rig the camera, run the real-wall rehearsal and stay for the night. For a permanent piece, the same €1,500–3,000 a year support contract as before, with a named provider. Still no such provider.
- **Switch from Watchout or BrightSign for a permanent gallery?** No. Video now plays, so what's left is: start on power-up into Show, an installer, and someone to call.
- **Recommend (0–10):** **6** (round 2: 5). Still a detractor for permanent work. For a staffed one-night interactive event I'd tell people to look at it, and to test it on the wall first.

---

## 8. Rubric scores, side by side

| Dimension | R2 | R3 | Evidence for R3 |
|---|---|---|---|
| First impression (locked) | 4 | **3** | Section 1: plain switch names, but a longer panel, a cut-off jargon line, and "All good" next to "Preview closed" (46). |
| Clarity | 4 | **3** | Plain names (Don't light people, Hold people for, Touch the dots). Dragged down by the status lines (#6), the backwards fit % (#5), and the editor's "All good" (#2). |
| Learnability (initial) | 3 | **3** | I followed all four tasks through the guide in about 31 minutes. Not one new command could be tried in the tool (#1). |
| Efficiency / power | 2 | **3** | Video plays now (05; CLI accepted `source 1 video`). People-aware effects Watchout doesn't offer. Still no sound, no autostart. |
| Sense of control & safety | 4 | **3** | Good design: the mask pauses instead of blacking out, fades when the camera is lost, simulation never in Show, Restore and go back to Show. Lost points: the only off switch in Show is a typed command (#4), drawings die with a crash (#8), B is still one key, and the PIN is shared (#9). |
| Feedback & responsiveness | 3 | **3** (not tested live) | Founder's phone at 13 fps is the only live number. The guide is open about 60–120 ms of camera delay. |
| Delight / expressiveness | 4 | **4** | Logged peak: sparks around shadows. Touch the dots (47). |
| Trust / show-readiness | 2 | **3** for a staffed one-night event, **2** for a permanent piece | One night: video, honest Show health, Save before going live, one-click restore. Permanent: no autostart, installer or support. Interactive layer: untested on a real wall, "fit 40% (poor)". |
| Results worth effort | 3 | **3** | Half an hour told me exactly what to rehearse and what to buy. It didn't tell me it works. |
| Likelihood to recommend | 5 | **6** | Section 7. |

---

## 9. Top 5 changes now, ranked

1. **A real-wall rehearsal before anyone promises the interactive layer.** *Must happen before 15 Dec.*
   *Why:* founder's test: 6 of 9 dots, 6.3 px, light "fit 40% (poor)", the laptop webcam "mostly saw the person". Mask, outline, hands and music: "only simulated people and synthetic images".
   *Fixed when:* at Tinker Space, with the show projector and a camera fixed next to the lens (not the show laptop), alignment reads under 3 px, the light learns at under 25%, and a short video shows ten real people walking through with no light on faces, the outline around their shadows, three people drawing at once, and the note-36 kick firing as they enter.

2. **One on-screen "interactive off" control in Show, plus runbook entries.** *Must happen before 15 Dec.*
   *Why:* the only way to switch the mask off in Show is `lumencast-cli send "people-mask 1 off"` (15, show-day checklist). The runbook covers the mask but not the phone camera, the drawing wall or the music. Drawings are lost unless someone presses Save as PNG (16).
   *Fixed when:* my front-of-house lead can drop to "plain show" with a hold-to-confirm button in the Show view. The runbook has a paragraph for each new feature. The drawing wall saves itself every few minutes to the project folder.

3. **A privacy statement and a door sign.** *Must happen before 15 Dec.*
   *Why:* section 4, #4. Cameras on the public, machine-learned body models, a learned-light file per camera, phone video over Wi-Fi, and not one sentence on storage. Also add "this is not an eye-safety device" (#2).
   *Fixed when:* one paragraph in the guide, and in Settings, says where pictures go (processed on this computer, never stored, never sent, and what the learned-light file contains), and our data protection officer signs it unchanged. A printable A4 notice ships with it.

4. **Builds and docs in step, and a "what listens" page.** *Must happen before 15 Dec* for the tool; the page can follow.
   *Why:* every new command in 15–17 was refused by the tool here, and both say 0.1.0 (#1). Ports 7878, 9102, 9103 and 9100, OSC with no password, a shared PIN (#3, #9). "Agents: off" still listens.
   *Fixed when:* IT runs every command printed in guides 15–18 without one "unknown command"; the app, the tool and the guide show the same build date; and one page lists every port, what it accepts, and how to switch it off. Separate PINs for the camera and the remote.

5. **The paperwork for permanent use** (carried over): start on power-up straight into locked Show, a signed installer, a named support provider, and sound in video playback. *After 15 Dec (P1).*
   *Why:* sections 2 #2–#4; 05 "Sound is ignored".
   *Fixed when:* IT pulls the plug with no programmer present and the wall comes back lit in Show by itself; installs from a download page; and I can write a provider and response time into a contract.

---

## 10. Deal-breakers left today

- **For Tinker Space (one night, staffed):** not a deal-breaker yet, a condition. I won't sign the interactive layer into the show until change #1 (real-wall rehearsal) passes. Without it, the show runs as video and scenes only, which Lumencast can now do.
- **For Tinker Space:** nobody types commands during a show. Without an on-screen off switch (#2), the interactive layer only runs with the integrator at the laptop all night.
- **For any public event with cameras:** no privacy statement (#3). Our data protection officer will stop it, not me.
- **For a permanent gallery:** no autostart, no installer, nobody to contract. Unchanged.

Gone or softened since round 2: video playback (now on macOS, silent), and three-step crash recovery (now one click).
