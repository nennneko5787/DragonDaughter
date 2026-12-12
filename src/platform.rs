use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
use std::sync::OnceLock;

pub const AUTOSAVE_FILE: &str = ".dragon-daughter-autosave.0vk";

#[cfg(target_os = "android")]
static ANDROID_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Stores the Android app-private directory before the editor starts.
#[cfg(target_os = "android")]
pub fn set_android_data_dir(path: PathBuf) {
    let _ = ANDROID_DATA_DIR.set(path);
}

pub fn is_mobile() -> bool {
    cfg!(any(target_os = "android", target_os = "ios"))
}

/// Directory used for projects and imports.
///
/// Linux / Windows keep the current-directory behavior, macOS uses the
/// writable `~/Documents/DragonDaughter` folder, and mobile platforms use the
/// sandbox's `Documents` directory so paths never point at an unwritable
/// working directory.
pub fn documents_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(dir) = macos_documents_dir(std::env::var_os("HOME").map(PathBuf::from)) {
        return dir;
    }
    documents_dir_for(
        is_mobile(),
        mobile_root(),
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    )
}

pub fn ensure_documents_dir() -> PathBuf {
    let dir = documents_dir();
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Default directory for PNG / SVG exports.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn export_dir() -> PathBuf {
    export_dir_for(is_mobile(), &documents_dir())
}

/// Default location of the rolling autosave file.
pub fn autosave_path() -> PathBuf {
    autosave_path_for(
        is_mobile(),
        &documents_dir(),
        &std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    )
}

/// App-managed font library.
///
/// Android / iOS and macOS keep it next to the visible Documents folder.
/// Linux uses `$XDG_DATA_HOME/DragonDaughter/fonts` and Windows uses
/// `%APPDATA%/DragonDaughter/fonts`.
pub fn fonts_dir() -> PathBuf {
    if is_mobile() || cfg!(target_os = "macos") {
        return fonts_dir_for_documents(&documents_dir());
    }
    desktop_app_data_dir()
        .unwrap_or_else(|| documents_dir().join("DragonDaughter"))
        .join("fonts")
}

pub fn ensure_fonts_dir() -> PathBuf {
    let dir = fonts_dir();
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn fonts_dir_for_documents(documents: &Path) -> PathBuf {
    documents.join("Fonts")
}

fn desktop_app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(|dir| PathBuf::from(dir).join("DragonDaughter"))
    }
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "android",
        target_os = "ios"
    )))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local").join("share"))
            })
            .map(|dir| dir.join("DragonDaughter"))
    }
    #[cfg(target_os = "macos")]
    {
        None
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        None
    }
}

/// Home shortcut for the file browser (`Documents` on mobile and macOS).
pub fn home_dir() -> Option<PathBuf> {
    if is_mobile() || cfg!(target_os = "macos") {
        Some(documents_dir())
    } else {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

fn mobile_root() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        ANDROID_DATA_DIR.get().cloned()
    }
    #[cfg(target_os = "ios")]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        None
    }
}

fn documents_dir_for(mobile: bool, root: Option<PathBuf>, cwd: PathBuf) -> PathBuf {
    if mobile {
        root.map(|root| root.join("Documents"))
            .unwrap_or_else(|| std::env::temp_dir().join("DragonDaughter"))
    } else {
        cwd
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn macos_documents_dir(home: Option<PathBuf>) -> Option<PathBuf> {
    home.map(|home| home.join("Documents").join("DragonDaughter"))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn export_dir_for(mobile: bool, documents: &Path) -> PathBuf {
    if mobile {
        documents.join("exports")
    } else {
        PathBuf::from("exports")
    }
}

fn autosave_path_for(mobile: bool, documents: &Path, cwd: &Path) -> PathBuf {
    if mobile {
        documents.join(AUTOSAVE_FILE)
    } else {
        cwd.join(AUTOSAVE_FILE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_documents_and_export_dirs_are_in_app_storage() {
        let documents =
            documents_dir_for(true, Some(PathBuf::from("app-root")), PathBuf::from("work"));
        assert_eq!(documents, PathBuf::from("app-root").join("Documents"));
        assert_eq!(
            export_dir_for(true, &documents),
            PathBuf::from("app-root").join("Documents").join("exports")
        );
    }

    #[test]
    fn desktop_paths_keep_current_directory_layout() {
        let documents = documents_dir_for(false, None, PathBuf::from("work"));
        assert_eq!(documents, PathBuf::from("work"));
        assert_eq!(export_dir_for(false, &documents), PathBuf::from("exports"));
    }

    #[test]
    fn autosave_uses_documents_directory_on_mobile() {
        let documents = PathBuf::from("app-root").join("Documents");
        assert_eq!(
            autosave_path_for(true, &documents, Path::new("work")),
            documents.join(AUTOSAVE_FILE)
        );
        assert_eq!(
            autosave_path_for(false, &documents, Path::new("work")),
            Path::new("work").join(AUTOSAVE_FILE)
        );
    }

    #[test]
    fn macos_uses_a_writable_documents_directory() {
        let documents = macos_documents_dir(Some(PathBuf::from("home")));
        assert_eq!(
            documents,
            Some(
                PathBuf::from("home")
                    .join("Documents")
                    .join("DragonDaughter")
            )
        );
        assert_eq!(macos_documents_dir(None), None);
    }

    #[test]
    fn mobile_fonts_dir_is_in_documents() {
        let documents = PathBuf::from("app-root").join("Documents");
        assert_eq!(fonts_dir_for_documents(&documents), documents.join("Fonts"));
    }
}
