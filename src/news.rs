//! What happened while you looked elsewhere. It stands on your profile, only inside Velora:
//! never as a message of the computer.

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::look::{self, BLUE, bold, mix, now, text};
use crate::space::Kind;

const MOST: usize = 30;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub card: u64,
    pub name: String,
    pub words: String,
    pub at: i64,
    pub seen: bool,
}

impl Velora {
    /// Do you have this chat in front of you right now?
    fn looks_at(&self, id: u64) -> bool {
        let shown = self.saved.canvases[self.saved.open].card(id).is_some() && !self.home && self.ctx.input(|input| input.focused);
        let panes = self.panes();
        shown && if panes.is_empty() { self.picked == Some(id) } else { panes.contains(&id) }
    }

    pub fn tell(&mut self, id: u64, words: &str) {
        if self.looks_at(id) {
            return;
        }
        let Some(card) = self.card(id).filter(|card| card.kind != Kind::Agent) else { return };
        let note = Note { card: id, name: card.name.clone(), words: words.into(), at: chrono::Utc::now().timestamp(), seen: false };
        // Only the newest for each chat, so a busy one doesn't fill the list.
        self.saved.news.retain(|old| old.card != id);
        self.saved.news.insert(0, note);
        self.saved.news.truncate(MOST);
    }

    /// How many are new. Those of a chat you are in count as seen, and those of a chat that is gone go too.
    pub fn new_news(&mut self) -> usize {
        let there: Vec<(u64, bool)> = self.saved.news.iter().map(|note| (note.card, note.seen)).collect();
        for (id, seen) in there {
            if self.card(id).is_none() {
                self.saved.news.retain(|note| note.card != id);
            } else if !seen && self.looks_at(id) {
                self.saved.news.iter_mut().filter(|note| note.card == id).for_each(|note| note.seen = true);
            }
        }
        self.saved.news.iter().filter(|note| !note.seen).count()
    }

    /// The blue dot on your picture. It is there when something is new, and grows in softly.
    pub fn status_dot(&self, ui: &Ui, middle: Pos2, wide: f32, new: usize) {
        let grown = ui.ctx().animate_bool_with_time(egui::Id::unique("news glow"), new > 0, 0.25);
        if grown > 0.0 {
            let spot = middle + Vec2::splat(wide * 0.35);
            ui.painter().circle_filled(spot, 6.5 * grown, now().side);
            ui.painter().circle_filled(spot, 4.8 * grown, BLUE);
        }
    }

    /// The list in your menu. Gives back the chat you clicked.
    pub fn news_list(&mut self, ui: &mut Ui) -> Option<u64> {
        let look = now();
        let mut go = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Notifications").font(text(11.5)).color(look.faint));
            if !self.saved.news.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Label::new(RichText::new("Clear").font(text(11.5)).color(look.dim)).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.saved.news.clear();
                    }
                });
            }
        });
        if self.saved.news.is_empty() {
            ui.label(RichText::new("Nothing new").font(text(13.0)).color(look.dim));
            return None;
        }
        let time = chrono::Utc::now().timestamp();
        egui::ScrollArea::vertical().id_salt("news").max_height(196.0).auto_shrink([false, true]).show(ui, |ui| {
            for note in &self.saved.news {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {}", note.name, note.words)));
                let warm = look::warm(ui, &response);
                ui.painter().rect_filled(rect, 7.0, mix(look.raised, look.text, 0.06).gamma_multiply(warm));
                ui.painter().circle_filled(rect.left_center() + vec2(9.0, -8.0), 3.5, if note.seen { look.line } else { BLUE });
                let ago = ui.painter().layout_no_wrap(crate::shell::ago(time - note.at), text(11.5), look.faint);
                let room = rect.width() - 30.0;
                let name = ui.painter().layout_job(crate::card::cut_job(&note.name, bold(13.0), look.text, room - ago.size().x - 8.0));
                let words = ui.painter().layout_job(crate::card::cut_job(&note.words, text(12.0), look.dim, room));
                ui.painter().galley(rect.min + vec2(21.0, 4.0), name, look.text);
                ui.painter().galley(rect.min + vec2(21.0, 22.0), words, look.dim);
                ui.painter().galley(egui::pos2(rect.right() - 8.0 - ago.size().x, rect.top() + 6.0), ago, look.faint);
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    go = Some(note.card);
                }
            }
        });
        go
    }

    /// Opens the chat a note is about.
    pub fn go_to_news(&mut self, id: u64) {
        let Some((canvas, solo)) = self.saved.canvases.iter().find(|canvas| canvas.card(id).is_some()).map(|canvas| (canvas.id, canvas.solo)) else { return };
        self.home = false;
        self.open_tab(canvas);
        if solo { self.picked = Some(id) } else { self.go_to(id) }
        self.saved.news.iter_mut().filter(|note| note.card == id).for_each(|note| note.seen = true);
    }
}

#[test]
fn news_only_of_what_you_do_not_see() {
    let path = crate::space::data_dir().join("news-test.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Velora::new(&egui::Context::default(), path);
    let [a, b] = [0.0, 600.0].map(|x| app.add(Kind::Chat, "claude", egui::pos2(x, 0.0)));
    app.ctx.input_mut(|input| input.focused = true);
    app.picked = Some(a);
    app.tell(a, "Answered");
    assert!(app.saved.news.is_empty(), "you are in this chat");
    app.tell(b, "Needs a yes from you");
    app.tell(b, "Answered");
    assert_eq!((app.new_news(), app.saved.news.len(), app.saved.news[0].words.as_str()), (1, 1, "Answered"));
    app.go_to_news(b);
    assert_eq!((app.new_news(), app.picked), (0, Some(b)));
    app.canvas().remove(b);
    app.new_news();
    assert!(app.saved.news.is_empty());
}
