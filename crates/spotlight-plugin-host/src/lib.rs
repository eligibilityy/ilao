//! The Plugin Host: finds Plugins and hands them to the Launcher Core.
//! Today that's only the Rust Built-in Plugins; the QuickJS host for TypeScript Plugins
//! arrives in ticket 10.

mod builtins;

use spotlight_core::protocol::Plugin;

/// Every Built-in Plugin, ready to give to the Launcher Core.
pub fn builtin_plugins() -> Vec<Box<dyn Plugin>> {
    vec![Box::new(builtins::launcher::LauncherPlugin)]
}
