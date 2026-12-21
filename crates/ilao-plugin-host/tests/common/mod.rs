#![allow(dead_code)]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};

use ilao_core::{Key, protocol::Plugin, testing::Harness};
use ilao_plugin_host::{
    App, AppCatalog, ClipboardBusy, Desktop, FileIndex, FileScope, Folders, Found, FoundFile, HttpRequest,
    HttpResponse, Loaded, Network, NoText, OpenWindow, Rect, Words, best_first, builtin_plugins, load_plugins,
    rust_plugins, typescript::Deliver,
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
    fn search(&mut self, _words: &Words, _limit: usize) -> Found {
        Found::default()
    }

    fn recently_changed(&mut self, _limit: usize) -> Found {
        Found::default()
    }

    fn look_up(&mut self, _paths: &[String]) -> Vec<FoundFile> {
        vec![]
    }

    fn cover(&mut self, _scope: Option<FileScope>) {}
}

#[derive(Clone, Default)]
pub struct FakeFiles(Arc<Mutex<Disk>>);

#[derive(Default)]
pub struct Disk {
    pub files: Vec<FoundFile>,
    pub still_reading: bool,
    pub covered: Vec<Option<FileScope>>,
}

impl FakeFiles {
    pub fn with(newest_first: &[&str]) -> Self {
        let disk = Self::default();
        let oldest_first = newest_first.iter().rev().enumerate();
        disk.disk().files =
            oldest_first.map(|(i, path)| FoundFile { path: path.to_string(), changed: i as u32 }).collect();
        disk
    }

    pub fn disk(&self) -> std::sync::MutexGuard<'_, Disk> {
        self.0.lock().unwrap()
    }

    fn found(&self, files: Vec<FoundFile>) -> Found {
        Found { files, still_reading: self.disk().still_reading }
    }
}

impl FileIndex for FakeFiles {
    fn search(&mut self, words: &Words, limit: usize) -> Found {
        let files = self.disk().files.clone();
        self.found(best_first(files, words, limit))
    }

    fn recently_changed(&mut self, limit: usize) -> Found {
        let mut files = self.disk().files.clone();
        files.sort_by_key(|file| std::cmp::Reverse(file.changed));
        files.truncate(limit);
        self.found(files)
    }

    fn look_up(&mut self, paths: &[String]) -> Vec<FoundFile> {
        let files = self.disk().files.clone();
        paths.iter().filter_map(|path| files.iter().find(|file| file.path == *path).cloned()).collect()
    }

    fn cover(&mut self, scope: Option<FileScope>) {
        self.disk().covered.push(scope);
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
    pub clipboard: Option<String>,
    pub clipboard_busy: bool,
    pub screenshots_folder: Option<PathBuf>,
    pub pictures: BTreeMap<PathBuf, Result<String, NoText>>,
    pub read: Vec<PathBuf>,
    held_picture: Option<PathBuf>,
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

    pub fn hold_picture(&self, picture: &Path) {
        self.state().held_picture = Some(picture.into());
    }

    pub fn release_pictures(&self) {
        self.state().held_picture = None;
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

    fn currency(&self) -> Option<String> {
        None
    }

    fn clipboard_text(&self) -> Result<Option<String>, ClipboardBusy> {
        if self.state().clipboard_busy { Err(ClipboardBusy) } else { Ok(self.state().clipboard.clone()) }
    }

    fn screenshots_folder(&self) -> Option<PathBuf> {
        self.state().screenshots_folder.clone()
    }

    fn text_in_picture(&self, picture: &Path) -> Result<String, NoText> {
        self.state().read.push(picture.into());
        while self.state().held_picture.as_deref() == Some(picture) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        self.state().pictures.get(picture).cloned().unwrap_or(Err(NoText::Unreadable))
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
    Harness::new(builtin_plugins(
        Box::new(FakeCatalog::with(START_MENU)),
        Box::new(NoFiles),
        desktop,
        offline(),
        deliver,
    ))
    .receiving_from(received)
}

pub fn offline() -> Arc<dyn Network> {
    Arc::new(ilao_plugin_host::Offline)
}

pub fn run(launcher: &mut Harness, query: &str) {
    launcher.hotkey();
    launcher.type_text(query);
    launcher.press(Key::Enter);
}

pub fn plugin_inbox() -> (Deliver, mpsc::Receiver<ilao_core::Input>) {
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

#[derive(Clone, Default)]
pub struct FakeNetwork(Arc<Mutex<NetworkState>>);

#[derive(Default)]
pub struct NetworkState {
    pub responses: Vec<(String, Result<HttpResponse, String>)>,
    pub sent: Vec<HttpRequest>,
    pub delay: std::time::Duration,
    held: Vec<String>,
    in_turn: Vec<(String, std::time::Duration, String)>,
}

impl FakeNetwork {
    pub fn answering(url: &str, status: u16, body: &str) -> Self {
        let network = Self::default();
        network.answer(url, status, body);
        network
    }

    pub fn answer(&self, url: &str, status: u16, body: &str) {
        let response = Ok(HttpResponse { status, body: body.into() });
        self.state().responses.retain(|(u, _)| u != url);
        self.state().responses.push((url.into(), response));
    }

    pub fn fail(&self, url: &str, problem: &str) {
        self.state().responses.retain(|(u, _)| u != url);
        self.state().responses.push((url.into(), Err(problem.into())));
    }

    pub fn answer_in_turn(&self, url: &str, answers: &[(u64, &str)]) {
        let after = |ms: &u64| std::time::Duration::from_millis(*ms);
        self.state().in_turn.extend(answers.iter().map(|(ms, body)| (url.into(), after(ms), body.to_string())));
    }

    pub fn hold(&self, url: &str) {
        self.state().held.push(url.into());
    }

    pub fn release(&self, url: &str) {
        self.state().held.retain(|u| u != url);
    }

    pub fn wait_for_request_to(&self, url: &str) {
        self.wait_while(|state| !state.sent.iter().any(|r| r.url == url));
    }

    fn wait_while(&self, waiting: impl Fn(&NetworkState) -> bool) {
        let started = std::time::Instant::now();
        while waiting(&self.state()) {
            assert!(started.elapsed() < std::time::Duration::from_secs(5), "the fake Network waited 5 seconds");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    pub fn state(&self) -> std::sync::MutexGuard<'_, NetworkState> {
        self.0.lock().unwrap()
    }

    pub fn sent_to(&self) -> Vec<String> {
        self.state().sent.iter().map(|r| r.url.clone()).collect()
    }

    pub fn shared(&self) -> Arc<dyn Network> {
        Arc::new(self.clone())
    }
}

impl Network for FakeNetwork {
    fn send(&self, request: &HttpRequest) -> Result<HttpResponse, String> {
        self.state().sent.push(request.clone());
        let in_turn = {
            let mut state = self.state();
            let at = state.in_turn.iter().position(|(url, ..)| *url == request.url);
            at.map(|at| state.in_turn.remove(at))
        };
        if let Some((_, after, body)) = in_turn {
            std::thread::sleep(after);
            return Ok(HttpResponse { status: 200, body });
        }
        let delay = self.state().delay;
        std::thread::sleep(delay);
        self.wait_while(|state| state.held.contains(&request.url));
        let state = self.state();
        let found = state.responses.iter().find(|(url, _)| *url == request.url);
        found.map(|(_, r)| r.clone()).unwrap_or_else(|| Err(format!("nothing at {}", request.url)))
    }
}

pub struct AppData(PathBuf);

impl AppData {
    pub fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ilao-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("plugins")).unwrap();
        Self(path)
    }

    pub fn add(&self, folder: &str, manifest: &str, source: &str) {
        let plugin = self.0.join("plugins").join(folder);
        fs::create_dir_all(&plugin).unwrap();
        fs::write(plugin.join("manifest.json"), manifest).unwrap();
        fs::write(plugin.join("index.js"), source).unwrap();
    }

    pub fn remove(&self, folder: &str) {
        fs::remove_dir_all(self.0.join("plugins").join(folder)).unwrap();
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn start(&self) -> (Harness, Vec<String>) {
        let (deliver, received) = plugin_inbox();
        let folders = Folders {
            plugins: Some(self.folder("plugins")),
            data: Some(self.folder("plugin-data")),
            cache: Some(self.folder("plugin-cache")),
        };
        let Loaded { plugins, installed, problems, .. } = load_plugins(
            Box::new(FakeCatalog::with(START_MENU)),
            Box::new(NoFiles),
            FakeDesktop::default().shared(),
            offline(),
            &folders,
            deliver,
        );
        let mut launcher = Harness::with_installed(plugins, installed).receiving_from(received);
        launcher.approve_installed();
        launcher.hotkey();
        (launcher, problems)
    }
}

impl Drop for AppData {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
