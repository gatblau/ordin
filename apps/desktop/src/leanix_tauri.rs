//! The real web view of the LeanIX sign-in window (OrdinDesktop.md DSK-LX-2 steps 1 to 3, 8 to 10),
//! for macOS and Windows. The behaviour is in [`crate::leanix_window`].

use std::time::Duration;

use reqwest::Url;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::leanix_window::{
    report_of, HostError, Making, Report, WebHost, LABEL, PROFILE, SIZE, TITLE,
};

/// The window over Tauri.
pub struct TauriHost {
    app: AppHandle,
}

impl TauriHost {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }

    fn window(&self) -> Option<tauri::WebviewWindow> {
        self.app.get_webview_window(LABEL)
    }
}

/// Step 9: closes the LeanIX window when the program shuts down, so WebView2 releases the profile.
// spec: ordin-desktop/components/OrdinDesktop#DSK-LX-2
pub fn close_on_shutdown(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }
}

#[async_trait::async_trait]
impl WebHost for TauriHost {
    fn exists(&self) -> bool {
        self.window().is_some()
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-LX-2
    async fn make(&self, making: Making) -> Result<(), HostError> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let app = self.app.clone();
        self.app
            .run_on_main_thread(move || {
                let _ = tx.send(build(&app, making));
            })
            .map_err(|_| HostError)?;
        rx.await.map_err(|_| HostError)?
    }

    fn show(&self) -> Result<(), HostError> {
        let window = self.window().ok_or(HostError)?;
        window.show().map_err(|_| HostError)?;
        let _ = window.unminimize();
        window.set_focus().map_err(|_| HostError)
    }

    fn navigate(&self, url: &Url) -> Result<(), HostError> {
        self.window()
            .ok_or(HostError)?
            .navigate(url.clone())
            .map_err(|_| HostError)
    }

    fn eval(&self, script: &str) -> Result<(), HostError> {
        self.window()
            .ok_or(HostError)?
            .eval(script)
            .map_err(|_| HostError)
    }

    fn close(&self) {
        if let Some(window) = self.window() {
            let _ = window.destroy();
        }
    }

    async fn remove_profile(&self) -> Result<(), HostError> {
        self.app
            .remove_profile(PROFILE)
            .await
            .map_err(|_| HostError)
    }

    async fn pause(&self, pause: Duration) {
        tokio::time::sleep(pause).await;
    }
}

/// Steps 1 to 3 and 10, on the main thread: own profile, the initialisation script, reports read
/// and cancelled in `on_navigation`, no user agent set and no capability (the label is in no
/// capability file, so the page can call nothing in ordin).
fn build(app: &AppHandle, making: Making) -> Result<(), HostError> {
    let Making {
        url,
        visible,
        script,
        leanix_host,
        reports,
    } = making;
    let on_nav = reports.clone();
    let on_load = reports.clone();
    let loaded_host = leanix_host.clone();
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .title(TITLE)
        .inner_size(SIZE.0, SIZE.1)
        .visible(visible)
        .profile_identifier(PROFILE)
        .initialization_script(script)
        .on_navigation(move |to| match report_of(to) {
            Some(report) => {
                if let Some(report) = report {
                    let _ = on_nav.send(report);
                }
                false
            }
            None => {
                if to.host_str() != Some(leanix_host.as_str()) {
                    let _ = on_nav.send(Report::LeftLeanix);
                }
                true
            }
        })
        // The web view says that a page has loaded; the page itself is never asked to (see
        // `leanix_window`).
        .on_page_load(move |_, page| {
            if page.event() == PageLoadEvent::Finished
                && page.url().host_str() == Some(loaded_host.as_str())
            {
                let _ = on_load.send(Report::Loaded);
            }
        });
    // Step 1: centred on the main window, or on the screen when it has none.
    match centre_on_main(app) {
        Some((x, y)) => builder = builder.position(x, y),
        None => builder = builder.center(),
    }
    let window = builder.build().map_err(|_| HostError)?;
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let _ = reports.send(Report::Closed);
        }
    });
    Ok(())
}

/// The logical top-left that centres a [`SIZE`] window on the main window.
fn centre_on_main(app: &AppHandle) -> Option<(f64, f64)> {
    let main = app.get_webview_window(crate::window::MAIN)?;
    let scale = main.scale_factor().ok()?;
    let at = main.outer_position().ok()?.to_logical::<f64>(scale);
    let size = main.outer_size().ok()?.to_logical::<f64>(scale);
    Some((
        at.x + (size.width - SIZE.0) / 2.0,
        at.y + (size.height - SIZE.1) / 2.0,
    ))
}
