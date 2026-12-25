//! Pick the best answer: the same question to many AIs, their answers side by side, and you keep one.

use eframe::egui::{self, Id, Layout, Rect, RichText, Stroke, UiBuilder, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::look::{self, Icon, bold, icon_button, mix, now, text};
use crate::space::{Card, Part};

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub canvas: u64,
    pub words: String,
    pub chats: Vec<(u64, usize, bool)>, // the chat, how many parts it had before, and whether it is new for this
    #[serde(skip)]
    pub open: bool,
    #[serde(skip)]
    pub clear: bool, // take the other new chats away
}

/// The answer to these words in a chat, and how long it took. None: it isn't ready.
fn answer(card: &Card, words: &str, from: usize) -> Option<(String, u64)> {
    let new = card.parts.get(from..)?;
    let start = new.iter().position(|part| matches!(part, Part::You { text, .. } if text == words))? + 1;
    let end = new[start..].iter().position(|part| matches!(part, Part::Done { .. }))? + start;
    let Part::Done { seconds, .. } = new[end] else { return None };
    let said: Vec<&str> = new[start..end].iter().filter_map(|part| match part {
        Part::Said(said) => Some(said.trim()),
        Part::Error(why) => Some(why.trim()),
        _ => None,
    }).collect();
    Some((if said.is_empty() { "It said nothing.".into() } else { said.join("\n\n") }, seconds))
}

impl Velora {
    /// The small row at the top of the canvas while the answers come in, and the window with all of them.
    pub fn best_window(&mut self, ctx: &egui::Context, view: Rect) {
        let here = self.canvas().id;
        let Some(mut best) = self.saved.best.take() else { return };
        best.chats.retain(|(id, ..)| self.card(*id).is_some());
        if best.chats.len() < 2 {
            return;
        }
        if best.canvas != here {
            self.saved.best = Some(best);
            return;
        }
        let answers: Vec<Option<(String, u64)>> = best.chats.iter().map(|(id, from, _)| self.card(*id).and_then(|card| answer(card, &best.words, *from))).collect();
        let ready = answers.iter().flatten().count();
        let look = now();
        let (mut close, mut keep, mut acts) = (false, None, Vec::new());
        if !best.open {
            egui::Area::new(Id::unique("best row")).order(egui::Order::Foreground).pivot(egui::Align2::CENTER_TOP).fixed_pos(pos2(view.center().x, view.top() + 48.0)).show(ctx, |ui| {
                let all = ready == best.chats.len();
                egui::Frame::new().fill(look.raised).stroke(Stroke::new(1.0, if all { look.text } else { look.line })).corner_radius(12.0).inner_margin(egui::Margin::symmetric(12, 7)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let words = if all { "All answers are here".to_string() } else { format!("{ready} of {} answers are here", best.chats.len()) };
                        ui.label(RichText::new(words).font(text(13.0)).color(look.text));
                        best.open = ui.add_enabled_ui(ready > 0, |ui| look::button(ui, "Compare", all, 0.95).clicked()).inner;
                        close = icon_button(ui, Icon::Close, 22.0, "Don't compare them. The chats stay").clicked();
                    });
                });
            });
        } else {
            let size = vec2((best.chats.len() as f32 * 380.0 + 40.0).clamp(420.0, 1500.0).min(view.width() - 48.0), view.height() - 90.0);
            let modal = egui::Modal::new(Id::unique("best")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(16.0).corner_radius(14.0)).show(ctx, |ui| {
                ui.set_width(size.x - 32.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Which answer is the best?").font(bold(16.0)).color(look.text));
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| if icon_button(ui, Icon::Close, 24.0, "Close").clicked() { best.open = false });
                });
                ui.add(egui::Label::new(RichText::new(crate::ai::first_line(&best.words, 160)).font(text(13.0)).color(look.dim)).truncate());
                ui.add_space(6.0);
                let high = size.y - 130.0;
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    let wide = ((size.x - 32.0 - 12.0 * (best.chats.len() - 1) as f32) / best.chats.len() as f32).max(290.0);
                    let (all, _) = ui.allocate_exact_size(vec2(wide * best.chats.len() as f32 + 12.0 * (best.chats.len() - 1) as f32, high), egui::Sense::hover());
                    for (at, ((id, ..), answer)) in best.chats.iter().zip(&answers).enumerate() {
                        let rect = Rect::from_min_size(all.min + vec2(at as f32 * (wide + 12.0), 0.0), vec2(wide, high));
                        let Some(card) = self.saved.canvases[self.saved.open].card(*id) else { continue };
                        let color = self.color(card);
                        ui.painter().rect(rect, 12.0, look.card, Stroke::new(1.0, mix(look.line, color, 0.35)), egui::StrokeKind::Inside);
                        let mut ui = ui.new_child(UiBuilder::new().id_salt(("best", *id)).max_rect(rect.shrink(14.0)).layout(Layout::top_down(egui::Align::Min)));
                        ui.horizontal(|ui| {
                            let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(9.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, color);
                            ui.add(egui::Label::new(RichText::new(&card.name).font(bold(14.0)).color(look.text)).truncate());
                        });
                        let Some((said, seconds)) = answer else {
                            ui.label(RichText::new(if card.needs_you() { "It needs a yes from you first." } else { "Is still working..." }).font(text(13.0)).color(look.dim));
                            continue;
                        };
                        ui.label(RichText::new(format!("{} words, took {}", said.split_whitespace().count(), crate::card::time(*seconds))).font(text(12.0)).color(look.faint));
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 46.0).show(&mut ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            let mut done = Vec::new();
                            crate::card::markdown(ui, said, 0.95, &mut self.pictures, &mut done);
                            acts.extend(done.into_iter().map(|act| (*id, act)));
                        });
                        ui.add_space(6.0);
                        if look::button(&mut ui, "Keep this one", true, 1.0).clicked() {
                            keep = Some(*id);
                        }
                    }
                });
                if best.chats.iter().any(|(.., new)| *new) {
                    ui.set_max_width(460.0);
                    crate::everyone::tick(ui, "Then take the other new chats off the canvas", "", look.dim, &mut best.clear);
                }
            });
            if modal.should_close() {
                best.open = false;
            }
        }
        acts.into_iter().for_each(|(id, act)| self.act(id, act, ctx));
        match keep {
            Some(id) => self.keep_best(best, id),
            None if !close => self.saved.best = Some(best),
            None => {}
        }
    }

    pub fn keep_best(&mut self, best: Best, id: u64) {
        // Only chats that were made for this question go, and only when nothing else was asked there.
        for (other, _, _) in best.chats.iter().filter(|(other, _, new)| best.clear && *new && *other != id) {
            let more = self.card(*other).is_none_or(|card| card.busy() || card.parts.iter().filter(|part| matches!(part, Part::You { .. })).count() > 1);
            if !more {
                self.canvas().remove(*other);
            }
        }
        self.go_to(id);
        self.save();
    }
}

#[test]
fn you_keep_one_answer() {
    use crate::space::Kind;
    let path = crate::space::data_dir().join("best-test.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Velora::new(&egui::Context::default(), path);
    let ids = [0.0, 600.0, 1200.0].map(|x| app.add(Kind::Chat, "claude", pos2(x, 0.0)));
    let you = |text: &str| Part::You { text: text.into(), images: Vec::new(), at: 0 };
    let done = || Part::Done { seconds: 7, at: 0, files: 0 };
    app.card(ids[0]).unwrap().parts = vec![you("Old"), Part::Said("Old answer".into()), done(), you("Name it"), Part::Said("Viper".into()), done()];
    app.card(ids[1]).unwrap().parts = vec![you("Name it"), Part::Said("Hiss".into())];
    assert_eq!(answer(app.card(ids[0]).unwrap(), "Name it", 3), Some(("Viper".into(), 7)));
    assert_eq!(answer(app.card(ids[1]).unwrap(), "Name it", 0), None, "still working");
    app.card(ids[1]).unwrap().parts.push(done());
    app.card(ids[2]).unwrap().parts = vec![you("Name it"), Part::Said("Noodle".into()), done(), you("Why?")];
    let chats = vec![(ids[0], 3, false), (ids[1], 0, true), (ids[2], 0, true)];
    app.keep_best(Best { canvas: 1, words: "Name it".into(), chats, open: true, clear: true }, ids[0]);
    assert!(app.card(ids[1]).is_none(), "a new one that lost");
    assert!(app.card(ids[0]).is_some() && app.card(ids[2]).is_some(), "you went on in the third one, so it stays");
}
