# Events out: let the audience play the music

Lumencast can tell music software what the audience is doing. When a person enters, leaves, or walks in and out of a zone you draw, Lumencast sends OSC messages and MIDI notes. Ableton Live, TouchDesigner, Max, a lighting desk or a small sample player can use them to start a sound, raise a filter, choose a scene or stop a loop.

It uses the same people tracking as [Following people](07-following-people.md). It also works with **Simulate people**, so you can wire up the music with nobody in the room.

Contents: [Quick start with Ableton](#quick-start-with-ableton-live-on-macos) · [OSC](#osc) · [MIDI](#midi) · [Zones](#zones) · [Test it](#test-it) · [Commands](#commands) · [Troubleshooting](#troubleshooting) · [Limits](#limits)

## Quick start with Ableton Live on macOS

1. Open **Settings** in Lumencast and scroll to **Events out (music)**.
2. Turn **Send people events** on.
3. Leave **MIDI to** on **Lumencast (virtual)**. Lumencast creates a MIDI output named **Lumencast**; Ableton sees it like a small keyboard.
4. In Ableton Live, open **Settings ▸ Link/Tempo/MIDI**. Under **MIDI Ports**, switch **Track** on for **Lumencast**. Switch **Remote** on too if you want to MIDI-map controls.
5. Make a MIDI track armed for recording or monitoring. Walk into the room (or turn on **Simulate people** in the Cameras panel): entering the room plays note **C1** (MIDI note 36), leaving plays **C♯1** (note 37) as short pulses. Zones hold notes from **C4** (note 60) upward.

On Windows or Linux there is no system-wide virtual MIDI port Lumencast can create. Choose a real or loopback MIDI output in the dropdown instead (for example loopMIDI on Windows or a virtual MIDI device on Linux).

## OSC

OSC is the easiest choice for TouchDesigner, Max, Processing, openFrameworks and most custom software. The default target is `127.0.0.1:9000`; change the host and port in Settings or with `events osc`.

Lumencast sends:

| Address | Arguments | When |
|---|---|---|
| `/lumencast/person/enter` | `i:id` | A person has been seen steadily for 0.3 s |
| `/lumencast/person/leave` | `i:id` | The person has been missing for 1 s |
| `/lumencast/count` | `i:n` | The number of active people changes |
| `/lumencast/zone/<zone>/enter` | `i:id` | A person enters the zone |
| `/lumencast/zone/<zone>/leave` | `i:id` | A person leaves the zone |
| `/lumencast/zone/<zone>/count` | `i:n` | The number inside the zone changes |
| `/lumencast/empty` | none | The last person leaves |
| `/lumencast/first` | none | The first person arrives after the room was empty |
| `/lumencast/people` | `f:n` | Continuous count, at most 10 times a second when it changes |

Zone names in addresses are lower-case and use dashes: a zone called **Door side** becomes `/lumencast/zone/door-side/enter`.

A TouchOSC or TouchDesigner test is simply: listen on UDP port 9000 and print incoming messages. In TouchDesigner an **OSC In CHOP** with network port `9000` shows `/lumencast/count` as a channel; an **OSC In DAT** prints every address.

## MIDI

MIDI is the easiest choice for Ableton Live and most music software.

| Event | MIDI message |
|---|---|
| Person entered | Note on 36, velocity 100, short pulse |
| Person left | Note on 37, velocity 100, short pulse |
| Zone entered | Zone note on, velocity 100 |
| Zone became empty | Zone note off |
| Count changed | Control change 20, value `count × 16`, capped at 127 |

The first zone uses note 60, the second 61, and so on. Each zone's note can be changed in Settings. All messages use the chosen channel (1 by default).

A zone note stays on while at least one person is inside. That is useful for a sustained pad or an enabled effect. The person enter and leave notes are short pulses, useful for drum hits, scene launches or one-shot samples.

In Ableton, select a control and use **MIDI Map Mode**, or use the notes on an armed MIDI track. For example, put a kick drum on note 36 in a Drum Rack: every visitor joining the room plays it.

## Zones

A zone is a named rectangle. There are two kinds:

- **Floor zone**: metres in the room. `x` runs along the main wall and `z` out from it. This is exact when cameras or sensors are calibrated against the room.
- **Projector zone**: a rectangle in one projector image, in 0..1 coordinates. This works in a 2D-only setup once the camera is aligned to that projector, and through projector calibration in a calibrated room.

In **Settings ▸ Events out (music)**, use **Add floor zone** or **Add from current projector**. Rename it, adjust the four corner numbers, and choose its MIDI note. The zone list is saved in the project.

Good starter zones: the doorway, the middle of the floor, the wall people can touch, or a small “solo” square. Small zones make clearer musical events than one zone covering the whole room.

## Test it

Click **Test** in Settings, or run `events test`. Lumencast sends one of every message without needing anyone in the room. Watch the receiving app: you should see person enter/leave, count changes, first/empty and zone messages.

The **Latest events** list in Settings shows the last few things Lumencast decided to send. To try the whole chain without visitors, open the Cameras panel, turn **Simulate people** on and let the mannequins walk through a zone.

## Commands

| Command | What it does |
|---|---|
| `events on`, `events off` | Start or stop sending people events |
| `events osc 127.0.0.1 9000` | Choose the OSC host and UDP port |
| `events midi virtual` | Use the macOS virtual output named Lumencast |
| `events midi IAC Driver Bus 1` | Use a named MIDI output |
| `events midi off` | Send no MIDI |
| `events channel 1` | Choose the MIDI channel, 1..16 |
| `zone add Door floor 0 0.5 2 2` | A floor zone in room metres (`x0 z0 x1 z1`) |
| `zone add Left projector 1 0 0 0.5 1` | A zone in P1's image (`x0 y0 x1 y1`) |
| `zone remove Door` | Delete a zone |
| `events test` | Send one of every message now |
| `sensors on`, `sensors off` | Listen for sensors (the sensor bus: UDP 9100, OSC 9000, WebSocket 9101), as **Listen for sensors** in the Cameras panel |

`list` and `status` end with one line on where events go, for example `events on → osc 127.0.0.1:9000, midi Lumencast (virtual), zones: dancefloor, stage`.

Agents (MCP) can use `set_events`, `add_zone`, `remove_zone`, `test_events`, `set_sensors`, or these same lines through `run_command`.

## Troubleshooting

- **Health says the MIDI port is not connected.** Plug the device in or pick another output. Lumencast retries every couple of seconds.
- **Ableton does not list Lumencast.** On macOS choose **Lumencast (virtual)**, then restart Ableton if it was already scanning MIDI devices. Check that **Track** is on for the port.
- **Nothing arrives over OSC.** Make sure both sides use UDP and the same port. Try `127.0.0.1` first; a firewall can block traffic between computers.
- **Events go to port 9000 but nothing hears them, and Health warns about the sensor input.** Lumencast's own sensor bus (phones, radars, OSC apps sending people in) also listens on `127.0.0.1:9000`. If the bus is running on this computer (`sensors on`, or remote cues or the phone remote in Settings), events sent there feed Lumencast's own input instead of your music app, and `status` says so. Change the events port (`events osc 127.0.0.1 9001`) or the sensor port.
- **Events fire twice while someone is uncertainly tracked.** Entrances need 0.3 s of steady seeing and exits need 1 s missing, so normal tracking flicker is filtered. Very crowded scenes can still merge or split people; the pose model and a high camera help.
- **Floor zones do not react.** Floor positions need calibrated cameras or sensors. Use a projector zone in a 2D-only setup.

## Limits

- People ids are stable while tracking is stable, but they are tracking ids, not identities. If two people merge into one blob, music software sees one person until they separate.
- OSC is UDP: messages are small and fast, but not guaranteed. For a count, prefer `/lumencast/people` or `/lumencast/count` rather than counting enter/leave messages forever.
- MIDI notes tell you that something happened; they do not carry the person id. Use OSC when the id matters.
- The virtual **Lumencast** MIDI output is macOS-only.

Back to: [Cues](14-cues.md) · See also: [Following people](07-following-people.md) · [Command line and control](11-command-line.md) · [AI agents](12-ai-agents-mcp.md).
