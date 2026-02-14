//! System tray icon and menu integration.
//!
//! Provides minimize-to-tray behavior and a context menu with
//! quick toggle and quit options.

use anyhow::Result;
use ng_pipeline::PipelineControl;
use std::sync::mpsc;
use tracing::info;

/// Commands sent from the tray menu to the application.
#[derive(Debug, Clone, PartialEq)]
pub enum TrayCommand {
    /// Show/restore the main window.
    Show,
    /// Toggle filter on/off.
    ToggleFilter,
    /// Quit the application.
    Quit,
}

/// System tray manager.
pub struct TrayManager {
    /// Receiver for tray menu commands.
    pub command_rx: mpsc::Receiver<TrayCommand>,
}

impl TrayManager {
    /// Create and show the system tray icon.
    ///
    /// On platforms without tray support, this returns None gracefully.
    pub fn new(_control: PipelineControl) -> Result<Option<Self>> {
        let (_tx, rx) = mpsc::channel();

        // tray-icon setup requires a running event loop on Windows.
        // We set up the tray within the eframe app's update loop instead.
        // For now, we just provide the command channel.

        // The actual tray icon creation happens in gui.rs during the
        // eframe initialization, since tray-icon needs to run on the
        // main thread alongside the GUI event loop.

        info!("Tray command channel initialized");

        Ok(Some(Self { command_rx: rx }))
    }

    /// Poll for pending tray commands (non-blocking).
    pub fn poll(&self) -> Option<TrayCommand> {
        self.command_rx.try_recv().ok()
    }
}

/// Create the tray icon menu items.
/// Returns the menu and a mapping of menu item IDs to commands.
pub fn build_tray_menu() -> Result<tray_icon::menu::Menu> {
    use tray_icon::menu::{Menu, MenuItem};

    let menu = Menu::new();
    menu.append(&MenuItem::with_id("show", "Show NoiseGate", true, None))?;
    menu.append(&MenuItem::with_id("toggle", "Toggle Filter", true, None))?;
    menu.append(&tray_icon::menu::PredefinedMenuItem::separator())?;
    menu.append(&MenuItem::with_id("quit", "Quit", true, None))?;

    Ok(menu)
}

/// Dispatch a tray menu event to a TrayCommand.
pub fn dispatch_menu_event(id: &str) -> Option<TrayCommand> {
    match id {
        "show" => Some(TrayCommand::Show),
        "toggle" => Some(TrayCommand::ToggleFilter),
        "quit" => Some(TrayCommand::Quit),
        _ => None,
    }
}
