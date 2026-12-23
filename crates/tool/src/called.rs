const MAX_NAME_CHARS: usize = 80;

/// What a tool is called, from what someone typed: in one line, and cut
/// short past what anything would show. Nothing if nothing is left.
/// A name is not among a tool's files: each version says it, so its author
/// can change it and nothing else.
pub fn tool_name(typed: &str) -> Option<String> {
    let name: String = typed
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let name = name.trim_end().to_string();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_line_that_is_still_a_name_when_read_again() {
        assert_eq!(tool_name("  Compra\n ").as_deref(), Some("Compra"));
        assert_eq!(tool_name(" \u{0} "), None);
        let long = tool_name(&"a ".repeat(200)).unwrap();
        assert!(long.chars().count() <= MAX_NAME_CHARS);
        assert_eq!(tool_name(&long), Some(long));
    }
}
