# Kenji Watanabe reviews Lumencast (v0.1.0)

Persona letter (e): competitors reviewed first, then Lumencast.

---

## 1. Persona card

Kenji Watanabe, 35. Technical director at a small experiential studio. I build sensor-driven installs for brands and festivals: MediaPipe or an Orbbec/ZED depth camera feeds TouchDesigner, TouchDesigner makes the pixels, and something maps them onto the set. Today that "something" is Kantan Mapper for quick jobs, CamSchnappr plus a 3D model for accurate ones, and sometimes MadMapper fed over Spout. Windows towers, one RTX card per machine, OSC everywhere, a Python watchdog on every box. TD Commercial is $600 a seat and I don't care about licence cost, I care about my time and about the 40 minutes of calibration I get before doors. Clients must never see a node network. Habits: I read the protocol before the UI, I `nc` into anything with a port, and I diff project files in git. I don't know or care who made this. Things I've been burned by: Kantan freeforms that won't close after the 20th shape (save, restart, reload, repeat [S36]), masks vanishing [S39], and TD perform windows freezing when another app grabs focus, which was "show breakingly stressful" [S43]. Time budget: 30 minutes. If I can't get my own texture onto a surface in that time, I'm out.

Job to be done, my words: "Keep the logic in TD and give me a dumb, solid mapping endpoint I can drive over a socket and auto-start on a headless box."

---

## 2. Competitors first (as the protocol order requires)

### TouchDesigner + Kantan Mapper
- **First 10 minutes:** drag `kantanMapper` from the Palette, pulse "Open Kantan Window", hit Create Quad, drag a TOP onto the shape's Texture field. My own generative TOP is on the wall in under 2 minutes because it lives in the same process. Quads have Bezier/Linear and Perspective/Bilinear options, plus gridwarp and softedge. https://docs.derivative.ca/Palette:kantanMapper
- **What I love:** zero texture plumbing. Anything I compute is already a texture.
- **What I hate:** it's "a bit quick and dirty", in Derivative's own words [S38]. Freeform close bug [S36]. Backspace in a text field deletes shapes [S35]. Changing rows/cols resets the gridwarp (it's on the doc page). The mapping is stored inside the .toe, so it isn't diffable. And it runs in the same process as my heavy sensor network, so one hang kills both. https://forum.derivative.ca/t/kantan-mapper-issues-and-proposals/218454 , https://forum.derivative.ca/t/kantan-mapper-free-form-shape-bug/555822
- **Non-Commercial cap:** 1280 px. Somebody found it after building a 3-projector rig: "Oh wow. Seriously?" [S37] https://forum.derivative.ca/t/bad-image-quality-with-kantan-mapper/8594

### TouchDesigner + CamSchnappr
- **Workflow:** give it a SOP of the object and a Camera COMP, reset projector keystone/zoom, rough-align the model, then pick 6+ points and drag their crosshairs onto the real-world positions (arrow keys = 1 px, Alt = 10 px). OpenCV `calibrateCamera` solves intrinsics and extrinsics, and the result is stored as Table DATs on the camera. https://docs.derivative.ca/Palette:camSchnappr
- **What I love:** it's accurate, and it's a real 3D model, so a rig change is a recalibration rather than a re-render.
- **What I hate:** I need the model first. Picking points is manual, from the operator's chair. Putting a Material SOP in the chain breaks blending. And it's still all inside my .toe.

### MadMapper (as the output mapper fed by Spout)
- **What it does well:** Spout/Syphon/NDI send and receive, OSC in/out with OSCQuery so I can browse parameters, right-click any widget for "Copy OSC address", and a Space Scanner (structured light with a Canon DSLR) plus 3D camera calibration. https://madmapper.com/madmapper/features , https://docs.madmapper.com/madmapper/6/11.-live-performance-and-control/osc-commands-and-channels-list
- **What I hate:** the predefined OSC list covers master, media, outputs and timelines. I found **no documented address for moving surface geometry**, so sensor-driven warping is guesswork. No Linux. Nothing on the feature page about headless or command-line use. It costs €399, and the demo can't save [S25]. MadMapper's developer on AI calibration: "so far AI can't test real life situations" [S20], which I respect.

### Splash (the open-source one I'd also look at for a Linux/Jetson box)
- GPL, Linux-first, runs on Pi 5 and Jetson [S68]. Semi-automatic calibration from a UV-mapped 3D model, and shmdata shared-memory video/mesh input from other software. https://splashmapper.xyz/en/ , https://github.com/paperManu/splash/wiki/Technical_Information , https://flathub.org/ms/apps/xyz.splashmapper.Splash
- **What I hate:** you need a model even for a flat wall. shmdata is a GStreamer world, not Spout/Syphon, so from TD on Windows it's plumbing hell.

**Baseline I carry into Lumencast:** the bar is "a texture from TD reaches a warped surface in under 5 minutes, and I can push geometry from a script."

---

## 3. Locked 10-second first impression of Lumencast

(01_default.png, no clicks yet)

- Gut: "Kantan without the node network, in a generic dark egui skin. Fine. Why does the top right say **4 fps**?"
- Three words: **clean, generic, fragile** (the fps counter did that).
- First click guess: the **Projectors** dropdown "Virtual window on this screen", to find the real display. Then I'd go looking for where a source/texture goes. Nothing in the **Look** panel says "input".
- Survives a real show? **Unsure.**
- First-impression score: **3/5** (locked).

---

## 4. Task walkthrough: think-aloud and confusion log

**Goal (my words):** "Map one quad onto a wall, put my TD output on it, push it to the projector, then set it up so it auto-starts and I can nudge corners from my sensor script." Budget: 30 min.

### 4a. GUI pass (screenshots), about 6 minutes
1. **01_default.** Left column reads Projectors / Surfaces / Look, top to bottom. Good order. The coloured corner handles (red TL, green TR, blue BR, yellow BL) match the test card's corner blocks. That's smart: on the wall I'd know which corner is which. The top hint, "Drag a corner to adjust · drag inside to move · arrows nudge (Shift = more)", is clear.
2. I look for a source. The **Look** dropdown says "Test card". I expect "Spout / Syphon / NDI / Video" in there. The screenshots don't show it open, but the CLI later confirms the list is testcard, solid, plasma, rings, stripes, pulse, grid. **No input.**
3. The **Colours** swatches are cyan and pink, but the test card shows neither. What do the colours do on a test card? Nothing visible.
4. **02_advanced.** Advanced adds Name, resolution presets (720p/1080p/WUXGA/4K), a folded "Points (0..1 of the image)" and a command line at the bottom ("type a command, e.g. pattern 1 plasma"). I like that the console is the same language as the socket. The README promises lens shift and room lighting in Advanced, but I don't see them on this screen.
5. **03_two_projectors.** A freeform "Backdrop arch" with Rings. The rings are masked by the polygon, not stretched to fit it. That's what I want for masks. The points are grey/white here, not colour-coded like the quad corners. Fine for an n-gon.
6. **04_room.** Two projector frusta, sliders for left/right, height, distance, turn, tilt, throw ratio, and "Load 3D model…". This is the CamSchnappr-lite thing I'd otherwise build myself. Then there's a grey **"Room only"** label under the button while the dropdown above still says "Virtual window on this screen". Which is it?
7. **05_pen_tool.** "Keep clicking · click the first point, double-click or Enter to finish · Backspace undoes a point · Esc cancels." This beats Kantan's freeform tool on clarity alone. Whether it closes reliably after 30 shapes: **not tested.**
8. **06_empty_projector.** Projector 2 with no surfaces. The sidebar correctly says "No surfaces yet: draw a rectangle or a shape." But the bottom status bar still says **"Ready. Drag the coloured corners to fit your wall."**, and the top hint still says "Drag a corner to adjust". There are no corners.
9. Where is the control port in the editor? `lumencast-cli mcp --help` says MCP connects to "a running editor or player on 127.0.0.1:7878", so the editor listens on a socket. **Nothing in the editor UI shows that it's listening, or who's connected.**

### 4b. CLI pass (what I actually trust), about 15 minutes
Scratch folder: `/private/tmp/claude-501/-Users-rybosafar-visaguy/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews/kenji/`

10. `lumencast-cli --help`: subcommands displays, new, validate, exec, render, run, send, mcp. The shape is right. **`mcp` isn't in the CLI README.**
11. `displays --json` gives clean JSON with name, x, y, width, height, scale and primary. Scriptable. Good.
12. `new show.ron --projectors 2`, then I cat the file. **RON, human-readable, diffable, with a `format: 2` version field.** I can put it in git. That's a big tick next to a .toe.
13. `validate` shows "projector 1 'Projector 1'… projector 3 'Projector 2'". **Projector 2 has id 3.** Projectors and surfaces share one id counter, so the GUI label "Projector 2" and the scripting id 3 disagree. I *will* send `output 2 …` to the wrong thing at 2 a.m.
14. `exec show.ron help` lists more commands than the README: add-surface, color2, scale, points, output, resolution. **The README command list is already out of date.** For a protocol I'm supposed to build on, that's a smell.
15. `exec show.ron "points 2 0.12 0.18 0.86 0.08 0.91 0.93 0.07 0.85" "pattern 2 grid" "color 2 1 0.5 0"` replies `ok surface 2` three times, then `saved`. Setting all four points in one line is exactly what I'd send from a sensor CHOP.
16. `add-surface 1 polygon 0.3 0.3 0.6 0.25 0.7 0.6 0.4 0.7 0.25 0.5 Arch` gives "added surface 3". It parsed a trailing name after the coordinates without fuss.
17. Error paths. `corner 2 4 …` gives "surface 2 has 4 points (0..3); nothing was saved", rc=1. `speed 2 nan` gives "speed must be a number; nothing was saved". **Atomic: nothing is saved if one command fails.** Delight.
18. **Silent clamping.** `opacity 2 7` replies "ok surface 2" and the file says 1.0. `corner 2 1 1.5 -0.2` is accepted and stored off-image. That's fine for overscan, but there's no warning either way. From a noisy sensor I want "ok (clamped to 1.0)" so I can tell my mapping is out of range.
19. **Critical incident.** `pattern 2 spout`: "unknown pattern 'spout'". `source 2 spout TDSyphonSpoutOut`: "unknown command 'source'". `pattern 2 video clip.mp4`: "unknown pattern 'video'". The README roadmap lists "video files" under Next and says nothing about Spout/Syphon/NDI. **There is no way to get my pixels in.** Minute 14.
20. `output 1 display EPSON PJ` replies "ok projector 1", and `validate` then shows "-> display 'EPSON PJ'". That display isn't connected (`displays` lists only the Retina). **Validate doesn't warn.** The README says the player shows a warning at run time. I want it at validate time, in CI, before the truck.
21. `render show.ron --out a.png --time 2.5` takes 0.08 s wall. `--room` takes 0.05 s. Headless PNGs. **This is the peak.** I can render the output of every commit in CI, and a TD Script DAT can grab a preview without a window. The room render has no camera argument, so I can't choose the angle.
22. `send status` with no player running: "could not talk to a player at 127.0.0.1:7878: Connection refused … (is `lumencast-cli run` running with that --control address?)". That's an error message written by someone who has debugged at 3 a.m.
23. Protocol docs: one command per line, reply, then a lone `.`, with dot-stuffing. Max 4096 bytes, 32 clients, binds 127.0.0.1 unless told otherwise. TD's TCP/IP DAT handles that in ten lines of Python. But the reply to `list`/`status` is human prose. There's **no `get`/JSON read-back on the socket**, though the MCP side has `get_project` returning JSON. My script has to regex English.
24. **No OSC.** Everything else in my rig speaks OSC. A TCP line protocol is fine, but I'd need a bridge.
25. `run` I did not start (it opens windows). So **not tested:** live latency, fullscreen on a real display, hot-plug, behaviour when TD is fullscreen on the same GPU, crash recovery. The CLI has `--no-stdin` and `--watch`, but no `--log-file`, no `--restart-on-crash`, no "open blacked out" flag.
26. `mcp --project` tools/list returns 17 tools (set_points, set_look, render_snapshot, get_project…). Tidy. I won't use an agent on a client show, but render_snapshot is the right idea.

Time used: about 22 of 30 minutes. **Task outcome:** I mapped and scripted a quad and a polygon, set the output and rendered headless. **"Make it show something" with my content failed.** I abandoned the production task at step 19 and kept poking at the protocol out of professional curiosity.

### Confusion / incident log

| # | Step / element | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | 01_default, top-right "4 fps" | First thing I read was a frame counter showing 4 | information | anxious | 3 | No. Can't tell from a screenshot whether it's real. |
| 2 | 01 Look > Colours (cyan/pink) on Test card | The swatches don't affect anything visible | understanding | unsure | 2 | Guessed they apply to other patterns |
| 3 | 04_room, grey "Room only" label vs dropdown "Virtual window on this screen" | Two contradicting output states on one panel | understanding | annoyed | 3 | No |
| 4 | 06_empty, status bar "Drag the coloured corners…" with zero surfaces | Stale hint | information | annoyed | 2 | Yes, the sidebar text is right |
| 5 | Editor: no sign of the socket on 7878 | Didn't know the editor listens until I read `mcp --help` | information | unsure | 3 | Yes, via the CLI help |
| 6 | `validate`: "projector 3 'Projector 2'" | The GUI name and the scripting id disagree | design | annoyed | 4 | Workaround: always `list` first |
| 7 | CLI README vs `exec help` | The README is missing 6 commands and the `mcp` subcommand | information | anxious (protocol stability) | 3 | Yes, `help` is the truth |
| 8 | `opacity 2 7`: "ok" | Clamped silently | use | unsure | 2 | Saw it in the file |
| 9 | `output 1 display EPSON PJ` + `validate` | No warning for a missing display | information | anxious | 3 | No |
| 10 | **`pattern 2 spout` / `source` / `video`** | No texture input of any kind | selection (feature missing) | **defeated** | **5** | **No: abandonment point** |
| 11 | Socket `list`/`status` | Human prose only, no JSON get | coordination | annoyed | 3 | Could use MCP get_project, but that's a different transport |
| 12 | No OSC | Have to build a TCP bridge | coordination | annoyed | 3 | Doable in TD |
| 13 | `render --room` | No camera position option | use | neutral | 1 | No |

- **Most confusing moment (critical incident):** #10. The Look dropdown says "Test card", and `exec help` lists seven generator patterns and nothing else. I typed `pattern 2 spout`, then `source …`, and got "unknown pattern 'spout'; nothing was saved". I expected a Spout/Syphon/NDI receiver in the source list, because MadMapper, VPT and even phone mappers have it. The tool can only show its own screensavers.
- **Best moment (delight peak):** #21. `render … --out a.png` in 0.08 s with no window, together with the atomic `exec` ("nothing was saved"). I can CI-test a mapping file.
- **Undo / fear:** editor Undo/Redo are in the toolbar (greyed correctly on 01, active on 03). `exec` is all-or-nothing. I never feared losing work on the CLI. I *did* fear sending to the wrong projector id (#6).
- **Lag:** not tested live. The renders were instant.
- **Mode confusion:** #3 (which output is active), and Adjust / Rectangle / Draw shape is a modal tool row. That one's fine, the hint line changes per mode (05).
- **Abandonment point:** step 19. No texture input means it can't be my output mapper. That's on my abandon list from before I opened it.

---

## 5. Competitors vs Lumencast, side by side

- **vs Kantan:** Lumencast is *better* at drawing (clearer freeform hints, colour-coded corners matching the test card), file format (RON vs buried in .toe), process isolation (a separate player, so a TD hang doesn't kill the output, in theory) and scripting geometry (Kantan has no socket). It's *worse* at the only thing that matters: Kantan takes any TOP as a texture, and Lumencast takes nothing.
- **vs CamSchnappr:** the 3D room with throw ratio, tilt and "Load 3D model…" is a faster previs, but I saw no point-pick solve. The "Projector 2 in the room" sliders are manual placement, not calibration. CamSchnappr still wins on accuracy.
- **vs MadMapper:** MadMapper has Spout/Syphon/NDI and OSC/OSCQuery, but its documented OSC list doesn't cover surface geometry. Lumencast's `corner`/`points` over TCP is **more** scriptable for geometry than what I found documented for MadMapper. But MadMapper can actually show my content.
- **vs Splash:** both GPL and both aimed at Linux. Splash has real input (shmdata) and model-based calibration. Lumencast is far friendlier for a flat wall and has a much nicer CLI.
- **What I'd lose by switching:** TOP-as-texture (everything), OSC muscle memory, CamSchnappr accuracy. **Gain big enough?** No. Only for "client asked for a generic pattern on a wall and nothing else", and I don't get those jobs.

---

## 6. Peak–end retrospective and message to a friend

Ended on a failure (no input), softened by the protocol poking afterwards. In a week I'll remember: "Nice CLI and file format, can't take a texture."

Message I'd send in the studio Slack:

> tried Lumencast, the free Rust mapper. CLI is genuinely good: RON project files you can diff, `exec` is atomic, headless `render` to PNG in like 80 ms, plain TCP line protocol you can nc. but there is NO spout/syphon/ndi in, so it can't show anything from TD, only 7 built-in patterns. bookmark it, don't use it yet.

---

## 7. Would I pay / switch / recommend?

- **Use next week?** Only to prototype a CI check that renders our mapping files. Not on a job.
- **Pay?** It's free. Would I pay $100–200 for a supported build? Only after Spout/NDI in and a watchdog. More realistically, I'd **contribute a Spout/Syphon input PR** if the maintainers say they want it and the source abstraction is clean. That's the deal I'd make.
- **Switch?** No. **Single change that flips it:** a texture-sharing input (Spout on Windows, Syphon on macOS, NDI everywhere) selectable per surface, with the stream name settable over the socket.
- **Recommend:** **5/10.** Detractor for now. The bones are better than Kantan's, but it has no input.

---

## 8. Rubric scores

| Dimension | Score | Cited evidence |
|---|---|---|
| First impression (locked) | 3 | Step 3: clean but generic, "4 fps" worry (#1) |
| Clarity | 3 | CLI errors excellent (#17, #22). UI contradictions "Room only" vs dropdown (#3), stale status bar (#4), id mismatch (#6) |
| Learnability (initial) | 3 | Scripted quad+polygon in minutes (#15, #16), but the real task (my content) couldn't be finished (#10) |
| Efficiency / power | 2 | Can't do what Kantan does in 2 minutes (TOP on a surface) (#10). Faster than Kantan only for scripted geometry (#15) |
| Sense of control and safety | 4 | Atomic exec, "nothing was saved" (#17), Undo in toolbar (03). Docked for silent clamping (#8) and no missing-display warning (#9) |
| Feedback and responsiveness | 3 | Instant headless renders (#21). Live player not tested (#25). "4 fps" label unexplained (#1) |
| Delight / expressiveness | 3 | Real grin at render + protocol (#21, #23), cancelled out by 7 canned patterns and no input (#10) |
| Trust / show-readiness | 2 | No watchdog/log-file/restart flags (#25), docs already drifting (#7), hot-plug untested |
| Results worth effort | 3 | Low effort, low result: a mapped grid pattern I'd never ship |
| Likelihood to recommend | 5 | Detractor: "bookmark it, don't use it yet" (section 6) |

---

## 9. How I would want it to look and work

### Positioning
Stop trying to be a content tool. **Be the best output endpoint for TD, Notch, Unreal and Processing.** Generators are for test cards. Surface sources should be *streams*.

### Layout and hierarchy
- **Left column, top to bottom:** **Inputs** (new, first) → Projectors → Surfaces → Look. Inputs lists the Spout/Syphon/NDI senders found on the machine and network, each with a live thumbnail, resolution, fps and a "last frame 12 ms ago" age. A dead stream turns red.
- **Look → "Source" dropdown** grouped as: *Streams* (Spout/Syphon/NDI names), *Files* (later), *Generators* (test card, plasma…). Each surface gets a crop rect into the source (Kantan's Texture Editor equivalent), so one 4K TD texture can feed 12 surfaces.
- **Show IDs everywhere.** "Projector 2 · id 3" in the tab, and "#2" before every surface name. Better: make `output P2 …` accept the name, or give projectors their own counter.
- **Bottom bar, Advanced:** control-port status, `● listening 127.0.0.1:7878 · 2 clients (TouchDesigner 10.0.0.4, nc)`, plus a collapsible **command log** showing the last 50 commands received with source and reply. When my sensor script goes nuts, I see it here.
- **Top-right:** replace the bare "4 fps" with `output 60.0 fps · GPU 3.1 ms`, per projector, and turn it amber below the display refresh rate.

### Simple vs Advanced
- Simple: Inputs (auto-picked first stream), one projector, rectangle/shape, corners, Blackout.
- Advanced: crop rect, per-point numbers (already there), lens shift, room camera, console, command log, OSC settings, "show lock".

### Wording
- "Virtual window on this screen" → "Preview window". "Room only" → "3D room only (no window)", and show it *in the dropdown*, not as a second grey label (#3).
- Status bar has to follow state: "No surfaces on Projector 2. Press Rectangle or Draw shape." (#4).
- Clamp replies: `ok surface 2 (opacity clamped 7 → 1)`.

### States
- **Empty:** inputs panel says "No Spout/Syphon/NDI senders found. Start TouchDesigner's Syphon Spout Out TOP or NDI Out TOP." with a link.
- **Loading / stream lost:** the surface keeps its last frame (configurable: last frame / black / test card) and a red badge appears in the editor. The *projector* never shows an error dialog.
- **Error:** errors go to the log and the editor only, never to the output window.
- **Live:** a big red "LIVE" pill on any projector that's on a real display and not blacked out.

### Show-day safety
- **Show lock** (Advanced): locks geometry edits from the GUI. Socket geometry commands are allowed or denied per setting. Blackout stays allowed.
- `run --log-file`, `--restart-on-crash` (or a documented exit code contract for my watchdog), `--start-blacked-out`, `--fade-in 2s`.
- `validate --strict` fails if a `Display(name)` target isn't connected (#9). I'd run it in CI and on boot.
- Calibration snapshots: `snapshot save preshow`, `snapshot restore preshow`. The file is RON, so this is cheap.

### Protocol
- `get <id>` / `get project` returning **one-line JSON** on the socket, same schema as MCP `get_project` (#11).
- **OSC in** with addresses mirroring the text language, `/lumencast/surface/2/corner/1 0.86 0.08`, plus OSCQuery so TD and Chataigne can browse it. A fire-and-forget UDP path for 60 Hz sensor data, no reply.
- A `subscribe` command that pushes changes (someone dragged a corner in the editor) back to TD.
- A versioned protocol: `hello` → `lumencast 0.1 protocol 1`. Keep the README generated from `help` so it can't drift (#7).

### Onboarding
For me: a "Drive it from TouchDesigner" page with a .tox that wraps the socket (TCP/IP DAT + Script), plus a Spout/Syphon out → Lumencast in example. Five minutes from download to my noise TOP on a quad, or I'm gone.

### Rough wireframe of my ideal main screen (Advanced)

```
+----------------------------------------------------------------------------------------------+
| New Open Save | Undo Redo | [Map] [3D room] | Advanced ☑ | SHOW LOCK ○ |  P1 LIVE 60fps  P2 ▪ preview 60fps |
+---------------------------+------------------------------------------------------------------+
| INPUTS                    |  Drag a corner · arrows nudge · Shift ×10                        |
|  ● TD_main  3840x2160 60  | +--------------------------------------------------------------+ |
|    [thumb] age 9 ms       | |                                                              | |
|  ● TD_floor 1920x1080 60  | |   R●-----------------------------●G                          | |
|  ○ NDI CAM-2   (no frames)| |    |  [TD_main crop 0,0-0.5,0.5] |                           | |
+---------------------------+ |   Y●-----------------------------●B     #3 Arch (mask)       | |
| PROJECTORS                | |                                                              | |
|  [P1 · id1 ▸ EPSON PJ ✓]  | +--------------------------------------------------------------+ |
|  [P2 · id3 ▸ Preview  ]   |                                                                  |
|  Blackout   Fade 2s       |                                                                  |
+---------------------------+                                                                  |
| SURFACES (P1)             |                                                                  |
|  #2 Wall      quad   ☑    |                                                                  |
|  #3 Arch      shape  ☑    |                                                                  |
+---------------------------+                                                                  |
| LOOK  #2 Wall             |                                                                  |
|  Source [Stream: TD_main▾]|                                                                  |
|  Crop  x0 0 y0 0 x1 .5 y1 .5                                                                 |
|  On loss [hold last ▾]    |                                                                  |
|  Points TL .12 .18 ...    |                                                                  |
+---------------------------+------------------------------------------------------------------+
| ● 127.0.0.1:7878  OSC :9000  2 clients | > corner 2 1 0.86 0.08  ok | > opacity 2 7  ok (clamped) |
+----------------------------------------------------------------------------------------------+
```

---

## 10. Top 7 changes, ranked by impact for me

1. **Spout (Win) / Syphon (mac) / NDI input as a surface source, with crop rect.**
   *Why:* abandonment point #10. Kantan does this in 2 minutes.
   *Fixed when:* `source 2 spout TDSyphonSpoutOut` works over the socket and my TD noise TOP appears warped on the quad at full rate. A 4K source fed to 12 surfaces holds 60 fps.
2. **OSC input (UDP, no reply) + OSCQuery, mirroring the text commands.**
   *Why:* #12. My whole rig is OSC, and 60 Hz sensor data shouldn't need a TCP round trip per frame.
   *Fixed when:* an OSC Out CHOP in TD moves `/surface/2/corner/1` live without a bridge script, and OSCQuery Browser lists the surfaces.
3. **Machine-readable read-back on the socket (`get … ` → JSON) and change subscription.**
   *Why:* #11. I don't want to regex "projector 3 'Projector 2' 1920x1080 -> virtual window".
   *Fixed when:* `get project` returns the same JSON as MCP `get_project`, and dragging a corner in the editor pushes a line to subscribed clients.
4. **Unattended run flags: `--log-file`, `--start-blacked-out`, `--fade-in`, a documented exit-code contract, and the player surviving display unplug/replug.**
   *Why:* #25, plus my watchdog habit [S42]. Hot-plug is where competitors crash.
   *Fixed when:* I yank the projector HDMI mid-show, plug it back, and the output returns on the right display with a log line saying so. Watchdog restarts land blacked out, then fade.
5. **Fix id confusion: show ids in the GUI, or accept names in commands.**
   *Why:* #6. "Projector 2" is id 3.
   *Fixed when:* the GUI tab reads "P2 · id 3", or `output "Projector 2" virtual` works.
6. **`validate --strict` and clamp warnings.**
   *Why:* #8 and #9. A missing display and out-of-range values both pass silently.
   *Fixed when:* `validate --strict` exits 1 with "display 'EPSON PJ' not connected", and `opacity 2 7` replies "ok (clamped to 1.0)".
7. **Make the editor's socket visible, plus a command log; generate the protocol README from `help`.**
   *Why:* #5 and #7. I found the editor's port by accident, and the README is already missing six commands.
   *Fixed when:* the bottom bar shows listening/clients and the last commands, and the README and `exec help` match in CI.

---

## 11. Deal-breakers that make me abandon it today

1. **No texture-sharing input (Spout/Syphon/NDI).** It can't show anything I make. This alone ends it for production.
2. **No OSC.** It's workable with a bridge, but it's friction on every job.
3. **No unattended story** (log file, restart behaviour, hot-plug proof). I can't hand it to a client who must cold-start it without me.
4. Not a deal-breaker yet but on watch: protocol docs already drifting from the binary (#7). If the protocol changes under me between versions, I'm out for good.

Not tested, and I'm not guessing: GPU contention with TD fullscreen on the same card, live latency, fullscreen behaviour on a real projector, macOS Spaces, Linux/Jetson builds.
