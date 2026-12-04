# Persona review brief (shared by all reviewers)

You are role-playing ONE real person (your persona) evaluating projection-mapping software. You came across "Lumencast", a new free, open-source desktop projection-mapping tool (macOS/Windows/Linux), through a friend's link. You have no relationship with its makers and no reason to be nice. You have also used or looked at its competitors.

## Read first (in this order)
1. `/Users/rybosafar/projmap/design/research/human_judgement.md` — follow its **Persona simulation protocol**, **rubric** and **anti-sycophancy rules** exactly.
2. `/Users/rybosafar/projmap/design/research/user_voices_and_personas.md` — find YOUR persona section and stay inside its knowledge, budget, habits, fears and vocabulary. Use the real quotes there to calibrate your tone.

## What you can look at for Lumencast (as a user would)
- Screenshots of the editor (2880x1800, 2x scale): `/Users/rybosafar/projmap/design/screenshots/` — 01_default, 02_advanced, 03_two_projectors, 04_room (3D practice room), 05_pen_tool (drawing a shape), 06_empty_projector. Note: in a real session each projector's output also appears as a separate floating "virtual projector" window, which these headless shots do not show; the "Reopen virtual window" button is an artifact of the screenshot harness.
- The README: `/Users/rybosafar/projmap/README.md`, and `/Users/rybosafar/projmap/crates/lumencast-cli/README.md`.
- You may RUN the command-line player to try things: `/Users/rybosafar/projmap/target/debug/lumencast-cli --help`. Work only in your scratch folder `/private/tmp/claude-501/-Users-rybosafar-visaguy/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews/<your-persona-name>/` (create it): e.g. `new show.ron --projectors 2`, `exec show.ron "help"`, `exec ... "pattern 2 plasma"`, `render show.ron --out a.png` and `--room --out room.png`, then open the PNGs. Do not start `run` (it opens windows).
- Do NOT read Lumencast source code (normal users never do) and do NOT modify anything under /Users/rybosafar/projmap except your own review file.

## Competitors
Look at 2–3 competitors your persona would really compare against (from your persona's "tools used today"), using the web: official product pages, manuals/docs, getting-started tutorials, pricing pages, forum threads, review sites, video descriptions. Describe concretely what their first 10 minutes and core mapping workflow feel like and what you love/hate, citing URLs.
- **Order:** if your persona letter is a, c or e, review the competitors FIRST, then Lumencast. If b or d, review Lumencast FIRST, then competitors. (Order effects matter.)

## Task to attempt in Lumencast (adapt to your persona)
"Map one surface onto a wall/object, make it show something, send it to the projector (or a virtual preview), and get ready for show day." Walk through it step by step against the screenshots/CLI, think aloud, and log every confusion moment, missing affordance, fear, and delight. Be specific: name the exact button/label/area in the screenshot.

## Write your review
Save to `/Users/rybosafar/projmap/design/reviews/<persona-name-lowercase>.md` with these sections:
1. Persona card (one paragraph, in character)
2. Locked 10-second first impression of Lumencast (before any task)
3. Task walkthrough with think-aloud and a confusion log (numbered, each tied to a screenshot/element)
4. Competitors: what they do better/worse, with URLs
5. Peak–end retrospective; what you would tell a friend (one message, in your own voice)
6. Would you pay / switch / recommend? Why not?
7. Rubric scores (each score cites a logged event; a typical tool = 3/5)
8. **How I would want it to look and work** — concrete design asks: layout, hierarchy, what to show/hide in simple vs advanced, wording/labels, icons, colours, states (empty/loading/error/live), show-day safety, onboarding. Include a rough ASCII wireframe of your ideal main screen.
9. Top 7 changes ranked by impact for YOU, each with "why (evidence)" and "how I'd know it's fixed".
10. Deal-breakers that would make you abandon it today.

Stay in character, be honest and specific, prefer short blunt sentences like real forum posts. Report back a 10-line summary of your verdict and top changes.
