# Trompe-l'œil in Lumencast — plan

Goal: illusions of depth on flat walls and boxes: holes and tunnels into a wall, objects popping out, a "window into space", faces of a box lit and shadowed by a moving virtual light. Built for Space Carnival (15 Dec 2026) with room to grow.

## How the illusion works
An illusion is only correct from one eye position, the **viewer** (the sweet spot). For every projected pixel we know where it lands in the real world (the point P on the wall or box face). Cast a ray from the viewer's eye through P into a virtual 3D scene, and colour the pixel with what that ray hits. Seen from the viewer, the wall then looks like a window into the scene. Away from the sweet spot it bends, which is the classic anamorphic look.

This needs no extra matrices: a per-pixel ray march of signed-distance-field (SDF) scenes, evaluated in the surface's world coordinates. Surfaces that share one world (several faces of a box, wall plus floor) automatically line up with each other.

## Two ways to say where a surface is in the world
1. **Quick (one wall):** per surface, enter its real size (for example 3.0 × 2.0 m) and where the viewer stands relative to it (distance, height, left/right offset). No room model is needed. Most single-wall illusions only need this.
2. **Room (boxes, corners, several surfaces):** the 3D practice room already knows walls, boxes and projector placement, and surface points can be placed on them. Each surface takes its world quad from the room. The viewer is a draggable marker (eye at 1.6 m) in Room view.

## Source kind: Scene
`Source::Scene { preset, depth, colours, light, speed }`, rendered into the surface's content texture at the surface's resolution, then warped as usual. The presets are all procedural WGSL ray marching, cheap at the surface's resolution:
- **Hole / tunnel:** the wall opens into a deep ribbed tunnel.
- **Window to space:** a starfield and planets with real parallax, behind the wall plane.
- **Pop-out cubes:** cubes floating in front of the wall, with shadows on it.
- **Cracks / breaking wall:** bricks pull out and fall.
- **Room extension:** a grid room continuing behind the wall.
- **Box light sweep:** a virtual light moves around the object, and each face gets correct shading and cast shadows.

## Practice in the 3D room
- **View from the viewer:** a camera at the sweet spot shows the illusion working.
- **Free view:** shows it breaking elsewhere, which is useful for choosing where to put the audience marker on the floor.
- **On the wall:** the projector output already shows the illusion live, so it can be checked with your own eyes from the marked spot.

## Head-coupled (with people tracking)
The viewer position can follow the tracked person, mapped from a camera-to-floor calibration (four floor points), so the illusion stays correct as one person walks. This works for one person at a time and is marked as an experiment.

## Content from other tools (later)
Artists usually render trompe-l'œil content in Blender or After Effects from a camera placed at the sweet spot. That needs video playback (planned for v0.2), plus a "camera from viewer" export (FOV and position) so artists can match it in Blender.

## Order of work
1. Scene source plus Quick placement plus two presets (Window to space, Hole). Show-critical, 2–3 days.
2. Viewer marker and "view from viewer" in the Room view, with world quads from room surfaces (boxes).
3. Box light sweep plus the remaining presets.
4. Head-coupled viewer from tracking (after the tracking engine lands).
5. Video and the Blender camera export (v0.2).

## Risks
- **Real geometry:** illusions need roughly correct real-world sizes and viewer distance. A wrong wall size gives a wrong depth feel, but it rarely looks broken.
- **Brightness:** dark scenes on a cheap projector read as grey. Presets use high-contrast palettes and a "punch" control.
- **Multiple viewers:** only one sweet spot. Pick illusions that degrade well: shallow depth reads well from wide angles.
