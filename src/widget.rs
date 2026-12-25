//! Small helpers on the canvas that need no AI: a clock, a list to tick off, a countdown, your usage.

use chrono::{Local, NaiveDateTime, TimeZone};
use eframe::egui::{self, Align, Id, Layout, RichText, Sense, TextEdit, Ui, Vec2, vec2};

use crate::look::{self, Icon, icon_button, mix, now, text, title};
use crate::space::Card;

/// What there is: how it is saved, its name, and its size.
pub const WIDGETS: [(&str, &str, (f32, f32)); 15] = [
    ("clock", "Clock", (240.0, 150.0)),
    ("list", "To-do list", (280.0, 300.0)),
    ("countdown", "Countdown", (270.0, 190.0)),
    ("usage", "Usage", (320.0, 128.0)),
    ("work", "Who's working", (300.0, 260.0)),
    ("focus", "Focus timer", (290.0, 228.0)),
    ("calendar", "Calendar", (300.0, 390.0)),
    ("buttons", "Quick buttons", (300.0, 250.0)),
    ("git", "Git", (320.0, 250.0)),
    ("github", "GitHub", (290.0, 162.0)),
    ("music", "Music", (310.0, 158.0)),
    ("weather", "Weather", (290.0, 158.0)),
    ("pc", "PC stats", (280.0, 170.0)),
    ("gif", "GIF", (300.0, 280.0)),
    ("pet", "Pet V", (200.0, 220.0)),
];

/// Its own small picture, which moves when the mouse comes.
pub fn sign(key: &str) -> Icon {
    match key {
        "clock" => Icon::Clock,
        "list" => Icon::Tasks,
        "countdown" => Icon::Sand,
        "usage" => Icon::Chart,
        "work" => Icon::Who,
        "focus" => Icon::Timer,
        "calendar" => Icon::Calendar,
        "buttons" => Icon::Bolt,
        "git" => Icon::Git,
        "github" => Icon::Star,
        "music" => Icon::Music,
        "weather" => Icon::Sun,
        "pc" => Icon::Pulse,
        "gif" => Icon::Film,
        "pet" => Icon::Pet,
        crate::media::KEY => Icon::Image,
        crate::preview::KEY => Icon::Play,
        _ => Icon::Squares,
    }
}

/// A category in a menu: its rows open at the side. Tells you where they are, so a click there doesn't close the menu.
pub fn category(ui: &mut Ui, what: Icon, name: &str, rows: impl FnOnce(&mut Ui)) -> Option<egui::Rect> {
    let row = look::row_with(ui, look::Sign::Icon(what), name, "", false, Some(Icon::Right));
    let open = egui::containers::menu::SubMenu::new().show(ui, &row, |ui| {
        ui.set_width(200.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let high = (ui.ctx().content_rect().height() - 60.0).clamp(120.0, 520.0);
        ui.set_max_height(high);
        egui::ScrollArea::vertical().max_height(high).min_scrolled_height(high).show(ui, rows);
    });
    open.map(|open| open.response.rect)
}

/// The widgets as rows. Gives you the one you clicked.
pub fn rows(ui: &mut Ui) -> Option<&'static str> {
    let mut picked = None;
    for (key, name, _) in &WIDGETS {
        if look::menu_row(ui, look::Sign::Icon(sign(key)), name, "", false).clicked() {
            picked = Some(*key);
            ui.close();
        }
    }
    picked
}

pub fn show(ui: &mut Ui, card: &mut Card, usage: &[(String, crate::usage::Usage)], k: f32) {
    match card.ai.as_str() {
        crate::live::KEY => crate::live::show(ui, card, k),
        crate::free::KEY => crate::free::show(ui, card, k),
        crate::preview::KEY => crate::preview::show(ui, card, k),
        crate::media::KEY => crate::media::show(ui, card, k),
        "clock" => clock(ui, k),
        "list" => list(ui, card, k),
        "countdown" => countdown(ui, card, k),
        "usage" => {
            // As small as what is in it.
            (card.w, card.h) = (card.w.max(300.0), 128.0);
            limits(ui, usage, k);
        }
        _ => crate::more::show(ui, card, k),
    }
}

/// How high one is at the left side and on the start page.
fn high(card: &Card) -> f32 {
    26.0 + match card.ai.as_str() {
        "clock" => 96.0,
        "list" => 150.0,
        "countdown" => 118.0,
        "work" | "buttons" | "git" => 150.0,
        "focus" => 158.0,
        "calendar" => 280.0,
        "github" | "weather" | "music" | "pc" => 100.0,
        "gif" | "pet" => 150.0,
        _ => 74.0,
    }
}

impl crate::app::Velora {
    fn places(&mut self, start: bool) -> &mut Vec<Card> {
        if start { &mut self.saved.start_widgets } else { &mut self.saved.side_widgets }
    }

    /// How much room the widgets at the left side want.
    pub fn side_high(&self) -> f32 {
        self.saved.side_widgets.iter().map(|card| high(card) + 8.0).sum()
    }

    pub fn add_widget(&mut self, key: &str, start: bool) {
        let name = WIDGETS.iter().find(|widget| widget.0 == key).map_or("Widget", |widget| widget.1);
        let card = Card { id: self.number(), kind: crate::space::Kind::Widget, name: name.into(), ai: key.into(), ..Default::default() };
        self.places(start).push(card);
        self.save();
    }

    /// The rows of a menu to add one.
    pub fn widget_rows(&mut self, ui: &mut Ui, start: bool) {
        let mut picked = None;
        if start {
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| picked = rows(ui));
        } else {
            category(ui, Icon::Widgets, "Widgets", |ui| picked = rows(ui));
        }
        if let Some(key) = picked {
            self.add_widget(key, start);
        }
    }

    /// The widgets that are not on a canvas, one under the other.
    pub fn widgets(&mut self, ui: &mut Ui, start: bool) {
        let mut cards = std::mem::take(self.places(start));
        let usage = &self.limits;
        let mut gone = None;
        ui.spacing_mut().item_spacing.y = 8.0;
        for card in &mut cards {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high(card)), Sense::hover());
            ui.painter().rect(rect, 10.0, now().card, egui::Stroke::new(1.0, now().line), egui::StrokeKind::Inside);
            let inner = rect.shrink2(vec2(11.0, 8.0));
            let mut inside = ui.new_child(egui::UiBuilder::new().id_salt(("widget", card.id)).max_rect(inner).layout(Layout::top_down(Align::Min)));
            let ui = &mut inside;
            ui.set_clip_rect(ui.clip_rect().intersect(rect));
            ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
            ui.horizontal(|ui| {
                ui.set_height(18.0);
                ui.label(RichText::new(&card.name).font(look::bold(12.0)).color(now().dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.rect_contains_pointer(rect) && icon_button(ui, Icon::Close, 18.0, "Remove this widget").clicked() {
                        gone = Some(card.id);
                    }
                });
            });
            show(ui, card, usage, 0.82);
        }
        cards.retain(|card| Some(card.id) != gone);
        *self.places(start) = cards;
    }
}

fn clock(ui: &mut Ui, k: f32) {
    let time = Local::now();
    ui.vertical_centered(|ui| {
        ui.add_space(4.0 * k);
        ui.label(RichText::new(time.format("%H:%M").to_string()).font(title(50.0 * k)).color(now().text));
        ui.label(RichText::new(time.format("%A, %-d %B").to_string()).font(text(13.0 * k)).color(now().dim));
    });
    ui.ctx().request_repaint_after_secs(1.0);
}

/// Each line of the card's text is one thing to do; "x " in front of it: done.
fn list(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let mut lines: Vec<String> = card.text.lines().map(String::from).collect();
    let mut gone = None;
    let area = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ui.available_height() - 38.0 * k).max(20.0));
    crate::card::scroll(ui, card.live.wheel, k, "to do", area, |ui| {
        for (at, line) in lines.iter_mut().enumerate() {
            let Some((mark, words)) = line.split_at_checked(2).map(|(mark, words)| (mark == "x ", words.to_string())) else { continue };
            ui.horizontal(|ui| {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(18.0 * k), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, mark, &words));
                let box_ = rect.shrink(1.5 * k);
                ui.painter().rect(box_, 4.0 * k, if mark { look.text } else { look.raised }, egui::Stroke::new(k, if mark { look.text } else { look.faint }), egui::StrokeKind::Inside);
                if mark {
                    look::icon(ui.painter(), box_.center(), 11.0 * k, Icon::Check, look.back);
                }
                let room = vec2((ui.available_width() - 30.0 * k).max(10.0), 20.0 * k);
                let shown = RichText::new(&words).font(text(13.5 * k)).color(if mark { look.faint } else { look.text });
                ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_size(room);
                    ui.add(egui::Label::new(if mark { shown.strikethrough() } else { shown }).truncate());
                });
                if icon_button(ui, Icon::Close, 18.0 * k, "Take it off the list").clicked() {
                    gone = Some(at);
                }
                if response.clicked() {
                    *line = format!("{}{words}", if mark { "- " } else { "x " });
                }
            });
        }
    });
    if let Some(at) = gone {
        lines.remove(at);
    }
    if let Some(new) = field(ui, card.id, "Add something, then Enter", k) {
        lines.push(format!("- {new}"));
    }
    card.text = lines.join("\n");
}

/// One line to type in. Gives you the words after Enter.
pub fn field(ui: &mut Ui, card: u64, hint: &str, k: f32) -> Option<String> {
    let id = Id::unique(("widget field", card));
    let mut typed: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let margin = egui::Margin::symmetric((9.0 * k) as i8, (6.0 * k) as i8);
    let response = ui.add(TextEdit::singleline(&mut typed).id(id.with("box")).font(text(13.0 * k)).desired_width(f32::INFINITY).margin(margin).hint_text(RichText::new(hint).font(text(13.0 * k)).color(now().faint)));
    let done = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) && !typed.trim().is_empty();
    let words = done.then(|| typed.trim().to_string());
    if done {
        typed.clear();
        response.request_focus();
    }
    ui.data_mut(|data| data.insert_temp(id, typed));
    words
}

/// How long, in seconds: "25" are minutes, "90 s", "1h 30m", "2 days", "1:30:00".
pub fn length(words: &str) -> Option<i64> {
    let words = words.trim().to_lowercase();
    let parts: Vec<&str> = words.split(':').collect();
    if let [hours, minutes, seconds] = parts[..] {
        let [hours, minutes, seconds] = [hours, minutes, seconds].map(|part| part.parse::<i64>().ok().filter(|part| (0..100).contains(part)));
        return Some(hours? * 3600 + minutes? * 60 + seconds?).filter(|all| *all > 0);
    }
    let (mut all, mut rest) = (0.0, words.trim_start_matches("in ").trim());
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let number: f64 = rest[..end].parse().ok()?;
        rest = rest[end..].trim_start();
        let end = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());
        all += number * match &rest[..end] {
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            "" | "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
            "d" | "day" | "days" => 86400.0,
            "w" | "week" | "weeks" => 604_800.0,
            _ => return None,
        };
        rest = rest[end..].trim_start_matches([' ', ',']);
        rest = rest.strip_prefix("and ").unwrap_or(rest);
    }
    (1.0..=315_360_000.0).contains(&all).then_some(all as i64)
}

/// When it is over, in seconds since 1970: after a time like "45 min", at "18:30", or on a day.
pub fn when(words: &str) -> Option<i64> {
    let time = Local::now();
    length(words).map(|long| time.timestamp() + long).or_else(|| moment(words, time.naive_local()).and_then(|when| Local.from_local_datetime(&when).earliest()).map(|when| when.timestamp()))
}

fn long_words(seconds: i64) -> String {
    let parts = [(seconds / 86400, "d"), (seconds / 3600 % 24, "h"), (seconds / 60 % 60, "min"), (seconds % 60, "s")];
    parts.iter().filter(|(much, _)| *much > 0).take(2).map(|(much, unit)| format!("{much} {unit}")).collect::<Vec<_>>().join(" ")
}

/// "18:30" is the next time the clock says that; "2027-01-01" and "2027-01-01 18:30" are that day.
pub fn moment(words: &str, from: NaiveDateTime) -> Option<NaiveDateTime> {
    let words = words.trim();
    if let Ok(time) = chrono::NaiveTime::parse_from_str(words, "%H:%M") {
        let today = from.date().and_time(time);
        return Some(if today > from { today } else { today + chrono::Duration::days(1) });
    }
    NaiveDateTime::parse_from_str(words, "%Y-%m-%d %H:%M").ok().or_else(|| chrono::NaiveDate::parse_from_str(words, "%Y-%m-%d").ok().and_then(|day| day.and_hms_opt(0, 0, 0))).filter(|when| *when > from)
}

fn countdown(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let time = Local::now();
    let wrong = Id::unique(("wrong time", card.id));
    let Ok(end) = card.text.parse::<i64>() else {
        ui.label(RichText::new("How long?").font(text(13.0 * k)).color(look.dim));
        ui.horizontal(|ui| {
            // The last ones of your own come first.
            let own: Vec<i64> = card.task.split(',').filter_map(|long| long.parse().ok()).collect();
            for long in own.iter().copied().chain([300, 1500, 3600].into_iter().filter(|long| !own.contains(long))).take(3) {
                if look::button(ui, &long_words(long), false, 0.95 * k).clicked() {
                    card.text = (time.timestamp() + long).to_string();
                }
            }
        });
        if let Some(typed) = field(ui, card.id, "Your own: 10 min, 1h 30m, 18:30", k) {
            let end = when(&typed);
            ui.data_mut(|data| data.insert_temp(wrong, end.is_none()));
            if let Some(end) = end {
                card.text = end.to_string();
                if let Some(long) = length(&typed) {
                    let old: Vec<String> = card.task.split(',').filter(|old| !old.is_empty() && *old != long.to_string()).take(1).map(String::from).collect();
                    card.task = [vec![long.to_string()], old].concat().join(",");
                }
            }
        }
        if ui.data(|data| data.get_temp(wrong)).unwrap_or(false) {
            ui.label(RichText::new("I can't read that time, or it is over.").font(text(12.0 * k)).color(look::RED));
        }
        return;
    };
    let left = end - time.timestamp();
    ui.vertical_centered(|ui| {
        let words = match left {
            ..=0 => "Time's up!".into(),
            86400.. => format!("{}d {:02}:{:02}:{:02}", left / 86400, left / 3600 % 24, left / 60 % 60, left % 60),
            3600.. => format!("{}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60),
            _ => format!("{:02}:{:02}", left / 60, left % 60),
        };
        let size = if left >= 86400 || left <= 0 { 31.0 } else { 44.0 };
        ui.label(RichText::new(words).font(title(size * k)).color(if left <= 0 { look.text } else { look.text }));
        if let Some(when) = Local.timestamp_opt(end, 0).single() {
            ui.label(RichText::new(when.format("%-d %B, %H:%M").to_string()).font(text(12.5 * k)).color(look.dim));
        }
        ui.add_space(4.0 * k);
        if look::button(ui, "New countdown", false, 0.95 * k).clicked() {
            card.text.clear();
        }
    });
    if left > 0 {
        ui.ctx().request_repaint_after_secs(1.0);
    }
}

fn limits(ui: &mut Ui, all: &[(String, crate::usage::Usage)], k: f32) {
    let look = now();
    let mut some: Vec<_> = all.iter().filter(|(_, usage)| !usage.windows.is_empty()).collect();
    some.sort_by_key(|(key, _)| key != "claude");
    some.truncate(2);
    if some.is_empty() {
        ui.label(RichText::new("Your usage shows up here.").font(text(12.5 * k)).color(look.faint));
        return;
    }
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0 * k), Sense::hover());
    let gap = 24.0 * k;
    let wide = (room.width() - gap * (some.len() - 1) as f32) / some.len() as f32;
    let ais = crate::ai::all();
    for (at, (key, usage)) in some.into_iter().enumerate() {
        let left = room.left() + (wide + gap) * at as f32;
        if at > 0 {
            ui.painter().vline(left - gap / 2.0, room.y_range(), egui::Stroke::new(1.0, look.line));
        }
        let name = ais.iter().find(|ai| ai.key == *key).map_or(key.clone(), |ai| ai.name.clone());
        look::ai_mark(ui.painter(), egui::pos2(left + 6.5 * k, room.top() + 8.0 * k), 13.0 * k, key);
        ui.painter().text(egui::pos2(left + 18.0 * k, room.top() + 8.0 * k), egui::Align2::LEFT_CENTER, name, look::bold(12.5 * k), look.text);
        for (row, window) in usage.windows.iter().take(2).enumerate() {
            let top = room.top() + (20.0 + 25.0 * row as f32) * k;
            let small = window.name.to_lowercase();
            let words = if small.contains("session") { "5 hours" } else if small.contains("week") { "Week" } else { window.name.as_str() };
            let line = top + 8.0 * k;
            ui.painter().text(egui::pos2(left, line), egui::Align2::LEFT_CENTER, words, text(11.0 * k), look.dim);
            ui.painter().text(egui::pos2(left + wide, line), egui::Align2::RIGHT_CENTER, format!("{:.0}%", window.used), text(11.0 * k), look.text);
            crate::usage::bar(ui, egui::Rect::from_min_size(egui::pos2(left, top + 16.0 * k), vec2(wide, 4.0 * k)), window.used, crate::usage::color(window.used));
            if let Some(resets) = window.resets.and_then(|at| Local.timestamp_opt(at, 0).single()) {
                let spot = egui::Rect::from_min_size(egui::pos2(left, top), vec2(wide, 23.0 * k));
                ui.interact(spot, ui.id().with(("limit", at, row)), Sense::hover()).on_hover_text(format!("{}: new on {}", window.name, resets.format("%A at %H:%M")));
            }
        }
    }
}

#[test]
fn times_you_can_type() {
    let at = |words: &str| NaiveDateTime::parse_from_str(words, "%Y-%m-%d %H:%M").unwrap();
    let from = at("2026-12-24 09:00");
    assert_eq!(moment("18:30", from), Some(at("2026-12-24 18:30")));
    assert_eq!(moment("08:00", from), Some(at("2026-12-25 08:00")));
    assert_eq!(moment("2027-01-01", from), Some(at("2027-01-01 00:00")));
    assert_eq!((moment("2020-01-01", from), moment("soon", from)), (None, None));
    let long = ["25", "90 s", "1h 30m", "2 days", "1:30:00", "1.5 hours", "1 hour and 5 min", "18:30", "soon", "5 apples", "", "0"].map(length);
    assert_eq!(long, [Some(1500), Some(90), Some(5400), Some(172_800), Some(5400), Some(5400), Some(3900), None, None, None, None, None]);
    assert_eq!([90, 1500, 3600, 5400].map(long_words), ["1 min 30 s", "25 min", "1 h", "1 h 30 min"]);
}
