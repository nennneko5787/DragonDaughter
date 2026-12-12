use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::slice;
use std::sync::Mutex;

use crate::picker::{OpenKind, PickerEvent, SaveKind};

const MAX_FILE_BYTES: usize = 256 * 1024 * 1024;

static RESULT: Mutex<Option<PickerEvent>> = Mutex::new(None);

unsafe extern "C" {
    fn dd_ios_open_picker(kind: c_int);
    fn dd_ios_save_document(kind: c_int, name: *const c_char, data: *const u8, len: usize);
}

pub fn open(kind: OpenKind) -> Result<(), String> {
    unsafe { dd_ios_open_picker(kind.code()) };
    Ok(())
}

pub fn save(kind: SaveKind, name: &str, bytes: &[u8]) -> Result<(), String> {
    let name = CString::new(name).map_err(|_| "ファイル名が不正です".to_owned())?;
    unsafe {
        dd_ios_save_document(kind.code(), name.as_ptr(), bytes.as_ptr(), bytes.len());
    }
    Ok(())
}

pub fn take_event() -> Option<PickerEvent> {
    RESULT.lock().ok().and_then(|mut event| event.take())
}

fn set_event(event: PickerEvent) {
    if let Ok(mut slot) = RESULT.lock() {
        *slot = Some(event);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dd_ios_picker_opened(
    kind: c_int,
    name: *const c_char,
    data: *const u8,
    len: usize,
) {
    let Some(kind) = OpenKind::from_code(kind) else {
        return;
    };
    if len > MAX_FILE_BYTES || (data.is_null() && len > 0) {
        set_event(PickerEvent::Error("ファイルが大きすぎます".to_owned()));
        return;
    }
    let name = if name.is_null() {
        "file".to_owned()
    } else {
        unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned()
    };
    let bytes = if len == 0 {
        Vec::new()
    } else {
        unsafe { slice::from_raw_parts(data, len) }.to_vec()
    };
    set_event(PickerEvent::Opened { kind, name, bytes });
}

#[unsafe(no_mangle)]
pub extern "C" fn dd_ios_picker_saved(kind: c_int, name: *const c_char) {
    let Some(kind) = SaveKind::from_code(kind) else {
        return;
    };
    let name = if name.is_null() {
        "file".to_owned()
    } else {
        unsafe { CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned()
    };
    set_event(PickerEvent::Saved { kind, name });
}

#[unsafe(no_mangle)]
pub extern "C" fn dd_ios_picker_error(message: *const c_char) {
    let message = if message.is_null() {
        "ファイルを読み込めませんでした".to_owned()
    } else {
        unsafe { CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    };
    set_event(PickerEvent::Error(message));
}

#[unsafe(no_mangle)]
pub extern "C" fn dd_ios_picker_cancelled() {
    set_event(PickerEvent::Cancelled);
}
