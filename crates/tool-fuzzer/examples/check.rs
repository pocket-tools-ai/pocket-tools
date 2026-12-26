//! Checks zipped tools as the tool editor does before a change is shown, all
//! but how their pages look: `cargo run -p tool-fuzzer --example check -- a.tool`.

use std::process::ExitCode;

use tool::ToolBundle;
use tool_fuzzer::report;

const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;
const SEED: u32 = 1;

fn main() -> ExitCode {
    let mut all_valid = true;
    for path in std::env::args().skip(1) {
        let zip = std::fs::read(&path).expect("the file can be read");
        let bundle = match ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES) {
            Ok(bundle) => bundle,
            Err(error) => {
                eprintln!("{path}: {error}");
                all_valid = false;
                continue;
            }
        };
        // Whoever installs a tool makes it theirs: until then it has no author.
        let report = report::check(bundle.made_by_fictional_author("anna"), SEED);
        all_valid &= report.valid();
        let told = serde_json::to_string_pretty(&report).expect("a report is plain data");
        println!("{path}: {told}");
    }
    if all_valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
