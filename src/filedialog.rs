use std::path::{Path, PathBuf};

use eframe::egui;
use egui::Key;

use crate::icons;
use crate::platform;

pub const PROJECT_EXTENSION: &str = "0vk";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAction {
    OpenProject,
    SaveProject,
    ImportSvg,
    ImportSvgShape,
    ImportImage,
    ImportFont,
}

impl FileAction {
    pub fn title(self) -> &'static str {
        match self {
            Self::OpenProject => "プロジェクトを開く",
            Self::SaveProject => "プロジェクトを保存",
            Self::ImportSvg => "SVG を読み込む",
            Self::ImportSvgShape => "SVG 図形を読み込む",
            Self::ImportImage => "画像を読み込む",
            Self::ImportFont => "フォントを追加",
        }
    }

    pub fn confirm_label(self) -> &'static str {
        match self {
            Self::OpenProject | Self::ImportSvg | Self::ImportSvgShape | Self::ImportImage => {
                "開く"
            }
            Self::ImportFont => "追加",
            Self::SaveProject => "保存",
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::OpenProject => &[PROJECT_EXTENSION],
            Self::SaveProject => &[PROJECT_EXTENSION],
            Self::ImportSvg | Self::ImportSvgShape => &["svg"],
            Self::ImportImage => &["png", "jpg", "jpeg"],
            Self::ImportFont => crate::fonts::FONT_EXTENSIONS,
        }
    }

    pub fn default_extension(self) -> &'static str {
        match self {
            Self::OpenProject | Self::SaveProject => PROJECT_EXTENSION,
            Self::ImportSvg | Self::ImportSvgShape => "svg",
            Self::ImportImage => "png",
            Self::ImportFont => "ttf",
        }
    }

    pub fn is_save(self) -> bool {
        self == Self::SaveProject
    }
}

struct Entry {
    path: PathBuf,
    name: String,
    is_dir: bool,
}

pub struct FileDialog {
    pub action: FileAction,
    pub open: bool,
    dir: PathBuf,
    location: String,
    file_name: String,
    entries: Vec<Entry>,
    error: Option<String>,
    show_hidden: bool,
}

impl FileDialog {
    pub fn new(action: FileAction, start: Option<&Path>, default_name: impl Into<String>) -> Self {
        let mut dir = start
            .map(Path::to_path_buf)
            .unwrap_or_else(platform::documents_dir);
        if dir.is_file() {
            dir.pop();
        }
        if !dir.is_dir() {
            dir = platform::documents_dir();
        }

        let location = dir.to_string_lossy().into_owned();
        let mut dialog = Self {
            action,
            open: true,
            dir,
            location,
            file_name: default_name.into(),
            entries: Vec::new(),
            error: None,
            show_hidden: false,
        };
        dialog.refresh();
        dialog
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        let mut open = self.open;
        let mut confirmed = None;
        let width = (ctx.viewport_rect().width() - 32.0).clamp(300.0, 620.0);

        egui::Window::new(self.action.title())
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(width)
            .min_width((width * 0.75).min(460.0))
            .show(ctx, |ui| {
                confirmed = self.contents(ui);
                if ui.input(|input| input.key_pressed(Key::Escape)) {
                    self.open = false;
                }
            });

        self.open = open && self.open && confirmed.is_none();
        if confirmed.is_some() {
            self.open = false;
        }
        confirmed
    }

    fn contents(&mut self, ui: &mut egui::Ui) -> Option<PathBuf> {
        ui.horizontal(|ui| {
            if action_button(ui, icons::ARROW_UPWARD, "上へ").clicked()
                && let Some(parent) = self.dir.parent()
            {
                self.navigate(parent.to_path_buf());
            }
            let home_label = if platform::is_mobile() {
                "書類"
            } else {
                "ホーム"
            };
            if action_button(ui, icons::HOME, home_label).clicked()
                && let Some(home) = platform::home_dir()
            {
                self.navigate(home);
            }
            if action_button(ui, icons::REFRESH, "更新").clicked() {
                self.refresh();
            }
        });

        ui.horizontal(|ui| {
            ui.label("場所");
            let width = (ui.available_width() - 64.0).max(120.0);
            let response =
                ui.add(egui::TextEdit::singleline(&mut self.location).desired_width(width));
            if ui.button("移動").clicked()
                || (response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)))
            {
                self.apply_location();
            }
        });

        ui.horizontal(|ui| {
            if ui.checkbox(&mut self.show_hidden, "隠しファイル").changed() {
                self.refresh();
            }
            ui.label(
                egui::RichText::new(format!("{} ファイル", self.action.extensions().join(" / ")))
                    .small()
                    .color(egui::Color32::GRAY),
            );
        });

        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::from_rgb(0xF2, 0x8B, 0x82), error);
        }

        ui.separator();
        let mut navigate_to: Option<PathBuf> = None;
        let mut selected_name: Option<String> = None;
        let mut double_clicked = false;
        let mobile = platform::is_mobile();
        let row_height = if mobile { 34.0 } else { 22.0 };
        let list_height = if mobile {
            (ui.ctx().viewport_rect().height() * 0.32).clamp(96.0, 240.0)
        } else {
            300.0
        };
        egui::ScrollArea::vertical()
            .max_height(list_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for entry in &self.entries {
                    let color = ui.visuals().text_color();
                    let glyph = if entry.is_dir {
                        icons::FOLDER
                    } else {
                        icons::icon_for_file(&entry.name)
                    };
                    let atoms = (
                        egui::RichText::new(glyph)
                            .font(icons::font(if mobile { 20.0 } else { 16.0 }))
                            .color(color),
                        egui::RichText::new(&entry.name)
                            .size(if mobile { 16.0 } else { 13.0 })
                            .color(color),
                    );
                    if entry.is_dir {
                        let row = ui.add(
                            egui::Button::new(atoms)
                                .frame(false)
                                .min_size(egui::vec2(ui.available_width(), row_height)),
                        );
                        if row.on_hover_text("フォルダを開く").clicked() {
                            navigate_to = Some(entry.path.clone());
                            break;
                        }
                    } else {
                        let selected = self.file_name == entry.name;
                        let response = ui.add(
                            egui::Button::new(atoms)
                                .frame(false)
                                .selected(selected)
                                .min_size(egui::vec2(ui.available_width(), row_height)),
                        );
                        if response.clicked() {
                            selected_name = Some(entry.name.clone());
                        }
                        if response.double_clicked() {
                            selected_name = Some(entry.name.clone());
                            double_clicked = true;
                        }
                    }
                }
                if self.entries.is_empty() {
                    ui.label(
                        egui::RichText::new("このフォルダに該当するファイルはありません")
                            .color(egui::Color32::GRAY),
                    );
                }
            });

        if let Some(name) = selected_name {
            self.file_name = name;
            self.error = None;
        }
        if let Some(dir) = navigate_to {
            self.navigate(dir);
            return None;
        }
        if double_clicked {
            return self.confirmed_path();
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("ファイル名");
            ui.add(egui::TextEdit::singleline(&mut self.file_name).desired_width(f32::INFINITY));
        });

        ui.add_space(6.0);
        let mut confirmed = None;
        ui.horizontal(|ui| {
            if ui.button("キャンセル").clicked() {
                self.open = false;
            }
            if ui.button(self.action.confirm_label()).clicked() {
                confirmed = self.confirmed_path();
            }
        });

        confirmed
    }

    fn confirmed_path(&mut self) -> Option<PathBuf> {
        let name = self.file_name.trim();
        if name.is_empty() {
            self.error = Some("ファイル名を入力してください".to_owned());
            return None;
        }
        let mut path = self.dir.join(name);
        if path.extension().is_none() {
            path.set_extension(self.action.default_extension());
        }

        if self.action.is_save() {
            if let Some(parent) = path.parent()
                && !parent.is_dir()
            {
                self.error = Some("保存先のフォルダがありません".to_owned());
                return None;
            }
            self.error = None;
            Some(path)
        } else if path.is_file() {
            self.error = None;
            Some(path)
        } else {
            self.error = Some(format!("ファイルが見つかりません: {}", path.display()));
            None
        }
    }

    fn apply_location(&mut self) {
        let path = PathBuf::from(self.location.trim());
        if path.is_dir() {
            self.navigate(path);
        } else if path.is_file() {
            if let Some(parent) = path.parent() {
                self.dir = parent.to_path_buf();
            }
            if let Some(name) = path.file_name() {
                self.file_name = name.to_string_lossy().into_owned();
            }
            self.location = self.dir.to_string_lossy().into_owned();
            self.refresh();
        } else {
            self.error = Some(format!("フォルダが見つかりません: {}", path.display()));
        }
    }

    fn navigate(&mut self, dir: PathBuf) {
        if !dir.is_dir() {
            self.error = Some(format!("フォルダが見つかりません: {}", dir.display()));
            return;
        }
        self.dir = dir;
        self.location = self.dir.to_string_lossy().into_owned();
        self.error = None;
        self.refresh();
    }

    fn refresh(&mut self) {
        self.entries.clear();
        let Ok(read_dir) = std::fs::read_dir(&self.dir) else {
            self.error = Some(format!("フォルダを読めません: {}", self.dir.display()));
            return;
        };

        for entry in read_dir.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            if !self.show_hidden && name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if file_type.is_dir() {
                self.entries.push(Entry {
                    path,
                    name,
                    is_dir: true,
                });
            } else if file_type.is_file() && self.matches_filter(&path) {
                self.entries.push(Entry {
                    path,
                    name,
                    is_dir: false,
                });
            }
        }

        self.entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }

    fn matches_filter(&self, path: &Path) -> bool {
        let Some(extension) = path.extension() else {
            return false;
        };
        let extension = extension.to_string_lossy().to_lowercase();
        self.action
            .extensions()
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&extension))
    }
}

fn action_button(ui: &mut egui::Ui, glyph: &str, label: &str) -> egui::Response {
    let color = ui.visuals().text_color();
    ui.add(egui::Button::new((
        egui::RichText::new(glyph)
            .font(icons::font(15.0))
            .color(color),
        egui::RichText::new(label).size(12.0).color(color),
    )))
}

pub fn default_project_name() -> String {
    format!("logo.{PROJECT_EXTENSION}")
}

pub fn project_file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(default_project_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_dialog_adds_project_extension() {
        let dir = PathBuf::from("target/test-output/file-dialog");
        std::fs::create_dir_all(&dir).unwrap();
        let mut dialog = FileDialog::new(FileAction::SaveProject, Some(&dir), "logo");
        dialog.file_name = "untitled".to_owned();
        let path = dialog.confirmed_path().expect("path");
        assert_eq!(path.file_name().unwrap(), "untitled.0vk");
    }

    #[test]
    fn open_dialog_rejects_missing_file() {
        let dir = PathBuf::from("target/test-output/file-dialog");
        std::fs::create_dir_all(&dir).unwrap();
        let mut dialog = FileDialog::new(FileAction::OpenProject, Some(&dir), "");
        dialog.file_name = "missing.0vk".to_owned();
        assert!(dialog.confirmed_path().is_none());
    }
}
