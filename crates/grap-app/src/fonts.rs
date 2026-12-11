//! Text in the system's own interface font (Segoe UI on Windows, San
//! Francisco on macOS, the desktop's font on Linux), in two weights.
//!
//! If the system has no usable font, egui's built-in one is kept. A web page
//! can't read the system's fonts, so the browser version keeps it too.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

/// The font family for titles: a heavier weight of the text font.
const SEMIBOLD: &str = "semibold";

/// The semibold font at a given size, for titles.
pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

/// Sets up the text fonts. Call once at startup, before adding other fonts.
pub fn install(ctx: &egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    let (regular, semibold) = system::fonts();
    #[cfg(target_arch = "wasm32")]
    let (regular, semibold) = (None, None);
    ctx.set_fonts(definitions(regular, semibold));
}

/// egui's default fonts, with the given fonts (if any) in front, and a
/// semibold family that always exists so titles can rely on it.
fn definitions(regular: Option<FontData>, semibold: Option<FontData>) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, data: FontData| {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
    };

    if let Some(data) = regular {
        add(&mut fonts, "system-regular", data);
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "system-regular".to_owned());
    }

    // Titles fall back to the text fonts for anything the semibold lacks,
    // or for everything when there is no semibold font.
    let mut title_fonts = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(data) = semibold {
        add(&mut fonts, "system-semibold", data);
        title_fonts.insert(0, "system-semibold".to_owned());
    }
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), title_fonts);
    fonts
}

/// The fonts installed on this computer.
#[cfg(not(target_arch = "wasm32"))]
mod system {
    use eframe::egui::{self, FontData, FontTweak};
    use fontique::{
        Attributes, Collection, CollectionOptions, FontStyle, FontWeight, FontWidth, GenericFamily,
        QueryFamily, QueryFont, QueryStatus, SourceCache, SourceCacheOptions,
    };

    /// The system's interface font, regular and semibold.
    pub fn fonts() -> (Option<FontData>, Option<FontData>) {
        let mut system = SystemFonts::load();
        (system.font(400.0), system.font(600.0))
    }

    struct SystemFonts {
        collection: Collection,
        source_cache: SourceCache,
    }

    impl SystemFonts {
        fn load() -> Self {
            Self {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts: true,
                }),
                source_cache: SourceCache::new(SourceCacheOptions::default()),
            }
        }

        /// The system's interface font at `weight`, if it has one that can
        /// draw Latin text.
        fn font(&mut self, weight: f32) -> Option<FontData> {
            let mut query = self.collection.query(&mut self.source_cache);
            query.set_families(
                [GenericFamily::SystemUi, GenericFamily::SansSerif].map(QueryFamily::Generic),
            );
            query.set_attributes(Attributes::new(
                FontWidth::NORMAL,
                FontStyle::Normal,
                FontWeight::new(weight),
            ));
            let mut found = None;
            query.matches_with(|font| {
                if has_latin(font) {
                    found = Some(font.clone());
                    QueryStatus::Stop
                } else {
                    QueryStatus::Continue
                }
            });
            let font = found?;

            // A variable font holds every weight in one file: ask for ours.
            let coords = font
                .synthesis
                .variation_settings()
                .iter()
                .map(|(tag, value)| (tag.to_be_bytes(), *value));
            let tweak = FontTweak {
                coords: egui::epaint::text::VariationCoords::new(coords),
                ..FontTweak::default()
            };
            let (blob, _id) = font.blob.into_raw_parts();
            Some(FontData::from_blob(blob, font.index).tweak(tweak))
        }
    }

    fn has_latin(font: &QueryFont) -> bool {
        font.charmap()
            .is_some_and(|charmap| ['a', 'Z', '0'].iter().all(|c| charmap.map(*c).is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family<'a>(fonts: &'a FontDefinitions, family: &FontFamily) -> &'a [String] {
        fonts.families.get(family).map_or(&[], Vec::as_slice)
    }

    #[test]
    fn without_system_fonts_the_defaults_are_kept() {
        let defaults = FontDefinitions::default();
        let fonts = definitions(None, None);
        let text = family(&fonts, &FontFamily::Proportional);
        assert_eq!(text, family(&defaults, &FontFamily::Proportional));
        // Titles still have a family, with the same fonts as the text.
        assert_eq!(family(&fonts, &FontFamily::Name(SEMIBOLD.into())), text);
    }

    #[test]
    fn system_fonts_go_in_front_of_the_defaults() {
        let data = || FontData::from_static(&[]);
        let fonts = definitions(Some(data()), Some(data()));
        let text = family(&fonts, &FontFamily::Proportional);
        let titles = family(&fonts, &FontFamily::Name(SEMIBOLD.into()));
        assert_eq!(text[0], "system-regular");
        assert_eq!(titles[0], "system-semibold");
        // Anything the semibold lacks comes from the text fonts.
        assert_eq!(&titles[1..], text);
        assert!(text.len() > 1);
    }
}
