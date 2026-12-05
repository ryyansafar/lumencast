//! Runs the built `lumencast-cli` binary. Needs no display; `render` is skipped without a GPU.

use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lumencast-cli"));
    c.env("RUST_LOG", "error");
    c
}

fn run(args: &[&str]) -> Output {
    bin().args(args).output().expect("run lumencast-cli")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A fresh, empty temp folder for one test.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lumencast-cli-it-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn new_project(tag: &str, projectors: &str) -> (PathBuf, String) {
    let path = temp_dir(tag).join("show.ron");
    let p = path.to_string_lossy().into_owned();
    let o = run(&["new", &p, "--projectors", projectors]);
    assert!(o.status.success(), "new failed: {}", stderr(&o));
    (path, p)
}

#[test]
fn new_writes_a_valid_project_and_refuses_to_overwrite() {
    let (path, p) = new_project("new", "3");
    assert!(stdout(&run(&["validate", &p])).contains("3 projector(s) and 3 surface(s)"));
    let text = std::fs::read_to_string(&path).unwrap();
    let again = run(&["new", &p]);
    assert_eq!(again.status.code(), Some(1));
    assert!(stderr(&again).contains("already exists") && stderr(&again).contains("--force"), "{}", stderr(&again));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "file must be untouched");
    assert!(run(&["new", &p, "--force"]).status.success());
    assert!(stdout(&run(&["validate", &p])).contains("1 projector(s)"));
}

#[test]
fn validate_prints_a_summary() {
    let (_path, p) = new_project("validate", "2");
    let o = run(&["validate", &p]);
    assert!(o.status.success(), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.starts_with("ok: 'show' has 2 projector(s) and 2 surface(s)"), "{out}");
    assert!(out.contains("projector 1 'Projector 1' 1920x1080 -> virtual window"), "{out}");
    assert!(out.contains("Projector 2"), "{out}");
}

#[test]
fn exec_applies_commands_and_saves() {
    let (path, p) = new_project("exec", "2");
    let o = run(&["exec", &p, "pattern 2 plasma", "opacity 2 0.5", "list"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("ok surface 2"), "{out}");
    assert!(out.contains("Plasma") && out.contains("opacity 0.50"), "{out}");
    assert!(out.contains("saved"), "{out}");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Plasma") && text.contains("opacity: 0.5"), "{text}");
}

#[test]
fn exec_read_only_commands_do_not_rewrite_the_file() {
    let (path, p) = new_project("exec-ro", "1");
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    let o = run(&["exec", &p, "status"]);
    assert!(o.status.success());
    assert!(!stdout(&o).contains("saved"));
    assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), before);
}

#[test]
fn exec_bad_command_fails_and_saves_nothing() {
    let (path, p) = new_project("exec-bad", "1");
    let before = std::fs::read_to_string(&path).unwrap();
    let o = run(&["exec", &p, "opacity 1 0.1", "frobnicate 7"]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("unknown command 'frobnicate'") && err.contains("nothing was saved"), "{err}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    let o = run(&["exec", &p, "opacity 99 0.5"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("there is no surface 99"), "{}", stderr(&o));
    let o = run(&["exec", &p, "save"]);
    assert!(stderr(&o).contains("only works in the live player"), "{}", stderr(&o));
    let o = run(&["exec", &p, "opacity 1 5"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("opacity must be between 0 and 1, got 5"), "{}", stderr(&o));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "out-of-range values are not clamped and saved");
}

#[test]
fn missing_displays_warn_and_fail_validate_strict() {
    let (path, p) = new_project("display", "2");
    let o = run(&["exec", &p, "output 2 display \"Nope Display\""]);
    assert!(o.status.success(), "{}", stderr(&o));
    let warning =
        "display 'Nope Display' is not connected right now; P2 will show in a virtual window until it is plugged in";
    assert!(stdout(&o).contains(&format!("ok, but {warning}")), "{}", stdout(&o));
    assert!(stderr(&o).contains(&format!("warning: {warning}")), "{}", stderr(&o));
    assert!(std::fs::read_to_string(&path).unwrap().contains("name: \"Nope Display\""), "quotes are stripped");

    let o = run(&["validate", &p]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stderr(&o).contains(&format!("warning: {warning}")), "{}", stderr(&o));
    let o = run(&["validate", &p, "--strict"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("--strict"), "{}", stderr(&o));

    run(&["exec", &p, "output 2 virtual"]);
    assert!(run(&["validate", &p, "--strict"]).status.success());
}

#[test]
fn folded_outlines_warn_and_collapsed_ones_are_refused() {
    let (path, p) = new_project("shapes", "1");
    let o = run(&["exec", &p, "points 1 0 0 0 0 0 0 0 0"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("almost no area") && stderr(&o).contains("nothing was saved"), "{}", stderr(&o));
    assert!(run(&["validate", &p, "--strict"]).status.success());
    let o = run(&["exec", &p, "points 1 0.1 0.1 0.4 0.4 0.4 0.1 0.1 0.4"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("ok surface 1 (warning: the outline crosses itself"), "{}", stdout(&o));
    assert!(stderr(&o).contains("warning: S1 'Surface 1': the outline crosses itself"), "{}", stderr(&o));
    let o = run(&["validate", &p, "--strict"]);
    assert_eq!(o.status.code(), Some(1), "--strict fails on a folded outline");
    assert!(stderr(&o).contains("crosses itself"), "{}", stderr(&o));
    // A collapsed outline written into the file by hand still loads, and --strict fails on it.
    let text = std::fs::read_to_string(&path).unwrap();
    let collapsed = text.replacen("(0.4, 0.4)", "(0.1, 0.1)", 1).replacen("(0.1, 0.4)", "(0.4, 0.1)", 1);
    std::fs::write(&path, collapsed).unwrap();
    let o = run(&["validate", &p, "--strict"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("almost no area"), "{}", stderr(&o));
}

#[test]
fn blackout_is_not_saved() {
    let (path, p) = new_project("blackout", "2");
    let o = run(&["exec", &p, "blackout on", "blackout on 2", "status"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("blackout on (runtime only, not saved)\n"), "{out}");
    assert!(out.contains("blackout on for P2 'Projector 2' (runtime only, not saved)"), "{out}");
    assert!(out.contains("2 blacked out"), "{out}");
    assert!(!out.contains("saved /"), "blackout alone does not rewrite the file: {out}");
    assert!(!std::fs::read_to_string(&path).unwrap().contains("blackout"));
    let o = run(&["validate", &p]);
    assert!(!stdout(&o).contains("blackout"), "{}", stdout(&o));
}

#[test]
fn missing_file_gives_a_clear_error() {
    let dir = temp_dir("missing");
    let missing = dir.join("nope.ron").to_string_lossy().into_owned();
    for args in [vec!["validate", &missing], vec!["exec", &missing, "list"], vec!["render", &missing, "--out", "x.png"]]
    {
        let o = run(&args);
        assert_eq!(o.status.code(), Some(1), "{args:?}");
        let err = stderr(&o);
        assert!(err.starts_with("error: cannot read") && err.contains("nope.ron"), "{args:?}: {err}");
    }
}

#[test]
fn invalid_project_file_is_reported() {
    let dir = temp_dir("invalid");
    let path = dir.join("broken.ron");
    std::fs::write(&path, "(format: 2, name: \"x\"").unwrap();
    let o = run(&["validate", &path.to_string_lossy()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("is not a valid lumencast project"), "{}", stderr(&o));
}

#[test]
fn send_without_a_player_fails_helpfully() {
    // Port 9 on localhost (discard) is essentially never listening.
    let o = run(&["send", "status", "--addr", "127.0.0.1:9"]);
    assert_eq!(o.status.code(), Some(4), "no connection: exit 4");
    assert!(stderr(&o).contains("could not connect to 127.0.0.1:9"), "{}", stderr(&o));
}

/// A fake program on a free local port that answers every line with `reply` (or never, for
/// `None`). Returns its address.
fn fake_program(reply: Option<&'static str>) -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let _ = reader.read_line(&mut line);
            match reply {
                Some(r) => {
                    let _ = (&stream).write_all(format!("{r}\n.\n").as_bytes());
                }
                None => std::thread::sleep(std::time::Duration::from_secs(5)),
            }
        }
    });
    addr
}

#[test]
fn send_tells_refusal_timeout_and_errors_apart() {
    let ok = run(&["send", "status", "--addr", &fake_program(Some("1 projector(s)"))]);
    assert!(ok.status.success(), "{}", stderr(&ok));
    assert_eq!(stdout(&ok), "1 projector(s)\n");
    let refused =
        run(&["send", "remove 1", "--addr", &fake_program(Some("refused: show is locked; unlock in the editor"))]);
    assert_eq!(refused.status.code(), Some(2), "refused: exit 2");
    assert!(stderr(&refused).contains("error: refused: show is locked"), "{}", stderr(&refused));
    let error = run(&["send", "frob", "--addr", &fake_program(Some("error: unknown command 'frob'"))]);
    assert_eq!(error.status.code(), Some(1), "an error answer: exit 1");
    let addr = fake_program(None);
    let silent = run(&["send", "status", "--addr", &addr, "--timeout", "1"]);
    assert_eq!(silent.status.code(), Some(3), "no answer: exit 3");
    let want = format!("no answer from {addr} within 1 s; is a file dialog open in the editor, or is it stuck?");
    assert!(stderr(&silent).contains(&want), "{}", stderr(&silent));
}

#[test]
fn render_writes_png_files() {
    let (path, p) = new_project("render", "2");
    let dir = path.parent().unwrap().to_path_buf();
    let out = dir.join("p.png");
    let o = run(&["render", &p, "--out", &out.to_string_lossy()]);
    if stderr(&o).contains("no GPU available") {
        println!("note: no GPU adapter available; skipping render test");
        return;
    }
    assert!(o.status.success(), "{}", stderr(&o));
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    assert!(stdout(&o).contains("1920x1080"), "{}", stdout(&o));

    let second = dir.join("p2.png");
    let o = run(&["render", &p, "--projector", "2", "--time", "1.5", "--out", &second.to_string_lossy()]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(second.exists());

    let room = dir.join("room.png");
    let o = run(&["render", &p, "--room", "--room-size", "320x200", "--out", &room.to_string_lossy()]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("320x200"), "{}", stdout(&o));
    assert!(std::fs::read(&room).unwrap().starts_with(b"\x89PNG"));

    let o = run(&["render", &p, "--projector", "42", "--out", &dir.join("bad.png").to_string_lossy()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("there is no projector 42"), "{}", stderr(&o));
}

/// Reads the RGB of the pixel at `uv` (0..1) of a PNG file.
fn png_pixel(path: &std::path::Path, uv: [f32; 2]) -> [u8; 3] {
    let img = image::open(path).unwrap().into_rgba8();
    let (w, h) = img.dimensions();
    let p = img.get_pixel((uv[0] * w as f32) as u32, (uv[1] * h as f32) as u32);
    [p[0], p[1], p[2]]
}

#[test]
fn image_sources_render_and_missing_images_are_reported() {
    let (path, p) = new_project("image", "1");
    let dir = path.parent().unwrap().to_path_buf();
    std::fs::create_dir_all(dir.join("media")).unwrap();
    let poster = image::RgbaImage::from_fn(40, 20, |x, _| {
        if x < 20 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 0, 255, 255])
        }
    });
    poster.save(dir.join("media/poster.png")).unwrap();

    let o = run(&["exec", &p, "source 1 image media/poster.png", "list"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("Image poster.png"), "{}", stdout(&o));
    assert!(!stderr(&o).contains("warning"), "the image is found next to the project: {}", stderr(&o));
    assert!(std::fs::read_to_string(&path).unwrap().contains("path: \"media/poster.png\""), "stored relative");
    assert!(run(&["validate", &p, "--strict"]).status.success());

    let out = dir.join("image.png");
    let o = run(&["render", &p, "--out", &out.to_string_lossy()]);
    if stderr(&o).contains("no GPU available") {
        println!("note: no GPU adapter available; skipping the render part");
    } else {
        assert!(o.status.success(), "{}", stderr(&o));
        assert_eq!(png_pixel(&out, [0.3, 0.5]), [255, 0, 0], "left half of the surface shows red");
        assert_eq!(png_pixel(&out, [0.7, 0.5]), [0, 0, 255], "right half shows blue");
        assert_eq!(png_pixel(&out, [0.05, 0.5]), [0, 0, 0], "outside the surface is black");
    }

    std::fs::remove_file(dir.join("media/poster.png")).unwrap();
    let o = run(&["validate", &p, "--strict"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("image 'media/poster.png' can't be found"), "{}", stderr(&o));
    let o = run(&["render", &p, "--out", &out.to_string_lossy()]);
    if !stderr(&o).contains("no GPU available") {
        assert!(o.status.success(), "a missing image never stops a render: {}", stderr(&o));
        let inside = png_pixel(&out, [0.5, 0.5]);
        assert!(inside.iter().all(|c| *c < 200), "dim test card instead: {inside:?}");
    }
    let o = run(&["exec", &p, "source 1 image clip.mov"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("PNG or JPEG"), "{}", stderr(&o));
}

#[test]
fn camera_and_react_commands_are_saved_and_listed() {
    let (path, p) = new_project("camera", "1");
    let o = run(&["exec", &p, "source 1 camera", "react 1 on brightness", "sensitivity 1 0.6", "list"]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("reacts: brightness (sensitivity 0.60)"), "{}", stdout(&o));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Camera(") && text.contains("mirror: true") && text.contains("target: Brightness"), "{text}");
    let o = run(&["exec", &p, "sensitivity 1 2"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("sensitivity must be between 0 and 1, got 2"), "{}", stderr(&o));
    // Offline renders never open a camera: a camera surface shows a dim test card.
    let out = path.parent().unwrap().join("camera.png");
    let o = run(&["render", &p, "--out", &out.to_string_lossy()]);
    if !stderr(&o).contains("no GPU available") {
        assert!(o.status.success(), "{}", stderr(&o));
    }
}

#[test]
fn help_is_available_for_every_subcommand() {
    for sub in ["displays", "new", "validate", "exec", "render", "run", "send", "mcp"] {
        let o = run(&[sub, "--help"]);
        assert!(o.status.success(), "{sub}");
        assert!(stdout(&o).contains("Usage: lumencast-cli"), "{sub}");
    }
}
