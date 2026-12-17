//! The MCP server: one tool per common action, all routed through a [`Backend`].

use std::sync::{Arc, Mutex};

use base64::Engine as _;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{tool, tool_handler, tool_router, ErrorData, ServerHandler};

use crate::backend::Backend;
use crate::image::MAX_WIDTH;
use crate::tools::{self, Shot};

const INSTRUCTIONS: &str = "\
Lumencast is a projection-mapping tool. A project has one or more projectors; each projector \
shows an image made of surfaces (shapes) that are drawn over real objects such as windows, \
doors or a facade. Surface coordinates are fractions of the projector image: x and y run 0..1, \
(0,0) is the top-left and (1,1) the bottom-right corner.

Projectors (1, 2, ...) and surfaces (1, 2, ...) are numbered separately; the editor shows them \
as P1, P2 and S1, S2. Values outside their allowed range are rejected with an error, never \
clamped.

Typical workflow: call `list` (or `get_project` for full detail) to learn the projector and \
surface ids, change things with the specific tools (add_surface, set_points, set_look, ...), \
then call `render_snapshot` to look at the result and adjust. `run_command` accepts any line of \
the text command language (see `help`) for anything the tools do not cover.

Cues are prepared looks a show steps through (list_cues, cue_go, cue_back, cue_jump). While the \
show is locked in the editor only reading, snapshots, blackout and cue playback work; any other \
change is refused until the user unlocks it.";

#[derive(Clone)]
pub struct LumencastServer {
    backend: Arc<Mutex<Box<dyn Backend>>>,
    mode: String,
    tool_router: ToolRouter<Self>,
}

fn fail(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(msg)])
}

fn text(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(msg)])
}

impl LumencastServer {
    pub fn new(backend: Box<dyn Backend>) -> Self {
        let mode = backend.describe();
        Self { backend: Arc::new(Mutex::new(backend)), mode, tool_router: Self::tool_router() }
    }

    /// Runs `f` on the backend on a blocking thread (the backends do network and GPU work).
    async fn with_backend<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut dyn Backend) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let backend = self.backend.clone();
        tokio::task::spawn_blocking(move || {
            let mut b = backend.lock().map_err(|_| "the server is in a bad state; restart it".to_string())?;
            f(b.as_mut())
        })
        .await
        .map_err(|e| format!("internal error: {e}"))?
    }

    /// Validates with `line`, runs the resulting command and turns the reply into a result.
    async fn exec(&self, line: Result<String, String>) -> Result<CallToolResult, ErrorData> {
        let line = match line {
            Ok(l) => l,
            Err(e) => return Ok(fail(e)),
        };
        Ok(match self.with_backend(move |b| b.run(&line)).await {
            Ok(reply) => text(reply),
            Err(e) => fail(e),
        })
    }
}

#[tool_router]
impl LumencastServer {
    #[tool(
        description = "Get the whole project as JSON: projectors (id, name, width, height, target, blackout \
        (runtime only, never saved), placement in the 3D room) and their surfaces (id, name, enabled, opacity, shape points in 0..1 \
        image coordinates with (0,0) top-left, source: kind (\"Pattern\", {\"Image\": {path}}, {\"Camera\": {device, \
        mirror}} or {\"Scene\": {preset, depth, punch (the Contrast setting), light}}), pattern, color_a, color_b, speed, scale, react: null or \
        {target, sensitivity, rest, device}, role: \"Content\" or \"Mask\" (a mask is pure black over every other surface), \
        and world: {size: null (3 m wide, height from the shape) or [width, height] in metres, viewer: {distance, height, \
        offset}} in metres, used by scenes). When the room is scanned or calibrated: space (scan path and \
        room-from-scan transform, measured main wall size, projector and camera calibrations with their \
        points, surfaces drawn on the scan; room metres: x along the main wall, y up, z out of it) and \
        space_summary, a few lines on what is calibrated and how well (no meshes or pictures).",
        annotations(read_only_hint = true)
    )]
    async fn get_project(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("get-project".into())).await
    }

    #[tool(
        description = "Short human-readable summary of every projector and surface with their ids. \
        Call this first to find the ids the other tools need.",
        annotations(read_only_hint = true)
    )]
    async fn list(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("list".into())).await
    }

    #[tool(description = "Add a projector (1920x1080, virtual window, placed beside the others in the 3D \
        room). Returns its id. A project can have up to 16 projectors.")]
    async fn add_projector(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("add-projector".into())).await
    }

    #[tool(
        description = "Delete a projector and all of its surfaces. The last projector cannot be removed.",
        annotations(destructive_hint = true)
    )]
    async fn remove_projector(
        &self,
        Parameters(p): Parameters<tools::ProjectorId>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok(format!("remove-projector {}", p.id))).await
    }

    #[tool(description = "Choose where a projector's image goes: \"virtual\" (a window on this computer), \
        \"room\" (only the 3D practice room) or \"display\" (fullscreen on a connected display / real \
        projector; pass display_name exactly as list_displays shows it). A display that is not \
        connected is accepted so a show can be prepared offline; the reply then warns that the \
        projector shows in a virtual window until it is plugged in.")]
    async fn set_output(&self, Parameters(p): Parameters<tools::SetOutput>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_output(&p)).await
    }

    #[tool(description = "Set a projector's image size in pixels (64..8192 each), normally the real \
        projector's native resolution such as 1920x1080 or 1280x800. Surface coordinates are relative \
        (0..1), so surfaces keep their place.")]
    async fn set_resolution(
        &self,
        Parameters(p): Parameters<tools::SetResolution>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_resolution(&p)).await
    }

    #[tool(description = "Black out every projector (or just one) without changing any surface: on=true \
        shows black, on=false shows the surfaces again. Blackout is live state only and is never \
        saved in the project file.")]
    async fn blackout(&self, Parameters(p): Parameters<tools::Blackout>) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok(tools::blackout(&p))).await
    }

    #[tool(description = "Add a surface (a shape that shows content) to a projector and return its id. \
        Coordinates are 0..1 of the projector image, (0,0) top-left, (1,1) bottom-right. kind \"quad\" \
        takes exactly 4 corners in TL, TR, BR, BL order (or none for a centred rectangle) and warps the \
        content in perspective; kind \"polygon\" takes 3+ points for any outline. Example: the left \
        window of a facade might be quad [[0.1,0.2],[0.3,0.2],[0.3,0.5],[0.1,0.5]].")]
    async fn add_surface(&self, Parameters(p): Parameters<tools::AddSurface>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::add_surface(&p)).await
    }

    #[tool(description = "Delete a surface.", annotations(destructive_hint = true))]
    async fn remove_surface(&self, Parameters(p): Parameters<tools::SurfaceId>) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok(format!("remove {}", p.id))).await
    }

    #[tool(description = "Replace a surface's outline. Points are [[x, y], ...] in 0..1 projector image \
        coordinates, (0,0) top-left (-0.5..1.5 allowed to bleed off the edge). A quad must get exactly \
        4 points (TL, TR, BR, BL); a polygon 3 to 256.")]
    async fn set_points(&self, Parameters(p): Parameters<tools::SetPoints>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_points(&p)).await
    }

    #[tool(description = "Make a surface a mask (pure black over every surface of its projector, to keep \
        light off objects in front of the wall) or a normal surface again, and shape a mask's edge: \
        `feather` 0..100 projector pixels of soft edge, `grow` -50..50 pixels moving the edge out or in. \
        Only the fields you pass change.")]
    async fn set_mask(&self, Parameters(p): Parameters<tools::SetMask>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_mask(&p)).await
    }

    #[tool(description = "Soft edges: a surface fades to black towards its outline, so no border shows on the \
        wall (full immersion). With `surface`: `on`, `width` 0..400 projector pixels at 1080 lines (default \
        80), `shape` \"smooth\" or \"long\" (a gentler fade), `edges` \"all\", \"top-bottom\" or \"left-right\". With \
        `projector` and `on`: soft edges on or off for every surface of that projector at once. Only the fields \
        you pass change; a surface alone reports its settings. Not changeable while the show is locked.")]
    async fn set_soft_edges(
        &self,
        Parameters(p): Parameters<crate::tools_soft::SetSoftEdges>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(crate::tools_soft::set_soft_edges(&p)).await
    }

    #[tool(description = "Projector edge fade: the projector's whole image fades to black towards its border \
        (hides the faint grey frame of a projector's image when content fills it). `on`, `width` 0..400 \
        projector pixels at 1080 lines (default 60). Guides are never faded. Only the fields you pass change; \
        none: report the settings.")]
    async fn set_projector_fade(
        &self,
        Parameters(p): Parameters<crate::tools_soft::SetProjectorFade>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(crate::tools_soft::set_projector_fade(&p)).await
    }

    #[tool(description = "Move a whole surface. dx and dy are fractions of the image size (-2..2): \
        dx=0.1 moves right by a tenth of the width, dy=-0.05 moves up by a twentieth of the height.")]
    async fn move_surface(&self, Parameters(p): Parameters<tools::MoveSurface>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::move_surface(&p)).await
    }

    #[tool(description = "Change what a surface shows; only the fields you pass change, all in one undo \
        step. pattern: testcard, solid, plasma, rings, stripes, pulse (smooth breathing) or grid. \
        Colours are [r, g, b] with 0..1 each (blue = [0, 0.3, 1]). speed 0..10 (1 normal, 0 frozen), \
        scale 0.05..10 (pattern size), opacity 0..1, enabled true/false to show or hide, locked \
        true/false so mouse drags in the editor cannot move it.")]
    async fn set_look(&self, Parameters(p): Parameters<tools::SetLook>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_look(&p)).await
    }

    #[tool(description = "Choose what a surface shows: kind \"pattern\" (its built-in pattern; pick which \
        with set_look), \"image\" (a PNG or JPEG file: `path` absolute or relative to the project file's \
        folder; a missing file shows a dim test card), \"camera\" (a live webcam picture: `camera` is the \
        camera's name, omit it for the first camera found; `mirror` flips the picture left to right and is \
        on for a new camera source) or \"scene\" (a trompe-l'oeil illusion drawn for one viewer, see set_viewer: \
        `preset` window, tunnel, cubes, room or bricks; optional `depth` 0..1, `contrast` 0..1 (for cheap \
        projectors; `punch` also works) and `light` 0..360 degrees; without `preset` only those change), \"video\" (an MP4 or MOV \
        movie in `path`, looping; tune it with run_command `video <id> speed|loop`), or an effect that follows \
        people: \"silhouette\" (`preset` liquid, echoes, neon, ripples, reveal or particles; tune it with \
        run_command `silhouette <id> ...`), \"follow-spot\", \"footsteps\" or \"drawing\" (a drawable wall; \
        tune them with run_command `fx <id> ...`; `fx <id> draw-camera <name>` makes one camera's hands the \
        only ones that draw on that projector, `fx <id> draw-when touching|held`; for a spray-paint wall \
        `fx <id> brush-style spray`, `fx <id> spread <0..1>`, `fx <id> drips on|off`, and an on-wall colour \
        palette with `fx <id> palette on`, `fx <id> palette position bottom|top`, `fx <id> palette colors <#rrggbb> ...`). \
        Scenes use the surface's colours and speed (set_look). Camera access is granted by the user in the editor; until then a camera \
        surface shows a dim test card.")]
    async fn set_source(&self, Parameters(p): Parameters<tools::SetSource>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_source(&p)).await
    }

    #[tool(description = "Where the viewer stands for a surface's trompe-l'oeil scene, in metres: \
        `distance` from the wall to the eyes (0.3..30), `height` of the eyes above the surface's bottom edge \
        (-10..10) and `offset` right of the surface's centre (negative: left; default 0). Optionally the \
        surface's real size: `width` and `wall_height` together (0.1..50 each; until set, 3 m wide with the \
        height its shape suggests). The illusion is exact from that one spot.")]
    async fn set_viewer(&self, Parameters(p): Parameters<tools::SetViewer>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_viewer(&p)).await
    }

    #[tool(description = "React to movement: the more a camera sees moving, the stronger one look parameter \
        of the surface. on=true/false. target: \"brightness\" (default, any source; a scene's contrast too), \"speed\" \
        or \"size\" (patterns and scenes; a scene's size is its depth). sensitivity 0..1: how little movement gives the full effect (default 0.5, a waving \
        hand). rest 0..1: the level when nothing moves, as a fraction of the full value (default 0.2). \
        camera: the camera that watches a pattern surface (a camera surface uses its own; omit for the first \
        camera found). Has no effect on image surfaces.")]
    async fn set_react(&self, Parameters(p): Parameters<tools::SetReact>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_react(&p)).await
    }

    #[tool(description = "\"Don't light people\" on a projector: where a camera sees people in front of it, the \
        projector shows black (or a dim level), so nobody is dazzled and their shadow is a clean cut-out. on: \
        true/false (allowed during the locked show). camera: a camera name or \"default\". grow 0..200 and \
        feather 0..100: projector pixels at 1080 lines past the body (cover the camera's delay) and the soft \
        edge. mode \"black\" or \"dim\" with level 0..1 (light left on people). ignore_projection: also find \
        people the projection lands on (its colours on their bodies camouflage them), from how the projection \
        looks to the camera (learn it first with align_camera action \"light\"). The camera must be aligned to \
        the projector first (align_camera). Only the fields you pass change; none: report the settings.")]
    async fn set_people_mask(
        &self,
        Parameters(p): Parameters<crate::tools_mask::SetPeopleMask>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(crate::tools_mask::set_people_mask(&p)).await
    }

    #[tool(description = "How long a person the cameras lose for a moment (camouflaged by the projection, a \
        missed picture) is kept where they were heading, with their silhouette, so the people mask keeps \
        covering them: seconds 0..3 (default 1; 0 drops them at once). Without seconds: report it.")]
    async fn set_people_hold(
        &self,
        Parameters(p): Parameters<crate::tools_mask::SetPeopleHold>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(crate::tools_mask::set_people_hold(&p)).await
    }

    #[tool(description = "Listen for sensors: people from radars, phones and tools on the sensor bus (UDP \
        9100 JSON lines, OSC on 9000, WebSocket 9101), the Cameras panel's \"Listen for sensors\". on: true or \
        false; without it, report it. A project setting, refused while the show is locked. With music events \
        sent to 127.0.0.1:9000 this clashes with the bus's OSC port; status then warns.")]
    async fn set_sensors(
        &self,
        Parameters(p): Parameters<crate::tools_mask::SetSensors>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok(crate::tools_mask::set_sensors(&p))).await
    }

    #[tool(description = "Shadow outline on a projector: draws around the shadows people cast on the wall, live, \
        just outside their bodies (past the people mask's grow margin, so it never lights people), with or \
        without the people mask on. on: true/false (allowed during the locked show). style: glow (soft halo), \
        neon (crisp line), contours (rings rippling outward), sparks (thrown off the edge, more when people \
        move) or echo (fading copies of past outlines). color: cycle (default), content (the picture just \
        outside the edge) or fixed with rgb 0..1. thickness 1..80 projector pixels at 1080 lines, strength \
        0..1, speed 0..4, fill: wash the shadow with the colour (lights people). Uses the people mask's \
        camera and alignment. Only the fields you pass change; none: report the settings.")]
    async fn set_shadow_outline(
        &self,
        Parameters(p): Parameters<crate::tools_mask::SetShadowOutline>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(crate::tools_mask::set_shadow_outline(&p)).await
    }

    #[tool(description = "Align a camera's picture to a projector's image (for the people mask and for people \
        effects placed \"aligned\"). action \"start\": the projector shows dots one at a time and the editor finds \
        them in the camera picture (about 10 s; needs the running editor; check the result with get_project or \
        list). \"touch\": touch the dots: the projector shows `targets` (4 or 9) numbered targets and a person \
        touches each with a hand, holding still for a second (any camera angle; exact for hands on the wall). \
        \"light\": learn how the projection looks to the camera (black, white, red, green, blue and grey for \
        about 3 s, after the alignment; needed for set_people_mask ignore_projection). \"solve\": solve from \
        points already measured. \"clear\": forget it. camera: name or \"default\".")]
    async fn align_camera(
        &self,
        Parameters(p): Parameters<crate::tools_mask::AlignCamera>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(crate::tools_mask::align_camera(&p)).await
    }

    #[tool(
        description = "Render what a projector outputs (target = its id) or the 3D practice room with every \
        projector shining into it (target = \"room\") and return it as a PNG image so you can see the \
        result. Large frames are scaled down to at most 1280 pixels wide. The editor's projector \
        guides are left out unless guides = true.",
        annotations(read_only_hint = true)
    )]
    async fn render_snapshot(
        &self,
        Parameters(p): Parameters<tools::RenderSnapshot>,
    ) -> Result<CallToolResult, ErrorData> {
        let shot = match tools::shot(&p.target) {
            Ok(s) => s,
            Err(e) => return Ok(fail(e)),
        };
        let guides = p.guides;
        let result = self
            .with_backend(move |b| {
                let frame = b.snapshot(shot, guides)?;
                let (w, h) = (frame.width, frame.height);
                let small = frame.fit_width(MAX_WIDTH);
                Ok((w, h, small.width, small.height, small.to_png()?))
            })
            .await;
        Ok(match result {
            Ok((w, h, sw, sh, png)) => {
                let what = match shot {
                    Shot::Room => "3D practice room".to_string(),
                    Shot::Projector(id) => format!("projector {id} output"),
                };
                let size = if (w, h) == (sw, sh) { format!("{w}x{h}") } else { format!("{w}x{h}, shown at {sw}x{sh}") };
                CallToolResult::success(vec![
                    ContentBlock::image(base64::engine::general_purpose::STANDARD.encode(png), "image/png"),
                    ContentBlock::text(format!("{what} ({size})")),
                ])
            }
            Err(e) => fail(e),
        })
    }

    #[tool(
        description = "List the displays (monitors and projectors) connected to the computer running \
        Lumencast, as JSON with name, position, size in points, scale and primary. Use a name with \
        set_output target \"display\".",
        annotations(read_only_hint = true)
    )]
    async fn list_displays(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("displays json".into())).await
    }

    #[tool(description = "Projector guides in the editor: on=true shows the shape being edited on the \
        real projectors (the selected surface's outline, its points and a full-width crosshair through \
        the point being moved), so it can be lined up with the wall; on=false shows only the content. \
        Guides are never shown in Show, during Blackout or in snapshots. Editor only.")]
    async fn set_guides(&self, Parameters(p): Parameters<tools::SetGuides>) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok(tools::set_guides(&p))).await
    }

    #[tool(description = "Select surfaces in the editor, as if the user clicked them: `surfaces` is a list \
        of ids on one projector (the last becomes the primary shown in the Look section), or `mode` \
        \"all\", \"none\" or \"invert\" for the projector being edited. The selection is never saved and \
        is not an undo step. Editor only.")]
    async fn select_surfaces(
        &self,
        Parameters(p): Parameters<tools::SelectSurfaces>,
    ) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::select_surfaces(&p)).await
    }

    #[tool(
        description = "List the people the cameras see right now (needs the running editor): per camera the people \
        in its picture (normalised 0..1 positions, pose or blob), and the people in the room in metres (feet x along \
        the wall, z out of it, head height, which source saw them, the primary viewer, SIM for simulated people). \
        Turn tracking on with run_command `tracking [camera] on`, simulated people with `simulate on 3 walk`.",
        annotations(read_only_hint = true)
    )]
    async fn list_people(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("people".into())).await
    }

    #[tool(
        description = "List the cue list: number, name, fade and follow times, whether a cue fades to black and how \
        many surfaces it sets; in a running show `>` marks the current cue. Cues are prepared looks the show steps \
        through; they never change surface shapes.",
        annotations(read_only_hint = true)
    )]
    async fn list_cues(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("cues".into())).await
    }

    #[tool(description = "GO: start the next cue in the running show (the first cue if none has gone), \
        fading over its fade time. Works while the show is locked. Needs the editor or a player.")]
    async fn cue_go(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("go".into())).await
    }

    #[tool(description = "Back: start the cue before the current one, with its own fade. Works while the \
        show is locked. Needs the editor or a player.")]
    async fn cue_back(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("back".into())).await
    }

    #[tool(description = "Jump straight to the cue with this number (see list_cues), fading over its fade \
        time. Works while the show is locked. Needs the editor or a player.")]
    async fn cue_jump(&self, Parameters(p): Parameters<tools::CueJump>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::cue_jump(&p)).await
    }

    #[tool(description = "Send people events to music software (OSC and MIDI). Only the fields you pass change: \
        enabled true/false; osc_host+osc_port together; midi \"off\", \"virtual\" (the Lumencast virtual output \
        on macOS) or an output port name; midi_channel 1..16.")]
    async fn set_events(&self, Parameters(p): Parameters<tools::SetEvents>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::set_events(&p)).await
    }

    #[tool(description = "Add a people-event zone. kind \"floor\": rect is [x0,z0,x1,z1] in room metres \
        (x along the main wall, z out of it). kind \"projector\": rect is [x0,y0,x1,y1] in 0..1 projector \
        image coordinates and `projector` is required. Zones send OSC messages and hold MIDI notes.")]
    async fn add_zone(&self, Parameters(p): Parameters<tools::AddZone>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::add_zone(&p)).await
    }

    #[tool(description = "Remove a people-event zone by its exact name.", annotations(destructive_hint = true))]
    async fn remove_zone(&self, Parameters(p): Parameters<tools::RemoveZone>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::remove_zone(&p)).await
    }

    #[tool(description = "Send one of every music-event message now, so the receiving app (Ableton, \
        TouchDesigner) can be checked. Needs the running editor.")]
    async fn test_events(&self) -> Result<CallToolResult, ErrorData> {
        self.exec(Ok("events test".into())).await
    }

    #[tool(description = "Run one line of the Lumencast text command language, for anything the other \
        tools do not cover, e.g. \"corner 2 0 0.1 0.12\" (move one corner) or \"batch show 2 ; hide 3\". \
        Call `help` for the full list.")]
    async fn run_command(&self, Parameters(p): Parameters<tools::RunCommand>) -> Result<CallToolResult, ErrorData> {
        self.exec(tools::run_command(&p)).await
    }

    #[tool(
        description = "Explain the text command language and how this server is connected.",
        annotations(read_only_hint = true)
    )]
    async fn help(&self) -> Result<CallToolResult, ErrorData> {
        let mode = self.mode.clone();
        Ok(match self.with_backend(|b| b.run("help")).await {
            Ok(reply) => text(format!("{mode}\n\n{reply}")),
            Err(e) => fail(format!("{mode}\n\n{e}")),
        })
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for LumencastServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("lumencast", env!("CARGO_PKG_VERSION")))
            .with_instructions(format!("{INSTRUCTIONS}\n\nThis server is {}.", self.mode))
    }
}
