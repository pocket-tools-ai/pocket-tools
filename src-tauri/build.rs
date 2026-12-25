fn main() {
    name_the_commit();
    // Tauri embeds the frontend file by file and tracks only those files, so a
    // file added to the frontend would otherwise never reach the binary.
    println!("cargo:rerun-if-changed=../ui/dist");
    println!("cargo:rerun-if-changed=../toolkit");
    tauri_build::build()
}

/// Puts the commit the app is built from in `GIT_COMMIT`, where there is a
/// repository to ask.
fn name_the_commit() {
    // Git adds a line to it whenever another commit is checked out.
    if let Some(checkouts) = git(&["rev-parse", "--git-path", "logs/HEAD"]) {
        println!("cargo:rerun-if-changed={checkouts}");
    }
    if let Some(commit) = git(&["rev-parse", "--short=12", "HEAD"]) {
        println!("cargo:rustc-env=GIT_COMMIT={commit}");
    }
}

fn git(args: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git").args(args).output().ok()?;
    let answer = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (output.status.success() && !answer.is_empty()).then_some(answer)
}
