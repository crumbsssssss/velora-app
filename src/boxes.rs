//! Group boxes: a frame with a name around some chats. Move it, and everything in it comes along.

use eframe::egui::{self, CursorIcon, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::look::{self, Icon, Sign, bold, menu_row, mix, now, text};
use crate::space::{Canvas, Card, Kind};

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub tint: usize, // 0: the colour of the look, else one of look::TINTS
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What you do with boxes right now.
#[derive(Default)]
pub struct Boxes {
    pub next: bool,          // your next drag on the canvas draws one
    pub from: Option<Pos2>,  // where you began to draw
    pub menu: Option<(u64, Pos2)>,
    moves: Option<(u64, Vec<u64>, Vec<usize>, Vec<usize>)>, // the box you move, with the cards, joints and loose ends in it
}

const ROOM: f32 = 30.0; // between the box and its cards
const HEAD: f32 = 46.0; // above them, for the name

impl Group {
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y), vec2(self.w, self.h))
    }

    fn set(&mut self, rect: Rect) {
        (self.x, self.y, self.w, self.h) = (rect.left(), rect.top(), rect.width(), rect.height());
    }

    fn color(&self) -> egui::Color32 {
        if self.tint == 0 { now().text } else { look::TINTS[(self.tint - 1) % look::TINTS.len()] }
    }
}

fn frame_of(cards: Rect) -> Rect {
    Rect::from_min_max(cards.min - vec2(ROOM, HEAD), cards.max + Vec2::splat(ROOM))
}

impl Canvas {
    /// The cards with their middle in this box. (Agents go with the chat they work for.)
    pub fn in_box(&self, group: &Group) -> Vec<u64> {
        let inside: Vec<u64> = self.cards.iter().filter(|card| group.rect().contains(card.rect().center())).map(|card| card.id).collect();
        self.cards.iter().filter(|card| inside.contains(&card.id) || (card.kind == Kind::Agent && inside.contains(&card.parent))).map(|card| card.id).collect()
    }

    fn around(&self, ids: &[u64]) -> Option<Rect> {
        self.cards.iter().filter(|card| ids.contains(&card.id)).map(Card::rect).reduce(|a, b| a.union(b)).map(frame_of)
    }

    /// Puts everything in rows. The cards of a box stay together in it, and agents next to the AI that started them.
    pub fn tidy(&mut self) {
        const GAP: f32 = 56.0;
        let mut order: Vec<usize> = (0..self.cards.len()).collect();
        order.sort_by_key(|at| {
            let card = &self.cards[*at];
            if card.kind == Kind::Agent { (card.parent, 1, card.id) } else { (card.id, 0, 0) }
        });
        let order: Vec<u64> = order.into_iter().map(|at| self.cards[at].id).collect();
        // Lays things of these sizes in rows, and says where each of them goes.
        let rows = |sizes: &[Vec2]| -> (Vec<Pos2>, Vec2) {
            let wide = (525.0 * (sizes.len() as f32).sqrt().ceil().max(3.0)).max(sizes.iter().map(|size| size.x * size.y).sum::<f32>().sqrt() * 1.25);
            let (mut at, mut high, mut all) = (Pos2::ZERO, 0.0f32, Vec2::ZERO);
            let places = sizes.iter().map(|size| {
                if at.x > 0.0 && at.x + size.x > wide {
                    (at, high) = (pos2(0.0, at.y + high + GAP), 0.0);
                }
                let place = at;
                (at.x, high) = (at.x + size.x + GAP, high.max(size.y));
                all = all.max(place.to_vec2() + *size);
                place
            });
            (places.collect(), all)
        };
        let size = |canvas: &Canvas, id: &u64| canvas.card(*id).map_or(Vec2::ZERO, |card| vec2(card.w, card.h));
        let mut taken: Vec<u64> = Vec::new();
        let mut units: Vec<(Option<usize>, Vec<u64>, Vec<Pos2>, Vec2)> = Vec::new();
        for (at, group) in self.boxes.iter().enumerate() {
            let inside = self.in_box(group);
            let ids: Vec<u64> = order.iter().copied().filter(|id| inside.contains(id) && !taken.contains(id)).collect();
            taken.extend(&ids);
            let (places, all) = rows(&ids.iter().map(|id| size(self, id)).collect::<Vec<_>>());
            let all = if ids.is_empty() { group.rect().size() } else { all + vec2(ROOM * 2.0, HEAD + ROOM) };
            units.push((Some(at), ids, places, all));
        }
        units.extend(order.iter().filter(|id| !taken.contains(id)).map(|id| (None, vec![*id], vec![Pos2::ZERO], size(self, id))));
        let (places, _) = rows(&units.iter().map(|unit| unit.3).collect::<Vec<_>>());
        for ((group, ids, inside, all), at) in units.into_iter().zip(places) {
            let start = if let Some(group) = group {
                self.boxes[group].set(Rect::from_min_size(at, all));
                at + vec2(ROOM, HEAD)
            } else {
                at
            };
            for (id, place) in ids.into_iter().zip(inside) {
                if let Some(card) = self.card_mut(id) {
                    (card.x, card.y) = (start.x + place.x, start.y + place.y);
                }
            }
        }
    }
}

impl Velora {
    /// A box around these cards.
    pub fn box_around(&mut self, ids: &[u64]) -> Option<u64> {
        let mut all = ids.to_vec();
        all.extend(self.canvas().cards.iter().filter(|card| card.kind == Kind::Agent && ids.contains(&card.parent)).map(|card| card.id));
        let rect = self.canvas().around(&all)?;
        Some(self.add_box(rect))
    }

    pub fn add_box(&mut self, rect: Rect) -> u64 {
        let id = self.number();
        let mut group = Group { id, name: "Group".into(), ..Default::default() };
        group.set(rect);
        self.canvas().boxes.push(group);
        id
    }

    /// All boxes, under the wires and the cards.
    pub fn draw_boxes(&mut self, ui: &Ui, place: &impl Fn(Rect) -> Rect, mouse: Option<Pos2>, k: f32) {
        let look = now();
        let ctx = ui.ctx().clone();
        let mut change = None;
        for group in &self.saved.canvases[self.saved.open].boxes {
            let (rect, color, round) = (place(group.rect()), group.color(), 18.0 * k);
            ui.painter().rect(rect, round, mix(look.back, color, 0.07).gamma_multiply(0.75), Stroke::new((1.2 * k).max(1.0), mix(look.line, color, 0.45)), StrokeKind::Inside);
            // The name can still be read from far away.
            let size = k * (0.8 / k).clamp(1.0, 4.0);
            let name = ui.painter().layout_job(crate::card::cut_job(if group.name.trim().is_empty() { "Group" } else { &group.name }, bold(13.5 * size), mix(color, look.text, 0.35), (rect.width() - 40.0 * k).max(20.0)));
            let plate = Rect::from_min_size(rect.min + vec2(12.0, 9.0) * k, name.size() + vec2(20.0, 9.0) * size);
            let grip = ui.interact(plate.intersect(rect), Id::unique(("box", group.id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab).on_hover_text("Drag to move everything in it, right-click to change it");
            grip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &group.name));
            let warm = look::warm(ui, &grip);
            ui.painter().rect_filled(plate, 9.0 * size, mix(look.back, color, 0.16 + 0.10 * warm));
            ui.painter().galley(plate.center() - name.size() / 2.0, name, look.text);
            if (grip.secondary_clicked() || grip.double_clicked()) && let Some(pos) = ctx.input(|input| input.pointer.interact_pos()) {
                self.boxes.menu = Some((group.id, pos));
            }
            if grip.drag_started_by(egui::PointerButton::Primary) {
                let canvas = &self.saved.canvases[self.saved.open];
                let inside = |x: f32, y: f32| group.rect().contains(pos2(x, y));
                let joints = canvas.joints.iter().enumerate().filter(|(_, joint)| inside(joint.0, joint.1)).map(|(at, _)| at).collect();
                let loose = canvas.loose.iter().enumerate().filter(|(_, end)| inside(end.1, end.2)).map(|(at, _)| at).collect();
                self.boxes.moves = Some((group.id, canvas.in_box(group), joints, loose));
            }
            if grip.dragged_by(egui::PointerButton::Primary) {
                change = Some((group.id, None, grip.drag_delta() / k));
            }
            // Its sides and corners make it bigger or smaller.
            let thick = 12.0 * k;
            for (at, (x, y)) in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)].into_iter().enumerate() {
                let middle = rect.center() + vec2(x * rect.width(), y * rect.height()) / 2.0;
                let corner = x != 0.0 && y != 0.0;
                let spot = Rect::from_center_size(middle, if corner { Vec2::splat(thick * 1.7) } else if x != 0.0 { vec2(thick, (rect.height() - thick * 2.0).max(1.0)) } else { vec2((rect.width() - thick * 2.0).max(1.0), thick) });
                let cursor = match (corner, x == y, x != 0.0) {
                    (true, true, _) => CursorIcon::ResizeNwSe,
                    (true, ..) => CursorIcon::ResizeNeSw,
                    (_, _, true) => CursorIcon::ResizeHorizontal,
                    _ => CursorIcon::ResizeVertical,
                };
                let side = ui.interact(spot, Id::unique(("box side", group.id, at)), Sense::drag()).on_hover_cursor(cursor);
                if side.dragged_by(egui::PointerButton::Primary) {
                    change = Some((group.id, Some((x, y)), side.drag_delta() / k));
                }
            }
        }
        if let Some((id, side, by)) = change {
            let moves = self.boxes.moves.clone().filter(|(group, ..)| *group == id && side.is_none());
            let canvas = self.canvas();
            if let Some(group) = canvas.boxes.iter_mut().find(|group| group.id == id) {
                let mut rect = group.rect();
                match side {
                    None => rect = rect.translate(by),
                    Some((x, y)) => {
                        if x < 0.0 { rect.min.x = (rect.min.x + by.x).min(rect.max.x - 160.0) }
                        if x > 0.0 { rect.max.x = (rect.max.x + by.x).max(rect.min.x + 160.0) }
                        if y < 0.0 { rect.min.y = (rect.min.y + by.y).min(rect.max.y - 110.0) }
                        if y > 0.0 { rect.max.y = (rect.max.y + by.y).max(rect.min.y + 110.0) }
                    }
                }
                group.set(rect);
            }
            if let Some((_, cards, joints, loose)) = moves {
                canvas.cards.iter_mut().filter(|card| cards.contains(&card.id)).for_each(|card| (card.x, card.y) = (card.x + by.x, card.y + by.y));
                canvas.joints.iter_mut().enumerate().filter(|(at, _)| joints.contains(at)).for_each(|(_, joint)| (joint.0, joint.1) = (joint.0 + by.x, joint.1 + by.y));
                canvas.loose.iter_mut().enumerate().filter(|(at, _)| loose.contains(at)).for_each(|(_, end)| (end.1, end.2) = (end.1 + by.x, end.2 + by.y));
            }
            ctx.request_repaint();
        }
        // The one you are drawing.
        if let (Some(from), Some(to)) = (self.boxes.from, mouse) {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
            let new = Rect::from_two_pos(from, to);
            ui.painter().rect(place(new), 18.0 * k, look.text.gamma_multiply(0.08), Stroke::new((1.5 * k).max(1.0), look.text), StrokeKind::Inside);
            if ctx.input(|input| input.pointer.any_released()) {
                (self.boxes.from, self.boxes.next) = (None, false);
                if new.width() > 60.0 && new.height() > 60.0 {
                    let id = self.add_box(Rect::from_min_size(new.min, new.size().max(vec2(160.0, 110.0))));
                    self.boxes.menu = ctx.input(|input| input.pointer.interact_pos()).map(|pos| (id, pos));
                }
            }
        } else if self.boxes.next && mouse.is_some() {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            (self.boxes.from, self.boxes.next) = (None, false);
        }
    }

    pub fn box_menu(&mut self, ctx: &egui::Context) {
        let Some((id, at)) = self.boxes.menu else { return };
        let (mut close, mut fit, mut gone) = (false, false, false);
        let area = egui::Area::new(Id::unique("box menu")).order(egui::Order::Foreground).fixed_pos(at + vec2(6.0, 6.0)).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(258.0);
                ui.spacing_mut().item_spacing.y = 3.0;
                let Some(group) = self.canvas().boxes.iter_mut().find(|group| group.id == id) else { return close = true };
                let title = |ui: &mut Ui, words: &str| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(words).font(text(11.5)).color(now().faint));
                };
                title(ui, "Name");
                let field = ui.add(egui::TextEdit::singleline(&mut group.name).id(Id::unique(("box name", id))).font(text(13.0)).desired_width(f32::INFINITY).char_limit(60).hint_text("Group"));
                close |= field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                title(ui, "Colour");
                group.tint = crate::wires::tints(ui, now().text, "The colour of your look", group.tint);
                ui.add_space(3.0);
                ui.separator();
                fit = menu_row(ui, Sign::Icon(Icon::Fit), "Fit it to its chats", "", false).clicked();
                gone = menu_row(ui, Sign::Icon(Icon::Trash), "Remove the box", "", false).on_hover_text("The chats in it stay").clicked();
            });
        });
        if fit {
            let canvas = self.canvas();
            if let Some(at) = canvas.boxes.iter().position(|group| group.id == id) && let Some(rect) = canvas.around(&canvas.in_box(&canvas.boxes[at])) {
                canvas.boxes[at].set(rect);
            }
        }
        if gone {
            self.canvas().boxes.retain(|group| group.id != id);
        }
        let away = ctx.input(|input| input.key_pressed(egui::Key::Escape) || (input.pointer.any_pressed() && !area.response.rect.expand(4.0).contains(input.pointer.interact_pos().unwrap_or_default())));
        if close || fit || gone || away {
            self.boxes.menu = None;
            self.save();
        }
    }
}

#[test]
fn a_box_knows_its_cards_and_tidy_keeps_them_in_it() {
    let card = |id: u64, x: f32, kind: Kind, parent: u64| Card { id, x, w: 400.0, h: 500.0, kind, parent, ..Default::default() };
    let mut canvas = Canvas { cards: vec![card(1, 0.0, Kind::Chat, 0), card(2, 500.0, Kind::Chat, 0), card(3, 3000.0, Kind::Agent, 1), card(4, 1500.0, Kind::Chat, 0)], ..Default::default() };
    let mut group = Group { id: 9, ..Default::default() };
    group.set(canvas.around(&[1, 2]).unwrap());
    assert_eq!(canvas.in_box(&group), [1, 2, 3], "the agent goes with its chat");
    canvas.boxes.push(group);
    canvas.tidy();
    let group = canvas.boxes[0].clone();
    for card in &canvas.cards {
        assert_eq!(group.rect().contains_rect(card.rect()), card.id != 4, "card {}", card.id);
        assert!(card.id != 4 || !group.rect().intersects(card.rect()));
    }
    assert!(canvas.cards.iter().enumerate().all(|(at, a)| canvas.cards[at + 1..].iter().all(|b| !a.rect().intersects(b.rect()))));
}
