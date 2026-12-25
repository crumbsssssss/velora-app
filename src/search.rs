//! Ctrl+F: finds a word in every chat you have, and goes to the message where it stands.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Id, Layout, Rect, RichText, Sense, Ui, pos2, text::LayoutJob, vec2};

use crate::app::Velora;
use crate::look::{self, Icon, bold, icon_button, mix, now, text};
use crate::space::{Card, Kind, Part};

const MOST: usize = 60;

/// One place where the words stand.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub canvas: u64,
    pub card: u64,
    pub part: Option<usize>, // None: in the name, or in what stands on the card
    chat: String,
    place: String, // the canvas it is on; empty: it fills the window
    who: String,
    line: [String; 3], // before, the words, after
    color: Color32,
    when: i64,
}

#[derive(Default)]
pub struct Search {
    pub words: String,
    asked: String,
    pub hits: Vec<Hit>,
    more: bool,
    at: usize, // the row the arrow keys are on
}

/// Where a chat has to scroll to, until when, and how long that message glows.
#[derive(Clone, Copy)]
pub struct Seek {
    pub part: usize,
    pub since: Instant,
    pub top: Option<f32>, // where it stands in the chat, known once it was drawn
}

impl Seek {
    pub fn moves(&self) -> bool {
        self.since.elapsed() < Duration::from_millis(900)
    }

    pub fn glow(&self) -> f32 {
        (1.0 - (self.since.elapsed().as_secs_f32() - 1.0).max(0.0) / 1.2).clamp(0.0, 1.0)
    }
}

/// The words with a bit of what is around them, in one line.
fn around(all: &str, find: &str) -> Option<[String; 3]> {
    // (Counted in letters: some get longer when they are made small.)
    let small: Vec<char> = all.chars().map(|sign| sign.to_lowercase().next().unwrap_or(sign)).collect();
    let find: Vec<char> = find.chars().map(|sign| sign.to_lowercase().next().unwrap_or(sign)).collect();
    let at = small.windows(find.len().max(1)).position(|part| part == find)?;
    let own: Vec<char> = all.chars().map(|sign| if sign.is_control() { ' ' } else { sign }).collect();
    let (from, end) = (at.saturating_sub(34), at + find.len());
    let cut = |part: &[char]| part.iter().collect::<String>();
    let before = format!("{}{}", if from > 0 { "…" } else { "" }, cut(&own[from..at]).trim_start());
    Some([before, cut(&own[at..end]), cut(&own[end..(end + 90).min(own.len())])])
}

/// Where the words stand in one card, the newest first.
fn in_card(card: &Card, find: &str) -> Vec<(Option<usize>, String, [String; 3], i64)> {
    let mut hits = Vec::new();
    let mut when = 0;
    for (at, part) in card.parts.iter().enumerate() {
        let (who, words) = match part {
            Part::You { text, at, .. } => {
                when = *at;
                ("You", text)
            }
            Part::Said(said) => ("", said),
            Part::Letter { from, text, .. } => (from.as_str(), text),
            Part::Done { at, .. } => {
                when = *at;
                continue;
            }
            _ => continue,
        };
        hits.extend(around(words, find).map(|line| (Some(at), if who.is_empty() { card.name.clone() } else { who.into() }, line, when)));
    }
    hits.reverse();
    if let Some(line) = around(&card.name, find) {
        hits.insert(0, (None, "Name".into(), line, when));
    }
    // (What a widget keeps for itself isn't text to read, except for a list.)
    if (card.kind != Kind::Widget || card.ai == "list") && let Some(line) = around(&card.text, find) {
        hits.push((None, if card.kind == Kind::Chat { "Not sent yet" } else { "On the card" }.into(), line, when));
    }
    hits
}

impl Velora {
    pub fn open_search(&mut self, words: String) {
        self.finder = Some(Search { words, ..Default::default() });
    }

    pub fn find_all(&self, find: &str) -> Vec<Hit> {
        let mut all = Vec::new();
        for canvas in &self.saved.canvases {
            for card in canvas.cards.iter().filter(|card| card.kind != Kind::Agent) {
                let place = if canvas.solo { String::new() } else { canvas.name.clone() };
                all.extend(in_card(card, find).into_iter().map(|(part, who, line, when)| Hit { canvas: canvas.id, card: card.id, part, chat: card.name.clone(), place: place.clone(), who, line, color: self.color(card), when }));
            }
        }
        // Names first, then the newest messages.
        all.sort_by_key(|hit| (hit.part.is_some(), std::cmp::Reverse(hit.when)));
        all
    }

    /// Goes to the chat, and to the message in it.
    pub fn go_to_hit(&mut self, hit: &Hit) {
        self.go_to_news(hit.card);
        if let (Some(part), Some(card)) = (hit.part, self.card(hit.card)) {
            card.live.seek = Some(Seek { part, since: Instant::now(), top: None });
        }
    }

    pub fn search_window(&mut self, ctx: &egui::Context, view: Rect) {
        let Some(mut open) = self.finder.take() else { return };
        let look = now();
        let find = open.words.trim().to_string();
        if find != open.asked {
            open.hits = if find.chars().count() < 2 { Vec::new() } else { self.find_all(&find) };
            open.more = open.hits.len() > MOST;
            open.hits.truncate(MOST);
            (open.asked, open.at) = (find.clone(), 0);
        }
        let (down, up, enter, esc) = ctx.input_mut(|input| {
            let mut key = |key| input.consume_key(egui::Modifiers::NONE, key);
            (key(egui::Key::ArrowDown), key(egui::Key::ArrowUp), key(egui::Key::Enter), key(egui::Key::Escape))
        });
        if down {
            open.at = (open.at + 1).min(open.hits.len().saturating_sub(1));
        }
        if up {
            open.at = open.at.saturating_sub(1);
        }
        let mut pick = enter.then_some(open.at);
        let mut close = esc;
        let wide = 620.0_f32.min(view.width() - 40.0);
        let area = egui::Area::new(Id::unique("search all")).order(egui::Order::Foreground).constrain_to(view).fixed_pos(pos2(view.center().x - wide / 2.0, view.top() + 60.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(12.0).corner_radius(14.0).show(ui, |ui| {
                ui.set_width(wide - 24.0);
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                ui.horizontal(|ui| {
                    let (sign, _) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::hover());
                    look::icon(ui.painter(), sign.center(), 16.0, Icon::Search, look.dim);
                    let field = ui.add(egui::TextEdit::singleline(&mut open.words).id(Id::unique("search all words")).frame(egui::Frame::NONE).font(text(16.0)).desired_width(ui.available_width() - 34.0).hint_text(RichText::new("Search all chats").color(look.faint)));
                    if !field.has_focus() {
                        field.request_focus();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| close |= icon_button(ui, Icon::Close, 24.0, "Close").clicked());
                });
                let note = |ui: &mut Ui, words: &str| _ = ui.label(RichText::new(words).font(text(12.5)).color(look.dim));
                if open.hits.is_empty() {
                    note(ui, if find.chars().count() < 2 { "Type a word. Velora looks in every message of every chat." } else { "Nothing found" });
                    return;
                }
                ui.separator();
                // (As high as its rows: by itself it would stay as small as the last, shorter list.)
                let high = (open.hits.len() as f32 * 52.0 + if open.more { 24.0 } else { 0.0 }).min((view.height() - 210.0).max(120.0));
                egui::ScrollArea::vertical().max_height(high).min_scrolled_height(high).show(ui, |ui| {
                    for (at, hit) in open.hits.iter().enumerate() {
                        let row = hit_row(ui, hit, at == open.at);
                        if at == open.at && (down || up) {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() {
                            pick = Some(at);
                        }
                    }
                    if open.more {
                        note(ui, "There is more. Type a longer word to find it.");
                    }
                });
            });
        });
        let away = ctx.input(|input| input.pointer.any_pressed() && !area.response.rect.contains(input.pointer.interact_pos().unwrap_or_default()));
        if let Some(hit) = pick.and_then(|at| open.hits.get(at)) {
            return self.go_to_hit(&hit.clone());
        }
        if !close && !away {
            self.finder = Some(open);
        }
    }
}

fn hit_row(ui: &mut Ui, hit: &Hit, on: bool) -> egui::Response {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{}: {}{}{}", hit.chat, hit.line[0], hit.line[1], hit.line[2])));
    let warm = look::warm(ui, &response).max(if on { 0.8 } else { 0.0 });
    ui.painter().rect_filled(rect, 9.0, mix(look.raised, look.text, 0.08 * warm));
    ui.painter().circle_filled(rect.min + vec2(14.0, 16.0), 4.0, hit.color);
    let (left, wide) = (rect.left() + 26.0, rect.width() - 36.0);
    let ago = if hit.when > 0 { crate::shell::ago(chrono::Utc::now().timestamp() - hit.when) } else { String::new() };
    let ago = ui.painter().layout_no_wrap(ago, text(11.5), look.faint);
    let mut head = LayoutJob::default();
    head.append(&hit.chat, 0.0, egui::TextFormat::simple(bold(13.0), look.text));
    if !hit.place.is_empty() {
        head.append(&format!("on {}", hit.place), 7.0, egui::TextFormat::simple(text(12.0), look.faint));
    }
    head.wrap = egui::text::TextWrapping::truncate_at_width(wide - ago.size().x - 10.0);
    let mut line = LayoutJob::default();
    let dim = egui::TextFormat::simple(text(12.5), look.dim);
    if hit.who != hit.chat {
        line.append(&format!("{}: ", hit.who), 0.0, egui::TextFormat::simple(text(12.5), look.faint));
    }
    line.append(&hit.line[0], 0.0, dim.clone());
    line.append(&hit.line[1], 0.0, egui::TextFormat { background: look.text.gamma_multiply(0.2), ..egui::TextFormat::simple(bold(12.5), look.text) });
    line.append(&hit.line[2], 0.0, dim);
    line.wrap = egui::text::TextWrapping::truncate_at_width(wide);
    let (head, line) = (ui.painter().layout_job(head), ui.painter().layout_job(line));
    ui.painter().galley(pos2(left, rect.top() + 7.0), head, look.text);
    ui.painter().galley(pos2(left, rect.top() + 26.0), line, look.text);
    ui.painter().galley(pos2(rect.right() - 10.0 - ago.size().x, rect.top() + 9.0), ago, look.faint);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[test]
fn finds_words_in_every_chat() {
    let [before, words, after] = around("Größe: ÄPFEL und\nBirnen", "äpfel").unwrap();
    assert_eq!((before.as_str(), words.as_str(), after.as_str()), ("Größe: ", "ÄPFEL", " und Birnen"));
    assert!(around("Apple", "pear").is_none() && around("", "a").is_none());
    let path = crate::space::data_dir().join("search-test.json");
    let _ = std::fs::remove_file(&path);
    let ctx = egui::Context::default();
    let mut app = Velora::new(&ctx, path);
    let one = app.add(Kind::Chat, "claude", Default::default());
    app.card(one).unwrap().parts = vec![Part::You { text: "Paint the Snake green".into(), images: Vec::new(), at: 50 }, Part::Said("Your snake is green now".into())];
    app.new_chat("codex", None, &ctx);
    let two = app.canvas().cards[0].id;
    app.card(two).unwrap().parts = vec![Part::You { text: "a snake with a hat".into(), images: Vec::new(), at: 90 }];
    let hits = app.find_all("SNAKE");
    assert_eq!(hits.iter().map(|hit| (hit.card, hit.part)).collect::<Vec<_>>(), [(two, Some(0)), (one, Some(1)), (one, Some(0))]);
    app.go_to_hit(&hits[1]);
    assert_eq!((app.picked, app.card(one).unwrap().live.seek.map(|seek| seek.part)), (Some(one), Some(1)));
}
