use tiny_skia::{
    BlendMode as TsBlendMode, Color as TsColor, FillRule, FilterQuality, LineCap, LineJoin, Path,
    PathBuilder, PathSegment, Pixmap, PixmapPaint, PixmapRef, Transform,
};

use crate::model::{
    BlendMode, Document, Element, EllipseShape, MaskKind, Mat2D, Object, Paint, PartialColorMask,
    PathCommand, RectShape, StarShape, TextShape, star_vertices,
};
use crate::text::TextEngine;

/// Rasterize the whole document at `scale` device pixels per document unit.
pub fn render_document(doc: &Document, scale: f32, engine: &mut TextEngine) -> Pixmap {
    let scale = scale.max(0.01);
    let width = (doc.width * scale).round().max(1.0) as u32;
    let height = (doc.height * scale).round().max(1.0) as u32;
    let mut pixmap = Pixmap::new(width, height).expect("valid pixmap size");

    if let Some(background) = doc.background {
        pixmap.fill(background.to_tiny());
    }

    for object in &doc.objects {
        render_object(&mut pixmap, object, engine, 1.0, scale, Mat2D::IDENTITY);
    }

    pixmap
}

fn render_object(
    pixmap: &mut Pixmap,
    object: &Object,
    engine: &mut TextEngine,
    parent_opacity: f32,
    scale: f32,
    parent: Mat2D,
) {
    if !object.visible || object.opacity <= 0.0 {
        return;
    }
    let opacity = parent_opacity * object.opacity.clamp(0.0, 1.0);
    if !crate::effects::contains_image(&object.element) {
        for (color, offset_x, offset_y, shadow_opacity) in
            crate::effects::shadow_specs(&object.effects)
        {
            if shadow_opacity <= 0.0 {
                continue;
            }
            let mut shadow = object.element.clone();
            crate::effects::apply_shadow_color(&mut shadow, color);
            crate::effects::clear_nested_effects(&mut shadow);
            shadow.translate(offset_x, offset_y);
            render_element(
                pixmap,
                &shadow,
                engine,
                opacity * shadow_opacity,
                scale,
                parent,
            );
        }
    }

    let mut element = object.element.clone();
    crate::effects::apply_color_effects(&mut element, &object.effects);
    let paint_effects: Vec<&crate::model::Effect> = object
        .effects
        .iter()
        .filter(|effect| {
            effect.enabled
                && matches!(
                    effect.kind,
                    crate::model::EffectKind::ForegroundFill { .. }
                        | crate::model::EffectKind::PartialColor { .. }
                )
        })
        .collect();
    if paint_effects.is_empty() {
        render_element(pixmap, &element, engine, opacity, scale, parent);
        return;
    }

    let width = pixmap.width();
    let height = pixmap.height();
    let mut object_alpha = Pixmap::new(width, height).expect("valid mask size");
    render_element(
        &mut object_alpha,
        &object.element,
        engine,
        1.0,
        scale,
        parent,
    );
    let mut layer = Pixmap::new(width, height).expect("valid layer size");
    render_element(&mut layer, &element, engine, 1.0, scale, parent);

    for effect in paint_effects {
        match &effect.kind {
            crate::model::EffectKind::ForegroundFill {
                color,
                opacity,
                blend,
                brush_only,
            } => {
                if *brush_only {
                    layer.fill(TsColor::TRANSPARENT);
                }
                let tint = tinted_overlay(*color, &object_alpha, None, width, height);
                layer.draw_pixmap(
                    0,
                    0,
                    tint.as_ref(),
                    &PixmapPaint {
                        opacity: *opacity,
                        blend_mode: blend_mode(*blend),
                        quality: FilterQuality::Nearest,
                    },
                    Transform::identity(),
                    None,
                );
            }
            crate::model::EffectKind::PartialColor {
                color,
                opacity,
                blend,
                mask,
            } => {
                let region = render_mask(object, mask, engine, scale, parent, width, height);
                let tint = tinted_overlay(*color, &object_alpha, Some(&region), width, height);
                layer.draw_pixmap(
                    0,
                    0,
                    tint.as_ref(),
                    &PixmapPaint {
                        opacity: *opacity,
                        blend_mode: blend_mode(*blend),
                        quality: FilterQuality::Nearest,
                    },
                    Transform::identity(),
                    None,
                );
            }
            _ => {}
        }
    }
    pixmap.draw_pixmap(
        0,
        0,
        layer.as_ref(),
        &PixmapPaint {
            opacity,
            blend_mode: TsBlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        },
        Transform::identity(),
        None,
    );
}

pub fn foreground_fill_overlay_png(
    object: &Object,
    color: crate::model::Rgba,
    engine: &mut TextEngine,
    scale: f32,
    parent: Mat2D,
    width: u32,
    height: u32,
) -> Option<Vec<u8>> {
    let mut object_alpha = Pixmap::new(width, height)?;
    render_element(
        &mut object_alpha,
        &object.element,
        engine,
        1.0,
        scale,
        parent,
    );
    let tint = tinted_overlay(color, &object_alpha, None, width, height);
    tint.encode_png().ok()
}

#[allow(clippy::too_many_arguments)]
pub fn partial_color_overlay_png(
    object: &Object,
    color: crate::model::Rgba,
    mask: &PartialColorMask,
    engine: &mut TextEngine,
    scale: f32,
    parent: Mat2D,
    width: u32,
    height: u32,
) -> Option<Vec<u8>> {
    let mut object_alpha = Pixmap::new(width, height)?;
    render_element(
        &mut object_alpha,
        &object.element,
        engine,
        1.0,
        scale,
        parent,
    );
    let region = render_mask(object, mask, engine, scale, parent, width, height);
    let tint = tinted_overlay(color, &object_alpha, Some(&region), width, height);
    tint.encode_png().ok()
}

fn tinted_overlay(
    color: crate::model::Rgba,
    object_alpha: &Pixmap,
    region: Option<&Pixmap>,
    width: u32,
    height: u32,
) -> Pixmap {
    let mut tint = Pixmap::new(width, height).expect("valid tint size");
    tint.fill(TsColor::from_rgba8(color.r, color.g, color.b, color.a));
    let mask_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: TsBlendMode::DestinationIn,
        quality: FilterQuality::Nearest,
    };
    tint.draw_pixmap(
        0,
        0,
        object_alpha.as_ref(),
        &mask_paint,
        Transform::identity(),
        None,
    );
    if let Some(region) = region {
        tint.draw_pixmap(
            0,
            0,
            region.as_ref(),
            &mask_paint,
            Transform::identity(),
            None,
        );
    }
    tint
}

fn render_mask(
    object: &Object,
    mask: &PartialColorMask,
    engine: &mut TextEngine,
    scale: f32,
    parent: Mat2D,
    width: u32,
    height: u32,
) -> Pixmap {
    let mut result = Pixmap::new(width, height).expect("valid region size");
    let bounds = object.element.bounds(engine);
    let object_matrix = parent.multiply(object.element.selection_matrix(bounds));
    let x = bounds.x + mask.x * bounds.w;
    let y = bounds.y + mask.y * bounds.h;
    let w = (mask.w * bounds.w).max(0.01);
    let h = (mask.h * bounds.h).max(0.01);
    let transform = crate::model::Transform {
        rotation: mask.rotation,
        ..crate::model::Transform::default()
    };
    let paint = Paint::filled(crate::model::Rgba::WHITE);
    let mask_element = match mask.kind {
        MaskKind::Rect => Element::Rect(RectShape {
            x,
            y,
            w,
            h,
            radius: 0.0,
            paint,
            transform,
        }),
        MaskKind::Ellipse => Element::Ellipse(EllipseShape {
            x,
            y,
            w,
            h,
            paint,
            transform,
        }),
        MaskKind::Star => Element::Star(StarShape {
            x,
            y,
            w,
            h,
            points: mask.points.max(3),
            inner_ratio: mask.inner_ratio.clamp(0.1, 0.9),
            paint,
            transform,
        }),
        MaskKind::Svg => {
            if let Some(data) = &mask.svg {
                let shape = crate::model::SvgShape {
                    x,
                    y,
                    w,
                    h,
                    data: data.clone(),
                    transform,
                };
                draw_svg(
                    &mut result,
                    &shape,
                    1.0,
                    scale,
                    Mat2D::scale(scale, scale).multiply(object_matrix),
                );
            }
            return result;
        }
    };
    render_element(
        &mut result,
        &mask_element,
        engine,
        1.0,
        scale,
        object_matrix,
    );
    result
}

fn blend_mode(mode: BlendMode) -> TsBlendMode {
    match mode {
        BlendMode::Normal => TsBlendMode::SourceOver,
        BlendMode::Multiply => TsBlendMode::Multiply,
        BlendMode::Screen => TsBlendMode::Screen,
        BlendMode::Add => TsBlendMode::Plus,
        BlendMode::Overlay => TsBlendMode::Overlay,
        BlendMode::Darken => TsBlendMode::Darken,
        BlendMode::Lighten => TsBlendMode::Lighten,
        BlendMode::Difference => TsBlendMode::Difference,
    }
}

fn render_element(
    pixmap: &mut Pixmap,
    element: &Element,
    engine: &mut TextEngine,
    opacity: f32,
    scale: f32,
    parent: Mat2D,
) {
    let bounds = element.bounds(engine);
    let local = parent.multiply(element.selection_matrix(bounds));
    let device = Mat2D::scale(scale, scale).multiply(local);

    match element {
        Element::Rect(rect) => {
            if let Some(path) = rect_path(rect)
                && let Some(path) = transform_path(&path, device)
            {
                draw_paint(pixmap, &path, &rect.paint, opacity, scale, false);
            }
        }
        Element::Ellipse(ellipse) => {
            if let Some(path) = ellipse_path(ellipse)
                && let Some(path) = transform_path(&path, device)
            {
                draw_paint(pixmap, &path, &ellipse.paint, opacity, scale, false);
            }
        }
        Element::Star(star) => {
            if let Some(path) = star_path(star)
                && let Some(path) = transform_path(&path, device)
            {
                draw_paint(pixmap, &path, &star.paint, opacity, scale, false);
            }
        }
        Element::Text(text) => {
            draw_text(pixmap, text, engine, opacity, device);
        }
        Element::Path(path_shape) => {
            let matrix = device.multiply(path_shape.base_matrix());
            if let Some(path) = commands_path(&path_shape.commands, matrix) {
                draw_paint(
                    pixmap,
                    &path,
                    &path_shape.paint,
                    opacity,
                    scale,
                    path_shape.even_odd,
                );
            }
        }
        Element::Image(image) => {
            draw_image(pixmap, image, opacity, device);
        }
        Element::Svg(svg) => {
            draw_svg(pixmap, svg, opacity, scale, device);
        }
        Element::Group(group) => {
            for child in &group.children {
                render_object(pixmap, child, engine, opacity, scale, local);
            }
        }
    }
}

pub fn encode_png(doc: &Document, scale: f32, engine: &mut TextEngine) -> Result<Vec<u8>, String> {
    render_document(doc, scale, engine)
        .encode_png()
        .map_err(|error| format!("PNG エンコードに失敗しました: {error}"))
}

fn rect_path(rect: &RectShape) -> Option<Path> {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }

    let radius = rect.radius.clamp(0.0, w.min(h) / 2.0);
    let mut builder = PathBuilder::new();

    if radius < 0.01 {
        builder.move_to(x, y);
        builder.line_to(x + w, y);
        builder.line_to(x + w, y + h);
        builder.line_to(x, y + h);
        builder.close();
    } else {
        let k = radius * 0.552_284_8;
        builder.move_to(x + radius, y);
        builder.line_to(x + w - radius, y);
        builder.cubic_to(
            x + w - radius + k,
            y,
            x + w,
            y + radius - k,
            x + w,
            y + radius,
        );
        builder.line_to(x + w, y + h - radius);
        builder.cubic_to(
            x + w,
            y + h - radius + k,
            x + w - radius + k,
            y + h,
            x + w - radius,
            y + h,
        );
        builder.line_to(x + radius, y + h);
        builder.cubic_to(
            x + radius - k,
            y + h,
            x,
            y + h - radius + k,
            x,
            y + h - radius,
        );
        builder.line_to(x, y + radius);
        builder.cubic_to(x, y + radius - k, x + radius - k, y, x + radius, y);
        builder.close();
    }

    builder.finish()
}

fn ellipse_path(ellipse: &EllipseShape) -> Option<Path> {
    let w = ellipse.w;
    let h = ellipse.h;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let rect = tiny_skia::Rect::from_xywh(ellipse.x, ellipse.y, w, h)?;
    let mut builder = PathBuilder::new();
    builder.push_oval(rect);
    builder.finish()
}

fn star_path(star: &StarShape) -> Option<Path> {
    let points = star_vertices(star);
    let (first, rest) = points.split_first()?;
    let mut builder = PathBuilder::new();
    builder.move_to(first.0, first.1);
    for (x, y) in rest {
        builder.line_to(*x, *y);
    }
    builder.close();
    builder.finish()
}

fn commands_path(commands: &[PathCommand], matrix: Mat2D) -> Option<Path> {
    let mut builder = PathBuilder::new();
    for command in commands {
        match *command {
            PathCommand::MoveTo { x, y } => {
                let p = matrix.point(egui::pos2(x, y));
                builder.move_to(p.x, p.y);
            }
            PathCommand::LineTo { x, y } => {
                let p = matrix.point(egui::pos2(x, y));
                builder.line_to(p.x, p.y);
            }
            PathCommand::QuadTo { cx, cy, x, y } => {
                let c = matrix.point(egui::pos2(cx, cy));
                let p = matrix.point(egui::pos2(x, y));
                builder.quad_to(c.x, c.y, p.x, p.y);
            }
            PathCommand::CubicTo {
                c1x,
                c1y,
                c2x,
                c2y,
                x,
                y,
            } => {
                let c1 = matrix.point(egui::pos2(c1x, c1y));
                let c2 = matrix.point(egui::pos2(c2x, c2y));
                let p = matrix.point(egui::pos2(x, y));
                builder.cubic_to(c1.x, c1.y, c2.x, c2.y, p.x, p.y);
            }
            PathCommand::Close => builder.close(),
        }
    }
    builder.finish()
}

fn transform_path(path: &Path, matrix: Mat2D) -> Option<Path> {
    let mut builder = PathBuilder::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                let p = matrix.point(egui::pos2(p.x, p.y));
                builder.move_to(p.x, p.y);
            }
            PathSegment::LineTo(p) => {
                let p = matrix.point(egui::pos2(p.x, p.y));
                builder.line_to(p.x, p.y);
            }
            PathSegment::QuadTo(p1, p2) => {
                let p1 = matrix.point(egui::pos2(p1.x, p1.y));
                let p2 = matrix.point(egui::pos2(p2.x, p2.y));
                builder.quad_to(p1.x, p1.y, p2.x, p2.y);
            }
            PathSegment::CubicTo(p1, p2, p3) => {
                let p1 = matrix.point(egui::pos2(p1.x, p1.y));
                let p2 = matrix.point(egui::pos2(p2.x, p2.y));
                let p3 = matrix.point(egui::pos2(p3.x, p3.y));
                builder.cubic_to(p1.x, p1.y, p2.x, p2.y, p3.x, p3.y);
            }
            PathSegment::Close => builder.close(),
        }
    }
    builder.finish()
}

fn draw_paint(
    pixmap: &mut Pixmap,
    path: &Path,
    paint: &Paint,
    opacity: f32,
    scale: f32,
    even_odd: bool,
) {
    let fill_rule = if even_odd {
        FillRule::EvenOdd
    } else {
        FillRule::Winding
    };

    if let Some(fill) = paint.fill {
        let mut ts_paint = tiny_skia::Paint::default();
        ts_paint.set_color_rgba8(fill.r, fill.g, fill.b, fill.scaled_alpha(opacity));
        pixmap.fill_path(path, &ts_paint, fill_rule, Transform::identity(), None);
    }

    if let Some(stroke) = paint.stroke
        && stroke.width > 0.0
    {
        let mut ts_paint = tiny_skia::Paint::default();
        ts_paint.set_color_rgba8(
            stroke.color.r,
            stroke.color.g,
            stroke.color.b,
            stroke.color.scaled_alpha(opacity),
        );
        let ts_stroke = tiny_skia::Stroke {
            width: stroke.width * scale,
            miter_limit: 4.0,
            line_join: LineJoin::Round,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        pixmap.stroke_path(path, &ts_paint, &ts_stroke, Transform::identity(), None);
    }
}

fn draw_text(
    pixmap: &mut Pixmap,
    text: &TextShape,
    engine: &mut TextEngine,
    opacity: f32,
    device: Mat2D,
) {
    let vector = engine.text_vector(text);
    if !vector.commands.is_empty()
        && let Some(path) = commands_path(&vector.commands, device)
    {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(
            text.color.r,
            text.color.g,
            text.color.b,
            text.color.scaled_alpha(opacity),
        );
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    for bitmap in &vector.bitmaps {
        draw_text_bitmap(pixmap, bitmap, opacity, device);
    }
}

fn draw_text_bitmap(
    pixmap: &mut Pixmap,
    bitmap: &crate::text::TextBitmap,
    opacity: f32,
    device: Mat2D,
) {
    let Some(size) = tiny_skia::IntSize::from_wh(bitmap.width, bitmap.height) else {
        return;
    };
    let mut data = bitmap.rgba.clone();
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3] as u32;
        pixel[0] = ((pixel[0] as u32 * alpha + 127) / 255) as u8;
        pixel[1] = ((pixel[1] as u32 * alpha + 127) / 255) as u8;
        pixel[2] = ((pixel[2] as u32 * alpha + 127) / 255) as u8;
    }
    let Some(source) = Pixmap::from_vec(data, size) else {
        return;
    };
    let matrix = device.multiply(Mat2D::translate(bitmap.x, bitmap.y));
    let paint = PixmapPaint {
        opacity,
        blend_mode: tiny_skia::BlendMode::SourceOver,
        quality: FilterQuality::Bilinear,
    };
    pixmap.draw_pixmap(0, 0, source.as_ref(), &paint, matrix.to_tiny_skia(), None);
}

fn draw_image(pixmap: &mut Pixmap, image: &crate::model::ImageShape, opacity: f32, device: Mat2D) {
    let Some(source) = PixmapRef::from_bytes(
        &image.data.rgba,
        image.data.width.max(1),
        image.data.height.max(1),
    ) else {
        return;
    };

    let local = Mat2D::translate(image.x, image.y).multiply(Mat2D::scale(
        image.w / image.data.width.max(1) as f32,
        image.h / image.data.height.max(1) as f32,
    ));
    let matrix = device.multiply(local);
    let paint = PixmapPaint {
        opacity,
        blend_mode: tiny_skia::BlendMode::SourceOver,
        quality: FilterQuality::Bicubic,
    };
    pixmap.draw_pixmap(0, 0, source, &paint, matrix.to_tiny_skia(), None);
}

fn draw_svg(
    pixmap: &mut Pixmap,
    svg: &crate::model::SvgShape,
    opacity: f32,
    scale: f32,
    device: Mat2D,
) {
    let width = (svg.w.abs() * scale).ceil().clamp(1.0, 4096.0) as u32;
    let height = (svg.h.abs() * scale).ceil().clamp(1.0, 4096.0) as u32;
    let Ok(source) = crate::import::render_svg_pixmap(&svg.data.source, width, height) else {
        return;
    };
    let local = Mat2D::translate(svg.x, svg.y)
        .multiply(Mat2D::scale(svg.w / width as f32, svg.h / height as f32));
    let matrix = device.multiply(local);
    let paint = PixmapPaint {
        opacity,
        blend_mode: TsBlendMode::SourceOver,
        quality: FilterQuality::Bicubic,
    };
    pixmap.draw_pixmap(0, 0, source.as_ref(), &paint, matrix.to_tiny_skia(), None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        Bounds, Document, Element, GroupShape, PathCommand, PathShape, Rgba, Transform,
    };

    fn demo() -> (Document, TextEngine) {
        let engine = TextEngine::new();
        let families = engine.families();
        let family = families
            .iter()
            .find(|family| family.eq_ignore_ascii_case("Noto Sans CJK JP"))
            .or_else(|| families.first())
            .cloned()
            .unwrap_or_else(|| "sans-serif".to_owned());
        (Document::demo(&family), engine)
    }

    #[test]
    fn renders_demo_png_and_svg() {
        let (doc, mut engine) = demo();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        assert_eq!(pixmap.width(), 1024);
        assert_eq!(pixmap.height(), 1024);

        // A point inside the dark rounded panel must be opaque.
        let panel = ((400usize * pixmap.width() as usize) + 512) * 4;
        assert!(pixmap.data()[panel + 3] > 0);

        let png = encode_png(&doc, 1.0, &mut engine).expect("png encode");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("<path"));
        assert!(!svg.contains("<text"), "text should be outlined in SVG");

        std::fs::create_dir_all("target/test-output").expect("create output dir");
        std::fs::write("target/test-output/demo.png", &png).expect("write png");
        std::fs::write("target/test-output/demo.svg", &svg).expect("write svg");
    }

    #[test]
    fn renders_japanese_text() {
        let (mut doc, mut engine) = demo();
        if let Some(object) = doc.objects.get_mut(2)
            && let Element::Text(text) = &mut object.element
        {
            text.content = "ドラゴン".to_owned();
            text.size = 140.0;
        }

        let bounds = doc.objects[2].element.bounds(&mut engine);
        assert!(bounds.w > 100.0);

        let pixmap = render_document(&doc, 1.0, &mut engine);
        let width = pixmap.width() as i32;
        let height = pixmap.height() as i32;
        let mut light_pixels = 0usize;
        for y in bounds.y.max(0.0) as i32..bounds.bottom().min(height as f32) as i32 {
            for x in bounds.x.max(0.0) as i32..bounds.right().min(width as f32) as i32 {
                let index = ((y as usize) * (width as usize) + x as usize) * 4;
                let data = pixmap.data();
                if data[index] > 200 && data[index + 1] > 200 && data[index + 2] > 200 {
                    light_pixels += 1;
                }
            }
        }
        assert!(light_pixels > 1000, "japanese glyphs did not render");

        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.contains("path"));
    }

    #[test]
    fn rotate_text_outline() {
        let (mut doc, mut engine) = demo();
        if let Some(object) = doc.objects.get_mut(2) {
            object.element.transform_mut().rotation = 45.0;
        }
        let pixmap = render_document(&doc, 1.0, &mut engine);
        assert_eq!(pixmap.width(), 1024);
        // The rotated text should still leave visible light pixels.
        let light = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] > 200 && px[1] > 190 && px[3] > 0)
            .count();
        assert!(light > 1000);
    }

    #[test]
    fn renders_imported_path() {
        let (mut doc, mut engine) = demo();
        let commands = vec![
            PathCommand::MoveTo { x: 0.0, y: 0.0 },
            PathCommand::LineTo { x: 100.0, y: 0.0 },
            PathCommand::LineTo { x: 100.0, y: 50.0 },
            PathCommand::LineTo { x: 0.0, y: 50.0 },
            PathCommand::Close,
        ];
        doc.objects.push(crate::model::Object {
            name: "path".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Path(PathShape {
                commands,
                x: 100.0,
                y: 100.0,
                w: 200.0,
                h: 100.0,
                base: Bounds::new(0.0, 0.0, 100.0, 50.0),
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                even_odd: false,
                transform: Transform {
                    rotation: 30.0,
                    ..Transform::default()
                },
            }),
        });
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let red = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] > 200 && px[1] < 50 && px[3] > 0)
            .count();
        assert!(red > 100);
    }

    #[test]
    fn renders_group_with_transform() {
        let mut doc = Document::blank();
        doc.width = 200.0;
        doc.height = 200.0;
        doc.objects.push(crate::model::Object {
            name: "group".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Group(GroupShape {
                children: vec![
                    crate::model::Object {
                        name: "rect".to_owned(),
                        visible: true,
                        locked: false,
                        opacity: 1.0,
                        effects: Vec::new(),
                        element: Element::Rect(RectShape {
                            x: 40.0,
                            y: 60.0,
                            w: 80.0,
                            h: 60.0,
                            radius: 8.0,
                            paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                            transform: Transform::default(),
                        }),
                    },
                    crate::model::Object {
                        name: "ellipse".to_owned(),
                        visible: true,
                        locked: false,
                        opacity: 1.0,
                        effects: Vec::new(),
                        element: Element::Ellipse(EllipseShape {
                            x: 90.0,
                            y: 80.0,
                            w: 60.0,
                            h: 60.0,
                            paint: Paint::filled(Rgba::new(0, 0, 255, 255)),
                            transform: Transform::default(),
                        }),
                    },
                ],
                transform: Transform {
                    rotation: 25.0,
                    ..Transform::default()
                },
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let painted = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0)
            .count();
        assert!(painted > 1000);
        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.matches("<path").count() >= 2);
    }

    #[test]
    fn color_effect_changes_rendered_pixels() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        doc.objects.push(crate::model::Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![crate::model::Effect::monochrome()],
            element: Element::Rect(RectShape {
                x: 10.0,
                y: 10.0,
                w: 50.0,
                h: 50.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(220, 80, 40, 255)),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let index = (20 * pixmap.width() as usize + 20) * 4;
        let pixel = &pixmap.data()[index..index + 4];
        assert!(pixel[3] > 240);
        assert!(pixel[0].abs_diff(pixel[1]) <= 1 && pixel[1].abs_diff(pixel[2]) <= 1);
    }

    #[test]
    fn foreground_fill_effect_overlays_object() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        let fill = crate::model::Effect {
            enabled: true,
            kind: crate::model::EffectKind::ForegroundFill {
                color: Rgba::new(0, 255, 0, 255),
                opacity: 1.0,
                blend: crate::model::BlendMode::Normal,
                brush_only: false,
            },
        };
        doc.objects.push(crate::model::Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![fill],
            element: Element::Rect(RectShape {
                x: 10.0,
                y: 10.0,
                w: 50.0,
                h: 50.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let index = (20 * pixmap.width() as usize + 20) * 4;
        let pixel = &pixmap.data()[index..index + 4];
        assert!(pixel[1] > 240 && pixel[0] < 10 && pixel[2] < 10);

        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.contains("data:image/png;base64,"));
    }

    #[test]
    fn foreground_fill_brush_only_hides_original() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        doc.objects.push(crate::model::Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![crate::model::Effect {
                enabled: true,
                kind: crate::model::EffectKind::ForegroundFill {
                    color: Rgba::new(0, 255, 0, 255),
                    opacity: 1.0,
                    blend: crate::model::BlendMode::Normal,
                    brush_only: true,
                },
            }],
            element: Element::Rect(RectShape {
                x: 10.0,
                y: 10.0,
                w: 50.0,
                h: 50.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let index = (20 * pixmap.width() as usize + 20) * 4;
        let pixel = &pixmap.data()[index..index + 4];
        assert!(pixel[1] > 240 && pixel[0] < 10 && pixel[2] < 10);
        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(!svg.contains("fill=\"#FF0000\""));
        assert!(svg.contains("data:image/png;base64,"));
    }

    #[test]
    fn foreground_fill_blend_multiply() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        doc.objects.push(crate::model::Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![crate::model::Effect {
                enabled: true,
                kind: crate::model::EffectKind::ForegroundFill {
                    color: Rgba::new(0, 255, 0, 255),
                    opacity: 1.0,
                    blend: crate::model::BlendMode::Multiply,
                    brush_only: false,
                },
            }],
            element: Element::Rect(RectShape {
                x: 10.0,
                y: 10.0,
                w: 50.0,
                h: 50.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let index = (20 * pixmap.width() as usize + 20) * 4;
        let pixel = &pixmap.data()[index..index + 4];
        assert!(pixel[0] < 10 && pixel[1] < 10 && pixel[2] < 10);
        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.contains("mix-blend-mode: multiply"));
    }

    #[test]
    fn renders_svg_shape() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect width="100" height="100" fill="#00ff00"/></svg>"##;
        doc.objects.push(crate::model::Object {
            name: "svg".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Svg(crate::model::SvgShape {
                x: 10.0,
                y: 10.0,
                w: 80.0,
                h: 80.0,
                data: std::sync::Arc::new(crate::model::SvgData {
                    source: source.to_owned(),
                    width: 100.0,
                    height: 100.0,
                }),
                transform: Transform::default(),
            }),
        });
        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let index = (50 * pixmap.width() as usize + 50) * 4;
        let pixel = &pixmap.data()[index..index + 4];
        assert!(pixel[1] > 240 && pixel[0] < 10 && pixel[2] < 10);
        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.contains("data:image/svg+xml;base64,"));
    }

    #[test]
    fn partial_color_changes_only_mask_region() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        doc.objects.push(crate::model::Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![crate::model::Effect {
                enabled: true,
                kind: crate::model::EffectKind::PartialColor {
                    color: Rgba::new(0, 0, 255, 255),
                    opacity: 1.0,
                    blend: crate::model::BlendMode::Normal,
                    mask: crate::model::PartialColorMask {
                        kind: crate::model::MaskKind::Rect,
                        x: 0.0,
                        y: 0.0,
                        w: 0.5,
                        h: 1.0,
                        ..Default::default()
                    },
                },
            }],
            element: Element::Rect(RectShape {
                x: 10.0,
                y: 10.0,
                w: 80.0,
                h: 80.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let pixel = |x: usize, y: usize| {
            let index = (y * pixmap.width() as usize + x) * 4;
            [
                pixmap.data()[index],
                pixmap.data()[index + 1],
                pixmap.data()[index + 2],
                pixmap.data()[index + 3],
            ]
        };
        let masked = pixel(20, 50);
        assert!(masked[2] > 240 && masked[0] < 10);
        let original = pixel(80, 50);
        assert!(original[0] > 240 && original[2] < 10);

        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.contains("data:image/png;base64,"));
    }

    #[test]
    fn partial_color_supports_svg_mask() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ffffff"/></svg>"##;
        doc.objects.push(crate::model::Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![crate::model::Effect {
                enabled: true,
                kind: crate::model::EffectKind::PartialColor {
                    color: Rgba::new(0, 0, 255, 255),
                    opacity: 1.0,
                    blend: crate::model::BlendMode::Normal,
                    mask: crate::model::PartialColorMask {
                        kind: crate::model::MaskKind::Svg,
                        x: 0.0,
                        y: 0.0,
                        w: 0.5,
                        h: 1.0,
                        svg: Some(std::sync::Arc::new(crate::model::SvgData {
                            source: svg.to_owned(),
                            width: 10.0,
                            height: 10.0,
                        })),
                        ..Default::default()
                    },
                },
            }],
            element: Element::Rect(RectShape {
                x: 10.0,
                y: 10.0,
                w: 80.0,
                h: 80.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform::default(),
            }),
        });
        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let pixel = |x: usize, y: usize| {
            let index = (y * pixmap.width() as usize + x) * 4;
            [
                pixmap.data()[index],
                pixmap.data()[index + 1],
                pixmap.data()[index + 2],
            ]
        };
        assert!(pixel(20, 50)[2] > 240);
        assert!(pixel(80, 50)[0] > 240);
    }

    #[test]
    fn partial_color_does_not_affect_other_objects() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        doc.objects.push(crate::model::Object {
            name: "bottom".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![crate::model::Effect {
                enabled: true,
                kind: crate::model::EffectKind::PartialColor {
                    color: Rgba::new(0, 0, 255, 255),
                    opacity: 1.0,
                    blend: crate::model::BlendMode::Normal,
                    mask: crate::model::PartialColorMask {
                        x: 0.0,
                        y: 0.0,
                        w: 1.0,
                        h: 1.0,
                        ..Default::default()
                    },
                },
            }],
            element: Element::Rect(RectShape {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform::default(),
            }),
        });
        doc.objects.push(crate::model::Object {
            name: "top".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Rect(RectShape {
                x: 50.0,
                y: 0.0,
                w: 50.0,
                h: 100.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(0, 255, 0, 255)),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let pixel = |x: usize, y: usize| {
            let index = (y * pixmap.width() as usize + x) * 4;
            [
                pixmap.data()[index],
                pixmap.data()[index + 1],
                pixmap.data()[index + 2],
            ]
        };
        assert!(pixel(20, 50)[2] > 240);
        let top = pixel(75, 50);
        assert!(top[1] > 240 && top[2] < 10);
    }

    #[test]
    fn drop_shadow_renders_under_object() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        let mut shadow = crate::model::Effect::drop_shadow();
        if let crate::model::EffectKind::DropShadow {
            offset_x,
            offset_y,
            opacity,
            ..
        } = &mut shadow.kind
        {
            *offset_x = 30.0;
            *offset_y = 30.0;
            *opacity = 1.0;
        }
        doc.objects.push(crate::model::Object {
            name: "rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: vec![shadow],
            element: Element::Rect(RectShape {
                x: 20.0,
                y: 20.0,
                w: 20.0,
                h: 20.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let pixel = |x: usize, y: usize| {
            let index = (y * pixmap.width() as usize + x) * 4;
            [
                pixmap.data()[index],
                pixmap.data()[index + 1],
                pixmap.data()[index + 2],
                pixmap.data()[index + 3],
            ]
        };
        let original = pixel(25, 25);
        assert!(original[0] > 240 && original[1] < 10);
        let shadow = pixel(55, 55);
        assert!(shadow[0] < 10 && shadow[1] < 10 && shadow[2] < 10);
        assert!(shadow[3] > 240);

        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.matches("<path").count() >= 2);
    }

    #[test]
    fn renders_background_size_and_visibility() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 50.0;
        doc.background = Some(Rgba::new(200, 40, 40, 255));
        doc.objects.push(crate::model::Object {
            name: "hidden".to_owned(),
            visible: false,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Rect(RectShape {
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 50.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::new(0, 0, 255, 255)),
                transform: Transform::default(),
            }),
        });
        doc.objects.push(crate::model::Object {
            name: "half".to_owned(),
            visible: true,
            locked: false,
            opacity: 0.5,
            effects: Vec::new(),
            element: Element::Rect(RectShape {
                x: 25.0,
                y: 0.0,
                w: 50.0,
                h: 50.0,
                radius: 0.0,
                paint: Paint::filled(Rgba::WHITE),
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        assert_eq!(pixmap.width(), 100);
        assert_eq!(pixmap.height(), 50);
        let data = pixmap.data();
        assert_eq!(&data[..4], &[200, 40, 40, 255]);
        let center = ((25 * 100 + 50) * 4) as usize;
        assert!(data[center] > 220);
        assert!(data[center + 1] > 120 && data[center + 1] < 180);
        assert!(data[center + 2] > 120 && data[center + 2] < 180);
    }

    #[test]
    fn renders_stroke_only_shape() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 100.0;
        doc.objects.push(crate::model::Object {
            name: "stroke".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Rect(RectShape {
                x: 20.0,
                y: 20.0,
                w: 60.0,
                h: 60.0,
                radius: 0.0,
                paint: Paint {
                    fill: None,
                    stroke: Some(crate::model::StrokeStyle {
                        color: Rgba::WHITE,
                        width: 10.0,
                    }),
                },
                transform: Transform::default(),
            }),
        });

        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 1.0, &mut engine);
        let data = pixmap.data();
        let border = ((50 * 100 + 20) * 4) as usize;
        let center = ((50 * 100 + 50) * 4) as usize;
        assert!(data[border + 3] > 0);
        assert_eq!(data[center + 3], 0);
    }

    #[test]
    fn export_scale_preserves_transparency() {
        let mut doc = Document::blank();
        doc.width = 100.0;
        doc.height = 50.0;
        let mut engine = TextEngine::new();
        let pixmap = render_document(&doc, 2.0, &mut engine);
        assert_eq!(pixmap.width(), 200);
        assert_eq!(pixmap.height(), 100);
        assert_eq!(pixmap.data()[3], 0);
    }

    #[test]
    fn renders_and_exports_color_emoji() {
        let mut engine = TextEngine::new();
        let mut doc = Document::blank();
        doc.width = 256.0;
        doc.height = 256.0;
        doc.objects.push(crate::model::Object {
            name: "emoji".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Text(TextShape {
                x: 60.0,
                y: 60.0,
                content: "😀".to_owned(),
                family: "Noto Color Emoji".to_owned(),
                size: 120.0,
                bold: false,
                align: crate::model::TextAlign::Left,
                color: Rgba::WHITE,
                wrap_width: None,
                transform: Transform::default(),
            }),
        });

        let vector = match &doc.objects[0].element {
            Element::Text(text) => engine.text_vector(text),
            _ => unreachable!(),
        };
        assert!(!vector.bitmaps.is_empty(), "expected a bitmap glyph");

        let pixmap = render_document(&doc, 1.0, &mut engine);
        let painted = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0)
            .count();
        assert!(painted > 100);

        let svg = crate::svg::to_svg(&doc, &mut engine);
        assert!(svg.contains("<image"));
        assert!(!svg.contains("<text"));

        std::fs::create_dir_all("target/test-output").unwrap();
        std::fs::write("target/test-output/emoji.png", pixmap.encode_png().unwrap()).unwrap();
        std::fs::write("target/test-output/emoji.svg", svg).unwrap();
    }

    #[test]
    fn renders_transform_and_image_showcase() {
        use image::ImageEncoder as _;

        let mut engine = TextEngine::new();
        let mut pixels = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64 {
            for x in 0..64 {
                let checker = ((x / 8) + (y / 8)) % 2 == 0;
                pixels.extend_from_slice(if checker {
                    &[230, 70, 70, 255]
                } else {
                    &[70, 130, 230, 255]
                });
            }
        }
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&pixels, 64, 64, image::ExtendedColorType::Rgba8)
            .unwrap();

        let mut doc = Document::blank();
        doc.width = 800.0;
        doc.height = 600.0;
        doc.background = Some(Rgba::new(245, 245, 242, 255));

        let mut image_object =
            crate::import::import_image(&png, "checker.png", 800.0, 600.0).unwrap();
        if let Element::Image(shape) = &mut image_object.element {
            shape.x = 480.0;
            shape.y = 340.0;
            shape.w = 200.0;
            shape.h = 200.0;
            shape.transform.rotation = 15.0;
        }
        doc.objects.push(image_object);

        let family = engine
            .families()
            .iter()
            .find(|family| family.eq_ignore_ascii_case("Noto Sans CJK JP"))
            .cloned()
            .unwrap_or_else(|| "DejaVu Sans".to_owned());

        doc.objects.push(crate::model::Object {
            name: "rotated text".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Text(TextShape {
                x: 260.0,
                y: 120.0,
                content: "Rotated\nText".to_owned(),
                family,
                size: 80.0,
                bold: true,
                align: crate::model::TextAlign::Center,
                color: Rgba::new(30, 50, 90, 255),
                wrap_width: Some(360.0),
                transform: Transform {
                    rotation: -18.0,
                    ..Transform::default()
                },
            }),
        });

        doc.objects.push(crate::model::Object {
            name: "skewed rect".to_owned(),
            visible: true,
            locked: false,
            opacity: 0.65,
            effects: Vec::new(),
            element: Element::Rect(RectShape {
                x: 120.0,
                y: 360.0,
                w: 240.0,
                h: 140.0,
                radius: 20.0,
                paint: Paint::filled(Rgba::new(240, 170, 50, 255)),
                transform: Transform {
                    rotation: 12.0,
                    skew_x: 12.0,
                    ..Transform::default()
                },
            }),
        });

        let pixmap = render_document(&doc, 1.0, &mut engine);
        let png = pixmap.encode_png().expect("png");
        std::fs::create_dir_all("target/test-output").unwrap();
        std::fs::write("target/test-output/showcase.png", png).unwrap();
        std::fs::write(
            "target/test-output/showcase.svg",
            crate::svg::to_svg(&doc, &mut engine),
        )
        .unwrap();
    }
}
