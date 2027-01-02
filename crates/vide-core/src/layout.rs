//! Flexbox and grid layout on the widget tree through `taffy`.

use slotmap::{Key as _, KeyData, SlotMap};
use taffy::prelude::{TaffyAuto, TaffyGridLine};
use taffy::{
    AlignContent, AlignItems, AvailableSpace, Dimension, Display, FlexDirection, FlexWrap,
    GridPlacement, GridTemplateComponent, LayoutInput, LayoutOutput, LengthPercentage,
    LengthPercentageAuto, MaxTrackSizingFunction, MinTrackSizingFunction, NodeId, Overflow,
    Position, RepetitionCount, RunMode, TrackSizingFunction,
};
use vide_scene::Size;
use vide_text::TextSystem;

use crate::style::{Align, Flow, Insets, Justify, LayoutStyle, Length, nonneg, sane};
use crate::tree::{Key, Node, Tree};
use crate::widget::{Available, MeasureCx};

fn to_id(key: Key) -> NodeId {
    NodeId::new(key.data().as_ffi())
}

fn to_key(id: NodeId) -> Key {
    KeyData::from_ffi(u64::from(id)).into()
}

fn insets<T>(i: Insets, f: impl Fn(f32) -> T) -> taffy::Rect<T> {
    taffy::Rect {
        top: f(i.top),
        right: f(i.right),
        bottom: f(i.bottom),
        left: f(i.left),
    }
}

fn align(a: Align) -> AlignItems {
    match a {
        Align::Start => AlignItems::START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::END,
        Align::Stretch => AlignItems::STRETCH,
    }
}

fn justify(j: Justify) -> AlignContent {
    match j {
        Justify::Start => AlignContent::START,
        Justify::Center => AlignContent::CENTER,
        Justify::End => AlignContent::END,
        Justify::SpaceBetween => AlignContent::SPACE_BETWEEN,
        Justify::SpaceAround => AlignContent::SPACE_AROUND,
        Justify::SpaceEvenly => AlignContent::SPACE_EVENLY,
    }
}

fn track(t: crate::style::Track) -> TrackSizingFunction {
    use crate::style::Track;
    let (min, max) = match t {
        Track::Px(v) => (
            MinTrackSizingFunction::length(nonneg(v)),
            MaxTrackSizingFunction::length(nonneg(v)),
        ),
        Track::Percent(v) => (
            MinTrackSizingFunction::percent(nonneg(v) / 100.0),
            MaxTrackSizingFunction::percent(nonneg(v) / 100.0),
        ),
        Track::Fr(v) => (
            MinTrackSizingFunction::length(0.0),
            MaxTrackSizingFunction::fr(nonneg(v)),
        ),
        Track::Auto => (
            MinTrackSizingFunction::auto(),
            MaxTrackSizingFunction::auto(),
        ),
    };
    taffy::MinMax { min, max }
}

fn limit(v: Option<f32>) -> LengthPercentageAuto {
    v.map_or(LengthPercentageAuto::auto(), LengthPercentageAuto::length)
}

fn placement(start: Option<u16>, span: u16) -> taffy::Line<GridPlacement> {
    taffy::Line {
        start: match start {
            Some(i) => GridPlacement::from_line_index(i as i16 + 1),
            None => GridPlacement::AUTO,
        },
        end: GridPlacement::Span(span),
    }
}

fn dimension(l: Length) -> Dimension {
    match l {
        Length::Auto => Dimension::auto(),
        Length::Px(v) => Dimension::length(nonneg(v)),
        Length::Percent(v) => Dimension::percent(nonneg(v) / 100.0),
        Length::Fill => Dimension::percent(1.0),
    }
}

fn convert(
    l: &LayoutStyle,
    parent: &Flow,
    parent_align: Option<Align>,
    clip: bool,
) -> taffy::Style {
    let mut s = taffy::Style {
        // Every widget anchors absolutely positioned children.
        position: Position::Relative,
        size: taffy::Size {
            width: dimension(l.width),
            height: dimension(l.height),
        },
        min_size: taffy::Size {
            width: limit(l.min_width),
            height: limit(l.min_height),
        },
        max_size: taffy::Size {
            width: limit(l.max_width),
            height: limit(l.max_height),
        },
        padding: insets(l.padding, |v| LengthPercentage::length(nonneg(v))),
        margin: insets(l.margin, |v| LengthPercentageAuto::length(sane(v))),
        gap: taffy::Size {
            width: LengthPercentage::length(l.gap.0),
            height: LengthPercentage::length(l.gap.1),
        },
        align_items: l.align.map_or(AlignItems::STRETCH, align),
        align_self: l.align_self.map(align),
        justify_content: justify(l.justify),
        flex_grow: l.grow,
        flex_shrink: l.shrink.unwrap_or(1.0),
        flex_wrap: if l.wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        aspect_ratio: l.aspect_ratio,
        ..taffy::Style::DEFAULT
    };
    if clip {
        s.overflow = taffy::Point {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        };
    }
    if l.wrap {
        s.align_content = AlignContent::START;
    }
    if l.grow > 0.0 {
        s.flex_basis = Dimension::length(0.0);
    }

    match l.flow {
        Flow::Row => s.flex_direction = FlexDirection::Row,
        Flow::Column => s.flex_direction = FlexDirection::Column,
        Flow::Grid => {
            s.display = Display::Grid;
            s.justify_items = s.align_items;
            s.align_content = AlignContent::START;
            if l.justify == Justify::Start {
                s.justify_content = AlignContent::NORMAL;
            }
            if !l.rows.is_empty() {
                s.align_content = AlignContent::NORMAL;
            }
            s.grid_template_columns = match l.auto_fill {
                Some(min) => vec![taffy::style_helpers::repeat(
                    RepetitionCount::AutoFill,
                    vec![taffy::MinMax {
                        min: MinTrackSizingFunction::length(min),
                        max: MaxTrackSizingFunction::fr(1.0),
                    }],
                )],
                None => l
                    .columns
                    .iter()
                    .take(1000)
                    .map(|&t| GridTemplateComponent::Single(track(t)))
                    .collect(),
            };
            s.grid_template_rows = l
                .rows
                .iter()
                .take(1000)
                .map(|&t| GridTemplateComponent::Single(track(t)))
                .collect();
        }
        Flow::Stack => {
            s.display = Display::Grid;
            let one = taffy::MinMax {
                min: MinTrackSizingFunction::auto(),
                max: MaxTrackSizingFunction::fr(1.0),
            };
            s.grid_template_columns = vec![GridTemplateComponent::Single(one)];
            s.grid_template_rows = vec![GridTemplateComponent::Single(one)];
            s.justify_items = s.align_items;
            s.justify_content = AlignContent::NORMAL;
            s.gap = taffy::Style::<String>::DEFAULT.gap;
        }
    }
    if l.hidden {
        s.display = Display::None;
    }

    if l.fit && l.align_self.is_none() && parent_align.unwrap_or_default() == Align::Stretch {
        s.align_self = Some(AlignItems::START);
    }

    match parent {
        Flow::Row | Flow::Column => {
            let horizontal = *parent == Flow::Row;
            let (main, cross) = if horizontal {
                (l.width, l.height)
            } else {
                (l.height, l.width)
            };
            if main == Length::Fill {
                s.flex_grow = if l.grow > 0.0 { l.grow } else { 1.0 };
                s.flex_basis = Dimension::length(0.0);
                let (size, min) = if horizontal {
                    (&mut s.size.width, &mut s.min_size.width)
                } else {
                    (&mut s.size.height, &mut s.min_size.height)
                };
                *size = Dimension::auto();
                if min.is_auto() {
                    *min = LengthPercentageAuto::length(0.0);
                }
            } else if matches!(main, Length::Px(_)) && l.shrink.is_none() {
                // Fixed sizes stay fixed unless shrinking is asked for.
                s.flex_shrink = 0.0;
            }
            if cross == Length::Fill {
                if horizontal {
                    s.size.height = Dimension::auto();
                } else {
                    s.size.width = Dimension::auto();
                }
                s.align_self = Some(AlignItems::STRETCH);
            }
        }
        Flow::Grid | Flow::Stack => {
            s.justify_self = s.align_self;
            if l.width == Length::Fill {
                s.size.width = Dimension::auto();
                s.justify_self = Some(AlignItems::STRETCH);
            }
            if l.height == Length::Fill {
                s.size.height = Dimension::auto();
                s.align_self = Some(AlignItems::STRETCH);
            }
            if *parent == Flow::Stack {
                s.grid_column = placement(Some(0), 1);
                s.grid_row = placement(Some(0), 1);
            } else {
                s.grid_column = placement(l.cell.map(|c| c.0), l.column_span);
                s.grid_row = placement(l.cell.map(|c| c.1), l.row_span);
            }
        }
    }

    if let Some(p) = l.absolute {
        s.position = Position::Absolute;
        s.inset.left = LengthPercentageAuto::length(p.x);
        s.inset.top = LengthPercentageAuto::length(p.y);
        s.size = taffy::Size {
            width: dimension(l.width),
            height: dimension(l.height),
        };
    }
    s
}

pub(crate) fn flatten(nodes: &SlotMap<Key, Node>, key: Key, out: &mut Vec<Key>) {
    for &c in &nodes[key].children {
        if nodes[c].fragment {
            flatten(nodes, c, out);
        } else {
            out.push(c);
        }
    }
}

impl Tree {
    fn sync_layout(
        &mut self,
        key: Key,
        parent: &Flow,
        parent_align: Option<Align>,
        parent_scroll: bool,
    ) {
        let mut children = std::mem::take(&mut self.nodes[key].layout_children);
        children.clear();
        flatten(&self.nodes, key, &mut children);
        let node = &mut self.nodes[key];
        let mut style = convert(
            &node.layout,
            parent,
            parent_align,
            node.style.clip || node.layout.scroll,
        );
        let inset = self.chrome.shadow_insets();
        if inset != crate::Insets::default()
            && let Some(overlay) = self.overlay
        {
            let parent_of = |k: Key| {
                let mut p = self.nodes[k].parent;
                while let Some(k) = p
                    && self.nodes[k].fragment
                {
                    p = self.nodes[k].parent;
                }
                p
            };
            let node = &self.nodes[key];
            let parent = parent_of(key);
            if parent == Some(overlay) && node.layout.absolute.is_none() {
                // Lay in-flow overlays out inside the window frame.
                let m = node.layout.margin;
                let m = crate::Insets::new(
                    m.top + inset.top,
                    m.right + inset.right,
                    m.bottom + inset.bottom,
                    m.left + inset.left,
                );
                style.margin = insets(m, |v| LengthPercentageAuto::length(sane(v)));
            } else if let (Some(at), Some(parent)) = (node.layout.absolute, parent)
                && parent_of(parent) == Some(overlay)
                && self.nodes[parent].layout.absolute.is_none()
            {
                // Menus and tooltips are placed in window coordinates.
                style.inset.left = LengthPercentageAuto::length(at.x - inset.left);
                style.inset.top = LengthPercentageAuto::length(at.y - inset.top);
            }
        }
        let node = &mut self.nodes[key];
        if parent_scroll {
            // Let content keep its natural size so the view can scroll.
            style.flex_shrink = 0.0;
        }
        if node.taffy != style {
            node.taffy = style;
            node.cache.clear();
        }
        let flow = node.layout.flow.clone();
        let a = node.layout.align;
        let scroll = node.layout.scroll;
        for &c in &children {
            self.sync_layout(c, &flow, a, scroll);
        }
        self.nodes[key].layout_children = children;
    }

    pub(crate) fn compute_layout(&mut self) {
        let root = self.root;
        let size = self.size;
        let mut children = Vec::new();
        flatten(&self.nodes, root, &mut children);
        for &c in &children {
            self.sync_layout(c, &Flow::Column, None, false);
        }
        let node = &mut self.nodes[root];
        node.layout_children = children;
        node.taffy = taffy::Style {
            position: Position::Relative,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::STRETCH,
            size: taffy::Size {
                width: Dimension::length(size.width),
                height: Dimension::length(size.height),
            },
            ..taffy::Style::DEFAULT
        };
        node.cache.clear();

        let mut text = self.text.borrow_mut();
        let mut view = LayoutView {
            nodes: &mut self.nodes,
            text: &mut text,
            scale: self.scale,
            count: 0,
        };
        taffy::compute_root_layout(
            &mut view,
            to_id(root),
            taffy::Size {
                width: AvailableSpace::Definite(size.width),
                height: AvailableSpace::Definite(size.height),
            },
        );
        self.stats.laid_out += view.count;
    }
}

struct LayoutView<'a> {
    nodes: &'a mut SlotMap<Key, Node>,
    text: &'a mut TextSystem,
    scale: f32,
    count: usize,
}

impl LayoutView<'_> {
    fn node(&self, id: NodeId) -> &Node {
        &self.nodes[to_key(id)]
    }
    fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[to_key(id)]
    }
}

struct Children<'a>(std::slice::Iter<'a, Key>);

impl Iterator for Children<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        self.0.next().map(|&k| to_id(k))
    }
}

impl taffy::TraversePartialTree for LayoutView<'_> {
    type ChildIter<'a>
        = Children<'a>
    where
        Self: 'a;

    fn child_ids(&self, id: NodeId) -> Children<'_> {
        Children(self.node(id).layout_children.iter())
    }
    fn child_count(&self, id: NodeId) -> usize {
        self.node(id).layout_children.len()
    }
    fn get_child_id(&self, id: NodeId, index: usize) -> NodeId {
        to_id(self.node(id).layout_children[index])
    }
}

impl taffy::TraverseTree for LayoutView<'_> {}

fn available(a: AvailableSpace) -> Available {
    match a {
        AvailableSpace::Definite(v) => Available::Definite(v.max(0.0)),
        AvailableSpace::MinContent => Available::MinContent,
        AvailableSpace::MaxContent => Available::MaxContent,
    }
}

impl taffy::LayoutPartialTree for LayoutView<'_> {
    type CoreContainerStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;
    type CustomIdent = String;

    fn get_core_container_style(&self, id: NodeId) -> &taffy::Style {
        &self.node(id).taffy
    }

    fn set_unrounded_layout(&mut self, id: NodeId, layout: &taffy::Layout) {
        self.node_mut(id).computed = *layout;
    }

    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return taffy::compute_hidden_layout(self, id);
        }
        taffy::compute_cached_layout(self, id, inputs, |view, id, inputs| {
            if inputs.run_mode == RunMode::PerformLayout {
                view.count += 1;
            }
            let scale = view.scale;
            let node = &mut view.nodes[to_key(id)];
            let mut output = match node.taffy.display {
                Display::None => taffy::compute_hidden_layout(view, id),
                _ if node.layout_children.is_empty() => {
                    let Node {
                        taffy: style,
                        widget,
                        resolved,
                        ..
                    } = node;
                    taffy::compute_leaf_layout(
                        inputs,
                        &*style,
                        |_, _| 0.0,
                        |_, space| {
                            let size = widget.as_mut().map_or(Size::default(), |w| {
                                w.measure(&mut MeasureCx {
                                    width: available(space.width),
                                    height: available(space.height),
                                    style: resolved,
                                    text: view.text,
                                    scale,
                                })
                            });
                            taffy::Size {
                                width: nonneg(size.width),
                                height: nonneg(size.height),
                            }
                        },
                    )
                }
                Display::Grid => taffy::compute_grid_layout(view, id, inputs),
                _ => taffy::compute_flexbox_layout(view, id, inputs),
            };
            if inputs.run_mode == RunMode::PerformLayout {
                taffy::compute_oof_layout(view, id, &mut output);
            }
            output
        })
    }
}

impl taffy::LayoutContainingBlock for LayoutView<'_> {
    type OofItemStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;

    fn get_oof_item_style(&self, id: NodeId) -> &taffy::Style {
        &self.node(id).taffy
    }
    fn clear_hoisted_children(&mut self, _: NodeId) {}
    fn add_hoisted_children(&mut self, _: NodeId, _: &[NodeId]) {}
}

impl taffy::CacheTree for LayoutView<'_> {
    fn cache_get(&self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.node(id).cache.get(input)
    }
    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        self.node_mut(id).cache.store(input, output);
    }
    fn cache_clear(&mut self, id: NodeId) {
        self.node_mut(id).cache.clear();
    }
}

impl taffy::LayoutFlexboxContainer for LayoutView<'_> {
    type FlexboxContainerStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, id: NodeId) -> &taffy::Style {
        &self.node(id).taffy
    }
    fn get_flexbox_child_style(&self, id: NodeId) -> &taffy::Style {
        &self.node(id).taffy
    }
}

impl taffy::LayoutGridContainer for LayoutView<'_> {
    type GridContainerStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;

    fn get_grid_container_style(&self, id: NodeId) -> &taffy::Style {
        &self.node(id).taffy
    }
    fn get_grid_child_style(&self, id: NodeId) -> &taffy::Style {
        &self.node(id).taffy
    }
}
