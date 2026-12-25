//! More than one account in Velora. Every account has a file of its own with its chats, its settings and its password,
//! so nothing gets mixed. The first account keeps the file that was always there. All of it stays on this computer.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use eframe::egui::{self, Align2, Id, RichText, Sense, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::app::Velora;
use crate::look::{self, Icon, bold, icon, mix, now, text};
use crate::space::data_dir;
use crate::you::Door;

/// Which account is open, for the files next to its chats.
static OPEN: AtomicU64 = AtomicU64::new(0);

pub fn use_files(id: u64) {
    // (Tests run side by side and share this number.)
    if !cfg!(test) {
        OPEN.store(id, Ordering::Relaxed);
        let _ = std::fs::create_dir_all(own(""));
    }
}

/// A file or folder that belongs to the open account, like its memory.
pub fn own(name: &str) -> PathBuf {
    match OPEN.load(Ordering::Relaxed) {
        0 => data_dir().join(name),
        id => data_dir().join(format!("account-{id}")).join(name),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: u64,
    pub name: String,
    pub ai: String, // the AI it was made with; empty: none
    pub face: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    pub open: u64,
    pub out: bool, // you logged out
    pub all: Vec<Account>,
    #[serde(skip)]
    main: PathBuf, // the file of the first account
    #[serde(skip)]
    pub adding: bool,
    #[serde(skip)]
    pub with: Option<String>, // the AI you picked for a new one; empty: without an AI
}

impl Accounts {
    pub fn load(main: &Path) -> Accounts {
        let list = main.with_extension("accounts.json");
        let mut accounts: Accounts = std::fs::read_to_string(&list).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        accounts.main = main.to_path_buf();
        // Should the list ever get lost, the files of the accounts are still there.
        let start = format!("{}.account-", main.file_stem().unwrap_or_default().to_string_lossy());
        for file in main.parent().and_then(|folder| std::fs::read_dir(folder).ok()).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().to_string();
            let id = name.strip_prefix(&start).and_then(|rest| rest.strip_suffix(".json")).and_then(|id| id.parse().ok());
            if let Some(id) = id.filter(|id| !accounts.all.iter().any(|one| one.id == *id)) {
                let you = crate::space::Saved::load(&file.path()).you;
                accounts.all.push(Account { id, name: if you.is_empty() { format!("Account {}", id + 1) } else { you }, ..Default::default() });
            }
        }
        accounts.all.sort_by_key(|one| one.id);
        if accounts.open != 0 && !accounts.path().is_file() {
            accounts.open = 0;
        }
        accounts
    }

    fn save(&self) {
        let (list, new) = (self.main.with_extension("accounts.json"), self.main.with_extension("accounts.new"));
        if let Ok(text) = serde_json::to_string(self)
            && std::fs::write(&new, text).is_ok()
        {
            let _ = std::fs::rename(new, list);
        }
    }

    /// The file of the open account.
    pub fn path(&self) -> PathBuf {
        if self.open == 0 { self.main.clone() } else { self.main.with_extension(format!("account-{}.json", self.open)) }
    }

    pub fn mine(&self) -> Option<&Account> {
        self.all.iter().find(|one| one.id == self.open)
    }

    /// Writes down how the open account looks now.
    pub fn note(&mut self, name: &str, face: &Option<PathBuf>) {
        if name.is_empty() {
            return;
        }
        let new = Account { id: self.open, name: name.into(), ai: self.mine().map(|one| one.ai.clone()).unwrap_or_default(), face: face.clone() };
        if self.mine() == Some(&new) {
            return;
        }
        self.all.retain(|one| one.id != self.open);
        self.all.push(new);
        self.all.sort_by_key(|one| one.id);
        self.save();
    }
}

impl Velora {
    /// Some chats still get an answer. Another account would stop them.
    pub fn at_work(&self) -> bool {
        self.saved.canvases.iter().flat_map(|canvas| &canvas.cards).any(|card| card.busy())
    }

    /// Goes out of the account. Nothing is deleted, and your AIs stay signed in.
    pub fn log_out(&mut self, adding: bool) {
        let ctx = self.ctx.clone();
        self.take_back(&ctx);
        self.save();
        (self.accounts.out, self.accounts.adding, self.accounts.with) = (true, adding, None);
        self.accounts.save();
        (self.door, self.typed_name, self.lock) = (Door::Unknown, String::new(), Default::default());
    }

    /// Opens an account. One with a password asks for it.
    pub fn open_account(&mut self, id: u64) {
        let ctx = self.ctx.clone();
        self.take_back(&ctx);
        self.save();
        let mut accounts = std::mem::take(&mut self.accounts);
        let same = accounts.open == id;
        (accounts.open, accounts.out, accounts.adding, accounts.with) = (id, false, false, None);
        accounts.save();
        if same {
            self.accounts = accounts;
            self.lock = crate::start::Lock { locked: !self.saved.password.is_empty(), ..Default::default() };
            return;
        }
        // The old one is put away as a whole, with everything that ran in it.
        *self = Velora::with(&ctx, accounts);
        self.splash = None;
        ctx.set_zoom_factor(self.saved.letters);
        if !cfg!(test) {
            self.check_usage(&ctx);
        }
        ctx.request_repaint();
    }

    /// The last step: the account is made and open. `sealed` is the hash of its password, or empty.
    pub fn make_account(&mut self, name: &str, sealed: String) {
        let name: String = name.trim().chars().take(40).collect();
        let ai = self.accounts.with.take().unwrap_or_default();
        // The first one of all takes the file that is there already.
        if self.saved.you.is_empty() {
            (self.accounts.out, self.accounts.adding) = (false, false);
        } else {
            let id = self.accounts.all.iter().map(|one| one.id).max().unwrap_or(0) + 1;
            self.open_account(id);
        }
        (self.saved.you, self.saved.agreed, self.saved.password) = (name.clone(), true, sealed);
        self.lock = Default::default();
        self.typed_name.clear();
        let id = self.accounts.open;
        self.accounts.all.retain(|one| one.id != id);
        self.accounts.all.push(Account { id, name, ai, face: self.saved.face.clone() });
        self.accounts.save();
        self.save();
    }

    /// Who is there? One row for every account.
    pub fn account_rows(&mut self, ui: &mut Ui) {
        let look = now();
        let mut open = None;
        egui::ScrollArea::vertical().id_salt("accounts").max_height(290.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for one in self.accounts.all.clone() {
                let (rect, response) = ui.allocate_exact_size(vec2(300.0, 50.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &one.name));
                let warm = look::warm(ui, &response);
                ui.painter().rect(rect, 11.0, mix(look.raised, look.text, 0.07 * warm), egui::Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
                self.face_of(ui, pos2(rect.left() + 28.0, rect.center().y), 30.0, &one.face, &one.name);
                let name = ui.painter().layout_job(crate::card::cut_job(&one.name, bold(14.0), look.text, 190.0));
                ui.painter().galley(pos2(rect.left() + 54.0, rect.center().y - name.size().y / 2.0), name, look.text);
                if !one.ai.is_empty() {
                    look::ai_mark(ui.painter(), pos2(rect.right() - 24.0, rect.center().y), 17.0, &one.ai);
                }
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    open = Some(one.id);
                }
            }
        });
        if let Some(id) = open {
            self.open_account(id);
        }
    }

    /// Which AI do you sign in with? Every one that is on this computer.
    pub fn pick_rows(&mut self, ui: &mut Ui) {
        let look = now();
        let ready: Vec<(String, String)> = self.ais.iter().filter(|ai| self.here.contains(&ai.key)).map(|ai| (ai.key.clone(), ai.name.clone())).collect();
        let mut picked = None;
        egui::ScrollArea::vertical().id_salt("sign in with").max_height(270.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (key, name) in &ready {
                let (rect, response) = ui.allocate_exact_size(vec2(300.0, 42.0), Sense::click());
                let words = format!("Sign in with {name}");
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
                let warm = look::warm(ui, &response);
                ui.painter().rect(rect, 11.0, mix(look.raised, look.text, 0.07 * warm), egui::Stroke::new(1.0, look.line), egui::StrokeKind::Inside);
                look::ai_mark(ui.painter(), pos2(rect.left() + 26.0, rect.center().y), 18.0, key);
                ui.painter().text(pos2(rect.left() + 50.0, rect.center().y), Align2::LEFT_CENTER, words, bold(13.5), look.text);
                icon(ui.painter(), pos2(rect.right() - 20.0, rect.center().y), 11.0, Icon::Right, look.faint);
                if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    picked = Some(key.clone());
                }
            }
        });
        ui.add_space(10.0);
        if ready.is_empty() {
            ui.label(RichText::new("No AI is on this computer yet. You can add one later.").font(text(12.5)).color(look.dim));
        }
        if look::button(ui, "Only a name and a password", ready.is_empty(), 1.0).clicked() {
            picked = Some(String::new());
        }
        if let Some(key) = picked {
            self.sign_in_with(&key);
        }
    }

    /// Your name, and a password if you want one.
    pub fn name_form(&mut self, ui: &mut Ui) {
        let look = now();
        let must = self.accounts.with.as_deref() == Some(""); // without an AI, the password is the only proof
        ui.add(egui::TextEdit::singleline(&mut self.typed_name).id(Id::unique("typed name")).font(text(13.5)).desired_width(260.0).margin(egui::Margin::symmetric(10, 7)).hint_text("Display name"));
        ui.add_space(3.0);
        let first = crate::start::password_field(ui, "new password", if must { "Password, 6 letters or more" } else { "Password, only if you want one" }, &mut self.lock.first);
        let mut enter = first.lost_focus();
        if must || !self.lock.first.is_empty() {
            ui.add_space(3.0);
            enter |= crate::start::password_field(ui, "same password", "The same password again", &mut self.lock.again).lost_focus();
        }
        let enter = enter && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let (first, again) = (&self.lock.first, &self.lock.again);
        let missing = match () {
            _ if self.typed_name.trim().is_empty() => "A name is missing",
            _ if !must && first.is_empty() => "",
            _ if first.chars().count() < crate::start::SHORTEST => "The password is too short",
            _ if first != again => "The passwords are not the same",
            _ => "",
        };
        ui.add_space(10.0);
        let make = ui.add_enabled_ui(missing.is_empty(), |ui| crate::you::wide_button(ui, "Make the account")).inner;
        ui.label(RichText::new(if first.is_empty() && !must { "" } else { missing }).font(text(12.0)).color(look.faint));
        if (make || enter) && missing.is_empty() {
            let sealed = if first.is_empty() { Some(String::new()) } else { crate::start::seal(first) };
            if let Some(sealed) = sealed {
                self.make_account(&self.typed_name.clone(), sealed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::Kind;

    #[test]
    fn every_account_has_its_own_chats_and_password() {
        let folder = data_dir().join("accounts-test");
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let main = folder.join("canvases.json");
        let ctx = egui::Context::default();
        let mut app = Velora::new(&ctx, main.clone());
        app.accounts.with = Some("claude".into());
        app.make_account(" Sunny ", String::new());
        assert_eq!((app.saved.you.as_str(), app.accounts.open), ("Sunny", 0), "the first one takes the old file");
        app.add(Kind::Chat, "claude", pos2(0.0, 0.0));

        // A second one, made with another AI and with a password.
        app.log_out(true);
        app.accounts.with = Some("codex".into());
        app.make_account("Work", crate::start::seal("secret1").unwrap());
        assert_eq!((app.saved.you.as_str(), app.accounts.open), ("Work", 1));
        assert!(app.canvas().cards.is_empty(), "it starts empty");
        app.add(Kind::Chat, "codex", pos2(0.0, 0.0));
        app.add(Kind::Note, "", pos2(900.0, 0.0));

        app.open_account(0);
        assert_eq!((app.canvas().cards.len(), app.lock.locked, app.saved.you.as_str()), (1, false, "Sunny"));
        app.open_account(1);
        assert_eq!((app.canvas().cards.len(), app.lock.locked, app.saved.you.as_str()), (2, true, "Work"));
        // Logging out and in again asks for the password too.
        app.lock.locked = false;
        app.log_out(false);
        app.open_account(1);
        assert!(app.lock.locked && !app.accounts.out);

        // Closed while logged out: it asks who is there. And a lost list is found again.
        app.log_out(false);
        let app = Velora::new(&ctx, main.clone());
        assert!(app.accounts.out && app.accounts.open == 1);
        assert_eq!(app.accounts.all.iter().map(|one| (one.name.as_str(), one.ai.as_str())).collect::<Vec<_>>(), [("Sunny", "claude"), ("Work", "codex")]);
        std::fs::remove_file(main.with_extension("accounts.json")).unwrap();
        let app = Velora::new(&ctx, main);
        assert_eq!(app.saved.you, "Sunny");
        assert_eq!(app.accounts.all.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Sunny", "Work"]);
    }
}
