//! lumencast control: the local text protocol that lets other programs (the `lumencast-cli
//! send` command, scripts, the MCP server for AI agents) drive a running editor or player.
//!
//! [`server`] is the transport (TCP listener, client, framing); [`host`] holds the extra
//! commands every host answers (`get-project`, `snapshot`, `displays`, `batch`) and helpers to
//! answer them consistently. Hosts bind to 127.0.0.1 only.

pub mod host;
pub mod server;

pub use host::{HostCommand, SnapshotTarget, EDITOR_HELP, HOST_HELP};
pub use server::{channel_handler, request, request_checked, ControlServer, Handler, Request, RequestError};

/// The address hosts listen on unless told otherwise.
pub const DEFAULT_ADDR: &str = "127.0.0.1:7878";
