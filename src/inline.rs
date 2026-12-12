use crate::style::{Scheme, StyledLine, TextStyle};

pub(crate) fn render_inline(text: &str, scheme: &Scheme) -> StyledLine {
    render_inline_with_base(text, TextStyle::normal(), scheme)
}

pub(crate) fn render_inline_with_base(
    text: &str,
    base_style: TextStyle,
    scheme: &Scheme,
) -> StyledLine {
    let mut line = StyledLine::empty();
    let mut index = 0usize;
    let mut links_possible = true;

    while index < text.len() {
        let rest = &text[index..];

        if let Some(end) = rest.strip_prefix('`').and_then(|tail| tail.find('`')) {
            let content_end = index + 1 + end;
            line.push("`", scheme.marker());
            line.push(&text[index + 1..content_end], scheme.code());
            line.push("`", scheme.marker());
            index = content_end + 1;
            continue;
        }

        if links_possible && rest.starts_with('[') {
            if let Some(close_bracket) = rest.find("](")
                && let Some(close_paren) = rest[close_bracket + 2..].find(')')
            {
                let text_start = index + 1;
                let text_end = index + close_bracket;
                let url_start = text_end + 2;
                let url_end = url_start + close_paren;
                line.push("[", scheme.marker());
                line.push(&text[text_start..text_end], scheme.link());
                line.push("](", scheme.marker());
                line.push(&text[url_start..url_end], scheme.link());
                line.push(")", scheme.marker());
                index = url_end + 1;
                continue;
            }
            links_possible = false;
        }

        if let Some(end) = rest.strip_prefix("**").and_then(|tail| tail.find("**")) {
            let content_end = index + 2 + end;
            line.push("**", scheme.marker());
            line.push(&text[index + 2..content_end], scheme.strong());
            line.push("**", scheme.marker());
            index = content_end + 2;
            continue;
        }

        let next = rest.as_bytes()[1..]
            .iter()
            .position(|&byte| matches!(byte, b'`' | b'*') || (links_possible && byte == b'['))
            .map_or(text.len(), |offset| index + offset + 1);
        line.push(&text[index..next], base_style);
        index = next;
    }

    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmatched_brackets_keep_the_base_style_without_hiding_later_markup() {
        let scheme = &Scheme::DARK;
        let base = scheme.table_header();
        let source = "日本語[ok](url)[[[[[**太字**[`x`";
        let line = render_inline_with_base(source, base, scheme);
        assert_eq!(line.plain_text(), source);
        assert!(line.spans.iter().any(|s| s.style == scheme.link()));
        assert!(
            line.spans
                .iter()
                .any(|s| s.style == base && s.text == "[[[[[")
        );
        assert!(line.spans.iter().any(|s| s.style == scheme.strong()));
        assert!(line.spans.iter().any(|s| s.style == scheme.code()));
    }
}
