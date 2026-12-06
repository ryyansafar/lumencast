# Alex Rivera, round 3: Lumencast, the people-aware update

Persona: Alex, 29, backend dev, generative visuals at night. One projector and a test wall at home, helps friends at gigs. Drives tools from a terminal with agents (Blender MCP, TDMCP, the Resolume MCP). Pays for his own tokens. Security-aware because of work. Budget: 30 minutes plus whatever a build takes. Habits: count the tools, ask "what am I connected to?", undo after every agent change, never trust "ok".

How I tested this round: no MCP. The brief bans `mcp`, `run` and `send` and the editor is in use, so this is the text command language through `lumencast-cli exec` on files in my scratch folder, plus the guide and the screenshots. Scratch: my temp folder `…/scratchpad/reviews3/alex/` (`t1.out` = the transcript of the new commands, `help.out` vs `help_new.out`, `a.png`, `build.log`).

Important: the CLI I was handed (`target/release/lumencast-cli`, built 5 Dec 18:26) knows **none** of the new commands. The guide pages are from 6 Dec. I built the CLI from the current tree into my own scratch folder (`cargo build --release --locked --offline -p lumencast-cli`, about 10 minutes, nothing written in the repo) and tested that build. Everything below marked "tested" used it. Partway through the review, `target/release/lumencast-cli` was rebuilt (6 Dec 18:30). I re-ran the key steps on it (`t2_release.out`): same replies, and its `help` is byte-for-byte the same as my build's. So the findings hold for the binary that's there now. The stale binary is still a finding: it shipped that way because the build step only rebuilt the editor.

---

## 1. 10-second first impression (locked)

Written after my first two commands and screenshot 46, before the tasks.

- Gut: "The editor shots look finished, a black body cut out of plasma with Grow/Feather sliders. Then my first command, `people-mask 1 on`, came back `unknown command 'people-mask'`."
- Three words: **powerful, inconsistent, fragile**.
- First move: build the CLI myself, then `people-mask`, `shadow-outline`, `events`, `zone`, then try `undo`.
- Show-ready? **Unsure.** Only one new thing has been seen on real hardware: the phone camera.
- Score: **3/5 (locked).** Down from 4. The binary and the docs don't match.

## 2. Round-2 scorecard

| # | Round-2 ask | Status | Evidence |
|---|---|---|---|
| 1 | Detect file changes in `--project` mode (the clobber bug) | **Not tested; I see no sign of a fix** | I couldn't run `mcp` this round. Guide 12 still says "in `--project` mode, every change is written to the file straight away. Keep a copy." The *editor* now has a "show.ron was changed outside Lumencast" bar with Reload / Keep mine (guide 10). Nothing like that is documented for agent file mode. |
| 2 | Undo, history and backups in file mode | **Not fixed** | `exec show.ron "undo"` → `unknown command 'undo'` (`t1.out`). Nothing about a file-mode journal or backups in guides 11 or 12. |
| 3 | Return state, not "ok" | **Partly** | The new commands are what I asked for: `people-mask 1 grow 60` → `ok P1 people mask on: FaceTime HD Camera, grow 60 px, feather 20 px, black (note: the camera is not aligned to P1 yet: align-camera 1 FaceTime HD Camera start)`. Old commands haven't changed: `opacity S2 0.5` → `ok surface 2`, `source 1 drawing` → `ok surface 1`. Bad ids still list nothing: `people-mask 5 on` → `there is no projector 5`. |
| 4 | Docs match the server; masks first-class | **Partly** | Masks: fixed per guide 12 (`set_mask` with feather/grow; `mask 1 feather` works in exec). Docs: worse again. The shipped binary is a day older than the docs. Guide 12's tool table leaves out the 8 tools that guides 15–17 tell agents to use (`set_people_mask`, `set_people_hold`, `set_shadow_outline`, `align_camera`, `set_events`, `add_zone`, `remove_zone`, `test_events`), and still leaves out `set_viewer` and `select_surfaces`. And the two guides disagree about what's allowed while the show is locked (see §4). |
| 5 | Token diet and input sanity | **Input sanity: fixed. Tokens: probably worse (not measured)** | `points 1 0 0 0 0 0 0 0 0` → refused: "the outline encloses almost no area… spread the points out". A folded quad is kept with a clear warning. `P1` / `S2` work in the text language (`opacity S2 0.5`). Typed MCP tools not tested. Tools: going by the docs alone I count about 36 now (26 in guide 12's table, plus 8 in guides 15–17, plus 2 from round 2). It was 21 last time. I couldn't measure `tools/list`. `add-quad 1 evil ; remove 1` still makes a surface with that name. Harmless, but still there. |
| DB-a | Live editor undo per agent command | **Not tested** | README still claims "agent edits land on the editor's undo stack". |
| DB-b | Clobber | **Not tested** | See row 1. |
| DB-c | No undo offline | **Still there** | See row 2. |

Score: 1 fixed (input sanity), 2 partly, 1 not fixed, 1 untestable with no sign of a fix. The replies on the new commands are the one place they clearly listened.

Round-2 plan feedback, checked against what shipped:
- "Keep `go` refused for agents while the show is locked." **Opposite shipped.** Guide 12: `cue_go`, `cue_back`, `cue_jump` are "Allowed while the show is locked."
- "Pair devices with a code, and default to off." The phone remote is off by default and PIN'd. The phone camera reuses the *same* 4-digit PIN (guide 18). Half done.
- "An agent-readable view of tracked people." `people` exists, but only against a running editor. Not tested.
- "Give `render_snapshot` a `time` parameter." The CLI `render` has `--time` now. Whether MCP has it: not tested.

## 3. Task walkthrough

### Task 1: don't light people, plus a shadow outline, with what I own

Hardware reality: a MacBook and a cheap USB webcam (about $30) taped next to the projector lens. My phone isn't the issue. Guide 18 says Android Chrome is tested and iPhone isn't.

1. Supplied CLI: `exec show.ron "people-mask 1 on"` → `unknown command 'people-mask' (try 'help')`. Same for `shadow-outline`, `soft-edges`, `zone`, `events`. `help` lists none of them. Guide 11 lists all of them. Binary date 5 Dec 18:26; guides 6 Dec 06:00. **Confusion #1.**
2. I built the CLI myself. Guide 12 tells you to do that anyway. About 10 minutes on my machine. A non-dev friend would have stopped at step 1.
3. `people-mask 1 on` → `ok P1 people mask on: default camera, grow 40 px, feather 20 px, black (note: the camera is not aligned to P1 yet: align-camera 1 default start)`. Full state plus the exact next command. **Best moment.**
4. `people-mask 1 camera FaceTime HD Camera`, `grow 60`, `mode dim 0.2`, `ignore-projection on`. Every reply echoes the whole state. `people-hold 1.5` → `ok people the camera loses are held 1.5 s`.
5. `align-camera 1 default start` → "needs a running editor watching the cameras". Fair: that's dots on the real wall. But it means offline I can configure everything and verify nothing. **#5.**
6. `shadow-outline 1 neon` on an outline that was off → `ok P1 shadow outline off: neon, …`. The guide's examples read as if a style turns it on. It doesn't, but the reply told me the truth. That's exactly why state echo matters. **#2.**
7. `render t.ron --out a.png` with plasma, soft edges 200 px and projector fade on: the edges fade correctly (`a.png`). The people mask and outline can't be seen in a still render (no people). The renders `people_mask_after.png` and `shadow_outline_*.png` are synthetic.
8. From the screenshots. 46: "Don't light people" on, pink mask over a mannequin, and the line `people mask P1 working (At P1 (SIM), 0 masks/s, 1.98 ms, covers 34%…)`. "Working" at 0 masks/s? Same screenshot: the chip says "Preview closed" and the Health pill says "All good". 50: `Default camera: aligned (4 points, 0.0 px)`. **#8, #9.**

Founder's live test, as reported to me: the MacBook's own webcam found 6 of 9 dots at 6.3 px. The guide calls that "usable" (up to 8). The light calibration came out "fit 40% (poor)" because the webcam saw the person at the laptop, not the wall. The guide says above 25% you should dim the room and redo it. That matches my worry: a laptop webcam can't face the wall while you're using the laptop. For Tinker Space this needs a separate camera at the lens. Nothing about the mask or the outline has been seen on a real wall or on a real person.

Result: configured in about 12 commands; verified only in files and synthetic pictures.

### Task 2: bare-hands drawing wall for a workshop

1. `fx 1 draw-camera default` → refused: "surface 1 is not a Drawable wall; use 'source 1 drawing' first". Clear, and it names the fix.
2. `source 1 drawing` → `ok surface 1`. The old style of reply.
3. `fx 1 draw-when touching` → `ok P1 drawing camera: default camera, draw when touching wall, cursor on (every Drawable wall on P1) (note: align it first: align-camera 1 default touch)`. Good. It also tells me the setting is per projector, which I wouldn't have guessed.
4. Touch the dots needs a person at the wall. Correct: an agent shouldn't fake that. Screenshot 47: "Touch target 2 of 9 · 1 hand seen", "Target 1 touched.", and underneath, `Saved: aligned with 4 points, 0.0 px`. That's the *previous* alignment, and with 4 points the error is always 0 (guide 16 says so). An agent reading that line would report "perfect alignment". **#8.**
5. Guide 16 is honest about the limits: no finger tracking, a front camera can't tell touching from hovering, no IR pen yet. Good.

Result: configured; the actual touch calibration is human-only and untested by me.

### Task 3: music reacts when people walk in and out

1. `events on`, `events midi virtual`, `zone add door floor 0 0 1 2`, `zone add left projector 1 0 0 0.5 1` all worked. A duplicate name, an empty zone, port 99999 and channel 17 are each refused with a reason. Solid input checks.
2. `events osc 8.8.8.8 9000` → `events OSC to 8.8.8.8:9000`, saved. No warning. Guide 12 says agents "cannot reach beyond this computer". With `set_events` an agent can now send people events to any host on the internet. It's only counts and track ids, but the promise is broken. **#3.**
3. Read-back: `list`, `status` and `validate` don't show the events settings or the zones. `zone` alone is an error. I only found `host: "8.8.8.8"` by grepping the `.ron`. **#4.**
4. `events test` → "needs a running editor". Can't test offline.
5. Port plan, from the docs only: events go to `127.0.0.1:9000` by default. Guide 17 tells you to listen on 9000 in TouchDesigner. Guide 07 says **Listen for sensors** takes OSC on 9000 as well. On one laptop with sensors ticked, two programs want UDP 9000. Not tested; I'd expect one of them to lose the port. **#15.**

Result: wired in 5 commands; unverified.

### Task 4: show day, what goes wrong

What the app does about it (guide 15 and guide 10), as far as I can judge without a wall:
- The camera dies → the mask fades out over about 1 s, Health says `People mask on P1: camera lost`, the show keeps going, and people get lit. That's the right failure for a show (no black wall), but it fails open for eyes.
- The camera sees the projection, or the room light changes → the mask covers too much → it pauses instead of blacking out the show. Same direction: fail open. Good that it's documented and visible in Health.
- The camera moved → "Ignore the projection" notices and stops, and Health tells you to realign.
- Switching the mask off mid-show: the runbook says `people-mask 1 off` is "allowed in Show". But locked Show disables the command field (guide 10), so this is `lumencast-cli send` from a terminal. Who has a terminal open at a workshop? **#10.**
- Crash: "Lumencast always starts unlocked and with the light on". The guide doesn't say whether the people mask is back on. Not tested.
- The backup laptop on the checklist: the camera alignment is in the project, but the learned light lives "in Lumencast's data folder… not in the project". The second computer starts with no light calibration and needs a 3-second relearn at the venue. **#14.**
- The founder found the editor's projector choice wasn't saved until Save, and the project was living in a temp folder. Every new screenshot (46–50) shows "Untitled". If my agent drives a live editor on an Untitled project, it's editing a temp file.

What worries me as the agent person:
- In locked Show, the docs disagree. Guide 12: agents are read-only except Blackout and cue playback. Guide 15: people-mask and shadow-outline on/off "are the only such changes allowed in Show", including over MCP `set_people_mask`. If guide 15 is right, any local script or agent can turn **Don't light people** off during the show and put the projector in visitors' eyes. **#6.**
- LAN exposure at a venue with workshop guests on the Wi-Fi: phone camera on 9103 (self-signed cert, "Proceed (unsafe)"), phone remote on 9102 (plain http, GO and Blackout), WebSocket 9101, and the sensor bus on UDP 9100 when ticked. The camera and the remote share one 4-digit PIN (guide 18). Guide 14 says that PIN is "not strong security". Anyone who has seen the PIN on someone's phone during the workshop can black out the show. **#13.**

### Confusion log

| # | Step | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | T1.1 | Supplied CLI rejects every new command; the docs are a day newer | information | annoyed | 4 | Built it myself (10 min) |
| 2 | T1.6 | `shadow-outline 1 neon` leaves it off | understanding | unsure | 1 | The reply said "off" |
| 3 | T3.2 | `events osc 8.8.8.8` accepted silently, against guide 12's local-only promise | safety | anxious | 3 | No |
| 4 | T3.3 | Events and zones not shown by `list`/`status`/`validate`; `zone` alone errors | information | annoyed | 2 | Grepped the `.ron` |
| 5 | T1.5/T3.4 | Align, light, `events test`, `people`, `phone-camera` all need the running editor | information | unsure | 2 | No, can't verify offline |
| 6 | T4 | Guide 12 vs guide 15 on what agents may change in locked Show | coordination | anxious | 4 | No |
| 7 | T1 | Guide 12's tool table lacks 8 tools that guides 15–17 tell agents to use | information | annoyed | 2 | Read guides 15–17 |
| 8 | T2.4 | "4 points, 0.0 px" shown like a measurement (screenshots 47, 50) | understanding | unsure | 3 | Guide 16 footnote |
| 9 | T1.8 | "All good" next to "Preview closed"; mask "working" at "0 masks/s" (screenshot 46) | information | anxious | 3 | No |
| 10 | T4 | "Allowed in Show", but the Show command field is locked: terminal only | selection | unsure | 2 | `send`, untested |
| 11 | Probe | `undo` → unknown command | safety | defeated | 4 | No |
| 12 | T2.2 | Old commands still answer `ok surface N`; bad ids list no valid ids | information | annoyed | 2 | `list` |
| 13 | T4 | Phone camera and phone remote share one 4-digit PIN on venue Wi-Fi | safety | anxious | 3 | Hotspot, per guide 18 |
| 14 | T4 | Learned light not in the project, so the backup laptop needs a relearn | coordination | unsure | 2 | Relearn at the venue |
| 15 | T3.5 | UDP 9000 used for events out, the TD example and the sensor bus | coordination | unsure | 2 | Not tested |

- **Critical incident:** #1. I typed the command straight out of the brief and guide 15 and got `unknown command`. I expected the shipped binary to match the docs. I lost 10 minutes building, and a non-developer would have concluded the feature doesn't exist.
- **Most worrying:** #6. One doc says an agent can switch off the eye-safety mask during a locked show.
- **Best moment:** T1.3, the state-plus-next-step reply.
- **Undo:** never available in file mode. I didn't break anything this time because `exec` is one-shot and I worked on copies.
- **Lag:** `render` took 2.6 s wall time for the first frame, which is fine. Every exec was instant.
- **Abandonment:** none. I'd have quit at #1 if I couldn't build.

## 4. New problems this update introduced

1. **The binary and the docs are out of sync.** `target/release/lumencast-cli` (5 Dec) knew none of guide 11's new commands (6 Dec), because the build step rebuilt only the editor. It's rebuilt now, but nothing stops this from happening again. Build both binaries in one step, and generate the guide's command list from the binary, as the round-2 synthesis already said.
2. **Locked Show has more holes, and the docs disagree about them.** Round 2: Blackout only. Now: Blackout, `go`/`back`/`cue`/`release` (guide 12), plus people-mask and outline on/off (guide 15, not mentioned in guide 12). Letting a script switch off **Don't light people** mid-show is a safety control an agent can turn off.
3. **A lot more on the network.** 9101, 9102, 9103, UDP 9100, OSC out to any host. "Local network only" plus a shared 4-digit PIN is a guard against mistakes, not against a curious workshop guest. The self-signed cert flow teaches people to tap "Proceed (unsafe)".
4. **Tool and token growth.** About 36 tools by the docs' count, up from 21. The people features are where an agent most needs few, sharp tools, and the guide can't even list them in one place.
5. **Numbers that look like proof.** "0.0 px" for a 4-point fit, "working" at 0 masks/s, "All good" with a closed preview. An agent turns those straight into "everything is perfect".
6. **The config can't be read back.** Events and zones are invisible to `list`, `status` and `validate`, so an agent can't check what it set without parsing the whole project.
7. **Complexity in the popover.** Screenshot 50: the projector chip popover now holds Send to, resolution, Identify, Blackout, then People: alignment, Don't light people, Ignore the projection, Learn…, Hold people for, Shadow outline with Style and Colour. It's cut off at the bottom ("Revert calibration" half visible). That's the panel you'd be scrolling at the venue, in the dark.
8. **Simulated people get saved.** `simulate on 3 walk` → `saved show.ron`. Guide 15 says simulation stays out of locked Show unless ticked, so probably fine. But an agent testing things changes the show file.

## 5. Targeted competitor check: who else keeps light off people

What matters most to me in this update is "don't light people", because it's the feature with real safety stakes.

- **MediaPipe for TouchDesigner** (https://github.com/torinmb/mediapipe-touchdesigner): MIT-licensed, GPU accelerated, with image segmentation (selfie and multiclass models), pose and hand tracking, and data into TD as JSON over a local WebSocket. So a TD user gets the raw ingredients for free. They still build the camera-to-projector homography, grow/feather, the hold through dropouts and the fail-safe fade themselves. Lumencast packages all of that behind one command an agent can call: `people-mask 1 on`. That's real value, on paper.
- **Microsoft Research, "Eliminating the Blinding Light from Projectors"** (https://www.microsoft.com/en-us/research/uploads/prod/2016/12/Eliminating-the-Blinding-Light-from-Projectors.pdf): per the search summary (I didn't read the paper), a camera on the projector plus **infrared** light builds the mask and blanks those pixels. That's the hardware route guide 15 recommends for permanent installs (850 nm flood plus IR-pass filter). "Ignore the projection" is the software-only alternative, and it's untested on a wall.
- **Dream Beamer** (https://personalprojector.co.uk/blogs/blog/dream-beamer-protect-your-eyes-from-projection-rays): a 2014 commercial attempt at webcam-based blackout of people. I don't know if it still exists.

Verdict: nobody I know of offers this packaged, scriptable and free. The known robust answer is IR, and Lumencast's own guide admits it. On a visible-light webcam it's a demo until someone stands in a real beam.

## 6. Peak–end retrospective

Peak: `people-mask 1 grow 60` answering with the whole state and the exact next command. That's the reply style I've asked for since round 1. End: I typed `undo` again and got `unknown command`, then found I could point people events at 8.8.8.8 without a word of warning. I'm closing the laptop thinking: "They're building the room-scale stuff fast and well on paper, and the safety rails for agents still lag behind." In a week I'll remember: **"the CLI replies got good, the binary didn't know the features, and a script can switch off the eye-safety mask mid-show."**

What I'd tell a friend:
> lumencast's big people update: projector goes black on people + neon/sparks outlines around shadows + OSC/MIDI when people walk in. the new CLI replies are great, they echo the full state and tell you the next command. BUT the prebuilt cli was a day old and didn't know any of it, rebuild from source. nothing but the phone cam has been tried on a real wall, laptop webcam calibration came out "poor". still no undo in file mode. and if you run it at a venue, the phone cam + phone remote share one 4-digit PIN, use your own hotspot.

## 7. Pay / switch / recommend

- **Use next week?** Yes, for scripted setups on a git copy. I'd add the people mask and events to my home rig with a USB webcam next to the lens, because nothing else in my stack does that from a text command.
- **Pay?** Same $5–10 tip, same conditions: file-change detection and undo in file mode. Now also: locked Show really means locked.
- **Switch?** Still additive, not a replacement. The change that flips me is unchanged: refuse to write when the file changed on disk, and give file mode an undo/journal.
- **Recommend: 7/10.** Same number, different reasons. Up: state-echo replies, refused collapsed quads, a scriptable people mask. Down: stale binary, contradictory lock docs, new LAN surfaces.

What changed: the safety bar I hold it to went up, because now it shines light near people's eyes.

## 8. Rubric scores

| Dimension | R2 | R3 | Evidence for R3 |
|---|---|---|---|
| First impression (locked) | 4 | 3 | §1: first new command → `unknown command` on the supplied binary |
| Clarity | 3 | 3 | Better: state-echo replies (T1.3, T2.3, #2). Worse: lock docs contradict (#6), "0.0 px" (#8), "All good" with preview closed (#9) |
| Learnability (initial) | 4 | 4 | Three setups in about 25 commands once built; every refusal named the fix (T2.1, T3.1) |
| Efficiency / power | 4 | 4 | People mask, outline, soft edges and events from one text language (`t1.out`); nothing in my MCP stack does this. Minus about 36 tools (§2 row 5) |
| Sense of control and safety | 2 | 2 | `undo` still unknown (#11); `events osc 8.8.8.8` silent (#3); a script may switch off the mask in locked Show (#6) |
| Feedback and responsiveness | 4 | 4 | Instant execs, `render --time` exists, soft edges correct in `a.png`; the people effects can't be seen offline (#5) |
| Delight / expressiveness | 4 | 4 | T1.3 reply; shadow outline styles in renders 49 / `shadow_outline_*` |
| Trust / show-readiness | 2 | 2 | Only the phone camera has met real hardware; laptop webcam light fit 40% poor; fail-open mask; LAN PIN (#13) |
| Results worth effort | 4 | 3 | 10-minute rebuild just to reach the features (#1), then nothing verifiable offline (#5) |
| Likelihood to recommend | 7 | 7 | §7 |

## 9. Top 5 changes now

1. **Locked Show must be locked for scripts and agents. Blackout only, unless the operator opts in.** **Before 15 Dec.**
   Why: guide 15 lets `set_people_mask` / `send "people-mask 1 off"` through in Show, and guide 12 lets `cue_go` through. Guide 12 doesn't list the people exceptions at all (#6).
   Fixed when: with Show locked, a socket or MCP `people-mask 1 off` and `go` get `refused: show is locked` unless a visible "Remotes may…" setting is on, and the Show view has its own on-screen toggle for the mask so nobody needs a terminal (#10). Guides 12 and 15 say the same thing.
2. **File-mode safety: clobber detection plus undo/journal plus backups.** Not needed for the 15 Dec show (that runs in the editor). Needed before I point an agent at a real show file.
   Why: `undo` → unknown (#11); guide 12 still says "Keep a copy."; clobber reproduced twice in earlier rounds.
   Fixed when: my clobber test gets "show.ron changed on disk since this session loaded it", `undo` reverts the last agent step, and `show.backups/` appears before the first agent write.
3. **Network hygiene for venues.** **Before 15 Dec.**
   Why: one shared 4-digit PIN for camera and remote (#13); plain-http remote; OSC out to any host with no warning (#3); UDP 9000 shared by three things (#15).
   Fixed when: separate PINs of at least 6 digits; the phone camera turns itself off when the show locks (or shows a big "listening on Wi-Fi" chip in Show); `events osc` to a non-local host replies with a warning; Health flags a port clash.
4. **Honest numbers, and one real-wall rehearsal with the camera you'll actually use.** **Before 15 Dec.**
   Why: "4 points, 0.0 px" (#8), "working · 0 masks/s" and "All good" with "Preview closed" (#9). The laptop webcam's light fit was 40% (poor), and the mask and outline have never touched a real person.
   Fixed when: a 4-point fit says "not measured (4 points)", Health lists closed previews and a 0-fps mask, and the founder has a log of a person walking through the Tinker Space beam with the mask on and Health quiet.
5. **Docs and read-back in sync with the binary.** **Partly before 15 Dec** (the lock docs and the binary).
   Why: stale `target/release` (#1); guide 12 missing 10 tools (#7); events and zones invisible to `list`/`status` (#4); old commands still `ok surface N`, bad ids with no list (#12); tool count about 36.
   Fixed when: the guide's command list is generated from the binary and `help` matches it; guide 12 lists every tool `tools/list` returns; `list` prints events and zones; every reply echoes state like `people-mask` does; `tools/list` is measured and published in the README.

## 10. Deal-breakers left today

- **No undo in file mode.** Confirmed again (`t1.out`).
- **Clobber bug.** Couldn't retest (no `mcp` this round). The docs show no fix. Until I see a refusal, I assume it's still there.
- **A script or agent can switch off "Don't light people" in a locked show** (if guide 15 is right). New this round. For a venue with people walking through the beam, this is a deal-breaker for leaving the control port open during the show. Workaround: `--no-control` on show night.
- **Live undo per agent command:** still claimed, still untested by me.
- Not deal-breakers: refused collapsed quads, state-echo replies on the new commands, camera access still human-only, Touch the dots needing a real person. Those are the right calls.
