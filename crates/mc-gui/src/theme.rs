//! Dark Obsidian & Emerald/Amethyst visual theme + custom toggle switch widget.

use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2};

pub const BG_MAIN: Color32 = Color32::from_rgb(0x0d, 0x11, 0x17);
pub const BG_CARD: Color32 = Color32::from_rgb(0x16, 0x1b, 0x22);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(0x1c, 0x21, 0x28);
pub const BORDER_CARD: Color32 = Color32::from_rgb(0x30, 0x36, 0x3d);
pub const INPUT_BG: Color32 = Color32::from_rgb(0x21, 0x26, 0x2d);
pub const INPUT_BORDER: Color32 = Color32::from_rgb(0x38, 0x43, 0x4f);

pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(0x10, 0xb9, 0x81);
pub const ACCENT_EMERALD_HOVER: Color32 = Color32::from_rgb(0x05, 0x96, 0x69);
pub const ACCENT_AMETHYST: Color32 = Color32::from_rgb(0x8b, 0x5c, 0xf6);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0x06, 0xb6, 0xd4);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(0xf5, 0x9e, 0x0b);
pub const ACCENT_RED: Color32 = Color32::from_rgb(0xef, 0x44, 0x44);
pub const ACCENT_RED_HOVER: Color32 = Color32::from_rgb(0xdc, 0x26, 0x26);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf0, 0xf6, 0xfc);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x8b, 0x94, 0x9e);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x6e, 0x76, 0x81);
pub const TEXT_DARK: Color32 = Color32::from_rgb(0x11, 0x18, 0x27);

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_CARD;
    visuals.panel_fill = BG_MAIN;
    visuals.faint_bg_color = BG_CARD;
    visuals.extreme_bg_color = INPUT_BG;
    visuals.code_bg_color = INPUT_BG;

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_CARD);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = INPUT_BG;
    visuals.widgets.inactive.weak_bg_fill = INPUT_BG;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, INPUT_BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_EMERALD);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = ACCENT_EMERALD_HOVER;
    visuals.widgets.active.weak_bg_fill = ACCENT_EMERALD_HOVER;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_EMERALD);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = ACCENT_EMERALD.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_EMERALD);

    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_CARD);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_CARD))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
}

pub fn inner_card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_MAIN)
        .stroke(Stroke::new(1.0_f32, BORDER_CARD))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
}

pub fn accent_button(label: &str, fill: Color32, text_color: Color32) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(text_color).strong())
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(6))
}

pub fn danger_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(ACCENT_RED)
        .stroke(Stroke::new(1.0_f32, ACCENT_RED_HOVER))
        .corner_radius(CornerRadius::same(6))
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(fg).size(11.0).strong());
        });
}

/// Animated pill toggle switch styled after modern dark-mode mod menus.
pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, label: &str, accent: Color32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let desired_size = Vec2::new(38.0, 20.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
        if response.clicked() {
            *on = !*on;
            changed = true;
        }
        let how_on = ui.ctx().animate_bool(response.id, *on);
        let visuals = ui.style().interact_selectable(&response, *on);
        let expanded = rect.expand(visuals.expansion * 0.5);
        let radius = 0.5 * expanded.height();
        let track_color = if *on { accent } else { INPUT_BG };
        let stroke_color = if *on { accent } else { INPUT_BORDER };
        ui.painter().rect(
            expanded,
            radius,
            track_color,
            Stroke::new(1.0_f32, stroke_color),
            egui::StrokeKind::Inside,
        );
        let circle_x = egui::lerp(
            (expanded.left() + radius)..=(expanded.right() - radius),
            how_on,
        );
        let center = egui::pos2(circle_x, expanded.center().y);
        ui.painter()
            .circle(center, radius - 3.0, Color32::WHITE, Stroke::NONE);

        if !label.is_empty() {
            let lbl_resp = ui.add(
                egui::Label::new(egui::RichText::new(label).color(TEXT_PRIMARY))
                    .sense(Sense::click()),
            );
            if lbl_resp.clicked() {
                *on = !*on;
                changed = true;
            }
        }
    });
    changed
}

/// Enable Windows 11 immersive dark titlebar via DWM.
#[cfg(windows)]
pub fn apply_windows_dark_titlebar(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};

    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            let dark: i32 = 1;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                    &dark as *const i32 as *const core::ffi::c_void,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }
}
