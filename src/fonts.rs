use std::fs;
use std::path::{Path, PathBuf};

use crate::platform;

/// Extensions accepted by the in-app font library.
pub const FONT_EXTENSIONS: &[&str] = &["ttf", "otf", "ttc", "otc"];

pub fn is_font_path(path: &Path) -> bool {
    path.extension()
        .map(|extension| {
            let extension = extension.to_string_lossy().to_lowercase();
            FONT_EXTENSIONS
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(&extension))
        })
        .unwrap_or(false)
}

pub fn installed_font_files() -> Vec<PathBuf> {
    installed_font_files_in(&platform::fonts_dir())
}

fn installed_font_files_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_font_path(path))
        .collect();
    files.sort_by_key(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    files
}

/// Copies a font file into the app font library.
pub fn install(source: &Path) -> Result<PathBuf, String> {
    install_in(&platform::ensure_fonts_dir(), source)
}

/// Writes font bytes received from a platform document picker into the library.
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
pub fn install_bytes(file_name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    install_bytes_in(&platform::ensure_fonts_dir(), file_name, bytes)
}

#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
fn install_bytes_in(dir: &Path, file_name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let file_name = Path::new(file_name)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| "フォントのファイル名を取得できません".to_owned())?;
    if !is_font_path(Path::new(&file_name)) {
        return Err("対応していないフォント形式です（ttf / otf / ttc / otc）".to_owned());
    }
    validate_font_data(bytes)?;

    fs::create_dir_all(dir).map_err(|error| format!("フォント保存先を作成できません: {error}"))?;
    let name = unique_font_name(&file_name, |candidate| dir.join(candidate).exists());
    let destination = dir.join(name);
    fs::write(&destination, bytes).map_err(|error| format!("フォントを保存できません: {error}"))?;
    Ok(destination)
}

fn install_in(dir: &Path, source: &Path) -> Result<PathBuf, String> {
    if !is_font_path(source) {
        return Err("対応していないフォント形式です（ttf / otf / ttc / otc）".to_owned());
    }
    if !source.is_file() {
        return Err(format!("フォントが見つかりません: {}", source.display()));
    }
    validate_font(source)?;

    fs::create_dir_all(dir).map_err(|error| format!("フォント保存先を作成できません: {error}"))?;
    let file_name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| "フォントのファイル名を取得できません".to_owned())?;

    let direct = dir.join(&file_name);
    if direct.exists() && same_file(source, &direct) {
        return Ok(direct);
    }

    let name = unique_font_name(&file_name, |candidate| dir.join(candidate).exists());
    let destination = dir.join(name);
    fs::copy(source, &destination).map_err(|error| format!("フォントを保存できません: {error}"))?;
    Ok(destination)
}

/// Removes a font from the app library.
pub fn remove(path: &Path) -> Result<(), String> {
    let dir = platform::fonts_dir();
    let canonical_dir = fs::canonicalize(&dir)
        .map_err(|error| format!("フォント保存先を確認できません: {error}"))?;
    let canonical_path =
        fs::canonicalize(path).map_err(|error| format!("フォントが見つかりません: {error}"))?;
    if !canonical_path.starts_with(&canonical_dir) {
        return Err("フォント保存先のファイルではありません".to_owned());
    }
    fs::remove_file(&canonical_path).map_err(|error| format!("フォントを削除できません: {error}"))
}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn validate_font(path: &Path) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|error| format!("フォントを読めません: {error}"))?;
    validate_font_data(&bytes)
}

fn validate_font_data(bytes: &[u8]) -> Result<(), String> {
    let mut db = usvg::fontdb::Database::new();
    db.load_font_data(bytes.to_vec());
    if db.faces().next().is_none() {
        return Err("フォントに有効な字形がありません".to_owned());
    }
    Ok(())
}

fn same_file(first: &Path, second: &Path) -> bool {
    match (fs::canonicalize(first), fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => false,
    }
}

fn unique_font_name(file_name: &str, exists: impl Fn(&str) -> bool) -> String {
    if !exists(file_name) {
        return file_name.to_owned();
    }

    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "font".to_owned());
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();

    for number in 2..10_000 {
        let candidate = format!("{stem} ({number}){extension}");
        if !exists(&candidate) {
            return candidate;
        }
    }

    format!("{stem}-{}{extension}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font_source() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("MaterialSymbolsRounded_Filled-Regular.ttf")
    }

    #[test]
    fn accepts_supported_font_extensions() {
        for name in ["a.ttf", "a.OTF", "a.ttc", "a.otc"] {
            assert!(is_font_path(Path::new(name)), "{name}");
        }
        for name in ["a.png", "a.svg", "font"] {
            assert!(!is_font_path(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn unique_font_name_adds_suffix() {
        let existing = ["Logo.otf", "Logo (2).otf"];
        assert_eq!(
            unique_font_name("Logo.otf", |name| existing.contains(&name)),
            "Logo (3).otf"
        );
        assert_eq!(
            unique_font_name("Other.ttf", |name| existing.contains(&name)),
            "Other.ttf"
        );
    }

    #[test]
    fn installs_font_into_library() {
        let dir = PathBuf::from("target/test-output/font-library");
        let _ = fs::remove_dir_all(&dir);
        let library = dir.join("library");
        let installed = install_in(&library, &font_source()).expect("install font");
        assert!(installed.starts_with(&library));
        assert!(installed.is_file());
        assert!(installed_font_files_in(&library).contains(&installed));
    }

    #[test]
    fn installs_font_bytes_into_library() {
        let dir = PathBuf::from("target/test-output/font-bytes");
        let _ = fs::remove_dir_all(&dir);
        let library = dir.join("library");
        let bytes = fs::read(font_source()).expect("read font");
        let installed =
            install_bytes_in(&library, "Picked Font.ttf", &bytes).expect("install bytes");
        assert!(installed.starts_with(&library));
        assert_eq!(installed.file_name().unwrap(), "Picked Font.ttf");
        assert!(installed.is_file());
    }

    #[test]
    fn lists_only_font_files_in_library() {
        let dir = PathBuf::from("target/test-output/font-list");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("A.ttf"), b"a").unwrap();
        fs::write(dir.join("B.png"), b"b").unwrap();
        let files = installed_font_files_in(&dir);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file_name().unwrap(), "A.ttf");
    }
}
