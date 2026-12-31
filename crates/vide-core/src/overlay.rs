//! The per-window overlay layer for menus, tooltips and dialogs.

use crate::cx::Cx;
use crate::element::{IntoElement, stack};
use crate::tree::{self, Key, Shared};

/// Identifies content mounted in the overlay layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OverlayId {
    tree: u64,
    id: u64,
}

impl OverlayId {
    /// Removes the overlay content if it is still mounted.
    pub fn close(self) {
        let Some(tree) = tree::lookup(self.tree) else {
            return;
        };
        let key = {
            let t = tree.borrow();
            t.nodes
                .iter()
                .find(|(k, _)| access_key(*k) == self.id)
                .map(|(k, _)| k)
        };
        if let Some(key) = key {
            tree::remove(&tree, key);
        }
    }

    /// Returns `true` if the overlay content is still mounted.
    pub fn is_open(self) -> bool {
        tree::lookup(self.tree).is_some_and(|tree| {
            tree.borrow()
                .nodes
                .iter()
                .any(|(k, _)| access_key(k) == self.id)
        })
    }
}

fn access_key(key: Key) -> u64 {
    use slotmap::Key as _;
    key.data().as_ffi()
}

/// Mounts the window overlay. Call again after content is mounted so the
/// layer stays the last child of the root.
pub(crate) fn mount_overlay(tree: &Shared) {
    let existing = tree.borrow().overlay;
    if let Some(overlay) = existing {
        let mut t = tree.borrow_mut();
        let root = t.root;
        t.nodes[root].children.retain(|&k| k != overlay);
        t.nodes[root].children.push(overlay);
        return;
    }
    let root = tree.borrow().wid(tree.borrow().root);
    let element = stack()
        .fill()
        .absolute((0.0, 0.0))
        .passthrough()
        .into_element();
    if let Some(key) = tree::mount(tree, root, element) {
        tree.borrow_mut().overlay = Some(key);
    }
}

impl Cx {
    /// Mounts `build` in the overlay layer, above the window content.
    ///
    /// The returned handle closes the overlay when [`OverlayId::close`] is
    /// called. Overlay content is not part of the window's normal layout.
    pub fn overlay<E: IntoElement>(
        &self,
        build: impl FnOnce(Cx) -> E + 'static,
    ) -> Option<OverlayId> {
        let tree = tree::lookup(self.group)?;
        let overlay = tree.borrow().overlay?;
        let key = tree::mount_scoped(&tree, overlay, |cx| build(cx).into_element())?;
        Some(OverlayId {
            tree: self.group,
            id: access_key(key),
        })
    }
}
