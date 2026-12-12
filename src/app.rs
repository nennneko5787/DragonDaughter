use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;
use egui::{
    Align2, Color32, CursorIcon, FontId, Frame, Key, PointerButton, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2, pos2, vec2,
};

use crate::filedialog::{self, FileAction, FileDialog};
use crate::model::{
    BlendMode, Bounds, Document, Effect, EffectKind, Element, EllipseShape, GroupShape, MaskKind,
    Mat2D, Object, Paint, PartialColorMask, PathCommand, PathShape, RectShape, Rgba, ShapeKind,
    StarShape, StrokeStyle, SvgData, TextAlign, TextShape, Transform, bounds_of_commands,
    flatten_path,
};
use crate::platform;
use crate::text::TextEngine;

const ACCENT: Color32 = Color32::from_rgb(0x5B, 0x9B, 0xD5);
const ACCENT_SOFT: Color32 = Color32::from_rgb(0x2F, 0x5D, 0x86);
const CANVAS_BG: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
const PANEL_BG: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x2B);
const PANEL_BG_ALT: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const PANEL_HOVER: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3A);
const BORDER: Color32 = Color32::from_rgb(0x3C, 0x3C, 0x3C);
const TEXT_COLOR: Color32 = Color32::from_rgb(0xD6, 0xD6, 0xD6);
const TEXT_DIM: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x8E);
const GUIDE_COLOR: Color32 = Color32::from_rgb(0xE0, 0x5A, 0x9B);
const OK_GREEN: Color32 = Color32::from_rgb(0x8F, 0xD6, 0x9A);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Select,
    Shape,
    Text,
    Hand,
    Zoom,
}

impl Tool {
    const ALL: [Tool; 5] = [
        Tool::Select,
        Tool::Shape,
        Tool::Text,
        Tool::Hand,
        Tool::Zoom,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Select => "選択ツール",
            Self::Shape => "図形ツール",
            Self::Text => "テキストツール",
            Self::Hand => "ハンドツール",
            Self::Zoom => "ズームツール",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            Self::Select => "選択",
            Self::Shape => "図形",
            Self::Text => "テキスト",
            Self::Hand => "ハンド",
            Self::Zoom => "ズーム",
        }
    }

    fn shortcut(self) -> &'static str {
        match self {
            Self::Select => "V",
            Self::Shape => "M",
            Self::Text => "T",
            Self::Hand => "H",
            Self::Zoom => "Z",
        }
    }

    fn is_shape(self) -> bool {
        self == Self::Shape
    }

    fn icon(self) -> Icon {
        match self {
            Self::Select => Icon::Select,
            Self::Shape => Icon::Shape,
            Self::Text => Icon::Text,
            Self::Hand => Icon::Hand,
            Self::Zoom => Icon::Zoom,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BooleanOp {
    Union,
    Intersect,
    Difference,
    Exclude,
}

impl BooleanOp {
    fn label(self) -> &'static str {
        match self {
            Self::Union => "合体",
            Self::Intersect => "交差",
            Self::Difference => "前面で切り抜き",
            Self::Exclude => "除外",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StudioTab {
    Objects,
    Properties,
}

#[derive(Clone, Copy)]
struct DrawState {
    start: Pos2,
    current: Pos2,
}

#[derive(Clone, Copy)]
struct Guide {
    vertical: bool,
    /// Document-space coordinate.
    position: f32,
}

#[derive(Clone)]
struct MaskInfo {
    path: Vec<usize>,
    effect_index: usize,
    object_bounds: Bounds,
    object_world: Mat2D,
    mask: PartialColorMask,
    mask_bounds: Bounds,
    world: Mat2D,
}

#[derive(Clone)]
struct MaskDragState {
    mode: MaskDragMode,
    path: Vec<usize>,
    effect_index: usize,
    object_bounds: Bounds,
    object_world: Mat2D,
    mask_bounds: Bounds,
    original: PartialColorMask,
    start_local: Pos2,
}

#[derive(Clone, Copy)]
enum MaskDragMode {
    Move,
    Resize(Handle),
    Rotate { start_angle: f32 },
}

pub struct EditorApp {
    doc: Document,
    selected: Option<usize>,
    engine: TextEngine,
    families: Vec<String>,
    default_family: String,
    texture: Option<egui::TextureHandle>,
    texture_scale: f32,
    texture_dirty: bool,
    checker: Option<egui::TextureHandle>,
    zoom: f32,
    pan: Vec2,
    fit_pending: bool,
    drag: Option<DragState>,
    undo_stack: Vec<Document>,
    redo_stack: Vec<Document>,
    previous_doc: Document,
    pointer_gesture_changed: bool,
    last_pointer_down: bool,
    last_canvas_pointer: Option<Pos2>,
    canvas_pointer_active: bool,
    last_change_time: f64,
    last_focus: Option<egui::Id>,
    skip_undo_record: bool,
    export_scale: u32,
    status: String,
    status_shown: String,
    status_time: f64,
    project_path: Option<PathBuf>,
    file_dialog: Option<FileDialog>,
    last_dir: PathBuf,
    show_shortcuts: bool,
    show_about: bool,
    show_fonts: bool,
    show_mobile_menu: bool,
    tool: Tool,
    studio_tab: StudioTab,
    show_studio: bool,
    tool_paint: Paint,
    shape_kind: ShapeKind,
    tool_rect_radius: f32,
    tool_star_points: u32,
    tool_star_inner: f32,
    tool_text_size: f32,
    draw_preview: Option<DrawState>,
    empty_pan: bool,
    guides: Vec<Guide>,
    show_rulers: bool,
    snap_enabled: bool,
    dirty: bool,
    cursor_doc: Option<Pos2>,
    autosave_enabled: bool,
    autosave_path: PathBuf,
    last_autosave: f64,
    pending_ungroup: bool,
    extra_selected: Vec<usize>,
    selected_child: Option<Vec<usize>>,
    expanded: HashSet<Vec<usize>>,
    dragging_object: Option<Vec<usize>>,
    mask_edit: Option<(Vec<usize>, usize)>,
    mask_drag: Option<MaskDragState>,
}

#[derive(Clone)]
struct ObjectRow {
    path: Vec<usize>,
    depth: usize,
    name: String,
    visible: bool,
    locked: bool,
    kind: &'static str,
    color: Rgba,
    is_group: bool,
    expanded: bool,
}

fn collect_object_rows(
    objects: &[Object],
    prefix: &[usize],
    depth: usize,
    expanded: &HashSet<Vec<usize>>,
    out: &mut Vec<ObjectRow>,
) {
    for (index, object) in objects.iter().enumerate().rev() {
        let mut path = prefix.to_vec();
        path.push(index);
        let is_group = matches!(object.element, Element::Group(_));
        let color = match &object.element {
            Element::Rect(shape) => shape.paint.fill.unwrap_or(Rgba::new(120, 120, 120, 255)),
            Element::Ellipse(shape) => shape.paint.fill.unwrap_or(Rgba::new(120, 120, 120, 255)),
            Element::Star(shape) => shape.paint.fill.unwrap_or(Rgba::new(120, 120, 120, 255)),
            Element::Text(text) => text.color,
            Element::Path(path) => path.paint.fill.unwrap_or(Rgba::new(120, 120, 120, 255)),
            Element::Image(_) => Rgba::new(90, 130, 170, 255),
            Element::Svg(_) => Rgba::new(150, 110, 190, 255),
            Element::Group(_) => Rgba::new(150, 150, 150, 255),
        };
        let is_expanded = is_group && expanded.contains(&path);
        out.push(ObjectRow {
            path: path.clone(),
            depth,
            name: object.name.clone(),
            visible: object.visible,
            locked: object.locked,
            kind: object.element.kind_label(),
            color,
            is_group,
            expanded: is_expanded,
        });
        if is_expanded && let Element::Group(group) = &object.element {
            collect_object_rows(&group.children, &path, depth + 1, expanded, out);
        }
    }
}

fn collect_svg_sources(objects: &[Object], out: &mut Vec<(String, Arc<SvgData>)>) {
    for object in objects {
        match &object.element {
            Element::Svg(svg) => out.push((object.name.clone(), svg.data.clone())),
            Element::Group(group) => collect_svg_sources(&group.children, out),
            _ => {}
        }
    }
}

#[derive(Clone)]
struct DragState {
    mode: DragMode,
    start_doc: Pos2,
    original: Element,
    bounds: Bounds,
    others: Vec<(usize, Element)>,
}

#[derive(Clone, Copy)]
enum DragMode {
    Move,
    Resize(Handle),
    Rotate { start_angle: f32 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Handle {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}

impl Handle {
    const ALL: [Handle; 8] = [
        Handle::NorthWest,
        Handle::North,
        Handle::NorthEast,
        Handle::East,
        Handle::SouthEast,
        Handle::South,
        Handle::SouthWest,
        Handle::West,
    ];

    fn local_point(self, bounds: Bounds) -> Pos2 {
        let center = bounds.center();
        match self {
            Self::North => pos2(center.x, bounds.y),
            Self::NorthEast => pos2(bounds.right(), bounds.y),
            Self::East => pos2(bounds.right(), center.y),
            Self::SouthEast => pos2(bounds.right(), bounds.bottom()),
            Self::South => pos2(center.x, bounds.bottom()),
            Self::SouthWest => pos2(bounds.x, bounds.bottom()),
            Self::West => pos2(bounds.x, center.y),
            Self::NorthWest => pos2(bounds.x, bounds.y),
        }
    }

    fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::NorthEast => Self::SouthWest,
            Self::East => Self::West,
            Self::SouthEast => Self::NorthWest,
            Self::South => Self::North,
            Self::SouthWest => Self::NorthEast,
            Self::West => Self::East,
            Self::NorthWest => Self::SouthEast,
        }
    }

    fn cursor(self) -> CursorIcon {
        match self {
            Self::North | Self::South => CursorIcon::ResizeVertical,
            Self::East | Self::West => CursorIcon::ResizeHorizontal,
            Self::NorthWest | Self::SouthEast => CursorIcon::ResizeNwSe,
            Self::NorthEast | Self::SouthWest => CursorIcon::ResizeNeSw,
        }
    }
}

#[derive(Clone, Copy)]
struct View {
    art_rect: Rect,
    zoom: f32,
}

impl View {
    fn to_screen(self, p: Pos2) -> Pos2 {
        self.art_rect.min + p.to_vec2() * self.zoom
    }

    fn to_doc(self, p: Pos2) -> Pos2 {
        pos2(
            (p.x - self.art_rect.min.x) / self.zoom,
            (p.y - self.art_rect.min.y) / self.zoom,
        )
    }

    fn point_to_screen(self, matrix: Mat2D, local: Pos2) -> Pos2 {
        self.to_screen(matrix.point(local))
    }
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_japanese_font(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        cc.egui_ctx.all_styles_mut(|style| {
            style.visuals = egui::Visuals::dark();
            style.visuals.panel_fill = PANEL_BG;
            style.visuals.window_fill = PANEL_BG;
            style.visuals.faint_bg_color = PANEL_BG_ALT;
            style.visuals.extreme_bg_color = Color32::from_gray(0x1E);
            style.visuals.selection.bg_fill = ACCENT_SOFT;
            style.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
            style.visuals.hyperlink_color = ACCENT;
            style.visuals.window_corner_radius = egui::CornerRadius::same(4);
            style.visuals.menu_corner_radius = egui::CornerRadius::same(2);
            style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(2);
            style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(2);
            style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(2);
            style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(2);
            style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
            style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_gray(0x60));
            style.visuals.widgets.hovered.weak_bg_fill = PANEL_HOVER;
            style.visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
            style.spacing.item_spacing = vec2(6.0, 4.0);
            style.spacing.button_padding = vec2(6.0, 3.0);
            style.spacing.interact_size = vec2(28.0, 20.0);
            style.spacing.slider_width = 110.0;
            style
                .text_styles
                .insert(egui::TextStyle::Body, FontId::proportional(12.0));
            style
                .text_styles
                .insert(egui::TextStyle::Button, FontId::proportional(11.5));
            style
                .text_styles
                .insert(egui::TextStyle::Small, FontId::proportional(10.0));
            style
                .text_styles
                .insert(egui::TextStyle::Heading, FontId::proportional(14.0));
            if platform::is_mobile() {
                style.spacing.item_spacing = vec2(8.0, 6.0);
                style.spacing.button_padding = vec2(10.0, 7.0);
                style.spacing.interact_size = vec2(40.0, 32.0);
                style.spacing.slider_width = 150.0;
                style
                    .text_styles
                    .insert(egui::TextStyle::Body, FontId::proportional(18.0));
                style
                    .text_styles
                    .insert(egui::TextStyle::Button, FontId::proportional(17.0));
                style
                    .text_styles
                    .insert(egui::TextStyle::Small, FontId::proportional(15.0));
                style
                    .text_styles
                    .insert(egui::TextStyle::Heading, FontId::proportional(22.0));
            }
        });

        let engine = TextEngine::new();
        let families = engine.families();
        let default_family = pick_default_family(&families);
        let doc = initial_document();

        Self::base(engine, families, default_family, doc)
    }

    fn base(
        engine: TextEngine,
        families: Vec<String>,
        default_family: String,
        doc: Document,
    ) -> Self {
        let last_dir = platform::ensure_documents_dir();
        let autosave_path = platform::autosave_path();
        let status = if autosave_path.is_file() {
            "自動保存が見つかりました（ファイル > 自動保存から復元）".to_owned()
        } else {
            "図形やテキストを追加して、ロゴを作りましょう。".to_owned()
        };
        Self {
            previous_doc: doc.clone(),
            doc,
            selected: None,
            engine,
            families,
            default_family,
            texture: None,
            texture_scale: 0.0,
            texture_dirty: true,
            checker: None,
            zoom: 0.5,
            pan: Vec2::ZERO,
            fit_pending: true,
            drag: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            pointer_gesture_changed: false,
            last_pointer_down: false,
            last_canvas_pointer: None,
            canvas_pointer_active: false,
            last_change_time: -10.0,
            last_focus: None,
            skip_undo_record: false,
            export_scale: 2,
            status,
            status_shown: String::new(),
            status_time: 0.0,
            project_path: None,
            file_dialog: None,
            last_dir,
            show_shortcuts: false,
            show_about: false,
            show_fonts: false,
            show_mobile_menu: false,
            tool: Tool::Select,
            studio_tab: StudioTab::Objects,
            show_studio: !platform::is_mobile(),
            tool_paint: Paint::filled(Rgba::new(110, 168, 254, 255)),
            shape_kind: ShapeKind::Rect,
            tool_rect_radius: 24.0,
            tool_star_points: 5,
            tool_star_inner: 0.45,
            tool_text_size: 96.0,
            draw_preview: None,
            empty_pan: false,
            guides: Vec::new(),
            show_rulers: !platform::is_mobile(),
            snap_enabled: true,
            dirty: false,
            cursor_doc: None,
            autosave_enabled: true,
            autosave_path,
            last_autosave: 0.0,
            pending_ungroup: false,
            extra_selected: Vec::new(),
            selected_child: None,
            expanded: HashSet::new(),
            dragging_object: None,
            mask_edit: None,
            mask_drag: None,
        }
    }

    fn undo(&mut self) {
        if let Some(previous) = self.undo_stack.pop() {
            self.redo_stack
                .push(std::mem::replace(&mut self.doc, previous));
            self.selected = self
                .selected
                .filter(|index| *index < self.doc.objects.len());
            self.selected_child = None;
            self.expanded.clear();
            self.texture_dirty = true;
            self.skip_undo_record = true;
            self.previous_doc = self.doc.clone();
            self.dirty = true;
            self.status = "元に戻しました".to_owned();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(std::mem::replace(&mut self.doc, next));
            self.selected = self
                .selected
                .filter(|index| *index < self.doc.objects.len());
            self.selected_child = None;
            self.expanded.clear();
            self.texture_dirty = true;
            self.skip_undo_record = true;
            self.previous_doc = self.doc.clone();
            self.dirty = true;
            self.status = "やり直しました".to_owned();
        }
    }

    fn reset_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.previous_doc = self.doc.clone();
        self.skip_undo_record = true;
        self.pointer_gesture_changed = false;
    }

    fn finalize_undo(&mut self, ctx: &egui::Context) {
        let pointer_down = ctx.input(|input| input.pointer.any_down());
        let focus = ctx.memory(|memory| memory.focused());
        let was_pointer_down = self.last_pointer_down;

        if self.skip_undo_record {
            self.skip_undo_record = false;
            self.previous_doc = self.doc.clone();
            self.pointer_gesture_changed = false;
            self.last_pointer_down = pointer_down;
            self.last_focus = focus;
            return;
        }

        if self.doc == self.previous_doc {
            if !pointer_down {
                self.pointer_gesture_changed = false;
            }
            self.last_pointer_down = pointer_down;
            self.last_focus = focus;
            return;
        }

        let now = ctx.input(|input| input.time);
        let continuing_by_pointer = pointer_down && self.pointer_gesture_changed;
        let continuing_after_release =
            !pointer_down && was_pointer_down && self.pointer_gesture_changed;
        let continuing_by_text =
            focus.is_some() && focus == self.last_focus && now - self.last_change_time < 1.5;

        if continuing_by_pointer || continuing_after_release || continuing_by_text {
            self.previous_doc = self.doc.clone();
        } else {
            let previous = std::mem::replace(&mut self.previous_doc, self.doc.clone());
            self.undo_stack.push(previous);
            if self.undo_stack.len() > 100 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }

        self.pointer_gesture_changed = pointer_down;
        self.last_change_time = now;
        self.last_pointer_down = pointer_down;
        self.last_focus = focus;
        self.dirty = true;
    }

    fn new_element(&self, tool: Tool, bounds: Bounds) -> Element {
        match tool {
            Tool::Shape => match self.shape_kind {
                ShapeKind::Rect => Element::Rect(RectShape {
                    x: bounds.x,
                    y: bounds.y,
                    w: bounds.w,
                    h: bounds.h,
                    radius: self.tool_rect_radius,
                    paint: self.tool_paint.clone(),
                    transform: Transform::default(),
                }),
                ShapeKind::Ellipse => Element::Ellipse(EllipseShape {
                    x: bounds.x,
                    y: bounds.y,
                    w: bounds.w,
                    h: bounds.h,
                    paint: self.tool_paint.clone(),
                    transform: Transform::default(),
                }),
                ShapeKind::Star => Element::Star(StarShape {
                    x: bounds.x,
                    y: bounds.y,
                    w: bounds.w,
                    h: bounds.h,
                    points: self.tool_star_points,
                    inner_ratio: self.tool_star_inner,
                    paint: self.tool_paint.clone(),
                    transform: Transform::default(),
                }),
            },
            Tool::Text => Element::Text(TextShape {
                x: bounds.x,
                y: bounds.y,
                content: "テキスト".to_owned(),
                family: self.default_family.clone(),
                size: self.tool_text_size,
                bold: false,
                align: TextAlign::Left,
                color: self.tool_paint.fill.unwrap_or(Rgba::WHITE),
                wrap_width: None,
                transform: Transform::default(),
            }),
            Tool::Select | Tool::Hand | Tool::Zoom => Element::Rect(RectShape {
                x: bounds.x,
                y: bounds.y,
                w: bounds.w,
                h: bounds.h,
                radius: 0.0,
                paint: Paint::filled(Rgba::WHITE),
                transform: Transform::default(),
            }),
        }
    }

    fn add_element(&mut self, tool: Tool) {
        let label = tool.short_label();
        let count = self
            .doc
            .objects
            .iter()
            .filter(|object| {
                if tool == Tool::Shape {
                    object.element.shape_kind().is_some()
                } else {
                    object.element.kind_label() == label
                }
            })
            .count();
        let name = format!("{} {}", label, count + 1);

        let cx = self.doc.width / 2.0;
        let cy = self.doc.height / 2.0;
        let bounds = match tool {
            Tool::Shape => match self.shape_kind {
                ShapeKind::Rect => Bounds::new(cx - 180.0, cy - 120.0, 360.0, 240.0),
                ShapeKind::Ellipse => Bounds::new(cx - 150.0, cy - 150.0, 300.0, 300.0),
                ShapeKind::Star => Bounds::new(cx - 160.0, cy - 160.0, 320.0, 320.0),
            },
            Tool::Text => Bounds::new(
                cx - 150.0,
                cy - self.tool_text_size / 2.0,
                300.0,
                self.tool_text_size,
            ),
            Tool::Select | Tool::Hand | Tool::Zoom => return,
        };
        let element = self.new_element(tool, bounds);

        self.doc.objects.push(Object {
            name: name.clone(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element,
        });
        self.selected = Some(self.doc.objects.len() - 1);
        self.selected_child = None;
        self.extra_selected.clear();
        self.texture_dirty = true;
        self.status = format!("{name} を追加しました");
    }

    fn delete_selected(&mut self) {
        if let Some(child) = self.selected_child.clone() {
            let Some(top) = self.selected else {
                return;
            };
            let mut parent = vec![top];
            parent.extend_from_slice(&child[..child.len().saturating_sub(1)]);
            let index = *child.last().unwrap();
            let removed = self
                .doc
                .objects_at_mut(&parent)
                .and_then(|objects| objects.get(index).map(|object| object.name.clone()));
            if let Some(name) = removed {
                if let Some(objects) = self.doc.objects_at_mut(&parent) {
                    objects.remove(index);
                }
                self.remap_expanded_remove(&parent, index, 1);
                self.selected_child = None;
                self.texture_dirty = true;
                self.status = format!("{name} を削除しました");
            }
            return;
        }

        let mut indices = self.selection_indices();
        if indices.is_empty() {
            return;
        }
        indices.sort_unstable();
        let count = indices.len();
        let name = self.doc.objects[indices[0]].name.clone();
        for index in indices.iter().rev() {
            self.doc.objects.remove(*index);
            self.remap_expanded_remove(&[], *index, 1);
        }
        self.selected = None;
        self.selected_child = None;
        self.extra_selected.clear();
        self.texture_dirty = true;
        self.status = if count == 1 {
            format!("{name} を削除しました")
        } else {
            format!("{count} 個のオブジェクトを削除しました")
        };
    }

    fn duplicate_selected(&mut self) {
        if let Some(child) = self.selected_child.clone() {
            let Some(top) = self.selected else {
                return;
            };
            let mut full = vec![top];
            full.extend_from_slice(&child);
            let Some(mut copy) = self.doc.object(&full).cloned() else {
                return;
            };
            copy.name = format!("{} コピー", copy.name);
            copy.element.translate(24.0, 24.0);
            let mut parent = vec![top];
            parent.extend_from_slice(&child[..child.len().saturating_sub(1)]);
            let index = *child.last().unwrap();
            let mut insert_at = index + 1;
            if let Some(objects) = self.doc.objects_at_mut(&parent) {
                insert_at = insert_at.min(objects.len());
                objects.insert(insert_at, copy);
            }
            self.remap_expanded_insert(&parent, insert_at, 1);
            let mut next_child = child;
            if let Some(last) = next_child.last_mut() {
                *last += 1;
            }
            self.selected_child = Some(next_child);
            self.extra_selected.clear();
            self.texture_dirty = true;
            self.status = "子オブジェクトを複製しました".to_owned();
            return;
        }

        let mut indices = self.selection_indices();
        if indices.is_empty() {
            return;
        }
        indices.sort_unstable();
        let mut new_indices = Vec::new();
        for index in indices {
            let Some(original) = self.doc.objects.get(index) else {
                continue;
            };
            let mut object = original.clone();
            object.name = format!("{} コピー", object.name);
            object.element.translate(24.0, 24.0);
            self.doc.objects.push(object);
            new_indices.push(self.doc.objects.len() - 1);
        }
        self.selected = new_indices.last().copied();
        self.selected_child = None;
        self.extra_selected = new_indices
            .iter()
            .take(new_indices.len().saturating_sub(1))
            .copied()
            .collect();
        self.texture_dirty = true;
        self.status = if new_indices.len() == 1 {
            "オブジェクトを複製しました".to_owned()
        } else {
            format!("{} 個のオブジェクトを複製しました", new_indices.len())
        };
    }

    fn move_object(&mut self, delta: i32) {
        if let Some(child) = self.selected_child.clone() {
            let Some(top) = self.selected else {
                return;
            };
            let mut parent = vec![top];
            parent.extend_from_slice(&child[..child.len() - 1]);
            let index = *child.last().unwrap();
            let Some(objects) = self.doc.objects_at_mut(&parent) else {
                return;
            };
            let target = index as i32 + delta;
            if target < 0 || target >= objects.len() as i32 {
                return;
            }
            let target = target as usize;
            objects.swap(index, target);
            self.swap_expanded(&parent, index, target);
            let mut next = child;
            if let Some(last) = next.last_mut() {
                *last = target;
            }
            self.selected_child = Some(next);
            self.texture_dirty = true;
            return;
        }

        let Some(index) = self.selected else {
            return;
        };
        let target = index as i32 + delta;
        if target < 0 || target >= self.doc.objects.len() as i32 {
            return;
        }
        let target = target as usize;
        self.doc.objects.swap(index, target);
        self.swap_expanded(&[], index, target);
        self.selected = Some(target);
        self.extra_selected.clear();
        self.texture_dirty = true;
    }

    fn new_document(&mut self) {
        self.remove_autosave();
        let mut doc = Document::blank();
        doc.width = self.doc.width;
        doc.height = self.doc.height;
        self.doc = doc;
        self.selected = None;
        self.selected_child = None;
        self.extra_selected.clear();
        self.expanded.clear();
        self.drag = None;
        self.draw_preview = None;
        self.fit_pending = true;
        self.texture_dirty = true;
        self.project_path = None;
        self.dirty = true;
        self.status = "新しいドキュメントを作成しました".to_owned();
    }

    fn zoom_by(&mut self, factor: f32) {
        let old = self.zoom;
        self.zoom = (old * factor).clamp(0.05, 32.0);
        self.pan *= self.zoom / old;
        self.texture_dirty = true;
    }

    fn export_base_name(&self) -> String {
        self.project_path
            .as_deref()
            .and_then(Path::file_stem)
            .map(|stem| stem.to_string_lossy().into_owned())
            .filter(|stem| !stem.is_empty())
            .unwrap_or_else(|| "logo".to_owned())
    }

    fn export_png(&mut self) {
        let name = format!("{}.png", self.export_base_name());
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            match crate::render::encode_png(&self.doc, self.export_scale as f32, &mut self.engine) {
                Ok(bytes) => match crate::picker::save(crate::picker::SaveKind::Png, &name, &bytes)
                {
                    Ok(()) => self.status = "PNG の保存先を選択してください".to_owned(),
                    Err(error) => self.status = error,
                },
                Err(error) => self.status = error,
            }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let scale = self.export_scale as f32;
            let width = (self.doc.width * scale).round() as u32;
            let height = (self.doc.height * scale).round() as u32;
            let result = crate::render::encode_png(&self.doc, scale, &mut self.engine)
                .and_then(|bytes| write_export(&name, &bytes));
            match result {
                Ok(path) => {
                    self.status = format!(
                        "PNG を書き出しました: {} ({}×{})",
                        path.display(),
                        width,
                        height
                    );
                }
                Err(error) => self.status = error,
            }
        }
    }

    fn export_svg(&mut self) {
        let name = format!("{}.svg", self.export_base_name());
        let svg = crate::svg::to_svg(&self.doc, &mut self.engine);
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            match crate::picker::save(crate::picker::SaveKind::Svg, &name, svg.as_bytes()) {
                Ok(()) => self.status = "SVG の保存先を選択してください".to_owned(),
                Err(error) => self.status = error,
            }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        match write_export(&name, svg.as_bytes()) {
            Ok(path) => {
                self.status = format!("SVG を書き出しました: {}", path.display());
            }
            Err(error) => self.status = error,
        }
    }

    fn selection_indices(&self) -> Vec<usize> {
        let mut result = Vec::new();
        if let Some(index) = self.selected
            && index < self.doc.objects.len()
        {
            result.push(index);
        }
        for &index in &self.extra_selected {
            if index < self.doc.objects.len()
                && Some(index) != self.selected
                && !result.contains(&index)
            {
                result.push(index);
            }
        }
        result
    }

    fn is_selected(&self, index: usize) -> bool {
        self.selected == Some(index) || self.extra_selected.contains(&index)
    }

    fn select_row(&mut self, path: &[usize], command: bool, shift: bool) {
        if path.is_empty() {
            return;
        }
        if path.len() > 1 {
            self.selected = Some(path[0]);
            self.selected_child = Some(path[1..].to_vec());
            self.extra_selected.clear();
            return;
        }

        let index = path[0];
        if command {
            if self.selected.is_none() {
                self.selected = Some(index);
                self.selected_child = None;
            } else if self.selected == Some(index) {
                if let Some(next) = self.extra_selected.pop() {
                    self.selected = Some(next);
                    self.selected_child = None;
                } else {
                    self.selected = None;
                    self.selected_child = None;
                }
            } else if self.extra_selected.contains(&index) {
                self.extra_selected.retain(|i| *i != index);
            } else {
                self.extra_selected.push(index);
                self.selected_child = None;
            }
        } else if shift {
            if let Some(primary) = self.selected {
                let low = primary.min(index);
                let high = primary.max(index);
                self.extra_selected = (low..=high).filter(|i| *i != primary).collect();
            } else {
                self.selected = Some(index);
            }
            self.selected_child = None;
        } else {
            self.selected = Some(index);
            self.selected_child = None;
            self.extra_selected.clear();
        }
    }

    fn ensure_row_selected(&mut self, path: &[usize]) {
        if path.is_empty() {
            return;
        }
        if path.len() > 1 {
            if self.selected != Some(path[0]) || self.selected_child.as_deref() != Some(&path[1..])
            {
                self.select_row(path, false, false);
            }
            return;
        }
        let index = path[0];
        if self.selected == Some(index) && self.selected_child.is_none() {
            return;
        }
        if self.extra_selected.contains(&index) {
            if let Some(primary) = self.selected.take()
                && primary != index
            {
                self.extra_selected.push(primary);
            }
            self.extra_selected.retain(|selected| *selected != index);
            self.selected = Some(index);
            self.selected_child = None;
            return;
        }
        self.select_row(path, false, false);
    }

    fn can_reorder_object(&self, source: &[usize], target: &[usize]) -> bool {
        if source.is_empty() || target.is_empty() {
            return false;
        }
        source[..source.len() - 1] == target[..target.len() - 1] && source.last() != target.last()
    }

    /// Reorder siblings by dragging `source` onto `target`.
    /// `before_visual` means the row is dropped above the target row (closer to the front).
    fn reorder_object(&mut self, source: &[usize], target: &[usize], before_visual: bool) -> bool {
        if !self.can_reorder_object(source, target) {
            return false;
        }
        let parent = source[..source.len() - 1].to_vec();
        let map = {
            let Some(objects) = self.doc.objects_at_mut(&parent) else {
                return false;
            };
            let count = objects.len();
            let source_index = *source.last().unwrap();
            let target_index = *target.last().unwrap();
            if source_index >= count || target_index >= count {
                return false;
            }

            let mut display: Vec<usize> = (0..count).rev().collect();
            display.retain(|index| *index != source_index);
            let Some(position) = display.iter().position(|index| *index == target_index) else {
                return false;
            };
            let insert_at = if before_visual {
                position
            } else {
                position + 1
            };
            display.insert(insert_at, source_index);
            let order: Vec<usize> = display.iter().rev().copied().collect();
            if order.iter().enumerate().all(|(new, old)| new == *old) {
                return false;
            }

            let mut mapping = vec![0usize; count];
            for (new_index, old_index) in order.iter().enumerate() {
                mapping[*old_index] = new_index;
            }
            let mut slots: Vec<Option<Object>> =
                std::mem::take(objects).into_iter().map(Some).collect();
            for old_index in &order {
                objects.push(slots[*old_index].take().expect("object slot"));
            }
            mapping
        };

        let mut next_expanded = HashSet::new();
        for mut path in self.expanded.drain() {
            if path.len() > parent.len() && path.starts_with(&parent) {
                let old = path[parent.len()];
                if let Some(new) = map.get(old) {
                    path[parent.len()] = *new;
                }
            }
            next_expanded.insert(path);
        }
        self.expanded = next_expanded;

        if let Some(mut full) = self.selected_path()
            && full.len() > parent.len()
            && full.starts_with(&parent)
            && let Some(new) = map.get(full[parent.len()]).copied()
        {
            full[parent.len()] = new;
            self.selected = full.first().copied();
            self.selected_child = if full.len() > 1 {
                Some(full[1..].to_vec())
            } else {
                None
            };
        }
        if parent.is_empty() {
            for extra in &mut self.extra_selected {
                if let Some(new) = map.get(*extra) {
                    *extra = *new;
                }
            }
        }

        self.texture_dirty = true;
        self.status = "オブジェクトの順序を変更しました".to_owned();
        true
    }

    /// Re-index expanded tree paths after `count` objects were removed at `position`.
    fn remap_expanded_remove(&mut self, parent: &[usize], position: usize, count: usize) {
        let mut next = HashSet::new();
        for mut path in self.expanded.drain() {
            if path.len() > parent.len() && path.starts_with(parent) {
                let index = path[parent.len()];
                if index >= position {
                    if index < position + count {
                        continue;
                    }
                    path[parent.len()] = index - count;
                }
            }
            next.insert(path);
        }
        self.expanded = next;
    }

    /// Re-index expanded tree paths after `count` objects were inserted at `position`.
    fn remap_expanded_insert(&mut self, parent: &[usize], position: usize, count: usize) {
        if count == 0 {
            return;
        }
        let mut next = HashSet::new();
        for mut path in self.expanded.drain() {
            if path.len() > parent.len() && path.starts_with(parent) {
                let index = path[parent.len()];
                if index >= position {
                    path[parent.len()] = index + count;
                }
            }
            next.insert(path);
        }
        self.expanded = next;
    }

    fn swap_expanded(&mut self, parent: &[usize], a: usize, b: usize) {
        let mut next = HashSet::new();
        for mut path in self.expanded.drain() {
            if path.len() > parent.len() && path.starts_with(parent) {
                let index = path[parent.len()];
                if index == a {
                    path[parent.len()] = b;
                } else if index == b {
                    path[parent.len()] = a;
                }
            }
            next.insert(path);
        }
        self.expanded = next;
    }

    fn selected_path(&self) -> Option<Vec<usize>> {
        let primary = self.selected?;
        let mut path = vec![primary];
        if let Some(child) = &self.selected_child {
            path.extend(child.iter().copied());
        }
        Some(path)
    }

    fn selected_object(&self) -> Option<&Object> {
        self.doc.object(&self.selected_path()?)
    }

    fn selected_object_mut(&mut self) -> Option<&mut Object> {
        let path = self.selected_path()?;
        self.doc.object_mut(&path)
    }

    fn group_selected(&mut self) {
        if self.selected_child.is_some() {
            self.status = "グループ化は最上位のオブジェクトで行えます".to_owned();
            return;
        }
        let mut indices = self.selection_indices();
        if indices.len() < 2 {
            self.status = "グループ化するには2つ以上のオブジェクトを選択してください".to_owned();
            return;
        }
        indices.sort_unstable();
        let insert_at = indices
            .last()
            .copied()
            .unwrap_or_default()
            .saturating_add(1)
            .saturating_sub(indices.len());
        let children: Vec<Object> = indices
            .iter()
            .map(|index| self.doc.objects[*index].clone())
            .collect();
        for index in indices.iter().rev() {
            self.doc.objects.remove(*index);
            self.remap_expanded_remove(&[], *index, 1);
        }

        let group_count = self
            .doc
            .objects
            .iter()
            .filter(|object| object.element.kind_label() == "グループ")
            .count();
        let name = format!("グループ {}", group_count + 1);
        let insert_at = insert_at.min(self.doc.objects.len());
        self.doc.objects.insert(
            insert_at,
            Object {
                name: name.clone(),
                visible: true,
                locked: false,
                opacity: 1.0,
                effects: Vec::new(),
                element: Element::Group(GroupShape {
                    children,
                    transform: Transform::default(),
                }),
            },
        );
        self.remap_expanded_insert(&[], insert_at, 1);
        let selected = insert_at.min(self.doc.objects.len() - 1);
        self.selected = Some(selected);
        self.selected_child = None;
        self.extra_selected.clear();
        self.expanded.insert(vec![selected]);
        self.texture_dirty = true;
        self.status = format!("{name} を作成しました");
    }

    fn ungroup_selected(&mut self) {
        let Some(path) = self.selected_path() else {
            return;
        };
        let Some(object) = self.doc.object(&path) else {
            return;
        };
        let Element::Group(group) = &object.element else {
            self.status = "グループが選択されていません".to_owned();
            return;
        };

        let group_transform = group.transform;
        let group_bounds = object.element.bounds(&mut self.engine);
        let group_matrix = group_transform.matrix(group_bounds.center());
        let mut children = group.children.clone();
        let count = children.len();

        if !group_transform.is_identity() {
            for child in &mut children {
                let bounds = child.bounds(&mut self.engine);
                let center = bounds.center();
                let new_center = group_matrix.point(center);
                child.translate(new_center.x - center.x, new_center.y - center.y);
                let transform = child.element.transform_mut();
                transform.rotation = ((transform.rotation + group_transform.rotation + 180.0)
                    .rem_euclid(360.0))
                    - 180.0;
                transform.skew_x += group_transform.skew_x;
                transform.skew_y += group_transform.skew_y;
                transform.flip_x ^= group_transform.flip_x;
                transform.flip_y ^= group_transform.flip_y;
            }
        }

        let (parent_path, last) = path.split_at(path.len() - 1);
        let index = last[0];
        let Some(objects) = self.doc.objects_at_mut(parent_path) else {
            return;
        };
        objects.remove(index);
        for (offset, child) in children.into_iter().enumerate() {
            objects.insert(index + offset, child);
        }

        self.remap_expanded_remove(parent_path, index, 1);
        self.remap_expanded_insert(parent_path, index, count);

        if count == 0 {
            self.selected = None;
            self.selected_child = None;
        } else if path.len() == 1 {
            self.selected = Some(index);
            self.selected_child = None;
        } else {
            self.selected = Some(path[0]);
            let mut child_path = path[1..path.len() - 1].to_vec();
            child_path.push(index);
            self.selected_child = Some(child_path);
        }
        self.extra_selected.clear();
        self.texture_dirty = true;
        self.status = "グループを解除しました".to_owned();
    }

    fn element_boolean_parts(
        &mut self,
        element: &Element,
        parent: Mat2D,
    ) -> Option<(Vec<PathCommand>, Paint)> {
        let bounds = element.bounds(&mut self.engine);
        let local = parent.multiply(element.selection_matrix(bounds));

        match element {
            Element::Rect(rect) => Some((
                crate::svg::rect_commands(rect)
                    .into_iter()
                    .map(|command| command.transformed(local))
                    .collect(),
                rect.paint.clone(),
            )),
            Element::Ellipse(ellipse) => Some((
                crate::svg::ellipse_commands(ellipse)
                    .into_iter()
                    .map(|command| command.transformed(local))
                    .collect(),
                ellipse.paint.clone(),
            )),
            Element::Star(star) => Some((
                crate::svg::star_commands(star)
                    .into_iter()
                    .map(|command| command.transformed(local))
                    .collect(),
                star.paint.clone(),
            )),
            Element::Text(text) => {
                let commands = self.engine.outlined_text(text);
                Some((
                    commands
                        .into_iter()
                        .map(|command| command.transformed(local))
                        .collect(),
                    Paint {
                        fill: Some(text.color),
                        stroke: None,
                    },
                ))
            }
            Element::Path(path) => {
                let matrix = local.multiply(path.base_matrix());
                Some((
                    path.commands
                        .iter()
                        .map(|command| command.transformed(matrix))
                        .collect(),
                    path.paint.clone(),
                ))
            }
            Element::Group(group) => {
                let mut commands = Vec::new();
                let mut paint = None;
                for child in &group.children {
                    if !child.visible {
                        continue;
                    }
                    let (child_commands, child_paint) =
                        self.element_boolean_parts(&child.element, local)?;
                    commands.extend(child_commands);
                    paint.get_or_insert(child_paint);
                }
                Some((commands, paint?))
            }
            Element::Image(_) | Element::Svg(_) => None,
        }
    }

    fn boolean_selected(&mut self, operation: BooleanOp) {
        let indices = self.selection_indices();
        if indices.len() < 2 {
            self.status = "パス演算には2つ以上の図形を選択してください".to_owned();
            return;
        }

        let mut parts = Vec::new();
        for index in &indices {
            let element = self.doc.objects[*index].element.clone();
            let Some((commands, paint)) = self.element_boolean_parts(&element, Mat2D::IDENTITY)
            else {
                self.status = "画像はパス演算に使えません".to_owned();
                return;
            };
            let contours: Vec<Vec<[f32; 2]>> = flatten_path(&commands)
                .into_iter()
                .filter(|polygon| polygon.len() >= 3)
                .map(|polygon| polygon.into_iter().map(|(x, y)| [x, y]).collect())
                .collect();
            if contours.is_empty() {
                continue;
            }
            parts.push((contours, paint));
        }
        if parts.len() < 2 {
            self.status = "パス演算に使える図形が足りません".to_owned();
            return;
        }

        let rule = match operation {
            BooleanOp::Union => i_overlay::core::overlay_rule::OverlayRule::Union,
            BooleanOp::Intersect => i_overlay::core::overlay_rule::OverlayRule::Intersect,
            BooleanOp::Difference => i_overlay::core::overlay_rule::OverlayRule::Difference,
            BooleanOp::Exclude => i_overlay::core::overlay_rule::OverlayRule::Xor,
        };

        let paint = if operation == BooleanOp::Difference {
            parts[0].1.clone()
        } else {
            parts.last().unwrap().1.clone()
        };
        let mut result: Vec<Vec<Vec<[f32; 2]>>> = vec![parts[0].0.clone()];
        for (contours, _) in parts.iter().skip(1) {
            result = i_overlay::float::overlay::FloatOverlay::with_subj_and_clip(
                &result,
                &vec![contours.clone()],
            )
            .overlay(rule, i_overlay::core::fill_rule::FillRule::EvenOdd);
        }

        let mut commands = Vec::new();
        for shape in result {
            for contour in shape {
                if contour.len() < 3 {
                    continue;
                }
                commands.push(PathCommand::MoveTo {
                    x: contour[0][0],
                    y: contour[0][1],
                });
                for point in &contour[1..] {
                    commands.push(PathCommand::LineTo {
                        x: point[0],
                        y: point[1],
                    });
                }
                commands.push(PathCommand::Close);
            }
        }
        if commands.is_empty() {
            self.status = "パス演算の結果が空になりました".to_owned();
            return;
        }

        let base = bounds_of_commands(&commands);
        let mut insert_at = *indices.iter().min().unwrap();
        for index in indices.iter().rev() {
            self.doc.objects.remove(*index);
        }
        insert_at = insert_at.min(self.doc.objects.len());
        self.doc.objects.insert(
            insert_at,
            Object {
                name: operation.label().to_owned(),
                visible: true,
                locked: false,
                opacity: 1.0,
                effects: Vec::new(),
                element: Element::Path(PathShape {
                    commands,
                    x: base.x,
                    y: base.y,
                    w: base.w,
                    h: base.h,
                    base,
                    paint,
                    even_odd: false,
                    transform: Transform::default(),
                }),
            },
        );
        self.selected = Some(insert_at);
        self.extra_selected.clear();
        self.texture_dirty = true;
        self.status = format!("{} を適用しました", operation.label());
    }

    fn selection_info(&mut self) -> Option<(Bounds, Transform, bool)> {
        let index = self.selected?;
        let object = self.doc.objects.get(index)?;
        let bounds = object.element.bounds(&mut self.engine);
        Some((
            bounds,
            *object.element.transform(),
            object.element.allows_resize(),
        ))
    }

    /// Bounds and document-space matrix of a nested object, including its parent groups.
    fn object_world(&mut self, path: &[usize]) -> Option<(Bounds, Mat2D)> {
        let (first, rest) = path.split_first()?;
        let mut object = self.doc.objects.get(*first)?;
        let mut matrix = Mat2D::IDENTITY;
        for index in rest {
            let Element::Group(group) = &object.element else {
                return None;
            };
            let group_bounds = object.element.bounds(&mut self.engine);
            matrix = matrix.multiply(object.element.selection_matrix(group_bounds));
            object = group.children.get(*index)?;
        }
        let bounds = object.element.bounds(&mut self.engine);
        matrix = matrix.multiply(object.element.selection_matrix(bounds));
        Some((bounds, matrix))
    }

    fn active_mask_info(&mut self) -> Option<MaskInfo> {
        let (path, effect_index) = self.mask_edit.clone()?;
        if self.selected_path().as_deref() != Some(path.as_slice()) {
            self.mask_edit = None;
            self.mask_drag = None;
            return None;
        }
        let mask = {
            let object = self.doc.object(&path)?;
            match object.effects.get(effect_index).map(|effect| &effect.kind) {
                Some(EffectKind::PartialColor { mask, .. }) => mask.clone(),
                _ => {
                    self.mask_edit = None;
                    self.mask_drag = None;
                    return None;
                }
            }
        };
        let (object_bounds, object_world) = self.object_world(&path)?;
        let mask_bounds = Bounds::new(
            object_bounds.x + mask.x * object_bounds.w,
            object_bounds.y + mask.y * object_bounds.h,
            (mask.w * object_bounds.w).max(0.01),
            (mask.h * object_bounds.h).max(0.01),
        );
        let mask_matrix = Transform {
            rotation: mask.rotation,
            ..Transform::default()
        }
        .matrix(mask_bounds.center());
        let world = object_world.multiply(mask_matrix);
        Some(MaskInfo {
            path,
            effect_index,
            object_bounds,
            object_world,
            mask,
            mask_bounds,
            world,
        })
    }

    fn mask_hit(&self, info: &MaskInfo, screen: Pos2, view: View) -> Option<MaskDragMode> {
        let center = view.point_to_screen(info.world, info.mask_bounds.center());
        let top_mid = view.point_to_screen(
            info.world,
            pos2(info.mask_bounds.center().x, info.mask_bounds.y),
        );
        let direction = top_mid - center;
        let direction = if direction.length() > 0.01 {
            direction.normalized()
        } else {
            vec2(0.0, -1.0)
        };
        let rotate_handle = top_mid + direction * rotation_handle_distance();
        if (rotate_handle - screen).length() <= rotate_hit_radius() {
            return Some(MaskDragMode::Rotate {
                start_angle: angle_of(center, screen),
            });
        }
        for handle in Handle::ALL {
            let handle_pos = view.point_to_screen(info.world, handle.local_point(info.mask_bounds));
            if (handle_pos - screen).length() <= mask_handle_hit_radius() {
                return Some(MaskDragMode::Resize(handle));
            }
        }
        let inverse = info.world.inverse()?;
        let local = inverse.point(view.to_doc(screen));
        info.mask_bounds
            .contains(local)
            .then_some(MaskDragMode::Move)
    }

    fn begin_mask_drag(&mut self, screen: Pos2, view: View) -> bool {
        let Some(info) = self.active_mask_info() else {
            return false;
        };
        let Some(mode) = self.mask_hit(&info, screen, view) else {
            return false;
        };
        let Some(inverse) = info.object_world.inverse() else {
            return false;
        };
        let start_local = inverse.point(view.to_doc(screen));
        self.mask_drag = Some(MaskDragState {
            mode,
            path: info.path,
            effect_index: info.effect_index,
            object_bounds: info.object_bounds,
            object_world: info.object_world,
            mask_bounds: info.mask_bounds,
            original: info.mask,
            start_local,
        });
        true
    }

    fn mask_drag_to(&mut self, screen: Pos2, view: View, snap_rotation: bool) -> bool {
        let Some(drag) = self.mask_drag.clone() else {
            return false;
        };
        let Some(inverse) = drag.object_world.inverse() else {
            return false;
        };
        let pointer = inverse.point(view.to_doc(screen));
        let mut mask = drag.original.clone();
        match drag.mode {
            MaskDragMode::Move => {
                let dx = (pointer.x - drag.start_local.x) / drag.object_bounds.w.max(0.01);
                let dy = (pointer.y - drag.start_local.y) / drag.object_bounds.h.max(0.01);
                mask.x += dx;
                mask.y += dy;
            }
            MaskDragMode::Resize(handle) => {
                let matrix = Transform {
                    rotation: drag.original.rotation,
                    ..Transform::default()
                }
                .matrix(drag.mask_bounds.center());
                let Some(matrix_inverse) = matrix.inverse() else {
                    return false;
                };
                let local_pointer = matrix_inverse.point(pointer);
                let mut bounds = resize_bounds(drag.mask_bounds, handle, local_pointer);
                let anchor_local = handle.opposite().local_point(drag.mask_bounds);
                let target = matrix.point(anchor_local);
                let next = Transform {
                    rotation: drag.original.rotation,
                    ..Transform::default()
                }
                .matrix(bounds.center());
                let current = next.point(anchor_local);
                let delta = target - current;
                bounds.x += delta.x;
                bounds.y += delta.y;
                mask.x = (bounds.x - drag.object_bounds.x) / drag.object_bounds.w.max(0.01);
                mask.y = (bounds.y - drag.object_bounds.y) / drag.object_bounds.h.max(0.01);
                mask.w = (bounds.w / drag.object_bounds.w.max(0.01)).max(0.01);
                mask.h = (bounds.h / drag.object_bounds.h.max(0.01)).max(0.01);
            }
            MaskDragMode::Rotate { start_angle } => {
                let center = drag.mask_bounds.center();
                let angle = angle_of(center, pointer);
                let mut rotation = drag.original.rotation + (angle - start_angle).to_degrees();
                if snap_rotation {
                    rotation = (rotation / 15.0).round() * 15.0;
                }
                mask.rotation = ((rotation + 180.0).rem_euclid(360.0)) - 180.0;
            }
        }
        let Some(object) = self.doc.object_mut(&drag.path) else {
            return false;
        };
        let Some(effect) = object.effects.get_mut(drag.effect_index) else {
            return false;
        };
        let EffectKind::PartialColor {
            mask: current_mask, ..
        } = &mut effect.kind
        else {
            return false;
        };
        *current_mask = mask;
        self.texture_dirty = true;
        true
    }

    fn draw_mask_overlay(&mut self, content: &egui::Painter, view: View) {
        let Some(info) = self.active_mask_info() else {
            return;
        };
        let color = Color32::from_rgb(0xFF, 0xB2, 0x4D);
        let corners =
            selection_corners(info.mask_bounds).map(|point| content_pos(view, info.world, point));
        for index in 0..4 {
            content.line_segment(
                [corners[index], corners[(index + 1) % 4]],
                Stroke::new(1.5, color),
            );
        }
        for handle in Handle::ALL {
            let center = view.point_to_screen(info.world, handle.local_point(info.mask_bounds));
            let rect = Rect::from_center_size(center, vec2(handle_draw_size(), handle_draw_size()));
            content.rect_filled(rect, egui::CornerRadius::ZERO, Color32::WHITE);
            content.rect_stroke(
                rect,
                egui::CornerRadius::ZERO,
                Stroke::new(1.0, color),
                StrokeKind::Inside,
            );
        }
        let center = view.point_to_screen(info.world, info.mask_bounds.center());
        let top_mid = view.point_to_screen(
            info.world,
            pos2(info.mask_bounds.center().x, info.mask_bounds.y),
        );
        let direction = top_mid - center;
        let direction = if direction.length() > 0.01 {
            direction.normalized()
        } else {
            vec2(0.0, -1.0)
        };
        let handle = top_mid + direction * rotation_handle_distance();
        content.line_segment([top_mid, handle], Stroke::new(1.0, color));
        content.circle_filled(handle, rotate_handle_radius(), Color32::WHITE);
        content.circle_stroke(handle, rotate_handle_radius(), Stroke::new(1.2, color));
        content.text(
            handle,
            Align2::CENTER_CENTER,
            Icon::Rotate.glyph(),
            icon_font(rotate_handle_radius() * 1.4),
            color,
        );
    }

    fn hit_test(&mut self, point: Pos2) -> Option<usize> {
        for index in (0..self.doc.objects.len()).rev() {
            let object = &self.doc.objects[index];
            if !object.visible || object.locked {
                continue;
            }
            let bounds = object.element.bounds(&mut self.engine);
            if object
                .element
                .contains_point(point, bounds, &mut self.engine)
            {
                return Some(index);
            }
        }
        None
    }

    fn begin_drag(&mut self, screen: Pos2, view: View) {
        self.selected_child = None;
        let doc_point = view.to_doc(screen);
        self.empty_pan = false;

        if let Some((bounds, transform, resizable)) = self.selection_info() {
            let center = view.to_screen(bounds.center());
            let rotate_handle = rotation_handle_position(view, bounds, &transform);
            if (rotate_handle - screen).length() <= rotate_hit_radius()
                && let Some(index) = self.selected
                && let Some(object) = self.doc.objects.get(index)
            {
                self.drag = Some(DragState {
                    mode: DragMode::Rotate {
                        start_angle: angle_of(center, screen),
                    },
                    start_doc: doc_point,
                    original: object.element.clone(),
                    bounds,
                    others: Vec::new(),
                });
                return;
            }

            if resizable
                && let Some(handle) = hit_handle(view, bounds, &transform, screen)
                && let Some(index) = self.selected
                && let Some(object) = self.doc.objects.get(index)
            {
                self.drag = Some(DragState {
                    mode: DragMode::Resize(handle),
                    start_doc: doc_point,
                    original: object.element.clone(),
                    bounds,
                    others: Vec::new(),
                });
                return;
            }
        }

        if let Some(index) = self.hit_test(doc_point) {
            let was_selected = self.is_selected(index);
            let previous_primary = self.selected;
            if !was_selected {
                self.extra_selected.clear();
            } else if let Some(primary) = previous_primary
                && primary != index
                && !self.extra_selected.contains(&primary)
            {
                self.extra_selected.push(primary);
            }
            self.selected = Some(index);
            self.extra_selected.retain(|i| *i != index);

            let (original, bounds) = {
                let object = &self.doc.objects[index];
                let bounds = object.element.bounds(&mut self.engine);
                (object.element.clone(), bounds)
            };
            let others = self
                .extra_selected
                .iter()
                .filter_map(|other| {
                    self.doc
                        .objects
                        .get(*other)
                        .filter(|object| object.visible)
                        .map(|object| (*other, object.element.clone()))
                })
                .collect();
            self.drag = Some(DragState {
                mode: DragMode::Move,
                start_doc: doc_point,
                original,
                bounds,
                others,
            });
        } else {
            self.selected = None;
            self.extra_selected.clear();
            self.drag = None;
            self.empty_pan = true;
        }
    }

    fn drag_to(&mut self, screen: Pos2, view: View, snap_rotation: bool) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let Some(index) = self.selected else {
            return;
        };
        let pointer = view.to_doc(screen);

        let mut element = drag.original.clone();
        match drag.mode {
            DragMode::Move => {
                let raw_dx = pointer.x - drag.start_doc.x;
                let raw_dy = pointer.y - drag.start_doc.y;
                let (dx, dy, guides) =
                    self.snap_move(drag.bounds, drag.original.transform(), raw_dx, raw_dy);
                self.guides = guides;
                element.translate(dx, dy);
                for (other_index, original) in &drag.others {
                    let mut other = original.clone();
                    other.translate(dx, dy);
                    if let Some(object) = self.doc.objects.get_mut(*other_index) {
                        object.element = other;
                    }
                }
            }
            DragMode::Resize(handle) => {
                self.guides.clear();
                let matrix = drag.original.transform().matrix(drag.bounds.center());
                let Some(inverse) = matrix.inverse() else {
                    return;
                };
                let local_pointer = inverse.point(pointer);
                let mut bounds = resize_bounds(drag.bounds, handle, local_pointer);

                let anchor_local = handle.opposite().local_point(drag.bounds);
                let target = matrix.point(anchor_local);
                let next_matrix = drag.original.transform().matrix(bounds.center());
                let current = next_matrix.point(anchor_local);
                let delta = target - current;
                bounds.x += delta.x;
                bounds.y += delta.y;
                if let Element::Text(text) = &mut element {
                    resize_text_bounds(text, drag.bounds, bounds, handle, &mut self.engine);
                } else {
                    element.set_bounds(bounds);
                }
            }
            DragMode::Rotate { start_angle } => {
                self.guides.clear();
                let center = drag.bounds.center();
                let angle = angle_of(center, pointer);
                let mut rotation =
                    drag.original.transform().rotation + (angle - start_angle).to_degrees();
                if snap_rotation {
                    rotation = (rotation / 15.0).round() * 15.0;
                }
                rotation = ((rotation + 180.0).rem_euclid(360.0)) - 180.0;
                element.transform_mut().rotation = rotation;
            }
        }

        if let Some(object) = self.doc.objects.get_mut(index) {
            object.element = element;
            self.texture_dirty = true;
        }
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) {
        let desired = (self.zoom * ctx.pixels_per_point()).clamp(0.05, 3.0);
        let max_side = ctx.input(|input| input.max_texture_side.max(256) as f32);
        let fit_scale = max_side / self.doc.width.max(self.doc.height).max(1.0);
        let scale = desired.min(fit_scale).max(0.02);

        if !self.texture_dirty && (self.texture_scale - scale).abs() < 0.002 {
            return;
        }

        let pixmap = crate::render::render_document(&self.doc, scale, &mut self.engine);
        let image = egui::ColorImage::from_rgba_premultiplied(
            [pixmap.width() as usize, pixmap.height() as usize],
            pixmap.data(),
        );

        match self.texture.as_mut() {
            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.texture =
                    Some(ctx.load_texture("artboard", image, egui::TextureOptions::LINEAR));
            }
        }
        self.texture_scale = scale;
        self.texture_dirty = false;
    }

    fn ensure_checker(&mut self, ctx: &egui::Context) {
        if self.checker.is_some() {
            return;
        }
        let size = 24usize;
        let cell = 12usize;
        let mut rgba = Vec::with_capacity(size * size * 4);
        for y in 0..size {
            for x in 0..size {
                let dark = ((x / cell) + (y / cell)).is_multiple_of(2);
                let value = if dark { 0x33 } else { 0x28 };
                rgba.extend_from_slice(&[value, value, value, 255]);
            }
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba);
        let options = egui::TextureOptions {
            magnification: egui::TextureFilter::Nearest,
            minification: egui::TextureFilter::Nearest,
            wrap_mode: egui::TextureWrapMode::Repeat,
            mipmap_mode: None,
        };
        self.checker = Some(ctx.load_texture("checker", image, options));
    }

    fn set_tool(&mut self, tool: Tool) {
        if self.tool != tool {
            self.tool = tool;
            self.drag = None;
            self.draw_preview = None;
            self.empty_pan = false;
            self.guides.clear();
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.file_dialog.is_some() {
            return;
        }

        let (command, shift, n, o, s) = ctx.input(|input| {
            (
                input.modifiers.command,
                input.modifiers.shift,
                input.key_pressed(Key::N),
                input.key_pressed(Key::O),
                input.key_pressed(Key::S),
            )
        });
        if command && n {
            self.new_document();
        }
        if command && o {
            self.open_file_dialog(FileAction::OpenProject);
        }
        if command && s {
            self.save_project(shift);
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let (v, m, l, star, t, h, zoom_key) = ctx.input(|input| {
            (
                input.key_pressed(Key::V),
                input.key_pressed(Key::M),
                input.key_pressed(Key::L),
                input.key_pressed(Key::S),
                input.key_pressed(Key::T),
                input.key_pressed(Key::H),
                input.key_pressed(Key::Z),
            )
        });
        if !command {
            if v {
                self.set_tool(Tool::Select);
            } else if m {
                self.set_tool(Tool::Shape);
            } else if l {
                self.shape_kind = ShapeKind::Ellipse;
                self.set_tool(Tool::Shape);
            } else if star {
                self.shape_kind = ShapeKind::Star;
                self.set_tool(Tool::Shape);
            } else if t {
                self.set_tool(Tool::Text);
            } else if h {
                self.set_tool(Tool::Hand);
            } else if zoom_key {
                self.set_tool(Tool::Zoom);
            }
        }

        let (z, y, d, e, g, delete, escape) = ctx.input(|input| {
            (
                input.key_pressed(Key::Z),
                input.key_pressed(Key::Y),
                input.key_pressed(Key::D),
                input.key_pressed(Key::E),
                input.key_pressed(Key::G),
                input.key_pressed(Key::Delete) || input.key_pressed(Key::Backspace),
                input.key_pressed(Key::Escape),
            )
        });

        if command && z {
            if shift {
                self.redo();
            } else {
                self.undo();
            }
        } else if command && y {
            self.redo();
        } else if command && g {
            if shift {
                self.ungroup_selected();
            } else {
                self.group_selected();
            }
        } else if command && d {
            self.duplicate_selected();
        } else if command && e {
            self.export_png();
            if !platform::is_mobile() {
                self.export_svg();
            }
        } else if delete {
            self.delete_selected();
        } else if escape {
            self.selected = None;
            self.selected_child = None;
            self.drag = None;
            self.draw_preview = None;
            self.guides.clear();
        }

        let (left, right, up, down, step) = ctx.input(|input| {
            (
                input.key_pressed(Key::ArrowLeft),
                input.key_pressed(Key::ArrowRight),
                input.key_pressed(Key::ArrowUp),
                input.key_pressed(Key::ArrowDown),
                if input.modifiers.shift { 10.0 } else { 1.0 },
            )
        });

        if (left || right || up || down)
            && self.selected.is_some()
            && let Some(object) = self.selected_object_mut()
        {
            object.element.translate(
                if left {
                    -step
                } else if right {
                    step
                } else {
                    0.0
                },
                if up {
                    -step
                } else if down {
                    step
                } else {
                    0.0
                },
            );
            self.texture_dirty = true;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect()
        });
        for path in files {
            let extension = path
                .extension()
                .map(|extension| extension.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            match extension.as_str() {
                filedialog::PROJECT_EXTENSION => self.open_project(&path),
                "svg" => self.import_svg(&path),
                "png" | "jpg" | "jpeg" => self.import_image(&path),
                "ttf" | "otf" | "ttc" | "otc" => self.install_font(&path, ctx),
                _ => {
                    self.status = format!("未対応のファイルです: {}", path.display());
                }
            }
        }
    }

    fn selected_text_mut(&mut self) -> Option<&mut TextShape> {
        match &mut self.selected_object_mut()?.element {
            Element::Text(text) => Some(text),
            _ => None,
        }
    }

    fn align_selected(&mut self, horizontal: Option<u8>, vertical: Option<u8>) {
        let indices = self.selection_indices();
        for index in indices {
            let Some(object) = self.doc.objects.get(index) else {
                continue;
            };
            let bounds = object.element.bounds(&mut self.engine);
            let mut dx = 0.0;
            let mut dy = 0.0;

            match horizontal {
                Some(0) => dx = -bounds.x,
                Some(1) => dx = self.doc.width / 2.0 - bounds.center().x,
                Some(2) => dx = self.doc.width - bounds.right(),
                _ => {}
            }
            match vertical {
                Some(0) => dy = -bounds.y,
                Some(1) => dy = self.doc.height / 2.0 - bounds.center().y,
                Some(2) => dy = self.doc.height - bounds.bottom(),
                _ => {}
            }

            if let Some(object) = self.doc.objects.get_mut(index) {
                object.element.translate(dx, dy);
            }
        }
        self.texture_dirty = true;
    }

    fn menu_contents(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("ファイル", |ui| {
            if ui.button("新規").on_hover_text("Ctrl+N").clicked() {
                self.new_document();
                ui.close();
            }
            if ui.button("開く...").on_hover_text("Ctrl+O").clicked() {
                self.open_file_dialog(FileAction::OpenProject);
                ui.close();
            }
            let autosave_exists = self.autosave_path.is_file();
            if ui
                .add_enabled(autosave_exists, egui::Button::new("自動保存から復元"))
                .clicked()
            {
                self.restore_autosave();
                ui.close();
            }
            ui.checkbox(&mut self.autosave_enabled, "自動保存を有効にする");
            if ui.button("保存").on_hover_text("Ctrl+S").clicked() {
                self.save_project(false);
                ui.close();
            }
            if ui
                .button("名前を付けて保存...")
                .on_hover_text("Ctrl+Shift+S")
                .clicked()
            {
                self.save_project(true);
                ui.close();
            }
            ui.separator();
            if ui.button("SVG を読み込む...").clicked() {
                self.open_file_dialog(FileAction::ImportSvg);
                ui.close();
            }
            if ui.button("画像を読み込む...").clicked() {
                self.open_file_dialog(FileAction::ImportImage);
                ui.close();
            }
            if ui.button("フォント管理...").clicked() {
                self.show_fonts = true;
                ui.close();
            }
            ui.separator();
            if ui.button("PNG を書き出す").clicked() {
                self.export_png();
                ui.close();
            }
            if ui.button("SVG を書き出す").clicked() {
                self.export_svg();
                ui.close();
            }
            ui.separator();
            if ui.button("終了").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });

        ui.menu_button("編集", |ui| {
            if ui
                .add_enabled(!self.undo_stack.is_empty(), egui::Button::new("元に戻す"))
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                self.undo();
                ui.close();
            }
            if ui
                .add_enabled(!self.redo_stack.is_empty(), egui::Button::new("やり直す"))
                .on_hover_text("Ctrl+Shift+Z")
                .clicked()
            {
                self.redo();
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(self.selected.is_some(), egui::Button::new("複製"))
                .on_hover_text("Ctrl+D")
                .clicked()
            {
                self.duplicate_selected();
                ui.close();
            }
            if ui
                .add_enabled(self.selected.is_some(), egui::Button::new("削除"))
                .on_hover_text("Delete")
                .clicked()
            {
                self.delete_selected();
                ui.close();
            }
        });

        ui.menu_button("オブジェクト", |ui| {
            if ui.button("図形を追加").clicked() {
                self.add_element(Tool::Shape);
                ui.close();
            }
            if ui.button("SVG図形を追加...").clicked() {
                self.open_file_dialog(FileAction::ImportSvgShape);
                ui.close();
            }
            if ui.button("テキストを追加").clicked() {
                self.add_element(Tool::Text);
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(self.selected.is_some(), egui::Button::new("前面へ"))
                .clicked()
            {
                self.move_object(1);
                ui.close();
            }
            if ui
                .add_enabled(self.selected.is_some(), egui::Button::new("背面へ"))
                .clicked()
            {
                self.move_object(-1);
                ui.close();
            }
            ui.separator();
            ui.menu_button("整列", |ui| {
                if ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("左揃え"))
                    .clicked()
                {
                    self.align_selected(Some(0), None);
                    ui.close();
                }
                if ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("水平中央"))
                    .clicked()
                {
                    self.align_selected(Some(1), None);
                    ui.close();
                }
                if ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("右揃え"))
                    .clicked()
                {
                    self.align_selected(Some(2), None);
                    ui.close();
                }
                if ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("上揃え"))
                    .clicked()
                {
                    self.align_selected(None, Some(0));
                    ui.close();
                }
                if ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("垂直中央"))
                    .clicked()
                {
                    self.align_selected(None, Some(1));
                    ui.close();
                }
                if ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("下揃え"))
                    .clicked()
                {
                    self.align_selected(None, Some(2));
                    ui.close();
                }
            });
            ui.separator();
            let multi = self.selection_indices().len() >= 2;
            let is_group = self
                .selected
                .and_then(|index| self.doc.objects.get(index))
                .is_some_and(|object| matches!(object.element, Element::Group(_)));
            if ui
                .add_enabled(multi, egui::Button::new("グループ化"))
                .clicked()
            {
                self.group_selected();
                ui.close();
            }
            if ui
                .add_enabled(is_group, egui::Button::new("グループ解除"))
                .clicked()
            {
                self.ungroup_selected();
                ui.close();
            }
            ui.menu_button("パス演算", |ui| {
                for operation in [
                    BooleanOp::Union,
                    BooleanOp::Intersect,
                    BooleanOp::Difference,
                    BooleanOp::Exclude,
                ] {
                    if ui
                        .add_enabled(multi, egui::Button::new(operation.label()))
                        .clicked()
                    {
                        self.boolean_selected(operation);
                        ui.close();
                    }
                }
            });
        });

        ui.menu_button("文字", |ui| {
            let has_text = self
                .selected
                .and_then(|index| self.doc.objects.get(index))
                .is_some_and(|object| object.element.is_text());
            if ui
                .add_enabled(has_text, egui::Button::new("太字を切り替え"))
                .clicked()
            {
                if let Some(text) = self.selected_text_mut() {
                    text.bold = !text.bold;
                    self.texture_dirty = true;
                }
                ui.close();
            }
            if ui
                .add_enabled(has_text, egui::Button::new("左揃え"))
                .clicked()
            {
                if let Some(text) = self.selected_text_mut() {
                    text.align = TextAlign::Left;
                    self.texture_dirty = true;
                }
                ui.close();
            }
            if ui
                .add_enabled(has_text, egui::Button::new("中央揃え"))
                .clicked()
            {
                if let Some(text) = self.selected_text_mut() {
                    text.align = TextAlign::Center;
                    self.texture_dirty = true;
                }
                ui.close();
            }
            if ui
                .add_enabled(has_text, egui::Button::new("右揃え"))
                .clicked()
            {
                if let Some(text) = self.selected_text_mut() {
                    text.align = TextAlign::Right;
                    self.texture_dirty = true;
                }
                ui.close();
            }
            if ui
                .add_enabled(has_text, egui::Button::new("折り返しを切り替え"))
                .clicked()
            {
                if let Some(text) = self.selected_text_mut() {
                    text.wrap_width = match text.wrap_width {
                        Some(_) => None,
                        None => Some(400.0),
                    };
                    self.texture_dirty = true;
                }
                ui.close();
            }
        });

        ui.menu_button("表示", |ui| {
            if ui.button("拡大").clicked() {
                self.zoom_by(1.25);
                ui.close();
            }
            if ui.button("縮小").clicked() {
                self.zoom_by(1.0 / 1.25);
                ui.close();
            }
            if ui.button("100%").clicked() {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.texture_dirty = true;
                ui.close();
            }
            if ui.button("全体を表示").clicked() {
                self.fit_pending = true;
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut self.show_rulers, "ルーラー");
            ui.checkbox(&mut self.snap_enabled, "スマートガイド");
        });

        ui.menu_button("ウインドウ", |ui| {
            if ui.button("オブジェクト").clicked() {
                self.studio_tab = StudioTab::Objects;
                ui.close();
            }
            if ui.button("プロパティ").clicked() {
                self.studio_tab = StudioTab::Properties;
                ui.close();
            }
        });

        ui.menu_button("ヘルプ", |ui| {
            if ui.button("ショートカット一覧").clicked() {
                self.show_shortcuts = true;
                ui.close();
            }
            if ui.button("DragonDaughter について").clicked() {
                self.show_about = true;
                ui.close();
            }
        });
    }

    fn context_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

            let can_undo = !self.undo_stack.is_empty();
            let can_redo = !self.redo_stack.is_empty();
            if icon_button_size(ui, Icon::Undo, "元に戻す", 22.0, false, can_undo).clicked() {
                self.undo();
            }
            if icon_button_size(ui, Icon::Redo, "やり直す", 22.0, false, can_redo).clicked() {
                self.redo();
            }
            ui.separator();
            ui.label(
                egui::RichText::new(if self.tool.is_shape() {
                    "図形"
                } else {
                    self.tool.short_label()
                })
                .size(11.5)
                .strong()
                .color(TEXT_COLOR),
            );
            let selected_count = self.selection_indices().len();
            if selected_count > 1 {
                ui.label(
                    egui::RichText::new(format!("{selected_count} 個選択"))
                        .size(10.0)
                        .color(ACCENT),
                );
            } else if self.selected_child.is_some() {
                ui.label(
                    egui::RichText::new("子オブジェクト")
                        .size(10.0)
                        .color(TEXT_DIM),
                );
            }
            ui.separator();

            if self.tool == Tool::Select {
                self.context_selection_ui(ui);
            } else if self.tool.is_shape() {
                self.context_shape_tool_ui(ui);
            } else if self.tool == Tool::Text {
                self.context_text_tool_ui(ui);
            } else {
                ui.label(
                    egui::RichText::new(match self.tool {
                        Tool::Hand => "ドラッグでキャンバスを移動",
                        Tool::Zoom => "クリックで拡大 / Alt+クリックで縮小",
                        _ => "",
                    })
                    .small()
                    .color(TEXT_DIM),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} × {} px",
                        self.doc.width as i32, self.doc.height as i32
                    ))
                    .small()
                    .color(TEXT_DIM),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(if self.snap_enabled {
                        "スマートガイド ON"
                    } else {
                        "スマートガイド OFF"
                    })
                    .small()
                    .color(if self.snap_enabled {
                        OK_GREEN
                    } else {
                        TEXT_DIM
                    }),
                );
            });
        });
    }

    fn context_selection_ui(&mut self, ui: &mut egui::Ui) {
        if self.selected.is_none() {
            ui.label(egui::RichText::new("選択なし").small().color(TEXT_DIM));
            return;
        }
        let mut changed = false;

        {
            let Some(object) = self.selected_object_mut() else {
                return;
            };
            match &mut object.element {
                Element::Rect(shape) => {
                    changed |= context_geometry(
                        ui,
                        &mut shape.x,
                        &mut shape.y,
                        &mut shape.w,
                        &mut shape.h,
                    );
                    changed |= context_rotation(ui, &mut shape.transform);
                    ui.separator();
                    changed |= context_paint_ui(ui, &mut shape.paint);
                }
                Element::Ellipse(shape) => {
                    changed |= context_geometry(
                        ui,
                        &mut shape.x,
                        &mut shape.y,
                        &mut shape.w,
                        &mut shape.h,
                    );
                    changed |= context_rotation(ui, &mut shape.transform);
                    ui.separator();
                    changed |= context_paint_ui(ui, &mut shape.paint);
                }
                Element::Star(shape) => {
                    changed |= context_geometry(
                        ui,
                        &mut shape.x,
                        &mut shape.y,
                        &mut shape.w,
                        &mut shape.h,
                    );
                    changed |= context_rotation(ui, &mut shape.transform);
                    ui.separator();
                    changed |= context_paint_ui(ui, &mut shape.paint);
                }
                Element::Text(text) => {
                    changed |= context_drag(ui, "X", &mut text.x, 48.0, "");
                    changed |= context_drag(ui, "Y", &mut text.y, 48.0, "");
                    changed |= context_drag(ui, "サイズ", &mut text.size, 42.0, "");
                    if let Some(width) = text.wrap_width.as_mut() {
                        changed |= context_drag(ui, "折幅", width, 42.0, "");
                    }
                    let mut color = text.color.to_egui();
                    ui.label(egui::RichText::new("色").size(10.0).color(TEXT_DIM));
                    if ui.color_edit_button_srgba(&mut color).changed() {
                        text.color = Rgba::from_egui(color);
                        changed = true;
                    }
                    changed |= context_rotation(ui, &mut text.transform);
                }
                Element::Path(path) => {
                    changed |=
                        context_geometry(ui, &mut path.x, &mut path.y, &mut path.w, &mut path.h);
                    changed |= context_rotation(ui, &mut path.transform);
                    ui.separator();
                    changed |= context_paint_ui(ui, &mut path.paint);
                }
                Element::Image(image) => {
                    changed |= context_geometry(
                        ui,
                        &mut image.x,
                        &mut image.y,
                        &mut image.w,
                        &mut image.h,
                    );
                    changed |= context_rotation(ui, &mut image.transform);
                    ui.label(
                        egui::RichText::new(&image.data.name)
                            .small()
                            .color(TEXT_DIM),
                    );
                }
                Element::Svg(svg) => {
                    changed |= context_geometry(ui, &mut svg.x, &mut svg.y, &mut svg.w, &mut svg.h);
                    changed |= context_rotation(ui, &mut svg.transform);
                    ui.label(egui::RichText::new("SVG 図形").small().color(TEXT_DIM));
                }
                Element::Group(group) => {
                    ui.label(
                        egui::RichText::new(format!("グループ（{}要素）", group.children.len()))
                            .small()
                            .color(TEXT_DIM),
                    );
                    changed |= context_rotation(ui, &mut group.transform);
                }
            }
        }

        ui.separator();
        if icon_button_size(ui, Icon::AlignLeft, "左揃え", 20.0, false, true).clicked() {
            self.align_selected(Some(0), None);
        }
        if icon_button_size(ui, Icon::AlignCenterH, "水平中央", 20.0, false, true).clicked() {
            self.align_selected(Some(1), None);
        }
        if icon_button_size(ui, Icon::AlignRight, "右揃え", 20.0, false, true).clicked() {
            self.align_selected(Some(2), None);
        }
        if icon_button_size(ui, Icon::AlignTop, "上揃え", 20.0, false, true).clicked() {
            self.align_selected(None, Some(0));
        }
        if icon_button_size(ui, Icon::AlignCenterV, "垂直中央", 20.0, false, true).clicked() {
            self.align_selected(None, Some(1));
        }
        if icon_button_size(ui, Icon::AlignBottom, "下揃え", 20.0, false, true).clicked() {
            self.align_selected(None, Some(2));
        }

        if changed {
            self.texture_dirty = true;
        }
    }

    fn context_shape_tool_ui(&mut self, ui: &mut egui::Ui) {
        for kind in ShapeKind::ALL {
            if ui
                .selectable_label(
                    self.shape_kind == kind,
                    egui::RichText::new(kind.label()).size(11.0),
                )
                .clicked()
            {
                self.shape_kind = kind;
            }
        }
        if ui
            .button(egui::RichText::new("SVG図形...").size(11.0))
            .clicked()
        {
            self.open_file_dialog(FileAction::ImportSvgShape);
        }
        ui.separator();
        let _ = context_paint_ui(ui, &mut self.tool_paint);
        if self.shape_kind == ShapeKind::Rect {
            context_drag(ui, "角丸", &mut self.tool_rect_radius, 40.0, "");
        } else if self.shape_kind == ShapeKind::Star {
            ui.label(egui::RichText::new("角").size(10.0).color(TEXT_DIM));
            ui.add_sized(
                [36.0, 18.0],
                egui::DragValue::new(&mut self.tool_star_points).range(3..=24),
            );
            context_drag(ui, "内側", &mut self.tool_star_inner, 40.0, "");
        }
        ui.label(
            egui::RichText::new("ドラッグで作成 / クリックで既定サイズ")
                .small()
                .color(TEXT_DIM),
        );
    }

    fn context_text_tool_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("新規 テキスト").small().color(TEXT_DIM));
        context_drag(ui, "サイズ", &mut self.tool_text_size, 44.0, "");
        let mut color = self.tool_paint.fill.unwrap_or(Rgba::WHITE).to_egui();
        ui.label(egui::RichText::new("色").size(10.0).color(TEXT_DIM));
        if ui.color_edit_button_srgba(&mut color).changed() {
            self.tool_paint.fill = Some(Rgba::from_egui(color));
        }
        ui.label(
            egui::RichText::new("クリックでテキストを作成")
                .small()
                .color(TEXT_DIM),
        );
    }

    fn tool_rail(&mut self, ui: &mut egui::Ui) {
        let mobile = platform::is_mobile();
        let tool_size = if mobile { 44.0 } else { 32.0 };
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            for tool in Tool::ALL {
                let response = icon_button_size(
                    ui,
                    tool.icon(),
                    tool.label(),
                    tool_size,
                    self.tool == tool,
                    true,
                )
                .on_hover_text(format!("{} ({})", tool.label(), tool.shortcut()));
                if response.clicked() {
                    self.set_tool(tool);
                }
                ui.add_space(2.0);
            }
            ui.add_space(6.0);
            ui.separator();
            if icon_button_size(
                ui,
                Icon::Image,
                "画像を配置",
                if mobile { 40.0 } else { 30.0 },
                false,
                true,
            )
            .on_hover_text("画像を配置")
            .clicked()
            {
                self.open_file_dialog(FileAction::ImportImage);
            }

            if mobile {
                ui.add_space(6.0);
                if icon_button_size(ui, Icon::Panel, "スタジオ", 40.0, self.show_studio, true)
                    .on_hover_text("スタジオを表示 / 隠す")
                    .clicked()
                {
                    self.show_studio = !self.show_studio;
                }
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                let mut stroke = self
                    .tool_paint
                    .stroke
                    .map(|stroke| stroke.color)
                    .unwrap_or(Rgba::WHITE);
                let mut stroke_color = stroke.to_egui();
                if ui
                    .color_edit_button_srgba(&mut stroke_color)
                    .on_hover_text("線の色")
                    .changed()
                {
                    stroke = Rgba::from_egui(stroke_color);
                    let width = self
                        .tool_paint
                        .stroke
                        .map(|stroke| stroke.width)
                        .unwrap_or(4.0);
                    self.tool_paint.stroke = Some(StrokeStyle {
                        color: stroke,
                        width,
                    });
                }
                ui.label(egui::RichText::new("線").size(9.0).color(TEXT_DIM));

                let mut fill = self
                    .tool_paint
                    .fill
                    .unwrap_or(Rgba::new(110, 168, 254, 255));
                let mut fill_color = fill.to_egui();
                if ui
                    .color_edit_button_srgba(&mut fill_color)
                    .on_hover_text("塗りの色")
                    .changed()
                {
                    fill = Rgba::from_egui(fill_color);
                    self.tool_paint.fill = Some(fill);
                }
                ui.label(egui::RichText::new("塗").size(9.0).color(TEXT_DIM));
            });
        });
    }

    fn studio_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let objects_active = self.studio_tab == StudioTab::Objects;
            if ui
                .selectable_label(
                    objects_active,
                    egui::RichText::new("オブジェクト").size(11.5).strong(),
                )
                .clicked()
            {
                self.studio_tab = StudioTab::Objects;
            }
            let properties_active = self.studio_tab == StudioTab::Properties;
            if ui
                .selectable_label(
                    properties_active,
                    egui::RichText::new("プロパティ").size(11.5).strong(),
                )
                .clicked()
            {
                self.studio_tab = StudioTab::Properties;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{}", self.doc.objects.len()))
                        .size(10.0)
                        .color(TEXT_DIM),
                );
            });
        });
        ui.separator();

        match self.studio_tab {
            StudioTab::Objects => self.objects_panel(ui),
            StudioTab::Properties => self.properties_panel(ui),
        }
    }

    fn document_name(&self) -> String {
        self.project_path
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "名称未設定-1".to_owned())
    }

    fn document_tab_bar(&mut self, ui: &mut egui::Ui) {
        Frame::NONE
            .fill(PANEL_BG)
            .inner_margin(egui::Margin::symmetric(8, 2))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let name = self.document_name();
                    Frame::NONE
                        .fill(Color32::from_gray(0x36))
                        .corner_radius(egui::CornerRadius::same(2))
                        .inner_margin(egui::Margin::symmetric(8, 1))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if self.dirty {
                                    ui.label(egui::RichText::new("●").size(7.5).color(ACCENT));
                                }
                                let response = ui.selectable_label(
                                    true,
                                    egui::RichText::new(&name).size(11.0).color(TEXT_COLOR),
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::Label,
                                        true,
                                        format!("ドキュメント: {name}"),
                                    )
                                });
                            });
                        });
                    ui.label(egui::RichText::new("ドキュメント").small().color(TEXT_DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button_size(ui, Icon::Plus, "新規ドキュメント", 18.0, false, true)
                            .clicked()
                        {
                            self.new_document();
                        }
                    });
                });
            });
    }

    fn objects_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading("オブジェクト");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{}", self.doc.objects.len()))
                        .size(10.0)
                        .color(TEXT_DIM),
                );
            });
        });
        ui.label(
            egui::RichText::new("上ほど前面 / ドラッグで並び替え / 右クリックでメニュー")
                .small()
                .color(TEXT_DIM),
        );
        ui.separator();

        let rows = {
            let mut rows = Vec::new();
            collect_object_rows(&self.doc.objects, &[], 0, &self.expanded, &mut rows);
            rows
        };
        let selected_path = self.selected_path();
        let mut toggle_visibility: Option<(Vec<usize>, bool)> = None;
        let mut toggle_lock: Option<(Vec<usize>, bool)> = None;
        let mut toggle_expand: Option<(Vec<usize>, bool)> = None;
        let mut drop_target: Option<(Vec<usize>, bool)> = None;
        let mut drop_line: Option<(f32, f32, f32)> = None;

        egui::ScrollArea::vertical()
            .max_height((ui.available_height() - 36.0).max(48.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(
                            "オブジェクトがありません\nツールレールから図形や\nテキストを追加してください",
                        )
                        .small()
                        .color(TEXT_DIM),
                    );
                }
                for row in &rows {
                    let selected = selected_path.as_deref() == Some(row.path.as_slice());
                    let extra = row.path.len() == 1 && self.extra_selected.contains(&row.path[0]);
                    let dragging = self.dragging_object.as_deref() == Some(row.path.as_slice());
                    let fill = if dragging {
                        PANEL_HOVER
                    } else if selected || extra {
                        ACCENT_SOFT
                    } else {
                        Color32::TRANSPARENT
                    };
                    let row_response = Frame::NONE
                        .fill(fill)
                        .inner_margin(egui::Margin::symmetric(2, 1))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.add_space(row.depth as f32 * 12.0);
                                if row.is_group {
                                    let icon = if row.expanded {
                                        Icon::ExpandMore
                                    } else {
                                        Icon::ChevronRight
                                    };
                                    if icon_button_size(
                                        ui,
                                        icon,
                                        "展開 / 折りたたみ",
                                        16.0,
                                        false,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        toggle_expand =
                                            Some((row.path.clone(), row.expanded));
                                    }
                                } else {
                                    ui.add_space(16.0);
                                }

                                let eye = if row.visible {
                                    Icon::Eye
                                } else {
                                    Icon::EyeOff
                                };
                                if icon_button_size(
                                    ui,
                                    eye,
                                    "表示 / 非表示",
                                    16.0,
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    toggle_visibility =
                                        Some((row.path.clone(), row.visible));
                                }
                                let lock = if row.locked {
                                    Icon::Lock
                                } else {
                                    Icon::Unlock
                                };
                                if icon_button_size(
                                    ui,
                                    lock,
                                    "ロック / ロック解除",
                                    16.0,
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    toggle_lock = Some((row.path.clone(), row.locked));
                                }

                                let content = ui
                                    .horizontal(|ui| {
                                        paint_object_thumbnail(ui, row.kind, row.color);
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&row.name)
                                                    .size(11.0)
                                                    .color(if selected {
                                                        Color32::WHITE
                                                    } else {
                                                        TEXT_COLOR
                                                    }),
                                            )
                                            .truncate(),
                                        );
                                    })
                                    .response;
                                let drag_response = ui
                                    .interact(
                                        content.rect,
                                        ui.scope_id().with(("object-row", &row.path)),
                                        Sense::click_and_drag(),
                                    )
                                    .on_hover_text(format!(
                                        "{} / クリックで選択・ドラッグで並び替え・右クリックでメニュー",
                                        row.kind
                                    ));
                                if drag_response.clicked() {
                                    let command = ui.input(|input| input.modifiers.command);
                                    let shift = ui.input(|input| input.modifiers.shift);
                                    self.select_row(&row.path, command, shift);
                                }
                                if drag_response.drag_started_by(PointerButton::Primary) {
                                    self.select_row(&row.path, false, false);
                                    self.dragging_object = Some(row.path.clone());
                                }
                                if drag_response.dragged_by(PointerButton::Primary) {
                                    self.dragging_object = Some(row.path.clone());
                                }
                            });
                        });
                    let row_rect = row_response.response.rect;
                    if row_response.response.container_secondary_clicked() {
                        self.ensure_row_selected(&row.path);
                    }
                    row_response
                        .response
                        .container_context_menu(|ui| self.object_context_menu(ui, &row.path));
                    if let Some(source) = self.dragging_object.clone()
                        && let Some(pointer) = ui.ctx().pointer_interact_pos()
                        && row_rect.contains(pointer)
                        && self.can_reorder_object(&source, &row.path)
                    {
                        let before = pointer.y < row_rect.center().y;
                        drop_target = Some((row.path.clone(), before));
                        let y = if before { row_rect.top() } else { row_rect.bottom() };
                        drop_line = Some((row_rect.left(), row_rect.right(), y));
                    }
                }
            });

        if let Some((left, right, y)) = drop_line {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                ui.scope_id().with("object-drop-indicator"),
            ));
            painter.line_segment([pos2(left, y), pos2(right, y)], Stroke::new(2.0, ACCENT));
        }
        if ui.input(|input| input.pointer.any_released())
            && let Some(source) = self.dragging_object.take()
            && let Some((target, before)) = drop_target
        {
            self.reorder_object(&source, &target, before);
        }

        if let Some((path, expanded)) = toggle_expand {
            if expanded {
                self.expanded.remove(&path);
            } else {
                self.expanded.insert(path);
            }
        }
        if let Some((path, visible)) = toggle_visibility
            && let Some(object) = self.doc.object_mut(&path)
        {
            object.visible = !visible;
            self.texture_dirty = true;
        }
        if let Some((path, locked)) = toggle_lock
            && let Some(object) = self.doc.object_mut(&path)
        {
            object.locked = !locked;
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.menu_button("＋ 追加", |ui| {
                if ui.button("図形を追加").clicked() {
                    self.add_element(Tool::Shape);
                    ui.close();
                }
                if ui.button("SVG図形...").clicked() {
                    self.open_file_dialog(FileAction::ImportSvgShape);
                    ui.close();
                }
                if ui.button("テキスト").clicked() {
                    self.add_element(Tool::Text);
                    ui.close();
                }
                ui.separator();
                if ui.button("画像...").clicked() {
                    self.open_file_dialog(FileAction::ImportImage);
                    ui.close();
                }
                if ui.button("SVG...").clicked() {
                    self.open_file_dialog(FileAction::ImportSvg);
                    ui.close();
                }
            });
            let can_group = self.selected_child.is_none() && self.selection_indices().len() >= 2;
            if icon_button_size(
                ui,
                Icon::Group,
                "グループ化 (Ctrl+G)",
                20.0,
                false,
                can_group,
            )
            .clicked()
            {
                self.group_selected();
            }
            let can_ungroup = self
                .selected_object()
                .is_some_and(|object| matches!(object.element, Element::Group(_)));
            if ui
                .add_enabled(can_ungroup, egui::Button::new("解除"))
                .on_hover_text("グループ解除 (Ctrl+Shift+G)")
                .clicked()
            {
                self.ungroup_selected();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has_selection = self.selected.is_some();
                if icon_button_size(ui, Icon::Trash, "選択を削除", 20.0, false, has_selection)
                    .clicked()
                {
                    self.delete_selected();
                }
                if icon_button_size(
                    ui,
                    Icon::Duplicate,
                    "選択を複製",
                    20.0,
                    false,
                    has_selection,
                )
                .clicked()
                {
                    self.duplicate_selected();
                }
                if icon_button_size(ui, Icon::ArrowDown, "下へ", 20.0, false, has_selection)
                    .clicked()
                {
                    self.move_object(-1);
                }
                if icon_button_size(ui, Icon::ArrowUp, "上へ", 20.0, false, has_selection).clicked()
                {
                    self.move_object(1);
                }
            });
        });
    }

    fn object_context_menu(&mut self, ui: &mut egui::Ui, path: &[usize]) {
        let visible = self.doc.object(path).is_none_or(|object| object.visible);
        let locked = self.doc.object(path).is_some_and(|object| object.locked);
        let is_group = self
            .doc
            .object(path)
            .is_some_and(|object| matches!(object.element, Element::Group(_)));
        let expanded = self.expanded.contains(path);
        let can_group = self.selected_child.is_none() && self.selection_indices().len() >= 2;

        if ui.button("前面へ").clicked() {
            self.move_object(1);
            ui.close();
        }
        if ui.button("背面へ").clicked() {
            self.move_object(-1);
            ui.close();
        }
        ui.separator();
        if ui.button("複製").clicked() {
            self.duplicate_selected();
            ui.close();
        }
        if ui.button("削除").clicked() {
            self.delete_selected();
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(can_group, egui::Button::new("グループ化"))
            .clicked()
        {
            self.group_selected();
            ui.close();
        }
        if ui
            .add_enabled(is_group, egui::Button::new("グループ解除"))
            .clicked()
        {
            self.ungroup_selected();
            ui.close();
        }
        if is_group
            && ui
                .button(if expanded {
                    "折りたたむ"
                } else {
                    "展開"
                })
                .clicked()
        {
            if expanded {
                self.expanded.remove(path);
            } else {
                self.expanded.insert(path.to_vec());
            }
            ui.close();
        }
        ui.separator();
        if ui.button(if visible { "非表示" } else { "表示" }).clicked() {
            if let Some(object) = self.doc.object_mut(path) {
                object.visible = !visible;
            }
            self.texture_dirty = true;
            ui.close();
        }
        if ui
            .button(if locked {
                "ロック解除"
            } else {
                "ロック"
            })
            .clicked()
        {
            if let Some(object) = self.doc.object_mut(path) {
                object.locked = !locked;
            }
            ui.close();
        }
        ui.separator();
        if ui.button("プロパティを表示").clicked() {
            self.studio_tab = StudioTab::Properties;
            ui.close();
        }
    }

    fn properties_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut document_changed = false;
                egui::CollapsingHeader::new("プロジェクト / キャンバス")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("プロジェクトサイズ")
                                .small()
                                .color(TEXT_DIM),
                        );
                        ui.horizontal(|ui| {
                            ui.label("幅");
                            document_changed |= ui
                                .add(
                                    egui::DragValue::new(&mut self.doc.width)
                                        .speed(1.0)
                                        .range(16.0..=8000.0)
                                        .fixed_decimals(0)
                                        .suffix(" px"),
                                )
                                .changed();
                            ui.label("高さ");
                            document_changed |= ui
                                .add(
                                    egui::DragValue::new(&mut self.doc.height)
                                        .speed(1.0)
                                        .range(16.0..=8000.0)
                                        .fixed_decimals(0)
                                        .suffix(" px"),
                                )
                                .changed();
                        });

                        ui.label(egui::RichText::new("プリセット").small().color(TEXT_DIM));
                        ui.horizontal_wrapped(|ui| {
                            for (width, height, label) in [
                                (1024.0, 1024.0, "1024×1024"),
                                (512.0, 512.0, "512×512"),
                                (1920.0, 1080.0, "1920×1080"),
                                (1080.0, 1080.0, "1080×1080"),
                                (1080.0, 1920.0, "1080×1920"),
                            ] {
                                if ui.button(label).clicked() {
                                    self.doc.width = width;
                                    self.doc.height = height;
                                    self.fit_pending = true;
                                    document_changed = true;
                                }
                            }
                        });

                        let mut has_background = self.doc.background.is_some();
                        if ui.checkbox(&mut has_background, "背景色").changed() {
                            self.doc.background = if has_background {
                                Some(Rgba::WHITE)
                            } else {
                                None
                            };
                            document_changed = true;
                        }
                        if let Some(background) = self.doc.background.as_mut() {
                            let mut color = background.to_egui();
                            if ui.color_edit_button_srgba(&mut color).changed() {
                                *background = Rgba::from_egui(color);
                                document_changed = true;
                            }
                        }

                        if let Some(path) = &self.project_path {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!("ファイル: {}", path.display()))
                                    .small()
                                    .color(TEXT_DIM),
                            );
                        }
                    });

                if document_changed {
                    self.texture_dirty = true;
                }

                ui.add_space(6.0);
                ui.separator();

                if let Some(path) = self.selected_path() {
                    let mut svg_sources = Vec::new();
                    collect_svg_sources(&self.doc.objects, &mut svg_sources);
                    self.element_inspector(ui, &path, &svg_sources);
                } else {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("オブジェクトを選択してください").color(TEXT_DIM));
                    ui.add_space(8.0);
                    for line in [
                        "クリック: 選択",
                        "ドラッグ: 移動",
                        "ハンドル: サイズ変更",
                        "上部の丸: 回転",
                        "ホイール: ズーム",
                        "中ボタンドラッグ: パン",
                        "Ctrl+Z: 元に戻す",
                        "Delete: 削除",
                    ] {
                        ui.label(egui::RichText::new(line).small().color(TEXT_DIM));
                    }
                }
            });

        if self.pending_ungroup {
            self.pending_ungroup = false;
            self.ungroup_selected();
        }
    }

    fn element_inspector(
        &mut self,
        ui: &mut egui::Ui,
        path: &[usize],
        svg_sources: &[(String, Arc<SvgData>)],
    ) {
        let families = &self.families;
        let Some(object) = self.doc.object_mut(path) else {
            return;
        };
        let mut changed = false;

        ui.horizontal(|ui| {
            ui.label("名前");
            changed |= ui.text_edit_singleline(&mut object.name).changed();
        });
        ui.horizontal(|ui| {
            ui.label("不透明度");
            changed |= ui
                .add(egui::Slider::new(&mut object.opacity, 0.0..=1.0))
                .changed();
        });
        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut object.locked, "ロック").changed();
        });

        let mut shape_kind = object.element.shape_kind();
        if shape_kind.is_some() {
            ui.horizontal(|ui| {
                ui.label("タイプ");
                for kind in ShapeKind::ALL {
                    if ui
                        .selectable_label(shape_kind == Some(kind), kind.label())
                        .clicked()
                    {
                        object.element.convert_shape_to(kind);
                        shape_kind = Some(kind);
                        changed = true;
                    }
                }
            });
        }

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(if shape_kind.is_some() {
                "図形"
            } else {
                object.element.kind_label()
            })
            .strong()
            .color(ACCENT),
        );
        ui.separator();

        changed |= transform_ui(ui, object.element.transform_mut());
        ui.separator();

        match &mut object.element {
            Element::Rect(rect) => {
                changed |= geometry_ui(ui, &mut rect.x, &mut rect.y, &mut rect.w, &mut rect.h);
                ui.horizontal(|ui| {
                    ui.label("角丸");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut rect.radius)
                                .speed(1.0)
                                .range(0.0..=10000.0),
                        )
                        .changed();
                });
                ui.separator();
                changed |= paint_ui(ui, &mut rect.paint);
            }
            Element::Ellipse(ellipse) => {
                changed |= geometry_ui(
                    ui,
                    &mut ellipse.x,
                    &mut ellipse.y,
                    &mut ellipse.w,
                    &mut ellipse.h,
                );
                ui.separator();
                changed |= paint_ui(ui, &mut ellipse.paint);
            }
            Element::Star(star) => {
                changed |= geometry_ui(ui, &mut star.x, &mut star.y, &mut star.w, &mut star.h);
                ui.horizontal(|ui| {
                    ui.label("角の数");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut star.points)
                                .speed(0.2)
                                .range(3..=24),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("内側の比率");
                    changed |= ui
                        .add(egui::Slider::new(&mut star.inner_ratio, 0.1..=0.9).fixed_decimals(2))
                        .changed();
                });
                ui.separator();
                changed |= paint_ui(ui, &mut star.paint);
            }
            Element::Text(text) => {
                ui.label("内容");
                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut text.content)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("フォント");
                    egui::ComboBox::from_id_salt("font_family")
                        .width(180.0)
                        .selected_text(text.family.clone())
                        .show_ui(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(260.0)
                                .show(ui, |ui| {
                                    for family in families.iter() {
                                        let selected = text.family == *family;
                                        if ui.selectable_label(selected, family).clicked() {
                                            text.family = family.clone();
                                            changed = true;
                                            ui.close();
                                        }
                                    }
                                });
                        });
                });

                ui.horizontal(|ui| {
                    ui.label("サイズ");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut text.size)
                                .speed(0.5)
                                .range(4.0..=1000.0),
                        )
                        .changed();
                    changed |= ui.checkbox(&mut text.bold, "太字").changed();
                });

                ui.horizontal(|ui| {
                    ui.label("揃え");
                    for align in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
                        if ui
                            .selectable_label(text.align == align, align.label())
                            .clicked()
                        {
                            text.align = align;
                            changed = true;
                        }
                    }
                });

                let mut wrap = text.wrap_width.is_some();
                if ui.checkbox(&mut wrap, "折り返し").changed() {
                    text.wrap_width = if wrap { Some(400.0) } else { None };
                    changed = true;
                }
                if let Some(width) = text.wrap_width.as_mut() {
                    ui.horizontal(|ui| {
                        ui.label("折り返し幅");
                        changed |= ui
                            .add(egui::DragValue::new(width).speed(1.0).range(10.0..=8000.0))
                            .changed();
                    });
                }

                ui.horizontal(|ui| {
                    ui.label("色");
                    let mut color = text.color.to_egui();
                    if ui.color_edit_button_srgba(&mut color).changed() {
                        text.color = Rgba::from_egui(color);
                        changed = true;
                    }
                });

                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("X は文字の基準位置です（揃えで左右に広がります）")
                        .small()
                        .color(TEXT_DIM),
                );
                ui.horizontal(|ui| {
                    ui.label("X");
                    changed |= ui
                        .add(egui::DragValue::new(&mut text.x).speed(1.0))
                        .changed();
                    ui.label("Y");
                    changed |= ui
                        .add(egui::DragValue::new(&mut text.y).speed(1.0))
                        .changed();
                });
            }
            Element::Path(path) => {
                changed |= geometry_ui(ui, &mut path.x, &mut path.y, &mut path.w, &mut path.h);
                ui.horizontal(|ui| {
                    ui.label(format!("パスコマンド数: {}", path.commands.len()));
                });
                changed |= ui
                    .checkbox(&mut path.even_odd, "偶奇規則 (even-odd)")
                    .changed();
                ui.separator();
                changed |= paint_ui(ui, &mut path.paint);
            }
            Element::Image(image) => {
                changed |= geometry_ui(ui, &mut image.x, &mut image.y, &mut image.w, &mut image.h);
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} ({}×{} px)",
                        image.data.name, image.data.width, image.data.height
                    ))
                    .small()
                    .color(TEXT_DIM),
                );
            }
            Element::Svg(svg) => {
                changed |= geometry_ui(ui, &mut svg.x, &mut svg.y, &mut svg.w, &mut svg.h);
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "SVG ({}×{} units)",
                        svg.data.width.round(),
                        svg.data.height.round()
                    ))
                    .small()
                    .color(TEXT_DIM),
                );
            }
            Element::Group(group) => {
                ui.label(
                    egui::RichText::new(format!("子オブジェクト: {} 個", group.children.len()))
                        .color(TEXT_DIM),
                );
                if ui.button("グループ解除").clicked() {
                    // Handled after the inspector borrow ends via a pending action.
                    self.pending_ungroup = true;
                    changed = true;
                }
            }
        }

        ui.separator();
        let mut activate_mask = None;
        changed |= Self::effect_stack_ui(ui, &mut object.effects, svg_sources, &mut activate_mask);
        if let Some(index) = activate_mask {
            self.mask_edit = Some((path.to_vec(), index));
        }

        if changed {
            self.texture_dirty = true;
        }
    }

    fn effect_stack_ui(
        ui: &mut egui::Ui,
        effects: &mut Vec<Effect>,
        svg_sources: &[(String, Arc<SvgData>)],
        activate_mask: &mut Option<usize>,
    ) -> bool {
        let mut changed = false;
        egui::CollapsingHeader::new("エフェクト")
            .default_open(true)
            .show(ui, |ui| {
                let mut remove = None;
                for (index, effect) in effects.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut effect.enabled, "").changed();
                        ui.label(egui::RichText::new(effect.kind.label()).strong().size(11.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button_size(
                                ui,
                                Icon::Trash,
                                "エフェクトを削除",
                                16.0,
                                false,
                                true,
                            )
                            .clicked()
                            {
                                remove = Some(index);
                            }
                        });
                    });
                    changed |= Self::effect_params_ui(
                        ui,
                        &mut effect.kind,
                        index,
                        svg_sources,
                        activate_mask,
                    );
                    ui.separator();
                }
                if let Some(index) = remove {
                    effects.remove(index);
                    changed = true;
                }
                if effects.is_empty() {
                    ui.label(
                        egui::RichText::new("エフェクトはありません")
                            .small()
                            .color(TEXT_DIM),
                    );
                }
                ui.menu_button("＋ エフェクトを追加", |ui| {
                    for (label, effect) in [
                        ("色調補正", Effect::color_adjust()),
                        ("モノクロ", Effect::monochrome()),
                        ("反転", Effect::invert()),
                        ("前景塗りつぶし", Effect::foreground_fill()),
                        ("部分色変更", Effect::partial_color()),
                        ("ドロップシャドウ", Effect::drop_shadow()),
                    ] {
                        if ui.button(label).clicked() {
                            let is_partial = matches!(effect.kind, EffectKind::PartialColor { .. });
                            effects.push(effect);
                            if is_partial {
                                *activate_mask = Some(effects.len() - 1);
                            }
                            changed = true;
                            ui.close();
                        }
                    }
                });
            });
        changed
    }

    fn effect_params_ui(
        ui: &mut egui::Ui,
        kind: &mut EffectKind,
        index: usize,
        svg_sources: &[(String, Arc<SvgData>)],
        activate_mask: &mut Option<usize>,
    ) -> bool {
        let mut changed = false;
        match kind {
            EffectKind::ColorAdjust {
                brightness,
                contrast,
                saturation,
                hue,
            } => {
                for (label, value, range) in [
                    ("明るさ", brightness, -1.0..=1.0),
                    ("コントラスト", contrast, -1.0..=1.0),
                    ("彩度", saturation, 0.0..=2.0),
                    ("色相", hue, 0.0..=360.0),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(label).size(10.0).color(TEXT_DIM));
                        changed |= ui
                            .add(
                                egui::Slider::new(value, range)
                                    .fixed_decimals(2)
                                    .show_value(true),
                            )
                            .changed();
                    });
                }
            }
            EffectKind::Monochrome { amount } | EffectKind::Invert { amount } => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("強さ").size(10.0).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::Slider::new(amount, 0.0..=1.0)
                                .fixed_decimals(2)
                                .show_value(true),
                        )
                        .changed();
                });
            }
            EffectKind::ForegroundFill {
                color,
                opacity,
                blend,
                brush_only,
            } => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("色").size(10.0).color(TEXT_DIM));
                    let mut egui_color = color.to_egui();
                    if ui.color_edit_button_srgba(&mut egui_color).changed() {
                        *color = Rgba::from_egui(egui_color);
                        changed = true;
                    }
                    ui.label(egui::RichText::new("不透明度").size(10.0).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::Slider::new(opacity, 0.0..=1.0)
                                .fixed_decimals(2)
                                .show_value(true),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("合成モード").size(10.0).color(TEXT_DIM));
                    egui::ComboBox::from_id_salt(("foreground_fill_blend", index))
                        .selected_text(blend.label())
                        .show_ui(ui, |ui| {
                            for mode in BlendMode::ALL {
                                if ui.selectable_label(*blend == mode, mode.label()).clicked() {
                                    *blend = mode;
                                    changed = true;
                                }
                            }
                        });
                });
                changed |= ui.checkbox(brush_only, "模様のみ").changed();
                ui.label(
                    egui::RichText::new("オブジェクトの形で前面を塗りつぶします")
                        .small()
                        .color(TEXT_DIM),
                );
            }
            EffectKind::PartialColor {
                color,
                opacity,
                blend,
                mask,
            } => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("色").size(10.0).color(TEXT_DIM));
                    let mut egui_color = color.to_egui();
                    if ui.color_edit_button_srgba(&mut egui_color).changed() {
                        *color = Rgba::from_egui(egui_color);
                        changed = true;
                    }
                    ui.label(egui::RichText::new("不透明度").size(10.0).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::Slider::new(opacity, 0.0..=1.0)
                                .fixed_decimals(2)
                                .show_value(true),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("合成モード").size(10.0).color(TEXT_DIM));
                    egui::ComboBox::from_id_salt(("partial_color_blend", index))
                        .selected_text(blend.label())
                        .show_ui(ui, |ui| {
                            for mode in BlendMode::ALL {
                                if ui.selectable_label(*blend == mode, mode.label()).clicked() {
                                    *blend = mode;
                                    changed = true;
                                }
                            }
                        });
                    if ui.button("マスクを編集").clicked() {
                        *activate_mask = Some(index);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("マスク").size(10.0).color(TEXT_DIM));
                    egui::ComboBox::from_id_salt(("partial_color_mask_kind", index))
                        .selected_text(mask.kind.label())
                        .show_ui(ui, |ui| {
                            for kind in MaskKind::ALL {
                                if ui
                                    .selectable_label(mask.kind == kind, kind.label())
                                    .clicked()
                                {
                                    mask.kind = kind;
                                    changed = true;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("X").size(9.5).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut mask.x)
                                .speed(0.005)
                                .range(-1.0..=2.0)
                                .fixed_decimals(2),
                        )
                        .changed();
                    ui.label(egui::RichText::new("Y").size(9.5).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut mask.y)
                                .speed(0.005)
                                .range(-1.0..=2.0)
                                .fixed_decimals(2),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("幅").size(9.5).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut mask.w)
                                .speed(0.005)
                                .range(0.01..=3.0)
                                .fixed_decimals(2),
                        )
                        .changed();
                    ui.label(egui::RichText::new("高さ").size(9.5).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut mask.h)
                                .speed(0.005)
                                .range(0.01..=3.0)
                                .fixed_decimals(2),
                        )
                        .changed();
                    ui.label(egui::RichText::new("角度").size(9.5).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut mask.rotation)
                                .speed(0.5)
                                .suffix("°"),
                        )
                        .changed();
                });
                if mask.kind == MaskKind::Star {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("角").size(9.5).color(TEXT_DIM));
                        changed |= ui
                            .add(egui::DragValue::new(&mut mask.points).range(3..=24))
                            .changed();
                        ui.label(egui::RichText::new("内側").size(9.5).color(TEXT_DIM));
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut mask.inner_ratio, 0.1..=0.9)
                                    .fixed_decimals(2),
                            )
                            .changed();
                    });
                }
                if mask.kind == MaskKind::Svg {
                    if svg_sources.is_empty() {
                        ui.label(
                            egui::RichText::new("SVG図形を追加するとマスクに使えます")
                                .small()
                                .color(TEXT_DIM),
                        );
                    } else {
                        let selected = mask
                            .svg
                            .as_ref()
                            .and_then(|data| {
                                svg_sources
                                    .iter()
                                    .find(|(_, source)| {
                                        Arc::ptr_eq(source, data) || source.source == data.source
                                    })
                                    .map(|(name, _)| name.clone())
                            })
                            .unwrap_or_else(|| "選択...".to_owned());
                        egui::ComboBox::from_id_salt(("partial_color_svg", index))
                            .selected_text(selected)
                            .show_ui(ui, |ui| {
                                for (name, data) in svg_sources {
                                    let selected = mask.svg.as_ref().is_some_and(|current| {
                                        Arc::ptr_eq(current, data) || current.source == data.source
                                    });
                                    if ui.selectable_label(selected, name).clicked() {
                                        mask.svg = Some(data.clone());
                                        changed = true;
                                    }
                                }
                            });
                    }
                }
                ui.label(
                    egui::RichText::new("オブジェクトのマスク内だけ色を変えます")
                        .small()
                        .color(TEXT_DIM),
                );
            }
            EffectKind::DropShadow {
                color,
                offset_x,
                offset_y,
                opacity,
            } => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("色").size(10.0).color(TEXT_DIM));
                    let mut egui_color = color.to_egui();
                    if ui.color_edit_button_srgba(&mut egui_color).changed() {
                        *color = Rgba::from_egui(egui_color);
                        changed = true;
                    }
                    changed |= context_drag(ui, "X", offset_x, 42.0, "");
                    changed |= context_drag(ui, "Y", offset_y, 42.0, "");
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("不透明度").size(10.0).color(TEXT_DIM));
                    changed |= ui
                        .add(
                            egui::Slider::new(opacity, 0.0..=1.0)
                                .fixed_decimals(2)
                                .show_value(true),
                        )
                        .changed();
                });
            }
        }
        changed
    }

    fn open_file_dialog(&mut self, action: FileAction) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let kind = match action {
                FileAction::OpenProject => Some(crate::picker::OpenKind::Project),
                FileAction::ImportSvg => Some(crate::picker::OpenKind::Svg),
                FileAction::ImportSvgShape => Some(crate::picker::OpenKind::SvgShape),
                FileAction::ImportImage => Some(crate::picker::OpenKind::Image),
                FileAction::ImportFont => Some(crate::picker::OpenKind::Font),
                FileAction::SaveProject => None,
            };
            if let Some(kind) = kind {
                match crate::picker::open(kind) {
                    Ok(()) => self.status = "ファイルを選択してください".to_owned(),
                    Err(error) => self.status = error,
                }
                return;
            }
        }
        let start = match action {
            FileAction::SaveProject => self
                .project_path
                .clone()
                .or_else(|| Some(self.last_dir.clone())),
            _ => Some(self.last_dir.clone()),
        };
        let default_name = match action {
            FileAction::SaveProject => self
                .project_path
                .as_deref()
                .map(filedialog::project_file_name)
                .unwrap_or_else(filedialog::default_project_name),
            _ => String::new(),
        };
        self.file_dialog = Some(FileDialog::new(action, start.as_deref(), default_name));
    }

    fn show_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.file_dialog.take() else {
            return;
        };
        let action = dialog.action;
        let confirmed = dialog.show(ctx);
        if let Some(path) = confirmed {
            self.perform_file_action(action, &path, ctx);
        } else if dialog.open {
            self.file_dialog = Some(dialog);
        }
    }

    fn perform_file_action(&mut self, action: FileAction, path: &Path, ctx: &egui::Context) {
        if let Some(parent) = path.parent()
            && parent.is_dir()
        {
            self.last_dir = parent.to_path_buf();
        }
        match action {
            FileAction::OpenProject => self.open_project(path),
            FileAction::SaveProject => self.save_project_to(path),
            FileAction::ImportSvg => self.import_svg(path),
            FileAction::ImportSvgShape => self.import_svg_shape(path),
            FileAction::ImportImage => self.import_image(path),
            FileAction::ImportFont => self.install_font(path, ctx),
        }
    }

    fn refresh_font_families(&mut self) {
        self.families = self.engine.families();
        if !self
            .families
            .iter()
            .any(|family| family.eq_ignore_ascii_case(&self.default_family))
        {
            self.default_family = pick_default_family(&self.families);
        }
    }

    fn install_font(&mut self, path: &Path, ctx: &egui::Context) {
        match crate::fonts::install(path) {
            Ok(destination) => {
                self.reload_fonts(ctx);
                self.status = format!(
                    "フォントを追加しました: {}",
                    crate::fonts::display_name(&destination)
                );
            }
            Err(error) => self.status = error,
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn install_font_bytes(&mut self, name: &str, bytes: &[u8], ctx: &egui::Context) {
        match crate::fonts::install_bytes(name, bytes) {
            Ok(destination) => {
                self.reload_fonts(ctx);
                self.status = format!(
                    "フォントを追加しました: {}",
                    crate::fonts::display_name(&destination)
                );
            }
            Err(error) => self.status = error,
        }
    }

    fn reload_fonts(&mut self, ctx: &egui::Context) {
        self.engine = TextEngine::new();
        self.refresh_font_families();
        self.texture_dirty = true;
        install_japanese_font(ctx);
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn poll_mobile_picker(&mut self, ctx: &egui::Context) {
        if let Some(event) = crate::picker::take_event() {
            match event {
                crate::picker::PickerEvent::Opened { kind, name, bytes } => match kind {
                    crate::picker::OpenKind::Project => self.open_project_bytes(&name, &bytes),
                    crate::picker::OpenKind::Svg => self.import_svg_bytes(&name, &bytes),
                    crate::picker::OpenKind::SvgShape => self.import_svg_shape_bytes(&name, &bytes),
                    crate::picker::OpenKind::Image => self.import_image_bytes(&name, &bytes),
                    crate::picker::OpenKind::Font => self.install_font_bytes(&name, &bytes, ctx),
                },
                crate::picker::PickerEvent::Saved { kind, name } => match kind {
                    crate::picker::SaveKind::Project => {
                        self.project_path = Some(PathBuf::from(&name));
                        self.dirty = false;
                        self.last_autosave = 0.0;
                        self.remove_autosave();
                        self.status = format!("プロジェクトを保存しました: {name}");
                    }
                    crate::picker::SaveKind::Png => {
                        self.status = format!("PNG を書き出しました: {name}");
                    }
                    crate::picker::SaveKind::Svg => {
                        self.status = format!("SVG を書き出しました: {name}");
                    }
                },
                crate::picker::PickerEvent::Error(error) => self.status = error,
                crate::picker::PickerEvent::Cancelled => {
                    self.status = "ファイル選択をキャンセルしました".to_owned();
                }
            }
        }
    }

    fn remove_font(&mut self, path: &Path, ctx: &egui::Context) {
        match crate::fonts::remove(path) {
            Ok(()) => {
                self.reload_fonts(ctx);
                self.status = format!(
                    "フォントを削除しました: {}",
                    crate::fonts::display_name(path)
                );
            }
            Err(error) => self.status = error,
        }
    }

    fn show_font_manager(&mut self, ctx: &egui::Context) {
        if !self.show_fonts {
            return;
        }
        let mut open = self.show_fonts;
        let fonts = crate::fonts::installed_font_files();
        let directory = platform::fonts_dir();
        let width = if platform::is_mobile() { 320.0 } else { 480.0 };

        egui::Window::new("フォント管理")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(width)
            .show(ctx, |ui| {
                ui.label("追加したフォントはプロジェクトのフォント一覧に表示されます。");
                ui.label(
                    egui::RichText::new(format!("保存先: {}", directory.display()))
                        .small()
                        .color(TEXT_DIM),
                );
                if ui.button("フォントを追加...").clicked() {
                    self.open_file_dialog(FileAction::ImportFont);
                }
                ui.separator();
                if fonts.is_empty() {
                    ui.label(
                        egui::RichText::new("追加されたフォントはありません")
                            .small()
                            .color(TEXT_DIM),
                    );
                } else {
                    let mut remove = None;
                    for path in &fonts {
                        ui.horizontal(|ui| {
                            ui.label(crate::fonts::display_name(path));
                            if ui.button("削除").clicked() {
                                remove = Some(path.clone());
                            }
                        });
                    }
                    if let Some(path) = remove {
                        self.remove_font(&path, ctx);
                    }
                }
            });
        self.show_fonts = open;
    }

    fn save_project(&mut self, save_as: bool) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let _ = save_as;
            self.save_project_mobile();
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            if !save_as && let Some(path) = self.project_path.clone() {
                self.save_project_to(&path);
                return;
            }
            self.open_file_dialog(FileAction::SaveProject);
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn save_project_mobile(&mut self) {
        let mut name = self
            .project_path
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(filedialog::default_project_name);
        if !name.to_lowercase().ends_with(".0vk") {
            name.push_str(".0vk");
        }

        match crate::project::encode(&self.doc) {
            Ok(bytes) => match crate::picker::save(crate::picker::SaveKind::Project, &name, &bytes)
            {
                Ok(()) => {
                    self.status = "プロジェクトの保存先を選択してください".to_owned();
                }
                Err(error) => self.status = error,
            },
            Err(error) => self.status = error,
        }
    }

    fn remove_autosave(&mut self) {
        let _ = std::fs::remove_file(&self.autosave_path);
    }

    fn maybe_autosave(&mut self, ctx: &egui::Context) {
        if !self.autosave_enabled || !self.dirty {
            return;
        }
        let now = ctx.input(|input| input.time);
        if now - self.last_autosave < 15.0 {
            return;
        }
        if crate::project::save(&self.doc, &self.autosave_path).is_ok() {
            self.last_autosave = now;
        }
    }

    fn restore_autosave(&mut self) {
        let path = self.autosave_path.clone();
        match crate::project::load(&path) {
            Ok(doc) => {
                self.doc = doc;
                self.selected = None;
                self.selected_child = None;
                self.extra_selected.clear();
                self.expanded.clear();
                self.drag = None;
                self.fit_pending = true;
                self.texture_dirty = true;
                self.project_path = None;
                self.reset_history();
                self.dirty = true;
                self.status = "自動保存から復元しました。名前を付けて保存してください".to_owned();
            }
            Err(error) => self.status = error,
        }
    }

    fn save_project_to(&mut self, path: &Path) {
        match crate::project::save(&self.doc, path) {
            Ok(()) => {
                self.project_path = Some(path.to_path_buf());
                self.dirty = false;
                self.last_autosave = 0.0;
                self.remove_autosave();
                self.status = format!("プロジェクトを保存しました: {}", path.display());
            }
            Err(error) => self.status = error,
        }
    }

    fn open_project(&mut self, path: &Path) {
        match crate::project::load(path) {
            Ok(doc) => {
                let status = format!("プロジェクトを開きました: {}", path.display());
                self.apply_opened_project(doc, Some(path.to_path_buf()), status);
            }
            Err(error) => self.status = error,
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn open_project_bytes(&mut self, name: &str, bytes: &[u8]) {
        match crate::project::decode(bytes) {
            Ok(doc) => {
                let status = format!("プロジェクトを開きました: {name}");
                self.apply_opened_project(doc, Some(PathBuf::from(name)), status);
            }
            Err(error) => self.status = error,
        }
    }

    fn apply_opened_project(
        &mut self,
        doc: Document,
        project_path: Option<PathBuf>,
        status: String,
    ) {
        self.doc = doc;
        self.selected = None;
        self.selected_child = None;
        self.extra_selected.clear();
        self.expanded.clear();
        self.drag = None;
        self.fit_pending = true;
        self.texture_dirty = true;
        self.project_path = project_path;
        self.reset_history();
        self.dirty = false;
        self.remove_autosave();
        self.status = status;
    }

    fn import_svg(&mut self, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("SVG を読めません: {error}");
                return;
            }
        };
        self.import_svg_bytes(&path.to_string_lossy(), &bytes);
    }

    fn import_svg_bytes(&mut self, file_name: &str, bytes: &[u8]) {
        match crate::import::import_svg(bytes, self.doc.width, self.doc.height) {
            Ok(mut imported) => {
                let count = imported.objects.len();
                let skipped = imported.skipped;
                let rasterized = imported.rasterized;
                if rasterized
                    && let Some(stem) = Path::new(file_name).file_stem()
                    && let Some(object) = imported.objects.first_mut()
                {
                    object.name = format!("{} (画像)", stem.to_string_lossy());
                }
                self.doc.objects.extend(imported.objects);
                if count > 0 {
                    self.selected = Some(self.doc.objects.len() - 1);
                }
                self.texture_dirty = true;
                if rasterized {
                    self.status =
                        "複雑な SVG のため、画像オブジェクトとして読み込みました".to_owned();
                } else {
                    let mut status = format!("SVG から {count} 図形を読み込みました");
                    if skipped > 0 {
                        status.push_str(&format!("（{skipped} 要素は未対応）"));
                    }
                    self.status = status;
                }
            }
            Err(error) => self.status = error,
        }
    }

    fn import_svg_shape(&mut self, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("SVG を読めません: {error}");
                return;
            }
        };
        self.import_svg_shape_bytes(&path.to_string_lossy(), &bytes);
    }

    fn import_svg_shape_bytes(&mut self, file_name: &str, bytes: &[u8]) {
        let name = Path::new(file_name)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "SVG".to_owned());
        match crate::import::import_svg_shape(bytes, &name, self.doc.width, self.doc.height) {
            Ok(object) => {
                self.doc.objects.push(object);
                self.selected = Some(self.doc.objects.len() - 1);
                self.selected_child = None;
                self.extra_selected.clear();
                self.texture_dirty = true;
                self.status = format!("SVG 図形を配置しました: {name}");
            }
            Err(error) => self.status = error,
        }
    }

    fn import_image(&mut self, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.status = format!("画像を読めません: {error}");
                return;
            }
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "画像".to_owned());
        self.import_image_bytes(&name, &bytes);
    }

    fn import_image_bytes(&mut self, name: &str, bytes: &[u8]) {
        match crate::import::import_image(bytes, name, self.doc.width, self.doc.height) {
            Ok(object) => {
                self.doc.objects.push(object);
                self.selected = Some(self.doc.objects.len() - 1);
                self.texture_dirty = true;
                self.status = format!("画像を読み込みました: {name}");
            }
            Err(error) => self.status = error,
        }
    }

    fn show_shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.show_shortcuts {
            return;
        }
        let mut open = self.show_shortcuts;
        egui::Window::new("ショートカット")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                for (keys, action) in [
                    ("Ctrl+N", "新規"),
                    ("Ctrl+O", "プロジェクトを開く"),
                    ("Ctrl+S", "保存"),
                    ("Ctrl+Shift+S", "名前を付けて保存"),
                    ("Ctrl+Z", "元に戻す"),
                    ("Ctrl+Shift+Z / Ctrl+Y", "やり直す"),
                    ("Ctrl+D", "オブジェクトを複製"),
                    ("Delete", "オブジェクトを削除"),
                    ("矢印キー (Shift で 10px)", "選択要素を移動"),
                    ("Ctrl+E", "PNG と SVG を書き出し"),
                    ("Esc", "選択解除"),
                    ("ホイール", "ズーム"),
                    ("中ボタンドラッグ", "パン"),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(keys).monospace().strong());
                        ui.label(action);
                    });
                }
            });
        self.show_shortcuts = open;
    }

    fn show_about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut open = self.show_about;
        egui::Window::new("DragonDaughter について")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("DragonDaughter");
                ui.label("バージョン 0.1.0 — ロゴエディタ");
                ui.add_space(4.0);
                ui.label("egui / tiny-skia / cosmic-text / usvg");
                ui.label("プロジェクト: .0vk (JSON + 埋め込み画像)");
            });
        self.show_about = open;
    }

    fn insert_object_from_tool(&mut self, tool: Tool, bounds: Bounds) {
        let label = tool.short_label();
        let count = self
            .doc
            .objects
            .iter()
            .filter(|object| object.element.kind_label() == label)
            .count();
        let name = format!("{} {}", label, count + 1);
        let element = self.new_element(tool, bounds);
        self.doc.objects.push(Object {
            name: name.clone(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element,
        });
        self.selected = Some(self.doc.objects.len() - 1);
        self.selected_child = None;
        self.extra_selected.clear();
        self.texture_dirty = true;
        self.status = format!("{name} を作成しました");
        if platform::is_mobile() && tool == Tool::Shape {
            self.set_tool(Tool::Select);
        }
    }

    fn insert_default_shape_at(&mut self, tool: Tool, point: Pos2) {
        if tool != Tool::Shape {
            return;
        }
        let (w, h) = match self.shape_kind {
            ShapeKind::Rect => (180.0, 120.0),
            ShapeKind::Ellipse => (160.0, 160.0),
            ShapeKind::Star => (180.0, 180.0),
        };
        self.insert_object_from_tool(
            tool,
            Bounds::new(point.x - w / 2.0, point.y - h / 2.0, w, h),
        );
    }

    fn insert_text_at(&mut self, point: Pos2) {
        let size = self.tool_text_size;
        self.insert_object_from_tool(
            Tool::Text,
            Bounds::new(point.x, point.y - size, 300.0, size),
        );
        self.set_tool(Tool::Select);
    }

    fn mobile_tap(&mut self, pointer: Pos2, view: View, canvas_rect: Rect) {
        let doc_point = view.to_doc(pointer);
        match self.tool {
            Tool::Select => {
                self.selected_child = None;
                self.selected = self.hit_test(doc_point);
                self.extra_selected.clear();
            }
            Tool::Shape => self.insert_default_shape_at(self.tool, doc_point),
            Tool::Text => self.insert_text_at(doc_point),
            Tool::Zoom => self.zoom_at(pointer, 1.25, canvas_rect),
            Tool::Hand => {}
        }
    }

    fn finish_draw_preview(&mut self) {
        let Some(draw) = self.draw_preview.take() else {
            return;
        };
        let left = draw.start.x.min(draw.current.x);
        let top = draw.start.y.min(draw.current.y);
        let width = (draw.start.x - draw.current.x).abs();
        let height = (draw.start.y - draw.current.y).abs();
        if width < 2.0 || height < 2.0 {
            self.insert_default_shape_at(self.tool, draw.start);
        } else {
            self.insert_object_from_tool(self.tool, Bounds::new(left, top, width, height));
        }
    }

    fn zoom_at(&mut self, pointer: Pos2, factor: f32, canvas_rect: Rect) {
        let old_zoom = self.zoom;
        let new_zoom = (old_zoom * factor).clamp(0.05, 32.0);
        if (new_zoom - old_zoom).abs() <= 1e-4 {
            return;
        }
        let doc_center = pos2(self.doc.width / 2.0, self.doc.height / 2.0);
        let center = canvas_rect.center() + self.pan;
        let doc_point = (pointer - center) / old_zoom + doc_center.to_vec2();
        self.zoom = new_zoom;
        self.pan = pointer - canvas_rect.center() - (doc_point - doc_center.to_vec2()) * new_zoom;
        self.texture_dirty = true;
    }

    fn snap_move(
        &mut self,
        bounds: Bounds,
        transform: &Transform,
        dx: f32,
        dy: f32,
    ) -> (f32, f32, Vec<Guide>) {
        if !self.snap_enabled {
            return (dx, dy, Vec::new());
        }
        let threshold = 6.0 / self.zoom;
        let source = transformed_aabb(bounds, transform);
        let target = Bounds::new(source.x + dx, source.y + dy, source.w, source.h);

        let mut candidates_x = vec![0.0, self.doc.width / 2.0, self.doc.width];
        let mut candidates_y = vec![0.0, self.doc.height / 2.0, self.doc.height];

        for index in 0..self.doc.objects.len() {
            if Some(index) == self.selected {
                continue;
            }
            let object = &self.doc.objects[index];
            if !object.visible {
                continue;
            }
            let element = &object.element;
            let aabb = transformed_aabb(element.bounds(&mut self.engine), element.transform());
            candidates_x.push(aabb.x);
            candidates_x.push(aabb.center().x);
            candidates_x.push(aabb.right());
            candidates_y.push(aabb.y);
            candidates_y.push(aabb.center().y);
            candidates_y.push(aabb.bottom());
        }

        let mut best_x: Option<(f32, f32)> = None;
        for candidate in candidates_x {
            for edge in [target.x, target.center().x, target.right()] {
                let delta = candidate - edge;
                if delta.abs() <= threshold
                    && best_x.is_none_or(|(best, _)| delta.abs() < best.abs())
                {
                    best_x = Some((delta, candidate));
                }
            }
        }
        let mut best_y: Option<(f32, f32)> = None;
        for candidate in candidates_y {
            for edge in [target.y, target.center().y, target.bottom()] {
                let delta = candidate - edge;
                if delta.abs() <= threshold
                    && best_y.is_none_or(|(best, _)| delta.abs() < best.abs())
                {
                    best_y = Some((delta, candidate));
                }
            }
        }

        let mut guides = Vec::new();
        if let Some((delta, position)) = best_x {
            guides.push(Guide {
                vertical: true,
                position,
            });
            if let Some((delta_y, position_y)) = best_y {
                guides.push(Guide {
                    vertical: false,
                    position: position_y,
                });
                return (dx + delta, dy + delta_y, guides);
            }
            return (dx + delta, dy, guides);
        }
        if let Some((delta, position)) = best_y {
            guides.push(Guide {
                vertical: false,
                position,
            });
            return (dx, dy + delta, guides);
        }

        (dx, dy, guides)
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let cursor = self
                .cursor_doc
                .map(|point| format!("X: {:.0}   Y: {:.0}", point.x, point.y))
                .unwrap_or_else(|| "X: –   Y: –".to_owned());
            ui.label(egui::RichText::new(cursor).small().color(TEXT_DIM));
            ui.separator();
            ui.label(
                egui::RichText::new(format!(
                    "{} × {} px",
                    self.doc.width as i32, self.doc.height as i32
                ))
                .small()
                .color(TEXT_DIM),
            );
            if let Some((bounds, _, _)) = self.selection_info() {
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("選択: {:.0} × {:.0} px", bounds.w, bounds.h))
                        .small()
                        .color(TEXT_DIM),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.status.is_empty() {
                    ui.label(egui::RichText::new(&self.status).small().color(OK_GREEN));
                }
                ui.separator();
                if ui.button("フィット").clicked() {
                    self.fit_pending = true;
                }
                if ui.button("＋").on_hover_text("拡大").clicked() {
                    self.zoom_by(1.25);
                }
                egui::ComboBox::from_id_salt("zoom_presets")
                    .width(58.0)
                    .selected_text(format!("{:.0}%", self.zoom * 100.0))
                    .show_ui(ui, |ui| {
                        for preset in [25u32, 50, 75, 100, 150, 200, 400] {
                            let selected = (self.zoom * 100.0 - preset as f32).abs() < 0.5;
                            if ui
                                .selectable_label(selected, format!("{preset}%"))
                                .clicked()
                            {
                                self.zoom = preset as f32 / 100.0;
                                self.texture_dirty = true;
                                ui.close();
                            }
                        }
                    });
                if ui.button("－").on_hover_text("縮小").clicked() {
                    self.zoom_by(1.0 / 1.25);
                }
            });
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !platform::is_mobile() {
            self.document_tab_bar(ui);
            ui.add_space(1.0);
        }

        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }

        let ruler = if self.show_rulers { 20.0 } else { 0.0 };
        let canvas_rect =
            Rect::from_min_max(pos2(rect.left() + ruler, rect.top() + ruler), rect.max);
        if canvas_rect.width() < 2.0 || canvas_rect.height() < 2.0 {
            return;
        }

        if self.fit_pending {
            let padding = if platform::is_mobile() { 32.0 } else { 72.0 };
            let zoom_x = (canvas_rect.width() - padding).max(50.0) / self.doc.width.max(1.0);
            let zoom_y = (canvas_rect.height() - padding).max(50.0) / self.doc.height.max(1.0);
            self.zoom = zoom_x.min(zoom_y).clamp(0.05, 8.0);
            self.pan = Vec2::ZERO;
            self.fit_pending = false;
            self.texture_dirty = true;
        }

        let pointer_down = ui.input(|input| input.pointer.any_down());
        let pointer_released = self.last_pointer_down && !pointer_down;
        let mut hover_pointer = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .filter(|pointer| canvas_rect.contains(*pointer));
        if let Some(pointer) = hover_pointer {
            self.last_canvas_pointer = Some(pointer);
        } else if pointer_down || pointer_released {
            hover_pointer = self
                .last_canvas_pointer
                .filter(|pointer| canvas_rect.contains(*pointer));
        }
        if pointer_down && (hover_pointer.is_some() || response.contains_pointer()) {
            self.canvas_pointer_active = true;
        }
        let canvas_release = pointer_released && self.canvas_pointer_active;

        if let Some(pointer) = hover_pointer {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > 0.1 {
                let factor = (scroll * 0.0015).exp();
                self.zoom_at(pointer, factor, canvas_rect);
            }
        }

        if let Some(multi) = ui.input(|input| input.multi_touch())
            && canvas_rect.contains(multi.center_pos)
        {
            self.pan += multi.translation_delta;
            if (multi.zoom_delta - 1.0).abs() > 0.001 {
                self.zoom_at(multi.center_pos, multi.zoom_delta, canvas_rect);
            }
        } else {
            let pinch = ui.input(|input| input.zoom_delta());
            if (pinch - 1.0).abs() > 0.001 && response.contains_pointer() {
                let center = response
                    .interact_pointer_pos()
                    .or_else(|| response.hover_pos())
                    .unwrap_or(canvas_rect.center());
                if canvas_rect.contains(center) {
                    self.zoom_at(center, pinch, canvas_rect);
                }
            }
        }

        let space_down = ui.input(|input| input.key_down(Key::Space));
        let panning = response.dragged_by(PointerButton::Middle)
            || ((self.tool == Tool::Hand || space_down)
                && response.dragged_by(PointerButton::Primary));
        if panning {
            self.pan += response.drag_delta();
        }

        let art_size = vec2(self.doc.width * self.zoom, self.doc.height * self.zoom);
        let art_rect = Rect::from_center_size(canvas_rect.center() + self.pan, art_size);
        let view = View {
            art_rect,
            zoom: self.zoom,
        };
        self.cursor_doc = hover_pointer.map(|pointer| view.to_doc(pointer));

        let allow_tool_input = !space_down && hover_pointer.is_some() && !panning;
        let was_dragging = self.drag.is_some() || self.mask_drag.is_some();
        let was_drawing = self.draw_preview.is_some();
        if allow_tool_input {
            let pointer = hover_pointer.unwrap();
            let doc_point = view.to_doc(pointer);

            match self.tool {
                Tool::Select => {
                    if response.drag_started_by(PointerButton::Primary) {
                        self.guides.clear();
                        if !self.begin_mask_drag(pointer, view) {
                            self.begin_drag(pointer, view);
                        }
                    }
                    if response.dragged_by(PointerButton::Primary) {
                        let snap = ui.input(|input| input.modifiers.shift);
                        if !self.mask_drag_to(pointer, view, snap) {
                            self.drag_to(pointer, view, snap);
                        }
                    }
                    if response.drag_stopped_by(PointerButton::Primary) {
                        self.drag = None;
                        self.mask_drag = None;
                        self.guides.clear();
                    }
                    if response.clicked() {
                        let hit = self.hit_test(doc_point);
                        self.selected_child = None;
                        let command = ui.input(|input| input.modifiers.command);
                        if command {
                            if let Some(index) = hit {
                                if self.selected.is_none() {
                                    self.selected = Some(index);
                                } else if self.selected == Some(index) {
                                    if let Some(next) = self.extra_selected.pop() {
                                        self.selected = Some(next);
                                    } else {
                                        self.selected = None;
                                    }
                                } else if self.extra_selected.contains(&index) {
                                    self.extra_selected.retain(|i| *i != index);
                                } else {
                                    self.extra_selected.push(index);
                                }
                            }
                        } else {
                            self.selected = hit;
                            self.extra_selected.clear();
                        }
                    }
                }
                Tool::Shape => {
                    if response.drag_started_by(PointerButton::Primary) {
                        self.selected = None;
                        self.guides.clear();
                        self.draw_preview = Some(DrawState {
                            start: doc_point,
                            current: doc_point,
                        });
                    }
                    if response.dragged_by(PointerButton::Primary)
                        && let Some(draw) = self.draw_preview.as_mut()
                    {
                        draw.current = doc_point;
                    }
                    if response.drag_stopped_by(PointerButton::Primary) {
                        self.finish_draw_preview();
                    }
                    if response.clicked() {
                        self.insert_default_shape_at(self.tool, doc_point);
                    }
                }
                Tool::Text => {
                    if response.clicked() {
                        self.insert_text_at(doc_point);
                    }
                }
                Tool::Zoom => {
                    if response.clicked() {
                        let alt = ui.input(|input| input.modifiers.alt);
                        let factor = if alt { 1.0 / 1.25 } else { 1.25 };
                        self.zoom_at(pointer, factor, canvas_rect);
                    }
                }
                Tool::Hand => {}
            }
        }

        if platform::is_mobile()
            && response.clicked()
            && !allow_tool_input
            && !space_down
            && !panning
            && let Some(pointer) = self
                .last_canvas_pointer
                .filter(|pointer| canvas_rect.contains(*pointer))
        {
            self.mobile_tap(pointer, view, canvas_rect);
        }

        if pointer_released {
            if self.draw_preview.is_some() {
                self.finish_draw_preview();
            }
            if platform::is_mobile()
                && canvas_release
                && !response.clicked()
                && !was_dragging
                && !was_drawing
                && !space_down
                && !panning
                && let Some(pointer) = hover_pointer
            {
                self.mobile_tap(pointer, view, canvas_rect);
            }
        }

        if !pointer_down {
            self.drag = None;
            self.mask_drag = None;
            self.guides.clear();
            self.canvas_pointer_active = false;
            if self.draw_preview.is_some() {
                self.finish_draw_preview();
            }
        }

        let hovered = if self.tool == Tool::Select
            && self.drag.is_none()
            && self.draw_preview.is_none()
            && !panning
            && let Some(pointer) = hover_pointer
        {
            self.hit_test(view.to_doc(pointer))
        } else {
            None
        };

        if let Some(pointer) = hover_pointer {
            let mut cursor = CursorIcon::Default;
            if panning {
                cursor = CursorIcon::Grabbing;
            } else if space_down || self.tool == Tool::Hand {
                cursor = CursorIcon::Grab;
            } else if self.tool == Tool::Zoom {
                cursor = if ui.input(|input| input.modifiers.alt) {
                    CursorIcon::ZoomOut
                } else {
                    CursorIcon::ZoomIn
                };
            } else if self.tool.is_shape() || self.tool == Tool::Text {
                cursor = CursorIcon::Crosshair;
            } else if self.tool == Tool::Select {
                let point = view.to_doc(pointer);
                if let Some(info) = self.active_mask_info()
                    && let Some(mode) = self.mask_hit(&info, pointer, view)
                {
                    cursor = match mode {
                        MaskDragMode::Move => CursorIcon::Move,
                        MaskDragMode::Resize(handle) => handle.cursor(),
                        MaskDragMode::Rotate { .. } => CursorIcon::Grab,
                    };
                }
                if cursor == CursorIcon::Default
                    && let Some((bounds, transform, resizable)) = self.selection_info()
                {
                    let rotate_handle = rotation_handle_position(view, bounds, &transform);
                    if (rotate_handle - pointer).length() <= rotate_hit_radius() {
                        cursor = CursorIcon::Grab;
                    } else if resizable
                        && let Some(handle) = hit_handle(view, bounds, &transform, pointer)
                    {
                        cursor = handle.cursor();
                    }
                }
                if cursor == CursorIcon::Default && self.hit_test(point).is_some() {
                    cursor = CursorIcon::Move;
                }
            }
            if cursor != CursorIcon::Default {
                ctx.set_cursor_icon(cursor);
            }
        }

        self.ensure_checker(ctx);
        self.ensure_texture(ctx);

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, egui::CornerRadius::ZERO, CANVAS_BG);

        let content = ui.painter_at(canvas_rect);

        let shadow = art_rect.translate(vec2(4.0, 5.0));
        content.rect_filled(
            shadow,
            egui::CornerRadius::ZERO,
            Color32::from_black_alpha(70),
        );

        if let Some(checker) = &self.checker {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(art_size.x / 24.0, art_size.y / 24.0));
            content.image(checker.id(), art_rect, uv, Color32::WHITE);
        }

        if let Some(texture) = &self.texture {
            content.image(
                texture.id(),
                art_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        content.rect_stroke(
            art_rect,
            egui::CornerRadius::ZERO,
            Stroke::new(1.0, Color32::from_gray(90)),
            StrokeKind::Outside,
        );

        let label_above = art_rect.top() > canvas_rect.top() + 16.0;
        if label_above {
            content.text(
                pos2(art_rect.left(), art_rect.top() - 7.0),
                Align2::LEFT_BOTTOM,
                "アートボード 1",
                FontId::proportional(10.0),
                TEXT_DIM,
            );
            content.text(
                pos2(art_rect.right(), art_rect.top() - 7.0),
                Align2::RIGHT_BOTTOM,
                format!("{} × {} px", self.doc.width as i32, self.doc.height as i32),
                FontId::proportional(9.5),
                TEXT_DIM,
            );
        } else {
            content.text(
                pos2(art_rect.left() + 6.0, art_rect.top() + 5.0),
                Align2::LEFT_TOP,
                "アートボード 1",
                FontId::proportional(9.5),
                Color32::from_gray(0xC8),
            );
            content.text(
                pos2(art_rect.right() - 6.0, art_rect.top() + 5.0),
                Align2::RIGHT_TOP,
                format!("{} × {} px", self.doc.width as i32, self.doc.height as i32),
                FontId::proportional(9.0),
                Color32::from_gray(0xC8),
            );
        }

        for guide in &self.guides {
            if guide.vertical {
                let x = art_rect.left() + guide.position * self.zoom;
                content.line_segment(
                    [pos2(x, canvas_rect.top()), pos2(x, canvas_rect.bottom())],
                    Stroke::new(1.0, GUIDE_COLOR),
                );
            } else {
                let y = art_rect.top() + guide.position * self.zoom;
                content.line_segment(
                    [pos2(canvas_rect.left(), y), pos2(canvas_rect.right(), y)],
                    Stroke::new(1.0, GUIDE_COLOR),
                );
            }
        }

        if let Some(draw) = self.draw_preview {
            let left = draw.start.x.min(draw.current.x);
            let top = draw.start.y.min(draw.current.y);
            let width = (draw.start.x - draw.current.x).abs();
            let height = (draw.start.y - draw.current.y).abs();
            let preview = Rect::from_min_size(
                view.to_screen(pos2(left, top)),
                vec2(width, height) * self.zoom,
            );
            content.rect_filled(
                preview,
                egui::CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(91, 155, 213, 32),
            );
            content.rect_stroke(
                preview,
                egui::CornerRadius::ZERO,
                Stroke::new(1.0, ACCENT),
                StrokeKind::Inside,
            );
            content.text(
                pos2(preview.right() + 4.0, preview.bottom() + 2.0),
                Align2::LEFT_TOP,
                format!("{width:.0} × {height:.0}"),
                FontId::proportional(9.5),
                TEXT_COLOR,
            );
        }

        if let Some(hovered_index) = hovered
            && !self.is_selected(hovered_index)
        {
            let object = &self.doc.objects[hovered_index];
            let bounds = object.element.bounds(&mut self.engine);
            let matrix = object.element.selection_matrix(bounds);
            let corners = selection_corners(bounds).map(|point| content_pos(view, matrix, point));
            for index in 0..4 {
                content.line_segment(
                    [corners[index], corners[(index + 1) % 4]],
                    Stroke::new(1.0, Color32::from_rgb(0x7F, 0xB2, 0xFF)),
                );
            }
        }

        let extras = self.extra_selected.clone();
        for index in extras {
            let Some(object) = self.doc.objects.get(index) else {
                continue;
            };
            if !object.visible {
                continue;
            }
            let bounds = object.element.bounds(&mut self.engine);
            let matrix = object.element.selection_matrix(bounds);
            let corners = selection_corners(bounds).map(|point| content_pos(view, matrix, point));
            for edge in 0..4 {
                content.line_segment(
                    [corners[edge], corners[(edge + 1) % 4]],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(91, 155, 213, 170)),
                );
            }
        }

        if self.selected_child.is_some() {
            if let Some(path) = self.selected_path()
                && let Some((bounds, matrix)) = self.object_world(&path)
            {
                let corners =
                    selection_corners(bounds).map(|point| content_pos(view, matrix, point));
                for index in 0..4 {
                    content.line_segment(
                        [corners[index], corners[(index + 1) % 4]],
                        Stroke::new(1.5, Color32::from_rgb(0xFF, 0xB2, 0x4D)),
                    );
                }
            }
        } else if let Some((bounds, transform, resizable)) = self.selection_info() {
            let matrix = transform.matrix(bounds.center());
            let corners = selection_corners(bounds).map(|point| content_pos(view, matrix, point));

            for index in 0..4 {
                content.line_segment(
                    [corners[index], corners[(index + 1) % 4]],
                    Stroke::new(1.2, ACCENT),
                );
            }

            if resizable {
                for handle in Handle::ALL {
                    let center = view.point_to_screen(matrix, handle.local_point(bounds));
                    let handle_rect = Rect::from_center_size(
                        center,
                        vec2(handle_draw_size(), handle_draw_size()),
                    );
                    content.rect_filled(handle_rect, egui::CornerRadius::ZERO, Color32::WHITE);
                    content.rect_stroke(
                        handle_rect,
                        egui::CornerRadius::ZERO,
                        Stroke::new(1.0, ACCENT),
                        StrokeKind::Inside,
                    );
                }
            }

            let top_mid = view.point_to_screen(matrix, pos2(bounds.center().x, bounds.y));
            let center = view.point_to_screen(matrix, bounds.center());
            let direction = top_mid - center;
            let direction = if direction.length() > 0.01 {
                direction.normalized()
            } else {
                vec2(0.0, -1.0)
            };
            let handle = top_mid + direction * rotation_handle_distance();
            content.line_segment([top_mid, handle], Stroke::new(1.0, ACCENT));
            content.circle_filled(handle, rotate_handle_radius(), Color32::WHITE);
            content.circle_stroke(handle, rotate_handle_radius(), Stroke::new(1.2, ACCENT));
            content.text(
                handle,
                Align2::CENTER_CENTER,
                Icon::Rotate.glyph(),
                icon_font(rotate_handle_radius() * 1.4),
                ACCENT,
            );
        }

        self.draw_mask_overlay(&content, view);
        paint_rulers(&painter, rect, canvas_rect, view, hover_pointer);
    }

    fn mobile_layout(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let viewport = ctx.viewport_rect();
        let portrait = viewport.height() >= viewport.width();
        let top_inset = if portrait { 28.0 } else { 8.0 };
        let bottom_inset = if portrait { 16.0 } else { 8.0 };

        egui::Panel::top("mobile_top")
            .exact_size(46.0 + top_inset)
            .frame(
                Frame::NONE
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| {
                ui.add_space(top_inset);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if icon_button_size(ui, Icon::Menu, "メニュー", 36.0, false, true).clicked()
                    {
                        self.show_mobile_menu = true;
                    }
                    let can_undo = !self.undo_stack.is_empty();
                    let can_redo = !self.redo_stack.is_empty();
                    if icon_button_size(ui, Icon::Undo, "元に戻す", 32.0, false, can_undo).clicked()
                    {
                        self.undo();
                    }
                    if icon_button_size(ui, Icon::Redo, "やり直す", 32.0, false, can_redo).clicked()
                    {
                        self.redo();
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(self.document_name())
                                .size(15.0)
                                .strong()
                                .color(TEXT_COLOR),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button_size(
                            ui,
                            Icon::Panel,
                            "オブジェクト",
                            36.0,
                            self.show_studio,
                            true,
                        )
                        .clicked()
                        {
                            self.show_studio = !self.show_studio;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(format!("{:.0}%", self.zoom * 100.0))
                                        .size(12.0)
                                        .color(TEXT_DIM),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            self.fit_pending = true;
                        }
                    });
                });
            });

        let shape_row = if self.tool.is_shape() { 30.0 } else { 0.0 };
        let dock_height = 60.0 + shape_row + bottom_inset;
        egui::Panel::bottom("mobile_dock")
            .exact_size(dock_height)
            .frame(Frame::NONE.fill(PANEL_BG))
            .show(ui, |ui| {
                ui.add_space(2.0);
                if self.tool.is_shape() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for kind in ShapeKind::ALL {
                            if ui
                                .selectable_label(
                                    self.shape_kind == kind,
                                    egui::RichText::new(kind.label()).size(13.0),
                                )
                                .clicked()
                            {
                                self.shape_kind = kind;
                            }
                        }
                    });
                }

                egui::ScrollArea::horizontal()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for tool in Tool::ALL {
                                if icon_button_size(
                                    ui,
                                    tool.icon(),
                                    tool.label(),
                                    40.0,
                                    self.tool == tool,
                                    true,
                                )
                                .on_hover_text(tool.label())
                                .clicked()
                                {
                                    self.set_tool(tool);
                                }
                            }
                            if icon_button_size(ui, Icon::Image, "画像を配置", 40.0, false, true)
                                .on_hover_text("画像を配置")
                                .clicked()
                            {
                                self.open_file_dialog(FileAction::ImportImage);
                            }

                            ui.vertical(|ui| {
                                let mut fill = self
                                    .tool_paint
                                    .fill
                                    .unwrap_or(Rgba::new(110, 168, 254, 255));
                                let mut fill_color = fill.to_egui();
                                if ui
                                    .color_edit_button_srgba(&mut fill_color)
                                    .on_hover_text("塗りの色")
                                    .changed()
                                {
                                    fill = Rgba::from_egui(fill_color);
                                    self.tool_paint.fill = Some(fill);
                                }
                                ui.label(egui::RichText::new("塗").size(9.0).color(TEXT_DIM));
                            });

                            ui.vertical(|ui| {
                                let mut stroke = self
                                    .tool_paint
                                    .stroke
                                    .map(|stroke| stroke.color)
                                    .unwrap_or(Rgba::WHITE);
                                let mut stroke_color = stroke.to_egui();
                                if ui
                                    .color_edit_button_srgba(&mut stroke_color)
                                    .on_hover_text("線の色")
                                    .changed()
                                {
                                    stroke = Rgba::from_egui(stroke_color);
                                    let width = self
                                        .tool_paint
                                        .stroke
                                        .map(|stroke| stroke.width)
                                        .unwrap_or(4.0);
                                    self.tool_paint.stroke = Some(StrokeStyle {
                                        color: stroke,
                                        width,
                                    });
                                }
                                ui.label(egui::RichText::new("線").size(9.0).color(TEXT_DIM));
                            });

                            ui.vertical(|ui| {
                                if icon_button_size(
                                    ui,
                                    Icon::Panel,
                                    "オブジェクト",
                                    40.0,
                                    self.show_studio,
                                    true,
                                )
                                .on_hover_text("オブジェクト / プロパティ")
                                .clicked()
                                {
                                    self.show_studio = !self.show_studio;
                                }
                                ui.label(egui::RichText::new("レイヤー").size(9.0).color(TEXT_DIM));
                            });
                        });
                    });
                ui.add_space(bottom_inset);
            });

        if !portrait && self.show_studio {
            egui::Panel::right("mobile_studio_side")
                .resizable(true)
                .min_size(250.0)
                .max_size(380.0)
                .default_size(300.0)
                .frame(
                    Frame::NONE
                        .fill(PANEL_BG)
                        .inner_margin(egui::Margin::symmetric(8, 6)),
                )
                .show(ui, |ui| self.studio_panel(ui));
        }

        egui::CentralPanel::no_frame()
            .frame(Frame::NONE.fill(CANVAS_BG))
            .show(ui, |ui| self.canvas(ui, ctx));
    }

    fn show_mobile_menu(&mut self, ctx: &egui::Context) {
        if !self.show_mobile_menu {
            return;
        }
        let mut open = self.show_mobile_menu;
        let width = (ctx.viewport_rect().width() - 24.0).clamp(240.0, 440.0);
        let mut close = false;
        egui::Window::new("メニュー")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(width)
            .show(ctx, |ui| {
                if ui.button("閉じる").clicked() {
                    close = true;
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(ctx.viewport_rect().height() * 0.7)
                    .show(ui, |ui| {
                        ui.vertical(|ui| self.menu_contents(ui));
                    });
            });
        if close {
            open = false;
        }
        self.show_mobile_menu = open;
    }

    fn show_mobile_studio(&mut self, ctx: &egui::Context) {
        if !self.show_studio {
            return;
        }
        let viewport = ctx.viewport_rect();
        if viewport.height() < viewport.width() {
            return;
        }

        let mut open = self.show_studio;
        let width = (viewport.width() - 16.0).clamp(280.0, 440.0);
        let height = (viewport.height() * 0.5).clamp(240.0, 460.0);
        let dock = if self.tool.is_shape() { 120.0 } else { 88.0 };
        egui::Window::new("オブジェクト / プロパティ")
            .open(&mut open)
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -(dock + 6.0)])
            .collapsible(false)
            .resizable(true)
            .default_size([width, height])
            .show(ctx, |ui| self.studio_panel(ui));
        self.show_studio = open;
    }

    fn mobile_status_toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|input| input.time);
        if self.status != self.status_shown {
            self.status_shown = self.status.clone();
            self.status_time = now;
        }
        if self.status.is_empty() || now - self.status_time > 4.0 {
            return;
        }

        let viewport = ctx.viewport_rect();
        let dock = if self.tool.is_shape() { 120.0 } else { 88.0 };
        egui::Area::new(egui::Id::unique("mobile_status_toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -(dock + 8.0)])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width((viewport.width() - 32.0).max(120.0));
                Frame::NONE
                    .fill(PANEL_BG_ALT)
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&self.status)
                                .size(12.0)
                                .color(TEXT_COLOR),
                        );
                    });
            });
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.poll_mobile_picker(&ctx);
        let mobile = platform::is_mobile();
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);

        if mobile {
            self.mobile_layout(ui, &ctx);
        } else {
            egui::Panel::top("top_panel")
                .frame(
                    Frame::NONE
                        .fill(PANEL_BG)
                        .inner_margin(egui::Margin::symmetric(8, 2)),
                )
                .show(ui, |ui| {
                    egui::MenuBar::new().ui(ui, |ui| self.menu_contents(ui));
                    ui.separator();
                    self.context_bar(ui);
                });

            egui::Panel::bottom("status")
                .exact_size(24.0)
                .frame(
                    Frame::NONE
                        .fill(PANEL_BG)
                        .inner_margin(egui::Margin::symmetric(8, 2)),
                )
                .show(ui, |ui| self.status_bar(ui));

            egui::Panel::left("tools")
                .exact_size(46.0)
                .resizable(false)
                .frame(Frame::NONE.fill(PANEL_BG))
                .show(ui, |ui| self.tool_rail(ui));

            if self.show_studio {
                egui::Panel::right("studio")
                    .resizable(true)
                    .min_size(280.0)
                    .max_size(480.0)
                    .default_size(320.0)
                    .frame(
                        Frame::NONE
                            .fill(PANEL_BG)
                            .inner_margin(egui::Margin::symmetric(8, 6)),
                    )
                    .show(ui, |ui| self.studio_panel(ui));
            }

            egui::CentralPanel::no_frame()
                .frame(Frame::NONE.fill(CANVAS_BG))
                .show(ui, |ui| self.canvas(ui, &ctx));
        }

        self.show_shortcuts_window(&ctx);
        self.show_about_window(&ctx);
        self.show_file_dialog(&ctx);
        self.show_font_manager(&ctx);
        if mobile {
            self.show_mobile_menu(&ctx);
            self.show_mobile_studio(&ctx);
            self.mobile_status_toast(&ctx);
        }
        self.finalize_undo(&ctx);
        self.maybe_autosave(&ctx);
    }
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Icon {
    Menu,
    Select,
    Shape,
    Rect,
    Ellipse,
    Star,
    Text,
    Hand,
    Zoom,
    Image,
    Path,
    Group,
    Eye,
    EyeOff,
    Lock,
    Unlock,
    Undo,
    Redo,
    Rotate,
    Plus,
    ExpandMore,
    ChevronRight,
    ArrowUp,
    ArrowDown,
    Duplicate,
    Trash,
    AlignLeft,
    AlignCenterH,
    AlignRight,
    AlignTop,
    AlignCenterV,
    AlignBottom,
    Panel,
}

impl Icon {
    fn glyph(self) -> &'static str {
        match self {
            Self::Menu => "\u{e5d2}",
            Self::Select => "\u{f82f}",
            Self::Shape => "\u{e574}",
            Self::Rect => "\u{eb54}",
            Self::Ellipse => "\u{ef4a}",
            Self::Star => "\u{f09a}",
            Self::Text => "\u{e262}",
            Self::Hand => "\u{e925}",
            Self::Zoom => "\u{e8ff}",
            Self::Image => "\u{e3f4}",
            Self::Path => "\u{ebbb}",
            Self::Group => "\u{e886}",
            Self::Eye => "\u{e8f4}",
            Self::EyeOff => "\u{e8f5}",
            Self::Lock => "\u{e899}",
            Self::Unlock => "\u{e898}",
            Self::Undo => "\u{e166}",
            Self::Redo => "\u{e15a}",
            Self::Rotate => "\u{e41a}",
            Self::Plus => "\u{e145}",
            Self::ExpandMore => "\u{e5cf}",
            Self::ChevronRight => "\u{e5cc}",
            Self::ArrowUp => "\u{e316}",
            Self::ArrowDown => "\u{e313}",
            Self::Duplicate => "\u{e14d}",
            Self::Trash => "\u{e92e}",
            Self::AlignLeft => "\u{e00d}",
            Self::AlignCenterH => "\u{e00f}",
            Self::AlignRight => "\u{e010}",
            Self::AlignTop => "\u{e00c}",
            Self::AlignCenterV => "\u{e011}",
            Self::AlignBottom => "\u{e015}",
            Self::Panel => "\u{e429}",
        }
    }
}

fn icon_font(size: f32) -> FontId {
    crate::icons::font(size)
}

fn rotation_handle_distance() -> f32 {
    if platform::is_mobile() { 36.0 } else { 26.0 }
}

fn handle_draw_size() -> f32 {
    if platform::is_mobile() { 16.0 } else { 7.0 }
}

fn handle_hit_radius() -> f32 {
    if platform::is_mobile() { 18.0 } else { 7.0 }
}

fn mask_handle_hit_radius() -> f32 {
    if platform::is_mobile() { 18.0 } else { 8.0 }
}

fn rotate_hit_radius() -> f32 {
    if platform::is_mobile() { 24.0 } else { 10.0 }
}

fn rotate_handle_radius() -> f32 {
    if platform::is_mobile() { 9.0 } else { 6.0 }
}

fn icon_button_size(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    size: f32,
    active: bool,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), sense);
    let hovered = enabled && response.hovered();

    if active {
        ui.painter_at(rect)
            .rect_filled(rect, egui::CornerRadius::same(3), ACCENT_SOFT);
    } else if hovered {
        ui.painter_at(rect)
            .rect_filled(rect, egui::CornerRadius::same(3), PANEL_HOVER);
    }

    let color = if !enabled {
        Color32::from_gray(0x66)
    } else if active {
        Color32::from_rgb(0xE8, 0xF2, 0xFF)
    } else {
        TEXT_COLOR
    };
    ui.painter_at(rect).text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon.glyph(),
        icon_font(size * 0.82),
        color,
    );

    let label = label.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label.clone()));
    response
}

fn context_drag(ui: &mut egui::Ui, label: &str, value: &mut f32, width: f32, suffix: &str) -> bool {
    if !label.is_empty() {
        ui.label(egui::RichText::new(label).size(9.5).color(TEXT_DIM));
    }
    ui.add_sized(
        [width, 18.0],
        egui::DragValue::new(value)
            .speed(1.0)
            .fixed_decimals(0)
            .suffix(suffix),
    )
    .changed()
}

fn context_geometry(ui: &mut egui::Ui, x: &mut f32, y: &mut f32, w: &mut f32, h: &mut f32) -> bool {
    let mut changed = false;
    changed |= context_drag(ui, "X", x, 46.0, "");
    changed |= context_drag(ui, "Y", y, 46.0, "");
    changed |= context_drag(ui, "W", w, 46.0, "");
    changed |= context_drag(ui, "H", h, 46.0, "");
    changed
}

fn context_rotation(ui: &mut egui::Ui, transform: &mut Transform) -> bool {
    context_drag(ui, "角度", &mut transform.rotation, 42.0, "°")
}

fn context_paint_ui(ui: &mut egui::Ui, paint: &mut Paint) -> bool {
    let mut changed = false;

    ui.label(egui::RichText::new("塗").size(9.5).color(TEXT_DIM));
    let mut fill = paint.fill.unwrap_or(Rgba::new(110, 168, 254, 255));
    let mut fill_color = fill.to_egui();
    if ui.color_edit_button_srgba(&mut fill_color).changed() {
        fill = Rgba::from_egui(fill_color);
        paint.fill = Some(fill);
        changed = true;
    }

    ui.label(egui::RichText::new("線").size(9.5).color(TEXT_DIM));
    if let Some(stroke) = paint.stroke.as_mut() {
        let mut color = stroke.color.to_egui();
        if ui.color_edit_button_srgba(&mut color).changed() {
            stroke.color = Rgba::from_egui(color);
            changed = true;
        }
        ui.add_sized(
            [38.0, 18.0],
            egui::DragValue::new(&mut stroke.width)
                .speed(0.5)
                .range(0.0..=500.0)
                .fixed_decimals(0),
        )
        .changed()
        .then(|| changed = true);
        ui.label(egui::RichText::new("px").size(9.0).color(TEXT_DIM));
    } else {
        let mut color = Rgba::WHITE.to_egui();
        if ui.color_edit_button_srgba(&mut color).changed() {
            paint.stroke = Some(StrokeStyle {
                color: Rgba::from_egui(color),
                width: 4.0,
            });
            changed = true;
        }
    }

    changed
}

fn paint_object_thumbnail(ui: &mut egui::Ui, kind: &str, color: Rgba) {
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(2), Color32::from_gray(0x22));
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(2),
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    let center = rect.center();
    let mut color = color.to_egui();
    let luminance =
        (color.r() as u32 * 299 + color.g() as u32 * 587 + color.b() as u32 * 114) / 1000;
    if luminance < 55 {
        color = TEXT_COLOR;
    }
    let icon = match kind {
        "四角形" => Icon::Rect,
        "楕円" => Icon::Ellipse,
        "星" => Icon::Star,
        "テキスト" => Icon::Text,
        "パス" => Icon::Path,
        "グループ" => Icon::Group,
        _ => Icon::Image,
    };
    painter.text(
        center,
        Align2::CENTER_CENTER,
        icon.glyph(),
        icon_font(13.0),
        color,
    );
}

fn selection_corners(bounds: Bounds) -> [Pos2; 4] {
    [
        pos2(bounds.x, bounds.y),
        pos2(bounds.right(), bounds.y),
        pos2(bounds.right(), bounds.bottom()),
        pos2(bounds.x, bounds.bottom()),
    ]
}

fn content_pos(view: View, matrix: Mat2D, point: Pos2) -> Pos2 {
    view.to_screen(matrix.point(point))
}

fn transformed_aabb(bounds: Bounds, transform: &Transform) -> Bounds {
    let matrix = transform.matrix(bounds.center());
    let points = selection_corners(bounds).map(|point| matrix.point(point));
    let min_x = points.iter().fold(f32::INFINITY, |acc, p| acc.min(p.x));
    let min_y = points.iter().fold(f32::INFINITY, |acc, p| acc.min(p.y));
    let max_x = points.iter().fold(f32::NEG_INFINITY, |acc, p| acc.max(p.x));
    let max_y = points.iter().fold(f32::NEG_INFINITY, |acc, p| acc.max(p.y));
    Bounds::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

fn paint_rulers(
    painter: &egui::Painter,
    rect: Rect,
    canvas_rect: Rect,
    view: View,
    pointer: Option<Pos2>,
) {
    let width = canvas_rect.left() - rect.left();
    if width <= 0.0 {
        return;
    }

    let ruler_bg = Color32::from_gray(0x26);
    let tick_color = Color32::from_gray(0x66);

    let top = Rect::from_min_max(rect.min, pos2(rect.right(), canvas_rect.top()));
    let left = Rect::from_min_max(
        pos2(rect.left(), canvas_rect.top()),
        pos2(canvas_rect.left(), rect.bottom()),
    );
    painter.rect_filled(top, egui::CornerRadius::ZERO, ruler_bg);
    painter.rect_filled(left, egui::CornerRadius::ZERO, ruler_bg);
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(width, width)),
        egui::CornerRadius::ZERO,
        ruler_bg,
    );
    painter.line_segment(
        [
            pos2(rect.left(), canvas_rect.top()),
            pos2(rect.right(), canvas_rect.top()),
        ],
        Stroke::new(1.0, BORDER),
    );
    painter.line_segment(
        [
            pos2(canvas_rect.left(), rect.top()),
            pos2(canvas_rect.left(), rect.bottom()),
        ],
        Stroke::new(1.0, BORDER),
    );
    painter.text(
        pos2(rect.left() + width / 2.0, rect.top() + width / 2.0),
        Align2::CENTER_CENTER,
        "px",
        FontId::proportional(8.0),
        TEXT_DIM,
    );

    let step = ruler_step(view.zoom);

    let doc_left = (canvas_rect.left() - view.art_rect.min.x) / view.zoom;
    let doc_right = (canvas_rect.right() - view.art_rect.min.x) / view.zoom;
    let mut doc_x = (doc_left / step).floor() * step;
    while doc_x <= doc_right + step {
        let screen_x = view.art_rect.min.x + doc_x * view.zoom;
        if screen_x >= canvas_rect.left() - 0.5 && screen_x <= canvas_rect.right() {
            painter.line_segment(
                [
                    pos2(screen_x, rect.top() + width - 5.0),
                    pos2(screen_x, rect.top() + width),
                ],
                Stroke::new(1.0, tick_color),
            );
            painter.text(
                pos2(screen_x + 2.0, rect.top() + 1.0),
                Align2::LEFT_TOP,
                ruler_label(doc_x),
                FontId::proportional(8.0),
                TEXT_DIM,
            );
        }
        doc_x += step;
    }

    let doc_top = (canvas_rect.top() - view.art_rect.min.y) / view.zoom;
    let doc_bottom = (canvas_rect.bottom() - view.art_rect.min.y) / view.zoom;
    let mut doc_y = (doc_top / step).floor() * step;
    while doc_y <= doc_bottom + step {
        let screen_y = view.art_rect.min.y + doc_y * view.zoom;
        if screen_y >= canvas_rect.top() - 0.5 && screen_y <= canvas_rect.bottom() {
            painter.line_segment(
                [
                    pos2(rect.left() + width - 5.0, screen_y),
                    pos2(rect.left() + width, screen_y),
                ],
                Stroke::new(1.0, tick_color),
            );
            painter.text(
                pos2(rect.left() + 2.0, screen_y + 1.0),
                Align2::LEFT_TOP,
                ruler_label(doc_y),
                FontId::proportional(8.0),
                TEXT_DIM,
            );
        }
        doc_y += step;
    }

    if let Some(pointer) = pointer {
        let pointer_color = Color32::from_gray(0xD0);
        painter.line_segment(
            [
                pos2(pointer.x, rect.top()),
                pos2(pointer.x, canvas_rect.top()),
            ],
            Stroke::new(1.0, pointer_color),
        );
        painter.line_segment(
            [
                pos2(rect.left(), pointer.y),
                pos2(canvas_rect.left(), pointer.y),
            ],
            Stroke::new(1.0, pointer_color),
        );
    }
}

fn ruler_step(zoom: f32) -> f32 {
    for step in [
        1.0f32, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0,
        5000.0, 10000.0,
    ] {
        if step * zoom >= 64.0 {
            return step;
        }
    }
    10000.0
}

fn ruler_label(value: f32) -> String {
    if value.abs() < 0.01 {
        "0".to_owned()
    } else {
        format!("{value:.0}")
    }
}

fn install_japanese_font(ctx: &egui::Context) {
    ctx.set_fonts(japanese_font_definitions());
}

fn japanese_font_definitions() -> egui::FontDefinitions {
    let mut definitions = egui::FontDefinitions::default();
    definitions.font_data.insert(
        "material_icons".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/MaterialSymbolsRounded_Filled-Regular.ttf"
        ))),
    );
    definitions.families.insert(
        egui::FontFamily::Name(crate::icons::FAMILY.into()),
        vec!["material_icons".to_owned()],
    );

    definitions.font_data.insert(
        "noto_sans_jp".to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/NotoSansJP-Regular.otf"
        ))),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        definitions
            .families
            .entry(family)
            .or_default()
            .push("noto_sans_jp".to_owned());
    }

    let candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Regular.otf",
        "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf",
        "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
        "/usr/share/fonts/truetype/takao-gothic/TakaoGothic.ttf",
        "/usr/share/fonts/truetype/vlgothic/VL-Gothic-Regular.ttf",
    ];
    if let Some(bytes) = candidates.iter().find_map(|path| std::fs::read(path).ok()) {
        definitions.font_data.insert(
            "japanese".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            definitions
                .families
                .entry(family)
                .or_default()
                .push("japanese".to_owned());
        }
    }

    for (index, path) in crate::fonts::installed_font_files().into_iter().enumerate() {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let key = format!("installed_{index}");
        definitions
            .font_data
            .insert(key.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            definitions
                .families
                .entry(family)
                .or_default()
                .push(key.clone());
        }
    }
    definitions
}

fn initial_document() -> Document {
    Document::blank()
}

fn pick_default_family(families: &[String]) -> String {
    for wanted in [
        "Noto Sans JP",
        "Noto Sans CJK JP",
        "IPAexGothic",
        "TakaoGothic",
        "DejaVu Sans",
    ] {
        if let Some(family) = families
            .iter()
            .find(|family| family.eq_ignore_ascii_case(wanted))
        {
            return family.clone();
        }
    }
    families
        .first()
        .cloned()
        .unwrap_or_else(|| "sans-serif".to_owned())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn write_export(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let directory = platform::export_dir();
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("保存先を作成できませんでした: {error}"))?;
    let path = directory.join(name);
    std::fs::write(&path, bytes)
        .map_err(|error| format!("ファイルを書き込めませんでした: {error}"))?;
    Ok(path)
}

fn angle_of(center: Pos2, point: Pos2) -> f32 {
    (point.y - center.y).atan2(point.x - center.x)
}

fn rotation_handle_position(view: View, bounds: Bounds, transform: &Transform) -> Pos2 {
    let matrix = transform.matrix(bounds.center());
    let center = view.point_to_screen(matrix, bounds.center());
    let top_mid = view.point_to_screen(matrix, pos2(bounds.center().x, bounds.y));
    let direction = top_mid - center;
    let direction = if direction.length() > 0.01 {
        direction.normalized()
    } else {
        vec2(0.0, -1.0)
    };
    top_mid + direction * rotation_handle_distance()
}

fn hit_handle(view: View, bounds: Bounds, transform: &Transform, pointer: Pos2) -> Option<Handle> {
    let matrix = transform.matrix(bounds.center());
    Handle::ALL.into_iter().find(|handle| {
        let center = view.point_to_screen(matrix, handle.local_point(bounds));
        (center - pointer).length() <= handle_hit_radius()
    })
}

fn resize_bounds(bounds: Bounds, handle: Handle, pointer: Pos2) -> Bounds {
    let mut left = bounds.x;
    let mut top = bounds.y;
    let mut right = bounds.right();
    let mut bottom = bounds.bottom();

    match handle {
        Handle::NorthWest => {
            left = pointer.x;
            top = pointer.y;
        }
        Handle::North => {
            top = pointer.y;
        }
        Handle::NorthEast => {
            right = pointer.x;
            top = pointer.y;
        }
        Handle::East => {
            right = pointer.x;
        }
        Handle::SouthEast => {
            right = pointer.x;
            bottom = pointer.y;
        }
        Handle::South => {
            bottom = pointer.y;
        }
        Handle::SouthWest => {
            left = pointer.x;
            bottom = pointer.y;
        }
        Handle::West => {
            left = pointer.x;
        }
    }

    if right < left {
        std::mem::swap(&mut left, &mut right);
    }
    if bottom < top {
        std::mem::swap(&mut top, &mut bottom);
    }

    Bounds {
        x: left,
        y: top,
        w: (right - left).max(2.0),
        h: (bottom - top).max(2.0),
    }
}

/// Resize a text object by changing its font size while keeping the dragged
/// handle's opposite edge/corner anchored.
fn resize_text_bounds(
    text: &mut TextShape,
    original: Bounds,
    target: Bounds,
    handle: Handle,
    engine: &mut TextEngine,
) {
    if original.w <= 0.0 || original.h <= 0.0 || text.size <= 0.0 {
        return;
    }
    let scale_x = (target.w / original.w).max(0.01);
    let scale_y = (target.h / original.h).max(0.01);
    let scale = match handle {
        Handle::East | Handle::West => scale_x,
        Handle::North | Handle::South => scale_y,
        _ => {
            if (scale_x - 1.0).abs() >= (scale_y - 1.0).abs() {
                scale_x
            } else {
                scale_y
            }
        }
    };

    let old_size = text.size;
    let new_size = (old_size * scale).clamp(4.0, 1000.0);
    if (new_size - old_size).abs() < 0.001 {
        return;
    }
    if let Some(width) = text.wrap_width.as_mut() {
        *width = (*width * (new_size / old_size)).max(1.0);
    }
    text.size = new_size;

    let (width, height) = engine.measure(
        &text.content,
        &text.family,
        text.size,
        text.bold,
        text.wrap_width,
    );
    let left = match handle {
        Handle::NorthEast | Handle::East | Handle::SouthEast => target.x,
        Handle::NorthWest | Handle::West | Handle::SouthWest => target.right() - width,
        Handle::North | Handle::South => target.center().x - width / 2.0,
    };
    let top = match handle {
        Handle::SouthWest | Handle::South | Handle::SouthEast => target.y,
        Handle::NorthWest | Handle::North | Handle::NorthEast => target.bottom() - height,
        Handle::East | Handle::West => target.center().y - height / 2.0,
    };
    text.x = left + text.align.anchor_offset(width);
    text.y = top;

    // Keep rotated/skewed text anchored to the opposite handle.
    let actual = Bounds::new(left, top, width, height);
    let desired = text
        .transform
        .matrix(target.center())
        .point(handle.opposite().local_point(target));
    let current = text
        .transform
        .matrix(actual.center())
        .point(handle.opposite().local_point(actual));
    let delta = desired - current;
    text.x += delta.x;
    text.y += delta.y;
}

fn geometry_ui(ui: &mut egui::Ui, x: &mut f32, y: &mut f32, w: &mut f32, h: &mut f32) -> bool {
    let mut changed = false;
    egui::Grid::new("geometry_grid")
        .num_columns(4)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label("X");
            changed |= ui
                .add(egui::DragValue::new(x).speed(1.0).fixed_decimals(1))
                .changed();
            ui.label("Y");
            changed |= ui
                .add(egui::DragValue::new(y).speed(1.0).fixed_decimals(1))
                .changed();
            ui.end_row();

            ui.label("幅");
            changed |= ui
                .add(
                    egui::DragValue::new(w)
                        .speed(1.0)
                        .range(0.0..=100_000.0)
                        .fixed_decimals(1),
                )
                .changed();
            ui.label("高さ");
            changed |= ui
                .add(
                    egui::DragValue::new(h)
                        .speed(1.0)
                        .range(0.0..=100_000.0)
                        .fixed_decimals(1),
                )
                .changed();
            ui.end_row();
        });
    changed
}

fn transform_ui(ui: &mut egui::Ui, transform: &mut Transform) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new("変形").strong());
    ui.horizontal(|ui| {
        ui.label("回転");
        changed |= ui
            .add(
                egui::DragValue::new(&mut transform.rotation)
                    .speed(1.0)
                    .range(-360.0..=360.0)
                    .suffix("°"),
            )
            .changed();
        if ui.button("0°").clicked() {
            transform.rotation = 0.0;
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("傾きX");
        changed |= ui
            .add(
                egui::DragValue::new(&mut transform.skew_x)
                    .speed(0.5)
                    .range(-80.0..=80.0)
                    .suffix("°"),
            )
            .changed();
        ui.label("Y");
        changed |= ui
            .add(
                egui::DragValue::new(&mut transform.skew_y)
                    .speed(0.5)
                    .range(-80.0..=80.0)
                    .suffix("°"),
            )
            .changed();
    });
    ui.horizontal(|ui| {
        changed |= ui.checkbox(&mut transform.flip_x, "左右反転").changed();
        changed |= ui.checkbox(&mut transform.flip_y, "上下反転").changed();
    });
    if ui
        .add_enabled(
            !transform.is_identity(),
            egui::Button::new("変形をリセット"),
        )
        .clicked()
    {
        *transform = Transform::default();
        changed = true;
    }
    changed
}

fn paint_ui(ui: &mut egui::Ui, paint: &mut Paint) -> bool {
    let mut changed = false;

    ui.horizontal(|ui| {
        let mut fill_enabled = paint.fill.is_some();
        if ui.checkbox(&mut fill_enabled, "塗り").changed() {
            paint.fill = if fill_enabled {
                Some(Rgba::new(110, 168, 254, 255))
            } else {
                None
            };
            changed = true;
        }
        if let Some(fill) = paint.fill.as_mut() {
            let mut color = fill.to_egui();
            if ui.color_edit_button_srgba(&mut color).changed() {
                *fill = Rgba::from_egui(color);
                changed = true;
            }
        }
    });

    ui.horizontal(|ui| {
        let mut stroke_enabled = paint.stroke.is_some();
        if ui.checkbox(&mut stroke_enabled, "線").changed() {
            paint.stroke = if stroke_enabled {
                Some(StrokeStyle {
                    color: Rgba::WHITE,
                    width: 4.0,
                })
            } else {
                None
            };
            changed = true;
        }
        if let Some(stroke) = paint.stroke.as_mut() {
            let mut color = stroke.color.to_egui();
            if ui.color_edit_button_srgba(&mut color).changed() {
                stroke.color = Rgba::from_egui(color);
                changed = true;
            }
            changed |= ui
                .add(
                    egui::DragValue::new(&mut stroke.width)
                        .speed(0.5)
                        .range(0.0..=500.0),
                )
                .changed();
            ui.label("px");
        }
    });

    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn test_app() -> EditorApp {
        let engine = TextEngine::new();
        let families = engine.families();
        let default_family = pick_default_family(&families);
        let doc = Document::demo(&default_family);
        EditorApp::base(engine, families, default_family, doc)
    }

    fn harness(app: EditorApp) -> Harness<'static, EditorApp> {
        Harness::builder()
            .with_size([1400.0, 900.0])
            .with_context_setup(install_japanese_font)
            .allow_missing_glyphs()
            .with_accessibility_check(false)
            .build_ui_state(|ui, app: &mut EditorApp| app.draw(ui), app)
    }

    fn unit_view() -> View {
        View {
            art_rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 1024.0)),
            zoom: 1.0,
        }
    }

    fn bounds_of(app: &mut EditorApp, index: usize) -> Bounds {
        app.doc.objects[index].element.bounds(&mut app.engine)
    }

    fn commit_before(app: &mut EditorApp, before: Document) {
        app.undo_stack.push(before);
        app.previous_doc = app.doc.clone();
    }

    #[test]
    fn mobile_tap_places_default_shape() {
        let mut app = test_app();
        app.doc = Document::blank();
        app.tool = Tool::Shape;
        app.shape_kind = ShapeKind::Ellipse;
        let view = unit_view();
        let canvas = Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 1024.0));
        app.mobile_tap(pos2(512.0, 512.0), view, canvas);
        assert_eq!(app.doc.objects.len(), 1);
        assert!(matches!(app.doc.objects[0].element, Element::Ellipse(_)));
    }

    #[test]
    fn add_element_and_hit_test() {
        let mut app = test_app();
        let before = app.doc.objects.len();
        app.add_element(Tool::Shape);
        assert_eq!(app.doc.objects.len(), before + 1);
        assert_eq!(app.selected, Some(before));

        let bounds = bounds_of(&mut app, before);
        let center = pos2(bounds.x + bounds.w / 2.0, bounds.y + bounds.h / 2.0);
        assert_eq!(app.hit_test(center), Some(before));
    }

    #[test]
    fn drag_moves_shape_and_undo_restores_it() {
        let mut app = test_app();
        app.snap_enabled = false;
        app.add_element(Tool::Shape);
        app.previous_doc = app.doc.clone();
        let index = app.selected.unwrap();
        let start = bounds_of(&mut app, index);
        let center = pos2(start.x + start.w / 2.0, start.y + start.h / 2.0);
        let view = unit_view();
        let before_drag = app.doc.clone();

        app.begin_drag(center, view);
        app.drag_to(center + vec2(50.0, 30.0), view, false);

        let moved = bounds_of(&mut app, index);
        assert!((moved.x - (start.x + 50.0)).abs() < 0.01);
        assert!((moved.y - (start.y + 30.0)).abs() < 0.01);

        commit_before(&mut app, before_drag);
        app.undo();
        let restored = bounds_of(&mut app, index);
        assert!((restored.x - start.x).abs() < 0.01);
        assert!((restored.y - start.y).abs() < 0.01);
    }

    #[test]
    fn drag_handle_resizes_shape() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        let start = bounds_of(&mut app, index);
        let corner = pos2(start.x + start.w, start.y + start.h);
        let view = unit_view();

        app.begin_drag(corner, view);
        app.drag_to(corner + vec2(40.0, 20.0), view, false);

        let resized = bounds_of(&mut app, index);
        assert!((resized.w - (start.w + 40.0)).abs() < 0.01);
        assert!((resized.h - (start.h + 20.0)).abs() < 0.01);
    }

    #[test]
    fn rotate_handle_rotates_shape() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        let bounds = bounds_of(&mut app, index);
        let transform = *app.doc.objects[index].element.transform();
        let view = unit_view();
        let handle = rotation_handle_position(view, bounds, &transform);
        let center = bounds.center();

        app.begin_drag(handle, view);
        app.drag_to(center + vec2(200.0, 0.0), view, false);

        let rotation = app.doc.objects[index].element.transform().rotation;
        assert!((rotation - 90.0).abs() < 5.0, "rotation = {rotation}");
    }

    #[test]
    fn rotated_shape_hit_test_uses_inverse_transform() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        app.doc.objects[index].element.transform_mut().rotation = 45.0;
        let bounds = bounds_of(&mut app, index);
        let center = bounds.center();
        assert_eq!(app.hit_test(center), Some(index));

        // A point just outside the unrotated bounds but inside the rotated quad.
        let local = vec2(170.0, 100.0);
        let angle = 45.0_f32.to_radians();
        let point = center
            + vec2(
                local.x * angle.cos() - local.y * angle.sin(),
                local.x * angle.sin() + local.y * angle.cos(),
            );
        assert_eq!(app.hit_test(point), Some(index));
    }

    #[test]
    fn duplicate_delete_and_reorder_objects() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let count = app.doc.objects.len();

        app.duplicate_selected();
        assert_eq!(app.doc.objects.len(), count + 1);
        app.delete_selected();
        assert_eq!(app.doc.objects.len(), count);

        app.selected = Some(count - 1);
        let index = app.selected.unwrap();
        let name = app.doc.objects[index].name.clone();
        app.move_object(-1);
        assert_eq!(app.selected, Some(index - 1));
        assert_eq!(app.doc.objects[index - 1].name, name);
    }

    #[test]
    fn shape_tool_draw_creates_object() {
        let mut app = test_app();
        app.set_tool(Tool::Shape);
        let before = app.doc.objects.len();
        app.draw_preview = Some(DrawState {
            start: pos2(100.0, 100.0),
            current: pos2(300.0, 250.0),
        });
        app.finish_draw_preview();
        assert_eq!(app.doc.objects.len(), before + 1);
        let index = app.selected.unwrap();
        match &app.doc.objects[index].element {
            Element::Rect(rect) => {
                assert!((rect.x - 100.0).abs() < 0.01);
                assert!((rect.y - 100.0).abs() < 0.01);
                assert!((rect.w - 200.0).abs() < 0.01);
                assert!((rect.h - 150.0).abs() < 0.01);
            }
            _ => panic!("expected rectangle"),
        }
    }

    #[test]
    fn smart_guides_snap_to_artboard() {
        let mut app = test_app();
        app.snap_enabled = true;
        let (dx, dy, guides) = app.snap_move(
            Bounds::new(3.0, 4.0, 100.0, 100.0),
            &Transform::default(),
            0.0,
            0.0,
        );
        assert!((dx + 3.0).abs() < 0.01);
        assert!((dy + 4.0).abs() < 0.01);
        assert!(
            guides
                .iter()
                .any(|guide| guide.vertical && guide.position.abs() < 0.01)
        );
        assert!(
            guides
                .iter()
                .any(|guide| !guide.vertical && guide.position.abs() < 0.01)
        );
    }

    #[test]
    fn locked_objects_are_not_hit_testable() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        app.doc.objects[index].locked = true;
        let bounds = bounds_of(&mut app, index);
        let hit = app.hit_test(bounds.center());
        assert_ne!(hit, Some(index));
    }

    #[test]
    fn new_document_clears_objects_and_project_path() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        app.project_path = Some(PathBuf::from("dummy.0vk"));
        app.new_document();
        assert!(app.doc.objects.is_empty());
        assert!(app.selected.is_none());
        assert!(app.project_path.is_none());
    }

    #[test]
    fn initial_document_is_blank() {
        let doc = initial_document();
        assert!(doc.objects.is_empty());
        assert_eq!(doc.width, 1024.0);
        assert_eq!(doc.height, 1024.0);
    }

    #[test]
    fn ui_uses_bundled_japanese_font() {
        let definitions = japanese_font_definitions();
        assert!(definitions.font_data.contains_key("noto_sans_jp"));
        assert!(
            definitions
                .families
                .get(&egui::FontFamily::Proportional)
                .is_some_and(|families| families.iter().any(|name| name == "noto_sans_jp"))
        );
    }

    #[test]
    fn document_size_presets_resize_artboard() {
        let mut app = test_app();
        app.studio_tab = StudioTab::Properties;
        let mut harness = harness(app);
        harness.run();
        harness.get_by_label("1920×1080").click();
        harness.run();
        assert_eq!(harness.state().doc.width, 1920.0);
        assert_eq!(harness.state().doc.height, 1080.0);
    }

    #[test]
    fn align_selected_centers_shape() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        app.align_selected(Some(1), Some(1));
        let index = app.selected.unwrap();
        let bounds = bounds_of(&mut app, index);
        assert!((bounds.center().x - app.doc.width / 2.0).abs() < 0.01);
        assert!((bounds.center().y - app.doc.height / 2.0).abs() < 0.01);
    }

    #[test]
    fn autosave_restores_document() {
        let mut app = test_app();
        std::fs::create_dir_all("target/test-output").unwrap();
        app.autosave_path = PathBuf::from("target/test-output/autosave-restore.0vk");
        let _ = std::fs::remove_file(&app.autosave_path);
        app.dirty = true;
        app.last_autosave = -100.0;
        let ctx = egui::Context::default();
        app.maybe_autosave(&ctx);
        assert!(app.autosave_path.is_file());

        app.doc = Document::blank();
        app.restore_autosave();
        assert_eq!(app.doc.objects.len(), 3);
        assert!(app.project_path.is_none());
        let _ = std::fs::remove_file(&app.autosave_path);
    }

    #[test]
    fn path_hit_test_inside_and_outside() {
        let mut app = test_app();
        app.doc = Document::blank();
        app.doc.width = 100.0;
        app.doc.height = 100.0;
        app.doc.objects.push(Object {
            name: "path".to_owned(),
            visible: true,
            locked: false,
            opacity: 1.0,
            effects: Vec::new(),
            element: Element::Path(PathShape {
                commands: vec![
                    PathCommand::MoveTo { x: 0.0, y: 0.0 },
                    PathCommand::LineTo { x: 100.0, y: 0.0 },
                    PathCommand::LineTo { x: 100.0, y: 100.0 },
                    PathCommand::LineTo { x: 0.0, y: 100.0 },
                    PathCommand::Close,
                ],
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 100.0,
                base: Bounds::new(0.0, 0.0, 100.0, 100.0),
                paint: Paint::filled(Rgba::new(255, 0, 0, 255)),
                even_odd: false,
                transform: Transform::default(),
            }),
        });
        assert_eq!(app.hit_test(pos2(50.0, 50.0)), Some(0));
        assert_eq!(app.hit_test(pos2(150.0, 50.0)), None);
    }

    #[test]
    fn tool_rail_switches_tool() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();
        harness.get_by_label("図形ツール").click();
        harness.run();
        assert_eq!(harness.state().tool, Tool::Shape);
    }

    #[test]
    fn shape_type_selector_switches_tool() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();
        harness.get_by_label("図形ツール").click();
        harness.run();
        assert_eq!(harness.state().tool, Tool::Shape);

        harness.get_by_label("楕円").click();
        harness.run();
        assert_eq!(harness.state().shape_kind, ShapeKind::Ellipse);

        harness.get_by_label("星").click();
        harness.run();
        assert_eq!(harness.state().shape_kind, ShapeKind::Star);
    }

    #[test]
    fn shape_type_selector_converts_selected_shape() {
        let mut app = test_app();
        app.shape_kind = ShapeKind::Rect;
        app.add_element(Tool::Shape);
        app.studio_tab = StudioTab::Properties;
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("楕円").click();
        harness.run();
        let index = harness.state().selected.unwrap();
        assert!(matches!(
            harness.state().doc.objects[index].element,
            Element::Ellipse(_)
        ));

        harness.get_by_label("星").click();
        harness.run();
        assert!(matches!(
            harness.state().doc.objects[index].element,
            Element::Star(_)
        ));
    }

    #[test]
    fn creates_selected_shape_type() {
        let mut app = test_app();
        app.shape_kind = ShapeKind::Star;
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        assert!(matches!(app.doc.objects[index].element, Element::Star(_)));
        let bounds = bounds_of(&mut app, index);
        let center = pos2(bounds.x + bounds.w / 2.0, bounds.y + bounds.h / 2.0);
        assert_eq!(app.hit_test(center), Some(index));
    }

    #[test]
    fn text_element_has_measurable_bounds() {
        let mut app = test_app();
        app.add_element(Tool::Text);
        let index = app.selected.unwrap();
        let bounds = bounds_of(&mut app, index);
        assert!(bounds.w > 0.0);
        assert!(bounds.h > 0.0);

        let center = pos2(bounds.x + bounds.w / 2.0, bounds.y + bounds.h / 2.0);
        assert_eq!(app.hit_test(center), Some(index));
    }

    #[test]
    fn wrapping_text_increases_height() {
        let mut app = test_app();
        app.add_element(Tool::Text);
        let index = app.selected.unwrap();
        if let Element::Text(text) = &mut app.doc.objects[index].element {
            text.content =
                "これは折り返しのテストです。長い文章を幅に合わせて複数行にします。".to_owned();
            text.wrap_width = None;
        }
        let unwrapped = bounds_of(&mut app, index);
        if let Element::Text(text) = &mut app.doc.objects[index].element {
            text.wrap_width = Some(320.0);
        }
        let wrapped = bounds_of(&mut app, index);
        assert!(wrapped.w <= 321.0);
        assert!(wrapped.h > unwrapped.h);
    }

    #[test]
    fn auto_undo_records_inspector_changes() {
        let mut app = test_app();
        app.previous_doc = app.doc.clone();
        let before = app.doc.clone();
        app.doc.objects[0].opacity = 0.5;

        let ctx = egui::Context::default();
        app.finalize_undo(&ctx);
        assert_eq!(app.undo_stack.len(), 1);
        assert_eq!(app.undo_stack[0], before);

        app.undo();
        assert_eq!(app.doc, before);
    }

    #[test]
    fn resizing_rotated_shape_keeps_opposite_corner() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        app.doc.objects[index].element.transform_mut().rotation = 30.0;

        let bounds = bounds_of(&mut app, index);
        let transform = *app.doc.objects[index].element.transform();
        let matrix = transform.matrix(bounds.center());
        let view = unit_view();
        let anchor = matrix.point(pos2(bounds.x, bounds.y));
        let corner = view.to_screen(matrix.point(pos2(bounds.right(), bounds.bottom())));

        app.begin_drag(corner, view);
        app.drag_to(corner + vec2(40.0, 30.0), view, false);

        let resized = bounds_of(&mut app, index);
        let new_transform = *app.doc.objects[index].element.transform();
        let new_matrix = new_transform.matrix(resized.center());
        let new_anchor = new_matrix.point(pos2(resized.x, resized.y));

        assert!(resized.w > bounds.w || resized.h > bounds.h);
        assert!((new_anchor - anchor).length() < 0.5);
    }

    #[test]
    fn groups_and_ungroups_objects() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        app.add_element(Tool::Shape);
        let first = app.selected.unwrap();
        app.selected = Some(first - 1);
        app.extra_selected = vec![first];
        app.group_selected();

        assert_eq!(app.doc.objects.len(), 4);
        let group_index = app.selected.unwrap();
        match &app.doc.objects[group_index].element {
            Element::Group(group) => assert_eq!(group.children.len(), 2),
            _ => panic!("expected group"),
        }

        let mut engine = TextEngine::new();
        let _ = app.doc.objects[group_index].element.bounds(&mut engine);

        app.ungroup_selected();
        assert_eq!(app.doc.objects.len(), 5);
        assert_eq!(app.selected, Some(group_index));
    }

    #[test]
    fn object_tree_selects_and_ungroups_nested_group() {
        let mut app = test_app();
        app.selected = Some(1);
        app.extra_selected = vec![2];
        let inner_names: Vec<String> = [1usize, 2]
            .iter()
            .map(|index| app.doc.objects[*index].name.clone())
            .collect();
        app.group_selected();

        let inner_index = app.selected.unwrap();
        match &app.doc.objects[inner_index].element {
            Element::Group(group) => {
                assert_eq!(group.children.len(), 2);
                assert_eq!(group.children[0].name, inner_names[0]);
                assert_eq!(group.children[1].name, inner_names[1]);
            }
            _ => panic!("expected inner group"),
        }
        assert!(app.expanded.contains(&vec![inner_index]));

        app.selected = Some(inner_index);
        app.selected_child = Some(vec![1]);
        let path = vec![inner_index, 1];
        assert_eq!(app.selected_path(), Some(path.clone()));
        assert_eq!(app.selected_object().unwrap().name, inner_names[1]);
        let (bounds, _) = app.object_world(&path).expect("world bounds");
        assert!(bounds.w > 0.0 && bounds.h > 0.0);

        app.selected = Some(0);
        app.selected_child = None;
        app.extra_selected = vec![inner_index];
        app.group_selected();
        let outer_index = app.selected.unwrap();

        app.selected = Some(outer_index);
        app.selected_child = Some(vec![1]);
        app.ungroup_selected();
        match &app.doc.objects[outer_index].element {
            Element::Group(group) => assert_eq!(group.children.len(), 3),
            _ => panic!("expected outer group"),
        }
        assert_eq!(app.selected, Some(outer_index));
        assert_eq!(app.selected_child, Some(vec![1]));
        assert!(app.expanded.contains(&vec![outer_index]));
    }

    #[test]
    fn object_tree_selects_child_row() {
        let mut app = test_app();
        app.selected = Some(1);
        app.extra_selected = vec![2];
        app.group_selected();
        let group_index = app.selected.unwrap();

        let mut harness = harness(app);
        harness.run();
        harness.get_by_label("スター").click();
        harness.run();

        assert_eq!(harness.state().selected, Some(group_index));
        assert_eq!(harness.state().selected_child, Some(vec![0]));
    }

    #[test]
    fn grouping_non_contiguous_keeps_topmost_position() {
        let mut app = test_app();
        app.selected = Some(0);
        app.extra_selected = vec![2];
        app.group_selected();

        assert_eq!(app.doc.objects.len(), 2);
        assert_eq!(app.doc.objects[0].name, "スター");
        assert!(matches!(app.doc.objects[1].element, Element::Group(_)));
        assert_eq!(app.selected, Some(1));
    }

    #[test]
    fn object_tree_reorders_nested_child() {
        let mut app = test_app();
        app.selected = Some(1);
        app.extra_selected = vec![2];
        app.group_selected();
        let group_index = app.selected.unwrap();
        app.selected_child = Some(vec![0]);
        let first = app.doc.object(&[group_index, 0]).unwrap().name.clone();
        let second = app.doc.object(&[group_index, 1]).unwrap().name.clone();

        app.move_object(1);
        assert_eq!(app.selected_child, Some(vec![1]));
        assert_eq!(app.doc.object(&[group_index, 0]).unwrap().name, second);
        assert_eq!(app.doc.object(&[group_index, 1]).unwrap().name, first);
    }

    #[test]
    fn object_tree_keeps_expansion_after_reorder_and_delete() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        app.add_element(Tool::Shape);
        let second = app.selected.unwrap();
        app.selected = Some(second - 1);
        app.extra_selected = vec![second];
        app.group_selected();
        let group = app.selected.unwrap();
        assert!(app.expanded.contains(&vec![group]));

        app.add_element(Tool::Shape);
        let plain = app.selected.unwrap();
        app.selected = Some(group);
        app.move_object(1);
        assert_eq!(app.selected, Some(group + 1));
        assert!(app.expanded.contains(&vec![group + 1]));
        assert!(!app.expanded.contains(&vec![group]));

        app.selected = Some(plain - 1);
        app.delete_selected();
        assert!(app.expanded.contains(&vec![group]));
    }

    #[test]
    fn reorders_objects_by_drag() {
        let mut app = test_app();
        assert!(app.reorder_object(&[2], &[0], false));
        let names: Vec<&str> = app
            .doc
            .objects
            .iter()
            .map(|object| object.name.as_str())
            .collect();
        assert_eq!(names, ["ロゴタイプ", "背景パネル", "スター"]);
    }

    #[test]
    fn reorders_group_child_by_drag() {
        let mut app = test_app();
        app.selected = Some(1);
        app.extra_selected = vec![2];
        app.group_selected();
        let group = app.selected.unwrap();
        app.selected_child = Some(vec![1]);

        assert!(app.reorder_object(&[group, 1], &[group, 0], false));
        let Element::Group(shape) = &app.doc.objects[group].element else {
            panic!("expected group");
        };
        let names: Vec<&str> = shape
            .children
            .iter()
            .map(|object| object.name.as_str())
            .collect();
        assert_eq!(names, ["ロゴタイプ", "スター"]);
        assert_eq!(app.selected_child, Some(vec![0]));
    }

    #[test]
    fn object_right_click_menu_deletes_object() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();
        let before = harness.state().doc.objects.len();

        harness.get_by_label("スター").click_secondary();
        harness.run();
        harness.get_by_label("削除").click();
        harness.run();

        assert_eq!(harness.state().doc.objects.len(), before - 1);
        assert_eq!(harness.state().selected, None);
    }

    #[test]
    fn object_row_drag_reorders_in_ui() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();

        let source = harness.get_by_label("ロゴタイプ").rect().center();
        let target_rect = harness.get_by_label("背景パネル").rect();
        let target = pos2(target_rect.center().x, target_rect.bottom() - 3.0);

        harness.drag_at(source);
        harness.run();
        harness.hover_at(target);
        harness.run();
        harness.event(egui::Event::PointerButton {
            pos: target,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();

        let names: Vec<&str> = harness
            .state()
            .doc
            .objects
            .iter()
            .map(|object| object.name.as_str())
            .collect();
        assert_eq!(names, ["ロゴタイプ", "背景パネル", "スター"]);
    }

    #[test]
    fn group_effect_stack_adds_monochrome() {
        let mut app = test_app();
        app.selected = Some(1);
        app.extra_selected = vec![2];
        app.group_selected();
        app.studio_tab = StudioTab::Properties;
        let group = app.selected.unwrap();
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("＋ エフェクトを追加").click();
        harness.run();
        harness.get_by_label("モノクロ").click();
        harness.run();

        let effects = &harness.state().doc.objects[group].effects;
        assert_eq!(effects.len(), 1);
        assert!(matches!(effects[0].kind, EffectKind::Monochrome { .. }));
    }

    #[test]
    fn group_effect_stack_adds_partial_color() {
        let mut app = test_app();
        app.selected = Some(1);
        app.extra_selected = vec![2];
        app.group_selected();
        app.studio_tab = StudioTab::Properties;
        let group = app.selected.unwrap();
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("＋ エフェクトを追加").click();
        harness.run();
        harness.get_by_label("部分色変更").click();
        harness.run();

        let effects = &harness.state().doc.objects[group].effects;
        assert_eq!(effects.len(), 1);
        assert!(matches!(effects[0].kind, EffectKind::PartialColor { .. }));
    }

    #[test]
    fn mask_drag_moves_partial_color_mask() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        app.doc.objects[index].effects.push(Effect::partial_color());
        app.mask_edit = Some((vec![index], 0));
        let view = unit_view();
        let info = app.active_mask_info().expect("mask info");
        let center = view.point_to_screen(info.world, info.mask_bounds.center());
        let before = info.mask.clone();
        let object_width = info.object_bounds.w;

        assert!(app.begin_mask_drag(center, view));
        assert!(app.mask_drag_to(center + vec2(20.0, 10.0), view, false));
        app.mask_drag = None;

        let after = match &app.doc.objects[index].effects[0].kind {
            EffectKind::PartialColor { mask, .. } => mask.clone(),
            _ => panic!("expected partial color"),
        };
        assert!((after.x - before.x - 20.0 / object_width).abs() < 0.01);
        assert!(after.y > before.y);
    }

    #[test]
    fn mask_drag_resizes_and_rotates_partial_color_mask() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        let index = app.selected.unwrap();
        app.doc.objects[index].effects.push(Effect::partial_color());
        app.mask_edit = Some((vec![index], 0));
        let view = unit_view();
        let info = app.active_mask_info().expect("mask info");
        let before = info.mask.clone();
        let handle =
            view.point_to_screen(info.world, Handle::SouthEast.local_point(info.mask_bounds));
        assert!(app.begin_mask_drag(handle, view));
        assert!(app.mask_drag_to(handle + vec2(20.0, 20.0), view, false));
        app.mask_drag = None;

        let resized = match &app.doc.objects[index].effects[0].kind {
            EffectKind::PartialColor { mask, .. } => mask.clone(),
            _ => panic!("expected partial color"),
        };
        assert!(resized.w > before.w);
        assert!(resized.h > before.h);

        let info = app.active_mask_info().expect("mask info");
        let center = view.point_to_screen(info.world, info.mask_bounds.center());
        let top_mid = view.point_to_screen(
            info.world,
            pos2(info.mask_bounds.center().x, info.mask_bounds.y),
        );
        let direction = (top_mid - center).normalized();
        let rotate_handle = top_mid + direction * rotation_handle_distance();
        assert!(app.begin_mask_drag(rotate_handle, view));
        assert!(app.mask_drag_to(center + vec2(100.0, 0.0), view, false));
        app.mask_drag = None;

        let rotated = match &app.doc.objects[index].effects[0].kind {
            EffectKind::PartialColor { mask, .. } => mask.rotation,
            _ => panic!("expected partial color"),
        };
        assert!((rotated - 90.0).abs() < 8.0);
    }

    #[test]
    fn text_handles_scale_font_size() {
        let mut app = test_app();
        app.selected = Some(2);
        let before = app.doc.objects[2].element.bounds(&mut app.engine);
        let before_size = match &app.doc.objects[2].element {
            Element::Text(text) => text.size,
            _ => panic!("expected text"),
        };
        let view = unit_view();
        let handle = pos2(before.right(), before.bottom());

        app.begin_drag(handle, view);
        app.drag_to(handle + vec2(90.0, 50.0), view, false);

        let after = app.doc.objects[2].element.bounds(&mut app.engine);
        let after_size = match &app.doc.objects[2].element {
            Element::Text(text) => text.size,
            _ => panic!("expected text"),
        };
        assert!(after_size > before_size, "{after_size} <= {before_size}");
        assert!((after.x - before.x).abs() < 0.5);
        assert!((after.y - before.y).abs() < 0.5);
    }

    #[test]
    fn rotated_text_resize_keeps_opposite_corner() {
        let mut app = test_app();
        app.selected = Some(2);
        app.doc.objects[2].element.transform_mut().rotation = 25.0;
        let before = app.doc.objects[2].element.bounds(&mut app.engine);
        let transform = *app.doc.objects[2].element.transform();
        let view = unit_view();
        let handle = Handle::SouthEast;
        let handle_screen = view.point_to_screen(
            transform.matrix(before.center()),
            handle.local_point(before),
        );
        let anchor_local = Handle::NorthWest.local_point(before);
        let anchor_before = transform.matrix(before.center()).point(anchor_local);

        app.begin_drag(handle_screen, view);
        app.drag_to(handle_screen + vec2(70.0, 35.0), view, false);

        let after = app.doc.objects[2].element.bounds(&mut app.engine);
        let after_transform = *app.doc.objects[2].element.transform();
        let anchor_after = after_transform
            .matrix(after.center())
            .point(Handle::NorthWest.local_point(after));
        assert!((anchor_after - anchor_before).length() < 0.5);
    }

    #[test]
    fn boolean_union_creates_path() {
        let mut app = test_app();
        app.add_element(Tool::Shape);
        app.add_element(Tool::Shape);
        let second = app.selected.unwrap();
        app.selected = Some(second - 1);
        app.extra_selected = vec![second];
        app.boolean_selected(BooleanOp::Union);

        assert_eq!(app.doc.objects.len(), 4);
        let index = app.selected.unwrap();
        match &app.doc.objects[index].element {
            Element::Path(path) => assert!(!path.commands.is_empty()),
            _ => panic!("expected path"),
        }
    }

    #[test]
    fn multi_selection_moves_together() {
        let mut app = test_app();
        app.snap_enabled = false;
        app.add_element(Tool::Shape);
        app.add_element(Tool::Shape);
        let second = app.selected.unwrap();
        app.selected = Some(second - 1);
        app.extra_selected = vec![second];
        let first_before = bounds_of(&mut app, second - 1);
        let second_before = bounds_of(&mut app, second);
        let view = unit_view();
        let center = pos2(
            first_before.x + first_before.w / 2.0,
            first_before.y + first_before.h / 2.0,
        );

        app.begin_drag(center, view);
        app.drag_to(center + vec2(30.0, 20.0), view, false);

        let first_after = bounds_of(&mut app, second - 1);
        let second_after = bounds_of(&mut app, second);
        assert!((first_after.x - (first_before.x + 30.0)).abs() < 0.01);
        assert!((second_after.x - (second_before.x + 30.0)).abs() < 0.01);
    }

    #[test]
    fn autosaves_dirty_document() {
        let mut app = test_app();
        std::fs::create_dir_all("target/test-output").unwrap();
        app.autosave_path = PathBuf::from("target/test-output/autosave-test.0vk");
        let _ = std::fs::remove_file(&app.autosave_path);
        app.dirty = true;
        app.last_autosave = -100.0;
        let ctx = egui::Context::default();
        app.maybe_autosave(&ctx);
        assert!(app.autosave_path.is_file());
        let loaded = crate::project::load(&app.autosave_path).expect("load autosave");
        assert_eq!(loaded.objects.len(), app.doc.objects.len());
    }

    #[test]
    fn toolbar_adds_and_undo_restores_object() {
        let app = test_app();
        let initial = app.doc.objects.len();
        let mut harness = harness(app);
        harness.run();

        harness
            .get_all_by_label("オブジェクト")
            .next()
            .unwrap()
            .click();
        harness.run();
        harness.get_by_label("図形を追加").click();
        harness.run();
        assert_eq!(harness.state().doc.objects.len(), initial + 1);

        harness.get_by_label("元に戻す").click();
        harness.run();
        assert_eq!(harness.state().doc.objects.len(), initial);
    }

    #[test]
    fn menu_opens_svg_import_dialog() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("ファイル").click();
        harness.run();
        harness.get_by_label("SVG を読み込む...").click();
        harness.run();

        let dialog = harness.state().file_dialog.as_ref().expect("dialog");
        assert_eq!(dialog.action, FileAction::ImportSvg);
    }

    #[test]
    fn menu_opens_font_manager() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("ファイル").click();
        harness.run();
        harness.get_by_label("フォント管理...").click();
        harness.run();
        assert!(harness.state().show_fonts);

        harness.get_by_label("フォントを追加...").click();
        harness.run();
        let dialog = harness.state().file_dialog.as_ref().expect("dialog");
        assert_eq!(dialog.action, FileAction::ImportFont);
    }

    #[test]
    fn menu_opens_svg_shape_dialog() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();

        harness
            .get_all_by_label("オブジェクト")
            .next()
            .unwrap()
            .click();
        harness.run();
        harness.get_by_label("SVG図形を追加...").click();
        harness.run();

        let dialog = harness.state().file_dialog.as_ref().expect("dialog");
        assert_eq!(dialog.action, FileAction::ImportSvgShape);
    }

    #[test]
    fn save_menu_opens_project_dialog_with_0vk_name() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("ファイル").click();
        harness.run();
        harness.get_by_label("保存").click();
        harness.run();

        let dialog = harness.state().file_dialog.as_ref().expect("dialog");
        assert_eq!(dialog.action, FileAction::SaveProject);
    }

    #[test]
    fn ctrl_click_multi_select_and_group() {
        let app = test_app();
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("ロゴタイプ").click();
        harness.run();
        assert_eq!(harness.state().selected, Some(2));

        harness
            .get_by_label("スター")
            .click_modifiers(egui::Modifiers::COMMAND);
        harness.run();
        assert_eq!(harness.state().selected, Some(2));
        assert!(harness.state().extra_selected.contains(&1));

        harness
            .get_all_by_label("オブジェクト")
            .next()
            .unwrap()
            .click();
        harness.run();
        harness.get_by_label("グループ化").click();
        harness.run();
        assert_eq!(harness.state().doc.objects.len(), 2);
        assert!(matches!(
            harness.state().doc.objects[1].element,
            Element::Group(_)
        ));

        harness
            .get_all_by_label("オブジェクト")
            .next()
            .unwrap()
            .click();
        harness.run();
        harness.get_by_label("グループ解除").click();
        harness.run();
        assert_eq!(harness.state().doc.objects.len(), 3);
    }

    #[test]
    fn save_dialog_writes_0vk_project() {
        let dir = PathBuf::from("target/test-output/ui-save");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo.0vk");
        let _ = std::fs::remove_file(&path);

        let mut app = test_app();
        app.last_dir = dir;
        let mut harness = harness(app);
        harness.run();

        harness.get_by_label("ファイル").click();
        harness.run();
        harness.get_by_label("保存").click();
        harness.run();
        harness.get_by_label("保存").click();
        harness.run();

        assert!(path.is_file(), "project file was not written");
        assert_eq!(
            harness.state().project_path.as_deref(),
            Some(path.as_path())
        );
        let loaded = crate::project::load(&path).expect("load saved project");
        assert_eq!(loaded.objects.len(), 3);
    }
}
