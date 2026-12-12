use cosmic_text::{
    Attrs, Buffer, Command, Family, FontSystem, LayoutGlyph, Metrics, Shaping, SwashCache,
    SwashContent, Weight, Wrap,
};

use crate::model::{PathCommand, TextShape};

pub const LINE_HEIGHT_RATIO: f32 = 1.25;

pub struct TextEngine {
    pub(crate) font_system: FontSystem,
    pub(crate) swash_cache: SwashCache,
}

pub struct TextBitmap {
    pub x: f32,
    pub y: f32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct TextVector {
    pub commands: Vec<PathCommand>,
    pub bitmaps: Vec<TextBitmap>,
}

pub struct TextLine {
    /// Baseline offset from the top of the text block, in layout units.
    pub baseline: f32,
    pub width: f32,
    pub glyphs: Vec<LayoutGlyph>,
}

pub struct TextLayout {
    pub width: f32,
    pub height: f32,
    pub lines: Vec<TextLine>,
}

impl TextEngine {
    pub fn new() -> Self {
        let mut font_system = FontSystem::new();
        // Bundle a Japanese family so Android / iOS and desktop all have the
        // same project fonts even when the OS does not expose font files.
        font_system
            .db_mut()
            .load_font_data(include_bytes!("../assets/NotoSansJP-Regular.otf").to_vec());
        font_system
            .db_mut()
            .load_font_data(include_bytes!("../assets/NotoSansJP-Bold.otf").to_vec());

        #[cfg(target_os = "android")]
        font_system.db_mut().load_fonts_dir("/system/fonts");

        #[cfg(target_os = "ios")]
        for dir in [
            "/System/Library/Fonts",
            "/System/Library/Fonts/LanguageSupport",
            "/System/Library/Fonts/Core",
            "/System/Library/Fonts/CoreAddition",
        ] {
            font_system.db_mut().load_fonts_dir(dir);
        }

        for path in crate::fonts::installed_font_files() {
            let _ = font_system.db_mut().load_font_file(path);
        }

        Self {
            font_system,
            swash_cache: SwashCache::new(),
        }
    }

    pub fn families(&self) -> Vec<String> {
        let mut names = std::collections::BTreeSet::new();
        for face in self.font_system.db().faces() {
            for (family, _language) in &face.families {
                if !family.is_empty() {
                    names.insert(family.clone());
                }
            }
        }
        let mut names: Vec<String> = names.into_iter().collect();
        names.sort_by_key(|name| name.to_lowercase());
        names
    }

    pub fn measure(
        &mut self,
        content: &str,
        family: &str,
        size: f32,
        bold: bool,
        wrap_width: Option<f32>,
    ) -> (f32, f32) {
        let layout = self.layout_scaled(content, family, size, bold, wrap_width, 1.0);
        (layout.width, layout.height)
    }

    /// Lay out text for rendering at `scale` (device pixels per document unit).
    pub fn layout_scaled(
        &mut self,
        content: &str,
        family: &str,
        size: f32,
        bold: bool,
        wrap_width: Option<f32>,
        scale: f32,
    ) -> TextLayout {
        let font_size = (size * scale).max(0.5);
        let metrics = Metrics::new(font_size, font_size * LINE_HEIGHT_RATIO);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);

        let attrs = Attrs::new().family(Family::Name(family)).weight(if bold {
            Weight::BOLD
        } else {
            Weight::NORMAL
        });

        let mut buffer = buffer.borrow_with(&mut self.font_system);
        match wrap_width {
            Some(width) => {
                buffer.set_size(Some((width * scale).max(1.0)), None);
                buffer.set_wrap(Wrap::Word);
            }
            None => {
                buffer.set_size(None, None);
                buffer.set_wrap(Wrap::None);
            }
        }
        buffer.set_text(content, &attrs, Shaping::Advanced, None);

        let mut width: f32 = 0.0;
        let mut height: f32 = metrics.line_height;
        let mut lines = Vec::new();

        for run in buffer.layout_runs() {
            let glyph_width = run
                .glyphs
                .iter()
                .fold(0.0_f32, |acc, glyph| acc.max(glyph.x + glyph.w));
            let line_width = run.line_w.max(glyph_width);
            width = width.max(line_width);
            height = height.max(run.line_top + run.line_height);
            lines.push(TextLine {
                baseline: run.line_y,
                width: line_width,
                glyphs: run.glyphs.to_vec(),
            });
        }

        if let Some(wrap) = wrap_width {
            width = width.max(wrap * scale);
        }

        TextLayout {
            width,
            height,
            lines,
        }
    }

    /// Convert all glyphs of a text element to path commands in document coordinates.
    ///
    /// The returned paths use non-zero winding and are y-down.
    pub fn outlined_text(&mut self, text: &TextShape) -> Vec<PathCommand> {
        self.text_vector(text).commands
    }

    /// Convert glyphs to vector paths. Glyphs without outlines (e.g. color emoji)
    /// are returned as RGBA bitmaps positioned in document coordinates.
    pub fn text_vector(&mut self, text: &TextShape) -> TextVector {
        let layout = self.layout_scaled(
            &text.content,
            &text.family,
            text.size,
            text.bold,
            text.wrap_width,
            1.0,
        );
        let top = text.y;
        let block_left = text.x - text.align.anchor_offset(layout.width);
        let mut commands = Vec::new();
        let mut bitmaps = Vec::new();

        for line in &layout.lines {
            let line_left = block_left + text.align.line_offset(layout.width, line.width);
            for glyph in &line.glyphs {
                let glyph_x = line_left + glyph.x + glyph.x_offset * glyph.font_size;
                let glyph_y = top + line.baseline + glyph.y - glyph.y_offset * glyph.font_size;
                let physical = glyph.physical((line_left, top + line.baseline), 1.0);

                let mut has_outline = false;
                {
                    let outline = self
                        .swash_cache
                        .get_outline_commands(&mut self.font_system, physical.cache_key);
                    if let Some(outline) = outline {
                        has_outline = true;
                        for command in outline {
                            match *command {
                                Command::MoveTo(p) => commands.push(PathCommand::MoveTo {
                                    x: glyph_x + p.x,
                                    y: glyph_y - p.y,
                                }),
                                Command::LineTo(p) => commands.push(PathCommand::LineTo {
                                    x: glyph_x + p.x,
                                    y: glyph_y - p.y,
                                }),
                                Command::QuadTo(p1, p2) => commands.push(PathCommand::QuadTo {
                                    cx: glyph_x + p1.x,
                                    cy: glyph_y - p1.y,
                                    x: glyph_x + p2.x,
                                    y: glyph_y - p2.y,
                                }),
                                Command::CurveTo(p1, p2, p3) => {
                                    commands.push(PathCommand::CubicTo {
                                        c1x: glyph_x + p1.x,
                                        c1y: glyph_y - p1.y,
                                        c2x: glyph_x + p2.x,
                                        c2y: glyph_y - p2.y,
                                        x: glyph_x + p3.x,
                                        y: glyph_y - p3.y,
                                    })
                                }
                                Command::Close => commands.push(PathCommand::Close),
                            }
                        }
                    }
                }

                if has_outline {
                    continue;
                }

                let image = self
                    .swash_cache
                    .get_image(&mut self.font_system, physical.cache_key);
                let Some(image) = image else {
                    continue;
                };
                let width = image.placement.width;
                let height = image.placement.height;
                if width == 0 || height == 0 {
                    continue;
                }
                let mut rgba = Vec::with_capacity((width * height * 4) as usize);
                match image.content {
                    SwashContent::Mask => {
                        for &coverage in &image.data {
                            rgba.extend_from_slice(&[
                                text.color.r,
                                text.color.g,
                                text.color.b,
                                ((coverage as u32 * text.color.a as u32 + 127) / 255) as u8,
                            ]);
                        }
                    }
                    SwashContent::Color => {
                        if image.data.len() >= (width * height * 4) as usize {
                            rgba.extend_from_slice(&image.data);
                        } else {
                            continue;
                        }
                    }
                    SwashContent::SubpixelMask => continue,
                }

                bitmaps.push(TextBitmap {
                    x: physical.x as f32 + image.placement.left as f32,
                    y: physical.y as f32 - image.placement.top as f32,
                    width,
                    height,
                    rgba,
                });
            }
        }

        TextVector { commands, bitmaps }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_japanese_font_is_available() {
        let engine = TextEngine::new();
        let families = engine.families();
        assert!(
            families.iter().any(|family| family == "Noto Sans JP"),
            "bundled family missing: {families:?}"
        );
    }

    #[test]
    fn bundled_japanese_font_outlines_glyphs() {
        let mut engine = TextEngine::new();
        let text = TextShape {
            x: 0.0,
            y: 0.0,
            content: "ドラゴン".to_owned(),
            family: "Noto Sans JP".to_owned(),
            size: 64.0,
            bold: false,
            align: crate::model::TextAlign::Left,
            color: crate::model::Rgba::new(0, 0, 0, 255),
            wrap_width: None,
            transform: crate::model::Transform::default(),
        };
        let vector = engine.text_vector(&text);
        assert!(
            vector.commands.len() > 20,
            "bundled Japanese glyphs did not produce outlines: {}",
            vector.commands.len()
        );
    }
}
