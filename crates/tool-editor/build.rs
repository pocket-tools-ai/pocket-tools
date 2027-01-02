use std::{env, fs, path::Path};

const APP_CONFIG: &str = "../../src-tauri/tauri.conf.json";
const NAMING_THE_EXAMPLES: [&str; 2] = ["instructions.md", "requests/start_it.md"];

/// The examples are read from GitHub at the tag of the release that was built,
/// so a version of the app keeps the examples it was made and tested with.
fn main() {
    // A file added to the blank tool is not seen by the macro that embeds it.
    println!("cargo:rerun-if-changed=../../blank-tool");
    println!("cargo:rerun-if-changed={APP_CONFIG}");

    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(APP_CONFIG).expect("the app's config"))
            .expect("the app's config is JSON");
    let version = config["version"].as_str().expect("the app has a version");
    let examples = format!("pocket-tools-ai/pocket-tools@v{version}");
    println!("cargo:rustc-env=EXAMPLES_REPOSITORY={examples}");

    let out = Path::new(&env::var("OUT_DIR").expect("cargo sets it")).to_path_buf();
    for file in NAMING_THE_EXAMPLES {
        let source = Path::new("src").join(file);
        println!("cargo:rerun-if-changed={}", source.display());
        let text = fs::read_to_string(&source).expect("it is in src");
        let written = out.join(file);
        fs::create_dir_all(written.parent().expect("a file is in a folder")).unwrap();
        fs::write(written, text.replace("{examples}", &examples)).unwrap();
    }
}
