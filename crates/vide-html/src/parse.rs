//! HTML parsing into a small document model.

use std::borrow::Cow;
use std::cell::RefCell;

use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::tree_builder::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use html5ever::{Attribute, QualName, parse_document};

/// A parsed HTML document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document {
    /// Document title, if the page set one.
    pub title: String,
    /// Block content in document order.
    pub nodes: Vec<Node>,
}

/// One block in a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// A heading.
    Heading {
        /// Heading level from 1 to 6.
        level: u8,
        /// Heading text and links.
        content: Vec<Inline>,
    },
    /// A paragraph.
    Paragraph(Vec<Inline>),
    /// A bullet or numbered list.
    List {
        /// `true` for `<ol>`.
        ordered: bool,
        /// Items.
        items: Vec<Vec<Inline>>,
    },
    /// A table with optional header cells.
    Table {
        /// Header row, if the first row used `<th>`.
        headers: Vec<String>,
        /// Body rows.
        rows: Vec<Vec<String>>,
    },
    /// An image.
    Image {
        /// Image URL or path.
        src: String,
        /// Alternate text.
        alt: String,
    },
    /// Preformatted text.
    Pre(String),
    /// A horizontal rule.
    Rule,
}

/// Inline content inside a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    /// Plain text.
    Text(String),
    /// Bold text.
    Strong(String),
    /// Italic text.
    Emphasis(String),
    /// A hyperlink.
    Link {
        /// Link target.
        href: String,
        /// Visible text.
        text: String,
    },
    /// A line break.
    Break,
}

#[derive(Debug)]
enum Dom {
    Document {
        children: RefCell<Vec<Handle>>,
    },
    Element {
        name: QualName,
        attrs: Vec<(String, String)>,
        children: RefCell<Vec<Handle>>,
    },
    Text(RefCell<String>),
}

type Handle = std::rc::Rc<Dom>;

struct Sink {
    document: Handle,
    dummy: QualName,
}

impl Sink {
    fn new() -> Self {
        Self {
            document: std::rc::Rc::new(Dom::Document {
                children: RefCell::new(Vec::new()),
            }),
            dummy: QualName::new(None, html5ever::ns!(), html5ever::local_name!("div")),
        }
    }
}

impl TreeSink for Sink {
    type Handle = Handle;
    type Output = Handle;
    type ElemName<'a>
        = &'a QualName
    where
        Self: 'a;

    fn finish(self) -> Handle {
        self.document
    }

    fn parse_error(&self, _msg: Cow<'static, str>) {}

    fn get_document(&self) -> Handle {
        self.document.clone()
    }

    fn elem_name<'a>(&'a self, target: &'a Handle) -> Self::ElemName<'a> {
        match target.as_ref() {
            Dom::Element { name, .. } => name,
            _ => &self.dummy,
        }
    }

    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        _flags: ElementFlags,
    ) -> Handle {
        std::rc::Rc::new(Dom::Element {
            name,
            attrs: attrs
                .into_iter()
                .map(|a| (a.name.local.to_string(), a.value.to_string()))
                .collect(),
            children: RefCell::new(Vec::new()),
        })
    }

    fn create_comment(&self, _text: StrTendril) -> Handle {
        std::rc::Rc::new(Dom::Text(RefCell::new(String::new())))
    }

    fn create_pi(&self, _target: StrTendril, _data: StrTendril) -> Handle {
        std::rc::Rc::new(Dom::Text(RefCell::new(String::new())))
    }

    fn append(&self, parent: &Handle, child: NodeOrText<Handle>) {
        let Some(mut kids) = children_mut(parent) else {
            return;
        };
        match child {
            NodeOrText::AppendNode(node) => kids.push(node),
            NodeOrText::AppendText(text) => {
                if let Some(last) = kids.last()
                    && let Dom::Text(existing) = last.as_ref()
                {
                    existing.borrow_mut().push_str(&text);
                    return;
                }
                kids.push(std::rc::Rc::new(Dom::Text(RefCell::new(text.to_string()))));
            }
        }
    }

    fn append_based_on_parent_node(
        &self,
        element: &Handle,
        prev_element: &Handle,
        child: NodeOrText<Handle>,
    ) {
        if matches!(element.as_ref(), Dom::Document { .. }) {
            self.append(prev_element, child);
        } else {
            self.append(element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        _name: StrTendril,
        _public_id: StrTendril,
        _system_id: StrTendril,
    ) {
    }

    fn get_template_contents(&self, target: &Handle) -> Handle {
        target.clone()
    }

    fn same_node(&self, x: &Handle, y: &Handle) -> bool {
        std::rc::Rc::ptr_eq(x, y)
    }

    fn set_quirks_mode(&self, _mode: QuirksMode) {}

    fn append_before_sibling(&self, sibling: &Handle, new_node: NodeOrText<Handle>) {
        // Without parent pointers, keep the node in the tree by appending to
        // the document. Foster parenting of tables is uncommon in the pages
        // this renderer targets.
        let _ = sibling;
        self.append(&self.document, new_node);
    }

    fn add_attrs_if_missing(&self, _target: &Handle, _attrs: Vec<Attribute>) {}

    fn remove_from_parent(&self, _target: &Handle) {}

    fn reparent_children(&self, node: &Handle, new_parent: &Handle) {
        let Some(mut from) = children_mut(node) else {
            return;
        };
        let moved = from.drain(..).collect::<Vec<_>>();
        drop(from);
        if let Some(mut to) = children_mut(new_parent) {
            to.extend(moved);
        }
    }
}

fn children_mut(node: &Handle) -> Option<std::cell::RefMut<'_, Vec<Handle>>> {
    match node.as_ref() {
        Dom::Document { children } | Dom::Element { children, .. } => Some(children.borrow_mut()),
        Dom::Text(_) => None,
    }
}

/// Parses an HTML string into a [`Document`].
pub fn parse_html(html: &str) -> Document {
    let root = parse_document(Sink::new(), Default::default()).one(html);
    let mut doc = Document::default();
    collect_blocks(&root, &mut doc);
    if doc.title.is_empty() {
        doc.title = first_heading(&doc).unwrap_or_default();
    }
    doc
}

fn collect_blocks(node: &Handle, doc: &mut Document) {
    match node.as_ref() {
        Dom::Document { children } => {
            for child in children.borrow().iter() {
                collect_blocks(child, doc);
            }
        }
        Dom::Text(text) => {
            let text = collapse(text.borrow().as_str());
            if !text.is_empty() {
                doc.nodes.push(Node::Paragraph(vec![Inline::Text(text)]));
            }
        }
        Dom::Element {
            name,
            attrs,
            children,
        } => {
            let local: &str = &name.local;
            let kids = children.borrow().clone();
            match local {
                "script" | "style" | "noscript" | "svg" | "meta" | "link" => {}
                "head" => {
                    for child in kids {
                        collect_title(&child, doc);
                    }
                }
                "title" => doc.title = text_content(node),
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    let level = local.as_bytes()[1] - b'0';
                    doc.nodes.push(Node::Heading {
                        level,
                        content: collect_inlines(node),
                    });
                }
                "p" | "blockquote" | "figcaption" | "dt" | "dd" => {
                    let content = collect_inlines(node);
                    if !content.is_empty() {
                        doc.nodes.push(Node::Paragraph(content));
                    }
                }
                "ul" | "ol" => {
                    let mut items = Vec::new();
                    for child in kids {
                        if element_name(&child) == Some("li") {
                            items.push(collect_inlines(&child));
                        }
                    }
                    doc.nodes.push(Node::List {
                        ordered: local == "ol",
                        items,
                    });
                }
                "table" => {
                    let (headers, rows) = collect_table(node);
                    doc.nodes.push(Node::Table { headers, rows });
                }
                "img" => {
                    doc.nodes.push(Node::Image {
                        src: attr(attrs, "src").unwrap_or_default(),
                        alt: attr(attrs, "alt").unwrap_or_default(),
                    });
                }
                "pre" => doc.nodes.push(Node::Pre(text_content(node))),
                "hr" => doc.nodes.push(Node::Rule),
                "br" => doc.nodes.push(Node::Paragraph(vec![Inline::Break])),
                _ => {
                    for child in kids {
                        collect_blocks(&child, doc);
                    }
                }
            }
        }
    }
}

fn collect_title(node: &Handle, doc: &mut Document) {
    if element_name(node) == Some("title") {
        doc.title = text_content(node);
        return;
    }
    if let Dom::Element { children, name, .. } = node.as_ref()
        && &*name.local == "head"
    {
        for child in children.borrow().iter() {
            collect_title(child, doc);
        }
    }
}

fn collect_inlines(node: &Handle) -> Vec<Inline> {
    let mut out = Vec::new();
    walk_inlines(node, &mut out);
    out.retain(|inline| match inline {
        Inline::Text(t) | Inline::Strong(t) | Inline::Emphasis(t) => !t.is_empty(),
        Inline::Link { text, .. } => !text.is_empty(),
        Inline::Break => true,
    });
    out
}

fn walk_inlines(node: &Handle, out: &mut Vec<Inline>) {
    match node.as_ref() {
        Dom::Text(text) => {
            let text = collapse(text.borrow().as_str());
            if !text.is_empty() {
                out.push(Inline::Text(text));
            }
        }
        Dom::Element {
            name,
            attrs,
            children,
        } => match &*name.local {
            "br" => out.push(Inline::Break),
            "strong" | "b" => {
                let text = text_content(node);
                if !text.is_empty() {
                    out.push(Inline::Strong(text));
                }
            }
            "em" | "i" => {
                let text = text_content(node);
                if !text.is_empty() {
                    out.push(Inline::Emphasis(text));
                }
            }
            "a" => out.push(Inline::Link {
                href: attr(attrs, "href").unwrap_or_default(),
                text: text_content(node),
            }),
            "script" | "style" => {}
            _ => {
                for child in children.borrow().iter() {
                    walk_inlines(child, out);
                }
            }
        },
        Dom::Document { .. } => {}
    }
}

fn collect_table(node: &Handle) -> (Vec<String>, Vec<Vec<String>>) {
    let mut headers = Vec::new();
    let mut rows = Vec::new();
    visit_rows(node, &mut headers, &mut rows);
    (headers, rows)
}

fn visit_rows(node: &Handle, headers: &mut Vec<String>, rows: &mut Vec<Vec<String>>) {
    if element_name(node) == Some("tr") {
        let mut cells = Vec::new();
        let mut header_row = true;
        if let Dom::Element { children, .. } = node.as_ref() {
            for child in children.borrow().iter() {
                match element_name(child) {
                    Some("th") => cells.push(text_content(child)),
                    Some("td") => {
                        header_row = false;
                        cells.push(text_content(child));
                    }
                    _ => {}
                }
            }
        }
        if header_row && headers.is_empty() && !cells.is_empty() {
            *headers = cells;
        } else if !cells.is_empty() {
            rows.push(cells);
        }
        return;
    }
    if let Dom::Element { children, .. } = node.as_ref() {
        for child in children.borrow().iter() {
            visit_rows(child, headers, rows);
        }
    }
}

fn text_content(node: &Handle) -> String {
    let mut out = String::new();
    gather_text(node, &mut out);
    collapse(&out)
}

fn gather_text(node: &Handle, out: &mut String) {
    match node.as_ref() {
        Dom::Text(text) => out.push_str(&text.borrow()),
        Dom::Element { children, name, .. }
            if &*name.local != "script" && &*name.local != "style" =>
        {
            for child in children.borrow().iter() {
                gather_text(child, out);
            }
        }
        _ => {}
    }
}

fn element_name(node: &Handle) -> Option<&str> {
    match node.as_ref() {
        Dom::Element { name, .. } => Some(&*name.local),
        _ => None,
    }
}

fn attr(attrs: &[(String, String)], name: &str) -> Option<String> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.clone())
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn first_heading(doc: &Document) -> Option<String> {
    doc.nodes.iter().find_map(|node| match node {
        Node::Heading { content, .. } => Some(inlines_text(content)),
        _ => None,
    })
}

fn inlines_text(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text(t) | Inline::Strong(t) | Inline::Emphasis(t) => t.clone(),
            Inline::Link { text, .. } => text.clone(),
            Inline::Break => " ".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}
