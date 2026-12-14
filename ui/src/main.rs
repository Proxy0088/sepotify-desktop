mod app;
mod audio;
mod i18n;
mod icons;
mod tauri_bridge;

use app::App;
use leptos::prelude::*;

fn main() {
    mount_to_body(App);
}
