// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Native window backdrop (Mica / Acrylic) for the frameless glass shell.

use core_system::os;
use tauri::State;
use tauri::Theme;
use tauri::WebviewWindow;
use tauri::window::{Effect, EffectsBuilder};

use crate::settings::SettingsStore;

/// Applies `backdrop` (`mica`, `acrylic`, `glass` or `none`) to `window`
/// and returns what the page should paint.
///
/// - Mica is Windows 11's own material, drawn in the window's theme, so the
///   window theme is set to the app's mode first.
/// - Acrylic and Glass are painted by the page: the desktop wallpaper,
///   blurred and lined up with the screen (see `window_wallpaper`). Native
///   see-through blur isn't possible here: Windows 11's system acrylic is ~96%
///   grey by design, and the accent blur-behind doesn't reach WebView2's
///   compositor surface.
pub fn apply_backdrop(window: &WebviewWindow, backdrop: &str, mode: &str) -> &'static str {
    let theme = match mode {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    };
    if let Err(error) = window.set_theme(theme) {
        tracing::debug!(%error, "could not set the window theme");
    }
    if is_opaque() {
        // Seen at the edges while the window is being resized.
        let _ = window.set_background_color(Some(ground(mode)));
    }
    let applied = os::supported_backdrop(backdrop, os::windows_build());
    let effects = (applied == "mica").then(|| {
        EffectsBuilder::new()
            .effect(match mode {
                "light" => Effect::MicaLight,
                "dark" => Effect::MicaDark,
                _ => Effect::Mica,
            })
            .build()
    });
    if let Err(error) = window.set_effects(effects) {
        tracing::warn!(%error, backdrop = applied, "could not apply window backdrop");
        return "none";
    }
    applied
}

/// Whether the main window is an ordinary one that nothing shows through. Only
/// Windows 11 has something to show there; everything else the page paints.
pub fn is_opaque() -> bool {
    os::windows_build().is_some_and(|build| build < os::WINDOWS_11_BUILD)
}

/// The colour of an opaque window while its page is not there yet: `--bg` in
/// `frontend/src/styles/tokens.css`.
pub fn ground(mode: &str) -> tauri::window::Color {
    let dark = match mode {
        "dark" => true,
        "light" => false,
        _ => os::apps_are_dark(),
    };
    if dark {
        tauri::window::Color(0x07, 0x09, 0x0c, 0xff)
    } else {
        tauri::window::Color(0xe8, 0xec, 0xf1, 0xff)
    }
}

/// The desktop wallpaper for the painted Acrylic/Glass backdrop.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wallpaper {
    /// `data:` URL of the wallpaper image, if there is one.
    image: Option<String>,
    /// `rgb(r, g, b)` desktop color, used when there is no image.
    color: Option<String>,
    /// Which picture it is. The page says which one it has, and gets no
    /// `image` while it is still the same.
    stamp: Option<String>,
}

/// Reads the current wallpaper. Windows keeps the image it actually shows
/// (slideshows included) as `Themes\TranscodedWallpaper`; the registry path
/// is the fallback. Images over 40 MB are skipped.
#[tauri::command]
pub async fn window_wallpaper(known: Option<String>) -> Wallpaper {
    tauri::async_runtime::spawn_blocking(move || read_wallpaper(known.as_deref()))
        .await
        .unwrap_or(Wallpaper {
            image: None,
            color: None,
            stamp: None,
        })
}

fn read_wallpaper(known: Option<&str>) -> Wallpaper {
    use base64::Engine as _;
    let transcoded = std::env::var_os("APPDATA").map(|appdata| {
        std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")
    });
    let registry =
        desktop_value(r"Control Panel\Desktop", "WallPaper").map(std::path::PathBuf::from);
    let found = [transcoded, registry]
        .into_iter()
        .flatten()
        .find_map(|path| {
            let meta = std::fs::metadata(&path).ok()?;
            let fits = meta.is_file() && meta.len() > 0 && meta.len() < 40 * 1024 * 1024;
            let stamp = format!(
                "{} {:?} {}",
                path.display(),
                meta.modified().ok(),
                meta.len()
            );
            fits.then_some((path, stamp))
        });
    let (path, stamp) = found.unzip();
    let image = path
        .filter(|_| stamp.as_deref() != known)
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| {
            let mime = image_mime(&bytes)?;
            let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
            Some(format!("data:{mime};base64,{encoded}"))
        });
    let color = desktop_value(r"Control Panel\Colors", "Background").and_then(|value| {
        let parts: Vec<u8> = value
            .split_whitespace()
            .filter_map(|part| part.parse().ok())
            .collect();
        (parts.len() == 3).then(|| format!("rgb({}, {}, {})", parts[0], parts[1], parts[2]))
    });
    Wallpaper {
        image,
        color,
        stamp,
    }
}

/// Sniffs the image type: TranscodedWallpaper has no extension.
fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

/// Reads a desktop setting from the registry in-process (no reg.exe, so no
/// console window flashes when the app starts).
fn desktop_value(key: &str, name: &str) -> Option<String> {
    os::current_user_string(key, name)
}

/// Re-applies the backdrop. `resolved_mode` is the frontend's resolved
/// light/dark mode (it knows what "system" means now). `backdrop` and
/// `mode` preview unsaved settings; without them the saved ones are used.
#[tauri::command]
pub fn window_apply_backdrop(
    window: WebviewWindow,
    store: State<'_, SettingsStore>,
    resolved_mode: String,
    backdrop: Option<String>,
    mode: Option<String>,
) -> &'static str {
    let settings = store.get();
    let backdrop = backdrop.unwrap_or(settings.backdrop);
    let mode = mode.unwrap_or(settings.mode);
    // "system" stays "system" so Windows' own theme keeps deciding.
    let mode = if mode == "system" {
        "system"
    } else {
        resolved_mode.as_str()
    };
    apply_backdrop(&window, &backdrop, mode)
}

/// Lets the browser engine give memory back while the main window can't be
/// seen, and use what it needs once it can. The page keeps running either way.
pub fn set_memory_target(app: &tauri::AppHandle, normal: bool) {
    use tauri::Manager;
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let result = window.with_webview(move |webview| {
        #[cfg(windows)]
        {
            use webview2_com::Microsoft::Web::WebView2::Win32::{
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
            };
            use windows::core::Interface;
            let level = if normal {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            };
            // SAFETY: runs on the thread the webview belongs to; an engine
            // that is too old for it answers with an error.
            let result = unsafe {
                webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|core| core.cast::<ICoreWebView2_19>())
                    .and_then(|core| core.SetMemoryUsageTargetLevel(level))
            };
            if let Err(error) = result {
                tracing::debug!(%error, "the memory target could not be set");
            }
        }
        #[cfg(not(windows))]
        let _ = webview;
    });
    if let Err(error) = result {
        tracing::debug!(%error, "no webview to set a memory target for");
    }
}

#[cfg(test)]
mod tests {
    use super::image_mime;

    #[test]
    fn sniffs_wallpaper_types() {
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF]), Some("image/jpeg"));
        assert_eq!(image_mime(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(image_mime(b"RIFF\0\0\0\0WEBPVP8"), Some("image/webp"));
        assert_eq!(image_mime(b"hello"), None);
    }
}
