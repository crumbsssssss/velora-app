//! Looks for a newer Velora on GitHub, tells you, and installs it when you click. Nothing is installed by itself.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Id, RichText, Stroke, Ui, vec2};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::app::Velora;
use crate::look::{self, bold, now, text};
use crate::usage::News;

/// Where Velora is published, as "owner/name". Empty: there is no public place yet, and nothing is looked for.
const PLACE: &str = "crumbsssssss/velora-app";
const MINE: &str = env!("CARGO_PKG_VERSION");
/// The setup file of a release.
const FILE: &str = "Velora-Canvas-Setup.exe";
const OFTEN: Duration = Duration::from_secs(6 * 3600);

pub const CHANGES: &str = include_str!("../CHANGELOG.md");

/// A newer version.
#[derive(Clone, Debug, PartialEq)]
pub struct New {
    pub version: String,
    pub words: String, // what is new in it
    pub day: String,   // when it came out
    url: String,
    sum: String, // the SHA-256 the file must have
}

#[derive(Default)]
pub struct Update {
    pub new: Option<New>,
    pub all: Vec<New>, // every version there is, the newest first
    pub said: String,  // what the last look brought, for the settings
    going: String,     // the version you picked in the settings
    pub loading: bool,
    pub problem: String,
    pub hidden: bool, // "Later"
    ready: Option<PathBuf>, // it is here and waits until no AI is at work
    looked: Option<Instant>,
    here: Option<Instant>, // when we last looked for one that waits on this computer
}

/// Is there a place to look at?
pub fn on() -> bool {
    !PLACE.is_empty()
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches('v').split('.').map(|part| part.parse().ok());
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

/// Reads one release from GitHub's answer. None: something in it isn't how it has to be.
fn read(release: &Value) -> Option<New> {
    let version = release["tag_name"].as_str()?.trim_start_matches('v').to_string();
    numbers(&version)?;
    if release["draft"] == true || release["prerelease"] == true {
        return None;
    }
    let file = release["assets"].as_array()?.iter().find(|file| file["name"] == FILE)?;
    let sum = file["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase();
    let url = file["browser_download_url"].as_str()?.to_string();
    let good = sum.len() == 64 && sum.bytes().all(|letter| letter.is_ascii_hexdigit()) && url.starts_with(&format!("https://github.com/{PLACE}/"));
    good.then(|| New { version, words: release["body"].as_str().unwrap_or("").chars().take(4000).collect(), day: release["published_at"].as_str().unwrap_or("").chars().take(10).collect(), url, sum })
}

/// All versions you can have, the newest first.
fn read_all(releases: &Value) -> Vec<New> {
    let mut all: Vec<New> = releases.as_array().into_iter().flatten().filter_map(read).collect();
    all.sort_by_key(|new| std::cmp::Reverse(numbers(&new.version)));
    all.dedup_by(|a, b| a.version == b.version);
    all
}

fn newer(a: &str, b: &str) -> bool {
    numbers(a) > numbers(b)
}

/// Only a file with exactly the published SHA-256 is kept.
fn check(bytes: &[u8], sum: &str) -> Result<(), String> {
    let found: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    if found == sum { Ok(()) } else { Err("The file isn't the one that was published, so it was not opened.".into()) }
}

/// A version that was put on this computer: `next.json` with its version, words and SHA-256, next to the setup file.
fn waiting(folder: &std::path::Path) -> Option<New> {
    let about: Value = serde_json::from_str(std::fs::read_to_string(folder.join("next.json")).ok()?.trim_start_matches('\u{feff}')).ok()?;
    let version = about["version"].as_str()?.to_string();
    let file = folder.join(FILE);
    let words = about["words"].as_str().unwrap_or("").chars().take(4000).collect();
    (newer(&version, MINE) && file.is_file()).then(|| New { version, words, day: String::new(), url: file.display().to_string(), sum: about["sum"].as_str().unwrap_or("").to_lowercase() })
}

fn load(new: &New) -> Result<PathBuf, String> {
    let bytes = if new.url.starts_with("https://") { crate::addons::get(&new.url, 200_000_000)? } else { std::fs::read(&new.url).map_err(|error| format!("The new version can't be read: {error}"))? };
    check(&bytes, &new.sum)?;
    let folder = crate::space::data_dir().join("update");
    let file = folder.join(FILE);
    std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&file, bytes)).map_err(|error| format!("The new version can't be saved: {error}"))?;
    Ok(file)
}

impl Velora {
    /// Looks from time to time, next to the app.
    pub fn check_update(&mut self, ctx: &egui::Context) {
        if let Some(file) = self.update.ready.take() {
            self.loaded_new(Ok(file), ctx);
        }
        if !cfg!(test) && !self.saved.no_updates && self.update.here.is_none_or(|at| at.elapsed() > Duration::from_secs(20)) {
            self.update.here = Some(Instant::now());
            if let Some(new) = waiting(&crate::space::data_dir().join("next")) {
                self.found_new(new);
            }
        }
        if !on() || cfg!(test) || !cfg!(windows) || self.saved.no_updates || self.update.looked.is_some_and(|at| at.elapsed() < OFTEN) {
            return;
        }
        self.look_for_versions(ctx);
    }

    pub fn look_for_versions(&mut self, ctx: &egui::Context) {
        self.update.looked = Some(Instant::now());
        self.update.said = "Looking…".into();
        if cfg!(test) {
            return;
        }
        let (send, ctx) = (self.desk.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            let answer = crate::addons::json(&format!("https://api.github.com/repos/{PLACE}/releases?per_page=40"));
            let _ = send.send(News::Versions(answer.map(|all| read_all(&all))));
            ctx.request_repaint();
        });
    }

    pub fn found_versions(&mut self, found: Result<Vec<New>, String>) {
        match found {
            Ok(all) if !all.is_empty() => {
                self.update.said = if newer(&all[0].version, MINE) { format!("Velora {} is there.", all[0].version) } else { "You have the newest version.".into() };
                // After you went back to an older one, it is quiet until something really new comes.
                if newer(&all[0].version, MINE) && (self.saved.left.is_empty() || newer(&all[0].version, &self.saved.left)) {
                    self.found_new(all[0].clone());
                }
                self.update.all = all;
            }
            Ok(_) => self.update.said = "There is no public version yet.".into(),
            Err(why) if why.contains("doesn't have that") => self.update.said = "There is no public version yet.".into(),
            Err(why) => self.update.said = why,
        }
    }

    pub fn found_new(&mut self, new: New) {
        if self.update.new.as_ref() != Some(&new) {
            (self.update.new, self.update.hidden, self.update.problem) = (Some(new), false, String::new());
        }
    }

    /// Gets a version, newer or older. When it is here, Velora restarts with it.
    fn install_version(&mut self, new: New, ctx: &egui::Context) {
        (self.update.loading, self.update.problem, self.update.going) = (true, String::new(), new.version.clone());
        if cfg!(test) {
            return;
        }
        let (send, ctx) = (self.desk.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(News::Loaded(load(&new)));
            ctx.request_repaint();
        });
    }

    /// The list in the settings.
    pub fn version_rows(&mut self, ui: &mut Ui) {
        let look = now();
        let ctx = ui.ctx().clone();
        let small = |ui: &mut Ui, words: &str, color| ui.add(egui::Label::new(RichText::new(words).font(text(12.5)).color(color)).wrap());
        ui.horizontal(|ui| {
            ui.set_min_height(40.0);
            ui.label(RichText::new(format!("You have Velora {MINE}")).font(text(14.0)).color(look.text));
            small(ui, &self.update.said, look.dim);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if look::button(ui, "Look now", false, 1.0).clicked() {
                    self.look_for_versions(&ctx);
                }
            });
        });
        if !self.update.problem.is_empty() {
            small(ui, &self.update.problem, look::RED);
        }
        let mut pick = None;
        let newest = self.update.all.first().map(|new| new.version.clone()).unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("versions").max_height(260.0).show(ui, |ui| {
            for new in &self.update.all {
                let mine = new.version == MINE;
                ui.horizontal(|ui| {
                    ui.set_min_height(36.0);
                    ui.label(RichText::new(&new.version).font(bold(13.5)).color(look.text)).on_hover_text(if new.words.is_empty() { "No notes" } else { &new.words });
                    let what = match (new.version == newest, mine) {
                        (true, true) => "The newest, and yours",
                        (true, _) => "The newest",
                        (_, true) => "Yours",
                        _ => "",
                    };
                    small(ui, what, look.text);
                    small(ui, &new.day, look.faint);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if mine {
                            return;
                        }
                        if self.update.loading && self.update.going == new.version {
                            small(ui, "Getting it…", look.dim);
                            return;
                        }
                        let up = newer(&new.version, MINE);
                        let hint = if up { "Velora restarts with this version" } else { "Velora restarts with this older version. Your chats stay, but things that only a newer version knows can get lost. A copy of everything is kept first." };
                        let go = ui.add_enabled_ui(!self.update.loading, |ui| look::button(ui, if up { "Upgrade" } else { "Go back" }, up, 0.95)).inner;
                        if go.on_hover_text(hint).clicked() {
                            pick = Some(new.clone());
                        }
                    });
                });
            }
        });
        if let Some(new) = pick {
            self.install_version(new, &ctx);
        }
    }

    /// The new version is on this computer (or not): this window closes, and the new one opens by itself.
    pub fn loaded_new(&mut self, file: Result<PathBuf, String>, ctx: &egui::Context) {
        self.update.loading = false;
        if let Ok(file) = &file
            && self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).any(|card| card.live.since.is_some())
        {
            self.update.ready = Some(file.clone());
            self.update.problem = "Ready. Velora restarts as soon as your AIs are done.".into();
            return;
        }
        if file.is_ok() {
            let going = std::mem::take(&mut self.update.going);
            self.saved.left = if !going.is_empty() && newer(MINE, &going) { self.update.all.first().map_or(MINE.into(), |new| new.version.clone()) } else { String::new() };
        }
        self.save();
        // A copy of everything as it is now, in case the other version can't read it.
        if file.is_ok() {
            let _ = std::fs::copy(&self.path, self.path.with_file_name("canvases-before-change.json"));
        }
        match file.and_then(|file| std::process::Command::new(file).args(["--update", &std::process::id().to_string()]).spawn().map_err(|error| format!("The setup didn't open: {error}"))) {
            Ok(_) => ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close),
            Err(why) => self.update.problem = why,
        }
    }

    /// The first time a new version is open.
    fn updated_note(&mut self, ctx: &egui::Context) {
        let look = now();
        let area = egui::Area::new(Id::unique("updated")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-64.0, -18.0));
        area.show(ctx, |ui| {
            egui::Frame::new().fill(look.raised).stroke(Stroke::new(1.0, look.line)).corner_radius(12.0).inner_margin(14.0).show(ui, |ui| {
                ui.set_width(250.0);
                ui.label(RichText::new(concat!("This is Velora ", env!("CARGO_PKG_VERSION"))).font(bold(14.5)).color(look.text));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if look::button(ui, "See what's new", true, 1.0).clicked() {
                        self.updated = false;
                        self.open_page(crate::pages::Page::Help, 4);
                    }
                    if look::button(ui, "Close", false, 1.0).clicked() {
                        self.updated = false;
                    }
                });
            });
        });
    }

    /// The small note about a new version, at the bottom right.
    pub fn update_note(&mut self, ctx: &egui::Context) {
        if self.updated {
            return self.updated_note(ctx);
        }
        let Some(new) = self.update.new.clone().filter(|_| !self.update.hidden) else { return };
        let look = now();
        let busy = self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).filter(|card| card.busy()).count();
        let (mut later, mut go) = (false, false);
        let area = egui::Area::new(Id::unique("new version")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-64.0, -18.0));
        area.show(ctx, |ui| {
            egui::Frame::new().fill(look.raised).stroke(Stroke::new(1.0, look.line)).corner_radius(12.0).inner_margin(14.0).show(ui, |ui| {
                ui.set_width(290.0);
                ui.label(RichText::new(format!("Velora {} is here", new.version)).font(bold(14.5)).color(look.text));
                let small = |ui: &mut Ui, words: &str, color| ui.add(egui::Label::new(RichText::new(words).font(text(12.5)).color(color)).wrap());
                egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| crate::card::markdown(ui, &new.words, 0.88, &mut self.pictures, &mut Vec::new()));
                if !self.update.problem.is_empty() {
                    small(ui, &self.update.problem, look::RED);
                } else if busy > 0 {
                    small(ui, "An AI is still working. Velora waits for it, then restarts.", look.text);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if self.update.loading {
                        small(ui, "Velora restarts in a moment…", look.dim);
                    } else {
                        go = look::button(ui, "Update", true, 1.0).on_hover_text("Velora closes and opens again with the new version").clicked();
                        later = look::button(ui, "Later", false, 1.0).clicked();
                    }
                });
            });
        });
        self.update.hidden |= later;
        if go {
            self.install_version(new, ctx);
        }
    }
}

#[cfg(test)]
pub fn made_up() -> New {
    New { version: "0.3.0".into(), words: "- Chats can hand their answers on by themselves\n- Smaller and faster".into(), day: "2027-01-20".into(), url: String::new(), sum: String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, url: &str, digest: &str) -> Value {
        json!({"tag_name": tag, "body": "New", "published_at": "2027-01-20T10:00:00Z", "assets": [{"name": FILE, "browser_download_url": url, "digest": digest}]})
    }

    #[test]
    fn only_complete_releases_count_and_the_newest_is_first() {
        let (url, good) = (format!("https://github.com/{PLACE}/releases/download/x/{FILE}"), format!("sha256:{}", "a".repeat(64)));
        for (tag, url, digest) in [("latest", url.as_str(), good.as_str()), ("v1.0.0", "https://example.com/x.exe", &good), ("v1.0.0", &url, "sha256:12"), ("v1.0.0", &url, "")] {
            assert_eq!(read(&release(tag, url, digest)), None, "{tag} {url} {digest}");
        }
        let all = read_all(&json!([release("v0.9.1", &url, &good), release("v0.10.0", &url, &good), release("v0.2.0", &url, &good), release("bad", &url, &good)]));
        assert_eq!(all.iter().map(|new| new.version.as_str()).collect::<Vec<_>>(), ["0.10.0", "0.9.1", "0.2.0"]);
        assert_eq!(all[0].day, "2027-01-20");
    }

    #[test]
    fn a_version_on_this_computer_is_found_and_checked() {
        let folder = crate::space::data_dir().join("next-test");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE), "setup").unwrap();
        let put = |version: &str, sum: &str| std::fs::write(folder.join("next.json"), json!({"version": version, "words": "- Snow", "sum": sum}).to_string()).unwrap();
        put(MINE, "");
        assert_eq!(waiting(&folder), None);
        put("99.0.0", "00");
        assert!(load(&waiting(&folder).unwrap()).is_err());
        let sum: String = Sha256::digest(b"setup").iter().map(|byte| format!("{byte:02x}")).collect();
        put("99.0.0", &sum);
        assert_eq!(std::fs::read(load(&waiting(&folder).unwrap()).unwrap()).unwrap(), b"setup");
    }

    #[test]
    fn going_back_is_quiet_until_something_new_comes() {
        let path = crate::space::data_dir().join("update-test.json");
        let _ = std::fs::remove_file(&path);
        let mut app = Velora::new(&egui::Context::default(), path);
        let new = |version: &str| New { version: version.into(), words: String::new(), day: String::new(), url: String::new(), sum: String::new() };
        app.saved.left = "99.0.0".into(); // you went back from this one
        app.found_versions(Ok(vec![new("99.0.0"), new(MINE)]));
        assert!(app.update.new.is_none() && app.update.all.len() == 2);
        app.found_versions(Ok(vec![new("99.1.0"), new("99.0.0"), new(MINE)]));
        assert_eq!(app.update.new.unwrap().version, "99.1.0");
    }

    #[test]
    fn a_changed_file_is_not_opened() {
        assert!(check(b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
        assert!(check(b"abd", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_err());
    }

    #[test]
    fn this_version_is_in_the_changelog() {
        assert!(CHANGES.contains(concat!("## ", env!("CARGO_PKG_VERSION"), " (")));
    }
}

#[cfg(test)]
pub fn pretend(version: &str) -> New {
    New { version: version.into(), ..made_up() }
}
