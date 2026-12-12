use std::fmt::Write as _;

use base64::Engine as _;

use crate::model::{
    Document, Element, EllipseShape, Mat2D, Object, Paint, PathCommand, RectShape, Rgba, StarShape,
    TextShape, star_vertices,
};
use crate::text::TextEngine;

pub fn to_svg(doc: &Document, engine: &mut TextEngine) -> String {
    let mut svg = String::new();
    let width = num(doc.width);
    let height = num(doc.height);

    let _ = writeln!(svg, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#
    );

    if let Some(background) = doc.background {
        let _ = writeln!(
            svg,
            r#"  <rect width="100%" height="100%" fill="{}" fill-opacity="{}"/>"#,
            background.hex(),
            alpha(background)
        );
    }

    for object in &doc.objects {
        write_object(
            &mut svg,
            object,
            engine,
            Mat2D::IDENTITY,
            doc.width,
            doc.height,
        );
    }

    svg.push_str("</svg>\n");
    svg
}

fn write_object(
    svg: &mut String,
    object: &Object,
    engine: &mut TextEngine,
    parent: Mat2D,
    doc_width: f32,
    doc_height: f32,
) {
    if !object.visible || object.opacity <= 0.0 {
        return;
    }
    let opacity = object.opacity.clamp(0.0, 1.0);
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
            let _ = writeln!(
                svg,
                r#"  <g opacity="{}">"#,
                num_alpha(opacity * shadow_opacity)
            );
            write_element(svg, &shadow, engine, parent, doc_width, doc_height);
            let _ = writeln!(svg, "  </g>");
        }
    }

    let mut element = object.element.clone();
    crate::effects::apply_color_effects(&mut element, &object.effects);
    let paint_effects: Vec<&crate::model::EffectKind> = object
        .effects
        .iter()
        .filter(|effect| effect.enabled)
        .map(|effect| &effect.kind)
        .filter(|kind| {
            matches!(
                kind,
                crate::model::EffectKind::ForegroundFill { .. }
                    | crate::model::EffectKind::PartialColor { .. }
            )
        })
        .collect();
    if paint_effects.is_empty() {
        let _ = writeln!(svg, r#"  <g opacity="{}">"#, num_alpha(opacity));
        write_element(svg, &element, engine, parent, doc_width, doc_height);
        let _ = writeln!(svg, "  </g>");
        return;
    }

    let last_brush_only = paint_effects.iter().rposition(|kind| {
        matches!(
            kind,
            crate::model::EffectKind::ForegroundFill {
                brush_only: true,
                ..
            }
        )
    });
    let start = last_brush_only.unwrap_or(0);
    let _ = writeln!(
        svg,
        r#"  <g opacity="{}" style="isolation:isolate">"#,
        num_alpha(opacity)
    );
    if last_brush_only.is_none() {
        write_element(svg, &element, engine, parent, doc_width, doc_height);
    }
    let raster_scale = 2.0;
    let pixel_width = (doc_width * raster_scale).round().clamp(1.0, 4096.0) as u32;
    let pixel_height = (doc_height * raster_scale).round().clamp(1.0, 4096.0) as u32;
    for kind in &paint_effects[start..] {
        match kind {
            crate::model::EffectKind::ForegroundFill {
                color,
                opacity,
                blend,
                ..
            } => {
                if let Some(png) = crate::render::foreground_fill_overlay_png(
                    object,
                    *color,
                    engine,
                    raster_scale,
                    parent,
                    pixel_width,
                    pixel_height,
                ) {
                    write_effect_image(svg, &png, *opacity, *blend, doc_width, doc_height);
                }
            }
            crate::model::EffectKind::PartialColor {
                color,
                opacity,
                blend,
                mask,
            } => {
                if let Some(png) = crate::render::partial_color_overlay_png(
                    object,
                    *color,
                    mask,
                    engine,
                    raster_scale,
                    parent,
                    pixel_width,
                    pixel_height,
                ) {
                    write_effect_image(svg, &png, *opacity, *blend, doc_width, doc_height);
                }
            }
            _ => {}
        }
    }
    let _ = writeln!(svg, "  </g>");
}

fn write_effect_image(
    svg: &mut String,
    png: &[u8],
    opacity: f32,
    blend: crate::model::BlendMode,
    doc_width: f32,
    doc_height: f32,
) {
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    let style = if blend == crate::model::BlendMode::Normal {
        String::new()
    } else {
        format!(r#" style="mix-blend-mode: {}""#, blend.css())
    };
    let _ = writeln!(
        svg,
        r#"    <image x="0" y="0" width="{}" height="{}" preserveAspectRatio="none" opacity="{}"{style} href="data:image/png;base64,{}"/>"#,
        num(doc_width),
        num(doc_height),
        num_alpha(opacity),
        encoded
    );
}

fn write_element(
    svg: &mut String,
    element: &Element,
    engine: &mut TextEngine,
    parent: Mat2D,
    doc_width: f32,
    doc_height: f32,
) {
    let bounds = element.bounds(engine);
    let local = parent.multiply(element.selection_matrix(bounds));

    match element {
        Element::Rect(rect) => {
            let commands = rect_commands(rect);
            write_path(svg, &commands, local, &rect.paint, false);
        }
        Element::Ellipse(ellipse) => {
            let commands = ellipse_commands(ellipse);
            write_path(svg, &commands, local, &ellipse.paint, false);
        }
        Element::Star(star) => {
            let commands = star_commands(star);
            write_path(svg, &commands, local, &star.paint, false);
        }
        Element::Text(text) => {
            write_text(svg, text, engine, local);
        }
        Element::Path(path) => {
            let matrix = local.multiply(path.base_matrix());
            write_path(svg, &path.commands, matrix, &path.paint, path.even_odd);
        }
        Element::Image(image) => {
            let encoded = base64::engine::general_purpose::STANDARD.encode(&image.data.png);
            let _ = writeln!(
                svg,
                r#"    <image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" href="data:image/png;base64,{}" transform="{}"/>"#,
                num(image.x),
                num(image.y),
                num(image.w),
                num(image.h),
                encoded,
                matrix_attr(local)
            );
        }
        Element::Svg(svg_shape) => {
            let encoded =
                base64::engine::general_purpose::STANDARD.encode(svg_shape.data.source.as_bytes());
            let _ = writeln!(
                svg,
                r#"    <image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" href="data:image/svg+xml;base64,{}" transform="{}"/>"#,
                num(svg_shape.x),
                num(svg_shape.y),
                num(svg_shape.w),
                num(svg_shape.h),
                encoded,
                matrix_attr(local)
            );
        }
        Element::Group(group) => {
            for child in &group.children {
                write_object(svg, child, engine, local, doc_width, doc_height);
            }
        }
    }
}

fn write_text(svg: &mut String, text: &TextShape, engine: &mut TextEngine, matrix: Mat2D) {
    let vector = engine.text_vector(text);
    if !vector.commands.is_empty() {
        let transformed: Vec<PathCommand> = vector
            .commands
            .into_iter()
            .map(|command| command.transformed(matrix))
            .collect();
        let d = path_data(&transformed);
        let _ = writeln!(
            svg,
            r#"    <path d="{}" fill="{}" fill-opacity="{}"/>"#,
            d,
            text.color.hex(),
            alpha(text.color)
        );
    }

    for bitmap in &vector.bitmaps {
        let Some(png) = encode_rgba_png(bitmap.width, bitmap.height, &bitmap.rgba) else {
            continue;
        };
        let encoded = base64::engine::general_purpose::STANDARD.encode(png);
        let _ = writeln!(
            svg,
            r#"    <image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" href="data:image/png;base64,{}" transform="{}"/>"#,
            num(bitmap.x),
            num(bitmap.y),
            bitmap.width,
            bitmap.height,
            encoded,
            matrix_attr(matrix)
        );
    }
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    use image::ImageEncoder as _;

    if width == 0 || height == 0 {
        return None;
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(png)
}

fn write_path(
    svg: &mut String,
    commands: &[PathCommand],
    matrix: Mat2D,
    paint: &Paint,
    even_odd: bool,
) {
    if commands.is_empty() {
        return;
    }
    let transformed: Vec<PathCommand> = commands
        .iter()
        .map(|command| command.transformed(matrix))
        .collect();
    let d = path_data(&transformed);
    let fill_rule = if even_odd {
        r#" fill-rule="evenodd""#
    } else {
        ""
    };
    let _ = writeln!(
        svg,
        r#"    <path d="{}"{}{}/>"#,
        d,
        paint_attrs(paint),
        fill_rule
    );
}

pub(crate) fn rect_commands(rect: &RectShape) -> Vec<PathCommand> {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    let radius = rect.radius.clamp(0.0, w.min(h) / 2.0);
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    if radius < 0.01 {
        return vec![
            PathCommand::MoveTo { x, y },
            PathCommand::LineTo { x: x + w, y },
            PathCommand::LineTo { x: x + w, y: y + h },
            PathCommand::LineTo { x, y: y + h },
            PathCommand::Close,
        ];
    }

    let k = radius * 0.552_284_8;
    vec![
        PathCommand::MoveTo { x: x + radius, y },
        PathCommand::LineTo {
            x: x + w - radius,
            y,
        },
        PathCommand::CubicTo {
            c1x: x + w - radius + k,
            c1y: y,
            c2x: x + w,
            c2y: y + radius - k,
            x: x + w,
            y: y + radius,
        },
        PathCommand::LineTo {
            x: x + w,
            y: y + h - radius,
        },
        PathCommand::CubicTo {
            c1x: x + w,
            c1y: y + h - radius + k,
            c2x: x + w - radius + k,
            c2y: y + h,
            x: x + w - radius,
            y: y + h,
        },
        PathCommand::LineTo {
            x: x + radius,
            y: y + h,
        },
        PathCommand::CubicTo {
            c1x: x + radius - k,
            c1y: y + h,
            c2x: x,
            c2y: y + h - radius + k,
            x,
            y: y + h - radius,
        },
        PathCommand::LineTo { x, y: y + radius },
        PathCommand::CubicTo {
            c1x: x,
            c1y: y + radius - k,
            c2x: x + radius - k,
            c2y: y,
            x: x + radius,
            y,
        },
        PathCommand::Close,
    ]
}

pub(crate) fn ellipse_commands(ellipse: &EllipseShape) -> Vec<PathCommand> {
    let cx = ellipse.x + ellipse.w / 2.0;
    let cy = ellipse.y + ellipse.h / 2.0;
    let rx = ellipse.w / 2.0;
    let ry = ellipse.h / 2.0;
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    let kx = rx * 0.552_284_8;
    let ky = ry * 0.552_284_8;
    vec![
        PathCommand::MoveTo { x: cx + rx, y: cy },
        PathCommand::CubicTo {
            c1x: cx + rx,
            c1y: cy + ky,
            c2x: cx + kx,
            c2y: cy + ry,
            x: cx,
            y: cy + ry,
        },
        PathCommand::CubicTo {
            c1x: cx - kx,
            c1y: cy + ry,
            c2x: cx - rx,
            c2y: cy + ky,
            x: cx - rx,
            y: cy,
        },
        PathCommand::CubicTo {
            c1x: cx - rx,
            c1y: cy - ky,
            c2x: cx - kx,
            c2y: cy - ry,
            x: cx,
            y: cy - ry,
        },
        PathCommand::CubicTo {
            c1x: cx + kx,
            c1y: cy - ry,
            c2x: cx + rx,
            c2y: cy - ky,
            x: cx + rx,
            y: cy,
        },
        PathCommand::Close,
    ]
}

pub(crate) fn star_commands(star: &StarShape) -> Vec<PathCommand> {
    let points = star_vertices(star);
    let Some((first, rest)) = points.split_first() else {
        return Vec::new();
    };
    let mut commands = vec![PathCommand::MoveTo {
        x: first.0,
        y: first.1,
    }];
    for (x, y) in rest {
        commands.push(PathCommand::LineTo { x: *x, y: *y });
    }
    commands.push(PathCommand::Close);
    commands
}

fn path_data(commands: &[PathCommand]) -> String {
    let mut data = String::new();
    for command in commands {
        match *command {
            PathCommand::MoveTo { x, y } => {
                let _ = write!(data, "M {} {} ", num(x), num(y));
            }
            PathCommand::LineTo { x, y } => {
                let _ = write!(data, "L {} {} ", num(x), num(y));
            }
            PathCommand::QuadTo { cx, cy, x, y } => {
                let _ = write!(data, "Q {} {} {} {} ", num(cx), num(cy), num(x), num(y));
            }
            PathCommand::CubicTo {
                c1x,
                c1y,
                c2x,
                c2y,
                x,
                y,
            } => {
                let _ = write!(
                    data,
                    "C {} {} {} {} {} {} ",
                    num(c1x),
                    num(c1y),
                    num(c2x),
                    num(c2y),
                    num(x),
                    num(y)
                );
            }
            PathCommand::Close => data.push_str("Z "),
        }
    }
    data.trim_end().to_owned()
}

fn paint_attrs(paint: &Paint) -> String {
    let mut attrs = String::new();
    match paint.fill {
        Some(fill) => {
            let _ = write!(
                attrs,
                r#" fill="{}" fill-opacity="{}""#,
                fill.hex(),
                alpha(fill)
            );
        }
        None => attrs.push_str(r#" fill="none""#),
    }
    if let Some(stroke) = paint.stroke
        && stroke.width > 0.0
    {
        let _ = write!(
            attrs,
            r#" stroke="{}" stroke-opacity="{}" stroke-width="{}" stroke-linejoin="round" stroke-linecap="round""#,
            stroke.color.hex(),
            alpha(stroke.color),
            num(stroke.width)
        );
    }
    attrs
}

fn matrix_attr(matrix: Mat2D) -> String {
    format!(
        "matrix({} {} {} {} {} {})",
        num4(matrix.a),
        num4(matrix.b),
        num4(matrix.c),
        num4(matrix.d),
        num4(matrix.e),
        num4(matrix.f)
    )
}

fn alpha(color: Rgba) -> String {
    num_alpha(color.a as f32 / 255.0)
}

fn num_alpha(value: f32) -> String {
    let value = value.clamp(0.0, 1.0);
    let mut text = format!("{value:.3}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.push('0');
    }
    text
}

fn num(value: f32) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 0.001 {
        format!("{:.0}", rounded)
    } else {
        format!("{:.2}", rounded)
    }
}

fn num4(value: f32) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    let mut text = format!("{rounded:.4}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.push('0');
    }
    text
}
