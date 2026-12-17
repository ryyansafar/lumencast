# Show day

Everything that keeps a show safe: the locked Show view, Blackout, autosave, backups, recovery, a printable checklist, and what to do when something goes wrong.

Contents: [Show view](#the-show-view-lock) · [Cues in the show](#cues-in-the-show) · [Editor in the background](#the-editor-in-the-background) · [Blackout](#blackout) · [Autosave, backups, recovery](#autosave-backups-and-recovery) · [Revert calibration](#revert-calibration) · [Health](#health) · [Checklist](#pre-show-checklist) · [Runbook](#something-went-wrong-runbook)

## The Show view (lock)

Show is a locked screen for the performance. Nothing can be changed by accident, and everything you need stays reachable.

**Enter:** click **Show** in the top bar, or press **3**. If the project is still **Untitled** or has unsaved changes, Lumencast first asks **Save before going live?** with **Save** (an untitled project asks where to save it; Show starts once it is saved), **Go live anyway** and **Cancel**. On the way in, Lumencast autosaves your work and, if the project has a file, makes a backup.

**What you see:** the word SHOW, "Locked", and a running time (`Running 00:12:40`). Under them is a live thumbnail of every projector with its name and state, for example `LIVE · EPSON PJ · 1920×1080`. A projector whose display is missing reads `MISSING · waiting for EPSON PJ`. With Advanced on, each thumbnail also shows its frame rate and frame time. Any output that is not on a projector has an amber frame and line: `PREVIEW CLOSED · This screen`, `PREVIEW · This screen` or `ROOM ONLY · 3D room`.

**Health in Show** is under the running time and in the bottom bar. It reads `All good` only when nothing below is true; otherwise it names every warning, for example `2 warnings: Blackout on · P2 Wall: preview window closed, not on any projector`. In Show it lists:

- **Blackout on** (or `Blackout on for P2 Wall` for one projector's own blackout);
- every output that is missing (`EPSON PJ is not connected…`), only in a preview window, in a closed preview window, or only in the 3D room;
- `Not saved: this project has no file yet (Untitled)` or `Unsaved changes (autosaved, not in the project file)`;
- the editor's other checks (slow output, missing camera, autosave failure).

With nothing wrong the bottom bar reads, for example, `All good · camera FaceTime HD Camera · 30 fps`.

The top bar's **Guides on projector** switch is replaced by `Guides: off during the show`: guides never reach the projectors in Show.

**What is locked:** editing of any kind, Delete, drawing, Undo and Redo, **Open…**, **New**, **Backups…**, drag and drop, the command field, and the **Settings…** window. Pressing **Esc** on a projector's output does nothing, and its window cannot be closed. Trying a locked action shows "The show is locked. Hold Unlock (or press ⌘L twice) to make changes." in the bottom bar. If you close the editor window, Lumencast asks **Stop the show and quit?** with **Keep running** and **Quit**.

**What still works:** **Blackout** (button, **B**, **⌘B**), the cues (**GO** with **Space**, **Back** with **⇧Space**, typing a cue number and **Enter**), looking at the thumbnails, and saving with **⌘S**. Saving is safe while locked: it writes only the project file and changes nothing on the projectors. **Settings…** is disabled.

**Leave:** hold **Hold to unlock** for about a second (a ring fills), or press **⌘L twice** within 2 seconds (the first press shows "Press ⌘L again to unlock"), or hold **⌘L** for a second. **View ▸ Unlock the Show** and **Unlock** in the right-click menu unlock at once. You return to the Map view. ⌘L works the same while one of the projector windows has the keyboard. **L** alone (lock a surface) never unlocks the show.

![The locked Show view](../../design/screenshots/10_show_locked.png)

Other programs that control Lumencast (the command line's `send`, MCP) can only read, take snapshots, use Blackout and play cues (`go`, `back`, `cue 2`, `release`) while the show is locked. The bottom bar says "Agents: read-only". See [Agents and MCP](12-ai-agents-mcp.md).

## Cues in the show

With cues in the project ([Cues](14-cues.md)), the Show view has a cue column right of the thumbnails: the current cue's number, name and notes, the fade's progress, a follow countdown, the next cue, and big **GO** and **Back** buttons.

- **Space** (or **GO**): the next cue. **⇧Space** (or **Back**): the cue before.
- Type a cue number and press **Enter** to jump; **Backspace** removes a digit, **Esc** cancels. Backspace never fires a cue.
- Blackout (B, ⌘B) works on top of any cue, instantly.
- Remote GO: OSC, WebSocket, a MIDI controller or the phone remote, set up in **Settings** before you lock ([Cues](14-cues.md#osc-and-websocket)).
- The show never changes the project. When you unlock, the looks the show reached are written in as one undo step, so the outputs stay as they are.

## The editor in the background

Operators usually keep the editor behind another app (a script, QLab, a chat) with the projector on the wall. That is safe: Lumencast does not need its window in front.

**What keeps working** while the editor window is covered by other windows, minimised or hidden:

- The projector outputs keep playing at their full frame rate, fades and follow timers included.
- Remote GO, Back, cue jumps and Blackout from OSC, WebSocket, the phone remote and MIDI act at once.
- `lumencast-cli send`, scripts and AI agents (MCP) get their answers at once, snapshots included.
- The Show lock holds: while locked, these still only read, play cues and use Blackout.

While it runs, Lumencast tells macOS not to put it to sleep in the background (App Nap), so its timers stay on time. In the Show view it also keeps the computer and the displays from going to sleep when idle, so the projector never blanks on its own.

To check it, put another app in front and run `lumencast-cli send status`. The reply ends with the window's state and each output's frame rate, for example `editor window covered (0 fps); output P1 60 fps`. The `0 fps` is the editor window itself, which is not drawn while covered.

**Limits:**

- **Keys go to the app in front.** **Space**, **B** and **⌘B** only reach Lumencast when one of its windows is active. Click the editor or a projector window first, or use a remote.
- **Minimising the editor caps the outputs at about 65 fps.** That is fine for a 60 Hz projector. For a 120 Hz output, or a heavy show, leave the editor behind another window instead of minimising it.
- **A locked screen covers the projector too.** macOS shows its lock screen on every display, the projector included. Remotes, `send` and agents still work, and the cue list still moves on, so after unlocking the outputs show the cue the show reached. Never lock the screen during a show.
- **Outside Show the display can still sleep.** While you are editing, the usual sleep settings apply. Switch to Show before the audience arrives, and still set a screen saver and screen lock off (see the [checklist](#pre-show-checklist)), since Lumencast cannot stop a lock you start yourself.
- **A file dialog pauses everything.** While an **Open…** or **Choose image…** dialog is open (never in the Show view), the outputs hold their picture and commands wait. Close the dialog.

## Blackout

Blackout turns every projector black immediately. It is the panic button. It works in every view, including a locked Show.

- Click **BLACKOUT** in the top bar, or press **B** (when you are not typing in a text field), or **⌘B** (always, even while typing). Press again to bring the light back.
- It also works from a projector's own output window: click it and press B.
- While it is on, the button reads **BLACKOUT ON**, a red line runs along the top of the window, every chip says **Blackout**, and the canvas shows the word BLACKOUT. The hint says "Blackout is on. Press B to bring the light back."
- The **Black out this projector** switch in a chip's output popover blacks out one projector only.
- Blackout is never saved in the project, and Undo does not touch it. Lumencast always starts with the light on, even after a crash.
- Projector guides are hidden while blacked out.

There is no fade. It applies on the next frame.

![Blackout](../../design/screenshots/11_blackout.png)

## Autosave, backups, and recovery

**Autosave.** While you have unsaved changes, Lumencast writes a copy beside your project every 30 seconds, called `show.ron.autosave` (an untitled project's autosave goes in the app's data folder). It also autosaves when the show starts, when you open another project, and when you quit with unsaved work. The real file is only ever written by **Save** (⌘S). The button reads **Save** when there are unsaved changes and **Saved** when there are none, and the project name shows a dot (`show.ron •`) while unsaved.

**Backups.** Every Save, and every entry into Show, copies the file that is on disk into a folder beside it, named `show.backups`, as `show 2026-12-15 21-03-10.ron`. It does nothing if the file is the same as the newest backup, and only the newest 30 are kept. The very first Save of a new project has no earlier file, so it makes no backup. After a save the status line says "Saved 21:04 · Backup made".

To look at backups: project menu (the file name at the top left), **Backups…**. Each row shows the time, a summary such as `2 projectors · 5 surfaces`, **Open copy** (opens it as a new untitled project, leaving your project alone) and **Show in folder**.

**Recovery.** If Lumencast closes without saving (a crash, power cut), the next time you open the project a bar under the outputs strip says: "Lumencast closed without saving. Restore your work from 21:07?" with **Restore** and **Discard**. **Restore** brings your work back, marked unsaved. **Discard** deletes the autosave. Nothing else is blocked while the bar is up. If Lumencast stopped while the Show view was locked, the bar says "Lumencast closed during the show without saving…" and its first button is **Restore and go back to Show**: one click brings your work back and locks the show again (**Restore only** and **Discard** are next to it). If there was nothing unsaved, opening the project shows "Lumencast closed during the show." with **Go back to Show** and **Not now**. Quitting normally, or unlocking, means none of this appears next time.

**Changed outside Lumencast.** If another program changes the project file while it is open, a bar says "show.ron was changed outside Lumencast." with **Reload** and **Keep mine**. Keep mine marks your version unsaved, so the next Save overwrites the file.

## Revert calibration

If a projector was bumped and its corners are off, you can put back one projector's corner positions from an earlier backup without touching anything else:

1. Click the projector's chip to open its output popover.
2. Click **Revert calibration…**.
3. Choose a backup from the list (newest first, by time). Hovering says "Restore only this projector's points."
4. A toast says "P2 calibration restored from 21:03" with **Undo**.

Only the shapes (points) of that projector's surfaces are replaced, matched by surface id. Looks, other projectors and new surfaces are left alone. If nothing differs, the status line says "P2 already matches that backup". If the project has never been saved, the list says "Save the project first; a backup is made on every Save." It is one undo step.

To use this on the day, save a good calibration the evening before.

## Health

The **Health** pill at the right of the outputs strip lists what Lumencast can check: missing displays, mirrored displays, a slow output, a missing camera, project-file changes not saved for 4 minutes although autosave is current, and autosave failures. The bar under the strip also warns about a missing display. See [Projectors and outputs](03-projectors-and-outputs.md#the-health-pill). The pill is not shown in the Show view; there the Health list sits under the running time and the bottom bar names every warning, and it also counts Blackout and every output that is not on a projector (see [the Show view](#the-show-view-lock)). Blackout is a warning in the editor too.

Note: while autosave succeeds, the save item is an information note, not a warning: `Not saved to the project file for N min (autosaved).` Its clock is refreshed by every successful autosave or save. A failed autosave is a warning.

## Pre-show checklist

Print this page or copy this list.

**Days before**

- [ ] The show runs from a **cable** (HDMI), not AirPlay.
- [ ] The projector's **keystone is off** and its **native resolution** is set.
- [ ] Each projector shows `· matches display` in its output popover.
- [ ] Run the whole show from the **app bundle** on the show computer (macOS) and accept the camera prompt there.
- [ ] Pictures used by surfaces are in the project's folder, and Look shows no "can't be found".
- [ ] Cues recorded in show order, each with a name, a fade time and notes for the operator. Run the whole list once with **GO** in the Show view.
- [ ] A copy of the whole project folder is on a USB stick and a second computer.

**At the venue**

- [ ] Projector and camera mounted and fixed; cables taped down.
- [ ] Display set to **Extended**, not mirrored; the Health pill reads **All good**.
- [ ] Mains power connected; computer and display set never to sleep; screen saver and screen lock off; notifications off.
- [ ] Press **Identify** on each projector and check the picture fills the right area.
- [ ] Re-check each surface's corners against the wall with **Guides on projector** on. Turn guides off (**G**) to see the result.
- [ ] Walk in front of the camera; the meter and the wall react as expected.
- [ ] If you use **Don't light people**: the camera is fixed next to the lens, **Align webcam to projector…** was run after the last time anything moved (error under 3 px), and walking into the light makes the projector go black on you with a margin. Health says nothing about the people mask. Know that `people-mask 1 off` switches it off during the show.
- [ ] Press **BLACKOUT** and press it again. Test **B** with the main window in front.
- [ ] If you use a remote: the MIDI controller says "connected" in **Settings ▸ MIDI** and its GO key works; the phone remote's dot is green and GO works from the phone. Turn off the remotes you do not use.
- [ ] Put the app you will have in front during the show over the editor, and press GO on the remote: the projector changes.
- [ ] Jump back to the first cue (type its number, Enter), or fire it from the Cues panel.
- [ ] **Save** (⌘S) and check the button reads **Saved**.

**Just before the doors open**

- [ ] Press **Show**. Check each thumbnail says `LIVE` (or the state you expect), and the cue column shows the cue you want to start on and the right **NEXT**.
- [ ] Know where the Blackout key is and who presses it.
- [ ] Keep a second window or sheet with this runbook open.

## Something went wrong: runbook

Stay calm. If the picture is wrong or embarrassing, press **B** first. You can bring the light back in a second.

### The projector disconnected

- The chip turns amber and says **Missing**; the Show thumbnail says `MISSING · waiting for NAME`. No dialog appears.
- That projector's picture shows in a small preview window on the laptop meanwhile.
- Reconnect the cable. Lumencast checks the displays every few seconds and the picture should go full screen again by itself. If it does not within about 10 seconds, unlock (hold **Hold to unlock**), open the chip, and choose the display again under **Send to**.
- If the cable or projector is gone for good, press **B** to cover the preview window, and carry on without it.

### The camera stopped

- The surface holds its last picture, and reacting surfaces fall back to their rest level. Lumencast tries to reopen the camera every 2 seconds.
- Check the USB cable and replug the camera. The Health line reads `Camera "NAME" is not available.` until it returns.
- If it does not come back, unlock, open **Look**, and pick the camera again. Check **System Settings → Privacy & Security → Camera**.
- The show can continue: set the surface to a **Pattern** instead.

### People are lit, or the mask is in the wrong place

- Health says `People mask on P1: camera lost — holding (…)` / `fading (…)`, then `no picture from its camera` (or `camera lost`): the camera stopped; the mask was held, then faded out so the show keeps playing. Check the cable, or switch it off with `people-mask 1 off` (allowed in Show).
- Health says `paused: coverage jumped …` or `paused: covers too much …`: the camera sees the projection or the light changed. It resumes by itself; if not, switch it off.
- The black is offset from people: the camera or projector moved. After the show (or in a break, unlocked), run **Align webcam to projector…** again. See [Keep light off people](15-keep-light-off-people.md).

### The app crashed

1. Open Lumencast again (from the app bundle on macOS). It opens your last project.
2. If the bar says "Lumencast closed without saving. Restore your work from 21:07?", press **Restore**.
3. Press **Show** again. Lumencast always starts unlocked and with the light on.
4. Between crash and recovery, the projector shows nothing from Lumencast. Keep a plain black desktop background, so the audience sees black, not your desktop.

### The menu bar or Dock shows on the projector

- Lumencast makes the projector window full screen on that display after a moment, and keeps trying. Wait a few seconds.
- If it stays, unlock, open the chip and choose the display again under **Send to**, which reopens the window.
- On macOS, the setting System Settings, Desktop & Dock, Displays have separate Spaces (the exact name varies by macOS version) can affect full-screen windows on a second display. This is a general macOS setting, not something Lumencast controls.

### The picture is on the wrong display

Unlock, open the chip and under **Send to** choose the right display. If the projector picture covers your laptop instead, press **Esc** twice within 2 seconds on it (unlocked): the first Esc only leaves full screen, the second moves it to a preview window. See [Troubleshooting](troubleshooting.md#output-on-the-wrong-screen).

### The wrong cue went

- Press **⇧Space** (Back) to return to the cue before, or type the right cue's number and press **Enter**. Each fades with its own fade time.
- If a follow timer keeps moving on, choose **Output ▸ Release Follow Timers** (it works in Show); the next GO starts the timers again.
- If the look itself is wrong, press **B**, unlock, fix the looks, **Update** the cue, and lock again.

### A remote stopped working

- MIDI: Settings shows "… was unplugged; waiting for it to come back". Replug it; it reconnects within two seconds. Meanwhile use **Space**.
- Phone: the dot at the top of the page turns amber. Check the phone is on the same Wi-Fi; the page reconnects by itself. Meanwhile use **Space**.
- The remote works, but nothing changes on the projector: check the screen is not locked and the display is awake (see [The editor in the background](#the-editor-in-the-background)). Run `lumencast-cli send status`: `output P1 0 fps` means that output is not being drawn.

### Corners are off after a knock

Unlock, then **Revert calibration…** from the chip, or nudge the corners with the arrow keys. See above.

### Nothing in this list helps

Press **B**. Quit and reopen. Use the backup folder, or `lumencast-cli run show.ron` as a fallback player (see [Command line](11-command-line.md)). Have the second computer ready if the show is important.

Next: [Command line](11-command-line.md).
