# Draw on the wall

Turn a projected wall into a giant drawing board, like a smart board, but with bare hands: people touch the wall and paint lands exactly under their fingers. It is made for workshops: several people can draw at once, each hand with its own stroke, and both hands of one person can draw.

You need one camera that sees the wall (a webcam is enough), a [Drawable wall](07-following-people.md#the-effects) surface, and about a minute to **Touch the dots**.

Contents: [How it works](#how-it-works) · [Setting it up](#setting-it-up) · [Touch the dots](#touch-the-dots) · [Draw when](#draw-when) · [Spray graffiti](#spray-graffiti) · [The colour palette](#the-colour-palette) · [Several people](#several-people) · [Commands](#commands) · [Troubleshooting](#troubleshooting) · [Limits](#limits)

## How it works

- **The drawing camera.** Each projector can have one *drawing camera*. Only that camera's hands draw on that projector's Drawable walls, so people seen by other cameras (in the audience, at another wall) cannot paint. Without one (**Auto**) a Drawable wall works as before, with its own camera.
- **Where a hand points.** The body keypoints give the wrist and the elbow, not the fingers. Lumencast moves the wrist on along the forearm by a hand length, then looks at the person's outline (the segmentation model's body mask) for where the hand really ends. Hands come from the body keypoints and outline only, never from dark areas, so **shadows on the wall do not matter**.
- **Any angle.** Touch the dots measures exactly how the camera's picture lands on the projector's image for the flat wall. A hand touching the wall lands on the right spot whatever the camera's angle, even if the projector is somewhere else entirely. Bodies away from the wall land only roughly (that is fine for drawing).
- **Cursors.** Every hand gets a ring on the wall where it points: a ring while it hovers, a filled disc while it draws. The ring is magenta, cyan or orange, whichever is furthest from your paint colours.

## Setting it up

1. **Place the camera.** Two good choices:
   - **Close to the wall, looking along it** (a grazing angle, for example on a stand at one end of the wall, about 30 cm out). Best for a workshop: it sees when a hand really touches the wall, and people stand between it and the wall less often.
   - **In front of the wall**, beside or under the projector. Simpler; it cannot tell touching from hovering, so people hold still to start a stroke.
   Fix it so it cannot move. It must see the whole projected area.
2. Give a surface the **Drawable wall** look: Look → **People** → Effect **Drawable wall**.
3. In the Look, under the Drawable wall settings, choose the **Drawing camera** (the same block is in the projector's chip popover, under People).
4. Click **Touch the dots…** and do [Touch the dots](#touch-the-dots).
5. Pick the **Brush**: Marker, or [Spray](#spray-graffiti) for a graffiti wall. Turn on the [colour palette](#the-colour-palette) if people should choose their own colours.
6. Draw. **Clear drawing** wipes the wall; **Save as PNG…** keeps a copy.

## Touch the dots

The projector goes black and shows 9 numbered targets (or 4). The current one is big, with a gold ring around it.

1. Stand at the wall. Touch the current target with your hand (fingertip or flat hand, the same way people will draw) and **hold still for about a second**. The gold ring closes in while you hold; a chime says it is taken.
2. Lower your hand and touch the next one. The corners come first, so after 4 touches a pink ring appears on the wall where the camera sees your hand. Check it follows you; every touch makes it more exact.
3. After the last target the window says, for example, `Aligned with 9 touches: 2.1 px error (good)`, with the error of each touch. Under 3 px is good, up to 8 usable.

- A touch far from the current target is refused (`That touch was far from target 5`), and so is the same spot touched twice.
- **Undo last touch** takes one back; **Retry** starts again; **4 targets** is quicker (with 4 the error always reads 0, so 9 is better for a check).
- The result is saved like the dots of [Align webcam to projector](15-keep-light-off-people.md), so the people mask and every people effect placed **Aligned to projector** use it too.
- Only raised hands count, so a hand resting by someone's side never touches a target.

## Draw when

| Choice | What happens | Best for |
|---|---|---|
| **Auto** | Touching wall when the camera looks along the wall, else Pointer held. The menu says which one it uses now. | Most setups. |
| **Touching wall** | A hand draws only while it is on the wall. With a camera along the wall Lumencast learns where the wall is in its picture from your touches (they all lie on a thin band); a hand off the band is hovering. With calibrated cameras the room's 12 cm rule (Reach) is used instead. | A camera close to the wall. |
| **Pointer held** | Hold a hand still for the **Hold** time (0.3 s) to start a stroke, then move to draw. The stroke ends when the hand is lost, leaves the surface or stays still for 1.5 s (move away before starting again). Hands resting by the side never start a stroke. | A camera in front of the wall. |

**Show hand cursors on the wall** turns the rings on or off.

## Spray graffiti

The **Brush** can be a **Marker** (the original soft solid line) or a **Spray** can. Spray is a soft airbrush: a speckled cone of paint that is see-through, so passing over the same spot again **builds it up**, darker and more solid — hold the can still and the spot saturates, just like the real thing. It turns the wall into a digital graffiti wall.

- **Size** is the width of the line (or the core of the spray), in metres.
- **Spread** (Spray only) sets how wide and feathered the cone is: low is a tight dot, high is a broad, soft mist.
- **Let heavy paint drip** (Spray only, off by default) lets a few thin runs trickle down and dry where paint has pooled.

Marker is the default, so walls made before this stay exactly as they were.

## The colour palette

Turn on **Colour palette on the wall** to show a strip of colour swatches along the bottom (or top) edge of the wall. A hand that hovers over a swatch picks that colour for its next strokes — the picked swatch gets a bold white frame, and every swatch has a thin frame that contrasts with it, so even the black swatch shows on a black wall. Each hand keeps its own colour, so two people can paint in different colours at once. Picking never paints a stroke.

With **Don't light people** on the same projector, the palette strip and the hand cursors stay lit on top of the people mask, so a hand reaching for a swatch never erases it; the paint itself stays under the mask, so people are still not lit.

- **Strip** puts the palette along the **Bottom** or the **Top**.
- **Add colour** / **Remove last** and the colour buttons edit the swatches (1 to 16). The default set is a graffiti palette including black and white.
- With the palette off, left hands paint in colour A and right hands in colour B (the surface's two colours), as before. A hand that has not picked yet also uses those.

## Several people

- Each hand of each person draws its own stroke, keyed by the tracker's id for that person, so strokes never jump between people when they cross. If two people swap ids anyway, the stroke ends rather than drawing a line across the wall.
- Colours come from the [palette](#the-colour-palette) each hand picked, or, with the palette off, colour A for left hands and colour B for right hands.
- Up to 9 cursors show at once.

## Commands

```text
source 1 drawing
fx 1 draw-camera Wall cam          # only this camera's hands draw on surface 1's projector
fx 1 draw-camera default           # the first camera found
fx 1 draw-camera auto              # back to each wall's own camera
fx 1 draw-when auto|touching|held
fx 1 cursor on|off
fx 1 brush-style spray             # or marker (the default)
fx 1 spread 0.6                    # spray cone width/softness, 0..1
fx 1 drips on|off                  # spray paint runs downward
fx 1 palette on|off                # the on-wall colour swatches
fx 1 palette position bottom|top
fx 1 palette colors #ffffff #000000 #ff2222 #22cc44 #2233ff
align-camera 1 Wall cam touch      # Touch the dots, 9 targets (touch 4 for four)
clear 1
```

The drawing camera is kept per projector: every Drawable wall on that projector uses it. Over MCP, `align_camera` takes `action: "touch"` and `targets: 4 or 9`.

## Troubleshooting

- **No pink ring after 4 touches.** The camera must see your hand: check the window's picture shows a `hand` circle. The pose model must be on for that camera (Cameras panel → Pose). In a dark room add a little light on the people (not on the wall).
- **The ring is a few centimetres off.** Touch the dots again with 9 targets, touching the way people will draw. With no body outline (the segmentation model missing) the tip is guessed from the forearm: run `scripts/fetch-models.sh`.
- **Strokes start when nobody touches** (Touching wall with a front camera). Choose **Pointer held**, or move the camera to look along the wall.
- **Projected colours on hands.** Bright or flickering content on skin can make the pose model unsure for a moment; the tip is smoothed and the last good one is kept for 0.2 s, so short dropouts do not break a stroke. Darker, calmer content behind the drawing area helps.
- **Shadows.** They are ignored: nothing here looks at dark areas.

## Limits

- Fingers are not tracked one by one: the tip is the end of the hand along the forearm. A fist reads as its knuckles, a pointing finger as its tip.
- Touching wall with a front camera cannot be measured from one picture; it needs a camera along the wall (or two calibrated cameras).
- A pen (an infrared or LED marker) is not supported yet; hands only.
- Strokes last for the session (Save as PNG keeps them).
