//! Conversion of a backend-neutral accessibility snapshot into AccessKit.

use vide_scene::Rect;

/// Role of one accessibility node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum AccessRole {
    #[default]
    Generic,
    Group,
    Label,
    Heading,
    Button,
    CheckBox,
    Switch,
    Slider,
    ProgressBar,
    List,
    ListItem,
    Image,
    Video,
    Model,
    Table,
    TableRow,
    TableCell,
    ColumnHeader,
    Tree,
    TreeItem,
    Chart,
    WebView,
    DatePicker,
    Toast,
    Spinner,
    TextInput,
    TextArea,
    Radio,
    RadioGroup,
    ComboBox,
    Menu,
    MenuItem,
    Dialog,
    TabList,
    Tab,
    TabPanel,
    ScrollView,
    Splitter,
    Tooltip,
    Window,
}

/// One node in an accessibility snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessItem {
    /// Stable identifier for this run of the tree.
    pub id: u64,
    /// Semantic role.
    pub role: AccessRole,
    /// Name announced by a screen reader.
    pub label: String,
    /// Current value, if any.
    pub value: Option<String>,
    /// Checked state for checkable widgets.
    pub checked: Option<bool>,
    /// Whether the node is disabled.
    pub disabled: bool,
    /// Selected state for selectable widgets.
    pub selected: Option<bool>,
    /// Expanded state for popups.
    pub expanded: Option<bool>,
    /// Numeric value for sliders and progress bars.
    pub numeric_value: Option<f64>,
    /// Smallest numeric value.
    pub min_value: Option<f64>,
    /// Largest numeric value.
    pub max_value: Option<f64>,
    /// Bounds in logical pixels from the top left of the window.
    pub bounds: Rect,
    /// Whether the node can take keyboard focus.
    pub focusable: bool,
    /// Whether activating the node should count as a click.
    pub clickable: bool,
    /// Child identifiers, in tree order.
    pub children: Vec<u64>,
}

/// A full accessibility tree for one window.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessUpdate {
    /// Root node identifier.
    pub root: u64,
    /// Focused node, or the root when nothing is focused.
    pub focus: u64,
    /// Every node, including the root.
    pub nodes: Vec<AccessItem>,
    /// Physical pixels per logical pixel.
    pub scale: f32,
}

fn role(role: AccessRole) -> accesskit::Role {
    match role {
        AccessRole::Generic => accesskit::Role::GenericContainer,
        AccessRole::Group => accesskit::Role::Group,
        AccessRole::Label => accesskit::Role::Label,
        AccessRole::Heading => accesskit::Role::Heading,
        AccessRole::Button => accesskit::Role::Button,
        AccessRole::CheckBox => accesskit::Role::CheckBox,
        AccessRole::Switch => accesskit::Role::Switch,
        AccessRole::Slider => accesskit::Role::Slider,
        AccessRole::ProgressBar => accesskit::Role::ProgressIndicator,
        AccessRole::List => accesskit::Role::List,
        AccessRole::ListItem => accesskit::Role::ListItem,
        AccessRole::Image => accesskit::Role::Image,
        AccessRole::Video => accesskit::Role::Video,
        AccessRole::Model => accesskit::Role::Figure,
        AccessRole::Table => accesskit::Role::Table,
        AccessRole::TableRow => accesskit::Role::Row,
        AccessRole::TableCell => accesskit::Role::Cell,
        AccessRole::ColumnHeader => accesskit::Role::ColumnHeader,
        AccessRole::Tree => accesskit::Role::Tree,
        AccessRole::TreeItem => accesskit::Role::TreeItem,
        AccessRole::Chart => accesskit::Role::Figure,
        AccessRole::WebView => accesskit::Role::Document,
        AccessRole::DatePicker => accesskit::Role::DateInput,
        AccessRole::Toast => accesskit::Role::Alert,
        AccessRole::Spinner => accesskit::Role::ProgressIndicator,
        AccessRole::TextInput => accesskit::Role::TextInput,
        AccessRole::TextArea => accesskit::Role::MultilineTextInput,
        AccessRole::Radio => accesskit::Role::RadioButton,
        AccessRole::RadioGroup => accesskit::Role::RadioGroup,
        AccessRole::ComboBox => accesskit::Role::ComboBox,
        AccessRole::Menu => accesskit::Role::Menu,
        AccessRole::MenuItem => accesskit::Role::MenuItem,
        AccessRole::Dialog => accesskit::Role::Dialog,
        AccessRole::TabList => accesskit::Role::TabList,
        AccessRole::Tab => accesskit::Role::Tab,
        AccessRole::TabPanel => accesskit::Role::TabPanel,
        AccessRole::ScrollView => accesskit::Role::ScrollView,
        AccessRole::Splitter => accesskit::Role::Splitter,
        AccessRole::Tooltip => accesskit::Role::Tooltip,
        AccessRole::Window => accesskit::Role::Window,
    }
}

fn bounds(rect: Rect, scale: f32) -> accesskit::Rect {
    let s = f64::from(if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    });
    accesskit::Rect {
        x0: f64::from(rect.x) * s,
        y0: f64::from(rect.y) * s,
        x1: f64::from(rect.right()) * s,
        y1: f64::from(rect.bottom()) * s,
    }
}

fn node(item: &AccessItem, scale: f32) -> accesskit::Node {
    let mut node = accesskit::Node::new(role(item.role));
    if !item.label.is_empty() {
        node.set_label(item.label.clone());
    }
    if let Some(value) = &item.value {
        node.set_value(value.clone());
    }
    if let Some(checked) = item.checked {
        node.set_toggled(checked.into());
    }
    if item.disabled {
        node.set_disabled();
    }
    if let Some(selected) = item.selected {
        node.set_selected(selected);
    }
    if let Some(expanded) = item.expanded {
        node.set_expanded(expanded);
    }
    if let Some(value) = item.numeric_value {
        node.set_numeric_value(value);
    }
    if let Some(value) = item.min_value {
        node.set_min_numeric_value(value);
    }
    if let Some(value) = item.max_value {
        node.set_max_numeric_value(value);
    }
    node.set_bounds(bounds(item.bounds, scale));
    node.set_children(
        item.children
            .iter()
            .copied()
            .map(accesskit::NodeId)
            .collect::<Vec<_>>(),
    );
    if item.focusable {
        node.add_action(accesskit::Action::Focus);
    }
    if item.clickable {
        node.add_action(accesskit::Action::Click);
    }
    node
}

/// Builds an AccessKit tree update that replaces the previous tree.
pub(crate) fn to_tree_update(update: &AccessUpdate) -> accesskit::TreeUpdate {
    let mut info = accesskit::TreeInfo::new(accesskit::NodeId(update.root));
    info.toolkit_name = Some("Vide".into());
    accesskit::TreeUpdate {
        nodes: update
            .nodes
            .iter()
            .map(|item| (accesskit::NodeId(item.id), node(item, update.scale)))
            .collect(),
        tree: Some(info),
        tree_id: accesskit::TreeId::ROOT,
        focus: accesskit::NodeId(update.focus),
    }
}
