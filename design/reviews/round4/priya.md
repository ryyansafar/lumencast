# Priya Nair, round 4: I actually ran it this time

Persona card (same as rounds 1-3): 21, final-year interaction design student. Figma, a bit of p5.js, a pile of TouchDesigner tutorials. Borrowed 3,000-lumen projector, MacBook Air with its built-in webcam, TouchDesigner Non-Commercial. €0 for software, €0-50 for cables. I give a tool 20-30 minutes and only read docs when something breaks. I don't know "homography", "OSC", "segmentation". My fear is still a wall doing something weird in front of people.

**The headline before anything else:** in round 3 I typed every command from the guide into the CLI and got "unknown command" every single time, and `help` listed none of them. That was my #1 reason not to trust it. **This round every command exists and works.** `help` lists `people-mask`, `shadow-outline`, `fx ... brush-style spray`, `simulate`, `events`, `zone` — all of it. For the first time I could build my graffiti wall and watch it paint. That alone moves me more than any single feature.

This round I ran my own headless instance (offscreen, my own port, my own data dir), drove simulated people through it, and read every snapshot with my own eyes. It is **simulation only**: no real camera, wall, projector or hand. Everything I say about a real room is marked **not tested**.

---

## 1. What I ran

Made the project with `lumencast-cli new`, booted the app offscreen, then drove it over the control port. Commands, in order (trimmed):

- `status`, `list`, `help` — sanity check. `status` → "1 projector(s), 1 surface(s)... 820 fps". `help` prints the whole command set.
- **Graffiti wall:** `fx 1 brush-style spray` **before** `source 1 drawing` → clear error (good, see below). Then `source 1 drawing`, `fx 1 brush-style spray`, `fx 1 spread 0.6`, `fx 1 palette on`, `fx 1 palette colors #ffffff #000000 #ff2222 #22ff22 #2222ff #ffee22`, `fx 1 drips on`, `fx 1 cursor on`.
- **Hands:** `simulate at-projector 1`, `simulate on 3 touch`, `people`. Later `simulate on 6 mixed` and `fx 1 brush-style marker` mid-run.
- **Break it:** `fx 1 spread 99`, `fx 1 spread -3`, `fx 1 palette colors #zzz notahex 12345`, `fx 1 brush-style rainbow`.
- **Camera-loss (task 3):** `source 1 pattern` + `pattern 1 plasma` (so the black mask shows against something lit), `people-mask 1 on`, `people-mask 1 grow 40`, `simulate at-projector 1`, `simulate on 3 stand`, then `simulate off` and polled `status` for the mask `strength` every ~0.1 s, plus snapshots at the held / mid-fade / faded moments. `people-hold 3` and `people-hold 1` tested.
- **Music (quick):** `events on`, `events osc 127.0.0.1 9000`, `zone add left projector 1 0 0 0.5 1`, `events test`.

**Snapshots I looked at:** `shot0_baseline` (test card), `shot1_empty_wall`, `shot2_palette_nopeople`, `shot3_spray_3s`, `shot4_spray_7s`, `shot5_marker_6people`, `shot6_mask_on_3people`, `shotA_held`, `shotB_midfade`, `shotC_faded`.

---

## 2. Per-feature functional verdicts (what the snapshots actually showed)

### Spray graffiti wall — **PASS** (my feature, and it genuinely works)
`shot4_spray_7s`: three touching hands built up a soft pink airbrush blob with **drips running down from it**, and a **yellow cursor ring** where a hand points. Compared with `shot3_spray_3s` (smaller blob, filled dot cursor), the paint **builds up the longer you hold** — exactly what spray should do. Soft cone edge = `spread` working. Drips = `drips on` working. This is the nicest thing I've seen Lumencast render. If this is what a workshop wall looks like, kids would love it.

### Palette renders — **PASS, with a trap**
`shot2_palette_nopeople`: the palette draws as a strip of colour swatches along the bottom even before anyone shows up. Good. **But:** I gave it six colours and only **five swatches are visible** — my `#000000` (black) swatch is invisible on the black wall. There's a literal gap where it should be. A kid told "pick black to draw an outline" can't find it. (Bug #1.)

### Tags appear per hand — **PARTIAL**
`shot5_marker_6people`: with six people I got **two clearly different colours at once — pink and cyan** — so hands *do* paint in distinct colours. That's the good news. The bad news: pink and cyan are **not in my palette** (white/black/red/green/blue/yellow). The actual paint colours are auto-assigned defaults; the palette strip I configured sits there untouched. I could never get a simulated hand to walk over and *touch* a swatch, so **"a hand picks a colour from the palette" is not something I could prove in simulation** — only that different hands get different (default) colours. As a beginner this combination is confusing: I set my colours, the wall paints colours I didn't choose.

### Marker vs spray — **PASS**
Switching `brush-style marker` mid-run changed the moving hands' strokes to harder-edged trails (the cyan streaks in `shot5`) versus the soft spray blob. Live switch, no restart. Nice.

### Errors / bad input — **PASS** (big improvement)
Every bad input gave a plain-English, specific error: "spread must be between 0 and 1, got 99", "'#zzz' is not a #rrggbb colour", "unknown brush style 'rainbow' (marker or spray)". And trying `fx` before `source ... drawing` said exactly what to do: "surface 1 does not follow people; use 'source 1 silhouette' (or follow-spot, footsteps, drawing) first". In round 3 the errors were gibberish ("unknown pattern 'wall'"). This is the single most beginner-friendly change.

### Don't-light-people mask (while camera is alive) — **PASS**
`shot6_mask_on_3people`: plasma wall with a clean **black head-and-shoulders silhouette** cut out where three people stand. People not lit. The edge actually reads as a person now, not the "tombstone blob" I complained about in round 3.

### Camera-loss hold-then-fade (task 3) — **FAIL as seen on the wall / PARTIAL internally** (my worst finding)
I dropped the camera with `simulate off` and watched both the `strength` number and the wall.
- **The number** holds then fades like the spec wants: `strength` stays **1.00 for ~1.5 s**, then fades to 0 over **~1 s** (default hold). The ~1 s fade matches the brief's "~1 s fade"; the hold is more like 1.5 s than the stated 0.6 s.
- **The wall** does the opposite. `shotA_held` was captured at 0.38 s after loss with `status` reporting `strength 1.00` — and the wall shows **full plasma, no silhouette at all**. `shotB_midfade` (1.98 s): same, no silhouette. The black person-shape **vanishes the instant the camera drops.** The "hold" is holding an invisible global dimmer over an empty mask; the person's shape is not kept.

So in the scenario that matters most on show day — someone standing in the beam when the camera gets knocked — the simulation shows them **fully lit immediately**, while `status` cheerfully says `strength 1.00, covers 35%`. A beginner reading that number would believe people are protected when they are not. (Bug #2 — the serious one.)

**Honesty caveat:** `simulate off` removes the simulated people at the *same instant* as the camera, so there may be no "last silhouette" left to hold. A real unplugged camera might leave the last frame's shape to hold and fade properly. I can't tell which without a real camera. But at minimum the `status`/wall mismatch is real and misleading.

### Music events — **PASS (runs), untested for me**
`events on`, `events osc ... 9000`, `zone add ...`, `events test` all accepted. I still don't own Ableton and the other end is a TouchDesigner OSC patch, so this isn't a feature *I* can finish — same as round 3. Note: the CLI **silently accepted OSC on port 9000** with no warning, even though the docs say 9000 clashes with the sensor-bus Health warning. The footgun is hidden from the command line.

---

## 3. Bugs & surprises (numbered)

1. **Black palette swatch is invisible on a black wall.** Six colours in, five swatches out; `#000000` disappears. Kids can't pick black. (`shot2`)
2. **Camera-loss: `status` says the mask is held at full strength, the wall shows no mask.** The silhouette vanishes instantly on `simulate off`; the hold/fade only moves an invisible multiplier. The status readout ("strength 1.00, covers 35%") would fool me into thinking people are covered. (`shotA_held` at strength 1.00 = empty wall) **Most dangerous thing I found.**
3. **Painted colours aren't my palette colours.** Default paint is pink/cyan, neither of which is in the six I set. The relationship between the palette strip and what actually comes out of a hand is never shown unless a hand touches a swatch — which I couldn't make happen.
4. **People count disagrees with itself.** With `simulate on 3`, `people` listed "3 people" per camera but **four** rooms (`#10, #14, #30, #42`). Small, but which is right?
5. **The mask only worked out-of-the-box because the sim camera is pre-aligned.** Every command kept nagging "the camera is not aligned to P1 yet: align-camera 1 default start", yet the mask still cut a clean silhouette — because `simulate at-projector` auto-calibrates. On a real webcam I'd still face the whole align / touch-the-dots routine that beat me in round 3. The sim makes setup look free when it isn't.
6. **`cursor on` warns it needs alignment too** ("note: align it first: align-camera 1 default touch") — again fine in sim, a real wall needs the dots.

---

## 4. Does the simulation convince me? What still needs a real wall

**Convinced the spray wall works:** mostly yes. I watched paint build up, drip, switch brush, and render a colour per hand. The core drawing engine is real and it's lovely. I'd happily show the spray blob to a friend.

**Not convinced, and it needs a real wall:**
- **Does a hand actually pick a colour from the palette?** I could never drive a sim hand onto a swatch. Needs a real hand on a real wall.
- **Camera-loss safety.** The one thing I most need to trust — "if the camera dies, do people get blinded?" — is exactly where sim and `status` disagree. Needs a real camera physically unplugged mid-show to know whether the shape holds or the people get lit.
- **Alignment.** The sim hands the mask a perfectly aligned camera for free. My laptop webcam faces me; I'd still have to solve alignment before any of this renders correctly. Untested.
- **Lag, a fanless MacBook Air running all this for hours, a real hand's jitter vs the "hold still 0.3 s" rule.** All still unknown.

So: the *rendering* convinces me. The *safety and the setup* do not, and those are the parts that decide whether I put visitors in the beam.

---

## 5. Rubric scores vs round 3

| Dimension | R3 | R4 | Why it moved |
|---|---|---|---|
| First impression | 3 | **4** | I could actually run the thing and see paint. Enormous. |
| Clarity | 3 | **4** | Error messages are now plain English and tell me the fix (`source ... drawing first`). |
| Learnability (initial) | 2 | **4** | Finished the graffiti wall in minutes this time. The CLI matches the guide. |
| Efficiency / power | 4 | **4** | Spray, drips, palette, per-hand colour, live brush switch — all as switches. Strong. |
| Sense of control & safety | 4 | **2** | Dropped by the camera-loss finding: `status` says protected, wall says lit. That's the opposite of safe. |
| Feedback & responsiveness | 3 | **3** | Good live build-up and errors, but `status` lies during camera loss and count disagrees with itself. |
| Delight / expressiveness | 4 | **5** | The spray blob with drips and the yellow cursor ring is a genuine crowd-pleaser. Best thing I've seen it do. |
| Trust / show-readiness | 2 | **2** | Still simulation-only, and the one safety test I ran came out scary. |
| Results worth effort | 3 | **4** | For the graffiti wall specifically, yes — it works and it's free. |
| Likelihood to recommend | 7 | **7** | Up on the wall, down on the camera-loss scare — nets out flat. |

---

## 6. Top 3 fixes before this is production-ready

1. **Fix the camera-loss behaviour, or stop `status` from claiming a mask that isn't on the wall.** When the camera drops, either hold the last silhouette shape and fade *that* (so people stay covered for the hold), or if it can't, make `status` say `strength 0 / people uncovered` the instant the shape is gone. Right now the number says 1.00 while the wall lights everyone. Nobody should trust a safety readout that's wrong. (Bug #2)
2. **Make the palette honest.** Outline the swatches (or put a checker behind them) so a black swatch is visible on a black wall, and show *which palette colour a hand is currently holding* — ideally make a new hand default to a palette colour, not pink/cyan that aren't even in the list. (Bugs #1, #3)
3. **Tell beginners the sim is cheating on alignment.** The mask and cursor both nag "align the camera first", then work anyway because the sim camera is pre-aligned. A one-line "this only renders for free because the camera is simulated; a real webcam needs align / touch-the-dots first" would stop me assuming setup is solved when it isn't. (Bugs #5, #6)

---

## 7. One blunt line to a friend

> The free graffiti wall finally WORKS — spray, drips, a colour per hand, and the commands actually exist now, it's genuinely fun. But I dropped the camera to test the safety thing and it told me "mask at full strength" while the wall lit everyone up, so I still wouldn't put real people in the beam until someone unplugs a real camera and films what happens.
