//! Small operating-system-specific helpers.

use std::path::PathBuf;

/// Returns the places to look for the Vulkan loader, in order of preference.
///
/// On macOS a loader bundled in `Contents/Frameworks` of the app bundle wins,
/// followed by `$VULKAN_SDK/lib` and the usual system locations. Windows and
/// Linux use the loader installed with the graphics driver.
pub fn vulkan_loader_candidates() -> Vec<PathBuf> {
    if cfg!(windows) {
        vec![PathBuf::from("vulkan-1.dll")]
    } else if cfg!(target_os = "macos") {
        let exe = std::env::current_exe().ok();
        let sdk = std::env::var_os("VULKAN_SDK").map(PathBuf::from);
        macos_loader_candidates(exe.as_deref(), sdk.as_deref())
    } else {
        vec![PathBuf::from("libvulkan.so.1")]
    }
}

fn macos_loader_candidates(
    exe: Option<&std::path::Path>,
    sdk: Option<&std::path::Path>,
) -> Vec<PathBuf> {
    const LOADER: &str = "libvulkan.1.dylib";
    let mut candidates = Vec::new();
    // <App>.app/Contents/MacOS/<exe> -> <App>.app/Contents/Frameworks
    if let Some(dir) = exe.and_then(|exe| exe.parent())
        && dir.file_name().is_some_and(|name| name == "MacOS")
        && let Some(contents) = dir.parent()
    {
        candidates.push(contents.join("Frameworks").join(LOADER));
    }
    if let Some(sdk) = sdk {
        candidates.push(sdk.join("lib").join(LOADER));
    }
    candidates.push(PathBuf::from("libvulkan.dylib"));
    candidates.push(PathBuf::from("/usr/local/lib").join(LOADER));
    candidates.push(PathBuf::from("/opt/homebrew/lib").join(LOADER));
    candidates
}

/// Returns the per-user directory for an application's disposable caches.
///
/// This is `%LOCALAPPDATA%\<app>\cache` on Windows,
/// `~/Library/Caches/<app>` on macOS and `$XDG_CACHE_HOME/<app>` (or
/// `~/.cache/<app>`) on Linux. Characters in `app` other than letters,
/// digits, `-` and `_` are replaced. Returns `None` if the home directory is
/// unknown. The directory is not created.
pub fn cache_dir(app: &str) -> Option<PathBuf> {
    let mut name: String = app
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.trim_matches('_').is_empty() {
        name = "vide".into();
    }
    let var = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        Some(var("LOCALAPPDATA")?.join(name).join("cache"))
    } else if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Caches").join(name))
    } else {
        let base = var("XDG_CACHE_HOME").or_else(|| Some(var("HOME")?.join(".cache")))?;
        Some(base.join(name))
    }
}

/// Returns `true` when the operating system asked apps to reduce motion.
///
/// Windows reads the client-area animation setting. macOS reads the
/// accessibility Reduce motion switch. Linux looks at the GNOME animation
/// setting and GTK's `gtk-enable-animations` flag. Unknown desktops keep
/// animations enabled.
pub fn reduced_motion() -> bool {
    reduced_motion_os()
}

/// Returns advice for fixing a missing Vulkan driver on this platform.
pub fn graphics_driver_hint() -> &'static str {
    if cfg!(windows) {
        "Update the graphics driver from your GPU vendor (Intel, AMD or NVIDIA). Vulkan 1.3 or newer is required."
    } else if cfg!(target_os = "macos") {
        "Vulkan on macOS needs an Apple Silicon Mac running macOS 26 or newer, with Metal 4 and the KosmicKrisp driver bundled in the app or installed through the Vulkan SDK. Many macOS virtual machines expose only a paravirtual GPU that KosmicKrisp cannot use."
    } else {
        "Install the Vulkan loader and a Vulkan 1.3 driver for your GPU, such as Mesa's Vulkan drivers or the NVIDIA driver."
    }
}

/// Shows a modal native error dialog and waits until it is dismissed.
///
/// Returns `false` when no dialog could be shown. Windows uses `MessageBoxW`
/// and macOS uses `NSAlert`, which requires the main thread. Linux has no
/// single system dialog, so this tries `zenity` and then `kdialog`.
pub fn show_error_dialog(title: &str, message: &str) -> bool {
    native_dialog(title, message)
}

#[cfg(windows)]
fn reduced_motion_os() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    let mut enabled: i32 = 1;
    // SAFETY: `enabled` is a live BOOL written by the API, and a zeroed
    // update flags value is valid for this query.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok != 0 && enabled == 0
}

#[cfg(target_os = "macos")]
fn reduced_motion_os() -> bool {
    use objc2_app_kit::NSWorkspace;
    // SAFETY: `sharedWorkspace` is the process-wide workspace object.
    unsafe { NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn reduced_motion_os() -> bool {
    if let Ok(output) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        && output.status.success()
    {
        let text = String::from_utf8_lossy(&output.stdout);
        if text.trim() == "false" {
            return true;
        }
    }
    for path in [
        std::env::var_os("HOME")
            .map(|home| std::path::PathBuf::from(home).join(".config/gtk-4.0/settings.ini")),
        std::env::var_os("HOME")
            .map(|home| std::path::PathBuf::from(home).join(".config/gtk-3.0/settings.ini")),
    ]
    .into_iter()
    .flatten()
    {
        if let Ok(text) = std::fs::read_to_string(path)
            && text.lines().any(|line| {
                let line = line.trim();
                line == "gtk-enable-animations=0" || line == "gtk-enable-animations=false"
            })
        {
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn native_dialog(title: &str, message: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let (title, message) = (wide(title), wide(message));
    // SAFETY: Both strings are NUL-terminated UTF-16 buffers that outlive the
    // call, and a null owner window is permitted.
    let result = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
    result != 0
}

#[cfg(target_os = "macos")]
fn native_dialog(title: &str, message: &str) -> bool {
    use objc2_app_kit::{NSAlert, NSAlertStyle, NSApplication};
    use objc2_foundation::{MainThreadMarker, NSString};

    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let _app = NSApplication::sharedApplication(mtm);
    // SAFETY: `mtm` proves this is the main thread and the shared application
    // exists. The strings are valid for the duration of each call.
    unsafe {
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(NSAlertStyle::Critical);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        alert.runModal();
    }
    true
}

#[cfg(not(any(windows, target_os = "macos")))]
fn native_dialog(title: &str, message: &str) -> bool {
    use std::process::{Command, Stdio};

    let run = |command: &mut Command| {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            // zenity and kdialog exit with 1 when dismissed; anything else
            // means the dialog itself failed.
            .is_ok_and(|status| matches!(status.code(), Some(0 | 1)))
    };
    run(Command::new("zenity").args([
        "--error",
        "--no-markup",
        &format!("--title={title}"),
        &format!("--text={message}"),
    ])) || run(Command::new("kdialog").args(["--title", title, "--error", message]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn cache_dir_sanitizes_names() {
        if let Some(dir) = cache_dir("../My App") {
            assert!(dir.to_string_lossy().contains("___My_App"));
            assert!(!dir.to_string_lossy().contains(".."));
        }
    }

    #[test]
    fn bundled_macos_loader_comes_first() {
        let list = macos_loader_candidates(
            Some(Path::new("/Apps/Demo.app/Contents/MacOS/demo")),
            Some(Path::new("/sdk")),
        );
        assert_eq!(
            list[0],
            Path::new("/Apps/Demo.app/Contents/Frameworks/libvulkan.1.dylib")
        );
        assert_eq!(list[1], Path::new("/sdk/lib/libvulkan.1.dylib"));
    }

    #[test]
    fn unbundled_binary_skips_frameworks() {
        let list = macos_loader_candidates(Some(Path::new("/src/target/debug/demo")), None);
        assert_eq!(list[0], Path::new("libvulkan.dylib"));
    }
}
