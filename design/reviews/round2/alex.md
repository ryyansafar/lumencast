# Alex Rivera, round 2: Lumencast two days later (mostly via MCP again)

Persona: Alex, 29, backend dev, generative visuals at night. Lives in Claude Code with Blender MCP, TDMCP and the Resolume MCP wired up. Pays for his own tokens. Burned before by an agent that "confidently hallucinates an explanation" ([S94](https://starlog.is/articles/ai-agents/mcpblender-ableton-mcp)) and by a Blender script that nuked an unsaved scene. Bar: "think of it as a very bright intern" ([S86](https://news.ycombinator.com/item?id=50443618)). Budget: 30 minutes. Habits: `tools/list` first and count the tokens, ask "what am I connected to?", Cmd+Z after every agent change.

How I tested: offline only. `lumencast-cli new show.ron --projectors 2`, then my own stdio client (`mcpc.py`, now with a 5 s reply timeout) driving `lumencast-cli mcp --project show.ron`. I never drove a running editor; the editor I judged from screenshots and the guide. Scratch, transcripts and PNGs: `/private/tmp/claude-501/-Users-rybosafar-visaguy/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews2/alex/` (`c0.out`, `t2.out`, `t3.out`, `t1_1.png`, `t2_1.png`, `t2_2.png`).

---

## 1. 10-second first impression (locked)

Written after `initialize`, `tools/list` and `01_default.png`, before I reread my old verdict.

- Gut: "Ids are finally split. The instructions say 'Projectors (1, 2, ...) and surfaces (1, 2, ...) are numbered separately' and the editor shows P1 / S1. But the tool list went from 16 to 21 and almost doubled in tokens."
- Three words: **obvious, powerful, cluttered** (the tool list, not the editor).
- First move: `list`, `add_surface`, `set_points`, `render_snapshot`, then try `undo`.
- Show-ready? **Unsure.** The README still says that in `--project` mode you should "keep a copy (or use version control)".
- Score: **4/5 (locked).**

## 2. Round-1 scorecard

| # | Round-1 ask | Status | Evidence |
|---|---|---|---|
| 1 | Undo/redo/history in every mode, as tools | **Not fixed** | `t3.out`: tool `undo` returns JSON-RPC `-32602 tool not found`. `run_command "undo"` and `"history"` return `unknown command`. README Safety and guide 12 ("Be careful… Keep a copy.") say the same thing as before. Live editor undo per agent command is still only a claim to me (not tested). |
| 2 | Never overwrite a file that changed on disk | **Not fixed** | I reran the same test. Session open; a terminal `exec clob.ron "pattern 4 plasma" "add-quad 1 human-edit"`; the session's `list` still shows the old state; next `set_look surface 3 opacity 0.5` returns `ok surface 3`. File afterwards: S4 back to Pulse, the human's surface 7 **gone**. Same data loss as round 1. |
| 3 | Mutations return state; errors list valid ids | **Not fixed** | `set_look` with 4 fields replies `ok surface 3\nok surface 3\nok surface 3\nok surface 3`, four times now. `add_surface projector 5` → `there is no projector 5`, still with no list of valid ids. No `structuredContent`, no `outputSchema` on any tool. Small win: `set_output display "EPSON PJ"` now says `ok, but display 'EPSON PJ' is not connected right now; P2 will show in a virtual window`. |
| 4 | Fix projector addressing | **Fixed** | `add_surface projector 2` hits Projector 2. Surfaces number from 1 separately. Editor shows `P1` / `S1` (`01_default.png`, `10_show_locked.png`). Nit: `help` says "write ids as 2 or P2 / S2", but the typed tools reject `"P2"` / `"S4"` with `invalid type: string "P2", expected u32`. |
| 5 | Better visual check: animation frames, usable room view | **Not fixed (for agents)** | `render_snapshot` still has no `frames` / `time`. The room snapshot (`t2_2.png`) is the same fixed camera: unlabelled frustums, my window scene half hidden behind P1's test card. The *editor* room got a `P1` label, a `Viewer · S1` marker and orbit (`20_room_viewer.png`), but the agent sees none of that. |
| 6 | Live consent, activity log, token auth | **Partly** | New per guide 12: a locked show makes agents read-only except Blackout ("refused: show is locked; unlock in the editor"), a Settings toggle for agent access, and the status line names the last command with "Agent:". Still missing: a consent prompt naming the client, a per-step agent list with undo, any auth. I couldn't see an agent chip in any screenshot (01, 10 and 20 show "Opened sample…" / "All good"). |
| 7 | Consistency and token hygiene | **Made worse** | `tools/list` is now 21 tools, 21,563 chars, about 5.4k tokens (round 1: 16 tools, about 2.9k). `set_source` alone is 3.1k chars. `get_project` is still pretty-printed: 8,352 chars vs 2,862 compact (2.9x). Bow-tie and all-zero quads still return `ok surface 4`. `run_command "add-quad 2 evil ; remove 4"` still makes a surface named `evil ; remove 4`. Array `arguments` still gets `-32601`. Raw `{this is not json` still gets no reply (my client timed out after 5 s). `2026-07-28` still negotiates to `2025-11-25` while the README claims support up to 2026-07-28. `list` still says "Outline grid" for the `grid` pattern; `get_project` still says `"Virtual"`. |
| DB-a | Live edits must land on the editor undo stack | **Not tested** | Still only claimed (README; guide 12 says "one undo step (⌘Z)"). |
| DB-b | Clobber bug | **Still there** | See row 2. |
| DB-c | No undo offline | **Still there** | See row 1. Also, `--project` writes skip the editor's `show.backups` folder (guide 10). No backup dir appeared in my scratch folder. |

Score: 1 fixed, 1 partly, 4 not fixed, 1 worse. The thing I yelled loudest about (the save model) didn't move.

## 3. Task walkthrough

### Task 1: map a wall and a box with the projector guides (as an agent)

Goal in my words: "On P2, a wall on the left, a box front and a box top on the right, in plasma. Show me." Budget: 10 minutes.

1. `help` comes back with the offline banner first: "offline: editing show.ron (saved after every change; nothing is shown on a projector)". That's my "what am I connected to" answered. Good.
2. `list`: `projector 2 'Projector 2'` with `2 Surface 2`. Separate numbering, finally. Both default surfaces now have different names too.
3. `set_guides on` → error: "guides only exist in the editor (lumencast); the player never shows them". Fine, it refuses. But I'm not in the player, I'm in file mode. Wrong noun.
4. `render_snapshot guides:true` → "projector guides only exist in a running editor; render without them". Clear.
5. Three `add_surface` calls with corners (wall, box front, box top as a skewed quad). Replies: `added surface 3/4/5`. Ids only, no shape back.
6. `set_look surface 3` with plasma, orange/purple, speed 0.3 → `ok surface 3` ×4. I have to `list` to believe it.
7. `list`: box front came up as **Pulse** and box top as **Outline grid**, which I never asked for. Default patterns still cycle.
8. `render_snapshot target 2` → `t1_1.png`, 0.70 s on the first call (round 1 was 60 ms). Geometry is exactly what I sent. The skewed top sits right on the front.

The projector guides themselves I only saw in screenshots. `23_projector_corner_drag.png` is what I'd want on the wall: TL/TR/BR/BL labels in the corner colours, a crosshair, `X 1205 Y 1000` in pixels. The corner order matches `set_points` (TL TR BR BL), so a human and an agent are talking about the same corners. Nice. An agent can turn them on with `set_guides` in live mode, so a human can watch what Claude is placing. I couldn't test that.

### Task 2: trompe-l'œil window on the wall, masked object in front

1. `set_source surface 3 kind scene preset window` → `ok surface 3`.
2. `set_viewer distance 4 height 1.6` → `ok surface 3`. Then with `width 3 wall_height 2.5` → `ok surface 3` ×2.
3. Mask: no typed tool or field for it. I had to find it in the README: "make a mask with `run_command` `role 2 mask`". I added a 5-point polygon "Plant mask", then `run_command "role S6 mask"` → "ok surface 6 (a mask: pure black over every content surface of its projector)". That reply is the best one in the whole server: it tells the model what it just did.
4. `render_snapshot 2` → `t2_1.png`. A framed window onto a ringed planet and stars, with a black plant silhouette cut out of it. **Delight peak.** Three calls from a plain quad to something I'd actually put on a wall.
5. `render_snapshot room` → `t2_2.png`. Same problem as round 1: fixed camera, P1's test card in front of my window, the box faces mushed together, no labels, no viewer marker. As an agent I can't check the sweet spot.
6. Then I read guide 08 to see if I'd set the viewer right. Its first line: "**Coming before the show.** Depth illusions are planned, not in the app yet." It just rendered. Guide 12's tool table lists `set_source` as "`pattern`, `image` … or `camera`", with no `scene`, and has no `set_viewer`, `select_surfaces` or mask. A model fed the guide will tell the user this can't be done.

### Task 3: show day (lock, blackout, recovery)

1. `run_command "lock-show on"` → `unknown command`. Agents can't lock. That's fine, it's a human action (guide 10: Show view / ⌘L).
2. `blackout on` → "blackout on: all projectors"; snapshot is black (`t3_1.png`); `blackout off`. In file mode this does nothing real ("nothing is shown on a projector"), and guide 10 says Blackout is never saved. Harmless, but it says "ok" to an action with no effect.
3. `run_command "save"` → "show.ron is saved automatically after every change". Honest.
4. `run_command "quit"` → refused. Good.
5. Recovery: everything in guide 10 (autosave every 30 s, `show.backups` on Save and on Show, "Restore your work from 21:07?", **Revert calibration** per projector with Undo) is editor-only. My agent session writes straight into `show.ron` with no backup and no undo. So on show day the human has three safety nets and the agent path has none.
6. Locked Show and agents: guide 10 says the bottom bar reads "Agents: read-only". `10_show_locked.png` bottom bar says "All good". Either the screenshot predates it or the chip isn't there. Not tested live.

Time to first success: `new` to a correct snapshot in about 1 s of server time, maybe 2 minutes with me writing JSON. Tasks 1 and 2 done in about 15 calls. Undo was never available to cover a mistake.

### Confusion log

| # | Step | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | Task 1.3 `set_guides` | Error talks about "the player" while I'm in file mode | understanding | unsure | 1 | Yes, the meaning was clear |
| 2 | Task 1.6 `set_look` | `ok surface 3` ×4, no state echo | information | annoyed | 2 | Called `list` |
| 3 | Task 1.7 defaults | Unasked Pulse / Outline grid on new surfaces | understanding | annoyed | 2 | Would override with `set_look` |
| 4 | Task 2.3 mask | Core feature only reachable through `run_command` | selection | unsure | 2 | README hint |
| 5 | Task 2.5 room | Window hidden behind P1's test card; no viewer, no labels | information | unsure | 3 | No |
| 6 | Task 2.6 docs | Guide 08 says trompe-l'œil is "not in the app yet"; guide 12 omits scene/viewer | information | annoyed | 3 | Trusted the server, not the guide |
| 7 | Probe `"P2"` | `help` says ids can be `P2`, typed tools reject strings | coordination | annoyed | 2 | Used integers |
| 8 | **Clobber retest** | Human's plasma and surface 7 silently erased by my next `set_look` | **safety** | **defeated** | **5** | No: data lost again |
| 9 | Degenerate quad | All-zero corners → `ok surface 4`, no undo | safety | anxious | 4 | Re-sent the old corners by hand |
| 10 | `tools/list` | About 5.4k tokens, nearly double | efficiency | annoyed | 2 | n/a |
| 11 | Task 3.5 recovery | Editor has autosave, backups, revert; agent path has none | safety | anxious | 3 | My own `cp` |

- **Critical incident:** #8. Same as round 1, on purpose. I expected either a reload or "show.ron changed on disk". I got `ok` and a file with the human's work gone.
- **Best moment:** Task 2.4, the masked window snapshot.
- **Undo:** never available. I feared losing work and did lose (simulated) work.
- **Lag:** first snapshot 0.4–0.7 s; once 1.48 s right after `blackout on`. Later snapshots about 60 ms. Fine for an agent.
- **Mode confusion:** the same tool descriptions in live and file mode. `set_look` still promises "one undo step" in a mode with no undo.
- **Abandonment:** none within the budget.

## 4. New problems this update introduced

1. **Token bloat.** 16 → 21 tools, about 2.9k → 5.4k tokens on every session start. `set_source` (3.1k chars) and `set_react` (2.1k) are the fat ones. I'm still under the "47 tools = 141k tokens" horror ([S103](https://news.ycombinator.com/item?id=45917182)), but the trend is wrong.
2. **Docs contradict the product.** Guide 08 says trompe-l'œil is planned, guide README says "It is a plan, not a feature yet", yet `set_source scene` works and screenshots 18–21 show it. Guide 12's tool table is a release behind the README.
3. **Masks are second-class for agents.** You need `run_command "role N mask"` while the editor has a big **Mask** button (`01_default.png`). One `role` field on `set_look` or `add_surface` would do it.
4. **Agent indicator wording is all over the place.** README: `agent control: 127.0.0.1:7878`. Guide 12: `Control 127.0.0.1:7878`, plus "Agents: off" in Simple mode, which means "nothing is shown here, the control port is still listening". A chip that says "off" while the port is open is a lie to a security person. No screenshot shows any of these chips.
5. **Two safety models.** The editor got autosave, backups, revert calibration and a show lock; `--project` got none of it. The gap between "human edits" and "agent edits" got wider, not narrower.
6. Snapshots are heavier: the scene PNG was 464k base64 chars (about 340 KB). Image tokens go by pixels, so it's mostly transport, but my naive client buffers it all.

## 5. Targeted competitor check: TDMCP undo and consent

The feature that matters most to me is "can I undo the agent and do I know it's connected". I rechecked TDMCP's README: https://github.com/touchdesigner/tdmcp
- "Everything it does lands in TouchDesigner's undo stack, so Ctrl+Z reverses it", with optional confirm-before-delete.
- A consent panel "naming the client that is asking"; no control until you approve.
- "Authentication is on by default"; localhost-only by default.
- The network editor pans to what the agent touches and flashes it (amber for edits).
- 26 tools.

Versus Lumencast now: Lumencast has a smaller tool set and no code execution, and its show lock (agents read-only, Blackout still allowed) is something I didn't see in TDMCP's README. But TDMCP still beats it on consent, auth and flash-on-touch, and its undo works in every mode. Lumencast's file mode has none.

## 6. Peak–end retrospective

Peak: the window-to-space with a plant mask, three calls, correct on the first snapshot. End: I reran my clobber test hoping it'd fail and it erased the human's work exactly like last time. I closed the laptop thinking "they built a lot of nice stuff around the thing I said was broken". In a week I'll remember: **"agents can do trompe-l'œil now, and it still eats your file."**

What I'd tell a friend:
> lumencast update: P1/S1 ids are fixed and the agent can now do the trompe-l'œil window thing + masks, looked legit in the snapshot. tool list is ~5k tokens now tho. and --project mode STILL has no undo and STILL overwrites the file if anything else touched it, I lost a change the exact same way as last time. git copy only. also their guide says the illusion stuff "isn't in the app yet", ignore that, it is.

## 7. Pay / switch / recommend

- **Use next week?** Yes, same as before: scripted setups on a git-tracked copy. Now I'd add scene + mask setups, since that's the one thing no other MCP I use can do.
- **Pay?** Still a $5–10 tip, still only after undo and file-change detection. Not a subscription.
- **Switch?** It still adds a capability, it doesn't replace anything. The single change that flips me to "point it at the real show file" is unchanged: **refuse to write when the file changed on disk, and give file mode an undo/journal.**
- **Recommend: 7/10**, same as round 1. More worth recommending (scene + mask), same reason to hold back (data loss), slightly more tokens.

What changed in my answer: nothing in the verdict. It changed in what I'd use it for.

## 8. Rubric scores

| Dimension | R1 | R2 | Evidence for R2 |
|---|---|---|---|
| First impression (locked) | 4 | 4 | §1: split ids at first glance; offset by a nearly doubled tool list |
| Clarity | 3 | 3 | Better: P1/S1 (Task 1.2), the mask reply (Task 2.3), the display-not-connected warning. Worse: `ok` ×4 (#2), guide 08 contradicting the server (#6), `P2` in help but not in tools (#7) |
| Learnability (initial) | 4 | 4 | Tasks 1–2 in about 15 calls; one stall finding the mask (#4) |
| Efficiency / power | 4 | 4 | Scene + mask from an agent (Task 2.4), which Resolume's MCP can't come close to; minus 5.4k-token start (#10) and `get_project` 2.9x |
| Sense of control and safety | 2 | 2 | #8 data lost again, #9 zero quad accepted, no undo. Plus: show lock read-only for agents (guide 12, not tested) |
| Feedback and responsiveness | 4 | 4 | Correct snapshots every time (`t1_1.png`, `t2_1.png`); first snapshot 0.7 s; room view still useless for checking (#5) |
| Delight / expressiveness | 3 | 4 | Task 2.4: I wanted to try the other four presets right away |
| Trust / show-readiness | 2 | 2 | #8 and #11. The show lock might make it a 3 live; not tested, so I won't score it |
| Results worth effort | 4 | 4 | A masked illusion in three calls |
| Likelihood to recommend | 7 | 7 | §7 |

## 9. Top 5 changes now

1. **Detect external file changes in `--project` mode.**
   Why: incident #8, reproduced twice across two rounds; the human's surface 7 vanished.
   Fixed when: my `clobber.py` gets `show.ron changed on disk since this session loaded it; call reload or pass force`, or an auto-reload, and surface 7 survives.
2. **Undo and history in file mode, plus backups like the editor's.**
   Why: `undo` → `tool not found` (`t3.out`); a zero-area quad accepted (#9); `--project` writes skip `show.backups` (Task 3.5).
   Fixed when: `set_points` → `undo` → `get_project` shows the old points, `history` lists agent steps, and a `show.backups/` copy appears before the first agent write.
3. **Return state, not "ok".**
   Why: `ok surface 3` ×4 (#2); `there is no projector 5` without the valid ids.
   Fixed when: every mutation returns the changed object as compact JSON in `structuredContent` with an `outputSchema`, and bad-id errors list the valid ids and names.
4. **Make the docs match the server and make masks first-class.**
   Why: guide 08 and the guide README say trompe-l'œil isn't in the app; guide 12's tool table lacks `scene`, `set_viewer`, `select_surfaces` and masks (#6); masks need `run_command` (#4); the README claims 2026-07-28 support but negotiates 2025-11-25.
   Fixed when: guide 08 has no "Coming" banner for what ships, guide 12 lists every tool `tools/list` returns, `add_surface`/`set_look` take `role: "mask"`, and the version claim matches the handshake.
5. **Token diet and input sanity.**
   Why: 5.4k-token tool list (#10), `get_project` 2.9x bloated, bow-tie and zero quads accepted, `"P2"` rejected despite `help`.
   Fixed when: `tools/list` is back under about 3.5k tokens (move long examples into a `lumencast://guide` resource), `get_project` is compact with an optional projector filter, degenerate quads are refused, and `"P2"` / `"S4"` work in typed tools.

Dropped out of the top 5 but still open: a consent prompt naming the client, auth, and a room snapshot with `highlight`, `camera` and labels.

## 10. Plan feedback (plans, not shipped)

- **Cues:** expose `list_cues`, `record_cue` and `go` as typed tools that return the cue list. Keep `go` refused for agents while the show is locked, the same way edits are now. An agent firing GO mid-show is my nightmare.
- **Crossfades:** give `render_snapshot` a `time` or `frames` parameter before crossfades ship, or no agent can check a fade.
- **MIDI / phone remote and the sensor bus:** INTERACTIVE_SPACE.md has UDP 9100 plus a WebSocket "for browsers and phones". That's network, not loopback. The current "no authentication" stance doesn't survive that: pair devices with a code, and default to off.
- **Calibration and camera:** keep camera consent human-only, as now. An agent should be able to read calibration error numbers, not grant access.
- **People effects:** a single PNG can't show "follows a person". Plan an agent-readable view of tracked people (positions as JSON) next to the effect.

## 11. Deal-breakers left today

- **The clobber bug.** Still there, reproduced. I won't point an agent at a file the editor or git also touches.
- **No undo in file mode.** Still there. Fine for me under git; a deal-breaker for handing it to a non-git friend.
- **Live undo per agent command:** still claimed and still untested by me. If it doesn't hold, I'm out.
- Not deal-breakers: no code execution, loopback-only `--connect`, `quit` refused, and now the show lock making agents read-only. Those are why I keep coming back.
