//! A card for people whose Claude account is free. A free account can't chat inside other programs, but Claude's own
//! app can be opened with a message already written. You send it there, and bring the answer back with one click.
//! Velora signs in to nothing here and sends nothing by itself.

use std::sync::OnceLock;

use eframe::egui::{self, Id, Label, RichText, TextEdit, Ui, vec2};
use serde::{Deserialize, Serialize};

use crate::look::{self, now, text};
use crate::space::Card;

pub const KEY: &str = "free"; // how it is saved: a widget with this name
pub const NAME: &str = "Claude app";
pub const SIZE: (f32, f32) = (400.0, 420.0);
pub const SITE: &str = "https://claude.com/download";
const LONGEST: usize = 1900; // Windows cuts longer links

/// What you asked there, and the answers you brought back.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Line {
    you: bool,
    text: String,
}

/// The link that opens Claude's app with this message in its box. None: it is too long for a link.
fn link(words: &str) -> Option<String> {
    let link = format!("claude://claude.ai/new?q={}", crate::addons::encode(words));
    (link.len() <= LONGEST).then_some(link)
}

/// Is Claude's app on this computer? It is looked up once, next to everything else. None: not known yet.
pub fn here(ctx: &egui::Context) -> Option<bool> {
    static HERE: OnceLock<bool> = OnceLock::new();
    static ASKED: OnceLock<()> = OnceLock::new();
    if cfg!(test) {
        return Some(true);
    }
    if ASKED.set(()).is_ok() {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = HERE.set(if cfg!(windows) { crate::setup::registry(&["query", r"HKCR\claude", "/v", "URL Protocol"]) } else { !cfg!(target_os = "macos") || std::path::Path::new("/Applications/Claude.app").exists() });
            ctx.request_repaint();
        });
    }
    HERE.get().copied()
}

/// Opens Claude's app with the message. A long one goes over the clipboard. Gives you what to do next.
fn hand_over(ctx: &egui::Context, words: &str) -> &'static str {
    match link(words) {
        Some(link) => {
            crate::chat::open_link(&link);
            "Your message is in the Claude app. Press Enter there."
        }
        None => {
            ctx.copy_text(words.to_string());
            crate::chat::open_link("claude://claude.ai/new");
            "It is a long one: press Ctrl+V in the Claude app, then Enter."
        }
    }
}

pub fn show(ui: &mut Ui, card: &mut Card, k: f32) {
    let look = now();
    let ctx = ui.ctx().clone();
    let id = Id::unique(("claude app", card.id));
    let mut lines: Vec<Line> = serde_json::from_str(&card.text).unwrap_or_default();
    let before = lines.len();
    let mut typed: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let mut tip: String = ui.data(|data| data.get_temp(id.with("tip"))).unwrap_or_default();

    // The answer you copied there comes in one of the next pictures after your click.
    let wait = id.with("paste");
    let left: u8 = ui.data(|data| data.get_temp(wait)).unwrap_or(0);
    if left > 0 {
        let mut found = None;
        ctx.input_mut(|input| input.events.retain(|event| match event {
            egui::Event::Paste(words) if found.is_none() => {
                found = Some(words.trim().to_string());
                false
            }
            _ => true,
        }));
        let found = found.filter(|words| !words.is_empty());
        let same = found.as_ref().is_some_and(|words| lines.iter().any(|line| line.text == *words));
        tip = match (&found, left) {
            (Some(_), _) if same => "That is already here. Copy the answer in the Claude app first.".into(),
            (Some(_), _) => String::new(),
            (None, 1) => "Nothing to paste yet. Copy the answer in the Claude app first.".into(),
            _ => tip,
        };
        ui.data_mut(|data| data.insert_temp(wait, if found.is_some() { 0 } else { left - 1 }));
        if let Some(words) = found.filter(|_| !same) {
            lines.push(Line { you: false, text: words });
        }
        ctx.request_repaint();
    }

    let foot = 128.0 * k;
    let high = (ui.available_height() - foot).max(20.0);
    crate::card::scroll(ui, card.live.wheel, k, "claude app", egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(high).stick_to_bottom(true), |ui| {
        ui.spacing_mut().item_spacing.y = 10.0 * k;
        if lines.is_empty() {
            ui.add_space(4.0 * k);
            for (at, words) in ["Write your message below and open it in the Claude app.", "Press Enter there. It works with a free account.", "Copy the answer there, then press Paste the answer."].iter().enumerate() {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new(format!("{}", at + 1)).font(look::bold(13.0 * k)).color(crate::ai::CLAUDE));
                    ui.add(Label::new(RichText::new(*words).font(text(13.0 * k)).color(look.dim)).wrap());
                });
            }
        }
        for line in &lines {
            if line.you {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    egui::Frame::new().fill(look.raised).corner_radius(12.0 * k).inner_margin(egui::Margin::symmetric((12.0 * k) as i8, (8.0 * k) as i8)).show(ui, |ui| {
                        ui.set_max_width((ui.available_width() * 0.85).max(40.0));
                        ui.add(Label::new(RichText::new(&line.text).font(text(13.5 * k)).color(look.text)).wrap());
                    });
                });
            } else {
                ui.add(Label::new(RichText::new(&line.text).font(text(13.5 * k)).color(look.text)).wrap());
            }
        }
    });

    ui.add_space(4.0 * k);
    let margin = egui::Margin::symmetric((10.0 * k) as i8, (8.0 * k) as i8);
    egui::ScrollArea::vertical().id_salt("claude app box").max_height(54.0 * k).show(ui, |ui| {
        ui.add(TextEdit::multiline(&mut typed).id(id.with("box")).font(text(13.5 * k)).desired_rows(2).desired_width(f32::INFINITY).margin(margin).hint_text(RichText::new("Message for the Claude app...").font(text(13.5 * k)).color(look.faint)));
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 0.0) * k;
        if here(&ctx) == Some(false) {
            if look::button(ui, "Get the Claude app", true, k).clicked() {
                crate::chat::open_web(SITE);
            }
        } else {
            let words = typed.trim().to_string();
            if ui.add_enabled_ui(!words.is_empty(), |ui| look::button(ui, "Open in Claude app", !words.is_empty(), k)).inner.clicked() {
                tip = hand_over(&ctx, &words).into();
                lines.push(Line { you: true, text: words });
                typed.clear();
            }
            if look::button(ui, "Paste the answer", false, k).on_hover_text("Puts the text you copied last on this card").clicked() {
                ui.data_mut(|data| data.insert_temp(wait, 20u8));
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ctx.request_repaint();
            }
        }
    });
    ui.add(Label::new(RichText::new(&tip).font(text(12.0 * k)).color(look.faint)).truncate());
    if lines.len() != before {
        card.text = serde_json::to_string(&lines).unwrap_or_default();
    }
    ui.data_mut(|data| {
        data.insert_temp(id, typed);
        data.insert_temp(id.with("tip"), tip);
    });
}

#[test]
fn a_message_becomes_a_link() {
    assert_eq!(link("Hi & bye?\n\"é\" 100%").unwrap(), "claude://claude.ai/new?q=Hi%20%26%20bye%3F%0A%22%C3%A9%22%20100%25");
    assert!(link(&"long ".repeat(600)).is_none(), "a long one goes over the clipboard");
    assert!(crate::chat::is_claude(&link("a").unwrap()) && crate::chat::is_claude("claude://claude.ai/new"));
    for bad in ["claude://code/new?folder=C:/", "https://claude.ai/new", "claude://claude.ai/new?q=a b", "claude://claude.ai/new?q=a\" & calc"] {
        assert!(!crate::chat::is_claude(bad), "{bad}");
    }
}
