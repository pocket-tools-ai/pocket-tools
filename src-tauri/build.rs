fn main() {
    name_the_commit();
    give_the_android_library_a_build_id();
    // Tauri embeds the frontend file by file and tracks only those files, so a
    // file added to the frontend would otherwise never reach the binary.
    println!("cargo:rerun-if-changed=../ui/dist");
    println!("cargo:rerun-if-changed=../toolkit");
    tauri_build::build()
}

fn name_the_commit() {
    // Git adds a line to it whenever another commit is checked out.
    if let Some(checkouts) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        println!("cargo:rerun-if-changed={checkouts}");
    }
    if let Some(commit) = git(&["rev-parse", "--short=12", "HEAD"]) {
        println!("cargo:rustc-env=GIT_COMMIT={commit}");
    }
}

/// The library in the APK has no symbols: Sentry finds the ones uploaded for it
/// by this ID, which the NDK's linker leaves out unless asked.
fn give_the_android_library_a_build_id() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg-cdylib=-Wl,--build-id=sha1");
    }
}

fn git(args: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git").args(args).output().ok()?;
    let answer = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (output.status.success() && !answer.is_empty()).then_some(answer)
}
