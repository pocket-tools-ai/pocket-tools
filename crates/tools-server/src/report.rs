use tool::ToolBundle;
pub use tool_fuzzer::report::{Finding, Report};

const README_FILE: &str = "README.md";

/// Every check on the tool, and one note of the server's own: a tool an
/// agent built should say what it is to whoever gets its files later.
pub fn check(bundle: ToolBundle, seed: u32) -> Report {
    let has_readme = bundle.files().contains_key(README_FILE);
    let mut report = tool_fuzzer::report::check(bundle, seed);
    if !has_readme {
        report.notes.insert(
            0,
            Finding::new(
                "readme-missing",
                README_FILE,
                format!(
                    "{README_FILE} is missing: it tells whoever gets the tool later that it is an eina de butxaca and where to read how to change it"
                ),
            ),
        );
    }
    report
}
