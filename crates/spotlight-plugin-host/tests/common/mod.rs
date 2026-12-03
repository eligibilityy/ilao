//! Test helpers shared by the launcher's behavior tests: a fake Start menu, and a
//! launcher with the real Built-in Plugins loaded.
//!
//! Rust lesson: every file in `tests/` is its own crate, so helpers live in
//! `tests/common/mod.rs` (not `tests/common.rs`, which would run as a test file) and
//! each test file pulls them in with `mod common;`. Not every file uses every helper,
//! hence the `dead_code` allowance.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use spotlight_core::{Key, protocol::Plugin, testing::Harness};
use spotlight_plugin_host::{App, AppCatalog, builtin_plugins};

/// A Start menu with the given Apps. Tests can install more while the launcher runs.
#[derive(Clone, Default)]
pub struct FakeCatalog(Arc<Mutex<Vec<App>>>);

impl FakeCatalog {
    pub fn with(names: &[&str]) -> Self {
        let catalog = Self::default();
        for name in names {
            catalog.install(name);
        }
        catalog
    }

    pub fn uninstall(&self, name: &str) {
        self.0.lock().unwrap().retain(|app| app.name != name);
    }

    /// Install a desktop App, in `C:\Program Files\<name>\<name>.exe`.
    pub fn install(&self, name: &str) {
        let path = format!(r"C:\Program Files\{name}\{name}.exe");
        self.0.lock().unwrap().push(App { id: Self::id(name), name: name.into(), path: Some(path) });
    }

    /// Install a Store app: Windows doesn't say where those live.
    pub fn install_store_app(&self, name: &str) {
        self.0.lock().unwrap().push(App { id: Self::id(name), name: name.into(), path: None });
    }

    fn id(name: &str) -> String {
        format!("{}.app", name.to_lowercase().replace(' ', "-"))
    }
}

impl AppCatalog for FakeCatalog {
    fn apps(&self) -> Vec<App> {
        self.0.lock().unwrap().clone()
    }
}

pub const START_MENU: &[&str] = &[
    "Calculator",
    "Discord",
    "Visual Studio Code - Insiders",
    "Visual Studio Code",
    "VSCodium",
    "Voice Recorder",
    "VLC media player",
];

pub fn launcher() -> Harness {
    launcher_with(FakeCatalog::with(START_MENU))
}

pub fn launcher_with(catalog: FakeCatalog) -> Harness {
    Harness::new(builtin_plugins(Box::new(catalog)))
}

/// The usual Start menu, plus Plugins of the test's own.
pub fn launcher_plus(extra: Vec<Box<dyn Plugin>>) -> Harness {
    let mut plugins = builtin_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.extend(extra);
    Harness::new(plugins)
}

/// Open the launcher, type `query`, press Enter.
pub fn run(launcher: &mut Harness, query: &str) {
    launcher.hotkey();
    launcher.type_text(query);
    launcher.press(Key::Enter);
}
