# Diego "DMNTR" Ramírez reviews Lumencast

Review order: Lumencast first, then competitors (persona b).

## 1. Persona card

I'm Diego, 31. Club and festival VJ for 8 years. I play Resolume Arena on a Windows gaming laptop with an RTX card and an APC40. My loops are DXV, and I pipe TouchDesigner sketches in over Spout. Sometimes I take small mapping jobs, like a DJ booth front or a stack of boxes made to look like LED panels. I used HeavyM once for a bar gig. I already paid €799 for Arena. I'd pay maybe €300 once for something that saves me time at load-in. I hate subscriptions and I hate "mapping is in the expensive edition". My booths are dark and loud, bass shakes the USB-C, changeovers are 15 minutes, and I plug into house projectors I've never seen. My nightmare is the output freezing mid-set. I saw a Resolume thread where someone said "Fear my friends, fear." three gigs out, and I felt that one. A friend sent me a Lumencast link. I gave it 20 minutes, because that's what a free tool gets. Things I don't know: no Rust, I've never touched cargo, and I don't know what ".ron" is.

## 2. Locked 10-second first impression (01_default.png, before any task)

- Gut: "Clean and dark, looks like a homework Resolume. And why does it say **4 fps** in the corner?"
- Three words: **clean, generic, fragile.**
- First click: the big orange-cornered test card in the middle. I'd grab a corner. The coloured corner circles are obvious.
- Survives a real show? **No.** The top-right corner literally says "4 fps". Maybe it's the editor and not the output, but nobody tells me that, and a VJ reads that number first.
- First-impression score: **2/5** (locked).

## 3. Task walkthrough: "Map a DJ booth front plus two side boxes, make them move, send it to the projector, get ready for the gig"

Time budget: 20 minutes. Goal in my words: three surfaces mapped at load-in in under 5 minutes, my loops on them, the APC40 driving them, out to the house projector.

**Minute 0–2, install.** README: "You need Rust 1.95 or newer" then `cargo run --release`. No .exe, no installer. On my Windows laptop I would have stopped right here and texted my friend "send me a build". For this review a build already existed, so I carried on. Logged as friction #1.

**Minute 2–4, first screen (01_default).** I see a left panel with Projectors, Surfaces and Look, plus a test card in the middle. The hint line says "Drag a corner to adjust · drag inside to move · arrows nudge (Shift = more) · Delete removes". OK. The corner circles are red, green, yellow and blue, and they match the coloured squares in the test card corners. That's smart. On a wall I'd instantly know which corner is which. Best moment of the session. The status bar says "Ready. Drag the coloured corners to fit your wall." Fine.

**Minute 4–5, where's my projector?** Projector 1 has a dropdown that says "Virtual window on this screen". There's a button under it called "Reopen virtual window". Reopen? Did it close? Does that window die a lot? I expect the dropdown to list my displays. I can't test hot-plug: the only display on this machine is 'Built-in Retina Display' according to `lumencast-cli displays`. **Not tested:** plugging in a projector after launch. That's the first thing I'd do at a gig and I couldn't check it.

**Minute 5–8, mapping three surfaces (CLI, because I can't run the GUI here).**
`new booth.ron`, then `points 2 ...` for the booth front, `add-quad 1 LeftBox`, `add-quad 1 RightBox`, `points 3 ...`, `points 4 ...`. Each one answered "ok surface N" and the file saved. `render booth.png` came back in about 0.1 s, and the PNG shows a trapezoid of plasma plus a stripes box. That's fast. Mapping-wise this works and I was done in about 3 minutes.

**Minute 8–11, make it show MY stuff.** In the GUI the Look panel has a dropdown with "Test card", "Rings" and so on. The CLI help lists the whole menu: testcard, solid, plasma, rings, stripes, pulse, grid. Seven patterns. I tried:
- `pattern 2 video loop.mov` gave `unknown pattern 'video'`
- `pattern 2 spout` gave `unknown pattern 'spout'`
- `bpm 128` gave `unknown command 'bpm'`
- `midi learn` gave `unknown command 'midi'`

So I can't play my clips, I can't take Spout from Resolume or TouchDesigner, there's no tempo and there's no MIDI. The README roadmap confirms "video files" is "Next". This is where I would close it for real. Plasma in pink and cyan is exactly the "three screensavers" thing the crowd laughs at.

**Minute 11–14, show-day prep anyway.**
- `output 1 display EPSON` said "ok projector 1" and saved. No EPSON is connected. `validate` then said `ok: 'booth' has 1 projector(s)...` with exit 0. It happily told me my show is fine while pointing at a projector that doesn't exist. At a gig that's a black wall and me sweating.
- I fat-fingered `corner 2 0 5 5`. It said "ok surface 2" and saved the corner as (1.5, 1.5), off the image. I typed `undo` and got `unknown command 'undo'`. Now I have to remember the old numbers myself.
- `speed 2 99` silently became 10. Clamping is fine, but saying "ok" without "clamped to 10" is not.
- `blackout on` / `blackout off` worked, and `status` showed "1 blacked out". Good.

**Minute 14–17, GUI screens again.**
- 03_two_projectors: tabs "Projector 1 | Projector 2". With Projector 2 selected I only see Projector 2's arch. I can't see the whole rig at once.
- 03/04: "Blackout" is plain text sitting right next to a "Remove projector" button. Blackout doesn't even look like a button, and it's the most important control on show day. Remove projector sits one finger away.
- 06_empty_projector: an all-black canvas, but the hint still says "Drag a corner to adjust", and the bottom still says "Ready. Drag the coloured corners to fit your wall." There are no corners. The left panel does say "No surfaces yet: draw a rectangle or a shape." That's good, but it's small grey text.
- 05_pen_tool: Draw shape mode. The hint "Keep clicking · click the first point, double-click or Enter to finish · Backspace undoes a point · Esc cancels" is clear. Better than Resolume's poly slice for sure.
- 04_room: a 3D practice room with yellow frustum lines and the test card on some default boxes I never built. A "Room only" label at the bottom of the left panel with no explanation. The status bar still says "Drag the coloured corners to fit your wall" in a 3D view. For a booth job I don't care about this room. I'd use it once to look cool to a promoter.
- 02_advanced: Advanced adds name, resolution chips (720p/1080p/WUXGA/4K), "Points (0..1 of the image)" and a command line at the bottom. Nice that the layout mostly stays put; Surfaces just moves down. The command line is the same language as the CLI, which I like.

**Minute 17–20, wrap up.** There's no "live" indicator, no per-output frame rate, no lock or perform mode, and no way to see that the projector window actually exists. I stopped here.

Outcome: **mapping done; "show my content" failed; abandoned at minute ~11 for real use**, finished the rest out of curiosity.

### Confusion / incident log

| # | Where (screenshot / element) | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | README "Install and run" | Needs Rust + cargo build. No Windows binary | use | annoyed | 4 | Only because a build was there |
| 2 | 01, top-right "4 fps" | Read as output frame rate. Instant distrust | understanding | anxious | 4 | No. Never explained |
| 3 | 01, "Virtual window on this screen" + "Reopen virtual window" | Unclear where the real projector is, and why windows need reopening | understanding | unsure | 3 | Partly, from README |
| 4 | CLI `pattern 2 video loop.mov` / `spout` | No clips, no Spout/NDI | selection | defeated | 5 | No |
| 5 | CLI `bpm 128`, `midi learn` | No tempo, no MIDI, no audio reactivity | selection | defeated | 5 | No |
| 6 | CLI `output 1 display EPSON` + `validate` | Accepts and validates a display that isn't connected | information | anxious | 4 | No warning |
| 7 | CLI `corner 2 0 5 5` then `undo` | Typo saved silently, clamped to 1.5. No undo in CLI | use | annoyed | 3 | Manually retyped |
| 8 | CLI `speed 2 99` | Silently set to 10, reply "ok" | information | unsure | 2 | Saw it in the file |
| 9 | 03/04, "Blackout" next to "Remove projector" | Blackout looks like a label, and a destructive button sits next to it | use | anxious | 4 | n/a |
| 10 | 03, projector tabs | Only the selected projector is visible. No rig overview | information | unsure | 3 | Click between tabs |
| 11 | 06, hint + status bar | "Drag a corner" text with zero corners on screen | understanding | unsure | 2 | Read the small grey text |
| 12 | 04, "Room only" label and stale status bar | No idea what "Room only" refers to | understanding | unsure | 2 | No |
| 13 | 01, unlabeled checkbox left of "Surface 1" | Guessed it means visible. Not sure | understanding | unsure | 1 | Guess |
| D1 | 01, coloured corner handles matching the test-card corner squares | Instantly know which corner is which on the wall | n/a | delighted | 4 | n/a |
| D2 | CLI `render` in about 0.1 s, clean PNG | Fast feedback, and the output looked right | n/a | confident | 3 | n/a |
| D3 | 05, pen-tool hint line | Exactly the instructions I needed, right there | n/a | confident | 2 | n/a |

- **Most confusing moment:** #6. I set the output to a projector, validate said "ok", and nothing anywhere told me that display isn't connected. I expected a warning like "EPSON not found, will open a normal window", which the CLI README says `run` does. `validate` and `exec` never said it.
- **Best moment:** D1, the colour-matched corners.
- **Undo:** the GUI has Undo/Redo in the toolbar (not tested by hand). The CLI has none, and `exec` saves straight to the file.
- **Lag:** not tested live. "4 fps" on every screenshot scared me anyway.
- **Mode confusion:** Adjust / Rectangle / Draw shape is clearly highlighted. No problem there.
- **Abandonment point:** minute ~11, `unknown pattern 'video'`. I can't bring my content, so it can't do my job.

## 4. Competitors (looked at after Lumencast)

**Resolume Arena (what I use).** First 10 minutes for a new user is rough. Advanced Output splits into Input Selection and Output Transformation, and that confuses everyone at first. Output Transformation gives perspective warping on the 4 big corners, linear points on the "baby brothers" inside, and bezier on top, plus masks, flips and per-slice colour correction (https://resolume.com/article/52). Perspective doesn't work on poly slices, and people complain that poly slices triangulate badly (same page, plus forum threads like https://resolume.com/forum/viewtopic.php?p=76748). Mapping and blending are Arena-only (https://resolume.com/support/en/avenue-arena-difference). The demo watermarks the output and Arena's demo has a robot voice (https://resolume.com/forum/viewtopic.php?p=75762).
- Better than Lumencast: everything that matters to me live. Clips, DXV, BPM, MIDI and OSC mapping on everything, Spout in and out, Ableton Link, and a community that knows it. My presets and muscle memory live there.
- Worse than Lumencast: €799 just to get mapping, warped slice edges are jagged, the two-stage input/output model is confusing, there's no Linux, and the demo is crippled. Lumencast's colour-matched corners and its "draw a shape, perspective is automatic" are easier than Resolume's handle soup.

**MadMapper.** Add a quad, send media to it, drag the blue corner circles (https://artslab.unm.edu/wp-content/uploads/MadMapper-Tutorial.pdf). The live side is serious. There's a Control List with Keyboard/MIDI/DMX/OSC/Audio tabs, a Learn toggle that highlights mappable controls in green, right-click "Add Control > MIDI", tap BPM, Ableton Link and MIDI Clock, audio bands, and LED feedback for controllers (https://docs.madmapper.com/madmapper/6/11.-live-performance-and-control). Spout/Syphon/NDI is listed as a feature (https://madmapper.com/madmapper/features). Price is around €399 perpetual according to third-party sources, and the demo watermarks.
- Better: MIDI Learn mode is exactly what I want from Lumencast. You press one button and every mappable thing lights up. It also has a texture input from Resolume, and you can pair it with a VJ app.
- Worse: price, a demo that won't let me finish a real job, and stories about startup crashes after OS updates.

**HeavyM.** Fastest to a result: draw on the surface, slap effects on, audio reactivity built in. The current tiers are Live, Pro and Pro+, pay-once or rent-to-own. Live gets 1 output, music reactivity and MIDI. Spout/Syphon, NDI, OSC and edge blending are Pro and up (https://www.heavym.net/order). It needs an online account for activation.
- Better: built-in effects react to music out of the box, so for a bar gig it's done in 10 minutes. Lumencast's 7 patterns don't react to anything.
- Worse: tier gating (Spout only in Pro), account activation, and it "teaches you HeavyM". Lumencast is free, needs no account, and the text command language is more open.

## 5. Peak–end retrospective and message to a friend

The peak was the coloured corners. The end was me typing `pattern 2 video` and getting "unknown pattern", then finding out `validate` blesses a projector that isn't there. It ended on a fail. In a week I'll remember: "the free mapper with nice corners that can't play a clip."

Message to my friend:
> "tried lumencast. mapping bit is actually nice, corners are colour-coded to the test card so u know which is which on the wall, and the cli renders a png in like a tenth of a sec. but it can't play a video, no spout, no midi, no bpm, just 7 screensaver patterns. also no installer, u have to build it with rust lol. not touching it for gigs till it takes spout from resolume."

## 6. Pay / switch / recommend

- **Use again next week?** No. Maybe to sketch a booth layout and render a PNG for a promoter.
- **Pay?** It's free, fine. I'd buy the dev a coffee once it takes Spout and MIDI. I'd never pay for what's there today.
- **Switch from Resolume?** No. My mapping lives in Arena with my clips. The single change that would flip it to "use it next to Resolume" is **Spout/Syphon/NDI input on a surface plus MIDI learn**. Then it becomes the free mapping layer behind Avenue, and I keep my €799 Arena for big jobs.
- **Recommend (0–10): 3.** I'd point a student at it for a school project, not a VJ.

## 7. Rubric scores

| Dimension | Score | Evidence (logged event) |
|---|---|---|
| First impression (locked) | 2 | Step 1: "4 fps" in the corner, generic look (#2) |
| Clarity | 3 | Clear mode highlight and hints (D3), but "Reopen virtual window" (#3), "Room only" (#12), and stale hints on the empty projector (#11) |
| Learnability (initial) | 3 | Mapped 3 surfaces in about 3 minutes (walkthrough min 5–8). Failed "show my content" (#4) |
| Efficiency / power | 1 | Much slower than Resolume for my job: no clips, Spout, MIDI or BPM (#4, #5) |
| Sense of control / safety | 2 | No CLI undo, silent typo saved (#7). Blackout next to Remove projector (#9). Silent clamp (#8) |
| Feedback / responsiveness | 3 | Render about 0.1 s and the output matched (D2). Live drag not tested. "4 fps" unexplained (#2) |
| Delight / expressiveness | 2 | One delight (D1). Patterns are screensavers and don't react to music (#5) |
| Trust / show-readiness | 1 | `validate` says ok for a disconnected display (#6). No live state, no lock, hot-plug untested |
| Results worth effort | 2 | Building from source (#1) for 7 patterns I can't use live (#4) |
| Likelihood to recommend | 3/10 | See section 6 |

## 8. How I would want it to look and work

**Layout and hierarchy**
- Keep the dark theme, left panel and big canvas. That part is fine and familiar.
- Add an **output strip** along the top-right: one chip per projector, showing name, display name, resolution, output fps and status colour. Green means live on a display, amber means preview window, red means display missing. It should never say a bare "4 fps". Label it "Editor 4 fps · Output 60 fps", or hide the editor number.
- A **rig overview** toggle on the canvas that shows all projectors side by side, dimmed except the selected one.
- **Blackout** becomes a big red toggle in the top bar, always visible, with a hotkey (B) that I can MIDI-map. When it's on, the whole UI frame turns red. "Remove projector" moves into a "..." menu with a confirm.

**Sources (the big one)**
- Each surface's Look gets one row: `Source: [Pattern ▾ | Video file | Spout/Syphon | NDI | Webcam]`. Drag a clip from Explorer onto a surface and it plays on loop.
- Patterns get a **Reactive** section: BPM (tap, Ableton Link, MIDI clock) and audio in (low, mid, high). Speed can be "1/4 beat" instead of "1.0".

**Control**
- A **MIDI/OSC Learn** button in the top bar. Click it, everything mappable lights up, click a slider, move a knob on the APC40, done. MadMapper does exactly this (green highlight). Mappings are saved in the project.
- A per-projector "nudge all surfaces" offset for when someone kicks the stand. One move, everything shifts.

**Wording**
- "Virtual window on this screen" becomes "Preview window". "Room only" becomes "No output (3D room preview only)". "Reopen virtual window" should just not exist; if the window closed, show "Preview window closed · Open".
- The status bar should match the current mode and state: in the room, "Orbit: drag · Zoom: scroll"; with no surfaces, "Draw a rectangle to start (R)".
- Label the checkbox next to a surface with an eye icon.

**States**
- Empty projector: a big centred "Press R for rectangle, P to draw a shape", not a black box.
- Display missing: a red banner, "EPSON PJ not connected · output will open on this screen", in the GUI, in `validate` and in `exec`.
- Live: a red dot and "LIVE" on the output chip. The canvas border glows when the output is on a real display.

**Show-day safety**
- A **Lock / Perform** mode: surfaces can't be dragged, only Blackout, sources and MIDI work, and it's one click to unlock.
- Hot-plug: when a projector appears, show a toast "EPSON PJ connected, send Projector 1 there?". When it disappears, keep running, show a warning, and reattach automatically when it comes back.
- Autosave every 30 s, plus "restore last session" on launch.
- In the CLI: `undo`, out-of-range warnings ("clamped to 10"), and a `--dry-run` for `exec`.

**Onboarding**
- A downloadable .exe/.dmg/AppImage. That's the onboarding.
- An example project, "DJ booth: 3 surfaces", that opens with a reactive pattern already running.

```
+--------------------------------------------------------------------------------------+
| New Open Save | Undo Redo | [Map] [3D room] [Adv] |  MIDI LEARN  | ( BLACKOUT )        |
|                                     P1 EPSON PJ 1920x1080 60fps [LIVE●]  P2 Preview  |
+---------------------------+----------------------------------------------------------+
| PROJECTOR 1  EPSON PJ  ●  |  [Rig overview]                    BPM 128  tap  Link ●  |
|  Output: [EPSON PJ ▾]     |                                                          |
|  Nudge all: ← ↑ ↓ →       |      R●------------------●G                              |
|---------------------------|      |    BOOTH FRONT    |       [LeftBox]  [RightBox]  |
| SURFACES   [R] [P]        |      |   (live clip)     |                              |
|  👁 Booth front   Spout   |      Y●------------------●B                              |
|  👁 LeftBox       Pulse   |                                                          |
|  👁 RightBox      clip.mov|                                                          |
|---------------------------|                                                          |
| LOOK: Booth front         |                                                          |
|  Source [Spout: Arena ▾]  |                                                          |
|  Opacity ===|== [M]       |                                                          |
|  Speed   1/4 beat  [M]    |  [M] = MIDI-mapped                                       |
|  React   low ■■■□ [M]     |                                                          |
+---------------------------+----------------------------------------------------------+
| LOCKED for show (click to edit) · autosaved 12s ago · 3 surfaces · 0 blacked out     |
+--------------------------------------------------------------------------------------+
```

## 9. Top 7 changes, ranked by impact for me

1. **Spout/Syphon/NDI and video-file input on any surface.**
   - Why: `pattern 2 spout` and `pattern 2 video loop.mov` both said "unknown pattern" (#4). Without this I can't do my job.
   - Fixed when: I pick "Spout: Arena Composition" in a surface's Source and my Resolume output appears warped on it.
2. **MIDI (and OSC) learn.**
   - Why: `midi learn` said unknown command (#5). APC40 control is how I perform.
   - Fixed when: I click Learn, click Opacity, turn a knob, and the knob drives it after a restart too.
3. **BPM / audio-reactive patterns.**
   - Why: `bpm 128` said unknown command, and the patterns run on free speed only (#5). They look like screensavers.
   - Fixed when: tap tempo or Ableton Link makes Pulse hit on the kick.
4. **Honest output status: missing-display warnings and real output fps.**
   - Why: `validate` was ok with a disconnected EPSON (#6). "4 fps" with no context (#2).
   - Fixed when: `validate` warns "display 'EPSON' not connected", the GUI shows a red chip, and the corner shows output fps per projector.
5. **Downloadable builds.**
   - Why: the README needs Rust 1.95 and a cargo build (#1).
   - Fixed when: a GitHub Releases page has a Windows .exe I double-click.
6. **Show-day safety: a big Blackout, a Lock mode, and destructive buttons moved away.**
   - Why: Blackout is plain text next to "Remove projector" (#9).
   - Fixed when: there's a red Blackout toggle in the top bar with a hotkey and MIDI-map, and Remove sits behind a confirm.
7. **Undo and warnings in the CLI and console.**
   - Why: a typo got saved as (1.5, 1.5) and `undo` was unknown (#7). Clamping is silent (#8).
   - Fixed when: `undo` exists, and out-of-range input replies "clamped to 10" or errors out.

## 10. Deal-breakers today

- Can't play my own clips or take Spout/NDI. Instant no.
- No MIDI mapping. My hands are on the APC40, not the trackpad.
- No tempo or audio reaction. Free-running patterns die in a club.
- No installer. I'm not compiling Rust on my gig laptop.
- I can't verify that the output survives a projector plugged in after launch (not tested). Until someone shows me that working, it doesn't go near a booth.
