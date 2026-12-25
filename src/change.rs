//! Another AI or another model in the middle of a chat. The new one has to read what was said so far, so Velora
//! asks first. It also offers another AI when the limit of this one is almost full.

use eframe::egui::{self, Id, RichText, Stroke, vec2};

use crate::app::Velora;
use crate::look::{self, bold, mix, now, text};
use crate::space::{Card, Kind, Part};

const READS: usize = 80_000; // letters a new AI gets of the old talk; the newest ones
const NEAR: f32 = 90.0; // percent of a limit

#[derive(Clone, PartialEq, Debug)]
pub enum To {
    Ai(String),
    Model(String),
    Free, // no more questions in this chat
}

/// "Claude is at 93 %": the chat, the AI that could go on, and what the note says.
#[derive(Clone, PartialEq, Debug)]
pub struct Offer {
    pub card: u64,
    pub to: String,
    pub words: String,
}

/// The end of a talk as text, with room for so many letters.
pub fn talk_so_far(card: &Card, mut room: usize) -> String {
    let mut talk = Vec::new();
    for part in card.parts.iter().rev() {
        let line = match part {
            Part::You { text, .. } => format!("User: {text}"),
            Part::Said(said) => format!("{}: {said}", card.name),
            _ => continue,
        };
        let line: String = line.chars().take(room).collect();
        room -= line.chars().count();
        talk.push(line);
        if room == 0 {
            break;
        }
    }
    talk.reverse();
    talk.join("\n\n")
}

/// How many words were said, in a round number.
fn words(card: &Card) -> usize {
    let count = |text: &str| text.split_whitespace().count();
    let all: usize = card.parts.iter().map(|part| match part {
        Part::You { text, .. } | Part::Said(text) | Part::Letter { text, .. } => count(text),
        Part::Tool { detail, output, .. } => count(detail) + count(output),
        _ => 0,
    }).sum();
    match all {
        0..100 => all.div_ceil(10) * 10,
        100..1000 => all.div_ceil(50) * 50,
        _ => all.div_ceil(500) * 500,
    }
}

impl Velora {
    /// You picked another AI or model. Before anything was said it just changes, later it asks.
    pub fn change(&mut self, id: u64, to: To, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        let same = match &to {
            To::Ai(key) => card.ai == *key,
            To::Model(model) => card.model == *model,
            To::Free => false,
        };
        if same {
            return;
        }
        let talked = card.kind == Kind::Chat && (card.session.is_some() || card.parts.iter().any(|part| matches!(part, Part::Said(_))));
        if talked { self.changing = Some((id, to)) } else { self.change_now(id, to, ctx) }
    }

    pub fn change_now(&mut self, id: u64, to: To, ctx: &egui::Context) {
        match to {
            To::Model(model) => self.set_model(id, model),
            To::Free => self.set_rights(id, crate::rights::Rights::Free),
            To::Ai(key) if self.card(id).is_some_and(|card| card.parts.is_empty() && card.session.is_none()) => self.set_ai(id, &key),
            To::Ai(key) => {
                if self.card(id).is_some_and(|card| card.live.since.is_some()) {
                    // It ends its answer first.
                    self.card(id).into_iter().for_each(|card| card.live.next_ai = Some(key.clone()));
                    return;
                }
                let Some(name) = self.ai(&key).map(|ai| ai.name) else { return };
                self.set_ai(id, &key);
                if let Some(card) = self.card(id) {
                    (card.session, card.copy, card.reads_first) = (None, false, true);
                    card.parts.push(Part::Note(format!("{name} goes on here. It reads the chat with your next message.")));
                }
                self.save();
            }
        }
        ctx.request_repaint();
    }

    /// What a new AI gets in front of your first message to it.
    pub fn read_first(card: &Card) -> Option<String> {
        card.reads_first.then(|| format!("You take over a chat from another AI. This is what was said so far:\n\n{}\n\n(End of the old talk. Look at the folder when you need to know what is done already.) The user writes now:\n\n", talk_so_far(card, READS)))
    }

    pub fn change_window(&mut self, ctx: &egui::Context) {
        let Some((id, to)) = self.changing.clone() else { return };
        let look = now();
        if to == To::Free {
            let answer = egui::Modal::new(Id::unique("change")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(RichText::new("No guardrails in this chat?").font(bold(16.0)).color(look.text));
                ui.label(RichText::new("The AI then changes and deletes files and runs any command on your computer without asking you. Undo only brings back files it changed itself, not what a command did.").font(text(13.0)).color(look.dim));
                ui.label(RichText::new(crate::rights::Rights::Free.about()).font(text(13.0)).color(look.dim));
                ui.add_space(8.0);
                ui.horizontal(|ui| (look::button(ui, "Turn off the questions", false, 1.0).clicked(), look::button(ui, "Keep asking", true, 1.0).clicked())).inner
            });
            if answer.inner.0 {
                self.change_now(id, To::Free, ctx);
            }
            if answer.inner.0 || answer.inner.1 || answer.should_close() {
                self.changing = None;
            }
            return;
        }
        let Some(card) = self.card(id) else { return self.changing = None };
        let (many, busy, long) = (words(card), card.live.since.is_some(), talk_so_far(card, READS + 1).chars().count() > READS);
        let name = match &to {
            To::Ai(key) => self.ai(key).map(|ai| ai.name),
            To::Model(model) => card.live.models.iter().find(|other| other.id == *model).map(|other| other.name.clone()),
            To::Free => None,
        }.unwrap_or_else(|| "the other one".into());
        let answer = egui::Modal::new(Id::unique("change")).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.label(RichText::new(format!("Change to {name}?")).font(bold(16.0)).color(look.text));
            ui.label(RichText::new(format!("{name} doesn't know this chat yet. With your next message it has to read all of it, about {many} words. That uses more of your plan than usual.")).font(text(13.0)).color(look.dim));
            if matches!(to, To::Ai(_)) {
                let more = if long { "This chat is very long, so it gets the newest part. Pictures don't go along." } else { "It uses its own plan. Pictures don't go along." };
                ui.label(RichText::new(more).font(text(13.0)).color(look.dim));
            }
            if busy {
                ui.label(RichText::new("It changes when this answer is done.").font(text(13.0)).color(look.text));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| (look::button(ui, "Change", true, 1.0).clicked(), look::button(ui, "Stay here", false, 1.0).clicked())).inner
        });
        if answer.inner.0 {
            self.change_now(id, to, ctx);
        }
        if answer.inner.0 || answer.inner.1 || answer.should_close() {
            self.changing = None;
        }
    }

    /// After an answer: is this AI almost at its limit, and is there one with more room?
    pub fn look_for_room(&mut self, id: u64) {
        let Some(card) = self.card(id).filter(|card| card.kind == Kind::Chat && card.live.helps.is_none()) else { return };
        let key = card.ai.clone();
        if self.saved.no_offer || self.offer.is_some() {
            return;
        }
        let fullest = |key: &str| self.limits.iter().find(|(other, _)| other == key).and_then(|(_, usage)| usage.windows.iter().max_by(|a, b| a.used.total_cmp(&b.used)).cloned());
        let Some(full) = fullest(&key).filter(|window| window.used >= NEAR) else { return };
        // Once for each limit, until it starts again.
        let known = (key.clone(), full.name.clone(), full.resets.unwrap_or(0) / 3600);
        if self.offered.contains(&known) {
            return;
        }
        // The one with the most room. What nobody knows counts as half full.
        let room = |key: &str| fullest(key).map_or(50.0, |window| window.used);
        let Some((to, name)) = self.others.iter().filter(|(other, ..)| *other != key && room(other) < NEAR).min_by(|a, b| room(&a.0).total_cmp(&room(&b.0))).map(|(other, name, _)| (other.clone(), name.clone())) else { return };
        let mine = self.ai(&key).map_or(key, |ai| ai.name);
        self.offered.push(known);
        self.offer = Some(Offer { card: id, to, words: format!("{mine} has used {:.0}% of its limit ({}). {name} can go on with this chat.", full.used, full.name.to_lowercase()) });
    }

    /// The note in the corner. It stays until you answer.
    pub fn offer_note(&mut self, ctx: &egui::Context) {
        let Some(offer) = self.offer.clone() else { return };
        let (Some(chat), Some(name)) = (self.card(offer.card).map(|card| card.name.clone()), self.ai(&offer.to).map(|ai| ai.name)) else { return self.offer = None };
        let look = now();
        let up = if self.notice.is_some() { -140.0 } else { -56.0 };
        let (mut yes, mut no) = (false, false);
        egui::Area::new(Id::unique("offer")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-64.0, up)).show(ctx, |ui| {
            egui::Frame::new().fill(look.raised).stroke(Stroke::new(1.0, mix(look.line, look::YELLOW, 0.5))).corner_radius(12.0).inner_margin(14.0).show(ui, |ui| {
                ui.set_width(330.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(RichText::new(format!("{}: almost no room left", crate::ai::first_line(&chat, 26))).font(bold(13.5)).color(look.text));
                ui.label(RichText::new(&offer.words).font(text(12.5)).color(look.dim));
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    yes = look::button(ui, &format!("Go on with {name}"), true, 0.95).clicked();
                    no = look::button(ui, "Not now", false, 0.95).clicked();
                });
            });
        });
        if yes || no {
            self.offer = None;
        }
        if yes {
            self.change(offer.card, To::Ai(offer.to), ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Usage, Window};
    use eframe::egui::pos2;

    fn app(name: &str) -> (Velora, egui::Context, u64) {
        let path = crate::space::data_dir().join(name);
        let _ = std::fs::remove_file(&path);
        let ctx = egui::Context::default();
        let mut app = Velora::new(&ctx, path);
        app.others = vec![("claude".into(), "Claude".into(), crate::ai::CLAUDE), ("codex".into(), "Codex".into(), crate::ai::CODEX)];
        let id = app.add(Kind::Chat, "claude", pos2(0.0, 0.0));
        (app, ctx, id)
    }

    #[test]
    fn another_ai_in_the_middle_of_a_chat() {
        let (mut app, ctx, id) = app("change-test.json");
        app.change(id, To::Ai("codex".into()), &ctx);
        assert!(app.card(id).unwrap().ai == "codex" && app.changing.is_none(), "nothing was said: no question");
        app.change(id, To::Ai("claude".into()), &ctx);
        let card = app.card(id).unwrap();
        card.parts = vec![Part::You { text: "Make a snake".into(), images: Vec::new(), at: 0 }, Part::Said("It moves".into())];
        card.session = Some("old".into());
        app.change(id, To::Ai("codex".into()), &ctx);
        let (_, to) = app.changing.take().expect("it asks first");
        assert_eq!(app.card(id).unwrap().ai, "claude");
        app.card(id).unwrap().live.since = Some(std::time::Instant::now());
        app.change_now(id, to.clone(), &ctx);
        assert_eq!(app.card(id).unwrap().ai, "claude", "the answer ends first");
        assert_eq!(app.card(id).unwrap().live.next_ai.take().as_deref(), Some("codex"));
        app.card(id).unwrap().live.since = None;
        app.change_now(id, to, &ctx);
        let card = app.card(id).unwrap();
        assert_eq!((card.ai.as_str(), &card.session), ("codex", &None));
        let first = Velora::read_first(card).unwrap();
        assert!(first.contains("User: Make a snake") && first.contains("It moves"));
        assert!(talk_so_far(card, 5).chars().count() <= 5, "no more than there is room for");
    }

    #[test]
    fn another_ai_is_offered_once() {
        let (mut app, _, id) = app("offer-test.json");
        let usage = |used| Usage { windows: vec![Window { name: "Current session".into(), used, resets: Some(7200) }], ..Default::default() };
        app.limits = vec![("claude".into(), usage(60.0)), ("codex".into(), usage(20.0))];
        app.look_for_room(id);
        assert!(app.offer.is_none(), "there is room");
        app.limits[0].1 = usage(93.0);
        app.look_for_room(id);
        assert_eq!(app.offer.take().unwrap().to, "codex");
        app.look_for_room(id);
        assert!(app.offer.is_none(), "only once");
        app.offered.clear();
        app.limits[1].1 = usage(97.0);
        app.look_for_room(id);
        assert!(app.offer.is_none(), "nobody has room");
    }
}
