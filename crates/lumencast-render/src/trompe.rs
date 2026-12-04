//! The trompe-l'œil scene pass (`shaders/trompe.wgsl`): one fullscreen draw per Scene surface
//! into its content texture, ray-traced for the viewer's eye from the surface's Quick
//! placement. The compositor then warps that texture onto the projector output like any other
//! content, so the illusion lands on the real wall.
//!
//! There is one pipeline per preset (the shader's `PRESET` override), so each compiles only its
//! own code. What is the same for every pixel (where the cubes float and how they are turned) is
//! worked out here once per frame and handed over in the uniforms.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec2, Vec3};
use lumencast_core::{ScenePreset, Source, SourceKind, Surface};

use crate::gpu::{self, DepthMode, PipelineDesc, COLOR_FORMAT};

/// How many cubes the Pop-out cubes scene has.
pub const CUBES: usize = 5;
/// Most bricks in flight at once in the Breaking wall scene (its breach is kept small enough).
pub const MAX_BRICKS: usize = 96;
/// Cells of the breach's box whose "left the wall" bit fits in the uniforms.
const MAX_CELLS: usize = 512;

/// Everything the scene shader reads, laid out for WGSL (16-byte rows).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct SceneUniform {
    pub color_a: [f32; 4],
    pub color_b: [f32; 4],
    /// xyz: the eye in the surface frame (m); w: scene time (s).
    pub eye: [f32; 4],
    /// xy: the surface's real size (m); zw: content texture size (px).
    pub wall: [f32; 4],
    /// depth 0..1, punch 0..1, light direction (radians), unused.
    pub look: [f32; 4],
    /// preset index, frame counter, number of objects, unused.
    pub mode: [u32; 4],
    /// Breaking wall: the first cell (column, row) of the breach's box and its size in cells.
    pub cells: [i32; 4],
    /// Breaking wall: one bit per cell of that box, row by row, set once its brick has left.
    pub left: [[u32; 4]; MAX_CELLS / 128],
    /// Cubes: centre (xyz) and half size (w), then the three columns of the rotation.
    /// Bricks in flight: centre (xyz) and column (w), then the rotation's columns, the first
    /// one with the row in w.
    pub objects: [[f32; 4]; 4 * MAX_BRICKS],
}

/// A scene's settings after React to movement (see the compositor's `Looks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneLook {
    pub preset: ScenePreset,
    pub depth: f32,
    pub punch: f32,
    /// Degrees.
    pub light: f32,
}

impl SceneLook {
    /// The surface's own scene settings, if it shows a scene.
    pub fn of(source: &Source) -> Option<SceneLook> {
        match source.kind {
            SourceKind::Scene { preset, depth, punch, light } => Some(SceneLook { preset, depth, punch, light }),
            _ => None,
        }
    }
}

impl SceneUniform {
    /// The uniforms for `surface` (on a projector whose image is `projector_aspect` wide per
    /// unit of height) showing `look` at scene time `time`, into a `size` content texture.
    pub fn new(
        surface: &Surface,
        projector_aspect: f32,
        look: SceneLook,
        time: f32,
        frame: u32,
        size: [u32; 2],
    ) -> Self {
        let src = &surface.source;
        let wall = surface.wall_size(projector_aspect);
        let eye = surface.world.viewer.eye(wall);
        let depth = look.depth.clamp(0.0, 1.0);
        let rgb = |c: [f32; 3]| [c[0], c[1], c[2], 1.0];
        let mut u = SceneUniform {
            color_a: rgb(src.color_a),
            color_b: rgb(src.color_b),
            eye: [eye[0], eye[1], eye[2], time],
            wall: [wall[0], wall[1], size[0] as f32, size[1] as f32],
            look: [depth, look.punch.clamp(0.0, 1.0), look.light.to_radians(), 0.0],
            mode: [look.preset.shader_index(), frame, 0, 0],
            cells: [0; 4],
            left: [[0; 4]; MAX_CELLS / 128],
            objects: [[0.0; 4]; 4 * MAX_BRICKS],
        };
        match look.preset {
            ScenePreset::Cubes => {
                u.objects[..4 * CUBES].copy_from_slice(&cubes(eye, wall, depth, time));
                u.mode[2] = CUBES as u32;
            }
            ScenePreset::Bricks => bricks(&mut u, wall, depth, time),
            _ => {}
        }
        u
    }
}

/// Where the pop-out cubes float at `time`. They are laid out for a viewer straight in front of
/// the surface (at the real distance and eye height), so they fit it; the real offset then shows
/// as parallax. Every cube is wholly in front of the wall.
pub fn cubes(eye: [f32; 3], wall: [f32; 2], depth: f32, time: f32) -> [[f32; 4]; 4 * CUBES] {
    // x, y (fractions of the surface), half size (of its shorter side), how far out (0..1).
    const SPOTS: [[f32; 4]; CUBES] = [
        [-0.3, 0.17, 0.1, 0.75],
        [0.03, -0.2, 0.085, 1.0],
        [0.29, 0.2, 0.12, 0.55],
        [-0.08, 0.26, 0.06, 0.4],
        [0.33, -0.22, 0.07, 0.85],
    ];
    let m = wall[0].min(wall[1]);
    let (ey, ez) = (eye[1], eye[2].max(0.05));
    // The point at depth z that the straight-on viewer sees through wall point w, and the
    // world size at depth z of something that looks `size` big on the wall.
    let anchored = |w: Vec2, z: f32| {
        let e0 = Vec2::new(0.0, ey);
        (e0 + (w - e0) * ((ez - z) / ez)).extend(z)
    };
    let grow = |size: f32, z: f32| size * (ez - z) / ez;
    let mut out = [[0.0; 4]; 4 * CUBES];
    for (i, s) in SPOTS.iter().enumerate() {
        let fi = i as f32;
        let bob = Vec2::new(0.0, 0.02 * m * (time * 0.7 + fi * 1.9).sin());
        let pop = (0.08 + 0.24 * depth) * ez * s[3] * (1.0 + 0.06 * (time * 0.5 + fi * 2.4).sin());
        let half = s[2] * m;
        let z = pop.max(2.0 * half).min(0.8 * ez);
        let c = anchored(Vec2::new(s[0] * wall[0], s[1] * wall[1]) + bob, z);
        let axis = Vec3::new((fi * 2.3 + 0.4).sin(), (fi * 1.7).cos(), 0.6 + 0.3 * fi.sin()).normalize();
        let rot = Mat3::from_axis_angle(axis, time * (0.22 + 0.07 * fi) + fi * 1.3);
        out[4 * i] = [c.x, c.y, c.z, grow(half, z)];
        for (k, col) in [rot.x_axis, rot.y_axis, rot.z_axis].into_iter().enumerate() {
            out[4 * i + 1 + k] = col.extend(0.0).to_array();
        }
    }
    out
}

/// Length of the Breaking wall's loop (s): the breach opens, stays open, and the wall comes back.
pub const BRICK_LOOP: f32 = 16.0;
/// How long a brick takes to come out of the wall before it falls (s).
const PULL_TIME: f32 = 0.7;

/// The same hash as the shader's `hash1`, so a brick looks the same on both sides.
fn hash1(cell: [i32; 2], salt: u32) -> f32 {
    let pcg = |v: u32| {
        let s = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let w = ((s >> ((s >> 28) + 4)) ^ s).wrapping_mul(277_803_737);
        (w >> 22) ^ w
    };
    let h = pcg(cell[0] as u32 ^ pcg(cell[1] as u32 ^ pcg(salt)));
    (h >> 8) as f32 / 16_777_216.0
}

/// The Breaking wall's bricks: their size, the breach and the time within the loop. The shader
/// lays the bricks out by the same rules (`brick_wall`, `breach`, `brick_cell`); which bricks
/// have left the wall and where the ones in flight are is decided only here, once per frame.
struct BrickWall {
    /// Brick width, height and thickness (m).
    size: Vec3,
    wall: [f32; 2],
    t: f32,
    breach: Vec2,
    reach: f32,
    pull: f32,
}

enum Brick {
    InWall,
    Flying(Vec3, Mat3),
    Gone,
}

impl BrickWall {
    fn new(wall: [f32; 2], depth: f32, time: f32) -> Self {
        let bw = (wall[0] / 8.0).clamp(0.18, 0.6);
        let size = Vec3::new(bw, 0.46 * bw, 0.4 * bw);
        // At most four bricks across from its centre, so no more than MAX_BRICKS fly at once.
        let reach = ((0.28 + 0.57 * depth) * wall[0].min(wall[1])).min(4.0 * bw);
        let t = (time.max(0.0) / BRICK_LOOP).fract() * BRICK_LOOP;
        let breach = Vec2::new(0.12 * wall[0], 0.06 * wall[1]);
        BrickWall { size, wall, t, breach, reach, pull: size.z + 0.05 + 0.3 * depth }
    }

    /// Centre of the brick in column i of row j; rows count up from the surface's bottom edge,
    /// odd rows are offset by half a brick.
    fn centre(&self, [i, j]: [i32; 2]) -> Vec2 {
        let off = if j & 1 == 1 { 0.5 * self.size.x } else { 0.0 };
        let x = (i as f32 + 0.5) * self.size.x - off - 0.5 * self.wall[0];
        Vec2::new(x, (j as f32 + 0.5) * self.size.y - 0.5 * self.wall[1])
    }

    fn brick(&self, cell: [i32; 2]) -> Brick {
        let at = self.centre(cell);
        let dist = at.distance(self.breach);
        if dist > self.reach {
            return Brick::InWall;
        }
        let jitter = hash1(cell, 3);
        let release = 1.0 + 3.2 * dist / self.reach + 0.35 * jitter;
        let back = BRICK_LOOP - 2.6 + 1.6 * (1.0 - dist / self.reach);
        if self.t < release || self.t >= back {
            return Brick::InWall;
        }
        let tau = self.t - release;
        let rest = at.extend(-0.5 * self.size.z);
        let k = (tau / PULL_TIME).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        let fall = (tau - PULL_TIME).max(0.0);
        let c = if tau < PULL_TIME {
            rest + Vec3::new(0.0, 0.0, self.pull * k)
        } else {
            rest + Vec3::new(0.15 * (jitter - 0.5) * fall, -1.6 * fall * fall, self.pull + 0.3 * fall)
        };
        if c.y < -0.5 * self.wall[1] - 2.0 {
            return Brick::Gone;
        }
        let axis = (Vec3::new(jitter - 0.5, 0.4, hash1(cell, 5) - 0.5) + Vec3::new(0.6, 0.0, 0.3)).normalize();
        Brick::Flying(c, Mat3::from_axis_angle(axis, 0.12 * k * (jitter - 0.3) + fall * (1.2 + 2.0 * jitter)))
    }
}

/// Fills in the Breaking wall: the box of cells the breach covers, which of them have left the
/// wall, and the bricks in flight.
fn bricks(u: &mut SceneUniform, wall: [f32; 2], depth: f32, time: f32) {
    let w = BrickWall::new(wall, depth, time);
    let (bw, bh) = (w.size.x, w.size.y);
    let col = |x: f32, off: f32| ((x + 0.5 * wall[0] + off) / bw).floor() as i32;
    let row = |y: f32| ((y + 0.5 * wall[1]) / bh).floor() as i32;
    let (lo, hi) = (w.breach - Vec2::splat(w.reach), w.breach + Vec2::splat(w.reach));
    let i0 = col(lo.x, 0.0).max(0);
    let i1 = col(hi.x, 0.5 * bw).min((wall[0] / bw).ceil() as i32);
    let j0 = row(lo.y).max(0);
    let j1 = row(hi.y).min((wall[1] / bh).ceil() as i32 - 1);
    let (ni, nj) = (i1 - i0 + 1, j1 - j0 + 1);
    if ni <= 0 || nj <= 0 || (ni * nj) as usize > MAX_CELLS {
        return;
    }
    u.cells = [i0, j0, ni, nj];
    let mut count = 0;
    for j in j0..=j1 {
        for i in i0..=i1 {
            let flying = match w.brick([i, j]) {
                Brick::InWall => continue,
                Brick::Gone => None,
                Brick::Flying(c, rot) => Some((c, rot)),
            };
            let k = ((j - j0) * ni + (i - i0)) as usize;
            u.left[k / 128][(k / 32) % 4] |= 1 << (k % 32);
            if let Some((c, rot)) = flying.filter(|_| count < MAX_BRICKS) {
                u.objects[4 * count] = [c.x, c.y, c.z, i as f32];
                u.objects[4 * count + 1] = rot.x_axis.extend(j as f32).to_array();
                u.objects[4 * count + 2] = rot.y_axis.extend(0.0).to_array();
                u.objects[4 * count + 3] = rot.z_axis.extend(0.0).to_array();
                count += 1;
            }
        }
    }
    u.mode[2] = count as u32;
}

/// The pipelines (one per preset) and bind layout of the scene pass.
pub struct ScenePass {
    pipelines: Vec<wgpu::RenderPipeline>,
    layout: wgpu::BindGroupLayout,
}

impl ScenePass {
    pub fn new(device: &wgpu::Device) -> Self {
        Self::with_format(device, COLOR_FORMAT)
    }

    /// The pass for a target of another format (tests read a float target back to check that
    /// every value is finite).
    pub fn with_format(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/trompe.wgsl"));
        let layout = gpu::bind_layout(device, false);
        let pipelines = ScenePreset::ALL
            .iter()
            .map(|preset| {
                gpu::pipeline(
                    device,
                    PipelineDesc {
                        label: preset.label(),
                        module: &module,
                        entries: ["vs_main", "fs_main"],
                        layout: &layout,
                        buffers: &[],
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        depth: DepthMode::None,
                        format,
                        blend: None,
                        samples: 1,
                        constants: &[("PRESET", f64::from(preset.shader_index()))],
                    },
                )
            })
            .collect();
        Self { pipelines, layout }
    }

    /// A uniform buffer and its bind group, for one surface.
    pub fn uniforms(&self, device: &wgpu::Device) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = gpu::uniform_buffer::<SceneUniform>(device);
        let bind = gpu::bind_group(device, &self.layout, &buffer, None);
        (buffer, bind)
    }

    /// Draws `preset` with `bind`'s uniforms over all of `target`.
    pub fn draw(
        &self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        bind: &wgpu::BindGroup,
        preset: ScenePreset,
    ) {
        let mut pass = gpu::begin_pass(enc, target, None, Some(wgpu::Color::BLACK));
        pass.set_pipeline(&self.pipelines[preset.shader_index() as usize]);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumencast_core::{Command, Project};

    #[test]
    fn uniforms_carry_the_viewer_in_the_surface_frame() {
        let mut p = Project::default();
        for line in ["source 1 scene tunnel", "scene 1 light 90", "size 1 3 2", "viewer 1 5 1.6 -0.5"] {
            Command::parse(line).unwrap().apply(&mut p).unwrap();
        }
        let s = p.surface(1).unwrap();
        let look = SceneLook::of(&s.source).unwrap();
        let u = SceneUniform::new(s, 16.0 / 9.0, look, 2.5, 7, [1024, 576]);
        assert_eq!(u.eye, [-0.5, 1.6 - 1.0, 5.0, 2.5], "eye height counts from the bottom edge");
        assert_eq!(u.wall, [3.0, 2.0, 1024.0, 576.0]);
        assert_eq!(u.mode[0], ScenePreset::Tunnel.shader_index());
        assert!((u.look[2] - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(std::mem::size_of::<SceneUniform>(), 96 + 16 + 64 + 16 * 4 * MAX_BRICKS, "matches the shader");
        assert!(SceneLook::of(&lumencast_core::Source::default()).is_none());
    }

    #[test]
    fn cubes_float_wholly_in_front_of_the_wall_inside_the_surface() {
        for (eye, wall, depth) in [([0.0, 0.4, 4.0], [3.2, 1.8], 0.5), ([2.0, -1.0, 0.6], [1.0, 3.0], 1.0)] {
            for t in [0.0, 3.3, 47.0] {
                let c = cubes(eye, wall, depth, t);
                for i in 0..CUBES {
                    let [x, y, z, h] = c[4 * i];
                    assert!(z - 3f32.sqrt() * h > 0.0, "cube {i} reaches behind the wall: z {z}, half {h}");
                    assert!(z < eye[2], "cube {i} is behind the viewer");
                    // Seen from straight in front, its centre is on the surface.
                    let k = eye[2] / (eye[2] - z);
                    let (wx, wy) = (x * k, eye[1] + (y - eye[1]) * k);
                    assert!(wx.abs() < 0.5 * wall[0] && wy.abs() < 0.5 * wall[1], "cube {i} at ({wx}, {wy})");
                    let col = |k: usize| Vec3::from_slice(&c[4 * i + k][..3]);
                    let rot = Mat3::from_cols(col(1), col(2), col(3));
                    assert!(
                        (rot * rot.transpose()).abs_diff_eq(Mat3::IDENTITY, 1e-5),
                        "cube {i} is turned, not squashed"
                    );
                }
            }
        }
    }
}
