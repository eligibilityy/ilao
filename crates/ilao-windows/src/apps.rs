use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Condvar, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use ilao_plugin_host::{App, AppCatalog};
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, SIZE},
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject,
            GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
        UI::{
            Shell::{
                BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Desktop, FOLDERID_PublicDesktop, FOLDERID_RoamingAppData,
                IEnumShellItems, ILFree, IShellItem, IShellItem2, IShellItemImageFactory, KF_FLAG_DEFAULT,
                SEE_MASK_INVOKEIDLIST, SHCreateItemFromParsingName, SHELLEXECUTEINFOW, SHGetKnownFolderItem,
                SHGetKnownFolderPath, SHOpenFolderAndSelectItems, SHParseDisplayName, SIGDN, SIGDN_NORMALDISPLAY,
                SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY, SIIGBF_THUMBNAILONLY, ShellExecuteExW, ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HRESULT, HSTRING, Interface, PCWSTR, PWSTR, w},
};

mod shortcuts;

use shortcuts::{Found, Place};

const STALE_AFTER: Duration = Duration::from_secs(15);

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

type OnRead = Box<dyn Fn(&[App]) + Send + Sync>;

impl WindowsAppCatalog {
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
            return;
        }
        let state = self.state.clone();
        std::thread::spawn(move || {
            match with_com(read_all_apps) {
                Ok(apps) => {
                    (state.on_read)(&apps);
                    *state.apps.lock().unwrap() = apps;
                }
                Err(e) => log::warn!("could not read All apps: {e}"),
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

pub fn launch(id: String, failed: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let target = shell_path(&id);
        let _ = with_com(|| {
            // SAFETY: plain Win32 call with valid strings; failure is in the return value.
            let result =
                unsafe { ShellExecuteW(None, w!("open"), &target, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
            if result.0 as usize <= 32 {
                log::warn!("could not launch {id}: ShellExecute returned {}", result.0 as usize);
                failed();
            }
            Ok(())
        });
    });
}

pub fn open(target: String, failed: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let file = HSTRING::from(&target);
        let _ = with_com(|| {
            // SAFETY: plain Win32 call with valid strings; failure is in the return value.
            let result =
                unsafe { ShellExecuteW(None, w!("open"), &file, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
            if result.0 as usize <= 32 {
                log::warn!("could not open {target}: ShellExecute returned {}", result.0 as usize);
                failed();
            }
            Ok(())
        });
    });
}

pub fn launch_as_administrator(id: String, failed: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let target = shell_path(&id);
        let _ = with_com(|| {
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_INVOKEIDLIST,
                lpVerb: w!("runas"),
                lpFile: PCWSTR(target.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            // SAFETY: `info` and the strings it points to outlive the call.
            if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
                log::warn!("could not run {id} as administrator: {e}");
                fail_unless_cancelled(&e, failed);
            }
            Ok(())
        });
    });
}

pub fn show_in_explorer(path: String, failed: impl FnOnce() + Send + 'static) {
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
            log::warn!("could not show {path} in Explorer: {e}");
            failed();
        }
    });
}

#[derive(Clone)]
pub struct IconLoader {
    shared: Arc<IconShared>,
}

pub type IconPng = Option<Arc<Vec<u8>>>;

pub type IconReply = Box<dyn FnOnce(IconPng) + Send>;

struct IconShared {
    queue: Mutex<IconQueue>,
    work: Condvar,
    cache: Mutex<HashMap<String, IconPng>>,
}

#[derive(Default)]
struct IconQueue {
    wanted: Vec<(String, IconReply)>,
    warm: Vec<String>,
}

impl IconLoader {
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
                    let key = cache_key(&id);
                    let cached = worker.cache.lock().unwrap().get(&key).cloned();
                    let png = cached.unwrap_or_else(|| {
                        let png = icon_png(&id, size).map(Arc::new);
                        worker.cache.lock().unwrap().insert(key, png.clone());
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

    pub fn load(&self, id: String, reply: IconReply) {
        if let Some(png) = self.shared.cache.lock().unwrap().get(&cache_key(&id)).cloned() {
            return reply(png);
        }
        self.shared.queue.lock().unwrap().wanted.push((id, reply));
        self.shared.work.notify_one();
    }

    pub fn warm(&self, ids: impl IntoIterator<Item = String>) {
        let cache = self.shared.cache.lock().unwrap();
        let fresh: Vec<String> = ids.into_iter().filter(|id| !cache.contains_key(id)).collect();
        drop(cache);
        self.shared.queue.lock().unwrap().warm.extend(fresh);
        self.shared.work.notify_one();
    }
}

impl IconShared {
    fn next_job(&self) -> (String, Option<IconReply>) {
        let mut queue = self.queue.lock().unwrap();
        loop {
            if let Some((id, reply)) = queue.wanted.pop() {
                return (id, Some(reply));
            }
            if let Some(id) = queue.warm.pop() {
                return (id, None);
            }
            queue = self.work.wait(queue).unwrap();
        }
    }
}

const FILE: &str = "file:";
const THUMBNAIL: &str = "thumb:";
const THUMBNAIL_PIXELS: i32 = 256;

static THROUGH_SHORTCUT: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

fn shell_path(id: &str) -> HSTRING {
    if let Some(path) = id.strip_prefix(FILE).or_else(|| id.strip_prefix(THUMBNAIL)) {
        return HSTRING::from(path);
    }
    match THROUGH_SHORTCUT.lock().unwrap().get(&id.to_lowercase()) {
        Some(shortcut) => HSTRING::from(shortcut),
        None => HSTRING::from(format!("shell:AppsFolder\\{id}")),
    }
}

fn cache_key(id: &str) -> String {
    let Some(path) = id.strip_prefix(FILE) else { return id.to_string() };
    if std::path::Path::new(path).is_dir() {
        return id.to_string();
    }
    let name = path.rsplit('\\').next().unwrap_or(path);
    match name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase()) {
        Some(extension) if !OWN_ICON.contains(&extension.as_str()) => format!("{FILE}*.{extension}"),
        _ => id.to_string(),
    }
}

const OWN_ICON: &[&str] = &["exe", "lnk", "ico", "url", "appref-ms", "cpl", "msc", "scr"];

pub(crate) fn fail_unless_cancelled(error: &windows::core::Error, failed: impl FnOnce()) {
    if error.code() != ERROR_CANCELLED.to_hresult() {
        failed();
    }
}

pub(crate) fn with_com<T>(f: impl FnOnce() -> windows::core::Result<T>) -> windows::core::Result<T> {
    // SAFETY: balanced with CoUninitialize below, on the same thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let result = f();
    unsafe { CoUninitialize() };
    result
}

#[cfg(test)]
static CATALOG_READ: Mutex<()> = Mutex::new(());

fn read_all_apps() -> windows::core::Result<Vec<App>> {
    #[cfg(test)]
    let _reading = CATALOG_READ.lock().unwrap_or_else(|e| e.into_inner());
    let mut found = read_start_menu()?;
    for (folder, place) in shortcut_folders() {
        found.extend(shortcuts::read_folder(&folder, place));
    }
    Ok(listed_apps(found))
}

fn listed_apps(found: Vec<Found>) -> Vec<App> {
    let merged = shortcuts::merge(found);
    *THROUGH_SHORTCUT.lock().unwrap() = merged.through_shortcut;
    merged.apps
}

fn shortcut_folders() -> Vec<(PathBuf, Place)> {
    let known = |id| {
        // SAFETY: the returned string is freed by `take_string`.
        unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().and_then(|raw| take_string(raw)) }
            .map(PathBuf::from)
    };
    let mut folders = vec![];
    if let Some(roaming) = known(&FOLDERID_RoamingAppData) {
        folders
            .push((roaming.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"), Place::TaskbarPin));
    }
    for desktop in [&FOLDERID_Desktop, &FOLDERID_PublicDesktop] {
        folders.extend(known(desktop).map(|folder| (folder, Place::Desktop)));
    }
    folders
}

fn read_start_menu() -> windows::core::Result<Vec<Found>> {
    // SAFETY: COM calls on a thread with COM initialised; every returned string is
    // freed by `take_string`.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut found = vec![];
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
                let (target, arguments) =
                    item.cast::<IShellItem2>().map(|item| shortcuts::link_target(&item)).unwrap_or_default();
                found.push(Found { place: Place::AllApps, aumid: Some(id.clone()), name, id, target, arguments });
            }
        }
        Ok(found)
    }
}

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

pub(crate) unsafe fn take_string(raw: PWSTR) -> Option<String> {
    unsafe {
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        text
    }
}

fn is_real_app(name: &str, id: &str) -> bool {
    const NOT_APPS: [&str; 10] = [".chm", ".hlp", ".url", ".htm", ".html", ".txt", ".pdf", ".rtf", ".md", ".log"];
    let id = id.to_lowercase();
    let file_name = id.rsplit(['\\', '/']).next().unwrap_or(&id);
    let uninstaller = name.to_lowercase().contains("uninstall") || file_name.starts_with("unins");
    let document = NOT_APPS.iter().any(|ext| id.ends_with(ext));
    let web_link = id.starts_with("http://") || id.starts_with("https://");
    !(uninstaller || document || web_link)
}

const NOT_READY_YET: HRESULT = HRESULT(0x8000_000A_u32 as i32);
const ICON_TRIES: u32 = 20;
const ICON_WAIT: Duration = Duration::from_millis(25);

fn icon_png(id: &str, size: i32) -> Option<Vec<u8>> {
    let (size, flags) = match id.starts_with(THUMBNAIL) {
        true => (THUMBNAIL_PIXELS, SIIGBF_THUMBNAILONLY),
        false => (size, SIIGBF_ICONONLY),
    };
    // SAFETY: COM and GDI calls on a COM thread; the bitmap and DC are released.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&shell_path(id), None).ok()?;
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let mut bitmap = factory.GetImage(SIZE { cx: size, cy: size }, flags);
        for _ in 0..ICON_TRIES {
            if !bitmap.as_ref().is_err_and(|e| e.code() == NOT_READY_YET) {
                break;
            }
            std::thread::sleep(ICON_WAIT);
            bitmap = factory.GetImage(SIZE { cx: size, cy: size }, flags);
        }
        let bitmap = bitmap.ok()?;
        let pixels = bgra_pixels(bitmap);
        let _ = DeleteObject(bitmap.into());
        let (width, height, pixels) = pixels?;
        encode_png(&pixels, width, height)
    }
}

unsafe fn bgra_pixels(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut shape = BITMAP::default();
        let read = GetObjectW(HGDIOBJ(bitmap.0), size_of::<BITMAP>() as i32, Some((&raw mut shape).cast()));
        let (width, height) = (shape.bmWidth, shape.bmHeight.abs());
        if read == 0 || width <= 0 || height <= 0 {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let rows = GetDIBits(dc, bitmap, 0, height as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        (rows == height).then_some((width as u32, height as u32, pixels))
    }
}

fn encode_png(bgra: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let rgba: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[b, g, r, a]| {
            let (b, g, r, a) = (b as u32, g as u32, r as u32, a as u32);
            let un = |c: u32| (c * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
            [un(r), un(g), un(b), a as u8]
        })
        .collect();
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn loads_a_files_icon_as_png() {
        let id = format!("file:{}\\Cargo.toml", env!("CARGO_MANIFEST_DIR"));

        let png = with_com(|| Ok(icon_png(&id, 32))).unwrap().expect("a file has an icon");

        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn loads_an_images_thumbnail_in_its_own_shape() {
        let id = r"thumb:C:\Windows\Web\Wallpaper\Windows\img0.jpg";

        let png = with_com(|| Ok(icon_png(id, 32))).unwrap().expect("a wallpaper has a thumbnail");

        let decoder = png::Decoder::new(std::io::Cursor::new(&png));
        let info = decoder.read_info().unwrap().info().clone();
        assert_eq!(info.width, THUMBNAIL_PIXELS as u32);
        assert!(info.height < info.width, "a wide wallpaper stays wide: {}x{}", info.width, info.height);
    }

    #[test]
    fn a_programs_icon_loads_from_its_path_and_a_missing_program_has_none() {
        let icon = |id: &str| with_com(|| Ok(icon_png(id, 32))).unwrap();
        let png = icon(r"file:C:\Windows\System32\notepad.exe").expect("an icon");

        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(icon(r"file:C:\Apps\long-gone.exe"), None);
    }

    #[test]
    fn files_share_their_extensions_icon_but_programs_have_their_own() {
        assert_eq!(cache_key(r"file:C:\a\report.DOCX"), cache_key(r"file:D:\b\notes.docx"));
        assert_ne!(cache_key(r"file:C:\a\setup.exe"), cache_key(r"file:C:\b\setup.exe"));
        assert_ne!(cache_key(r"file:C:\Users\Eli"), cache_key(r"file:C:\Users\Ana"));
        let folder = std::env::temp_dir().join(format!("ilao-icon-{}.v2", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let id = format!("file:{}", folder.display());
        let key = cache_key(&id);
        let _ = std::fs::remove_dir(&folder);
        assert_eq!(key, id);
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
