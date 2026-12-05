# Shortcuts

One page, printable. The same list is in the app: press **?** (or **Help ▸ Keyboard Shortcuts**, or the **?** button in the top bar) and type in its search box to filter it.

`⌘` is Command on macOS; on Windows and Linux the same keys use Ctrl (`⌘S` is `Ctrl+S`). `⇧` is Shift, `⌥` is Alt (Option), `⌃` is Control.

## When keys work

- Single keys (B, G, H, M, 1, V…) work only when you are **not typing** in a text field (renaming, the search box, the command field). While typing, only **⌘B** (Blackout) and **⌘L** (Unlock) still work, and Edit ▸ Cut, Copy, Paste, Select All, Undo and Redo act on the text.
- While a menu is open, the keys belong to the menu (arrows, Enter, Esc).
- While the shortcuts overlay is open, only Esc (close it), ⌘B and ⌘L work.
- The selection keys (Selection below) work in the Map view with the Adjust tool, and in the Room view. While you are drawing, Enter, Delete and Esc belong to the drawing.
- Tab and the arrows work in the Map view with the Adjust tool; Tab needs one surface selected.
- The tool keys V, R, P and M work in the Map view only.
- The locked Show view refuses everything except Blackout, Unlock, Save, Quit (it asks first), Help and the window keys.
- Locked surfaces ignore drags, nudges, the marquee, side handles and the transform box (select them from the list or right-click them to unlock).

## Transform box and side handles

With the Adjust tool:

- **Side handles**: the dot in the middle of every edge of the surface you edit. Drag it to move that side (both of its corners) with the mouse; hold **Shift** to push it straight out. Click it, or press **Tab** until it is picked, and the **arrows** move it 1 projector pixel (**Shift**: 10).
- **Transform box**: the dashed box around the selected surfaces (on the canvas only, never on the projector).
  - Drag a **corner square** to scale. **Shift** keeps the proportions, **Alt** scales from the centre.
  - Drag a **side square** to stretch one way (Alt: from the centre).
  - Drag the **round handle above the box** to rotate around the selection's centre. **Shift** turns in 15° steps.
  - Every drag is one undo step. Points never go further than half a raster outside it.

<!-- shortcuts:begin (generated from crates/lumencast-app/src/actions.rs) -->
## Global

| macOS | Windows / Linux | Action |
|---|---|---|
| `⌘N` | `Ctrl+N` | New |
| `⌘O` | `Ctrl+O` | Open… |
| `⌘S` | `Ctrl+S` | Save |
| `⇧⌘S` | `Ctrl+Shift+S` | Save As… |
| `⌘W` | `Ctrl+W` | Close Window |
| `⌘Q` | `Ctrl+Q` | Quit Lumencast (Windows / Linux: Exit) |
| `⌘,` | `Ctrl+,` | Settings… |
| `⌘Z` | `Ctrl+Z` | Undo |
| `⇧⌘Z` | `Ctrl+Shift+Z` | Redo |
| `1` | same | Map |
| `2` | same | Room |
| `3` | same | Show (locks the show) |
| `⌘0` | `Ctrl+0` | Zoom to Fit |
| `⌃⌘F` | `F11` | Enter Full Screen |
| `⌘M` | `Ctrl+M` | Minimize |
| `?` `⌘?` | `?` | Keyboard Shortcuts |
| `Esc` | same | Close the shortcuts overlay |

## Map view

| macOS | Windows / Linux | Action |
|---|---|---|
| `V` | same | Adjust tool |
| `R` | same | New Rectangle |
| `P` | same | Draw Shape |
| `M` | same | New Mask |
| Click a surface | same | Select it (click empty canvas: select nothing) |
| Double-click a surface | same | Edit its points |
| Drag inside a surface | same | Move the selected surfaces |
| Drag a coloured corner | same | Move that point (Shift-click picks several) |
| Drag an edge's middle handle | same | Move that side (Shift: straight out) |
| Drag a corner of the dashed box | same | Scale (Shift: keep the aspect, Alt: from the centre) |
| Drag a side of the dashed box | same | Scale one way |
| Drag the round handle above the box | same | Rotate (Shift: 15° steps) |
| Right-click | same | Menu for what is under the mouse |
| Drop a PNG or JPG | same | Show it on the surface under the mouse |

## Selection

| macOS | Windows / Linux | Action |
|---|---|---|
| `⌘X` | `Ctrl+X` | Cut |
| `⌘C` | `Ctrl+C` | Copy |
| `⌘V` | `Ctrl+V` | Paste |
| `⌘D` | `Ctrl+D` | Duplicate |
| `Delete` | `Delete` `Backspace` | Delete |
| `⌘A` | `Ctrl+A` | Select All |
| `⇧⌘A` | `Ctrl+Shift+A` | Deselect |
| `⇧⌘I` | `Ctrl+Shift+I` | Invert Selection |
| `Esc` | same | Let go of the picked points, then the selection |
| `⌥⌘C` | `Ctrl+Alt+C` | Copy Look |
| `⌥⌘V` | `Ctrl+Alt+V` | Paste Look |
| `H` | same | Hide / Show |
| `L` | same | Lock / Unlock |
| `]` | same | Bring Forward |
| `[` | same | Send Backward |
| `⇧]` | `Shift+]` | Bring to Front |
| `⇧[` | `Shift+[` | Send to Back |
| Shift-click, Cmd/Ctrl-click | same | Add a surface to the selection, or remove it |
| Drag on empty canvas | same | Select what the box touches (Alt: only inside, Shift: add) |
| Click, Cmd/Ctrl-click, Shift-click in the list | same | Select, add or remove, select a range |
| Double-click a name in the list | same | Rename (Enter keeps it, Esc cancels) |
| Click the eye in the list | same | Hide or show the surface |

## Points & guides

| macOS | Windows / Linux | Action |
|---|---|---|
| `Tab` | same | Pick the next corner, then edge |
| `⇧Tab` | `Shift+Tab` | Pick the previous corner or edge |
| `←` `→` `↑` `↓` | same | Nudge the picked point, edge or selection 1 px |
| `⇧←` `⇧→` `⇧↑` `⇧↓` | `Shift+←` `Shift+→` `Shift+↑` `Shift+↓` | Nudge by 10 px |
| `G` | same | Guides on Projector |
| Mouse over the canvas | same | The projector's crosshair follows it |

## Pen / Rectangle / Mask

| macOS | Windows / Linux | Action |
|---|---|---|
| `Enter` | same | Finish the shape |
| `Delete` | `Backspace` | Remove the last point |
| `Esc` | same | Cancel the shape |
| Click with Draw shape | same | Add a point (click the first point or double-click to finish) |
| Drag with Rectangle | same | Draw a four-corner surface |
| Drag or click with Mask | same | Draw a mask: black over everything on its projector |

## Show view

| macOS | Windows / Linux | Action |
|---|---|---|
| `B` `⌘B` | `B` `Ctrl+B` | Blackout on / off |
| `⌘L` | `Ctrl+L` | Unlock the show |
| Press and hold "Hold to unlock" | same | Unlock and go back to the Map view (0.8 s) |

## Cues

| macOS | Windows / Linux | Action |
|---|---|---|
| `Space` | same | GO: the next cue |
| `⇧Space` | `Shift+Space` | Back: the cue before |
| Type a cue number, then Enter (Show view) | same | Jump to that cue (Backspace removes a digit, Esc cancels) |
| Click a cue in the Cues list | same | Fire it on the outputs (LIVE; with Blind it is only picked) |
| Drag a cue in the Cues list | same | Reorder it (it is renumbered to fit) |
| Shift-click Record or Update | same | Use only the selected surfaces |

## Output windows

| macOS | Windows / Linux | Action |
|---|---|---|
| `B` `⌘B` | `B` `Ctrl+B` | Blackout on / off |
| `⌘L` | `Ctrl+L` | Unlock the show |
| `Esc` | same | Leave the projector's full-screen output |

## Room view

| macOS | Windows / Linux | Action |
|---|---|---|
| Drag on empty space | same | Orbit |
| Scroll | same | Zoom |
| Click a lit surface | same | Select it |
| Click a lens | same | Select that projector |
| Shift-drag a lens | same | Move the projector across the room |
| Drag a point of the selected surface | same | Move it across the walls |

## Scan & calibration

| macOS | Windows / Linux | Action |
|---|---|---|
| `Space` | same | Capture the tap point now (tap mode) |
| Click the scan or the room | same | Put the point a calibration step asks for there |
| Drag, scroll | same | Orbit and zoom to find the spot, also while picking |
| Click the camera picture | same | Mark a feature, a floor mark or your feet |

## Menu bar

On macOS the menus are in the menu bar at the top of the screen; on Windows and Linux at the top left of the window (Alt and the underlined letter opens one: Alt+F is File).

| Menu | macOS | Windows / Linux |
|---|---|---|
| Lumencast | About Lumencast, Settings… `⌘,`, Hide Lumencast, Hide Others, Show All, Quit Lumencast `⌘Q` | — |
<<<<<<< HEAD
| File | New `⌘N`, Open… `⌘O`, Open Recent ▸, Open Sample ▸, Save `⌘S`, Save As… `⇧⌘S`, Revert to Saved, Backups…, Import Image…, Import Scan…, Export Snapshot…, Close Window `⌘W` | New `Ctrl+N`, Open… `Ctrl+O`, Open Recent ▸, Open Sample ▸, Save `Ctrl+S`, Save As… `Ctrl+Shift+S`, Revert to Saved, Backups…, Import Image…, Import Scan…, Export Snapshot…, Close Window `Ctrl+W`, Exit `Ctrl+Q` |
| Edit | Undo `⌘Z`, Redo `⇧⌘Z`, Cut `⌘X`, Copy `⌘C`, Paste `⌘V`, Duplicate `⌘D`, Delete `Delete`, Select All `⌘A`, Deselect `⇧⌘A`, Invert Selection `⇧⌘I`, Select Same Source, Copy Look `⌥⌘C`, Paste Look `⌥⌘V` | Undo `Ctrl+Z`, Redo `Ctrl+Shift+Z`, Cut `Ctrl+X`, Copy `Ctrl+C`, Paste `Ctrl+V`, Duplicate `Ctrl+D`, Delete `Delete`, Select All `Ctrl+A`, Deselect `Ctrl+Shift+A`, Invert Selection `Ctrl+Shift+I`, Select Same Source, Copy Look `Ctrl+Alt+C`, Paste Look `Ctrl+Alt+V`, Settings… `Ctrl+,` |
| Surface | Adjust tool `V`, New Rectangle `R`, Draw Shape `P`, New Mask `M`, Rename, Hide / Show `H`, Lock / Unlock `L`, Make Mask / Make Content, Bring Forward `]`, Send Backward `[`, Bring to Front `⇧]`, Send to Back `⇧[`, Fit to Raster, Convert to Polygon, Draw Surface on Scan… | Adjust tool `V`, New Rectangle `R`, Draw Shape `P`, New Mask `M`, Rename, Hide / Show `H`, Lock / Unlock `L`, Make Mask / Make Content, Bring Forward `]`, Send Backward `[`, Bring to Front `Shift+]`, Send to Back `Shift+[`, Fit to Raster, Convert to Polygon, Draw Surface on Scan… |
| View | Map `1`, Room `2`, Show (locks the show) `3`, Unlock the show `⌘L`, Advanced, Cues Panel, Guides on Projector `G`, Guide Size ▸, Reduce Motion, Zoom to Fit `⌘0`, Enter Full Screen `⌃⌘F` | Map `1`, Room `2`, Show (locks the show) `3`, Unlock the show `Ctrl+L`, Advanced, Cues Panel, Guides on Projector `G`, Guide Size ▸, Reduce Motion, Zoom to Fit `Ctrl+0`, Enter Full Screen `F11` |
| Output | Add Projector, Identify, Blackout on / off `⌘B`, Revert Calibration…, Displays…, GO: the next cue `Space`, Back: the cue before `⇧Space`, Release Follow Timers, Align Scan…, Calibrate Projector…, Calibrate Camera…, Check Calibration, Record Cue, Record Cue from Selected Surfaces, Update Cue | Add Projector, Identify, Blackout on / off `Ctrl+B`, Revert Calibration…, Displays…, GO: the next cue `Space`, Back: the cue before `Shift+Space`, Release Follow Timers, Align Scan…, Calibrate Projector…, Calibrate Camera…, Check Calibration, Record Cue, Record Cue from Selected Surfaces, Update Cue |
=======
| File | New `⌘N`, Open… `⌘O`, Open Recent ▸, Open Sample ▸, Save `⌘S`, Save As… `⇧⌘S`, Revert to Saved, Backups…, Import Image or Video…, Export Snapshot…, Close Window `⌘W` | New `Ctrl+N`, Open… `Ctrl+O`, Open Recent ▸, Open Sample ▸, Save `Ctrl+S`, Save As… `Ctrl+Shift+S`, Revert to Saved, Backups…, Import Image or Video…, Export Snapshot…, Close Window `Ctrl+W`, Exit `Ctrl+Q` |
| Edit | Undo `⌘Z`, Redo `⇧⌘Z`, Cut `⌘X`, Copy `⌘C`, Paste `⌘V`, Duplicate `⌘D`, Delete `Delete`, Select All `⌘A`, Deselect `⇧⌘A`, Invert Selection `⇧⌘I`, Select Same Source, Copy Look `⌥⌘C`, Paste Look `⌥⌘V` | Undo `Ctrl+Z`, Redo `Ctrl+Shift+Z`, Cut `Ctrl+X`, Copy `Ctrl+C`, Paste `Ctrl+V`, Duplicate `Ctrl+D`, Delete `Delete`, Select All `Ctrl+A`, Deselect `Ctrl+Shift+A`, Invert Selection `Ctrl+Shift+I`, Select Same Source, Copy Look `Ctrl+Alt+C`, Paste Look `Ctrl+Alt+V`, Settings… `Ctrl+,` |
| Surface | Adjust tool `V`, New Rectangle `R`, Draw Shape `P`, New Mask `M`, Rename, Hide / Show `H`, Lock / Unlock `L`, Make Mask / Make Content, Bring Forward `]`, Send Backward `[`, Bring to Front `⇧]`, Send to Back `⇧[`, Fit to Raster, Convert to Polygon | Adjust tool `V`, New Rectangle `R`, Draw Shape `P`, New Mask `M`, Rename, Hide / Show `H`, Lock / Unlock `L`, Make Mask / Make Content, Bring Forward `]`, Send Backward `[`, Bring to Front `Shift+]`, Send to Back `Shift+[`, Fit to Raster, Convert to Polygon |
| View | Map `1`, Room `2`, Show (locks the show) `3`, Unlock the show `⌘L`, Advanced, Cues Panel, Cameras Panel, Guides on Projector `G`, Guide Size ▸, Reduce Motion, Zoom to Fit `⌘0`, Enter Full Screen `⌃⌘F` | Map `1`, Room `2`, Show (locks the show) `3`, Unlock the show `Ctrl+L`, Advanced, Cues Panel, Cameras Panel, Guides on Projector `G`, Guide Size ▸, Reduce Motion, Zoom to Fit `Ctrl+0`, Enter Full Screen `F11` |
| Output | Add Projector, Identify, Blackout on / off `⌘B`, Revert Calibration…, Displays…, GO: the next cue `Space`, Back: the cue before `⇧Space`, Release Follow Timers, Record Cue, Record Cue from Selected Surfaces, Update Cue | Add Projector, Identify, Blackout on / off `Ctrl+B`, Revert Calibration…, Displays…, GO: the next cue `Space`, Back: the cue before `Shift+Space`, Release Follow Timers, Record Cue, Record Cue from Selected Surfaces, Update Cue |
>>>>>>> feat/people
| Window | Minimize `⌘M`, Zoom, Output windows ▸ | Minimize `Ctrl+M`, Zoom, Output windows ▸ |
| Help | Keyboard Shortcuts `⌘?`, User Guide, Report a Problem | Keyboard Shortcuts, User Guide, Report a Problem, About Lumencast |
<!-- shortcuts:end -->

Back to the [guide index](README.md).
