# Alex Rivera reviews Lumencast (mostly via its MCP server)

Persona letter: f. The brief gives no order rule for f, so I tested Lumencast hands-on first and then wrote up the competitors. The competitor notes come from my day-to-day use as described in the persona card, checked against their current docs (URLs cited). I did not re-install any competitor for this review.

Scratch work (scripts, JSON-RPC transcripts' inputs, snapshots): `/private/tmp/claude-501/-Users-rybosafar-visaguy/d5753e99-fe01-41f2-893e-62af77389d66/scratchpad/reviews/alex/`

---

## 1. Persona card

I'm Alex, 29. Backend dev by day; generative visuals and small installs at night. I live in Claude Code. I've got Blender MCP, TDMCP and the Resolume MCP wired up, plus Figma MCP at work. My home studio has one projector and a test wall, and sometimes I help friends at gigs. I pay for tokens myself, so I count them. I want free or cheap, ideally open source, so I can add the tool I'm missing. I've been burned twice. An agent in a TD session "confidently hallucinate[d] an explanation" ([S94](https://starlog.is/articles/ai-agents/mcpblender-ableton-mcp)) for a network it had silently broken. And a Blender script nuked a scene I hadn't saved, because the server just runs whatever Python the model writes. My bar is "think of it as a very bright intern" ([S86](https://news.ycombinator.com/item?id=50443618)): I need to see what it did, check it, and undo it. "MCP tool design is UX design" ([S95](https://wolfie.gg/case-study/ableton-mcp)). Time budget: 30 minutes before I decide whether this goes in my `~/.claude.json` for good.

- Hardware: MacBook Pro (Apple silicon), one projector (not used today, since I stayed in offline mode).
- Habits: (1) first call is `tools/list`, and I count the tokens; (2) I ask "what am I connected to?"; (3) Cmd+Z in the host app after every agent change.
- Knowledge limits: I know MCP, JSON-RPC and JSON Schema cold. I know the projection words from Resolume (slice, warp, output) but not the calibration words (structured light, edge-blend gamma).

## 2. Locked 10-second first impression (before any task)

What I saw first: the `lumencast-mcp` README tool table, the `tools/list` reply, and screenshot `01_default.png`.

- Gut: "Sixteen typed tools, one of them returns a PNG, coordinates are 0..1. Someone has actually used an agent before."
- Three words: **clean, obvious, toy-like** (the screenshot is a test card on black, with 7 built-in patterns and no media).
- First move: `list`, then `add_surface` and `render_snapshot`.
- Show-ready? **Unsure.** There's no consent prompt or activity log in the README, and the control port is unauthenticated by design.
- First-impression score: **4/5 (locked).**

## 3. Task walkthrough: think-aloud and confusion log

**Goal (my words):** "Map the left half of the wall on projector 2 as a blue pulsing surface and show me what it looks like." Then poke at it like an agent that gets things wrong.
**Setup:** `lumencast-cli new show.ron --projectors 2` at 18:17:43. A 90-line Python stdio client (`mcpc.py`, run with `python3 -I`) spawns `lumencast-cli mcp --project show.ron`.

### Steps

1. **initialize.** Reply in 10 ms. `serverInfo` is lumencast 0.1.0, capabilities are `tools` only, and `instructions` explain the 0..1 coordinates and the list → change → render_snapshot loop. It says "This server is offline: editing show.ron (saved after every change; nothing is shown on a projector)." Good. That answers my "what am I connected to?" before I even ask.
2. **tools/list.** 16 tools, 11,463 chars, about 2.9k tokens. Compare "47 tools = 141k tokens" ([S103](https://news.ycombinator.com/item?id=45917182)). Names are verbs (`add_surface`, `set_look`, `set_points`, `render_snapshot`), schemas are typed (uint32 ids, 3-element colour arrays, `quad`/`polygon` enum), and descriptions carry worked examples ("blue = [0, 0.3, 1]"). Read-only tools have `readOnlyHint` and removals have `destructiveHint`. No resources, no prompts. Honestly the best tool list I've seen on a creative-tool MCP.
3. **list.** I expected projector 2 to be id 2. What I got: `projector 1 'Projector 1'`, `2 Surface 1`, `projector 3 'Projector 2'`, `4 Surface 1`. Ids are global across projectors and surfaces, so "Projector 2" is id **3** and id 2 is a surface. Both surfaces are named "Surface 1".
4. **add_surface projector=2** (what a model would do after reading "projector 2"). Reply: `there is no projector 2`, isError true. Correct, but it doesn't say "projectors are 1 and 3; 'Projector 2' is id 3." A model has to call `list` again and reason it out.
5. **add_surface projector=3, name "Left half", points [[0,0],[0.5,0],[0.5,1],[0,1]].** Reply: `added surface 5`. `list` then shows its pattern as **Stripes**, which I never asked for. Later new surfaces came up as Pulse and "Outline grid". The default pattern cycles, and nothing in the tool description says so.
6. **set_look surface 5, pattern pulse, color [0,0.3,1].** Reply: `ok surface 5\nok surface 5`, the same line twice. With speed added it said it three times. That's just the internal batch leaking through. It doesn't echo the new state.
7. **render_snapshot target 3.** **60 ms**, an image block (1280x720 PNG, about 120 KB base64) plus the text "projector 3 output (1920x1080, shown at 1280x720)". The left half is blue, the old Rings surface is visible on the right, and the coordinates are exactly what I asked for. **First success at 18:18:28, 45 s after `new`** (with a client I'd already written; I didn't test `claude mcp add` plus a restart).
8. **render_snapshot "room".** 20 ms. A 3D room with two yellow projector frustums, the test card from projector 1, the rings, and a cube. My blue left half is basically **invisible**: it's buried behind projector 1's test card. The frustums aren't labelled, and I can't move the camera. To see my surface in the room I had to hide surfaces 2 and 4 and switch to `solid` (`s8_4.png`). Then a clear blue panel appears on the back wall and the cube.
9. **The pulse snapshot** (`s8_1.png`) is a dark navy rectangle with visible vignette banding. Two snapshots in a row have different hashes, so time moves, but one frame can't show "pulsing". A model seeing navy will "fix" the colour to be brighter. There's no `time` or `frames` parameter.

### Error probing (each call against the real server)

| Input | Reply | Verdict |
|---|---|---|
| `set_look opacity 5` | `opacity must be between 0 and 1, got 5` | Great |
| `pattern "sparkle"` | `unknown pattern "sparkle"; choose one of: testcard, solid, ...` | Great, lists the options |
| `pattern "Pulse"` | ok | Fine (case-insensitive) |
| `color [2,0,0]` / `[0,0.3]` / `"blue"` | range error / `failed to deserialize parameters: invalid length 2, expected an array of length 3` / `invalid type: string "blue"` | OK. Serde-speak, but a model can parse it |
| `pattern plasma` + `opacity 7` | rejected, plasma not applied | Atomic, good |
| `set_look` with only `surface` | `set_look needs at least one of: ...` | Great |
| surface 999, surface 1 (a projector id), surface `"5"` (string) | `there is no surface 999/1`, `expected u32` | OK, but no list of valid ids |
| `set_points` with 3 points on a quad / x=5 | `a quad needs exactly 4 points, got 3` / `point 1 x must be between -0.5 and 1.5, got 5` | Great |
| `set_points` bow-tie `[[0,0],[1,1],[1,0],[0,1]]` | **`ok surface 5`** | Bad: self-intersecting quad accepted |
| `set_points` `[[0,0],[0,0],[0,0],[0,0]]` | **`ok surface 5`** | **Bad: surface collapsed to a point, my mapping gone (`s5_2.png`), no undo** |
| `move_surface dx 3`, `set_resolution 10x10`, render target 99 / -1 / "projector 2" | clear range or "no projector" errors | Good |
| `render_snapshot "Room"`, `"3"` (string) | accepted | Forgiving, good |
| `set_output display "EPSON PJ"` (not in `list_displays`) | `ok projector 3` | No warning that this display isn't connected |
| `add_surface name "3rd window"` | accepted | Schema says names "must not start with a number"; the doc and the code disagree |
| `add_surface name "a ; remove 4"` | `name must be plain text on one line without ';'` | Good |
| `run_command "add-quad 3 evil ; remove 4"` | `added surface 7`, named **`evil ; remove 4`** | The escape hatch skips the name rule the typed tool enforces. Not executed, but inconsistent |
| `run_command "list\nremove 4"` | `line must be a single line of at most 4096 bytes` | Good |
| `run_command "batch pattern 6 plasma ; pattern 999 solid"` | error, surface 6 unchanged | All-or-nothing works |
| `run_command "quit"` | `stopping the player is not allowed from an agent` | Good |
| `run_command "snapshot 1 /abs/path/keep.png"` | `use the render_snapshot tool to see the output` | Good: no file-write primitive for agents |
| `run_command "undo"` / tool `undo` | `unknown command 'undo'` / JSON-RPC `-32602 tool not found` | **No undo at all in offline mode** |
| Raw `{this is not json` | no reply at all (no -32700); server stays alive | Spec nit; my naive client hung for 2 minutes waiting |
| `tools/call` with `arguments: [1,2]` | `-32601 "tools/call"` (method not found) | Wrong code; should be -32602 invalid params |
| `initialize` with `2026-07-28` | negotiates `2025-11-25` | The README says it supports up to 2026-07-28 |
| `lumencast-cli mcp` with nothing running | exits 1 with a really good 3-option hint | Good text, but in Claude Desktop it lands in a log file the user never sees |
| `--connect 192.168.1.20:7878` / `example.com` | `is not on this computer; only 127.0.0.1 / localhost can be used` | Exactly what I want |

### The state-drift test (my biggest fear)

I kept one MCP session open, then ran a human edit from a terminal: `lumencast-cli exec show.ron "pattern 4 plasma" "add-quad 1 human-edit"`. The open session's `list` **still showed the old state**. Its next `set_look` wrote its stale copy back to the file, and **the human's plasma change and the new surface 8 were silently gone.** This is the "[the agent] could not read enough back to understand what it had already done" failure ([S91](https://wolfie.gg/case-study/ableton-mcp)), and worse: it erases the human's work. It will happen the first time someone has the file open in the editor, or does a `git checkout`, while an agent session is running.

### Confusion / incident log

| # | Step / element | What happened | Barrier | Emotion | Int. | Recovered? |
|---|---|---|---|---|---|---|
| 1 | `list` output | "Projector 2" is id 3; id 2 is a surface | understanding | annoyed | 3 | Yes, after reading the ids |
| 2 | `add_surface projector=2` | `there is no projector 2`, with no valid ids offered | information | unsure | 2 | Re-read `list` |
| 3 | New surface defaults | Stripes, then Pulse, then "Outline grid", unasked | understanding | unsure | 2 | Overrode with `set_look` |
| 4 | `set_look` reply | `ok surface 5` repeated 2–3 times, no state echo | information | annoyed | 2 | Called `list` / `get_project` to verify |
| 5 | Room snapshot | My surface hidden behind projector 1's test card; frustums unlabelled; fixed camera | use | unsure | 3 | Hid other surfaces and switched to solid |
| 6 | Pulse snapshot | A single dark-navy frame; can't verify "pulsing" | information | unsure | 3 | No; just trusted it |
| 7 | Three vocabularies | Input `testcard`, `get_project` says `TestCard`, `list` says `Test card` / `Outline grid`; target `virtual` in, `"Virtual"` out | coordination | annoyed | 2 | Guessed |
| 8 | `get_project` | Pretty-printed with one number per line: 3,597 chars vs 1,246 compact (2.9x the tokens) | efficiency | annoyed | 2 | Used `list` instead |
| 9 | **Degenerate `set_points`** | All-zero quad accepted with "ok"; mapping destroyed; no undo | **use / safety** | **anxious** | **4** | Only because I'd `cp`'d the file |
| 10 | Undo | `undo` tool and command don't exist in offline mode | safety | anxious | 4 | No |
| 11 | **External edit clobbered** | A stale in-memory project overwrote a human's change | **safety** | **defeated** | **5** | No: data lost |
| 12 | Malformed JSON | No error reply; my client blocked for 2 minutes | coordination | annoyed | 2 | Killed it; added timeouts |
| 13 | Root `README.md` | Doesn't mention MCP at all (only "Bring your own AI (in progress)") | information | unsure | 2 | Found it via the crate README |
| 14 | `set_output display "EPSON PJ"` | Accepted with no "not connected" warning | information | unsure | 2 | n/a (offline) |

- **Most confusing moment (critical incident):** #11. I ran `list` in the agent session after the terminal edit and expected the plasma surface and "human-edit". I saw the old list. The agent's next harmless opacity change wrote that stale world back to disk.
- **Best moment (delight peak):** step 7. `render_snapshot` returned a correct 1280x720 PNG in 60 ms, sized so it doesn't blow my context, with a caption saying the real resolution. That's the loop I want: change, look, adjust.
- **Undo / fear:** offline mode has no undo, and the README says so ("keep a copy (or use version control)"). I did fear losing work, and I did lose (simulated) human work. Live editor undo per agent command is claimed but **not tested** (I didn't open the GUI).
- **Lag:** none. Every call took under 100 ms, and snapshots took 20–60 ms.
- **Mode confusion:** the default `mcp` mode (live) and `--project` (offline) have very different safety properties: undo vs none, auto-save vs host save. The tool descriptions are identical in both; only `instructions` and `help` say which mode you're in. `set_look` even promises "all in one undo step" while running in a mode with no undo.
- **Abandonment:** none within the 30 minutes. I finished the task in about 2 minutes and spent the rest probing.

## 4. Competitors

**Resolume Arena MCP (official, 7.26+)**: https://resolume.com/support/en/mcp-servers, demo https://www.youtube.com/watch?v=tTNDtI5N_9g
- Better: a one-click `.mcpb` install for Claude Desktop, with no compiling. Huge for my non-dev friends.
- Worse: it "cannot create or modify slices and screens in the advanced output". The one thing I'd want an agent for in a mapping tool, it can't touch. Resolume themselves say you'll "quickly run into tool limits" in Claude Chat and recommend Opus because smaller models "make more mistakes". It's composition chores (find non-DXV clips), not mapping. The docs say nothing about undo, consent or images back.
- Versus Lumencast: Lumencast wins on scope. `add_surface` and `set_points` *are* the mapping, and Resolume's server can't do them at all.

**TouchDesigner TDMCP (Derivative)**: https://github.com/touchdesigner/tdmcp
- Better, and this is the bar: "Every change the agent makes is an undo step", an optional confirm-before-delete, **a consent panel naming the client** ("Nothing gets control until you allow it there"), auth on by default, localhost by default, the network editor "pans to and flashes what the agent touches", operator image capture, `get_docs`, and installable skills. The quickstart literally opens with "What TouchDesigner project am I connected to?"
- Worse: 26 tools including `execute_code` (arbitrary Python; their own advice is to treat a connection "as you would a shell on your machine"). Without skills, "Claude really does not understand TouchDesigner" ([S45](https://forum.derivative.ca/t/i-created-a-touchdesigner-mcp-server/747858)). Public beta.
- Versus Lumencast: Lumencast's tool surface is smaller and safer (no code execution). But TDMCP is miles ahead on consent, the activity highlight, undo in all modes, and auth.

**Blender MCP (community `mcp-for-blender`, plus Blender Lab's official server)**: https://github.com/ahujasid/blender-mcp, https://mcpplaygroundonline.com/blog/blender-mcp-server.md
- Better: a one-line `uvx` / `curl | sh` installer. `get_scene_info` gives a compact read-back with field selection. `look` returns viewport, camera, **multi-angle and animation frames**, exactly what Lumencast's single-frame room view lacks.
- Worse: `execute_blender_code` runs arbitrary Python, "ALWAYS save your work before using it", and the socket has "no authentication or encryption". It collects anonymous telemetry by default. I've lost a scene to this.
- Versus Lumencast: Lumencast's "no code execution, typed tools only" is a real reason to trust it more. Blender's multi-view `look` is the feature I'd steal.

**Figma MCP**: https://help.figma.com/hc/en-us/articles/32132100833559-Guide-to-the-Figma-MCP-server, https://developers.figma.com/docs/figma-mcp-server/tools-and-prompts/
- Better: token discipline is designed in. `get_metadata` is "a lightweight XML outline" for large files, an invalid node id error **includes the valid list**, and `whoami` is the "what am I connected to" call.
- Worse: a cloud account and plan gates ("20 tool calls per month" on Starter/View seats), and 30+ tools.
- Versus Lumencast: Lumencast is local with no account, which I love. It should copy "invalid id → here are the valid ids" and a compact read-back.

**What I'd lose by switching:** nothing. Lumencast isn't replacing Resolume or TD for me; it's the first mapper an agent can actually map in. **Is the gain big enough?** Only for setup chores. Not live, until there's undo everywhere and the clobber bug is gone.

## 5. Peak–end retrospective

The peak was the 60 ms snapshot that matched exactly what I asked for. The end was bad: in the last 10 minutes I found that offline mode has no undo, accepts a quad collapsed to a point, and silently overwrites edits made outside the session. I closed the laptop thinking "nice API, I'm only using it on a git-tracked copy". In a week I'll remember: **"the best-designed tool list of any mapping MCP, with a save model that can eat your work."**

**What I'd tell a friend:**
> tried lumencast's MCP, it's legit the first mapper where the agent can actually draw surfaces. 16 tools, ~3k tokens, render_snapshot gives you the PNG in like 60ms so claude can check its own work. BUT in --project mode there's no undo and it'll happily overwrite the file if you edit it elsewhere at the same time — I lost a change that way. use it on a git copy, don't point it at your show file.

## 6. Pay / switch / recommend

- **Use again next week?** Yes, for scripting repeatable set-ups ("three boxes, slow plasma in brand colours") on a test file under git, then opening it in the editor.
- **Pay?** It's free and GPL, which is why I'm here. I'd tip $5–10 on Buy Me a Coffee once undo and file-change detection land. I would not pay for a subscription.
- **Switch?** It doesn't replace anything in my stack; it adds a capability. The single change that would flip it to "I'd point it at a real show file": **undo/history in every mode plus refusing to write when the file changed on disk.**
- **Likelihood to recommend: 7/10.** A passive. The tool design deserves 9; the data-loss path takes it down.

## 7. Rubric scores

| Dimension | Score | Evidence |
|---|---|---|
| First impression (locked) | 4 | §2: 16 typed tools, an image-returning render, about 2.9k tokens |
| Clarity | 3 | Good errors (sparkle lists the patterns, opacity range) but incidents #1, #4 and #7 (id 3 = "Projector 2", "ok" ×3, three pattern vocabularies) |
| Learnability (initial) | 4 | Task done in 45 s and about 6 calls; one stall (#2 wrong projector id) |
| Efficiency / power | 4 | Maps surfaces, which Resolume's MCP cannot; 20–60 ms snapshots; but `get_project` is 2.9x bloated (#8) and there's no multi-frame or room camera |
| Sense of control and safety | 2 | #9 degenerate quad accepted, #10 no undo, #11 external edit clobbered. Positives: no code execution, loopback-only `--connect`, `quit` refused, atomic batch |
| Feedback and responsiveness | 4 | Step 7: instant, correct PNG with a resolution caption. Docked from 5 by #5 (room hides the surface) and #6 (one frame can't show pulse) |
| Delight / expressiveness | 3 | The snapshot loop is satisfying; 7 built-in patterns and no media meant I stopped once the task was done |
| Trust / show-readiness | 2 | #11 is a data-loss path; no consent prompt or activity log in live mode; unauthenticated control port (by the README's own admission). Live undo not tested |
| Results worth effort | 4 | About 2 minutes to a mapped, verified surface from the terminal |
| Likelihood to recommend | 7 | §6 |

## 8. How I would want it to look and work

**The MCP surface (my main screen is the tool list):**
- **Keep it small.** 16 tools is right. Add at most these: `undo`, `redo`, `history` (last N agent steps with ids), `whoami` / `status` (mode, file, host, undo depth, whether the file changed on disk), and `rename`. Fold `list_displays` into `status`.
- **Every mutating tool returns the new object** as compact JSON (and `structuredContent` with an `outputSchema`), for example `{"surface":{"id":5,"name":"Left half","projector":3,"points":[...],"pattern":"pulse","color":[0,0.3,1]},"undo_id":17}`. Drop the "ok surface 5 ×3".
- **Errors that hand back the fix:** `there is no projector 2 — projectors: 1 "Projector 1", 3 "Projector 2"`.
- **One vocabulary:** `testcard` everywhere (input, `get_project`, `list`); `"virtual"`, not `"Virtual"`.
- **Address projectors by name or index:** accept `projector: "Projector 2"`, or give surfaces and projectors separate id spaces (`p2`, `s5`).
- **Geometry sanity:** reject self-intersecting or zero-area quads (`quad is self-intersecting (TL/TR swapped?)`), or accept them with a warning field.
- **Verification views:** `render_snapshot {target, time?, frames?}` returning a 4-frame contact sheet for animated patterns. For the room: `camera: "front" | "from_projector:3" | "top"`, `highlight: surface_id` (dim everything else), and labelled frustums ("P1", "P2").
- **Offline mode tells the truth:** check the file's mtime/hash before every write. If it changed, reload or refuse: `show.ron changed on disk since this session loaded it; call reload or pass force`. Keep a journal (`show.ron.history/`) so `undo` works offline too.
- Annotate `set_points` / `set_look` with `idempotentHint: true`, and `remove_*` / `set_points` with `destructiveHint` (set_points replaces geometry).
- Compact `get_project` (no pretty-printing), plus an optional `projector` filter.
- Prompts or resources: one `lumencast://guide` resource with mapping vocabulary (a quad corner order diagram, "facade window" examples), so a model doesn't guess.

**The editor in live mode (what I'd want on screen while an agent drives):**
- A **consent banner** the first time a client connects ("Claude Code wants to control this show. Allow / Allow read-only / Deny").
- An **Agent activity strip**: every agent step listed with an undo button; surfaces the agent just touched flash in the canvas and in the room.
- Status bar: `agent: Claude Code (connected, 12 changes)` in green, or `agent control off` in grey. In screenshot `01_default.png` the status bar shows only "Ready. Drag the coloured corners to fit your wall." I saw no `agent control: 127.0.0.1:7878` indicator, though the harness may have turned it off.
- Show-day safety: a **"Lock show (agents read-only)"** toggle next to Blackout.

```
+--------------------------------------------------------------------------------------+
| New Open Save | Undo Redo | Map surfaces  3D room  Advanced |  [LOCK SHOW]  [BLACKOUT] |
+-----------------------+-----------------------------------------------+--------------+
| Projectors            |                                               | AGENT        |
|  [P1] [P2*] +Add      |     +-----------------------------------+     | Claude Code  |
|  Output: Virtual  v   |     |#########|                         |     | (allowed)    |
|                       |     |#########|   ( rings )             |     |--------------|
| Surfaces (P2)         |     |#Left####|                         |     | 18:18 add    |
|  [x] s4 Rings         |     |#half####|                         |     |  s5 "Left    |
|  [x] s5 Left half  *  |     |#########|  <- flashes when agent  |     |  half"  [undo]|
|                       |     |#########|     touches it          |     | 18:18 look   |
| Look                  |     +-----------------------------------+     |  s5 pulse    |
|  pulse  [blue][  ]    |                                               |  blue  [undo]|
|  speed 1.0  size 1.0  |                                               | 18:19 snapshot|
|                       |                                               |  P2 (viewed) |
+-----------------------+-----------------------------------------------+--------------+
| Ready | agent: Claude Code connected, 2 changes (undo-able) | 127.0.0.1:7878 | 60 fps  |
+--------------------------------------------------------------------------------------+
```

**Onboarding for agent users:** put an "AI agents (MCP)" section in the **root** README with the one-liner, and ship a prebuilt binary or `cargo install lumencast-cli` so I'm not compiling a wgpu workspace (build time not tested). The README's example prompts are good; add the first prompt TDMCP uses: "What Lumencast project am I connected to?"

## 9. Top 7 changes ranked by impact for me

1. **Undo/redo/history in every mode, exposed as tools.**
   Why: incidents #9 and #10. The degenerate `set_points` destroyed a mapping with "ok"; `undo` returned `tool not found`. The README's answer is "keep a copy".
   Fixed when: `--project` mode, `set_points` → `undo` → `get_project` shows the old points, and `history` lists the step.
2. **Never overwrite a file that changed on disk.**
   Why: #11. A terminal `exec` edit (plasma plus surface 8) was silently erased by the agent's next `set_look`.
   Fixed when: the same test returns an error or auto-reloads, and the human's surface 8 survives.
3. **Mutations return the resulting state; errors list valid ids.**
   Why: #2 and #4, `there is no projector 2` and `ok surface 5\nok surface 5`.
   Fixed when: `add_surface` returns the full surface JSON (with `structuredContent`), and a bad id error names the valid ids and names.
4. **Fix projector addressing.**
   Why: #1. "Projector 2" is id 3, and id 2 is a surface. Every model will get this wrong on the first try.
   Fixed when: `projector: "Projector 2"` or `2`-as-index works, or ids are prefixed by type.
5. **Better visual verification: animation frames and a usable room view.**
   Why: #5 and #6. The pulse looks like a static navy block; in the room my surface was hidden behind another projector's test card, with no labels and no camera control.
   Fixed when: `render_snapshot {target: 3, frames: 4}` shows the pulse cycle, and `{target: "room", highlight: 5, camera: "front"}` makes my surface the obvious thing in frame, with P1/P2 labels.
6. **Live-mode consent, an activity log, and optional token auth.**
   Why: compared with TDMCP's consent panel and flash-on-touch; the README admits "no authentication, so any program running as a user on the same computer can send commands."
   Fixed when: the first connect shows an Allow/Deny prompt naming the client, agent steps appear in an editor list with per-step undo, and a "lock show" toggle makes agents read-only.
7. **Consistency and token hygiene.**
   Why: #7 and #8 (three pattern vocabularies, `get_project` 2.9x bloated); the bow-tie quad accepted; `run_command` allows `;` in names while `add_surface` refuses it; array arguments return -32601; malformed JSON gets no -32700; 2026-07-28 negotiates down to 2025-11-25 despite the README.
   Fixed when: one enum spelling end to end, compact JSON, a self-intersection check, the same name validation on both paths, correct JSON-RPC error codes, and README claims that match the negotiated version.

## 10. Deal-breakers that would make me abandon it today

- **If live-mode edits do not land on the editor's undo stack** (claimed in the README, not tested by me), I'm out. "MCP edits are not always undoable" ([S101](https://greenlitbooks.com/field-notes/is-epic-unreal-mcp-safe)) is why I left another tool.
- **The clobber bug (#11)**, if I can't trust it alongside the editor or git. Right now I'd only run `--project` on a throwaway copy, which defeats "edit my show file without the app".
- **No undo offline (#10).** Tolerable under git, but it's a deal-breaker for handing this to a friend who doesn't use git.
- Not deal-breakers, noted: no cloud account needed, no arbitrary code execution, and `--connect` refuses non-loopback addresses. Those three are why I'm still here.
