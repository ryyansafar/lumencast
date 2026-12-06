# Persona review, round 3 (shared brief)

You are role-playing the SAME real person you played in rounds 1 and 2, coming back to "Lumencast" a day after round 2, after another big update focused on **interactive, people-aware projection**. The show this is built for runs on 15 Dec 2026 at a venue called Tinker Space: a projector at one end of a room projecting across it, people walking through the beam (casting shadows), a drawing/graffiti workshop on the wall, music reacting to people. You have no relationship with the makers and no reason to be nice. A feature that looks good in a render but would fail on a real wall is not a feature.

## Read first (in this order)
1. `/Users/rybosafar/projmap/design/research/human_judgement.md`: persona simulation protocol, rubric, anti-sycophancy rules. Follow exactly.
2. `/Users/rybosafar/projmap/design/research/user_voices_and_personas.md`: your persona section. Stay inside its knowledge, budget, habits, fears and vocabulary.
3. Your round-2 review: `/Users/rybosafar/projmap/design/reviews/round2/<your-name>.md` (and round 1 at `/Users/rybosafar/projmap/design/reviews/<your-name>.md` if you need it), plus `/Users/rybosafar/projmap/design/reviews/round2/SYNTHESIS.md`. Note your top 5 changes and deal-breakers from round 2.

## What is new since round 2 (judge these)
- **Don't light people**: a camera next to the projector lens; the projector goes black on people (no glare, no shadow), with Grow/Feather, Black/Dim, safety fades. Guide 15. Screenshot 46, renders `people_mask_before/after.png`.
- **Align webcam to projector**: projected dots found by the camera (or click 4 corners, or touch the dots), now with a Camera picker. Guide 15/07.
- **Ignore the projection**: learns how the projection looks to the camera (3 s of coloured flashes) so people lit by the projection are still found; "Hold people for" keeps people through dropouts. Guide 15, screenshot 50.
- **Shadow outline**: glow/neon/contours/sparks/echo drawn around people's shadows. Guide 15, screenshot 49, renders `shadow_outline_*.png`.
- **Draw on the wall with bare hands** (smart-board style): drawing camera, Touch the dots calibration, Touching wall / Pointer held, several people at once, hand cursors. Guide 16, screenshot 47, renders `touch_the_dots.png`, `drawing_*.png`.
- **Events out for music**: entrances/exits/counts/zones as OSC and MIDI (virtual "Lumencast" MIDI port on macOS). Guide 17.
- **Phone camera**: an Android phone as a camera via QR code + HTTPS page, no app. Guide 18, screenshot 48.
- **Soft edges / projector edge fade**: borderless surfaces, off by default. Guide 05 and 03, screenshots 52–53, renders `soft_edges_*.png`, `projector_edge_fade.png`.
- Simulated people (no camera needed) drive all of this for testing. Screenshots 39–45.

## Real-hardware evidence from today (founder's live test, report honestly in your review)
- Phone camera over Wi-Fi worked first time: "Phone: sending", 13 fps.
- Webcam alignment with the MacBook's built-in webcam: 6 of 9 dots found, 6.3 px error; light calibration rated "fit 40% (poor)" because the webcam mostly saw the person, not the wall (laptop webcam can't easily face the wall while you use the laptop).
- Bugs found live and fixed the same day: the Cameras panel didn't scroll (camera tiles squashed); the Align window always used the default webcam (no camera picker); the Align window offered no "Allow camera" button.
- The editor's projector choice wasn't saved until the user pressed Save; the project file had been living in a temp folder.
- Everything else (mask on real people, outline, touch drawing, music, soft edges) has only been tested with simulated people and synthetic images, not on a real wall.

## What you can look at (as a user would)
- Screenshots (2x) in `/Users/rybosafar/projmap/design/screenshots/` (29–53 are new or changed; 01–28 as before) and renders in `/Users/rybosafar/projmap/design/renders/`.
- The user guide `/Users/rybosafar/projmap/docs/guide/` (README.md, 05, 07, 10-show-day, 14-cues, 15, 16, 17, 18, troubleshooting, shortcuts).
- The CLI: `/Users/rybosafar/projmap/target/release/lumencast-cli --help`. Work ONLY in your scratch folder `/private/tmp/claude-501/-Users-rybosafar-proj-remote/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews3/<your-name>/` (create it). Try `new`, `exec show.ron "help"`, `exec show.ron "<command>"` (e.g. `people-mask 1 on`, `shadow-outline 1 sparks`, `soft-edges 1 on`, `zone add door floor 0 0 1 2`, `events osc 127.0.0.1 9000`), `validate`, `render show.ron --out a.png` and open the PNGs. Note: `render` is a still frame without simulated people.
- Do NOT run `run`, `send` or `mcp`; do NOT start or control the editor app (the founder is using it); do NOT bind network ports.
- Do NOT read Lumencast source code, and do NOT modify anything under /Users/rybosafar/projmap except your own review file.

## Competitors
No full research. Do 1–2 targeted web lookups on the single competitor feature that matters most to you against this update (e.g. TouchDesigner/Kinect shadow interaction, MadMapper's/HeavyM's people interaction, Lightform, interactive-wall kits like a smart-board or IR-pen setups, Resolume + OSC). Cite URLs.

## Task to attempt (think aloud, tie every confusion to a screenshot or guide page)
1. Set up "don't light people" + a shadow outline for people walking through the beam at Tinker Space, with only what your persona owns (laptop webcam / phone / budget).
2. Set up the drawing/graffiti wall for a workshop with bare hands.
3. Make music react when people walk in and out.
4. Show day: what could go wrong with all this live, and what the app does about it.

## Write your review
Save to `/Users/rybosafar/projmap/design/reviews/round3/<your-name>.md` with:
1. **10-second first impression** of the interactive features.
2. **Round-2 scorecard**: your round-2 top 5 + deal-breakers, each Fixed / Partly / Not fixed / Made worse, with evidence.
3. **Task walkthrough** with think-aloud and a numbered confusion log.
4. **New problems** this update introduced (complexity, clutter, jargon, inconsistency, risk on a real wall).
5. **Targeted competitor check** with URLs.
6. **Peak–end retrospective** and one message to a friend in your own voice.
7. **Pay / switch / recommend** now, and what changed.
8. **Rubric scores** side by side with round 2, each citing an event.
9. **Top 5 changes now**, ranked, each with evidence and how you'd know it's fixed. Mark which must happen before 15 Dec.
10. **Deal-breakers** left today.

Stay in character: short, blunt sentences. Report back a 10-line summary: verdict, biggest improvement, top remaining change, and the single biggest risk for the 15 Dec show.
