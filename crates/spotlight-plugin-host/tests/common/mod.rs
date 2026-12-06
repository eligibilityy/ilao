#![allow(dead_code)]

use std::sync::{Arc, Mutex, mpsc};

use spotlight_core::{Key, protocol::Plugin, testing::Harness};
use spotlight_plugin_host::{
    App, AppCatalog, Desktop, FileIndex, FoundFile, IndexUnavailable, OpenWindow, Rect, builtin_plugins, rust_plugins,
    typescript::Deliver,
};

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

pub struct NoFiles;

impl FileIndex for NoFiles {
    fn search(&self, _query: &str, _limit: usize) -> Result<Vec<FoundFile>, IndexUnavailable> {
        Err(IndexUnavailable)
    }
}

#[derive(Clone, Default)]
pub struct FakeDesktop(Arc<Mutex<DesktopState>>);

#[derive(Default)]
pub struct DesktopState {
    pub windows: Vec<OpenWindow>,
    pub before_launcher: Option<u64>,
    pub frames: Vec<(u64, Rect)>,
    pub work_areas: Vec<Rect>,
    pub dark: bool,
}

impl FakeDesktop {
    pub fn with_windows(windows: &[(u64, &str, &str, u32)]) -> Self {
        let desktop = Self::default();
        desktop.0.lock().unwrap().windows = windows
            .iter()
            .map(|&(id, title, app, process)| OpenWindow {
                id,
                title: title.into(),
                app: app.into(),
                exe: Some(format!(r"C:\Program Files\{app}\{app}.exe")),
                process: Some(process),
            })
            .collect();
        desktop
    }

    pub fn state(&self) -> std::sync::MutexGuard<'_, DesktopState> {
        self.0.lock().unwrap()
    }

    pub fn shared(&self) -> Arc<dyn Desktop> {
        Arc::new(self.clone())
    }
}

impl Desktop for FakeDesktop {
    fn windows(&self) -> Vec<OpenWindow> {
        self.state().windows.clone()
    }

    fn window_before_launcher(&self) -> Option<u64> {
        self.state().before_launcher
    }

    fn frame(&self, window: u64) -> Option<Rect> {
        self.state().frames.iter().find(|(id, _)| *id == window).map(|(_, frame)| *frame)
    }

    fn work_areas(&self) -> Vec<Rect> {
        self.state().work_areas.clone()
    }

    fn dark_mode(&self) -> bool {
        self.state().dark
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
    Harness::new(rust_plugins(Box::new(catalog)))
}

pub fn launcher_plus(extra: Vec<Box<dyn Plugin>>) -> Harness {
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.extend(extra);
    Harness::new(plugins)
}

pub fn launcher_with_builtins() -> Harness {
    let (deliver, received) = plugin_inbox();
    let desktop = FakeDesktop::default().shared();
    Harness::new(builtin_plugins(Box::new(FakeCatalog::with(START_MENU)), Box::new(NoFiles), desktop, deliver))
        .receiving_from(received)
}

pub fn run(launcher: &mut Harness, query: &str) {
    launcher.hotkey();
    launcher.type_text(query);
    launcher.press(Key::Enter);
}

pub fn plugin_inbox() -> (Deliver, mpsc::Receiver<spotlight_core::Input>) {
    let (inbox, received) = mpsc::channel();
    let inbox = Mutex::new(inbox);
    let deliver: Deliver = Arc::new(move |input| {
        let _ = inbox.lock().unwrap().send(input);
    });
    (deliver, received)
}

pub fn wait_until(launcher: &mut Harness, shown: impl Fn(&Harness) -> bool) {
    while !shown(launcher) {
        launcher.wait_for_answer();
    }
}
