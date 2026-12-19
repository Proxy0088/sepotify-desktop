#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(feature = "native")]
fn main() -> Result<(), String> {
    sepotify_native::launch()
}

#[cfg(all(feature = "legacy", not(feature = "native")))]
include!("legacy.rs");
