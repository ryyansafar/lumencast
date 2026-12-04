# Lumencast design spec

Version 1, 4 December 2026. Target: v0.1 for Space Carnival on 15 December 2026, then a Product Hunt launch.

Inputs: `design/research/human_judgement.md` (HJ), `design/research/user_voices_and_personas.md` (UV), the six reviews in `design/reviews/`, screenshots 01–06, `README.md`, and a read of `crates/lumencast-app/src`.

Already fixed by engineering and treated as done here: blackout is no longer saved; separate ids (P1, S1) in the UI; out-of-range input is rejected; missing-display warnings in GUI, CLI and `validate --strict`; state-aware hints and empty states; bundled icon font; clarified fps label; anti-aliased warp edges; docs updated.

One fact from the code that drives the whole plan: **there is no camera, image or video source in the codebase today.** `Pattern` has seven generators and nothing else. The README lists "webcam interaction" under v0.1. The founder's show is an interactive webcam projection in 11 days. That is priority one, above every visual change in this document.

---

## 1. Synthesis: seven truths from the six reviews

### T1. The mapping core is already the best part. Do not redesign it.
Every reviewer who touched mapping praised the same things: colour-matched corner handles and test-card corner blocks (Priya §3 step 1; Diego D1; Tomasz step 7; Kenji 4a.1), the mode-specific hint line (Priya §3; Diego D3; Kenji 4a.7; Helen step 3), and the Projectors → Surfaces → Look reading order (Priya, Kenji). UV finding 1 says alignment is the job. **Call:** the canvas, the handles and the hint line stay as they are. All design effort goes around them.

### T2. Everyone abandoned at the same point: it cannot show their content.
Priya #13, Diego #4, Tomasz #13, Helen #4, Kenji #10. Five of six sessions ended on "unknown pattern". What "content" means differs: webcam and files (Priya), Spout/NDI and clips (Diego), client video (Tomasz, Helen), streams only (Kenji).
**Conflict:** Kenji §9 says "stop trying to be a content tool, be the best output endpoint". Priya and Diego want built-in reactive looks.
**Call:** one `Source` concept per surface that can grow: Pattern, Image, Camera in v0.1; Video and Stream (Spout/Syphon/NDI) in v0.2. The UI slot is designed once. v0.1 serves Priya and the founder's show; the endpoint story for Kenji and Diego is v0.2 and the UI does not change shape when it lands.

### T3. Nobody trusts the output, and trust is the gating judgement.
Blackout looks like a label and sits next to Remove projector (Priya #5; Diego #9; Tomasz #3). No live indicator, no lock, Esc quits (Diego min 17–20; Helen #8). No rig overview (Diego #10; Tomasz #12). No autosave or backups (Tomasz step 10). HJ finding 7: one bad moment in a show outweighs an hour of smooth editing.
**Conflict:** Helen wants hold-to-confirm blackout; Diego and Priya want an instant hotkey. Tomasz wants per-projector and global.
**Call:** global Blackout is instant, one press, always in the same place, key `B`. A panic control that needs a hold is not a panic control. Per-projector blackout lives in each output's popover. Protection against accidents comes from Show mode, not from friction on the button.

### T4. State must be visible in words: which display, what resolution, live or not.
"Virtual window on this screen" plus "Reopen virtual window" confused three reviewers (Diego #3; Tomasz §2; Kenji #3). "Room only" as grey text confused four (Priya #14; Diego #12; Tomasz #16; Kenji #3). Resolution hidden in Simple (Tomasz #8).
**Conflict:** Priya wants fps hidden; Diego, Tomasz and Kenji want per-output fps.
**Call:** an always-visible Outputs strip with one chip per projector. The chip always shows name, display, resolution and a state word. The fps number appears only in Advanced. A low frame rate turns the chip amber in both modes, in words ("Slow").

### T5. Simple and Advanced disagree about detail, not about layout.
Tomasz wants pixels, numbered points and a log. Kenji wants ids, socket status and a command log. Priya wants names and no numbers. Diego noticed that today Advanced pushes Surfaces down (Diego min 14–17). HJ §3 (Scarr 2011) says a mode switch must not move things.
**Call:** the stability rule in §3.4. Advanced only fills reserved slots and appends below the last Simple control. Ids are shown as a dim badge in both modes, so nothing shifts and commands always match what is on screen. Positions are shown in projector pixels in Advanced only; the file keeps 0..1.

### T6. Three jobs, three screens.
Helen §8 asks for Plan / Map / Run. Diego, Tomasz, Kenji and Alex all ask for a lock or perform mode. Priya asks for "Lock show". The room was the delight peak for Priya and Helen, and is ignored by Diego.
**Call:** three views in one segmented control: **Map**, **Room**, **Show**. Show is the locked screen. This replaces "Map surfaces / 3D practice room / Advanced" where a toggle sat beside two views (Helen, mode confusion note).

### T7. Agents are welcome if they are visible, undoable and lockable.
Alex §3: best tool list of any mapping MCP, but no consent, no activity trace, a clobber path (#11) and no undo offline (#10). Kenji 4a.9: nothing in the editor shows the socket. Helen #12 and #14: AI and the console must be invisible to staff.
**Conflict:** Alex and Kenji want a permanent agent or command-log panel. Helen wants no trace of AI near operators. The founder wants few sections.
**Call:** no permanent panel. One chip in the bottom bar, a non-modal consent bar on first connect, a flash on what the agent touches, agent steps in the normal undo history, and Show mode makes every external client read-only (blackout excepted).

### Smaller agreements, adopted without debate
- Destructive actions leave the main row and get undo (Diego #9).
- Colour swatches only when the source uses them (Priya #4; Kenji #2).
- An empty projector shows its raster test card, not black (Tomasz #11; Priya #7).
- Installers are the real onboarding (all six, incident #1). Not needed for the founder's own show; a hard gate for Product Hunt.

---

## 2. Positioning and the first ten minutes

**Positioning:** Lumencast is the free projection mapper that gets light onto a real object in ten minutes and stays up through the show: no licence, no account, no watermark, and scriptable all the way down.

What it is not, yet: a VJ clip launcher, a media server, or a blending tool for 6 m walls. The README and the launch page must say so plainly. UV §3.5: people recommend tools that are honest about their limits.

### Priya: first ten minutes
1. **0:00** She downloads the app and opens it. First-run shows one question: "Where should the light go?" Her borrowed projector is listed by name next to "This screen (practice)". She picks the projector. If displays are mirrored she is told how to switch to extended, right there.
2. **0:30** The "Boxes and wall" sample opens. A test card with coloured corners is on the wall. The hint row says "1 of 3 · Drag each coloured corner onto the matching corner of your wall."
3. **3:00** Corners fit. She presses Rectangle, drags a box face, fits it.
4. **5:00** In Look she sets Source to Camera. macOS asks for camera permission now, in the editor, not behind a fullscreen window on the day. She turns on "React to movement" and waves. The wall responds.
5. **8:00** She opens Room, sees the same thing on a box in a hall, and types the projector distance.
6. **10:00** She presses Show. The screen locks. The title bar already said "Saved".

Her message to a friend changes from "can't do webcam" to "free, saves, reacts to people, and I rehearsed it in a 3D room".

### Tomasz: first ten minutes
1. **0:00** Portable build on the spare machine, offline. He opens last week's `gig.ron`.
2. **0:20** The Outputs strip shows `P1 Left · EPSON PJ · 1920×1200 · Live` and `P2 Right · EPSON PJ · Missing`. A warning bar names the connected displays. He plugs in P2; the chip turns green without a restart.
3. **1:00** He presses Identify. Each projector shows its own name, id, resolution and a running frame counter over the full raster.
4. **2:00** Advanced on. The hint row shows the selected corner in pixels and the nudge step. He fixes P2 with arrow keys.
5. **6:00** Someone bumps P1. He opens the P1 chip, picks "Revert calibration…", chooses the 21:03 backup. P2 is untouched.
6. **8:00** Show. Locked, Esc does nothing, Blackout on `B`. `lumencast-cli validate --strict gig.ron` exits 0. He goes for coffee.

He still cannot blend. He is told that on the website, not at minute 18.

---

## 3. Information architecture

### 3.1 Views

| View | Job | Who | One idea |
|---|---|---|---|
| **Map** | Draw surfaces, fit corners, choose what each shows | everyone | "Fit light to the object" |
| **Room** | Rehearse without hardware; check throw and coverage | Priya, Helen, Tomasz before a site visit | "See it before you're there" |
| **Show** | Run the show safely | everyone on the day | "Nothing changes unless you unlock" |

There is no fourth screen. Settings that are not per-project (AI providers, agent access) live in a single Settings popover from the project menu.

### 3.2 What lives where

| Thing | Location | Notes |
|---|---|---|
| Project file, New, Open, Save as, Open sample, Backups | Project menu (top bar, left) | replaces four buttons |
| Save state | Save button beside the project name | reads "Save" or "Saved" |
| Undo, Redo | top bar | history popover on long-press (v0.2) |
| View switch | top bar, centre | Map, Room, Show |
| Advanced | top bar, right, switch | not a view |
| Blackout | top bar, far right | never moves, never hidden |
| Projectors and their outputs | Outputs strip | chip per projector; all projector settings in the chip popover |
| Surfaces list and tools | left panel, upper section | |
| What the selected surface shows | left panel, lower section (Look) | |
| Projector placement in the room | left panel, replaces Look when nothing is selected in Room view | |
| Hints, numeric readout | hint row above the stage | |
| Health text, camera state, agent chip, console | bottom bar | |

The left panel has **two** sections, down from three (four in Room). Projector controls moved to the strip. This is the main reduction in visual load.

### 3.3 Simple hides, Advanced reveals

| Area | Simple | Advanced adds |
|---|---|---|
| Output chip | name, display, resolution, state word | fps number; id is always shown |
| Chip popover | Send to, Identify, Blackout this projector, Revert calibration, Remove | Name field, custom resolution, lens shift |
| Surfaces list | eye, id badge, name, source icon | nothing (ids already visible) |
| Look | Source, pattern or file or camera, colours, Brightness, Speed, Size, React to movement + Sensitivity | Opacity, Mirror, Crop, Points table (px), Smoothing |
| Hint row | instruction text | right side: `S1 · TL  x 112  y 74 px   ←→ 1 px · Shift 10 px` |
| Room | Distance, Height, Left/right, Turn, Tilt, Lens | throw ratio as a number, lens shift, room lighting, Load 3D model |
| Bottom bar | health text, camera chip, agent chip | command field in the reserved middle slot; port address on the agent chip |
| Show view | thumbnails, state, Blackout, Unlock | per-output fps and frame time |

### 3.4 The stability rule

> **A control never changes position because of a mode. Advanced may only (a) fill a slot that is already reserved and empty in Simple, or (b) append below the last Simple control of the bottom section of a panel.**

Consequences that engineering must hold to:
1. Top bar, Outputs strip, hint row and bottom bar have fixed heights in both modes. The console does not add a row; it fills the bottom bar's middle slot.
2. Advanced controls in the left panel are appended at the end of Look, under a hairline. Nothing sits below them, so nothing is pushed.
3. Projector Name and resolution are no longer inserted between Projectors and Surfaces (today's behaviour, screenshot 02). They are in the chip popover.
4. The stage rectangle is identical in Simple and Advanced. A snapshot test asserts it: toggle Advanced, compare the canvas rect and the screen position of every Simple control. Any difference fails CI.
5. View switches (Map, Room, Show) keep the top bar, the strip and the bottom bar fixed. Only the left panel's lower section and the stage change.

---

## 4. Main screen spec (Map view)

Reference size 1440 × 900 logical points. Minimum supported 1280 × 720 (the left panel scrolls; nothing else does).

### 4.1 Regions

| Region | Position (x, y) | Size (w × h) | Fill |
|---|---|---|---|
| Top bar | 0, 0 | 1440 × 48 | `bg-1` |
| Outputs strip | 0, 48 | 1440 × 56 | `bg-1`, hairline below |
| Left panel | 0, 104 | 312 × 764 | `bg-1`, hairline right |
| Hint row | 312, 104 | 1128 × 32 | `bg-0` |
| Stage | 312, 136 | 1128 × 732 | `bg-0` |
| Bottom bar | 0, 868 | 1440 × 32 | `bg-1`, hairline above |

Projector raster inside the stage: fitted with 24 px padding, centred. For 16:9 that is 1080 × 608 at (336, 198). The raster has a 1 px `line-strong` border; the area outside it is `bg-0`, the raster itself is true black `#000000`.

Hierarchy, in order of visual weight: (1) the stage, (2) Blackout, (3) the selected output chip, (4) the left panel, (5) everything else. Only the stage and Blackout are allowed saturated colour at rest.

### 4.2 ASCII wireframe (Simple, one projector live, one surface selected)

```
0                                                                                                   1440
+------------------------------------------------------------------------------------------------------+ 0
| (L) openday.ron v  [Saved]   <- ->        [  Map  |  Room  |  Show  ]      Advanced (o )  [ BLACKOUT B ]| 48
+------------------------------------------------------------------------------------------------------+
| [* P1 Projector 1 · EPSON PJ · 1920x1200 · LIVE ]  [ + Projector ]                        (v) All good | 104
+--------------------------+---------------------------------------------------------------------------+
| SURFACES                 | Drag a coloured corner to fit · drag inside to move · arrows nudge          | 136
| [ Adjust ][ Rectangle ]  +---------------------------------------------------------------------------+
| [ Draw shape ]           |                                                                           |
|                          |     +---------------------------------------------------------------+     |
| (o) S1  Wall         [#] |     | (R)-------------------------------------(G)                   |     |
| (o) S2  Box front    [c] |     |  |                                       |      (R)----(G)    |     |
| (o) S3  Box top      [#] |     |  |            Wall                       |       |Box top|    |     |
|                          |     |  |                                       |      (Y)----(B)    |     |
| [ Duplicate ]   [ ... ]  |     | (Y)-------------------------------------(B)     (R)----(G)    |     |
|--------------------------|     |                                                 |Box front|   |     |
| LOOK · Box front         |     |                                                (Y)----(B)    |     |
| +----------------------+ |     +---------------------------------------------------------------+     |
| |   live preview       | |                                                                           |
| +----------------------+ |                                                                           |
| Source                   |                                                                           |
| [Pattern | Image |Camera]|                                                                           |
| Camera  [FaceTime HD  v] |                                                                           |
| React to movement  ( o)  |                                                                           |
| Sensitivity   ----o----- |                                                                           |
| Brightness    -------o-- |                                                                           |
+--------------------------+---------------------------------------------------------------------------+ 868
| Ready                                               [cam FaceTime HD · 30 fps]   [agents: off]         | 900
+------------------------------------------------------------------------------------------------------+
0                        312
```

### 4.3 Top bar (48 px high, 16 px side padding, controls 32 px high, 8 px gaps)

Left to right:

| # | Control | Label / wording | Size | Behaviour |
|---|---|---|---|---|
| 1 | Logo mark | none | 24 × 24 | not interactive |
| 2 | Project menu | file name without path, e.g. `openday.ron`; `Untitled` if never saved; trailing ` •` when dirty | auto, max 240, 15 px Medium | menu: **New**, **Open…**, **Open sample ▸** (Boxes and wall · One wall), **Save as…**, **Backups…**, **Settings…** |
| 3 | Save | `Save` when dirty (primary text colour), `Saved` when clean (dim, disabled) | 64 × 32 | ⌘/Ctrl+S. Tooltip: "Autosaves every 30 seconds while you work." |
| 4 | Undo, Redo | icons only; tooltips `Undo (⌘Z)`, `Redo (⇧⌘Z)` | 32 × 32 each | disabled when empty |
| 5 | View switch | `Map` · `Room` · `Show` | segmented, 3 × 88 × 32, centred on the window | keys `1`, `2`, `3` when not typing |
| 6 | Advanced | label `Advanced` + switch | auto × 32 | not a segmented item; remembers per machine |
| 7 | Blackout | `BLACKOUT` + key cap `B` | 148 × 32, right edge at x = 1424 | see 4.9 |

Removed from the bar: New, Open…, Save as… (into the menu) and the fps number (into the chips).

### 4.4 Outputs strip (56 px high)

One chip per projector, left-aligned, 8 px gap, 40 px high, corner radius 8. Then a ghost button `+ Projector`. Right-aligned: the Health pill.

**Chip content**, left to right: state dot (8 px) · id badge `P1` (mono, dim) · projector name (13 px Medium) · `·` · display name · `·` resolution `1920×1200` (mono) · state word. In Advanced the fps follows the state word: `Live · 60 fps`.

Chip width: content-sized, min 240, max 420. With more than three projectors the chips drop the display name first, then the resolution; the strip never wraps and scrolls horizontally past eight.

**Click a chip:** selects that projector for editing (the stage shows its raster). The selected chip has a 1.5 px `accent` border and `bg-3` fill. **Click the selected chip again, or its caret:** opens the output popover.

**Chip states**

| State | Dot | State word | Border / fill | When |
|---|---|---|---|---|
| Preview | grey `text-3` | `Preview` | neutral | output is a window on this screen |
| Live | green `live` | `Live` | neutral; dot pulses once on entry | fullscreen on a real display |
| Room only | hollow grey | `Room only` | neutral | no window |
| Missing | amber `warn` | `Missing` | amber 1 px border | saved display not connected |
| Slow | amber | `Slow · 41 fps` | amber 1 px border | output below 90 % of display refresh for 2 s |
| Blackout | red `danger` | `Blackout` | red 1 px border, diagonal hatch fill | global or per-projector blackout |
| Preview closed | grey | `Preview closed` | neutral, dashed border | user closed the preview window |

Colour is never the only signal: every state has its word.

**Output popover** (320 px wide, anchored under the chip)

| Row | Wording | Notes |
|---|---|---|
| Title | `P1 · Projector 1` | name is an editable field in Advanced |
| Send to | radio list: `Preview window (this screen)` · one row per connected display as `EPSON PJ — 1920×1200` · `3D room only` | replaces the dropdown, "Reopen virtual window" and the "Room only" label. A saved but absent display is listed as `EPSON PJ — not connected` in amber. Two identical names get a suffix from position: `EPSON PJ (left)`, `EPSON PJ (right)` |
| Resolution | `1920×1200 · matches display` (read-only text) with a `Change` link | Change reveals `1280×720` `1920×1080` `1920×1200` `3840×2160` and, in Advanced, `Custom…` |
| Identify | button `Identify` | for 5 s shows the raster test card on this output: full-raster grid, centre cross, edge ticks, `P1 · Projector 1 · 1920×1200`, running frame counter |
| Blackout | switch `Black out this projector` | independent of global |
| Calibration | button `Revert calibration…` | see 4.10 |
| Preview | button `Open preview window` | only when state is Preview closed |
| Remove | text button `Remove projector` in `danger`, separated by a hairline, bottom of the popover | removes immediately, toast `Projector 2 removed · Undo` for 8 s. No confirm dialog; undo is the safety. Disabled when it is the only projector |

**Health pill** (right edge of the strip, 32 px high)

| State | Wording | Colour |
|---|---|---|
| OK | `All good` with a check icon | `text-2` |
| Warnings | `1 warning`, `2 warnings` | `warn` |
| Problem | `Output problem` | `danger` |

Click opens a list (360 px). Each row is one sentence and at most one action:
- `EPSON PJ is not connected. Projector 2 is showing in a preview window.` · **Choose display**
- `Your displays are mirrored. Projectors need an extended display.` · **How to fix**
- `Projector 1 is running at 41 fps (display is 60).`
- `Camera "FaceTime HD" is not available.` · **Choose camera**
- `This computer may sleep during the show.` · **Keep awake** (v0.2 for the action; the check is v0.1 if cheap)
- `Changes not saved for 4 minutes.` · **Save**
- `Autosave failed: disk is full.`

### 4.5 Left panel (312 px, 16 px padding, content width 280)

#### Section SURFACES
- Section label: `SURFACES` (11 px, uppercase, letter-spacing +1, `text-3`). Height 32.
- Tool row: three buttons, 88 × 32 each, 8 px gap, icon + label: `Adjust` (key `V`), `Rectangle` (key `R`), `Draw shape` (key `P`). The active tool uses `accent-dim` fill and `accent` text. Tooltips: "Select and move surfaces (V)", "Drag out a four-corner surface (R)", "Click points to draw any outline (P)".
- List: rows 36 px high. Row content: eye toggle (20 px; tooltip "Show or hide on the projector") · id badge `S1` (mono 11, `text-3`, 28 px column) · name (13 px; double-click to rename) · right-aligned source icon (pattern, image, camera). Selected row: `bg-3` fill and a 2 px `accent` bar on the left edge. Hidden rows: name in `text-3`.
- Footer row: `Duplicate` (button, ⌘/Ctrl+D) and an overflow `…` menu with `Rename`, `Bring to front`, `Send to back`, `Delete` (danger text; Delete key). Delete shows the toast `Box front deleted · Undo`.
- The list shows up to 6 rows before the section scrolls on its own; the Look section header stays in view.

#### Section LOOK
- Section label: `LOOK · {surface name}`; with nothing selected the section shows only: `Select a surface to choose what it shows.`
- Preview: 280 × 158, radius 6, live.
- `Source` segmented control, 3 × 93 × 32: `Pattern` · `Image` · `Camera`. (v0.2 adds a fourth, `Video`; v0.2 Advanced adds `Stream`. With five options the control becomes a dropdown labelled the same way. The row does not move.)

Below Source, by choice:

| Source | Controls, in order | Wording |
|---|---|---|
| Pattern | dropdown; colours; sliders | Dropdown options: `Test card`, `Solid colour`, `Plasma`, `Rings`, `Stripes`, `Pulse`, `Grid`. `Colours` with one or two swatches, shown only if the pattern uses them (none for Test card and Grid, one for Solid colour). Sliders: `Brightness`, `Speed`, `Size`; Speed and Size are hidden for Test card and Solid colour |
| Image | drop zone 280 × 72 | Empty: `Drop a PNG or JPG here, or Choose file…`. Filled: file name, dimensions, `Replace`, `Remove`. Fit dropdown: `Fill surface` (default), `Fit inside`, `Stretch`. Slider `Brightness`. Missing file: `poster.png can't be found. Locate…` in amber; the surface shows the test card |
| Camera | dropdown; mirror; brightness | Camera dropdown lists devices by name. Checkbox `Mirror` (on by default). Slider `Brightness`. States below |

**React to movement** (shown for Pattern and Camera, not Image):
- Switch row: `React to movement`. Helper text under it, 11 px `text-2`: `Movement seen by the camera drives this surface.`
- When on: `Camera` dropdown (if Source is not Camera), a 12 px high movement meter that fills left to right in `accent`, slider `Sensitivity`, dropdown `Movement changes`: `Brightness` (default) · `Speed` · `Size`.
- Advanced appends: `Smoothing` slider, `Rest level` slider (value with no movement).

**Camera states** (same wording in Source = Camera and React)

| State | Wording | Action |
|---|---|---|
| No permission asked yet | `Lumencast needs to use the camera.` | button `Allow camera` (triggers the OS prompt while the editor is in front, never from Show) |
| Denied | `Camera access is turned off for Lumencast.` | button `Open system settings` |
| No camera | `No camera found. Plug one in or pick another source.` | none |
| Starting | `Starting camera…` | none |
| Running | no text; bottom bar chip shows `FaceTime HD · 30 fps` | |
| Lost while running | `Camera disconnected. Showing the last picture.` amber | surface holds the last frame; React falls to Rest level; health gets a warning |

**Advanced, appended at the bottom of Look** under a hairline and the label `ADVANCED`: `Opacity` slider; `Points` table (rows `TL`, `TR`, `BR`, `BL` or `1…n`, columns x and y in projector pixels, editable); for Image and Camera `Crop` (four numeric fields).

### 4.6 Hint row (32 px)

Left: instruction text, 13 px `text-2`. Right (Advanced only): numeric readout in mono 12.

| State | Left text |
|---|---|
| No surfaces on this projector | `No surfaces yet. Press Rectangle and drag around your wall or object.` |
| Adjust, nothing selected | `Click a surface to select it.` |
| Adjust, surface selected | `Drag a coloured corner to fit · drag inside to move · arrows nudge` |
| Rectangle | `Drag from one corner of your object to the opposite corner.` |
| Draw shape, 0 points | `Click to place the first point.` |
| Draw shape, 1+ points | `Keep clicking · click the first point or press Enter to finish · Backspace removes a point · Esc cancels` |
| Polygon would fold | `This outline crosses itself. Move the highlighted point.` (amber) |
| First-light path active | prefix `1 of 3 ·`, `2 of 3 ·`, `3 of 3 ·` (see §6) |
| Room view | `Drag to orbit · scroll to zoom · drag a point along the wall · Shift-drag a projector to move it` |
| Blackout on | `Blackout is on. Press B to bring the light back.` (red) |

The old status-bar sentence "Ready. Drag the coloured corners to fit your wall." is deleted. There is one hint line, at the top of the stage.

Advanced readout examples: `S2 · TL   x 112   y 74 px      ←→ 1 px · Shift 10 px` or, with nothing selected, `P1 · 1920×1200`.

### 4.7 Stage

- Selection outline: 1.5 px white with a 1 px black halo. It must not use a hue, because corner handles and content already carry hue. (Today's orange outline sits too close to the yellow handle.)
- Quad corner handles: keep exactly as built. Ring 22 px diameter, 3 px stroke, colours TL `#FF3B30`, TR `#34C759`, BR `#0A84FF`, BL `#FFD60A`, hit target 32 px. Hover grows the ring to 26 px.
- Polygon points: white rings with a mono number beside each (`1`…`n`), point 1 drawn with a filled centre. Answers Tomasz #9.
- Surface name label: 11 px, `text-2` on a 60 % black pill, centred, shown for unselected surfaces only on hover and always for the selected one. Never drawn on the projector output.
- Folded polygon or bow-tie quad: outline turns `warn`, offending points get an amber halo, the hint row explains. The shape is still kept (the user may be mid-drag) but the output for that surface holds its last valid shape.
- **Empty projector:** the raster shows the raster test card (the same one Identify uses) at 35 % brightness, and a centred block: headline `Draw your first surface` (28 px semibold), one line `Drag a rectangle around the wall or object you want to light.` (13 px `text-2`), primary button `Rectangle  R`, text button `Draw shape  P`. The real output shows the raster card at full brightness so the edges of the throw are findable (Tomasz #11).
- **Drawing:** crosshair cursor, live preview edge from the last point to the cursor, first point gets a 28 px "close" ring when the cursor is within 14 px.
- **Dropping a file:** dragging a PNG or JPG over the stage highlights the surface under the cursor with an `accent` outline and the label `Show on Box front`. Dropping on empty raster creates a full-raster rectangle with that image.
- **Agent touch:** the surface outline flashes `agent` violet for 600 ms.
- **Blackout:** the raster is covered with 70 % black and the word `BLACKOUT` (40 px Unbounded 600, `danger`), handles stay usable so alignment can continue in the dark.

### 4.8 Bottom bar (32 px, 16 px side padding)

| Slot | Simple | Advanced |
|---|---|---|
| Left (max 420 px) | last event, 12 px `text-2`: `Ready`, `Saved 21:04`, `Opened gig.ron`, `Backup made 21:03`, `Could not save: {reason}` (red) | same |
| Middle (flexible, reserved) | empty | command field, mono 12: placeholder `Type a command, e.g. pattern S1 plasma  ·  help lists all`; the reply replaces the left slot text for 6 s, red on error |
| Right | camera chip (only when a camera is in use): `FaceTime HD · 30 fps`; agent chip | agent chip also shows the address: `127.0.0.1:7878` |

The placeholder example must be valid on a new project (Priya #8). A test asserts that the placeholder's command succeeds against `Project::default()`.

### 4.9 Blackout

- Button: 148 × 32, top bar, right edge. Rest: 1 px `danger` border, `danger` text `BLACKOUT`, a key cap `B`. Hover: `danger` 16 % fill.
- On: solid `danger` fill, text `BLACKOUT ON` in `#0B0C0E`, and a 3 px `danger` line along the very top of the window (0, 0, 1440 × 3). Every chip shows Blackout. The hint row turns red.
- Keys: `B` when no text field has focus; `⌘/Ctrl+B` always, including while typing. Works in Map, Room and Show, and while Show is locked.
- Latency: applied on the next output frame, no fade. A fade is a show feature for later, never the panic path.
- Not saved to the project (already fixed). On launch the app is never blacked out. `lumencast-cli run --start-blacked-out` can exist for watchdog restarts (v0.2).
- External clients may always turn blackout on and off, including in Show.

### 4.10 Autosave, backups, revert calibration

- **Autosave:** when dirty, write `{name}.ron.autosave` beside the project every 30 s and when entering Show. For an untitled project, write to the app data folder. The real file is only written by Save. Writes are atomic (temp file, then rename).
- **Recovery:** on launch, if an autosave is newer than its project, a non-modal bar under the Outputs strip: `Lumencast closed without saving. Restore your work from 21:07?  [Restore] [Discard]`. Nothing else is blocked.
- **Backups:** every Save and every entry into Show copies the previous file to `{name}.backups/{name} 2026-12-15 21-03-10.ron`. Keep the newest 30. Project menu → `Backups…` lists them with time and a one-line summary (`2 projectors · 5 surfaces`), with `Open copy` and `Show in folder`.
- **Revert calibration** (per projector, from the chip popover): a list of backups, newest first. Choosing one replaces **only this projector's surface shapes** (points), not sources and not other projectors. One undo step. Toast: `P2 calibration restored from 21:03 · Undo`. This is the under-a-minute bump recovery Tomasz asked for (§9.7).
- **External change:** if the project file changes on disk while open, a bar: `gig.ron was changed outside Lumencast.  [Reload] [Keep mine]`. Never overwrite silently (Alex #11, editor side).

### 4.11 Show view (lock)

Entering: click `Show` or press `3`. No confirm. The project is autosaved and backed up on entry.

Layout: top bar and bottom bar unchanged in size. The Outputs strip, left panel and hint row are replaced by one stage (1440 × 820, from y = 48).

```
+------------------------------------------------------------------------------------------------------+
| (L) openday.ron   [Saved]              [  Map  |  Room  | *Show* ]                    [ BLACKOUT B ]   |
+------------------------------------------------------------------------------------------------------+
|                                                                                                      |
|   SHOW                                                                    Running 01:12:40           |
|   Locked                                                                                             |
|                                                                                                      |
|   +--------------------------------------+     +--------------------------------------+              |
|   |                                      |     |                                      |              |
|   |        live output, P1               |     |        live output, P2               |              |
|   |                                      |     |                                      |              |
|   +--------------------------------------+     +--------------------------------------+              |
|   P1  Projector 1                              P2  Projector 2                                       |
|   LIVE · EPSON PJ · 1920x1200                  MISSING · EPSON PJ is not connected                   |
|                                                                                                      |
|                              [  Hold to unlock  ]                                                    |
|                                                                                                      |
+------------------------------------------------------------------------------------------------------+
| All good · camera FaceTime HD 30 fps                                             [agents: read-only] |
+------------------------------------------------------------------------------------------------------+
```

- Headline `SHOW` 40 px Unbounded 600; under it `Locked` 15 px `text-2`. Right: `Running 01:12:40` in mono 15.
- One live thumbnail per projector, 16:9, as large as fits in a row (two projectors: 560 × 315 each; one: 880 × 495). Under each: id + name (15 px Medium) and a state line in the chip vocabulary, state word in caps.
- `Hold to unlock`: 240 × 44, hold 0.8 s (a ring fills), or `⌘/Ctrl+L`. Returns to Map.
- What is disabled: all editing, Delete, drawing, undo/redo, file open, drag and drop, the command field. `Esc` does nothing, on the editor and on every output window. Closing the main window asks `Stop the show and quit?  [Keep running] [Quit]`.
- What still works: Blackout (`B`), view the thumbnails, the health text.
- External clients (socket, MCP): read tools, snapshots and blackout only. Any mutation replies `the show is locked; unlock it in the editor to make changes`.
- Advanced adds under each thumbnail: `60.0 fps · 3.1 ms`.
- A lost display in Show: the output keeps running in a hidden state and re-attaches fullscreen when the display returns; the thumbnail's state line says `MISSING · waiting for EPSON PJ`. No dialog, ever.

### 4.12 State catalogue (Map view)

| State | Top bar | Outputs strip | Left panel | Hint row / stage | Bottom bar |
|---|---|---|---|---|---|
| Empty project (no surfaces) | normal | chip Preview or Live | Surfaces list replaced by `No surfaces yet.`; Look shows the select-a-surface line; Duplicate and `…` disabled | empty-projector block on the raster card | `Ready` |
| Selected | normal | selected chip outlined | row highlighted, Look filled | selected hint, white outline, handles | — |
| Drawing | tool highlighted | — | list dimmed to 60 % | drawing hints, crosshair | — |
| Warning | — | chip amber, Health `1 warning` | — | — | — |
| Missing display | — | chip `Missing`, amber; bar under the strip: `EPSON PJ is not connected. Projector 2 is showing in a preview window.  [Choose display]` (dismissable; stays in Health) | — | — | — |
| Blackout | red button, red top line | all chips Blackout | — | red hint, raster veil | — |
| Live | — | chip `Live`, green dot | — | raster border turns `live` green, 1 px | — |
| Show | see 4.11 | | | | |
| Agent waiting | — | consent bar under the strip (§7) | — | — | chip `Claude Code wants to connect` violet |
| Agent connected | — | — | touched rows show a violet dot for 3 s | touched surface flashes | chip `Claude Code · 4 changes` |
| Unsaved | name with ` •`, `Save` lit | — | — | — | — |
| Recovery available | — | recovery bar under the strip | — | — | — |
| File load error | — | — | — | — | `Could not open show.ron: not a Lumencast project.` red, plus the same text in a toast |

Only one bar is shown under the strip at a time (40 px, overlaying the top of the hint row and stage, never pushing layout). Priority: recovery, consent, missing display, external change.

### 4.13 Room view (changes only)

- Left panel upper section is still SURFACES. Lower section: LOOK when a surface is selected; otherwise `PROJECTOR · P2 in the room`.
- Sliders, in this order and wording: `Distance from wall (m)`, `Height (m)`, `Left / right (m)`, `Turn (°)`, `Tilt (°)`, `Lens`: dropdown `Standard (1.5)`, `Short throw (0.8)`, `Ultra short (0.4)`, `Long (2.0)`, `Custom…`. Advanced shows the raw `Throw ratio` number, `Lens shift`, `Room light` and `Load 3D model…`.
- A read-only line under Lens: `Image on the wall: 2.17 m × 1.36 m`. This is the number Helen and Priya actually want.
- Default lighting raised so walls and floor are readable (`Room light` default 0.35, floor grid in `line`). Frustum lines in `text-3`, the selected projector's in `accent`; labels `P1`, `P2` at each lens.
- "Room only" is no longer a label here; it is an option in the output popover.

---

## 5. Visual language

Dark only for v0.1. Typography first, one accent, colour reserved for state.

### 5.1 Type

Families (all SIL OFL 1.1, bundled as variable TTFs; egui has no synthetic weights, so each weight is its own family with variation coordinates):

| Family name in egui | File | Use |
|---|---|---|
| `Proportional` (default) | Inter, `wght` 400, `opsz` 14 | all interface text |
| `Name("medium")` | Inter, `wght` 500, `opsz` 14 | names, buttons, chips |
| `Name("semibold")` | Inter, `wght` 600, `opsz` 14 | headlines and emphasized controls |
| `Name("display")` | Unbounded, `wght` 600 | wordmark, first-run title, `SHOW`, canvas `BLACKOUT` |
| `Monospace` | Geist Mono, `wght` 400 | ids, numbers, coordinates, resolution, console, timers |

Keep the bundled icon font as a fallback in each family so icons render inline; its subset is remapped to U+F000..U+F01D because Inter uses Phosphor's original private-use codepoints for alternate glyphs. Inter follows the display and monospace families for symbols they lack (including ⌘, ⇧ and ⌥); egui's own fonts remain last.

| Token | Size / line | Family | Use |
|---|---|---|---|
| `display` | 40 / 44 | display | `SHOW`, canvas `BLACKOUT` |
| `display-title` | 28 / 32 | display | wordmark and first-run headline |
| `title` | 28 / 32 | semibold | empty-state and overlay headlines |
| `emphasis` | 15 / 20 | medium | project name, Show thumbnails, popover titles |
| `body` | 13.5 / 18 | regular | everything else |
| `button` | 13.5 / 18 | medium | buttons, chips, segmented controls |
| `caption` | 11.5 / 15 | regular | helper text, canvas labels |
| `overline` | 11 / 15 | semibold, uppercase, letter-spacing +0.66 (+6%) | section labels |
| `mono` | 12 / 16 | mono | readouts, ids, console |

The hierarchy is deliberately two-level: almost everything is 13.5 px, and each screen has at most one thing at 28 or 40 px. Section headings are small overlines, not the 20 px grey titles in today's build. Unbounded is display type only, never body text or controls.

egui mapping: `TextStyle::Body` 13.5, `Button` 13.5 (medium via `RichText::family`), `Small` 11.5, `Heading` 28 (semibold), `Monospace` 12, plus `TextStyle::Name("display")` 40 and `Name("emphasis")` 15. Letter spacing through `TextFormat::extra_letter_spacing`. egui 0.38 supports variation coordinates but not OpenType feature selection, so `tnum` cannot be forced; numeric readouts use Geist Mono.

### 5.2 Colour tokens

| Token | Hex | Use |
|---|---|---|
| `bg-0` | `#0B0C0E` | stage surround, window background |
| `bg-1` | `#121417` | bars, panels |
| `bg-2` | `#1A1D21` | inputs, buttons at rest, chips |
| `bg-3` | `#242830` | hover, selected rows |
| `raster` | `#000000` | projector raster only |
| `line` | `#262A31` | hairlines |
| `line-strong` | `#3A404A` | raster border, input borders on focus-less emphasis |
| `text-1` | `#ECEEF1` | primary text |
| `text-2` | `#A3AAB5` | secondary text, hints |
| `text-3` | `#6C737E` | labels, disabled, ids |
| `accent` | `#3CD6F5` | selection, focus ring, active tool, primary button |
| `accent-dim` | `#0F3A45` | fill behind accent text |
| `on-accent` | `#06181D` | text on an accent fill |
| `live` | `#3DDC84` | output is on a real display |
| `warn` | `#FFB224` | missing display, slow, camera lost, folded shape |
| `warn-dim` | `#3D2C08` | warning bar fill |
| `danger` | `#FF4D4D` | blackout, errors, destructive text |
| `danger-dim` | `#3F1416` | hover fill for danger |
| `agent` | `#A78BFA` | anything an agent did or wants |
| `agent-dim` | `#2A2245` | consent bar fill |
| `handle-tl` / `tr` / `br` / `bl` | `#FF3B30` / `#34C759` / `#0A84FF` / `#FFD60A` | corner handles; must stay matched to the test card |
| `outline` | `#FFFFFF` over `#000000` | selection outline on the stage |

Rules:
1. Saturated colour means state. `accent` = "this is selected or will act". `live`, `warn`, `danger`, `agent` mean only what the table says. No decorative colour, no gradients.
2. `accent` never appears on the stage. The stage belongs to the content and the four handle colours.
3. Every coloured state also has a word or an icon.
4. Contrast: `text-1` on `bg-1` is about 15:1; `text-2` on `bg-1` about 7.5:1; `text-3` is for non-essential text only.

"Cyber core", applied with restraint: mono numerals for every measured value, the thin accent focus ring, the hatch on blackout chips, and the raster test card itself. No scanlines, no glow, no glitch.

egui mapping: `Visuals::dark()` then `panel_fill = bg-1`, `window_fill = bg-1`, `extreme_bg_color = bg-0` (text fields use `bg-2` via a frame), `faint_bg_color = bg-2`, `widgets.noninteractive.bg_stroke = (1, line)`, `widgets.inactive.{weak_bg_fill, bg_fill} = bg-2`, `widgets.hovered.* = bg-3` with `fg_stroke = text-1`, `widgets.active.* = accent-dim`, `selection.bg_fill = accent-dim`, `selection.stroke = (1, accent)`, `hyperlink_color = accent`, `warn_fg_color = warn`, `error_fg_color = danger`, `override_text_color = None` with `widgets.*.fg_stroke` set from `text-1`/`text-2`. Put all tokens in one `theme.rs` as `pub const`s and build `Style` from them once; no `Color32::from_gray` literals elsewhere. (Field names should be checked against egui 0.38, which renamed several.)

### 5.3 Spacing, size, radius

- Base unit 4. Allowed gaps: 4, 8, 12, 16, 24, 32.
- Panel padding 16. Row gap 8. Section gap 24 with a hairline at 12.
- Control height 32 (28 inside popovers and list footers). List rows 36. Top bar 48, strip 56, hint 32, bottom 32.
- Radius: 6 for controls and previews, 8 for chips and popovers, 2 for the raster border, full for dots and switches.
- Strokes: 1 px hairlines; 1.5 px for selection; 3 px for handle rings and the blackout line.
- Minimum hit target 32 × 32 everywhere; handles 32 on a 22 px ring.
- egui: `spacing.item_spacing = (8, 8)`, `button_padding = (12, 7)`, `interact_size.y = 32`, `window_margin = 16`, `menu_margin = 8`, `slider_width = 168`, `icon_width = 16`, `scroll.bar_width = 6`, floating scroll bars on.

### 5.4 Icons

- One family, one weight, 16 px, 1.5 px stroke look: use the already-bundled icon font. If the choice is still open, Phosphor Regular (MIT, available as `egui-phosphor`).
- Icons accompany a label in the left panel and the top bar. Icon-only is allowed for exactly four things: Undo, Redo, the eye toggle, the `…` overflow. Each has a tooltip with its shortcut.
- Fixed vocabulary: cursor (Adjust), rectangle, pen (Draw shape), eye / eye-slash, copy (Duplicate), dots-three, monitor (preview), projector-screen (display), cube (Room only), camera, image, waveform or grid (pattern), lock / lock-open, warning, check-circle, robot or plugs-connected (agent).
- No emoji, no multi-colour icons. Icons take the colour of their text.

### 5.5 Motion

1. Nothing moves unless it explains a change of state.
2. Hover and press: 80 ms. Popovers, bars, toasts: 120 ms fade plus 4 px slide. Chip state colour: 160 ms. Use `ctx.animate_bool_with_time`.
3. Blackout, the stage, corner dragging and Show thumbnails are never animated or eased. Zero added latency on anything that shows projector pixels.
4. The Live dot pulses once on entering Live. No looping animations anywhere in the chrome.
5. Agent flash: 600 ms violet outline, linear fade.
6. Toasts last 8 s, stack bottom-left above the bottom bar, at most three.
7. The editor repaints continuously already; no animation may depend on, or change, the output frame pacing.

---

## 6. Onboarding without a tour

Principle: no carousel, no coach marks, no modal that must be dismissed. A new user gets a working, lit sample and three inline prompts that disappear as they are completed.

### 6.1 First run (one screen, one question)
Shown only when there is no recent project and no file argument. Full window, `bg-0`.

- Headline (28 px Unbounded 600): `Where should the light go?`
- Sub-line (13 px `text-2`): `You can change this any time.`
- Cards, 320 × 120, in a row, one per choice:
  - one per connected non-primary display: title = display name, line 2 = `1920×1200`, line 3 = `Projector`; the first is pre-selected.
  - `This screen` · `Practice in a preview window` · `No projector needed`
- If displays are mirrored: an amber line above the cards: `Your displays are mirrored, so the projector can't be used separately.  How to switch to extended`.
- If no projector is found, a line below: `No projector found. Plug one in and it appears here.` The list refreshes every 3 s (the display poll already exists).
- Primary button: `Start` (Enter). Text link: `Open a project…`.

`Start` opens the sample "Boxes and wall" as an untitled project (one wall quad on the test card, two box-face quads, the default room already contains a box) with the chosen output, and begins the first-light path.

### 6.2 First-light path (three steps, in the hint row)
Shown as a prefix in the hint row, with three 6 px dots at the row's right edge. Each step completes from real actions, in any order, and never blocks anything.

| Step | Hint text | Completes when |
|---|---|---|
| 1 of 3 | `Drag each coloured corner onto the matching corner of your wall.` | any corner has been moved |
| 2 of 3 | `Choose what this surface shows: open Source in the panel on the left.` | Source or pattern changed |
| 3 of 3 | `Ready for an audience? Press Show to lock everything.` | Show entered once, or the step is dismissed with its small `×` |

After step 3 the row reads `First light done. The sample is yours: save it or start a new project.` for 8 s and the path never appears again (flag stored per machine). `New` gives a project with one projector and no surfaces, which lands in the empty state.

### 6.3 Inline empty states
- No surfaces: on-raster block (4.7).
- Nothing selected: Look shows one line.
- Image with no file: the drop zone is the instruction.
- Camera: the permission, missing and starting states in 4.5.
- Room with no placement changes yet: one line under the sliders, `Type the real distance to your wall to see the true image size.`

### 6.4 Show-day checks, not a checklist panel
Priya asked for a checklist (§8). A separate panel is one more thing to look at, so the checks live in the Health pill (4.4), which the user already watches: displays extended, display connected, output frame rate, camera available, saved, sleep. Only items the app can verify are listed. Advice the app cannot verify (projector keystone off, native resolution) goes in the docs and on the Identify card as one line: `Tip: turn off keystone on the projector and use its native resolution.`

### 6.5 The real onboarding
A signed download per platform. Not needed for the founder's own show; a hard requirement before Product Hunt (§8b).

---

## 7. Agent and MCP experience in the editor

Goal: an agent is a visible collaborator whose every step is shown, undoable and lockable. Nothing agent-related is visible until something connects, which satisfies Helen (#12, #14).

### 7.1 The agent chip (bottom bar, right)
| State | Wording | Colour |
|---|---|---|
| Listening, nothing connected | `Agents: off` in Simple (nothing shown if agent access is disabled in Settings); Advanced: `Control 127.0.0.1:7878` | `text-3` |
| Waiting for consent | `Claude Code wants to connect` | `agent` |
| Connected, read-only | `Claude Code · read-only` | `agent` |
| Connected, can edit | `Claude Code · 4 changes` | `agent` |
| Show locked | `Agents: read-only` | `text-3` |
| Port busy / failed | `Control port busy` | `warn` |

Click opens the activity popover (7.4).

### 7.2 Consent
First mutating call from a client that has not been allowed in this session shows the bar under the Outputs strip (fill `agent-dim`):

`Claude Code wants to change this project.   [Allow]  [View only]  [Deny]`

- The client name comes from the MCP `initialize` clientInfo, or `A local program` for a raw socket client.
- Reads and snapshots never need consent (they are local and harmless).
- Until answered, mutations reply `waiting for permission in the Lumencast editor`.
- The answer lasts for the session. Settings has `Always allow local agents on this computer` for people like Kenji whose TouchDesigner script reconnects all night, and `Turn off agent access` for Helen. Default: on, loopback only, consent required.
- The bar is non-modal; the human can keep working.

### 7.3 What an agent change looks like
- The touched surface flashes `agent` violet on the stage for 600 ms; its list row shows a violet dot for 3 s. In Room view the same surface flashes.
- The bottom-left event text reads `Claude Code: moved Box front`.
- Every agent command is one step on the normal undo stack (already how the editor's control drain should work; must be verified). ⌘Z undoes it like any other change.
- A batch from one tool call is one step.

### 7.4 Activity popover (360 px, from the chip)
```
 Claude Code · can edit                [View only] [Disconnect]
 ---------------------------------------------------------------
 21:18:07  added  S5 "Left half" on P2
 21:18:09  look   S5 → Pulse, blue
 21:18:10  looked at P2 output
 21:18:31  moved  S5
 ---------------------------------------------------------------
 [ Undo all 3 changes ]
```
- Last 50 entries, mono timestamps, plain verbs. Reads are listed in `text-3`.
- `Undo all N changes` reverts to the state before the agent's first change in this session, as one redo-able step.
- In Advanced the same list includes raw socket commands and replies (Kenji's command log, 4a.9 and §10.7).

### 7.5 Safety rules
1. Show view makes all external clients read-only except blackout (4.11).
2. No tool runs code or writes arbitrary files (already true; keep it).
3. The editor never loses a human edit to a stale client: mutations apply to the editor's in-memory project on the UI thread, in order. The offline `--project` path must refuse to write when the file changed on disk (Alex #11), which is a CLI/MCP fix, listed in §8.
4. AI content generation (bring your own key) is separate from agent control and stays off until a key is added. Settings shows one line at the top: `AI: off. Nothing leaves this computer.` or `AI: on · Anthropic · prompts are sent to api.anthropic.com`.

### 7.6 Compared with TDMCP
TDMCP sets the bar on consent naming the client, undo per step and flash-on-touch. Lumencast matches those three, and goes further on two: no code-execution tool at all, and a lock that makes agents read-only during a show. It does not copy TDMCP's larger tool count.

---

## 8. Implementation plan

Effort: S = half a day or less, M = one to two days, L = three to four days. Eleven days remain. Section (a) is about nine working days of one focused engineer if nothing slips, so anything below A8 is cut first.

### 8a. Before Space Carnival (15 Dec), ranked by impact over effort

**A1. Camera source and "React to movement"** · L · the show itself
Why: the founder's show is an interactive webcam projection and the code has no camera path. Priya's whole brief (§9.2); UV 2.7 says a plain webcam is the realistic baseline.
Scope: `Source` gains `Camera { device, mirror }`; a capture thread delivers the latest frame to a GPU texture that feeds the existing content-texture stage; movement = mean absolute frame difference on a 64 × 36 greyscale downsample, smoothed, exposed as one 0..1 value per camera; `react` on a surface maps that value to brightness, speed or size. No pose tracking, no background removal.
Acceptance:
- On the show laptop, a surface with Source = Camera shows the live picture warped, at 25 fps or better, with glass-to-wall delay under 150 ms (measured by filming a clap).
- With React on a Plasma surface, standing still gives the Rest level and waving raises the meter above 70 %.
- The OS camera prompt appears when the user presses `Allow camera` in the editor, never over a fullscreen output.
- Unplugging the camera mid-run holds the last frame, shows the amber state and a health warning, and does not drop an output frame; re-plugging resumes within 5 s.
- A 4-hour soak with camera, two surfaces and a real projector ends with no crash and memory within 10 % of the 10-minute mark.
- Commands exist and round-trip in the `.ron`: e.g. `source S1 camera`, `react S1 on brightness`.

**A2. Blackout button, hotkey and no accidental exit** · S
Why: Priya #5, Diego #9, Tomasz #3, Helen #8.
Acceptance: Blackout is in the top bar at the far right in every view; `B` (not typing) and ⌘/Ctrl+B toggle it within one output frame; the top line and chips turn red; Remove projector is no longer adjacent (it is in the chip popover with an undo toast); pressing Esc on an output window in Show does nothing.

**A3. Show view (lock)** · M
Why: asked for by all six; Helen §9.3; Kenji §9 show lock.
Acceptance: `Show` / `3` enters; no pointer or key input can change the project (fuzz test: 500 random clicks and key presses leave the project byte-identical); thumbnails update live with state lines; `Hold to unlock` and ⌘/Ctrl+L return to Map; socket and MCP mutations are refused with the locked message while blackout still works; entering Show writes an autosave and a backup.

**A4. Autosave, backups, recovery, revert calibration** · M
Why: Tomasz step 10 and §9.7; Diego §8; HJ: lost work is the strongest negative peak.
Acceptance: killing the process (`kill -9`) after an unsaved edit and relaunching offers Restore and brings back the edit; each Save produces a timestamped backup, pruned to 30; Revert calibration on P2 restores only P2's points, as one undo step, in under 60 s from bump to fixed; an external change to the open file produces the Reload / Keep mine bar.

**A5. Outputs strip replaces the Projectors section** · M
Why: Diego §8, Tomasz §8 and §9.6, Kenji §9; T4.
Acceptance: a chip per projector with name, display, resolution and state word; the seven states in 4.4 render correctly (snapshot tests per state); the popover contains Send to, Resolution, Identify, per-projector blackout, Revert, Remove; the strings "Virtual window on this screen", "Reopen virtual window" and the "Room only" label no longer exist in the UI; with a display unplugged while Live, the chip goes to Missing within 3 s and returns to Live fullscreen within 3 s of re-plugging, with no restart.

**A6. Visual language pass** · M
Why: HJ §1: the 50 ms impression. Five of six locked "clean, generic, fragile".
Acceptance: Inter, Geist Mono and Unbounded bundled; all colours come from `theme.rs`; region sizes match 4.1 at 1440 × 900 within 1 px; section labels are overlines; the selection outline is white; no default-egui blue remains; screenshots 01–06 regenerated.

**A7. Stability rule, hint row and bottom bar** · S
Why: Diego min 14–17; HJ Scarr 2011; Priya #6.
Acceptance: the snapshot test in 3.4 passes (toggling Advanced moves no Simple control and does not change the stage rect); the console is in the bottom bar's middle slot; there is exactly one hint line; the placeholder command is tested against a default project.

**A8. Image source with drag and drop** · S
Why: cheapest route to "my own content" for the show and for Priya (§9.1); it reuses the texture path built for A1.
Acceptance: dropping a PNG or JPG on a surface shows it warped in the editor, the output and `render`; the path is stored relative to the project when possible; a missing file shows the amber Locate state and never a black or crashed output.

**A9. Identify and the raster test card; empty state on the raster** · S
Why: Tomasz #11 and §8; Priya #7.
Acceptance: Identify shows name, id, resolution and a running frame counter over the full raster for 5 s; a projector with no surfaces shows the raster card on its output and the empty-state block in the editor.

**A10. First run and sample project** · S
Why: HJ: tours are skipped, a lit example is not. Needed for Product Hunt, useful as the founder's own setup path.
Acceptance: with no recent file the first-run question appears, lists real displays by name, warns on mirrored displays; `Start` opens the sample with the test card visible on the chosen output in under 2 s; the three-step path advances from real actions and never returns once finished.

**A11. Agent chip and consent bar** · S, cut first if time runs out
Why: Alex §9.6; Kenji #5. Low risk for the show because A3 already locks agents out.
Acceptance: the chip shows the port in Advanced and the client name when connected; the first mutation from a new client waits for Allow / View only / Deny; agent changes flash violet and undo with ⌘Z.

**Rehearsal gate (not a feature):** by 12 December, run the actual show file on the actual laptop, projector and camera for four hours, including one projector unplug, one camera unplug, one blackout, and one cold start with the lid closed and reopened. Fix only what that run breaks. Freeze features on the 12th.

**Explicitly not before the show**

| Request | Decision | Reasoning |
|---|---|---|
| Video files | v0.2, first item | Five reviewers want it, but it needs a decoder dependency (ffmpeg or platform APIs) with real crash and packaging risk. UV finding 2: capture and codec paths are where competitors crash in shows. The founder's show is camera plus generators; a still image covers branding. Do not put a new decoder into a show eleven days out |
| Spout / Syphon / NDI | v0.2 | Entry ticket for Diego and Kenji, irrelevant to this show. Three platform-specific paths |
| MIDI learn | v0.3 | Diego only. Needs a mappable-parameter model first |
| OSC | v0.2 | Small (UDP in, mirrors the text commands) and unlocks Kenji and Diego; still not needed on the 15th |
| Edge blending | v0.3 | Tomasz's deal-breaker, but it is a blending pipeline plus tuning UI. If the Space Carnival rig has two projectors, butt them edge to edge or keep them on separate objects; do not overlap |
| Mesh warp, masks, curves | later | Helen #3, Tomasz. Polygons cover the show |
| Audio or BPM reactivity | v0.2 | Reuses A1's "one 0..1 value drives a parameter" design with a microphone level; cheap after A1, but untested audio capture is a new failure path this week |
| Installers | v0.2, launch gate | The founder builds from source for the show |
| Rig overview (all rasters on one stage) | v0.2 | Show view thumbnails cover awareness for now |
| Agent undo offline, clobber fix | v0.2 | Not on the show path; agents are locked out in Show |

### 8b. v0.2: the Product Hunt build (January)

| # | Item | Effort | Acceptance |
|---|---|---|---|
| B1 | Signed installers: macOS `.dmg` (notarised), Windows `.msi` and portable zip, Linux AppImage; download button first in the README | L | a clean machine with no Rust runs the app offline in under 5 minutes from the download page |
| B2 | Video file source (H.264 and HAP or ProRes), looped, in sync across projectors | L | a 12-minute 1080p file loops for 8 hours on two outputs with no visible jump at the loop and under one frame of drift |
| B3 | Stream source: Syphon (macOS), Spout (Windows), NDI | L | `source S1 stream "TD_main"` shows a TouchDesigner output warped at 60 fps; a lost stream holds the last frame with an amber badge |
| B4 | Offline safety for agents and CLI: `undo`, history journal, refuse to write when the file changed on disk, mutations return the new object, errors list valid ids | M | Alex's tests #9, #10, #11 all pass as he specified |
| B5 | OSC in, mirroring the text commands, plus JSON `get` on the socket | M | an OSC Out CHOP moves `/lumencast/surface/S2/corner/1` at 60 Hz with no bridge; `get project` matches MCP `get_project` |
| B6 | Unattended mode: `run --log-file`, `--start-blacked-out`, wait-for-display, documented exit codes, a "Start with this computer" switch, docs page | M | pulling the power on a show PC with no operator brings the wall back by itself; a timestamped log shows what happened |
| B7 | Rig overview: `One · All` toggle on the stage, all rasters side by side, overlap shaded with width in px and % | M | two overlapping projectors show a labelled overlap band; clicking a raster focuses it |
| B8 | Agent activity popover, `Undo all`, View only, Settings switches, AI status line | S | per 7.4 and 7.5 |
| B9 | Microphone level as a React input (`React to sound`) | S | Pulse brightens on a kick drum with under 50 ms delay |
| B10 | Room for beginners and sign-off: room size in metres, box size, person silhouette, Lens presets, image-size readout, `Export image…` | M | Priya types her hall and box sizes without a `.glb`; Helen pastes an exported still into a board paper |
| B11 | Health actions: keep awake, mirrored-display guide, sleep and notification checks | S | each health row with an action resolves its own warning |
| B12 | Root README: honest "what it does not do yet", MCP section, support contact | S | README and `exec help` are generated from the same source and match in CI |

### 8c. Later

| Item | Acceptance |
|---|---|
| Edge blending (soft edge, gamma, black level), auto-detected from overlap | two projectors overlapping 15 % show no bright band on a grey field |
| Mesh warp, bezier edges, masks | a curved arch is mapped with under 5 px error at the edges |
| MIDI and OSC learn | click Learn, click a slider, turn a knob; the mapping survives a restart |
| BPM: tap, Ableton Link, MIDI clock; beat-relative Speed | Pulse lands on the beat for 10 minutes without drift |
| Per-surface crop from one large source | one 4K stream feeds 12 surfaces at 60 fps |
| Surface layout template export (PNG / SVG per projector) | an animator gets a template that lines up when re-imported |
| Camera-assisted calibration | a bumped projector is re-aligned in under 2 minutes with a webcam |
| Light theme, localisation | — |
| Paid support partners and an LTS line | Helen can put a named provider and a response time in a contract |
| Linux headless player images (Pi 5, Jetson) | boots to show from power-on with no display manager |
| Mobile companion for walk-the-room alignment (v1.6+) | nudge a corner from a phone at the surface |

---

## 9. Six prompts for Google Stitch

Shared style block (paste at the top of each prompt):

> Desktop app UI, 1440×900, dark theme. Product: Lumencast, a projection-mapping tool. Style: restrained, typography-first, technical. Fonts: Inter for all UI text, Geist Mono for numbers and ids, Unbounded for display titles only. Background #0B0C0E, panels #121417, controls #1A1D21, hairlines #262A31, text #ECEEF1, secondary text #A3AAB5, labels #6C737E. One accent only: cyan #3CD6F5 for selection and focus. State colours used sparingly: green #3DDC84 means live, amber #FFB224 means warning, red #FF4D4D means blackout, violet #A78BFA means AI agent. 13.5px body text, small 11px uppercase letter-spaced section labels, at most one large headline per screen. 6px corner radius on controls, 8px on chips. Flat, no gradients, no glow, no drop shadows, no decorative illustration, generous empty space. Thin line icons, 16px.

**1. Map screen, Simple**
> [style block] Main editing screen. Top bar 48px: small logo mark, file name "openday.ron", a dim "Saved" button, undo and redo icons, a centred segmented control "Map | Room | Show" with Map active, an "Advanced" switch turned off, and at the far right an outlined red button "BLACKOUT" with a small key cap "B". Below it a 56px strip with one rounded chip reading "P1  Projector 1 · EPSON PJ · 1920×1200 · Live" with a green dot and a cyan outline, a ghost button "+ Projector", and at the right a quiet pill "All good". Left panel 312px wide with two sections. Section "SURFACES": three buttons "Adjust", "Rectangle", "Draw shape" (Adjust active), then a list of three rows, each with an eye icon, a dim mono id (S1, S2, S3), a name (Wall, Box front, Box top) and a small source icon; "Box front" is selected. Below the list: "Duplicate" and a "…" button. Section "LOOK · Box front": a 16:9 live preview, a segmented control "Pattern | Image | Camera" with Camera active, a dropdown "FaceTime HD", a switch "React to movement" turned on, a thin movement meter, sliders "Sensitivity" and "Brightness". The large central area is near-black with a thin hint line at the top: "Drag a coloured corner to fit · drag inside to move · arrows nudge". Centred in it, a black 16:9 projector frame with a thin grey border containing three quadrilaterals: a large wall showing a broadcast test card grid, and two smaller box faces. The selected one has a thin white outline and four ring handles at its corners coloured red (top-left), green (top-right), blue (bottom-right), yellow (bottom-left). Bottom bar 32px: "Ready" on the left, a small chip "FaceTime HD · 30 fps" on the right.

**2. Map screen, Advanced (identical layout)**
> [style block] Exactly the same screen and layout as the Simple Map screen: same top bar, same output strip, same left panel width, same canvas position. Differences only: the "Advanced" switch is on; the output chip reads "… · Live · 60 fps"; a second chip "P2  Projector 2 · EPSON PJ · Missing" with an amber dot and amber border; the pill at the right reads "1 warning" in amber. At the bottom of the LOOK section, under a hairline and a small "ADVANCED" label, add an "Opacity" slider and a compact "Points" table with rows TL, TR, BR, BL and x / y pixel values in monospace. The hint line above the canvas also shows, right-aligned in monospace: "S2 · TL   x 112   y 74 px      ←→ 1 px · Shift 10 px". The bottom bar's middle is a monospace command field with placeholder "Type a command, e.g. pattern S1 plasma · help lists all", and at the right a chip "Control 127.0.0.1:7878". Nothing else moves.

**3. Room view**
> [style block] Same top bar with "Room" active in the segmented control, same output strip with two chips "P1 … Preview" and "P2 … Room only" (P2 selected). Left panel 312px: section "SURFACES" as a short list; section "PROJECTOR · P2 in the room" with labelled sliders and numeric fields: "Distance from wall (m)" 2.6, "Height (m)" 1.40, "Left / right (m)" 1.1, "Turn (°)" 0, "Tilt (°)" −6, a dropdown "Lens" set to "Standard (1.5)", and a quiet read-only line "Image on the wall: 2.17 m × 1.36 m". The main area is a calm 3D view of a simple room: dark grey floor with a subtle grid, a lighter grey back wall, one white box standing in front of the wall. Two small projector bodies sit in the foreground labelled "P1" and "P2", each with thin wireframe beam lines reaching the wall; the selected projector's beam lines are cyan, the other's grey. The projected image is visible on the wall and wraps onto the box face: a test card grid and concentric cyan rings. Readable, softly lit, not a black void. Hint line at the top: "Drag to orbit · scroll to zoom · drag a point along the wall · Shift-drag a projector to move it".

**4. Show mode (locked)**
> [style block] Locked performance screen. Same 48px top bar with "Show" active and the red-outlined "BLACKOUT  B" button at the far right; no output strip, no side panel. Main area is mostly empty near-black. Top-left: a very large bold headline "SHOW" (40px) with the word "Locked" beneath it in grey. Top-right: "Running 01:12:40" in monospace. Centre: two large 16:9 live thumbnails side by side with thin borders, one showing a colourful mapped wall pattern, the other a camera-driven abstract pattern. Under the first: "P1  Projector 1" and a line "LIVE · EPSON PJ · 1920×1200" with a green dot. Under the second: "P2  Projector 2" and "MISSING · waiting for EPSON PJ" in amber. Below, centred, one quiet outlined button "Hold to unlock" with a lock icon. Bottom bar: "All good · camera FaceTime HD 30 fps" on the left, "Agents: read-only" on the right. Extremely sparse; the thumbnails and the Blackout button are the only strong elements.

**5. First run**
> [style block] First-launch screen, full window, no panels, no toolbar except a small logo mark at top-left. Vertically centred content, left-aligned in a 720px column. Large bold headline (28px): "Where should the light go?" Beneath it in grey: "You can change this any time." Then a row of two cards, 320×120 each, with thin borders: the first is selected with a cyan outline and reads "EPSON PJ", "1920×1200", "Projector" with a small projector icon; the second reads "This screen", "Practice in a preview window", "No projector needed" with a monitor icon. Below the cards a single primary button filled cyan with dark text: "Start", and beside it a plain text link "Open a project…". Nothing else on the screen. No illustrations, no step indicators, no carousel.

**6. Empty state (new project, no surfaces)**
> [style block] The Map screen layout (48px top bar, 56px output strip with one chip "P1  Projector 1 · Preview window · 1920×1080 · Preview" and a grey dot, 312px left panel, bottom bar), but the project is empty. Left panel: section "SURFACES" with the three tool buttons and the single grey line "No surfaces yet."; "Duplicate" and "…" are disabled; section "LOOK" contains only the grey line "Select a surface to choose what it shows." The hint line reads "No surfaces yet. Press Rectangle and drag around your wall or object." In the canvas, the black 16:9 projector frame shows a very dim full-frame alignment grid with a centre cross and edge tick marks, and the small monospace text "P1 · Projector 1 · 1920×1080" in a corner. Centred over it: a bold 28px headline "Draw your first surface", one grey line "Drag a rectangle around the wall or object you want to light.", a cyan primary button "Rectangle" with a key cap "R", and a text button "Draw shape" with a key cap "P". Calm and nearly empty.

---

## Appendix: open questions for the founder

1. How many projectors at Space Carnival, and do their images overlap? This spec assumes one projector, or two that do not overlap. If they overlap on one surface, the plan needs a hard-edge split, not blending.
2. Which camera, and where is it relative to the audience? Frame-difference movement works from any angle; anything needing body position does not fit in eleven days.
3. Which machine runs the show, and has it run the current build against the real projector for an hour yet? If not, do that before any item in §8a.
