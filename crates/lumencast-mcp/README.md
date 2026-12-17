# lumencast-mcp: let AI agents drive Lumencast

An [MCP](https://modelcontextprotocol.io) (Model Context Protocol) server for Lumencast. It lets
Claude Desktop, Claude Code, Cursor and other MCP clients look at a projection-mapping show and
change it: add projectors, draw surfaces over windows and doors, pick patterns and colours, and
**see the result** as an image.

It runs as `lumencast-cli mcp` and talks MCP over stdin/stdout (JSON-RPC, built on the official
Rust SDK [`rmcp`](https://crates.io/crates/rmcp)). It supports MCP protocol revisions from
2024-11-05 to 2026-07-28, including the `initialize` handshake current clients use.

```sh
cargo build --release -p lumencast-cli      # binary: target/release/lumencast-cli
```

## Modes

| Command | What the agent drives |
|---|---|
| `lumencast-cli mcp` | The running **editor** (`lumencast`) or **player** (`lumencast-cli run`) on `127.0.0.1:7878`. Fails at start-up with a hint if neither is running. |
| `lumencast-cli mcp --connect 127.0.0.1:7879` | A running editor or player on another local port. Keeps running if nothing answers yet; tool calls report the problem until it is up. |
| `lumencast-cli mcp --project show.ron` | A project **file**, with no app running. Every successful change is saved to the file right away; snapshots are rendered headlessly (needs a GPU driver, no display). |

Live edits show up immediately on the projectors. In the editor each agent command is one undo
step (Cmd/Ctrl+Z), and `set_look` with several fields is a single step.

The editor listens on the first free port from 7878 to 7889 and shows it on the right of the
status bar (`agent control: 127.0.0.1:7878`). Start it with `--no-control` to turn this off.
The player listens on `--control` (default `127.0.0.1:7878`).

## Setup

Replace `/path/to/lumencast-cli` with the real path (`which lumencast-cli`, or
`target/release/lumencast-cli` in this repo). GUI apps such as Claude Desktop do not see your
shell's `PATH`, so use an absolute path there.

### Claude Desktop

Settings → Developer → Edit Config, then add to `claude_desktop_config.json`
(macOS: `~/Library/Application Support/Claude/`, Windows: `%APPDATA%\Claude\`):

```json
{
  "mcpServers": {
    "lumencast": {
      "command": "/path/to/lumencast-cli",
      "args": ["mcp"]
    }
  }
}
```

To edit a file without the app open, use `"args": ["mcp", "--project", "/path/to/show.ron"]`.
Restart Claude Desktop afterwards. Open the Lumencast editor first: in the default mode the
server stops at start-up if no editor or player is running (use `--connect 127.0.0.1:7878` if
you would rather start Claude first).

### Claude Code

```sh
claude mcp add lumencast -- lumencast-cli mcp
# or offline, on a file:
claude mcp add lumencast-show -- lumencast-cli mcp --project /path/to/show.ron
```

### Cursor

Add to `~/.cursor/mcp.json` (all projects) or `.cursor/mcp.json` (one project):

```json
{
  "mcpServers": {
    "lumencast": {
      "command": "/path/to/lumencast-cli",
      "args": ["mcp"]
    }
  }
}
```

Any other MCP client that can start a stdio server works the same way: command
`lumencast-cli`, arguments `mcp` (plus `--connect` or `--project`).

## Tools

Coordinates are always fractions of the projector image: x and y run 0..1, (0,0) is the
top-left and (1,1) the bottom-right corner (-0.5..1.5 is allowed so shapes can bleed off the
edge). Ids come from `list` or `get_project`.

| Tool | Parameters | Does |
|---|---|---|
| `get_project` | | The whole project as JSON |
| `list` | | Short text summary with every id |
| `add_projector` | | Adds a projector, returns its id |
| `remove_projector` | `id` | Deletes a projector and its surfaces |
| `set_output` | `projector`, `target`: `virtual` / `room` / `display`, `display_name?` | Where the image goes |
| `set_resolution` | `projector`, `width`, `height` (64..8192) | Projector image size |
| `blackout` | `on`, `projector?` | Black out all projectors or one |
| `add_surface` | `projector`, `name?`, `kind?`: `quad` / `polygon`, `points?` | Adds a surface, returns its id (a quad without points is a centred rectangle) |
| `remove_surface` | `id` | Deletes a surface |
| `set_points` | `surface`, `points` | Replaces the outline (quad: exactly 4, TL TR BR BL); refuses an outline with almost no area, warns about one that crosses itself |
| `set_mask` | `surface`, `mask?`, `feather?`, `grow?` | Makes it a mask (`true`) or a normal surface (`false`); a mask's soft edge (0..100 px) and how far its edge moves (−50..50 px) |
| `set_soft_edges` | `surface?` or `projector?`, `on?`, `width?` (0..400 px), `shape?`: `smooth` / `long`, `edges?`: `all` / `top-bottom` / `left-right` | Soft edges: the surface fades to black towards its outline so no border shows; with `projector` and `on`, every surface of that projector at once |
| `set_projector_fade` | `projector`, `on?`, `width?` (0..400 px) | The projector's whole image fades to black towards its border (hides the grey frame of the image); guides are never faded |
| `move_surface` | `surface`, `dx`, `dy` | Moves a surface (fractions of the image) |
| `set_look` | `surface`, `pattern?`, `color?`, `color_b?`, `speed?`, `scale?`, `opacity?`, `enabled?`, `locked?` | Changes what a surface shows; `locked` stops mouse drags in the editor from moving it |
| `set_source` | `surface`, `kind`: `pattern` / `image` / `camera` / `scene`, `path?` (image), `camera?`, `mirror?` (camera), `preset?`, `depth?`, `contrast?` (`punch?` also works), `light?` (scene) | Pattern, a PNG/JPEG file (relative to the project folder or absolute), a live camera, or a trompe-l'oeil scene (`window`, `tunnel`, `cubes`, `room`, `bricks`) |
| `set_viewer` | `surface`, `distance`, `height`, `offset?`, `width?` + `wall_height?` | Where the viewer of a scene stands (metres from the wall, eye height above the surface's bottom edge, offset from its centre) and optionally the surface's real size |
| `set_react` | `surface`, `on`, `target?`: `brightness` / `speed` / `size`, `sensitivity?` (0..1), `rest?` (0..1), `camera?` | React to movement: what the camera sees moving drives the surface |
| `set_people_mask` | `projector`, `on?`, `camera?`, `grow?` (0..200 px), `feather?` (0..100 px), `mode?`: `black` / `dim`, `level?` (0..1), `ignore_projection?` | "Don't light people": black (or dim) where the camera sees people in front of the projector; `on` also works in Show. `ignore_projection` also finds people the projection lands on (learn the light first with `align_camera` `light`) |
| `set_sensors` | `on?` | Listen for sensors (people from radars, phones and tools on UDP 9100, OSC 9000, WebSocket 9101); none: report it |
| `set_people_hold` | `seconds?` (0..3) | How long a person the cameras lose for a moment is kept where they were heading, with their silhouette (default 1 s); none: report it |
| `set_shadow_outline` | `projector`, `on?`, `style?`: `glow` / `neon` / `contours` / `sparks` / `echo`, `color?`: `cycle` / `content` / `fixed`, `rgb?` ([r, g, b] 0..1), `thickness?` (1..80 px), `strength?` (0..1), `speed?` (0..4), `fill?` | Draws around people's shadows on the wall, just outside their bodies, with or without the people mask; `on` also works in Show |
| `align_camera` | `projector`, `camera`, `action`: `start` / `touch` / `light` / `solve` / `clear`, `targets?` (4 or 9, touch only) | Maps a camera's picture onto a projector's image: `start` projects dots one at a time and finds them, `touch` shows numbered targets a person touches with a hand (running editor; any camera angle); `light` then learns how the projection looks to the camera (about 3 s), for `ignore_projection`. The drawing camera is set with `run_command` `fx <id> draw-camera <name>` |
| `set_events` | `enabled?`, `osc_host?` + `osc_port?`, `midi?`, `midi_channel?` | Sends people events to music software over OSC and MIDI; `midi` is `off`, `virtual` or a port name |
| `add_zone` | `name`, `kind`: `floor` / `projector`, `rect`, `projector?` | Adds a people-event zone (floor metres or projector-image coordinates) |
| `remove_zone` | `name` | Removes a people-event zone |
| `test_events` | | Sends one of every music-event message (running editor) |
| `render_snapshot` | `target`: projector id or `"room"`, `guides?` (live editor only) | Returns a PNG image (at most 1280 px wide), without the editor's projector guides unless `guides` is true |
| `set_guides` | `on` | Editor only: show the shape being edited on the projectors (outline, points, crosshair) |
| `select_surfaces` | `surfaces?` (ids), `mode?`: `all` / `none` / `invert` | Editor only: select surfaces as if clicked (never saved, not an undo step) |
| `list_displays` | | Connected displays as JSON |
| `run_command` | `line` | One line of the text command language (escape hatch) |
| `help` | | The command language and the connection mode |

Patterns: `testcard`, `solid`, `plasma`, `rings`, `stripes`, `pulse`, `grid`. Colours are
`[r, g, b]` with 0..1 each. Bad input comes back as a readable tool error (`isError: true`), for
example `opacity must be between 0 and 1, got 5`, and changes nothing.

`get_project` includes each surface's `source.kind` (`"Pattern"`, `{"Image": {"path"}}`,
`{"Camera": {"device", "mirror"}}` or `{"Scene": {"preset", "depth", "punch", "light"}}`, where `punch` is the Contrast setting), `react`
(`null` or `{target, sensitivity, rest, device}`), `role` (`"Content"` or `"Mask"`; make a mask
with `run_command` `role 2 mask`) and `world` (`size`: `null` or `[width, height]` in metres,
`viewer`: `{distance, height, offset}`).
Camera access is always granted by a person in the editor (or when the player starts); an agent
can switch a surface to a camera, but it shows a dim test card until access is granted.

Drawable wall: make a surface a drawing wall with `run_command` `source <id> drawing`, then pick
the drawing camera (`fx <id> draw-camera <name>`) and when hands draw (`fx <id> draw-when
touching|held`). For a spray-paint wall: `fx <id> brush-style spray`, `fx <id> spread <0..1>`,
`fx <id> drips on|off`, and an on-wall colour palette people pick from with `fx <id> palette on`,
`fx <id> palette position bottom|top` and `fx <id> palette colors <#rrggbb> ...`.

Phones as cameras: `run_command` `phone-camera on` turns on the editor's phone camera page and
replies with its address and PIN (a person scans the QR code in Cameras ▸ Add phone camera and
taps Start camera on the phone); `phone-camera` alone lists the phones sending, and `list_people`
and `status` mention them too. A phone sending under the name `Stage left` is the camera
`phone:Stage left` in every tool that takes a `camera`.

## Example prompts

- "Map the left window of the facade and make it pulse blue."
- "Show me what projector 1 outputs right now."
- "Add a second projector, set it to 1280x800 and send it to the display called EPSON PJ."
- "Draw a triangle over the gable at the top centre, fill it with slow plasma in orange and
  purple, then show me the 3D room."
- "Fade every surface on projector 3 to 50 % and hide the test card."
- "Show /Users/me/show/poster.png on the wall surface."
- "Put the webcam on surface 2, mirrored, and make surface 1 pulse brighter when people move."
- "Black out everything."
- "Turn on the phone camera and put the phone's picture on surface 3."

A typical agent loop is: `list` → `add_surface` / `set_points` → `set_look` →
`render_snapshot` → adjust the points → `render_snapshot` again.

## Safety

- **Local only.** The editor binds its control port to `127.0.0.1`, and `lumencast-cli mcp`
  refuses to connect to anything that is not a loopback address. Nothing is exposed to the
  network. (The player binds whatever `--control` address you give it; keep the default unless
  you deliberately want network control.)
- The control protocol has no authentication, so any program running as a user on the same
  computer can send commands. Do not run Lumencast on shared machines you do not trust.
- MCP traffic only goes over the stdin/stdout of the process your MCP client started; logs go to
  stderr.
- Agents cannot stop the player through MCP (`quit` is refused). In the editor every agent
  change can be undone. In `--project` mode changes are written to the file straight away, so
  keep a copy (or use version control) if you want to go back.
- Snapshots in live mode are written to the system temp folder and deleted after reading.

## How it works

`lumencast-cli mcp` turns every tool call into one line of the Lumencast command language
(several changes become one `batch ... ; ...` line, applied all or nothing). In live mode the
line goes over the local TCP control protocol (`lumencast-control`) to the editor or player,
whose UI thread applies it; `render_snapshot` asks the host to write its current output to a
PNG. In offline mode the same lines are applied to the project in memory and saved, and
snapshots are rendered with `lumencast-render` without a window.

Agent commands the hosts answer on top of the normal language:

```
get-project                  the whole project as JSON (several lines)
snapshot <projector|room> <absolute-path.png>
displays [json]
batch <cmd> ; <cmd> ...      several commands as one step (all or nothing)
```

## Development

```sh
cargo test -p lumencast-mcp          # tool mapping, validation, offline backend, images
cargo test -p lumencast-cli --test mcp   # end-to-end: spawns `lumencast-cli mcp` and speaks JSON-RPC
```

Snapshot tests skip themselves when no GPU adapter is available.

## License

GPL-3.0-or-later, like the rest of Lumencast.

## Author and support

- Portfolio: https://ryyansafar.site
- GitHub: https://github.com/ryyansafar
- Buy me a coffee: https://buymeacoffee.com/ryyansafar
- PayPal: https://www.paypal.com/paypalme/ryyansafar
- Razorpay: https://razorpay.me/@ryyansafar
