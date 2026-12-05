//! lumencast-cli: play, inspect and control lumencast projects without the editor.

mod commands;
mod player;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

const DEFAULT_CONTROL: &str = lumencast_control::DEFAULT_ADDR;

#[derive(Parser)]
#[command(
    name = "lumencast-cli",
    version,
    about = "lumencast lite: play and control projection mapping shows from the command line",
    long_about = "lumencast lite: play and control projection mapping shows from the command line.\n\n\
        A project file (.ron) describes one or more projectors and the surfaces (shapes) each one \
        shows. Create one with `new`, change it with `exec`, preview it as a picture with `render`, \
        and play it on real projectors with `run`. While `run` is playing, other programs can \
        change the show live with `send`, and AI agents can drive it through `mcp`.\n\n\
        Commands use the same simple language everywhere, e.g. \"opacity 2 0.5\" or \
        \"pattern 2 plasma\". Run `lumencast-cli exec <file> help` to see them all."
)]
struct Cli {
    /// Show more log messages (-v info, -vv debug). RUST_LOG overrides this.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    verbose: u8,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the displays (monitors and projectors) connected to this computer.
    ///
    /// Use the names shown here as a projector's display target in a project file.
    Displays {
        /// Print the list as JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Create a sample project file to start from.
    New {
        /// Where to write the project, e.g. show.ron.
        path: PathBuf,
        /// How many projectors the project should have (each gets one rectangle surface).
        #[arg(long, short = 'p', default_value_t = 1, value_parser = clap::value_parser!(u16).range(1..=16))]
        projectors: u16,
        /// Overwrite the file if it already exists.
        #[arg(long)]
        force: bool,
    },
    /// Check that a project file is valid and print what is in it.
    ///
    /// Also warns (on stderr) about every projector whose display is not connected right now,
    /// every missing image or video and every outline that crosses itself (folded) or encloses
    /// almost no area (collapsed).
    Validate {
        /// The project file to check.
        path: PathBuf,
        /// Exit with status 1 if there are any warnings (e.g. a display is not connected, or an
        /// outline is folded or collapsed).
        #[arg(long)]
        strict: bool,
    },
    /// Apply one or more commands to a project file and save it.
    ///
    /// Each command is one quoted argument, e.g.
    ///   lumencast-cli exec show.ron "pattern 2 plasma" "opacity 2 0.5"
    /// Use "list" to see the ids (projectors and surfaces are numbered separately) and "help"
    /// for every command. If any command fails, nothing is saved. Warnings about displays that
    /// are not connected are printed on stderr.
    Exec {
        /// The project file to change.
        path: PathBuf,
        /// Commands to apply, in order.
        #[arg(required = true, num_args = 1..)]
        commands: Vec<String>,
    },
    /// Render one frame of a project to a PNG image, without opening a window.
    Render {
        /// The project file to render.
        path: PathBuf,
        /// The PNG file to write.
        #[arg(long, short)]
        out: PathBuf,
        /// Which projector to render (its id from `validate` or "list"). Default: the first.
        #[arg(long)]
        projector: Option<u32>,
        /// Render the 3D practice room (all projectors shining into a room) instead.
        #[arg(long, conflicts_with = "projector")]
        room: bool,
        /// Animation time in seconds (animated patterns look different at different times).
        #[arg(long, default_value_t = 0.0)]
        time: f32,
        /// Image size for --room, as WIDTHxHEIGHT.
        #[arg(long, default_value = "1280x720", value_parser = commands::parse_size)]
        room_size: [u32; 2],
    },
    /// Play a project live: one window (or fullscreen display) per projector.
    ///
    /// Projectors set to a display open fullscreen on it; virtual projectors open a normal
    /// window. While playing, type commands on the keyboard (stdin) or send them over the
    /// network with `lumencast-cli send`. Extra commands here: save, reload, quit.
    /// Press Esc or close a window to stop.
    Run {
        /// The project file to play.
        path: PathBuf,
        /// Address to listen on for control commands (host:port). Only this address is used,
        /// so the default accepts connections from this computer only.
        #[arg(long, default_value = DEFAULT_CONTROL)]
        control: String,
        /// Do not read commands from the keyboard / stdin.
        #[arg(long)]
        no_stdin: bool,
        /// Reload the project automatically when the file changes on disk.
        #[arg(long)]
        watch: bool,
    },
    /// Send one command to a running player (`lumencast-cli run`) or editor and print its reply.
    ///
    /// Example: lumencast-cli send "opacity 2 0.5". Exit status: 0 done; 1 the program answered
    /// with an error; 2 refused (the editor's show is locked); 3 no answer in time (a busy or
    /// minimised editor); 4 nothing is listening at that address.
    Send {
        /// The command to send (several words are joined with spaces).
        #[arg(required = true, num_args = 1..)]
        command: Vec<String>,
        /// Address of the player's control port.
        #[arg(long, default_value = DEFAULT_CONTROL)]
        addr: String,
        /// Seconds to wait for the answer.
        #[arg(long, default_value_t = 15, value_parser = clap::value_parser!(u64).range(1..=600))]
        timeout: u64,
    },
    /// Let AI agents (Claude, Cursor, ...) drive lumencast through MCP over stdin/stdout.
    ///
    /// Start this from an MCP client, e.g. `claude mcp add lumencast -- lumencast-cli mcp`.
    /// By default it connects to a running editor or player on 127.0.0.1:7878 and fails if
    /// none is running. --connect chooses another local address; --project edits a project file
    /// directly (saved after every change, snapshots rendered without a window).
    Mcp {
        /// Address of a running editor or player (127.0.0.1 / localhost only).
        #[arg(long, value_name = "HOST:PORT", conflicts_with = "project")]
        connect: Option<String>,
        /// Edit this project file without a running editor or player.
        #[arg(long, value_name = "FILE")]
        project: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let level = match cli.verbose {
        0 => "warn,lumencast_cli=info",
        1 => "info",
        _ => "debug",
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(level)).init();

    let result = match cli.command {
        Cmd::Displays { json } => commands::displays(json),
        Cmd::New { path, projectors, force } => commands::new(&path, projectors as usize, force),
        Cmd::Validate { path, strict } => commands::validate(&path, strict),
        Cmd::Exec { path, commands } => commands::exec(&path, &commands),
        Cmd::Render { path, out, projector, room, time, room_size } => {
            commands::render(commands::RenderOptions { path: &path, out: &out, projector, room, time, room_size })
        }
        Cmd::Run { path, control, no_stdin, watch } => {
            player::run(player::RunOptions { path, control, stdin: !no_stdin, watch })
        }
        Cmd::Send { command, addr, timeout } => {
            commands::send(&addr, &command.join(" "), std::time::Duration::from_secs(timeout))
        }
        Cmd::Mcp { connect, project } => {
            let mode = match (project, connect) {
                (Some(path), _) => lumencast_mcp::Mode::Project(path),
                (None, Some(addr)) => lumencast_mcp::Mode::Connect { addr, required: false },
                (None, None) => lumencast_mcp::Mode::Connect { addr: DEFAULT_CONTROL.into(), required: true },
            };
            lumencast_mcp::run_stdio(mode).map_err(anyhow::Error::msg)
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            match e.downcast_ref::<commands::Exit>() {
                Some(exit) => ExitCode::from(exit.code),
                None => ExitCode::FAILURE,
            }
        }
    }
}
