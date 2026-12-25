//! A right click on a wire: give it a name, a colour, another thickness, turn it into something else, or take it off.
//! And a right click on a checkpoint: start it, change it, copy it, or take it away.

use eframe::egui::{self, Color32, Id, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::flow::Did;
use crate::look::{self, Icon, Sign, bold, menu_row, mix, now, text};
use crate::card::Act;
use crate::space::{Canvas, Kind};

/// How a wire between two cards looks. It stays the same when the wire turns into an arrow.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WireLook {
    pub ends: (u64, u64), // the smaller number first
    pub name: String,
    pub tint: usize,  // 0: the colours of its chats, else one of look::TINTS
    pub thick: usize, // a place in THICK
}

const THICK: [(&str, f32); 3] = [("Normal", 1.0), ("Thin", 0.6), ("Thick", 1.9)];

impl WireLook {
    pub fn wide(&self) -> f32 {
        THICK[self.thick % THICK.len()].1
    }

    /// The colours of its two currents.
    pub fn colors(&self, own: (Color32, Color32)) -> (Color32, Color32) {
        if self.tint == 0 {
            return own;
        }
        let color = look::TINTS[(self.tint - 1) % look::TINTS.len()];
        (color, mix(color, Color32::WHITE, 0.35))
    }
}

/// The wire you clicked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wire {
    Talk(u64, u64),
    Flow(u64, u64),
    Shared(usize, u64), // which one, and the chat this part goes to
}

fn sorted(a: u64, b: u64) -> (u64, u64) {
    (a.min(b), a.max(b))
}

impl Canvas {
    pub fn wire_look(&self, a: u64, b: u64) -> WireLook {
        self.looks.iter().find(|look| look.ends == sorted(a, b)).cloned().unwrap_or(WireLook { ends: sorted(a, b), ..Default::default() })
    }

    fn set_look(&mut self, look: WireLook) {
        self.looks.retain(|old| old.ends != look.ends);
        if look != (WireLook { ends: look.ends, ..Default::default() }) {
            self.looks.push(look);
        }
    }
}

/// A row of colours to pick from. The first one is its own.
pub fn tints(ui: &mut Ui, own: Color32, own_words: &str, mut tint: usize) -> usize {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (at, color) in std::iter::once(own).chain(look::TINTS).enumerate() {
            // Its own colour isn't shown twice.
            if at > 0 && color == own && tint != at {
                continue;
            }
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(27.0), Sense::click());
            let hint = if at == 0 { own_words.to_string() } else { format!("Colour {at}") };
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, tint == at, &hint));
            let size = 8.0 + 2.0 * look::warm(ui, &response);
            ui.painter().circle_filled(rect.center(), size, color);
            if tint == at {
                ui.painter().circle_stroke(rect.center(), size + 3.0, Stroke::new(1.5, now().text));
            }
            if response.on_hover_text(hint).clicked() {
                tint = at;
            }
        }
    });
    tint
}

/// The name of a wire, on a small plate in its middle.
pub fn label(ui: &Ui, points: &[Pos2], name: &str, color: Color32, up: f32, k: f32) {
    if name.trim().is_empty() {
        return;
    }
    let look = now();
    let galley = ui.painter().layout_job(crate::card::cut_job(name.trim(), bold(11.5 * k), look.text, 190.0 * k));
    let plate = Rect::from_center_size(points[points.len() / 2] - vec2(0.0, up * k), galley.size() + vec2(18.0, 8.0) * k);
    ui.painter().rect(plate, plate.height() / 2.0, look.raised, Stroke::new(k, mix(look.line, color, 0.55)), egui::StrokeKind::Inside);
    ui.painter().galley(plate.center() - galley.size() / 2.0, galley, look.text);
}

impl Velora {
    pub fn wire_window(&mut self, ctx: &egui::Context) {
        let Some((wire, place)) = self.wire_menu else { return };
        // (It can be gone by now, for example when its card was deleted.)
        let canvas = self.canvas();
        let there = match wire {
            Wire::Talk(a, b) => canvas.links.contains(&(a, b)),
            Wire::Flow(a, b) => canvas.flows.iter().any(|flow| (flow.from, flow.to) == (a, b)),
            Wire::Shared(at, id) => canvas.joints.get(at).is_some_and(|(.., cards)| cards.contains(&id)),
        };
        if !there {
            self.wire_menu = None;
            return;
        }
        let mut close = false;
        let area = egui::Area::new(Id::unique("wire menu")).order(egui::Order::Foreground).fixed_pos(place + vec2(4.0, 4.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(258.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                close = match wire {
                    Wire::Shared(at, id) => self.shared_menu(ui, at, id),
                    Wire::Talk(a, b) => self.wire_menu_rows(ui, wire, a, b),
                    Wire::Flow(a, b) => self.wire_menu_rows(ui, wire, a, b),
                };
            });
        });
        let away = ctx.input(|input| input.key_pressed(egui::Key::Escape) || (input.pointer.any_pressed() && !area.response.rect.expand(4.0).contains(input.pointer.interact_pos().unwrap_or_default())));
        if close || away {
            self.wire_menu = None;
            self.save();
        }
    }

    /// The menu of a checkpoint.
    pub fn point_window(&mut self, ctx: &egui::Context) {
        let Some((id, place)) = self.point_menu else { return };
        if !self.canvas().is_point(id) {
            self.point_menu = None;
            return;
        }
        let mut act = None;
        let (mut close, mut copy, mut cut) = (false, false, false);
        let wires = self.canvas().flows.iter().filter(|flow| flow.from == id || flow.to == id).count();
        let area = egui::Area::new(Id::unique("checkpoint menu")).order(egui::Order::Foreground).fixed_pos(place + vec2(4.0, 4.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(258.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                let Some(card) = self.canvas().card_mut(id) else { return };
                let title = |ui: &mut Ui, words: &str| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(words).font(text(11.5)).color(now().faint));
                };
                title(ui, "Name");
                ui.add(egui::TextEdit::singleline(&mut card.name).font(text(13.0)).desired_width(f32::INFINITY).char_limit(60).hint_text("Checkpoint"));
                ui.add_space(3.0);
                let on = card.live.point_on;
                if menu_row(ui, Sign::Icon(if on { Icon::Stop } else { Icon::Send }), if on { "Stop" } else { "Start" }, "", false).on_hover_text(card.live.point_words.clone()).clicked() {
                    (act, close) = (Some(Act::Flow(!on)), true);
                }
                if menu_row(ui, Sign::Icon(Icon::Pencil), "Change what has to be done", "", false).clicked() {
                    (card.live.point_show, close) = (true, true);
                }
                if !card.parts.is_empty() && menu_row(ui, Sign::Icon(Icon::Chat), "See the results", "", false).clicked() {
                    (card.live.point_show, close) = (true, true);
                }
                if menu_row(ui, Sign::Icon(Icon::Copy), "Make a copy", "", false).on_hover_text("With its name and its task, without wires").clicked() {
                    (copy, close) = (true, true);
                }
                title(ui, "Colour");
                card.tint = tints(ui, now().text, "Its own colour", card.tint);
                ui.add_space(3.0);
                ui.separator();
                if wires > 0 && menu_row(ui, Sign::Icon(Icon::Link), "Disconnect all wires", "", false).clicked() {
                    (cut, close) = (true, true);
                }
                if menu_row(ui, Sign::Icon(Icon::Trash), "Remove", "", false).clicked() {
                    (act, close) = (Some(Act::Close), true);
                }
            });
        });
        if copy {
            self.copy_point(id);
        }
        if cut {
            self.cut_point(id);
        }
        if let Some(act) = act {
            self.act(id, act, ctx);
        }
        let away = ctx.input(|input| input.key_pressed(egui::Key::Escape) || (input.pointer.any_pressed() && !area.response.rect.expand(4.0).contains(input.pointer.interact_pos().unwrap_or_default())));
        if close || away {
            self.point_menu = None;
            self.save();
        }
    }

    fn copy_point(&mut self, id: u64) {
        let Some((name, words, tint, spot)) = self.canvas().card(id).map(|card| (card.name.clone(), card.text.clone(), card.tint, card.rect().center())) else { return };
        let new = self.add(Kind::Point, "", spot + vec2(0.0, 70.0));
        if let Some(card) = self.canvas().card_mut(new) {
            (card.name, card.text, card.tint) = (name, words, tint);
            card.live.point_new = false;
        }
    }

    fn cut_point(&mut self, id: u64) {
        let all: Vec<_> = self.canvas().flows.iter().filter(|flow| flow.from == id || flow.to == id).map(|flow| (flow.from, flow.to)).collect();
        for (from, to) in all {
            self.flow_did(from, to, Did::Remove);
            self.canvas().set_look(WireLook { ends: sorted(from, to), ..Default::default() });
        }
    }

    fn shared_menu(&mut self, ui: &mut Ui, at: usize, id: u64) -> bool {
        let name = self.canvas().card(id).map(|card| crate::ai::first_line(&card.name, 18)).unwrap_or_default();
        if menu_row(ui, Sign::Icon(Icon::Close), &format!("Take {name} off this wire"), "", false).clicked() {
            self.canvas().leave(id, Some(at));
            return true;
        }
        if menu_row(ui, Sign::Icon(Icon::Trash), "Take the whole wire away", "", false).clicked() {
            self.canvas().joints.remove(at);
            return true;
        }
        false
    }

    fn wire_menu_rows(&mut self, ui: &mut Ui, wire: Wire, a: u64, b: u64) -> bool {
        let look = now();
        let title = |ui: &mut Ui, words: &str| {
            ui.add_space(4.0);
            ui.label(RichText::new(words).font(text(11.5)).color(look.faint));
        };
        let old = self.canvas().wire_look(a, b);
        let mut new = old.clone();
        title(ui, "Name");
        ui.add(egui::TextEdit::singleline(&mut new.name).font(text(13.0)).desired_width(f32::INFINITY).char_limit(60).hint_text("What is this wire for?"));
        // What it does. (At a checkpoint it is always an arrow.)
        let is_flow = matches!(wire, Wire::Flow(..));
        if self.canvas().is_thing(a) || self.canvas().is_thing(b) {
            title(ui, "The chat knows what is on it");
        } else if !self.canvas().is_point(a) && !self.canvas().is_point(b) {
            title(ui, "What it does");
            if menu_row(ui, Sign::Icon(Icon::Link), "Talk to each other", "", !is_flow).on_hover_text("They write to each other whenever it helps").clicked() && is_flow {
                self.turn_into(wire, Wire::Talk(a, b));
            }
            if menu_row(ui, Sign::Icon(Icon::Forward), "Send each answer on", "", is_flow).on_hover_text("When the first one has answered, its answer goes to the next one").clicked() && !is_flow {
                self.turn_into(wire, Wire::Flow(a, b));
            }
        }
        if is_flow {
            if menu_row(ui, Sign::Icon(Icon::Again), "Turn it around", "", false).on_hover_text("The answers go the other way").clicked() {
                self.turn_into(wire, Wire::Flow(b, a));
            }
            if let Some(flow) = self.canvas().flows.iter().find(|flow| (flow.from, flow.to) == (a, b)).cloned().filter(|_| !self.saved.canvases[self.saved.open].is_point(a) && !self.saved.canvases[self.saved.open].is_point(b)) {
                ui.add_space(4.0);
                let (mut words, mut rounds) = (flow.words.clone(), flow.rounds);
                crate::flow::fields(ui, &mut words, &mut rounds);
                if (&words, rounds) != (&flow.words, flow.rounds) {
                    self.flow_did(a, b, Did::Change(words, rounds));
                }
            }
        }
        title(ui, "Colour");
        let own = self.saved.canvases[self.saved.open].card(a).map_or(look.text, |card| self.color(card));
        new.tint = tints(ui, own, "The colours of its chats", new.tint);
        title(ui, "Thickness");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for at in [1, 0, 2] {
                if look::button(ui, THICK[at].0, new.thick % THICK.len() == at, 0.95).clicked() {
                    new.thick = at;
                }
            }
        });
        if new != old {
            self.canvas().set_look(new);
        }
        ui.add_space(3.0);
        ui.separator();
        if menu_row(ui, Sign::Icon(Icon::Trash), "Disconnect", "", false).clicked() {
            self.take_off(wire);
            self.canvas().set_look(WireLook { ends: sorted(a, b), ..Default::default() });
            return true;
        }
        false
    }

    fn take_off(&mut self, wire: Wire) {
        match wire {
            Wire::Talk(a, b) => self.canvas().links.retain(|link| *link != (a, b)),
            Wire::Flow(a, b) => self.flow_did(a, b, Did::Remove),
            Wire::Shared(..) => {}
        }
    }

    /// One kind of wire becomes another one. What you typed for an arrow stays when it only turns around.
    fn turn_into(&mut self, old: Wire, new: Wire) {
        let words = match old {
            Wire::Flow(a, b) => self.canvas().flows.iter().find(|flow| (flow.from, flow.to) == (a, b)).map(|flow| (flow.words.clone(), flow.rounds)),
            _ => None,
        };
        self.take_off(old);
        match new {
            Wire::Talk(a, b) => self.canvas().connect(a, b),
            Wire::Flow(a, b) => {
                self.canvas().add_flow(a, b);
                if let Some((words, rounds)) = words {
                    self.flow_did(a, b, Did::Change(words, rounds));
                }
            }
            Wire::Shared(..) => {}
        }
        self.wire_menu = self.wire_menu.map(|(_, place)| (new, place));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_changes_and_keeps_its_name() {
        let path = crate::space::data_dir().join("wire-menu-test.json");
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&egui::Context::default(), path);
        let [a, b] = [0.0, 600.0].map(|x| app.add(Kind::Chat, "claude", egui::pos2(x, 0.0)));
        app.canvas().connect(a, b);
        app.canvas().set_look(WireLook { ends: sorted(b, a), name: "Checks".into(), tint: 2, thick: 2 });
        app.turn_into(Wire::Talk(a, b), Wire::Flow(a, b));
        assert!(app.canvas().links.is_empty() && app.canvas().flows.len() == 1);
        app.flow_did(a, b, Did::Change("Look at it".into(), 5));
        app.turn_into(Wire::Flow(a, b), Wire::Flow(b, a));
        let flow = app.canvas().flows[0].clone();
        assert_eq!((flow.from, flow.to, flow.words.as_str(), flow.rounds), (b, a, "Look at it", 5));
        assert_eq!(app.canvas().wire_look(a, b).name, "Checks");
        // It is saved with the canvas, and an older file without it still opens.
        let saved = serde_json::to_string(app.canvas()).unwrap();
        assert_eq!(serde_json::from_str::<Canvas>(&saved).unwrap().looks, app.canvas().looks);
        assert!(serde_json::from_str::<Canvas>("{}").unwrap().looks.is_empty());
        app.canvas().remove(a);
        assert!(app.canvas().looks.is_empty() && app.canvas().flows.is_empty());
        // A copy of a checkpoint has its task, but no wires.
        let point = app.add(Kind::Point, "", egui::pos2(300.0, 400.0));
        app.canvas().wire(b, point);
        app.canvas().card_mut(point).unwrap().text = "Pick one".into();
        app.copy_point(point);
        let copy = app.canvas().cards.iter().find(|card| card.kind == Kind::Point && card.id != point).map(|card| (card.id, card.text.clone())).unwrap();
        assert!(copy.1 == "Pick one" && app.canvas().flows.iter().all(|flow| flow.from != copy.0 && flow.to != copy.0));
        app.cut_point(point);
        assert!(app.canvas().flows.is_empty() && app.canvas().is_point(point));
    }
}
