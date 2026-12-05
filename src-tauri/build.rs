use std::{fs, path::Path};

/// Keys the build copies from `.env.local` into the binary. A binary built
/// with that file present must never be handed out. The voice model's key
/// goes into the UI build instead (`ui/vite.config.ts`).
const BAKED_KEYS: [&str; 1] = ["ANTHROPIC_API_KEY"];

fn main() {
    // Tauri embeds the frontend file by file and tracks only those files, so a
    // file added to the frontend would otherwise never reach the binary.
    println!("cargo:rerun-if-changed=../ui/dist");
    println!("cargo:rerun-if-changed=../toolkit");
    bake_local_keys(Path::new("../.env.local"));
    tauri_build::build()
}

fn bake_local_keys(env_file: &Path) {
    println!("cargo:rerun-if-changed={}", env_file.display());
    let Ok(contents) = fs::read_to_string(env_file) else {
        return;
    };
    for line in contents.lines() {
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"');
        if BAKED_KEYS.contains(&name.trim()) && !value.is_empty() {
            println!("cargo:rustc-env={}={value}", name.trim());
        }
    }
}
