# Round 4 — Helen (producer, show-day safety) — simulation-driven

I'm the one who signs off the night. I don't care that the render is clever; I care whether the
status line tells me the truth when something goes wrong, whether the panic buttons do what they
say, and whether a performer gets light in the face when a cable twitches. This round I actually
ran the editor headless on my own port (7913), drove simulated people through it, and **looked at
every frame it rendered**. The results changed my mind on the one thing round 3 told me was safe.

Everything below is SIMULATION on a prebuilt binary — no real camera, wall, projector or person.
Where that limits the verdict I say so.

---

## 1. What I ran (commands + snapshots)

Setup: `lumencast-cli new show.ron`; launched offscreen with `LUMENCAST_TEST_HIDE=offscreen`,
control port 7913, data dir `/tmp/lumencast-r4/helen`. ~4 s to boot, then drove it over the CLI.

| Step | Commands | Snapshot | What I looked for |
|---|---|---|---|
| Baseline | `status`, `list`, `help`, `snapshot 1 01_baseline.png` | 01 | Does it boot and tell the truth at rest |
| People render | `simulate at-projector 1`, `simulate on 3 mixed`, `source 1 silhouette neon`, `people`, `snapshot 02` | 02 | Do sim people actually reach the wall |
| Mask on people | `source 1 pattern`+`pattern 1 solid`+`color 1 1 1 1`, `people-mask 1 on`, `snapshot 03` | 03 | Does the mask black out the people |
| **Camera-loss** | `people-hold 1`, `simulate off`, snapshot at ~0.1 s / ~0.6 s / ~2.5 s / ~4 s | 04,05,06,07 | Does the mask HOLD then fade, or drop |
| Camera-loss re-run | re-establish sim, `snapshot 08`, `simulate off`, `snapshot 09` + `status` both sides | 08,09 | Reproduce the drop |
| Blackout | `blackout on`, `snapshot 10`, `status`, `list`; `blackout on 1` + `status` | 10,11 | Does output go black; does status admit it |
| Port 9000 | `events on`, `events osc 127.0.0.1 9000`, `events test`, `status`, log grep | — | Is there any warning off the GUI |
| Break it | `simulate on 0/7/6`, `opacity 1 5`, `blackout maybe`, `people-mask 9 on`, `snapshot 99`, junk cmd | — | Does bad input get rejected cleanly |
| Show/lock probe | `cues`, `go`, `show`, `lock` | — | Can I enter/lock Show from the control port |

---

## 2. Per-feature functional verdict

| Feature | Verdict | Evidence |
|---|---|---|
| Boot + status at rest | **PASS** | Status honest: "1 projector, 1 surface, 0 blacked out; 0 people seen by 0 cameras". |
| Sim people → wall | **PASS** | 02: two neon silhouettes (3rd overlapping), moving with pose. The sim-to-render path genuinely works. |
| People-mask (people present) | **PASS** | 03/08: people region blacked out, rest lit; status gives a real readout — "covers 54% / 36%, strength 1.00, 44–67 masks/s". Good live health. |
| **People-mask on camera-loss (hold-then-fade)** | **FAIL** | 04/05/09: the instant `simulate off` drops the camera the wall goes **fully lit white, no mask** — reproduced twice. There is no visible hold. Round 3 believed "the mask fades when the camera is lost"; in simulation it does **not** hold, it relights immediately. |
| Status truthfulness during camera-loss | **FAIL** | At the fully-lit moment, status still reports "people mask P1 ... covers 36%, strength 1.00" (claims it's protecting people). The health line **lies**. |
| Blackout (render) | **PASS** | 10: fully black frame. The panic button works at the output. |
| Blackout (status truthfulness) | **FAIL** | After `blackout on` (global) status reads "**0 blacked out**". Only `blackout on 1` (per-projector) reads "1 blacked out". Hit the global panic and the status line says nothing happened. |
| Input validation | **PASS** | `simulate on 0`→"runs 1 to 6"; `on 7` rejected; `opacity 1 5`, `blackout maybe`, `people-mask 9`, `snapshot 99`, junk — all clear, specific errors. Solid. |
| Port-9000 warning (off GUI) | **PARTIAL/GUI-only** | `events osc …9000` + `events test` produce **no** warning in `status`, no `health` command exists. The collision warning is GUI-Health-only; a control-port operator is blind to it. |
| Enter / lock Show from control port | **GUI-only limit** | `show`/`lock` are only surface commands. No way to enter or lock Show, or confirm you're in it, from the control port. |

---

## 3. Bugs & surprises (numbered)

1. **Camera-loss relights the wall instantly — the mask does not hold (SIM).** `simulate off` → 04/05/09
   all fully lit white within ~0.1 s. On a real rig a lens-side camera's USB *does* drop mid-show;
   this path would put full projector light on a performer's face at once. **Headline safety bug.**
2. **Status lies during camera-loss.** While the wall is fully lit, status still says "strength 1.00,
   covers 36%" and keeps the stale coverage number. The one number I'd trust in a crisis is wrong in
   exactly the crisis it's meant to describe. It *does* flip the camera label to "Default camera
   [pose loading…]" — so the truth is findable, but the headline strength/coverage contradicts it.
3. **Global blackout is invisible in status.** `blackout on` → "0 blacked out". Two separate
   mechanisms (global flag vs per-projector). My front-of-house lead will glance at status after
   hitting panic and see "0 blacked out" and panic harder.
4. **People-count inflation.** Asked for 6 sim people; `status` reports "**10** people seen", and the
   room list shows 10 entries (#17–#26) built from two cameras each seeing 6. Cross-camera dedup is
   partial. For music events (fire per person/zone) this means **inflated/duplicate triggers** — a
   zone could fire ~10 note-ons for 6 bodies. Asked 3 → reported 4 earlier; scales with crowd.
5. **Mask pipeline silently falls behind.** Log repeatedly: "the people masks took longer than 200 ms;
   using the last ones." Never surfaced in `status`. On a loaded show machine this means the mask
   lags a moving performer for whole frames — light spill — and the operator is never told.
6. **ML partly on CPU.** Log: onnxruntime "nodes were not assigned to the preferred execution
   providers." A perf risk on the show laptop; invisible to the operator.
7. **No `health` command.** The brief's "Health/status warning" lives only in the GUI panel; nothing
   equivalent on the control port.

---

## 4. Does the simulation convince me — and what still needs a real wall

**What simulation DID convince me of (I saw the pixels):**
- People reach the wall and the mask blacks out the right region when a camera is present (02, 03, 08).
- Blackout genuinely kills the output (10) — the render-level panic works.
- Input validation won't let a tired operator wedge it with a bad number (section 2).
- The *failure* modes are real and reproducible: camera-loss relight (04/05/09), lying status
  (#2, #3), count inflation (#4). These are not hardware artefacts — they're in the state the app
  reports about itself, so they'd be just as wrong on a real wall.

**What simulation CANNOT tell me (needs a real rehearsal):**
- Whether the hold works when a *real* camera stays plugged and only loses a *person* briefly
  (vs. the whole sim camera being removed). The sim's `simulate off` kills the only camera, so the
  hold has nothing to render against. I genuinely can't tell if the *good* hold-then-fade exists on
  real hardware or if it's broken for everyone — and that ambiguity is itself the problem.
- Real alignment/latency: the 200 ms mask overrun (#5) only gets worse with a real camera + GPU load.
- Whether "covers 54%" is the right region on a real body at real distance (sim puts people on the lens).
- Eye safety, privacy of a real camera on a real audience — untestable here and unchanged from R3.

**Would I let this run a live night on simulation evidence alone? No.** Blackout and the mask-with-
camera-present earn trust. But the camera-loss relight plus a status line that lies in a crisis mean
I cannot promise a performer won't be lit when a cable twitches — and that's the one promise a
producer can't walk back. One staffed night *might* be OK **only** after a real rehearsal proves the
hold, with a human on the blackout key regardless of what status says.

---

## 5. Rubric scores vs round 3

| Dimension | R3 | R4 | Why it moved |
|---|---|---|---|
| First impression (locked) | 3 | 3 | Unchanged; now anchored to behaviour not words. |
| Clarity | 3 | **2** | Status actively contradicts the wall in two safety cases (#2, #3). Clear words, wrong numbers is worse than vague. |
| Learnability (initial) | 3 | **4** | I drove the whole thing headless and broke it on purpose in ~25 min; errors are specific and honest. |
| Efficiency / power | 3 | 3 | Sim + snapshot is a genuinely good rehearsal tool. No new live power. |
| Sense of control & safety | 3 | **2** | Round 3 I *credited* the camera-loss fade I couldn't test. Tested, it relights instantly and status lies. Credit withdrawn. |
| Feedback & responsiveness | 3 | **2** | The feedback is confidently wrong exactly when it matters (camera-loss, global blackout, people count). |
| Delight / expressiveness | 4 | 4 | Neon silhouettes render nicely (02). Unchanged. |
| Trust / show-readiness | 2 (staffed) | **2 staffed / 1 permanent** | Blackout render is trustworthy; the mask-on-camera-loss story is not. |
| Results worth effort | 3 | **4** | This round told me *exactly* what to rehearse and gave me frames to prove it. That's worth a lot. |
| Likelihood to recommend | 6 | **5** | Still promising, but I now have a named safety bug, not a hunch. |

---

## 6. Top 3 fixes before production-ready

1. **Make the status line stop lying — strength/coverage must reflect the actual rendered mask.**
   When the mask holds, fades, or has no camera, `strength`/`covers` must track the pixels on the
   wall, and global blackout must show as blacked-out in `status`. *Fixed when:* during camera-loss
   the status strength matches the frame, and `blackout on` makes `status` say the show is blacked out.
2. **Prove and fix the camera-loss hold on real hardware; until then, fail SAFE.** If the camera's
   people data is stale/gone, the mask should **hold its last mask (or dim), not relight to full.**
   *Fixed when:* a real-camera rehearsal video shows the wall holding dark over a performer for the
   hold window after the camera is yanked, then fading — and the sim path does the same instead of
   snapping to white.
3. **Fix cross-camera people dedup (and surface the 200 ms overrun).** 6 bodies must read as 6, not
   10, or music events double-fire and the mask count misleads. Put the ">200 ms, using last masks"
   degradation into `status` so the operator sees the mask is behind. *Fixed when:* 6 sim people
   report 6, and `status` shows a "mask behind" flag when the pipeline overruns.

Carried from R3 and still required: an on-screen "interactive off" in Show (control port has no Show
mode at all — GUI-only), a real-wall rehearsal, and the privacy/eye-safety notice.

---

## 7. One blunt line to a friend

"The blackout button really does go black — but when the camera blinks, the wall snaps to full white
on the performer while the screen cheerfully tells me the mask is still protecting them; I'm not
signing off that night until a real rehearsal proves the hold and there's a human on the panic key."
