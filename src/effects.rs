use crate::model::{Effect, EffectKind, Element, Paint, Rgba};

/// Apply enabled color effects (color adjustment, monochrome, invert) to all
/// vector colors of an element, including group children.
pub fn apply_color_effects(element: &mut Element, effects: &[Effect]) {
    let active: Vec<&EffectKind> = effects
        .iter()
        .filter(|effect| effect.enabled)
        .map(|effect| &effect.kind)
        .collect();
    if active.is_empty() {
        return;
    }
    map_element_colors(element, &|color| transform_color(color, &active));
}

/// Enabled drop-shadow specs: (color, offset_x, offset_y, opacity).
pub fn shadow_specs(effects: &[Effect]) -> Vec<(Rgba, f32, f32, f32)> {
    effects
        .iter()
        .filter(|effect| effect.enabled)
        .filter_map(|effect| match &effect.kind {
            EffectKind::DropShadow {
                color,
                offset_x,
                offset_y,
                opacity,
            } => Some((*color, *offset_x, *offset_y, opacity.clamp(0.0, 1.0))),
            _ => None,
        })
        .collect()
}

pub fn contains_image(element: &Element) -> bool {
    match element {
        Element::Image(_) | Element::Svg(_) => true,
        Element::Group(group) => group
            .children
            .iter()
            .any(|child| contains_image(&child.element)),
        _ => false,
    }
}

/// Replace all vector colors with a flat color for rendering a silhouette.
pub fn apply_shadow_color(element: &mut Element, color: Rgba) {
    match element {
        Element::Rect(shape) => shape.paint = shadow_paint(color),
        Element::Ellipse(shape) => shape.paint = shadow_paint(color),
        Element::Star(shape) => shape.paint = shadow_paint(color),
        Element::Path(shape) => shape.paint = shadow_paint(color),
        Element::Text(text) => text.color = color,
        Element::Group(group) => {
            for child in &mut group.children {
                apply_shadow_color(&mut child.element, color);
            }
        }
        Element::Image(_) => {}
        Element::Svg(_) => {}
    }
}

/// Disable nested effects when an element is reused as a shadow silhouette.
pub fn clear_nested_effects(element: &mut Element) {
    if let Element::Group(group) = element {
        for child in &mut group.children {
            child.effects.clear();
            clear_nested_effects(&mut child.element);
        }
    }
}

fn shadow_paint(color: Rgba) -> Paint {
    Paint {
        fill: Some(color),
        stroke: None,
    }
}

fn map_element_colors(element: &mut Element, transform: &impl Fn(Rgba) -> Rgba) {
    match element {
        Element::Rect(shape) => map_paint(&mut shape.paint, transform),
        Element::Ellipse(shape) => map_paint(&mut shape.paint, transform),
        Element::Star(shape) => map_paint(&mut shape.paint, transform),
        Element::Path(shape) => map_paint(&mut shape.paint, transform),
        Element::Text(text) => text.color = transform(text.color),
        Element::Group(group) => {
            for child in &mut group.children {
                map_element_colors(&mut child.element, transform);
            }
        }
        Element::Image(_) => {}
        Element::Svg(_) => {}
    }
}

fn map_paint(paint: &mut Paint, transform: &impl Fn(Rgba) -> Rgba) {
    if let Some(fill) = paint.fill.as_mut() {
        *fill = transform(*fill);
    }
    if let Some(stroke) = paint.stroke.as_mut() {
        stroke.color = transform(stroke.color);
    }
}

fn transform_color(mut color: Rgba, effects: &[&EffectKind]) -> Rgba {
    let mut rgb = [
        color.r as f32 / 255.0,
        color.g as f32 / 255.0,
        color.b as f32 / 255.0,
    ];
    for effect in effects {
        match effect {
            EffectKind::ColorAdjust {
                brightness,
                contrast,
                saturation,
                hue,
            } => {
                for value in &mut rgb {
                    *value = (*value + brightness).clamp(0.0, 1.0);
                }
                let factor = 1.0 + contrast;
                for value in &mut rgb {
                    *value = ((*value - 0.5) * factor + 0.5).clamp(0.0, 1.0);
                }
                let luminance = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
                for value in &mut rgb {
                    *value = (luminance + (*value - luminance) * saturation).clamp(0.0, 1.0);
                }
                if hue.abs() > 0.001 {
                    let (h, s, l) = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
                    let (r, g, b) = hsl_to_rgb((h + hue).rem_euclid(360.0), s, l);
                    rgb = [r, g, b];
                }
            }
            EffectKind::Monochrome { amount } => {
                let amount = amount.clamp(0.0, 1.0);
                let luminance = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
                for value in &mut rgb {
                    *value += (luminance - *value) * amount;
                }
            }
            EffectKind::Invert { amount } => {
                let amount = amount.clamp(0.0, 1.0);
                for value in &mut rgb {
                    *value += (1.0 - *value) * amount;
                }
            }
            EffectKind::ForegroundFill { .. }
            | EffectKind::PartialColor { .. }
            | EffectKind::DropShadow { .. } => {}
        }
    }
    color.r = (rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8;
    color.g = (rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8;
    color.b = (rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8;
    color
}

fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if max == g {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s <= f32::EPSILON {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let h = h / 360.0;
    (
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0),
    )
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 1.0 / 2.0 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Effect, RectShape, Transform};

    #[test]
    fn color_effects_change_shape_colors() {
        let mut element = Element::Rect(RectShape {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            radius: 0.0,
            paint: Paint::filled(Rgba::new(200, 100, 50, 255)),
            transform: Transform::default(),
        });
        let effects = vec![Effect::monochrome()];
        apply_color_effects(&mut element, &effects);
        let Element::Rect(rect) = element else {
            panic!("rect");
        };
        let fill = rect.paint.fill.unwrap();
        assert!(fill.r == fill.g && fill.g == fill.b);
    }

    #[test]
    fn drop_shadow_specs_are_reported() {
        let effects = vec![Effect::drop_shadow()];
        let specs = shadow_specs(&effects);
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].0, Rgba::new(0, 0, 0, 255));
    }
}
