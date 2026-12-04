# Helen Brandt reviews Lumencast

Persona d. Order followed: Lumencast first, then competitors.
Method: screenshots 01–06, both READMEs, and the command-line player. I don't type terminal commands, so our in-house IT assistant ran them while I watched and read the replies with him. Files are in our scratch folder `reviews/helen/`: `gallery.ron`, `wall.png`, `room.png`, `room_big.png`, `after_blackout.png`. I had 30 minutes. That is what I give any vendor demo.

---

## 1. Persona card

I'm Helen Brandt, 48, head of exhibitions and AV at a mid-size museum. Before that I produced events for ten years. I don't run show software. I sign off on it. Integrators bring Watchout, BrightSign, Resolume or QLab. I get previs renders and test videos, and I approve budgets in a spreadsheet. A typical immersive room costs us €20k–200k all in. The software line is small, but the board picks apart total cost: hardware, maintenance contract, and how often a technician has to come in. Our shows run 8 hours a day for months. Front-of-house staff have no technical training. We get fire-alarm resets and the odd power cut. Two years ago a cleaner unplugged a timer and the gallery stayed black until 11:40 on a Saturday. The integrator was the only person who could fix it, and he was at a wedding. So my question is never "is it clever?". It's "what happens at 9:55 when nobody technical is in the building?" The board now also asks what AI touched and what leaves the building. A friend sent me the Lumencast link and said "free, open source, has a 3D room". Free gets my attention. Free with nobody to call worries me.

- Context of use: a permanent gallery piece, 2 projectors, opening in about 4 months. I evaluate and approve. I don't operate.
- Hardware: none of my own. The integrator brings show PCs. I use a work Windows laptop for email.
- Prior tools: I've approved shows on Watchout and BrightSign for about 8 years, and I've seen disguise previs in pitches. I've never operated any of them.
- Knowledge limits: I know "projector", "lumens", "throw", "blend", "test card", "media server" and "loop". I don't know what a `.ron` file, a socket, Rust, cargo or a shader is.
- Budget attitude: I prefer a one-off cost or open source, but I need paid support I can put in a contract. I hate subscriptions that hold the show hostage.
- Job to be done: "Sign off a mapped piece that starts itself every morning, survives a power cut, and that my staff can't break."

## 2. Locked 10-second first impression (01_default.png, before any task)

- Gut reaction: "Tidy and dark, and that's a test card I recognise. But it looks like a student's tool, and why does it say 4 fps in the corner?"
- Three words: **clean, generic, fragile.**
- Where would I click first? "3D practice room". That's the only thing here I'd show my board.
- Survives a real show? **Unsure.**
- First-impression score: **3/5** (locked). It looks like a normal tool in this category. Nothing looks broken, and nothing tells me "show-grade".

---

## 3. Task walkthrough with think-aloud

My version of the task: "Map the gallery wall, make it show our film, preview what visitors will see, and get it ready for opening. Then answer my standard four questions: power cut? can staff start it? who supports it? what does the AI send out?"

**Step 1. Getting it installed (README, "Install and run")**
I see "You need Rust 1.95 or newer", then `git clone` and `cargo run`. I expected a download button. I don't know what Rust is. Our IT assistant says it means building the program from source. Then I read "On Linux install the windowing libraries first". Our IT policy will not put a compiler on an exhibition PC. Who builds the next version, and on what machine? Annoyed (4). Not recovered.

**Step 2. Main screen (01_default)**
Left side: Projectors, Surfaces, Look. Middle: a test card with coloured corner dots. The hint at the top says "Drag a corner to adjust · drag inside to move…". The labels are plain English: "Virtual window on this screen", "Blackout", "Map surfaces". Good. I could explain this screen to my registrar. In the top right, greyed, it says "4 fps". If that means 4 frames per second, that is a slideshow, not a show. It may be how the screenshots were made, but nothing on screen says so. Uneasy (3).

**Step 3. Mapping a surface (03_two_projectors, 05_pen_tool)**
"Draw shape" gives a clear hint: "Keep clicking · click the first point, double-click or Enter to finish · Backspace undoes a point · Esc cancels." That's well written. The example shape is called "Backdrop arch", but it's a five-sided shape with straight edges. There's no curve. Our galleries have arches. Can it do curves? Not from what I saw. Mildly confused (2). I'll leave the corner precision to my integrator. I can't judge it from a picture.

**Step 4. Make it show our content (Look panel)**
The dropdown says "Test card" or "Rings". The README and CLI list all the choices: testcard, solid, plasma, rings, stripes, pulse, grid. I looked for "Video", "Movie" or "Media file", and they aren't there. I asked IT to try `pattern 2 video`. The reply was "unknown pattern 'video'; nothing was saved". The README roadmap puts "video files" under "Next". Our deliverable is a 12-minute film from a content studio. **This is where the task fails.** Lumencast can light the wall, but it can't show our piece. Defeated (5).

**Step 5. Preview what visitors will see (04_room, room.png)**
This was the best part of the half hour. I can place "Projector 2 in the room" with sliders in **metres**: left/right 1.1, height 1.40, distance 2.6, tilt −6°, throw ratio 1.20. Then I see the beam land on the wall and the box. "Will a 1.2 lens fill the wall from 2.6 m?" is exactly what I ask integrators, and they usually answer with a PDF a week later. Here I could see it. Delighted (4).
But I couldn't show the board this picture. In 04_room it's a black void with yellow wire lines. room.png is a grey box with a cube in it. There's no person for scale, no room dimensions I can type in, and no "export image/video for client" button I could find. "Load 3D model…" wants a `.glb`. Our architect sends DWG files. Who converts them, and for how much?

**Step 6. Send it to the projector**
The dropdown "Virtual window on this screen" presumably also lists real projectors. IT set projector 1 to a display called "EPSON PJ", which isn't connected. `validate` happily printed `-> display 'EPSON PJ'` with no warning. The CLI README says the player then opens "a normal window plus a warning if it is not connected". In our building the PCs often boot faster than the projectors. So after a power cut the show could come up in a small window on the wrong screen, and the wall stays black. Anxious (4). Not tested on real hardware.

**Step 7. Get ready for opening day: my four questions**
- *Power cut?* I searched both READMEs for "start on boot", "autostart", "power", "kiosk", "crash" and "restart". Nothing. The only hint is `--no-stdin` "e.g. when started by a service". That's a hint for a programmer, not an answer for me.
- *Can staff start it?* Not that I could find. There's no "Start show" button and no locked mode. The CLI player says "Press **Esc** or close any window to quit". One bump of the keyboard ends the show.
- *Blackout:* IT ran `blackout on`, and it was **saved into the project file**. A fresh `status` then said "2 projector(s), 2 surface(s), 2 blacked out", and the next render was black (after_blackout.png). Imagine someone blacks out during a cleaning visit and saves. Next morning, black wall at opening. This scared me more than anything else in the session. Anxious (5).
- *Who supports it?* The README ends with "Buy me a coffee", PayPal and Razorpay links to one person's GitHub. Version 0.1.0, and the roadmap says "v0.1 (Dec 2026)", which is this month. There's no company, no support contract and no list of integrators. Who am I gonna call?
- *AI:* "Bring your own AI *(in progress)*… Anthropic, OpenAI, Gemini…". Keys stay in the OS keychain, fine. But is it off by default? Can I switch it off completely and prove it to the board? Nothing says. I had a client whose agency had a blanket ban on AI tools in deliverables. I need a one-line statement.

**Things that reassured me (not sandwiching, these are logged events):**
- Undo/Redo and Save are always visible at the top left.
- Bad input is safe. A broken file gave "not a valid lumencast project". A failed command gave "nothing was saved". The CLI says it binds only to this computer by default.
- I saw no login, account or internet requirement anywhere. GPL means no licence that expires on us. The project file is readable text, so I could put it in a handover pack.

### Confusion / incident log

| # | Where (screenshot / element) | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | README "Install and run" | Needs Rust 1.95 + git + cargo, and no installer | use | annoyed | 4 | No |
| 2 | 01_default, top-right "4 fps" | Looks like the frame rate. 4 fps reads as broken | information | uneasy | 3 | No; nothing explains it |
| 3 | 03_two_projectors, "Backdrop arch" | Called an arch, but drawn with straight edges. Can it do curves? | understanding | confused | 2 | No |
| 4 | Look dropdown / CLI `pattern 2 video` | No video. "unknown pattern 'video'" | selection | defeated | 5 | No. Task failed here |
| 5 | 04_room / room.png | Metres and throw ratio: very useful. But a wireframe void I can't show the board, and no export | information | delighted, then let down | 4 | Partly |
| 6 | 04_room, "Load 3D model…" | Wants .glb. Our architect sends DWG | coordination | unsure | 3 | No |
| 7 | CLI `output 1 display EPSON PJ` + `validate` | Unconnected display accepted, no warning | information | anxious | 4 | No |
| 8 | CLI README `run`: "Press Esc… to quit" | One key ends the show. No kiosk/lock | design | anxious | 4 | No |
| 9 | CLI `blackout on` then `status` | Blackout saved into the file; restart comes up black | understanding | anxious | 5 | Only by knowing to run `blackout off` |
| 10 | Both READMEs | No auto-start, power-cut, restart or logs documentation | information | anxious | 5 | No |
| 11 | README "Support and socials" | Donation links only, no one to contract | information | worried | 4 | No |
| 12 | README "Bring your own AI" | No statement that AI is off by default / can be fully disabled | information | wary | 3 | No |
| 13 | 06_empty_projector, status bar | Says "Drag the coloured corners to fit your wall" while the hint above says there are no surfaces | understanding | irritated | 2 | Yes; the hint in the panel is right |
| 14 | 02_advanced, command line | "type a command, e.g. pattern 1 plasma". Fine for techs, terrifying near my staff | design | wary | 2 | n/a: I'd hide Advanced |

- **Most confusing / alarming moment (critical incident):** #9. IT typed `blackout on`, then closed it and ran `status` fresh. It still said "2 blacked out", and the render was pure black. I expected Blackout to be a temporary panic button. Instead it's remembered. That's how a black wall happens on opening day.
- **Best moment (peak):** #5. Typing 2.6 m and throw ratio 1.20 and seeing the beam fill the wall in the 3D room.
- **Undo / fear of breaking things:** Undo is visible. The CLI refusing to save after a failed command is good. I feared breaking the *show*, not the *file*: Esc to quit, and the saved blackout.
- **Lag:** Not tested. Nothing ran live on a projector. The "4 fps" label is unexplained.
- **Mode confusion:** Map surfaces / 3D practice room / Advanced sit next to each other, but they don't look like the same kind of control. Advanced is a toggle; the other two are views. Minor for me.
- **Abandonment point:** Step 4, at about minute 15. No video playback means it can't do our job. I kept going only to answer my four questions, and none of them got an answer.

---

## 4. Competitors (what I'd actually compare against)

I don't do hands-on with these either. This is from the integrator demos I've sat through, plus their docs this week.

**Dataton WATCHOUT 7.** My integrators' default for permanent rooms.
- First 10 minutes: download a free installer after a short form. Open Producer and click NEW SHOW. Drop an image into the Asset Window, drag it to the timeline, and it appears on the Stage. Adding a real display needs a licence ([quickstart](https://docs.dataton.com/watchout-7/quickstart/start.html)).
- Cost: EUR 3,200 per licence per media server, while Producer is free ([FAQ](https://www.dataton.com/downloads/faq-watchout-7/what-does-watchout-7-cost); [licences needed](https://knowledge.dataton.com/knowledge/how-many-watchout-7-licenses-do-i-need-in-my-setup)).
- Autostart is documented: once set up, the servers "will always run the last loaded show" ([KB](https://knowledge.dataton.com/knowledge/how-to-autostart-the-show-with-watchout-7); [appendix](https://docs.dataton.com/watchout-7/appendices/autostart.html)).
- Windows only ([downloads](https://www.dataton.com/downloads/watchout7)).
- Better than Lumencast: it plays our films, starts itself, has a vendor and a deep pool of certified integrators. When my integrator is at a wedding, someone else can open the show.
- Worse: €3,200 × 2 servers plus upgrade fees (EUR 1,950 per licence from v6, [FAQ](https://dataton.com/downloads/faq-watchout-7/what-does-it-cost-to-upgrade-from-watchout-6)). And the setup is still a scheduled-task-and-XML job for a technician, not a checkbox.

**disguise Designer.** What pitch teams use to win me over.
- The previs is the reason. I see the show in a 3D model of the venue, and a rig change "is a remap rather than a re-render" ([previs blog](https://www.disguise.one/en/insights/blog/pre-visualisation-with-disguise-from-concept-to-reality)).
- But the free "Starter" needs a Disguise Cloud account and internet to authenticate, watermarks its movies and caps them at 2K. Pro is $159/month or $1,500/year ([Starter vs Pro](https://www.disguise.one/products/designer-starter-vs-pro)). Windows ([spec sheet](https://azure-prod.disguise.one/media/9495/disguise-designer_specsheet-2.pdf)).
- Better than Lumencast: the previs is board-ready, the brand reassures my board, and there's a big crew pool.
- Worse: subscription, account and cloud sign-in. That's exactly the "needs an account or internet" thing I reject for a permanent show. Server hardware is a big line item. And it's overkill for a two-projector wall.

**BrightSign.** My baseline for "staff never touch it".
- On power loss, a player "will automatically start playing your content, presentation, or custom script when it powers up again" ([Player FAQ](https://docs.brightsign.biz/hardware/player-general)). One museum case reports 60+ players running every day "without dedicated technical staff" ([Atacama case study](https://www.brightsign.biz/case-study/brightsign-chaski-bring-chiles-museo-regional-de-atacama-to-life/)).
- Remote status works only if the player is online, and logs depend on the card format ([same FAQ](https://docs.brightsign.biz/hardware/player-general)).
- Better than Lumencast: it plays video, survives a power cut by design, and is a boring box I can buy from a vendor.
- Worse: as far as my integrators have told me, it doesn't do mapping. Warping is done in the projector or before the content is made, and there's no 3D preview at all.

**Where Lumencast sits:** its 3D room answers "does the throw work?" faster than any of these for €0, with no account. But it fails the three things those tools exist for: playing our film, starting itself, and having someone to call. My switching cost isn't money. It's risk, and none of that risk is covered.

---

## 5. Peak–end retrospective and message to a friend

- **Peak:** the 3D room with real metres and throw ratio.
- **End:** I closed the session on the blackout that survived a restart, and on donation links where a support page should be. That's what I'll remember.
- **In a week I'll remember:** "Nice free 3D throw checker. Can't play a film. Nobody to call."

**Message to a friend:**
> Looked at Lumencast. The 3D room is genuinely handy: type the projector distance in metres and you see if the image fills the wall. But it can't play a video file yet, there's no auto-start after a power cut, and support is a Buy Me a Coffee link. Fine for a sanity check before a pitch, nowhere near a gallery that runs 8 hours a day.

## 6. Would I pay / switch / recommend?

- **Use it next week?** Maybe, for one thing. I'd ask our tech to put rough projector positions in the 3D room before an integrator pitch, so I can challenge their throw numbers.
- **Pay?** Not for the software. I *would* pay €1,500–3,000 a year for a support and maintenance contract from a named company or certified integrator, with a response time written in. That has to exist first.
- **Switch from what my integrators bring (Watchout/BrightSign)?** No. What would flip it: video playback **plus** a documented unattended mode (start on power-up, open the show, relaunch after a crash, wait for the projector). Both, not one.
- **Recommend (0–10):** **3.** Detractor for production work. I'd only mention the 3D room as a free planning aid.

## 7. Rubric scores (typical tool = 3)

| Dimension | Score | Evidence |
|---|---|---|
| First impression (locked) | 3 | Step 1 of section 2: tidy, test card I recognise; "4 fps" and plain buttons read as student tool |
| Clarity | 3 | Plain labels ("Blackout", "Virtual window on this screen", the pen-tool hint) vs. contradictory status bar (#13), unexplained 4 fps (#2) |
| Learnability (initial) | 2 | I understood the screens, but couldn't finish the task: no video (#4), no unattended setup (#10) |
| Efficiency / power | 1 | Can't do what Watchout/BrightSign do for us: play the film (#4); no edge blending (README roadmap "Next") |
| Sense of control & safety | 2 | Visible Undo and "nothing was saved" are good, but blackout persists across restart (#9) and Esc quits the show (#8) |
| Feedback & responsiveness | 3 (no evidence live) | Renders matched the screenshots (wall.png, room.png). Not tested on a projector; "4 fps" unexplained (#2) |
| Delight / expressiveness | 3 | One real peak (#5, metres and throw ratio). Patterns are screensavers to me |
| Trust / show-readiness | 1 | No auto-start docs (#10), no support (#11), v0.1.0 this month, unconnected display accepted silently (#7) |
| Results worth effort | 2 | The 3D check was worth it. Everything else took effort and gave me no answer |
| Likelihood to recommend | 3/10 | Section 6 |

---

## 8. How I would want it to look and work

I'm not the operator, so my asks are about **show day, handover and sign-off.**

**Split the app into three clear jobs, each with its own top-level button:**
1. **Plan:** the 3D room, made presentable.
2. **Map:** today's editor, for the integrator.
3. **Run show:** a locked, big-button screen for my staff and for unattended running.

**Run show screen (the one I care about):**
- One huge status line per projector, in words and colour: "Projector 1 · LIVE · showing 'Gallery film' · 60 fps" in green. "Projector 2 · NOT CONNECTED · waiting…" in amber. "BLACKOUT" in red, with what caused it.
- Two buttons only for staff: **Start show** / **Stop show**. Blackout is a hold-to-confirm button, and it is **never saved** into the project.
- A checkbox panel called "When this computer starts": [x] open this show, [x] go fullscreen on the projectors, [x] wait up to 2 min for projectors, [x] restart if it crashes, [x] ignore the keyboard (no Esc to quit). One click, with a "Test a cold start now" button that restarts the app as if the power had gone.
- A "Last 7 days" strip: started 09:01, power loss 14:22, back 14:24. Plus a log file I can send to support.
- Errors in human words: "Projector 'EPSON PJ' is not connected. Showing on the main screen instead. Plug it in or check its power." Never a silent fallback.

**Plan (3D room) for sign-off:**
- "New room from measurements": width, depth, height and a wall list. Don't make me get a .glb. Also accept common architect exports, or say plainly which ones.
- A person silhouette for scale, an optional audience eye-height camera, and a darker "show lighting" look.
- **Export for client:** a still and a 20-second fly-through video, plus a one-page PDF with projector positions, throw, lens and image size per surface. That's my handover pack and my board slide.

**Content:** "Video file" goes first in the Look dropdown, with loop and sync across projectors. Test patterns move under "Test & calibration".

**Simple vs advanced:** keep today's simple editor for the integrator. Hide the command line and the AI completely unless Advanced is on. Run show never shows either.

**AI:** a visible line in Settings: "AI: Off. Nothing leaves this computer." Off by default. When it's on, it says which provider and what is sent.

**Trust signals:** a real download page with signed installers, a version and release date in the title bar, a "Support" menu that names who to call (paid partners), and an "About" that says how long a version is maintained.

**Rough wireframe, my ideal main screen (Run show):**

```
+------------------------------------------------------------------------------+
| Lumencast 1.0 LTS   [ Plan ] [ Map ] [*Run show*]        Support: Acme AV ☎   |
+------------------------------------------------------------------------------+
|                                                                              |
|   GALLERY 3 – "River of Light"                       Running since 09:01     |
|                                                                              |
|   +---------------------------+     +---------------------------+            |
|   | PROJECTOR 1  ● LIVE       |     | PROJECTOR 2  ● LIVE       |            |
|   | [ live thumbnail ]        |     | [ live thumbnail ]        |            |
|   | Gallery film 04:12/12:00  |     | Gallery film 04:12/12:00  |            |
|   | 60 fps · EPSON left       |     | 60 fps · EPSON right      |            |
|   +---------------------------+     +---------------------------+            |
|                                                                              |
|        [   START SHOW   ]     [  STOP SHOW  ]     [ hold: BLACKOUT ]         |
|                                                                              |
|  When this computer starts:  ✓ open this show  ✓ fullscreen  ✓ wait for      |
|  projectors 2 min  ✓ restart on crash  ✓ keyboard locked   [Test cold start] |
|                                                                              |
|  Last 7 days: ▮▮▮▮▮▯▮  1 power loss Tue 14:22 → back 14:24   [Send log]      |
|  AI: Off – nothing leaves this computer                                      |
+------------------------------------------------------------------------------+
```

## 9. Top 7 changes, ranked by impact for me

1. **Play video files** (looped, in sync across projectors).
   *Why:* #4. `pattern 2 video` → "unknown pattern". Our deliverable is a film.
   *Fixed when:* our studio's 12-minute file plays on both projectors in sync for 8 hours, and loops without a visible jump.
2. **Documented unattended mode**: start on power-up, open the show, go fullscreen, wait for projectors, relaunch on crash. Set with one checkbox, plus a "test cold start" button.
   *Why:* #10. I found nothing in either README. My incident with the unplugged timer.
   *Fixed when:* our IT pulls the plug on the show PC with no programmer present, and the wall comes back on its own.
3. **Blackout and show state never silently persist; lock the keyboard in show mode.**
   *Why:* #9 (status still showed "2 blacked out" after a restart) and #8 ("Press Esc… to quit").
   *Fixed when:* blackout, save and restart brings the show back lit, and pressing Esc on the show PC does nothing.
4. **A real installer** for Windows and Mac, with signed builds and no Rust.
   *Why:* #1, "You need Rust 1.95 or newer".
   *Fixed when:* our IT installs it on a locked-down PC in five minutes from a download page.
5. **Someone to call**: named paid support partners or a company, a maintenance period per version, and a release calendar.
   *Why:* #11. Donation links only, and v0.1.0 released this month.
   *Fixed when:* I can put a support provider and a response time into a contract.
6. **Board-ready previs**: a room from typed measurements, a person for scale, still/video/PDF export.
   *Why:* #5 and #6. The most useful thing here, but it's a wireframe void and wants .glb.
   *Fixed when:* I paste the export into a board paper without explaining yellow lines.
7. **Health, logs and plain errors; AI off by default with a visible statement.**
   *Why:* #7 (unconnected display accepted silently), #12 (no AI statement), #2 (unexplained "4 fps").
   *Fixed when:* the screen says in words which projector is live or missing, I can email a log, and the AI line says "Off. Nothing leaves this computer."

## 10. Deal-breakers that make me reject it today

- **It can't play our film.** No video file input. That alone ends the evaluation for a museum piece.
- **No documented unattended start or crash recovery.** I won't sign off a permanent show that needs a person to start it.
- **Nobody to contract for support.** Donation links aren't a support plan, and the board will ask.
- **Installing it means building it from source.** Our IT won't do that on show machines.
- **Blackout is remembered across restarts, and Esc quits the show.** Either one can give me a black wall on opening day.

Not deal-breakers, but open questions for the board: whether the AI can be fully disabled, and what happens when an older version stops being maintained. GPL helps with that second one, and it's the best argument Lumencast has with me.
