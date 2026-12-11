//! Line icons from the [Lucide](https://lucide.dev) set, drawn with its
//! icon font so they stay sharp at any size and take the text color.

use eframe::egui::{self, FontData, FontFamily, FontInsert, FontPriority, InsertFontFamily};
pub use lucide_icons::Icon;

const FAMILY: &str = "lucide";

/// The size of an icon next to body text.
pub const SIZE: f32 = 16.0;

/// Makes the icon font available. Call once at startup.
pub fn install(ctx: &egui::Context) {
    ctx.add_font(FontInsert::new(
        FAMILY,
        FontData::from_static(lucide_icons::LUCIDE_FONT_BYTES),
        vec![InsertFontFamily {
            family: FontFamily::Name(FAMILY.into()),
            priority: FontPriority::Highest,
        }],
    ));
}

/// The icon font at a given size, for painting an icon by hand.
pub fn font(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name(FAMILY.into()))
}

/// An icon as text, to put in a label or a button.
pub fn icon(icon: Icon) -> egui::RichText {
    sized(icon, SIZE)
}

/// An icon at a given size.
pub fn sized(icon: Icon, size: f32) -> egui::RichText {
    egui::RichText::new(icon.unicode()).font(font(size))
}
