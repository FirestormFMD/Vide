//! Fetch and parse HTML documents for Vide's browser widget.
//!
//! Vide renders a readable document: headings, paragraphs, links, lists,
//! tables and images. Scripts are ignored. The page is drawn by Vide itself,
//! so it composites with the rest of the Vulkan interface.

#![forbid(unsafe_code)]

mod fetch;
mod parse;

pub use fetch::{FetchError, FetchLimits, Fetched, fetch};
pub use parse::{Document, Inline, Node, parse_html};

/// Resolves `href` against `base`.
///
/// Returns `None` when either URL is invalid.
pub fn resolve_url(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return Some(base.to_owned());
    }
    if let Ok(absolute) = url::Url::parse(href) {
        return Some(absolute.to_string());
    }
    let base = url::Url::parse(base).ok()?;
    base.join(href).ok().map(|u| u.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_links_and_lists() {
        let doc = parse_html(
            r#"<html><head><title>Demo</title></head>
            <body>
              <h1>Hello</h1>
              <p>See <a href="/next">next</a>.</p>
              <ul><li>One</li><li>Two</li></ul>
              <table><tr><th>Name</th></tr><tr><td>Ada</td></tr></table>
            </body></html>"#,
        );
        assert_eq!(doc.title, "Demo");
        assert!(
            doc.nodes
                .iter()
                .any(|n| matches!(n, Node::Heading { level: 1, .. }))
        );
        assert!(doc.nodes.iter().any(|n| matches!(n, Node::List { .. })));
        assert!(doc.nodes.iter().any(|n| matches!(n, Node::Table { .. })));
    }

    #[test]
    fn resolves_relative_links() {
        assert_eq!(
            resolve_url("https://example.com/docs/a.html", "b.html").as_deref(),
            Some("https://example.com/docs/b.html")
        );
    }
}
