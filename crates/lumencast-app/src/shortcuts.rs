//! The Keyboard shortcuts overlay (`?`, Help > Keyboard Shortcuts, the `?` button in the top
//! bar): a centred panel listing every shortcut and mouse gesture of the action registry,
//! grouped, with ⌘ on macOS and Ctrl elsewhere, and a search box. Esc or a click outside closes
//! it. It only lists; nothing in it changes the project, so it may open in the locked Show view
//! too (from the menu or the button; the bare `?` key does not open it there).

use eframe::egui::{self, Align2, Color32, RichText, Sense, Vec2};

use crate::actions::{Group, MAC, REGISTRY};
use crate::app::App;
use crate::theme::*;

/// One line of the overlay: entries with the same label in a row of the table are one line.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub group: Group,
    pub keys: Vec<String>,
    pub label: &'static str,
    pub ids: Vec<&'static str>,
}

/// The overlay's lines on this platform (`mac`), filtered by `query` (label, keys or group,
/// any case).
pub fn rows(mac: bool, query: &str) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for e in REGISTRY.iter().filter(|e| e.on.here(mac)) {
        let keys: Vec<String> = match e.how {
            Some(how) => vec![how.to_string()],
            None => e.keys_for(mac).map(|s| s.label(mac)).collect(),
        };
        if keys.is_empty() {
            continue;
        }
        let label = e.label_for(mac);
        match out.last_mut() {
            Some(last) if last.label == label && last.group == e.group => {
                for k in keys {
                    if !last.keys.contains(&k) {
                        last.keys.push(k);
                    }
                }
                last.ids.push(e.id);
            }
            _ => out.push(Row { group: e.group, keys, label, ids: vec![e.id] }),
        }
    }
    let q = query.trim().to_lowercase();
    if !q.is_empty() {
        out.retain(|r| {
            let text = format!("{} {} {}", r.group.title(), r.label, r.keys.join(" ")).to_lowercase();
            q.split_whitespace().all(|w| text.contains(w))
        });
    }
    out
}

const PANEL: Vec2 = Vec2::new(880.0, 640.0);
const KEYS_W: f32 = 168.0;

impl App {
    pub fn shortcuts_overlay(&mut self, ctx: &egui::Context) {
        if !self.ui.shortcuts_open {
            self.ui.shortcuts_query.clear();
            return;
        }
        let screen = ctx.content_rect();
        let backdrop = egui::Area::new(egui::Id::unique("shortcuts-backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, 0, Color32::from_black_alpha(150));
                resp
            });
        let size = PANEL.min(screen.size() - Vec2::splat(48.0));
        let panel = egui::Area::new(egui::Id::unique("shortcuts-overlay"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).fill(BG_1).inner_margin(egui::Margin::same(GAP_24 as i8)).show(
                    ui,
                    |ui| {
                        ui.set_width(size.x - 2.0 * GAP_24);
                        ui.set_max_height(size.y - 2.0 * GAP_24);
                        self.overlay_contents(ui)
                    },
                )
            });
        let close = panel.inner.inner;
        if close || backdrop.inner.clicked() {
            self.ui.shortcuts_open = false;
        }
    }

    /// The header (title, search, close) and the grouped list. Returns true to close.
    fn overlay_contents(&mut self, ui: &mut egui::Ui) -> bool {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Keyboard shortcuts").font(title()).color(TEXT_1));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = crate::widgets::icon_button(ui, CONTROL_H, crate::icons::X, "Close (Esc)").clicked();
                let search = egui::TextEdit::singleline(&mut self.ui.shortcuts_query)
                    .hint_text("Search shortcuts")
                    .desired_width(240.0);
                let resp = ui.add(search);
                if !self.ui.shortcuts_focused {
                    resp.request_focus();
                    self.ui.shortcuts_focused = true;
                }
            });
        });
        let cmd = if MAC { "⌘ is Command" } else { "Ctrl" };
        let note = format!("{cmd}. Single keys work when you are not typing in a text field.");
        ui.label(RichText::new(note).color(TEXT_3).font(caption()));
        ui.add_space(GAP_12);
        let rows = rows(MAC, &self.ui.shortcuts_query);
        if rows.is_empty() {
            ui.label(RichText::new("No shortcut matches.").color(TEXT_2));
            return close;
        }
        // Two columns, split between groups near the middle.
        let half = rows.len().div_ceil(2);
        let split = Group::ALL
            .iter()
            .scan(0, |n, g| {
                *n += rows.iter().filter(|r| r.group == *g).count();
                Some((*g, *n))
            })
            .find(|(_, n)| *n >= half)
            .map(|(g, _)| g);
        let (left, right): (Vec<&Row>, Vec<&Row>) = {
            let cut = split.and_then(|g| Group::ALL.iter().position(|x| *x == g)).unwrap_or(Group::ALL.len());
            rows.iter().partition(|r| Group::ALL.iter().position(|x| *x == r.group).unwrap_or(0) <= cut)
        };
        egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
            ui.columns(2, |cols| {
                column(&mut cols[0], &left);
                column(&mut cols[1], &right);
            });
        });
        close
    }
}

fn column(ui: &mut egui::Ui, rows: &[&Row]) {
    let mut group = None;
    for r in rows {
        if group != Some(r.group) {
            if group.is_some() {
                ui.add_space(GAP_12);
            }
            crate::widgets::overline(ui, r.group.title());
            group = Some(r.group);
        }
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(KEYS_W, 20.0), Sense::hover());
            let text = r.keys.join("  ");
            let font = if r.keys.len() == 1 && r.keys[0].contains(' ') { caption() } else { mono() };
            ui.painter().with_clip_rect(rect).text(rect.left_center(), Align2::LEFT_CENTER, text, font, ACCENT);
            ui.add(egui::Label::new(RichText::new(r.label).color(TEXT_1)).wrap());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_lists_exactly_the_registry() {
        for mac in [true, false] {
            let listed: Vec<&str> = rows(mac, "").iter().flat_map(|r| r.ids.clone()).collect();
            let wanted: Vec<&str> = REGISTRY
                .iter()
                .filter(|e| e.on.here(mac) && (e.how.is_some() || e.keys_for(mac).next().is_some()))
                .map(|e| e.id)
                .collect();
            assert_eq!(listed, wanted, "every shortcut and gesture of the registry, in its order (mac={mac})");
        }
        let nudge = rows(false, "").into_iter().find(|r| r.ids.contains(&"points.left")).unwrap();
        assert_eq!(nudge.keys, ["←", "→", "↑", "↓"], "the four arrows are one line");
        let mac = rows(true, "");
        assert!(mac.iter().any(|r| r.keys.contains(&"⇧⌘Z".to_string())), "⌘ on macOS");
        assert!(rows(false, "").iter().any(|r| r.keys.contains(&"Ctrl+Shift+Z".to_string())), "Ctrl elsewhere");
    }

    #[test]
    fn search_filters_by_label_key_or_group() {
        let hits = rows(false, "paste look");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].keys, ["Ctrl+Alt+V"]);
        assert!(rows(false, "ctrl+d").iter().any(|r| r.label == "Duplicate"));
        assert!(rows(false, "room view").iter().all(|r| r.group == Group::Room));
        assert!(rows(false, "zzz nothing").is_empty());
    }
}
