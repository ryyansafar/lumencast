# Surfaces

A **surface** is a shape on a projector's picture. Light only appears inside it. You make one surface for each thing you want to light: a wall, a box face, a window, a doorway.

Contents: [Tools](#the-three-tools) · [Rectangle](#rectangle) · [Draw shape](#draw-shape) · [Adjust](#adjust-edit-points-and-move) · [Nudging](#nudging-with-the-keyboard) · [The list](#the-surfaces-list) · [Order](#order-whats-on-top) · [Folded outlines](#folded-outlines) · [Masks](#masks-coming-before-the-show) · [Selection](#selection-and-menus-coming-before-the-show)

## The three tools

The **Surfaces** section on the left has three tools. The active one is highlighted.

| Tool | Key | Does |
|---|---|---|
| **Adjust** | V | Select surfaces, drag points, move surfaces. |
| **Rectangle** | R | Drag out a four-corner surface. |
| **Draw shape** | P | Click points to draw any outline. |

The keys work in the Map view when you are not typing in a text field.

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

The left panel lists the selected projector's surfaces. Each row shows: an **eye**, the id (`S1`), the name, and icons for the shape (a polygon mark for drawn shapes) and the source (pattern, image or camera).

- Click a row to select the surface and switch to **Adjust**.
- The **eye** shows or hides the surface on the projector ("Show or hide on the projector"). Hidden surfaces have dim names and a dim outline on the canvas.
- **Rename:** double-click the name (or use **…** then **Rename**). Type the new name, press **Enter** to keep it, or **Esc** to cancel.
- **Duplicate** (button, or **⌘D**) copies the selected surface, nudged slightly down and right, named "NAME copy". It keeps the look, the React settings and the brightness.
- **…** (more) menu: **Rename**, **Bring to front**, **Send to back**, **Delete**.
- **Delete** also works with the Delete or Backspace key (in Adjust, not while drawing). A toast "NAME deleted" has an **Undo** button.

The list shows about six rows at once and scrolls.

## Order: what's on top

Surfaces are drawn in list order: lower rows first, so **later rows appear on top**. **Bring to front** moves a surface to the end of the list (on top); **Send to back** moves it to the start.

Where surfaces overlap, a surface on top covers the ones below it, scaled by its Brightness. Use this to cut a hole in a wall surface: draw an object's outline on top of the wall and set the top surface to **Solid colour** black with Brightness 1. This hides the wall's light behind the object. This is a manual workaround until real masks exist.

## Folded outlines

If two edges of a surface cross (a "bow-tie" rectangle, or a folded shape), its outline turns amber, its points get an amber halo, and the hint says "This outline crosses itself. Move the highlighted point." Move the point that has crossed.

## Masks (coming before the show)

**Coming before the show.** A **Mask surface**, made with the **M** key: a shape that lights nothing and hides what lies under it, for objects standing in front of the wall (a speaker stack, a person's chair, a plant). Until it ships, use the black-surface workaround above.

## Selection and menus (coming before the show)

**Coming before the show.** Today you select one surface at a time. Planned: shift-click and marquee selection, select all (⌘A), invert selection (⌘Shift+I), copy and paste, lock and hide, and right-click context menus. See the table at the end of [Shortcuts](shortcuts.md).

Next: [Looks](05-looks.md).
