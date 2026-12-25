//! Velora: an endless canvas for all your AI chats.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod acp;
mod addons;
mod ai;
mod app;
mod approve;
mod card;
mod chat;
mod chats;
mod claude;
mod codex;
mod help;
mod helper;
mod know;
mod live;
mod look;
mod news;
mod once;
mod pages;
#[cfg(test)]
mod pictures;
mod rights;
mod route;
mod setup;
mod share;
mod shell;
mod space;
mod everyone;
mod team;
mod flow;
mod free;
mod guard;
mod split;
mod start;
mod widget;
mod wires;
mod talk;
mod term;
mod undo;
mod dress;
mod update;
mod search;
mod menu;
mod boxes;
mod scene;
mod things;
mod later;
mod usage;
mod away;
mod best;
mod change;
mod draw;
mod preview;
mod media;
mod more;
mod paste;
mod panel;
mod you;
mod tour;

use eframe::egui;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, card, file] = &args[..]
        && flag == "--talk"
    {
        talk::serve(card.parse().unwrap_or(0), file);
        return Ok(());
    }
    if let Some(done) = setup::by_itself(&args) {
        std::process::exit(if done { 0 } else { 1 });
    }
    if let Some(job) = setup::job(&args) {
        let window = egui::ViewportBuilder::default().with_title("Velora").with_icon(look::window_icon()).with_inner_size([520.0, 420.0]).with_resizable(false);
        return eframe::run_native("velora-canvas-setup", eframe::NativeOptions { viewport: window, centered: true, ..Default::default() }, Box::new(move |cc| Ok(Box::new(setup::Setup::new(&cc.egui_ctx, job)))));
    }
    // (It lives until the window is closed.)
    let Some(_only) = once::only() else { return Ok(()) };
    // The window starts with the logo of your theme.
    let saved = space::data_dir().join("canvases.json");
    let had = space::Saved::load(&accounts::Accounts::load(&saved).path());
    look::mix_theme(had.theme_own);
    look::wear(had.coat, had.coat_own);
    look::pick(had.fabric);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Velora").with_icon(look::window_icon()).with_app_id("velora-canvas").with_inner_size([1360.0, 860.0]).with_min_inner_size([760.0, 480.0]).with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("velora-canvas", options, Box::new(|cc| {
        let mut app = app::Velora::new(&cc.egui_ctx, saved);
        app.check_usage(&cc.egui_ctx);
        Ok(Box::new(app))
    }))
}

