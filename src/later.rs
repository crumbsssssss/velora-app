//! Messages that go out later: at a time you pick, or when your limit resets.

use std::path::PathBuf;
use std::time::Duration;

use chrono::{Local, TimeZone};
use eframe::egui::{self, Align, Layout, RichText, Ui, Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::card::Act;
use crate::look::{self, Icon, Sign, bold, icon_button, menu_row, now, text};
use crate::space::{Card, Kind};
use crate::usage::Usage;

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Later {
    pub text: String,
    pub images: Vec<PathBuf>,
    pub at: i64,     // in seconds since 1970; 0: Velora was closed at that time, so it waits for you
    pub limit: bool, // it goes out when the limit resets
}

const FULL: f32 = 99.5;

/// When a limit starts again: the full ones first, else the one that resets next. A minute is added, to be sure.
pub fn reset(usage: &Usage, time: i64) -> Option<i64> {
    let coming = |window: &&crate::usage::Window| window.resets.is_some_and(|at| at > time);
    let full = usage.windows.iter().filter(coming).filter(|window| window.used >= FULL).filter_map(|window| window.resets).max();
    full.or_else(|| usage.windows.iter().filter(coming).filter_map(|window| window.resets).min()).map(|at| at + 60)
}

pub fn clock(at: i64) -> String {
    let Some(when) = Local.timestamp_opt(at, 0).single() else { return String::new() };
    let days = (when.date_naive() - Local::now().date_naive()).num_days();
    when.format(match days {
        0 => "%H:%M",
        1..=6 => "%a %H:%M",
        _ => "%d %b %H:%M",
    })
    .to_string()
}

/// The small clock next to Send.
pub fn button(ui: &mut Ui, usage: Option<&Usage>, k: f32, acts: &mut Vec<Act>) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.0 * k), egui::Sense::click());
    look::paint_button(ui, rect, &response, Icon::Clock, "Send later");
    let response = response.on_hover_text("Send later");
    egui::Popup::menu(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(236.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let time = chrono::Utc::now().timestamp();
        let mut row = |ui: &mut Ui, name: &str, at: i64, limit: bool| {
            if menu_row(ui, Sign::Icon(Icon::Clock), name, &clock(at), false).clicked() {
                acts.push(Act::Later(at, limit));
                ui.close();
            }
        };
        if let Some(at) = usage.and_then(|usage| reset(usage, time)) {
            row(ui, "When the limit resets", at, true);
        }
        for (name, minutes) in [("In 30 minutes", 30), ("In 1 hour", 60), ("In 3 hours", 180)] {
            row(ui, name, time + minutes * 60, false);
        }
        let morning = (Local::now() + chrono::Duration::days(1)).date_naive().and_hms_opt(9, 0, 0).and_then(|time| Local.from_local_datetime(&time).earliest());
        if let Some(at) = morning {
            row(ui, "Tomorrow morning", at.timestamp(), false);
        }
        // Your own time.
        let place = egui::Id::unique("later time");
        let (mut typed, mut wrong): (String, bool) = ui.data(|data| data.get_temp(place)).unwrap_or_default();
        ui.add_space(3.0);
        let field = ui.add(egui::TextEdit::singleline(&mut typed).id(place.with("box")).font(text(13.0)).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(9, 6)).hint_text("Your own: 45 min, 2h, 18:30"));
        wrong &= !field.changed();
        if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) && !typed.trim().is_empty() {
            match crate::widget::when(&typed) {
                Some(at) => {
                    acts.push(Act::Later(at, false));
                    typed.clear();
                    ui.close();
                }
                None => wrong = true,
            }
        }
        if wrong {
            ui.label(RichText::new("I can't read that time, or it is over.").font(text(11.5)).color(look::RED));
        }
        ui.data_mut(|data| data.insert_temp(place, (typed, wrong)));
        ui.add_space(3.0);
        ui.label(RichText::new("Velora has to be open at that time.").font(text(11.5)).color(now().faint));
    });
}

/// The messages that wait, above the box you type in.
pub fn rows(ui: &mut Ui, card: &Card, k: f32, acts: &mut Vec<Act>) {
    let look = now();
    for (at, later) in card.later.iter().enumerate().take(4) {
        ui.horizontal(|ui| {
            ui.add_space(6.0 * k);
            let (when, color) = if later.at == 0 { ("Missed".into(), look.text) } else { (clock(later.at), look::BLUE) };
            ui.label(RichText::new(when).font(bold(12.0 * k)).color(color)).on_hover_text(match (later.at, later.limit) {
                (0, _) => "Velora was closed at that time. Click Send now, or take it back",
                (_, true) => "Goes out when your limit resets",
                _ => "Goes out at this time",
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Close, 18.0 * k, "Don't send it").clicked() {
                    acts.push(Act::LaterOff(at));
                }
                let send = ui.add(egui::Label::new(RichText::new("Send now").font(bold(12.0 * k)).color(look.text)).selectable(false).sense(egui::Sense::click()));
                if send.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    acts.push(Act::LaterNow(at));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(if later.text.is_empty() { "A picture" } else { &later.text }).font(text(12.5 * k)).color(look.dim)).truncate()));
            });
        });
    }
    if card.later.len() > 4 {
        ui.allocate_ui(vec2(200.0, 16.0 * k), |ui| ui.label(RichText::new(format!("  and {} more", card.later.len() - 4)).font(text(12.0 * k)).color(look.faint)));
    }
}

/// While Velora was closed nothing goes out by itself afterwards: it could be days later.
pub fn missed(card: &mut Card, time: i64) {
    card.later.iter_mut().filter(|later| later.at < time).for_each(|later| later.at = 0);
}

impl Velora {
    pub fn later_act(&mut self, id: u64, act: Act, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        match act {
            Act::Later(at, limit) => {
                let words = std::mem::take(&mut card.text).trim().to_string();
                let images = std::mem::take(&mut card.live.images);
                if !words.is_empty() || !images.is_empty() {
                    card.later.push(Later { text: words, images, at, limit });
                    card.later.sort_by_key(|later| later.at);
                }
            }
            Act::AgainLater(at) => {
                let last = card.parts.iter().rev().find_map(|part| if let crate::space::Part::You { text, images, .. } = part { Some((text.clone(), images.clone())) } else { None });
                if let Some((text, images)) = last && !card.later.iter().any(|later| later.text == text) {
                    card.later.push(Later { text, images, at, limit: true });
                }
            }
            Act::LaterNow(which) if which < card.later.len() => {
                let later = card.later.remove(which);
                self.you_say(id, later.text, later.images, ctx);
            }
            Act::LaterOff(which) if which < card.later.len() => {
                let later = card.later.remove(which);
                // It isn't lost: it is back in the box, when that is empty.
                if card.text.trim().is_empty() {
                    (card.text, card.live.images) = (later.text, later.images);
                }
            }
            _ => return,
        }
        self.save();
    }

    /// Sends what is due.
    pub fn send_due(&mut self, time: i64, ctx: &egui::Context) {
        let mut due = Vec::new();
        let mut next: Option<i64> = None;
        for card in self.saved.canvases.iter_mut().flat_map(|canvas| &mut canvas.cards).filter(|card| card.kind == Kind::Chat && !card.later.is_empty()) {
            let usage = self.limits.iter().find(|(key, _)| *key == card.ai).map(|(_, usage)| usage);
            for later in card.later.iter_mut().filter(|later| later.limit && later.at > 0 && later.at <= time) {
                // Still full, by what is known now: it waits for the new time.
                let full = usage.is_some_and(|usage| usage.windows.iter().any(|window| window.used >= FULL && window.resets.is_some_and(|at| at > time)));
                if let Some(at) = usage.filter(|_| full).and_then(|usage| reset(usage, time)) {
                    later.at = at;
                }
            }
            let (go, stay): (Vec<Later>, Vec<Later>) = std::mem::take(&mut card.later).into_iter().partition(|later| later.at > 0 && later.at <= time);
            next = stay.iter().filter(|later| later.at > 0).map(|later| later.at).chain(next).min();
            card.later = stay;
            due.extend(go.into_iter().map(|later| (card.id, later)));
        }
        if let Some(next) = next {
            ctx.request_repaint_after(Duration::from_secs((next - time).clamp(1, 30) as u64));
        }
        let any = !due.is_empty();
        for (id, later) in due {
            self.you_say(id, later.text, later.images, ctx);
        }
        if any {
            self.save();
        }
    }
}

#[test]
fn messages_go_out_when_it_is_time() {
    use crate::usage::Window;
    let window = |used, resets| Window { name: String::new(), used, resets: Some(resets) };
    let usage = |windows| Usage { windows, ..Default::default() };
    assert_eq!(reset(&usage(vec![window(20.0, 500), window(40.0, 900)]), 100), Some(560), "the next one");
    assert_eq!(reset(&usage(vec![window(20.0, 500), window(100.0, 900)]), 100), Some(960), "the full one");
    assert_eq!(reset(&usage(vec![window(100.0, 50)]), 100), None);
    let path = crate::space::data_dir().join("later-test.json");
    let _ = std::fs::remove_file(&path);
    let ctx = egui::Context::default();
    let mut app = Velora::new(&ctx, path.clone());
    let id = app.add(Kind::Chat, "claude", Default::default());
    // (It looks busy, so what goes out waits in line and no real program starts.)
    app.card(id).unwrap().live.since = Some(std::time::Instant::now());
    for (words, at, limit) in [("late", 5000, false), ("soon", 1000, true)] {
        app.card(id).unwrap().text = words.into();
        app.later_act(id, Act::Later(at, limit), &ctx);
    }
    app.send_due(900, &ctx);
    let card = app.card(id).unwrap();
    assert_eq!((card.later.len(), card.live.queue.len(), card.text.as_str()), (2, 0, ""));
    // The limit is still full: it waits for the new time.
    app.limits = vec![("claude".into(), usage(vec![window(100.0, 2000)]))];
    app.send_due(1001, &ctx);
    assert_eq!(app.card(id).unwrap().later.iter().map(|later| later.at).max(), Some(5000));
    assert!(app.card(id).unwrap().live.queue.is_empty());
    app.send_due(2061, &ctx);
    assert_eq!(app.card(id).unwrap().live.queue.iter().map(|line| line.0.as_str()).collect::<Vec<_>>(), ["soon"]);
    // Taken back, it is in the box again. And after a time when Velora was closed, it waits for you.
    app.save();
    let again = Velora::new(&ctx, path);
    assert_eq!(again.saved.canvases[0].card(id).unwrap().later[0].at, 0);
    app.later_act(id, Act::LaterOff(0), &ctx);
    let card = app.card(id).unwrap();
    assert_eq!((card.text.as_str(), card.later.len()), ("late", 0));
}
