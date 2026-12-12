#[cfg(target_os = "android")]
mod android_picker;
mod app;
mod effects;
mod filedialog;
mod fonts;
mod icons;
mod import;
#[cfg(target_os = "ios")]
mod ios_picker;
mod model;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod picker;
mod platform;
mod project;
mod render;
mod svg;
mod text;

use eframe::egui;

/// Launches the desktop editor.
pub fn run() -> eframe::Result {
    run_with(native_options())
}

fn native_options() -> eframe::NativeOptions {
    let viewport = egui::ViewportBuilder::default().with_title("DragonDaughter");
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let viewport = viewport
        .with_inner_size([1400.0, 900.0])
        .with_min_inner_size([1000.0, 650.0]);

    eframe::NativeOptions {
        viewport,
        #[cfg(any(target_os = "android", target_os = "ios"))]
        renderer: eframe::Renderer::Wgpu,
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    }
}

fn run_with(options: eframe::NativeOptions) -> eframe::Result {
    eframe::run_native(
        "DragonDaughter",
        options,
        Box::new(|cc| Ok(Box::new(app::EditorApp::new(cc)))),
    )
}

/// Android entry point invoked by `android-activity` from the native activity.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android_app: android_activity::AndroidApp) {
    if let Some(path) = android_app
        .external_data_path()
        .or_else(|| android_app.internal_data_path())
    {
        platform::set_android_data_dir(path);
    }
    android_picker::set_context(&android_app);
    let mut options = native_options();
    options.android_app = Some(android_app);
    if let Err(error) = run_with(options) {
        eprintln!("DragonDaughter failed to start: {error}");
    }
}

/// iOS entry point called from the Xcode application's `main`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn dragondaughter_main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("DragonDaughter failed to start: {error}");
            1
        }
    }
}
