# Surfaces

A **surface** is a shape on a projector's picture. Light only appears inside it. You make one surface for each thing you want to light: a wall, a box face, a window, a doorway.

Contents: [Tools](#the-tools) · [Rectangle](#rectangle) · [Draw shape](#draw-shape) · [Adjust](#adjust-edit-points-and-move) · [Side handles](#side-handles-move-one-edge) · [Transform box](#the-transform-box-scale-and-rotate) · [Nudging](#nudging-with-the-keyboard) · [On the projector](#what-the-projector-shows-while-you-work) · [The list](#the-surfaces-list) · [Order](#order-whats-on-top) · [Folded outlines](#folded-outlines) · [Masks](#masks) · [Selection](#selection-and-menus)

## The tools

The **Surfaces** section on the left has four tools. The active one is highlighted. They are also in the **Surface** menu.

| Tool | Key | Does |
|---|---|---|
| **Adjust** | V | Select surfaces, drag points and edges, move, scale and rotate surfaces. |
| **Rectangle** | R | Drag out a four-corner surface (Surface ▸ New Rectangle). |
| **Draw shape** | P | Click points to draw any outline (Surface ▸ Draw Shape). |
| **Mask** | M | Drag a rectangle or click points round an object: the new surface is a [mask](#masks) (Surface ▸ New Mask). |

The keys work in the Map view when you are not typing in a text field. **M** starts the same drawing tools as Rectangle and Draw shape, but the new surface becomes a mask.

The hint line above the canvas always tells you the next step for the current tool.

## Rectangle

A rectangle surface has exactly four corners. Its picture is warped so that it fits the corners in perspective, even when they are not at right angles. This is what you use for a flat wall seen at an angle.

1. Press **Rectangle** (or R).
2. Drag from one corner of the object to the opposite corner. The hint says "Drag from one corner of your object to the opposite corner."
3. Release. The surface is created, selected, and the tool returns to **Adjust**. The status line says "Added S1. Drag its corners to fit."

A drag smaller than about 1 percent of the picture is ignored. The corners are named **TL**, **TR**, **BR**, **BL** (top-left, top-right, bottom-right, bottom-left) and carry fixed colours: red, green, blue, yellow. The projector's test card has coloured blocks in the same colours.

The new surface is named "Surface N". The first surface in a project shows the Test card; later ones start with a different pattern so you can tell them apart.

## Draw shape

Use this for any outline: a triangle, a window with an arch, an irregular object.

1. Press **Draw shape** (or P). The hint says "Click to place the first point."
2. Click to place points around the object. A line follows your mouse from the last point.
3. To finish, do one of these:
   - click on the **first point** (a larger ring appears when you are close enough to click it),
   - press **Enter**,
   - double-click.
4. You need at least **3 points**.

While drawing:

- **Backspace** removes the last point.
- **Esc** cancels the whole shape. The status line says "Drawing cancelled".
- Pressing another tool cancels it too.

When you finish, the surface is named "Shape N", selected, and the tool returns to **Adjust**.

A drawn shape's picture is **not** warped in perspective. Its content fills the shape's bounding box (the smallest rectangle around it) and the shape cuts the picture out. For a wall seen at an angle, use a Rectangle instead. For objects in front of the wall, a Draw shape is usually right.

![Drawing a shape](../../design/screenshots/05_pen_tool.png)

## Adjust: edit points and move

With **Adjust**:

- **Click** a surface to select it. Click empty canvas to deselect.
- **Drag a handle** (the rings on the selected surface) to move that point. Handles can be dragged only on the selected surface. They stay within a little beyond the picture's edge, so a surface can bleed off it.
- **Drag inside** a surface to move the whole surface.
- Rectangle handles are coloured (red, green, blue, yellow). A drawn shape's points are white rings, each with a number; point 1 has a filled centre.
- The surface's name appears on the canvas for the selected surface, and when you hover over any surface. The surface under the mouse also gets a brighter outline, on the canvas and on the projector.
- The mouse pointer tells you what a drag will do: a hand on a corner, resize arrows on a side handle or the box's squares, a turning arrow on the rotate handle, a move cross inside a surface.

In **Advanced**, the Look section ends with a table of **Points (projector pixels)**. Each row (TL, TR, BR, BL, or 1, 2, 3…) has x and y boxes you can drag or type into.

## Side handles: move one edge

The surface you edit (one surface selected) has a small **dot in the middle of every edge**, between its corners.

- **Drag a dot** to move that whole side: both of its corners follow the mouse together, so you can push one side of a surface out to the edge of a wall without touching the others.
- Hold **Shift** while dragging to move the side **straight out** (along the line at right angles to it), without sliding it sideways.
- **Click a dot** (or press **Tab** until it is picked: Tab goes through the corners, then the edges) to pick that edge for the arrow keys: an arrow moves it by 1 projector pixel, Shift+arrow by 10.

Each drag is one undo step. On the projector the edge thickens while you hover or drag it, and the crosshair goes through its middle with an `X … Y …` readout.

## The transform box: scale and rotate

With one or more surfaces selected, a **dashed box** surrounds them on the canvas (never on the projector), with eight small squares and a round handle above it.

| Drag | Does | Hold |
|---|---|---|
| A **corner square** | Scales the selection from the opposite corner | **Shift** keeps the proportions, **Alt** scales from the centre |
| A **side square** | Stretches it one way only | **Alt** stretches from the centre |
| The **round handle** above the box | Rotates the selection around its centre | **Shift** turns in 15° steps |

It works on several surfaces at once: they scale and turn together, around the middle of the whole selection. Each drag is one undo step, and points never go further than half a picture past its edge. On the projector the selection stays outlined and the crosshair marks its centre while you drag. [Locked](#selection-and-menus) surfaces are left out of the box and keep their shape.

## Nudging with the keyboard

The arrow keys make exact moves. They work while the pointer is over the canvas, or when no text field has focus.

1. Select a surface.
2. Optional: press **Tab** to pick a point, **Shift+Tab** to pick the previous point. After the last corner, Tab goes on to the edges (see [Side handles](#side-handles-move-one-edge)). The picked point shows a dot.
3. Press an arrow key. It moves the picked point (or edge) by **1 projector pixel**. **Shift+arrow** moves it by **10**.
4. If no point is picked, the arrows move the whole surface by the same amounts.
5. **Esc** lets go of the picked point. Dragging a handle also picks it, so you can drag roughly and then fine-tune with the arrows.

Every nudge can be undone, and what moved flashes briefly on the projector so you can find it on the wall. With Advanced on, the line above the canvas shows the point and its x, y in pixels.

## What the projector shows while you work

With **Guides on projector** on (top bar, or **G**), the projector highlights whatever you touch on the canvas, so you can work while looking at the wall. The guides have a dark edge round every line and a dark backing behind every label, so they stay visible on white, black, colours and busy pictures.

| On the canvas | On the projector |
|---|---|
| Mouse over the canvas, nothing else going on | A crosshair across the whole picture at the mouse |
| Hover a surface | Its outline goes from dim to bright |
| Hover a corner, or an edge's dot | The corner's ring grows with a short cross; the edge thickens |
| Press and drag a corner or an edge | Full crosshair, a ring that pulses once, the edges at the corner thicken, and an `X … Y …` readout in projector pixels beside it (placed where it stays on the picture and clear of the corner's label) |
| Drag whole surfaces | A light tint over them and a crosshair at their centre |
| Several surfaces selected | All outlined; the primary one brighter |
| Rectangle, Draw shape, Mask | A crosshair at the mouse; a ring on the first point when a click there closes the shape |
| Arrow-key nudge | A short flash on what moved |
| Pick a surface in the list | A short pulse on it, so you can find it on the wall |
| Masks (not selected) | A dashed outline, since they are black on the wall |

Nothing moves or blinks when you are not doing anything. Guides never appear in the Show view, during Blackout, or in exported snapshots.

**Guide size**: in **Settings** (and **View ▸ Guide Size**) choose **Small**, **Medium** (the default) or **Large**. Guides scale with the projector's resolution, so they look the same on a 720p and a 4K projector; choose Large when the wall is far away. At Medium the labels are about 21 pixels tall on a 1080p projector, readable from about 5 m.

**Reduce motion** (Settings, or **View ▸ Reduce Motion**): no pulses or fades; flashes stay steady for the same short time.

## The surfaces list

The left panel lists the selected projector's surfaces. Each row shows: an **eye**, the id (`S1`), the name, a **lock** (shown while locked or hovered), and icons for the shape (a polygon mark for drawn shapes), masks and the source (pattern, image or camera).

- Click a row to select the surface and switch to **Adjust**.
- The **eye** shows or hides the surface on the projector ("Show or hide on the projector"). Hidden surfaces have dim names and a dim outline on the canvas.
- The **lock** keeps mouse drags on the stage from moving the surface. Locked surfaces are still selectable by right-click and in the list.
- **Rename:** double-click the name (or use **…** then **Rename**). Type the new name, press **Enter** to keep it, or **Esc** to cancel.
- **Duplicate** (button, or **⌘D**) copies the selected surface, nudged slightly down and right, named "NAME copy". It keeps the look, the React settings, the brightness, whether it is a mask, its Scene placement and its lock.
- **…** (more) menu: **Rename**, **Bring to front**, **Send to back**, **Delete**.
- **Delete** also works with the Delete or Backspace key (in Adjust, not while drawing). A toast "NAME deleted" has an **Undo** button.

The list shows about six rows at once and scrolls.

## Order: what's on top

Surfaces are drawn in list order: lower rows first, so **later rows appear on top**. **Bring to front** moves a surface to the end of the list (on top); **Send to back** moves it to the start.

Where surfaces overlap, a surface on top covers the ones below it, scaled by its Brightness. To keep light off an object in front of a wall, use a [mask](#masks): masks are always drawn on top, whatever their place in the list.

## Folded and collapsed outlines

If two edges of a surface cross (a "bow-tie" rectangle, or a folded shape), its outline turns amber, its points get an amber halo, and the hint says "This outline crosses itself, so part of it may not show. Move the highlighted point." Move the point that has crossed.

If a surface's points end up on a line or on top of each other, it encloses almost no area and shows nothing. Its outline turns amber too, and the hint says "This outline has almost no area, so it shows nothing. Drag its points apart."

The command line and agents are stricter: `points` and `add-surface` refuse an outline with almost no area (nothing is changed), and accept a folded one with a warning in the reply. `lumencast-cli validate` warns about both, and `validate --strict` fails on both. See [the command line](11-command-line.md#validate).

## Masks

A **mask** is a surface that lights nothing: it stays **black over everything on its projector**, whatever its place in the list. Use it for objects standing in front of the wall (a speaker stack, a chair, a plant), so the wall's picture does not land on them.

- **New mask:** press **M** (or the **Mask** tool, or **Surface ▸ New Mask**), then drag a rectangle over the object or click points round it like Draw shape (Enter, double-click or a click on the first point finishes; Backspace removes the last point; Esc cancels).
- **Turn a surface into a mask** and back: **Surface ▸ Make Mask / Make Normal Surface**, or the same item in the right-click menu. With several surfaces selected it changes them all (Make Normal Surface appears when every selected one is a mask already). In commands: `role 2 mask` and `role 2 normal` (`content` still works).
- **Feather and Grow:** select a mask and its Look section has **Feather** (0 to 100 projector pixels of soft edge; 0 is a hard edge) and **Grow** (−50 to +50 pixels: positive moves the edge out so the mask covers a little more, negative pulls it in). A soft, slightly grown edge hides a small misalignment round a real object better than a hard one. In commands: `mask 2 feather 20`, `mask 2 grow 8`; agents use `set_mask`. Both are saved with the project; older projects open with hard edges.
- On the canvas a mask is hatched. On the projector, when it is not selected, it has a dashed outline. Its side handles, the transform box, locking, copy, paste and duplicate work as for any surface.
- Masks are clicked first where they overlap other surfaces, since they are on top. Lock a mask (**L**) to click through it to the surface below.

![A mask over the box](../../design/screenshots/19_canvas_mask.png)

## Selection and menus

- **Click** a surface to select it; **Shift-click** or **⌘-click** (Ctrl-click on Windows and Linux) adds or removes one; **drag on empty canvas** draws a box that selects what it touches (hold **Alt** for only what is fully inside, **Shift** to add).
- **⌘A** selects all, **⇧⌘A** none, **⇧⌘I** inverts; **Esc** lets go of the picked points, then of the selection.
- **⌘C**, **⌘X**, **⌘V** copy, cut and paste surfaces (with their look); **⌥⌘C** and **⌥⌘V** copy and paste only the look.
- **H** hides or shows, **L** locks or unlocks the selection. Locked surfaces ignore clicks and drags on the canvas (clicks go through to what is below); select them in the list or right-click them to unlock.
- **Right-click** a surface, a point or empty canvas for a menu of what you can do there; every item shows its shortcut. A surface's menu has the everyday actions at the top (Rename, Duplicate, Delete, Copy, Paste, Hide, Lock, Make mask) and three submenus: **Edit ▸** (Copy look, Paste look, Select same source, Select all, Invert selection), **Arrange ▸** (Bring forward, Send backward, Bring to front, Send to back) and **Shape ▸** (**Fill the output**, which resets the shape to the whole projector image, and Convert to polygon).
- The same commands are in the menu bar (**Edit** and **Surface**). See [Shortcuts](shortcuts.md) for the full list.

Next: [Looks](05-looks.md).
