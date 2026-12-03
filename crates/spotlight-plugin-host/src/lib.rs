//! The Plugin Host: finds Plugins and hands them to the Launcher Core.
//! Today that's only the Rust Built-in Plugins; the QuickJS host for TypeScript Plugins
//! arrives in ticket 10.

mod builtins;

use spotlight_core::protocol::Plugin;

/// Every Built-in Plugin, ready to give to the Launcher Core.
pub fn builtin_plugins(catalog: Box<dyn AppCatalog>) -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(builtins::launcher::LauncherPlugin),
        Box::new(builtins::apps::AppsPlugin { catalog }),
        Box::new(builtins::calculator::CalculatorPlugin),
    ]
}

/// One App from the Start menu's All apps.
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    /// How Windows identifies it (its AppUserModelID or parsing name): enough to
    /// launch it and find its icon.
    pub id: String,
    /// The name Windows shows for it.
    pub name: String,
    /// The program a desktop App starts, such as `C:\Program Files\Discord\Discord.exe`.
    /// Windows doesn't say for Store apps.
    pub path: Option<String>,
}

/// The Windows Adapter that lists the Start menu's All apps (faked in core tests).
pub trait AppCatalog: Send {
    /// The Apps installed right now.
    fn apps(&self) -> Vec<App>;
}
