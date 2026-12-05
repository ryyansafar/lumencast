//! Runs `lumencast-cli mcp --project <file>` as a child process and talks MCP (JSON-RPC over
//! stdio) to it, the way Claude Desktop or Claude Code would.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use serde_json::{json, Value};

const TIMEOUT: Duration = Duration::from_secs(30);

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lumencast-cli"));
    c.env("RUST_LOG", "error");
    c
}

struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    next_id: u64,
}

impl Mcp {
    fn start(args: &[&str]) -> Mcp {
        let mut child = bin()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("start lumencast-cli mcp");
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let stdin = child.stdin.take();
        Mcp { child, stdin, lines, next_id: 1 }
    }

    fn send(&mut self, msg: Value) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
    }

    /// Sends a request and returns its `result`, skipping any notifications in between.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let line = self.lines.recv_timeout(TIMEOUT).unwrap_or_else(|_| panic!("no reply to {method}"));
            let msg: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {line}"));
            if msg["id"] == json!(id) {
                assert!(msg.get("error").is_none(), "{method} failed: {msg}");
                return msg["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, args: Value) -> Value {
        self.request("tools/call", json!({ "name": tool, "arguments": args }))
    }

    fn handshake(&mut self) -> Value {
        let init = self.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "lumencast-test", "version": "0.0.1" }
            }),
        );
        self.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        init
    }

    /// Closes stdin and waits for a clean exit.
    fn finish(mut self) {
        drop(self.stdin.take());
        for _ in 0..100 {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "mcp exited with {status}");
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        panic!("mcp did not exit after stdin closed");
    }
}

fn text_of(result: &Value) -> String {
    result["content"].as_array().unwrap().iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n")
}

fn is_error(result: &Value) -> bool {
    result["isError"].as_bool().unwrap_or(false)
}

fn new_project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lumencast-mcp-it-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("show.ron");
    let o = bin().args(["new", &path.to_string_lossy()]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    path
}

#[test]
fn offline_session_edits_and_saves_the_project() {
    let path = new_project("edit");
    let mut mcp = Mcp::start(&["mcp", "--project", &path.to_string_lossy()]);

    let init = mcp.handshake();
    assert_eq!(init["serverInfo"]["name"], "lumencast");
    assert!(init["capabilities"]["tools"].is_object(), "{init}");
    assert!(init["instructions"].as_str().unwrap().contains("top-left"));

    let tools = mcp.request("tools/list", json!({}));
    let names: Vec<&str> = tools["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for want in [
        "get_project",
        "list",
        "add_projector",
        "remove_projector",
        "set_output",
        "set_resolution",
        "blackout",
        "add_surface",
        "remove_surface",
        "set_points",
        "set_mask",
        "move_surface",
        "set_look",
        "set_source",
        "set_viewer",
        "set_react",
        "set_people_mask",
        "set_shadow_outline",
        "align_camera",
        "render_snapshot",
        "list_displays",
        "select_surfaces",
        "list_cues",
        "list_people",
        "cue_go",
        "cue_back",
        "cue_jump",
        "run_command",
        "help",
    ] {
        assert!(names.contains(&want), "missing tool {want}: {names:?}");
    }
    let add = tools["tools"].as_array().unwrap().iter().find(|t| t["name"] == "add_surface").unwrap();
    assert!(add["inputSchema"]["properties"]["points"].is_object(), "{add}");

    let project: Value = serde_json::from_str(&text_of(&mcp.call("get_project", json!({})))).unwrap();
    let pid = project["projectors"][0]["id"].as_u64().unwrap();

    let added = mcp.call(
        "add_surface",
        json!({ "projector": pid, "name": "Left window", "kind": "polygon",
                "points": [[0.1, 0.2], [0.3, 0.2], [0.3, 0.5], [0.1, 0.5], [0.05, 0.35]] }),
    );
    assert!(!is_error(&added), "{added}");
    let reply = text_of(&added);
    let sid: u64 = reply.rsplit(' ').next().unwrap().parse().unwrap_or_else(|_| panic!("no id in '{reply}'"));

    let look =
        mcp.call("set_look", json!({ "surface": sid, "pattern": "pulse", "color": [0.0, 0.3, 1.0], "speed": 2 }));
    assert!(!is_error(&look), "{look}");

    let project: Value = serde_json::from_str(&text_of(&mcp.call("get_project", json!({})))).unwrap();
    let surface = project["projectors"][0]["surfaces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == json!(sid))
        .expect("new surface in get_project")
        .clone();
    assert_eq!(surface["name"], "Left window");
    assert_eq!(surface["source"]["pattern"], "Pulse");
    assert_eq!(surface["source"]["color_a"], json!([0.0, 0.3, 1.0]));

    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("Left window") && saved.contains("Pulse"), "file not saved: {saved}");

    // Bad input becomes a tool error the agent can read, not a crash.
    let bad = mcp.call("set_look", json!({ "surface": sid, "opacity": 5 }));
    assert!(is_error(&bad) && text_of(&bad).contains("opacity must be between 0 and 1"), "{bad}");
    let missing = mcp.call("remove_surface", json!({ "id": 9999 }));
    assert!(is_error(&missing) && text_of(&missing).contains("no surface 9999"), "{missing}");
    assert!(text_of(&mcp.call("list", json!({}))).contains("Left window"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), saved, "failed calls must not change the file");

    mcp.finish();
}

#[test]
fn sources_and_react_round_trip_through_get_project() {
    let path = new_project("sources");
    let mut mcp = Mcp::start(&["mcp", "--project", &path.to_string_lossy()]);
    mcp.handshake();
    let cam = mcp.call("set_source", json!({ "surface": 1, "kind": "camera", "mirror": false }));
    assert!(!is_error(&cam), "{cam}");
    let react = mcp.call("set_react", json!({ "surface": 1, "on": true, "target": "brightness", "sensitivity": 0.7 }));
    assert!(!is_error(&react), "{react}");
    let project: Value = serde_json::from_str(&text_of(&mcp.call("get_project", json!({})))).unwrap();
    let surface = &project["projectors"][0]["surfaces"][0];
    assert_eq!(surface["source"]["kind"], json!({ "Camera": { "device": null, "mirror": false } }), "{surface}");
    assert_eq!(surface["react"]["target"], "Brightness");
    assert_eq!(surface["react"]["sensitivity"], json!(0.7));

    let image = mcp.call("set_source", json!({ "surface": 1, "kind": "image", "path": "media/poster.png" }));
    assert!(!is_error(&image), "{image}");
    let project: Value = serde_json::from_str(&text_of(&mcp.call("get_project", json!({})))).unwrap();
    assert_eq!(
        project["projectors"][0]["surfaces"][0]["source"]["kind"],
        json!({ "Image": { "path": "media/poster.png" } })
    );
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("media/poster.png") && saved.contains("sensitivity: 0.7"), "{saved}");

    let bad = mcp.call("set_source", json!({ "surface": 1, "kind": "image", "path": "clip.mov" }));
    assert!(is_error(&bad) && text_of(&bad).contains("PNG or JPEG"), "{bad}");
    let bad = mcp.call("set_react", json!({ "surface": 1, "on": true, "sensitivity": 3 }));
    assert!(is_error(&bad) && text_of(&bad).contains("between 0 and 1"), "{bad}");
    mcp.finish();
}

#[test]
fn offline_snapshot_returns_a_png_image() {
    let path = new_project("snapshot");
    let mut mcp = Mcp::start(&["mcp", "--project", &path.to_string_lossy()]);
    mcp.handshake();
    let shot = mcp.call("render_snapshot", json!({ "target": "1" }));
    if is_error(&shot) && text_of(&shot).contains("no GPU") {
        println!("note: no GPU adapter available; skipping snapshot test");
        return mcp.finish();
    }
    assert!(!is_error(&shot), "{shot}");
    let image = shot["content"].as_array().unwrap().iter().find(|c| c["type"] == "image").expect("image block");
    assert_eq!(image["mimeType"], "image/png");
    assert!(image["data"].as_str().unwrap().starts_with("iVBORw0KGgo"), "base64 PNG");
    assert!(text_of(&shot).contains("1920x1080, shown at 1280x720"), "{}", text_of(&shot));

    let room = mcp.call("render_snapshot", json!({ "target": "room" }));
    assert!(!is_error(&room), "{room}");
    let bad = mcp.call("render_snapshot", json!({ "target": "kitchen" }));
    assert!(is_error(&bad), "{bad}");
    mcp.finish();
}

#[test]
fn mcp_refuses_remote_addresses_and_missing_files() {
    let o = bin().args(["mcp", "--connect", "192.0.2.1:7878"]).stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("only 127.0.0.1"), "{}", String::from_utf8_lossy(&o.stderr));
    let o = bin().args(["mcp", "--project", "/no/such/show.ron"]).stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("lumencast-cli new"));
    assert!(o.stdout.is_empty(), "nothing but MCP messages may go to stdout");
}

#[test]
fn the_people_mask_round_trips_through_get_project() {
    let path = new_project("people-mask");
    let mut mcp = Mcp::start(&["mcp", "--project", &path.to_string_lossy()]);
    mcp.handshake();
    for (cx, cy, px, py) in [(0.1, 0.1, 0.0, 0.0), (0.9, 0.12, 1.0, 0.0), (0.88, 0.9, 1.0, 1.0), (0.12, 0.85, 0.0, 1.0)]
    {
        let line = format!("align-camera 1 default point {cx} {cy} {px} {py}");
        assert!(!is_error(&mcp.call("run_command", json!({ "line": line }))));
    }
    let solved = mcp.call("align_camera", json!({ "projector": 1, "camera": "default", "action": "solve" }));
    assert!(!is_error(&solved) && text_of(&solved).contains("aligned to P1"), "{solved}");
    let on =
        mcp.call("set_people_mask", json!({ "projector": 1, "on": true, "grow": 55, "mode": "dim", "level": 0.1 }));
    assert!(!is_error(&on), "{on}");
    let project: Value = serde_json::from_str(&text_of(&mcp.call("get_project", json!({})))).unwrap();
    let mask = &project["people"]["masks"][0];
    assert_eq!(mask["enabled"], json!(true), "{project}");
    assert_eq!(mask["grow"], json!(55.0));
    assert_eq!(mask["mode"], json!("Dim"));
    assert_eq!(project["space"]["alignments"][0]["points"].as_array().unwrap().len(), 4);
    let start = mcp.call("align_camera", json!({ "projector": 1, "camera": "default", "action": "start" }));
    assert!(is_error(&start) && text_of(&start).contains("running editor"), "{start}");
    let outline =
        mcp.call("set_shadow_outline", json!({ "projector": 1, "on": true, "style": "neon", "thickness": 6 }));
    assert!(!is_error(&outline) && text_of(&outline).contains("shadow outline on: neon"), "{outline}");
    let project: Value = serde_json::from_str(&text_of(&mcp.call("get_project", json!({})))).unwrap();
    let o = &project["people"]["outlines"][0];
    assert_eq!(
        (o["enabled"].clone(), o["style"].clone(), o["thickness"].clone()),
        (json!(true), json!("Neon"), json!(6.0))
    );
    mcp.finish();
}
