# Agents and MCP

Lumencast includes an **MCP server** (Model Context Protocol). An MCP client is a program that can talk to tools, such as an agent in a chat app or code editor. With the server connected, such a program can look at your show, draw surfaces, change looks and ask for a picture of the result.

This is optional. Lumencast works fully without it, and nothing about it is on by default beyond a local control port that you can switch off.

Contents: [How it connects](#how-it-connects) · [Setup](#setup) · [Tools](#tools-an-agent-can-use) · [What agents can and cannot do](#what-agents-can-and-cannot-do) · [The show lock](#the-show-lock-and-agents) · [Your own AI provider keys](#your-own-ai-provider-keys) · [Safety](#safety)

## How it connects

You do not run a separate server. The MCP server is a mode of the command-line tool: `lumencast-cli mcp`. Your MCP client starts it and talks to it over standard input and output. It then forwards each tool call as one line of the text command language (see [Command line](11-command-line.md)) to a running Lumencast editor.

The editor listens for these lines on `127.0.0.1` (this computer only), on the first free port from 7878 to 7889. In Advanced mode, the bottom bar shows the address: `Control 127.0.0.1:7878`.

There are three ways to run `lumencast-cli mcp`:

| Command | What the agent drives |
|---|---|
| `lumencast-cli mcp` | The running **editor** or **player** on `127.0.0.1:7878`. Fails at start with a hint if none is running. |
| `lumencast-cli mcp --connect 127.0.0.1:7879` | A running editor or player on another local port. It keeps running if nothing answers yet. |
| `lumencast-cli mcp --project show.ron` | A project **file**, with no app open. Every change is saved to the file at once. Snapshots are drawn without a window (needs a graphics driver, no display). |

In the editor, each agent command is **one undo step** (⌘Z). The bottom bar's status line shows what the last agent command was, starting with "Agent:".

## Setup

Build the command-line tool first: `cargo build --release -p lumencast-cli`. The program is `target/release/lumencast-cli`. Use its **full path** in the settings of apps that do not see your shell's PATH (most desktop apps).

Open the Lumencast editor first, then start your MCP client.

Most MCP clients take a JSON configuration with a server entry like this:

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

To work on a file without the editor open:

```json
{
  "mcpServers": {
    "lumencast": {
      "command": "/path/to/lumencast-cli",
      "args": ["mcp", "--project", "/path/to/show.ron"]
    }
  }
}
```

Where the file lives depends on the client. Some clients also have a command to add a server: give it `lumencast-cli` as the command and `mcp` as the argument. Any client that can start a standard-input/output MCP server works the same way. Restart the client after changing its configuration.

## Tools an agent can use

Positions are fractions of the projector picture: x and y run from 0 to 1, (0,0) is the top-left corner and (1,1) the bottom-right. Values from -0.5 to 1.5 are allowed so shapes can bleed off the edge. Ids come from `list` or `get_project`.

| Tool | What it does |
|---|---|
| `get_project` | The whole project as JSON. When the room is scanned or calibrated it also has `space` (the scan's path and alignment, the main wall's size, projector and camera calibrations, surfaces drawn on the scan; room metres) and `space_summary`, a few lines on what is calibrated and how well. Never meshes or pictures. See [Calibration](13-calibration.md). |
| `list` | A short text summary with every id. |
| `add_projector`, `remove_projector` | Add a projector, or delete one and its surfaces. |
| `set_output` | Where a projector's image goes: `virtual`, `room` or `display` (with a display name). |
| `set_resolution` | Projector size in pixels (64 to 8192). |
| `blackout` | Black out everything, or one projector. |
| `add_surface`, `remove_surface` | Add a `quad` or `polygon` surface, or delete one. |
| `set_points`, `move_surface` | Replace a surface's outline, or move it. An outline with almost no area is refused; one that crosses itself is kept with a warning. |
| `set_mask` | Make a surface a mask (or a normal surface again) and give it a soft edge (`feather`, 0..100 px) or move its edge (`grow`, −50..50 px). |
| `set_soft_edges` | Soft edges: a surface fades to black towards its outline (`on`, `width` 0..400 px, `shape` `smooth`/`long`, `edges` `all`/`top-bottom`/`left-right`), or `projector` with `on` for every surface of it at once. |
| `set_projector_fade` | The projector's whole image fades to black towards its border (`on`, `width` 0..400 px). |
| `set_look` | Pattern, colours, speed, scale, opacity, whether it is enabled. |
| `set_source` | `pattern`, `image` (PNG or JPEG path) or `camera` (with `camera` and `mirror`). |
| `set_react` | React to movement: target, sensitivity, rest level and camera. |
| `render_snapshot` | A PNG of a projector or the `room`, at most 1280 pixels wide. Add `guides` to keep the editor's projector guides in the picture. |
| `set_guides` | Editor only: switch the projector guides. |
| `list_displays` | Connected displays as JSON. |
| `list_cues` | The cue list: numbers, names, fade and follow times; `>` marks the current cue in a running show. |
| `cue_go`, `cue_back`, `cue_jump` | Play cues in a running editor or player: the next cue, the one before, or a cue by number. Allowed while the show is locked. See [Cues](14-cues.md). |
| `run_command` | One line of the text command language. |
| `help` | The command language and the connection mode. |

A typical agent loop: `list`, then `add_surface` or `set_points`, then `set_look`, then `render_snapshot`, adjust, `render_snapshot` again. Bad input comes back as a readable error and changes nothing. Several changes at once are applied all-or-nothing.

Example requests you could give an agent:

- "Show me what projector 1 outputs right now."
- "Draw a triangle over the gable at the top centre and fill it with slow plasma in orange and purple."
- "Add a second projector, set it to 1280×800 and send it to the display called EPSON PJ."
- "Put the webcam on surface 2, mirrored, and make surface 1 pulse brighter when people move."
- "Black out everything."

## What agents can and cannot do

**Can:** read the project, take pictures of the output, add and edit projectors and surfaces, change looks and sources, switch Blackout, and (in the editor) switch the projector guides.

**Cannot:**

- Grant itself the camera. Camera access is always given by a person, in the editor. An agent can switch a surface to a camera, but it shows a dim test card until you allow it.
- Quit the player. The `quit` command is refused through MCP.
- Reach beyond this computer. The editor only listens on `127.0.0.1`, and `lumencast-cli mcp` refuses to connect to a non-local address.
- Change a project while the show is locked (see below).
- Save for you in the editor, unless it sends the `save` command (which also is refused when locked). Agent edits in the editor are normal unsaved changes: you can undo them or save them.

**Be careful:** in `--project` mode, every change is written to the file straight away. Keep a copy.

You can turn all of this off: in the editor's project menu choose **Settings…** and untick **Agent access (local programs can read and change this project)**. Every command then gets "agent access is turned off in Lumencast's Settings". Start the editor with `--no-control` to not open the port at all.

## The show lock and agents

While the Show view is locked, every agent and script is **read-only**, with two exceptions, Blackout and cue playback:

- Allowed: reading (`list`, `status`, `get-project`, `displays`, `cues`), snapshots, **blackout on or off** (all projectors or one), and **cue playback**: `go`, `back`, `cue <number>`, `release` (the MCP tools `cue_go`, `cue_back`, `cue_jump`). Playing cues changes what the outputs show, never the project.
- Refused: everything else, including editing cues (`cue-record`, `cue-update`, `cue-fade`), with the reply `refused: show is locked; unlock in the editor`.

The bottom bar says "Agents: read-only" while locked. This means a stray agent or a script cannot spoil a performance, but a person with the other program can still black out the projectors in an emergency.

The bottom bar's agent chip has these wordings: "Control 127.0.0.1:7878" (Advanced; the port in use), "Agents: off" (Simple mode; read it as "nothing is shown here", the control port is still listening), "Agents: read-only" (show locked) and "Control port busy" (ports 7878 to 7889 were all in use).

## Your own AI provider keys

Lumencast has a layer for connecting your own AI provider (a hosted service or a local one), meant for generating shaders and images. It is **in progress and not connected to the editor**: the editor's **Settings…** window currently says "AI: off. Nothing leaves this computer."

How keys are handled in that layer, so you know what to expect:

- Keys are never written into project files or the providers settings file.
- A key is looked up first in an environment variable named after the provider, `<PROVIDER>_API_KEY` (for a provider id `openai`, that is `OPENAI_API_KEY`), then in the operating system's keychain (service name `lumencast`, account name = the provider id).
- Providers are listed in a `providers.toml` file in the per-user config folder (`lumencast` folder), which never holds keys.

This does not affect MCP: connecting an agent through MCP needs no provider key from Lumencast. Your MCP client uses its own.

## Safety

- The control port has no password. Any program running as your user on this computer can send it commands. Do not run Lumencast on a shared computer you do not trust.
- MCP traffic only travels over the standard input and output of the process your client started.
- Snapshots in live mode are written to the system's temporary folder and deleted after reading.

Back to: [Command line](11-command-line.md) · Next: [Shortcuts](shortcuts.md).
