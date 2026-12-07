//! Escaping for text and attribute contexts. Slugs that go into paths also
//! have to match [`is_safe_slug`] so a value cannot change the URL shape.

pub(crate) fn escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Lowercase slug: `waterline-tee`. No dots, slashes, or case tricks.
pub(crate) fn is_safe_slug(slug: &str) -> bool {
    if slug.is_empty() || slug.len() > 64 {
        return false;
    }
    let mut parts = slug.split('-');
    parts.all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_covers_text_and_attributes() {
        assert_eq!(
            escape(r#"<script>"'&</script>"#),
            "&lt;script&gt;&quot;&#39;&amp;&lt;/script&gt;"
        );
        assert!(!escape("<script>").contains('<'));
    }

    #[test]
    fn slug_grammar() {
        assert!(is_safe_slug("waterline-tee"));
        assert!(is_safe_slug("a"));
        assert!(is_safe_slug("a1"));
        assert!(!is_safe_slug(""));
        assert!(!is_safe_slug("-a"));
        assert!(!is_safe_slug("a-"));
        assert!(!is_safe_slug("a--b"));
        assert!(!is_safe_slug("A"));
        assert!(!is_safe_slug("../etc"));
        assert!(!is_safe_slug("a/b"));
        assert!(!is_safe_slug("<script>"));
        assert!(!is_safe_slug(&"a".repeat(65)));
    }
}
