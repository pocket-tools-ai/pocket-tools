fn main() {
    // No commands: a page has nothing to ask of it, only the app's Rust.
    tauri_plugin::Builder::new(&[])
        .android_path("android")
        .build();
}
