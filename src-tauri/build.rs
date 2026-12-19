fn main() {
    #[cfg(all(feature = "legacy", not(feature = "native")))]
    tauri_build::build()
}
