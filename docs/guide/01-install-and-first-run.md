# Install and first run

There is no installer yet (installers are **Later**). You build Lumencast from source. It takes a few minutes the first time.

Contents: [Build](#build-from-source) · [macOS bundle](#macos-use-the-app-bundle-for-shows-and-cameras) · [First run](#the-first-run-screen) · [Starting options](#starting-options) · [Where files go](#where-lumencast-keeps-its-files) · [Linux](#linux) · [Windows](#windows)

## Build from source

1. Install Rust 1.95 or newer from <https://rustup.rs>.
2. Get the code and start the editor:

   ```bash
   git clone https://github.com/ryyansafar/lumencast
   cd lumencast
   cargo run --release -p lumencast-app
   ```

   `cargo run -p lumencast-app` (without `--release`) also works and builds faster, but the editor runs slower. Use `--release` for anything you project.

3. The first build downloads and compiles many packages. Later starts are quick.

To check your build, run `cargo test --workspace`.

## macOS: use the app bundle for shows and cameras

macOS only shows the camera permission prompt to a real app. A `lumencast` program started from a terminal is treated as part of the terminal app, and often gets no prompt at all. So for anything that uses the camera, and for shows, build the bundle and open that:

```bash
scripts/bundle-macos.sh                      # release build -> target/Lumencast.app
scripts/bundle-macos.sh --debug              # debug build instead
scripts/bundle-macos.sh --out /tmp/bundle    # put it somewhere else
open target/Lumencast.app --args show.ron
```

The script needs the macOS tools `codesign`, `iconutil`, `sips` and `plutil` (all part of macOS and the Xcode command line tools). It writes the app's Info.plist (bundle id `org.lumencast.editor`, with the text macOS shows in the camera prompt), makes the icon, and signs the bundle ad hoc. If a copy is running when you rebuild, the old bundle is moved to `target/Lumencast.app.old` instead of being overwritten.

You can also double-click `Lumencast.app` in `target/`. Pass a project with `--args show.ron` (or open Lumencast and use **Open…**).

If macOS asks whether you trust the app, that is its normal check for apps that were not downloaded from the App Store. Allow it in System Settings, Privacy & Security.

Camera permission is covered in [Looks](05-looks.md#camera) and [Troubleshooting](troubleshooting.md#the-camera-prompt-never-appears).

## The first-run screen

The first time you start Lumencast with no project to open, you see one question:

> **Where should the light go?**
> You can change this any time.

Below it are cards, one for each connected display that is not your main screen (your projector, listed by its name and size, with the label "Projector"), and always a last card, **This screen** ("Practice in a preview window", "No projector needed").

- The first projector found is already selected. Click a card to choose another.
- If your displays are mirrored, an amber line says "Your displays are mirrored, so the projector can't be used separately." Click **How to switch to extended** for the steps. See [Projectors and outputs](03-projectors-and-outputs.md#mirrored-versus-extended).
- If no projector is connected, the screen says "No projector found. Plug one in and it appears here." The list refreshes every few seconds, so you can plug in now.
- Press **Start** (or Enter). Lumencast opens the sample project "Boxes and wall" on the output you chose.
- **Open a project…** opens a file instead.

The sample has three surfaces: a wall on the test card and two box faces. A line above the canvas guides you in three steps: drag the coloured corners onto your wall, choose what the surface shows, press Show when ready. Each step ticks off when you do it, in any order. After the third, you see "First light done. The sample is yours: save it or start a new project." The guidance does not come back on this computer.

This screen appears only when there is no recent project, no project given on the command line, and no unsaved untitled work waiting to be restored. After that, Lumencast opens your most recent project automatically.

## Starting options

You can start the editor with a project file and these options:

| Option | What it does |
|---|---|
| `show.ron` | Opens that project. |
| `--room` | Starts in the Room view. |
| `--advanced` | Starts with Advanced switched on. |
| `--no-control` | Does not open the local control port (see [Command line](11-command-line.md)). |

Example: `cargo run --release -p lumencast-app -- show.ron --room`.

## Where Lumencast keeps its files

- **Your project** is a readable `.ron` text file wherever you save it.
- **Beside the project:** `show.ron.autosave` (autosave) and a `show.backups` folder (backups). See [Show day](10-show-day.md#autosave-backups-and-recovery).
- **Per-computer settings and untitled autosaves** go in the system data folder: `~/Library/Application Support/Lumencast` on macOS. On other systems this is the standard per-user data folder, in a folder called `Lumencast`. Set the environment variable `LUMENCAST_DATA_DIR` to use another folder. This is handy for seeing the first-run screen again.

## Linux

Install the windowing libraries first (Debian or Ubuntu):

```bash
sudo apt install pkg-config libx11-dev libxcb1-dev libxcb-randr0-dev libxrandr-dev libxkbcommon-dev libwayland-dev libdbus-1-dev libasound2-dev
```

Camera support also needs `clang` and the kernel headers (`libclang-dev`, `linux-libc-dev`). Then use `cargo run --release -p lumencast-app` as above. To extend your desktop onto a projector, use your desktop's display settings and choose "Join displays".

## Windows

Install Rust (with the Visual Studio C++ build tools that rustup asks for) and run `cargo run --release -p lumencast-app`. To extend onto a projector press Win+P and choose Extend.

macOS, Windows and Linux are all built and tested by the project, but the show is planned on macOS. Treat the other systems as less rehearsed.

Next: [Tutorial: your first wall](02-tutorial-first-wall.md).
