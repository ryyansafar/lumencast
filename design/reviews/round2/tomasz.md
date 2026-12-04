# Tomasz Kowal (AV technician / installer): Lumencast, round 2

Same rules as last time. Hotel room, MacBook, no real projector, 30 minutes. I used the editor screenshots (01–28, `guides/`, `scenes/`), the user guide in `docs/guide/`, and `lumencast-cli` 0.1.0 in my scratch folder. I didn't read source code and I didn't open the editor. Anything that needs real hardware is marked "not tested".

Persona card, short: 42, freelance AV tech. Resolume Arena and MadMapper on Windows towers, Panasonic Geo Manager, Watchout when the rider asks. I align after dark, often alone on a radio. I'm afraid of a show that won't launch, a calibration I can't get back after a bump, and projector warp fighting software warp. "There are no 'take-backs' in mapped systems." The question is the same as last time: does this go on the spare machine for the next job?

---

## 1. 10-second first impression (01_default.png, locked before re-reading my old verdict)

- **Gut:** "OK, somebody listened. Blackout is a real red button with a B on it. There's a P1 card with 1920×1080 on it, a Saved state, and 'All good'. The 4 fps is gone."
- **Three words:** professional, obvious, generic (less generic than before).
- **First click:** the P1 chip. It says "Preview closed". Is it on the projector or not?
- **Survives a real show?** Unsure. Leaning yes for one projector.
- **Score: 4 / 5 (locked).**

---

## 2. Round-1 scorecard

| # | Round-1 ask | Status | Evidence |
|---|---|---|---|
| 1 | Edge blending (soft edge, gamma, black level) | **Not fixed** | Guide 03 "Several projectors": "Lumencast does not blend the edges of overlapping projectors." It's not even on the "Later" list in the README. 04_room shows two frustums overlapping on the wall with no overlap marked. |
| 2 | Video file playback | **Not fixed** | README: "Later: video playback, Spout / Syphon / NDI". PNG/JPEG images and generated scenes are new, but they're not client content. |
| 3 | Verified display routing | **Partly** (big step) | `exec "output 1 display EPSON PJ"` now prints "ok, but display 'EPSON PJ' is not connected right now". `validate` warns, and `validate --strict` exits 1. Quotes around a name are stripped. In the editor: amber **Missing** chip plus a bar with **Choose display** (07). Identical names get "(left)/(right)" (guide 03). The editor re-reads displays every few seconds. Still open: the warning doesn't list what *is* connected, the player's hot-plug behaviour isn't documented, and two identical projectors are told apart by position, not by port. |
| 4 | Installers, no compiler | **Not fixed** | Guide 01: "There is no installer yet… You build Lumencast from source." The macOS bundle script still needs a build first. |
| 5 | One ID scheme (P1, S1) in UI and commands | **Fixed** | Chips say P1/P2, the list says S1–S4 (01, 03), the CLI uses the same tokens (`pattern S2 grid` works), and the console hint in 02 says "pattern S1 plasma". Small leftover: `pattern P2 grid` says "'P2' is not a valid surface id" and doesn't say that P2 is a projector. |
| 6 | Outputs strip with live status, raster test card, real Blackout | **Fixed** (one gap) | Chips show state words: Preview / Live / Missing / Slow · 41 fps / Blackout (guide 03). **Identify** puts a full-raster card on the output for 5 s (13). BLACKOUT ON turns everything red, with a red line on the window and "Blackout" on the chip (11). Per-projector blackout too. The empty projector shows a ruled raster in the editor (06). Gap: still one projector's canvas at a time (03). |
| 7 | Show-day kit: lock, backups, per-projector revert, log, check, pixel coords | **Partly** (most of it) | Show view with Hold to unlock (10). Autosave every 30 s. 30 timestamped backups. **Revert calibration…** for one projector only, with Undo (13, guide 10). Pixel readout and "↔ 1 px · Shift 10 px" in Advanced (02). Pixel readout on the projector itself (23, 25). Out-of-range values are rejected (`corner 1 0 120 80` → "x must be between -0.5 and 1.5, got 120; nothing was saved"). **Missing: a log file.** Troubleshooting says "send the log" and never says where it is. |
| DB | No edge blending | **Not fixed** | Same as #1. |
| DB | No video playback | **Not fixed** | Same as #2. |
| DB | Compile to install | **Not fixed** | Same as #4. |
| DB | validate "ok" for a missing display, quoted names saved wrong | **Fixed** | Warning on every exec/validate, `--strict`, quotes handled. |
| DB | Hot-plug unknown, no log | **Partly** | Editor: "plugging the projector back in is picked up without restarting" (guide 03, 10 runbook). Player (`run`): still only "a normal window plus a warning". No log path anywhere. |
| DB | 1-px staircase on warped edges | **Fixed in render** (not tested on a projector) | My `render` p1.png has edge pixels with in-between values, e.g. (63,170,188) between black and (89,231,255) on the slanted box-top edge. That's anti-aliased. |

Also fixed from my round-1 log: the "4 fps" label (gone; fps only in Advanced and as a "Slow" state), the stale status text (06 now says "No surfaces yet. Press Rectangle…"), the unnumbered polygon points (03 now shows 1–5), and the unexplained "Room only" (defined in guide 03).

---

## 3. Task walkthrough (think-aloud)

Budget 30 minutes. One projector this time, because that's the task. I also kept an eye on what happens with two.

### Task 1: Map a wall and a box with the projector guides (~12 min)

- 12_first_run: "Where should the light go?" Cards for EPSON PJ 1920×1200 and This screen. That's the "which display is the projector" question answered up front. I'd press Start. Not tested: whether the project then really runs at 1920×1200, because every other shot says 1920×1080.
- 01: corner rings red/green/blue/yellow match the test-card blocks. Hint line: "Drag a coloured corner to fit · drag inside to move · Tab picks a point · arrows nudge". Good.
- **14_projector_guides, 23_projector_corner_drag:** this is the part I care about. On the projector itself I see **TL / TR / BR / BL** labels in the corner colours, a dashed crosshair across the whole raster, and **"X 1205 Y 1000"** in projector pixels next to the corner I'm dragging. On a radio I can say "bring BR down twenty". 25_projector_edge_drag: the edge drag gets the crosshair through the middle and "X 1216 Y 529". Guide 04 says Guide Size Large exists for far walls. Medium is "readable from about 5 m", too small for a facade, so I'd use Large.
- guides/guides_white.png, guides_noise.png: the crosshair stays readable on white and on noise (black-and-white dashes). **Confusion #1:** in all the `guides_*` pictures the readout says "X 1152 Y 972" but the crosshair is around 800,400, and only the TL label is shown. Which number do I believe? Maybe that's just how the test picture was made. I can't tell.
- CLI version of the same job: `new show.ron`, then `points S1 …` for the wall, `add-quad P1 Box front`, `add-quad P1 Box top`, and points for both. All "ok", atomic, saved. `render` gives me the PNG in a blink.
- Two projectors, out of habit: 03 has two chips but one canvas. 04_room shows both frustums crossing on the wall, and nothing marks the overlap. **Confusion #2.** Guide 03 says it plainly: no blending, "Plan each projector to light its own area." **Confusion #3.** For my 6 m wall job that's the end, same as last time. For today's single-wall task I carry on.

### Task 2: Window illusion on the wall, masked object in front (~8 min)

- 18_look_scene: Source → **Scene** → "Window to space". Depth, Punch, Light, Speed, then VIEWER with wall size 3.00 × 1.70 m, distance 4.0, eye height 1.30, offset. It reads back "You stand 4.0 m away, eyes 1.3 m high, offset 0.0 m. The illusion is right from there." Clear.
- Then I open guide 08 to check what to measure. It says: "**Coming before the show.** Depth illusions are planned, not in the app yet." The README says "It is a plan, not a feature yet." But the screenshot has it, and my CLI did it: `source S1 scene window`, `size S1 3 1.7`, `viewer S1 4 1.6` all came back ok and the render shows the planet. **Confusion #4.** If the guide is wrong about this, what else is it wrong about on show day?
- Mask: `add-surface P1 polygon … Speaker`, then `role S4 mask` → "ok surface 4 (a mask: pure black over every content surface of its projector)". The render (p1.png) shows a black notch out of the window, frame included. That's correct. 19 shows a mask hatched in the editor, and guide 04 says it shows dashed on the projector. **Confusion #5:** a hard edge only. There's no grow or feather. A speaker stack always picks up a 1–2 cm halo of spill, and MadMapper has feathering on masks.
- My own slip: I ran the mask command twice and got S5 as a duplicate. `remove 5` → "removed surface 5". Fine.
- `render --room`: the 3D room smears the box faces onto a floor slab and shows the rings twice. 21_room_from_viewer does the same (stripes and rings on planes that aren't my box). **Confusion #6.** I wouldn't show that previs to a client.

### Task 3: Show day: lock, blackout, recovery (~10 min)

- 11_blackout: BLACKOUT ON, a red line on the window, the chip says Blackout, the canvas says BLACKOUT, and the hint "Press B to bring the light back." Guide 10: never saved in the project, Undo doesn't touch it, it always starts with the light on, and ⌘B works even while typing. That's everything I asked for.
- CLI check: `exec gig.ron "blackout on 2"` prints **"blackout on: P2 'Projector 2'"** and **"saved gig.ron"**. Then `status` says "**0 blacked out**" and the file has nothing in it. Correct that it isn't saved. Wrong that it tells me it did something. **Confusion #10.**
- 10_show_locked: SHOW, Locked, Running 00:00:02, thumbnails with "LIVE · EPSON PJ · 1920×1080" and "PREVIEW CLOSED · This screen · 1920×1080", and **Hold to unlock**. Nice and calm. But:
  - **Confusion #8 (critical incident):** P2 isn't on any projector ("PREVIEW CLOSED") and the bottom bar says **"All good"**. I locked a two-projector show with one projector sending nothing anywhere, and the screen I'd glance at from FOH says all good. I expected an amber "P2 not live" or at least no "All good".
  - **Confusion #7:** the **Guides on projector** switch is still shown ON in the locked Show. Guide 11 says "Guides never appear in Show". I can't see the projector from the desk, so the switch has to tell the truth.
- Recovery (guide 10): restore bar after a crash, "P2 calibration restored from 21:03" with Undo, "Saved 21:04 · Backup made", a printable checklist and a runbook. The runbook is what I'd write for a crew. "Keep a plain black desktop background" is real-world advice.
- Autostart box (CLI): `validate --strict` before launch is good. But `run --help` and guide 11 say "Press **Esc** or close a window to quit." The editor locks Esc in Show, the player has no lock, and a keyboard left on the FOH desk can kill the show. **Confusion #11.** And there's still no log path. Troubleshooting says "Help ▸ Report a Problem and send the log" and never says where the log is. **Confusion #13.**

**Outcome:** Tasks 1–3 done for one projector in ~30 min. The two-projector version stops at blending again (#3). Not tested: real projector, hot-plug, fullscreen behaviour, the guides at throw distance.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | guides/guides_white.png, guides_noise.png | Readout "X 1152 Y 972" nowhere near the crosshair (~800,400); only TL labelled | understanding | unsure | 2 | No (may be the test picture) |
| 2 | 03_two_projectors, 04_room | One projector canvas at a time; overlap on the wall not marked or measured | coordination | annoyed | 3 | No |
| 3 | Guide 03 "Several projectors" | "does not blend the edges… Plan each projector to light its own area" | selection | defeated | 5 | **Abandon point for the 2-projector job** |
| 4 | README + guide 08 vs 18_look_scene + CLI | Docs say trompe-l'œil is "planned, not in the app yet"; the app and CLI do it | information | anxious | 4 | Trusted the CLI over the guide |
| 5 | 19_canvas_mask, guide 04 Masks, my p1.png | Mask is a hard black edge, with no grow or feather for spill | design | unsure | 2 | No |
| 6 | my room.png, 21_room_from_viewer | Box content painted on a floor slab and doubled; previs doesn't match output | understanding | unsure | 3 | No |
| 7 | 10_show_locked | "Guides on projector" switch shows ON in Show; guide says guides never show in Show | information | anxious | 3 | Read guide 11 |
| 8 | 10_show_locked | P2 "PREVIEW CLOSED" and bottom bar "All good" in a locked show | information | anxious | 4 | No |
| 9 | 22 shortcuts, 28 Surface menu | Surface "Lock / Unlock L" vs "Unlock the show ⌘L": same word, one modifier apart | understanding | unsure | 2 | Read the overlay |
| 10 | CLI `exec … "blackout on 2"` | Prints "blackout on: P2" and "saved", but `status` = "0 blacked out" | information | annoyed | 3 | `status` + guide |
| 11 | `run --help`, guide 11 | Esc or closing a window quits the player; no lock in the player | use | anxious | 4 | No |
| 12 | CLI `validate` / `pattern P2 grid` | Missing-display warning doesn't list connected displays; P2 error doesn't say it's a projector | information | unsure | 2 | Ran `displays` / `list` |
| 13 | troubleshooting.md "send the log" | No log file path, no `--log` for `run` | information | annoyed | 3 | No |

- **Most confusing moment:** #8. A locked show, the second projector outputting nowhere, and "All good" at the bottom.
- **Best moment:** 23_projector_corner_drag. The labels, the full crosshair and the pixel readout all sit **on the projector raster**, so I align from the wall and not from the laptop. Close second: **Revert calibration…** per projector with Undo.
- **Undo / fear:** exec is still atomic ("nothing was saved"), blackout is never saved, there are 30 backups and crash restore. I was less afraid this time. The new fear is #11.
- **Lag:** render 0.1 s. fps only shows in Advanced (02 "60 fps") or as Slow.
- **Mode confusion:** two different "locks" (#9) and Show vs Map.

---

## 4. New problems this update introduced

1. **The guide contradicts the app.** The README and 08 call trompe-l'œil a plan, while 18/21 and the CLI ship it (#4). Docs I can't trust are worse than no docs on show day.
2. **Show view says "All good" with a projector not live** (#8). The Show view is new, and its health line is the one I'll read most.
3. **The Guides switch lies in Show** (#7). Grey it out, or say "off in Show".
4. **Two locks.** Surface lock (L) and show lock (⌘L, Hold to unlock) share a name (#9).
5. **CLI `blackout` on a file is a silent no-op that says "saved"** (#10).
6. **Esc behaves differently in the editor and the player** (#11). In the editor it moves the output to preview and is blocked in Show. In the player it quits.
7. **The room previs got worse-looking** with scenes and box faces smeared onto wrong planes (#6, 21).
8. **More stuff on screen.** The look panel in 18 is now a long scroll (scene, viewer, react to movement), and the "React to movement" toggle sits on every surface, even the test card. That's not my world, but it's clutter between me and Brightness.

---

## 5. Targeted competitor check: MadMapper soft-edge blending

My #1 is blending, so I checked MadMapper's current docs.

- MadMapper's Soft Edge Blending page: per-edge **Width** and **Power** (gamma). There's an **Auto Setup** where you select both quads and "MadMapper will automatically calculate the intersecting areas and apply a gradient fade", plus **Feathering** on an internal mask for non-straight overlaps. https://docs.madmapper.com/madmapper/6/6.-outputs/soft-edge-blending
- Outputs page: "Show Test Pattern" per output, plus GPU, resolution and refresh shown at the destination picker. https://docs.madmapper.com/madmapper/6/6.-outputs

Lumencast now matches or beats MadMapper on **projector-side alignment guides** (labels, crosshair, pixel readout on the raster) and on **per-projector calibration revert**. It still has nothing for overlap, even though its room view already knows where both projectors land (04). MadMapper also feathers masks. Lumencast's masks are hard-edged.

---

## 6. Peak–end retrospective and message to a friend

The peak was the projector-side guides (23). The end was mixed. Show day looks right on paper (lock, blackout, backups, revert), but the locked Show said "All good" with P2 dark, and the player quits on Esc. I'll remember it in a week as "big jump, finally usable for one projector, still can't blend or play video".

**To a friend (WhatsApp):**
> Looked at Lumencast again after the update. Way better: proper Blackout, P1/P2 chips with Missing/Live, and the alignment crosshair with pixel numbers shows ON the projector, which is ace on a radio. There's a per-projector "revert calibration" from backups too. Still no edge blend, no video files, and you have to compile it. And watch it: locked Show said "All good" with the second projector not outputting. Fine for a single-projector box, not for a blended wall.

---

## 7. Pay / switch / recommend

- **Use again next week?** Yes, for a **single-projector** job (a small install or a wall plus a box) with Resolume on the laptop as backup. Last time it was "only for a 3D sketch".
- **Pay?** The client pays and it's free. I'd pay for a support contract. First I need a signed installer, or at least a portable app I can copy to the spare Mac without a toolchain.
- **Switch from Resolume?** Still no for my multi-projector work. The single change that flips it: **edge blending**, ideally auto from the room overlap. Video playback is a close second.
- **Recommend: 5 / 10** (was 3). Still a detractor for show work in general. Up because single-projector work is now credible and the routing checks tell the truth.

---

## 8. Rubric scores

| Dimension | Round 1 | Round 2 | Evidence (round 2) |
|---|---|---|---|
| First impression (locked) | 3 | **4** | §1: real Blackout, P1 chip with resolution, Saved, All good, no "4 fps" |
| Clarity | 2 | **3** | State words on chips (03, 07, 11) and one ID scheme. But "All good" with P2 dark (#8), Guides switch on in Show (#7), docs vs app (#4), two locks (#9) |
| Learnability (initial) | 3 | **4** | Wall, box, window scene and mask done via CLI and guide in ~20 min with one self-made slip (duplicate mask). The only stall was the docs contradiction (#4) |
| Efficiency / power | 1 | **2** | Projector-side guides and revert beat Resolume for one projector (23, 13), but no blend (#3) and no video, so my usual job is still impossible |
| Sense of control and safety | 2 | **4** | Atomic exec, out-of-range rejected (`corner 1 0 120 80` refused), blackout never saved, backups, revert with Undo, crash restore (guide 10). Minus: player Esc quits (#11), blackout no-op claims "saved" (#10) |
| Feedback / responsiveness | 3 | **4** | Pixel readout and crosshair on the projector during drag (23, 25), fps and Slow state in chips, render in 0.1 s, AA edges measured in p1.png |
| Delight / expressiveness | 2 | **3** | The window scene render looked properly good, and the on-projector guides made me grin. Still built-in content only |
| Trust / show-readiness | 1 | **3** | Single projector with a backup plan: yes (lock, blackout, revert, `validate --strict`). Pulled down by #8, #11, #13, and no blend for multi |
| Results worth effort | 2 | **3** | Mapped wall, box, illusion and mask in 30 min. Still need a compiler to get it onto a machine |
| Likelihood to recommend | 3/10 | **5/10** | §7 |

---

## 9. Top 5 changes now (ranked)

1. **Edge blending.** Per-edge width plus gamma/power and black-level lift, with an "auto from overlap" button using the room geometry it already has.
   - Why: #2, #3, guide 03. MadMapper has Auto Setup.
   - Fixed when: two projectors overlapping 15% on a wall show no bright band, the room view shades the overlap with its width in px, and I can tune each edge.
2. **Video file playback** (HAP / ProRes / H.264 loop per surface). Spout/Syphon/NDI after that.
   - Why: README "Later". Client content is the job.
   - Fixed when: I drop a .mov on a surface and it loops in sync on both outputs.
3. **Installers or a portable app.** Signed .dmg/.exe, AppImage, and a zip for the spare machine.
   - Why: guide 01 "There is no installer yet".
   - Fixed when: the spare machine runs it offline with no Rust and no Xcode tools.
4. **Show state must tell the truth.**
   - The locked Show and Health flag any projector that isn't Live (Preview closed / Room only / Missing).
   - The Guides switch shows "off in Show".
   - The player gets a show lock (Esc and window-close ignored, e.g. `run --locked`) and the same hot-plug-to-fullscreen as the editor.
   - Why: #7, #8, #11.
   - Fixed when: locking with P2 closed shows amber "P2 not live", and Esc on a locked player does nothing.
5. **A log file plus docs that match the build.**
   - The log goes to a known path, with timestamps for displays found, fullscreen changes, blackout, crashes and restores, plus `run --log file`.
   - The README and 08 say what's actually shipped.
   - The missing-display warning lists the connected displays.
   - Why: #4, #12, #13.
   - Fixed when: I can email the client a timestamped log of last night, and no guide page calls a shipped feature "planned".

---

## 10. Plan feedback (interactive space and cues, plans only, not shipped)

- **Scan-first projector calibration** (numbered dots, PnP, per-dot error) is the one plan item that could make me switch. It only matters to me if it works for 2+ projectors and feeds automatic blending, so do blending before silhouettes and footsteps.
- **Tap calibration** (walk to targets) is fine in a gallery. It's useless alone on a facade at 2 a.m. Keep "click the dot on the scan" as the main path.
- **UDP 9100 / WebSocket sensor bus:** on a venue network, default to localhost or a device allowlist. Show Inputs status (Live/Silent) in the Show view.
- **Cues, Space = GO:** only in the Show view, with the next cue's name visible, and never while editing. I'd also like a timed fade-to-black option next to the instant Blackout (guide 10: "There is no fade").
- **MIDI / phone remote:** pairing required, and it must respect the lock (GO and Blackout only), the same way agents are read-only in Show now.

---

## 11. Deal-breakers left today

- No edge blending or overlap handling (guide 03).
- No video file playback (README "Later").
- Install still means compiling from source (guide 01).
- No log file to show the client what happened (#13).
- The player quits on Esc and its hot-plug behaviour is undocumented (#11). For an autostart box that's a deal-breaker until fixed.

Gone from the list: validate saying "ok" for a missing display, mangled quoted names, the jagged warped edges (fixed in render, not tested on a projector), the invisible Blackout state, and the confusing IDs.
