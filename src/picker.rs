#[cfg(any(target_os = "android", target_os = "ios"))]
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenKind {
    Project,
    Svg,
    SvgShape,
    Image,
    Font,
}

impl OpenKind {
    pub fn code(self) -> i32 {
        match self {
            Self::Project => 0,
            Self::Svg => 1,
            Self::SvgShape => 2,
            Self::Image => 3,
            Self::Font => 4,
        }
    }

    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::Project),
            1 => Some(Self::Svg),
            2 => Some(Self::SvgShape),
            3 => Some(Self::Image),
            4 => Some(Self::Font),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveKind {
    Project,
    Png,
    Svg,
}

impl SaveKind {
    pub fn code(self) -> i32 {
        match self {
            Self::Project => 0,
            Self::Png => 1,
            Self::Svg => 2,
        }
    }

    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::Project),
            1 => Some(Self::Png),
            2 => Some(Self::Svg),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum PickerEvent {
    Opened {
        kind: OpenKind,
        name: String,
        bytes: Vec<u8>,
    },
    Saved {
        kind: SaveKind,
        name: String,
    },
    Error(String),
    Cancelled,
}

#[cfg(any(target_os = "android", target_os = "ios"))]
static BUSY: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "android")]
use crate::android_picker as backend;
#[cfg(target_os = "ios")]
use crate::ios_picker as backend;

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn open(kind: OpenKind) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("ファイル選択を開いています".to_owned());
    }
    if let Err(error) = backend::open(kind) {
        BUSY.store(false, Ordering::SeqCst);
        return Err(error);
    }
    Ok(())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn save(kind: SaveKind, name: &str, bytes: &[u8]) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("ファイル選択を開いています".to_owned());
    }
    if let Err(error) = backend::save(kind, name, bytes) {
        BUSY.store(false, Ordering::SeqCst);
        return Err(error);
    }
    Ok(())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn take_event() -> Option<PickerEvent> {
    let event = backend::take_event();
    if event.is_some() {
        BUSY.store(false, Ordering::SeqCst);
    }
    event
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn open(_kind: OpenKind) -> Result<(), String> {
    Err("この環境ではファイルピッカーを利用できません".to_owned())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn save(_kind: SaveKind, _name: &str, _bytes: &[u8]) -> Result<(), String> {
    Err("この環境ではファイルピッカーを利用できません".to_owned())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn take_event() -> Option<PickerEvent> {
    None
}
