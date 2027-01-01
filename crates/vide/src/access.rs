//! Maps the core accessibility tree onto the platform snapshot.

use vide_core::{AccessNode, AccessTree, Role};
use vide_platform::{AccessItem, AccessRole, AccessUpdate};

fn role(role: Role) -> AccessRole {
    match role {
        Role::Generic => AccessRole::Generic,
        Role::Group => AccessRole::Group,
        Role::Label => AccessRole::Label,
        Role::Heading => AccessRole::Heading,
        Role::Button => AccessRole::Button,
        Role::CheckBox => AccessRole::CheckBox,
        Role::Switch => AccessRole::Switch,
        Role::Slider => AccessRole::Slider,
        Role::ProgressBar => AccessRole::ProgressBar,
        Role::List => AccessRole::List,
        Role::ListItem => AccessRole::ListItem,
        Role::Image => AccessRole::Image,
        Role::Video => AccessRole::Video,
        Role::Model => AccessRole::Model,
        Role::Table => AccessRole::Table,
        Role::TableRow => AccessRole::TableRow,
        Role::TableCell => AccessRole::TableCell,
        Role::ColumnHeader => AccessRole::ColumnHeader,
        Role::Tree => AccessRole::Tree,
        Role::TreeItem => AccessRole::TreeItem,
        Role::Chart => AccessRole::Chart,
        Role::WebView => AccessRole::WebView,
        Role::DatePicker => AccessRole::DatePicker,
        Role::Toast => AccessRole::Toast,
        Role::Spinner => AccessRole::Spinner,
        Role::TextInput => AccessRole::TextInput,
        Role::TextArea => AccessRole::TextArea,
        Role::Radio => AccessRole::Radio,
        Role::RadioGroup => AccessRole::RadioGroup,
        Role::ComboBox => AccessRole::ComboBox,
        Role::Menu => AccessRole::Menu,
        Role::MenuItem => AccessRole::MenuItem,
        Role::Dialog => AccessRole::Dialog,
        Role::TabList => AccessRole::TabList,
        Role::Tab => AccessRole::Tab,
        Role::TabPanel => AccessRole::TabPanel,
        Role::ScrollView => AccessRole::ScrollView,
        Role::Splitter => AccessRole::Splitter,
        Role::Tooltip => AccessRole::Tooltip,
        _ => AccessRole::Generic,
    }
}

fn clickable(node: &AccessNode) -> bool {
    matches!(
        node.info.role,
        Role::Button
            | Role::CheckBox
            | Role::Switch
            | Role::Radio
            | Role::Tab
            | Role::MenuItem
            | Role::ComboBox
    )
}

fn flatten(node: &AccessNode, root: bool, out: &mut Vec<AccessItem>) {
    let children = node.children.iter().map(|c| c.id).collect();
    out.push(AccessItem {
        id: node.id,
        role: if root {
            AccessRole::Window
        } else {
            role(node.info.role)
        },
        label: node.info.label.clone(),
        value: node.info.value.clone(),
        checked: node.info.checked,
        disabled: node.info.disabled,
        selected: node.info.selected,
        expanded: node.info.expanded,
        numeric_value: node.info.numeric_value,
        min_value: node.info.min_value,
        max_value: node.info.max_value,
        bounds: node.bounds,
        focusable: node.focusable,
        clickable: clickable(node),
        children,
    });
    for child in &node.children {
        flatten(child, false, out);
    }
}

/// Converts a core accessibility tree into a platform update.
pub(crate) fn snapshot(tree: AccessTree, scale: f32) -> AccessUpdate {
    let mut nodes = Vec::new();
    flatten(&tree.root, true, &mut nodes);
    AccessUpdate {
        root: tree.root.id,
        focus: tree.focus.unwrap_or(tree.root.id),
        nodes,
        scale,
    }
}
