# Cues

A **cue** is a prepared look for the whole show: which pattern, picture, camera or scene each surface shows, its colours, speed, opacity, and whether it is shown. During the performance you step from one cue to the next with one key, **GO**, and Lumencast fades smoothly between them. Cues never move a surface: shapes, corners, masks, locks and calibration stay exactly where you mapped them.

Contents: [Make cues](#make-cues) · [The Cues panel](#the-cues-panel) · [Fades](#fades-and-crossfades) · [Tracking](#tracking-surfaces-a-cue-does-not-list) · [Run a show](#run-a-show-with-go) · [Commands and agents](#text-commands-and-agents) · [OSC and WebSocket](#osc-and-websocket) · [MIDI](#midi) · [Phone remote](#phone-remote)

## Make cues

1. In the **Map** view, set up the first look with the **Look** panel (for example the wall on **Plasma**, the windows on a picture).
2. Click **Record** in the **Cues** panel (or **Output ▸ Record Cue**). Lumencast records cue 1 from every surface.
3. Change the looks for the next moment of the show and click **Record** again: cue 2. Repeat.
4. Click a cue name to give it a name, a fade time and notes for the operator.

**Shift-click Record** (or **Output ▸ Record Cue from Selected Surfaces**) records only the selected surfaces. See [Tracking](#tracking-surfaces-a-cue-does-not-list) for what that means.

To change a cue: fire it (click it), change the looks, and click **Update** (re-records every surface into the picked cue; Shift-click **Update** adds only the selected surfaces). Every change to the cue list is one undo step.

Cues are saved in the project file. Projects without cues are written exactly as before, and older files open with an empty cue list.

## The Cues panel

The panel sits at the right of the stage in the Map and Room views. Open or close it with **View ▸ Cues Panel**, the **Cues** chip at the right of the bottom bar, or its **×**. It opens by itself for a project that has cues.

- **Live / Blind.** In **Live** (the default) the pill reads **LIVE · clicks show on projectors**: clicking a cue fires it on the outputs, so you see it on the wall. In **Blind** a click only picks the cue, so you can rename it or change its fade, follow, notes and on-enter commands without the audience seeing anything. (Editing a cue's *looks* without the outputs changing is **Later**: for now, fire the cue in a rehearsal and press **Update**.)
- **Record**, **Update** and **GO** buttons.
- **The list**: number, name, fade time, follow time (`→ 5s`) and `black` for a cue that fades to black. The cue that went last has an accent bar and a triangle; a thin line under it shows the fade's progress.
- **Drag** a row to reorder: it gets a number between its new neighbours (2.5 between 2 and 3); when there is no room, the whole list is renumbered 1, 2, 3.
- **Right-click** a cue: **Fire now**, **Update from every surface**, **Duplicate**, **Delete**.
- **The picked cue's settings** below the list: number (type 2.5 and press Enter to renumber), name, **Fade** (0 to 30 s; 0 is a cut), **Go on by itself after** (follow, up to an hour), **Fade the projectors to black**, **Notes** (shown big in the Show view) and **On enter** commands.

The bottom bar shows the current cue, for example `Cue 2 · Sunset  40 %` during a fade.

## Fades and crossfades

GO fades from what is on the wall to the next cue over that cue's **Fade** time, slowly at the start and the end (ease in and out).

- When only numbers differ (colours, opacity, speed, size, a scene's depth, contrast and light, React's sensitivity and rest level), each number glides from one value to the other. Colours mix in linear light, so red to blue passes through a clean purple, not a muddy dark one.
- When something else changes (another pattern, a picture instead of a pattern, a different scene, the camera), the surface **crossfades**: both looks are drawn and mixed, so halfway is exactly half of each.
- Hiding or showing a surface fades its opacity.
- **Fade the projectors to black** fades every surface out over the fade time; the next cue without it fades them back in. This is a cue, not the panic button: **Blackout** (B, ⌘B) is separate, instant, and always wins over cues.
- Pressing GO during a fade starts the next fade from where the outputs are; nothing jumps.

A camera that is not running yet takes a moment to start. For a cue that fades to a camera, keep a long enough fade, or keep the camera in use on a hidden surface.

## Tracking: surfaces a cue does not list

A surface that a cue does not list keeps the look it has when the cue fires, as on a lighting console ("tracking"). A cue recorded from every surface (the normal **Record**) sets everything, so GO, Back and jumps always give exactly that cue's look. A cue recorded from a few selected surfaces changes only those, so its result depends on what came before it.

## Run a show with GO

1. Press **Show** (or 3). With cues in the project, the Show view gets a cue column next to the thumbnails: the current cue (big number, name, notes), the fade progress, a follow countdown, the next cue, and two big buttons, **GO** and **Back**.
2. Press **Space** (or click **GO**) for the next cue. Before any cue has gone, GO starts the first one.
3. **Shift+Space** (or **Back**) goes to the cue before the current one, with that cue's fade.
4. To jump, type the cue number on the keyboard (digits and a point, e.g. `4.5`). It appears in a box under the next cue: "Go to cue 4.5_". Press **Enter** to jump, **Backspace** to remove a digit, **Esc** to cancel.
5. A cue with **Go on by itself after** moves on to the next cue that many seconds after it started. **Output ▸ Release Follow Timers** stops the timers until the next GO, Back or jump.

GO, Back, jumps and Release work in the locked Show view; that is what it is for. Editing cues (Record, Update, settings) stays locked. **Backspace never fires a cue**: without a typed number it only says the show is locked. Blackout (B, ⌘B) works as always and overrides cues.

The Show view never changes the project. When you unlock, the looks the show reached are written into the project as one undo step, so the outputs do not change and Undo brings back the looks from before the show.

**On enter** commands run when a cue starts, one per line, written like the [command language](11-command-line.md), e.g. `blackout off 2`. In the locked Show view only what the lock allows runs (blackout and other non-editing commands); commands that would edit the project are refused and named in the bottom bar. On-enter commands cannot start other cues; use **Go on by itself after** for that.

## Text commands and agents

The command field, `lumencast-cli send` and MCP agents use the same commands:

| Command | What it does | In a locked show |
|---|---|---|
| `go` | the next cue | allowed |
| `back` | the cue before the current one | allowed |
| `cue 2.5` | jump to that cue | allowed |
| `release` | stop the follow timers until the next go | allowed |
| `cues` | list the cues (`>` marks the current one) | allowed |
| `cue-record [number] [name]` | record a cue from every surface | refused |
| `cue-update <number>` | record every surface into that cue | refused |
| `cue-fade <number> <seconds>` | set a cue's fade (0 to 30) | refused |

MCP agents get the tools `list_cues`, `cue_go`, `cue_back` and `cue_jump`. Playback needs a running editor; `lumencast-cli` on a file (and `lumencast-cli mcp --project`) can record and edit cues but answers `go` with "cue playback needs a running show".

## OSC and WebSocket

For show control desks and apps (QLab, Companion, TouchOSC, a Stream Deck): **Settings ▸ Remote control ▸ OSC and WebSocket cues**. It is off by default. When it is on, Lumencast listens on every network:

| OSC on UDP 9000 | Does |
|---|---|
| `/lumencast/go` | GO |
| `/lumencast/back` | Back |
| `/lumencast/cue 2.5` | jump to cue 2.5 |
| `/lumencast/release` | Release |
| `/lumencast/blackout 1` / `0` | Blackout on / off |

A button that sends 1 when pressed and 0 when let go triggers once. On the WebSocket (`ws://<computer>:9101`) send JSON: `{"type":"cue","action":"go"}`, `"back"`, `{"type":"cue","action":"jump","number":2.5}`, `"release"`, `{"type":"cue","action":"blackout","on":true}`. The full format is in `crates/lumencast-sensors/PROTOCOL.md`.

There is no password on OSC or this WebSocket switch: anyone on the network can GO. Use it on a show network you trust, or use the phone remote, which has a PIN.

OSC, WebSocket, MIDI and the phone remote all act at once while the editor window is behind another app or minimised; see [The editor in the background](10-show-day.md#the-editor-in-the-background).

## MIDI

**Settings ▸ MIDI**: pick the controller in the list (**Refresh** if you just plugged it in). Then click **Learn** next to **GO** and press the key or pad you want; do the same for **Back**, **Release** and **Blackout** (each press switches Blackout on or off). For a key that jumps to a cue, type the number next to **Key for cue** and click **Learn**. **Clear** removes a key.

- Notes and controllers both work. A controller fires when it rises past the middle (a button pressed, a fader pushed up), once.
- The keys are saved on this computer, not in the project, so any show file works with your controller.
- If the controller is unplugged, Settings says "… was unplugged; waiting for it to come back", and it reconnects by itself within two seconds of being plugged in again.
- The keys work with the editor window behind another app or minimised. Keyboard keys (Space, B) do not: they go to the app in front.

## Phone remote

A page with big **GO**, **Back** and **Blackout** buttons and the current and next cue, for a phone on the same Wi-Fi as the show computer.

1. **Settings ▸ Remote control ▸ Phone remote**: turn it on. It is off by default.
2. Settings shows a QR code, the address (`http://192.168.1.20:9102/remote`) and a 4-digit **PIN**.
3. Scan the QR code with the phone's camera (or type the address), enter the PIN, and keep the page open.

- The page needs nothing from the internet. It talks to Lumencast on port 9102 and sends its buttons over the WebSocket on 9101.
- Only addresses on the local network get an answer. Five wrong PINs from one phone lock it out for a minute. **New PIN** makes another one; phones then ask again.
- The PIN is a guard against mistakes, not strong security: anyone who sees the screen can read it. Use a show network you trust.
- A dot at the top of the page turns green when it is connected. It reconnects by itself after a Wi-Fi drop.
- The buttons work with the editor window behind another app or minimised. With the computer's screen locked they still move the cue list on, but the projector shows the lock screen.

Next: [Show day](10-show-day.md).
