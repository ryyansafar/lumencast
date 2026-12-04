//! `lumencast-cli run`: the lite live player.

pub mod app;
pub mod session;
pub mod watch;
pub mod windows;

use std::io;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Result};
use winit::event_loop::{EventLoop, EventLoopProxy};

use app::{App, UserEvent};
use lumencast_control::server::{read_line_capped, ControlServer, Handler, Line, MAX_LINE};
use session::Session;

pub struct RunOptions {
    pub path: PathBuf,
    pub control: String,
    pub stdin: bool,
    pub watch: bool,
}

/// Asks for camera access before any window opens, so the system prompt never appears over a
/// fullscreen projector output. Only when the show uses a camera and nobody has answered yet.
fn ask_camera_access(project: &lumencast_core::Project) {
    use lumencast_camera::Permission;
    if project.cameras_in_use().is_empty() {
        return;
    }
    match lumencast_camera::permission() {
        Permission::Granted => {}
        Permission::Denied => eprintln!(
            "warning: camera access is turned off (macOS: System Settings > Privacy & Security > Camera, for the \
             app you started this from); camera surfaces show a dim test card"
        ),
        Permission::NotAsked => {
            println!("This show uses a camera: answer the camera permission prompt (macOS asks for the terminal app)…");
            let (tx, rx) = mpsc::channel();
            lumencast_camera::request_permission(move |granted| {
                let _ = tx.send(granted);
            });
            match rx.recv_timeout(Duration::from_secs(60)) {
                Ok(true) => println!("camera access granted"),
                Ok(false) => eprintln!("warning: camera access was refused; camera surfaces show a dim test card"),
                Err(_) => {
                    eprintln!("warning: no answer to the camera prompt; the camera starts once access is granted")
                }
            }
        }
    }
}

pub fn run(o: RunOptions) -> Result<()> {
    let session = Session::open(&o.path)?;
    ask_camera_access(&session.project);
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| anyhow!("cannot start the window system (is a display available?): {e}"))?;
    let proxy = event_loop.create_proxy();
    let handler = command_handler(proxy.clone());
    let server = ControlServer::spawn(&o.control, handler.clone()).map_err(|e| {
        anyhow!(
            "could not listen for control commands on {}: {e} (is another player running? choose another address with --control)",
            o.control
        )
    })?;
    if o.stdin {
        spawn_stdin(handler)?;
    }
    let _watcher = if o.watch { Some(watch::spawn(&o.path, proxy)?) } else { None };
    let footer = format!(
        "control: {addr} (e.g. lumencast-cli send --addr {addr} status){}{}\nPress Esc or close a window to quit.",
        if o.stdin { "; also reading commands from stdin" } else { "" },
        if o.watch { "; reloading when the file changes" } else { "" },
        addr = server.addr,
    );
    let mut app = App::new(session, footer);
    event_loop.run_app(&mut app).map_err(|e| anyhow!("the window system stopped with an error: {e}"))?;
    server.wait_idle(Duration::from_millis(500));
    app.error.take().map_or(Ok(()), Err)
}

/// Forwards a command line to the event loop and waits for its reply.
fn command_handler(proxy: EventLoopProxy<UserEvent>) -> Handler {
    let proxy = Mutex::new(proxy);
    Arc::new(move |line: &str| {
        let (tx, rx) = mpsc::channel();
        let event = UserEvent::Command { line: line.to_string(), reply: tx };
        let sent = proxy.lock().map_err(|_| ()).and_then(|p| p.send_event(event).map_err(|_| ()));
        if sent.is_err() {
            return "error: the player is shutting down".into();
        }
        rx.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| "error: the player did not answer in time".into())
    })
}

fn spawn_stdin(handler: Handler) -> Result<()> {
    std::thread::Builder::new().name("stdin".into()).spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            match read_line_capped(&mut input, MAX_LINE) {
                Ok(Line::Text(l)) if l.trim().is_empty() => {}
                Ok(Line::Text(l)) => println!("{}", handler(&l)),
                Ok(Line::TooLong) => eprintln!("error: line too long (max {MAX_LINE} bytes)"),
                Ok(Line::NotUtf8) => eprintln!("error: command is not valid UTF-8 text"),
                Ok(Line::Eof) | Err(_) => break,
            }
        }
    })?;
    Ok(())
}
