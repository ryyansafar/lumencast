# Surfaces

A **surface** is a shape on a projector's picture. Light only appears inside it. You make one surface for each thing you want to light: a wall, a box face, a window, a doorway.

Contents: [Tools](#the-tools) · [Rectangle](#rectangle) · [Draw shape](#draw-shape) · [Adjust](#adjust-edit-points-and-move) · [Nudging](#nudging-with-the-keyboard) · [The list](#the-surfaces-list) · [Order](#order-whats-on-top) · [Folded outlines](#folded-outlines) · [Masks](#masks) · [Selection](#selection-and-menus)

## The tools

The **Surfaces** section on the left has four tools. The active one is highlighted.

| Tool | Key | Does |
|---|---|---|
| **Adjust** | V | Select surfaces, drag points, move surfaces. |
| **Rectangle** | R | Drag out a four-corner surface. |
| **Draw shape** | P | Click points to draw any outline. |
| **Mask** | M | Draw a shape that lights nothing and hides what lies under it. |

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
- The surface's name appears on the canvas for the selected surface, and when you hover over any surface.

In **Advanced**, the Look section ends with a table of **Points (projector pixels)**. Each row (TL, TR, BR, BL, or 1, 2, 3…) has x and y boxes you can drag or type into.

## Nudging with the keyboard

The arrow keys make exact moves. They work while the pointer is over the canvas, or when no text field has focus.

1. Select a surface.
2. Optional: press **Tab** to pick a point, **Shift+Tab** to pick the previous point. The picked point shows a dot.
3. Press an arrow key. It moves the picked point by **1 projector pixel**. **Shift+arrow** moves it by **10**.
4. If no point is picked, the arrows move the whole surface by the same amounts.
5. **Esc** lets go of the picked point. Dragging a handle also picks it, so you can drag roughly and then fine-tune with the arrows.

Every nudge can be undone. With Advanced on, the line above the canvas shows the point and its x, y in pixels.

## The surfaces list

The left panel lists the selected projector's surfaces. Each row shows: an **eye**, the id (`S1`), the name, a **lock** (shown while locked or hovered), and icons for the shape (a polygon mark for drawn shapes), masks and the source (pattern, image or camera).

- Click a row to select the surface and switch to **Adjust**.
- The **eye** shows or hides the surface on the projector ("Show or hide on the projector"). Hidden surfaces have dim names and a dim outline on the canvas.
- The **lock** keeps mouse drags on the stage from moving the surface. Locked surfaces are still selectable by right-click and in the list.
- **Rename:** double-click the name (or use **…** then **Rename**). Type the new name, press **Enter** to keep it, or **Esc** to cancel.
- **Duplicate** (button, or **⌘D**) copies the selected surface, nudged slightly down and right, named "NAME copy". It keeps the look, the React settings and the brightness.
- **…** (more) menu and right-click menu: the full surface menu described in [Selection and menus](#selection-and-menus).
- **Delete** also works with the Delete or Backspace key (in Adjust, not while drawing). A toast "NAME deleted" has an **Undo** button.

The list shows about six rows at once and scrolls.

## Order: what's on top

Surfaces are drawn in list order: lower rows first, so **later rows appear on top**. **Bring to front** moves a surface to the end of the list (on top); **Send to back** moves it to the start.

Where surfaces overlap, a surface on top covers the ones below it, scaled by its Brightness. Masks are the exception: they are always black over every content surface of their projector, wherever they sit in the list.

## Folded outlines

If two edges of a surface cross (a "bow-tie" rectangle, or a folded shape), its outline turns amber, its points get an amber halo, and the hint says "This outline crosses itself. Move the highlighted point." Move the point that has crossed.

## Masks

A **Mask surface** lights nothing and hides everything under it on its projector. Use it for objects standing in front of the wall: a speaker stack, a chair, a plant.

1. Press **M**.
2. Drag a rectangle, or click points round the object exactly as with **Draw shape**. Finish the shape in the usual way.
3. The surface is named `Mask N` and the status line says it stays black over everything on the projector.

Masks draw over content surfaces regardless of list order. A mask has no look: the Look section explains this and offers **Make content**. To turn an ordinary surface into a mask, or back, use its right-click menu (**Make mask** / **Make content**) or the command `role <surface> mask|content`.

![A mask over an object in front of the wall](../../design/screenshots/19_canvas_mask.png)

## Selection and menus

Selection is runtime state only; it is not saved in the project.

- **Click** selects one surface. On the canvas, **Shift-click** or **⌘-click** adds a surface to the selection or removes it again. In the list, **⌘-click** toggles one row and **Shift-click** selects the range from the primary row to the clicked row.
- **Drag on empty canvas** makes a marquee: every unlocked surface whose outline touches the box is selected. Hold **Alt** while dragging to select only surfaces completely inside it.
- **⌘A** selects every surface of the current projector, **⌘Shift+A** or clicking empty canvas selects none, and **⌘Shift+I** inverts the selection.
- Locked surfaces let clicks and drags pass through to what lies below, but right-click can still open their menu.
- The last surface picked is the primary one: Look shows it and Rename renames it. With several selected, Look edits the same value on all of them.

Copying and editing:

- **⌘C / ⌘V** copies and pastes surfaces, including their shapes and looks. Each paste lands 10 projector pixels further down and right. The clipboard is also written as Lumencast text to the system clipboard, so surfaces can be pasted into another Lumencast window.
- **⌘X** copies and deletes. **⌘D** duplicates.
- **⌘Alt+C / ⌘Alt+V** copies and pastes only the look (source, React settings and brightness).
- **H** hides the selection or shows it again. **L** locks it or unlocks it. Locked surfaces cannot be dragged or nudged, but can still be hidden, reordered, copied or deleted.
- **`]`** / **`[`** bring forward / send backward; **Shift+]** / **Shift+[** bring to front / send to back.

**Right-click** opens a menu beside the pointer. On a surface it contains Rename, Duplicate, Delete, copy and paste, hide/show, lock/unlock, Make mask / Make content, ordering, Select same source, Select all, Invert selection, Fit to raster (reset shape), and Convert to polygon for rectangles. On a point it contains Reset this point, Delete point, Insert point after and Select all points. On empty canvas it contains Paste, selection items, New rectangle here, New full-size rectangle and the Guides on projector switch. Menus close with Esc or a click elsewhere and can be used with the arrow keys and Enter.

![A surface's right-click menu](../../design/screenshots/16_context_menu.png)

![Three surfaces selected](../../design/screenshots/17_three_selected.png)

Next: [Looks](05-looks.md).
