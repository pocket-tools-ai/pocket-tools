const MAX_NAME_CHARS: usize = 80;

/// What a tool is called, from what someone typed: in one line, with
/// nothing that doesn't show, and cut short past what anything would show.
/// Nothing if nothing is left.
pub fn tool_name(typed: &str) -> Option<String> {
    let shown: String = typed.chars().filter(|c| !is_unseen(*c)).collect();
    let name: String = shown.trim().chars().take(MAX_NAME_CHARS).collect();
    let name = name.trim_end().to_string();
    let says_something = name.chars().any(|c| !c.is_whitespace() && !is_joiner(c));
    says_something.then_some(name)
}

/// What shows as nothing or turns the text around it: with these, one name
/// could be made to look like another.
fn is_unseen(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// Emoji and some scripts are written with these, between other characters.
fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200c}' | '\u{200d}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_line_that_is_still_a_name_when_read_again() {
        assert_eq!(tool_name("  Compra\n ").as_deref(), Some("Compra"));
        assert_eq!(tool_name(" \u{0} "), None);
        assert_eq!(tool_name("\u{0} Compra").as_deref(), Some("Compra"));
        let long = tool_name(&"a ".repeat(200)).unwrap();
        assert!(long.chars().count() <= MAX_NAME_CHARS);
        assert_eq!(tool_name(&long), Some(long));
    }

    #[test]
    fn a_name_is_what_it_looks_like() {
        let hidden = "Com\u{200b}pra\u{202e}\u{2066}";
        assert_eq!(tool_name(hidden).as_deref(), Some("Compra"));
        assert_eq!(tool_name("\u{200d}\u{feff}"), None);
        let family = "\u{1f469}\u{200d}\u{1f467} Casa";
        assert_eq!(tool_name(family).as_deref(), Some(family));
    }
}
