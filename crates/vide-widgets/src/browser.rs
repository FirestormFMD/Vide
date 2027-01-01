//! A document browser that fetches HTML and draws it with Vide widgets.

use std::path::PathBuf;

use vide_core::{AnyElement, Cx, IntoElement, Role, Signal, column, component, row, show};

use crate::button::{ButtonExt, button};
use crate::field::{TextFieldExt, text_field};
use crate::image::{ImageExt, image};
use crate::layout::scroll_view;
use crate::shell::separator;
use crate::table::{TableColumn, document_table};
use crate::text::text;

/// Status of a browser load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserStatus {
    /// Nothing has been loaded yet.
    Idle,
    /// A request is in flight.
    Loading,
    /// The document is ready.
    Ready,
    /// The last load failed.
    Error(String),
}

/// Renders an HTML string as a document.
///
/// Headings, paragraphs, lists, tables, images and links are drawn with Vide
/// widgets. Scripts are ignored. Use [`browser`] when the user should type an
/// address and follow links.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::html_view;
///
/// let mut ui = TestUi::new(|_| html_view("<h1>Hello site</h1><p>Welcome.</p>"));
/// assert!(ui.exists("Hello site"));
/// ```
pub fn html_view(html: impl Into<String>) -> AnyElement {
    let document = vide_html::parse_html(&html.into());
    component(move |_| document_view(document.clone(), "about:blank".into(), None))
}

/// A browser with an address bar, history and a rendered document.
///
/// The widget fetches `http`, `https` and local files, parses the HTML and
/// draws headings, paragraphs, links, lists, tables and images. Scripts are
/// not executed.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::browser;
///
/// let mut ui = TestUi::new(|_| browser("about:blank"));
/// assert!(ui.exists("Address"));
/// ```
pub fn browser(start: impl Into<String>) -> AnyElement {
    let start = start.into();
    component(move |cx| {
        let address = cx.signal(start.clone());
        let current = cx.signal(start.clone());
        let history = cx.signal(vec![start.clone()]);
        let index = cx.signal(0usize);
        let status = cx.signal(BrowserStatus::Idle);
        let document = cx.signal(vide_html::Document::default());
        let loaded = cx.signal(String::new());

        cx.effect({
            let cx = cx.clone();
            move || {
                let url = current.get();
                if loaded.get() == url {
                    return;
                }
                loaded.set(url.clone());
                load(cx.clone(), url, status, document, current, address);
            }
        });

        column()
            .fill()
            .gap(8)
            .role(Role::WebView)
            .label("Browser")
            .child(
                row()
                    .gap(6)
                    .child(button("Back").on_click(move |_| {
                        if index.get() == 0 {
                            return;
                        }
                        index.update(|i| *i -= 1);
                        let url = history.get()[index.get()].clone();
                        address.set(url.clone());
                        current.set(url);
                    }))
                    .child(button("Forward").on_click(move |_| {
                        if index.get() + 1 >= history.get().len() {
                            return;
                        }
                        index.update(|i| *i += 1);
                        let url = history.get()[index.get()].clone();
                        address.set(url.clone());
                        current.set(url);
                    }))
                    .child(button("Reload").on_click(move |_| {
                        loaded.set(String::new());
                        current.set(current.get());
                    }))
                    .child(
                        text_field(address)
                            .placeholder("https://")
                            .label("Address")
                            .grow(1),
                    )
                    .child(button("Go").primary().on_click(move |_| {
                        let url = address.get();
                        history.update(|h| {
                            h.truncate(index.get() + 1);
                            h.push(url.clone());
                        });
                        index.set(history.get().len().saturating_sub(1));
                        current.set(url);
                    })),
            )
            .child(text(move || match status.get() {
                BrowserStatus::Idle => String::new(),
                BrowserStatus::Loading => "Loading…".into(),
                BrowserStatus::Ready => document.get().title.clone(),
                BrowserStatus::Error(err) => err,
            }))
            .child(scroll_view(show(
                move || status.get() == BrowserStatus::Ready,
                move |_| document_view(document.get(), current.get(), Some(current)),
            )))
    })
}

fn load(
    cx: Cx,
    url: String,
    status: Signal<BrowserStatus>,
    document: Signal<vide_html::Document>,
    current: Signal<String>,
    address: Signal<String>,
) {
    if url == "about:blank" || url.is_empty() {
        document.set(vide_html::parse_html(
            "<h1>New tab</h1><p>Enter an address and choose Go.</p>",
        ));
        current.set("about:blank".into());
        address.set("about:blank".into());
        status.set(BrowserStatus::Ready);
        return;
    }
    status.set(BrowserStatus::Loading);
    cx.spawn(
        {
            let url = url.clone();
            move || {
                vide_html::fetch(&url, vide_html::FetchLimits::default()).map_err(|e| e.to_string())
            }
        },
        move |result| match result {
            Ok(fetched) => {
                let html = String::from_utf8_lossy(&fetched.bytes).into_owned();
                document.set(vide_html::parse_html(&html));
                address.set(fetched.url.clone());
                current.set(fetched.url);
                status.set(BrowserStatus::Ready);
            }
            Err(err) => status.set(BrowserStatus::Error(err)),
        },
    );
}

fn document_view(
    document: vide_html::Document,
    base: String,
    navigate: Option<Signal<String>>,
) -> AnyElement {
    let title = document.title.clone();
    column()
        .gap(10)
        .padding(8)
        .role(Role::WebView)
        .label(if title.is_empty() {
            "Document".into()
        } else {
            title
        })
        .children(
            document
                .nodes
                .into_iter()
                .map(move |node| render_node(node, base.clone(), navigate)),
        )
        .into_element()
}

fn render_node(
    node: vide_html::Node,
    base: String,
    navigate: Option<Signal<String>>,
) -> AnyElement {
    match node {
        vide_html::Node::Heading { level, content } => {
            let label = inlines_plain(&content);
            column()
                .gap(4)
                .child(
                    text(label)
                        .font_size(match level {
                            1 => 28.0,
                            2 => 22.0,
                            _ => 18.0,
                        })
                        .bold(),
                )
                .children(link_buttons(&content, &base, navigate))
                .into_element()
        }
        vide_html::Node::Paragraph(content) => column()
            .gap(4)
            .child(text(inlines_plain(&content)))
            .children(link_buttons(&content, &base, navigate))
            .into_element(),
        vide_html::Node::List { ordered, items } => column()
            .gap(4)
            .children(items.into_iter().enumerate().map(move |(i, item)| {
                let marker = if ordered {
                    format!("{}. ", i + 1)
                } else {
                    "• ".into()
                };
                column()
                    .child(text(format!("{marker}{}", inlines_plain(&item))))
                    .children(link_buttons(&item, &base, navigate))
            }))
            .into_element(),
        vide_html::Node::Table { headers, rows } => component(move |cx| {
            let columns = if headers.is_empty() {
                rows.first()
                    .map(|r| {
                        (0..r.len())
                            .map(|i| TableColumn::new(format!("Column {}", i + 1)))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            } else {
                headers.iter().cloned().map(TableColumn::new).collect()
            };
            let data = cx.signal(rows.clone());
            let selected = cx.signal(None);
            document_table(data, columns, selected)
        }),
        vide_html::Node::Image { src, alt } => {
            let url = vide_html::resolve_url(&base, &src).unwrap_or(src);
            image_from_url(url, alt)
        }
        vide_html::Node::Pre(value) => text(value).into_element(),
        vide_html::Node::Rule => separator().into_element(),
    }
}

fn link_buttons(
    content: &[vide_html::Inline],
    base: &str,
    navigate: Option<Signal<String>>,
) -> Vec<AnyElement> {
    let Some(navigate) = navigate else {
        return Vec::new();
    };
    content
        .iter()
        .filter_map(|inline| match inline {
            vide_html::Inline::Link { href, text: label } => {
                let target = vide_html::resolve_url(base, href).unwrap_or_else(|| href.clone());
                let caption = if label.is_empty() {
                    target.clone()
                } else {
                    label.clone()
                };
                Some(
                    button(caption)
                        .subtle()
                        .on_click(move |_| navigate.set(target.clone()))
                        .into_element(),
                )
            }
            _ => None,
        })
        .collect()
}

fn inlines_plain(content: &[vide_html::Inline]) -> String {
    content
        .iter()
        .map(|inline| match inline {
            vide_html::Inline::Text(t)
            | vide_html::Inline::Strong(t)
            | vide_html::Inline::Emphasis(t) => t.clone(),
            vide_html::Inline::Link { text, .. } => text.clone(),
            vide_html::Inline::Break => "\n".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn image_from_url(url: String, alt: String) -> AnyElement {
    if url.starts_with("http://") || url.starts_with("https://") {
        component(move |cx| {
            let bytes = cx.signal(None::<Vec<u8>>);
            let failed = cx.signal(false);
            let fetch_url = url.clone();
            cx.spawn(
                move || vide_html::fetch(&fetch_url, vide_html::FetchLimits::default()).ok(),
                move |result| match result {
                    Some(fetched) => bytes.set(Some(fetched.bytes)),
                    None => failed.set(true),
                },
            );
            let shown = alt.clone();
            show(
                move || bytes.get().is_some(),
                move |_| {
                    image(vide_media::ImageSource::Bytes(
                        bytes.get().unwrap_or_default().into(),
                    ))
                    .alt(shown.clone())
                    .size(240, 160)
                },
            )
            .otherwise(move |_| {
                text(if failed.get() {
                    alt.clone()
                } else {
                    "Loading image…".into()
                })
            })
        })
    } else {
        let path = url
            .strip_prefix("file://")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(&url));
        image(path).alt(alt).size(240, 160).into_element()
    }
}
