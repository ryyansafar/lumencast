# Troubleshooting

Contents: [Camera prompt never appears](#the-camera-prompt-never-appears) · [No camera found](#no-camera-found) · [Projector shows the menu bar](#the-projector-shows-the-menu-bar-or-dock) · [Wrong screen](#output-on-the-wrong-screen) · [AirPlay lag](#airplay-is-laggy) · [Blank preview window](#a-preview-window-is-blank) · [Name changed](#the-projector-name-changed) · [Port busy](#port-7878-is-busy) · [Menu bar](#the-menu-bar-is-missing-or-an-item-is-greyed-out) · [Phone camera](#the-phone-camera-does-not-connect) · [People mask loses people in the light](#the-people-mask-loses-people-in-the-projection) · [Other](#other-things-people-hit)

## The camera prompt never appears

**Symptom:** you chose **Camera** or switched on **React to movement**, and macOS never asked. The Look section says "macOS didn't show the camera prompt. Open Lumencast from its app icon, or allow it in System Settings → Privacy & Security → Camera." (after "Asking macOS…" for about 5 seconds).

**Cause:** macOS only asks on behalf of a real app. If you started Lumencast from a terminal, or from another app, macOS attributes the request to that program (and often shows nothing).

**Fix:**

1. Quit Lumencast.
2. Build the app bundle and open it: `scripts/bundle-macos.sh`, then `open target/Lumencast.app --args show.ron`. See [Install and first run](01-install-and-first-run.md#macos-use-the-app-bundle-for-shows-and-cameras).
3. Click **Allow camera** again.
4. If you answered "Don't Allow" earlier, Lumencast says "Camera access is turned off for Lumencast." Click **Open system settings** (or open System Settings, Privacy & Security, Camera) and switch Lumencast on.
5. If it still does not ask, click **Try again**.

Never trigger the prompt while a projector window is full screen. Click **Allow camera** in the editor before you start the show.

Details for the curious: start with `RUST_LOG=info` to see in the terminal log whether Lumencast was launched from an app bundle.

## No camera found

"No camera found. Plug one in or pick another source." means no camera is connected to the computer at all. Plug one in, check the cable, close other apps that might be using it (video calls), and pick it in the **Camera** list. Other camera problems are shown with their real text ("Camera problem: …"). A camera that disappears while running shows "Camera disconnected. Showing the last picture." and is retried every two seconds.

## The projector shows the menu bar or Dock

The projector window should go truly full screen on the projector, with no menu bar or Dock. Lumencast first places a borderless window on the projector's display and then asks for full screen, retrying until it works.

1. Wait a few seconds.
2. Open the projector's chip and choose the display again under **Send to**. This reopens the window.
3. On macOS, check the setting Displays have separate Spaces in System Settings, Desktop & Dock (its exact place varies by macOS version). This is a general macOS setting that affects full-screen windows on a second display.
4. If the projector window is on the laptop instead of the projector, see the next item.

## Output on the wrong screen

- Open the projector's chip, and under **Send to** choose the right display (they are listed by name and size, for example `EPSON PJ — 1920×1080`).
- If the projector picture covers your only screen, press **Esc** once to leave full screen for this session, then **F** to go back or a second **Esc** within 2 seconds to switch the projector to **Preview window (this screen)**. (Esc does nothing while the show is locked: hold **Hold to unlock** first.)
- If your displays are mirrored, Lumencast cannot use the projector separately. Set the projector to **Extended**: macOS System Settings, Displays, **Use as: Extended display**; Windows Win+P, Extend; Linux Join displays.
- The editor window always opens on your main display.

## AirPlay is laggy

AirPlay and other wireless displays add delay and can drop the picture. This is not something Lumencast can fix. Use an HDMI (or USB-C / DisplayPort) cable. AirPlay is fine for practice, not for a show with a camera or timing.

## A preview window is blank

A black preview window, or black light on a wall, usually has a simple cause:

- **Blackout is on.** Look at the top bar: **BLACKOUT ON**. Press B.
- **The projector has Blackout on** (the chip says **Blackout**). Open its popover and turn off **Black out this projector**.
- **No visible surface:** the surfaces are hidden (the eye icon) or at Brightness 0, or you are looking at a different projector than the one that shows the surfaces. Select each chip to check. A projector with no surfaces at all shows the test card, not black.
- **The window was closed:** the chip says **Preview closed**. Open its popover and click **Open preview window**.
- **A surface shows an image that is missing.** It shows a dim test card until you **Locate…** it.

If the window stays blank in a build you made yourself, try a release build (`--release`) and check your graphics driver is current.

## The projector name changed

Lumencast finds a projector by its **display name**. If the operating system names the display differently after a reconnect, or you plug a different projector in, the chip says **Missing** and its picture shows in a preview window.

1. Open the chip.
2. Under **Send to**, choose the display now listed.

Two displays with the same name appear as `NAME (left)` and `NAME (right)`, by their position. If you swap them, choose again. On the command line, `lumencast-cli displays` lists the names and `output 1 display EPSON PJ` sets one.

## Port 7878 is busy

The editor, and the live player (`lumencast-cli run`), listen on a local control port for the command line and for agents.

- The **editor** takes the first free port from 7878 to 7889. In Advanced mode the bottom bar shows which: `Control 127.0.0.1:7878`. If all of them are in use, the chip says "Control port busy" and the Settings window says "Agent control is off: ports … are busy". Close other copies of Lumencast, or programs using those ports.
- The **player** uses `127.0.0.1:7878` unless you give another address: `lumencast-cli run show.ron --control 127.0.0.1:7900`.
- To talk to a different port: `lumencast-cli send --addr 127.0.0.1:7879 status` (and `lumencast-cli mcp --connect 127.0.0.1:7879`).
- If you run the editor and the player at the same time, the editor takes the next free port, so `send` with no address may talk to the player. Use `--addr`.
- To not open the port at all, start the editor with `--no-control`.
- To pin the editor to one port (a second editor for a script or a test), set `LUMENCAST_CONTROL_PORT`, e.g. `LUMENCAST_CONTROL_PORT=7895`. If that port is busy, agent control is off.

## `send` says no answer in time

The editor answers commands, remotes and agents even while its window is behind another app, minimised or the screen is locked. If `lumencast-cli send` still waits and then says `no answer … in time`:

- A file dialog (**Open…**, **Choose image…**, **Save as…**) is open in the editor. Close it; everything waits for it.
- You are talking to another program. Check the address: the editor takes the first free port from 7878 (see below).
- The editor is stuck. Press **B** in its window if it reacts; otherwise quit and reopen it (it offers to restore your work).

To check that commands, remotes and the outputs keep running with the editor in the background on your computer, run `scripts/background-check.py` from the source folder (see its `--help`). It starts its own editor on another port, hides its window and measures.

## The menu bar is missing or an item is greyed out

- **Where the menus are.** On macOS: in the menu bar at the top of the screen, while Lumencast is the active app (click the editor window first; macOS hides the menu bar over a projector's full-screen output). On Windows and Linux: **File Edit Surface View Output Window Help** at the top left of the editor window; **Alt** with the underlined letter opens one (Alt+F is File), and the project's name is in the window's title.
- **macOS shows the menus inside the window instead.** The menu bar could not be built; every command is still there, at the top left of the window. Use **Help ▸ Report a Problem** and send the log.
- **An item is greyed out.** It does not apply right now: Paste with nothing copied, Revert to Saved when nothing changed since the last save, Convert to Polygon with no rectangle selected, the tools outside the Map view, the surface items with nothing selected. In the locked Show view only Blackout, Unlock the show, Save, Quit, Help and the window items work; unlock first (hold **Hold to unlock**, or press ⌘L twice).
- **Copy or Paste did the wrong thing.** While you are typing in a text field (renaming, the search box, the command field), Edit ▸ Cut, Copy, Paste, Select All, Undo and Redo work on the text, and the other Edit and Surface items wait until you finish typing. Press Enter or Esc, or click the canvas, to work on surfaces again.
- **A menu item shows a letter in brackets** (macOS, for example **Hide / Show (H)**). That is its key: macOS menus cannot use a key without ⌘, so the key is shown in the title and works on the canvas as usual.
- **Make Mask says Make Normal Surface.** Every selected surface is a mask already; choosing it turns them back into normal surfaces.

## Calibration is off

- **One dot or point has a red error.** Click **Redo** next to it and click it again, zoomed in. One bad click spoils the whole solve.
- **"Every dot is on one plane, so the lens shift comes from the placement."** Put two or three dots on the floor or a box and solve again, or set the throw ratio from the projector's spec sheet first.
- **The scan is huge or tiny.** The app exported centimetres or millimetres: pick the unit under **Scan units**.
- **The marker is beside your feet, not under them.** The camera or projector moved since calibrating, or the floor marks were measured from the wrong corner (the origin is the main wall's bottom-left corner). Calibrate again.
- **"Pose model: pose model 'rtmo-s-640.onnx' not found".** Run `scripts/fetch-models.sh` once, or use a printed tag or Capture instead.

See [Calibration](13-calibration.md).

## The phone camera does not connect

The phone and the computer must be on the same network, and venue Wi-Fi often keeps devices apart: use the phone's hotspot. Open the `https://` address in Chrome and tap **Advanced → Proceed** on the certificate warning. More fixes: [Use your phone as a camera](18-phone-camera.md#troubleshooting).

## The people mask loses people in the projection

**Symptom:** Don't light people (or a Silhouette, or the Shadow outline) works on people in front of a plain wall, but flickers or misses them where bright, busy content lands on them, often just as they walk in.

**Cause:** the projection paints people in the same colours as the wall, so the camera loses them.

**Fix:**

1. Under **People** in the projector's chip popover, switch on **Ignore the projection** and click **Learn how the projection looks…** (the camera must be aligned first). See [When the projection lands on people](15-keep-light-off-people.md#when-the-projection-lands-on-people).
2. Raise **Hold people for** (default 1 s) if people still blink out for a moment.
3. `Fit 30% (poor: learn it again)`: dim the room, check nothing moved in front of the camera, and learn it again.
4. `Paused: most of the picture differs from the learned light`: the room's light changed a lot (lights on, a door open) or the projector was swapped; learn the light again.
5. Health says `camera seems to have moved: align again`: the camera was knocked. Align again, then learn the light again.
6. A camera with fully automatic exposure is handled, but a camera that can lock its exposure and white balance (in its own settings app) gives the steadiest results.
7. For a permanent install, an infrared camera does not see the projection at all (see [the hardware way](15-keep-light-off-people.md#the-hardware-way-light-the-camera-can-see-and-the-projector-cannot)).

## Other things people hit

- **Everything is locked and nothing changes.** You are in the Show view. Hold **Hold to unlock**, or press ⌘L twice (or hold it for a second).
- **A key does nothing.** Single-letter keys do not work while you are typing in a text field. Click the canvas first. V, R, P and M work in the Map view only. Press **?** for the full list of keys and where they work.
- **The sample reappears.** The first-run screen shows only when there is no recent project. Opening or saving a project makes it the recent one.
- **Images go missing on another computer.** Save the project, put the pictures in the same folder as the project, and copy the whole folder.
- **"was changed outside Lumencast".** Another program changed the file. Choose **Reload** to take its version, or **Keep mine**.
- **The surface looks squashed on a drawn shape.** A drawn shape's content fills its bounding box and is not warped. Use a Rectangle for a wall seen at an angle.

Still stuck? Open an issue at <https://github.com/ryyansafar/lumencast> and include what the bottom bar and the Health pill say.
