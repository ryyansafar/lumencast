# Lumencast: user voices, needs and evidence-based personas

Research date: 4 December 2026. Scope: people who do projection mapping, and people who drive creative or desktop tools with AI agents over MCP.

## 0. Method and caveats

- **Sources used:** the Resolume forum, the garageCube (MadMapper) forum, the TouchDesigner forum (derivative.ca), the Millumin forum, the Raspberry Pi forums, Hacker News threads, GitHub READMEs and issues, practitioner blogs (installers, museum calibration engineers, VJ trainers), student project write-ups, vendor support pages and release notes, Product Hunt launch pages and trade press.
- **Blocked:** reddit.com, Capterra and G2 all returned 403 or could not be fetched. Reddit opinion appears here only second-hand, where an aggregator cited it (marked "via aggregator"). There is no G2 or Capterra data.
- **Bias warning:** several of the best-organised comparison pages come from competitors (Lazy Lighting, HeavyM, 4mapper, SurfaBeam, EasyMapper, DjMirror) or from paid ambassadors (Studio Z / VJ Union is a HeavyM ambassador and MadMapper educator). They are used only for facts such as prices and limits, or for an admitted weakness. Forum posts carry more weight than vendor copy.
- **Quotes:** quotes are kept short (a single phrase or sentence) and linked. Everything else is paraphrased. Source IDs such as [S12] point to the source list in section 8.
- **Recency:** most posts date from 2023 to 2026. Older posts are used only where the pain is clearly still current; for example, Resolume Linux requests run from 2003 to 2025.

---

## 1. Executive summary: ten findings that should shape Lumencast

1. **Alignment is the job, and it is where beginners get stuck, not the content.** A founder of a projection-mapping product put it this way on Product Hunt: "The part everyone gets stuck on is not the software, it is alignment" [S69]. Resolume trainers say the most common first-timer mistake is grabbing the wrong warp handles (the "baby brothers") [S17]. Clear, coloured corner handles and an obvious test card are table stakes.
2. **A crash during a show is the defining fear, and it drives every recommendation.** VJs describe the Resolume effects list as "a live grenade during live right now" [S9], or post "I have 3 big gigs next weekend … Fear my friends, fear." [S8]. A MadMapper user wrote "Show starts in 10hrs and my backup PC is a piece of shit." [S21]. Stability ranks above features in every professional review.
3. **Display hot-plug and fullscreen output are where the crashes cluster.** Plugging in a projector after boot, macOS "Displays have separate Spaces", and screen unplug crashes come up again and again in Resolume, HeavyM and Millumin threads [S11][S32][S52]. Borderless fullscreen to a real display has to survive these events.
4. **Curved and multi-face surfaces break simple corner-pin warping.** Users fight perspective versus linear warp, jagged (aliased) edges on skewed slices, and a "push/pull battle" between projector geometry correction and software warp [S1][S3][S6]. Antialiased warped edges and per-face surfaces with shared corners are concrete wins.
5. **Recovering after a bump matters more than first-time setup.** Projectors get bumped, buildings move in the wind, and venues redo warping weekly as temperature shifts the image [S76][S81][S83]. Saved, versioned calibration and a fast "nudge one projector back" workflow are what professionals value.
6. **Price and licence friction is real in the middle of the market.** Mapping is locked to the €799 Resolume Arena, not the €299 Avenue [S17]. MadMapper costs €399, and its demo cannot save [S25]. HeavyM needs an online account for activation and has licence-server incidents [S30]. The TouchDesigner Non-Commercial licence caps resolution at 1280 px [S37]. Free tools are abandoned (MapMap "TL;DR: Don't." [S33]; VPT's last release was in 2018 [S34]). A maintained, GPL-licensed, activation-free, cross-platform tool fills a real gap.
7. **Linux demand is loud, long-standing and unserved.** A Resolume forum thread with many +1s ends: "Please give us Linux support.. I'm waiting for years" [S12]. Raspberry Pi users find only outdated images [S64][S66]. No mainstream mapper ships for Linux.
8. **Clients and producers buy unattended reliability, a cold start by non-technical staff, and longevity.** Museum engineers report that servers and software fail before projectors, that "a Windows update has already broken monitoring", and that staff unplug timers [S75][S78]. Lightform's 2022 shutdown, which ended its cloud services, is a cautionary tale [S57].
9. **Agent users praise MCP for tedious, structural work and distrust it for taste.** Ableton users found agent organisation "outstanding" but creative device choices gave "absolutely terrible results" [S90]. Blender MCP "works-ish" and has a weak sense of 3D space [S87]. A TouchDesigner MCP author found that "Claude really does not understand TouchDesigner." [S45]. What helps: read-back of state, screenshots so the agent sees its output, typed and curated tools, every change on the undo stack, and consent and localhost by default [S46][S47][S88][S91].
10. **Resolume now ships an official MCP server, but it cannot touch mapping.** Its documentation lists "Create or modify slices & screens in the advanced output" as unsupported [S14]. Lumencast's MCP can own the mapping layer, the one thing the market leader's agent cannot do. Community servers show the pattern that works: gate destructive calls, keep an audit log, return images [S15][S16].

---

## 2. User voices by theme (evidence log)

### 2.1 Beginners: what goes wrong in the first hours

| Voice (short quote) | Who / where | What it reveals |
|---|---|---|
| "i cant see where to link the two together" | New Resolume user trying to map a house, after watching all the training videos [S5] | The model of input slice, output slice and composition is not obvious. A Resolume dev calls layer-to-slice routing "often the wrong tool for the job" for beginners [S2]. |
| Grabbing the wrong (small, interior) warp points is "the single most common first-timer mistake" | VJ Academy beginner guide [S17] | The difference between perspective and linear handles has to be visually unmistakable. |
| Leaving projector keystone on "fights the mapping and softens the picture" | Beginner guides [S110][S111] | Beginners need an in-app "turn off keystone, use native resolution" checklist. |
| Resolume "can't output to a mirrored/cloned display" | VJ Academy [S17] | Mirrored versus extended displays is a classic first-night failure; the app should detect it and say so. |
| "people spend an hour crawling around a lawn nudging pumpkins" | SurfaBeam founder, Product Hunt [S69] | Aligning while standing at the surface (from a phone or remote) beats walking back to a laptop. |
| "I'm struggling as beginner to find a way to create an interactive projection" | Teacher building a webcam-driven school project in TouchDesigner [S44] | Interactive (webcam) projection is a common first goal, and TouchDesigner is the default but steep path. |
| "very ambitious project … with very little knowledge about the softwares" | Student, first interactive installation [S71] | Students learn from tutorials under deadline. The webcam was "a bit unstable and the signals were a bit slow". |
| Kinect would not work on a MacBook, so they switched to a phone camera | Student, "Particle Portrait" [S72]; Kinect failed on all their PCs and Mac [S73] | Depth sensors are fragile on Mac. A plain webcam is the realistic baseline. |
| "everything seems to be too small" once on site | First exhibition write-up [S70] | Nobody can rehearse at full scale at home. A 3D practice room directly addresses this. |
| "Things heat up!" (laptop in a box got laggy after hours) | Same [S70] | Long runs expose thermal and performance problems. Show FPS and temperature warnings. |
| "I cannot for the life of me understand how you can have pre-animated content that perfectly fits" | TouchDesigner user mapping a building [S38] | People need a template export of their surface layout so animators can make content. |
| Non-Commercial TouchDesigner caps textures at 1280×1280: "Oh wow. Seriously?" | User who discovered this after building a 3-projector rig [S37] | Hidden caps feel like a betrayal. Lumencast has none. |

### 2.2 Mapping precision frustrations (intermediate and pro)

- Resolume: "even finding making circles circular and squares square on a building… frustrating", and the bezier workaround is "a little fiddly" [S1].
- Resolume: "The jagged edges for Output slices in Resolume Arena look awful". A Resolume dev answered: "We'd need antialiasing for this in the advanced output." The thread was still open in November 2025, with a user noting that QLab shows smooth lines [S3].
- Resolume: "a constant push/pull battle between geo correction and output correction" (2-projector install on an angled wall) [S6].
- Resolume: stacking two projectors means warping every slice twice, "a really lengthy process when making lots of slices" [S4].
- TouchDesigner Kantan Mapper: the freeform shape will not close after a few shapes, so the user had to save, restart and reload for each of "about 30 shapes" [S36]; "my masks disappear randomly and lost" [S39]; text fields delete shapes when Backspace is pressed [S35]. Derivative's own maintainer calls Kantan "a bit quick and dirty" and points to CamSchnappr plus a 3D model for accuracy [S38].
- MadMapper: hand-mapping a multi-projector dome is "very difficult, time consuming", while camera calibration "goes from not really even possible to a perfect map in 15 minutes", "straight up magic". The commercial options cost $15k–40k [S20]. Via aggregator: recovering from a projector going out of alignment is "finicky and time-consuming" [S25].
- Phone apps exist because desktop alignment is painful, but their makers admit they drive one output, with no blending, no DMX and no 3D [S34][S69].

### 2.3 Stability: "crashes = disaster"

| Quote | Context | Source |
|---|---|---|
| "during a live concert show, the program crashed multiple times" | Resolume on a new M4 Pro MacBook; switching decks with a capture device froze the app | [S8] |
| "Fear my friends, fear." | Another user on the same thread, three gigs away | [S8] |
| "the effects list is a live grenade during live right now" | Resolume effects crash (Quadro driver) | [S9] |
| "pretty big issue with live shows" | Crash during a show on a €10k+ Threadripper build; driver blamed | [S7] |
| "Getting a bit nervous now as I have an important show" | Avenue hangs when a projector is plugged in after boot; fixed by a macOS Spaces setting | [S11] |
| "Show starts in 10hrs and my backup PC is a piece of shit." | MadMapper 6.9 suddenly will not start on Windows 11 | [S21] |
| "has to be reliable/stable" … "2 weeks of work remapped in Modul8 in 3 hrs" | Millumin crashed on the on-site mapping day; the user rebuilt in another app | [S51] |
| "in the middle of tech and have a pretty complicated show file I can't open" | Millumin 5 project hangs on open during technical rehearsal | [S50] |
| "in the instance of a critical moment in the show, this is not an option" (restarting) | Millumin audio stopped after projectors were power-cycled | [S52] |
| "it has been show breakingly stressful" | TouchDesigner Perform window freezes when overlapping a maximised Resolume | [S43] |

HeavyM's own release notes list fixes such as "a crash that could occur when unplugging a screen", startup crashes and licence activation crashes [S32]. Display plug and unplug, drivers and licence checks are the weak points across the whole category.

Delight, by contrast: Millumin users praise its "ease-of-use, stability" and support that is "practically instantaneous" [S53]. TouchDesigner users note "Cool to see instant bug squashing" when a maintainer fixed Kantan within a day [S36]. **Fast, human bug response builds loyalty.**

### 2.4 On-site realities

- **Darkness controls the schedule.** "Projection mapping can only be aligned and judged in the dark", so the useful hours are short and contested. The best practice is to save and back up calibration nightly and leave the machine in a state "another operator could resume from" [S80].
- **Bumps and movement.** "One bump and your whole map is off" [S17]. A building's steel frame swayed in wind and when trains passed [S81]. A permanent site's trained technicians "redo the warping roughly once a week" [S76].
- **There is no time to remap.** "You cannot remap or recalibrate between bands in a 10–15 minute turnover." [S82]
- **Late content and too many approvers.** "Late content is the most common reason for a show week to run out of hours", and three people giving opposite notes slows everything [S80].
- **Walk the room.** Being "tied to a workstation" while calibrating costs on-site time. Experts calibrate from an iPad or a second machine [S40].
- **Hand-off.** If calibration lives in the developer's network editor, "you'll never be able to teach someone else to do it without you" [S40]. Installations should run in perform (locked) mode [S41][S42].
- **The paranoia pass** before a show: tape cables, disable sleep and notifications [S83][S109].
- **Bass and connectors.** "The usb3 connectors on the macbooks are pretty easy to bump, or have shaken by bass" (Resolume dev) [S10].

### 2.5 Price and licensing

| Product | Price signal (as published or reported) | Friction voiced |
|---|---|---|
| Resolume | Avenue €299 / Arena €799; 1 year of updates, then €219 per year (optional) [S18] | Mapping and blending are Arena-only [S17]; "the most expensive mainstream VJ app" [S19]; the demo has a watermark and a robot voice [S34] |
| MadMapper | €399 perpetual (6.xx only) or €39/month [S25] | Demo: watermark, no save or load, DMX blackout every 30 s [S25]; "somewhat expensive" (via aggregator) [S25] |
| HeavyM | Live €219 (1 output, 1920×1200) / Pro €439 / Pro+ €539 [S34] | "at that price point, you can get a copy of Madmapper" (2015 review) [S28]; online account needed, 90-day offline limit, licence-server incident banner [S30][S31] |
| TouchDesigner | Commercial $600; Non-Commercial free, 1280 px cap, no paid work [S34] | The cap surprised users [S37] |
| Millumin | Paid; Mac only [S54] | "macOS only — deal-breaker for Windows shops" [S54] |
| disguise | Designer Pro $159/month; X1 $6k per year; GX 2c ~€25k per unit [S61][S62][S63] | "the ecosystem premium buys you nothing on a flat wall" [S60] |
| Camera calibration (VIOSO, Screenberry) | ~$15k–20k for 8 HD projectors [S20] | "Their margin is your opportunity." [S20] |
| Free tools | VPT 8 free (2018 final), MapMap (dormant, restarted 2026), Splash (GPLv3, active) [S34][S68] | MapMap "TL;DR: Don't." [S33]; ofxPiMapper "requires a serious rework" [S66] |

Interpretation: hobbyists and students will pay €0 (watermarks and no-save demos block real use). Working VJs will pay once (€200–800) but resent subscriptions and editions that hold back mapping. Installers do not care about the licence fee if the client pays, but do care about seats, offline activation and spare machines. Clients care about total cost and longevity.

### 2.6 Platform needs

- **Linux:** "Resolume Arena is the only piece of software that prevents me to convert the venue I work in to Linux" [S12]; "knowing that it's just going to keep working, not update and change half its configuration" [S12]. Rack shops want Linux on PC servers with DeckLink cards rather than Macs [S12]. Resolume's 2010 position was that a port "will probably not lead to more sales" [S13].
- **Windows pain:** updates, drivers and bloat [S12]; a Windows update broke monitoring at museum sites [S75].
- **macOS pain:** OS updates break media servers, so users freeze the OS version [S54]; MadMapper 5.x would not launch on macOS 15 because of a camera SDK [S22]; the fullscreen "separate Spaces" setting [S11][S32].
- **Mac-only gaps:** Millumin and VDMX are Mac-only [S54][S119].
- **Raspberry Pi and embedded:** demand exists ("Is there no demand for such software…?" [S64]), but tools are stale or hard to install ("banging my head against a wall" [S65]). Splash runs on Raspberry Pi 5 and Jetson [S68].

### 2.7 Interaction and sensors

- Webcam beats Kinect for many students because it is faster in TouchDesigner and works on Mac [S72][S73][S74].
- The pain points are background removal, multi-person tracking ("only react to one hand at a time" [S44]), lag [S71], and manual chroma-key re-tuning on every run as lighting changes [S73].
- The MediaPipe component is the community default for webcam interaction in TouchDesigner [S44]. A MediaPipe-based install crashed only on the client's machine (bad CPU) [S121]. Hardware headroom and burn-in testing matter.
- "Test with people" is the top lesson: "I didn't have access to human beings beforehand to do a full test run" [S70].

### 2.8 Producers and clients (people who sign off)

- **Reliability stack:** playback servers, software, network and storage fail before projectors do. After a power cut or fire alarm, restarting monitoring software is what brings the show back [S75].
- **"A backup that sits in a flight case is not redundancy."** A spare must be racked, cabled and loaded [S122].
- **Cold-start test:** "Test a cold start with the original programmer absent from the control position." [S77]
- **Staff behaviour:** museum staff unplugged nightly power-cycle timers, which caused crashes [S78].
- **Unattended setup:** start automatically after a power failure, relaunch on crash, open the show on launch [S79].
- **Remote support saves the day:** when a power outage struck a 44-projector show, the team diagnosed it remotely "within hours" [S84].
- **Previsualisation sells:** disguise's 3D stage model, where a rig change "is a remap rather than a re-render", and previs before the truck arrives are its stated differentiators [S60].
- **Vendor longevity:** Lightform customers were "sad when they sunset the devices" [S59]; cloud services ended in August 2022 [S57]. An HN buyer: "Had to keep the unit tethered to the scene." [S56]
- **AI attitudes in client industries:** some agency and broadcast clients ban generative AI in deliverables. One post-production artist reported a "blanket prohibition on using any sort of AI tool" [S105]. Producers will ask what AI touched.

### 2.9 AI agents driving creative tools over MCP

**Praise**
- Blender: "Claude is fire with blender mcp"; in a sample of HN opinions, 11 recommend it, 2 are mixed and 2 criticise it [S115]. A pro user: "Think of it as a very bright intern" that "works very fast but has very little practical experience" [S86].
- TouchDesigner: an agent "rendered a frame, looked at it, and fixed what was off" [S49]. TDPilot "screenshots the render to check its own work" [S47].
- Ableton: the agent organised, renamed and coloured "100+ track songs" with "outstanding" results [S90].
- Resolume's official MCP is positioned for the chores: "Let the AI do the hard yakka for you so you can focus on the fun and creative part" [S14]. Its demo is a composition audit that finds non-DXV clips [S120].

**Complaints**
- Capability: "It 'works' but models can't seem to do anything complicated." [S85]; "It works-ish! But could be a lot better in understanding 3D space." [S87]; "Must be torture for professional to read this thread." [S87]
- Domain knowledge: "Claude really does not understand TouchDesigner." [S45]. Without skills, agents "guess at parameter names and build networks that don't work" [S46].
- Read-back: "Claude could change the set, but it could not read enough back to understand what it had already done." [S91]. Agents cannot hear the audio (no audio path back) [S91].
- State drift: when the agent loses sync, "Claude confidently hallucinates an explanation" [S94].
- Taste: "Randomness is not groove" [S91]; the result is "automates the creative work and leaves you with the tedious work" [S90].
- Reliability: "instructions from Claude Desktop often stopped halfway" [S93]; "I hit Claude's tool limit part way through"; the connection drops [S92]; an open dialog in the app blocks every command [S96]. Resolume itself warns about chat tool limits [S14].
- Context and tool bloat: "47 tools = 141k tokens consumed before you write a single word" [S103]; "Wide-net registries (200+ tools) confuse the model." [S16]; large payloads overflow context and get silently truncated, so output "silently diverges" from the design [S97][S99].
- Security: Blender's official server "will execute LLM generated code … without any guards" [S89]; Unity MCP's localhost endpoint had "zero authentication" [S100]; Unreal: "MCP edits are not always undoable" [S101].
- Artist scepticism: "Making art is the fun part." [S106]; MadMapper's developer, on AI-built calibration: "so far AI can't test real life situations." [S20]

**What developers say works**
- A typed or scripted API with fewer guesses: a node-scripting add-on let Opus build node trees in at least half the time and tokens [S88].
- Every agent change lands on the app's undo stack; a consent panel names the connecting client; localhost only; the editor pans to and flashes what the agent touches [S46].
- Snapshots, rollback, an activity log, and "Zero TD errors alone is not visual proof", so the agent must verify visually [S47].
- Destructive tools gated behind confirmation, a JSONL audit log, a host allowlist, images returned to the model [S15][S16].
- "MCP tool design is UX design. Too few tools means Claude can't express complex operations. Too many means it picks the wrong one." [S95]
- "Work on a copy" and "Big one-shot requests produce big tangled networks" [S48].

---

## 3. Synthesis

### 3.1 Jobs to be done

| When I… | I want to… | So that… |
|---|---|---|
| have one projector and an object or wall for an event next week | get light to sit exactly on the edges without learning a media server | the audience sees "magic", not a rectangle |
| arrive at a venue with a few dark hours | align fast, save the calibration and recover from a bump in under a minute | I make doors and can sleep |
| perform live | trigger and tweak visuals per surface from MIDI or OSC without fear of a freeze | the set flows with the music |
| hand an installation to staff | have it auto-start, self-recover and need zero clicks | nobody calls me at 9 a.m. on opening day |
| pitch or sign off on a concept | preview the piece in a 3D model of the room before buying projectors | the budget and the client are de-risked |
| build an interactive piece | feed sensor or webcam data and generative content into mapped surfaces | the room responds to people |
| automate with an agent | describe the scene and have the agent build, check and undo it in the app | I skip the tedious parts and keep control of the creative choices |

### 3.2 Top frustrations (ranked by frequency × severity across sources)
1. Crashes and freezes during shows, often driver-, display- or capture-related [S7–S11][S21][S43][S51].
2. Alignment is fiddly: wrong handles, keystone conflicts, curved or multi-face surfaces, no antialiasing [S1][S3][S6][S17].
3. Losing alignment after a bump, with no fast recovery [S17][S25][S76].
4. Licence friction: edition gating, demos that cannot save, online activation, resolution caps [S17][S25][S30][S37].
5. Platform lock-in: Mac-only, no Linux, OS updates breaking shows [S12][S22][S54].
6. Steep learning curve for interactive work in TouchDesigner [S40][S44].
7. Abandoned free or open tools [S33][S65][S66].
8. Hand-off and unattended operation done with improvised scripts [S42][S79].
9. Template and export gaps between mapping and content creation [S38].
10. For agents: no read-back, state drift, context bloat, security holes [S45][S91][S94][S100][S103].

### 3.3 Delight moments
- Seeing results immediately: "I was producing visible results in HeavyM while I was still setting up my reference photo in Resolume" [S27].
- Built-in generative content that just works and reacts to sound [S27][S29].
- Camera calibration that turns hours into 15 minutes [S20].
- A maintainer who fixes your bug the same day [S36][S53].
- Closing the laptop and walking away after the show [S62].
- An agent that renders, looks at its own output and fixes it [S49].

### 3.4 Deal-breakers
- Any crash or freeze in the first real gig.
- A watermark or no-save on the output they need tonight.
- Cannot output reliably to the projector (mirrored display, hot-plug, wrong resolution, menu bar over the output).
- No way to bring in their content (video files, Syphon, Spout, NDI) or to control it (MIDI, OSC).
- Mac-only or Windows-only when their rig is the other platform.
- Needs internet or a cloud service to run a show.
- For agents: no undo, arbitrary code execution, no read-back, 100+ noisy tools.

### 3.5 What makes people recommend a tool
- It never crashed on a show, and support answered fast [S53].
- Everyone else knows it, so a project can be handed over anywhere: Resolume "looks the same on every machine on the planet" [S19].
- It is honest about its limits [S69].
- The skills transfer: one critique of HeavyM is that "it teaches you HeavyM, not projection mapping as a craft" [S27].

---

## 4. Personas

Each persona is a composite built from the voices above. Quoted phrases are real (linked), and the bracketed IDs show the evidence behind each persona.

---

### Persona A: Priya Nair, the first-timer with an event deadline

- **Age / background:** 21, final-year interaction design student. Has used Figma and some p5.js, and watched TouchDesigner tutorials, but has never mapped anything.
- **The job:** an interactive projection on a stack of white boxes and a wall for the department open day in 3 weeks. Visitors' movement (seen by a webcam) should change the visuals.
- **Tools today:** TouchDesigner Non-Commercial and YouTube tutorials; a borrowed 3,000-lumen projector; MacBook Air; laptop webcam. Has tried the HeavyM and Resolume demos but cannot save or loses the watermark battle.
- **Budget:** €0 for software and €0–50 for cables and adapters. Will not buy a €219+ licence for a one-off.
- **Environment:** a shared studio for testing (not dark, too small to throw full size), then a hall with 2 hours of set-up on the day, where she is her own technician.
- **Goals:** something that looks impressive; works first time on the day; reacts to people; does not need coding beyond what she already knows.
- **Fears:** it looks different (too small, too dim) on site; the webcam lags; the laptop overheats; a blank screen in front of tutors; running out of time learning node networks.
- **First 10 minutes with Lumencast:** Can I see my projector output immediately? Does a test card show up? Can I drag corners onto the box faces without reading docs? Is there something moving and pretty out of the box? Can I save without paying? Does the 3D room let me rehearse at real scale at home?
- **Phrases she would use** (from similar users): "I'm struggling as beginner to find a way to create an interactive projection" [S44]; "everything seems to be too small" [S70]; "i cant see where to link the two together" [S5].
- **Would abandon Lumencast if:** the output goes to the wrong screen or mirrors and she cannot work out why; webcam input needs plugins or code; the first session crashes; the interface is all jargon (slices, compositions, input maps).
- **Would switch to Lumencast because:** it is free with no watermark and saves projects; it has corner handles and a test card that make sense; built-in patterns give an instant result; the 3D practice room shows what it will look like in the hall; the webcam interaction is a toggle, not a network.
- **Evidence:** [S5][S17][S33][S37][S44][S69][S70][S71][S72][S73][S74][S110][S111]

---

### Persona B: Diego "DMNTR" Ramírez, the working VJ

- **Age / background:** 31. Club and festival VJ for 8 years, freelances for promoters and DJs, and does occasional small mapping jobs (a DJ booth facade, a stack of LED-lookalike boxes).
- **Tools today:** Resolume Arena on a Windows gaming laptop (RTX), APC40 controller, DXV-encoded loops, some TouchDesigner sketches piped in via Spout; HeavyM once for a quick bar gig.
- **Budget:** already owns Arena (€799). Will pay up to ~€300 once for a tool that saves time. Dislikes subscriptions and edition gating ("mapping is Arena-only").
- **Environment:** dark, loud booths; bass shaking USB-C connectors [S10]; 15-minute changeovers with no time to remap [S82]; plugging into house projectors he has never seen; lighting washes that flatten his content [S83].
- **Goals:** visuals that move with the music; fast mapping of 3–6 surfaces at load-in; MIDI and OSC control of everything; never stopping the output.
- **Fears:** a crash mid-set: "the effects list is a live grenade during live right now" [S9]; "Fear my friends, fear." [S8]; the projector not detected after boot [S11]; an update breaking his rig.
- **First 10 minutes:** Plug in the projector after launch: does the output survive? Map a booth front in under 5 minutes. Can he MIDI-learn a pattern's speed and colour? Does it take Spout or NDI from Resolume or TouchDesigner? What is the frame time under load?
- **Phrases:** "pretty big issue with live shows" [S7]; "Getting a bit nervous now as I have an important show" [S11]; on AI: "Making art is the fun part." [S106].
- **Would abandon Lumencast if:** it drops one frame-freeze in a gig; there is no MIDI or OSC mapping; there is no way to bring in his own clips or Spout/NDI streams; the generative patterns look like "three screensavers" [S83].
- **Would switch because:** it is a free, stable mapping layer next to Resolume (as people pair MadMapper with VJ apps [S119]) that handles hot-plug gracefully; per-surface patterns with audio or BPM response; fast recovery after a bump; possibly Linux for a dedicated show box [S12].
- **Product gap flag:** today Lumencast has no video-file, Spout/Syphon or NDI input and no MIDI or OSC mapping. For this persona these are entry requirements, not extras.
- **Evidence:** [S7][S8][S9][S10][S11][S12][S17][S19][S27][S82][S83][S106][S119]

---

### Persona C: Tomasz Kowal, the AV technician and installer on site

- **Age / background:** 42. Freelance AV and video technician for rental houses, corporate events and seasonal facade shows; also commissions permanent installs.
- **Tools today:** Resolume Arena and MadMapper on Windows towers with Quadro cards and DeckLink, projector-side geometry tools (Panasonic Geo Manager), Watchout or disguise when the rider demands it, a laptop as a backup machine, gaffer tape.
- **Budget:** the client pays for licences and rentals; he cares about seats, spare-machine activation and offline licensing rather than sticker price.
- **Environment:** load-in by day, alignment only after dark [S80]; scaffold towers, wind and train vibration [S81]; a client changing content the night before [S80]; often working alone with a radio.
- **Goals:** align multiple projectors quickly; save and back up calibration; correct one projector without touching the others; hand over a system that cold-starts without him.
- **Fears:** software that will not launch hours before doors ("Show starts in 10hrs…" [S21]); fighting projector geometry correction against software warp ("constant push/pull battle" [S6]); a calibration that cannot be recovered after a bump; Windows updates [S75].
- **First 10 minutes:** Can he assign two projectors to two real displays and get borderless fullscreen with exact resolution? Is there a test card per projector? Can he edit from a tablet while walking the room [S40]? Where is the calibration saved, and can he version it? Does it start from a command line on boot?
- **Phrases:** "a really lengthy process when making lots of slices" [S4]; "there are no 'take-backs' in mapped systems" (an installer quoted in [S81]); "A backup that sits in a flight case is not redundancy." [S122].
- **Would abandon Lumencast if:** there is no edge blending or multi-projector overlap handling for jobs that need it; there are jagged edges on warped surfaces [S3]; display configuration is not remembered across reboots; there are no logs to show the client what happened.
- **Would switch because:** the CLI player and socket control slot into auto-start scripts; no activation server; Linux support for rack PCs [S12]; per-projector recovery; the 3D room previews throw and overlap before the truck arrives.
- **Evidence:** [S3][S4][S6][S12][S20][S21][S40][S75][S76][S79][S80][S81][S116][S122]

---

### Persona D: Helen Brandt, the museum or event producer who signs off

- **Age / background:** 48. Head of exhibitions and AV at a mid-size museum; previously an event producer. Does not operate the software but approves budgets, vendors and the final piece.
- **Tools today:** relies on integrators who bring BrightSign, Modulo, Watchout, QLab or Resolume; receives previs renders and test videos; uses email and spreadsheets.
- **Budget:** project budgets of €20k–200k; the software line item is small, but total cost (hardware, support, maintenance contracts, staff time) is scrutinised. Prefers a one-off cost or open source, with paid support available.
- **Environment:** an exhibition that runs 8 hours a day for months; front-of-house staff with no technical training; power cuts and fire-alarm resets [S75]; a board that asks about AI and accessibility.
- **Goals:** a beautiful, reliable piece; no daily technician visits; a clear handover pack; content that can be updated later; confidence the vendor will still exist (or that the software keeps working if it does not).
- **Fears:** a black wall on opening day; the integrator being the only person who can fix it [S40]; vendor shutdown like Lightform [S57]; generative AI in deliverables causing reputational or legal trouble [S105].
- **First 10 minutes** (in a demo, not hands-on): See the piece in a 3D model of her room with virtual projectors. Ask "what happens after a power cut?" and "can my staff start it?" Ask who supports it and what it costs per year. Ask what the AI features send to the cloud.
- **Phrases** (from comparable stakeholders): "who they gonna call?" [S105]; "Test a cold start with the original programmer absent" [S77]; "huh thats kinda neat, is that all it does?" (Lightform demo audience) [S56].
- **Would abandon (reject) Lumencast if:** it needs an internet connection or account to run; there is no documented unattended mode; AI features cannot be fully disabled; there is nobody to contract for support.
- **Would choose Lumencast because:** GPL means no licence expiry or vendor lock-in; auto-start, a kiosk or perform mode and recovery are documented; 3D previs makes approval easy; local-only by default; integrators can offer support contracts around it.
- **Evidence:** [S40][S56][S57][S59][S60][S75][S76][S77][S78][S79][S80][S84][S105]

---

### Persona E: Kenji Watanabe, the creative coder and TouchDesigner power user

- **Age / background:** 35. Technical director at a small experiential studio; builds sensor-driven installations for brands and festivals.
- **Tools today:** TouchDesigner Commercial; Kantan Mapper for quick jobs; CamSchnappr plus 3D models for accurate work; MediaPipe, Orbbec or ZED depth cameras and Leap Motion; OSC everywhere; MadMapper occasionally as the output mapper via Spout; Python; a process watchdog script on every machine [S42].
- **Budget:** pays $600 per TouchDesigner seat and buys hardware freely; values time over licence cost; will contribute code to good open-source tools.
- **Environment:** short on-site calibration windows; projects handed to clients who must never see a node network [S40][S41]; Windows towers; occasional Raspberry Pi or Jetson for small satellite outputs.
- **Goals:** keep generative and interactive logic in TouchDesigner and use a dependable, scriptable mapping and output endpoint; calibrate from a tablet while walking the room; headless operation; no proprietary formats.
- **Fears:** Kantan-style bugs during set-up ("super frustrating" [S36]); the 1280 cap on cheap machines [S37]; perform-mode freezes [S43]; tools that cannot be automated or scripted; closed codecs (DXV is "proprietary" [S19]).
- **First 10 minutes:** Read the socket and CLI protocol. Can he send a texture in (Spout, Syphon or NDI) and map it? Can he set surface points over OSC or the socket from his sensor logic? Does the player run headless and restart cleanly? Is the project file human-readable (diffable)?
- **Phrases:** "it's very much a development environment" [S40]; "KantanMapper can be seen as a bit quick and dirty" [S38]; "you'll never be able to teach someone else to do it without you" [S40].
- **Would abandon Lumencast if:** there is no texture-sharing input; the protocol is undocumented or unstable; it fights for the GPU or display with TouchDesigner [S43]; the project format is opaque.
- **Would switch because:** a robust mapping and output player that TouchDesigner drives over a local socket; the CLI for auto-start; a 3D room for virtual projectors (CamSchnappr-like) without building it himself; a GPL, Rust, cross-platform build that could run on Linux boxes; camera-assisted calibration on the roadmap would be "straight up magic" [S20].
- **Evidence:** [S19][S20][S35][S36][S37][S38][S39][S40][S41][S42][S43][S44][S68]

---

### Persona F: Alex Rivera, the developer who drives tools with AI agents

- **Age / background:** 29. Software developer by day; makes generative visuals and small installations as a hobby; daily user of Claude Code or Cursor.
- **Tools today:** Blender MCP, TDMCP or TDPilot for TouchDesigner, the Resolume MCP (official and community), Ableton MCP experiments, Figma MCP at work; runs agents from a terminal.
- **Budget:** pays for model usage and is token-conscious. Software must be free or cheap; strongly prefers open source so the MCP surface can be extended.
- **Environment:** a home studio with one projector and a test wall; sometimes helps friends at gigs; security-aware because of work.
- **Goals:** say "map these three boxes and give each a slow plasma in brand colours", watch it happen, check it visually, undo if wrong; script repeatable set-ups; let the agent do the setup chores while he makes the creative calls.
- **Fears:** an agent hallucinating state ("confidently hallucinates an explanation" [S94]); runaway token use ("47 tools = 141k tokens" [S103]); arbitrary code execution and unauthenticated localhost ports [S89][S100]; changes that cannot be undone [S101].
- **First 10 minutes:** One-command MCP install. Ask "What project am I connected to?" (as TDMCP's quickstart does [S46]). Create a surface, set its corners, assign a pattern, then ask for a screenshot of the projector output and the 3D room. Press Ctrl+Z in the app to see whether the agent's change undoes. Count the tools and tokens.
- **Phrases:** "It works-ish!" [S87]; "It's not a magic genie." [S86]; "Think of it as a very bright intern" [S86]; "MCP tool design is UX design." [S95].
- **Would abandon Lumencast if:** the MCP exposes 100+ overlapping tools; there is no read-back of surfaces and outputs; there are no images; agent edits bypass the undo history; any tool runs arbitrary code; it needs a cloud account.
- **Would switch because:** it is the only mapper whose agent interface covers mapping itself (Resolume's official MCP cannot create or modify output slices [S14]); there is a small, typed tool set with read-back and screenshot verification; edits are undoable, with a consent prompt and localhost by default; the text console and socket are the same commands the agent uses, so humans and agents share one model.
- **Evidence:** [S14][S15][S16][S45][S46][S47][S48][S49][S85][S86][S87][S88][S89][S90][S91][S94][S95][S100][S101][S103][S104]

---

## 5. Competitor "love / hate" tables

### Resolume Arena / Avenue
| People love | People hate |
|---|---|
| The industry standard; "looks the same on every machine on the planet" [S19] | Mapping, blending and DMX are Arena-only at €799 [S17][S19] |
| Advanced Output is clever and flexible for LED and multi-screen work [S18] | Perspective versus linear warp confusion; "fiddly" on curved surfaces [S1][S17] |
| An active, helpful community and devs on the forum [S1–S11][S18] | Jagged, non-antialiased warped edges [S3] |
| Ableton Link and SMPTE sync; an official MCP for composition chores [S14][S18] | Crashes with capture devices, drivers or effects during shows [S7][S8][S9] |
| | No Linux, despite years of requests [S12]; the official MCP cannot touch mapping [S14] |

### MadMapper
| People love | People hate |
|---|---|
| "The MadMapper team crushes it at the UI/UX" [S20] | No multi-projector camera calibration; users must buy $15k+ tools [S20] |
| Precision mapping, LED, DMX and laser; timeline in v6 [S27][S114] | €399 and the demo cannot save; DMX blackouts [S25] |
| Space Scanner (single camera and projector) [S114] | Startup crashes after OS or driver changes; "--URGENT" posts [S21][S22] |
| | Spending on "MadAI" credits when users can get GLSL from any LLM [S20]; the "UI can be confusing" for beginners [S26] |

### HeavyM
| People love | People hate |
|---|---|
| Fastest to first result; draw on the real surface [S27] | "it teaches you HeavyM, not projection mapping as a craft" [S27] |
| A big built-in effects library and automatic audio reactivity [S27][S29] | Tiered outputs (Live is 1 output; blending is Pro) [S34] |
| "excellent" and easy OSC mapping (a MapMap refugee) [S33] | Online account activation, a 90-day offline limit, licence-server issues [S30][S31] |
| | Long lists of crash fixes around display plug and unplug and startup [S32] |

### TouchDesigner (with Kantan Mapper and CamSchnappr)
| People love | People hate |
|---|---|
| Can do anything; the default for sensors and interactivity [S34][S44] | Steep learning curve; "give yourself at least twice the time" [S40] |
| A sharing community and maintainers who fix bugs fast [S36][S40] | Kantan bugs: unclosable freeforms, vanishing masks [S35][S36][S39] |
| CamSchnappr plus a 3D model for accurate mapping [S38] | The Non-Commercial 1280 px cap [S37]; perform-mode or GUI freezes [S43] |
| An official MCP (TDMCP) with undo and consent [S46] | "Claude really does not understand TouchDesigner" without skills [S45] |

### Millumin
| People love | People hate |
|---|---|
| Timelines plus mapping, "the closest thing to a real-time After Effects" [S55] | Mac only, a "deal-breaker for Windows shops" [S54] |
| Stability and fast support from the developer [S53] | Crashes and corrupted show files reported in tech [S50][S51] |
| Strong value against disguise [S54] | macOS updates break shows; users freeze the OS [S54] |

### disguise (Designer)
| People love | People hate |
|---|---|
| The 3D stage model and previs; a rig change is a remap, not a re-render [S60] | Cost: a ~€25k server unit, $6k per year for X1, a quoted price for hardware [S61][S62][S63] |
| The rider standard on big tours; deep crew pool [S60] | "Overkill" for flat walls and small jobs [S60] |
| X1 on a laptop: "shut my laptop after the show… and just walk away" [S62] | Windows-only and hardware-tied [S61] |

### VPT 8
| People love | People hate |
|---|---|
| "deep for a free tool": layers, mesh warp, masks, cue list, OSC, MIDI, Syphon and Spout [S34][S67] | The final release was in 2018; only an Apple Silicon beta; "test it on your machine well before a show" [S34][S67] |

### MapMap
| People love | People hate |
|---|---|
| Open source and a simple interface [S67] | "TL;DR: Don't." It broke across Ubuntu upgrades and the webcam stopped working [S33] |
| Development restarted in 2026 [S34] | Developers said they could no longer maintain it [S67] |

### LPMT and ofxPiMapper (Raspberry Pi)
| People love | People hate |
|---|---|
| ofxPiMapper runs on cheap Raspberry Pi hardware, with a source-available addon [S66] | The image works only up to an older Pi 3B+ chip; "requires a serious rework" [S66]; installing it felt like "banging my head against a wall" [S65] |
| LPMT: no recent user voices found; treat it as dormant | |

### Lightform (defunct)
| People loved | People hated |
|---|---|
| All-in-one scan plus generative content; students still use it [S59] | "huh thats kinda neat, is that all it does?"; no real-time tracking [S56] |
| | "Had to keep the unit tethered to the scene."; cloud services shut down; LF2 fire-risk firmware recall [S56][S57][S58] |

### Phone apps (Lazy Lighting, SurfaBeam and similar)
| People love | People hate |
|---|---|
| Align while standing at the surface; minutes to a first result [S69][S83] | One output; no blending, DMX, Syphon, Spout or 3D (admitted by the vendors) [S34][S69] |
| Lazy Lighting has 4.6★ from 444 US App Store ratings (vendor-reported) [S34] | Watermark and no saving on free plans [S34] |

### Splash (open source, worth watching)
| People love | People hate |
|---|---|
| GPLv3, semi-automatic multi-projector calibration from a 3D model, Linux and Raspberry Pi 5 [S68] | An interface that "repelled" at least one MapMap refugee [S33] |

---

## 6. Implications for Lumencast (evidence to feature)

| Evidence | Implication |
|---|---|
| Alignment is the hard part; wrong-handle mistakes [S17][S69] | Keep the coloured corner handles; make perspective the only default; add a per-projector test card and a "keystone off, native resolution, extended display" setup check |
| Mirrored display and hot-plug crashes [S11][S17][S32] | Detect mirrored or cloned displays, survive display plug and unplug, and reconnect outputs automatically by display identity |
| Jagged edges [S3] | Antialias warped surface edges (multisampling or analytic edge AA) from day one |
| Bump recovery and weekly re-warp [S25][S76][S116] | Versioned calibration snapshots per projector; "nudge all surfaces of projector N" offset; fast undo |
| Late content and template needs [S38][S80] | Export a surface-layout template (PNG or SVG per projector) for animators |
| Built-in patterns delight but can look like screensavers [S27][S83][S110] | Keep the patterns, add audio and BPM response and palette coherence across surfaces |
| Professionals need their own content and control [S19][S119] | Roadmap: video files, Spout/Syphon/NDI in, MIDI and OSC mapping |
| Unattended installs [S42][S77][S79] | Document CLI-player auto-start, a crash relaunch watchdog, kiosk or perform lock, and a show-on-launch option |
| Linux demand [S12][S64] | Treat Linux as first-class, including a headless player for small boards |
| Licence friction [S25][S30][S37] | Lead with "no watermark, no activation, no resolution cap, works offline" |
| Webcam over Kinect [S72][S73] | Webcam interaction must work on Mac and Windows with auto background handling, and show the latency |
| Agents need read-back, vision, undo, safety [S46][S47][S91][S100] | MCP: a small typed tool set (list, inspect, create and edit surface, set pattern, assign output, screenshot of output and 3D room); all edits through the same undo history as the console; localhost plus a consent prompt; no code execution; destructive actions confirmed; an audit log |
| Resolume's MCP cannot do mapping [S14] | Position the Lumencast MCP as "the mapping layer agents can actually drive" |
| AI scepticism in clients and artists [S105][S106] | Make all AI features opt-in, clearly labelled and fully disable-able; the BYO key must never be needed to run a show |

---

## 7. Gaps in this research
- No direct Reddit, YouTube-comment, G2 or Capterra text (blocked). A manual read of r/projectionmapping and r/vjing would strengthen personas A and B.
- Few direct voices from producers or clients. Their persona leans on installers and engineers describing client needs. Interviewing two or three museum AV leads would validate persona D.
- No usage data on how often VJs actually map versus mix. Validate persona B's mapping share with a short survey.

---

## 8. Sources

- S1 Resolume forum, "Perspective warp": https://resolume.com/forum/viewtopic.php?t=17267
- S2 Resolume forum, "3 projector project setup & mapping questions": https://resolume.com/forum/viewtopic.php?t=13732
- S3 Resolume forum, "Jagged Lines with Output Slices": https://resolume.com/forum/viewtopic.php?t=24523
- S4 Resolume forum, "Projector Warping / Stacking Help": https://resolume.com/forum/viewtopic.php?t=18113
- S5 Resolume forum, "mapping" (new user): https://resolume.com/forum/viewtopic.php?t=20883
- S6 Resolume forum, "Multi Projection on a non-flat surface": https://resolume.com/forum/viewtopic.php?t=26671
- S7 Resolume forum, "Freeze Crash, Arena 7.22.3 and Alley": https://resolume.com/forum/viewtopic.php?t=28026
- S8 Resolume forum, "Arena 7.21.3 Crashes on MacBook Pro M4 Pro": https://www.resolume.com/forum/viewtopic.php?t=26947
- S9 Resolume forum, "Arena crashes opening some effects": https://www.resolume.com/forum/viewtopic.php?t=31788
- S10 Resolume forum, "Midi dropping / Arena crashing": https://resolume.com/forum/viewtopic.php?t=28046
- S11 Resolume forum, "Avenue 6 crashes when output to fullscreen display 2": https://resolume.com/forum/viewtopic.php?t=16160
- S12 Resolume forum, "Linux support": https://www.resolume.com/forum/viewtopic.php?t=24807
- S13 Resolume forum, "Multiplatform Resolume": https://resolume.com/forum/viewtopic.php?t=6928
- S14 Resolume support, "MCP Servers": https://resolume.com/support/en/mcp-servers
- S15 drohi-r/resolume-mcp (GitHub): https://github.com/drohi-r/resolume-mcp
- S16 mackatwentytsuru/resolume-mcp-server (GitHub): https://github.com/mackatwentytsuru/resolume-mcp-server
- S17 VJ Academy, "Projection Mapping for Beginners in Resolume": https://vjacademy.info/learn/projection-mapping-guide
- S18 Production Partner, "Resolume Arena im Test": https://www.production-partner.de/test/resolume-arena-im-test/
- S19 LIME ART GROUP, "The Mega List of VJ Software": https://limeartgroup.com/the-mega-list-of-vj-software-and-tools/
- S20 garageCube forum, "When Camera Based Calibration for MadMapper": https://forum.garagecube.com/viewtopic.php?t=36342
- S21 garageCube forum, "Madmapper 6.9 Crashing on startup --URGENT": https://forum.garagecube.com/viewtopic.php?t=36409
- S22 garageCube forum, "MadMapper 5.5.6 not launching on macOS 15.2": https://forum.garagecube.com/viewtopic.php?t=36251
- S23 garageCube forum, "MadMapper 6.0.2 Released": https://forum.garagecube.com/viewtopic.php?t=36381
- S24 garageCube forum, "MadMapper Crashing When File is Opened Directly": https://forum.garagecube.com/viewtopic.php?t=36240
- S25 Freedom251, MadMapper pricing and limits (aggregates Reddit and other reviews): https://freedom251.com/apps/madmapper/
- S26 Showtech Productions, "7 Best Video Mapping Software Programs": https://www.showtechproductions.com/best-video-mapping-software-programs/
- S27 VJ Union / Studio Z, "MadMapper vs HeavyM vs Resolume" (ambassador; biased): https://vjun.io/zsabbir/madmapper-vs-heavym-vs-resolume-27ih
- S28 Projectile Objects, "Best Projection Mapping Softwares": https://projectileobjects.com/2015/04/14/best-projection-mapping-softwares/
- S29 Trustpilot, heavym.net reviews: https://www.trustpilot.com/review/heavym.net
- S30 HeavyM Help, "I can't register my license": https://help.heavym.net/hc/en-us/articles/360015317520-I-can-t-register-my-license-in-HeavyM
- S31 HeavyM Help, "System requirements": https://help.heavym.net/hc/en-us/articles/360021446959-System-requirements
- S32 HeavyM 2.16 release notes: https://www.heavym.net/heavym-2-16-update/
- S33 crumpled.com, "Trying out MapMap in 2023": https://crumpled.com/2023/03/10/trying-out-the-projection-mapping-software-mapmap-in-2023/
- S34 Lazy Lighting, "Best Projection Mapping Software (2026)" (vendor; used for prices and limits): https://lazylighting.com/blog/best-projection-mapping-software-pc-mac
- S35 TouchDesigner forum, "Kantan Mapper issues and proposals": https://forum.derivative.ca/t/kantan-mapper-issues-and-proposals/218454
- S36 TouchDesigner forum, "Kantan Mapper Free Form Shape Bug": https://forum.derivative.ca/t/kantan-mapper-free-form-shape-bug/555822
- S37 TouchDesigner forum, "bad image quality with Kantan Mapper": https://forum.derivative.ca/t/bad-image-quality-with-kantan-mapper/8594
- S38 TouchDesigner forum, "How are premade visuals for projection mapping made…": https://forum.derivative.ca/t/how-are-premade-visuals-for-projection-mapping-made-that-interact-with-the-masked-out-sections/701964
- S39 TouchDesigner forum, "Kantan Mapper errors": https://forum.derivative.ca/t/kantan-mapper-errors/184911
- S40 TouchDesigner forum, "Complex Mapping Setup - can TouchDesigner do it?": https://forum.derivative.ca/t/complex-mapping-setup-can-touchdesigner-do-it/8363
- S41 TouchDesigner forum, "Do you really use Perform Mode?": https://forum.derivative.ca/t/do-you-really-use-perform-mode/271810
- S42 TouchDesigner forum, "Default Perform Mode": https://forum.derivative.ca/t/default-perform-mode/11773
- S43 TouchDesigner forum, "TouchDesigner Crashing when Resolume is selected": https://forum.derivative.ca/t/touchdesinger-crashing-when-resolume-is-selected-as-main-application/642468
- S44 TouchDesigner forum, "School Project: Interactive Motion Tracking Projection": https://forum.derivative.ca/t/school-project-interactive-motion-tracking-projection/522972
- S45 TouchDesigner forum, "I created a TouchDesigner MCP Server": https://forum.derivative.ca/t/i-created-a-touchdesigner-mcp-server/747858
- S46 TouchDesigner/TDMCP (GitHub): https://github.com/touchdesigner/tdmcp
- S47 dreamrec/TDPilot (GitHub): https://github.com/dreamrec/TDPilot/
- S48 Lateral Moves, "AI Is Rewriting Creative Coding": https://lateralmoves.net/ai-generative-art-creative-coding-touchdesigner/
- S49 createmotion.io, Pavhori TouchDesigner MCP post: https://createmotion.io/motions/x-2121728738261860852/
- S50 Millumin forum, "Corrupted Show File": https://forum.millumin.com/discussion/2508/corrupted-show-file
- S51 Millumin forum, "Layers and Comps and Boards oh my!!": https://forum.millumin.com/discussion/45/layers-and-comps-and-boards-oh-my
- S52 Millumin forum, "Audio routing issues": https://forum.millumin.com/discussion/1723/audio-routing-issues
- S53 Medium, "Millumin — Swiss-Army Knife of Media Servers": https://medium.com/@jnportfolio/millumin-swiss-army-knife-of-media-servers-f9d9cfcacfbb
- S54 FreelanceAudioVisual, "Millumin 5 review": https://freelanceaudiovisual.com/resources/software/millumin-5-review
- S55 skynoise.net, "Millumin Review": https://www.skynoise.net/2014/07/02/millumin-review/
- S56 Hacker News, "Lightform's Sunset": https://news.ycombinator.com/item?id=30248174
- S57 Lightform, "Close of Business & End of Support": https://lightform.com/blog/close-of-business
- S58 Lowpass, "Amazon is building an XR projector": https://www.lowpass.cc/p/amazon-projection-mapping-xr-devices-event
- S59 LinkedIn comments on Lightform/Amazon: https://www.linkedin.com/posts/thomasemrich_lightform-announces-project-lfx-steerable-activity-7110697035418267648-RLjN
- S60 Cooltech media server guide, disguise: https://coolaboolatech.com/mediaserver/manufacturers/disguise/
- S61 Vibresia, "WATCHOUT vs disguise (2026)": https://vibresia.com/comparison/watchout-vs-disguise
- S62 BroadcastPro ME, "Disguise launches portable Designer software X1": https://www.broadcastprome.com/products/disguise-launches-portable-designer-software-x1/
- S63 Digital Warrior Academy, "Disguise GX 2c": https://digitalwarrior.academy/2026/05/26/disguise-gx2c-spotlight/
- S64 Raspberry Pi forums, "Projection Mapping" (2024): https://forums.raspberrypi.com/viewtopic.php?t=370140
- S65 Raspberry Pi forums, "Projection mapping software advice/issues" (2019): https://forums.raspberrypi.com/viewtopic.php?t=240141
- S66 ofxPiMapper issue #173: https://github.com/kr15h/ofxPiMapper/issues/173
- S67 4mapper, "Free Projection Mapping Software for Windows" (vendor): https://4mapper.com/blog/post/free-projection-mapping-software-windows
- S68 Splash videomapping engine: https://splashmapper.xyz/en/
- S69 SurfaBeam on Product Hunt (via hunted.space): https://hunted.space/product/surfabeam
- S70 Clemence Debaig, "Setting up interactive installations, learnings from my first exhibitions": https://medium.com/@demzou.art/setting-up-interactive-installations-learnings-from-my-first-exhibitions-research-theory-888442f802da
- S71 Suvina Wahane, "A Mysterious Box that Comes Alive with Your Movement": https://medium.com/@swahane_82517/final-project-interactive-art-installation-c336ff7cf4d5
- S72 Julio Antunes, "Particle Portrait": https://julioantunes.com/Projetos/AbstractPortfolio.html
- S73 "Project Self" (MFA blog): http://immersedmind.blogspot.com/2018/05/project-self-understanding-immersion.html
- S74 Joshua Okoro, "Enter the Projection": https://joshokoro.com/enter-the-projection/
- S75 Baptiste Jazé, "Projector maintenance" (Culturespaces incident log): https://www.baptistejaze.com/en/projector-calibration/projector-maintenance
- S76 Baptiste Jazé, "Multi projector setup": https://www.baptistejaze.com/en/projector-calibration/multi-projector-setup
- S77 PKnight, "Standalone Museum & Exhibition Lighting Playback": https://www.pknightpro.com/blogs/my-blogs/standalone-lighting-playback-museums-exhibitions
- S78 ACM C&C '26, "Supporting the Long Now": https://dl.acm.org/doi/full/10.1145/3803784.3807566
- S79 The Voxel, "Make QLab Unstoppable": https://voxel.org/technical/notes/lab/make-qlab-unstoppable
- S80 AKS, "A show-week schedule for projection mapping": https://aks-creative-agency.vercel.app/blog/show-week-schedule-for-projection-mapping
- S81 Commercial Integrator, "Installation Tips for Projection Mapping Systems": https://www.commercialintegrator.com/news/installation-tips-for-projection-mapping-systems/90877/
- S82 TSE Entertainment, "Projection Mapping: Big Visuals, Small Stages": https://tseentertainment.com/bringing-big-visuals-to-small-stages-projection-mapping/
- S83 EasyMapper, "Projection mapping for DJs and small venues" (vendor): https://easy-mapper.xyz/articles/projection-mapping-small-venue-gig
- S84 AV Magazine, "Hive serves the pharaoh Tutankhamun": https://www.avinteractive.com/territories-news/uki/hive-serves-the-pharaoh-tutankhamun-in-immersive-glory-06-05-2025/
- S85 Hacker News, blender-mcp "not very good": https://news.ycombinator.com/item?id=44572949
- S86 Hacker News, Claude driving Blender (commieneko): https://news.ycombinator.com/item?id=50443618
- S87 Hacker News, "There is already a Blender MCP. It works-ish!": https://news.ycombinator.com/item?id=47936855
- S88 Hacker News, "Show HN: A Blender addon that makes Claude twice as efficient at using nodes": https://news.ycombinator.com/item?id=50236380
- S89 Blender Lab, "MCP Server": https://www.blender.org/lab/mcp-server/
- S90 Hacker News, "Experiments with Ableton-MCP": https://news.ycombinator.com/item?id=46428922
- S91 James Dishman, "Claude, Ableton MCP, and Timing Grammar": https://nomadjames.com/lab/ableton-mcp-timing-grammar/
- S92 Chris Chinchilla, "Controlling Ableton Live with AI": https://chrischinchilla.com/blog/2026/ableton-live-ai/
- S93 Zenn, "Trying out AbletonMCP": https://zenn.dev/ryok/articles/ableton-mcp-intro?locale=en
- S94 Starlog, "Teaching Claude to DJ": https://starlog.is/articles/ai-agents/mcpblender-ableton-mcp
- S95 Wolfie, "Teaching Claude to Play the Keys": https://wolfie.gg/case-study/ableton-mcp
- S96 ReviewRamble, "Ableton Live MCP server review": https://www.reviewramble.com/mcp-tools/ableton-live-mcp
- S97 GLips/Figma-Context-MCP issue #142: https://github.com/GLips/Figma-Context-MCP/issues/142
- S98 GLips/Figma-Context-MCP issue #117: https://github.com/GLips/Figma-Context-MCP/issues/117
- S99 anomalyco/opencode issue #35661 (Figma MCP truncation): https://github.com/anomalyco/opencode/issues/35661
- S100 Unity Discussions, "not doing enough risk assessment with using a MCP?": https://discussions.unity.com/t/is-it-just-me-or-are-developers-not-doing-enough-risk-assessment-with-using-a-mcp/1716306
- S101 Greenlit Books, "Is Epic's Unreal MCP plugin safe…": https://greenlitbooks.com/field-notes/is-epic-unreal-mcp-safe
- S102 Hacker News, "What if you don't need MCP at all?": https://news.ycombinator.com/item?id=45947444
- S103 Hacker News, "Open Source and Local Code Mode MCP in Deno Sandboxes": https://news.ycombinator.com/item?id=45917182
- S104 OWASP, "MCP Security Cheat Sheet": https://cheatsheetseries.owasp.org/cheatsheets/MCP_Security_Cheat_Sheet.html
- S105 Logik forum, "Evolution of AI Video Editing: Implications for Flame Artists": https://forum.logik.tv/t/evolution-of-ai-video-editing-implications-for-flame-artists/10465
- S106 VI-Control, "AI: An Opportunity for Us Too?": https://vi-control.net/community/threads/ai-an-opportunity-for-us-too-turning-the-tables.164030/
- S107 YourEventKit, "Resolume Review": https://youreventkit.com/tools/resolume/
- S109 4mapper, "How to Do Projection Mapping" (vendor): https://4mapper.com/blog/post/how-to-do-projection-mapping
- S110 Mapplight, "Projection Mapping for Beginners": https://mapplight.com/projection-mapping-for-beginners
- S111 Lazy Lighting, "How to Do Projection Mapping" (vendor): https://lazylighting.com/blog/how-to-do-projection-mapping
- S113 Blue Room forum, "QLab vs. Millumin": https://www.blue-room.org.uk/topic/59629-looking-for-comments-qlab-vs-millumin/
- S114 iTechGuides, "MadMapper Review (2026)": https://www.itechguides.com/products/madmapper/
- S115 HackerApproved, "Blender MCP: what 15 Hacker News commenters say": https://hackerapproved.com/p/blender-mcp/
- S116 BeamMapper, "Rescan and realign after a bump" (vendor): https://beammapper.com/learn/rescan-and-realign.html
- S117 YourEventKit, "Millumin Review": https://youreventkit.com/tools/millumin/
- S119 DjMirror, "Resolume vs VDMX vs MadMapper vs TouchDesigner (2026)" (vendor): https://djmirror.com/resolume-vs-vdmx-vs-madmapper-vs-touchdesigner/
- S120 Resolume, "Resolume Arena Tutorial - MCP Server" (YouTube): https://www.youtube.com/watch?v=tTNDtI5N_9g
- S121 TouchDesigner forum, "SOLVED: Random Crashes - Machine Specific": https://forum.derivative.ca/t/solved-random-crashes-machine-specific/657455
- S122 Baptiste Jazé, "Media Server Comparison" (redundancy notes): https://www.baptistejaze.com/en/tools/quiz-mediaserver
