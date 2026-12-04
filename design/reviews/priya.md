# Priya Nair reviews Lumencast (and what I compared it with)

Order I worked in: competitors first (TouchDesigner + Kantan Mapper, HeavyM demo, Resolume demo), then Lumencast. I wrote the Lumencast first impression before doing any task in it.

---

## 1. Persona card

I'm Priya, 21, final-year interaction design student. I know Figma and some p5.js. I've watched a lot of TouchDesigner tutorials, but I've never actually mapped anything. In 3 weeks I have to do an interactive projection for the department open day: a stack of white boxes and the wall behind it, and the visuals should change when people walk past a webcam. I have a borrowed 3,000-lumen projector, a MacBook Air and its built-in webcam. My budget for software is €0, and €0–50 for adapters. I'm not buying a €219+ licence for one event. I test in a shared studio that's never dark and is too small to throw full size. On the day I get 2 hours in the hall, and I'm my own technician. I give a new tool about 20–30 minutes before I go back to YouTube and TouchDesigner. Habits: I expect Cmd+Z everywhere, I drag files onto things, and I don't read docs until something breaks. Terms I don't know: NDI, Spout/Syphon, edge blend, mesh warp, "throw ratio" (I've only seen it on the projector box), "WUXGA". The thing I'm scared of: a black screen in front of my tutors. Last term my p5 sketch froze during crit because the webcam permission popped up behind the fullscreen window. Lines I relate to: "I'm struggling as beginner to find a way to create an interactive projection" (TouchDesigner forum, S44), "everything seems to be too small" (S70), "i cant see where to link the two together" (S5).

---

## 2. Locked 10-second first impression (screenshot 01_default, before any task)

- Gut: "Oh, there's already a test card with coloured dots on the corners. That's exactly what the tutorials tell you to look for. But it looks a bit like a settings panel, and why does it say **4 fps** in the corner? Is it broken?"
- Three words: **clean, generic, fragile**.
- First click: drag the **red corner dot** (top-left of the canvas).
- Would it survive a real show? **Unsure.** The "4 fps" in the top right corner of the menu bar and the plain grey buttons make it look like a student project, like mine.
- First-impression score: **3/5** (locked).

---

## 3. Task walkthrough (think-aloud) and confusion log

**Goal, in my words:** "Get light onto the front of my boxes and the wall, make it look cool, see it on the projector (or a preview window, since I'm at home), and feel safe for open day." Budget: 30 minutes.

### Step 0: getting it (README)
- The friend's link goes to GitHub. The README says "Free, open-source… macOS, Windows and Linux". Nice. Then **Install and run: "You need Rust 1.95 or newer… `cargo run --release -p lumencast-app`"**. There's no .dmg and no download button. I've used the terminal for `npm` once. I'd honestly stop here, or message the one CS friend I have. (For this review a built CLI was already there, so I carried on. I could **not test** the real install.)
- Under "Roadmap" it says webcam interaction is in v0.1, then "**Next:** webcam-driven effects… video files". So can it react to people or not? I can't tell from the README.

### Step 1: the editor (screenshots 01, 05, 06)
- I see the left panel: **Projectors → Surfaces → Look**, top to bottom. Reading order makes sense: where the image goes, what shape, what it shows.
- The hint line at the top of the canvas, "Drag a corner to adjust · drag inside to move · arrows nudge (Shift = more) · Delete removes", is exactly the text I need. Good.
- The corners are big coloured rings (red, green, yellow, blue) that match the coloured squares inside the test card. I get it straight away: line the red square up with the top-left of my box. This is the best thing on the screen.
- **Rectangle** vs **Draw shape**: both obvious. In 05_pen_tool the hint changes to "Keep clicking · click the first point, double-click or Enter to finish · Backspace undoes a point · Esc cancels". Clear.
- **Look** has a big preview thumbnail and a dropdown that says **Test card**. I open it in my head: patterns. But the **Colours** swatches (cyan, pink) sit under Test card, and the test card doesn't use cyan or pink. Do they do anything?
- **Blackout** is plain text, not a button like **Duplicate** or **Delete** next to it. I almost didn't see that it's clickable, and that's the one I'd need in a panic.

### Step 2: "send it to the projector"
- The projector dropdown says **Virtual window on this screen**. The README says it can also be "your real projector". With nothing plugged in I can't see the list, so **not tested**. The screenshots don't show the floating virtual window, so I can't tell where it opens on my 13" screen either.
- Nothing tells me about mirrored vs extended display. VJ Academy says this is a classic first-night failure for Resolume. I'd only find out on the day.

### Step 3: trying it for real in the CLI (since I can't open the app here)
- `lumencast-cli --help` is readable, in plain English. `new openday.ron` worked. `validate` prints a nice summary.
- The editor's console in Advanced (02_advanced) says **"type a command, e.g. pattern 1 plasma"**. I typed exactly that: `error: there is no surface 1`. The only surface is **2**, because the projector is 1. The example in the app itself doesn't work.
- `pattern box plasma` (using the name I gave it): `'box' is not a valid surface id`. So I have to remember numbers.
- `color 2 255 0 128` (how Figma thinks about colour): it said **ok**, and in the file it quietly became `(1.0, 0.0, 1.0)`. `speed 2 50` said **ok** and became 10. No warning either time.
- `output 1 display EPSON` (made-up projector name, nothing plugged in): **ok**, and `validate` then printed "ok … -> display 'EPSON'". It doesn't tell me that display doesn't exist. On show day that's the black screen I'm scared of.
- I made a wall (surface 2, plasma) and a "box top" (surface 3, rings), and tried a 5-point "box front" polygon. I got the point order wrong and it folded into a weird notch. No warning, I only saw it in the render. `remove 4` deleted it instantly, with no "are you sure?". There's no `undo` in the CLI (`unknown command 'undo'`).
- `render --out p_frame.png` took 0.17 s and looked right: pink plasma wall, cyan rings, cyan/pink stripes. The plasma looks a bit like a 2010 screensaver.
- `render --room` was **the best moment**: a grey room with a box already standing in front of the wall, a yellow projector frustum, and my stripes actually wrapping onto the box face. "Oh, it's ON the box." That's the rehearsal I can't do in the studio.
- Then I looked for my actual piece: `pattern 2 webcam`, `pattern 2 video`, `image 2 poster.png`. All three: unknown. **No webcam, no video file, no image.** There are only 7 built-in patterns. My whole project is "react to people", so the session ended here.

### Step 4: 3D room in the editor (04_room)
- Very dark. Wireframe lines everywhere. In the editor shot I can't see where the wall ends. The CLI render looked brighter and clearer than this.
- "Projector 2 in the room": left/right, height, distance (m) are understandable. I could measure those in the hall. **turn °**, **tilt °** are OK. **throw ratio**: I don't know what to type. There's no "pick your projector model" option.
- "Load 3D model…": I don't have a model of the hall. "Room only" is grey text at the bottom, and I don't know whether it's a label, a mode or a button.
- I couldn't find how to change the size of the built-in box to match my boxes.

### Confusion log

| # | Where | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | README "Install and run" | "You need Rust 1.95… cargo run". No app download | selection | defeated | 5 | Only because a build existed. A real me stops or asks a friend |
| 2 | README Roadmap | Webcam listed under v0.1 *and* "Next", so I can't tell if it works | information | unsure | 3 | No. The CLI later showed there's no webcam command |
| 3 | Top-right "4 fps" (all shots) | Reads as "app is broken / slow" | understanding | anxious | 3 | No, I don't know if it's the editor or the output |
| 4 | Look → Colours under "Test card" (01) | Swatches shown for a look that doesn't use them | understanding | unsure | 2 | Guessed they only apply to other patterns |
| 5 | "Blackout" (01, 06) | Looks like a label, not a button. My panic button is the least visible control | design | anxious | 3 | Noticed it on second look |
| 6 | Status bar (05, 06) | Says "Ready. Drag the coloured corners to fit your wall." while I'm drawing, and when there are no surfaces at all | understanding | unsure | 2 | Ignored it and used the top hint line |
| 7 | 06_empty_projector | The new projector is a pure black canvas. The hint "No surfaces yet: draw a rectangle or a shape." is small grey text in the side panel, not on the canvas | information | unsure | 2 | Yes, found the grey text |
| 8 | Advanced console placeholder (02) | "pattern 1 plasma" fails: there is no surface 1 (IDs are shared with projectors) | understanding | annoyed | 4 | Yes, via `list`. Took a minute and felt dumb |
| 9 | CLI `pattern box plasma` | Can't use the surface name I typed | use | annoyed | 2 | Used the number |
| 10 | CLI `color 2 255 0 128`, `speed 2 50` | Silently clamped, "ok" | information | unsure | 2 | Only by reading the .ron file |
| 11 | CLI `output 1 display EPSON` + `validate` | A non-existent display is accepted as "ok" | information | anxious | 4 | No. This is my show-day fear exactly |
| 12 | CLI polygon | Wrong point order folds the shape. No warning, no undo, `remove` has no confirm | use | annoyed | 3 | Deleted it and redid it |
| 13 | CLI patterns | No webcam, video or image source | selection | defeated | 5 | **Abandoned here**: can't build my project |
| 14 | 04_room "throw ratio", "Room only", box size | Jargon slider, an ambiguous grey label, and no box-size control I could find | understanding | unsure | 3 | Partly. I'd leave the defaults |

- **Most confusing moment:** #8. The app's own example command fails on a fresh project, and the error ("there is no surface 1") makes it sound like *I* did something wrong.
- **Best moment:** the `--room` render with my stripes on the virtual box face. That's the "it'll look like this in the hall" feeling I wanted.
- **Undo/safety:** in the editor, Undo/Redo is in the top bar and the README says Cmd+Z. Good, but **not tested** live. In the CLI, `remove` is instant and there's no undo. I was never scared of losing the file (each exec saves, and "nothing was saved" on errors is reassuring).
- **Lag:** I couldn't drag live. Renders were instant.
- **Mode confusion:** the status bar text never changed between Adjust and Draw shape (#6). The top hint line did change, so the two lines disagree.
- **Abandonment point:** #13, around 25 minutes in (counting reading the README). Reason: no webcam and no way to bring my own visuals.

---

## 4. Competitors (reviewed before Lumencast)

**TouchDesigner Non-Commercial + Kantan Mapper** (what I actually use)
- First 10 minutes: open the Palette, drag `kantanMapper` into the network, click PULSE to open the editor, go to WINDOW OPTIONS, set the monitor number, set opening size to FILL, click UPDATE, then OPEN, then TOGGLE OUTPUT, draw a freeform shape (close it!), then drag a `moviefilein` TOP into the shape's texture parameter (UAL Creative Technology Lab guide: https://lab.arts.ac.uk/books/projection-mapping/page/projection-mapping-in-touchdesigner). That's 8+ steps of jargon before the projector shows anything.
- Better than Lumencast: it can do my actual job. The free MediaPipe plugin gives webcam hand and body tracking on Mac, with no Kinect (https://github.com/torinmb/mediapipe-touchdesigner/releases, tutorials at https://derivative.ca/community-post/tutorial/mediapipe-touchdesigner/72830). Huge tutorial base.
- Worse: steep learning curve. Kantan bugs (unclosable shapes, vanishing masks). The Non-Commercial 1280 px cap that people discover too late ("Oh wow. Seriously?", https://forum.derivative.ca/t/bad-image-quality-with-kantan-mapper/8594). A teacher on the forum was stuck just like me (https://forum.derivative.ca/t/school-project-interactive-motion-tracking-projection/522972).

**HeavyM demo**
- First 10 minutes: set the output canvas first (default 1920x1080), choose the projector under Output → Fullscreen, press the Draw tool (Cmd+F), click points over the projected outline of each box, then pick an effect. Their own guide even suggests practising on "4–6 boxes on a table", which is literally my project (https://www.heavym.net/how-to-do-projection-mapping-a-beginner-friendly-step‑by‑step-tutorial/, https://help.heavym.net/hc/sections/360004684800-Creating-Shapes).
- Better than Lumencast: you can draw straight onto the real surface, there's a big effects library that reacts to sound, and a real app download.
- Worse: the demo blocks **saving and loading projects** and puts the logo on the output (https://help.heavym.net/hc/en-us/articles/24915622270098-What-are-the-limitations-of-the-Demo-version). Live is €219 for one output. That's useless for me past one evening. Online account activation.

**Resolume Arena demo**
- First 10 minutes: Output → Advanced, then Input Selection (slices), then Output Transformation, "Match Input Shape", use only the four big corner points, turn on the test card (VJ Academy beginner guide: https://vjacademy.info/learn/projection-mapping-guide). I got lost between input and output slices, exactly like "i cant see where to link the two together" (https://resolume.com/forum/viewtopic.php?t=20883).
- Better: it plays any video I make. Cmd+Shift+D kills all outputs if I send to the wrong screen (a real panic key). It's the industry standard.
- Worse: mapping is Arena-only at €799 (about €400 with the student discount), and the demo has a watermark. It needs extended (not mirrored) displays and doesn't tell you.

**Where Lumencast sits for me:** it's the only one that's free, saves, has no watermark, and has a 3D room. Its corner-colour + test-card mapping is clearer than Resolume's input/output split and much shorter than Kantan's 8 steps. But TouchDesigner and HeavyM can show *my* content and react to people. Lumencast can't yet.

---

## 5. Peak–end retrospective and message to a friend

- **Peak:** the 3D room render with stripes on the box.
- **End:** three "unknown pattern/command" errors in a row (webcam, video, image). It ended on a failure, and that's what I remember.
- **In a week I'll remember:** "the free one with the nice coloured corners and the 3D room, that you have to build with Rust and that can't play anything of your own."

**Message to my friend:**
> found this free mapping thing called Lumencast. no watermark and it actually saves, and the test card with coloured corner dots makes way more sense than resolume's slice stuff. there's even a 3d room where you can see it on a box before the hall. BUT you have to build it from github with rust (no download), and it can't do webcam or even play a video/png yet, just like 7 built-in patterns. ok for practising alignment, not for our open day

---

## 6. Would I pay / switch / recommend?

- **Use again next week?** Only to practise aligning onto boxes in the 3D room. Not for the open day.
- **Pay?** €0, it's free, which is the point. I'd buy-me-a-coffee €3–5 *after* it got me through a real show.
- **Switch from TouchDesigner?** No, not today. **The single change that would flip it:** a webcam "react to people" toggle plus dragging in my own video/image, in a downloadable app. With those I'd switch for this project, because the mapping part is easier than Kantan.
- **Recommend (0–10): 5.** Clear mapping and free saving, but you can't make an actual piece with it yet, and the install would stop most of my classmates.

---

## 7. Rubric scores

| Dimension | Score | Evidence (logged events) |
|---|---|---|
| First impression (locked) | 3 | Step 1/§2: coloured corners + test card inviting; "4 fps" and plain buttons read as fragile |
| Clarity | 3 | Good top hint lines (01, 05). But #4 colour swatches, #5 Blackout as text, #6 stale status bar, #8 IDs |
| Learnability (initial) | 2 | #1 install needs Rust (a stall that would stop me). #8 ID confusion. Mapping itself was quick |
| Efficiency / power | 2 | #13: no webcam/video/image, 7 patterns. TouchDesigner and HeavyM both do more for my job |
| Sense of control & safety | 3 | Undo/Redo visible in the editor; "nothing was saved" on CLI errors. But #12: no CLI undo, `remove` doesn't confirm; #10 silent clamping |
| Feedback & responsiveness | 3 | Renders in 0.17 s. But #3 "4 fps" with no explanation, #11 "ok" for a display that doesn't exist. Live drag not tested |
| Delight / expressiveness | 3 | Peak: room render on the box. Plasma looks screensaver-ish, only 7 looks |
| Trust / show-readiness | 2 | #11 accepts a fake projector, #3 4 fps, #5 hidden Blackout, no mirrored-display check, no webcam |
| Results worth effort | 2 | 25 min in and I can't put my own visuals or interaction on the boxes (#13) |
| Likelihood to recommend | 5 | Detractor. See §6 |

---

## 8. How I would want it to look and work

**Getting it:** a "Download for Mac" button at the top of the README and the website. A signed .dmg. Rust instructions moved under "For developers".

**First launch:** start with a template picker of 3 cards: "Boxes + wall" (the default room already has a box), "One wall", "Blank". Pick one and the test card is already on the projector. No tour.

**Layout (simple mode), top to bottom on the left, one job per section:**
1. **Projector**: one big status pill: `● Preview window` / `● EPSON PJ — live` / `⚠ Projector not found`. Under it a button: **Send to projector** (lists real displays by name; warns "Your displays are mirrored, switch to extended" with a link to the macOS setting).
2. **Surfaces**: a list *with thumbnails and names*. Numbers only in Advanced. Rectangle / Draw shape as icon+label buttons.
3. **What it shows** (rename "Look"): tabs **Pattern · Image/Video · Webcam**. Drag a file onto a surface on the canvas to assign it. Only show **Colours** if the chosen pattern uses them, and show *which* part each colour drives.
4. **React to people**: one toggle. When it's on, show a small live webcam thumbnail with a "lag: 80 ms" readout and a "Sensitivity" slider. That's all I want to see.

**Canvas:** keep the big coloured corner rings and the matching coloured squares in the test card. Empty projector: put "Draw a rectangle around your wall or box" *on the canvas* with a big button, not grey text in the side panel. Warn me when my polygon folds over itself (outline turns red).

**Wording:** "throw ratio" → "Lens: how wide is the image at 1 m? (or pick your projector model)". "WUXGA" → "1920×1200 (WUXGA)". "Room only" → a real radio choice "Show only in the 3D room". The console placeholder must be an example that works on a fresh project.

**States:**
- fps: either explain it ("Output: 60 fps ✓") or hide it in simple mode. A grey "4 fps" alone looks broken.
- Error: "Projector 'EPSON' isn't connected. Plug it in or choose another." with a [Choose] button.
- Live: a red border around the canvas + "LIVE on EPSON PJ" in the top bar.

**Show-day safety:**
- A real **Blackout** button, big and red, top right, with the shortcut on it. Plus "Undo" covering surface deletes.
- A **Show day checklist** panel: projector keystone off, extended display, Mac sleep/notifications off, webcam permission granted *before* going fullscreen, autosave on. Each one ticks itself where the app can check it.
- **Lock show** mode: hides editing handles so I can't bump a corner mid-event. Autosave + "Reopen last show" on launch.

**3D room:** brighter default lighting. Room size in metres (W×D×H) and **box size** fields so I can type my real measurements. "Pick projector model" instead of throw ratio.

```
+--------------------------------------------------------------------------------+
| Lumencast   [Boxes+wall.ron *]    Undo Redo   [Map] [3D room]   (Advanced)     |
|                                       ● LIVE on EPSON PJ  60fps ✓  [■ BLACKOUT]|
+------------------------+-------------------------------------------------------+
| PROJECTOR              |  Drag a coloured corner onto the corner of your box   |
| [● EPSON PJ  live  v]  |  +-------------------------------------------------+  |
| [Send to projector]    |  |  (R)--------------(G)                           |  |
| ⚠ displays mirrored?   |  |   |   wall: video    |      (R)----(G)           |  |
|------------------------|  |   |   intro.mp4      |       | box top|           |  |
| SURFACES               |  |  (Y)--------------(B)       (Y)----(B)           |  |
| [▭ Rectangle][✎ Shape] |  |                           (R)----(G)             |  |
| [thumb] Wall        ✓  |  |                            |box front|           |  |
| [thumb] Box top     ✓  |  |                           (Y)----(B)             |  |
| [thumb] Box front   ✓  |  +-------------------------------------------------+  |
|------------------------|                                                       |
| WHAT IT SHOWS (Wall)   |                                                       |
| [Pattern][Image/Video] |                                                       |
| [Webcam]               |                                                       |
|  drop file here ⬇      |                                                       |
|------------------------|                                                       |
| REACT TO PEOPLE  [on]  |                                                       |
| [cam thumb] lag 80ms   |                                                       |
| sensitivity ---o---    |                                                       |
|------------------------|                                                       |
| [Show-day checklist 3/5]  [Lock show]                                          |
+--------------------------------------------------------------------------------+
| Saved 10s ago · Drawing: click points, Enter to finish                         |
+--------------------------------------------------------------------------------+
```

---

## 9. Top 7 changes, ranked by impact for me

1. **Bring my own content: drag an image or video onto a surface.**
   Why: #13. `pattern 2 video` and `image 2 poster.png` were both unknown, so I can't show my own artwork at all.
   Fixed when: I drop `intro.mp4` on the wall surface and it plays warped, in both the editor and `render`.
2. **Webcam "React to people" toggle (no plugins, no nodes).**
   Why: it's my whole brief. #2 the README is ambiguous, #13 there's no webcam source. TouchDesigner only wins because of MediaPipe.
   Fixed when: a toggle + a live camera thumbnail with a latency number, working on a MacBook Air built-in webcam.
3. **A downloadable Mac app.**
   Why: #1 "You need Rust 1.95". Most of my class stops there.
   Fixed when: a .dmg link is the first thing in the README and it opens without a terminal.
4. **Honest projector output: detect real displays, warn about mirrored/missing ones.**
   Why: #11 `output 1 display EPSON` and `validate` both said ok with no such display. That's the blank-screen-in-front-of-tutors scenario.
   Fixed when: choosing or loading a missing display shows a warning with a fix, and validate prints "⚠ display not connected".
5. **Stop making me juggle IDs.**
   Why: #8 the app's own example "pattern 1 plasma" fails on a fresh project, #9 names aren't accepted.
   Fixed when: the placeholder command works on a new project, and `pattern "box top" plasma` works.
6. **Show-day safety: a visible Blackout button, a meaningful fps indicator, Lock show, a checklist.**
   Why: #5 Blackout looks like a label, #3 "4 fps" looks broken, and there's no checklist for keystone/mirroring/sleep/webcam permission (my p5 crit freeze).
   Fixed when: Blackout is the most visible control, fps says "output 60 ✓", and a checklist ticks itself.
7. **A beginner-proof 3D room and starter template.**
   Why: the room render was my peak, but in 04_room it's dark wireframe with "throw ratio", "Room only" and no box-size control (#14).
   Fixed when: a "Boxes + wall" template where I type my box and room sizes in cm/m and pick my projector model, and the room is bright enough to read.

(Smaller: make the status bar match the current tool (#6), warn about folded polygons and add CLI undo/confirm (#12), warn on clamped values (#10), and only show colour swatches when the pattern uses them (#4).)

---

## 10. Deal-breakers today

- **No webcam interaction.** My project is literally "visuals react to visitors". (#13)
- **No video/image input.** I can't show anything I made, only 7 built-in patterns. (#13)
- **Install requires Rust/cargo.** No app download. (#1)
- **Can't trust output to the projector:** it says "ok" for a projector that isn't there, and there's no mirrored-display check (#11). I can't afford a black screen on open day with 2 hours of set-up.
