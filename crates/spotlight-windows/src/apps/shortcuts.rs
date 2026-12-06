use std::{collections::HashMap, path::Path};

use spotlight_plugin_host::App;
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath},
        UI::Shell::{IShellItem2, SHCreateItemFromParsingName},
    },
    core::HSTRING,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Place {
    AllApps,
    TaskbarPin,
    Desktop,
}

#[derive(Clone, Debug)]
pub(super) struct Found {
    pub place: Place,
    pub name: String,
    pub id: String,
    pub aumid: Option<String>,
    pub target: Option<String>,
    pub arguments: String,
}

pub(super) struct Merged {
    pub apps: Vec<App>,
    pub through_shortcut: HashMap<String, String>,
}

pub(super) fn merge(mut found: Vec<Found>) -> Merged {
    found.retain(|f| f.place == Place::AllApps || f.target.as_deref().is_some_and(|t| super::is_real_app(&f.name, t)));
    for f in &mut found {
        if let Some(id) = opened_through_explorer(f) {
            f.aumid = Some(id);
            f.target = None;
            f.arguments.clear();
        }
    }
    found.sort_by_key(|f| f.place);
    let mut kept: Vec<Found> = vec![];
    for f in found {
        if !kept.iter().any(|k| same_app(k, &f)) {
            kept.push(f);
        }
    }
    let mut merged = Merged { apps: vec![], through_shortcut: HashMap::new() };
    for f in kept {
        let id = match (f.place, f.aumid) {
            (Place::AllApps, _) | (_, None) => f.id,
            (_, Some(aumid)) => {
                let shortcut = f.id.strip_prefix(super::FILE).unwrap_or(&f.id);
                merged.through_shortcut.insert(aumid.to_lowercase(), shortcut.to_string());
                aumid
            }
        };
        merged.apps.push(App { id, name: f.name, path: f.target });
    }
    merged
}

pub(super) fn read_folder(folder: &Path, place: Place) -> Vec<Found> {
    let Ok(entries) = std::fs::read_dir(folder) else { return vec![] };
    entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let is_shortcut = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
            if !is_shortcut || !path.is_file() {
                return None;
            }
            read_shortcut(&path, place)
        })
        .collect()
}

fn read_shortcut(file: &Path, place: Place) -> Option<Found> {
    // SAFETY: plain COM call on a thread with COM initialised, with a valid string.
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(file.as_os_str()), None) }.ok()?;
    let aumid = read_string(&item, &PKEY_AppUserModel_ID).filter(|s| !s.is_empty());
    let (target, arguments) = link_target(&item);
    let target = target.filter(|t| Path::new(t).exists())?;
    Some(Found {
        place,
        name: file.file_stem()?.to_string_lossy().into_owned(),
        id: format!("{}{}", super::FILE, file.display()),
        aumid,
        target: Some(target),
        arguments,
    })
}

pub(super) fn link_target(item: &IShellItem2) -> (Option<String>, String) {
    let target = read_string(item, &PKEY_Link_TargetParsingPath).filter(|p| super::is_file_path(p));
    (target, read_string(item, &PKEY_Link_Arguments).unwrap_or_default())
}

fn read_string(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: plain COM call on a thread with COM initialised; the string is freed by `take_string`.
    unsafe { item.GetString(key).ok().and_then(|raw| super::take_string(raw)) }
}

fn opened_through_explorer(f: &Found) -> Option<String> {
    let target = f.target.as_deref()?.to_ascii_lowercase();
    if !target.ends_with(r"\explorer.exe") {
        return None;
    }
    let arguments = f.arguments.trim().trim_matches('"');
    let prefix = r"shell:AppsFolder\";
    let id = arguments.get(prefix.len()..).filter(|_| arguments[..prefix.len()].eq_ignore_ascii_case(prefix))?;
    Some(id.to_string())
}

fn same_app(a: &Found, b: &Found) -> bool {
    match (&a.aumid, &b.aumid) {
        (Some(x), Some(y)) if x.eq_ignore_ascii_case(y) => true,
        (Some(_), Some(_)) if a.place != Place::AllApps && b.place != Place::AllApps => false,
        _ => match (&a.target, &b.target) {
            (Some(x), Some(y)) => x.eq_ignore_ascii_case(y) && a.arguments == b.arguments,
            _ => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{CATALOG_READ, icon_png, listed_apps, with_com},
        *,
    };

    fn all_apps(name: &str, id: &str, target: Option<&str>) -> Found {
        Found {
            place: Place::AllApps,
            name: name.into(),
            id: id.into(),
            aumid: Some(id.into()),
            target: target.map(String::from),
            arguments: String::new(),
        }
    }

    fn shortcut(place: Place, file: &str, aumid: Option<&str>, target: &str, arguments: &str) -> Found {
        let name = file.rsplit('\\').next().unwrap().trim_end_matches(".lnk");
        Found {
            place,
            name: name.into(),
            id: format!("file:{file}"),
            aumid: aumid.map(String::from),
            target: Some(target.into()),
            arguments: arguments.into(),
        }
    }

    fn listed(apps: &[App]) -> Vec<(&str, &str)> {
        apps.iter().map(|a| (a.name.as_str(), a.id.as_str())).collect()
    }

    const PORTABLE: &str = r"C:\Users\Eli\Downloads\discord-phoenix\DiscordDevelopment.exe";

    #[test]
    fn a_program_only_pinned_to_the_taskbar_is_listed_by_its_shortcuts_name_and_aumid() {
        let pin = shortcut(
            Place::TaskbarPin,
            r"C:\Pins\Discord Development.lnk",
            Some("com.discord.libdiscord"),
            PORTABLE,
            "",
        );

        let apps = merge(vec![all_apps("Notepad", "notepad.app", None), pin]).apps;

        assert_eq!(listed(&apps), [("Notepad", "notepad.app"), ("Discord Development", "com.discord.libdiscord")]);
        assert_eq!(apps[1].path.as_deref(), Some(PORTABLE));
    }

    const DISCORD: &str = "com.squirrel.Discord.Discord";
    const UPDATE: &str = r"C:\Users\Eli\AppData\Local\Discord\Update.exe";

    #[test]
    fn a_program_in_all_apps_is_not_repeated_for_its_pin_or_desktop_shortcut() {
        let found = vec![
            shortcut(Place::Desktop, r"C:\Desktop\Discord (Desk).lnk", Some(DISCORD), UPDATE, ""),
            shortcut(Place::TaskbarPin, r"C:\Pins\Discord (Pin).lnk", Some("COM.SQUIRREL.DISCORD.DISCORD"), UPDATE, ""),
            all_apps("Discord", DISCORD, Some(UPDATE)),
        ];

        assert_eq!(listed(&merge(found).apps), [("Discord", DISCORD)]);
    }

    #[test]
    fn without_an_aumid_the_same_target_and_arguments_are_the_same_program() {
        let spotify = r"C:\Users\Eli\AppData\Roaming\Spotify\Spotify.exe";
        let riot = r"C:\Riot Games\Riot Client\RiotClientServices.exe";
        let found = vec![
            all_apps("Spotify", r"{F38BF404-1D43-42F2-9305-67DE0B28FC23}\Spotify.exe", Some(spotify)),
            shortcut(Place::Desktop, r"C:\Desktop\Spotify.lnk", None, &spotify.to_uppercase(), ""),
            shortcut(Place::Desktop, r"C:\Desktop\Riot Client.lnk", None, riot, ""),
            shortcut(Place::Desktop, r"C:\Desktop\VALORANT.lnk", None, riot, "--launch-product=valorant"),
        ];

        let apps = merge(found).apps;

        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Spotify", "Riot Client", "VALORANT"]);
    }

    #[test]
    fn a_taskbar_pin_wins_over_a_desktop_shortcut_to_the_same_program() {
        let found = vec![
            shortcut(Place::Desktop, r"C:\Desktop\Discord Dev.lnk", Some("com.discord.libdiscord"), PORTABLE, ""),
            shortcut(
                Place::TaskbarPin,
                r"C:\Pins\Discord Development.lnk",
                Some("com.discord.libdiscord"),
                PORTABLE,
                "",
            ),
        ];

        assert_eq!(listed(&merge(found).apps), [("Discord Development", "com.discord.libdiscord")]);
    }

    #[test]
    fn a_shortcut_that_opens_a_store_app_through_explorer_is_that_store_app() {
        let photos = "AdobeSystemsIncorporated.AdobePhotoshopExpress_mtcwf2zmmt10c!App";
        let found = vec![
            all_apps("Adobe Express", photos, None),
            shortcut(
                Place::Desktop,
                r"C:\Desktop\Adobe Express Photos.lnk",
                None,
                r"C:\Windows\explorer.exe",
                &format!(r"shell:AppsFolder\{photos}"),
            ),
        ];

        assert_eq!(listed(&merge(found).apps), [("Adobe Express", photos)]);
    }

    #[test]
    fn a_store_app_known_only_by_its_explorer_shortcut_has_no_program_path() {
        let found = vec![shortcut(
            Place::Desktop,
            r"C:\Desktop\Calculator.lnk",
            None,
            r"C:\Windows\explorer.exe",
            r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
        )];

        let apps = merge(found).apps;

        assert_eq!(listed(&apps), [("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")]);
        assert_eq!(apps[0].path, None);
    }

    #[test]
    fn shortcuts_to_uninstallers_documents_web_pages_or_nothing_are_left_out() {
        let mut no_target = shortcut(Place::TaskbarPin, r"C:\Pins\Gone.lnk", None, "", "");
        no_target.target = None;
        let found = vec![
            shortcut(Place::Desktop, r"C:\Desktop\Uninstall Foo.lnk", None, r"C:\Foo\uninstall.exe", ""),
            shortcut(Place::Desktop, r"C:\Desktop\Manual.lnk", None, r"C:\Foo\manual.pdf", ""),
            shortcut(Place::Desktop, r"C:\Desktop\Foo Website.lnk", None, "https://foo.example", ""),
            no_target,
            shortcut(Place::Desktop, r"C:\Desktop\Foo.lnk", None, r"C:\Foo\foo.exe", ""),
        ];

        assert_eq!(listed(&merge(found).apps), [("Foo", r"file:C:\Desktop\Foo.lnk")]);
    }

    fn write_shortcut(file: &Path, target: &str, arguments: &str, aumid: &str) {
        use windows::{
            Win32::{
                Storage::EnhancedStorage::PKEY_AppUserModel_ID,
                System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, StructuredStorage::PROPVARIANT},
                UI::Shell::{IShellLinkW, PropertiesSystem::IPropertyStore, ShellLink},
            },
            core::{HSTRING, Interface},
        };
        with_com(|| {
            // SAFETY: COM calls on a thread with COM initialised; every string outlives its call.
            unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.SetPath(&HSTRING::from(target))?;
                link.SetArguments(&HSTRING::from(arguments))?;
                let store: IPropertyStore = link.cast()?;
                store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(aumid))?;
                store.Commit()?;
                link.cast::<IPersistFile>()?.Save(&HSTRING::from(file.as_os_str()), true)
            }
        })
        .unwrap();
    }

    #[test]
    fn reads_the_shortcuts_at_the_top_of_a_folder_whose_program_exists() {
        let folder = std::env::temp_dir().join(format!("spotlight-shortcuts-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("Nested")).unwrap();
        let notepad = r"C:\Windows\System32\notepad.exe";
        write_shortcut(&folder.join("My Notepad.lnk"), notepad, "--fresh", "Spotlight.Test.Notepad");
        write_shortcut(&folder.join("Gone.lnk"), r"C:\Nowhere\gone.exe", "", "Spotlight.Test.Gone");
        write_shortcut(&folder.join("Nested").join("Deeper.lnk"), notepad, "", "Spotlight.Test.Deeper");
        std::fs::write(folder.join("notes.txt"), "not a shortcut").unwrap();

        let found = with_com(|| Ok(read_folder(&folder, Place::Desktop))).unwrap();
        let _ = std::fs::remove_dir_all(&folder);

        let [found] = found.as_slice() else { panic!("expected one shortcut, got {found:?}") };
        assert_eq!(found.place, Place::Desktop);
        assert_eq!(found.name, "My Notepad");
        assert_eq!(found.id, format!("file:{}", folder.join("My Notepad.lnk").display()));
        assert_eq!(found.aumid.as_deref(), Some("Spotlight.Test.Notepad"));
        assert!(found.target.as_deref().is_some_and(|t| t.eq_ignore_ascii_case(notepad)), "{:?}", found.target);
        assert_eq!(found.arguments, "--fresh");
    }

    #[test]
    fn a_pinned_apps_id_finds_its_shortcut_for_the_icon() {
        let folder = std::env::temp_dir().join(format!("spotlight-pinned-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        write_shortcut(&folder.join("Pinned Pad.lnk"), r"C:\Windows\System32\notepad.exe", "", "Spotlight.Test.Pinned");

        let _no_other_read = CATALOG_READ.lock().unwrap_or_else(|e| e.into_inner());
        let png = with_com(|| {
            let apps = listed_apps(read_folder(&folder, Place::TaskbarPin));
            let pinned = apps.iter().find(|a| a.name == "Pinned Pad").expect("the pin is listed");
            assert_eq!(pinned.id, "Spotlight.Test.Pinned");
            Ok(icon_png(&pinned.id, 32))
        })
        .unwrap();
        let _ = std::fs::remove_dir_all(&folder);

        assert_eq!(&png.expect("the pin has an icon")[..8], b"\x89PNG\r\n\x1a\n");
    }
}
