# lumencast-cli (lumencast lite)

Play, inspect and control lumencast projection-mapping projects from the command line, without
the editor. It reads the same `.ron` project files as the lumencast editor and uses the same
renderer, so the result looks the same.

```sh
cargo build --release -p lumencast-cli      # binary: target/release/lumencast-cli
lumencast-cli --help                   # overview
lumencast-cli <subcommand> --help      # details for each subcommand
```

Add `-v` (info) or `-vv` (debug) to any subcommand for more log output, or set `RUST_LOG`.
Every subcommand exits with status `1` and prints `error: ...` to stderr when something goes
wrong (`send` has its own statuses, below).

## Subcommands

### `displays`: list connected screens and projectors

```sh
$ lumencast-cli displays
'Built-in Retina Display'        at 0,0  1710x1107 points  scale 2  (primary)
'EPSON PJ'                       at 1710,0  1920x1080 points  scale 1
$ lumencast-cli displays --json        # same list as JSON, for scripts
```

Use these names as a projector's target in the project file:
`target: Display(name: "EPSON PJ")`.

### `new`: create a sample project

```sh
lumencast-cli new show.ron                    # 1 projector with one rectangle surface
lumencast-cli new show.ron --projectors 2     # 2 projectors, one rectangle each
lumencast-cli new show.ron --force            # overwrite an existing file
```

### `validate`: check a project and show what is in it

```sh
$ lumencast-cli validate show.ron
ok: 'show' has 2 projector(s) and 2 surface(s)
projector 1 'Projector 1' 1920x1080 -> virtual window
    2  Surface 1        quad         Test card    opacity 1.00
projector 3 'Projector 2' 1920x1080 -> virtual window
    4  Surface 1        quad         Rings        opacity 1.00
```

### `exec`: change a project file with text commands

Each command is one quoted argument. They run in order, and the file is saved once at the end.
If any command fails, nothing is saved.

```sh
lumencast-cli exec show.ron "pattern 2 plasma" "opacity 2 0.5"
lumencast-cli exec show.ron list          # read-only commands do not rewrite the file
lumencast-cli exec show.ron help          # every command
```

Commands (the same language is used by `exec`, `run` and `send`):

```
list                         show all projectors and surfaces
status                       one-line summary
add-projector                add another projector
remove-projector <id>        delete a projector and its surfaces
add-quad <projector> [name]  add a rectangle surface to a projector
remove <id>                  delete a surface
show <id> | hide <id>        enable or disable a surface
opacity <id> <0..1>          set surface opacity
pattern <id> <name>          testcard, solid, plasma, rings, stripes, pulse, grid
color <id> <r> <g> <b>       primary colour, 0..1 each
speed <id> <value>           animation speed (0..10)
corner <id> <0-3> <x> <y>    move one corner of a quad (0=TL 1=TR 2=BR 3=BL)
point <id> <index> <x> <y>   move one point of any surface
move <id> <dx> <dy>          move a whole surface
source <id> pattern|image <file>|camera [name]|scene <scene>   what a surface shows
scene <id> depth|contrast|light <value>          tune a trompe-l'oeil scene
viewer <id> <distance> <height> [offset]         where the viewer's eyes are (metres)
size <id> <width> <height>|auto                  the surface's real size (metres)
role <id> mask|normal                            a mask is pure black over everything
react <id> off|on [brightness|speed|size]        movement seen by the camera drives it
blackout on|off [projector]  black out every projector (or just one)
```

**Trompe-l'oeil scenes** (`window`, `tunnel`, `cubes`, `room`, `bricks`) are drawn for one
viewer: give the surface's real size and where that person stands, e.g.
`exec show.ron "source 1 scene window" "size 1 3 1.7" "viewer 1 4 1.3"`. The illusion is exact
from that spot and bends elsewhere; a lower `depth` holds up better for people off to the side.
`contrast` (old name `punch`) helps projectors whose black looks grey. **Masks** (`role 2 mask`) keep light
off objects in front of the wall: they are drawn black over every other surface of their
projector, whatever the list order. `size P1 1920 1080` still sets a projector's resolution.

Image paths are relative to the project file's folder (or absolute); only PNG and JPEG files are
accepted. `validate` and `exec` warn about image files that cannot be found and about outlines
that cross themselves (folded) or enclose almost no area (collapsed), and `validate --strict`
fails on them. `points` and `add-surface` refuse a collapsed outline and accept a folded one with
a warning in the reply.

The live player also accepts `save`, `reload` and `quit`.

### `render`: save a frame as a PNG (no window needed)

```sh
lumencast-cli render show.ron --out frame.png                    # first projector
lumencast-cli render show.ron --out p3.png --projector 3 --time 2.5
lumencast-cli render show.ron --out room.png --room              # 3D practice room, 1280x720
lumencast-cli render show.ron --out room.png --room --room-size 1920x1080
```

`--time` picks the moment in seconds for animated patterns. This needs a GPU but no display, so
it also works on a headless machine that has a GPU driver. Image surfaces show their picture; a
missing image file, and every camera surface (`render` never opens a camera), show a dim test card
instead, and React to movement stays at its rest level.

### `run`: the live player

```sh
lumencast-cli run show.ron
lumencast-cli run show.ron --watch                       # reload when the file is saved
lumencast-cli run show.ron --control 0.0.0.0:7878        # accept commands from the network
lumencast-cli run show.ron --no-stdin                    # e.g. when started by a service
```

The player opens one window per projector, depending on its `target`:

| target                    | window                                                        |
|---------------------------|---------------------------------------------------------------|
| `Display(name: "...")`    | borderless fullscreen on that display (normal window plus a warning if it is not connected) |
| `Virtual`                 | a normal 960x540 window titled with the projector name        |
| `RoomOnly`                | no window                                                     |

On start it prints which window went where and the control address. Commands can be typed on
stdin (one per line; the reply is printed) or sent over TCP. `--watch` reloads the project when
the file changes. If the new file is not valid, the player keeps the current project and prints
the error. Windows open, close or move when projectors are added, removed or retargeted. Press
**Esc** or close any window to quit.

**Cameras.** Camera surfaces and React to movement work in the player too. If the show uses a
camera and camera access has never been answered, the player asks *before* opening any window
(on macOS the prompt names the terminal app you started it from), so the prompt never appears
over a fullscreen projector. Camera state changes are printed (`camera FaceTime HD Camera · 30
fps`, `... disconnected · showing the last picture`). An unplugged camera holds its last picture
and is reopened every two seconds until it is back.

### `send`: control a running player

```sh
$ lumencast-cli send status
2 projector(s), 2 surface(s), 0 blacked out; events off → osc 127.0.0.1:9000, midi Lumencast (virtual), no zones
$ lumencast-cli send opacity 2 0.5        # words are joined, quotes optional
ok surface 2
$ lumencast-cli send --addr 192.168.1.20:7878 "blackout on"
$ lumencast-cli send save
$ lumencast-cli send quit
```

`send` waits up to 15 seconds for the answer (`--timeout <seconds>` changes it). Its exit status:
`0` done, `1` the program answered with an error, `2` refused (`refused: …`, e.g. a locked show),
`3` no answer in time (`no answer from <addr> within 15 s; is a file dialog open in the editor, or is it stuck?`),
`4` nothing listens at that address.

In `exec` (and MCP with `--project`) `blackout on|off` replies
`blackout on (runtime only, not saved)`: Blackout only exists while a show plays, and it never
rewrites the file.

`send` also drives the editor (`lumencast`), which listens on the first free port from
`127.0.0.1:7878` to `7889`. While the editor's **Show** view is locked, every command that would
change the project or the file is refused with `refused: show is locked; unlock in the editor`
(exit status `2`); reads (`list`, `status`, `get-project`, `displays`), `snapshot` and
`blackout on|off [projector]` still work. In the editor, `blackout on` / `off` without a
projector switch the editor's global Blackout (the same as its Blackout button and the `B` key).
`guides on` / `off` switch the editor's projector guides (its "Guides on projector" switch and
the `G` key): while you edit in Map or Room, every projector shows the selected surface's
outline, its points and a crosshair through the point being moved. They never show in Show,
during Blackout, in `render`, in the player or in a `snapshot` (unless the line ends in `guides`).

## Control protocol

Plain text over TCP, so `nc`, Python, TouchDesigner, Node-RED and similar tools can drive it.

- The player listens on `--control` (default `127.0.0.1:7878`). It binds only that address, so
  by default only programs on the same computer can connect.
- Client sends one command per line (UTF-8, `\n` or `\r\n`, at most 4096 bytes). Many commands
  can be sent on one connection, and many clients can be connected at once (up to 32).
- For each command the player sends the reply text, then a line containing only `.`
  (one dot).
- Replies to failed commands start with `error`, e.g. `error: there is no surface 9`. The
  editor answers changes it refuses during a locked show with a reply starting `refused`.
- A reply line that starts with `.` is sent with one extra `.` in front (`..foo`), so it is
  never confused with the end marker. Remove one leading dot when reading.
- Oversized lines get `error: line too long (max 4096 bytes)`. Bad input never stops the player.

```
> opacity 2 0.5
< ok surface 2
< .
> bogus
< error: unknown command 'bogus' (try 'help')
< .
```

## Command reference

Every command accepted by `exec`, the player's stdin, the control socket and the editor's
console. This section is generated from the built-in `help` text, so it always matches the
binary (refresh with `LUMENCAST_UPDATE_README=1 cargo test -p lumencast-cli readme`).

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

## Driving it from a shell script

```sh
#!/bin/sh
# A tiny cue list: start the player, step through looks, then stop.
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
lumencast-cli send save                     # keep the final state in the file
lumencast-cli send quit
```

The same thing with `nc` (one connection, several commands):

```sh
printf 'status\npattern 2 stripes\nlist\n' | nc -w 1 127.0.0.1 7878
```

## Development

```sh
cargo build -p lumencast-cli
cargo clippy -p lumencast-cli --all-targets -- -D warnings
cargo test -p lumencast-cli       # needs no display; the render test is skipped if there is no GPU
```

Code layout: `src/main.rs` (command-line parsing), `src/commands.rs` (offline subcommands),
`src/player/` (`app.rs` event loop, `windows.rs` windows and surfaces, `control.rs` TCP
protocol, `session.rs` in-memory project and player commands, `watch.rs` file watching).

## License

GPL-3.0-or-later, like the rest of lumencast.

## Author and support

- Portfolio: https://ryyansafar.site
- GitHub: https://github.com/ryyansafar
- Buy me a coffee: https://buymeacoffee.com/ryyansafar
- PayPal: https://www.paypal.com/paypalme/ryyansafar
- Razorpay: https://razorpay.me/@ryyansafar
