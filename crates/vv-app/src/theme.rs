//! Black-and-white chrome: neutral grays for panels, widgets and text.
//! Color is functional only — the logo orange marks selection, keyframes
//! and active toggles in the painters, red marks the playhead and errors.

use egui::{Color32, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle};

/// The orange of the logo: clip/keyframe selection, active toggles, curves.
/// Functional, never chrome: it must stay visible on both themes.
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x6A, 0x1F);
/// The accent darkened enough to carry light text on top of it.
pub(crate) const ACCENT_FILL: Color32 = Color32::from_rgb(0xA8, 0x45, 0x14);
/// Translucent accent for box selections.
pub(crate) const ACCENT_TRANSLUCENT: Color32 = Color32::from_rgba_premultiplied(40, 17, 5, 40);
/// Errors: media offline, audio clipping.
pub(crate) const ERROR: Color32 = Color32::from_rgb(230, 70, 70);
pub(crate) const PLAYHEAD: Color32 = Color32::from_rgb(220, 50, 50);

const fn gray(v: u8) -> Color32 {
    Color32::from_gray(v)
}

/// One neutral palette; `dark` and `light` are mirror images.
struct Palette {
    /// Behind the panels (text edits, plot areas).
    extreme: Color32,
    panel: Color32,
    window: Color32,
    faint: Color32,
    code_bg: Color32,
    text: Color32,
    weak_text: Color32,
    /// Hairline borders and separators.
    border: Color32,
    /// Widget fills: resting, hovered/open, pressed.
    fill: Color32,
    fill_hover: Color32,
    fill_active: Color32,
    /// Text on `fill_active`. Never the inverse of the panel: egui derives
    /// `strong_text_color()` from the active widget, so an inverted active
    /// fill would make strong labels invisible on the panel. The inverted
    /// look lives in `selection` instead, which egui pairs with its stroke.
    text_active: Color32,
    selection_bg: Color32,
    selection_text: Color32,
    hyperlink: Color32,
    shadow_alpha: u8,
}

const DARK: Palette = Palette {
    extreme: gray(0x0A),
    panel: gray(0x11),
    window: gray(0x11),
    faint: gray(0x16),
    code_bg: gray(0x1C),
    text: gray(0xF2),
    weak_text: gray(0xA3),
    border: gray(0x2A),
    fill: gray(0x1C),
    fill_hover: gray(0x26),
    fill_active: gray(0x3A),
    text_active: Color32::WHITE,
    selection_bg: gray(0xF2),
    selection_text: gray(0x0A),
    hyperlink: gray(0xD4),
    shadow_alpha: 110,
};

const LIGHT: Palette = Palette {
    extreme: gray(0xFA),
    panel: Color32::WHITE,
    window: Color32::WHITE,
    faint: gray(0xF4),
    code_bg: gray(0xEE),
    text: gray(0x11),
    weak_text: gray(0x55),
    border: gray(0xE2),
    fill: gray(0xF0),
    fill_hover: gray(0xE6),
    fill_active: gray(0xD9),
    text_active: gray(0x0A),
    selection_bg: gray(0x11),
    selection_text: Color32::WHITE,
    hyperlink: gray(0x26),
    shadow_alpha: 48,
};

fn apply_palette(style: &mut egui::Style, p: &Palette) {
    style.animation_time = 0.18;
    style.spacing.item_spacing = egui::vec2(8.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(10);
    style.spacing.menu_margin = egui::Margin::same(6);
    // Small stays close to egui's 9pt: dense timeline labels use it, and a
    // jump to 11.5 would reflow panels that size themselves by text.
    for (text_style, size, family) in [
        (TextStyle::Small, 10.5, FontFamily::Proportional),
        (TextStyle::Body, 13.5, FontFamily::Proportional),
        (TextStyle::Button, 13.5, FontFamily::Proportional),
        (TextStyle::Heading, 17.0, FontFamily::Proportional),
        (TextStyle::Monospace, 12.5, FontFamily::Monospace),
    ] {
        style
            .text_styles
            .insert(text_style, FontId::new(size, family));
    }

    let v = &mut style.visuals;
    // No override_text_color: egui bakes it into every galley, which would
    // paint selected labels in the panel text color on the inverted
    // selection fill (white on white). The noninteractive widget below
    // carries the primary text color instead.
    v.override_text_color = None;
    v.weak_text_color = Some(p.weak_text);
    v.hyperlink_color = p.hyperlink;
    v.faint_bg_color = p.faint;
    v.extreme_bg_color = p.extreme;
    v.text_edit_bg_color = Some(p.extreme);
    v.code_bg_color = p.code_bg;
    v.warn_fg_color = ACCENT;
    v.error_fg_color = ERROR;
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.window_fill = p.window;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(p.shadow_alpha),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(p.shadow_alpha),
    };
    v.panel_fill = p.panel;
    v.selection.bg_fill = p.selection_bg;
    v.selection.stroke = Stroke::new(1.0, p.selection_text);
    v.ime_composition.active_underline_stroke = Stroke::new(2.0, p.text);
    v.ime_composition.inactive_underline_stroke = Stroke::new(1.0, p.weak_text);
    v.text_cursor.stroke = Stroke::new(1.5, p.text);
    v.disabled_alpha = 0.45;

    let widget = |fill: Color32, text: Color32| egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0, p.border),
        corner_radius: CornerRadius::same(6),
        fg_stroke: Stroke::new(1.0, text),
        // No growth on hover: dense panels must not shift under the cursor.
        expansion: 0.0,
    };
    v.widgets.noninteractive = widget(p.panel, p.text);
    v.widgets.inactive = widget(p.fill, p.text);
    v.widgets.hovered = widget(p.fill_hover, p.text);
    v.widgets.open = widget(p.fill_hover, p.text);
    v.widgets.active = widget(p.fill_active, p.text_active);
}

/// Styles both themes, then defaults to dark: a video editor's chrome must
/// not glare around the viewer, whatever the system preference says. The
/// light palette is ready; what is missing for a user toggle is only a
/// setting plus a `ctx.set_theme` call when it changes.
pub(crate) fn apply(ctx: &egui::Context) {
    ctx.style_mut_of(egui::Theme::Dark, |style| apply_palette(style, &DARK));
    ctx.style_mut_of(egui::Theme::Light, |style| apply_palette(style, &LIGHT));
    ctx.set_theme(egui::ThemePreference::Dark);
}
