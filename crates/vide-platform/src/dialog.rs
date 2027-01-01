//! Native file dialogs.

use std::path::PathBuf;

/// A named group of file extensions for a file dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFilter {
    /// Label shown in the dialog, such as `"Images"`.
    pub name: String,
    /// Extensions without a leading dot, such as `"png"`.
    pub extensions: Vec<String>,
}

impl FileFilter {
    /// Creates a filter.
    pub fn new(
        name: impl Into<String>,
        extensions: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            extensions: extensions.into_iter().map(Into::into).collect(),
        }
    }
}

fn apply_filters(mut dialog: rfd::FileDialog, filters: &[FileFilter]) -> rfd::FileDialog {
    for filter in filters {
        let extensions: Vec<&str> = filter.extensions.iter().map(String::as_str).collect();
        dialog = dialog.add_filter(&filter.name, &extensions);
    }
    dialog
}

/// Opens a native dialog that chooses one existing file.
///
/// Returns `None` when the user cancels. The dialog blocks the calling thread
/// until it closes, so call it from an event handler rather than from a paint
/// or layout hook.
pub fn pick_open_file(title: &str, filters: &[FileFilter]) -> Option<PathBuf> {
    apply_filters(rfd::FileDialog::new().set_title(title), filters).pick_file()
}

/// Opens a native dialog that chooses a destination file.
///
/// Returns `None` when the user cancels.
pub fn pick_save_file(title: &str, default_name: &str, filters: &[FileFilter]) -> Option<PathBuf> {
    apply_filters(
        rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(default_name),
        filters,
    )
    .save_file()
}

/// Opens a native dialog that chooses a folder.
///
/// Returns `None` when the user cancels.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}
