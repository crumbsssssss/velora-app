//! A chat that fills the window. When there is more with it (other chats, agents at work, live cards), they all share
//! the window, side by side.

use eframe::egui::{self, CursorIcon, Id, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::ai::Step;
use crate::app::Velora;
use crate::card::{self, Shown};
use crate::look::{self, Icon, Sign, icon_button, now, text};
use crate::space::{Card, Kind};

const NARROW: f32 = 340.0; // no part gets smaller than this
const FLAT: f32 = 210.0;

/// How many fit in a window of this size.
fn room(size: Vec2) -> usize {
    let (across, down) = (((size.x / NARROW) as usize).max(1), ((size.y / FLAT) as usize).max(1));
    if across == 1 { down } else { 1 + (across - 1) * down }
}

/// Where each one goes, as parts of the window. The first is the main chat and has the whole left side.
fn places(many: usize, size: Vec2) -> Vec<Rect> {
    let across = ((size.x / NARROW) as usize).max(1);
    let column = |at: usize, of: usize, count: usize| {
        (0..count).map(move |row| Rect::from_min_max(pos2(at as f32 / of as f32, row as f32 / count as f32), pos2((at + 1) as f32 / of as f32, (row + 1) as f32 / count as f32)))
    };
    if many <= 1 || across == 1 {
        return column(0, 1, many.max(1)).collect();
    }
    let rest = many - 1;
    let columns = rest.div_ceil(2).min(across - 1);
    let mut all: Vec<Rect> = column(0, columns + 1, 1).collect();
    for at in 0..columns {
        // The ones left over go to the last columns.
        let count = rest / columns + usize::from(at >= columns - rest % columns);
        all.extend(column(at + 1, columns + 1, count));
    }
    all
}

impl Velora {
    /// The chat that fills the window, and what is shown with it. Empty: you see a canvas.
    pub fn panes(&self) -> Vec<u64> {
        let canvas = &self.saved.canvases[self.saved.open];
        let first = canvas.cards.iter().find(|card| canvas.solo && card.kind != Kind::Agent).map(|card| card.id);
        let Some(main) = self.focus.or(first) else { return Vec::new() };
        // An agent can have agents of its own: which chat do they all work for?
        let boss = |card: &Card| {
            let mut up = card.parent;
            for _ in 0..20 {
                match canvas.card(up) {
                    Some(card) if card.kind == Kind::Agent => up = card.parent,
                    _ => break,
                }
            }
            up
        };
        let with = |card: &&Card| {
            card.id != main
                && match card.kind {
                    // Agents leave when all the work is done, so the chat has its room again.
                    Kind::Agent => (canvas.solo || boss(card) == main) && (card.step == Step::Doing || canvas.card(boss(card)).is_some_and(Card::busy)),
                    _ => canvas.solo || card.live.helps == Some(main) || ([crate::live::KEY, crate::preview::KEY, crate::media::KEY].contains(&card.ai.as_str()) && card.parent == main),
                }
        };
        let mut rest: Vec<&Card> = canvas.cards.iter().filter(with).collect();
        rest.sort_by_key(|card| card.kind == Kind::Agent); // chats first
        std::iter::once(main).chain(rest.into_iter().map(|card| card.id)).collect()
    }

    /// The chat you are in: the one you clicked last, if you see it.
    pub fn in_chat(&self) -> Option<u64> {
        let panes = self.panes();
        self.picked.filter(|id| panes.is_empty() || panes.contains(id)).or(panes.first().copied())
    }

    pub fn big(&mut self, ui: &mut Ui, view: Rect) {
        let mut panes = self.panes();
        let Some(main) = panes.first().copied().filter(|id| self.canvas().card(*id).is_some()) else {
            self.focus = None;
            return;
        };
        ui.painter().rect_filled(view, 0.0, now().back);
        let all = panes.len();
        panes.truncate(room(view.size()));
        let hidden = all - panes.len();
        let ctx = ui.ctx().clone();
        for (id, goal) in panes.iter().copied().zip(places(panes.len(), view.size())) {
            // They glide to their place when one comes or goes.
            let glide = |part: &str, to: f32| ctx.animate_value_with_time(Id::unique(("pane", id, part)), to, 0.22);
            let part = Rect::from_min_max(pos2(glide("left", goal.left()), glide("top", goal.top())), pos2(glide("right", goal.right()), glide("bottom", goal.bottom())));
            let rect = Rect::from_min_max(view.min + part.min.to_vec2() * view.size(), view.min + part.max.to_vec2() * view.size()).round();
            let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(("pane", id)).max_rect(rect));
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));
            if rect.left() > view.left() + 1.0 {
                ui.painter().vline(rect.left() + 0.5, rect.y_range(), Stroke::new(1.0, now().line));
            }
            if rect.top() > view.top() + 1.0 {
                ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, now().line));
            }
            if ctx.input(|input| input.pointer.any_pressed() && input.pointer.interact_pos().is_some_and(|pos| rect.contains(pos))) && ui.rect_contains_pointer(rect) {
                self.picked = Some(id);
            }
            self.pane(&mut ui, rect, id, main, hidden);
        }
        if all > 1 {
            ctx.request_repaint_after_secs(0.5); // an agent can be done at any time
        }
    }

    fn pane(&mut self, ui: &mut Ui, view: Rect, id: u64, main: u64, hidden: usize) {
        let open = self.saved.open;
        let (solo, first) = (self.saved.canvases[open].solo, id == main);
        let split = self.panes().len() > 1;
        let Some(card) = self.saved.canvases[open].cards.iter_mut().find(|card| card.id == id) else { return };
        let is_chat = card.kind == Kind::Chat;
        let ai = self.ais.iter().find(|ai| ai.key == card.ai);
        let usage = self.limits.iter().find(|(key, _)| *key == card.ai || (card.kind == Kind::Widget && key == "claude")).map(|(_, usage)| usage);
        let mut shown = Shown { you: &self.saved.you, me: card.name.clone(), ai, others: &self.others, all: &self.ais, chats: &self.chats, old: &self.old, limits: &self.limits, usage, pictures: &mut self.pictures, k: 1.0, scrolls: true, alone: true, solo: solo || !first, pane: solo && !first, rename: &mut self.rename };
        // On the right of the first one: add another chat, and see all of it as a canvas.
        let buttons = if first && solo && is_chat { if split { 72.0 } else { 38.0 } } else { 0.0 };
        let head = Rect::from_min_size(view.min, vec2(view.width() - buttons, 46.0));
        let mut acts = card::header(ui, card, &mut shown, head);
        let wide = (view.width() - 40.0).min(840.0);
        let middle = Rect::from_min_max(pos2((view.center().x - wide / 2.0).round(), head.bottom()), pos2((view.center().x + wide / 2.0).round(), view.bottom() - 14.0));
        let mut inner = ui.new_child(egui::UiBuilder::new().id_salt(("big", id)).max_rect(middle));
        acts.extend(card::body(&mut inner, card, &mut shown));
        let ctx = ui.ctx().clone();
        acts.into_iter().for_each(|act| self.act(id, act, &ctx));
        if buttons > 0.0 {
            let spot = Rect::from_min_max(pos2(head.right(), head.top()), pos2(view.right() - 6.0, head.bottom()));
            let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("beside").max_rect(spot).layout(egui::Layout::right_to_left(egui::Align::Center)));
            self.beside_buttons(&mut ui, main, split);
        }
        if first && hidden > 0 {
            let words = ui.painter().layout_no_wrap(format!("{hidden} more"), text(12.0), now().dim);
            let plate = Rect::from_min_size(pos2(view.right() - words.size().x - 28.0, head.bottom() + 4.0), words.size() + vec2(18.0, 10.0));
            let more = ui.interact(plate, Id::unique("more panes"), Sense::hover()).on_hover_cursor(CursorIcon::Default);
            ui.painter().rect_filled(plate, plate.height() / 2.0, now().raised);
            ui.painter().galley(plate.center() - words.size() / 2.0, words, now().dim);
            more.on_hover_text("Make the window bigger to see them all");
        }
    }

    fn beside_buttons(&mut self, ui: &mut Ui, main: u64, split: bool) {
        ui.spacing_mut().item_spacing.x = 4.0;
        let plus = icon_button(ui, Icon::Plus, 28.0, "Add a chat beside this one");
        let mut pick = None;
        egui::Popup::menu(&plus).show(|ui| {
            ui.set_min_width(180.0);
            for (key, name, _) in &self.others {
                if look::menu_row(ui, look::ai_sign(key), name, "", false).clicked() {
                    pick = Some(key.clone());
                    ui.close();
                }
            }
        });
        if let Some(ai) = pick {
            self.add_beside(main, &ai);
        }
        if split && icon_button(ui, Icon::Canvas, 28.0, "Show them on a canvas").clicked() {
            let canvas = self.canvas();
            (canvas.name, canvas.solo) = (canvas.title().to_string(), false);
            self.see_all = true;
            self.save();
        }
    }

    /// Another chat in the same window, in the same folder.
    pub fn add_beside(&mut self, main: u64, ai: &str) -> Option<u64> {
        let card = self.canvas().card(main)?;
        let (rect, folder) = (card.rect(), card.folder.clone());
        let new = self.add(Kind::Chat, ai, pos2(rect.right() + 290.0, rect.center().y));
        self.card(new)?.folder = folder;
        self.save();
        Some(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_share_the_window() {
        for size in [vec2(1670.0, 990.0), vec2(900.0, 600.0), vec2(500.0, 800.0)] {
            for many in 1..=room(size) {
                let all = places(many, size);
                assert_eq!(all.len(), many);
                // Nothing is left empty, nothing lies on top of another one, and none is too small.
                assert!((all.iter().map(Rect::area).sum::<f32>() - 1.0).abs() < 0.001);
                for (at, a) in all.iter().enumerate() {
                    assert!(all[..at].iter().all(|b| b.shrink(0.001).intersect(a.shrink(0.001)).is_negative()));
                    assert!(a.width() * size.x >= NARROW - 1.0 && a.height() * size.y >= FLAT - 1.0);
                }
            }
        }
    }

    #[test]
    fn agents_come_and_go() {
        let path = crate::space::data_dir().join("split-test.json");
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&egui::Context::default(), path);
        let chat = app.add(Kind::Chat, "claude", pos2(0.0, 0.0));
        assert!(app.panes().is_empty());
        app.canvas().solo = true;
        assert_eq!(app.panes(), [chat]);
        let agent = app.number();
        app.canvas().cards.push(Card { id: agent, kind: Kind::Agent, parent: chat, step: Step::Doing, ..Default::default() });
        assert_eq!(app.panes(), [chat, agent]);
        let second = app.add_beside(chat, "claude").unwrap();
        assert_eq!(app.panes(), [chat, second, agent]);
        app.canvas().card_mut(agent).unwrap().step = Step::Done;
        assert_eq!(app.panes(), [chat, second]);
        // A chat of a canvas that is shown big brings only its own.
        app.canvas().solo = false;
        app.canvas().card_mut(agent).unwrap().step = Step::Doing;
        app.focus = Some(second);
        assert_eq!(app.panes(), [second]);
        app.focus = Some(chat);
        assert_eq!(app.panes(), [chat, agent]);
    }
}
