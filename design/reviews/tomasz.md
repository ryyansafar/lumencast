# Tomasz Kowal (AV technician / installer) reviews Lumencast

Order followed: competitors first (Resolume Arena, MadMapper, WATCHOUT 7 docs and forums), then Lumencast. I did not read other reviewers' files or Lumencast source code. I tested no real projector: everything below comes from the six editor screenshots, the two READMEs, and the `lumencast-cli` binary (v0.1.0) run in my scratch folder.

---

## 1. Persona card

Tomasz, 42, freelance AV and video tech. Rental-house jobs, corporate events, seasonal facade shows, and the odd permanent install. Today I run Resolume Arena and MadMapper on Windows towers with Quadro cards and DeckLink. When the projectors can do it I use their own geometry tools (Panasonic Geo Manager). Watchout or disguise when the rider asks for it, a laptop as backup, and a lot of gaffer tape. The client pays for licences, so price matters less to me than seats, offline activation and whether the spare machine will start. Load-in is by day and alignment is only after dark, often alone with a radio, and the client changes content the night before. I need to align several projectors fast, save and back up the calibration, fix one projector without touching the others, and hand over a box that cold-starts without me. My fears: software that won't launch hours before doors ("Show starts in 10hrs and my backup PC is a piece of shit."), projector geometry fighting software warp, a calibration I can't get back after a bump, and Windows updates. "There are no 'take-backs' in mapped systems." I gave this 30 minutes in a hotel room on my MacBook. The question: do I put it on the spare machine for the next job?

---

## 2. Locked 10-second first impression (01_default.png, before any task)

- **Gut:** "OK, a test card is up on a surface, that's the right first thing. But why does it say **4 fps** in the corner?"
- **Three words:** obvious, generic, fragile.
- **First click:** the **"Virtual window on this screen"** dropdown under Projectors, to find my real projector output.
- **Survives a real show?** Unsure. Default-looking widgets. **"Blackout"** reads as a plain label with no button frame and no state. And 4 fps.
- **Score: 3 / 5 (locked).**

---

## 3. Task walkthrough (think-aloud) and confusion log

**Task, adapted to my job:** "Two projectors are hung on a 6 m wall. Get one surface mapped on each, show a test card, send both to the real outputs, blend the overlap, save, and make sure it comes back after a reboot before doors." Budget: 30 minutes.

### Step 1: Install (README)
I see "You need Rust 1.95 or newer" and `cargo run --release -p lumencast-app`. There's no installer and no .exe or .dmg. I'm not a developer. On a rental-house Windows tower, installing a compiler toolchain is a non-starter: IT would kill me, and the spare machine needs the same build. For this review I use the CLI binary that's already built. On a real job I'd stop here.

### Step 2: What displays do I have? (CLI)
`lumencast-cli displays` lists `'Built-in Retina Display' at 0,0 1710x1107 points scale 2 (primary)`. `--json` works too. Good. It's quick and it names the screen. But it shows **points**, not the panel's native pixel resolution. I care about 1920x1200 from the projector, not macOS points. And two identical EPSONs report the same name. How do I tell "EPSON PJ" left from "EPSON PJ" right? The README doesn't say.

### Step 3: New show with 2 projectors
`new gig.ron --projectors 2` printed "wrote gig.ron with 2 projector(s) and 2 surface(s)". `validate` lists `projector 1 'Projector 1'`, surface `2`, `projector 3 'Projector 2'`, surface `4`. Hang on. Projector **2** has ID **3**?

### Step 4: Route projector 1 to a projector that isn't plugged in
`exec gig.ron "output 1 display EPSON PJ"` gives `ok projector 1`, `saved`, exit 0. Then `validate` says **`ok:`** with `-> display 'EPSON PJ'`. That display does not exist on this machine, and nothing warns me. Next I tried quoting a name with a space, the way I would in any shell: `'output 3 display "Panasonic PT-RZ"'`. Result: `ok`, and the saved target is `'"Panasonic PT-RZ"'` **with the quote marks inside the name**. That will never match a real display, and it said ok.

### Step 5: Resolution
`resolution 1 1920 1200` and `resolution 3 1920 1200` both say ok. Fine. In the GUI (02_advanced) the **720p / 1080p / WUXGA / 4K** buttons only appear in **Advanced**. Simple mode never shows me the projector resolution at all.

### Step 6: Show a test card on projector 2
I typed `pattern 3 grid`, because the UI calls it Projector 2 and the list says 3. The reply: `error: ... there is no surface 3; nothing was saved`. Right, `pattern` takes a surface ID, and the IDs share one counter with projectors. Then `pattern 4 grid` worked. The error is honest, and "nothing was saved" is exactly what I want to hear. But it should have said "3 is a projector, its surfaces are: 4".

### Step 7: Align corners
The corners are 0..1 fractions of the image. I tried pixels first, out of habit: `corner 2 0 120 80` came back **ok**, saved, no warning. Then `corner 2 0 -0.2 1.5` also came back ok. Only a wrong corner index (`4`) was rejected. In the GUI, 01_default has nice big coloured corner rings (red TL, green TR, blue BR, yellow BL) that match the test-card corner blocks. That's good for "which corner am I on" when I'm on the radio. 03_two_projectors has a 5-point polygon with all-grey handles: no colour, no numbers, so which one is point 0? Advanced has **"Points (0..1 of the image)"** collapsed at the bottom. No pixel readout, and I can't see the nudge step size ("arrows nudge (Shift = more)": more by how much?).

### Step 8: Look at the output
`render gig.ron --out p1.png` took 0.1 s. Very fast. The keystoned test card looks right. The frame counter at the top left ("000002", and in the GUI shots 000011 / 000025) is the best thing in the app for me: if it stops counting, I know the output froze. At 3x zoom on the warped left edge (p1.png) I see a 1-pixel staircase on the slanted boundary. Same complaint people have about Resolume slices. Not tested on a real projector.

### Step 9: Blend the overlap
There's no blend control anywhere. Not in the screenshots, not in `help` (the command list has no blend, softedge or overlap). The README roadmap says edge blending is "**Next**". Same for **video files**, **mesh warp and masks**. So I can't play the client's content, can't blend two projectors on a 6 m wall, and can't mask. **This is where the task fails: about minute 18.** The 3D room render (room.png and 04_room.png) shows both projector frustums overlapping on the wall, but nothing marks the overlap zone or its width.

### Step 10: Show day: blackout, save, reboot
`exec gig.ron "blackout on 3"` replied `blackout on` (which projector?) and **wrote it into the file**. If I black out projector 2 during setup and save, the show cold-starts black. `run --no-stdin` plus `--control` for an autostart script is good, and `send` gives a clear error when no player is running. But per the CLI README, if the display named in the file isn't connected, the player opens "a normal window plus a warning". At boot the projector is often not awake yet, so my show comes up windowed on the operator screen. I couldn't find out whether it goes fullscreen when the projector appears later. Not tested (I'm not allowed to start `run`). And I didn't find a log file. Only `-v` to stderr.

**Outcome:** I mapped a surface on each projector and got a test card in a PNG preview in about 15 minutes. **Abandoned at blending (minute ~18).** Show-day readiness was not reached: no blend, no video, display routing not verified, install needs a compiler.

### Confusion log

| # | Where (screenshot / element) | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | README, "Install and run" | Needs a Rust toolchain; no installer or binary | information / use | annoyed | 5 | Only because a built CLI was handed to me |
| 2 | All screenshots, top right **"4 fps"** | Unexplained low frame-rate readout on an editor showing a static card | understanding | anxious | 4 | No (may be the headless harness, but as a user I see 4 fps) |
| 3 | 01_default, **"Blackout"** under Projectors | Looks like a label, not a button. No on/off state shown | design | unsure | 4 | No |
| 4 | CLI `validate` ID list | "Projector 2" is ID 3, surfaces are 2 and 4. **`pattern 3 grid` → "there is no surface 3"** | understanding | annoyed | 4 | Yes, by reading `list` again |
| 5 | CLI `output 1 display EPSON PJ` + `validate` | A display that isn't connected is accepted, and validate says "ok" | information | anxious | 5 | No warning at all |
| 6 | CLI `output ... "Panasonic PT-RZ"` | Quote marks saved inside the display name, still "ok" | use | defeated | 4 | Only by reading the .ron file |
| 7 | CLI `corner 2 0 120 80` | Pixel values (and -0.2 / 1.5) silently accepted | use | unsure | 3 | Re-entered 0..1 values |
| 8 | 02_advanced, **720p/1080p/WUXGA/4K** | Resolution hidden in simple mode; presets only, no "match display" | design | annoyed | 3 | Typed `resolution` in CLI |
| 9 | 03_two_projectors, polygon handles | Grey, unnumbered points. No idea which is point 0 when talking to someone on the radio | design | unsure | 2 | No |
| 10 | 06_empty_projector, status bar | Empty projector, but the bottom bar still says "Ready. Drag the coloured corners to fit your wall." Same stale text while drawing in 05_pen_tool | information | unsure | 2 | Ignored it |
| 11 | 06_empty_projector, canvas | Projector 2 with no surface = pure black. On a real wall I'd have no edge to find the throw | design | annoyed | 3 | Would have to add a rectangle just to see the raster |
| 12 | 03 vs 01, Projector tabs | Only one projector's canvas at a time. No side-by-side view of both rasters or the overlap | coordination | annoyed | 3 | No |
| 13 | `help` + README roadmap | No edge blending, no video files, no mesh warp, no masks | selection | defeated | 5 | **Abandoned here** |
| 14 | `blackout on 3` | Reply doesn't say which projector, and the blackout is saved into the show file | information | anxious | 3 | Noticed via `status` |
| 15 | CLI README, `run` target table | Missing display → windowed fallback; hot-plug behaviour unknown | information | anxious | 4 | Not tested |
| 16 | 04_room, **"Room only"** grey text at bottom of panel | No idea whether it's a label, a state, or a button | understanding | unsure | 2 | No |

- **Most confusing moment (critical incident):** #5. I told it to send projector 1 to "EPSON PJ", a display that isn't connected. It said `ok`, saved the file, and `validate` came back **`ok:`** with exit 0. What I expected: a red line saying "display 'EPSON PJ' not found; connected: Built-in Retina Display". That check is the one thing I want from validate before I drive away from a venue.
- **Best moment (delight peak):** `exec` with a typo or bad ID says "**nothing was saved**" and leaves the file alone (the `pattern 4 grid` + `opacity 99` test kept my file intact). Close second: the running frame counter on the test card.
- **Undo / fear:** The editor has Undo/Redo in the top bar. I couldn't test whether it covers projector routing or deletes. In the CLI there's no undo, but the atomic exec makes up for most of that. I was afraid of losing calibration: no autosave, no backups, and no "unsaved" marker or filename anywhere in the top bar. The project being a readable `.ron` text file is good, because I can put it in git and diff a calibration.
- **Lag:** `render` took 0.1 s. The "4 fps" label is the only lag signal, and it's a bad one.
- **Mode confusion:** IDs (projector vs surface), simple vs Advanced hiding resolution, and Adjust / Rectangle / Draw shape tool modes. Those at least are highlighted, and the hint line changes ("Keep clicking · click the first point…").
- **Abandonment point:** #13. No edge blending or video playback means I can't do the job.

---

## 4. Competitors (reviewed before Lumencast)

### Resolume Arena (what I run most)
- First 10 minutes: open Advanced Output, add a screen per output, pick the device, add slices, turn on the test card. Mapping, warping and blending are Arena-only: "Output Transformation… available on Resolume Arena only!" (https://resolume.com/support/en/output-transformation).
- Warping: big **perspective** corners plus smaller **linear/bezier** points you can subdivide. That two-handle thing confuses newbies, but I know it cold. Perspective and bezier don't work on poly slices (same page).
- Blending: you overlap slices by "at least 15%", align with **Output > Show Test Card**, then turn on edge blending per slice. Then you tune **Gamma R/G/B, Power, Luminance**, and **Black Level Compensation** for the grey overlap (https://resolume.com/support/en/edge-blending). That's exactly the toolkit I need on a two-projector wall.
- Saved state: screen setups are presets, stored as `.xml` in `presets/screensetup/`, independent of compositions, copyable Mac↔PC, and there's "Reveal in Finder or Explorer" (https://resolume.com/support/en/advanced-output). I can back those up.
- What I hate: display assignment drifting after a cold boot. "the display selected for each Screen in the advanced output is not always the same after restarting the PC" (https://resolume.com/forum/viewtopic.php?p=74674). People work around it by delaying launch 60 s until Windows sees the projectors. Plus jagged slice edges and €799.

### MadMapper
- Outputs tab (Cmd/Ctrl+5): each output has a **Destination** that shows the physical display's GPU, resolution and refresh rate. There's an exact **Output Size**, **Show Test Pattern**, **Flip** for rear projection, **per-output frame delay**, matrix split for wall controllers, and a Soft Edge Blending section (https://docs.madmapper.com/madmapper/6/6.-outputs). Fullscreen is Cmd+U (https://lab.arts.ac.uk/books/projection-mapping/page/projection-mapping-in-madmapper/revisions/4161). The ARTSLab tutorial's first troubleshooting tip is "make sure… your display is not set to mirror" (https://artslab.unm.edu/wp-content/uploads/MadMapper-Tutorial.pdf). That's honest, practical help.
- Showing the hardware details right next to the output picker is exactly what Lumencast's "Virtual window on this screen" dropdown lacks.
- What I hate: the demo can't save, €399, and startup crashes after OS or driver updates. Their own docs warn that disabling an active output "will immediately close its fullscreen projection". At least they say so.

### WATCHOUT 7
- **Automatic soft edges:** it "detects where displays overlap on the stage and automatically generates soft-edge gradients". There's a gamma slider, a per-display **White Point** to colour-match projectors, and advice of 10–20% overlap ("below 5% are much harder"). It tells you to get warp right before blending (https://docs.dataton.com/watchout-7-new/watchout/displays-and-outputs/edge-blending.html). Lumencast's 3D room already knows where both projectors land. That's the data you'd need for automatic blending, and it does nothing with it.

**Compared to Resolume:** Lumencast is faster at "new file → keystoned test card in a PNG" (one command, 0.1 s) and better for scripting (atomic `exec`, plain TCP `send`, a text show file I can diff). It's slower or impossible at everything I'm paid for: blending, client video, masks, mesh warp, and verified display routing. Switching would lose me Arena presets, muscle memory, DeckLink/Spout inputs, and a crew pool that knows Resolume. The gain today isn't big enough. **Verdict: no. Maybe later as a headless player for small single-projector installs.**

---

## 5. Peak–end retrospective and message to a friend

The peak was the atomic `exec` ("nothing was saved") and the live frame counter. The low point was the end: I went looking for blending, found it on the roadmap under "Next", and closed the laptop. It ended on an abandonment, so what I'll remember in a week is "the free mapper with a nice CLI that can't blend or play video yet".

**To a friend (WhatsApp):**
> Looked at Lumencast, the free open-source mapper. CLI is actually nice for autostart boxes, show file is plain text you can git, test card has a running frame counter so you see a freeze. But no edge blending, no video files yet, you have to compile it with Rust, and it happily says "ok" to a projector name that isn't even plugged in. Not for a gig. Check back in a year.

---

## 6. Pay / switch / recommend

- **Use again next week?** Only to make a quick throw/overlap sketch in the 3D room before a site visit. Not on a job.
- **Pay?** The client pays, so price isn't the issue. I'd happily put a free tool on a spare machine with no activation server. That's a real plus versus HeavyM and MadMapper. But it needs a signed installer, blending and video first.
- **Switch from Resolume?** No. The one change that would flip it for small installs: **edge blending plus video file playback, with display routing that's verified at startup.**
- **Recommend: 3 / 10.** Detractor for show work. Its honest README roadmap kept it off 0.

---

## 7. Rubric scores

| Dimension | Score | Evidence (logged event) |
|---|---|---|
| First impression (locked) | **3** | Step §2: test card visible straight away (good), but "4 fps" and an unclear "Blackout" (log #2, #3) |
| Clarity | **2** | Projector 2 = ID 3 (#4); Blackout state invisible (#3); stale status bar text (#10); "Room only" (#16) |
| Learnability (initial) | **3** | Got a keystoned test card in about 15 min with 2+ stalls (IDs #4, display routing #5/#6) |
| Efficiency / power | **1** | Can't blend, play video, mask or mesh-warp (#13). Resolume does all of it |
| Sense of control and safety | **2** | Atomic exec "nothing was saved" (good), but a missing display, quoted names and out-of-range corners are all silently accepted (#5, #6, #7); blackout gets saved into the file (#14) |
| Feedback / responsiveness | **3** | render in 0.1 s; frame counter shows liveness; but the "4 fps" label (#2) and no live hardware test |
| Delight / expressiveness | **2** | Only built-in patterns to play with. The frame counter was the only smile |
| Trust / show-readiness | **1** | Would not run a paid show: no blend, no video, unverified routing (#5, #13, #15), compile-to-install (#1) |
| Results worth effort | **2** | Installing a toolchain and learning the ID scheme to get a test card I can't blend |
| Likelihood to recommend | **3 / 10** | §6 |

---

## 8. How I would want it to look and work

**Layout and hierarchy**
- The first thing on screen should be an **Outputs strip**: one card per projector with its name, the real display it's on, the **native resolution in pixels**, a status dot (**Connected / Missing / Windowed fallback / Blacked out / Live**) and its own **Test** and **Black** buttons. Always visible, in simple mode too.
- Show **all projector rasters on one canvas**, side by side or overlapping as they hang, with the overlap zone shaded and its width labelled in px and %. Tabs that show one projector at a time (01 vs 03) are wrong for multi-projector work.
- **A per-projector full-raster test card**, independent of surfaces: grid, centre cross, edge markers, projector name and ID burned in, and the running frame counter. An empty projector (06) should show this, not black.

**Wording, labels and IDs**
- Number projectors and surfaces separately and visibly: **P1, P2**; **P1-S1, P2-S1**. The UI label and the command ID must be the same thing. Accept `pattern P2-S1 grid`.
- Show corner/point numbers on the handles. Keep the colour rings and extend them to polygons (number 0..n).
- Show positions in **projector pixels** by default (0..1 as an option), with the nudge step shown: "← → 1 px · Shift 10 px".
- Replace "4 fps" with "Output: 60 fps ✓" per projector, in red only when it drops.

**States**
- **Empty:** projector card says "No surfaces. Showing test card." and the canvas shows the raster card.
- **Error:** "Display 'EPSON PJ' not found. Connected: Built-in Retina Display (2880x1800). Projector 1 will open in a window." Show it in the editor, in `validate` (exit non-zero, or at least `warning:`), and in `run` at startup.
- **Live:** a clear LIVE badge when outputs are fullscreen on real displays. Unsaved changes shown in the title ("gig.ron •").
- **Blackout:** a real toggle button, red when active, per projector and global, with a keyboard shortcut. It's **not saved into the show file** unless I explicitly say so.

**Show-day safety**
- **Lock / Perform mode:** a padlock in the top bar that stops corner drags and deletes. Unlocking takes a deliberate action.
- **Auto-backup** of the calibration on every save (timestamped copies next to the file) and **"Revert to last saved calibration"** per projector, so after a bump I can fix P2 without touching P1.
- **Hot-plug:** if a display appears after start, move the output to it fullscreen automatically and log it.
- **Log file** with timestamps (displays found, fullscreen changes, reloads, errors) that I can hand to the client.
- **Start-up check** (`lumencast-cli check show.ron`) that tests displays, resolutions and GPU, with an exit code for autostart scripts.
- Identical projector models: let me pick a display by connector/port or by position, not only by EDID name.

**Simple vs Advanced**
- Simple: Outputs strip, canvas, surfaces, look, blackout, lock, save. Advanced adds blend curves, black level, lens shift, numeric points and the console. Same positions in both. Resolution is **not** an Advanced-only thing.

**Onboarding**
- A first-run "Connect your projectors" sheet: it detects displays, asks "which one is a projector?", sets the resolution from the display, and flashes the test card on each so I can see which is which on the wall ("Identify" button, like Windows display settings).

**Install**
- Signed installers (.exe/.msi, .dmg, AppImage/.deb) with no Rust needed, and a portable zip for the spare machine.

### Rough wireframe (my ideal main screen)

```
+-----------------------------------------------------------------------------------------+
| gig.ron •  [Save] [Undo] [Redo]   | Map | 3D Room |   [🔒 LOCK]   [■ BLACK ALL]  LIVE ●  |
+-----------------------------------------------------------------------------------------+
| OUTPUTS                                                                                 |
| [P1 Left  | EPSON PJ (DP-1) 1920x1200 | ● Connected 60fps | Test | Black | Identify]     |
| [P2 Right | EPSON PJ (DP-2) 1920x1200 | ▲ MISSING -> window | Test | Black | Identify]   |
+---------------------------+-------------------------------------------------------------+
| SURFACES (P1)             |   +----------------------+ +----------------------+         |
|  P1-S1 Wall left   [eye]  |   | P1 raster            |#| P2 raster            |         |
|  P2-S1 Wall right  [eye]  |   |   (0)--------(1)     |#|     (0)--------(1)   |         |
|  [+ Rect] [+ Shape]       |   |    | surface  |     |#|      | surface  |    |         |
|---------------------------|   |   (3)--------(2)     |#|     (3)--------(2)   |         |
| LOOK                      |   +----------------------+ +----------------------+         |
|  Source: [Video file ▾]   |          overlap 288 px (15%)  [Blend: ON  gamma 2.2]       |
|  [Test card] [Solid]      |   corner 0: x 112 px  y 74 px   nudge 1 px / Shift 10 px    |
+---------------------------+-------------------------------------------------------------+
| LOG 21:04:12 P2 display 'EPSON PJ' (DP-2) not found -> windowed fallback   | backup ✓ 21:03 |
+-----------------------------------------------------------------------------------------+
```

---

## 9. Top 7 changes ranked by impact (for me)

1. **Edge blending for overlapping projectors** (soft edge + gamma + black level).
   - Why: task abandoned at #13. Resolume and WATCHOUT both have it, and WATCHOUT even auto-detects overlap.
   - Fixed when: two projectors overlapping 15% on a wall show no bright band, and I can tune the curve per edge.
2. **Video file playback** (ProRes/HAP/H.264 loop per surface), and ideally Spout/Syphon/NDI in.
   - Why: only built-in patterns exist (`help` lists testcard…grid). Client content is the whole job.
   - Fixed when: I can drag a .mov onto a surface and it loops in sync on both outputs.
3. **Verified display routing**: validate/run/editor warn when a target display is missing; names are parsed correctly; identical models are told apart by port; hot-plug goes fullscreen.
   - Why: #5, #6, #15.
   - Fixed when: `validate` on a show with a missing display prints a warning naming the connected displays and exits non-zero, and plugging the projector in after start moves the window fullscreen.
4. **Installers, no compiler.**
   - Why: #1. A Rust toolchain on a rental tower is a no.
   - Fixed when: I download a signed .exe/.dmg/AppImage and the spare machine runs it offline.
5. **One clear ID scheme** (P1, P1-S1) shared by the UI and the commands, with helpful errors.
   - Why: #4 (`pattern 3` → "no surface 3" while the UI says Projector 2).
   - Fixed when: the label I see on screen is the exact token I type, and a wrong-type ID says what it actually is.
6. **Per-projector raster test card plus an Outputs strip with live status** (connected / fps / blackout / live), and a real Blackout toggle.
   - Why: #2, #3, #11, #12, #14.
   - Fixed when: in one glance at the main screen I can say which projector is on which display, at what resolution, whether it's black, and whether it's live, and an empty projector shows its raster.
7. **Show-day safety kit**: Lock mode, timestamped auto-backups, per-projector "revert calibration", a log file, a `check` command, and pixel coordinates with a visible nudge step.
   - Why: #7 (out-of-range values accepted), #10, no log found, no save indicator.
   - Fixed when: after a bump I restore P2's last calibration in under a minute without touching P1, and I can email the client a timestamped log.

---

## 10. Deal-breakers that make me abandon it today

- No edge blending or overlap handling. The README lists it as "Next".
- No video file playback. Built-in patterns only.
- Install means compiling from source with Rust.
- `validate` says "ok" for a projector display that isn't connected, and saves quoted display names wrong. I can't trust it to tell me the show will come up.
- Unknown hot-plug behaviour at boot (windowed fallback) and no log file to show the client what happened.
- Warped surface edges show a 1-px staircase in the PNG render (not verified on a projector). If that shows on a facade, it's out.
