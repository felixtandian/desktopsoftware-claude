// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Notifications of Windows. The edition of the Microsoft Store has to send
//! them as its package; the plugin sends them under a name only an installed
//! app has.

use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

pub fn show(app: &AppHandle, title: &str, body: &str) -> Result<(), String> {
    #[cfg(windows)]
    if core_model::STORE {
        return from_package(title, body).map_err(|error| error.message());
    }
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
fn from_package(title: &str, body: &str) -> windows::core::Result<()> {
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    ToastNotificationManager::CreateToastNotifier()?.Show(
        &ToastNotification::CreateToastNotification(&content(title, body)?)?,
    )
}

#[cfg(windows)]
fn content(title: &str, body: &str) -> windows::core::Result<windows::Data::Xml::Dom::XmlDocument> {
    use windows::UI::Notifications::{ToastNotificationManager, ToastTemplateType};
    use windows::core::h;
    let content = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
    let lines = content.GetElementsByTagName(h!("text"))?;
    for (at, line) in [title, body].into_iter().enumerate() {
        lines
            .Item(at as u32)?
            .AppendChild(&content.CreateTextNode(&line.into())?)?;
    }
    Ok(content)
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn text_stays_text() {
        let content = super::content("Tom & Jerry", "<b>1 < 2</b>").unwrap();
        let xml = content.GetXml().unwrap().to_string();
        assert!(xml.contains("Tom &amp; Jerry"));
        assert!(!xml.contains("<b>"));
    }
}
