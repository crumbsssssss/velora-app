//! How Velora looks: its colours ("fabrics"), letters, small drawn icons, and text with **bold** and `code`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

#[derive(Clone, Copy)]
pub struct Fabric {
    pub name: &'static str,
    pub back: Color32,  // the canvas
    pub side: Color32,  // the sidebar
    pub card: Color32,
    pub raised: Color32, // things on a card: your messages, the box you type in
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub main: Color32, // the one button that matters
    pub high: Color32, // what you picked
    pub glow: [Color32; 4], // from light to dark: the mascot, the logo and the outline of a picked chat
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const FABRICS: [Fabric; 12] = [
    // Two calm greys, white letters, and the cream of the logo as the only accent.
    Fabric { name: "Velora", back: rgb(0x1A1B1E), side: rgb(0x131416), card: rgb(0x1B1C1F), raised: rgb(0x27282B), line: rgb(0x2E2F33), text: rgb(0xF0F0F1), dim: rgb(0xABACB1), faint: rgb(0x7B7C82), main: rgb(0xECECEE), high: rgb(0xD6D7DB), glow: glow(0xFFD98F, 0xFFA24F, 0xFA6532, 0xC9283A) },
    // The main colours of Velora Terminal: black, greys, salmon, and light blue for what you picked.
    Fabric { name: "Terminal", back: rgb(0x0C0C0C), side: rgb(0x0C0C0C), card: rgb(0x161616), raised: rgb(0x242424), line: rgb(0x373737), text: rgb(0xDDDDDD), dim: rgb(0xA0A0A0), faint: rgb(0x767676), main: rgb(0xD77757), high: rgb(0xB1B9F9), glow: glow(0xF7C3A8, 0xE8906E, 0xD77757, 0xA3452C) },
    Fabric { name: "Wine", back: rgb(0x140E11), side: rgb(0x110C0E), card: rgb(0x1D1519), raised: rgb(0x2B2026), line: rgb(0x3D2E35), text: rgb(0xF1E9E4), dim: rgb(0xB3A3A5), faint: rgb(0x7D6C70), main: rgb(0xEEDFCB), high: rgb(0xEEDFCB), glow: glow(0xF7C2C9, 0xE0738E, 0xB63A5E, 0x7A1F45) },
    Fabric { name: "Graphite", back: rgb(0x111214), side: rgb(0x0D0E10), card: rgb(0x191B1E), raised: rgb(0x26292E), line: rgb(0x34383F), text: rgb(0xECECEA), dim: rgb(0xA6A8AC), faint: rgb(0x72757B), main: rgb(0xE6E3DA), high: rgb(0xE6E3DA), glow: glow(0xE6EAF2, 0xAEB8CB, 0x7886A3, 0x4C5874) },
    // Smooth cool greys with a deep blue outline.
    Fabric { name: "Midnight", back: rgb(0x1B1C20), side: rgb(0x151619), card: rgb(0x1D1E22), raised: rgb(0x292A2F), line: rgb(0x33343A), text: rgb(0xF0F1F4), dim: rgb(0xAAACB4), faint: rgb(0x787B85), main: rgb(0xE4E5E9), high: rgb(0xD2D4DA), glow: glow(0xB9C4FF, 0x6F83FF, 0x3E4DE6, 0x272F9E) },
    Fabric { name: "Moss", back: rgb(0x0E1210), side: rgb(0x0B0E0C), card: rgb(0x161C18), raised: rgb(0x222B25), line: rgb(0x303C34), text: rgb(0xEAEEE6), dim: rgb(0xA3AFA5), faint: rgb(0x6C7A70), main: rgb(0xE3E8D2), high: rgb(0xE3E8D2), glow: glow(0xD3F0C4, 0x86CB8E, 0x44995F, 0x1F6650) },
    // These come with a wallpaper that moves: see scene.rs.
    Fabric { name: "Christmas", back: rgb(0x101B2E), side: rgb(0x0C1424), card: rgb(0x16233A), raised: rgb(0x22324E), line: rgb(0x314463), text: rgb(0xF6F1EA), dim: rgb(0xB4BED0), faint: rgb(0x7C8AA3), main: rgb(0xE5484D), high: rgb(0xF4C95D), glow: glow(0xFFF3E6, 0xF0555A, 0xD3222F, 0x1F8A4C) },
    Fabric { name: "Ocean", back: rgb(0x08202E), side: rgb(0x061824), card: rgb(0x0D2A3A), raised: rgb(0x173B4E), line: rgb(0x255067), text: rgb(0xE8F4F5), dim: rgb(0x9DBCC6), faint: rgb(0x64889A), main: rgb(0x6FD6D0), high: rgb(0x8CE6DC), glow: glow(0xD6FFF2, 0x5FD9D2, 0x1F92C4, 0x12407F) },
    Fabric { name: "Sunset", back: rgb(0x24152F), side: rgb(0x1C1026), card: rgb(0x2F1C3B), raised: rgb(0x42294D), line: rgb(0x593A63), text: rgb(0xFBEFE6), dim: rgb(0xC9AEBB), faint: rgb(0x93758A), main: rgb(0xFFB066), high: rgb(0xFFC98A), glow: glow(0xFFE9A8, 0xFFA95E, 0xEF5B6B, 0x7A2E78) },
    Fabric { name: "Sakura", back: rgb(0x2B1A2B), side: rgb(0x221422), card: rgb(0x372337), raised: rgb(0x4B314A), line: rgb(0x633F5F), text: rgb(0xFCEFF2), dim: rgb(0xD2B0C0), faint: rgb(0x9A788C), main: rgb(0xF9B4C8), high: rgb(0xFFCAD8), glow: glow(0xFFF0F2, 0xFFB9CC, 0xEE7FA5, 0x9C3F74) },
    Fabric { name: "Galaxy", back: rgb(0x0E0A20), side: rgb(0x0A0718), card: rgb(0x17112F), raised: rgb(0x241B45), line: rgb(0x37295F), text: rgb(0xEFEBFB), dim: rgb(0xAFA5CF), faint: rgb(0x7A6FA0), main: rgb(0xB79CFF), high: rgb(0xCDB8FF), glow: glow(0xFFD0EE, 0xC18BFF, 0x6B5BF0, 0x2A2590) },
    Fabric { name: "Aurora", back: rgb(0x081721), side: rgb(0x06111A), card: rgb(0x0E222E), raised: rgb(0x183441), line: rgb(0x264A57), text: rgb(0xE9F6F0), dim: rgb(0x9EBDB8), faint: rgb(0x648783), main: rgb(0x6FF0B4), high: rgb(0x93F7CB), glow: glow(0xD9FFD6, 0x62F0B0, 0x25AFC0, 0x5B3FC4) },
];

/// Claude's own orange, for its limits.
pub const CLAUDE: Color32 = rgb(0xD97757);
/// Colours you can give a chat.
pub const TINTS: [Color32; 6] = [rgb(0xE3C797), rgb(0x8FC79A), rgb(0x6FC3C3), rgb(0x8E9BF2), rgb(0xC58BE0), rgb(0xE98BA0)];
/// What thinks is blue, for every AI.
pub const BLUE: Color32 = Color32::from_rgb(140, 170, 255);
pub const RED: Color32 = rgb(0xEB7B78);
pub const GREEN: Color32 = rgb(0x86C495);

/// The number of the theme with your own colours. (Far away, so that new themes don't take its place.)
pub const OWN_THEME: usize = 99;
static MIXED: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

/// Your own three colours: the background, the buttons, and the outline.
pub fn mix_theme(own: [[u8; 3]; 3]) {
    for (to, [r, g, b]) in MIXED.iter().zip(own) {
        to.store(u32::from_be_bytes([0, r, g, b]), Ordering::Relaxed);
    }
}

pub fn theme(number: usize) -> Fabric {
    if number != OWN_THEME {
        return FABRICS[number.min(FABRICS.len() - 1)];
    }
    let [back, main, edge] = [0, 1, 2].map(|at| rgb(MIXED[at].load(Ordering::Relaxed)));
    // The letters follow the background, so you can always read them.
    let light = back.r() as f32 * 0.3 + back.g() as f32 * 0.59 + back.b() as f32 * 0.11 > 135.0;
    let text = if light { rgb(0x17181B) } else { rgb(0xF2F2F3) };
    let far = |t: f32| mix(back, text, t);
    Fabric {
        name: "Your own",
        back,
        side: if light { far(0.05) } else { mix(back, Color32::BLACK, 0.24) },
        card: if light { mix(back, Color32::WHITE, 0.5) } else { far(0.012) },
        raised: far(0.07),
        line: far(0.13),
        text,
        dim: far(0.68),
        faint: far(0.45),
        main,
        high: main,
        glow: [mix(edge, Color32::WHITE, 0.55), mix(edge, Color32::WHITE, 0.2), edge, mix(edge, Color32::BLACK, 0.4)],
    }
}

static PICKED: AtomicUsize = AtomicUsize::new(0);
static COAT: AtomicUsize = AtomicUsize::new(0);
static OWN: AtomicU64 = AtomicU64::new(0);

/// Colours for the mascot. The first one is that of the theme, and after the last one come your own two.
pub const COATS: [(&str, [Color32; 4]); 9] = [
    ("Like the theme", glow(0, 0, 0, 0)),
    ("Sunrise", glow(0xFFD98F, 0xFFA24F, 0xFA6532, 0xC9283A)),
    ("Candy", glow(0xFFF3E6, 0xF0555A, 0xD3222F, 0x1F8A4C)),
    ("Ocean", glow(0xD6FFF2, 0x5FD9D2, 0x1F92C4, 0x12407F)),
    ("Grape", glow(0xF3D3FF, 0xC58BFF, 0x8A4DF0, 0x43209E)),
    ("Mint", glow(0xEAFFD9, 0x9BEBA6, 0x3DBE86, 0x14715F)),
    ("Berry", glow(0xFFD9E4, 0xFF8FB3, 0xE8447F, 0x8A1D66)),
    ("Lemon", glow(0xFFFBD0, 0xFFE66B, 0xF7B52C, 0xBF6B12)),
    ("Ice", glow(0xFFFFFF, 0xD6E8FA, 0x93B8E4, 0x4A6AA8)),
];
/// The place of your own two colours in the list.
pub const OWN_COAT: usize = COATS.len();

pub fn coat() -> usize {
    COAT.load(Ordering::Relaxed)
}

/// Dresses the mascot. `own`: your two colours, light and dark.
pub fn wear(number: usize, own: [[u8; 3]; 2]) {
    COAT.store(number, Ordering::Relaxed);
    let all = own.iter().flatten().fold(0, |all, part| all << 8 | *part as u64);
    OWN.store(all, Ordering::Relaxed);
}

/// What the creature looks like in a coat.
#[derive(Clone, Copy)]
struct Worn {
    glow: [Color32; 4],
    eyes: Color32,
    stripes: bool,
    hat: bool,
}

fn worn(coat: usize) -> Worn {
    let theme = theme(picked());
    let christmas = theme.name == "Christmas";
    let glow = match coat {
        0 => theme.glow,
        OWN_COAT.. => {
            let own = OWN.load(Ordering::Relaxed);
            let (a, b) = (rgb((own >> 24) as u32 & 0xFF_FFFF), rgb(own as u32 & 0xFF_FFFF));
            [a, mix(a, b, 0.33), mix(a, b, 0.7), b]
        }
        _ => COATS[coat].1,
    };
    let first = coat == 1 || (coat == 0 && theme.name == FABRICS[0].name);
    Worn { glow, eyes: if first { rgb(0x32110F) } else { mix(glow[3], Color32::BLACK, 0.75) }, stripes: coat == 2 || (coat == 0 && christmas), hat: christmas || coat == 2 }
}

/// The colours that are used now.
pub fn now() -> Fabric {
    let fabric = theme(picked());
    if coat() == 0 { fabric } else { Fabric { glow: worn(coat()).glow, ..fabric } }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let part = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(part(a.r(), b.r()), part(a.g(), b.g()), part(a.b(), b.b()))
}

/// The number of the theme you picked.
pub fn picked() -> usize {
    PICKED.load(Ordering::Relaxed)
}

pub fn pick(number: usize) {
    PICKED.store(number, Ordering::Relaxed);
}

pub fn use_fabric(ctx: &egui::Context, number: usize) {
    pick(number);
    let look = now();
    ctx.set_theme(egui::Theme::Dark);
    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Icon(Some(Arc::new(window_icon()))));
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(look.text);
        v.panel_fill = look.side;
        v.window_fill = mix(look.side, look.raised, 0.8);
        v.window_stroke = Stroke::new(1.0, look.line);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = look.raised;
        v.selection.bg_fill = mix(look.raised, look.high, 0.3);
        v.selection.stroke = Stroke::new(1.0, look.dim); // also the frame of the field you type in
        v.popup_shadow = egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(130) };
        v.window_shadow = v.popup_shadow;
        for (state, fill) in [(&mut v.widgets.inactive, look.raised), (&mut v.widgets.hovered, mix(look.raised, look.text, 0.08)), (&mut v.widgets.active, mix(look.raised, look.text, 0.14)), (&mut v.widgets.open, look.raised)] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::NONE;
            state.fg_stroke = Stroke::new(1.0, look.text);
            state.corner_radius = CornerRadius::same(8);
            state.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, look.line);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, look.dim);
        v.text_cursor.stroke = Stroke::new(1.5, look.main);
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.menu_margin = egui::Margin::same(8);
        style.spacing.scroll = egui::style::ScrollStyle { handle_min_length: 40.0, floating_width: 5.0, ..egui::style::ScrollStyle::thin() };
        // (Else the words are pulled back like a rubber band when a chat gets another length, as when you zoom.)
        style.spacing.scroll.kinetic.rubber_band = false;
        style.interaction.selectable_labels = true;
        // Only for people who build egui itself: it draws orange lines at sizes that zooming makes normal.
        #[cfg(debug_assertions)]
        {
            style.debug.show_unaligned = false;
        }
        style.text_styles = [
            (egui::TextStyle::Small, FontId::proportional(11.5)),
            (egui::TextStyle::Body, FontId::proportional(13.5)),
            (egui::TextStyle::Button, FontId::proportional(13.5)),
            (egui::TextStyle::Heading, bold(19.0)),
            (egui::TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
    });
}

/// Uses the letters of your system when they are there; else the ones built in to egui.
pub fn fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let folder = std::env::var_os("WINDIR").map(|dir| std::path::PathBuf::from(dir).join("Fonts")).unwrap_or_default();
    let mut add = |name: &str, file: &str, family: FontFamily| {
        let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        let list = fonts.families.entry(family).or_insert(fallback);
        if let Ok(bytes) = std::fs::read(folder.join(file)) {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
            list.insert(0, name.into());
        }
    };
    add("bold", "seguisb.ttf", FontFamily::Name("bold".into()));
    add("title", "seguisb.ttf", FontFamily::Name("title".into()));
    add("text", "segoeui.ttf", FontFamily::Proportional);
    add("code", "CascadiaMono.ttf", FontFamily::Monospace);
    // Windows 11 has a newer, nicer cut of the same letters: one file that can be any weight.
    if let Ok(bytes) = std::fs::read(folder.join("SegUIVar.ttf")) {
        let bytes: std::borrow::Cow<'static, [u8]> = bytes.into();
        for (name, family, weight, size) in [("new text", FontFamily::Proportional, 400.0, 10.5), ("new bold", FontFamily::Name("bold".into()), 600.0, 12.0), ("new title", FontFamily::Name("title".into()), 640.0, 30.0)] {
            let mut data = FontData::from_owned(bytes.to_vec());
            data.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", weight), (b"opsz", size)]);
            fonts.font_data.insert(name.into(), Arc::new(data));
            fonts.families.entry(family).or_default().insert(0, name.into());
        }
    }
    // Emojis in colour, from your system. They come after the real letters, so a normal 1 stays a normal 1.
    if let Ok(bytes) = std::fs::read(folder.join("seguiemj.ttf")) {
        fonts.font_data.insert("emoji".into(), Arc::new(FontData::from_owned(bytes)));
        for list in fonts.families.values_mut() {
            let at = list.iter().position(|name| ["Ubuntu-Light", "Hack", "egui-icons", "NotoEmoji-Regular"].contains(&name.as_str())).unwrap_or(list.len());
            list.insert(at, "emoji".into());
        }
    }
    fonts.font_data.insert("logos".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/ai-logos.ttf"))));
    fonts.families.insert(FontFamily::Name("logos".into()), vec!["logos".into()]);
    ctx.set_fonts(fonts);
}

/// The logo of an AI in the grey of the theme, or its first letter when there is none.
pub fn ai_sign(key: &str) -> Sign {
    let letter = Sign::Letter(key.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_ascii_uppercase());
    let logo = match key {
        "claude" => 57442,
        "codex" => 57712,
        "gemini" => 57534,
        "grok" => 57560,
        "copilot" => 57466,
        "cursor" => 57479,
        "qwen" => 57749,
        "kimi" => 57605,
        "vibe" => 57678,
        "goose" => 57554,
        "cline" => 57444,
        "hermes" => 57698,
        _ => return letter,
    };
    char::from_u32(logo).map_or(letter, Sign::Logo)
}

fn ai_logo(painter: &Painter, at: Pos2, size: f32, logo: char, color: Color32) {
    let galley = painter.layout_no_wrap(logo.into(), FontId::new(size, FontFamily::Name("logos".into())), color);
    // In the middle of what is drawn, not of the line.
    painter.galley(at - galley.mesh_bounds.center().to_vec2(), galley, color);
}

/// A small tile with a letter, as big as the logos.
fn ai_letter(painter: &Painter, at: Pos2, size: f32, letter: char, color: Color32) {
    painter.rect_filled(Rect::from_center_size(at, Vec2::splat(size * 0.94)), size * 0.26, color);
    let galley = painter.layout_no_wrap(letter.into(), bold(size * 0.66), now().back);
    painter.galley(at - galley.mesh_bounds.center().to_vec2(), galley, now().back);
}

/// The sign of an AI in front of its name, outside of a menu.
pub fn show_sign(ui: &mut Ui, sign: &Sign) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
    paint_sign(ui.painter(), rect.center(), 18.0, sign, mix(now().dim, now().text, 0.4));
}

/// The logo of an AI in plain grey, somewhere in a row.
pub fn ai_mark(painter: &Painter, at: Pos2, size: f32, key: &str) {
    paint_sign(painter, at, size, &ai_sign(key), mix(now().dim, now().text, 0.4));
}

pub fn paint_sign(painter: &Painter, at: Pos2, size: f32, sign: &Sign, color: Color32) {
    match sign {
        Sign::Logo(logo) => ai_logo(painter, at, size, *logo, color),
        Sign::Letter(letter) => ai_letter(painter, at, size, *letter, color),
        _ => {}
    }
}

pub fn text(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
/// For the few big words.
pub fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Plus,
    Minus,
    Close,
    Chat,
    Canvas,
    Note,
    Command,
    Sidebar,
    Undo,
    Redo,
    Fit,
    Map,
    Tidy,
    Tasks,
    Check,
    Gear,
    Help,
    Send,
    Stop,
    Image,
    Folder,
    Grow,
    Search,
    Down,
    Right,
    Link,
    Plug,
    Copy,
    Pencil,
    Again,
    Vault,
    Trash,
    Half,
    Keys,
    Layers,
    Chart,
    Chip,
    Lock,
    Clock,
    Square,
    Squares,
    More,
    Fold,
    Back,
    Forward,
    Up,
    Team,
    Arrow,
    Circle,
    Eraser,
    Play,
    Pause,
    Before,
    After,
    Cards,
    Widgets,
    Sand,
    Who,
    Timer,
    Calendar,
    Bolt,
    Git,
    Star,
    Music,
    Sun,
    Pulse,
    Film,
    Pet,
}

/// How much the mouse is on something, from 0 to 1. It gets there softly.
pub fn warm(ui: &Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(response.id.with("warm"), (response.hovered() || response.has_focus()) && ui.is_enabled(), 0.18)
}

/// How far a button is pressed in, from 0 to 1.
pub fn pressed(ui: &Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(response.id.with("pressed"), response.is_pointer_button_down_on(), 0.08)
}

/// An icon that moves in its own way when the mouse comes: a gear turns, a bin shakes, an arrow goes ahead. When
/// the mouse is still, nothing moves and nothing has to be drawn again.
pub fn lively(painter: &Painter, center: Pos2, size: f32, what: Icon, color: Color32, warm: f32, pressed: f32) {
    use std::f32::consts::{PI, TAU};
    let step = size / 16.0;
    // There and back again, on the way from 0 to 1.
    let (hop, shake) = ((warm * PI).sin(), (warm * TAU).sin() * 0.24);
    let (turn, by, grow) = match what {
        Icon::Gear | Icon::Plus | Icon::Close => (warm * PI / 2.0, Vec2::ZERO, 0.08 * warm),
        Icon::Again => (warm * TAU, Vec2::ZERO, 0.0),
        Icon::Help | Icon::Trash | Icon::Link | Icon::Plug => (shake, Vec2::ZERO, 0.08 * warm),
        Icon::Undo | Icon::Back => (0.0, vec2(-1.8 * warm, 0.0), 0.0),
        Icon::Redo | Icon::Right | Icon::Forward => (0.0, vec2(1.8 * warm, 0.0), 0.0),
        Icon::Send | Icon::Up => (0.0, vec2(0.0, -1.8 * warm), 0.0),
        Icon::Down => (0.0, vec2(0.0, 1.8 * warm), 0.0),
        Icon::Fit | Icon::Grow | Icon::Tidy | Icon::Team | Icon::Squares | Icon::Circle => (0.0, Vec2::ZERO, 0.16 * warm),
        Icon::Stop | Icon::Check | Icon::Square | Icon::Minus | Icon::Map | Icon::Half => (0.0, vec2(0.0, -2.2 * hop), 0.08 * warm),
        _ => (0.0, Vec2::ZERO, 0.08 * warm), // their parts move
    };
    // While the mouse moves on it, its parts play too. Three seconds after the last move it comes to rest.
    let ctx = painter.ctx();
    let (time, still) = ctx.input(|input| (input.time, input.pointer.time_since_last_movement()));
    let much = warm * (3.0 - still).clamp(0.0, 1.0);
    if much > 0.0 {
        ctx.request_repaint();
    }
    icon_turned(painter, center + by * step, size * (1.0 + grow - 0.14 * pressed), what, color, turn, Play { time: (time % 3600.0) as f32, much });
}

/// How the parts of an icon move: up and down, open and shut.
#[derive(Clone, Copy)]
struct Play {
    time: f32,
    much: f32, // from 0, at rest, to 1
}

impl Play {
    /// From -1 to 1 and back. Parts with another `late` come a little later.
    fn wave(self, speed: f32, late: f32) -> f32 {
        self.much * (self.time * speed - late).sin()
    }

    /// From 0 to 1 and back.
    fn open(self, speed: f32, late: f32) -> f32 {
        self.much * (0.5 - 0.5 * (self.time * speed - late).cos())
    }
}

pub fn icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    icon_turned(painter, center, size, icon, color, 0.0, Play { time: 0.0, much: 0.0 });
}

/// An icon at one moment of its animation, for the pictures of the tests.
#[cfg(test)]
pub fn icon_at(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32, time: f32) {
    icon_turned(painter, center, size, icon, color, 0.0, Play { time, much: 1.0 });
}

/// Draws an icon of thin lines. All of them are made for a square of 16 by 16. (Only lines and rings can be turned.)
fn icon_turned(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32, turn: f32, play: Play) {
    let k = size / 16.0;
    let turn = egui::emath::Rot2::from_angle(turn);
    let at = |x: f32, y: f32| center + turn * vec2(x - 8.0, y - 8.0) * k;
    let stroke = Stroke::new(1.15 * k, color);
    let line = |points: &[(f32, f32)]| _ = painter.add(egui::Shape::line(points.iter().map(|(x, y)| at(*x, *y)).collect(), stroke));
    let shape = |x: f32, y: f32, w: f32, h: f32, r: f32| _ = painter.rect_stroke(Rect::from_min_size(at(x, y), vec2(w, h) * k), r * k, stroke, StrokeKind::Middle);
    let ring = |x: f32, y: f32, r: f32| _ = painter.circle_stroke(at(x, y), r * k, stroke);
    let dot = |x: f32, y: f32, r: f32| _ = painter.circle_filled(at(x, y), r * k, color);
    match icon {
        Icon::Plus => (line(&[(8.0, 3.0), (8.0, 13.0)]), line(&[(3.0, 8.0), (13.0, 8.0)])).0,
        Icon::Minus => line(&[(3.0, 8.0), (13.0, 8.0)]),
        Icon::Close => (line(&[(4.0, 4.0), (12.0, 12.0)]), line(&[(12.0, 4.0), (4.0, 12.0)])).0,
        Icon::Chat => {
            shape(2.0, 3.0, 12.0, 8.5, 2.5);
            line(&[(5.0, 11.5), (5.0, 14.0), (8.0, 11.5)]);
            for i in 0..3 {
                dot(5.2 + 2.8 * i as f32, 7.25 - 1.1 * play.wave(8.0, i as f32 * 0.9), 0.85 * play.much);
            }
        }
        Icon::Canvas => {
            let (up, down) = (play.wave(4.0, 0.0), play.wave(4.0, 1.6));
            shape(2.0, 2.5 + up, 5.5, 5.0, 1.2);
            shape(9.0, 8.5 + down, 5.0, 5.0, 1.2);
            line(&[(7.5, 5.0 + up), (11.5, 5.0 + up), (11.5, 8.5 + down)]);
        }
        Icon::Note => {
            shape(3.0, 2.0, 10.0, 12.0, 1.8);
            // The words are written.
            line(&[(5.5, 6.0), (10.5 - 4.0 * play.open(4.0, 0.0), 6.0)]);
            line(&[(5.5, 9.0), (9.0 - 2.6 * play.open(4.0, 1.0), 9.0)]);
        }
        Icon::Command => {
            shape(2.0, 3.0, 12.0, 10.0, 2.0);
            line(&[(4.5, 6.0), (6.8, 8.0), (4.5, 10.0)]);
            line(&[(8.3, 10.0), (11.3 - 2.9 * play.open(7.0, 0.0), 10.0)]);
        }
        Icon::Sidebar => {
            shape(2.0, 3.0, 12.0, 10.0, 2.0);
            let x = 6.3 + 2.2 * play.open(4.0, 0.0);
            line(&[(x, 3.0), (x, 13.0)]);
        }
        Icon::Undo => {
            line(&[(6.0, 3.0), (3.0, 6.0), (6.0, 9.0)]);
            line(&[(3.0, 6.0), (9.5, 6.0), (12.0, 7.0), (13.0, 9.3), (12.0, 11.7), (9.5, 12.7), (6.0, 12.7)]);
        }
        Icon::Redo => {
            line(&[(10.0, 3.0), (13.0, 6.0), (10.0, 9.0)]);
            line(&[(13.0, 6.0), (6.5, 6.0), (4.0, 7.0), (3.0, 9.3), (4.0, 11.7), (6.5, 12.7), (10.0, 12.7)]);
        }
        Icon::Fit => {
            let out = 1.3 * play.open(6.0, 0.0);
            for (x, y, a, b) in [(3.0, 3.0, 3.0, 3.0), (13.0, 3.0, -3.0, 3.0), (13.0, 13.0, -3.0, -3.0), (3.0, 13.0, 3.0, -3.0)] {
                let (x, y) = (x - a / 3.0 * out, y - b / 3.0 * out);
                line(&[(x + a, y), (x, y), (x, y + b)]);
            }
        }
        Icon::Map => {
            line(&[(2.0, 4.0), (6.0, 2.5), (10.0, 4.0), (14.0, 2.5), (14.0, 12.0), (10.0, 13.5), (6.0, 12.0), (2.0, 13.5), (2.0, 4.0)]);
            line(&[(6.0, 2.5), (6.0, 12.0)]);
            line(&[(10.0, 4.0), (10.0, 13.5)]);
        }
        Icon::Tidy => {
            for (x, y, late) in [(2.5, 2.5, 0.0), (9.0, 2.5, 1.2), (9.0, 9.0, 2.4), (2.5, 9.0, 3.6)] {
                shape(x, y - 1.1 * play.wave(5.0, late), 4.5, 4.5, 1.0);
            }
        }
        Icon::Tasks => {
            for y in [4.0, 8.0, 12.0] {
                dot(3.5, y, 1.1 + 0.5 * play.open(5.0, y * 0.25));
                line(&[(6.5, y), (13.5 - 4.0 * play.open(5.0, y * 0.25), y)]);
            }
        }
        Icon::Check => line(&[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)]),
        Icon::Gear => {
            ring(8.0, 8.0, 2.2);
            ring(8.0, 8.0, 4.8);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                line(&[(8.0 + cos * 4.8, 8.0 + sin * 4.8), (8.0 + cos * 6.6, 8.0 + sin * 6.6)]);
            }
        }
        Icon::Help => {
            ring(8.0, 8.0, 6.0);
            line(&[(6.2, 6.5), (6.8, 5.2), (8.2, 4.8), (9.6, 5.5), (9.6, 6.9), (8.0, 8.0), (8.0, 9.2)]);
            dot(8.0, 11.3 - 0.9 * play.open(8.0, 0.0), 0.9);
        }
        Icon::Send => (line(&[(8.0, 13.0 - 3.0 * play.open(6.0, 0.0)), (8.0, 3.5)]), line(&[(4.0, 7.5), (8.0, 3.5), (12.0, 7.5)])).0,
        Icon::Stop => _ = painter.rect_filled(Rect::from_center_size(center, Vec2::splat(8.0 * k)), 1.5 * k, color),
        Icon::Image => {
            shape(2.0, 3.0, 12.0, 10.0, 2.0);
            // The sun goes up and down.
            ring(5.6, 6.4 + 1.1 * play.wave(4.0, 0.0), 1.2);
            line(&[(3.0, 12.0), (7.0, 8.5), (9.0, 10.5), (11.0, 8.0), (13.5, 11.0)]);
        }
        Icon::Folder => {
            line(&[(2.0, 12.5), (2.0, 3.5), (6.2, 3.5), (7.7, 5.3), (14.0, 5.3), (14.0, 12.5), (2.0, 12.5), (2.0, 11.0)]);
            // Its front opens.
            let open = play.open(4.0, 0.0);
            if open > 0.02 {
                line(&[(2.0, 12.5), (2.0 + 1.8 * open, 5.3 + 2.6 * open), (14.0 + 1.6 * open, 5.3 + 2.6 * open), (14.0, 12.5)]);
            }
        }
        Icon::Grow => {
            let out = 1.1 * play.open(6.0, 0.0);
            line(&[(9.5 + out, 3.0 - out), (13.0 + out, 3.0 - out), (13.0 + out, 6.5 - out)]);
            line(&[(13.0 + out, 3.0 - out), (9.0, 7.0)]);
            line(&[(6.5 - out, 13.0 + out), (3.0 - out, 13.0 + out), (3.0 - out, 9.5 + out)]);
            line(&[(3.0 - out, 13.0 + out), (7.0, 9.0)]);
        }
        Icon::Search => {
            let (x, y) = (1.2 * play.wave(5.0, 0.0), 1.2 * play.wave(5.0, 1.57));
            ring(7.0 + x, 7.0 + y, 4.2);
            line(&[(10.0 + x, 10.0 + y), (13.5 + x, 13.5 + y)]);
        }
        Icon::Down => {
            let y = play.wave(7.0, 0.0);
            line(&[(4.5, 6.5 + y), (8.0, 10.0 + y), (11.5, 6.5 + y)]);
        }
        Icon::Right => {
            let x = play.wave(7.0, 0.0);
            line(&[(6.5 + x, 4.5), (10.0 + x, 8.0), (6.5 + x, 11.5)]);
        }
        Icon::Link => {
            let near = 1.4 * play.open(5.0, 0.0);
            ring(3.8 + near, 8.0, 1.8);
            ring(12.2 - near, 8.0, 1.8);
            line(&[(5.6 + near, 8.0), (10.4 - near, 8.0)]);
        }
        Icon::Copy => {
            let by = 1.2 * play.open(5.0, 0.0);
            shape(5.5 + by, 5.5 + by, 8.0, 8.0, 1.8);
            line(&[(3.6, 10.5), (2.8, 9.7), (2.8, 3.6), (3.6, 2.8), (9.7, 2.8), (10.5, 3.6)]);
        }
        Icon::Again => {
            let turn = |from: f32, to: f32| (0..=18).map(|i| (from + (to - from) * i as f32 / 18.0).to_radians().sin_cos()).map(|(sin, cos)| (8.0 + cos * 5.2, 8.0 + sin * 5.2)).collect::<Vec<_>>();
            line(&turn(-20.0, -320.0));
            line(&[(13.4, 2.6), (13.0, 6.2), (9.6, 5.4)]);
        }
        Icon::Vault => {
            line(&[(3.0, 3.0), (6.6, 3.0), (8.0, 4.4), (9.4, 3.0), (13.0, 3.0), (13.0, 12.4), (9.4, 12.4), (8.0, 13.6), (6.6, 12.4), (3.0, 12.4), (3.0, 3.0)]);
            line(&[(8.0, 4.4), (8.0, 13.6)]);
            // A page is turned.
            let x = 5.0 * play.wave(4.0, 0.0);
            line(&[(8.0, 4.4), (8.0 + x, 4.4 - 0.28 * x.abs()), (8.0 + x, 13.6 - 0.28 * x.abs()), (8.0, 13.6)]);
        }
        Icon::Trash => {
            let up = 1.6 * play.open(6.0, 0.0);
            line(&[(3.0, 4.5 - up * 0.3), (13.0, 4.5 - up)]);
            line(&[(6.2, 4.5 - up * 0.5), (6.2, 2.7 - up * 0.5), (9.8, 2.7 - up * 0.8), (9.8, 4.5 - up * 0.8)]);
            line(&[(4.2, 4.5), (4.9, 13.3), (11.1, 13.3), (11.8, 4.5)]);
            line(&[(6.8, 7.2), (6.8, 10.8)]);
            line(&[(9.2, 7.2), (9.2, 10.8)]);
        }
        Icon::Half => {
            ring(8.0, 8.0, 5.4);
            let half: Vec<Pos2> = (0..=16).map(|i| (90.0 + 180.0 * i as f32 / 16.0).to_radians().sin_cos()).map(|(sin, cos)| at(8.0 + cos * 5.4, 8.0 + sin * 5.4)).collect();
            painter.add(egui::Shape::convex_polygon(half, color, Stroke::NONE));
        }
        Icon::Keys => {
            shape(1.8, 4.0, 12.4, 8.0, 1.8);
            line(&[(5.2, 9.7), (10.8, 9.7)]);
            for x in [4.4, 6.8, 9.2, 11.6] {
                dot(x, 6.8 + 0.8 * play.open(7.0, x * 0.5), 0.75 + 0.25 * play.open(7.0, x * 0.5));
            }
        }
        Icon::Layers => {
            let [a, b, c] = [0.0, 0.9, 1.8].map(|late| 1.1 * play.wave(5.0, late));
            line(&[(8.0, 2.5 + a), (13.6, 5.5 + a), (8.0, 8.5 + a), (2.4, 5.5 + a), (8.0, 2.5 + a), (9.0, 3.0 + a)]);
            line(&[(2.4, 8.3 + b), (8.0, 11.3 + b), (13.6, 8.3 + b)]);
            line(&[(2.4, 10.9 + c), (8.0, 13.9 + c), (13.6, 10.9 + c)]);
        }
        Icon::Chart => {
            line(&[(2.5, 13.2), (13.5, 13.2)]);
            // The bars go up and down, one after the other.
            for (x, top, late) in [(4.5, 8.0, 0.0), (8.0, 3.2, 1.7), (11.5, 5.8, 3.4)] {
                let moving = 6.4 - 3.4 * (play.time * 6.5 - late).sin();
                line(&[(x, 10.8), (x, top + (moving - top) * play.much)]);
            }
        }
        Icon::Chip => {
            shape(4.0, 4.0, 8.0, 8.0, 1.6);
            for i in [6.4, 9.6] {
                let out = 1.0 * play.wave(7.0, i);
                line(&[(i, 1.9 - out), (i, 4.0)]);
                line(&[(i, 12.0), (i, 14.1 + out)]);
                line(&[(1.9 + out, i), (4.0, i)]);
                line(&[(12.0, i), (14.1 - out, i)]);
            }
            dot(8.0, 8.0, 1.5 * play.open(7.0, 0.0));
        }
        Icon::Clock => {
            ring(8.0, 8.0, 5.8);
            // Its hands go around.
            let hand = |start: f32, speed: f32, long: f32| {
                let (sin, cos) = (start + play.much * ((play.time * speed) % std::f32::consts::TAU)).sin_cos();
                (8.0 + sin * long, 8.2 - cos * long)
            };
            line(&[hand(0.0, 5.0, 3.4), (8.0, 8.2), hand(2.15, 0.42, 2.7)]);
        }
        Icon::Lock => {
            shape(3.2, 7.0, 9.6, 6.6, 1.6);
            let up = 1.5 * play.open(5.0, 0.0);
            line(&[(5.2, 7.0), (5.2, 4.9 - up), (6.4, 3.1 - up), (8.0, 2.6 - up), (9.6, 3.1 - up), (10.8, 4.9 - up), (10.8, 7.0 - up)]);
        }
        Icon::More => {
            for x in [3.5, 8.0, 12.5] {
                dot(x, 8.0 - 1.6 * play.wave(7.0, x * 0.25), 1.2);
            }
        }
        Icon::Fold => {
            let near = 1.2 * play.open(6.0, 0.0);
            line(&[(4.5, 2.5 + near), (8.0, 6.0 + near), (11.5, 2.5 + near)]);
            line(&[(4.5, 13.5 - near), (8.0, 10.0 - near), (11.5, 13.5 - near)]);
        }
        Icon::Back => (line(&[(13.0, 8.0), (3.0, 8.0)]), line(&[(7.0, 4.0), (3.0, 8.0), (7.0, 12.0)])).0,
        Icon::Forward => (line(&[(3.0, 8.0), (13.0, 8.0)]), line(&[(9.0, 4.0), (13.0, 8.0), (9.0, 12.0)])).0,
        Icon::Up => {
            let y = play.wave(7.0, 0.0);
            line(&[(4.5, 9.5 + y), (8.0, 6.0 + y), (11.5, 9.5 + y)]);
        }
        Icon::Square => shape(3.5, 3.5, 9.0, 9.0, 1.2),
        Icon::Squares => {
            let by = 0.9 * play.open(5.0, 0.0);
            shape(3.0 - by, 5.2 + by, 7.8, 7.8, 1.2);
            line(&[(5.4, 5.0), (5.4, 3.6), (6.0, 3.0), (12.4, 3.0), (13.0, 3.6), (13.0, 10.0), (12.4, 10.6), (11.0, 10.6)]);
        }
        Icon::Pencil => {
            // It writes a line.
            let x = 3.0 * play.open(5.0, 0.0);
            line(&[(3.0 + x, 13.0), (3.8 + x, 9.8), (10.6 + x, 3.0), (13.0 + x, 5.4), (6.2 + x, 12.2), (3.0 + x, 13.0), (3.5 + x, 11.0)]);
            if x > 0.1 {
                line(&[(3.0, 14.2), (3.0 + x * 2.2, 14.2)]);
            }
        }
        Icon::Team => {
            for (x, y, late) in [(8.0, 3.8, 0.0), (12.2, 11.8, 2.1), (3.8, 11.8, 4.2)] {
                ring(x, y, 1.9);
                dot(x, y, 1.3 * play.open(5.0, late));
            }
            line(&[(7.1, 5.5), (4.7, 10.1)]);
            line(&[(8.9, 5.5), (11.3, 10.1)]);
            line(&[(5.7, 11.8), (10.3, 11.8)]);
        }
        Icon::Arrow => {
            let out = 1.2 * play.wave(6.0, 0.0);
            line(&[(3.5, 12.5), (12.5 + out, 3.5 - out)]);
            line(&[(7.5 + out, 3.5 - out), (12.5 + out, 3.5 - out), (12.5 + out, 8.5 - out)]);
        }
        Icon::Circle => ring(8.0, 8.0, 5.0 + 0.8 * play.wave(6.0, 0.0)),
        Icon::Eraser => {
            let x = 1.4 * play.wave(9.0, 0.0);
            line(&[(6.0 + x, 12.6), (2.8 + x, 9.4), (9.2 + x, 3.0), (13.2 + x, 7.0), (7.6 + x, 12.6), (6.0 + x, 12.6), (5.6 + x, 12.2)]);
            line(&[(6.0 + x, 6.2), (10.0 + x, 10.2)]);
            line(&[(6.0, 14.0), (13.0, 14.0)]);
        }
        Icon::Play => {
            let x = 0.9 * play.wave(6.0, 0.0);
            line(&[(5.0 + x, 3.0), (12.8 + x, 8.0), (5.0 + x, 13.0), (5.0 + x, 3.0), (5.9 + x, 3.6)]);
        }
        Icon::Pause => (line(&[(5.5, 3.5), (5.5, 12.5)]), line(&[(10.5, 3.5), (10.5, 12.5)])).0,
        Icon::Before | Icon::After => {
            let way = if matches!(icon, Icon::After) { 1.0 } else { -1.0 };
            let x = play.wave(6.0, 0.0);
            line(&[(8.0 - 4.0 * way + x, 3.5), (8.0 + 3.0 * way + x, 8.0), (8.0 - 4.0 * way + x, 12.5), (8.0 - 4.0 * way + x, 3.5)]);
            line(&[(8.0 + 4.6 * way, 3.5), (8.0 + 4.6 * way, 12.5)]);
        }
        Icon::Cards => {
            // The cards fan out.
            let by = 1.5 * play.open(4.5, 0.0);
            shape(2.6 - by * 0.6, 5.6 + by * 0.4, 8.2, 7.6, 1.6);
            line(&[(5.0 + by * 0.4, 3.0 - by * 0.4), (12.0 + by * 0.4, 3.0 - by * 0.4), (13.4 + by * 0.4, 4.4 - by * 0.4), (13.4 + by * 0.4, 10.6 - by * 0.4)]);
        }
        Icon::Widgets => {
            // The four take turns.
            for (i, (x, y)) in [(2.6, 2.6), (9.0, 2.6), (9.0, 9.0), (2.6, 9.0)].into_iter().enumerate() {
                let by = 0.9 * play.open(5.0, i as f32 * 1.5);
                shape(x + by / 2.0, y + by / 2.0, 4.4 - by, 4.4 - by, 1.2);
            }
        }
        Icon::Sand => {
            line(&[(4.0, 2.8), (12.0, 2.8)]);
            line(&[(4.0, 13.2), (12.0, 13.2)]);
            line(&[(5.0, 2.8), (5.0, 5.0), (8.0, 8.0), (11.0, 5.0), (11.0, 2.8)]);
            line(&[(5.0, 13.2), (5.0, 11.0), (8.0, 8.0), (11.0, 11.0), (11.0, 13.2)]);
            dot(8.0, 9.0 + 3.0 * (play.time * 1.4).fract(), 0.8 * play.much);
        }
        Icon::Who => {
            // Someone, with a sign that they are busy.
            ring(6.4, 5.2, 2.4);
            line(&[(1.9, 13.2), (2.5, 11.0), (4.4, 9.7), (8.4, 9.7), (10.3, 11.0), (10.9, 13.2)]);
            for i in 0..3 {
                dot(13.2, 4.0 + 2.8 * i as f32, 0.75 + 0.55 * play.open(6.0, i as f32 * 1.2));
            }
        }
        Icon::Timer => {
            ring(8.0, 9.0, 4.8);
            line(&[(6.6, 2.2), (9.4, 2.2)]);
            let (sin, cos) = (play.time * 3.0 * play.much.floor()).sin_cos();
            line(&[(8.0, 9.0), (8.0 + 3.0 * sin, 9.0 - 3.0 * cos)]);
        }
        Icon::Calendar => {
            shape(2.8, 3.8, 10.4, 9.4, 1.8);
            line(&[(2.8, 6.8), (13.2, 6.8)]);
            line(&[(5.6, 2.4), (5.6, 4.6)]);
            line(&[(10.4, 2.4), (10.4, 4.6)]);
            for i in 0..3 {
                dot(5.4 + 2.6 * i as f32, 10.0 - 0.9 * play.wave(7.0, i as f32), 0.8);
            }
        }
        Icon::Bolt => {
            let x = 0.7 * play.wave(14.0, 0.0);
            line(&[(9.2 + x, 2.4), (4.2 + x, 9.0), (7.6 + x, 9.0), (6.8 + x, 13.6), (11.8 + x, 7.0), (8.4 + x, 7.0), (9.2 + x, 2.4)]);
        }
        Icon::Git => {
            ring(4.8, 4.0, 1.6);
            ring(4.8, 12.0, 1.6);
            ring(11.4, 5.4, 1.6);
            line(&[(4.8, 5.6), (4.8, 10.4)]);
            line(&[(11.4, 7.0), (10.6, 8.4), (8.8, 9.0), (4.8, 9.0)]);
            dot(4.8, 10.4 - 4.8 * (play.time * 0.9).fract(), 1.1 * play.much);
        }
        Icon::Star => {
            let big = 5.8 + 0.8 * play.wave(6.0, 0.0);
            let points: Vec<(f32, f32)> = (0..=10).map(|i| (i as f32 * std::f32::consts::PI / 5.0 + 0.15 * play.wave(3.0, 0.0), if i % 2 == 0 { big } else { big * 0.45 })).map(|(angle, far)| (8.0 + far * angle.sin(), 8.4 - far * angle.cos())).collect();
            line(&points);
        }
        Icon::Music => {
            let y = play.wave(7.0, 0.0);
            dot(5.0, 12.0 + 0.6 * y, 1.8);
            dot(11.4, 10.6 - 0.6 * y, 1.8);
            line(&[(6.4, 12.0 + 0.6 * y), (6.4, 4.2 + 0.4 * y), (12.8, 2.8 - 0.4 * y), (12.8, 10.6 - 0.6 * y)]);
        }
        Icon::Sun => {
            ring(8.0, 8.0, 2.7);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4 + play.time * 0.8 * play.much.floor()).sin_cos();
                let far = 6.2 + 0.7 * play.wave(6.0, 0.0);
                line(&[(8.0 + 4.6 * sin, 8.0 - 4.6 * cos), (8.0 + far * sin, 8.0 - far * cos)]);
            }
        }
        Icon::Pulse => {
            let high = 1.0 - 0.7 * play.open(8.0, 0.0);
            line(&[(1.8, 8.4), (4.6, 8.4), (6.2, 8.4 - 5.0 * high), (8.8, 8.4 + 4.6 * high), (10.4, 8.4), (14.2, 8.4)]);
        }
        Icon::Film => {
            shape(2.4, 3.4, 11.2, 9.2, 1.8);
            let x = 0.8 * play.wave(6.0, 0.0);
            line(&[(6.6 + x, 5.6), (10.4 + x, 8.0), (6.6 + x, 10.4), (6.6 + x, 5.6)]);
        }
        Icon::Pet => {
            // The V, with its two eyes. It winks.
            let y = 0.8 * play.wave(7.0, 0.0);
            line(&[(3.0, 3.6 + y), (8.0, 13.0 + y), (13.0, 3.6 + y), (9.8, 3.6 + y), (8.0, 7.0 + y), (6.2, 3.6 + y), (3.0, 3.6 + y)]);
            let shut = 0.9 * (1.0 - 0.9 * play.open(4.0, 0.0));
            line(&[(7.1, 9.2 + y - shut), (7.1, 9.2 + y + shut * 0.4)]);
            line(&[(8.9, 9.2 + y - shut), (8.9, 9.2 + y + shut * 0.4)]);
        }
        Icon::Plug => {
            let out = 1.0 * play.wave(6.0, 0.0);
            line(&[(6.0, 2.5 - out), (6.0, 5.5)]);
            line(&[(10.0, 2.5 - out), (10.0, 5.5)]);
            line(&[(4.0, 5.5), (12.0, 5.5), (12.0, 8.0), (10.0, 10.5), (6.0, 10.5), (4.0, 8.0), (4.0, 5.5), (5.0, 5.5)]);
            line(&[(8.0, 10.5), (8.0, 13.5)]);
        }
    }
}

/// How far a point is from a line between two others.
pub fn away(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_sq()).clamp(0.0, 1.0);
    (p - (a + (b - a) * t)).length()
}

/// How big one step of the drawing is when the creature is one wide: it is 830 steps wide.
const STEP: f32 = 0.96 / 830.0;

/// The part of the drawing that is shown: its middle, and how wide it is. The hat needs more room.
fn frame(hat: bool) -> (Pos2, f32) {
    if hat { (egui::pos2(562.0, 372.0), 1000.0) } else { (egui::pos2(512.0, 480.0), 1.0 / STEP) }
}

/// Like away(), but for a thing with corners: less than 0 is inside.
fn inside(p: Pos2, corners: &[(f32, f32)]) -> f32 {
    let mut far = f32::MAX;
    let mut within = false;
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        far = far.min(away(p, egui::pos2(a.0, a.1), egui::pos2(b.0, b.1)));
        if (a.1 > p.y) != (b.1 > p.y) && p.x < (b.0 - a.0) * (p.y - a.1) / (b.1 - a.1) + a.0 {
            within = !within;
        }
    }
    if within { -far } else { far }
}

/// The hat on its right arm, tilted a little: the colour at a point, and how much of it.
fn hat_at(p: Pos2, one: f32) -> Option<(Color32, f32)> {
    let q = egui::emath::Rot2::from_angle(-0.30) * (p - egui::pos2(786.0, 186.0));
    let q = q.to_pos2();
    let part = |far: f32| (0.5 - far / one).clamp(0.0, 1.0);
    // Red cloth that falls over to the right, a white rim, and a white ball.
    let cloth = inside(q, &[(-128.0, 0.0), (-104.0, -92.0), (-52.0, -176.0), (28.0, -226.0), (118.0, -222.0), (190.0, -166.0), (222.0, -96.0), (176.0, -92.0), (128.0, -128.0), (118.0, -62.0), (128.0, 0.0)]) - 12.0;
    let rim = away(q, egui::pos2(-132.0, 8.0), egui::pos2(132.0, 8.0)) - 40.0;
    let ball = away(q, egui::pos2(206.0, -76.0), egui::pos2(206.1, -76.0)) - 47.0;
    let light = |low: f32, high: f32| mix(rgb(0xFFFFFF), rgb(0xC9D6EA), ((q.y - low) / (high - low)).clamp(0.0, 1.0));
    let mut found: Option<(Color32, f32)> = None;
    let mut put = |color: Color32, much: f32| {
        if much > 0.0 {
            found = Some(found.map_or((color, much), |(old, all)| (mix(old, color, much), all.max(much))));
        }
    };
    let fold = (1.0 - away(q, egui::pos2(-20.0, -40.0), egui::pos2(96.0, -160.0)) / 46.0).clamp(0.0, 1.0);
    put(mix(mix(rgb(0xF4434B), rgb(0xB3121F), ((q.x + 110.0) / 330.0).clamp(0.0, 1.0)), rgb(0x8E0C18), fold * 0.45), part(cloth));
    put(light(-120.0, -32.0), part(ball));
    put(light(-30.0, 48.0), part(rim));
    found
}

/// Draws the creature point by point: a round V in its colours, with or without its eyes.
pub fn creature(size: usize, eyes: bool) -> Vec<Color32> {
    dressed(size, eyes, coat())
}

fn dressed(size: usize, eyes: bool, coat: usize) -> Vec<Color32> {
    let Worn { glow, stripes, hat, eyes: ink } = worn(coat);
    let dark = if ink == rgb(0x32110F) { [rgb(0x4A1A1C), rgb(0x1E0B0E)] } else { [mix(glow[3], Color32::BLACK, 0.6), mix(glow[3], Color32::BLACK, 0.85)] };
    let (middle, wide) = frame(hat);
    let one = wide / size as f32;
    let (from, to) = (egui::pos2(150.0, 150.0), egui::pos2(640.0, 840.0));
    (0..size * size)
        .map(|i| {
            let p = middle + (vec2((i % size) as f32, (i / size) as f32) + Vec2::splat(0.5 - size as f32 / 2.0)) * one;
            let foot = egui::pos2(512.0, 660.0);
            let body = away(p, egui::pos2(262.0, 300.0), foot).min(away(p, egui::pos2(762.0, 300.0), foot)) - 165.0;
            let along = (p - from).dot(to - from) / (to - from).length_sq();
            let mut color = glow_at(&glow, along);
            if stripes {
                // Red, white, green, white: like a candy cane, the same on both arms.
                let row = ((p.x - 512.0).abs() * 0.55 - p.y * 0.84 + 2000.0) / 74.0;
                let paint = |row: f32| match row.rem_euclid(4.0) as usize {
                    0 => mix(rgb(0xF2464E), rgb(0xBF1626), along),
                    2 => mix(rgb(0x35B56A), rgb(0x12713C), along),
                    _ => mix(rgb(0xFFFFFF), rgb(0xE3E6F0), along),
                };
                let soft = (one / 74.0).max(0.02);
                color = mix(paint(row.floor() - 0.5), paint(row.floor() + 0.5), (row.fract() / soft).clamp(0.0, 1.0));
                // Darker towards its edge, so it looks round.
                color = mix(color, rgb(0x3A0A1C), 0.30 * ((body + 62.0) / 62.0).clamp(0.0, 1.0).powi(2));
            }
            if eyes {
                let eye = [424.0, 600.0].map(|x| away(p, egui::pos2(x, 576.0), egui::pos2(x, 664.0)) - 31.0);
                color = mix(color, mix(dark[0], dark[1], ((p.y - 540.0) / 160.0).clamp(0.0, 1.0)), (0.5 - eye[0].min(eye[1]) / one).clamp(0.0, 1.0));
            }
            let much = (0.5 - body / one).clamp(0.0, 1.0);
            if hat && let Some((cloth, over)) = hat_at(p, one) {
                return mix(if much > 0.0 { color } else { cloth }, cloth, over).gamma_multiply(over.max(much));
            }
            color.gamma_multiply(much)
        })
        .collect()
}

/// Paints the creature, made for just this size so its edge is always sharp.
fn paint_creature(painter: &Painter, rect: Rect, eyes: bool, turn: f32) {
    paint_dressed(painter, rect, eyes, turn, coat());
}

/// The same in one of the coats. The hat sticks out of `rect`.
pub fn paint_dressed(painter: &Painter, rect: Rect, eyes: bool, turn: f32, coat: usize) {
    let ctx = painter.ctx();
    let (middle, wide) = frame(worn(coat).hat);
    let place = Rect::from_center_size(rect.center() + (middle - egui::pos2(512.0, 480.0)) * STEP * rect.width(), rect.size() * wide * STEP);
    let size = ((place.width() * ctx.pixels_per_point() / 2.0).round() as usize * 2).clamp(8, 512);
    let own = if coat >= OWN_COAT { OWN.load(Ordering::Relaxed) } else { 0 };
    let key = egui::Id::unique(("creature", picked(), coat, own, size, eyes, if picked() == OWN_THEME { MIXED[2].load(Ordering::Relaxed) } else { 0 }));
    let picture = ctx.data(|data| data.get_temp::<egui::TextureHandle>(key)).unwrap_or_else(|| {
        let picture = ctx.load_texture("creature", egui::ColorImage::new([size, size], dressed(size, eyes, coat)), egui::TextureOptions::LINEAR);
        ctx.data_mut(|data| data.insert_temp(key, picture.clone()));
        picture
    });
    let mut mesh = egui::Mesh::with_texture(picture.id());
    mesh.add_rect_with_uv(place, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
    mesh.rotate(egui::emath::Rot2::from_angle(turn), rect.center());
    painter.add(mesh);
}

/// The picture of the window, in the colours of the theme.
pub fn window_icon() -> egui::IconData {
    egui::IconData { width: 256, height: 256, rgba: creature(256, true).iter().flat_map(|color| color.to_srgba_unmultiplied()).collect() }
}

/// The logo: the creature, without anything behind it.
pub fn logo(painter: &Painter, rect: Rect) {
    paint_creature(painter, rect.expand(rect.width() * 0.05), true, 0.0);
}

/// How long the logo stays happy after you pet it, in seconds.
const HAPPY: f32 = 2.8;

/// A logo that stands still. Click it to pet it: it wiggles and blushes, and pink hearts float up.
pub fn pet(ui: &Ui, rect: Rect, response: &Response) {
    if !happy(ui, rect, response) {
        logo(ui.painter(), rect);
    }
}

/// Draws it while it is being petted. False: nobody pets it, so it still has to be drawn.
fn happy(ui: &Ui, rect: Rect, response: &Response) -> bool {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Pet the logo"));
    let (id, time) = (response.id.with("pet"), ui.input(|input| input.time));
    let since = ui.data(|data| data.get_temp::<f64>(id)).map_or(HAPPY, |start| (time - start) as f32);
    let again = since >= HAPPY && response.is_pointer_button_down_on() || since > 0.6 && response.clicked();
    let since = if again { 0.0 } else { since };
    if again {
        ui.data_mut(|data| data.insert_temp(id, time));
    }
    if since >= HAPPY {
        return false;
    }
    ui.ctx().request_repaint();
    petted(ui.painter(), rect, since);
    // (The hearts are above everything, also when the canvas is being zoomed.)
    let place = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default();
    hearts(&ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, id)), place * rect, since);
    true
}

/// How it looks while you pet it: a wiggle, happy eyes and red cheeks. `since`: seconds.
pub fn petted(painter: &Painter, rect: Rect, since: f32) {
    let much = (since / 0.15 + 0.2).min((HAPPY - since) / 0.5).clamp(0.0, 1.0);
    let turn = (since * 34.0).sin() * 0.13 * (1.0 - since / 1.3).max(0.0);
    let body = rect.expand(rect.width() * 0.05);
    paint_creature(painter, body, false, turn);
    let (size, eyes, turned) = (body.width(), worn(coat()).eyes, egui::emath::Rot2::from_angle(turn));
    let spot = |x: f32, y: f32| body.center() + turned * (vec2(x, y) * STEP * size);
    for side in [-1.0, 1.0] {
        let cheek = spot(158.0 * side, 218.0);
        for (round, thick) in [(0.095, 0.35), (0.068, 0.5)] {
            painter.circle_filled(cheek, size * round, rgb(0xFF6F91).gamma_multiply(thick * much));
        }
        let eye = spot(88.0 * side, 140.0);
        let arc = (0..=10).map(|i| (200.0 + 14.0 * i as f32).to_radians().sin_cos()).map(|(sin, cos)| eye + turned * (vec2(cos, sin) * size * 0.06 + vec2(0.0, size * 0.03))).collect();
        painter.add(egui::Shape::line(arc, Stroke::new(size * 0.042, eyes)));
    }
}

/// Pink hearts that float up from the logo, one after the other, and fade away.
pub fn hearts(painter: &Painter, rect: Rect, since: f32) {
    const PINKS: [Color32; 3] = [rgb(0xFF6FA5), rgb(0xFF9CC2), rgb(0xFF4F8B)];
    // Where each one starts and how big it is, in sizes of the logo.
    for (i, (side, big)) in [(0.62, 0.2), (-0.6, 0.16), (0.85, 0.15), (-0.75, 0.19), (0.6, 0.17), (-0.58, 0.14), (0.8, 0.19), (-0.7, 0.16)].into_iter().enumerate() {
        let life = (since - 0.05 - 0.17 * i as f32) / 1.4;
        if !(0.0..1.0).contains(&life) {
            continue;
        }
        let sway = (life * 7.0 + i as f32 * 2.0).sin() * 0.07;
        let at = rect.center() + vec2(side + sway, 0.35 - 1.25 * life) * rect.width();
        let grown = 0.55 * big * rect.width() * (life / 0.18).min(1.0);
        heart(painter, at, grown, PINKS[i % 3].gamma_multiply(((1.0 - life) / 0.4).min(1.0)));
    }
}

/// A filled heart. `size`: half its width.
fn heart(painter: &Painter, at: Pos2, size: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    let clear = Color32::TRANSPARENT;
    const N: u32 = 40;
    mesh.colored_vertex(at, color);
    // The edge, and one more round it that fades out, so that it looks smooth.
    let soft = 0.5 / painter.ctx().pixels_per_point();
    for (wide, color) in [(size - soft, color), (size + soft, clear)] {
        for i in 0..N {
            let (sin, cos) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            let (cos2, cos3, cos4) = (2.0 * cos * cos - 1.0, 4.0 * cos.powi(3) - 3.0 * cos, 8.0 * cos.powi(4) - 8.0 * cos * cos + 1.0);
            let y = 13.0 * cos - 5.0 * cos2 - 2.0 * cos3 - cos4;
            mesh.colored_vertex(at + vec2(16.0 * sin.powi(3), -y) / 16.0 * wide.max(0.0), color);
        }
    }
    for i in 0..N {
        let (a, b) = (1 + i, 1 + (i + 1) % N);
        mesh.add_triangle(0, a, b);
        mesh.add_triangle(a, a + N, b);
        mesh.add_triangle(b, a + N, b + N);
    }
    painter.add(mesh);
}

const fn glow(a: u32, b: u32, c: u32, d: u32) -> [Color32; 4] {
    [rgb(a), rgb(b), rgb(c), rgb(d)]
}

/// A place in a row of four colours, from 0 to 1.
fn glow_at(glow: &[Color32; 4], t: f32) -> Color32 {
    match t {
        ..0.3 => mix(glow[0], glow[1], t.max(0.0) / 0.3),
        0.3..0.62 => mix(glow[1], glow[2], (t - 0.3) / 0.32),
        _ => mix(glow[2], glow[3], (t.min(1.0) - 0.62) / 0.38),
    }
}

/// The four colours for a card that you gave a colour of its own.
pub fn glow_of(color: Color32) -> [Color32; 4] {
    [mix(color, Color32::WHITE, 0.5), mix(color, Color32::WHITE, 0.18), color, mix(color, Color32::BLACK, 0.35)]
}

/// A round outline that goes from light at the top left to dark at the bottom right.
pub fn ring(painter: &Painter, rect: Rect, round: f32, width: f32, glow: [Color32; 4]) {
    let round = round.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let mut points: Vec<Pos2> = Vec::new();
    let corners = [(rect.right_top() + vec2(-round, round), -90.0f32), (rect.right_bottom() - vec2(round, round), 0.0), (rect.left_bottom() + vec2(round, -round), 90.0), (rect.left_top() + vec2(round, round), 180.0)];
    for (middle, start) in corners {
        let first = middle + Vec2::angled(start.to_radians()) * round;
        // The straight side gets points too, so its colour can change on the way.
        if let Some(last) = points.last().copied() {
            points.extend((1..12).map(|i| last + (first - last) * i as f32 / 12.0));
        }
        points.extend((0..=10).map(|i| middle + Vec2::angled((start + 9.0 * i as f32).to_radians()) * round));
    }
    let (last, first) = (points[points.len() - 1], points[0]);
    points.extend((1..12).map(|i| last + (first - last) * i as f32 / 12.0));
    let color = move |all: Rect, at: Pos2| glow_at(&glow, ((at.x - all.left()) / all.width().max(1.0) + (at.y - all.top()) / all.height().max(1.0)) / 2.0);
    painter.add(egui::Shape::closed_line(points, egui::epaint::PathStroke::new_uv(width, color)));
}

/// What the mascot does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Calm,
    Busy,
    Happy,
}

/// The mascot: the logo, alive. It blinks, looks at your mouse, and hops while an AI works. You can pet it, but not while it works.
pub fn mascot(ui: &Ui, rect: Rect, mood: Mood) {
    if mood != Mood::Busy {
        let response = ui.interact(rect, ui.id().with("mascot"), Sense::click());
        if happy(ui, Rect::from_center_size(rect.center(), rect.size() / 1.1), &response) {
            return;
        }
    }
    let time = ui.input(|input| input.time);
    let size = rect.width();
    let mut middle = rect.center();
    let mut tilt = 0.0;
    // Between two blinks nothing moves, so nothing has to be drawn.
    let turn = time.rem_euclid(4.6) as f32;
    let mut open = 1.0;
    match mood {
        Mood::Busy => {
            tilt = (time * 7.0).sin() as f32 * 0.13;
            middle.y -= size * 0.05 * (time * 7.0).cos().abs() as f32;
            ui.ctx().request_repaint_after_secs(1.0 / 30.0);
        }
        _ if turn < 0.18 => {
            open = (turn / 0.09 - 1.0).abs().max(0.1);
            ui.ctx().request_repaint();
        }
        _ => ui.ctx().request_repaint_after_secs(4.62 - turn),
    }
    paint_creature(ui.painter(), Rect::from_center_size(middle, Vec2::splat(size)), false, tilt);
    let eyes = worn(coat()).eyes;
    // The eyes go a little to where the mouse is.
    let far = ui.input(|input| input.pointer.latest_pos()).map_or(Vec2::ZERO, |mouse| mouse - middle);
    let look = if far.length() < 1.0 { Vec2::ZERO } else { far.normalized() * (far.length() / 260.0).min(1.0) * size * 0.024 };
    let wide = 62.0 * STEP * size;
    for side in [-1.0, 1.0] {
        let eye = middle + egui::emath::Rot2::from_angle(tilt) * (vec2(88.0 * side, 140.0) * STEP * size) + look;
        if mood == Mood::Happy {
            let arc = (0..=10).map(|i| (200.0 + 14.0 * i as f32).to_radians().sin_cos()).map(|(sin, cos)| eye + vec2(cos, sin) * size * 0.06 + vec2(0.0, size * 0.03)).collect();
            ui.painter().add(egui::Shape::line(arc, Stroke::new(size * 0.04, eyes)));
        } else {
            ui.painter().rect_filled(Rect::from_center_size(eye, vec2(wide, (if mood == Mood::Busy { 96.0 } else { 150.0 } * STEP * size * open).max(size * 0.02))), wide / 2.0, eyes);
        }
    }
    if mood == Mood::Busy {
        // A small mouth while it thinks.
        let mouth = middle + egui::emath::Rot2::from_angle(tilt) * (vec2(0.0, 255.0) * STEP * size) + look;
        ui.painter().circle_filled(mouth, size * 0.026, eyes);
    }
}

/// The creature on the loading screen. `open`: how far its eyes are open.
pub fn arriving(painter: &Painter, rect: Rect, open: f32) {
    paint_creature(painter, rect, false, 0.0);
    if open <= 0.0 {
        return;
    }
    let eyes = worn(coat()).eyes;
    let wide = 62.0 * STEP * rect.width();
    for side in [-1.0, 1.0] {
        let eye = rect.center() + vec2(88.0 * side * rect.width(), 140.0 * rect.height()) * STEP;
        painter.rect_filled(Rect::from_center_size(eye, vec2(wide, (150.0 * STEP * rect.height() * open).max(rect.height() * 0.025))), wide / 2.0, eyes);
    }
}

/// A round picture with the first letter of your name.
pub fn face(painter: &Painter, center: Pos2, size: f32, name: &str) {
    let glow = now().glow;
    painter.circle(center, size / 2.0, mix(glow[2], Color32::BLACK, 0.25), Stroke::new(size * 0.05, glow[1]));
    let letter = name.trim().chars().next().map(|letter| letter.to_uppercase().to_string()).unwrap_or_default();
    painter.text(center, egui::Align2::CENTER_CENTER, letter, bold(size * 0.48), Color32::WHITE);
}

/// What is in front of a row.
#[derive(Clone, Copy)]
pub enum Sign {
    None,
    Icon(Icon),
    Letter(char), // of an AI without a logo
    Logo(char), // of an AI
}

/// A row in a menu.
pub fn menu_row(ui: &mut Ui, sign: Sign, name: &str, right: &str, picked: bool) -> Response {
    row_with(ui, sign, name, right, picked, None)
}

/// A row in a menu, with an icon at its end.
pub fn row_with(ui: &mut Ui, sign: Sign, name: &str, right: &str, picked: bool, end: Option<Icon>) -> Response {
    let look = now();
    let end = end.or(picked.then_some(Icon::Check));
    let font = if picked { bold(13.0) } else { text(13.0) };
    let galley = ui.painter().layout_no_wrap(name.into(), font, look.text);
    let left = if matches!(sign, Sign::None) { 10.0 } else { 32.0 };
    let extra = if right.is_empty() { 0.0 } else { 70.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width().max(left + galley.size().x + extra + if end.is_some() { 34.0 } else { 14.0 }), 30.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, name));
    let (warm, pressed) = (warm(ui, &response), pressed(ui, &response));
    if warm > 0.0 {
        ui.painter().rect_filled(rect.shrink(pressed), 7.0, mix(look.raised, look.text, 0.06).gamma_multiply(warm));
    }
    let at = egui::pos2(rect.left() + 17.0, rect.center().y);
    match sign {
        Sign::None => {}
        Sign::Icon(what) => lively(ui.painter(), at, 14.0, what, mix(look.dim, look.text, warm), warm, pressed),
        Sign::Letter(letter) => ai_letter(ui.painter(), at, 16.0 + warm, letter, mix(look.dim, look.text, 0.4 + 0.6 * warm)),
        Sign::Logo(logo) => ai_logo(ui.painter(), at, 15.0 + warm, logo, mix(mix(look.dim, look.text, 0.4), look.text, warm)),
    }
    ui.painter().galley(egui::pos2(rect.left() + left + 2.0 * warm, rect.center().y - galley.size().y / 2.0), galley, look.text);
    let mut edge = rect.right() - 10.0;
    if let Some(end) = end {
        icon(ui.painter(), egui::pos2(edge - 6.0, rect.center().y), 12.0, end, if picked { look.text } else { look.faint });
        edge -= 18.0;
    }
    ui.painter().text(egui::pos2(edge, rect.center().y), egui::Align2::RIGHT_CENTER, right, text(12.0), look.faint);
    response
}

/// A square button with only an icon. `hint` is shown when the mouse is on it, and read out by screen readers.
pub fn icon_button(ui: &mut Ui, what: Icon, size: f32, hint: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    paint_button(ui, rect, &response, what, hint);
    response.on_hover_text(hint)
}

pub fn paint_button(ui: &Ui, rect: Rect, response: &Response, what: Icon, hint: &str) {
    let look = now();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), hint));
    let (warm, pressed) = (warm(ui, response), pressed(ui, response));
    if warm > 0.0 {
        ui.painter().rect_filled(rect.shrink(rect.height() * 0.05 * pressed), rect.height() * 0.28, mix(look.raised, look.text, 0.06).gamma_multiply(warm));
    }
    let color = if ui.is_enabled() { mix(mix(look.faint, look.dim, 0.5), look.text, warm) } else { mix(look.card, look.faint, 0.45) };
    lively(ui.painter(), rect.center(), rect.height() * 0.56, what, color, warm, pressed);
}

/// A button with words. `main`: the one that matters most, filled with light.
pub fn button(ui: &mut Ui, words: &str, main: bool, k: f32) -> Response {
    let look = now();
    let (color, fill) = if main { (look.back, look.main) } else { (look.text, mix(look.raised, look.text, 0.07)) };
    let galley = ui.painter().layout_no_wrap(words.into(), bold(13.0 * k), color);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(24.0, 13.0) * k, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), words));
    let (warm, pressed) = (warm(ui, &response), pressed(ui, &response));
    let fill = mix(fill, if main { Color32::WHITE } else { look.text }, warm * if main { 0.35 } else { 0.1 });
    // It comes a little closer under the mouse, and goes in when you press it.
    ui.painter().rect_filled(rect.expand((1.2 * warm - 2.4 * pressed) * k), 8.0 * k, fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// A piece of text with **bold**, *slanted*, `code` and [links](https://...) in it, as one block of letters.
/// Also says where its links are.
pub fn inline(source: &str, size: f32, color: Color32, width: f32) -> (LayoutJob, Vec<(std::ops::Range<usize>, String)>) {
    let look = now();
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let mut links = Vec::new();
    let plain = |font: FontId, color: Color32| TextFormat { font_id: font, color, line_height: Some(size * 1.55), ..Default::default() };
    let (mut strong, mut slanted, mut rest, mut start) = (false, false, source, true);
    while !rest.is_empty() {
        let format = TextFormat { italics: slanted, ..plain(if strong { bold(size) } else { text(size) }, color) };
        let put = |job: &mut LayoutJob, words: &str, format: TextFormat| job.append(words, 0.0, format);
        if let Some(after) = rest.strip_prefix("**") {
            strong = !strong;
            rest = after;
        } else if let Some((code, after)) = rest.strip_prefix('`').and_then(|after| after.split_once('`')) {
            put(&mut job, code, TextFormat { valign: egui::Align::BOTTOM, background: mix(look.raised, look.text, 0.03), expand_bg: size * 0.12, ..plain(mono(size * 0.92), look.text) });
            rest = after;
        } else if let Some((words, after)) = rest.strip_prefix('[').and_then(|after| after.split_once("](")).filter(|(words, _)| !words.contains(['\n', '['])) {
            let (place, after) = after.split_once(')').unwrap_or((after, ""));
            let from = job.text.chars().count();
            put(&mut job, words, TextFormat { underline: Stroke::new(1.0, look.dim), ..format });
            links.push((from..job.text.chars().count(), place.to_string()));
            rest = after;
        } else if rest.starts_with('*') && (slanted || (start && rest[1..].starts_with(|c: char| c.is_alphanumeric()) && rest[1..].contains('*'))) {
            slanted = !slanted;
            rest = &rest[1..];
        } else {
            let next = rest.char_indices().skip(1).find(|(_, c)| ['*', '`', '['].contains(c)).map_or(rest.len(), |(at, _)| at);
            start = rest[..next].ends_with([' ', '(', '\n']);
            put(&mut job, &rest[..next], format);
            rest = &rest[next..];
        }
    }
    (job, links)
}

/// One block of an answer.
#[derive(Debug, PartialEq)]
pub enum Block {
    Text(String),
    Heading(String),
    Item { mark: String, deep: usize, text: String },
    Code { language: String, text: String },
    Quote(String),
    Picture { path: String, caption: String },
    Line,
}

/// Cuts an answer into blocks.
pub fn blocks(source: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut lines = source.lines();
    let mut open = false; // is the last block a text that can go on?
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        let was_open = std::mem::replace(&mut open, false);
        if let Some(language) = trimmed.strip_prefix("```") {
            let text: Vec<_> = lines.by_ref().take_while(|line| !line.trim_start().starts_with("```")).collect();
            blocks.push(Block::Code { language: language.trim().into(), text: text.join("\n") });
        } else if trimmed.starts_with('|') && trimmed.ends_with('|') {
            // A table: shown the way it was written, in letters of the same width.
            match blocks.last_mut() {
                Some(Block::Code { language, text }) if language == "table" => *text += &format!("\n{trimmed}"),
                _ => blocks.push(Block::Code { language: "table".into(), text: trimmed.into() }),
            }
        } else if trimmed.is_empty() {
        } else if trimmed.len() >= 3 && trimmed.chars().all(|c| c == '-') {
            blocks.push(Block::Line);
        } else if let Some(text) = trimmed.strip_prefix('#').map(|text| text.trim_start_matches('#')).filter(|text| text.starts_with(' ')) {
            blocks.push(Block::Heading(text.trim().into()));
        } else if let Some(text) = trimmed.strip_prefix('>') {
            blocks.push(Block::Quote(text.trim().into()));
        } else if let Some((caption, path)) = trimmed.strip_prefix("![").and_then(|rest| rest.strip_suffix(')')).and_then(|rest| rest.split_once("](")) {
            blocks.push(Block::Picture { path: path.into(), caption: caption.into() });
        } else if let Some((mark, text)) = item(trimmed) {
            blocks.push(Block::Item { mark, deep: (line.len() - line.trim_start().len()) / 2, text: text.into() });
            open = true;
        } else {
            match blocks.last_mut() {
                Some(Block::Text(text) | Block::Item { text, .. }) if was_open => *text += &format!("\n{trimmed}"),
                _ => blocks.push(Block::Text(trimmed.into())),
            }
            open = true;
        }
    }
    blocks
}

fn item(line: &str) -> Option<(String, &str)> {
    if let Some(text) = line.strip_prefix("- ").or(line.strip_prefix("* ")) {
        return Some(("•".into(), text));
    }
    let (number, text) = line.split_once(". ")?;
    (!number.is_empty() && number.len() < 4 && number.chars().all(|c| c.is_ascii_digit())).then(|| (format!("{number}."), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_an_answer_into_blocks() {
        let blocks = blocks("# Hello\nOne\ntwo\n\n- **a** b\n  - c\n1. d\n```rust\nfn main() {}\n```\n![me](C:/a.png)");
        assert_eq!(blocks[0], Block::Heading("Hello".into()));
        assert_eq!(blocks[1], Block::Text("One\ntwo".into()));
        assert_eq!(blocks[3], Block::Item { mark: "•".into(), deep: 1, text: "c".into() });
        assert_eq!(blocks[5], Block::Code { language: "rust".into(), text: "fn main() {}".into() });
        assert_eq!(blocks[6], Block::Picture { path: "C:/a.png".into(), caption: "me".into() });
    }

    #[test]
    fn reads_bold_code_and_links() {
        let (job, links) = inline("a **b** `c` [d](https://e.f) 2 * 3", 13.0, Color32::WHITE, 100.0);
        assert_eq!(job.text, "a b c d 2 * 3");
        assert_eq!(links, [(6..7, "https://e.f".to_string())]);
        inline("half **open `and [broken", 13.0, Color32::WHITE, 100.0);
    }
}

#[test]
fn every_mascot_can_be_petted_but_not_while_it_works() {
    for (mood, pets) in [(Mood::Calm, true), (Mood::Happy, true), (Mood::Busy, false)] {
        let mut app = egui_kittest::Harness::new_ui(move |ui| mascot(ui, Rect::from_min_size(egui::pos2(40.0, 40.0), Vec2::splat(60.0)), mood));
        let pos = egui::pos2(70.0, 70.0);
        app.event(egui::Event::PointerMoved(pos));
        app.run_steps(2);
        app.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
        app.run_steps(4);
        // The pink hearts are on a layer of their own, above everything.
        let pink = |shape: &egui::Shape| matches!(shape, egui::Shape::Mesh(mesh) if mesh.vertices.iter().any(|vertex| vertex.color.r() > 200 && vertex.color.b() > 100 && vertex.color.g() < 120));
        assert_eq!(app.output().shapes.iter().any(|shape| pink(&shape.shape)), pets, "{mood:?}");
    }
}
