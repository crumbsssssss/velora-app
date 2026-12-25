//! Puts Velora on a Windows computer, and takes it off again. The same program does both: a copy that is called
//! "...Setup.exe" (or gets `--setup`) shows the setup, and `--uninstall` takes it away.
//! Everything is for your own user account, so Windows never has to ask for an administrator.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use eframe::egui::{self, Align, Layout, RichText, Sense, Ui, Vec2};

use crate::ai::quiet;
use crate::look::{self, RED, bold, now, text};

pub const APP_ID: &str = "Crumbs.VeloraCanvas"; // not the one of Velora Terminal
const PROGRAM: &str = "velora-canvas.exe";
const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\VeloraCanvas";

#[derive(Clone, Copy, PartialEq)]
pub enum Job {
    Install,
    Uninstall,
}

/// What this start of the program is for. None: just open Velora.
pub fn job(args: &[String]) -> Option<Job> {
    if !cfg!(windows) {
        return None;
    }
    let me = std::env::current_exe().ok()?.file_stem()?.to_string_lossy().to_lowercase();
    match args.first().map(String::as_str) {
        Some("--uninstall") => Some(Job::Uninstall),
        Some("--setup") => Some(Job::Install),
        _ if me.contains("setup") => Some(Job::Install),
        _ => None,
    }
}

fn folder() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Programs").join("Velora Canvas")
}

/// Did the setup tell Windows about Velora? Then its messages can have its name and logo.
pub fn known_to_windows() -> bool {
    std::env::current_exe().is_ok_and(|me| me.parent() == Some(folder().as_path()))
}

pub fn registry(args: &[&str]) -> bool {
    quiet(Command::new("reg").args(args)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|done| done.success())
}

pub fn powershell(script: &str, values: &[(&str, &Path)]) -> bool {
    let mut command = Command::new("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]).envs(values.iter().map(|(name, value)| (name, value)));
    quiet(&mut command).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|done| done.success())
}

/// (A shortcut called Velora that belongs to something else is left alone; ours then gets a longer name.)
const LINKS: &str = r#"
$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject WScript.Shell
$places = @([Environment]::GetFolderPath('Programs'))
if ($env:VELORA_DESK) { $places += [Environment]::GetFolderPath('Desktop') }
foreach ($place in $places) {
    $path = Join-Path $place 'Velora.lnk'
    if ((Test-Path $path) -and ($shell.CreateShortcut($path).TargetPath -ne $env:VELORA_EXE)) { $path = Join-Path $place 'Velora Canvas.lnk' }
    $link = $shell.CreateShortcut($path)
    $link.TargetPath = $env:VELORA_EXE
    $link.WorkingDirectory = $env:USERPROFILE
    $link.Description = 'All your AI chats on one canvas'
    $link.Save()
}"#;

const UNLINK: &str = r#"
$shell = New-Object -ComObject WScript.Shell
foreach ($place in [Environment]::GetFolderPath('Programs'), [Environment]::GetFolderPath('Desktop')) {
    foreach ($name in 'Velora.lnk', 'Velora Canvas.lnk') {
        $path = Join-Path $place $name
        if ((Test-Path $path) -and ($shell.CreateShortcut($path).TargetPath -eq $env:VELORA_EXE)) { Remove-Item $path }
    }
}"#;

/// A program can't delete itself while it runs, so this waits until it is closed.
const LAST: &str = r#"
Wait-Process -Id $env:VELORA_ID -Timeout 60 -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $env:VELORA_EXE -Force
if (-not (Get-ChildItem -LiteralPath $env:VELORA_FOLDER)) { Remove-Item -LiteralPath $env:VELORA_FOLDER }"#;

fn install(desktop: bool) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    let (folder, exe) = (folder(), folder().join(PROGRAM));
    std::fs::create_dir_all(&folder).map_err(|error| format!("Could not make the folder: {error}"))?;
    if me != exe {
        std::fs::copy(&me, &exe).map_err(|error| format!("Velora is still open. Close it and try again. ({error})"))?;
    }
    let mut links = vec![("VELORA_EXE", exe.as_path())];
    if desktop {
        links.push(("VELORA_DESK", Path::new("yes")));
    }
    if !powershell(LINKS, &links) {
        return Err("Velora is there, but the shortcut didn't work.".into());
    }
    // In the colours of the theme you had, if Velora was here before.
    let had = crate::space::Saved::load(&crate::space::data_dir().join("canvases.json"));
    look::mix_theme(had.theme_own);
    look::wear(had.coat, had.coat_own);
    look::pick(had.fabric);
    crate::dress::shortcuts(&exe);
    let size = std::fs::metadata(&exe).map_or(0, |data| data.len() / 1024).to_string();
    let program = exe.display().to_string();
    let remove = format!("\"{program}\" --uninstall");
    let place = folder.display().to_string();
    let values = [
        ("DisplayName", "REG_SZ", "Velora"),
        ("DisplayVersion", "REG_SZ", env!("CARGO_PKG_VERSION")),
        ("DisplayIcon", "REG_SZ", &program),
        ("Publisher", "REG_SZ", "Crumbs"),
        ("InstallLocation", "REG_SZ", &place),
        ("UninstallString", "REG_SZ", &remove),
        ("EstimatedSize", "REG_DWORD", &size),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ];
    let mut fine = values.iter().all(|(name, kind, value)| registry(&["add", KEY, "/v", name, "/t", kind, "/d", value, "/f"]));
    let id = format!(r"HKCU\Software\Classes\AppUserModelId\{APP_ID}");
    fine &= registry(&["add", &id, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Velora", "/f"]);
    let logo = folder.join("velora.png");
    let _ = std::fs::write(&logo, include_bytes!("../assets/velora-app.png"));
    registry(&["add", &id, "/v", "IconUri", "/t", "REG_SZ", "/d", &logo.display().to_string(), "/f"]);
    if fine { Ok(()) } else { Err("Velora is there, but it isn't in the list of apps in the Windows settings.".into()) }
}

/// Without a window: `--install` puts Velora here with a shortcut on the desktop. `--update 123` waits until the
/// Velora with that number is closed, takes its place and opens again. False: this start is for something else.
pub fn by_itself(args: &[String]) -> Option<bool> {
    if !cfg!(windows) {
        return None;
    }
    match args {
        [flag] if flag == "--install" => Some(install(true).is_ok()),
        [flag, id] if flag == "--update" && id.parse::<u32>().is_ok() => {
            // Two Veloras at once would write over each other's chats: while the old one is open, nothing happens.
            const WAIT: &str = "Wait-Process -Id $env:VELORA_ID -Timeout 60 -ErrorAction SilentlyContinue; if (Get-Process -Id $env:VELORA_ID -ErrorAction SilentlyContinue) { exit 1 }; exit 0";
            if !powershell(WAIT, &[("VELORA_ID", Path::new(id))]) {
                return Some(false);
            }
            // From here on nobody can open Velora until the new one is in its place.
            let only = crate::once::wait(std::time::Duration::from_secs(30));
            if only.is_none() {
                return Some(false);
            }
            // (Windows needs a moment until the old file is free.)
            let mut why = String::new();
            let done = (0..40).any(|_| match install(false) {
                Ok(()) => true,
                Err(error) => {
                    why = error;
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    false
                }
            });
            let note = crate::space::data_dir().join("update.txt");
            let _ = if done { std::fs::write(note, "The update worked.") } else { std::fs::write(note, format!("The update didn't work: {why}")) };
            drop(only);
            // When it didn't work, the old one is still there and opens again.
            Some(Command::new(folder().join(PROGRAM)).spawn().is_ok() && done)
        }
        _ => None,
    }
}

fn uninstall(data: bool) -> Result<(), String> {
    let (folder, exe) = (folder(), folder().join(PROGRAM));
    powershell(UNLINK, &[("VELORA_EXE", &exe)]);
    registry(&["delete", KEY, "/f"]);
    registry(&["delete", &format!(r"HKCU\Software\Classes\AppUserModelId\{APP_ID}"), "/f"]);
    let _ = std::fs::remove_file(folder.join("velora.png"));
    if data {
        std::fs::remove_dir_all(crate::space::data_dir()).map_err(|error| format!("Not all of your chats could be deleted: {error}"))?;
    }
    let id = std::process::id().to_string();
    let mut last = Command::new("powershell");
    last.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", LAST]).env("VELORA_ID", id).env("VELORA_EXE", &exe).env("VELORA_FOLDER", &folder).current_dir(std::env::temp_dir());
    quiet(&mut last).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|error| error.to_string())?;
    Ok(())
}

/// The small window of the setup.
pub struct Setup {
    job: Job,
    desktop: bool,
    data: bool,
    result: Option<Result<(), String>>,
    terms: bool,
}

impl Setup {
    pub fn new(ctx: &egui::Context, job: Job) -> Setup {
        look::fonts(ctx);
        look::use_fabric(ctx, 0);
        // The tick boxes need an edge on this empty page.
        ctx.all_styles_mut(|style| style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, now().faint));
        Setup { job, desktop: true, data: false, result: None, terms: false }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let look = now();
        let mut close = false;
        ui.painter().rect_filled(ui.max_rect().expand(40.0), 0.0, look.back);
        if self.terms {
            ui.horizontal(|ui| {
                if look::button(ui, "Back", false, 1.0).clicked() {
                    self.terms = false;
                }
            });
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| crate::card::markdown(ui, &format!("{}\n\n{}", crate::help::TERMS, crate::help::PRIVACY), 1.0, &mut Default::default(), &mut Vec::new()));
            return;
        }
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            ui.add_space(18.0);
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::click());
            look::pet(ui, rect, &response);
            ui.add_space(10.0);
            let done = self.result.as_ref().is_some_and(Result::is_ok);
            let (title, words) = match (self.job, done) {
                (Job::Install, false) => ("Velora", "All your AI chats on one canvas. Free and open source."),
                (Job::Install, true) => ("Velora is ready", "You find it in the Start menu."),
                (Job::Uninstall, false) => ("Remove Velora?", "The AI programs themselves, like Claude Code, stay on your computer."),
                (Job::Uninstall, true) => ("Velora is removed", "Thank you for trying it."),
            };
            ui.label(RichText::new(title).font(bold(22.0)).color(look.text));
            ui.label(RichText::new(words).font(text(13.5)).color(look.dim));
            ui.add_space(16.0);
            if let Some(Err(why)) = &self.result {
                ui.add(egui::Label::new(RichText::new(why).font(text(13.0)).color(RED)).wrap());
                ui.add_space(6.0);
            }
            match (self.job, done) {
                (Job::Install, false) => {
                    ui.allocate_ui(egui::vec2(236.0, 28.0), |ui| crate::everyone::tick(ui, "Also put it on the desktop", "", "", &mut self.desktop));
                    ui.add_space(12.0);
                    if look::button(ui, "Install", true, 1.15).clicked() {
                        self.result = Some(install(self.desktop));
                    }
                    ui.add_space(12.0);
                    if ui.link(RichText::new("By installing you agree to the terms and the privacy policy").font(text(12.0)).color(look.dim)).clicked() {
                        self.terms = true;
                    }
                }
                (Job::Install, true) => {
                    if look::button(ui, "Open Velora", true, 1.15).clicked() {
                        let _ = Command::new(folder().join(PROGRAM)).current_dir(crate::ai::home()).spawn();
                        close = true;
                    }
                }
                (Job::Uninstall, false) => {
                    ui.allocate_ui(egui::vec2(236.0, 28.0), |ui| crate::everyone::tick(ui, "Also delete my chats and notes", "", "", &mut self.data));
                    if self.data {
                        ui.label(RichText::new("They can't be brought back after that.").font(text(12.5)).color(RED));
                    }
                    ui.add_space(12.0);
                    if look::button(ui, "Remove", true, 1.15).clicked() {
                        self.result = Some(uninstall(self.data));
                    }
                }
                (Job::Uninstall, true) => close = look::button(ui, "Close", true, 1.15).clicked(),
            }
        });
        if close {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for Setup {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let inside = ui.max_rect().shrink(18.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| self.draw(ui));
        });
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "installs Velora for real and takes it off again; only when it isn't installed"]
    fn comes_and_goes() {
        let exe = folder().join(PROGRAM);
        assert!(!exe.exists(), "Velora is installed here, so this test leaves it alone");
        install(false).unwrap();
        let link = || powershell("$s=New-Object -ComObject WScript.Shell; foreach($n in 'Velora.lnk','Velora Canvas.lnk'){ $p=Join-Path ([Environment]::GetFolderPath('Programs')) $n; if((Test-Path $p) -and $s.CreateShortcut($p).TargetPath -eq $env:VELORA_EXE){ exit 0 } }; exit 1", &[("VELORA_EXE", &exe)]);
        assert!(exe.is_file() && registry(&["query", KEY]) && link());
        uninstall(false).unwrap();
        assert!(!registry(&["query", KEY]) && !link());
    }
}
