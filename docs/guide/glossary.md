# Glossary

**Blackout.** Turns every projector black at once. Button **BLACKOUT** in the top bar, key B or ⌘B. Not saved in the project. See [Show day](10-show-day.md#blackout).

**Cue.** A prepared look for every surface (or some of them), stepped through with GO (Space in the Show view) and faded in over its fade time. Cues never move surfaces. See [Cues](14-cues.md).

**Corner pin.** Dragging the four corners of a flat shape so a picture fits a real surface seen at an angle. A Rectangle surface is a corner pin. The picture is warped in perspective between the corners. See also homography.

**Drawing camera.** The one camera whose hands draw on a projector's Drawable walls, mapped through its alignment so paint lands under the fingertips; others cannot paint. See [Draw on the wall](16-draw-on-the-wall.md).

**Guides (projector guides).** Lines the projector draws on the wall while you edit: the outline of the selected surface, a ring on each point and a crosshair through the point you are moving. Switch them with **Guides on projector** or G. Never shown in Show or during Blackout. See [Tutorial: your first wall](02-tutorial-first-wall.md#5-fit-the-corners-to-the-wall).

**Homography.** The mathematical rule that maps one flat four-sided area onto another in perspective. It is what a corner pin does, and what the camera's floor calibration uses to relate the camera's picture to the floor. See [Calibration](13-calibration.md).

**Touch the dots.** Aligning a camera to a projector by touching numbered projected targets with a hand and holding still, like calibrating a smart board. See [Draw on the wall](16-draw-on-the-wall.md#touch-the-dots).

**LiDAR scan.** A 3D model of the venue made with an iPhone or iPad Pro's depth sensor (Polycam, Scaniverse, 3D Scanner App, RoomPlan apps), exported as GLB, OBJ or PLY in metres. Lumencast calibrates projectors and cameras against it. See [Calibration](13-calibration.md#with-a-lidar-scan).

**Lens shift.** A projector lens feature that moves the picture up or down without tilting the projector, so the picture stays square. In Lumencast it is the vertical shift in picture heights (-0.6 to 0.6), an Advanced setting. See [The 3D practice room](09-3d-practice-room.md#throw-ratio-and-lens-shift).

**Mask.** A shape that lights nothing, to hide what is under it. Make one with the **M** key (the Mask tool), or turn any surface into one with **Make Mask**; it stays black over everything on its projector. See [Surfaces](04-surfaces.md#masks).

**Output.** See projector.

**Projector.** In Lumencast, one picture of a fixed size with its own surfaces, sent to a real projector, a preview window, or only the 3D room. Called P1, P2 and so on. Also called an output. See [Projectors and outputs](03-projectors-and-outputs.md).

**Raster.** The whole rectangle of pixels a projector sends out, for example 1920×1080. The canvas shows the raster, and surfaces sit on it. The test card is drawn over the raster so you can see its edges on the wall.

**Room frame.** The one set of coordinates, in metres, that calibration uses: x along the main wall from its bottom-left corner, y up, z out of the wall. See [Calibration](13-calibration.md#the-room-frame).

**Show lock.** The Show view. It locks the project against changes during a performance; only Blackout, cues (GO, Back, jump), looking and saving still work. See [Show day](10-show-day.md#the-show-view-lock).

**Soft edges.** A surface's light fades to black towards its outline, so no border shows on the wall. Switched on per surface in Look, or for every surface on the projector chip; **Projector edge fade** does the same for a projector's whole image. See [Looks](05-looks.md#soft-edges).

**Surface.** A shape on a projector's raster that shows a look. Called S1, S2 and so on. A rectangle (four corners, warped) or a drawn shape (any outline).

**Sweet spot.** The one place from which a depth illusion looks correct: the position of the viewer's eye. See [Trompe-l'œil](08-trompe-loeil.md).

**Throw ratio.** The distance from projector to wall divided by the width of the picture. Picture width = distance ÷ throw ratio. Found on the projector's spec sheet. See [The 3D practice room](09-3d-practice-room.md#throw-ratio-and-lens-shift).

**Trompe-l'œil.** "Fools the eye": a picture that looks like real depth from the right position. See [Trompe-l'œil](08-trompe-loeil.md).
