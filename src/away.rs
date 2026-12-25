//! While you were away: one card that says what every AI did, when you come back after a few minutes.

use eframe::egui::{self, Color32, CursorIcon, Id, Layout, RichText, Sense, Ui, pos2, vec2};

use crate::app::Velora;
use crate::look::{self, Icon, RED, bold, icon_button, mix, now, text};
use crate::space::{Card, Kind, Part};

const LONG: i64 = 5 * 60; // seconds; a shorter break needs no summary

/// What one chat did.
#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub card: u64,
    pub name: String,
    pub ai: String,
    pub what: What,
    pub words: String,
}

/// In the order they are shown.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum What {
    Needs,
    Stopped,
    Works,
    Done,
}

#[derive(Default)]
pub struct Away {
    last: i64, // when you last did something in Velora
    pub open: Option<(i64, Vec<Row>)>, // how long you were gone, and what happened
}

fn row(card: &Card, since: i64) -> Option<Row> {
    let new = |what, words: String| Some(Row { card: card.id, name: card.name.clone(), ai: card.ai.clone(), what, words });
    if let Some(approval) = card.live.approvals.front() {
        return new(What::Needs, format!("Wants a yes: {}", crate::approve::title(approval).0));
    }
    if !card.live.questions.is_empty() {
        return new(What::Needs, "Has a question for you".into());
    }
    let answers: Vec<usize> = card.parts.iter().filter_map(|part| if let Part::Done { at, files, .. } = part { (*at >= since).then_some(*files) } else { None }).collect();
    if card.live.since.is_some() {
        return new(What::Works, if card.live.doing.is_empty() { "Is still working".into() } else { format!("Still working: {}", card.live.doing) });
    }
    if answers.is_empty() {
        return None;
    }
    if let Some(Part::Error(why)) = card.parts.iter().rev().find(|part| !matches!(part, Part::Done { .. })) {
        return new(What::Stopped, crate::ai::first_line(why, 160));
    }
    let said = card.parts.iter().rev().find_map(|part| if let Part::Said(said) = part { Some(said.as_str()) } else { None }).unwrap_or("Has answered");
    let said = said.lines().map(|line| line.trim_matches(['#', '*', ' ', '-'])).find(|line| !line.is_empty()).unwrap_or("Has answered");
    let files = match answers.iter().sum::<usize>() {
        0 => String::new(),
        1 => " (1 file changed)".into(),
        many => format!(" ({many} files changed)"),
    };
    new(What::Done, format!("{}{files}", crate::ai::first_line(&said.replace(['*', '`'], ""), 130)))
}

fn long(seconds: i64) -> String {
    match seconds / 60 {
        minutes @ 0..60 => format!("{minutes} minutes"),
        minutes if minutes < 120 => "an hour".into(),
        minutes if minutes < 48 * 60 => format!("{} hours", minutes / 60),
        minutes => format!("{} days", minutes / 60 / 24),
    }
}

impl Velora {
    /// Runs all the time. `active`: you are doing something in Velora right now.
    pub fn watch_away(&mut self, time: i64, active: bool) {
        if !active {
            // (It counts from the start, not from 1970.)
            if self.away.last == 0 {
                self.away.last = time;
            }
            return;
        }
        let last = std::mem::replace(&mut self.away.last, time);
        if last == 0 || time - last < LONG {
            return;
        }
        let mut rows: Vec<Row> = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).filter(|card| card.kind == Kind::Chat).filter_map(|card| row(card, last)).collect();
        rows.sort_by(|a, b| a.what.partial_cmp(&b.what).unwrap());
        if !rows.is_empty() {
            self.away.open = Some((time - last, rows));
        }
    }

    pub fn away_card(&mut self, ctx: &egui::Context, view: egui::Rect) {
        let Some((gone, rows)) = self.away.open.clone() else { return };
        let look = now();
        let wide = 480.0_f32.min(view.width() - 40.0);
        let (mut close, mut go) = (false, None);
        egui::Area::new(Id::unique("away")).order(egui::Order::Foreground).fixed_pos(pos2(view.center().x - wide / 2.0, view.top() + 84.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(16.0).corner_radius(14.0).show(ui, |ui| {
                ui.set_width(wide - 32.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("While you were away").font(bold(16.0)).color(look.text));
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| close = icon_button(ui, Icon::Close, 24.0, "Close").clicked());
                });
                let count = |what| rows.iter().filter(|row| row.what == what).count();
                let mut parts = vec![format!("You were gone for {}", long(gone))];
                for (what, one, many) in [(What::Done, "1 chat is done", "chats are done"), (What::Needs, "1 needs you", "need you")] {
                    match count(what) {
                        0 => {}
                        1 => parts.push(one.into()),
                        n => parts.push(format!("{n} {many}")),
                    }
                }
                ui.label(RichText::new(parts.join("  ·  ")).font(text(12.5)).color(look.dim));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height((view.height() - 230.0).clamp(120.0, 380.0)).show(ui, |ui| {
                    for row in &rows {
                        if show_row(ui, row) {
                            go = Some(row.card);
                        }
                    }
                });
            });
        });
        if let Some(id) = go {
            self.go_to_news(id);
        }
        if close || go.is_some() || ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.away.open = None;
        }
    }
}

fn sign(what: What) -> (&'static str, Color32) {
    match what {
        What::Needs => ("Needs you", now().text),
        What::Stopped => ("Stopped", RED),
        What::Works => ("Working", now().dim),
        What::Done => ("Done", now().dim),
    }
}

fn show_row(ui: &mut Ui, row: &Row) -> bool {
    let look = now();
    let (word, color) = sign(row.what);
    let room = ui.available_width();
    let words = ui.painter().layout(row.words.clone(), text(13.0), look.dim, room - 36.0);
    let (rect, response) = ui.allocate_exact_size(vec2(room, words.size().y + 34.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {word}. {}", row.name, row.words)));
    let warm = look::warm(ui, &response);
    ui.painter().rect_filled(rect, 9.0, mix(look.raised, look.text, 0.06).gamma_multiply(warm));
    look::ai_mark(ui.painter(), rect.min + vec2(14.0, 16.0), 14.0, &row.ai);
    let state = ui.painter().layout_no_wrap(word.into(), text(12.0), color);
    let name = ui.painter().layout_job(crate::card::cut_job(&row.name, bold(13.5), look.text, room - state.size().x - 48.0));
    ui.painter().galley(rect.min + vec2(29.0, 7.0), name, look.text);
    ui.painter().galley(pos2(rect.right() - state.size().x - 10.0, rect.top() + 8.0), state, color);
    ui.painter().galley(rect.min + vec2(29.0, 27.0), words, look.dim);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

#[test]
fn it_tells_what_happened_after_a_break() {
    let path = crate::space::data_dir().join("away-test.json");
    let _ = std::fs::remove_file(&path);
    let mut app = Velora::new(&egui::Context::default(), path);
    let [done, old, busy, bad] = [0.0, 600.0, 1200.0, 1800.0].map(|x| app.add(Kind::Chat, "claude", pos2(x, 0.0)));
    app.watch_away(1000, true);
    app.card(old).unwrap().parts = vec![Part::Said("Long ago".into()), Part::Done { seconds: 1, at: 900, files: 0 }];
    app.card(done).unwrap().parts = vec![Part::Said("## The snake moves\nand more".into()), Part::Done { seconds: 5, at: 1100, files: 2 }];
    app.card(busy).unwrap().live.since = Some(std::time::Instant::now());
    app.card(bad).unwrap().parts = vec![Part::Error("Your limit is reached".into()), Part::Done { seconds: 5, at: 1100, files: 0 }];
    app.watch_away(1000 + LONG - 1, false);
    assert!(app.away.open.is_none(), "you are not back yet");
    app.watch_away(1000 + LONG, true);
    let (gone, rows) = app.away.open.take().unwrap();
    assert_eq!((gone, rows.iter().map(|row| (row.card, row.what)).collect::<Vec<_>>()), (LONG, vec![(bad, What::Stopped), (busy, What::Works), (done, What::Done)]));
    assert_eq!(rows[2].words, "The snake moves (2 files changed)");
    app.watch_away(1000 + LONG + 60, true);
    assert!(app.away.open.is_none(), "a short break needs no card");
    assert_eq!([long(300), long(4000), long(9000), long(200_000)], ["5 minutes", "an hour", "2 hours", "2 days"]);
}
