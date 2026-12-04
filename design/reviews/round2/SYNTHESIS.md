# Persona review round 2: synthesis (5 Dec 2026)

Six personas re-tested the build after the show-safety, guides, selection, trompe-l'œil and editor-polish work. Each one scored their own round-1 complaints. They tested through screenshots, the guide and the CLI; nobody tested on live hardware.

## Scores
| Persona | First impression | Recommend | Verdict |
|---|---|---|---|
| Priya (student) | 3 → 4 | 5 → 7 | Would switch from TouchDesigner for her open day if someone builds it for her. Did all 3 tasks in 28 min (quit at 25 min in round 1). |
| Diego (VJ) | 2 → 3 | 3 → 5 | Would use it for a bar or lobby job; not yet for club sets (no Spout/NDI/video/MIDI). |
| Tomasz (installer) | 3 → 4 | 3 → 5 | Usable for a single-projector job, with Resolume as backup; not for blended multi-projector work. |
| Helen (producer) | 3 → 4 | 3 → 5 | Would use it for a one-night event with a technician present; not for a permanent gallery (no autostart). |
| Kenji (TD power user) | 3 → 4 | 5 → 6 | Better, but still a bookmark: no Spout/Syphon/NDI, and the headless player isn't unattended-ready. |
| Alex (agent dev) | 4 → 4 | 7 → 7 | Unchanged: the file-mode clobber bug and missing undo are still there. |

**Most praised:**
1. Projector-side guides: labelled corners, full crosshair, live X/Y readout on the real output. Kenji thinks this may be ahead of MadMapper.
2. Show-day safety: Show lock, Blackout not saved, autosave/backups/restore, Revert calibration, plain-words missing-display bar.
3. The trompe-l'œil "Window to space" seen from the viewer (Helen's and Priya's peak moment).

## Everyone hit the same new problem
**The docs contradicted the app** (trompe-l'œil marked "not in the app yet", wrong eye height, incomplete command list). This is fixed in main (2e07d96): the guide catch-up landed after the reviews ran. The command-language block in 11-command-line.md should still be generated from the binary, like the shortcuts page.

## Ranked changes

### P0: before the show (15 Dec)
1. **Show view must be honest.** It said "All good" while an output's preview was closed, during Blackout, and with an unsaved "Untitled" project. Health in Show must list closed or missing outputs and blackout state, and warn before entering Show with unsaved changes. Hide or disable the "Guides on projector" switch in Show, since guides never show there. (Priya, Tomasz, Helen, Diego, Alex)
2. **Video playback in the editor.** The engine exists (lumencast-video); wire it in. It's in the people-effects job. (Helen, Priya, Tomasz, Diego)
3. **MIDI and OSC triggers.** Being built in the cues job, together with the phone remote. (Diego, Kenji)
4. **Reject or warn on folded (self-crossing) and collapsed quads.** Today the CLI says "ok" and the surface disappears. (Priya, Alex)
5. **CLI replies must not lie.** `blackout on` says "saved" although blackout is runtime-only. `send` reports a timeout as "rejected"; give it its own message and exit code. (Helen, Tomasz, Priya, Kenji)
6. **⌘L vs L.** Surface lock (L) and show unlock (⌘L) are one modifier apart, and ⌘L skips Hold to unlock. Make ⌘L also require a hold or a confirmation. (Diego)
7. **Mask feather and grow,** for soft edges around objects. (Tomasz)
8. **Small UI bugs:**
   - camera-error buttons cut off by the bottom bar (screenshot 15);
   - the guides test images show the X/Y readout far from the crosshair (check whether the test or the placement is wrong);
   - the Room preview draws a default box the user never made, paints box faces on the wrong planes or twice, and has no box-size field. (Priya, Tomasz, Kenji, Diego)
9. **Plain words:** "Fit to raster" → "Fill the output", "Make content" → "Make normal surface", "Punch" → "Contrast". Group the about-20-item right-click menu. (Priya)
10. **One-click crash recovery into Show:** "Restore and go back to Show" in the recovery bar. Full autostart is P1. (Helen)

### P1: before Product Hunt (January)
- **Downloadable signed and notarised Mac app**, so the camera prompt works without the bundle script. Needs an Apple Developer ID, which is the founder's call. Then Windows/Linux installers. (Priya, Helen, Tomasz)
- **Unattended mode:** launch at login, open the last show, auto-restore, go straight to locked Show, relaunch on crash, and a "Test cold start" button. For the headless player: a log file, a blacked-out start with fade-in, and Esc locked. (Helen, Kenji, Tomasz)
- **Spout/Syphon/NDI** as a Stream source, with a crop rectangle. (Kenji, Diego)
- **Edge blending** for overlapping projectors, with automatic blending from the overlap. (Tomasz)
- **Agent safety** (B4 from round 1):
  - file-mode clobber protection;
  - undo, history and backups in file mode;
  - replies that echo the new state, and errors that list the valid ids;
  - a smaller tool list and a compact `get_project`;
  - a consent prompt that names the client, and optional auth on the control port;
  - an honest agent chip (not "Agents: off" while the port listens);
  - a mask tool in MCP;
  - consistent protocol version claims. (Alex, Helen)
- **One command language** across `exec` and the socket (`get-project` and `batch` in exec), plus `rename` in the CLI. (Kenji, Priya)
- **Support story** beyond donation links. (Helen)

### Later
- BPM sync (Diego)
- mesh warp
- structured-light auto-calibration (mind patent US10008007B2)

## What the reviews say about the plans
People effects, calibration and cues were welcomed. Watch-outs:
- keep effects simple to set up (Priya: "react when people walk past" is enough for most);
- tracking must survive projector light (IR, radar);
- cues need MIDI learn and blackout priority, which are already in the brief.
