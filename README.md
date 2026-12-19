# Sepotify Desktop

Windows desktop music player built with Tauri, React and Rust.

## Build

Requirements: Rust 1.90 or later, Node.js, npm, and Windows C++ Build Tools.

From this directory:

```powershell
npm ci --prefix prototype
npm run build --prefix prototype -- --mode desktop
cargo build --release -p sepotify-desktop --locked
```

The executable is `target/release/sepotify-desktop.exe`. The app uses WebView2 on Windows.

The optional native UI uses the included rust-glass 0.4.0 source under `vendor/rust-glass`.

## Notes

The sign-in screen previews an email flow and does not send email.
