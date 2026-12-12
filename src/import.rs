use std::sync::Arc;

use crate::model::{
    Bounds, Element, ImageData, ImageShape, Mat2D, Object, Paint, PathCommand, PathShape, Rgba,
    StrokeStyle, Transform, bounds_of_commands,
};

pub struct SvgImport {
    pub objects: Vec<Object>,
    pub skipped: usize,
    pub rasterized: bool,
}

struct ParsedPath {
    name: String,
    commands: Vec<PathCommand>,
    fill: Option<Rgba>,
    stroke: Option<StrokeStyle>,
    even_odd: bool,
}

fn svg_fonts() -> &'static usvg::FontdbResolver {
    static SVG_FONTS: std::sync::LazyLock<usvg::FontdbResolver> = std::sync::LazyLock::new(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            db.load_font_data(include_bytes!("../assets/NotoSansJP-Regular.otf").to_vec());
            db.load_font_data(include_bytes!("../assets/NotoSansJP-Bold.otf").to_vec());

            for path in crate::fonts::installed_font_files() {
                let _ = db.load_font_file(path);
            }

            #[cfg(target_os = "android")]
            db.load_fonts_dir("/system/fonts");

            #[cfg(target_os = "ios")]
            for dir in [
                "/System/Library/Fonts",
                "/System/Library/Fonts/LanguageSupport",
                "/System/Library/Fonts/Core",
                "/System/Library/Fonts/CoreAddition",
            ] {
                db.load_fonts_dir(dir);
            }

            db
        })
    });
    &SVG_FONTS
}

pub fn import_svg(data: &[u8], art_width: f32, art_height: f32) -> Result<SvgImport, String> {
    let text = std::str::from_utf8(data)
        .map_err(|error| format!("SVG が UTF-8 ではありません: {error}"))?;
    let options = usvg::Options::default();
    let resolvers = usvg::Resolvers {
        font: svg_fonts(),
        ..usvg::Resolvers::default()
    };
    let tree = usvg::Tree::from_str(text, &options, &resolvers)
        .map_err(|error| format!("SVG を解析できませんでした: {error}"))?;

    if needs_rasterization(tree.root()) {
        let object = rasterize_svg(&tree, art_width, art_height)?;
        return Ok(SvgImport {
            objects: vec![object],
            skipped: 0,
            rasterized: true,
        });
    }

    let mut paths = Vec::new();
    let mut skipped = 0usize;
    collect_group(tree.root(), 1.0, &mut paths, &mut skipped);

    if paths.is_empty() {
        return Err("読み込める図形が SVG 内に見つかりません".to_owned());
    }

    let mut union: Option<Bounds> = None;
    for path in &paths {
        let bounds = bounds_of_commands(&path.commands);
        union = Some(match union {
            Some(existing) => Bounds::new(
                existing.x.min(bounds.x),
                existing.y.min(bounds.y),
                existing.right().max(bounds.right()) - existing.x.min(bounds.x),
                existing.bottom().max(bounds.bottom()) - existing.y.min(bounds.y),
            ),
            None => bounds,
        });
    }
    let union = union.unwrap_or(Bounds::new(0.0, 0.0, 1.0, 1.0));

    let margin = art_width.min(art_height).max(1.0) * 0.1;
    let available_w = (art_width - margin * 2.0).max(1.0);
    let available_h = (art_height - margin * 2.0).max(1.0);
    let scale = (available_w / union.w.max(0.01))
        .min(available_h / union.h.max(0.01))
        .clamp(0.0001, 100.0);
    let offset_x = (art_width - union.w * scale) / 2.0;
    let offset_y = (art_height - union.h * scale) / 2.0;

    let mut objects = Vec::with_capacity(paths.len());
    for (index, parsed) in paths.into_iter().enumerate() {
        let base = bounds_of_commands(&parsed.commands);
        let x = offset_x + (base.x - union.x) * scale;
        let y = offset_y + (base.y - union.y) * scale;
        let w = (base.w * scale).max(0.01);
        let h = (base.h * scale).max(0.01);

        let stroke = parsed.stroke.map(|mut stroke| {
            stroke.width = (stroke.width * scale).max(0.0);
            stroke
        });

        objects.push(Object {
            name: if parsed.name.is_empty() {
                format!("SVGパス {}", index + 1)
            } else {
                parsed.name
            },
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Path(PathShape {
                commands: parsed.commands,
                x,
                y,
                w,
                h,
                base,
                paint: Paint {
                    fill: parsed.fill,
                    stroke,
                },
                even_odd: parsed.even_odd,
                transform: Transform::default(),
            }),
        });
    }

    Ok(SvgImport {
        objects,
        skipped,
        rasterized: false,
    })
}

pub fn import_svg_shape(
    data: &[u8],
    name: &str,
    art_width: f32,
    art_height: f32,
) -> Result<Object, String> {
    let text = std::str::from_utf8(data)
        .map_err(|error| format!("SVG が UTF-8 ではありません: {error}"))?;
    let tree = parse_svg_tree(text)?;
    let size = tree.size();
    let intrinsic_w = size.width().max(0.01);
    let intrinsic_h = size.height().max(0.01);
    let scale = ((art_width * 0.8) / intrinsic_w)
        .min((art_height * 0.8) / intrinsic_h)
        .clamp(0.0001, 100.0);
    let w = intrinsic_w * scale;
    let h = intrinsic_h * scale;
    Ok(Object {
        name: name.to_owned(),
        visible: true,
        locked: false,
        opacity: 1.0,
        effects: Vec::new(),
        element: Element::Svg(crate::model::SvgShape {
            x: (art_width - w) / 2.0,
            y: (art_height - h) / 2.0,
            w,
            h,
            data: Arc::new(crate::model::SvgData {
                source: text.to_owned(),
                width: intrinsic_w,
                height: intrinsic_h,
            }),
            transform: Transform::default(),
        }),
    })
}

pub fn render_svg_pixmap(
    source: &str,
    width: u32,
    height: u32,
) -> Result<tiny_skia::Pixmap, String> {
    let tree = parse_svg_tree(source)?;
    let size = tree.size();
    let mut pixmap = tiny_skia::Pixmap::new(width.max(1), height.max(1))
        .ok_or_else(|| "SVG の画像サイズが不正です".to_owned())?;
    let transform = tiny_skia::Transform::from_scale(
        width as f32 / size.width().max(0.01),
        height as f32 / size.height().max(0.01),
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

fn parse_svg_tree(text: &str) -> Result<usvg::Tree, String> {
    let options = usvg::Options::default();
    let resolvers = usvg::Resolvers {
        font: svg_fonts(),
        ..usvg::Resolvers::default()
    };
    usvg::Tree::from_str(text, &options, &resolvers)
        .map_err(|error| format!("SVG を解析できませんでした: {error}"))
}

pub fn import_image(
    data: &[u8],
    name: &str,
    art_width: f32,
    art_height: f32,
) -> Result<Object, String> {
    let image = ImageData::from_encoded(data, name)?;
    Ok(image_object(image, name, art_width, art_height))
}

fn needs_rasterization(group: &usvg::Group) -> bool {
    if group.clip_path().is_some()
        || group.mask().is_some()
        || !group.filters().is_empty()
        || group.blend_mode() != usvg::BlendMode::Normal
    {
        return true;
    }

    for node in group.children() {
        match node {
            usvg::Node::Group(child) => {
                if needs_rasterization(child) {
                    return true;
                }
            }
            usvg::Node::Path(path) => {
                for paint in [
                    path.fill().map(|fill| fill.paint()),
                    path.stroke().map(|stroke| stroke.paint()),
                ]
                .into_iter()
                .flatten()
                {
                    if !matches!(paint, usvg::Paint::Color(_)) {
                        return true;
                    }
                }
            }
            _ => return true,
        }
    }
    false
}

fn rasterize_svg(tree: &usvg::Tree, art_width: f32, art_height: f32) -> Result<Object, String> {
    let size = tree.size();
    let target = (art_width.max(art_height) * 2.0).clamp(512.0, 2048.0);
    let scale = (target / size.width().max(size.height())).clamp(0.05, 8.0);
    let width = (size.width() * scale).round().max(1.0) as u32;
    let height = (size.height() * scale).round().max(1.0) as u32;

    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "SVG の画像サイズが不正です".to_owned())?;
    let transform = tiny_skia::Transform::from_scale(
        width as f32 / size.width().max(0.01),
        height as f32 / size.height().max(0.01),
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());

    let png = pixmap
        .encode_png()
        .map_err(|error| format!("SVG を画像にできませんでした: {error}"))?;
    let data = ImageData::from_png(png, "SVG")?;
    Ok(image_object(data, "SVG (画像)", art_width, art_height))
}

fn image_object(data: ImageData, name: &str, art_width: f32, art_height: f32) -> Object {
    let image_w = data.width.max(1) as f32;
    let image_h = data.height.max(1) as f32;
    let scale = ((art_width * 0.8) / image_w)
        .min((art_height * 0.8) / image_h)
        .clamp(0.0001, 1.0);
    let w = image_w * scale;
    let h = image_h * scale;

    Object {
        name: name.to_owned(),
        visible: true,
        locked: false,
        opacity: 1.0,
        effects: Vec::new(),
        element: Element::Image(ImageShape {
            x: (art_width - w) / 2.0,
            y: (art_height - h) / 2.0,
            w,
            h,
            data: Arc::new(data),
            transform: Transform::default(),
        }),
    }
}

fn collect_group(
    group: &usvg::Group,
    opacity: f32,
    out: &mut Vec<ParsedPath>,
    skipped: &mut usize,
) {
    let group_opacity = opacity * group.opacity().get();

    for node in group.children() {
        match node {
            usvg::Node::Group(child) => {
                collect_group(child, group_opacity, out, skipped);
            }
            usvg::Node::Path(path) => {
                if !path.is_visible() {
                    continue;
                }
                let Some(parsed) = convert_path(path, group_opacity) else {
                    continue;
                };
                out.push(parsed);
            }
            _ => {
                *skipped += 1;
            }
        }
    }
}

fn convert_path(path: &usvg::Path, group_opacity: f32) -> Option<ParsedPath> {
    let transform = path.abs_transform();
    let matrix = Mat2D {
        a: transform.sx,
        b: transform.ky,
        c: transform.kx,
        d: transform.sy,
        e: transform.tx,
        f: transform.ty,
    };
    let determinant = (matrix.a * matrix.d - matrix.b * matrix.c).abs();
    let transform_scale = determinant.sqrt().max(0.0001);

    let commands: Vec<PathCommand> = path
        .data()
        .segments()
        .map(|segment| match segment {
            usvg::tiny_skia_path::PathSegment::MoveTo(p) => PathCommand::MoveTo { x: p.x, y: p.y },
            usvg::tiny_skia_path::PathSegment::LineTo(p) => PathCommand::LineTo { x: p.x, y: p.y },
            usvg::tiny_skia_path::PathSegment::QuadTo(p1, p2) => PathCommand::QuadTo {
                cx: p1.x,
                cy: p1.y,
                x: p2.x,
                y: p2.y,
            },
            usvg::tiny_skia_path::PathSegment::CubicTo(p1, p2, p3) => PathCommand::CubicTo {
                c1x: p1.x,
                c1y: p1.y,
                c2x: p2.x,
                c2y: p2.y,
                x: p3.x,
                y: p3.y,
            },
            usvg::tiny_skia_path::PathSegment::Close => PathCommand::Close,
        })
        .map(|command| command.transformed(matrix))
        .collect();

    if commands.is_empty() {
        return None;
    }

    let fill = path.fill().and_then(|fill| fill_color(fill, group_opacity));
    let stroke = path.stroke().and_then(|stroke| {
        let color = paint_color(stroke.paint(), group_opacity * stroke.opacity().get())?;
        Some(StrokeStyle {
            color,
            width: stroke.width().get() * transform_scale,
        })
    });

    if fill.is_none() && stroke.is_none() {
        return None;
    }

    let even_odd = path
        .fill()
        .map(|fill| fill.rule() == usvg::FillRule::EvenOdd)
        .unwrap_or(false);

    Some(ParsedPath {
        name: path.id().to_owned(),
        commands,
        fill,
        stroke,
        even_odd,
    })
}

fn fill_color(fill: &usvg::Fill, opacity: f32) -> Option<Rgba> {
    paint_color(fill.paint(), opacity * fill.opacity().get())
}

fn paint_color(paint: &usvg::Paint, opacity: f32) -> Option<Rgba> {
    match paint {
        usvg::Paint::Color(color) => Some(Rgba::new(
            color.red,
            color.green,
            color.blue,
            (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
        )),
        usvg::Paint::LinearGradient(gradient) => average_stops(gradient.stops(), opacity),
        usvg::Paint::RadialGradient(gradient) => average_stops(gradient.stops(), opacity),
        usvg::Paint::Pattern(_) => None,
    }
}

fn average_stops(stops: &[usvg::Stop], opacity: f32) -> Option<Rgba> {
    if stops.is_empty() {
        return None;
    }
    let mut red = 0.0f64;
    let mut green = 0.0f64;
    let mut blue = 0.0f64;
    let mut alpha = 0.0f64;
    for stop in stops {
        let color = stop.color();
        let stop_alpha = stop.opacity().get() as f64;
        red += color.red as f64;
        green += color.green as f64;
        blue += color.blue as f64;
        alpha += stop_alpha;
    }
    let count = stops.len() as f64;
    let opacity = opacity.clamp(0.0, 1.0) as f64;
    Some(Rgba::new(
        (red / count).round() as u8,
        (green / count).round() as u8,
        (blue / count).round() as u8,
        ((alpha / count) * opacity * 255.0).round() as u8,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextEngine;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" viewBox="0 0 200 100">
        <rect x="10" y="10" width="80" height="60" fill="#ff0000"/>
        <circle cx="150" cy="50" r="30" fill="#00ff00" stroke="#000000" stroke-width="4"/>
        <path d="M 20 90 L 60 70 L 100 90 Z" fill="#0000ff"/>
    </svg>"##;

    #[test]
    fn imports_svg_shapes() {
        let imported = import_svg(SVG.as_bytes(), 1024.0, 1024.0).expect("import");
        assert_eq!(imported.objects.len(), 3);
        for object in &imported.objects {
            match &object.element {
                Element::Path(path) => {
                    assert!(path.commands.len() >= 3);
                    assert!(path.w > 0.0 && path.h > 0.0);
                }
                _ => panic!("expected path"),
            }
        }
        let second = match &imported.objects[1].element {
            Element::Path(path) => path,
            _ => unreachable!(),
        };
        assert!(second.paint.stroke.is_some());
    }

    #[test]
    fn imported_svg_renders() {
        let imported = import_svg(SVG.as_bytes(), 1024.0, 1024.0).expect("import");
        let mut doc = crate::model::Document::blank();
        doc.objects = imported.objects;
        let mut engine = TextEngine::new();
        let pixmap = crate::render::render_document(&doc, 1.0, &mut engine);
        let painted = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0)
            .count();
        assert!(painted > 1000);
    }

    #[test]
    fn imports_svg_as_shape() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#00ff00"/></svg>"##;
        let object = import_svg_shape(svg, "logo", 1024.0, 1024.0).expect("svg shape");
        assert_eq!(object.name, "logo");
        let Element::Svg(shape) = &object.element else {
            panic!("expected svg shape");
        };
        assert_eq!(shape.data.width, 40.0);
        assert_eq!(shape.data.height, 20.0);
        assert!((shape.w / shape.h - 2.0).abs() < 0.01);
    }

    #[test]
    fn rasterizes_svg_with_gradients_clip_and_text() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200" viewBox="0 0 400 200">
            <defs>
                <linearGradient id="g" x1="0" y1="0" x2="1" y2="0">
                    <stop offset="0" stop-color="#ff0000"/>
                    <stop offset="1" stop-color="#0000ff"/>
                </linearGradient>
                <clipPath id="c"><circle cx="200" cy="100" r="80"/></clipPath>
            </defs>
            <rect x="20" y="20" width="360" height="160" fill="url(#g)" clip-path="url(#c)"/>
            <text x="200" y="120" font-family="Noto Sans CJK JP" font-size="40" text-anchor="middle" fill="#ffffff">SVG Text</text>
        </svg>"##;
        let imported = import_svg(svg.as_bytes(), 1024.0, 1024.0).expect("import");
        assert!(imported.rasterized);
        assert_eq!(imported.objects.len(), 1);
        let image = match &imported.objects[0].element {
            Element::Image(image) => image,
            _ => panic!("expected raster image"),
        };
        assert!(image.data.width > 100);
        assert!(image.data.png.starts_with(&[0x89, b'P', b'N', b'G']));

        let mut doc = crate::model::Document::blank();
        doc.objects = imported.objects;
        let mut engine = TextEngine::new();
        let pixmap = crate::render::render_document(&doc, 1.0, &mut engine);
        let painted = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0)
            .count();
        assert!(painted > 1000);
    }

    #[test]
    fn applies_svg_transforms_once() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 100 100">
            <g transform="translate(50 0)">
                <rect x="0" y="0" width="10" height="10" fill="#ff0000"/>
            </g>
            <rect x="20" y="30" width="10" height="10" fill="#00ff00"/>
        </svg>"##;
        let imported = import_svg(svg.as_bytes(), 1000.0, 1000.0).expect("import");
        let first = match &imported.objects[0].element {
            Element::Path(path) => path,
            _ => panic!("expected path"),
        };
        let second = match &imported.objects[1].element {
            Element::Path(path) => path,
            _ => panic!("expected path"),
        };
        // viewBox scale (2x) must be applied exactly once: (50 - 20) * 2 = 60.
        let gap = first.base.x - second.base.x;
        assert!((gap - 60.0).abs() < 1.0, "unexpected gap {gap}");
    }

    fn test_png() -> Vec<u8> {
        use image::ImageEncoder as _;
        let pixels: Vec<u8> = std::iter::repeat_n([255u8, 0, 0, 255], 32 * 32)
            .flatten()
            .collect();
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(&pixels, 32, 32, image::ExtendedColorType::Rgba8)
            .expect("encode png");
        png
    }

    #[test]
    fn imports_and_renders_image() {
        let object = import_image(&test_png(), "test.png", 512.0, 512.0).expect("import image");
        let mut doc = crate::model::Document::blank();
        doc.width = 512.0;
        doc.height = 512.0;
        doc.objects.push(object);
        let mut engine = TextEngine::new();
        let pixmap = crate::render::render_document(&doc, 1.0, &mut engine);
        let red = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] > 200 && px[1] < 50 && px[3] > 0)
            .count();
        assert!(red > 100);
    }
}
