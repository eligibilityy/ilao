#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use spotlight_core::{Key, protocol::Plugin, testing::Harness};
use spotlight_plugin_host::{App, AppCatalog, builtin_plugins};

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

    pub fn install(&self, name: &str) {
        let path = format!(r"C:\Program Files\{name}\{name}.exe");
        self.0.lock().unwrap().push(App { id: Self::id(name), name: name.into(), path: Some(path) });
    }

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

pub fn launcher_plus(extra: Vec<Box<dyn Plugin>>) -> Harness {
    let mut plugins = builtin_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.extend(extra);
    Harness::new(plugins)
}

pub fn run(launcher: &mut Harness, query: &str) {
    launcher.hotkey();
    launcher.type_text(query);
    launcher.press(Key::Enter);
}
