//! The app's look: soft grays, one blue accent, and generous rounding.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle,
    style::ScrollStyle,
};

/// Rounding of buttons, fields and other controls.
pub const CONTROL_RADIUS: u8 = 10;
/// Rounding of cards.
pub const CARD_RADIUS: u8 = 16;
/// Rounding of dialogs.
const WINDOW_RADIUS: u8 = 20;

/// The colors of one theme.
struct Palette {
    /// Behind everything.
    background: Color32,
    /// Cards, dialogs and menus, one step above the background.
    surface: Color32,
    /// Buttons, fields and progress tracks.
    control: Color32,
    control_hovered: Color32,
    control_pressed: Color32,
    separator: Color32,
    text: Color32,
    secondary_text: Color32,
    accent: Color32,
    warning: Color32,
    danger: Color32,
    shadow: Color32,
}

const LIGHT: Palette = Palette {
    background: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    surface: Color32::WHITE,
    control: Color32::from_rgb(0xE9, 0xE9, 0xEE),
    control_hovered: Color32::from_rgb(0xDF, 0xDF, 0xE5),
    control_pressed: Color32::from_rgb(0xD2, 0xD2, 0xD9),
    separator: Color32::from_rgb(0xE2, 0xE2, 0xE7),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    secondary_text: Color32::from_rgb(0x60, 0x60, 0x66),
    accent: Color32::from_rgb(0x00, 0x7A, 0xFF),
    warning: Color32::from_rgb(0xC9, 0x70, 0x00),
    danger: Color32::from_rgb(0xFF, 0x3B, 0x30),
    shadow: Color32::from_black_alpha(36),
};

const DARK: Palette = Palette {
    background: Color32::from_rgb(0x1C, 0x1C, 0x1E),
    surface: Color32::from_rgb(0x2C, 0x2C, 0x2E),
    control: Color32::from_rgb(0x3A, 0x3A, 0x3C),
    control_hovered: Color32::from_rgb(0x48, 0x48, 0x4A),
    control_pressed: Color32::from_rgb(0x54, 0x54, 0x58),
    separator: Color32::from_rgb(0x3A, 0x3A, 0x3C),
    text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    secondary_text: Color32::from_rgb(0xA6, 0xA6, 0xAB),
    accent: Color32::from_rgb(0x0A, 0x84, 0xFF),
    warning: Color32::from_rgb(0xFF, 0x9F, 0x0A),
    danger: Color32::from_rgb(0xFF, 0x45, 0x3A),
    shadow: Color32::from_black_alpha(110),
};

/// Sets the light and dark styles and loads the text and icon fonts. Which one shows follows the user's
/// theme setting.
pub fn install(ctx: &egui::Context) {
    crate::fonts::install(ctx);
    crate::icons::install(ctx);
    ctx.set_style_of(egui::Theme::Light, style(&LIGHT, egui::Visuals::light()));
    ctx.set_style_of(egui::Theme::Dark, style(&DARK, egui::Visuals::dark()));
}

/// The picked segment of a segmented control: raised from its track.
pub fn segment_fill(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        DARK.control_pressed
    } else {
        LIGHT.surface
    }
}

/// The picked row of the sidebar: a quiet gray, not the accent.
pub fn sidebar_selected_fill(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        DARK.control
    } else {
        Color32::from_rgb(0xD8, 0xD8, 0xDF)
    }
}

/// The sidebar sits a shade apart from the content.
pub fn sidebar_fill(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_rgb(0x16, 0x16, 0x18)
    } else {
        Color32::from_rgb(0xEC, 0xEC, 0xF0)
    }
}

fn style(palette: &Palette, base: egui::Visuals) -> egui::Style {
    let mut style = egui::Style {
        visuals: base,
        ..egui::Style::default()
    };

    let text = |size| FontId::new(size, FontFamily::Proportional);
    style.text_styles = [
        (TextStyle::Heading, crate::fonts::semibold(26.0)),
        (TextStyle::Body, text(14.5)),
        (TextStyle::Button, text(14.5)),
        (TextStyle::Small, text(12.0)),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();

    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(8.0, 8.0);
    spacing.button_padding = egui::vec2(12.0, 6.0);
    spacing.interact_size.y = 30.0;
    spacing.window_margin = Margin::same(22);
    spacing.menu_margin = Margin::same(8);
    spacing.icon_width = 18.0;
    spacing.icon_width_inner = 10.0;
    // Thin bars over the content, shown while scrolling or hovered.
    spacing.scroll = ScrollStyle::floating();

    let visuals = &mut style.visuals;
    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.surface;
    visuals.faint_bg_color = palette.surface;
    visuals.extreme_bg_color = palette.control;
    visuals.text_edit_bg_color = Some(palette.control);
    visuals.weak_text_color = Some(palette.secondary_text);
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.danger;

    visuals.window_corner_radius = CornerRadius::same(WINDOW_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(CARD_RADIUS - 2);
    visuals.window_stroke = Stroke::new(1.0, palette.separator);
    visuals.window_shadow = Shadow {
        offset: [0, 12],
        blur: 36,
        spread: 0,
        color: palette.shadow,
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: palette.shadow,
    };
    visuals.collapsing_header_frame = false;

    visuals.selection.bg_fill = palette.accent;
    // The text of a selected button, on the accent.
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);

    let radius = CornerRadius::same(CONTROL_RADIUS);
    let widgets = &mut visuals.widgets;
    for (widget, fill) in [
        (&mut widgets.noninteractive, palette.surface),
        (&mut widgets.inactive, palette.control),
        (&mut widgets.hovered, palette.control_hovered),
        (&mut widgets.active, palette.control_pressed),
        (&mut widgets.open, palette.control_hovered),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        // Shapes are told apart by their fill, not by outlines.
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0, palette.text);
        widget.corner_radius = radius;
        widget.expansion = 0.0;
    }
    // Separators and card outlines.
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.separator);

    style
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance of an opaque color.
    fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_on_every_surface() {
        for palette in [&LIGHT, &DARK] {
            for surface in [palette.background, palette.surface, palette.control] {
                assert!(contrast(palette.text, surface) >= 7.0);
                assert!(contrast(palette.secondary_text, surface) >= 4.0);
            }
            assert!(contrast(palette.warning, palette.background) >= 3.0);
        }
    }

    #[test]
    fn white_reads_on_the_accent_and_danger_fills() {
        for palette in [&LIGHT, &DARK] {
            assert!(contrast(Color32::WHITE, palette.accent) >= 3.0);
            assert!(contrast(Color32::WHITE, palette.danger) >= 3.0);
        }
    }

    #[test]
    fn both_styles_are_rounded() {
        for (palette, base) in [
            (&LIGHT, egui::Visuals::light()),
            (&DARK, egui::Visuals::dark()),
        ] {
            let style = style(palette, base);
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                CornerRadius::same(CONTROL_RADIUS)
            );
            assert_eq!(style.visuals.panel_fill, palette.background);
        }
    }
}
