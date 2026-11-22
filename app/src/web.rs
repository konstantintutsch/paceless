//! Start of the app in the browser

use slint::ComponentHandle;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::*;

use crate::{About, AppWindow, app};

/// Name of the database in IndexedDB, and of the lock held by the tab that has it open
const DATABASE: &str = "paceless.sqlite";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["navigator", "locks"], js_name = request)]
    fn request_lock(name: &str, options: &JsValue, callback: &js_sys::Function) -> js_sys::Promise;

    fn alert(message: &str);
}

/// Opens the database and runs the app in the canvas `canvas`
pub async fn start() {
    if !lock().await {
        alert("Paceless is already open in another tab.");
        return;
    }

    sqlite_wasm_vfs::relaxed_idb::install::<sqlite_wasm_rs::WasmOsCallback>(
        &Default::default(),
        true,
    )
    .await
    .expect("Failed to install the IndexedDB database");

    let window = AppWindow::new().expect("Failed to create the window");
    window.set_browser(true);
    window
        .global::<About>()
        .set_version(env!("CARGO_PKG_VERSION").into());
    app::App::start(&window, std::path::Path::new(DATABASE));

    window.run().expect("Failed to run the event loop");
    // the event loop runs on in the browser once `run` returns, so the window must stay
    std::mem::forget(window);
}

/// Holds the database for this tab until it closes. relaxed-idb keeps the database in memory and
/// writes it back, so a second tab would overwrite the changes of the first. Without locks, every
/// tab opens it.
async fn lock() -> bool {
    // Browsers offer locks only in secure contexts, so a page over plain HTTP, e.g. on another
    // device in the network, opens the database without one
    let navigator = js_sys::Reflect::get(&js_sys::global(), &"navigator".into())
        .expect("Failed to get the navigator");
    if js_sys::Reflect::get(&navigator, &"locks".into()).map_or(true, |locks| locks.is_undefined())
    {
        return true;
    }

    let (sender, receiver) = async_channel::bounded(1);
    let callback = Closure::once_into_js(move |lock: JsValue| {
        sender
            .try_send(!lock.is_null())
            .expect("Lock is answered once");
        // never settles, so the lock is held as long as the tab is open
        js_sys::Promise::new(&mut |_, _| {})
    });

    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"ifAvailable".into(), &true.into())
        .expect("Failed to set lock options");
    let _ = request_lock(DATABASE, &options, callback.unchecked_ref());

    receiver.recv().await.expect("Lock request was dropped")
}
