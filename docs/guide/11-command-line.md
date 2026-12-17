# Command line

`lumencast-cli` is a small program that reads the same project files as the editor. You can create, check and change projects, save pictures of them, play them live without the editor, and control a running editor or player from a script. Everything uses one simple text command language.

Contents: [Build it](#build-it) · [displays](#displays) · [new](#new) · [validate](#validate) · [exec](#exec) · [render](#render) · [run](#run) · [send](#send) · [mcp](#mcp) · [The command language](#the-text-command-language) · [Controlling the editor](#controlling-a-running-editor) · [Protocol](#the-control-protocol) · [A cue script](#example-a-small-cue-script)

## Build it

```bash
cargo build --release -p lumencast-cli      # program: target/release/lumencast-cli
lumencast-cli --help                        # overview
lumencast-cli <subcommand> --help           # details
```

Add `-v` (information) or `-vv` (debug) to any subcommand for more log output. Every subcommand prints `error: …` and exits with status 1 when something goes wrong; `send` has its own statuses for a refusal, a timeout and no connection (see [send](#send)).

## displays

Lists the screens and projectors connected to this computer.

```bash
lumencast-cli displays
lumencast-cli displays --json        # the same list as JSON
```

Example output:

```text
'Built-in Retina Display'        at 0,0  1710x1107 points  scale 2  (primary)
'EPSON PJ'                       at 1710,0  1920x1080 points  scale 1
```

Use these names as a projector's display: `output 1 display EPSON PJ`, or in the file `target: Display(name: "EPSON PJ")`.

## new

Creates a sample project.

```bash
lumencast-cli new show.ron                    # 1 projector with one rectangle surface
lumencast-cli new show.ron --projectors 2     # 2 projectors, one rectangle each (1 to 16)
lumencast-cli new show.ron --force            # overwrite an existing file
```

## validate

Checks a project and prints what is in it. It warns on standard error about projectors whose display is not connected, image files that cannot be found, and surfaces whose outline crosses itself (folded) or encloses almost no area (collapsed), for example `warning: S2 'Wall': the outline crosses itself (folded), so part of it may not show`.

```bash
lumencast-cli validate show.ron
lumencast-cli validate show.ron --strict      # exit 1 on any warning
```

```text
ok: 'show' has 2 projector(s) and 2 surface(s)
projector 1 'Projector 1' 1920x1080 -> virtual window
    2  Surface 1        quad         Test card    opacity 1.00
projector 3 'Projector 2' 1920x1080 -> virtual window
    4  Surface 1        quad         Rings        opacity 1.00
```

Use `validate --strict` on the show computer before a show: it fails if a display or image is missing, or an outline is folded or collapsed.

## exec

Changes a project file with text commands. Each command is one quoted argument. They run in order and the file is saved once at the end. If any command fails, nothing is saved.

```bash
lumencast-cli exec show.ron "pattern 2 plasma" "opacity 2 0.5"
lumencast-cli exec show.ron list          # read-only commands do not rewrite the file
lumencast-cli exec show.ron help          # every command
```

Blackout only exists while a show plays, so in a file it replies `blackout on (runtime only, not saved)` (or `blackout on for P2 'Wall' (runtime only, not saved)`) and never rewrites the file. The same goes for MCP with `--project`.

## render

Saves a frame as a PNG without opening a window. It needs a graphics driver but no screen.

```bash
lumencast-cli render show.ron --out frame.png                    # the first projector
lumencast-cli render show.ron --out p3.png --projector 3 --time 2.5
lumencast-cli render show.ron --out room.png --room              # the 3D room, 1280x720
lumencast-cli render show.ron --out room.png --room --room-size 1920x1080
```

`--time` picks the moment, in seconds, for animated patterns. Image surfaces show their picture. A missing image file, and every camera surface (`render` never opens a camera), show a dim test card, and React to movement stays at its rest level. The projector guides are never drawn in a render.

## run

The live player: plays a project without the editor, one window per projector.

```bash
lumencast-cli run show.ron
lumencast-cli run show.ron --watch                       # reload when the file is saved
lumencast-cli run show.ron --control 0.0.0.0:7878        # accept commands from the network
lumencast-cli run show.ron --no-stdin                    # when started by a service
```

What each projector opens, by its output:

| Output | Window |
|---|---|
| A display | Borderless full screen on that display (a normal window plus a warning if it is not connected). |
| Preview (virtual) | A normal 960×540 window titled with the projector name. |
| 3D room only | No window. |

The player prints which window went where and the control address. Type commands on the keyboard, one per line, or send them with `send`. Press **Esc** or close a window to quit. If you use cameras, the player asks for camera access before it opens any window (on macOS the prompt names the terminal app you started it from). An unplugged camera holds its last picture and is retried every two seconds.

Commands that only the player understands: `save` (write the project back to its file), `reload` and `quit`.

Warning: `--control 0.0.0.0:…` lets any computer on the network control the player, and the protocol has no password. Keep the default unless you mean it.

Note: the player does not draw projector guides and has no Show lock.

## send

Sends one command to a running editor or player and prints the reply.

```bash
lumencast-cli send status
lumencast-cli send opacity 2 0.5            # words are joined; quotes are optional
lumencast-cli send "blackout on"
lumencast-cli send --addr 192.168.1.20:7878 "blackout on"
lumencast-cli send save
lumencast-cli send quit                     # the player only
```

Default address: `127.0.0.1:7878`. `--timeout 30` waits longer for the answer (default 15 seconds).

Exit status of `send`:

| Status | Meaning | stderr |
|---|---|---|
| 0 | done | |
| 1 | the program answered with an error (`error: …`, printed above) | `error: the program answered with an error (see above)` |
| 2 | refused, for example while the editor's show is locked | `error: refused: show is locked; unlock in the editor` |
| 3 | connected, but no answer in time | `error: no answer from 127.0.0.1:7878 within 15 s; is a file dialog open in the editor, or is it stuck?` |
| 4 | nothing listens at that address | `error: could not connect to 127.0.0.1:7878: …` |

Every other subcommand exits with status 1 on any error.

## mcp

Starts the MCP server for agents. See [Agents and MCP](12-ai-agents-mcp.md).

## The text command language

The same language is used by `exec`, the player's keyboard, `send`, the control port, and the editor's command field (switch on **Advanced**; it is in the bottom bar). Projectors (P1, P2…) and surfaces (S1, S2…) are numbered separately. Write ids as `2` or `S2` / `P2`. Values outside a range are refused, never silently changed.

This list is the program's own `help` text. `lumencast-cli exec show.ron help` prints the first group; a running editor or player adds the agent, editor and player groups:

<!-- BEGIN GENERATED HELP -->
```text
commands (projectors P1, P2, ... and surfaces S1, S2, ... are numbered separately;
          write ids as 2 or P2 / S2; values outside a range are rejected):
  list                         show all projectors and surfaces
  status                       one-line summary
  add-projector                add another projector
  remove-projector <projector> delete a projector and its surfaces
  add-quad <projector> [name]  add a rectangle surface to a projector
  add-surface <projector> quad|polygon [x y ...] [name]
                               add a surface with these points (quad: 4, polygon: 3+)
                               points are x y pairs, -0.5..1.5 (0..1 is the image)
  remove <surface>             delete a surface
  show <surface> | hide <surface>  enable or disable a surface
  lock <surface> on|off        a locked surface ignores mouse drags in the editor
  opacity <surface> <0..1>     set surface opacity
  pattern <surface> <name>     testcard, solid, plasma, rings, stripes, pulse, grid
  color <surface> <r> <g> <b>  primary colour, 0..1 each
  color2 <surface> <r> <g> <b> secondary colour, 0..1 each
  speed <surface> <0..10>      animation speed (0 = frozen, 1 = normal)
  scale <surface> <0.05..10>   pattern size (1 = normal)
  source <surface> pattern|image <file>|video <file>|camera [name]|scene <scene>
                               what a surface shows: its pattern, a PNG or JPEG file
                               (relative to the project's folder), an MP4 or MOV
                               movie, a live camera (no name = the first camera
                               found) or a trompe-l'oeil scene: window, tunnel,
                               cubes, room or bricks
  source <surface> silhouette [style]|follow-spot|footsteps|drawing
                               effects that follow people; silhouette styles:
                               liquid, echoes, neon, ripples, reveal, particles
  video <surface> speed <0.1..4> | loop loop|once|pingpong
  play|pause|restart <surface>, seek <surface> <seconds>
                               video transport (live, not saved)
  silhouette <surface> style|palette <name> | <setting> <0..1> | echo|outline|
                     cutout|distort on|off | lines 1..3 | trail <0.3..3 s> |
                     backdrop pattern|image <file>|video <file>
                               settings: flow-speed flow-scale motion hue echo-fade
                               thickness glow cycle wave-speed damping strength
                               edge-glow amount size drift feather threshold
  fx <surface> camera <name>|default | mirror|flip on|off | crop x0 y0 x1 y1 |
               fit fill|stretch | space auto|aligned|picture|room | size|softness|
               intensity|spacing|fade|brush|spread|reach|hold <value> |
               at body|feet|head
                               camera view and Follow spot / Footsteps / Drawable
                               wall settings (aligned: through the camera's
                               alignment with the projector, see align-camera;
                               auto uses it when there is one)
  fx <surface> brush-style marker|spray | drips on|off |
               palette on|off | palette position bottom|top |
               palette colors <#rrggbb> <#rrggbb> ...
                               Drawable wall look: Spray is a soft airbrush that
                               builds up as you hold it (spread sets the cone,
                               drips let heavy paint run); the palette is a strip
                               of colour swatches on the wall a hand picks from
  fx <surface> draw-camera <name>|default|auto | draw-when auto|touching|held |
               cursor on|off
                               the drawing camera of a Drawable wall's projector:
                               only its hands draw, through its alignment (auto:
                               each wall uses its own camera); touching = only
                               hands on the wall, held = hold still to start a
                               stroke; cursor = a ring where each hand points
  clear <surface>              wipe a Drawable wall (live)
  people                       list the people the cameras see (live)
  sensors [on|off]             listen for sensors: people from radars, phones and
                               tools on UDP 9100, OSC 9000 and WebSocket 9101
  phone-camera [on|off]        the phone camera page: phones send their camera to
                               Lumencast over Wi-Fi (live; alone: its address,
                               PIN and the phones sending)
  learn-background [camera]    learn the empty room now (live)
  tracking [camera] on|off     follow people in that camera's picture
  pose [camera] on|off         body keypoints (heads, hands, feet) for that camera
  events on|off                send people events to music software (OSC and MIDI)
  events osc <host> <port>     where OSC events go (default 127.0.0.1 9000)
  events midi <port>|virtual|off
                               where MIDI notes go; virtual is the 'Lumencast' port
  events channel <1..16>       the MIDI channel music events use
  events test                  send one of every message (live)
  zone add <name> floor x0 z0 x1 z1
                               an event zone on the floor, in room metres
  zone add <name> projector <P> x0 y0 x1 y1
                               an event zone in a projector image (0..1)
  zone remove <name>           delete an event zone
  simulate on|off [1..6] [motion]
                               simulated people in the 3D room, seen by virtual
                               cameras (mixed, walk, stand, wave, touch, crouch,
                               jump, turn)
  simulate at-projector <projector>
                               a virtual camera at the projector's lens; while
                               simulating it is the default camera (tests the
                               people mask end to end)
  react-input <surface> movement|people|nearest
                               what drives React: movement, people count or how
                               close the nearest person is
  follow-viewer <surface> on|off
                               a scene follows the primary viewer's head
  scene <surface> depth|contrast|light <value>
                               depth 0..1 (how deep the illusion goes), contrast 0..1
                               (for projectors whose black looks grey; also called
                               punch), light 0..360 (degrees the light comes from:
                               0 right, 90 above)
  viewer <surface> <distance> <height> [offset]
                               where the viewer's eyes are, in metres: distance from
                               the wall (0.3..30), height above the surface's bottom
                               edge (-10..10), right of its centre (-30..30, default 0)
  size <surface> <width> <height>|auto
                               the surface's real size in metres (0.1..50 each);
                               auto = 3 m wide, as tall as its shape suggests
  role <surface> mask|normal   a mask is pure black over every surface of its
                               projector (keeps light off objects in front); normal
                               (or content) shows its look again
  mask <surface> feather <0..100> | grow <-50..50>
                               a mask's soft edge, and how far its edge moves out
                               (or in, below 0), in projector pixels
  soft-edges <surface> on|off | width <0..400> | shape smooth|long |
             edges all|top-bottom|left-right
                               the surface fades to black towards its outline, so
                               no border shows (width in projector pixels at 1080
                               lines; long = a gentler fade)
  soft-edges <projector> all on|off
                               soft edges on (or off) for every surface of that
                               projector, e.g. soft-edges P1 all on
  projector-fade <projector> on|off | width <0..400>
                               the projector's whole image fades to black towards
                               its border (hides the faint grey frame of the image)
  people-mask <projector> on|off
                               don't light people: black (or dim) where the camera
                               sees people in front of this projector (on/off also
                               works in Show)
  people-mask <projector> camera <name>|default | grow <0..200> |
              feather <0..100> | mode black|dim <0..1>
                               the camera that sees them, how far past the body the
                               mask reaches and its soft edge (projector pixels at
                               1080 lines), black or dimmed to a level
  people-mask <projector> ignore-projection on|off
                               the camera also finds people the projection lands
                               on (needs align-camera ... light first)
  people-hold <0..3>           how long, in seconds, a person the camera loses is
                               kept where they were heading (default 1)
  shadow-outline <projector> on|off
                               draw around the shadows people cast on this
                               projector's wall, outside their bodies (on/off also
                               works in Show; uses the people mask's camera and
                               Grow, with or without the mask on)
  shadow-outline <projector> style glow|neon|contours|sparks|echo |
              color cycle|content|<r> <g> <b> | thickness <1..80> |
              strength <0..1> | speed <0..4> | fill on|off
                               how it looks, its colour (cycling, from the picture
                               or fixed), line width in projector pixels at 1080
                               lines, and whether the shadow is filled with colour
  align-camera <projector> <camera> start|solve|clear
                               map a camera's picture onto a projector's image: start
                               projects dots one at a time and finds them (running
                               editor), solve uses the points found, clear forgets it
  align-camera <projector> <camera> light
                               learn how the projection looks to the camera (black,
                               white, red, green, blue, grey; about 3 s; running
                               editor, after the alignment)
  align-camera <projector> <camera> touch [4|9]
                               touch the dots: the projector shows 4 or 9 numbered
                               targets and you touch each with a hand, holding
                               still for a second (running editor)
  align-camera <projector> <camera> point <cx> <cy> <px> <py>
                               add a camera picture point and the projector image
                               point it shows (0..1 each), then solve
  mirror <surface> on|off      flip a camera picture left to right
  react <surface> off|on [brightness|speed|size]
                               movement seen by the camera changes the brightness,
                               speed or size (scenes: contrast, speed and depth too)
  sensitivity <surface> <0..1> how little movement gives the full effect
  rest <surface> <0..1>        the level when nothing moves (0 = dark/still, 1 = full)
  react-camera <surface> <name>|default
                               the camera that watches a pattern surface for movement
  corner <surface> <0-3> <x> <y>  move one corner of a quad (0=TL 1=TR 2=BR 3=BL)
  point <surface> <index> <x> <y> move one point of any surface
  points <surface> <x> <y> ... replace all points (quad: exactly 4 in TL TR BR BL order;
                               an outline with almost no area is refused, one that
                               crosses itself is kept with a warning)
  move <surface> <dx> <dy>     move a whole surface (all points must stay in -0.5..1.5)
  output <projector> virtual|room|display <name>
                               where a projector's image goes (quotes around the
                               name are optional; a display that is not connected
                               is accepted and shows in a virtual window for now)
  resolution <projector> <w> <h>  projector image size in pixels (64..8192)
  blackout on|off [projector]  black out every projector (or just one)
  calibrate projector <projector> start [dots]
                               lay out 6..12 numbered dots on the projector (default 8,
                               clear of its masks) to measure where it really is
  calibrate projector <projector> dot <n> <x> <y> <z>
                               where dot n landed in the room, in metres (x along the
                               main wall from its left end, y up, z out of the wall)
  calibrate projector <projector> solve
                               solve the lens and pose from the dots (6 or more) and
                               move the projector there in the 3D room
  calibrate projector <projector> clear
                               forget the projector's calibration
  camera-calibration <name> clear  forget a camera's calibration
  go                           the next cue (the first one before any has gone)
  back                         the cue before the current one
  cue <number>                 jump to that cue, e.g. cue 2.5
  release                      stop the follow timers until the next go
  cues                         list the cues (> marks the current one in a running show)
  cue-record [number] [name]   record a cue from every surface's current look
                               (no number: after the last cue)
  cue-update <number>          record every surface's current look into that cue
  cue-fade <number> <seconds>  how long that cue's fade takes (0..30, 0 = a cut)
  help                         this text

agent commands:
  get-project                  the whole project as JSON (several lines)
  snapshot <projector|room> <file.png> [guides]
                               save what a projector or the 3D room shows (absolute path);
                               add 'guides' to keep the editor's projector guides in it
  displays [json]              list connected displays
  batch <cmd> ; <cmd> ...      run several commands as one step (all or nothing)

editor commands:
  guides on|off                show the shape being edited on the projectors: its outline,
                               points and a crosshair (never in Show or during Blackout)
  select <surface> ...         select these surfaces, e.g. select 1 2 3 (one projector at a
                               time; the last one is the primary the Look section shows)
  select all|none|invert       every surface of the projector being edited, none, or the
                               others; 'select' alone lists the selection (never saved)

player commands:
  save                         write the project back to its file
  reload                       re-read the project file
  quit                         stop the player
```
<!-- END GENERATED HELP -->

Differences between the command language and the editor you may notice:

- The pattern names in commands are lowercase (`grid`, `solid`), while the editor lists **Outline grid** and **Solid colour**.
- `opacity` is the editor's **Brightness** slider.
- `scale` is the editor's **Size**. The sliders in the editor stop at 5 for Speed and 4 for Size; the commands allow 10.
- `show` and `hide` are the **eye** icon in the surfaces list.
- `color2` and `color` can set colours that the editor's Look section does not show a swatch for (Outline grid).

Image paths are relative to the project file's folder (or absolute). Only PNG and JPEG are accepted.

Examples:

```bash
lumencast-cli exec show.ron "add-surface 1 polygon 0.2 0.2 0.5 0.1 0.8 0.2 0.5 0.9 Arch"
lumencast-cli exec show.ron "source 3 camera" "react 3 on brightness" "sensitivity 3 0.7"
lumencast-cli exec show.ron "output 1 display EPSON PJ" "resolution 1 1920 1080"
```

## Controlling a running editor

`send` also drives the editor (`lumencast`), which listens on the first free port from `127.0.0.1:7878` to `7889` (see the address in the bottom bar in Advanced mode). Start the editor with `--no-control` to turn this off.

- While the **Show** view is locked, every command that would change the project, or the file, is refused with `refused: show is locked; unlock in the editor` (exit status 2). **Reads** (`list`, `status`, `get-project`, `displays`), `snapshot`, and `blackout on|off [projector]` still work.
- `blackout on` or `off` without a projector switches the editor's global Blackout (the button and the B key).
- `guides on` / `off` switches the projector guides (the **Guides on projector** switch and the G key). Guides never appear in Show, during Blackout, in `render`, in the player, or in a `snapshot` unless the line ends with `guides`.
- `snapshot 1 /tmp/p1.png` saves what projector 1 shows (an absolute path ending in `.png`).
- Each command is one undo step in the editor. `save` writes the open project to its file.
- `reload` and `quit` belong to the player: the editor answers that they only work in the CLI player.
- The Settings window can switch agent access off completely. Then every command is answered with "error: agent access is turned off in Lumencast's Settings".

## The control protocol

Plain text over TCP, so `nc`, Python, Node-RED, TouchDesigner or any program that can open a socket can use it.

- The program listens on `127.0.0.1` by default, so only programs on the same computer can connect.
- Send one command per line (UTF-8, at most 4096 bytes). Several commands can be sent on one connection, and up to 32 connections can be open.
- For each command you get the reply text, then a line containing only `.` (a single dot).
- A failed command's reply starts with `error`. A change refused during a locked show starts with `refused`.
- A reply line that begins with `.` is sent with one extra `.` in front, so it is never confused with the end marker. Remove one leading dot when reading.

```text
> opacity 2 0.5
< ok surface 2
< .
> bogus
< error: unknown command 'bogus' (try 'help')
< .
```

The same thing with `nc`:

```bash
printf 'status\npattern 2 stripes\nlist\n' | nc -w 1 127.0.0.1 7878
```

There is no password. Any program running as your user on this computer can send commands.

## Example: cues from a script

Record cues once (the editor, or `send` against a running player), then step through them:

```bash
lumencast-cli send "cue-record 1 Opening"   # every surface's look as cue 1
lumencast-cli send "pattern 2 plasma"
lumencast-cli send "cue-record 2 Storm"
lumencast-cli send "cue-fade 2 4"           # cue 2 fades in over 4 s
lumencast-cli send "cue 1"                  # jump to cue 1
lumencast-cli send go                       # fade to cue 2
lumencast-cli send cues                     # the list, > marks the current cue
```

`go`, `back`, `cue <n>` and `release` need a running editor or player (`lumencast-cli run` plays cues too, without changing the project) and work while the editor's show is locked. See [Cues](14-cues.md).

## Example: a small cue script

```bash
#!/bin/sh
# Start the player, step through looks, fade a surface out, then stop.
set -e
lumencast-cli new /tmp/show.ron --projectors 2 --force
lumencast-cli run /tmp/show.ron --no-stdin &
sleep 2                                   # give the windows time to open

lumencast-cli send "pattern 2 plasma"
lumencast-cli send "pattern 4 rings"
sleep 5
for o in 1.0 0.8 0.6 0.4 0.2 0.0; do      # fade surface 2 out
  lumencast-cli send opacity 2 "$o"
  sleep 0.2
done
lumencast-cli send "blackout on"
lumencast-cli send save                   # keep the final state in the file
lumencast-cli send quit
```

Back to: [guide index](README.md). Next: [Agents and MCP](12-ai-agents-mcp.md).
