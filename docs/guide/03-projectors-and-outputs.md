# Projectors and outputs

In Lumencast a **projector** (also called an output) is one picture of a fixed size, with its own surfaces. Each projector is sent to one place: a real projector, a preview window on your screen, or only the 3D room. A project holds 1 to 16 projectors.

Contents: [The outputs strip](#the-outputs-strip) · [Chip states](#chip-states) · [The output popover](#the-output-popover) · [Preview windows](#preview-windows) · [Several projectors](#several-projectors) · [Resolution](#resolution) · [Mirrored versus extended](#mirrored-versus-extended) · [Unplugged displays](#what-happens-when-a-display-is-unplugged) · [Cable versus AirPlay](#cable-versus-airplay) · [Health](#the-health-pill)

## The outputs strip

The strip under the top bar has one **chip** per projector, a **+ Projector** button, and the **Health** pill at the right.

A chip reads, left to right: a state dot, the id (`P1`), the projector's name, where it goes, its resolution and a state word. Example: `P1 Projector 1 · EPSON PJ · 1920×1080 · Live`. With Advanced on, the chip also shows the frame rate.

- Click a chip to **select** that projector. The canvas then shows its picture and its surfaces.
- Click the selected chip (or the small arrow on its right) to open its **output popover**. Click again to close it.
- With more than three projectors the chips drop the display name; with more than five they drop the resolution too.
- **+ Projector** adds another projector, selects it, and says "Open its chip to choose where its image goes." It disappears at 16 projectors, and while the show is locked.

![Two projectors in the strip](../../design/screenshots/03_two_projectors.png)

## Chip states

Each chip says its state in words as well as colour.

| State word | Dot | Meaning |
|---|---|---|
| **Preview** | grey | The picture is in a window on this screen. |
| **Live** | green | The picture fills a real display, borderless. |
| **Room only** | hollow grey | No window; the picture only shows in the 3D room. |
| **Missing** | amber | The projector is set to a display that is not connected. |
| **Slow · 41 fps** | amber | The output has run more than 20% below its display's refresh rate (or, when the rate is unknown, below the editor's usual rate) for 3 seconds. |
| **Blackout** | red | Blackout is on, for everything or for this projector. |
| **Preview closed** | grey, dashed border | You closed the preview window. |

Blackout takes priority over all other states.

## The output popover

Click a selected chip to open it. From top to bottom:

- **Title** such as `P1 · Projector 1`. In Advanced the name is an editable field.
- **Send to**, with one choice:
  - **Preview window (this screen)**
  - one row for each connected display, as `NAME — 1920×1080`. If two displays have the same name, they get "(left)" and "(right)" from their position.
  - **3D room only**
  - If the project points at a display that is not connected, a row `NAME — not connected` appears in amber.
- **Resolution**, such as `1920×1080`, with `· matches display` when it equals the display's size, and a **Change** link. Change shows `1280×720`, `1920×1080`, `1920×1200` and `3840×2160`. In Advanced it also shows a **Custom…** pair of number boxes (64 to 8192 pixels) and a **Lens shift** slider.
- **Identify** shows the test card on this output for 5 seconds. The card shows a full grid, a centre cross, edge ticks, the projector's name and size, and a frame counter. If the preview window was closed, **Open preview window** also appears here.
- **Black out this projector** (a switch). This is separate from the global Blackout button. It is never saved in the project.
- **Edges**, both off until you switch them on:
  - **Soft edges on all surfaces** turns soft edges on (or off) for every surface of this projector at once, as one undo step. Each surface's width and shape are set in its Look; see [Soft edges](05-looks.md#soft-edges).
  - **Projector edge fade** fades the projector's whole image to black towards its border (with a **Fade width**, 0 to 400 projector pixels, default 60). It hides the faint grey frame of the image when content fills it. Guides are never faded.
  - **Guides on projector** off, or the **Show** view, also hides the outline lines. See [Full immersion](05-looks.md#full-immersion-no-visible-borders).
- **People**: the camera alignment and **Don't light people**; see [Keep light off people](15-keep-light-off-people.md).
- **Revert calibration…** lists your backups; see [Show day](10-show-day.md#revert-calibration).
- **Remove projector** (red). It removes the projector and its surfaces at once, with an **Undo** toast. It is disabled if it is the only projector.

![The output popover](../../design/screenshots/13_output_popover.png)

![The Edges block: soft edges on all surfaces and the projector edge fade](../../design/screenshots/53_projector_edges.png)

If you choose a real display when only one display is connected, the projector picture covers your only screen. Press **Esc** once to take it out of full screen for this session only; the saved projector target does not change and the editor shows a toast. Press **F** on the output, or open its chip and click **Back to fullscreen**, to go back. To really switch the projector to **Preview window (this screen)**, press Esc again within 2 seconds or choose that target in the chip. Closing the output window has the same two-step protection. Esc does nothing while the show is locked.

## Preview windows

A preview window is a small always-on-top window that shows exactly what a projector would show. It is titled `Projector 1 — virtual`. Use it to practise without a projector, or to watch a second projector.

- Preview windows stack down the right edge of your main screen.
- Closing one is fine: the chip shows **Preview closed**. Click **Open preview window** in its popover to bring it back.
- While the show is locked, preview windows cannot be closed.
- If a projector's display is missing, you get a preview window titled `Projector 1 — waiting for display 'NAME'` until the display returns.

If the preview window is blank, see [Troubleshooting](troubleshooting.md#a-preview-window-is-blank).

## Several projectors

1. Press **+ Projector**.
2. Open the new chip and choose where it goes.
3. Select a chip to draw and edit on that projector. Surfaces belong to one projector; the surfaces list shows the selected projector's surfaces.

Projectors and surfaces are numbered separately (P1, P2 and S1, S2). Each projector has its own resolution. You can mix a 1920×1080 projector and a 1280×720 one.

Lumencast does not blend the edges of overlapping projectors. Plan each projector to light its own area.

## Resolution

Set each projector's resolution to the **native resolution** of the real projector, and check that `· matches display` shows in its popover. Matching means one projector pixel is one real pixel, so the 1-pixel arrow-key nudges mean what you expect.

A projector's picture is fitted inside its display without stretching. If the sizes do not match, you see black bars or a scaled picture.

## Mirrored versus extended

If your computer **mirrors** the projector (shows the same picture on both), Lumencast cannot use the projector as a separate output. Lumencast detects this when two displays have the same position and size. It warns you on the first-run screen, and the Health pill says "Your displays are mirrored. Projectors need an extended display." with a **How to fix** link:

- macOS: System Settings, Displays, choose the projector, **Use as: Extended display**.
- Windows: press Win+P, **Extend**.
- Linux: your desktop's display settings, **Join displays**.

## What happens when a display is unplugged

- The project keeps the display's name as its target, so you can prepare a show away from the venue.
- The chip turns amber and says **Missing**. A bar under the strip says `EPSON PJ is not connected. Projector 1 is showing in a preview window.` with a **Choose display** button and a dismiss cross (the warning stays in Health).
- The projector shows in a preview window until the display returns. Display names are re-read every few seconds, so plugging the projector back in is picked up without restarting.
- A display is matched by name. If macOS renames the display after reconnecting, choose it again in **Send to**. See [Troubleshooting](troubleshooting.md#the-projector-name-changed).

![A missing display](../../design/screenshots/07_missing_display.png)

## Cable versus AirPlay

- **HDMI or another cable:** no added delay, the most reliable. Use this for the show.
- **AirPlay or other wireless displays:** works as a display, but adds noticeable latency and can stutter or disconnect. That is bad for camera-driven effects. Use it only for practice.

## The health pill

The pill at the right of the strip says **All good** or `1 warning` / `2 warnings`; information notes do not count as warnings. Click it to see each item with at most one action:

- `Blackout on` (or `Blackout on for P2 Wall`) while the outputs are black
- `EPSON PJ is not connected. Projector 1 is showing in a preview window.` **Choose display**
- `Your displays are mirrored. Projectors need an extended display.` **How to fix**
- `Projector 1 is running at 41 fps (below its display's rate).`
- `Camera "NAME" is not available.` **Choose camera**
- `Not saved to the project file for 4 min (autosaved).` **Save** — an information note while autosave succeeds, not a warning
- `Autosave failed: disk is full.`

In the locked Show view the same checks also name every output that is not on a projector (preview window, closed preview, 3D room only) and an untitled or unsaved project, and the bottom bar lists every warning by name. See [Show day](10-show-day.md#the-show-view-lock).

Health only lists what Lumencast can check. It cannot tell if your projector's keystone is off, whether the lens is in focus, or if the computer will go to sleep. Use the [checklist](10-show-day.md#pre-show-checklist).

Next: [Surfaces](04-surfaces.md).
