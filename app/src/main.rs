// No console window next to the app on Windows, except for debug builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
use slint::ComponentHandle;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

mod account;
mod actions;
mod app;
mod database;
mod markdown;
#[cfg(target_os = "macos")]
mod menubar;
mod models;
mod statistics;
mod sync;
mod today;
#[cfg(not(target_arch = "wasm32"))]
mod update;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_os = "macos")]
mod widget;

slint::include_modules!();

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), slint::PlatformError> {
    #[cfg(target_os = "macos")]
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|attributes| {
            use slint::winit_030::winit::platform::macos::WindowAttributesExtMacOS;
            attributes
                .with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true)
        })
        .select()?;
    // The window draws its own title bar, the shadow and the rounded corners stay those of Windows
    #[cfg(target_os = "windows")]
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|attributes| {
            use slint::winit_030::winit::platform::windows::{
                CornerPreference, WindowAttributesExtWindows,
            };
            attributes
                .with_undecorated_shadow(true)
                .with_corner_preference(CornerPreference::Round)
        })
        .select()?;

    let window = AppWindow::new()?;
    window
        .global::<About>()
        .set_version(env!("CARGO_PKG_VERSION").into());
    let app = app::App::start(&window, &database_path());

    #[cfg(target_os = "macos")]
    {
        use slint::winit_030::WinitWindowAccessor;
        let window = window.as_weak();
        slint::spawn_local(async move {
            unified_toolbar(&window.unwrap().window().winit_window().await.unwrap());
        })
        .unwrap();
    }

    window.run()?;
    app.update.relaunch();

    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    wasm_bindgen_futures::spawn_local(web::start());
}

/// `PACELESS_DATABASE` overrides it, e.g. to try something without touching the real data
#[cfg(not(target_arch = "wasm32"))]
fn database_path() -> PathBuf {
    if let Some(path) = std::env::var_os("PACELESS_DATABASE") {
        return PathBuf::from(path);
    }

    let directory = data_directory();
    std::fs::create_dir_all(&directory)
        .unwrap_or_else(|err| panic!("Failed to create {}: {err}", directory.display()));

    directory.join("paceless.sqlite")
}

#[cfg(target_os = "macos")]
fn data_directory() -> PathBuf {
    home().join("Library/Application Support/Paceless")
}

#[cfg(target_os = "windows")]
fn data_directory() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA is not set")).join("Paceless")
}

/// `XDG_DATA_HOME`, by default ~/.local/share
#[cfg(not(any(target_os = "macos", target_os = "windows", target_arch = "wasm32")))]
fn data_directory() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|data| !data.is_empty())
        .map_or_else(|| home().join(".local/share"), PathBuf::from)
        .join("paceless")
}

#[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME is not set"))
}

// An empty unified toolbar makes the title bar as tall as the tab row and centers the traffic lights in it.
#[cfg(target_os = "macos")]
fn unified_toolbar(window: &slint::winit_030::winit::window::Window) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSTitlebarSeparatorStyle, NSToolbar, NSView, NSWindowToolbarStyle};
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let RawWindowHandle::AppKit(handle) = window.window_handle().unwrap().as_raw() else {
        unreachable!()
    };
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let ns_window = view.window().unwrap();
    let toolbar = NSToolbar::new(MainThreadMarker::new().unwrap());
    ns_window.setToolbar(Some(&toolbar));
    ns_window.setToolbarStyle(NSWindowToolbarStyle::Unified);
    ns_window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
}
