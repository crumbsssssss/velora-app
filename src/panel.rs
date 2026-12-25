//! The right panel: about the chat you are in. Where it works, which connections it has, what you gave it, and what it
//! made. (The tasks above them are in shell.rs.)

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, CursorIcon, Id, RichText, Sense, Ui, vec2};

use crate::app::Velora;
use crate::card::Act;
use crate::look::{self, Icon, Sign, now, text};
use crate::pages::Page;
use crate::space::{Card, Kind, Part};

const FEW: usize = 4;
pub const MOST: usize = 80; // files a chat remembers

/// What you gave this chat, the newest first.
pub fn inputs(card: &Card) -> Vec<PathBuf> {
    let given = card.parts.iter().filter_map(|part| if let Part::You { images, .. } = part { Some(images) } else { None }).flatten();
    once(given.chain(&card.live.images).rev_all())
}

/// What it made: the files its answers changed and the pictures it showed you, the newest first.
pub fn outputs(card: &Card) -> Vec<PathBuf> {
    let shown = card.parts.iter().filter_map(|part| if let Part::Image { path, .. } = part { Some(path) } else { None });
    once(shown.chain(&card.made).rev_all())
}

trait RevAll<'a> {
    fn rev_all(self) -> Vec<&'a PathBuf>;
}

impl<'a, T: Iterator<Item = &'a PathBuf>> RevAll<'a> for T {
    fn rev_all(self) -> Vec<&'a PathBuf> {
        let mut all: Vec<_> = self.collect();
        all.reverse();
        all
    }
}

fn once(all: Vec<&PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    all.into_iter().filter(|path| seen.insert(*path)).cloned().collect()
}

fn sign(path: &Path) -> Icon {
    if crate::media::is_video(path) {
        Icon::Play
    } else if crate::media::is_media(path) {
        Icon::Image
    } else if path.extension().is_some_and(|end| end == "html") {
        Icon::Canvas
    } else {
        Icon::Note
    }
}

/// A small name above rows, with a line over it.
fn head(ui: &mut Ui, name: &str) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, egui::Stroke::new(1.0, now().line));
    ui.add_space(4.0);
    ui.label(RichText::new(name).font(text(12.5)).color(now().faint));
}

/// Shows a few, and all of them after a click. Gives back how many to show.
fn few(ui: &mut Ui, name: &str, many: usize, row: impl FnOnce(&mut Ui, usize)) {
    let id = Id::unique(("panel", name));
    let open: bool = ui.data(|data| data.get_temp(id)).unwrap_or(false);
    row(ui, if open { many } else { many.min(FEW) });
    if many > FEW && look::menu_row(ui, Sign::Icon(if open { Icon::Up } else { Icon::More }), if open { "Show less" } else { "Show more" }, &if open { String::new() } else { format!("{} more", many - FEW) }, false).clicked() {
        ui.data_mut(|data| data.insert_temp(id, !open));
    }
}

fn quiet(ui: &mut Ui, words: &str) {
    ui.add(egui::Label::new(RichText::new(words).font(text(12.5)).color(now().faint)).wrap());
}

impl Velora {
    pub fn chat_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let id = self.in_chat().filter(|_| !self.home);
        let Some(card) = id.and_then(|id| self.canvas().card(id)).filter(|card| matches!(card.kind, Kind::Chat | Kind::Agent)) else {
            return quiet(ui, "Click a chat to see its folder, what you gave it and what it made.");
        };
        let (id, name, folder, given, made) = (card.id, card.name.clone(), card.folder.clone(), inputs(card), outputs(card));
        ui.spacing_mut().item_spacing.y = 2.0;

        head(ui, "Environment");
        let place = folder.file_name().map_or("Home".into(), |name| name.to_string_lossy().to_string());
        if look::menu_row(ui, Sign::Icon(Icon::Folder), &place, "Open", false).on_hover_text(format!("{name} works here: {}", crate::ai::short(&folder.display().to_string()))).clicked() {
            crate::chat::open_outside(&folder.display().to_string());
        }
        if look::menu_row(ui, Sign::Icon(Icon::Pencil), "Choose folder...", "", false).clicked() {
            self.act(id, Act::PickFolder, &ctx);
        }
        ui.horizontal(|ui| {
            let wide = ui.available_width() - 46.0;
            ui.allocate_ui(vec2(wide, 30.0), |ui| {
                if look::menu_row(ui, Sign::Icon(Icon::Vault), "Memory", "", false).on_hover_text("What your AIs remember for every chat").clicked() {
                    self.open_page(Page::Vault, 1);
                }
            });
            crate::pages::switch(ui, "Use the memory", &mut self.saved.memory_on);
        });

        head(ui, "Connectors");
        let many = self.saved.servers.len();
        few(ui, "connectors", many, |ui, show| {
            for one in self.saved.servers.iter_mut().take(show) {
                ui.horizontal(|ui| {
                    let wide = ui.available_width() - 46.0;
                    ui.allocate_ui(vec2(wide, 30.0), |ui| look::menu_row(ui, Sign::Icon(Icon::Plug), &one.server.name, "", false));
                    crate::pages::switch(ui, &one.server.name.clone(), &mut one.on);
                });
            }
        });
        if look::menu_row(ui, Sign::Icon(Icon::Plus), "Add a connector", "", false).on_hover_text("Tools from other programs and websites").clicked() {
            self.open_page(Page::Addons, 0);
        }

        let mut open = None;
        for (name, files, nothing) in [("Inputs", given, "Pictures and files you give this chat are listed here."), ("Outputs", made, "Files and pictures this chat makes are listed here.")] {
            head(ui, name);
            if files.is_empty() {
                quiet(ui, nothing);
            }
            few(ui, name, files.len(), |ui, show| {
                for file in files.iter().take(show) {
                    let there = file.exists();
                    let label = file.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let row = file_row(ui, sign(file), &label, there).on_hover_text(crate::ai::short(&file.display().to_string()));
                    if there && row.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        open = Some(file.clone());
                    }
                }
            });
        }
        if let Some(file) = open {
            // Photos, videos and pages open on the canvas. Anything else with the program of your system.
            if crate::media::is_media(&file) {
                self.open_media(id, &file);
            } else if crate::preview::place(&file.display().to_string()).is_some() {
                self.open_preview(id, &file.display().to_string());
            } else {
                crate::chat::open_outside(&file.display().to_string());
            }
        }
    }
}

/// Like a row of a menu, but a long name is cut.
fn file_row(ui: &mut Ui, sign: Icon, name: &str, there: bool) -> egui::Response {
    let look = now();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, there, name));
    let warm = if there { look::warm(ui, &response) } else { 0.0 };
    ui.painter().rect_filled(rect, 7.0, look::mix(look.raised, look.text, 0.06).gamma_multiply(warm));
    let color: Color32 = if there { look.text } else { look.faint };
    look::lively(ui.painter(), rect.left_center() + vec2(17.0, 0.0), 14.0, sign, look::mix(look.dim, look.text, warm), warm, look::pressed(ui, &response));
    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), text(13.0), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - if there { 44.0 } else { 94.0 });
    let words = ui.painter().layout_job(job);
    ui.painter().galley(rect.left_center() + vec2(32.0 + 2.0 * warm, -words.size().y / 2.0), words, color);
    if !there {
        ui.painter().text(rect.right_center() - vec2(10.0, 0.0), egui::Align2::RIGHT_CENTER, "Gone", text(12.0), look.faint);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lists_what_went_in_and_came_out() {
        let you = |name: &str| Part::You { text: "Look".into(), images: vec![name.into()], at: 0 };
        let card = Card { parts: vec![you("a.png"), Part::Image { path: "sky.png".into(), caption: String::new() }, you("b.png"), you("a.png")], made: vec!["index.html".into(), "game.js".into()], ..Default::default() };
        assert_eq!(inputs(&card), ["a.png", "b.png"].map(PathBuf::from));
        assert_eq!(outputs(&card), ["game.js", "index.html", "sky.png"].map(PathBuf::from));
    }
}
