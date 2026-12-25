//! What went wrong on a person's device, sent to our Sentry only when they
//! press Send (`tauri-plugin-sentry-reporting`): an error the app told them
//! of, or a panic, which the app offers to send the next time it starts.
//! Everything in a report goes through `REDACTED` on its way out.

use std::sync::LazyLock;

use regex::Regex;
use tauri::{AppHandle, Manager};
use tauri_plugin_sentry_reporting::Config;

use crate::filesystem::FileSystem;

/// What never leaves the device, though the app logs it or an error names it.
/// Whatever starts logging something private needs its pattern here.
static REDACTED: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        // Links: who has a tool's link can get the tool. Before the hashes,
        // so the route after the hash goes too.
        r#"https?://[^\s"/]+/[A-Za-z0-9_-]{43}[^\s"]*"#,
        r#"einesdebutxaca://[^\s"]+"#,
        // Session tokens, wherever one is quoted: a JWT, or after its label.
        r"\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*",
        r"(?i)\bbearer\s+[^\s]+",
        // Keys, hashes, tool and topic ids, and signatures. Not from 40
        // digits: that is the build id Sentry needs to name the functions.
        r"[0-9a-fA-F]{64,}",
        // The same in base64url, as in a link's name.
        r"\b[A-Za-z0-9_-]{43}\b",
        // Push tokens.
        r"[A-Za-z0-9_:-]{100,}",
        // The short ids iroh and p2panda log, by their labels.
        r"\b(me|peer)=[0-9a-fA-F]{8,}\b",
        r#"\b[a-z_]*(node_id|endpoint_id|topic(_id)?)s?["\s]*[=:]\s*"?[0-9a-fA-F]{8,}"?"#,
        r"\b[a-z_]*(node|endpoint)(_id)?s?=\[[0-9a-fA-F][0-9a-fA-F,\s]*\]",
        // Where a device is on the network.
        r"\b(\d{1,3}\.){3}\d{1,3}:\d{1,5}\b",
        r"\[[0-9a-fA-F:.]*:[0-9a-fA-F:.]*(%\w+)?\]:\d{1,5}",
        r"[\p{L}\p{N}._%+'-]+@[\p{L}\p{N}-]+(\.[\p{L}\p{N}-]+)*\.\p{L}{2,}",
        // The person's user name, in the paths of a computer.
        r"/home/[^/\s]+",
        r"/Users/[^/\s]+",
        r"\\Users\\[^\\\s]+",
        // A tool's file is called as the tool.
        r#"[^/\\"\n]+\.tool\b"#,
    ]
    .iter()
    .map(|pattern| Regex::new(pattern).expect("a pattern"))
    .collect()
});

/// From now on a panic is kept for the next start to offer, and the
/// interface can send what the person agrees to. Nothing in a build with no
/// Sentry project to send it to.
pub fn offer_to_send(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let Some(dsn) = crate::sentry_dsn() else {
        return Ok(());
    };
    let data_dir = FileSystem::new(app)?.error_reports_dir();
    std::fs::create_dir_all(&data_dir)?;
    app.plugin(tauri_plugin_sentry_reporting::init(Config {
        dsn,
        release: concat!("einesdebutxaca@", env!("CARGO_PKG_VERSION")).to_string(),
        environment: crate::environment().to_string(),
        redact: REDACTED.clone(),
        logs_dir: app.path().app_log_dir()?,
        logs_name: "einesdebutxaca.log".to_string(),
        extra_logs_dirs: Vec::new(),
        user_agent: concat!("einesdebutxaca/", env!("CARGO_PKG_VERSION")).to_string(),
        data_dir,
    }))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX: &str = "8d3ca6d66651182cd6a9c1fc5dad0260a0ee29fe9ed494734e60d259430ae8a4";
    const BASE64URL: &str = "jTym1mZRGCzWqcH8Xa0CYKDuKf6e1JRzTmDSWUMK6-_";

    /// As the plugin does to everything a report carries.
    fn redacted(text: &str) -> String {
        tauri_plugin_sentry_reporting::redact(&REDACTED, text)
    }

    #[test]
    fn what_names_someone_or_their_tools_is_taken_out() {
        for (logged, sent) in [
            (
                format!("The newest version of {HEX} is refused: no"),
                "The newest version of [REDACTED] is refused: no",
            ),
            (
                format!("https://eina.einesdebutxaca.cat/{BASE64URL}#/item/abc/ is not a link"),
                "[REDACTED] is not a link",
            ),
            (
                format!("einesdebutxaca://install?tool={BASE64URL}&route=/a is not a link"),
                "[REDACTED] is not a link",
            ),
            (format!("no bundle {BASE64URL}"), "no bundle [REDACTED]"),
            (
                "Bearer eyJhbGciOi.eyJzdWIi.c2ln refused".to_string(),
                "[REDACTED] refused",
            ),
            (
                "dialing 192.168.0.106:65133 and [2a02:8109::1]:41234".to_string(),
                "dialing [REDACTED] and [REDACTED]",
            ),
            (
                "joined topic=371ac34c42 nodes=[a64c9c1b7f, 7dd414f859]".to_string(),
                "joined [REDACTED] [REDACTED]",
            ),
            ("for marta.puig@example.cat".to_string(), "for [REDACTED]"),
            (
                "/home/marta/Baixades/La meva dieta.tool: no such file".to_string(),
                "[REDACTED]/Baixades/[REDACTED]: no such file",
            ),
        ] {
            assert_eq!(redacted(&logged), sent);
        }
    }

    #[test]
    fn what_tells_us_where_it_failed_stays() {
        for needed in [
            // The release, and the ids that tie a panic to its functions.
            "einesdebutxaca@0.1.0",
            "3f2b8c1d-9a47-4e55-8a1c-0b6f7d2e9c10",
            "0123456789abcdef0123456789abcdef01234567",
            "tools_runtime::runtime::networks::NetworksOfTools::open_every_installed_tool",
            "at src-tauri/src/lib.rs:219:5",
            "https://abc.supabase.co/functions/v1/store-operations: 503",
        ] {
            assert_eq!(redacted(needed), needed);
        }
    }
}
