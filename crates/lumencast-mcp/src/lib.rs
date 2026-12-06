//! lumencast MCP server: lets AI agents (Claude Desktop, Claude Code, Cursor, ...) drive
//! lumencast through the Model Context Protocol over stdio.
//!
//! Two modes: [`Mode::Connect`] talks to a running editor or `lumencast-cli run` player over the
//! local control protocol (`lumencast-control`), [`Mode::Project`] edits a project file directly
//! and renders snapshots headlessly. Only loopback addresses are ever used.

pub mod backend;
pub mod image;
pub mod server;
pub mod tools;
pub mod tools_mask;
pub mod tools_soft;

use std::path::PathBuf;

use rmcp::ServiceExt;

use backend::{Backend, Live, Offline};
pub use server::LumencastServer;

pub enum Mode {
    /// Drive a running editor or player. With `required`, fail at start-up if nothing answers
    /// (used for the default address); otherwise keep running and report it per tool call.
    Connect { addr: String, required: bool },
    /// Edit this project file offline.
    Project(PathBuf),
}

/// Builds the backend for `mode`, checking the connection or the file first.
pub fn backend(mode: Mode) -> Result<Box<dyn Backend>, String> {
    match mode {
        Mode::Project(path) => Ok(Box::new(Offline::open(&path)?)),
        Mode::Connect { addr, required } => {
            let live = Live::new(&addr)?;
            if let Err(e) = live.probe() {
                if required {
                    return Err(format!(
                        "no running Lumencast editor or player answered at {}.\n\
                         Start the editor (`lumencast`) or a player (`lumencast-cli run show.ron`) first, \
                         connect to another port with `lumencast-cli mcp --connect 127.0.0.1:7879`, \
                         or edit a file without a running app: `lumencast-cli mcp --project show.ron`.\n({e})",
                        live.addr()
                    ));
                }
                log::warn!("{e} (tool calls will fail until it is running)");
            }
            Ok(Box::new(live))
        }
    }
}

/// Serves MCP on stdin/stdout until the client disconnects. Logs go to stderr only.
pub fn run_stdio(mode: Mode) -> Result<(), String> {
    let backend = backend(mode)?;
    log::info!("lumencast MCP server ready ({})", backend.describe());
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("could not start the async runtime: {e}"))?;
    rt.block_on(async move {
        let service = LumencastServer::new(backend)
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| format!("MCP handshake failed: {e}"))?;
        service.waiting().await.map_err(|e| format!("MCP server stopped: {e}"))?;
        Ok::<(), String>(())
    })?;
    // A pending stdin read cannot be cancelled; don't let it delay exiting.
    rt.shutdown_background();
    Ok(())
}
