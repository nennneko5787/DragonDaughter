use eframe::egui::FontId;

/// The embedded Material Symbols family name.
pub const FAMILY: &str = "material-icons";

pub const FOLDER: &str = "\u{e2c7}";
pub const IMAGE: &str = "\u{e3f4}";
pub const CODE: &str = "\u{e86f}";
pub const DESCRIPTION: &str = "\u{e873}";
pub const ARROW_UPWARD: &str = "\u{e5d8}";
pub const HOME: &str = "\u{e9b2}";
pub const REFRESH: &str = "\u{e5d5}";

pub fn font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name(FAMILY.into()))
}

pub fn icon_for_file(name: &str) -> &'static str {
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" => IMAGE,
        "svg" => CODE,
        _ => DESCRIPTION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_icons_cover_supported_extensions() {
        assert_eq!(icon_for_file("photo.PNG"), IMAGE);
        assert_eq!(icon_for_file("photo.jpeg"), IMAGE);
        assert_eq!(icon_for_file("logo.svg"), CODE);
        assert_eq!(icon_for_file("logo.0vk"), DESCRIPTION);
        assert_eq!(icon_for_file("README"), DESCRIPTION);
    }
}
