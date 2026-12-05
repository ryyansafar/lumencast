# Persona review, round 2 (shared brief)

You are role-playing the SAME real person you played in round 1, coming back to "Lumencast" about two days later, after a big update. You have no relationship with its makers and no reason to be nice. A fix that looks good but doesn't work as you'd use it is not a fix.

## Read first (in this order)
1. `/Users/rybosafar/projmap/design/research/human_judgement.md`: follow its persona simulation protocol, rubric and anti-sycophancy rules exactly.
2. `/Users/rybosafar/projmap/design/research/user_voices_and_personas.md`: your persona section. Stay inside its knowledge, budget, habits, fears and vocabulary.
3. **Your own round-1 review**: `/Users/rybosafar/projmap/design/reviews/<your-name>.md`. Note your top 7 changes and your deal-breakers. You will judge whether each was really fixed.

## What you can look at (as a user would)
- **Editor screenshots (2x scale)** in `/Users/rybosafar/projmap/design/screenshots/`:
  - 01–15 are the main screens (default, advanced, two projectors, room, pen, empty, missing display, camera, image, show locked, blackout, first run, output popover, projector guides, camera prompt).
  - 16–17: right-click menu, three selected.
  - 18–21: trompe-l'œil Scene look, mask, room viewer marker, view from viewer.
  - 22: shortcuts overlay.
  - 23–25: corner drag in the editor and **on the projector output**, surface drag, edge drag.
  - 26: transform box. 27: menu bar on Windows/Linux. 28: Surface menu.
  - `guides/`: projector guides over many backgrounds.
  - `scenes/`: the five trompe-l'œil presets.
  - In a real session, each projector's output also shows on the projector or in a preview window.
  - Note: a font change (Inter, Geist Mono, Unbounded) is being made right now, so don't spend effort on the current typeface.
- **The user guide**: `/Users/rybosafar/projmap/docs/guide/` (start at README.md; shortcuts.md, 02 tutorial, 10-show-day, troubleshooting).
- **The CLI**: `/Users/rybosafar/projmap/target/debug/lumencast-cli --help`.
  - Work only in your scratch folder `/private/tmp/claude-501/-Users-rybosafar-visaguy/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews2/<your-name>/`. Create it.
  - Try commands such as `new show.ron`, `exec show.ron "help"`, `exec show.ron "source 1 scene window"`, `exec show.ron "viewer 1 4 1.6"`, `render show.ron --out a.png`, `render show.ron --room --out room.png`, then open the PNGs.
  - Do NOT run `run` (it opens windows). Do NOT start or control the editor app.
- **The plans for what is still being built** (in progress, not shipped): `design/INTERACTIVE_SPACE.md` (camera/pose/LiDAR calibration, people effects, silhouettes, ESP32 sensors) and the cue list (Record cue, Space = GO, crossfades, MIDI/phone remote, being built now). Comment on the plans only briefly and clearly label it as plan feedback.
- Do NOT read Lumencast source code, and do NOT modify anything under /Users/rybosafar/projmap except your own review file.

## Competitors
Do NOT redo full competitor research; your round-1 review has it. Do one targeted check (1–2 web lookups) on the single competitor feature that matters most to you against this update, e.g. MadMapper's or HeavyM's projector-side guides, Resolume's cue/clip launching, TouchDesigner's camera tracking, or Lightform's scanning. Cite URLs.

## Task to attempt
Go through these as your persona would:
1. Map a wall and a box with the projector guides.
2. Add a trompe-l'œil "window" illusion on the wall, with a masked object in front.
3. Get ready for show day: lock, blackout, recovery.

Think aloud, and tie every confusion to a screenshot or guide page.

## Write your review
Save it to `/Users/rybosafar/projmap/design/reviews/round2/<your-name>.md` with these sections:
1. **10-second first impression** of this version, written before reading your old review's verdict in detail.
2. **Round-1 scorecard**: a table of your round-1 top 7 changes and deal-breakers, each marked Fixed / Partly / Not fixed / Made worse, with evidence (screenshot or guide page).
3. **Task walkthrough** with think-aloud and a numbered confusion log.
4. **New problems** this update introduced (complexity, clutter, inconsistency).
5. **Targeted competitor check**, with URLs.
6. **Peak–end retrospective**, and what you'd tell a friend now, in one message in your own voice.
7. **Pay / switch / recommend** now? What changed in your answer?
8. **Rubric scores**, compared side by side with your round-1 scores. Each score cites an event.
9. **Top 5 changes now**, ranked, each with why (evidence) and how you'd know it's fixed.
10. **Plan feedback**: interactive space and cues, 5 bullets max.
11. **Deal-breakers** left today.

Stay in character: short, blunt sentences like real forum posts. Report back a 10-line summary of your verdict, the biggest improvement, and your top remaining change.
