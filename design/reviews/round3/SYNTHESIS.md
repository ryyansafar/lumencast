# Persona review round 3: synthesis (6 Dec 2026)

Six personas judged the new interactive features: Don't light people, Align, Ignore the projection, Shadow outline, Draw on the wall, Events out, Phone camera and Soft edges. They judged them against the Tinker Space show on 15 Dec.

They worked from screenshots, renders, the guide and the CLI, plus the founder's live test from the same day: the phone camera worked at 13 fps, and the laptop-webcam alignment came out at 6/9 dots, 6.3 px, with a light fit of 40% (poor).

## Scores
| Persona | First impression | Recommend | Verdict |
|---|---|---|---|
| Priya (student) | 4 → 3 | 7 → 7 | Loves the sparks outline. Couldn't finish any task in 30 min (stale CLI, jargon), and trust for the show fell 3 → 2. |
| Diego (VJ) | 3 → 3 | 5 → 6 | Shadow outline plus Events out is something Resolume can't do without TouchDesigner and a Kinect. Would use it at an art space with a backup. |
| Tomasz (installer) | 4 → 3 | 5 → 5 | Touch the dots is the best new screen. Show readiness fell 3 → 2; he wants a measured real-wall test. |
| Helen (producer) | 4 → 3 | 5 → 6 | Would run the night with a technician. Won't sign off the interactive layer until a rehearsal on the real wall passes. |
| Kenji (TD power user) | 4 → 3 | 6 → 6 | The OSC events are clean. Still no Spout/NDI, and his depth-camera mask can't drive the people mask. |
| Alex (agent dev) | 4 → 3 | 7 → 7 | Replies now give state and the next step. The show lock got looser for scripts and agents, and there's still no undo in file mode. |

**Every first impression fell to 3.** The reason is the same each time: everything new is crammed into the projector popover, which clips its own controls. Add jargon and readouts that contradict each other.

**Most praised:**
1. The shadow outline (the sparks render was the peak moment for 4 of 6).
2. Touch the dots.
3. The phone camera working on the first try.
4. Events out over OSC and MIDI.
5. The honest Show view.

## Everyone hit the same incident
**The shipped CLI was a day old.** It answered "unknown command" to every new command in guides 15–18, so most hands-on tasks failed at step 1. The bundle script built only the editor.

Fixed the same day:
- the CLI was rebuilt;
- the bundle script now builds `lumencast-cli` from the same commit (1e814f1).

Still to add: a CI check that `exec x help` matches the guide.

## The one risk all six named
**None of the people features has met a real person on a real wall.** The only real reading is fit 40% (poor) against the guide's own 25% bar. Worse, the mask fails open: when the camera is lost, or the mask suddenly covers most of the frame, the light comes back on into people's faces. Nothing in the Show view says it happened.

## Ranked changes

### P0: before the 12 Dec freeze
1. **Rehearsal on the real wall.** Founder task, with the camera fixed next to the lens: a phone on a clamp, or a €20–30 USB webcam. Pass criteria, published as numbers:
   - alignment under 3 px;
   - light fit under 25%;
   - measured delay;
   - real people walking at speed, drawing, and triggering music.

   If it fails, the show runs as video and scenes, with the interactive layer off. (all six)
2. **A kill switch for the interactive layer in Show:** an on-screen button plus MIDI learn, for the people mask, outline, drawing and events. The Show view must show the layer's state: on, paused, camera lost, or held. (Diego, Helen, Alex, Priya, Tomasz)
3. **The operator chooses what happens on camera loss:** hold the mask, dim the whole projector, or light people (today's behaviour). The choice applies to camera loss and to the sudden-coverage pause, and the state shows in Show. (Kenji, Tomasz, Helen, Alex)
4. **Readouts that don't mislead:**
   - "4 points, 0.0 px" should say unchecked and suggest 9 points;
   - "working · 0 masks/s" should not say working;
   - "All good" next to "Preview closed" or "Untitled";
   - Touch the dots showing the old "Saved…" during a new run;
   - "fit 40%", where lower is better, needs plain words. (all six)
5. **The projector popover is overloaded and clipped.** Move People (mask, outline, alignment, drawing camera, ignore projection) into its own panel or tab, with sections and no clipping. (Tomasz, Kenji, Priya, Helen)
6. **Port 9000 clash.** Events out defaults to 127.0.0.1:9000, but Lumencast's own OSC cue input and the sensor bus also listen there, so events could loop into its own listener. Change the default, and warn on a loopback to its own port. (Diego, Kenji, Alex)
7. **One lock rule in the docs and the code:** while locked, scripts and agents get Blackout plus the interactive kill switch, and anything else needs operator opt-in. Guides 12 and 15 must agree. (Alex)
8. **Mask versus drawing wall:** decide what happens when both are on (does the paint under a hand get blacked out?). Add an option such as "Drawing surfaces ignore the people mask", then document it. Guide 16 also needs to cover people drawing in their own shadow and occlusion seen by a camera along the wall. (Diego, Priya, Tomasz)
9. **Show-day runbook entries** for the phone camera, drawing wall, music and people mask, plus a privacy statement:
   - what cameras record and store (nothing leaves the computer; light files per camera);
   - "The people mask is not an eye-safety device". (Helen)
10. **Network safety:**
    - separate PINs for the phone camera and the cue remote;
    - `events osc` to a non-local address warns, or needs opt-in;
    - events and zones show in `list`, `status` and `validate`. (Alex, Helen)

### P1: right after the show, or if there's time
- Keep calibration with the project: alignment, light model and drawing camera, kept in backups and exportable for a spare machine. (Tomasz)
- Touch targets placed at reachable heights (top row about 2.5 m on a 3 m wall), with a setting. (Kenji)
- Smoother shadow outline and mask edges: the grid is coarse, so edges stair-step. (Kenji, Priya)
- Say up front which camera to buy and where to put it. Show alignment progress on the projector itself, because a laptop webcam facing the wall hides the screen. (Priya)
- Workshop drawings autosaved, so a crash doesn't lose them. (Helen)
- Undo and clobber protection in file mode for agents. (Alex)

### Later (carried over from earlier rounds)
- Spout/Syphon/NDI input, and an external body mask over the sensor bus (Kenji, Diego).
- iPhone phone camera.
- Signed installer and autostart (Priya, Helen).
- Edge blending (Tomasz).
- Tempo sync (Diego).
- Sound in video.
