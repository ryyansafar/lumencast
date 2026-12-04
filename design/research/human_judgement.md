# How Humans Judge Software: Evidence Base and Persona Simulation Protocol

Purpose: the foundation that Lumencast persona agents use when they review Lumencast and competing tools (Resolume Arena, MadMapper, HeavyM, TouchDesigner, Millumin, disguise). It summarises what research says about how real people perceive, evaluate, remember and talk about software, especially creative and professional tools. It then turns that into a protocol that makes simulated reviewers behave more like humans and less like polite language models.

How to read the evidence tags:

- **[strong]**: peer-reviewed and replicated, or a large body of consistent work.
- **[moderate]**: peer-reviewed but a single study, small samples, or contested limits.
- **[practitioner]**: well-known industry research (NN/g, MeasuringU, HBR and similar). Useful, but not peer-reviewed.
- **[inference]**: our own reasoning applied to projection mapping. Treat it as a hypothesis.

---

## 0. The ten findings that matter most

1. People judge visual appeal within about 50 ms, and that judgement leaks into later ratings of usability and trust. Polish buys forgiveness for small problems, never for large ones (Lindgaard et al., 2006; Tractinsky et al., 2000; Moran/NN/g, 2017).
2. Visually simple, conventional ("prototypical") layouts win the first impression. Novelty in layout costs appeal before anyone has used it (Tuch et al., 2012).
3. Working memory holds about 4 chunks, not 7. Beginners in pro tools are overwhelmed by the number of simultaneously visible unfamiliar controls, not by the number of features (Cowan, 2001; Sweller, 1988).
4. People do not read manuals or tutorials. They start doing real work right away and apply habits from tools they already know, even when those habits are wrong (Carroll & Rosson, 1987; NN/g mobile tutorials study).
5. Before use, people prefer more features. After use, the same people are less satisfied with feature-heavy products ("feature fatigue"). Reviews written before and after hands-on use therefore differ systematically (Thompson, Hamilton & Rust, 2005).
6. Switching costs are psychological as well as practical. Users overvalue the tool they already have by roughly 3x, so a new tool must be clearly better, not just slightly better (Gourville, 2006; Samuelson & Zeckhauser, 1988).
7. Memory of an experience is dominated by its worst or best moment and by how it ended, not by its average (Kahneman et al., 1993). One crash during a show outweighs an hour of smooth editing.
8. In creative tools, what matters is safe exploration (undo, variations, non-destructive edits), immediate feedback, and a low floor with a high ceiling (Shneiderman, 2007; Resnick et al., 2005; Cherry & Latulipe, 2014).
9. What people say differs from what they do. Interviewees favour the artifact they believe belongs to the researcher, by up to 5x, even when it is worse (Dell et al., 2012). Honest critique comes from watching behaviour and asking about specific past incidents.
10. LLM personas are systematically too agreeable, too homogeneous, too average and caricatured (Sharma et al., 2023; Bisbee et al., 2024; Wang et al., 2025; Cheng et al., 2023). Grounding in real data, hiding authorship, enforcing constraints and asking for concrete failure moments reduce these problems but do not remove them (Park et al., 2024).

---

## 1. First impressions: speed, aesthetics, trust

**Evidence**

- **50 ms judgements.** Ratings of web page visual appeal after a 50 ms exposure correlated highly with ratings after 500 ms and after longer viewing. Designers have roughly 50 ms to make a first impression. [moderate: small samples, widely replicated paradigm] (Lindgaard, Fernandes, Dudek & Brown, 2006, https://doi.org/10.1080/01449290500330448)
- **Complexity and prototypicality.** Low visual complexity combined with high prototypicality (looking like what people expect that category of product to look like) produced the highest appeal. Effects appeared at exposures as short as 17 ms. [strong] (Tuch, Presslaber, Stöcklin, Opwis & Bargas-Avila, 2012, https://research.google/pubs/pub38315/ ; Google Research blog summary: https://research.google/blog/users-love-simple-and-familiar-designs-why-websites-need-to-make-a-great-first-impression/)
- **"What is beautiful is usable."** In an ATM simulation, perceived aesthetics correlated strongly with perceived usability, both before and after use. After use, aesthetics still predicted perceived usability, while the system's actual usability did not. [strong] (Tractinsky, Katz & Ikar, 2000, https://doi.org/10.1016/S0953-5438(00)00031-X), extending Kurosu & Kashimura (1995, https://doi.org/10.1145/223355.223680).
- **Aesthetics changes performance too.** Teenagers using a better-looking but functionally identical phone simulation rated it more usable and completed tasks faster. [moderate] (Sonderegger & Sauer, 2010, https://pubmed.ncbi.nlm.nih.gov/19892317/)
- **Limits of the halo.** Beauty is mostly tied to hedonic quality. Judgements of "goodness" depend more on experience of use, and people infer usability from beauty mainly when they lack other information. [strong] (Hassenzahl, 2004, https://doi.org/10.1207/s15327051hci1904_2 ; Hassenzahl & Monk, 2010, https://doi.org/10.1080/07370024.2010.500139)
- **Aesthetic-usability effect (practitioner framing).** Attractive design makes users more tolerant of minor problems and can hide usability problems in testing. It does not excuse major ones. [practitioner] (Moran, NN/g, https://www.nngroup.com/articles/aesthetic-usability-effect/)
- **Trust follows looks.** In a study of 2,684 people judging site credibility, "design look" was the most frequently mentioned factor (about 46% of comments). [moderate] (Fogg et al., 2003, https://doi.org/10.1145/997078.997097)

**Implications for reviewers and for Lumencast**

- A persona's 10-second impression must be recorded before any task, and kept separate from the later task-based judgement, because the first one biases the second.
- For desktop pro tools, "prototypical" means a dark theme, a central canvas or viewport, panels left and right, and a timeline or clip grid. Lumencast's simple mode should look familiar in that category before it looks clever. [inference]
- Signs of an unfinished app (default egui widgets, misaligned spacing, placeholder labels, missing icons) are read within seconds as "hobby project, might crash at a gig." For tools used in live shows, trust is the gating judgement. [inference, consistent with Fogg 2003]

---

## 2. Cognitive load, attention and working memory

**Evidence**

- **Cognitive load theory.** Working memory is the bottleneck in learning. Extraneous load, caused by poor presentation, competes with intrinsic load, the inherent difficulty of the task. Reducing extraneous load frees capacity for learning. [strong] (Sweller, 1988, https://doi.org/10.1207/s15516709cog1202_4 ; Sweller, van Merriënboer & Paas, 1998, https://doi.org/10.1023/A:1022193728205)
- **Capacity limits.** Miller's "seven plus or minus two" is the popular figure (Miller, 1956, https://doi.org/10.1037/h0043158). Better estimates of working memory capacity are about 4 chunks (Cowan, 2001, https://doi.org/10.1017/S0140525X01003922). [strong]
- **Hick-Hyman law.** Decision time grows with the logarithm of the number of equally likely choices (Hick, 1952, https://doi.org/10.1080/17470215208416600). The caveat matters: novices facing an unfamiliar menu do a roughly linear visual search. Only experts with learned locations get the logarithmic decision cost (Cockburn, Gutwin & Greenberg, 2007, https://doi.org/10.1145/1240624.1240723). [strong] This means long panels hurt beginners much more than experts.
- **Fitts's law.** Pointing time grows with distance and shrinks with target size (Fitts, 1954, https://doi.org/10.1037/h0055392). [strong] Small corner-pin handles, tiny vertex dots and thin bezier tangents are slow and error-prone to grab, especially on a laptop trackpad at a dark venue.
- **Gestalt grouping.** People perceive elements that are close together, enclosed, aligned or similar as related. Layout communicates structure before any label is read. [strong, classic] (NN/g overview: https://www.nngroup.com/articles/gestalt-proximity/)
- **People scan, they do not read.** Users scan interfaces and text for anchors such as headings, bold words and icons. [practitioner] (Nielsen, NN/g, https://www.nngroup.com/articles/how-users-read-on-the-web/)
- **Response time limits.** About 0.1 s feels instantaneous, about 1 s keeps the train of thought, and about 10 s loses attention (Nielsen, https://www.nngroup.com/articles/response-times-3-important-limits/, after Card, Robertson & Mackinlay, 1991). For direct-touch dragging, people notice lag far below 100 ms, in the order of a few milliseconds (Ng et al., 2012, https://doi.org/10.1145/2380116.2380174). [strong/moderate] Dragging a corner and seeing the warp update late feels broken.

**What overwhelms beginners in pro tools** [synthesis of the above plus inference]

- Too many unfamiliar controls visible at once, especially when they have equal visual weight. The problem is the lack of hierarchy, not the feature count.
- Jargon labels: "keystone", "mesh warp", "edge blend", "output mapping", "slice", "layer vs clip vs deck". Each unknown term costs a chunk of working memory.
- Several coordinate systems at once (input texture, output surface, projector, 3D room) without a clear signal of which one you are editing.
- Modes without visible state, for example a selection mode versus a point-edit mode, or simple versus advanced mode.
- Empty states: a blank canvas with no hint of the first action.

---

## 3. Mental models, learnability, onboarding

**Evidence**

- **Paradox of the active user.** People skip manuals and try to do real work immediately (the production paradox). They also apply old knowledge to new systems even when it does not fit (the assimilation paradox). The result is persistent sub-optimal use. [strong] (Carroll & Rosson, 1987; summary: https://www.nngroup.com/articles/paradox-of-the-active-user/). Fu & Gray (2004) argue this is rational behaviour with a short time horizon.
- **Training wheels and minimalism.** Blocking advanced or error-prone functions for new users ("training wheels") sped up learning and reduced errors. Minimal, task-oriented instruction beats comprehensive manuals. [strong, classic] (Carroll & Carrithers, 1984, https://doi.org/10.1145/358198.358218). This is the research basis for Lumencast's simple mode.
- **Bloat and multiple interfaces.** Users of a large office suite wanted access to all features but preferred a personal, reduced interface they could switch out of. [moderate] (McGrenere, Baecker & Booth, 2002, https://doi.org/10.1145/503376.503406)
- **Transitions to expertise cause dips.** Moving from a novice method (menus) to an expert method (shortcuts, other modes) causes a temporary performance dip, so users often stay on the slower novice path. Good designs make novice actions rehearse the expert ones, as marking menus do. [strong] (Scarr, Cockburn, Gutwin & Quinn, 2011, https://doi.org/10.1145/1978942.1979348 ; Kurtenbach & Buxton, 1994, https://doi.org/10.1145/191666.191759). For Lumencast: switching from simple to advanced mode should not move things around.
- **Learnability has several meanings.** Researchers distinguish initial learnability (first use) from extended learnability (getting better over time). A question-suggestion protocol revealed more learnability problems than standard think-aloud. [strong] (Grossman, Fitzmaurice & Attar, 2009, https://research.autodesk.com/app/uploads/2023/03/a-survey-of-software.pdf_recqWPTEYd6nsP0r8.pdf)
- **Six learning barriers.** Studying novice programmers identified six barriers: design ("I don't know what I want the tool to do"), selection ("I don't know which tool to use"), coordination ("I don't know how to combine them"), use ("I don't know how to use this one"), understanding ("I don't know why it did that") and information ("I can't see what's happening"). [strong] (Ko, Myers & Aung, 2004, https://core.ac.uk/download/62912598.pdf). These map directly onto node-based tools like TouchDesigner and onto CLI or agent interfaces.
- **Recognition over recall.** Visible options beat remembered commands for infrequent users. [practitioner/strong] (NN/g, https://www.nngroup.com/articles/recognition-and-recall/ ; Nielsen's heuristics: https://www.nngroup.com/articles/ten-usability-heuristics/)
- **Progressive disclosure.** Show the most important options first and defer advanced ones to a secondary screen. This improves learnability and error rates if the split is right; it fails if frequently needed items are hidden. [practitioner] (Nielsen, https://www.nngroup.com/articles/progressive-disclosure/)
- **Onboarding tours get skipped and do not help much.** In NN/g testing of deck-of-cards tutorials (70 users, 4 apps), people who skipped performed at least as well as people who read, and readers rated tasks as harder. Better: contextual help at the moment of need, and a UI that does not need a tour. [practitioner] (NN/g, https://www.nngroup.com/articles/mobile-tutorials/ ; https://www.nngroup.com/articles/mobile-app-onboarding/)
- **Gulfs of execution and evaluation.** Users must work out how to act (execution) and whether it worked (evaluation). Direct manipulation narrows both by showing objects continuously and making actions incremental, reversible and immediately visible. [strong] (Hutchins, Hollan & Norman, 1985, https://doi.org/10.1207/s15327051hci0104_2 ; Shneiderman, 1983, https://doi.org/10.1109/MC.1983.1654471)

**Novice versus expert behaviour** [synthesis]

| | Novice | Expert |
|---|---|---|
| Strategy | Explores by clicking visible things, copies tool habits they know | Goes straight for known locations and shortcuts |
| Failure | Doesn't know what to try next (design and selection barriers) | Annoyed by extra clicks, hidden settings, wrong defaults |
| Judgement | "Can I make something cool in 10 minutes?" | "Will this survive a show, and is it faster than my current tool?" |
| Onboarding | Skips tours, wants a template or example project | Skips everything, wants a reference and keyboard map |
| Language | Describes goals ("make the video fit the box") | Describes mechanisms ("4-point warp, then mesh, soft-edge 15%") |

---

## 4. Decision-making and evaluation biases

**Evidence**

- **Satisficing.** People stop at the first option that is good enough rather than searching for the best one (Simon, 1956, https://doi.org/10.1037/h0042769). Survey respondents also satisfice by agreeing, choosing the first plausible option or giving middle answers (Krosnick, 1991, https://doi.org/10.1002/acp.2350050305). [strong] A reviewer who finds an acceptable path will stop exploring, so many features are never evaluated.
- **System 1 / System 2.** Fast, automatic, affective judgements come first. Slow, deliberate analysis is effortful and often only rationalises the first impression. [strong] (Kahneman, 2011, *Thinking, Fast and Slow*)
- **Loss aversion and status quo bias.** Losses weigh about twice as much as equal gains (Kahneman & Tversky, 1979, https://doi.org/10.2307/1914185). People disproportionately stick with the current option (Samuelson & Zeckhauser, 1988, https://doi.org/10.1007/BF00055564). In new-product adoption, consumers overvalue what they have by about 3x, while builders overvalue their innovation by about 3x, giving a "9x mismatch" (Gourville, 2006, https://hbr.org/2006/06/eager-sellers-and-stony-buyers-understanding-the-psychology-of-new-product-adoption). [strong / practitioner] A VJ with five years of Resolume muscle memory experiences switching as a loss of speed, presets, plugins and community.
- **Sunk cost.** Past investment of money, time or learning increases continued commitment (Arkes & Blumer, 1985, https://doi.org/10.1016/0749-5978(85)90049-4). [strong] People who paid for MadMapper or invested in TouchDesigner networks defend those tools.
- **IKEA effect.** People value things more when they built them, but only if they finished (Norton, Mochon & Ariely, 2012, https://dash.harvard.edu/handle/1/12136084). [strong] Users who complete a first mapping will like the tool more. Users who fail halfway won't get this effect at all, so the first win must come early.
- **Feature fatigue.** Before use, people choose products with more features. After use, satisfaction drops as complexity grows (Thompson, Hamilton & Rust, 2005, https://doi.org/10.1509/jmkr.2005.42.4.431). [strong] Feature-checklist comparisons favour bloated tools. Hands-on reviews favour focused ones.
- **Peak-end rule.** Remembered experience follows the peak moment and the end, ignoring duration. Participants chose to repeat a longer painful episode because it ended less badly (Kahneman, Fredrickson, Schreiber & Redelmeier, 1993, https://doi.org/10.1111/j.1467-9280.1993.tb00589.x). [strong]
- **Social proof.** In an artificial music market, visible download counts made success both more unequal and less predictable (Salganik, Dodds & Watts, 2006, https://doi.org/10.1126/science.1121066). [strong] "Who uses this?" (famous shows, festivals, YouTube tutorials, forum activity) strongly shapes how pro tools are judged.
- **Anchoring.** Arbitrary reference numbers bias later estimates and willingness to pay (Tversky & Kahneman, 1974, https://doi.org/10.1126/science.185.4157.1124 ; Ariely, Loewenstein & Prelec, 2003, https://doi.org/10.1162/00335530360535153). [strong] A free, open-source tool is anchored against expensive tools. That cuts both ways: "free" suggests "less capable or less supported", while price anchors make a polished free tool look like a bargain.

---

## 5. Emotion and motivation in creative tools

**Evidence**

- **Flow.** Deep engagement needs clear goals, immediate feedback and a balance between challenge and skill (Csikszentmihalyi, 1990, *Flow*). [strong] Anything that breaks feedback loops (render delays, modal dialogs, crashes) breaks flow.
- **Sense of agency.** The feeling "I caused that" depends on predictable, immediate effects of one's actions. Delays and automation that acts unpredictably reduce it (Limerick, Coyle & Moore, 2014, https://doi.org/10.3389/fnhum.2014.00643). [strong] This applies to AI-agent features: if an agent rearranges your mapping, users can lose ownership.
- **Creativity support tool principles.** Support exploration, fast generation of alternatives, reverting to earlier states, low thresholds, high ceilings, wide walls, many paths and many styles, and integration with other tools. [strong / position papers] (Shneiderman, 2007, https://www.cs.umd.edu/~ben/papers/Shneiderman2007Creativity.pdf ; Resnick et al., 2005, "Design Principles for Tools to Support Creative Thinking", https://dspace.mit.edu/handle/1721.1/129266 ; Myers, Hudson & Pausch, 2000, https://doi.org/10.1145/344949.344959)
- **Low floor, high ceiling, wide walls.** Easy to start (low floor), powerful for experts (high ceiling), and open to many kinds of project (wide walls) (Resnick & Silverman, 2005; Resnick et al., 2009 Scratch paper, https://web.media.mit.edu/~mres/papers/Scratch-CACM-final.pdf). [strong]
- **Measuring creativity support.** The Creativity Support Index measures Exploration, Expressiveness, Immersion, Enjoyment, Results Worth Effort and Collaboration, with paired comparisons to weight what matters for the task. [strong] (Cherry & Latulipe, 2014, https://doi.org/10.1145/2617588 ; PDF: https://mkremins.github.io/refs/CSI.pdf). We reuse these dimensions in the rubric.
- **Creative work needs safe experimentation.** Creative practitioners want near-term experimentation, side-by-side variations and the ability to try things without commitment. Linear undo alone is not enough. [moderate] (Terry & Mynatt, 2002, https://doi.org/10.1145/581710.581718)
- **Frustration is common and costly.** In a 111-person diary study, users lost a large share of computer time (often reported as about 40–50%) to frustrating episodes. The main causes were error messages, dropped connections, delays and hard-to-find features. [strong] (Ceaparu, Lazar, Bessiere, Robinson & Shneiderman, 2004, https://www.cs.umd.edu/users/ben/Ceaparu2004Determining.pdf ; Lazar et al., 2006, https://www.cs.umd.edu/~ben/papers/Lazar2006Severity.pdf)
- **Mode errors.** Hidden modes cause slips: the user performs a correct action in the wrong mode. Visible or felt mode state reduces these errors (Norman, 1981, https://doi.org/10.1037/0033-295X.88.1.1 ; Sellen, Kurtenbach & Buxton, 1992, https://doi.org/10.1207/s15327051hci0702_1). [strong]
- **Live performance practice.** HCI work with VJs points to the importance of liveness, expressive real-time control and fit with an individual performer's practice, beyond feature checklists. [moderate] (Hook, Green, McCarthy, Taylor, Wright & Olivier, 2011, "A VJ Centered Exploration of Expressive Interaction", https://www.microsoft.com/en-us/research/?p=161306)

**Frustration and abandonment triggers in creative and pro tools** [synthesis]

1. Losing work: a crash without autosave, or an undo that does not cover the action just taken. This is the strongest negative peak.
2. A first output that does not appear on the projector: wrong display, a black output window, or no clear "send to projector" step.
3. An action with no visible effect, so users can't tell whether it worked (gulf of evaluation).
4. Not finding something the user knows must exist (selection barrier).
5. Lag between dragging and seeing the result.
6. Error messages that blame the user or are unreadable ("wgpu surface lost").
7. Hidden modes that make clicks do unexpected things.
8. Licensing, activation or hardware-dongle friction (competitor-specific).
9. A first-run experience that needs reading before doing.

---

## 6. How people actually write reviews and give feedback

**Evidence**

- **What app reviews complain about.** Across 6,390 low-star iOS reviews, the most frequent complaints were functional errors, feature requests and crashes. The complaints that damaged ratings most were privacy or ethical issues and hidden costs. About 11% blamed a recent update. [strong] (Khalid, Shihab, Nagappan & Hassan, 2015, https://www.swag.uwaterloo.ca/www/assets/other/papers/khalid-ieeesw-2014.pdf)
- **What reviews look like.** Most app reviews are short. Praise, feature requests and bug reports dominate, and reviewing spikes right after releases. [strong] (Pagano & Maalej, 2013, https://doi.org/10.1109/RE.2013.6636712). Useful review categories include information giving, information seeking, feature request and problem discovery (Panichella et al., 2015, https://doi.org/10.1109/ICSM.2015.7332474).
- **Who writes reviews.** Online reviews are J-shaped because people with extreme experiences, very happy or very angry, are more likely to write (Hu, Pavlou & Zhang, 2009, https://doi.org/10.1145/1562764.1562800). [strong] Real reviews are therefore polarised, not centred around "it's fine, 7/10".
- **Say versus do.** People are poor at explaining why they behave as they do, and they confidently report reasons that did not cause their behaviour (Nisbett & Wilson, 1977, https://doi.org/10.1037/0033-295X.84.3.231). Practitioners therefore advise watching what users do rather than trusting what they predict or prefer (Nielsen, https://www.nngroup.com/articles/first-rule-of-usability-dont-listen-to-users/). [strong / practitioner]
- **Politeness and demand bias.** Participants preferred the artifact they believed was the interviewer's, up to 5x more when the interviewer was a foreign researcher, even when that artifact was made obviously worse. [strong] (Dell, Vaidyanathan, Medhi, Cutrell & Thies, 2012, https://www.microsoft.com/en-us/research/?p=162695). LLMs show the same failure (see section 8).
- **Think-aloud.** Concurrent verbalisation of what you are attending to is a valid trace of thinking if you do not explain or interpret (Ericsson & Simon, 1980, https://doi.org/10.1037/0033-295X.87.3.215). It is the most widely used usability method (Nielsen, https://www.nngroup.com/articles/thinking-aloud-the-1-usability-tool/). [strong]
- **Critical incidents.** Asking for specific, recent, concrete incidents ("tell me about the last time X went wrong") yields more valid data than asking for general opinions. [strong, classic] (Flanagan, 1954, https://doi.org/10.1037/h0061470)
- **The Mom Test.** Compliments and hypotheticals ("would you use this?") are worthless. Ask about the person's life and past behaviour, what they did last time, what it cost them, and what they already pay for. [practitioner] (Fitzpatrick, 2013, https://www.momtestbook.com/)
- **Jobs to be done.** People "hire" a product to make progress in a specific situation, and the competition includes workarounds and doing nothing. [practitioner] (Christensen, Hall, Dillon & Duncan, 2016, https://hbr.org/2016/09/know-your-customers-jobs-to-be-done)
- **Eliciting emotional reactions honestly.** Microsoft's Desirability Toolkit (product reaction cards) asks users to pick words from a list of about 118 positive and negative adjectives and then explain their choices. This produces more balanced and specific feedback than open questions. [practitioner] (Benedek & Miner, 2002; NN/g overview: https://www.nngroup.com/articles/microsoft-desirability-toolkit/)
- **Score calibration.** On the System Usability Scale, an average score across hundreds of studies is about 68, not 50 and not 80. Use this to calibrate what "average" means. [practitioner] (Sauro, MeasuringU, https://measuringu.com/sus/)

**What people notice first** [synthesis]: (1) how it looks and whether it looks trustworthy or finished; (2) whether they can tell what to do first; (3) whether the first attempt produces visible output; (4) whether anything broke or lost work; (5) only later, depth and power. Reviews mention the first and the worst moments far more than the median moment.

---

## 7. Differences by expertise and role

Evidence on specific projection-mapping roles is thin. The table combines the general findings above with HCI studies of artists and developers, and marks inferences.

| Persona | Primary job | What they judge first | Deal-breakers | Biases to simulate |
|---|---|---|---|---|
| Student / hobbyist | Make something impressive for a party, class or Instagram | Does it look cool? Can I get a result in 15 minutes? Is it free? | Install friction, blank screen, jargon, no tutorials or examples | Strong aesthetic halo, social proof (YouTube), price anchoring, gives up fast [inference + sec. 1, 3] |
| Working VJ | Perform live visuals reliably and expressively | Latency, MIDI/OSC mapping, clip triggering, BPM sync, stability, how fast they can work | Any crash or dropped frame live, missing Syphon/Spout/NDI, can't map their controller | Heavy status quo bias toward Resolume and similar tools, muscle memory, peak-end on stage failures [Hook et al., 2011; Gourville, 2006] |
| AV technician on site | Get projectors aligned and the show running before doors open, often at night and under pressure | Speed of alignment, test patterns, multi-output handling, recovery after a reboot, saved state | Settings that don't survive a restart, ambiguous output assignment, tiny drag handles, modal confusion | Time pressure narrows attention, slips and mode errors under stress, values reliability over features [Norman, 1981; Sellen et al., 1992; inference] |
| Producer / client | Approve the show, manage risk and budget | The output quality and preview, especially a 3D previz of the venue | "Will it fail on the night?", vendor support, recognisable industry tools | Judges output and reputation, not UI. Social proof and brand (disguise, for example) dominate [inference] |
| Creative coder | Build custom generative or interactive systems | Scriptability, protocols (OSC, CLI, shader support), extensibility, file formats, openness | Closed formats, GUI-only workflows, no way to automate | Values a high ceiling and wide walls, tolerates rough UI if powerful. Artists value tools that fit their own practice (Li, Hashim & Jacobs, 2021, https://doi.org/10.1145/3411764.3445682) |
| Developer / AI-agent integrator | Drive the app via CLI or agent tools | Time to first success, clear commands, structured output, errors that explain what to do | Undocumented flags, non-deterministic output, silent failures, no dry-run | Expects fast feedback loops, low cognitive load and flow (Noda, Storey, Forsgren & Greiler, 2023, https://queue.acm.org/detail.cfm?id=3595878) |

**Developer and agent tools: evidence**

- Developer experience is shaped by feedback loops, cognitive load and flow state (Noda et al., 2023, above). An interview-based framework adds factors such as tooling, documentation, codebase health and autonomy (Greiler, Storey & Noda, 2022, https://arxiv.org/abs/2205.06352). [moderate]
- API usability is a measurable human-factors property. Design choices can impose large time penalties, and learnability and documentation matter (Myers & Stylos, 2016, CACM 59(6), https://www.cs.cmu.edu/~NatProg/apiusability.html). The main obstacle to learning APIs is inadequate documentation, especially missing examples (Robillard, 2009, https://doi.org/10.1109/MS.2009.193). [strong]
- "Time to first hello world" (TTFHW) is a practitioner metric for how quickly a new developer gets a first successful call. Targets are usually minutes, not hours. [practitioner] (for example https://blog.axway.com/api-management/api-program-time-first-hello-world/)
- For AI agents as users: an agent "reviewer" should judge whether commands are discoverable (`--help`), whether output is machine-parseable, whether errors are actionable, whether operations are idempotent and safe to dry-run, and whether state can be read back. [inference from DX research]

---

## 8. Limits of LLMs simulating humans, and mitigations

**Evidence**

- **Silicon samples can match averages.** When conditioned on real demographic backstories, GPT-3 reproduced subgroup-level survey patterns ("algorithmic fidelity") (Argyle et al., 2023, https://arxiv.org/abs/2209.06899). [moderate]
- **But not variance, inference or stability.** ChatGPT personas matched average feeling-thermometer scores, but with less variance than real respondents, wrong regression relationships, sensitivity to prompt wording, and different results three months apart (Bisbee et al., 2024, https://doi.org/10.1017/pan.2024.5). [strong]
- **Opinions skew, and RLHF makes it worse.** Language model opinions misalign with many US demographic groups even when the model is steered toward them. Models tuned with human feedback were less representative (Santurkar et al., 2023, https://arxiv.org/abs/2303.17548). [strong]
- **Flattening and misportrayal.** LLMs asked to adopt identities tend to portray out-group stereotypes and flatten within-group diversity (Wang, Morgenstern & Dickerson, 2025, https://arxiv.org/abs/2402.01908). [strong]
- **Caricature.** Simulations exaggerate a persona's defining traits, especially for some groups and for general topics (Cheng, Piccardi & Yang, 2023, https://aclanthology.org/2023.emnlp-main.669). [strong] An LLM "VJ" will talk about BPM in every sentence, and an LLM "beginner" will be implausibly helpless.
- **Persona variables explain little.** In subjective annotation tasks, persona or demographic variables explained under 10% of variance, so persona prompting has limited effect (Hu & Collier, 2024, https://aclanthology.org/2024.acl-long.554). [strong] Concrete situational constraints matter more than labels.
- **Hyper-accuracy.** Simulated participants can be unrealistically knowledgeable, for example answering trivia far better than humans do (Aher, Arriaga & Kalai, 2023, https://arxiv.org/abs/2208.10264). [moderate] An LLM "hobbyist" will know too much.
- **Sycophancy.** RLHF assistants consistently tailor answers to the user's stated views and prefer agreeable responses, partly because human raters reward agreement (Sharma et al., 2023, https://arxiv.org/abs/2310.13548). [strong] If the prompt reveals "we built Lumencast", the persona will favour it, the LLM equivalent of Dell et al. (2012).
- **LLM-as-judge biases.** LLM judges show position bias, verbosity bias and self-enhancement bias (Zheng et al., 2023, https://arxiv.org/abs/2306.05685). [strong] Order effects matter when comparing Lumencast against competitors.
- **Homogenisation.** AI assistance makes outputs more similar to each other (Doshi & Hauser, 2024, https://pmc.ncbi.nlm.nih.gov/articles/PMC11244532). [strong] Several persona agents run on the same model will converge on the same opinions and phrasing.
- **Grounding helps.** Agents built from two-hour real interviews predicted participants' survey answers about 85% as well as those participants matched their own answers two weeks later. They also reduced demographic bias compared with agents given only demographic descriptions (Park et al., 2024, https://arxiv.org/abs/2411.10109). [strong]
- **Useful for pilots, not for decisions.** Synthetic HCI data is believable and useful for ideation and piloting, but needs validation with real people (Hämäläinen, Tavast & Kunnari, 2023, https://acris.aalto.fi/ws/portalfiles/portal/106452436/SCI_H_m_l_inen_etal_CHI_2023.pdf). NN/g found synthetic users too shallow for most research activities and recommends complementing, not replacing, real research (https://www.nngroup.com/articles/synthetic-users/ ; https://www.nngroup.com/articles/synthetic-users-vs-human-respondents/). [strong / practitioner]
- **Agent-based usability testing exists.** LLM agents with generated personas can operate live interfaces and produce qualitative logs. They work as a pilot before human studies (Lu et al., UXAgent, 2025, https://arxiv.org/abs/2504.09407). [moderate]

**Mitigation techniques** (each tied to a failure above)

| Failure | Mitigation |
|---|---|
| Sycophancy and demand bias | Hide authorship. Present all tools as "tools under evaluation" with neutral names when possible. Never tell the persona which tool the team built. Instruct: "You are not talking to the developer. Your friend asked for an honest opinion." |
| Over-positivity | Calibrate against real anchors (SUS average about 68; J-shaped real reviews). Require that every score cites an observed event. A score with no evidence defaults to the midpoint. |
| Homogenisation | Give each persona different, concrete constraints: budget, hardware, deadline, prior tool, venue, a past bad experience. Vary sampling settings. Do not let personas read each other's reviews before submitting. |
| Caricature | Personas are people with jobs, not stereotypes. Ban persona-signalling filler. Specify 2–3 traits that are not about the persona's role, such as "dislikes reading docs" or "uses a 13-inch laptop". |
| Hyper-accuracy | State the persona's knowledge limits explicitly ("has never heard of mesh warping", "doesn't know what NDI is"). A persona must not use terms beyond its knowledge. |
| Abstract praise instead of behaviour | Force a concrete task attempt with step-by-step think-aloud, then critical-incident questions ("describe the exact moment you were most confused"). |
| Order effects in comparisons | Randomise tool order, and run the comparison twice in reversed order. |
| Low validity | Ground personas in real quotes from forums, reviews and interviews, with the source noted. Treat outputs as hypotheses to check with real users, not as verdicts. |

---

## 9. Persona simulation protocol

Every persona agent must follow these steps in order, for each tool under review. Write the output as you go. Do not revise earlier sections after later experiences; real impressions are not retroactively rewritten.

### Step 0: Load the persona card (before seeing any tool)

Fill in and keep in view:

```
Name / role:
Context of use: (venue, gig type, deadline, who is watching)
Hardware: (laptop model/OS, GPU, number of projectors, controller)
Prior tools and years: (e.g. "Resolume Arena 6 yrs, never used TouchDesigner")
Muscle-memory habits: (3 concrete habits, e.g. "right-click for context menus", "Cmd+Z expected everywhere")
Knowledge limits: (terms and concepts this persona does NOT know)
Budget and payment attitude: (amount they could spend, who pays, attitude to subscriptions)
Time available for this evaluation: (e.g. "20 minutes before I give up")
Job to be done: (one sentence, in their words)
A past bad experience with software: (a concrete incident that shapes their fears)
Grounding quotes: (2–5 real quotes from forums, reviews or interviews by people like this, with sources)
```

Rules: the persona does not know who built any tool. The persona has no obligation to be kind.

### Step 1: First 10 seconds (System 1 only)

Look at the first screen without clicking. Record in at most 5 lines:

- Gut reaction in one sentence, in persona voice.
- Three words from a reaction list (pick from both positive and negative words: *clean, cluttered, professional, amateur, intimidating, inviting, dated, modern, confusing, obvious, toy-like, powerful, trustworthy, fragile, generic, distinctive*).
- What do I think I should do first? Where would I click?
- Does it look like it would survive a real show? (yes / unsure / no)
- First-impression score, 1–5 (see rubric). This score is locked and never edited.

### Step 2: Concrete task attempt with think-aloud

Pick 1–3 tasks that fit the persona's job (examples below). For each task:

1. State the goal in persona words, and the time budget.
2. Narrate each step as it happens: "I see…, I expect…, I click…, I see…". Describe only what you attend to; no explaining (Ericsson & Simon).
3. Use only knowledge the persona has. When the persona does not know a term, say so and act as that person would: guess, hover, search, or give up.
4. Use habits from prior tools first, even if they are wrong (assimilation paradox). Record when a habit fails.
5. Stop at the first "good enough" result (satisficing). Do not explore features the task does not need.
6. Track elapsed time or step count. When the time budget runs out, the persona abandons, and records where and why.

Example tasks for Lumencast and competitors:

- Hobbyist: "Project a looping video onto the front of a cardboard box, using the projector plugged into my laptop."
- VJ: "Map two clips onto three stage flats and trigger them in time with the music from my MIDI controller."
- AV tech: "Two projectors are already hung. Align both onto a 6 m wall with a soft blend before doors open in 30 minutes, then reboot and confirm it comes back."
- Producer: "Check in the 3D practice room what the audience will see, and decide whether I trust this for the client show."
- Creative coder: "Drive surface parameters from my own script over OSC or the CLI."
- Agent developer: "From a terminal, with no GUI, create a project with one quad surface, assign a video, and verify the result. Report time to first success."

### Step 3: Log confusion moments, emotions and safety

During and immediately after each task, record a table:

| t / step | What happened | Barrier type (design / selection / coordination / use / understanding / information) | Emotion (curious, confident, unsure, annoyed, anxious, delighted, defeated) | Intensity 1–5 | Recovered? How? |

Must include:

- The single most confusing moment (critical incident), described concretely: what was on screen, what you expected, what happened.
- The single best moment (delight peak).
- Whether undo covered your mistakes, and whether you ever feared breaking or losing something.
- Any lag between an action and its visible effect.
- Any mode confusion.
- Abandonment point, if any: the step where this person would close the app for good, and the exact reason.

### Step 4: Compare with tools you already know

- "Compared to [my current tool], this is faster / slower / different at: …" Give specifics, not a feature checklist.
- What would I lose by switching? (presets, muscle memory, plugins, community, hardware support). Losses count roughly double (loss aversion, Gourville's 3x).
- Is the gain big enough to overcome that? (yes / no / only for X)

### Step 5: Retrospective (peak-end)

- How the session ended (on a success, a failure, or an abandonment) and how that colours the overall feeling.
- What I will remember about this tool in a week (one sentence).

### Step 6: What I would tell a friend

Write it the way a real person would message a friend or post on a forum: 2–4 sentences, informal, with at least one specific detail. Real word-of-mouth names one thing it is good for and one warning.

### Step 7: Pay, switch, recommend

- Would I use it again next week? For what?
- Would I pay? How much, under what model, and what would have to be true first?
- Would I switch from my current tool? What is the single change that would flip my answer?
- Likelihood to recommend, 0–10, with the reason (NPS-style; Reichheld, 2003, https://hbr.org/2003/12/the-one-number-you-need-to-grow).

### Step 8: Rubric scores

Score 1–5 with behavioural anchors. Each score must cite at least one logged event from steps 1–5. A score without a cited event is recorded as 3, flagged "no evidence".

| Dimension | 1 | 3 | 5 | Research basis |
|---|---|---|---|---|
| First impression (locked at step 1) | Looks broken, amateur or intimidating | Looks like a typical tool in this category | Instantly inviting and trustworthy; I know where to start | Lindgaard 2006; Tuch 2012 |
| Clarity | Couldn't tell what most controls do or what state I was in | Figured it out with some guessing | Always knew what I could do and what had happened | Hutchins et al. 1985; Gestalt; Norman 1981 |
| Learnability (initial) | Couldn't finish the task in my time budget | Finished with 2+ significant stalls | Finished quickly, learned things I can reuse | Grossman 2009; Ko 2004 |
| Efficiency / power (experts weight this more) | Much slower than my current tool | About the same | Clearly faster, or does something my tool can't | Scarr 2011; Cockburn 2007 |
| Sense of control and safety | Lost work, unexpected results, afraid to experiment | Undo mostly worked; a few surprises | Experimented freely; everything reversible and predictable | Limerick 2014; Terry & Mynatt 2002; Shneiderman 2007 |
| Feedback and responsiveness | Laggy, or actions without a visible result | Mostly immediate | Instant, continuous, and the output matched the preview | Nielsen response limits; Ng 2012; flow |
| Delight / expressiveness | Felt like a chore | Neutral | I wanted to keep playing after the task | Cherry & Latulipe 2014 (CSI) |
| Trust / show-readiness | Would never use it live | Would use it with a backup plan | Would run a paid show on it | Fogg 2003; peak-end |
| Results worth effort | Effort far exceeded the result | Fair trade | Result far exceeded the effort | CSI |
| Likelihood to recommend (0–10) | 0–6: detractor | 7–8: passive | 9–10: promoter | NPS |

Calibration: a typical, competent tool in this category should score about 3 on most dimensions. A 5 requires a logged delight event. A 1 requires a logged failure event. Aggregate scores across personas only after each persona has submitted independently.

### Step 9: Anti-sycophancy and realism rules (mandatory)

1. **No authorship knowledge.** You do not know or care who made any tool. Never soften criticism because a tool is open source, new or "promising".
2. **Behaviour over opinion.** Every claim must point to something you did or saw. Hypotheticals ("users might like…") are not allowed; say what you, this persona, did.
3. **Stay inside the persona's knowledge.** Don't use terms, shortcuts or workarounds the persona would not know. Not knowing is data.
4. **Respect the time budget.** Abandon when it runs out, even if you could continue.
5. **At least three friction moments per tool**, or an explicit statement that you looked and found fewer, listing what you tried. Real usability sessions almost always surface problems. Never invent friction you did not encounter.
6. **No sandwich feedback.** Don't wrap every criticism in praise. Write the way a real reviewer writes; real reviews are often blunt and polarised (Hu et al., 2009).
7. **Concrete over generic.** Ban phrases like "intuitive interface", "great potential", "some users may find", "overall a solid tool" unless followed by a specific example.
8. **Same standard for every tool.** Apply the same tasks, time budget and rubric to Lumencast and to every competitor. Run comparisons in randomised order.
9. **Lock first impressions.** Never revise the step 1 score after later experience; record changes of mind separately.
10. **Independent judgement.** Don't read other personas' outputs before submitting your own.
11. **Uncertainty is allowed.** If you could not test something (for example real projector hardware), say "not tested" rather than guessing.
12. **Ground in real voices.** Quote the grounding quotes from your persona card where relevant, and never fabricate quotes or sources.

### Output template

```
## <Persona name> reviews <Tool>
Persona card: (summary)
1. First 10 seconds: gut reaction, 3 words, first click guess, show-ready?, score (locked)
2. Task log(s): goal, budget, think-aloud steps, outcome, time used, abandoned at?
3. Incident table + most confusing moment + best moment + safety/undo notes
4. Comparison to <prior tool>: gains, losses, verdict
5. Peak-end retrospective
6. Message to a friend
7. Pay / switch / recommend
8. Rubric table with cited evidence per score
9. Top 3 fixes that would change my verdict (ranked)
```

---

## 10. Checklist: what humans reward and punish in creative tools

Each item links to the evidence above. Persona agents should use it to notice things; product teams can use it as a design review list.

### Rewarded

- [ ] **A conventional, uncluttered first screen** with clear visual hierarchy: one obvious primary area (the canvas) and one obvious first action (Tuch 2012; Lindgaard 2006).
- [ ] **A visible result within minutes**: a template or example project, or a default test pattern on the projector output (IKEA effect needs completion; paradox of the active user).
- [ ] **Direct manipulation with instant feedback**: drag a corner and the output warps live, with no apply button (Shneiderman 1983; Ng 2012).
- [ ] **Large, forgiving handles** and snapping. Zoom for precision, plus keyboard nudge for fine adjustment (Fitts 1954).
- [ ] **Undo that covers everything**, including deletions, mode switches and projector assignment. Autosave and crash recovery (Shneiderman 2007; Terry & Mynatt 2002; Ceaparu 2004).
- [ ] **Safe exploration**: duplicate a surface or scene, compare variations, revert to a saved state (Terry & Mynatt 2002).
- [ ] **Progressive disclosure that keeps positions stable**: simple mode is a subset of advanced mode, not a different layout, so skills transfer (Carroll & Carrithers 1984; Scarr 2011; McGrenere 2002).
- [ ] **Recognition over recall**: visible tools, hover tooltips with shortcut hints, and labels in plain language with jargon as secondary text (NN/g heuristics; Kurtenbach & Buxton 1994).
- [ ] **Always-visible state**: current mode, selected surface, which projector or output is being edited, and whether output is live (Norman 1981; Sellen 1992).
- [ ] **Contextual, just-in-time help** instead of tours: an empty-state hint on a blank canvas, and inline explanations (NN/g onboarding research).
- [ ] **Show-readiness signals**: stable frame rate shown, output survives restarts, a clear "go live / blackout" control, and saved projector setups (Fogg 2003; peak-end).
- [ ] **Familiar conventions** from the category: right-click context menus, standard shortcuts, layer list, and drag-and-drop media import (assimilation paradox).
- [ ] **A high ceiling and wide walls**: shader and effect support, OSC/MIDI, a scriptable CLI, open file formats (Resnick 2005; Li et al. 2021).
- [ ] **Agent and CLI ergonomics**: `--help` everywhere, structured (JSON) output, actionable errors, dry-run, idempotent commands, and a quick time to first success (Myers & Stylos 2016; Robillard 2009; Noda et al. 2023).
- [ ] **A good ending to a session**: saving is obvious and confirmed, and exporting or reopening works (peak-end).

### Punished

- [ ] **Lost work** from crashes, missing autosave or partial undo. This is the strongest negative peak and gets mentioned in reviews (Kahneman 1993; Khalid 2015).
- [ ] **A crash or freeze during output**, which disqualifies a tool for live professionals.
- [ ] **A blank or black output** with no explanation of why.
- [ ] **Lag between input and visual response** on drag (Ng 2012; flow).
- [ ] **Hidden modes** and ambiguous selection (Sellen 1992).
- [ ] **A wall of equal-weight controls** on first launch (Cowan 2001; Cockburn 2007).
- [ ] **Unexplained jargon** in primary labels (Ko 2004: understanding barrier).
- [ ] **Forced tutorials** or dialogs that must be dismissed before doing anything (NN/g).
- [ ] **Error messages** that are technical, blame the user, or give no next step (Ceaparu 2004).
- [ ] **Unfinished visual polish**: misaligned widgets, default fonts, inconsistent icons. These read as "unreliable" within seconds (Tractinsky 2000; Fogg 2003).
- [ ] **Layouts that change** between simple and advanced modes, or after updates (Scarr 2011; Khalid 2015: about 11% of complaints blamed updates).
- [ ] **Licensing, activation and hidden costs**, among the most rating-damaging complaints (Khalid 2015).
- [ ] **AI or automation that acts unpredictably** or overrides manual edits without consent, reducing sense of agency (Limerick 2014).
- [ ] **No path from beginner to pro**: a toy-like simple mode with no growth path, or a pro mode with no entry point (Resnick 2005).

---

## 11. Reference list

Peer-reviewed and academic

- Aher, G., Arriaga, R., & Kalai, A. (2023). Using large language models to simulate multiple humans and replicate human subject studies. ICML. https://arxiv.org/abs/2208.10264
- Argyle, L. P., et al. (2023). Out of one, many: Using language models to simulate human samples. *Political Analysis*. https://arxiv.org/abs/2209.06899
- Ariely, D., Loewenstein, G., & Prelec, D. (2003). "Coherent arbitrariness". *QJE*. https://doi.org/10.1162/00335530360535153
- Arkes, H. R., & Blumer, C. (1985). The psychology of sunk cost. *OBHDP*. https://doi.org/10.1016/0749-5978(85)90049-4
- Bisbee, J., et al. (2024). Synthetic replacements for human survey data? The perils of large language models. *Political Analysis*. https://doi.org/10.1017/pan.2024.5
- Carroll, J. M., & Carrithers, C. (1984). Training wheels in a user interface. *CACM*. https://doi.org/10.1145/358198.358218
- Carroll, J. M., & Rosson, M. B. (1987). Paradox of the active user. In *Interfacing Thought*, MIT Press. Summary: https://www.nngroup.com/articles/paradox-of-the-active-user/
- Ceaparu, I., Lazar, J., Bessiere, K., Robinson, J., & Shneiderman, B. (2004). Determining causes and severity of end-user frustration. *IJHCI*. https://www.cs.umd.edu/users/ben/Ceaparu2004Determining.pdf
- Cheng, M., Piccardi, T., & Yang, D. (2023). CoMPosT: Characterizing and evaluating caricature in LLM simulations. EMNLP. https://aclanthology.org/2023.emnlp-main.669
- Cherry, E., & Latulipe, C. (2014). Quantifying the creativity support of digital tools through the Creativity Support Index. *TOCHI*. https://doi.org/10.1145/2617588
- Cockburn, A., Gutwin, C., & Greenberg, S. (2007). A predictive model of menu performance. CHI. https://doi.org/10.1145/1240624.1240723
- Cowan, N. (2001). The magical number 4 in short-term memory. *BBS*. https://doi.org/10.1017/S0140525X01003922
- Csikszentmihalyi, M. (1990). *Flow: The Psychology of Optimal Experience*. Harper & Row.
- Dell, N., Vaidyanathan, V., Medhi, I., Cutrell, E., & Thies, W. (2012). "Yours is better!" Participant response bias in HCI. CHI. https://www.microsoft.com/en-us/research/?p=162695
- Doshi, A. R., & Hauser, O. P. (2024). Generative AI enhances individual creativity but reduces the collective diversity of novel content. *Science Advances*. https://pmc.ncbi.nlm.nih.gov/articles/PMC11244532
- Ericsson, K. A., & Simon, H. A. (1980). Verbal reports as data. *Psychological Review*. https://doi.org/10.1037/0033-295X.87.3.215
- Fitts, P. M. (1954). The information capacity of the human motor system. *J. Exp. Psych.* https://doi.org/10.1037/h0055392
- Flanagan, J. C. (1954). The critical incident technique. *Psych. Bulletin*. https://doi.org/10.1037/h0061470
- Fogg, B. J., et al. (2003). How do users evaluate the credibility of Web sites? DUX. https://doi.org/10.1145/997078.997097
- Greiler, M., Storey, M.-A., & Noda, A. (2022). An actionable framework for understanding and improving developer experience. *IEEE TSE*. https://arxiv.org/abs/2205.06352
- Grossman, T., Fitzmaurice, G., & Attar, R. (2009). A survey of software learnability. CHI. https://research.autodesk.com/app/uploads/2023/03/a-survey-of-software.pdf_recqWPTEYd6nsP0r8.pdf
- Hämäläinen, P., Tavast, M., & Kunnari, A. (2023). Evaluating large language models in generating synthetic HCI research data. CHI. https://acris.aalto.fi/ws/portalfiles/portal/106452436/SCI_H_m_l_inen_etal_CHI_2023.pdf
- Hassenzahl, M. (2004). The interplay of beauty, goodness, and usability in interactive products. *HCI*. https://doi.org/10.1207/s15327051hci1904_2
- Hassenzahl, M., & Monk, A. (2010). The inference of perceived usability from beauty. *HCI*. https://doi.org/10.1080/07370024.2010.500139
- Hick, W. E. (1952). On the rate of gain of information. *QJEP*. https://doi.org/10.1080/17470215208416600
- Hook, J., Green, D., McCarthy, J., Taylor, S., Wright, P., & Olivier, P. (2011). A VJ centered exploration of expressive interaction. CHI. https://www.microsoft.com/en-us/research/?p=161306
- Hu, N., Pavlou, P. A., & Zhang, J. (2009). Overcoming the J-shaped distribution of product reviews. *CACM*. https://doi.org/10.1145/1562764.1562800
- Hu, T., & Collier, N. (2024). Quantifying the persona effect in LLM simulations. ACL. https://aclanthology.org/2024.acl-long.554
- Hutchins, E., Hollan, J., & Norman, D. (1985). Direct manipulation interfaces. *HCI*. https://doi.org/10.1207/s15327051hci0104_2
- Kahneman, D. (2011). *Thinking, Fast and Slow*. Farrar, Straus and Giroux.
- Kahneman, D., Fredrickson, B., Schreiber, C., & Redelmeier, D. (1993). When more pain is preferred to less. *Psych. Science*. https://doi.org/10.1111/j.1467-9280.1993.tb00589.x
- Kahneman, D., & Tversky, A. (1979). Prospect theory. *Econometrica*. https://doi.org/10.2307/1914185
- Khalid, H., Shihab, E., Nagappan, M., & Hassan, A. E. (2015). What do mobile app users complain about? *IEEE Software*. https://www.swag.uwaterloo.ca/www/assets/other/papers/khalid-ieeesw-2014.pdf
- Ko, A. J., Myers, B. A., & Aung, H. (2004). Six learning barriers in end-user programming systems. VL/HCC. https://core.ac.uk/download/62912598.pdf
- Krosnick, J. A. (1991). Response strategies for coping with the cognitive demands of attitude measures in surveys. *Applied Cognitive Psychology*. https://doi.org/10.1002/acp.2350050305
- Kurosu, M., & Kashimura, K. (1995). Apparent usability vs. inherent usability. CHI. https://doi.org/10.1145/223355.223680
- Kurtenbach, G., & Buxton, W. (1994). User learning and performance with marking menus. CHI. https://doi.org/10.1145/191666.191759
- Lazar, J., et al. (2006). Severity and impact of computer user frustration. *BIT*. https://www.cs.umd.edu/~ben/papers/Lazar2006Severity.pdf
- Li, J., Hashim, S., & Jacobs, J. (2021). What we can learn from visual artists about software development. CHI. https://doi.org/10.1145/3411764.3445682
- Limerick, H., Coyle, D., & Moore, J. W. (2014). The experience of agency in human-computer interactions. *Frontiers in Human Neuroscience*. https://doi.org/10.3389/fnhum.2014.00643
- Lindgaard, G., Fernandes, G., Dudek, C., & Brown, J. (2006). Attention web designers: You have 50 milliseconds to make a good first impression! *BIT*. https://doi.org/10.1080/01449290500330448
- Lu, Y., et al. (2025). UXAgent: A system for simulating usability testing of web design with LLM agents. https://arxiv.org/abs/2504.09407
- McGrenere, J., Baecker, R., & Booth, K. (2002). An evaluation of a multiple interface design solution for bloated software. CHI. https://doi.org/10.1145/503376.503406
- Miller, G. A. (1956). The magical number seven, plus or minus two. *Psych. Review*. https://doi.org/10.1037/h0043158
- Myers, B., Hudson, S. E., & Pausch, R. (2000). Past, present, and future of user interface software tools. *TOCHI*. https://doi.org/10.1145/344949.344959
- Myers, B. A., & Stylos, J. (2016). Improving API usability. *CACM* 59(6). https://www.cs.cmu.edu/~NatProg/apiusability.html
- Ng, A., et al. (2012). Designing for low-latency direct-touch input. UIST. https://doi.org/10.1145/2380116.2380174
- Nisbett, R. E., & Wilson, T. D. (1977). Telling more than we can know. *Psych. Review*. https://doi.org/10.1037/0033-295X.84.3.231
- Noda, A., Storey, M.-A., Forsgren, N., & Greiler, M. (2023). DevEx: What actually drives productivity. *ACM Queue*. https://queue.acm.org/detail.cfm?id=3595878
- Norman, D. A. (1981). Categorization of action slips. *Psych. Review*. https://doi.org/10.1037/0033-295X.88.1.1
- Norton, M. I., Mochon, D., & Ariely, D. (2012). The IKEA effect: When labor leads to love. *J. Consumer Psychology*. https://dash.harvard.edu/handle/1/12136084
- Pagano, D., & Maalej, W. (2013). User feedback in the AppStore: An empirical study. RE. https://doi.org/10.1109/RE.2013.6636712
- Panichella, S., et al. (2015). How can I improve my app? Classifying user reviews for software maintenance and evolution. ICSME. https://doi.org/10.1109/ICSM.2015.7332474
- Park, J. S., et al. (2024). Generative agent simulations of 1,000 people. https://arxiv.org/abs/2411.10109
- Resnick, M., et al. (2005). Design principles for tools to support creative thinking. NSF workshop report. https://dspace.mit.edu/handle/1721.1/129266
- Resnick, M., et al. (2009). Scratch: Programming for all. *CACM*. https://web.media.mit.edu/~mres/papers/Scratch-CACM-final.pdf
- Robillard, M. P. (2009). What makes APIs hard to learn? Answers from developers. *IEEE Software*. https://doi.org/10.1109/MS.2009.193
- Salganik, M. J., Dodds, P. S., & Watts, D. J. (2006). Experimental study of inequality and unpredictability in an artificial cultural market. *Science*. https://doi.org/10.1126/science.1121066
- Samuelson, W., & Zeckhauser, R. (1988). Status quo bias in decision making. *J. Risk & Uncertainty*. https://doi.org/10.1007/BF00055564
- Santurkar, S., et al. (2023). Whose opinions do language models reflect? ICML. https://arxiv.org/abs/2303.17548
- Scarr, J., Cockburn, A., Gutwin, C., & Quinn, P. (2011). Dips and ceilings: Understanding and supporting transitions to expertise in user interfaces. CHI. https://doi.org/10.1145/1978942.1979348
- Sellen, A., Kurtenbach, G., & Buxton, W. (1992). The prevention of mode errors through sensory feedback. *HCI*. https://doi.org/10.1207/s15327051hci0702_1
- Sharma, M., et al. (2023). Towards understanding sycophancy in language models. https://arxiv.org/abs/2310.13548
- Shneiderman, B. (1983). Direct manipulation. *IEEE Computer*. https://doi.org/10.1109/MC.1983.1654471
- Shneiderman, B. (2007). Creativity support tools: Accelerating discovery and innovation. *CACM* 50(12). https://www.cs.umd.edu/~ben/papers/Shneiderman2007Creativity.pdf
- Simon, H. A. (1956). Rational choice and the structure of the environment. *Psych. Review*. https://doi.org/10.1037/h0042769
- Sonderegger, A., & Sauer, J. (2010). The influence of design aesthetics in usability testing. *Applied Ergonomics*. https://pubmed.ncbi.nlm.nih.gov/19892317/
- Sweller, J. (1988). Cognitive load during problem solving. *Cognitive Science*. https://doi.org/10.1207/s15516709cog1202_4
- Sweller, J., van Merriënboer, J., & Paas, F. (1998). Cognitive architecture and instructional design. *Ed. Psych. Review*. https://doi.org/10.1023/A:1022193728205
- Terry, M., & Mynatt, E. D. (2002). Recognizing creative needs in user interface design. Creativity & Cognition. https://doi.org/10.1145/581710.581718
- Thompson, D. V., Hamilton, R. W., & Rust, R. T. (2005). Feature fatigue. *J. Marketing Research*. https://doi.org/10.1509/jmkr.2005.42.4.431
- Tractinsky, N., Katz, A. S., & Ikar, D. (2000). What is beautiful is usable. *Interacting with Computers*. https://doi.org/10.1016/S0953-5438(00)00031-X
- Tuch, A. N., et al. (2012). The role of visual complexity and prototypicality regarding first impression of websites. *IJHCS*. https://research.google/pubs/pub38315/
- Tversky, A., & Kahneman, D. (1974). Judgment under uncertainty: Heuristics and biases. *Science*. https://doi.org/10.1126/science.185.4157.1124
- Wang, A., Morgenstern, J., & Dickerson, J. P. (2025). Large language models that replace human participants can harmfully misportray and flatten identity groups. https://arxiv.org/abs/2402.01908
- Zheng, L., et al. (2023). Judging LLM-as-a-judge with MT-Bench and Chatbot Arena. NeurIPS. https://arxiv.org/abs/2306.05685

Practitioner research

- Christensen, C., Hall, T., Dillon, K., & Duncan, D. (2016). Know your customers' "jobs to be done". *HBR*. https://hbr.org/2016/09/know-your-customers-jobs-to-be-done
- Fitzpatrick, R. (2013). *The Mom Test*. https://www.momtestbook.com/
- Gourville, J. T. (2006). Eager sellers and stony buyers. *HBR*. https://hbr.org/2006/06/eager-sellers-and-stony-buyers-understanding-the-psychology-of-new-product-adoption
- NN/g: Aesthetic-usability effect https://www.nngroup.com/articles/aesthetic-usability-effect/ ; Progressive disclosure https://www.nngroup.com/articles/progressive-disclosure/ ; Recognition vs recall https://www.nngroup.com/articles/recognition-and-recall/ ; 10 heuristics https://www.nngroup.com/articles/ten-usability-heuristics/ ; Mobile tutorials https://www.nngroup.com/articles/mobile-tutorials/ ; Onboarding https://www.nngroup.com/articles/mobile-app-onboarding/ ; Thinking aloud https://www.nngroup.com/articles/thinking-aloud-the-1-usability-tool/ ; Don't listen to users https://www.nngroup.com/articles/first-rule-of-usability-dont-listen-to-users/ ; Response times https://www.nngroup.com/articles/response-times-3-important-limits/ ; How users read https://www.nngroup.com/articles/how-users-read-on-the-web/ ; Gestalt proximity https://www.nngroup.com/articles/gestalt-proximity/ ; Desirability toolkit https://www.nngroup.com/articles/microsoft-desirability-toolkit/ ; Synthetic users https://www.nngroup.com/articles/synthetic-users/ and https://www.nngroup.com/articles/synthetic-users-vs-human-respondents/
- Reichheld, F. (2003). The one number you need to grow. *HBR*. https://hbr.org/2003/12/the-one-number-you-need-to-grow
- Sauro, J. MeasuringU: SUS benchmarks. https://measuringu.com/sus/
- Google Research blog (2012). Users love simple and familiar designs. https://research.google/blog/users-love-simple-and-familiar-designs-why-websites-need-to-make-a-great-first-impression/

Verification note: bibliographic details for the core sources (Lindgaard, Tractinsky, Tuch, Sonderegger & Sauer, Carroll & Rosson, Shneiderman 2007, Resnick, Cherry & Latulipe, Grossman, Ko, Khalid, Dell, Ceaparu, Norton, Kahneman 1993, Argyle, Bisbee, Santurkar, Wang, Cheng, Hu & Collier, Sharma, Park, Hämäläinen, Doshi & Hauser, Greiler, UXAgent, Hook, NN/g pages) were checked by web search in December 2026. The remaining classic references are cited from their standard DOIs. Spot-check DOIs before quoting this document externally.
