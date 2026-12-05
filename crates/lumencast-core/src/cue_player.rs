//! Cue playback: GO, Back, jump, follow timers and the fades between looks. Pure and clock-free:
//! every call takes `now` in seconds, so tests drive it with any timeline.
//!
//! Firing a cue never edits the project. The looks it sets live in the player (`live`) until the
//! host commits them ([`CuePlayer::commit`]), which the editor does whenever the show is not
//! locked, so the Look panel always shows what is on the wall, while the locked Show view never
//! changes the project at all. [`CuePlayer::apply_frame`] turns the project into what the outputs
//! show at a moment: live looks applied, fades interpolated, and the cue blackout level.
//!
//! During a fade each surface either **interpolates** (only numbers differ: opacity, colours,
//! speed, scale, scene depth / punch / light, React sensitivity and rest; colours are stored as
//! linear values, so they mix in linear light) or **crossfades** (the source kind, pattern,
//! picture, camera, scene preset or React target differ): then the renderer draws the outgoing
//! and the incoming look and mixes them ([`Layer`]). Both follow an ease-in-out curve.

use std::collections::BTreeMap;

use crate::cue::{format_number, CueList, Look};
use crate::project::Project;
use crate::source::{React, SourceKind};

/// Ease-in-out (smoothstep): 0 at 0, 1 at 1, slow at both ends.
pub fn ease(t: f32) -> f32 {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn lerp3(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [lerp(a[0], b[0], k), lerp(a[1], b[1], k), lerp(a[2], b[2], k)]
}

/// Angles in degrees take the short way round; the result stays in 0..360.
fn lerp_angle(a: f32, b: f32, k: f32) -> f32 {
    let d = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    (a + d * k).rem_euclid(360.0)
}

/// How a surface gets from one look to another.
#[derive(Clone, Debug, PartialEq)]
pub enum Blend {
    /// One look: the interpolated one (only numbers differ), or the end of the fade.
    Single(Look),
    /// Two looks drawn and mixed: `mix` 0 shows `from`, 1 shows `to`.
    Layered { from: Look, to: Look, mix: f32 },
}

/// True if only numbers differ between the two looks, so they can be interpolated.
pub fn interpolates(from: &Look, to: &Look) -> bool {
    let (a, b) = (&from.source, &to.source);
    let kinds = match (&a.kind, &b.kind) {
        (SourceKind::Pattern, SourceKind::Pattern) => a.pattern == b.pattern,
        (SourceKind::Scene { preset: p, .. }, SourceKind::Scene { preset: q, .. }) => p == q,
        (x, y) => x == y,
    };
    let react = match (&from.react, &to.react) {
        (None, None) => true,
        (Some(r), Some(s)) => r.target == s.target && r.device == s.device,
        _ => false,
    };
    kinds && react
}

/// The look between `from` and `to` at eased progress `k`, if only numbers differ.
fn interpolate(from: &Look, to: &Look, k: f32) -> Look {
    let (a, b) = (&from.source, &to.source);
    let mut out = to.clone();
    out.source.color_a = lerp3(a.color_a, b.color_a, k);
    out.source.color_b = lerp3(a.color_b, b.color_b, k);
    out.source.speed = lerp(a.speed, b.speed, k);
    out.source.scale = lerp(a.scale, b.scale, k);
    if let (SourceKind::Scene { depth: d0, punch: p0, light: l0, .. }, SourceKind::Scene { depth, punch, light, .. }) =
        (&a.kind, &mut out.source.kind)
    {
        *depth = lerp(*d0, *depth, k);
        *punch = lerp(*p0, *punch, k);
        *light = lerp_angle(*l0, *light, k);
    }
    if let (Some(r), Some(React { sensitivity, rest, .. })) = (&from.react, &mut out.react) {
        *sensitivity = lerp(r.sensitivity, *sensitivity, k);
        *rest = lerp(r.rest, *rest, k);
    }
    // Showing or hiding fades through the opacity.
    let shown = |l: &Look| if l.enabled { l.opacity } else { 0.0 };
    out.enabled = from.enabled || to.enabled;
    out.opacity = lerp(shown(from), shown(to), k).clamp(0.0, 1.0);
    out
}

/// How a surface looks at eased progress `k` of a fade from `from` to `to`.
pub fn blend(from: &Look, to: &Look, k: f32) -> Blend {
    if k >= 1.0 || from == to {
        return Blend::Single(to.clone());
    }
    if k <= 0.0 {
        return Blend::Single(from.clone());
    }
    if interpolates(from, to) {
        Blend::Single(interpolate(from, to, k))
    } else {
        Blend::Layered { from: from.clone(), to: to.clone(), mix: k }
    }
}

/// A fade in progress.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    /// What each fading surface showed when the fade began.
    pub from_looks: BTreeMap<u32, Look>,
    /// Where each fading surface is going.
    pub to_looks: BTreeMap<u32, Look>,
    /// The cue blackout level (1 lit, 0 black) at the start and the end.
    pub from_master: f32,
    pub to_master: f32,
    pub start: f64,
    pub duration: f64,
}

impl Transition {
    /// Linear progress 0..1.
    pub fn progress(&self, now: f64) -> f32 {
        if self.duration <= 0.0 {
            return 1.0;
        }
        (((now - self.start) / self.duration) as f32).clamp(0.0, 1.0)
    }

    /// Eased progress 0..1.
    pub fn eased(&self, now: f64) -> f32 {
        ease(self.progress(now))
    }
}

/// A surface the renderer draws twice this frame: the frame's project holds its outgoing look,
/// `incoming` is mixed over it by `mix` (0..1).
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub surface: u32,
    pub incoming: Look,
    pub mix: f32,
}

/// A cue that just started: the host runs its `on_enter` commands and reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Fired {
    pub cue: u32,
    pub label: String,
    pub on_enter: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CuePlayer {
    /// The cue that went last (its id).
    pub current: Option<u32>,
    /// The cue before it.
    pub previous: Option<u32>,
    pub transition: Option<Transition>,
    /// The number of `current`, so GO still knows where it is if that cue is deleted.
    number: Option<f32>,
    /// Looks set by cues and not yet written into the project, by surface id.
    live: BTreeMap<u32, Look>,
    /// The cue blackout level once the fade ends (1 lit, 0 black).
    master: f32,
    /// When `current` started (for its follow time).
    entered: f64,
    /// Follow timers run (Release stops them until the next GO).
    following: bool,
}

impl Default for CuePlayer {
    fn default() -> Self {
        Self {
            current: None,
            previous: None,
            transition: None,
            number: None,
            live: BTreeMap::new(),
            master: 1.0,
            entered: 0.0,
            following: true,
        }
    }
}

impl CuePlayer {
    /// What `id` shows at `now` (for a crossfade: the look that is more visible).
    fn displayed(&self, project: &Project, id: u32, now: f64) -> Option<Look> {
        let target = self.target(project, id)?;
        let Some(t) = &self.transition else { return Some(target) };
        let Some(from) = t.from_looks.get(&id) else { return Some(target) };
        Some(match blend(from, &target, t.eased(now)) {
            Blend::Single(l) => l,
            Blend::Layered { from, to, mix } => {
                if mix < 0.5 {
                    from
                } else {
                    to
                }
            }
        })
    }

    /// Where `id` is going: its live look, else the project's.
    fn target(&self, project: &Project, id: u32) -> Option<Look> {
        let s = project.surface(id)?;
        Some(self.live.get(&id).cloned().unwrap_or_else(|| Look::of(s)))
    }

    /// The cue blackout level at `now` (1 lit, 0 black).
    pub fn master_at(&self, now: f64) -> f32 {
        match &self.transition {
            Some(t) => lerp(t.from_master, t.to_master, t.eased(now)),
            None => self.master,
        }
    }

    /// True while a fade runs.
    pub fn fading(&self, now: f64) -> bool {
        self.transition.as_ref().is_some_and(|t| t.progress(now) < 1.0)
    }

    /// Fade progress 0..1 while a fade runs.
    pub fn fade_progress(&self, now: f64) -> Option<f32> {
        self.transition.as_ref().map(|t| t.progress(now)).filter(|p| *p < 1.0)
    }

    /// True if the outputs differ from the project now (live looks, a fade or a cue blackout).
    pub fn active(&self) -> bool {
        !self.live.is_empty() || self.transition.is_some() || self.master < 1.0
    }

    /// True while follow timers run.
    pub fn following(&self) -> bool {
        self.following
    }

    /// Seconds until the current cue's follow fires, if it will.
    pub fn follow_remaining(&self, list: &CueList, now: f64) -> Option<f64> {
        let follow = list.get(self.current?)?.follow?;
        if !self.following || list.after(self.number).is_none() {
            return None;
        }
        Some((self.entered + follow.as_secs_f64() - now).max(0.0))
    }

    /// The cue GO would fire.
    pub fn next_cue(&self, list: &CueList) -> Option<u32> {
        list.after(self.number).map(|c| c.id)
    }

    /// Starts cue `id`: its looks fade in over its fade time, surfaces it does not mention keep
    /// theirs (tracking). A fade still running continues from where the outputs are.
    pub fn fire(&mut self, list: &CueList, project: &Project, id: u32, now: f64) -> Option<Fired> {
        let cue = list.get(id)?;
        let mut ids: Vec<u32> = cue.looks.keys().copied().filter(|s| project.surface(*s).is_some()).collect();
        if let Some(t) = &self.transition {
            let still: Vec<u32> =
                t.from_looks.keys().copied().filter(|s| project.surface(*s).is_some() && !ids.contains(s)).collect();
            ids.extend(still);
        }
        let from_looks: BTreeMap<u32, Look> =
            ids.iter().filter_map(|s| self.displayed(project, *s, now).map(|l| (*s, l))).collect();
        let from_master = self.master_at(now);
        for (s, look) in cue.looks.iter().filter(|(s, _)| project.surface(**s).is_some()) {
            self.live.insert(*s, look.clone());
        }
        let to_looks: BTreeMap<u32, Look> =
            ids.iter().filter_map(|s| self.target(project, *s).map(|l| (*s, l))).collect();
        self.master = if cue.blackout { 0.0 } else { 1.0 };
        let duration = cue.fade.as_secs_f64();
        self.transition = (duration > 0.0).then_some(Transition {
            from_looks,
            to_looks,
            from_master,
            to_master: self.master,
            start: now,
            duration,
        });
        if self.current != Some(id) {
            self.previous = self.current;
        }
        self.current = Some(id);
        self.number = Some(cue.number);
        self.entered = now;
        Some(Fired { cue: id, label: cue.label(), on_enter: cue.on_enter.clone() })
    }

    /// GO: the next cue (the first one before any has gone). Starts the follow timers again.
    pub fn go(&mut self, list: &CueList, project: &Project, now: f64) -> Result<Fired, String> {
        let next = list.after(self.number).ok_or_else(|| match self.number {
            Some(n) => format!("cue {} is the last cue", format_number(n)),
            None => "there are no cues yet".to_string(),
        })?;
        self.following = true;
        let id = next.id;
        self.fire(list, project, id, now).ok_or_else(|| "the cue is gone".into())
    }

    /// Back: the cue before the current one, with its own fade.
    pub fn back(&mut self, list: &CueList, project: &Project, now: f64) -> Result<Fired, String> {
        let n = self.number.ok_or("no cue has gone yet")?;
        let prev = list.before(n).ok_or_else(|| format!("cue {} is the first cue", format_number(n)))?;
        self.following = true;
        let id = prev.id;
        self.fire(list, project, id, now).ok_or_else(|| "the cue is gone".into())
    }

    /// Jumps straight to the cue with this number.
    pub fn jump(&mut self, list: &CueList, project: &Project, number: f32, now: f64) -> Result<Fired, String> {
        let cue = list.by_number(number).ok_or_else(|| format!("there is no cue {}", format_number(number)))?;
        self.following = true;
        let id = cue.id;
        self.fire(list, project, id, now).ok_or_else(|| "the cue is gone".into())
    }

    /// Release: follow timers stop until the next GO, Back or jump.
    pub fn release(&mut self) {
        self.following = false;
    }

    /// Call every frame: ends a finished fade and fires a follow that is due.
    pub fn tick(&mut self, list: &CueList, project: &Project, now: f64) -> Option<Fired> {
        if self.transition.as_ref().is_some_and(|t| t.progress(now) >= 1.0) {
            self.transition = None;
        }
        let due = self.follow_remaining(list, now).is_some_and(|r| r <= 0.0);
        if !due {
            return None;
        }
        let next = list.after(self.number)?.id;
        self.fire(list, project, next, now)
    }

    /// Writes the live looks into the project and forgets them. Returns true if the project
    /// changed. The editor does this whenever the show is not locked.
    pub fn commit(&mut self, project: &mut Project) -> bool {
        let mut changed = false;
        for (id, look) in std::mem::take(&mut self.live) {
            if let Some(s) = project.surface_mut(id) {
                if Look::of(s) != look {
                    look.apply(s);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Forgets everything (another project was opened).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Turns `project` into what the outputs show at `now`: live looks, fades and the cue
    /// blackout level. Returns the surfaces that need a second (incoming) layer.
    pub fn apply_frame(&self, project: &mut Project, now: f64) -> Vec<Layer> {
        let mut layers = Vec::new();
        let k = self.transition.as_ref().map(|t| t.eased(now));
        for p in &mut project.projectors {
            for s in &mut p.surfaces {
                let target = self.live.get(&s.id).cloned().unwrap_or_else(|| Look::of(s));
                let from = self.transition.as_ref().and_then(|t| t.from_looks.get(&s.id));
                match (from, k) {
                    (Some(from), Some(k)) => match blend(from, &target, k) {
                        Blend::Single(look) => look.apply(s),
                        Blend::Layered { from, to, mix } => {
                            from.apply(s);
                            layers.push(Layer { surface: s.id, incoming: to, mix });
                        }
                    },
                    _ => target.apply(s),
                }
            }
        }
        let master = self.master_at(now);
        if master < 1.0 {
            for s in project.projectors.iter_mut().flat_map(|p| p.surfaces.iter_mut()).filter(|s| !s.is_mask()) {
                s.opacity *= master;
            }
            layers.iter_mut().for_each(|l| l.incoming.opacity *= master);
        }
        layers
    }
}
