//! Colors, fonts and the small widget helpers shared by every screen. The palette mirrors the
//! WPF version so both builds look like the same program.

use std::sync::Arc;

use diskc_core::catalog::glyphs;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Frame, Label, Margin,
    Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Ui,
};

pub const BG: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xF7);
pub const CARD: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const BORDER: Color32 = Color32::from_rgb(0xE4, 0xE7, 0xEC);
pub const TEXT: Color32 = Color32::from_rgb(0x11, 0x18, 0x27);
pub const MUTED: Color32 = Color32::from_rgb(0x6B, 0x72, 0x80);
pub const ACCENT: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x1D, 0x4E, 0xD8);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xE8, 0xF0, 0xFE);
pub const SAFE: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
pub const SAFE_SOFT: Color32 = Color32::from_rgb(0xDC, 0xFC, 0xE7);
pub const REVIEW: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);
pub const REVIEW_SOFT: Color32 = Color32::from_rgb(0xFE, 0xF3, 0xC7);
pub const DANGER: Color32 = Color32::from_rgb(0xB9, 0x1C, 0x1C);
pub const TRACK: Color32 = Color32::from_rgb(0xE5, 0xE7, 0xEB);
pub const SUBTLE: Color32 = Color32::from_rgb(0xF9, 0xFA, 0xFB);
pub const GHOST_HOVER: Color32 = Color32::from_rgb(0xF3, 0xF4, 0xF6);
pub const CHECK_BORDER: Color32 = Color32::from_rgb(0xC9, 0xCE, 0xD6);
pub const CHECK_LINE: Color32 = Color32::from_rgb(0x6B, 0x6B, 0x6B);
pub const SCROLL_THUMB: Color32 = Color32::from_rgb(0xC7, 0xCB, 0xD2);
pub const SCROLL_THUMB_HOVER: Color32 = Color32::from_rgb(0xA6, 0xAD, 0xB8);

/// The bold family uses Microsoft YaHei Bold (or falls back to the regular font).
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Icons come from Segoe MDL2 Assets / Segoe Fluent Icons, the same glyphs the WPF version uses.
pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn regular(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text.into()).size(size).color(color)
}

pub fn strong(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text.into()).family(bold()).size(size).color(color)
}

pub fn icon_text(ch: char, size: f32, color: Color32) -> RichText {
    RichText::new(ch.to_string()).family(icons()).size(size).color(color)
}

/// Applies the light palette, spacing and text styles. Called once when the window is created.
pub fn setup(ctx: &egui::Context) {
    install_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    let v = &mut style.visuals;
    *v = egui::Visuals::light();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = CARD;
    v.faint_bg_color = SUBTLE;
    v.code_bg_color = SUBTLE;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = REVIEW;
    v.error_fg_color = DANGER;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    v.selection.bg_fill = ACCENT_SOFT;
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.noninteractive.bg_fill = CARD;
    v.widgets.noninteractive.weak_bg_fill = CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.noninteractive.expansion = 0.0;
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.corner_radius = CornerRadius::same(10);
    v.widgets.inactive.expansion = 0.0;
    v.widgets.hovered.bg_fill = GHOST_HOVER;
    v.widgets.hovered.weak_bg_fill = GHOST_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.corner_radius = CornerRadius::same(10);
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.bg_fill = ACCENT_SOFT;
    v.widgets.active.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.active.corner_radius = CornerRadius::same(10);
    v.widgets.active.expansion = 0.0;
    v.widgets.open.bg_fill = GHOST_HOVER;
    v.widgets.open.weak_bg_fill = GHOST_HOVER;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.open.corner_radius = CornerRadius::same(10);

    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 9.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = false;
    style.text_styles.insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(13.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Heading, FontId::new(24.0, bold()));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));
    style.interaction.tooltip_delay = 0.4;
    style.interaction.selectable_labels = false;
    ctx.set_style(style);
}

/// Loads Microsoft YaHei (simplified Chinese), its bold face and the Segoe MDL2 icon font from
/// the Windows fonts folder. Whatever is missing simply falls back to egui's built-in fonts.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:/Windows".to_string());
    let dir = std::path::Path::new(&windir).join("Fonts");

    let mut add = |key: &str, file: &str| -> bool {
        let Ok(bytes) = std::fs::read(dir.join(file)) else { return false };
        let data = FontData::from_owned(bytes);
        fonts.font_data.insert(key.to_string(), Arc::new(data));
        true
    };
    // A .ttc holds several faces; index 0 is Microsoft YaHei proper, which includes the UI glyphs.
    let has_zh = add("yahei", "msyh.ttc") || add("yahei", "msyh.ttf") || add("yahei", "simhei.ttf") || add("yahei", "Deng.ttf");
    let has_bold = add("yahei_bold", "msyhbd.ttc") || add("yahei_bold", "Dengb.ttf");
    let has_icons = add("icons", "segmdl2.ttf") || add("icons", "SegoeIcons.ttf");

    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let latin = defaults.iter().find(|n| n.starts_with("Ubuntu")).cloned().unwrap_or_else(|| "Ubuntu-Light".to_string());
    let emoji: Vec<String> = defaults.iter().filter(|n| !n.starts_with("Ubuntu")).cloned().collect();

    let mut proportional = Vec::new();
    if has_zh {
        proportional.push("yahei".to_string());
    }
    proportional.extend(emoji.iter().cloned());
    proportional.push(latin.clone());
    fonts.families.insert(FontFamily::Proportional, proportional);

    let mut bold = Vec::new();
    if has_bold {
        bold.push("yahei_bold".to_string());
    }
    if has_zh {
        bold.push("yahei".to_string());
    }
    bold.push(latin.clone());
    fonts.families.insert(bold_family_name(), bold);

    let mut icons = Vec::new();
    if has_icons {
        icons.push("icons".to_string());
    }
    icons.push(if has_zh { "yahei".to_string() } else { latin.clone() });
    fonts.families.insert(icon_family_name(), icons);

    if has_zh {
        if let Some(mono) = fonts.families.get(&FontFamily::Monospace).cloned() {
            let mut mono = mono;
            mono.push("yahei".to_string());
            fonts.families.insert(FontFamily::Monospace, mono);
        }
    }
    ctx.set_fonts(fonts);
}

fn bold_family_name() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn icon_family_name() -> FontFamily {
    FontFamily::Name("icons".into())
}

// ---------------------------------------------------------------- frames

/// The white rounded card with a thin border used for every panel.
pub fn card() -> Frame {
    Frame::new().fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(14).inner_margin(Margin::same(16))
}

pub fn card_padded(padding: i8) -> Frame {
    card().inner_margin(Margin::same(padding))
}

// ---------------------------------------------------------------- buttons

fn apply_button_visuals(ui: &mut Ui, fill: Color32, hover: Color32, active: Color32, stroke: Stroke) {
    let w = &mut ui.style_mut().visuals.widgets;
    for slot in [&mut w.inactive, &mut w.noninteractive, &mut w.hovered, &mut w.active, &mut w.open] {
        slot.expansion = 0.0;
        slot.bg_stroke = stroke;
        slot.fg_stroke = Stroke::new(1.0_f32, TEXT);
    }
    w.inactive.weak_bg_fill = fill;
    w.inactive.bg_fill = fill;
    w.noninteractive.weak_bg_fill = fill;
    w.noninteractive.bg_fill = fill;
    w.open.weak_bg_fill = fill;
    w.open.bg_fill = fill;
    w.hovered.weak_bg_fill = hover;
    w.hovered.bg_fill = hover;
    w.active.weak_bg_fill = active;
    w.active.bg_fill = active;
}

/// The big blue button used for the main action on each screen.
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let fill = if enabled { ACCENT } else { ACCENT.gamma_multiply(0.45) };
    let hover = if enabled { ACCENT_HOVER } else { fill };
    let color = if enabled { Color32::WHITE } else { Color32::from_white_alpha(215) };
    let label = RichText::new(text).family(bold()).size(15.0).color(color);
    ui.scope(|ui| {
        ui.style_mut().spacing.button_padding = egui::vec2(24.0, 11.0);
        apply_button_visuals(ui, fill, hover, hover, Stroke::NONE);
        let resp = ui.add_enabled(enabled, egui::Button::new(label).corner_radius(12));
        if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
    })
    .inner
}

/// The quiet white button with a thin outline.
pub fn ghost_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let fill = if enabled { CARD } else { SUBTLE };
    let hover = if enabled { GHOST_HOVER } else { fill };
    let color = if enabled { TEXT } else { MUTED };
    let label = RichText::new(text).size(14.0).color(color);
    ui.scope(|ui| {
        ui.style_mut().spacing.button_padding = egui::vec2(16.0, 9.0);
        apply_button_visuals(ui, fill, hover, hover, Stroke::new(1.0_f32, BORDER));
        let resp = ui.add_enabled(enabled, egui::Button::new(label).corner_radius(10));
        if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
    })
    .inner
}

/// A small square outlined button holding one Segoe MDL2 glyph (refresh, up).
pub fn icon_button(ui: &mut Ui, ch: char, tip: &str, enabled: bool) -> Response {
    let fill = if enabled { CARD } else { SUBTLE };
    let hover = if enabled { GHOST_HOVER } else { fill };
    let color = if enabled { TEXT } else { MUTED };
    let label = RichText::new(ch.to_string()).family(icons()).size(13.0).color(color);
    ui.scope(|ui| {
        ui.style_mut().spacing.button_padding = egui::vec2(9.0, 8.0);
        apply_button_visuals(ui, fill, hover, hover, Stroke::new(1.0_f32, BORDER));
        let resp = ui.add_enabled(enabled, egui::Button::new(label).corner_radius(10));
        if enabled { resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip) } else { resp }
    })
    .inner
}

/// A borderless accent-coloured text button ("查看 3 项明细 ⌄").
pub fn link_button(ui: &mut Ui, text: &str, glyph: Option<char>) -> Response {
    ui.scope(|ui| {
        apply_button_visuals(ui, Color32::TRANSPARENT, Color32::TRANSPARENT, Color32::TRANSPARENT, Stroke::NONE);
        ui.style_mut().spacing.button_padding = egui::vec2(2.0, 2.0);
        let mut job = egui::text::LayoutJob::default();
        job.append(text, 0.0, egui::TextFormat { font_id: FontId::new(12.5, bold()), color: ACCENT, ..Default::default() });
        if let Some(ch) = glyph {
            job.append(&ch.to_string(), 4.0, egui::TextFormat { font_id: FontId::new(10.0, icons()), color: ACCENT, ..Default::default() });
        }
        ui.add(egui::Button::new(job).frame(false)).on_hover_cursor(CursorIcon::PointingHand)
    })
    .inner
}

/// A pill in the title bar ("清理", "空间地图").
pub fn nav_pill(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let fill = if selected { ACCENT_SOFT } else { Color32::TRANSPARENT };
    let hover = if selected { ACCENT_SOFT } else { GHOST_HOVER };
    let label = if selected {
        RichText::new(text).family(bold()).size(14.0).color(ACCENT)
    } else {
        RichText::new(text).size(14.0).color(MUTED)
    };
    ui.scope(|ui| {
        ui.style_mut().spacing.button_padding = egui::vec2(18.0, 8.0);
        apply_button_visuals(ui, fill, hover, hover, Stroke::NONE);
        ui.add(egui::Button::new(label).corner_radius(16)).on_hover_cursor(CursorIcon::PointingHand)
    })
    .inner
}

// ---------------------------------------------------------------- small pieces

/// Rounded label such as "安全" (green) or "由你决定" (amber).
pub fn badge(ui: &mut Ui, text: &str, review: bool) {
    let (bg, fg) = if review { (REVIEW_SOFT, REVIEW) } else { (SAFE_SOFT, SAFE) };
    Frame::new().fill(bg).corner_radius(7).inner_margin(Margin::symmetric(7, 2)).show(ui, |ui| {
        ui.add(Label::new(strong(text, 11.0, fg)));
    });
}

/// The accent-tinted rounded square that holds a category icon.
pub fn icon_tile(ui: &mut Ui, ch: char, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(10), ACCENT_SOFT);
    painter.text(rect.center(), Align2::CENTER_CENTER, ch.to_string(), FontId::new(size * 0.45, icons()), ACCENT);
}

/// A plain rounded circle with a glyph in the middle (done screen, confirm header).
pub fn glyph_circle(ui: &mut Ui, ch: char, diameter: f32, bg: Color32, fg: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(diameter, diameter), Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), diameter / 2.0, bg);
    painter.text(rect.center(), Align2::CENTER_CENTER, ch.to_string(), FontId::new(diameter * 0.42, icons()), fg);
}

/// A small check box drawn like the WPF one: a white square with a dark outline and a black tick.
pub fn checkbox(ui: &mut Ui, checked: &mut bool, enabled: bool) -> Response {
    let size = 18.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), sense);
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    if enabled && resp.clicked() {
        *checked = !*checked;
    }
    let painter = ui.painter();
    let radius = CornerRadius::same(2);
    let line = if enabled { CHECK_LINE } else { CHECK_BORDER };
    painter.rect_filled(rect, radius, if enabled { CARD } else { SUBTLE });
    painter.rect_stroke(rect, radius, Stroke::new(1.0_f32, line), StrokeKind::Inside);
    if *checked {
        let tick = if enabled { Color32::from_rgb(0x1F, 0x1F, 0x1F) } else { MUTED };
        painter.text(rect.center(), Align2::CENTER_CENTER, glyphs::CHECK.to_string(), FontId::new(12.5, icons()), tick);
    }
    resp
}

/// Gives the outer scroll area a thin light-gray thumb (egui takes the thumb colour from the
/// widget fg colour, which defaults to the dark text colour here).
pub fn scroll_style(ui: &mut Ui) {
    let w = &mut ui.style_mut().visuals.widgets;
    w.inactive.fg_stroke.color = SCROLL_THUMB;
    w.hovered.fg_stroke.color = SCROLL_THUMB_HOVER;
    w.active.fg_stroke.color = SCROLL_THUMB_HOVER;
}

/// Restores the normal text colours inside the scroll area's content.
pub fn scroll_content_style(ui: &mut Ui) {
    let w = &mut ui.style_mut().visuals.widgets;
    w.inactive.fg_stroke.color = TEXT;
    w.hovered.fg_stroke.color = TEXT;
    w.active.fg_stroke.color = TEXT;
}

