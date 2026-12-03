//! The app catalog: every App in the Start menu's All apps (`shell:AppsFolder`), the
//! same list Windows shows, desktop programs and Store apps alike.
//!
//! An App's id is its parsing name inside `shell:AppsFolder` (an AppUserModelID for
//! Store and most desktop apps, otherwise a path). `shell:AppsFolder\<id>` is enough
//! to launch it and to find its icon.

use std::{
    collections::HashMap,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use spotlight_plugin_host::{App, AppCatalog};
use windows::{
    Win32::{
        Foundation::SIZE,
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
            GetDIBits, HBITMAP,
        },
        Storage::EnhancedStorage::PKEY_Link_TargetParsingPath,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
        UI::{
            Shell::{
                BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, ILFree, IShellItem, IShellItem2,
                IShellItemImageFactory, KF_FLAG_DEFAULT, SEE_MASK_INVOKEIDLIST, SHCreateItemFromParsingName,
                SHELLEXECUTEINFOW, SHGetKnownFolderItem, SHOpenFolderAndSelectItems, SHParseDisplayName, SIGDN,
                SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY, ShellExecuteExW, ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, Interface, PCWSTR, PWSTR, w},
};

/// How old the list may get before it is read again in the background.
const STALE_AFTER: Duration = Duration::from_secs(15);

/// The real [`AppCatalog`]. Reading All apps takes a few hundred milliseconds, so the
/// list is read on a background thread and [`AppCatalog::apps`] answers at once with
/// the latest copy. Asking for a stale copy starts a new read, so newly installed
/// Apps appear without restarting the launcher.
#[derive(Clone)]
pub struct WindowsAppCatalog {
    state: Arc<CatalogState>,
}

struct CatalogState {
    apps: Mutex<Vec<App>>,
    read_at: Mutex<Option<Instant>>,
    reading: AtomicBool,
    on_read: OnRead,
}

/// Told the App list each time it has been read.
type OnRead = Box<dyn Fn(&[App]) + Send + Sync>;

impl WindowsAppCatalog {
    /// Starts reading All apps right away. `on_read` gets the list each time it has
    /// been read (on the reading thread), to warm up icons, say.
    pub fn new(on_read: impl Fn(&[App]) + Send + Sync + 'static) -> Self {
        let catalog = Self {
            state: Arc::new(CatalogState {
                apps: Mutex::new(vec![]),
                read_at: Mutex::new(None),
                reading: AtomicBool::new(false),
                on_read: Box::new(on_read),
            }),
        };
        catalog.read_in_background();
        catalog
    }

    fn read_in_background(&self) {
        if self.state.reading.swap(true, Ordering::AcqRel) {
            return; // already reading
        }
        let state = self.state.clone();
        std::thread::spawn(move || {
            match with_com(read_all_apps) {
                Ok(apps) => {
                    (state.on_read)(&apps);
                    *state.apps.lock().unwrap() = apps;
                }
                Err(e) => eprintln!("could not read All apps: {e}"), // ticket 08: logging
            }
            *state.read_at.lock().unwrap() = Some(Instant::now());
            state.reading.store(false, Ordering::Release);
        });
    }
}

impl AppCatalog for WindowsAppCatalog {
    fn apps(&self) -> Vec<App> {
        let stale = self.state.read_at.lock().unwrap().is_none_or(|t| t.elapsed() > STALE_AFTER);
        if stale {
            self.read_in_background();
        }
        self.state.apps.lock().unwrap().clone()
    }
}

/// Start an App by its id. Returns at once: the launch happens on its own thread,
/// since some Apps take a moment to accept it.
pub fn launch(id: String) {
    std::thread::spawn(move || {
        let target = shell_path(&id);
        let _ = with_com(|| {
            // SAFETY: plain Win32 call with valid strings; failure is in the return value.
            let result =
                unsafe { ShellExecuteW(None, w!("open"), &target, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
            if result.0 as usize <= 32 {
                eprintln!("could not launch {id}: ShellExecute returned {}", result.0 as usize); // ticket 08: logging
            }
            Ok(())
        });
    });
}

/// Start an App with administrator rights, the way the Start menu's "Run as
/// administrator" does. Windows asks the person first; saying no is not an error.
pub fn launch_as_administrator(id: String) {
    std::thread::spawn(move || {
        let target = shell_path(&id);
        let _ = with_com(|| {
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                // Run the App's own "runas" verb, as its right-click menu would.
                fMask: SEE_MASK_INVOKEIDLIST,
                lpVerb: w!("runas"),
                lpFile: PCWSTR(target.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            // SAFETY: `info` and the strings it points to outlive the call.
            if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
                eprintln!("could not run {id} as administrator: {e}"); // ticket 08: logging
            }
            Ok(())
        });
    });
}

/// Open a File Explorer window on the folder `path` is in, with `path` selected.
pub fn show_in_explorer(path: String) {
    std::thread::spawn(move || {
        let shown = with_com(|| {
            // SAFETY: `pidl` is allocated by SHParseDisplayName and freed exactly once.
            unsafe {
                let mut pidl = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(&path), None, &mut pidl, 0, None)?;
                let shown = SHOpenFolderAndSelectItems(pidl, None, 0);
                ILFree(Some(pidl));
                shown
            }
        });
        if let Err(e) = shown {
            eprintln!("could not show {path} in Explorer: {e}"); // ticket 08: logging
        }
    });
}

/// Loads App icons as PNG, one at a time on its own COM thread, and keeps them.
/// The most recently asked-for icon comes first (it's the one on screen); when none
/// is waiting, icons handed to [`IconLoader::warm`] are loaded ahead of time. Cheap
/// to clone; every clone shares the same thread and cache.
#[derive(Clone)]
pub struct IconLoader {
    shared: Arc<IconShared>,
}

/// An icon's PNG bytes, or `None` if the App has none. Shared, not copied.
pub type IconPng = Option<Arc<Vec<u8>>>;

/// Called with the icon once it is loaded.
pub type IconReply = Box<dyn FnOnce(IconPng) + Send>;

struct IconShared {
    queue: Mutex<IconQueue>,
    /// Wakes the loader thread when the queue gets work.
    work: Condvar,
    cache: Mutex<HashMap<String, IconPng>>,
}

#[derive(Default)]
struct IconQueue {
    /// Asked for by the page, served newest first.
    wanted: Vec<(String, IconReply)>,
    /// To load ahead of time when nothing is wanted.
    warm: Vec<String>,
}

impl IconLoader {
    /// Icons are drawn at `size` pixels square.
    pub fn new(size: i32) -> Self {
        let shared = Arc::new(IconShared {
            queue: Mutex::new(IconQueue::default()),
            work: Condvar::new(),
            cache: Mutex::new(HashMap::new()),
        });
        let worker = shared.clone();
        std::thread::spawn(move || {
            let _ = with_com(|| -> windows::core::Result<()> {
                loop {
                    let (id, reply) = worker.next_job();
                    let cached = worker.cache.lock().unwrap().get(&id).cloned();
                    let png = cached.unwrap_or_else(|| {
                        let png = icon_png(&id, size).map(Arc::new);
                        worker.cache.lock().unwrap().insert(id, png.clone());
                        png
                    });
                    if let Some(reply) = reply {
                        reply(png);
                    }
                }
            });
        });
        Self { shared }
    }

    /// Answers at once from the cache, otherwise once the icon is loaded.
    pub fn load(&self, id: String, reply: IconReply) {
        if let Some(png) = self.shared.cache.lock().unwrap().get(&id).cloned() {
            return reply(png);
        }
        self.shared.queue.lock().unwrap().wanted.push((id, reply));
        self.shared.work.notify_one();
    }

    /// Load these icons ahead of time, whenever nothing else is waiting.
    pub fn warm(&self, ids: impl IntoIterator<Item = String>) {
        let cache = self.shared.cache.lock().unwrap();
        let fresh: Vec<String> = ids.into_iter().filter(|id| !cache.contains_key(id)).collect();
        drop(cache);
        self.shared.queue.lock().unwrap().warm.extend(fresh);
        self.shared.work.notify_one();
    }
}

impl IconShared {
    /// Waits for the next icon to load: the newest wanted one, else one to warm.
    fn next_job(&self) -> (String, Option<IconReply>) {
        let mut queue = self.queue.lock().unwrap();
        loop {
            if let Some((id, reply)) = queue.wanted.pop() {
                return (id, Some(reply));
            }
            if let Some(id) = queue.warm.pop() {
                return (id, None);
            }
            // Rust lesson: `wait` gives up the lock while asleep and takes it back on
            // waking, so `load` and `warm` can add work meanwhile.
            queue = self.work.wait(queue).unwrap();
        }
    }
}

/// Where an App lives in the shell namespace: enough to launch it or find its icon.
fn shell_path(id: &str) -> HSTRING {
    HSTRING::from(format!("shell:AppsFolder\\{id}"))
}

/// Run `f` with COM initialised on this thread (single-threaded apartment, which
/// shell extensions expect).
fn with_com<T>(f: impl FnOnce() -> windows::core::Result<T>) -> windows::core::Result<T> {
    // SAFETY: balanced with CoUninitialize below, on the same thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let result = f();
    unsafe { CoUninitialize() };
    result
}

/// Every App in All apps, minus uninstallers and help or web shortcuts.
fn read_all_apps() -> windows::core::Result<Vec<App>> {
    // SAFETY: COM calls on a thread with COM initialised; every returned string is
    // freed by `take_string`.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut apps = vec![];
        loop {
            let mut item = [None];
            let mut fetched = 0;
            items.Next(&mut item, Some(&mut fetched))?;
            let Some(item) = item[0].take().filter(|_| fetched == 1) else { break };
            let (Ok(name), Ok(id)) =
                (display_name(&item, SIGDN_NORMALDISPLAY), display_name(&item, SIGDN_PARENTRELATIVEPARSING))
            else {
                continue;
            };
            if is_real_app(&name, &id) {
                apps.push(App { path: program_path(&item), id, name });
            }
        }
        Ok(apps)
    }
}

/// The program a desktop App's Start menu shortcut starts. Store apps have none, and
/// shortcuts to things that aren't files (a Control Panel page) don't count.
unsafe fn program_path(item: &IShellItem) -> Option<String> {
    unsafe {
        let item: IShellItem2 = item.cast().ok()?;
        take_string(item.GetString(&PKEY_Link_TargetParsingPath).ok()?).filter(|p| is_file_path(p))
    }
}

/// `C:\...` or `\\server\share\...`.
fn is_file_path(path: &str) -> bool {
    let b = path.as_bytes();
    let on_a_drive = b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\";
    on_a_drive || path.starts_with(r"\\")
}

unsafe fn display_name(item: &IShellItem, kind: SIGDN) -> windows::core::Result<String> {
    unsafe {
        take_string(item.GetDisplayName(kind)?)
            .ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))
    }
}

/// A string Windows allocated for us, as a Rust string. Frees Windows' copy.
unsafe fn take_string(raw: PWSTR) -> Option<String> {
    unsafe {
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        text
    }
}

/// All apps also lists uninstallers, help files and web links that installers drop
/// in the Start menu. Those aren't Apps a person wants to launch.
fn is_real_app(name: &str, id: &str) -> bool {
    const NOT_APPS: [&str; 10] = [".chm", ".hlp", ".url", ".htm", ".html", ".txt", ".pdf", ".rtf", ".md", ".log"];
    let id = id.to_lowercase();
    let file_name = id.rsplit(['\\', '/']).next().unwrap_or(&id);
    let uninstaller = name.to_lowercase().contains("uninstall") || file_name.starts_with("unins");
    let document = NOT_APPS.iter().any(|ext| id.ends_with(ext));
    let web_link = id.starts_with("http://") || id.starts_with("https://");
    !(uninstaller || document || web_link)
}

/// The App's icon as a `size`×`size` PNG with transparency.
fn icon_png(id: &str, size: i32) -> Option<Vec<u8>> {
    // SAFETY: COM and GDI calls on a COM thread; the bitmap and DC are released.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&shell_path(id), None).ok()?;
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let bitmap = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY).ok()?;
        let pixels = bgra_pixels(bitmap, size);
        let _ = DeleteObject(bitmap.into());
        encode_png(&pixels?, size as u32)
    }
}

/// Top-down rows of premultiplied BGRA, as the image factory hands them out.
unsafe fn bgra_pixels(bitmap: HBITMAP, size: i32) -> Option<Vec<u8>> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // negative: top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (size * size * 4) as usize];
        let rows = GetDIBits(dc, bitmap, 0, size as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (rows == size).then_some(pixels)
    }
}

/// Premultiplied BGRA to a PNG (straight RGBA).
fn encode_png(bgra: &[u8], size: u32) -> Option<Vec<u8>> {
    let rgba: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[b, g, r, a]| {
            let (b, g, r, a) = (b as u32, g as u32, r as u32, a as u32);
            // Undo premultiplication; fully transparent pixels stay black.
            let un = |c: u32| (c * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
            [un(r), un(g), un(b), a as u8]
        })
        .collect();
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings' AppUserModelID is the same on every Windows 10/11 install and in
    /// every language, unlike its display name.
    const SETTINGS: &str = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

    #[test]
    fn lists_the_real_start_menu() {
        let apps = with_com(read_all_apps).unwrap();

        assert!(apps.len() > 10, "only {} apps", apps.len());
        assert!(apps.iter().any(|a| a.id.eq_ignore_ascii_case(SETTINGS)), "Settings is missing");
        assert!(apps.iter().all(|a| !a.name.to_lowercase().contains("uninstall")), "an uninstaller is listed");
        assert!(apps.iter().all(|a| !a.name.is_empty() && !a.id.is_empty()));
    }

    #[test]
    fn desktop_apps_say_where_their_program_is_and_store_apps_do_not() {
        let apps = with_com(read_all_apps).unwrap();

        let settings = apps.iter().find(|a| a.id.eq_ignore_ascii_case(SETTINGS)).expect("Settings is listed");
        assert_eq!(settings.path, None);
        let with_path: Vec<&String> = apps.iter().filter_map(|a| a.path.as_ref()).collect();
        assert!(!with_path.is_empty(), "no App has a program path");
        assert!(with_path.iter().all(|p| is_file_path(p)));
        assert!(with_path.iter().any(|p| std::path::Path::new(p).exists()));
    }

    #[test]
    fn a_program_path_is_a_file_on_a_drive_or_a_share() {
        assert!(is_file_path(r"C:\Program Files\Discord\Discord.exe"));
        assert!(is_file_path(r"\\server\tools\tool.exe"));
        assert!(!is_file_path("::{26EE0668-A00A-44D7-9371-BEB064C98683}"));
        assert!(!is_file_path("shell:AppsFolder"));
    }

    #[test]
    fn leaves_out_uninstallers_help_files_and_web_links() {
        assert!(is_real_app("Visual Studio Code", "Microsoft.VisualStudioCode"));
        assert!(!is_real_app("Uninstall Foo", r"{6D809377-6AF0-444B-8957-A3773F02200E}\Foo\uninstall.exe"));
        assert!(!is_real_app("Foo", r"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\Foo\unins000.exe"));
        assert!(!is_real_app("Foo Help", r"C:\Program Files\Foo\foo.chm"));
        assert!(!is_real_app("Foo Website", "https://foo.example"));
        assert!(is_real_app("Unison", r"{6D809377-6AF0-444B-8957-A3773F02200E}\Unins Tools\unison.exe"));
    }

    #[test]
    fn loads_an_apps_icon_as_png() {
        let png = with_com(|| Ok(icon_png(SETTINGS, 64))).unwrap().expect("Settings has an icon");

        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(std::io::Cursor::new(&png));
        let info = decoder.read_info().unwrap().info().clone();
        assert_eq!((info.width, info.height), (64, 64));
    }

    #[test]
    fn the_catalog_answers_at_once_and_fills_in_the_background() {
        let catalog = WindowsAppCatalog::new(|_| {});
        let started = Instant::now();
        while catalog.apps().is_empty() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }

        assert!(catalog.apps().iter().any(|a| a.id.eq_ignore_ascii_case(SETTINGS)));
    }

    #[test]
    fn the_icon_loader_answers_with_a_png() {
        let icons = IconLoader::new(48);
        let (tx, rx) = std::sync::mpsc::channel();

        icons.load(SETTINGS.into(), Box::new(move |png| tx.send(png).unwrap()));

        let png = rx.recv_timeout(Duration::from_secs(10)).unwrap().expect("Settings has an icon");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
