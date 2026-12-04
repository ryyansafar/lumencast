# Tutorial: your first wall

Goal: in about ten minutes, go from nothing to a flat wall with a shape mapped onto it, a look chosen and the project saved.

You need: a projector, a laptop, a cable, and a wall. Lumencast built and starting (see [Install and first run](01-install-and-first-run.md)).

Contents: [1 Connect](#1-connect-the-projector-as-an-extended-display) · [2 Start a project](#2-start-an-empty-project-and-send-it-to-the-projector) · [3 Find the edges](#3-find-the-edges-of-the-picture) · [4 Add a rectangle](#4-add-a-rectangle) · [5 Fit the corners](#5-fit-the-corners-to-the-wall) · [6 Choose a look](#6-choose-a-look) · [7 Save](#7-save) · [Next](#where-to-go-next)

## 1. Connect the projector as an extended display

Lumencast needs the projector to be a second screen with its own picture. It must not be mirroring your laptop.

1. Connect the projector with an **HDMI** (or USB-C / DisplayPort) cable and switch it on. A cable is the best choice: it has no added delay.
2. Set the projector up as an **extended** display:
   - macOS: System Settings, Displays, choose the projector, then **Use as: Extended display**.
   - Windows: press Win+P and choose **Extend**.
   - Linux: your desktop's display settings, **Join displays**.
3. Your desktop should now stretch onto the wall. Drag any window onto the projector to check.

AirPlay or another wireless link also works, but adds latency and sometimes drops the picture. Use a cable for anything interactive or live. See [Projectors and outputs](03-projectors-and-outputs.md#cable-versus-airplay).

On the projector itself, turn **keystone** off and use its **native resolution**. Lumencast does the perspective correction for you, and keystone first would soften the picture.

## 2. Start an empty project and send it to the projector

1. Open Lumencast. If this is the first run, choose your projector's card and press **Start**; you get a sample with three surfaces. For this tutorial it is cleaner to begin empty, so open the project menu (the file name at the top left, "Untitled") and choose **New**.
2. Look at the **outputs strip** under the top bar. It shows one chip, for example `P1 Projector 1 · This screen · 1920×1080 · Preview`.
3. Click the chip to open the **output popover**. (With several projectors, the first click only selects a chip; click the selected chip, or its small arrow, to open the popover.)
4. Under **Send to**, choose your projector. It is listed by its name and size, for example `EPSON PJ — 1920×1080`.

The wall now shows the projector's picture, borderless and full screen, and the chip changes to **Live** with a green dot. The picture on the canvas gets a thin green border. If you have only one display connected, Lumencast warns that the projector image will cover this screen; press **Esc** once to leave full screen for this session, **F** to go back, or Esc twice within 2 seconds to return this projector to a preview window.

## 3. Find the edges of the picture

A projector with no surfaces shows a **test card**: a grid over the whole picture, a centre cross, tick marks at the edges, a coloured block in each corner, and the projector's name and resolution. Use it to set up the projector.

1. Click **Identify** in the popover to show the test card for 5 seconds, if you need it again later.
2. Move, zoom and focus the projector until the card fills the wall as you want and its edges are sharp.
3. Check that the picture is roughly square to the wall. The corner blocks are red (top-left), green (top-right), blue (bottom-right) and yellow (bottom-left). You will see the same colours on the handles in the next steps.

The test card also reminds you: "Tip: turn off keystone on the projector and use its native resolution."

## 4. Add a rectangle

1. Close the popover by clicking outside it.
2. Click **Rectangle** in the **Surfaces** section on the left (or press **R**).
3. On the canvas, drag from one corner of the area you want to light to the opposite corner. The canvas shows what the projector sends. You do not need to be exact yet.

The new surface appears in the surfaces list (named "Surface 1"), is selected, and the tool goes back to **Adjust**. The wall now shows the test card inside your rectangle, with four coloured rings (the handles) on the canvas at its corners.

## 5. Fit the corners to the wall

Look at the wall, not the screen, for this step.

1. Make sure **Guides on projector** (top bar) is on. It is on by default. With guides on, the projector draws on the wall the outline of the surface you are editing, a ring on each of its corners labelled TL, TR, BR and BL, and a **crosshair**: a thin horizontal and vertical line across the whole picture, through the corner you are working on. Use the crosshair to line a corner up with a real edge or mark. Whenever your mouse is over the canvas and no corner is being worked on, the crosshair follows the mouse, so you can point at a spot on the canvas and see exactly where it lands on the wall.
2. Drag the **red** handle (top-left) on the canvas. As you drag, the wall shows the crosshair following it. Stop when the crosshair crosses the top-left corner of the wall area.
3. Do the same with the green (top-right), blue (bottom-right) and yellow (bottom-left) handles.
4. Fine-tune with the keyboard. Click a handle or press **Tab** to pick a corner (Tab goes to the next corner, Shift+Tab to the previous). Then use the **arrow keys**:
   - an arrow moves the corner by exactly **1 projector pixel**,
   - **Shift + arrow** moves it by **10 pixels**.
5. With no corner picked, the arrow keys move the whole surface by the same steps. Press **Esc** to let go of the picked corner.
6. Press **G** (or use the **Guides on projector** switch) to hide the guides and see how the picture looks without them. Press G again to bring them back.

Tips:

- Drag inside the shape to move the whole surface.
- Turn **Advanced** on (top bar) to see the numbers: the line above the canvas shows the corner you moved, for example `S1 · TL   x 112   y 74 px      ←→ 1 px · Shift 10 px`.
- Made a mess? **⌘Z** undoes. Every drag, nudge and slider move can be undone.
- Corners can go a little past the edge of the picture, so a surface can bleed off it.

For a shape that is not a four-corner rectangle, use **Draw shape**. See [Surfaces](04-surfaces.md).

## 6. Choose a look

In the **Look** section on the left (headed "Look · Surface 1"):

1. Under **Source** keep **Pattern**.
2. Open the **Pattern** list and choose, for example, **Plasma**.
3. Under **Colours**, click a swatch to change a colour.
4. Move **Brightness**, **Speed** and **Size** to taste.

All the patterns and controls are in [Looks](05-looks.md).

## 7. Save

1. Press **⌘S** (or the **Save** button in the top bar). Because the project is new, a dialog asks where to put it. The file ends in `.ron`.
2. The button changes to **Saved**, and the status line at the bottom shows the time.

From now on Lumencast also autosaves every 30 seconds while you have unsaved changes. See [Show day](10-show-day.md#autosave-backups-and-recovery).

## Where to go next

- Add more surfaces for the objects in front of your wall: [Surfaces](04-surfaces.md).
- Make the wall react to people: [Tutorial: react to the audience](06-tutorial-interactive-camera.md).
- Rehearse the show: [Show day](10-show-day.md).

![Projector guides on the wall](../../design/screenshots/14_projector_guides.png)
