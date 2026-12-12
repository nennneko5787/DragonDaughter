use std::sync::Arc;

use base64::Engine as _;
use image::ImageEncoder as _;
use serde::{Deserialize, Serialize};

use crate::text::TextEngine;

/// Straight (non-premultiplied) sRGB color with alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const WHITE: Self = Self::new(255, 255, 255, 255);

    pub fn from_egui(color: egui::Color32) -> Self {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        Self { r, g, b, a }
    }

    pub fn to_egui(self) -> egui::Color32 {
        egui::Color32::from_rgba_unmultiplied(self.r, self.g, self.b, self.a)
    }

    pub fn to_tiny(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.r, self.g, self.b, self.a)
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn scaled_alpha(self, opacity: f32) -> u8 {
        ((self.a as f32) * opacity.clamp(0.0, 1.0))
            .round()
            .clamp(0.0, 255.0) as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    pub color: Rgba,
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Paint {
    pub fill: Option<Rgba>,
    pub stroke: Option<StrokeStyle>,
}

impl Paint {
    pub fn filled(color: Rgba) -> Self {
        Self {
            fill: Some(color),
            stroke: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Bounds {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> egui::Pos2 {
        egui::pos2(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn contains(self, p: egui::Pos2) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
}

/// Affine transform in screen coordinates (y grows downwards).
///
/// `x' = a*x + c*y + e`
/// `y' = b*x + d*y + f`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat2D {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Mat2D {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub fn translate(x: f32, y: f32) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::IDENTITY
        }
    }

    pub fn scale(x: f32, y: f32) -> Self {
        Self {
            a: x,
            d: y,
            ..Self::IDENTITY
        }
    }

    pub fn rotate(radians: f32) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            e: 0.0,
            f: 0.0,
        }
    }

    /// `x' = x + tan(angle) * y`
    pub fn skew_x(tangent: f32) -> Self {
        Self {
            c: tangent,
            ..Self::IDENTITY
        }
    }

    /// `y' = y + tan(angle) * x`
    pub fn skew_y(tangent: f32) -> Self {
        Self {
            b: tangent,
            ..Self::IDENTITY
        }
    }

    /// `self * rhs`: apply `rhs` first, then `self`.
    pub fn multiply(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            e: self.a * rhs.e + self.c * rhs.f + self.e,
            f: self.b * rhs.e + self.d * rhs.f + self.f,
        }
    }

    pub fn point(self, p: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }

    /// Inverse of the affine transform.
    pub fn inverse(self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-8 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self {
            a: self.d * inv,
            b: -self.b * inv,
            c: -self.c * inv,
            d: self.a * inv,
            e: (self.c * self.f - self.d * self.e) * inv,
            f: (self.b * self.e - self.a * self.f) * inv,
        })
    }

    pub fn to_tiny_skia(self) -> tiny_skia::Transform {
        tiny_skia::Transform::from_row(self.a, self.b, self.c, self.d, self.e, self.f)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// Clockwise rotation in degrees.
    pub rotation: f32,
    /// Horizontal skew in degrees.
    pub skew_x: f32,
    /// Vertical skew in degrees.
    pub skew_y: f32,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            rotation: 0.0,
            skew_x: 0.0,
            skew_y: 0.0,
            flip_x: false,
            flip_y: false,
        }
    }
}

impl Transform {
    pub fn is_identity(&self) -> bool {
        self.rotation.abs() < 0.001
            && self.skew_x.abs() < 0.001
            && self.skew_y.abs() < 0.001
            && !self.flip_x
            && !self.flip_y
    }

    /// Matrix around `center`, matching the SVG transform order
    /// `translate(c) rotate() skewX() skewY() scale() translate(-c)`.
    pub fn matrix(&self, center: egui::Pos2) -> Mat2D {
        let to_center = Mat2D::translate(center.x, center.y);
        let from_center = Mat2D::translate(-center.x, -center.y);
        let flip = Mat2D::scale(
            if self.flip_x { -1.0 } else { 1.0 },
            if self.flip_y { -1.0 } else { 1.0 },
        );
        let skew_y = Mat2D::skew_y(self.skew_y.to_radians().tan());
        let skew_x = Mat2D::skew_x(self.skew_x.to_radians().tan());
        let rotate = Mat2D::rotate(self.rotation.to_radians());
        to_center
            .multiply(rotate)
            .multiply(skew_x)
            .multiply(skew_y)
            .multiply(flip)
            .multiply(from_center)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "左",
            Self::Center => "中央",
            Self::Right => "右",
        }
    }

    /// Horizontal offset of a block of the given width relative to the anchor.
    pub fn anchor_offset(self, width: f32) -> f32 {
        match self {
            Self::Left => 0.0,
            Self::Center => width / 2.0,
            Self::Right => width,
        }
    }

    /// Horizontal offset of a line inside a block.
    pub fn line_offset(self, block_width: f32, line_width: f32) -> f32 {
        match self {
            Self::Left => 0.0,
            Self::Center => (block_width - line_width) / 2.0,
            Self::Right => block_width - line_width,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PathCommand {
    MoveTo {
        x: f32,
        y: f32,
    },
    LineTo {
        x: f32,
        y: f32,
    },
    QuadTo {
        cx: f32,
        cy: f32,
        x: f32,
        y: f32,
    },
    CubicTo {
        c1x: f32,
        c1y: f32,
        c2x: f32,
        c2y: f32,
        x: f32,
        y: f32,
    },
    Close,
}

impl PathCommand {
    pub fn transformed(self, matrix: Mat2D) -> Self {
        let p = |x: f32, y: f32| matrix.point(egui::pos2(x, y));
        match self {
            Self::MoveTo { x, y } => {
                let p = p(x, y);
                Self::MoveTo { x: p.x, y: p.y }
            }
            Self::LineTo { x, y } => {
                let p = p(x, y);
                Self::LineTo { x: p.x, y: p.y }
            }
            Self::QuadTo { cx, cy, x, y } => {
                let c = p(cx, cy);
                let p = p(x, y);
                Self::QuadTo {
                    cx: c.x,
                    cy: c.y,
                    x: p.x,
                    y: p.y,
                }
            }
            Self::CubicTo {
                c1x,
                c1y,
                c2x,
                c2y,
                x,
                y,
            } => {
                let c1 = p(c1x, c1y);
                let c2 = p(c2x, c2y);
                let p = p(x, y);
                Self::CubicTo {
                    c1x: c1.x,
                    c1y: c1.y,
                    c2x: c2.x,
                    c2y: c2.y,
                    x: p.x,
                    y: p.y,
                }
            }
            Self::Close => Self::Close,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RectShape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub paint: Paint,
    #[serde(default)]
    pub transform: Transform,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EllipseShape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub paint: Paint,
    #[serde(default)]
    pub transform: Transform,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StarShape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub points: u32,
    pub inner_ratio: f32,
    pub paint: Paint,
    #[serde(default)]
    pub transform: Transform,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextShape {
    /// Anchor position. `align` decides whether it is the left, center, or right edge.
    pub x: f32,
    /// Top of the first line.
    pub y: f32,
    pub content: String,
    pub family: String,
    pub size: f32,
    pub bold: bool,
    pub align: TextAlign,
    pub color: Rgba,
    /// When set, text wraps at this width.
    #[serde(default)]
    pub wrap_width: Option<f32>,
    #[serde(default)]
    pub transform: Transform,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PathShape {
    /// Path commands in `base` coordinates.
    pub commands: Vec<PathCommand>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Bounding box of `commands`.
    pub base: Bounds,
    pub paint: Paint,
    #[serde(default)]
    pub even_odd: bool,
    #[serde(default)]
    pub transform: Transform,
}

impl PathShape {
    /// Maps base path coordinates to the element's local box.
    pub fn base_matrix(&self) -> Mat2D {
        let sx = if self.base.w.abs() > 1e-4 {
            self.w / self.base.w
        } else {
            1.0
        };
        let sy = if self.base.h.abs() > 1e-4 {
            self.h / self.base.h
        } else {
            1.0
        };
        Mat2D::translate(self.x, self.y)
            .multiply(Mat2D::scale(sx, sy))
            .multiply(Mat2D::translate(-self.base.x, -self.base.y))
    }

    pub fn matrix(&self) -> Mat2D {
        let bounds = Bounds::new(self.x, self.y, self.w, self.h);
        self.transform
            .matrix(bounds.center())
            .multiply(self.base_matrix())
    }
}

#[derive(Clone, Debug)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    /// Premultiplied RGBA, ready for tiny-skia.
    pub rgba: Vec<u8>,
    /// Normalized PNG bytes (used for SVG export and project files).
    pub png: Vec<u8>,
    pub name: String,
}

impl ImageData {
    pub fn from_encoded(bytes: &[u8], name: impl Into<String>) -> Result<Self, String> {
        let image = image::load_from_memory(bytes)
            .map_err(|error| format!("画像を読み込めませんでした: {error}"))?;
        Self::from_image(image, name)
    }

    pub fn from_png(png: Vec<u8>, name: impl Into<String>) -> Result<Self, String> {
        let image = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .map_err(|error| format!("PNG を読み込めませんでした: {error}"))?;
        let mut data = Self::from_image(image, name)?;
        data.png = png;
        Ok(data)
    }

    fn from_image(image: image::DynamicImage, name: impl Into<String>) -> Result<Self, String> {
        let image = image.to_rgba8();
        let (width, height) = image.dimensions();
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(
                image.as_raw(),
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|error| format!("PNG を書き出せませんでした: {error}"))?;

        let mut rgba = image.into_raw();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let alpha = pixel[3] as u32;
            pixel[0] = ((pixel[0] as u32 * alpha + 127) / 255) as u8;
            pixel[1] = ((pixel[1] as u32 * alpha + 127) / 255) as u8;
            pixel[2] = ((pixel[2] as u32 * alpha + 127) / 255) as u8;
        }

        Ok(Self {
            width,
            height,
            rgba,
            png,
            name: name.into(),
        })
    }
}

impl Serialize for ImageData {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(Serialize)]
        struct Repr<'a> {
            name: &'a str,
            png: String,
        }
        Repr {
            name: &self.name,
            png: base64::engine::general_purpose::STANDARD.encode(&self.png),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ImageData {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Repr {
            name: String,
            png: String,
        }
        let repr = Repr::deserialize(deserializer)?;
        let png = base64::engine::general_purpose::STANDARD
            .decode(repr.png)
            .map_err(serde::de::Error::custom)?;
        Self::from_png(png, repr.name).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImageShape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub data: Arc<ImageData>,
    #[serde(default)]
    pub transform: Transform,
}

impl PartialEq for ImageShape {
    fn eq(&self, other: &Self) -> bool {
        self.x == other.x
            && self.y == other.y
            && self.w == other.w
            && self.h == other.h
            && self.transform == other.transform
            && Arc::ptr_eq(&self.data, &other.data)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroupShape {
    pub children: Vec<Object>,
    #[serde(default)]
    pub transform: Transform,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Rect,
    Ellipse,
    Star,
}

impl ShapeKind {
    pub const ALL: [Self; 3] = [Self::Rect, Self::Ellipse, Self::Star];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rect => "四角形",
            Self::Ellipse => "楕円",
            Self::Star => "星",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SvgData {
    pub source: String,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SvgShape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub data: Arc<SvgData>,
    #[serde(default)]
    pub transform: Transform,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Element {
    Rect(RectShape),
    Ellipse(EllipseShape),
    Star(StarShape),
    Text(TextShape),
    Path(PathShape),
    Image(ImageShape),
    Svg(SvgShape),
    Group(GroupShape),
}

impl Element {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Rect(_) => "四角形",
            Self::Ellipse(_) => "楕円",
            Self::Star(_) => "星",
            Self::Text(_) => "テキスト",
            Self::Path(_) => "パス",
            Self::Image(_) => "画像",
            Self::Svg(_) => "SVG",
            Self::Group(_) => "グループ",
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }

    pub fn shape_kind(&self) -> Option<ShapeKind> {
        match self {
            Self::Rect(_) => Some(ShapeKind::Rect),
            Self::Ellipse(_) => Some(ShapeKind::Ellipse),
            Self::Star(_) => Some(ShapeKind::Star),
            _ => None,
        }
    }

    /// Convert a rectangle/ellipse/star into another shape type while keeping
    /// its bounds, paint and transform.
    pub fn convert_shape_to(&mut self, kind: ShapeKind) {
        if self.shape_kind() == Some(kind) {
            return;
        }
        let (bounds, paint, transform) = match self {
            Self::Rect(shape) => (
                Bounds::new(shape.x, shape.y, shape.w, shape.h),
                shape.paint.clone(),
                shape.transform,
            ),
            Self::Ellipse(shape) => (
                Bounds::new(shape.x, shape.y, shape.w, shape.h),
                shape.paint.clone(),
                shape.transform,
            ),
            Self::Star(shape) => (
                Bounds::new(shape.x, shape.y, shape.w, shape.h),
                shape.paint.clone(),
                shape.transform,
            ),
            _ => return,
        };
        *self = match kind {
            ShapeKind::Rect => Self::Rect(RectShape {
                x: bounds.x,
                y: bounds.y,
                w: bounds.w,
                h: bounds.h,
                radius: 0.0,
                paint,
                transform,
            }),
            ShapeKind::Ellipse => Self::Ellipse(EllipseShape {
                x: bounds.x,
                y: bounds.y,
                w: bounds.w,
                h: bounds.h,
                paint,
                transform,
            }),
            ShapeKind::Star => Self::Star(StarShape {
                x: bounds.x,
                y: bounds.y,
                w: bounds.w,
                h: bounds.h,
                points: 5,
                inner_ratio: 0.45,
                paint,
                transform,
            }),
        };
    }

    pub fn allows_resize(&self) -> bool {
        !matches!(self, Self::Group(_))
    }

    pub fn transform(&self) -> &Transform {
        match self {
            Self::Rect(shape) => &shape.transform,
            Self::Ellipse(shape) => &shape.transform,
            Self::Star(shape) => &shape.transform,
            Self::Text(shape) => &shape.transform,
            Self::Path(shape) => &shape.transform,
            Self::Image(shape) => &shape.transform,
            Self::Svg(shape) => &shape.transform,
            Self::Group(shape) => &shape.transform,
        }
    }

    pub fn transform_mut(&mut self) -> &mut Transform {
        match self {
            Self::Rect(shape) => &mut shape.transform,
            Self::Ellipse(shape) => &mut shape.transform,
            Self::Star(shape) => &mut shape.transform,
            Self::Text(shape) => &mut shape.transform,
            Self::Path(shape) => &mut shape.transform,
            Self::Image(shape) => &mut shape.transform,
            Self::Svg(shape) => &mut shape.transform,
            Self::Group(shape) => &mut shape.transform,
        }
    }

    pub fn bounds(&self, engine: &mut TextEngine) -> Bounds {
        match self {
            Self::Rect(shape) => Bounds::new(shape.x, shape.y, shape.w, shape.h),
            Self::Ellipse(shape) => Bounds::new(shape.x, shape.y, shape.w, shape.h),
            Self::Star(shape) => Bounds::new(shape.x, shape.y, shape.w, shape.h),
            Self::Path(shape) => Bounds::new(shape.x, shape.y, shape.w, shape.h),
            Self::Image(shape) => Bounds::new(shape.x, shape.y, shape.w, shape.h),
            Self::Svg(shape) => Bounds::new(shape.x, shape.y, shape.w, shape.h),
            Self::Group(group) => {
                let mut union: Option<Bounds> = None;
                for child in &group.children {
                    let bounds = child.bounds(engine);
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
                union.unwrap_or(Bounds::new(0.0, 0.0, 0.0, 0.0))
            }
            Self::Text(text) => {
                let (w, h) = engine.measure(
                    &text.content,
                    &text.family,
                    text.size,
                    text.bold,
                    text.wrap_width,
                );
                let x = text.x - text.align.anchor_offset(w);
                Bounds::new(x, text.y, w, h)
            }
        }
    }

    /// Matrix around the local bounds center (rotation/skew/flip only).
    pub fn selection_matrix(&self, bounds: Bounds) -> Mat2D {
        self.transform().matrix(bounds.center())
    }

    pub fn contains_point(&self, p: egui::Pos2, bounds: Bounds, engine: &mut TextEngine) -> bool {
        let matrix = self.selection_matrix(bounds);
        let Some(inverse) = matrix.inverse() else {
            return false;
        };
        let local = inverse.point(p);

        match self {
            Self::Rect(_) | Self::Text(_) | Self::Image(_) | Self::Svg(_) => bounds.contains(local),
            Self::Ellipse(ellipse) => {
                let rx = ellipse.w.abs() / 2.0;
                let ry = ellipse.h.abs() / 2.0;
                if rx <= 0.0 || ry <= 0.0 {
                    return false;
                }
                let cx = ellipse.x + ellipse.w / 2.0;
                let cy = ellipse.y + ellipse.h / 2.0;
                let nx = (local.x - cx) / rx;
                let ny = (local.y - cy) / ry;
                nx * nx + ny * ny <= 1.0
            }
            Self::Star(star) => point_in_polygon(local, &star_vertices(star)),
            Self::Path(path) => path_hit_test(path, p),
            Self::Group(group) => group.children.iter().any(|child| {
                child.visible
                    && child
                        .element
                        .contains_point(local, child.bounds(engine), engine)
            }),
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            Self::Rect(shape) => {
                shape.x += dx;
                shape.y += dy;
            }
            Self::Ellipse(shape) => {
                shape.x += dx;
                shape.y += dy;
            }
            Self::Star(shape) => {
                shape.x += dx;
                shape.y += dy;
            }
            Self::Text(shape) => {
                shape.x += dx;
                shape.y += dy;
            }
            Self::Path(shape) => {
                shape.x += dx;
                shape.y += dy;
            }
            Self::Image(shape) => {
                shape.x += dx;
                shape.y += dy;
            }
            Self::Svg(shape) => {
                shape.x += dx;
                shape.y += dy;
            }
            Self::Group(group) => {
                for child in &mut group.children {
                    child.translate(dx, dy);
                }
            }
        }
    }

    /// Sets the bounding box. Text elements are resized via font size instead.
    pub fn set_bounds(&mut self, bounds: Bounds) {
        match self {
            Self::Rect(shape) => assign_bounds(
                &mut shape.x,
                &mut shape.y,
                &mut shape.w,
                &mut shape.h,
                bounds,
            ),
            Self::Ellipse(shape) => assign_bounds(
                &mut shape.x,
                &mut shape.y,
                &mut shape.w,
                &mut shape.h,
                bounds,
            ),
            Self::Star(shape) => assign_bounds(
                &mut shape.x,
                &mut shape.y,
                &mut shape.w,
                &mut shape.h,
                bounds,
            ),
            Self::Path(shape) => assign_bounds(
                &mut shape.x,
                &mut shape.y,
                &mut shape.w,
                &mut shape.h,
                bounds,
            ),
            Self::Image(shape) => assign_bounds(
                &mut shape.x,
                &mut shape.y,
                &mut shape.w,
                &mut shape.h,
                bounds,
            ),
            Self::Svg(shape) => assign_bounds(
                &mut shape.x,
                &mut shape.y,
                &mut shape.w,
                &mut shape.h,
                bounds,
            ),
            Self::Text(_) | Self::Group(_) => {}
        }
    }
}

fn assign_bounds(x: &mut f32, y: &mut f32, w: &mut f32, h: &mut f32, bounds: Bounds) {
    *x = bounds.x;
    *y = bounds.y;
    *w = bounds.w;
    *h = bounds.h;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub kind: EffectKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Add,
    Overlay,
    Darken,
    Lighten,
    Difference,
}

impl BlendMode {
    pub const ALL: [Self; 8] = [
        Self::Normal,
        Self::Multiply,
        Self::Screen,
        Self::Add,
        Self::Overlay,
        Self::Darken,
        Self::Lighten,
        Self::Difference,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "通常",
            Self::Multiply => "乗算",
            Self::Screen => "スクリーン",
            Self::Add => "加算",
            Self::Overlay => "オーバーレイ",
            Self::Darken => "比較（暗）",
            Self::Lighten => "比較（明）",
            Self::Difference => "差の絶対値",
        }
    }

    pub fn css(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Add => "plus-lighter",
            Self::Overlay => "overlay",
            Self::Darken => "darken",
            Self::Lighten => "lighten",
            Self::Difference => "difference",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaskKind {
    Rect,
    Ellipse,
    Star,
    Svg,
}

impl MaskKind {
    pub const ALL: [Self; 4] = [Self::Rect, Self::Ellipse, Self::Star, Self::Svg];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rect => "四角形",
            Self::Ellipse => "楕円",
            Self::Star => "星",
            Self::Svg => "SVG",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartialColorMask {
    #[serde(default = "default_mask_kind")]
    pub kind: MaskKind,
    #[serde(default = "default_mask_x")]
    pub x: f32,
    #[serde(default = "default_mask_x")]
    pub y: f32,
    #[serde(default = "default_mask_size")]
    pub w: f32,
    #[serde(default = "default_mask_size")]
    pub h: f32,
    #[serde(default)]
    pub rotation: f32,
    #[serde(default = "default_star_points")]
    pub points: u32,
    #[serde(default = "default_star_inner")]
    pub inner_ratio: f32,
    #[serde(default)]
    pub svg: Option<Arc<SvgData>>,
}

impl Default for PartialColorMask {
    fn default() -> Self {
        Self {
            kind: MaskKind::Rect,
            x: 0.25,
            y: 0.25,
            w: 0.5,
            h: 0.5,
            rotation: 0.0,
            points: 5,
            inner_ratio: 0.45,
            svg: None,
        }
    }
}

fn default_mask_kind() -> MaskKind {
    MaskKind::Rect
}

fn default_mask_x() -> f32 {
    0.25
}

fn default_mask_size() -> f32 {
    0.5
}

fn default_star_points() -> u32 {
    5
}

fn default_star_inner() -> f32 {
    0.45
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EffectKind {
    ColorAdjust {
        brightness: f32,
        contrast: f32,
        saturation: f32,
        hue: f32,
    },
    Monochrome {
        amount: f32,
    },
    Invert {
        amount: f32,
    },
    ForegroundFill {
        color: Rgba,
        #[serde(default = "default_opacity")]
        opacity: f32,
        #[serde(default)]
        blend: BlendMode,
        #[serde(default)]
        brush_only: bool,
    },
    PartialColor {
        color: Rgba,
        #[serde(default = "default_opacity")]
        opacity: f32,
        #[serde(default)]
        blend: BlendMode,
        mask: PartialColorMask,
    },
    DropShadow {
        color: Rgba,
        offset_x: f32,
        offset_y: f32,
        opacity: f32,
    },
}

impl Effect {
    pub fn color_adjust() -> Self {
        Self {
            enabled: true,
            kind: EffectKind::ColorAdjust {
                brightness: 0.0,
                contrast: 0.0,
                saturation: 1.0,
                hue: 0.0,
            },
        }
    }

    pub fn monochrome() -> Self {
        Self {
            enabled: true,
            kind: EffectKind::Monochrome { amount: 1.0 },
        }
    }

    pub fn invert() -> Self {
        Self {
            enabled: true,
            kind: EffectKind::Invert { amount: 1.0 },
        }
    }

    pub fn foreground_fill() -> Self {
        Self {
            enabled: true,
            kind: EffectKind::ForegroundFill {
                color: Rgba::WHITE,
                opacity: 1.0,
                blend: BlendMode::Normal,
                brush_only: false,
            },
        }
    }

    pub fn partial_color() -> Self {
        Self {
            enabled: true,
            kind: EffectKind::PartialColor {
                color: Rgba::new(255, 80, 80, 255),
                opacity: 1.0,
                blend: BlendMode::Normal,
                mask: PartialColorMask::default(),
            },
        }
    }

    pub fn drop_shadow() -> Self {
        Self {
            enabled: true,
            kind: EffectKind::DropShadow {
                color: Rgba::new(0, 0, 0, 255),
                offset_x: 14.0,
                offset_y: 14.0,
                opacity: 0.45,
            },
        }
    }
}

impl EffectKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::ColorAdjust { .. } => "色調補正",
            Self::Monochrome { .. } => "モノクロ",
            Self::Invert { .. } => "反転",
            Self::ForegroundFill { .. } => "前景塗りつぶし",
            Self::PartialColor { .. } => "部分色変更",
            Self::DropShadow { .. } => "ドロップシャドウ",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Object {
    pub name: String,
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    pub opacity: f32,
    #[serde(default)]
    pub effects: Vec<Effect>,
    pub element: Element,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ObjectRepr {
    Full {
        #[serde(default)]
        name: String,
        #[serde(default = "default_true")]
        visible: bool,
        #[serde(default)]
        locked: bool,
        #[serde(default = "default_opacity")]
        opacity: f32,
        #[serde(default)]
        effects: Vec<Effect>,
        element: Element,
    },
    LegacyElement(Element),
}

fn default_true() -> bool {
    true
}

fn default_opacity() -> f32 {
    1.0
}

impl<'de> Deserialize<'de> for Object {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let repr = ObjectRepr::deserialize(deserializer)?;
        Ok(match repr {
            ObjectRepr::Full {
                mut name,
                visible,
                locked,
                opacity,
                effects,
                element,
            } => {
                if name.is_empty() {
                    name = element.kind_label().to_owned();
                }
                Self {
                    name,
                    visible,
                    locked,
                    opacity,
                    effects,
                    element,
                }
            }
            ObjectRepr::LegacyElement(element) => Self {
                name: element.kind_label().to_owned(),
                visible: true,
                locked: false,
                opacity: 1.0,
                effects: Vec::new(),
                element,
            },
        })
    }
}

impl Object {
    pub fn bounds(&self, engine: &mut TextEngine) -> Bounds {
        self.element.bounds(engine)
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        self.element.translate(dx, dy);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub width: f32,
    pub height: f32,
    pub background: Option<Rgba>,
    /// Index 0 is the bottom-most object. `layers` is accepted as a legacy alias.
    #[serde(default, alias = "layers")]
    pub objects: Vec<Object>,
}

impl Document {
    pub fn blank() -> Self {
        Self {
            width: 1024.0,
            height: 1024.0,
            background: None,
            objects: Vec::new(),
        }
    }

    pub fn object(&self, path: &[usize]) -> Option<&Object> {
        let (first, rest) = path.split_first()?;
        let mut object = self.objects.get(*first)?;
        for index in rest {
            match &object.element {
                Element::Group(group) => object = group.children.get(*index)?,
                _ => return None,
            }
        }
        Some(object)
    }

    pub fn object_mut(&mut self, path: &[usize]) -> Option<&mut Object> {
        let (first, rest) = path.split_first()?;
        let mut object = self.objects.get_mut(*first)?;
        for index in rest {
            match &mut object.element {
                Element::Group(group) => object = group.children.get_mut(*index)?,
                _ => return None,
            }
        }
        Some(object)
    }

    pub fn objects_at_mut(&mut self, parent: &[usize]) -> Option<&mut Vec<Object>> {
        if parent.is_empty() {
            return Some(&mut self.objects);
        }
        let object = self.object_mut(parent)?;
        match &mut object.element {
            Element::Group(group) => Some(&mut group.children),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn demo(family: &str) -> Self {
        Self {
            width: 1024.0,
            height: 1024.0,
            background: None,
            objects: vec![
                Object {
                    name: "背景パネル".to_owned(),
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    effects: Vec::new(),
                    element: Element::Rect(RectShape {
                        x: 132.0,
                        y: 322.0,
                        w: 760.0,
                        h: 420.0,
                        radius: 90.0,
                        paint: Paint::filled(Rgba::new(30, 51, 80, 255)),
                        transform: Transform::default(),
                    }),
                },
                Object {
                    name: "スター".to_owned(),
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    effects: Vec::new(),
                    element: Element::Star(StarShape {
                        x: 402.0,
                        y: 130.0,
                        w: 220.0,
                        h: 220.0,
                        points: 5,
                        inner_ratio: 0.45,
                        paint: Paint::filled(Rgba::new(242, 184, 75, 255)),
                        transform: Transform::default(),
                    }),
                },
                Object {
                    name: "ロゴタイプ".to_owned(),
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    effects: Vec::new(),
                    element: Element::Text(TextShape {
                        x: 512.0,
                        y: 396.0,
                        content: "Dragon\nDaughter".to_owned(),
                        family: family.to_owned(),
                        size: 118.0,
                        bold: true,
                        align: TextAlign::Center,
                        color: Rgba::new(247, 242, 231, 255),
                        wrap_width: None,
                        transform: Transform::default(),
                    }),
                },
            ],
        }
    }
}

pub fn star_vertices(star: &StarShape) -> Vec<(f32, f32)> {
    let cx = star.x + star.w / 2.0;
    let cy = star.y + star.h / 2.0;
    let rx = star.w.abs() / 2.0;
    let ry = star.h.abs() / 2.0;
    let n = star.points.max(3) as usize;
    let inner = star.inner_ratio.clamp(0.05, 0.95);
    let mut points = Vec::with_capacity(n * 2);
    for i in 0..(n * 2) {
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / (n as f32);
        let (prx, pry) = if i % 2 == 0 {
            (rx, ry)
        } else {
            (rx * inner, ry * inner)
        };
        points.push((cx + angle.cos() * prx, cy + angle.sin() * pry));
    }
    points
}

fn point_in_polygon(p: egui::Pos2, points: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = points.len().wrapping_sub(1);
    for i in 0..points.len() {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        let intersects = ((yi > p.y) != (yj > p.y))
            && (p.x < (xj - xi) * (p.y - yi) / (yj - yi + f32::EPSILON) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn path_hit_test(path: &PathShape, p: egui::Pos2) -> bool {
    let Some(inverse) = path.matrix().inverse() else {
        return false;
    };
    let base = inverse.point(p);
    let polygons = flatten_path(&path.commands);

    if path.paint.fill.is_some() && point_in_polygons(base, &polygons, path.even_odd) {
        return true;
    }

    if let Some(stroke) = path.paint.stroke {
        let matrix = path.matrix();
        let det = (matrix.a * matrix.d - matrix.b * matrix.c).abs();
        let scale = det.sqrt().max(1e-4);
        let tolerance = stroke.width / (2.0 * scale) + 1.0 / scale;
        if distance_to_polylines(base, &polygons) <= tolerance {
            return true;
        }
    }

    false
}

/// Flatten path commands into polylines (closed where `Close` appears).
pub fn flatten_path(commands: &[PathCommand]) -> Vec<Vec<(f32, f32)>> {
    let mut polylines = Vec::new();
    let mut current: Vec<(f32, f32)> = Vec::new();
    let mut cursor = (0.0f32, 0.0f32);
    let mut subpath_start = (0.0f32, 0.0f32);

    for command in commands {
        match *command {
            PathCommand::MoveTo { x, y } => {
                if current.len() > 1 {
                    polylines.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                cursor = (x, y);
                subpath_start = (x, y);
                current.push(cursor);
            }
            PathCommand::LineTo { x, y } => {
                cursor = (x, y);
                current.push(cursor);
            }
            PathCommand::QuadTo { cx, cy, x, y } => {
                let start = cursor;
                for step in 1..=12 {
                    let t = step as f32 / 12.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * start.0 + 2.0 * mt * t * cx + t * t * x;
                    let py = mt * mt * start.1 + 2.0 * mt * t * cy + t * t * y;
                    current.push((px, py));
                }
                cursor = (x, y);
            }
            PathCommand::CubicTo {
                c1x,
                c1y,
                c2x,
                c2y,
                x,
                y,
            } => {
                let start = cursor;
                for step in 1..=16 {
                    let t = step as f32 / 16.0;
                    let mt = 1.0 - t;
                    let px = mt * mt * mt * start.0
                        + 3.0 * mt * mt * t * c1x
                        + 3.0 * mt * t * t * c2x
                        + t * t * t * x;
                    let py = mt * mt * mt * start.1
                        + 3.0 * mt * mt * t * c1y
                        + 3.0 * mt * t * t * c2y
                        + t * t * t * y;
                    current.push((px, py));
                }
                cursor = (x, y);
            }
            PathCommand::Close => {
                if current.len() > 1 {
                    current.push(subpath_start);
                    polylines.push(std::mem::take(&mut current));
                }
                cursor = subpath_start;
            }
        }
    }

    if current.len() > 1 {
        polylines.push(current);
    }
    polylines
}

pub fn bounds_of_commands(commands: &[PathCommand]) -> Bounds {
    let polygons = flatten_path(commands);
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (x, y) in polygons.iter().flatten() {
        min_x = min_x.min(*x);
        min_y = min_y.min(*y);
        max_x = max_x.max(*x);
        max_y = max_y.max(*y);
    }
    if !min_x.is_finite() {
        return Bounds::new(0.0, 0.0, 1.0, 1.0);
    }
    Bounds::new(
        min_x,
        min_y,
        (max_x - min_x).max(0.01),
        (max_y - min_y).max(0.01),
    )
}

fn point_in_polygons(p: egui::Pos2, polygons: &[Vec<(f32, f32)>], even_odd: bool) -> bool {
    if even_odd {
        let mut crossings = 0usize;
        for polygon in polygons {
            for edge in polygon.windows(2) {
                let (x1, y1) = edge[0];
                let (x2, y2) = edge[1];
                if (y1 > p.y) != (y2 > p.y) {
                    let x = (x2 - x1) * (p.y - y1) / (y2 - y1 + f32::EPSILON) + x1;
                    if p.x < x {
                        crossings += 1;
                    }
                }
            }
        }
        crossings % 2 == 1
    } else {
        let mut winding = 0i32;
        for polygon in polygons {
            let mut j = polygon.len().wrapping_sub(1);
            for i in 0..polygon.len() {
                let (x1, y1) = polygon[i];
                let (x2, y2) = polygon[j];
                if y1 <= p.y {
                    if y2 > p.y && is_left(x1, y1, x2, y2, p.x, p.y) > 0.0 {
                        winding += 1;
                    }
                } else if y2 <= p.y && is_left(x1, y1, x2, y2, p.x, p.y) < 0.0 {
                    winding -= 1;
                }
                j = i;
            }
        }
        winding != 0
    }
}

fn is_left(x1: f32, y1: f32, x2: f32, y2: f32, px: f32, py: f32) -> f32 {
    (x2 - x1) * (py - y1) - (px - x1) * (y2 - y1)
}

fn distance_to_polylines(p: egui::Pos2, polygons: &[Vec<(f32, f32)>]) -> f32 {
    let mut best = f32::INFINITY;
    for polygon in polygons {
        for edge in polygon.windows(2) {
            best = best.min(distance_to_segment(p, edge[0], edge[1]));
        }
    }
    best
}

fn distance_to_segment(p: egui::Pos2, a: (f32, f32), b: (f32, f32)) -> f32 {
    let ab = egui::vec2(b.0 - a.0, b.1 - a.1);
    let ap = egui::vec2(p.x - a.0, p.y - a.1);
    let length_sq = ab.length_sq();
    let t = if length_sq <= f32::EPSILON {
        0.0
    } else {
        (ap.dot(ab) / length_sq).clamp(0.0, 1.0)
    };
    let closest = egui::pos2(a.0 + ab.x * t, a.1 + ab.y * t);
    (p - closest).length()
}
