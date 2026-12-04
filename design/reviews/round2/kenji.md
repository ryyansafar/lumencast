# Kenji Watanabe reviews Lumencast, round 2

Same guy. TD on Windows towers, sensor rigs, OSC everywhere, a Python watchdog on every box. I still don't know or care who makes this. 30-minute budget again. I came back for one question: can my TD texture reach a surface yet?

Scratch folder: `/private/tmp/claude-501/-Users-rybosafar-visaguy/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews2/kenji/`

---

## 1. 10-second first impression (locked)

(01_default.png, no clicks)

- Gut: "OK, someone finished the skin. P1, S1, S2 labels, a real BLACKOUT button, 'All good' top right. Source tabs: Pattern / Image / Camera / Scene. Still no Stream tab."
- Three words: **professional, clean, closed** (closed as in: nothing comes in from outside).
- First click: the **Source** tabs, looking for Spout. Then the P1 chip, to find the display.
- Survives a real show? **Unsure, leaning yes** for the editor. No idea yet for the headless player.
- First-impression score: **4/5** (locked). Up from 3. The "4 fps" scare is gone, and ids are on everything.

---

## 2. Round-1 scorecard

| # | Round-1 item | Verdict | Evidence |
|---|---|---|---|
| 1 | Spout / Syphon / NDI input with crop rect | **Not fixed** | `source 1 spout TDOut` returns "expected pattern, image <file> or camera [name], or scene <scene>; nothing was saved". Guide README: "**Later:** video playback, Spout / Syphon / NDI, OSC". 01_default Source tabs have no stream option. |
| 2 | OSC in (UDP) + OSCQuery | **Not fixed** | Guide README lists OSC as **Later**. Only plan: a sensor bus on UDP 9100 for people and sensor values (INTERACTIVE_SPACE.md), not for geometry. |
| 3 | JSON read-back on the socket + change subscription | **Partly** | `get-project` now exists as an "agent command" on a live editor or player (11-command-line.md), but it's "several lines". `exec show.ron get-project` returns "unknown command 'get-project'". No `subscribe`. |
| 4 | Unattended run: `--log-file`, `--start-blacked-out`, `--fade-in`, exit-code contract, hot-plug | **Partly (editor) / Not fixed (player)** | Editor got autosave every 30 s, backups, a recovery bar and display re-detect "every few seconds" (10-show-day.md). `run --help` still has only `--control`, `--no-stdin`, `--watch`. 10-show-day.md says "Lumencast always starts with the light on, even after a crash", which is the opposite of what I asked for. "There is no fade." Guide 11: "the player does not draw projector guides and has no Show lock." |
| 5 | Id confusion (Projector 2 was id 3) | **Fixed** | `help`: "projectors P1, P2, ... and surfaces S1, S2, ... are numbered separately". `add-projector` then `add-quad P2 Box` gives P2 / S2. `output S1 virtual` returns "'S1' is not a valid projector id". The GUI shows P1 and S1–S3 (01_default). |
| 6 | `validate --strict` and clamp warnings | **Fixed, and better than I asked** | `validate --strict` exits 1 with "display 'EPSON PJ' is not connected right now". `opacity 1 7` is now **rejected**: "opacity must be between 0 and 1, got 7; nothing was saved". `exec` with a missing display replies "ok, but display 'EPSON PJ' is not connected right now". |
| 7 | Visible editor socket + command log; README generated from `help` | **Partly, and the docs half is worse** | 11-command-line.md says the address is "in the bottom bar in Advanced mode". I can't see it in 02_advanced.png, and there's no command log. The guide calls its help block "the program's own `help` text", but it's missing `lock`, `scene`, `viewer`, `size`, `role` and `source … scene`. Its `validate` example still prints the old ids ("projector 3 'Projector 2'"). |
| DB1 | No texture input | **Still a deal-breaker** | See #1. |
| DB2 | No OSC | **Still there** | See #2. |
| DB3 | No unattended story | **Half solved** | Editor yes, player no. See #4. |
| Watch | Docs drifting from the binary | **Made worse** | 08-trompe-loeil.md opens with "**Coming before the show.** Depth illusions are planned, not in the app yet." The binary renders `source 1 scene window` fine, and 18_look_scene.png shows it in the editor. 05-looks.md never mentions Scene. |

Two fixed, three partly, two not fixed, one watch item worse. The fixes landed on the cheap items. The two that decide whether I'd use it are untouched.

---

## 3. Task walkthrough

### Task 1: map a wall and a box with the projector guides (about 8 min)

1. **01_default.** The sample is already "Boxes and wall". Wall is a quad with coloured corner rings that match the test card blocks. Box front is rings, box top is stripes. Hint line: "Drag a coloured corner to fit · drag inside to move · Tab picks a point · arrows nudge". Clear.
2. **Guides on projector** is on in the top bar. I expect crosshairs on the wall. **14_projector_guides.png** has them: TL / TR / BL / BR labels in the corner colours, a dashed crosshair through the active corner, dark backing on every label. **guides_white.png** and **guides_noise.png**: still readable on white and on noise. Whoever did that has stood in front of a white wall at 1 a.m.
3. **23_projector_corner_drag.png**: dragging BR shows `X 1205 Y 1000` on the projector itself, in projector pixels. That's my CamSchnappr crosshair habit, except it's on the wall where I'm looking, not on the operator screen. Good.
4. **02_advanced**: the readout line "S1 · TL x 115 y 86 px ↔ 1 px · Shift 10 px". I know my nudge size. Good.
5. Box. I'd draw the box top with **Draw shape**, because it's a skewed face. Then troubleshooting.md: "A drawn shape's content fills its bounding box and is not warped. Use a Rectangle for a wall seen at an angle." So box faces have to be quads. Kantan has bilinear on quads too, so fine, but that's a trap a less stubborn person walks into.
6. CLI version: `exec show.ron "points 1 0.05 0.05 0.95 0.05 0.95 0.95 0.05 0.95"` replies `ok surface 1` in 0.1 s. Same as round 1. Still what I'd send from a sensor CHOP.
7. Walking the room: the guides only help if I can drive corners while standing at the wall. Today that means a laptop on my arm, or `send corner …` from a phone SSH app. No tablet remote. The cue plan mentions a phone remote, but for GO, not calibration.

Outcome: done. Guides are the best thing in this update for on-site work. Live latency not tested.

### Task 2: trompe-l'œil "window" on the wall, masked object in front (about 7 min)

8. I read 08-trompe-loeil.md first, because I read docs before UI. It says the feature is **not in the app yet**. I nearly skipped the task. Then `exec help` lists `source <surface> … scene <scene>`, `viewer`, `size`, `scene depth|punch|light`, `role mask|content`. The binary disagrees with the manual. I believe the binary.
9. One atomic call:
   `exec show.ron "points 1 …" "source 1 scene window" "size 1 3 2" "viewer 1 4 1.6" "add-surface 1 polygon 0.4 0.55 0.6 0.55 0.62 0.95 0.38 0.95 Plant" "role 2 mask" "scene 1 depth 0.7"`
   It replies `ok` six times and saves. The mask reply explains itself: "ok surface 2 (a mask: pure black over every content surface of its projector)". Nice.
10. Out of range: `viewer 1 50 1.6` gives "viewer distance (m) must be between 0.3 and 30, got 50; nothing was saved". `scene 1 light 400` is rejected too. Consistent.
11. `render show.ron --out a.png` takes 0.46 s. The PNG shows a framed window, a ringed planet, a moon, stars, and a black trapezoid where my plant is. It looks like what 18_look_scene.png shows in the editor. Real grin.
12. `render --room --out room.png` takes 0.12 s. Projector frustum, wall, window scene. **And a box in front of the wall that I never made**, with my scene light on its front face. 09-3d-practice-room.md: "see them on the walls and a box in a virtual room". So it's a default prop, not my masked object, and it isn't where my plant is. The room previz says light hits an object that doesn't exist, in a place my mask doesn't cover. For checking a mask, that's worse than no room.
13. I want the "view from the viewer" shot as a CI artifact. 21_room_from_viewer.png has it in the editor. `render --help` has `--room` and `--room-size` but no camera or viewer option. Round-1 #13 is still open.
14. 21_room_from_viewer.png: the button top left says **Free view** while I'm in the viewer view. Is that the mode I'm in or the mode I'd switch to? Had to work it out from the hint line.
15. 18_look_scene.png: the Look panel is now Source, Scene, Depth, Punch, Light, Speed, Colours, a Viewer diagram, Wall size, Distance, Eye height, Left/right, Brightness, React. It scrolls. That's "simple" mode.

Outcome: done, mostly by CLI, in 7 minutes. The illusion renders. The room previz of the mask is misleading.

### Task 3: show day: lock, blackout, recovery (about 8 min)

16. 10-show-day.md. **Show** view (key 3): locked, "Hold to unlock" ring, running time, LIVE / MISSING thumbnails (10_show_locked.png). The socket refuses changes while locked with `refused: show is locked`, but blackout and reads still work. That's the show lock I sketched in round 1. Good.
17. Blackout: B, ⌘B, works from the projector window, red line across the top, never saved, Undo doesn't touch it (11_blackout.png). Good. **No fade.** Blackout is a hard cut.
18. Recovery: autosave every 30 s to `show.ron.autosave`, `show.backups/` with 30 timestamped copies, "Restore your work from 21:07?" bar. **Revert calibration…** per projector from a backup, matched by surface id, one undo step (13_output_popover.png). This is my "snapshot restore preshow" idea, done properly. Delight.
19. Missing display: amber chip "EPSON PJ · Missing", a bar with **Choose display**, "1 warning" (13_output_popover.png). The guide says it re-detects and goes fullscreen again within about 10 s. Not tested.
20. Now my actual deployment: TD box plus a watchdog plus `lumencast-cli run show.ron --no-stdin`. Guide 11: the player "has no Show lock". `run --help`: no `--log-file`, no `--start-blacked-out`, no fade. After a crash: "Lumencast always starts with the light on." If my watchdog restarts it mid-show, the audience gets a full-brightness test card or whatever's in the file. I wanted it to come up black and fade in.
21. **Critical incident.** I typed `send status` once, expecting "connection refused" like round 1. Something was already listening on 127.0.0.1:7878 (an editor was open on this machine). I got two lines: "error: no answer in time (is the window busy or minimised?)" and "error: the player rejected the command", exit 1. A timeout isn't a rejection. My watchdog greps exit codes and stderr. Here "hung", "busy" and "said no" look the same. I stopped there; I'm not poking someone else's editor.

Outcome: the editor show-day story is solid on paper. The headless player I'd actually ship is barely changed.

Time used: about 25 of 30 minutes.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | 01_default, Source tabs | No Spout/Syphon/NDI tab. Still. | selection (missing) | defeated | 5 | No. README says **Later**. |
| 2 | 08-trompe-loeil.md vs `exec help` | The guide says not in the app; the binary has it | information | annoyed | 4 | Yes, trusted `help` |
| 3 | 11-command-line.md help block | Calls itself the program's own help, but it's missing 6 commands | information | anxious (protocol stability) | 3 | Yes, `help` is the truth again |
| 4 | troubleshooting.md, drawn shapes | Polygon content isn't warped; box faces need quads | understanding | unsure | 2 | Yes |
| 5 | `render --room` | A phantom default box takes my scene light, unrelated to my mask | understanding | annoyed | 3 | No |
| 6 | `render --help` | No viewer or camera angle for the room render | use | neutral | 2 | No |
| 7 | 21_room_from_viewer, "Free view" button | Can't tell the current view from the button label | information | unsure | 2 | Yes, via the hint line |
| 8 | `exec get-project`, `exec "batch …"` | Read-back and batch exist only on a live socket, not in `exec` | coordination | annoyed | 3 | No, for headless CI |
| 9 | `send status` with something busy on 7878 | "no answer in time" plus "the player rejected the command", both exit 1 | understanding | anxious | 4 | No |
| 10 | `run --help` / 10-show-day.md | No log file, starts light on after a crash, no fade, no lock in the player | information | anxious | 4 | No |
| 11 | 02_advanced bottom bar | The guide says the control address shows here; I don't see it | information | unsure | 2 | Found it in the docs instead |
| 12 | `corner S2 0 0.1 0.1` on a polygon mask | Accepted, though help says corner is for quads | use | neutral | 1 | Not an issue for me, just loose |

- **Most confusing moment:** #2. I sat with the trompe-l'œil page saying "not in the app yet" while the binary rendered a window into space in half a second. The software got ahead of its own manual. For a protocol I'm supposed to build on, that's the smell from round 1, only stronger.
- **Best moment:** #18. **Revert calibration…** per projector from timestamped backups, matched by surface id, undoable. Then the 0.46 s headless render of the window plus mask.
- **Undo / fear:** never feared losing work. I did fear a watchdog restart coming up full brightness (#10).
- **Lag:** not tested live. Renders are fast.
- **Mode confusion:** #7, plus "lock" means two things: a per-surface `lock` that blocks mouse drags but not scripts, and the Show lock. Fine for me, odd naming.
- **Abandonment point:** none inside the three tasks. For my own production job, the same point as round 1: there's no way to get my pixels in.

---

## 4. New problems this update introduced

1. **Docs drift is worse, not better.** Feature pages lag the binary (08, 05). The "this is the program's own help" block is stale. The validate example shows the old shared ids that were just fixed.
2. **The "same language everywhere" claim isn't true.** `get-project`, `batch`, `snapshot` and `displays json` live only on the live socket. `exec` doesn't know them. My CI is `exec` plus `render`.
3. **Error semantics on `send`.** A timeout is printed as a rejection, and both exit 1 (#9).
4. **Room previz has a default box** that interacts with scenes and masks but isn't the user's object (#5). New features, old room.
5. **Simple mode is getting long.** The Scene Look panel scrolls (18_look_scene.png). Camera, react, scene and viewer controls all landed in the same column.
6. **Editor and player diverge.** Guides, Show lock and the hot-plug behaviour are documented for the editor. The player, the thing I'd run headless, gets none of it.
7. **Effort went to content generators** (five scene presets, camera react), not to the endpoint. For me that's the wrong direction, even though the generators are well made.

---

## 5. Targeted competitor check

What matters most to me is still texture input. One check against MadMapper, the thing I'd keep using as the output mapper:

- MadMapper's feature page lists "Spout-Syphon send / receive" and "NDI send / receive", under sharing textures "with other graphic applications". https://madmapper.com/madmapper/features
- Derivative has a community tutorial for exactly my pipe, TD into MadMapper over Syphon/Spout. https://derivative.ca/community-post/tutorial/projection-mapping-touchdesigner-madmapper/75147
- The same features page lists "Built-in Grids and Test Pattern" and a preview system. It does **not** say it draws selection crosshairs or pixel readouts on the projector output while editing. So Lumencast's projector guides may be ahead there. Unverified, I didn't run MadMapper this round.

Bottom line: MadMapper shows my content today. Lumencast has the better geometry scripting and maybe better on-wall guides, and still shows nothing of mine.

---

## 6. Peak–end retrospective and message to a friend

The peak was Revert calibration plus the fast scene render. The end was the `send` timeout reported as a rejection, then reading that the player starts light-on after a crash. It ended on "nice editor, the headless side didn't move". In a week I'll remember: "Grew up a lot, made its own screensavers fancier, still can't take a texture."

Studio Slack:

> checked Lumencast again. big jump: P/S ids fixed, out-of-range values get rejected instead of clamped, validate --strict, and the projector guides (crosshair + pixel readout on the wall itself) are legit. trompe-l'oeil window scene renders headless in half a second. but still NO spout/ndi/osc, it's literally on the "Later" list, and the CLI player still has no log file and comes up light-on after a crash. still a bookmark, not a tool.

---

## 7. Pay / switch / recommend

- **Use next week?** Same as before: a CI check that renders our mapping files. Now I'd also use it to show a client a quick trompe-l'œil sketch with `render`. Not on a job.
- **Pay?** It's free. I'd still rather contribute a Spout input than pay. What changed: the source abstraction now has four kinds (pattern, image, camera, scene), so a fifth, "stream", looks like a clean PR. I'd ask the maintainers if they'd merge it.
- **Switch?** No. Same single flip: Spout (Win) / Syphon (mac) / NDI per surface, the stream name settable over the socket.
- **Recommend:** **6/10**, up from 5. Still a detractor. The fixes are real but they aren't the ones that move me.

What changed in my answer: from "nice CLI, can't take input, no show-day story" to "nice CLI, good editor show-day story, still can't take input, player still bare".

---

## 8. Rubric scores

| Dimension | R1 | R2 | Cited evidence (R2) |
|---|---|---|---|
| First impression (locked) | 3 | **4** | Section 1: ids on everything, BLACKOUT, "All good", no "4 fps" scare. No Stream tab. |
| Clarity | 3 | **4** | P/S ids and the "'S1' is not a valid projector id" error (scorecard #5). Self-explaining mask reply (step 9). Docked for docs contradicting the binary (#2, #3) and "Free view" (#7). |
| Learnability (initial) | 3 | **4** | Tasks 1–3 done in ~25 min, task 2 in one atomic `exec` (step 9). One real stall from the trompe-l'œil page (#2). My own production task still can't be done (#1). |
| Efficiency / power | 2 | **2** | Still can't do the 2-minute Kantan job, TOP on a surface (#1). Geometry scripting is still better than anything I found documented for MadMapper (step 6). |
| Sense of control and safety | 4 | **4** | Rejects bad values, atomic `exec` (step 10), backups and Revert calibration (step 18). Docked for the timeout-as-rejection (#9) and light-on restart (#10). |
| Feedback and responsiveness | 3 | **4** | 0.46 s scene render, 0.12 s room render (steps 11–12), pixel readout on the projector (step 3). Live latency still not tested. |
| Delight / expressiveness | 3 | **3** | A grin at the window render and at Revert calibration (steps 11, 18), cancelled by "it's still only its own content" (#1). |
| Trust / show-readiness | 2 | **3** | Editor: Show lock, socket refusals when locked, recovery bar (steps 16–18). Player: no log file, no lock, light-on restart (step 20). With a backup plan. |
| Results worth effort | 3 | **3** | Low effort, nice result, but a result I can't sell: a canned planet, not my content. |
| Likelihood to recommend | 5 | **6** | Section 6 message: "still a bookmark, not a tool". |

---

## 9. Top 5 changes now (ranked)

1. **Spout / Syphon / NDI as a fifth Source kind ("Stream"), with crop rect.**
   *Why:* the abandonment point in both rounds (#1). MadMapper does it today (section 5). The source tabs show there's a slot for it.
   *Fixed when:* `source S1 stream spout TDSyphonSpoutOut` works in `exec` and over the socket, and my TD noise TOP appears warped at full rate. A 4K source cropped into 12 surfaces holds 60 fps.
2. **A real unattended player.** `run --log-file`, `--start-blacked-out` with `--fade-in 2s`, the same display re-detect as the editor, documented exit codes, and a distinct `send` exit code for timeout vs refused vs error.
   *Why:* #9, #10, step 20. My watchdog restarts the player, not the editor.
   *Fixed when:* I kill -9 the player mid-show, the watchdog restarts it, it comes up black and fades in, and the log file shows the restart and the display it bound to. `send` to a hung player exits with a different code than a refused command.
3. **OSC in for the command language.** Fold it into the UDP sensor bus already planned (INTERACTIVE_SPACE.md, port 9100): `/lumencast/S2/corner 1 0.86 0.08`, fire-and-forget, plus OSCQuery.
   *Why:* scorecard #2, still on "Later". The bus is being built anyway.
   *Fixed when:* an OSC Out CHOP moves a corner live at 60 Hz with no bridge, and OSCQuery Browser lists the surfaces.
4. **One command language, really one.** `get-project`, `batch`, `snapshot` in `exec`. A `get-project --json1` single-line form on the socket. `subscribe` for editor-side changes. Room render with `--from-viewer S1` or a camera position.
   *Why:* #6, #8, scorecard #3.
   *Fixed when:* `exec show.ron get-project | jq` works in CI, and dragging a corner in the editor pushes a line to my TCP/IP DAT.
5. **Generate the docs from the binary and check them in CI.** That covers the help block, the validate example, feature status marks (08 says "not in the app"), and Scene in 05-looks. Also make the room's default box optional, or let the user place their own objects.
   *Why:* #2, #3, #5. The watch item from round 1 got worse.
   *Fixed when:* a CI step diffs `exec x help` against the guide and fails on mismatch, and no guide page marks a shipped feature as "Coming".

---

## 10. Plan feedback (in progress, not shipped)

- **Sensor bus (UDP 9100, JSON and OSC):** good. Let it accept the full command language too, so I open one OSC port for geometry, cues and blackout, not two protocols.
- **"External tools: MediaPipe, TouchDesigner … can send people":** yes, that's how I'd use it. Version the `people` schema now (`hello` with a protocol number), and say room metres plus the axis convention in the message. Otherwise every TD integration breaks on the first change.
- **Scan import + PnP from 6–12 dots with per-dot error:** that's CamSchnappr without the .toe. "Straight up magic" only if the solve lands in a text file (`space.ron` is fine) and the per-dot error is readable from the CLI. Avoiding the Moreno–Taubin method is smart.
- **Head-coupled Scene with ~80 ms prediction:** show measured end-to-end latency in Advanced, otherwise I can't tell prediction from lag.
- **Cue list (Space = GO, crossfades, MIDI/phone remote):** cues must fire over the socket and OSC (`go`, `cue 3`), crossfades must run in the headless player, and Blackout should get an optional fade. A phone remote should also nudge corners. Walking the wall with a phone beats a laptop on my arm.

---

## 11. Deal-breakers left today

1. **No texture input (Spout / Syphon / NDI).** Unchanged. It can't show anything I make. Ends it for production on its own.
2. **No OSC.** Unchanged. A bridge on every job.
3. **Headless player isn't unattended-ready.** No log file, no blacked-out start, light-on after a crash, no fade, ambiguous `send` errors. The editor got the show-day love; the player didn't.
4. **On watch, now closer to a deal-breaker:** docs contradicting the binary. If the guide can't keep up with a scene preset, I don't trust it to warn me when the protocol changes.

Not tested, not guessing: live drag latency, guides on a real projector, GPU contention with TD fullscreen on the same card, hot-plug on real hardware, Windows and Linux builds.
