fn main() {
    // Tauri embeds the frontend file by file and tracks only those files, so a
    // file added to the frontend would otherwise never reach the binary.
    println!("cargo:rerun-if-changed=../ui/dist");
    println!("cargo:rerun-if-changed=../toolkit");
    tauri_build::build()
}
