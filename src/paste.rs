//! Ctrl+C and Ctrl+V on the canvas: whole cards, words and pictures. While you type in a box, that box does it itself.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Event, Id, pos2, vec2};

use crate::app::Velora;
use crate::space::Kind;

impl Velora {
    pub fn copy_and_paste(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let picked = self.picked.filter(|_| !self.home);
        // (Marked words are copied by egui itself.)
        let marked = || ctx.plugin::<egui::text_selection::LabelSelectionState>().lock().has_selection();
        let (mut copy, mut words, mut pictures) = (false, Vec::new(), Vec::new());
        ctx.input(|input| {
            for event in &input.events {
                match event {
                    Event::Copy => copy = true,
                    Event::Paste(text) => words.push(text.clone()),
                    Event::PasteImage(picture) => pictures.push(picture.clone()),
                    _ => {}
                }
            }
        });
        if copy && !typing && !marked() && let Some(id) = picked {
            self.copy_card(id, ctx);
        }
        for picture in pictures {
            if let Some(path) = keep(&picture) {
                self.paste_picture(path);
            }
        }
        if !typing && !self.home {
            words.iter().for_each(|words| self.paste_words(words, ctx));
        }
    }

    /// Its words go to the clipboard, and Velora remembers the card, to paste all of it.
    pub fn copy_card(&mut self, id: u64, ctx: &egui::Context) {
        let Some(card) = self.card(id) else { return };
        let words = match card.kind {
            Kind::Chat | Kind::Agent => card.as_text(),
            Kind::Note | Kind::Widget if !card.text.trim().is_empty() => card.text.clone(),
            Kind::Command => return,
            _ => card.name.clone(),
        };
        ctx.data_mut(|data| data.insert_temp(Id::unique("copied card"), (id, words.clone())));
        ctx.copy_text(words);
    }

    fn paste_words(&mut self, words: &str, ctx: &egui::Context) {
        if words.trim().is_empty() {
            return;
        }
        let copied: Option<(u64, String)> = ctx.data(|data| data.get_temp(Id::unique("copied card")));
        // (The clipboard of Windows can change the line ends.)
        let same = |a: &str, b: &str| a.replace('\r', "").trim() == b.replace('\r', "").trim();
        if let Some((id, _)) = copied.filter(|(_, was)| same(was, words)) && self.card(id).is_some_and(|card| !card.busy()) && !self.canvas().solo {
            return self.paste_card(id);
        }
        let picked = self.picked;
        if let Some(card) = picked.and_then(|id| self.canvas().card_mut(id)) {
            let more = |text: &mut String, words: &str| {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(words);
            };
            let lines = || words.lines().map(str::trim).filter(|line| !line.is_empty()).take(200);
            match (card.kind, card.ai.as_str()) {
                (Kind::Chat, _) | (Kind::Note, _) => return more(&mut card.text, words.trim_end()),
                (Kind::Widget, "list") => return lines().for_each(|line| more(&mut card.text, &format!("- {line}"))),
                (Kind::Widget, "buttons") => return lines().for_each(|line| more(&mut card.text, line)),
                (Kind::Widget, "gif") if words.trim().starts_with("https://") => {
                    card.text = words.trim().into();
                    return;
                }
                (Kind::Command, _) => return,
                (Kind::Widget, key) if key == crate::preview::KEY => return,
                _ => {}
            }
        }
        if self.canvas().solo {
            return;
        }
        let at = self.canvas().center;
        let id = self.add(Kind::Note, "", pos2(at.0, at.1));
        if let Some(card) = self.card(id) {
            card.text = words.into();
        }
    }

    /// A second one of a card, also from another canvas.
    fn paste_card(&mut self, id: u64) {
        let Some(new) = self.copy_chat(id) else { return };
        let open = self.canvas().id;
        let Some(from) = self.saved.canvases.iter_mut().find(|canvas| canvas.id != open && canvas.card(new).is_some()) else { return };
        let Some(at) = from.cards.iter().position(|card| card.id == new) else { return };
        let mut card = from.cards.remove(at);
        let canvas = self.canvas();
        let place = canvas.free_place(pos2(canvas.center.0, canvas.center.1) - vec2(card.w, card.h) / 2.0, card.w, card.h);
        (card.x, card.y, card.name) = (place.x, place.y, canvas.free_name(&card.name));
        canvas.cards.push(card);
        self.save();
    }

    /// Into the message of the chat you picked, or as a card of its own.
    fn paste_picture(&mut self, path: PathBuf) {
        let open = &self.saved.canvases[self.saved.open];
        let chat = self.picked.or_else(|| open.cards.first().filter(|_| open.solo).map(|card| card.id));
        if let Some(card) = chat.and_then(|id| self.canvas().card_mut(id)) {
            if card.kind == Kind::Chat {
                return card.live.images.push(path);
            }
            if card.kind == Kind::Widget && card.ai == "gif" {
                card.text = path.display().to_string();
                return;
            }
        }
        if self.canvas().solo || self.home {
            return;
        }
        let at = self.canvas().center;
        let id = self.add(Kind::Widget, "gif", pos2(at.0, at.1));
        if let Some(card) = self.card(id) {
            (card.text, card.name) = (path.display().to_string(), "Picture".into());
        }
    }
}

fn keep(picture: &egui::ColorImage) -> Option<PathBuf> {
    let folder = crate::space::data_dir().join("pictures");
    std::fs::create_dir_all(&folder).ok()?;
    let path = folder.join(format!("pasted-{}.png", chrono::Local::now().format("%Y-%m-%d-%H%M%S%3f")));
    save(picture, &path).then_some(path)
}

fn save(picture: &egui::ColorImage, path: &Path) -> bool {
    let bytes = picture.pixels().iter().flat_map(|pixel| pixel.to_srgba_unmultiplied()).collect();
    image::RgbaImage::from_raw(picture.size()[0] as u32, picture.size()[1] as u32, bytes).is_some_and(|picture| picture.save(path).is_ok())
}
