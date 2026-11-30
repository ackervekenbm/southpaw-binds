// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The WebView2 runtime check, run before Tauri starts.

const MISSING: &str = "Southpaw Binds needs the Microsoft Edge WebView2 Runtime.\n\nDownload it from https://go.microsoft.com/fwlink/p/?LinkId=2124703 and start Southpaw Binds again.";

/// The message to show for a runtime version lookup, or `None` to carry on.
fn decide(version: Result<String, ()>) -> Option<&'static str> {
    version.err().map(|()| MISSING)
}

/// Shows the download message and exits with code 1 when WebView2 is missing.
pub fn ensure_or_exit() {
    if let Some(message) = decide(runtime_version()) {
        show_error(message);
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn runtime_version() -> Result<String, ()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    use windows::core::{PCWSTR, PWSTR};

    let mut version = PWSTR::null();
    // SAFETY: a null folder asks for the installed runtime; `version` receives a CoTaskMem string.
    unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version) }
        .map_err(|_| ())?;
    // A missing runtime can also come back as success with no version.
    if version.is_null() {
        return Err(());
    }
    Ok(webview2_com::take_pwstr(version))
}

#[cfg(not(windows))]
fn runtime_version() -> Result<String, ()> {
    Ok(String::new())
}

#[cfg(windows)]
pub fn show_error(message: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    // SAFETY: no owner window; both strings live until the call returns.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            &HSTRING::from("Southpaw Binds"),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
pub fn show_error(message: &str) {
    eprintln!("{message}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_runtime_shows_download_message() {
        assert_eq!(decide(Err(())), Some(MISSING));
    }

    #[test]
    fn present_runtime_continues() {
        assert_eq!(decide(Ok("131.0.2903.70".into())), None);
    }
}
