use std::sync::Mutex;

use jni::objects::{JByteArray, JClass, JObject, JString};
use jni::sys::{jint, jobject};
use jni::{EnvUnowned, JValue, JavaVM};

use crate::picker::{OpenKind, PickerEvent, SaveKind};

const OPEN_BASE: i32 = 1100;
const SAVE_BASE: i32 = 1200;

static CONTEXT: Mutex<Option<(usize, usize)>> = Mutex::new(None);
static RESULT: Mutex<Option<PickerEvent>> = Mutex::new(None);

pub fn set_context(app: &android_activity::AndroidApp) {
    if let Ok(mut context) = CONTEXT.lock() {
        *context = Some((app.vm_as_ptr() as usize, app.activity_as_ptr() as usize));
    }
}

pub fn open(kind: OpenKind) -> Result<(), String> {
    let (vm, activity) = context()?;
    let vm = unsafe { JavaVM::from_raw(vm as *mut jni::sys::JavaVM) };
    vm.attach_current_thread(|env| -> Result<(), jni::errors::Error> {
        let activity = unsafe { JObject::from_raw(&*env, activity as jobject) };
        env.call_method(
            &activity,
            jni::jni_str!("openPicker"),
            jni::jni_sig!((kind: jint) -> void),
            &[JValue::Int(kind.code())],
        )?;
        Ok(())
    })
    .map_err(|error| format!("ファイル選択を開けません: {error}"))
}

pub fn save(kind: SaveKind, name: &str, bytes: &[u8]) -> Result<(), String> {
    let (vm, activity) = context()?;
    let vm = unsafe { JavaVM::from_raw(vm as *mut jni::sys::JavaVM) };
    vm.attach_current_thread(|env| -> Result<(), jni::errors::Error> {
        let activity = unsafe { JObject::from_raw(&*env, activity as jobject) };
        let name = env.new_string(name)?;
        let data = env.byte_array_from_slice(bytes)?;
        env.call_method(
            &activity,
            jni::jni_str!("saveDocument"),
            jni::jni_sig!("(ILjava/lang/String;[B)V"),
            &[
                JValue::Int(kind.code()),
                JValue::Object(&name),
                JValue::Object(&data),
            ],
        )?;
        Ok(())
    })
    .map_err(|error| format!("保存先を開けません: {error}"))
}

pub fn take_event() -> Option<PickerEvent> {
    RESULT.lock().ok().and_then(|mut event| event.take())
}

fn context() -> Result<(usize, usize), String> {
    CONTEXT
        .lock()
        .ok()
        .and_then(|context| *context)
        .ok_or_else(|| "Android の画面コンテキストが初期化されていません".to_owned())
}

fn set_event(event: PickerEvent) {
    if let Ok(mut slot) = RESULT.lock() {
        *slot = Some(event);
    }
}

fn open_kind(request: i32) -> Option<OpenKind> {
    OpenKind::from_code(request.checked_sub(OPEN_BASE)?)
}

fn save_kind(request: i32) -> Option<SaveKind> {
    SaveKind::from_code(request.checked_sub(SAVE_BASE)?)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_net_nennneko5787_dragondaughter_MainActivity_nativeFilePicked(
    mut env: EnvUnowned<'_>,
    _class: JClass<'_>,
    request: jint,
    name: JString<'_>,
    data: JByteArray<'_>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        let Some(kind) = open_kind(request) else {
            return Ok(());
        };
        let name = name.to_string();
        let bytes = env.convert_byte_array(data)?;
        set_event(PickerEvent::Opened { kind, name, bytes });
        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_net_nennneko5787_dragondaughter_MainActivity_nativeFileSaved(
    mut env: EnvUnowned<'_>,
    _class: JClass<'_>,
    request: jint,
    name: JString<'_>,
) {
    env.with_env(|_env| -> Result<(), jni::errors::Error> {
        let Some(kind) = save_kind(request) else {
            return Ok(());
        };
        set_event(PickerEvent::Saved {
            kind,
            name: name.to_string(),
        });
        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_net_nennneko5787_dragondaughter_MainActivity_nativeFilePickError(
    mut env: EnvUnowned<'_>,
    _class: JClass<'_>,
    _request: jint,
    message: JString<'_>,
) {
    env.with_env(|_env| -> Result<(), jni::errors::Error> {
        set_event(PickerEvent::Error(message.to_string()));
        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_net_nennneko5787_dragondaughter_MainActivity_nativeFilePickCancelled(
    mut env: EnvUnowned<'_>,
    _class: JClass<'_>,
    _request: jint,
) {
    env.with_env(|_env| -> Result<(), jni::errors::Error> {
        set_event(PickerEvent::Cancelled);
        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}
