//! Live cards: an AI puts a card on your canvas and keeps it up to date while it works. It sends only data (numbers,
//! words, rows), and Velora draws it: nothing in it is ever run or opened.

use eframe::egui::{self, Align, Color32, Id, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ai::first_line;
use crate::app::Velora;
use crate::card::cut_job;
use crate::look::{self, Icon, bold, mix, now, text, title};
use crate::space::{Card, Kind, Part};

pub const KEY: &str = "live"; // how it is saved: a widget with this name
const MOST: usize = 6; // cards for each chat
const WIDE: f32 = 360.0;

/// One thing on a card.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    kind: String,
    title: String,
    text: String,
    unit: String,
    value: f64,
    most: f64,
    labels: Vec<String>,
    values: Vec<f64>,
    rows: Vec<Vec<String>>,
    done: Vec<bool>,
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Live {
    by: String,
    at: i64,
    high: f32, // the height it got by itself
    blocks: Vec<Block>,
}

/// A number, also when the AI wrote it as words.
fn number(value: &Value) -> Option<f64> {
    let number = value.as_f64().or_else(|| value.as_str()?.trim().trim_end_matches('%').replace(',', "").parse().ok())?;
    (number.is_finite() && number.abs() < 1e15).then_some(number)
}

fn words(value: &Value, most: usize) -> String {
    let words = match value {
        Value::String(words) => words.clone(),
        Value::Null => String::new(),
        other => number(other).map_or_else(|| other.to_string(), show_number),
    };
    words.chars().filter(|c| !c.is_control() || *c == '\n').take(most).collect::<String>().trim().to_string()
}

/// 1234.5 becomes 1,234.5
fn show_number(number: f64) -> String {
    let all = format!("{:.2}", number.abs());
    let all = all.trim_end_matches('0').trim_end_matches('.');
    let (whole, rest) = all.split_once('.').unwrap_or((all, ""));
    let mut out = String::new();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    let sign = if number < 0.0 && all != "0" { "-" } else { "" };
    if rest.is_empty() { format!("{sign}{out}") } else { format!("{sign}{out}.{rest}") }
}

/// Reads what the AI sent. Err: what is wrong with it, in words for the AI.
fn read(sent: &Value) -> Result<Vec<Block>, String> {
    let parsed: Value = sent.as_str().and_then(|text| serde_json::from_str(text).ok()).unwrap_or_else(|| sent.clone());
    let list = parsed.as_array().filter(|list| !list.is_empty()).ok_or("blocks must be a list with at least one block.")?;
    if list.len() > 12 {
        return Err("A card has at most 12 blocks.".into());
    }
    let mut blocks = Vec::new();
    for (at, one) in list.iter().enumerate() {
        let wrong = |why: &str| Err(format!("Block {}: {why}", at + 1));
        let mut block = Block { kind: words(&one["kind"], 20), title: words(&one["title"], 80), text: words(&one["text"], 1500), unit: words(&one["unit"], 8), ..Default::default() };
        let texts = |value: &Value, each: usize| value.as_array().into_iter().flatten().map(|one| words(one, each)).collect::<Vec<_>>();
        match block.kind.as_str() {
            "text" if block.text.is_empty() => return wrong("text is empty."),
            "text" => {}
            "number" => match number(&one["value"]) {
                Some(value) => block.value = value,
                None => return wrong("value must be a number."),
            },
            "progress" => {
                let (value, most) = (number(&one["value"]), number(&one["max"]).unwrap_or(100.0));
                match value {
                    Some(value) if most > 0.0 => (block.value, block.most) = (value.clamp(0.0, most), most),
                    _ => return wrong("value must be a number, and max more than 0."),
                }
            }
            "bars" | "line" => {
                block.labels = texts(&one["labels"], 40);
                let values: Option<Vec<f64>> = one["values"].as_array().and_then(|all| all.iter().map(number).collect());
                block.values = values.unwrap_or_default();
                let (least, most) = if block.kind == "bars" { (1, 20) } else { (2, 300) };
                if block.values.len() < least || block.values.len() > most {
                    return wrong(&format!("values must be {least} to {most} numbers."));
                }
                if block.labels.len() != block.values.len() && (block.kind == "bars" || !block.labels.is_empty()) {
                    return wrong("there must be one label for each value.");
                }
            }
            "table" => {
                block.labels = texts(&one["columns"], 40);
                let wide = block.labels.len();
                if wide == 0 || wide > 6 {
                    return wrong("columns must be 1 to 6 names.");
                }
                block.rows = one["rows"].as_array().into_iter().flatten().take(60).map(|row| texts(row, 200)).collect();
                block.rows.iter_mut().for_each(|row| row.resize(wide, String::new()));
            }
            "list" => {
                for item in one["items"].as_array().into_iter().flatten().take(40) {
                    block.labels.push(words(if item.is_object() { &item["text"] } else { item }, 200));
                    block.done.push(item["done"] == true);
                }
                if block.labels.is_empty() {
                    return wrong("items is empty.");
                }
            }
            _ => return wrong("kind must be text, number, progress, bars, line, table or list."),
        }
        blocks.push(block);
    }
    Ok(blocks)
}

/// About how high all of it is.
fn high(blocks: &[Block]) -> f32 {
    let mut all = 42.0 + 12.0 + 26.0;
    let mut numbers = 0;
    for block in blocks {
        if block.kind == "number" {
            numbers += 1;
            if numbers % 3 != 1 {
                continue; // next to the one before
            }
        } else {
            numbers = 0;
        }
        let head = if block.title.is_empty() { 0.0 } else { 22.0 };
        all += 14.0 + match block.kind.as_str() {
            "text" => head + 19.0 * block.text.lines().map(|line| 1 + line.chars().count() / 48).sum::<usize>() as f32,
            "number" => if block.text.is_empty() { 54.0 } else { 70.0 },
            "progress" => 32.0,
            "bars" => head + 25.0 * block.values.len() as f32,
            "line" => head + 134.0,
            "table" => head + 26.0 * (block.rows.len() + 1) as f32,
            _ => head + 25.0 * block.labels.len() as f32,
        };
    }
    all.clamp(130.0, 620.0)
}

impl Velora {
    /// An AI makes a card, or changes the one it made with this name. The words are for the AI.
    pub fn live_card(&mut self, id: u64, sent: &Value) -> String {
        let name = first_line(sent["title"].as_str().unwrap_or("").trim(), 40);
        if name.is_empty() {
            return "Not shown: give the card a title.".into();
        }
        let blocks = match read(&sent["blocks"]) {
            Ok(blocks) => blocks,
            Err(why) => return format!("Not shown. {why}"),
        };
        let Some(chat) = self.card(id) else { return "This chat is closed.".into() };
        let by = chat.name.clone();
        let made = chat.live.cards.contains(&name);
        let mine = |card: &Card| card.kind == Kind::Widget && card.ai == KEY && card.parent == id;
        let tall = high(&blocks);
        let data = Live { by, at: chrono::Utc::now().timestamp(), high: tall, blocks };
        for canvas in &mut self.saved.canvases {
            let Some(at) = canvas.cards.iter().position(|card| mine(card) && card.agent == name) else { continue };
            let card = &canvas.cards[at];
            let old: Live = serde_json::from_str(&card.text).unwrap_or_default();
            // It grows with what is on it, unless you gave it a size yourself or something is in the way.
            let (own, more) = ((card.h - old.high).abs() > 1.0, Rect::from_min_size(pos2(card.x, card.y), vec2(card.w, tall)));
            let free = canvas.cards.iter().enumerate().all(|(other, card)| other == at || !card.rect().intersects(more));
            let card = &mut canvas.cards[at];
            let keep = own || (tall > card.h && !free);
            if !keep {
                card.h = tall;
            }
            card.text = serde_json::to_string(&Live { high: if own { 0.0 } else { card.h }, ..data }).unwrap_or_default();
            self.save();
            return "Updated.".into();
        }
        if made {
            // You closed it. It only comes back when the AI really means it.
            if let Some(chat) = self.card(id) {
                chat.live.cards.retain(|card| *card != name);
            }
            return "Not shown: the user closed this card. Leave it closed, unless the user asks for it again.".into();
        }
        if self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).filter(|card| mine(card)).count() >= MOST {
            return format!("Not shown: you already have {MOST} cards. Change one of them: use its title.");
        }
        let Some(at) = self.saved.canvases.iter().position(|canvas| canvas.card(id).is_some()) else { return "This chat is closed.".into() };
        let new = self.number();
        let canvas = &mut self.saved.canvases[at];
        let near = canvas.card(id).map(Card::rect).unwrap_or(Rect::ZERO);
        let place = canvas.free_place(pos2(near.right() + 60.0, near.top()), WIDE, tall);
        let mut card = Card { id: new, kind: Kind::Widget, name: name.clone(), ai: KEY.into(), parent: id, agent: name.clone(), x: place.x, y: place.y, w: WIDE, h: tall, ..Default::default() };
        card.text = serde_json::to_string(&data).unwrap_or_default();
        card.live.born = Some(std::time::Instant::now());
        canvas.cards.push(card);
        if let Some(chat) = self.card(id) {
            chat.live.cards.push(name.clone());
            chat.parts.push(Part::Note(format!("Made a live card: {name}")));
        }
        self.save();
        "The user sees it next to this chat. Send the same title again to change it.".into()
    }
}

/// The tool, as the AIs see it.
pub fn tool() -> Value {
    let words = |about: &str| json!({"type": "string", "description": about});
    let list = |of: &str, about: &str| json!({"type": "array", "items": {"type": of}, "description": about});
    json!({
        "name": "live_card",
        "description": "Puts a card next to this chat that shows progress, numbers, a chart, a table or a list, or changes one you made: the same title replaces all of its blocks. Only real numbers, never made-up ones.",
        "inputSchema": {"type": "object", "required": ["title", "blocks"], "properties": {
            "title": words("Two to four words. Always the same for the same card."),
            "blocks": {"type": "array", "description": "What is on it, from top to bottom. At most 12.", "items": {"type": "object", "required": ["kind"], "properties": {
                "kind": {"type": "string", "enum": ["text", "number", "progress", "bars", "line", "table", "list"]},
                "title": words("A short heading."),
                "text": words("For text: the words. For number: one short line below it."),
                "value": {"type": "number", "description": "For number and progress."},
                "max": {"type": "number", "description": "For progress: the value when all is done. 100 if left out."},
                "unit": words("Like % or ms, for number, bars and line."),
                "labels": list("string", "For bars and line: a name for each value."),
                "values": list("number", "For bars (up to 20) and line (2 to 300)."),
                "columns": list("string", "For table: 1 to 6 names."),
                "rows": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}, "description": "For table: each row has one text for each column."},
                "items": {"type": "array", "items": {"type": "object", "properties": {"text": {"type": "string"}, "done": {"type": "boolean"}}}, "description": "For list."}
            }}}
        }}
    })
}

pub fn show(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let live: Live = serde_json::from_str(&card.text).unwrap_or_default();
    let color = if card.tint > 0 { look::TINTS[(card.tint - 1) % look::TINTS.len()] } else { look.text };
    let foot = 20.0 * k;
    let all = ui.available_rect_before_wrap();
    crate::card::scroll(ui, card.live.wheel, k, "live card", egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((all.height() - foot).max(20.0)), |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 5.0) * k;
        let mut at = 0;
        while at < live.blocks.len() {
            // Numbers stand next to each other.
            let many = live.blocks[at..].iter().take_while(|block| block.kind == "number").count().min(3);
            if many > 0 {
                let wide = (ui.available_width() - 8.0 * k * (many - 1) as f32) / many as f32;
                ui.horizontal_top(|ui| {
                    for (block, spot) in live.blocks[at..at + many].iter().zip(at..) {
                        ui.allocate_ui_with_layout(vec2(wide, 48.0 * k), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(wide);
                            one(ui, block, Id::unique(("live block", card.id, spot)), color, k);
                        });
                    }
                });
                at += many;
            } else {
                one(ui, &live.blocks[at], Id::unique(("live block", card.id, at)), color, k);
                at += 1;
            }
            ui.add_space(9.0 * k);
        }
    });
    // Who made it, and how old it is. Right after a change its dot glows.
    let age = (chrono::Utc::now().timestamp() - live.at).max(0);
    let line = pos2(all.left(), all.bottom() - foot / 2.0 + 3.0 * k);
    let glow = ui.ctx().animate_bool_with_time(Id::unique(("live glow", card.id)), age < 3, 0.6);
    ui.painter().circle_filled(line + vec2(4.0 * k, 0.0), 6.5 * k * glow, look::BLUE.gamma_multiply(0.25));
    ui.painter().circle_filled(line + vec2(4.0 * k, 0.0), 3.0 * k, mix(look.faint, look::BLUE, glow));
    let when = match age {
        0..5 => "just now".to_string(),
        5..60 => format!("{age} seconds ago"),
        60..3600 => format!("{} min ago", age / 60),
        3600..86400 => format!("{} h ago", age / 3600),
        _ => format!("{} days ago", age / 86400),
    };
    let words = ui.painter().layout_job(cut_job(&format!("{} · {when}", live.by), text(11.5 * k), look.faint, all.width() - 16.0 * k));
    ui.painter().galley(line + vec2(13.0 * k, -words.size().y / 2.0), words, look.faint);
    ui.ctx().request_repaint_after_secs(if age < 60 { 1.0 } else { 30.0 });
}

fn one(ui: &mut Ui, block: &Block, id: Id, color: Color32, k: f32) {
    let look = now();
    let value = |number: f64| format!("{}{}{}", show_number(number), if block.unit.chars().count() > 1 { " " } else { "" }, block.unit);
    let moving = |ui: &Ui, at: usize, to: f32| ui.ctx().animate_value_with_time(id.with(at), to, 0.45);
    if !block.title.is_empty() && block.kind != "progress" {
        ui.add(egui::Label::new(RichText::new(&block.title).font(if block.kind == "number" { text(12.0 * k) } else { bold(13.0 * k) }).color(if block.kind == "number" { look.dim } else { look.text })).truncate());
    }
    match block.kind.as_str() {
        "text" => _ = ui.add(egui::Label::new(RichText::new(&block.text).font(text(13.5 * k)).color(look.text)).wrap()),
        "number" => {
            ui.add(egui::Label::new(RichText::new(value(block.value)).font(title(25.0 * k)).color(look.text)).truncate());
            if !block.text.is_empty() {
                ui.add(egui::Label::new(RichText::new(&block.text).font(text(11.5 * k)).color(look.faint)).truncate());
            }
        }
        "progress" => {
            let part = (block.value / block.most) as f32;
            let right = if block.most == 100.0 { format!("{}%", show_number(block.value)) } else { format!("{} of {}", show_number(block.value), show_number(block.most)) };
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(right).font(text(12.5 * k)).color(look.dim));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(&block.title).font(text(13.5 * k)).color(look.text)).truncate()));
                });
            });
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0 * k), Sense::hover());
            ui.painter().rect_filled(rect, rect.height() / 2.0, look.raised);
            let wide = rect.width() * moving(ui, 0, part);
            if wide > 0.5 {
                ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(wide.max(rect.height()), rect.height())), rect.height() / 2.0, color);
            }
        }
        "bars" => {
            let (low, top) = block.values.iter().fold((0.0f64, 0.0f64), |(low, top), value| (low.min(*value), top.max(*value)));
            let span = (top - low).max(1e-9);
            let shown: Vec<_> = block.values.iter().map(|number| ui.painter().layout_no_wrap(value(*number), text(12.0 * k), look.text)).collect();
            let room = shown.iter().map(|words| words.size().x).fold(0.0, f32::max) + 8.0 * k;
            let names: Vec<_> = block.labels.iter().map(|name| ui.painter().layout_job(cut_job(name, text(12.5 * k), look.dim, ui.available_width() * 0.36))).collect();
            let left = names.iter().map(|words| words.size().x).fold(0.0, f32::max) + 10.0 * k;
            for (at, (name, words)) in names.into_iter().zip(shown).enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0 * k), Sense::hover());
                let plot = Rect::from_min_max(pos2(rect.left() + left, rect.top() + 4.0 * k), pos2(rect.right() - room, rect.bottom() - 4.0 * k));
                let x = |number: f32| plot.left() + plot.width() * ((number - low as f32) / span as f32).clamp(0.0, 1.0);
                let (zero, end) = (x(0.0), x(moving(ui, at, block.values[at] as f32)));
                let bar = Rect::from_x_y_ranges(zero.min(end)..=zero.max(end).max(zero.min(end) + 1.5 * k), plot.y_range());
                let warm = look::warm(ui, &response);
                // Flat where it starts, round where it ends.
                let round = (4.0 * k).min(bar.width()) as u8;
                let corners = if block.values[at] < 0.0 { egui::CornerRadius { nw: round, sw: round, ne: 0, se: 0 } } else { egui::CornerRadius { ne: round, se: round, nw: 0, sw: 0 } };
                ui.painter().rect_filled(bar, corners, mix(color, Color32::WHITE, 0.25 * warm));
                ui.painter().galley(pos2(rect.left(), rect.center().y - name.size().y / 2.0), name, look.dim);
                ui.painter().galley(pos2(bar.right() + 7.0 * k, rect.center().y - words.size().y / 2.0), words, look.text);
                response.on_hover_text(format!("{}: {}", block.labels[at], value(block.values[at])));
            }
        }
        "line" => line(ui, block, &value, &moving, color, k),
        "table" => table(ui, block, k),
        _ => {
            for (words, done) in block.labels.iter().zip(&block.done) {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(17.0 * k), Sense::hover());
                    if *done {
                        ui.painter().circle_filled(rect.center(), 7.5 * k, color);
                        look::icon(ui.painter(), rect.center(), 9.5 * k, Icon::Check, look.back);
                    } else {
                        ui.painter().circle_stroke(rect.center(), 7.0 * k, Stroke::new(1.3 * k, look.faint));
                    }
                    ui.add(egui::Label::new(RichText::new(words).font(text(13.5 * k)).color(if *done { look.dim } else { look.text })).truncate());
                });
            }
        }
    }
}

/// A line with its highest and lowest value at the side. The mouse shows each value.
fn line(ui: &mut Ui, block: &Block, value: &dyn Fn(f64) -> String, moving: &dyn Fn(&Ui, usize, f32) -> f32, color: Color32, k: f32) {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 124.0 * k), Sense::hover());
    let (low, top) = block.values.iter().fold((f64::MAX, f64::MIN), |(low, top), value| (low.min(*value), top.max(*value)));
    let span = if top - low < 1e-9 { 1.0 } else { top - low };
    let small = |words: String| ui.painter().layout_no_wrap(words, text(11.0 * k), look.faint);
    let last = block.values[block.values.len() - 1];
    let (most, least, end) = (small(value(top)), small(value(low)), ui.painter().layout_no_wrap(value(last), bold(12.0 * k), look.text));
    let left = most.size().x.max(least.size().x) + 8.0 * k;
    let names = if block.labels.is_empty() { 0.0 } else { 17.0 * k };
    let plot = Rect::from_min_max(rect.min + vec2(left, 8.0 * k), rect.max - vec2(end.size().x + 12.0 * k, 8.0 * k + names));
    for (y, words) in [(plot.top(), most), (plot.bottom(), least)] {
        ui.painter().hline(plot.x_range(), y, Stroke::new(k, look.line));
        ui.painter().galley(pos2(plot.left() - 8.0 * k - words.size().x, y - words.size().y / 2.0), words, look.faint);
    }
    let step = plot.width() / (block.values.len() - 1) as f32;
    let few = block.values.len() <= 60;
    let points: Vec<Pos2> = block.values.iter().enumerate().map(|(at, value)| {
        let part = ((value - low) / span) as f32;
        pos2(plot.left() + step * at as f32, plot.bottom() - plot.height() * if few { moving(ui, at, part) } else { part })
    }).collect();
    let under = points.windows(2).map(|two| Shape::convex_polygon(vec![two[0], two[1], pos2(two[1].x, plot.bottom()), pos2(two[0].x, plot.bottom())], color.gamma_multiply(0.1), Stroke::NONE));
    ui.painter().extend(under.collect::<Vec<_>>());
    ui.painter().add(Shape::line(points.clone(), Stroke::new(2.0 * k, color)));
    let tip = points[points.len() - 1];
    ui.painter().circle(tip, 4.0 * k, color, Stroke::new(2.0 * k, look.card));
    ui.painter().galley(tip + vec2(9.0 * k, -end.size().y / 2.0), end, look.text);
    if let [first, .., last] = &block.labels[..] {
        for (words, right) in [(first, false), (last, true)] {
            let words = ui.painter().layout_job(cut_job(words, text(11.0 * k), look.faint, plot.width() * 0.48));
            let x = if right { plot.right() - words.size().x } else { plot.left() };
            ui.painter().galley(pos2(x, plot.bottom() + 6.0 * k), words, look.faint);
        }
    }
    if let Some(mouse) = response.hover_pos() {
        let at = (((mouse.x - plot.left()) / step).round().max(0.0) as usize).min(points.len() - 1);
        ui.painter().vline(points[at].x, plot.y_range(), Stroke::new(k, look.faint));
        ui.painter().circle(points[at], 4.5 * k, color, Stroke::new(2.0 * k, look.card));
        let name = block.labels.get(at).map(|name| format!("{name}: ")).unwrap_or_default();
        response.on_hover_text_at_pointer(format!("{name}{}", value(block.values[at])));
    }
}

fn table(ui: &mut Ui, block: &Block, k: f32) {
    let look = now();
    // Each column is about as wide as its words.
    let wide: Vec<f32> = (0..block.labels.len()).map(|at| block.rows.iter().map(|row| &row[at]).chain([&block.labels[at]]).map(|cell| cell.chars().count()).max().unwrap_or(1).clamp(4, 26) as f32).collect();
    let all: f32 = wide.iter().sum();
    for (row, head) in std::iter::once((&block.labels, true)).chain(block.rows.iter().map(|row| (row, false))) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0 * k), Sense::hover());
        if !head {
            ui.painter().rect_filled(rect.expand2(vec2(4.0 * k, 2.0 * k)), 5.0 * k, look.raised.gamma_multiply(0.7 * look::warm(ui, &response)));
        }
        let mut x = rect.left();
        for (cell, part) in row.iter().zip(&wide) {
            let room = rect.width() * part / all;
            let (font, color) = if head { (text(12.0 * k), look.faint) } else { (text(13.0 * k), look.text) };
            let words = ui.painter().layout_job(cut_job(cell, font, color, room - 8.0 * k));
            ui.painter().galley(pos2(x, rect.center().y - words.size().y / 2.0), words, color);
            x += room;
        }
        ui.painter().hline(rect.x_range(), rect.bottom() + 2.5 * k, Stroke::new(k, look.line));
        if !head {
            response.on_hover_text(row.iter().filter(|cell| !cell.is_empty()).cloned().collect::<Vec<_>>().join(" · "));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ai_makes_and_changes_its_card() {
        let path = crate::space::data_dir().join("live-test.json");
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&egui::Context::default(), path);
        let chat = app.add(Kind::Chat, "claude", pos2(0.0, 0.0));
        let find = |app: &mut Velora| app.canvas().cards.iter().find(|card| card.ai == KEY).map(|card| (card.id, card.text.clone()));
        let send = |value: i64| json!({"title": "Tests", "blocks": [{"kind": "progress", "title": "Done", "value": value, "max": 8}]});
        assert!(app.live_card(chat, &send(1)).contains("The user sees it"));
        let (id, before) = find(&mut app).unwrap();
        assert_eq!(app.live_card(chat, &send(5)), "Updated.");
        let (same, after) = find(&mut app).unwrap();
        assert!(same == id && before != after && app.canvas().cards.len() == 2);
        // Your own name for it doesn't matter, and a card you closed stays closed.
        app.canvas().card_mut(id).unwrap().name = "My tests".into();
        assert_eq!(app.live_card(chat, &send(6)), "Updated.");
        app.canvas().remove(id);
        assert!(app.live_card(chat, &send(7)).contains("closed this card") && find(&mut app).is_none());
        // Never more than a few.
        for at in 0..10 {
            app.live_card(chat, &json!({"title": format!("Card {at}"), "blocks": [{"kind": "text", "text": "x"}]}));
        }
        assert_eq!(app.canvas().cards.iter().filter(|card| card.ai == KEY).count(), MOST);
    }

    #[test]
    fn wrong_data_gets_a_clear_answer() {
        for (bad, why) in [
            (json!([]), "at least one"),
            (json!([{"kind": "html", "text": "<b>"}]), "kind must be"),
            (json!([{"kind": "bars", "labels": ["a"], "values": [1, 2]}]), "one label"),
            (json!([{"kind": "line", "values": [1]}]), "2 to 300"),
            (json!([{"kind": "line", "values": [1, "x"]}]), "2 to 300"),
            (json!([{"kind": "progress", "value": 3, "max": 0}]), "more than 0"),
        ] {
            assert!(read(&bad).unwrap_err().contains(why), "{bad}");
        }
        // As text it works too, and short rows are filled up.
        let table = read(&json!("[{\"kind\":\"table\",\"columns\":[\"a\",\"b\"],\"rows\":[[1.5]]}]")).unwrap();
        assert_eq!(table[0].rows, [["1.5", ""]]);
        assert_eq!([1234.5, -0.001, 1000000.0, 12.0].map(show_number), ["1,234.5", "0", "1,000,000", "12"]);
    }
}
