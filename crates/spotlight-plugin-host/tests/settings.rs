mod common;

use common::{FakeCatalog, START_MENU, launcher, launcher_with_builtins, plugin_inbox, run, wait_until};
use spotlight_core::{
    Accessory, Appearance, Effect, Icon, Key, Layout, MetadataEntry, Shortcut, StartAtLogin, Symbol, View,
    protocol::{FieldKind, FieldValue, Manifest, SettingValue},
    testing::Harness,
    theme,
};
use spotlight_plugin_host::{rust_plugins, typescript::TypeScriptPlugin};

const GREETER_MANIFEST: &str = include_str!("plugins/greeter/manifest.json");
const GREETER: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/greeter.js"));

fn open_settings(launcher: &mut Harness) {
    run(launcher, "Open Settings");
}

fn view_title(launcher: &Harness) -> String {
    match launcher.screen().view {
        View::Command(view) => view.title,
        View::RootSearch(_) => "Root Search".into(),
    }
}

fn is_on(launcher: &Harness, title: &str) -> bool {
    accessories_of(launcher, title).contains(&Accessory::State { on: true })
}

fn is_current(launcher: &Harness, title: &str) -> bool {
    accessories_of(launcher, title).contains(&Accessory::Tag { text: "Current".into(), color: None })
}

fn choose(launcher: &mut Harness, title: &str) {
    launcher.type_over(title);
    let at = launcher.titles().iter().position(|t| t == title);
    let at = at.unwrap_or_else(|| panic!("no {title} in {:?}", launcher.titles()));
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
}

fn submit(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
}

fn field_error(launcher: &Harness, field: &str) -> Option<String> {
    let form = launcher.screen().list().form.clone().expect("a Form");
    form.fields.into_iter().find(|f| f.id == field).expect("the field").error
}

fn registered(launcher: &Harness) -> Vec<String> {
    let effects = launcher.effects().iter();
    effects
        .filter_map(|e| if let Effect::RegisterHotkey { hotkey } = e { Some(hotkey.clone()) } else { None })
        .collect()
}

fn notified(launcher: &Harness) -> String {
    let notes = launcher.effects().iter().filter_map(|e| match e {
        Effect::Notify { title, message } => Some(format!("{title}: {message}")),
        _ => None,
    });
    notes.collect::<Vec<_>>().join("\n")
}

fn back_to_root_search(launcher: &mut Harness) {
    while matches!(launcher.screen().view, View::Command(_)) {
        launcher.press(Key::Escape);
    }
}

fn searched(launcher: &mut Harness, query: &str) -> Vec<String> {
    back_to_root_search(launcher);
    launcher.type_over(query);
    launcher.titles()
}

#[test]
fn the_tray_menus_settings_item_opens_settings() {
    let mut launcher = launcher();

    launcher.open_settings_from_tray();

    assert!(launcher.screen().visible);
    assert!(launcher.effects().contains(&Effect::Show));
    assert_eq!(view_title(&launcher), "Settings");
}

#[test]
fn disabling_a_command_in_settings_removes_it_from_root_search() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    choose(&mut launcher, "Spotlight");
    assert_eq!(view_title(&launcher), "Spotlight");

    choose(&mut launcher, "Quit Spotlight");

    assert!(!is_on(&launcher, "Quit Spotlight"));
    assert!(launcher.saved_settings().unwrap().disabled.contains("spotlight/quit"));
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());
}

#[test]
fn disabling_a_plugin_removes_its_results_from_root_search() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    launcher.type_over("Calculator");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert!(!is_on(&launcher, "Calculator"));
    assert_eq!(searched(&mut launcher, "2+2"), Vec::<String>::new());
}

#[test]
fn hand_edits_to_the_settings_file_apply_while_the_launcher_runs() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.settings_file(r#"{ "disabled": ["spotlight/quit"] }"#);
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());

    launcher.settings_file("{}");
    assert_eq!(searched(&mut launcher, "quit"), ["Quit Spotlight"]);
}

#[test]
fn a_settings_file_with_a_mistake_is_told_and_the_settings_are_kept() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.settings_file(r#"{ "disabled": ["spotlight/quit"] }"#);

    launcher.settings_file(r#"{ "disabled": ["spotlight/quit"], }"#);

    assert!(notified(&launcher).contains("settings file has a mistake"), "{}", notified(&launcher));
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());
}

#[test]
fn overriding_a_keyword_routes_the_new_keyword_to_its_command() {
    let mut launcher = launcher_with_builtins();
    launcher.settings_file(r#"{ "keywords": { "clipboard-history/clipboard-history": "cb" } }"#);
    launcher.hotkey();

    launcher.type_text("cb ");
    assert_eq!(view_title(&launcher), "Clipboard History");

    back_to_root_search(&mut launcher);
    launcher.type_over("clip ");
    assert_eq!(view_title(&launcher), "Root Search", "clip is no longer its Keyword");
}

#[test]
fn a_keyword_set_in_settings_is_saved_and_one_in_use_is_refused() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    choose(&mut launcher, "Clipboard History");
    let rows = launcher.screen().list().results.clone();
    let command = rows.iter().position(|r| r.accessories.contains(&keys(&["clip"]))).expect("the Command's row");
    for _ in 0..command {
        launcher.press(Key::Down);
    }

    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("Change Keyword");
    launcher.press(Key::Enter);
    assert_eq!(view_title(&launcher), "Keyword for Clipboard History");
    launcher.fill("keyword", FieldValue::text("f"));
    submit(&mut launcher);
    assert_eq!(field_error(&launcher, "keyword").as_deref(), Some("Already the Keyword for Search Files"));

    launcher.fill("keyword", FieldValue::text("cb"));
    submit(&mut launcher);

    assert_eq!(view_title(&launcher), "Clipboard History");
    let saved = launcher.saved_settings().unwrap();
    assert_eq!(saved.keywords.get("clipboard-history/clipboard-history").map(String::as_str), Some("cb"));
}

fn hotkey_form(launcher: &mut Harness) {
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");
    open_settings(launcher);
    choose(launcher, "Hotkey");
    assert_eq!(view_title(launcher), "Change Hotkey");
}

#[test]
fn changing_the_hotkey_registers_it_and_saves_it_once_windows_gives_it() {
    let mut launcher = launcher();
    hotkey_form(&mut launcher);
    assert_eq!(registered(&launcher), ["Alt+Space"], "at startup");

    launcher.fill("hotkey", FieldValue::text("shift+ctrl+k"));
    submit(&mut launcher);
    assert_eq!(registered(&launcher), ["Alt+Space", "Ctrl+Shift+K"]);
    assert_eq!(launcher.saved_settings(), None, "not until Windows gives it");

    launcher.hotkey_registered("Ctrl+Shift+K");

    assert_eq!(launcher.saved_settings().unwrap().hotkey.as_deref(), Some("Ctrl+Shift+K"));
    assert_eq!(view_title(&launcher), "Settings");
    assert_eq!(accessories_of(&launcher, "Hotkey"), [keys(&["Ctrl", "Shift", "K"])]);
}

#[test]
fn a_hotkey_another_app_uses_is_rejected_with_a_message() {
    let mut launcher = launcher();
    hotkey_form(&mut launcher);
    launcher.fill("hotkey", FieldValue::text("Ctrl+Space"));
    submit(&mut launcher);

    launcher.hotkey_unavailable("Ctrl+Space");

    let toast = launcher.screen().toast.expect("a message");
    assert_eq!(toast.title, "Ctrl+Space is taken");
    assert_eq!(toast.message, "Another app uses it, so Spotlight keeps Alt+Space.");
    assert_eq!(launcher.saved_settings(), None);
    assert_eq!(accessories_of(&launcher, "Hotkey"), [keys(&["Alt", "Space"])]);
}

#[test]
fn a_hotkey_that_isnt_one_is_shown_on_the_form() {
    let mut launcher = launcher();
    hotkey_form(&mut launcher);

    launcher.fill("hotkey", FieldValue::text("Ctrl+Spice"));
    submit(&mut launcher);

    assert!(field_error(&launcher, "hotkey").is_some_and(|e| e.contains("isn't a hotkey")));
    assert_eq!(registered(&launcher), ["Alt+Space"]);
}

#[test]
fn the_hotkey_is_recorded_rather_than_typed() {
    let mut launcher = launcher();
    hotkey_form(&mut launcher);

    let form = launcher.screen().list().form.clone().expect("a Form");
    assert_eq!(form.fields[0].kind, FieldKind::Hotkey);
}

#[test]
fn a_hotkey_needs_ctrl_alt_or_win_so_typing_still_works() {
    for (chord, error) in [
        ("K", "needs Ctrl, Alt or Win"),
        ("Shift+K", "needs Ctrl, Alt or Win"),
        ("Enter", "needs Ctrl, Alt or Win"),
        ("Escape", "needs Ctrl, Alt or Win"),
        ("Tab", "needs Ctrl, Alt or Win"),
        ("Win+L", "Windows keeps Win+L for itself"),
        ("Ctrl+Alt+Delete", "Windows keeps Ctrl+Alt+Delete for itself"),
    ] {
        let mut launcher = launcher();
        hotkey_form(&mut launcher);

        launcher.fill("hotkey", FieldValue::text(chord));
        submit(&mut launcher);

        let shown = field_error(&launcher, "hotkey").unwrap_or_default();
        assert!(shown.contains(error), "{chord}: {shown}");
        assert_eq!(registered(&launcher), ["Alt+Space"], "{chord}");
    }
}

#[test]
fn a_function_key_past_f12_is_a_hotkey_on_its_own() {
    let mut launcher = launcher();
    hotkey_form(&mut launcher);

    launcher.fill("hotkey", FieldValue::text("F13"));
    submit(&mut launcher);

    assert_eq!(registered(&launcher), ["Alt+Space", "F13"]);
}

#[test]
fn the_hotkey_in_the_settings_file_is_registered_and_a_taken_one_is_told() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");

    launcher.settings_file(r#"{ "hotkey": "ctrl+space" }"#);
    assert_eq!(registered(&launcher), ["Alt+Space", "Ctrl+Space"]);
    launcher.hotkey_unavailable("Ctrl+Space");

    assert!(notified(&launcher).contains("so Spotlight keeps using Alt+Space"), "{}", notified(&launcher));
}

#[test]
fn the_theme_picker_lists_the_installed_themes_and_switches_at_once() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Dark);
    let midnight = r##"{ "name": "Midnight", "appearance": "dark", "colors": { "accent": "#ff3366" } }"##;
    let [(light, light_text), (dark, dark_text)] = theme::SHIPPED;
    launcher.themes_folder(&[(light, light_text), (dark, dark_text), ("midnight.json", midnight)]);
    open_settings(&mut launcher);
    choose(&mut launcher, "Theme");
    assert_eq!(launcher.titles(), ["Follow Windows", "Dark", "Light", "Midnight"]);
    assert!(is_current(&launcher, "Follow Windows"));

    choose(&mut launcher, "Midnight");

    assert_eq!(launcher.screen().theme.colors.accent, "#ff3366");
    assert_eq!(launcher.saved_settings().unwrap().theme.as_deref(), Some("midnight"));
    assert!(is_current(&launcher, "Midnight"));
}

fn with_greeter() -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(GREETER_MANIFEST).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(manifest, GREETER.into(), deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.no_settings_file();
    launcher
}

fn greeting(launcher: &mut Harness) -> Vec<String> {
    back_to_root_search(launcher);
    launcher.type_over("greet ");
    wait_until(launcher, |l| !l.titles().is_empty());
    launcher.titles()
}

#[test]
fn a_plugins_settings_form_comes_from_its_manifest_and_saved_values_reach_it() {
    let mut launcher = with_greeter();
    launcher.hotkey();
    assert_eq!(greeting(&mut launcher), ["Hello, world"], "the default");
    back_to_root_search(&mut launcher);
    open_settings(&mut launcher);
    choose(&mut launcher, "Greeter");
    choose(&mut launcher, "Greeter Settings");
    let form = launcher.screen().list().form.clone().expect("a Form");
    let fields: Vec<_> = form.fields.iter().map(|f| (f.title.as_str(), f.value.clone())).collect();
    assert_eq!(fields, [("Greeting", FieldValue::text("Hello")), ("Excited", FieldValue::Checked(false))]);

    launcher.fill("greeting", FieldValue::text("Hi"));
    launcher.fill("excited", FieldValue::Checked(true));
    submit(&mut launcher);

    let saved = launcher.saved_settings().unwrap().plugins["greeter"].clone();
    assert_eq!(saved.get("greeting"), Some(&SettingValue::text("Hi")));
    assert_eq!(saved.get("excited"), Some(&SettingValue::Checked(true)));
    assert_eq!(greeting(&mut launcher), ["Hi, world!"]);
}

#[test]
fn a_plugin_setting_that_doesnt_fit_is_told_and_its_default_used() {
    let mut launcher = launcher_with_builtins();

    launcher.settings_file(r#"{ "plugins": { "clipboard-history": { "retentionDays": -3 } } }"#);

    let told = notified(&launcher);
    assert!(told.contains("Clipboard History: retentionDays should be at least 1, so 30 is used"), "{told}");
}

#[test]
fn a_number_setting_that_isnt_one_is_shown_on_the_form() {
    let mut launcher = launcher_with_builtins();
    launcher.no_settings_file();
    open_settings(&mut launcher);
    choose(&mut launcher, "Clipboard History");
    choose(&mut launcher, "Clipboard History Settings");

    launcher.fill("retentionDays", FieldValue::text("a week"));
    submit(&mut launcher);

    assert_eq!(field_error(&launcher, "retentionDays").as_deref(), Some("Enter a number"));
    assert_eq!(launcher.saved_settings(), None);
}

#[test]
fn a_settings_file_with_a_mistake_at_startup_still_gets_the_launcher_a_hotkey() {
    let mut launcher = launcher();

    launcher.settings_file(r#"{ "hotkey": "Ctrl+Spice" }"#);

    assert_eq!(registered(&launcher), ["Alt+Space"]);
    assert!(notified(&launcher).contains("settings file has a mistake"));
}

#[test]
fn a_settings_file_that_cant_be_read_is_told_and_the_settings_are_kept() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.settings_file(r#"{ "disabled": ["spotlight/quit"] }"#);

    launcher.settings_unreadable("it is locked by another app");

    assert!(notified(&launcher).contains("it is locked by another app"), "{}", notified(&launcher));
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());
}

#[test]
fn reading_back_its_own_saves_never_undoes_a_change_or_a_hand_edit() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    choose(&mut launcher, "Spotlight");
    choose(&mut launcher, "Quit Spotlight");
    let first = launcher.saved_settings().unwrap().to_file();
    choose(&mut launcher, "Spotlight");
    let second = launcher.saved_settings().unwrap().to_file();

    launcher.settings_file(&first);
    launcher.settings_file(&second);
    assert!(!is_on(&launcher, "Spotlight"), "the late read of the first save changes nothing");

    launcher.settings_file("{}");
    launcher.settings_file(&second);
    assert!(!is_on(&launcher, "Spotlight"), "a hand edit back to a saved file applies");
}

#[test]
fn a_hotkey_refused_in_settings_says_so_even_when_none_could_be_registered_at_startup() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_unavailable("Alt+Space");
    launcher.open_settings_from_tray();
    choose(&mut launcher, "Hotkey");
    launcher.fill("hotkey", FieldValue::text("Ctrl+Space"));
    submit(&mut launcher);

    launcher.hotkey_unavailable("Ctrl+Space");

    assert_eq!(launcher.screen().toast.expect("a message").title, "Ctrl+Space is taken");
}

#[test]
fn a_theme_named_with_capitals_by_hand_is_current_in_the_picker() {
    let mut launcher = launcher();
    let midnight = r##"{ "name": "Midnight", "appearance": "dark" }"##;
    launcher.themes_folder(&[("midnight.json", midnight)]);
    launcher.settings_file(r#"{ "theme": "Midnight" }"#);

    open_settings(&mut launcher);

    assert_eq!(accessories_of(&launcher, "Theme"), [text("Midnight")]);
    choose(&mut launcher, "Theme");
    assert!(is_current(&launcher, "Midnight"));
}

fn sections(launcher: &Harness) -> Vec<(String, usize)> {
    launcher.screen().list().sections.iter().map(|s| (s.title.clone(), s.start)).collect()
}

fn row_of(launcher: &Harness, title: &str) -> spotlight_core::ResultRow {
    let screen = launcher.screen();
    let row = screen.list().results.iter().find(|r| r.title == title).cloned();
    row.unwrap_or_else(|| panic!("no {title} in {:?}", launcher.titles()))
}

fn accessories_of(launcher: &Harness, title: &str) -> Vec<Accessory> {
    row_of(launcher, title).accessories
}

fn select(launcher: &mut Harness, title: &str) {
    let at = launcher.titles().iter().position(|t| t == title);
    let at = at.unwrap_or_else(|| panic!("no {title} in {:?}", launcher.titles()));
    launcher.click(spotlight_core::Target::Result(at));
}

fn metadata(launcher: &Harness) -> Vec<(String, String)> {
    let detail = launcher.screen().list().detail.clone().expect("a detail pane");
    detail.metadata.into_iter().map(|MetadataEntry { label, text }| (label, text)).collect()
}

fn keys(keys: &[&str]) -> Accessory {
    Accessory::Keys { keys: keys.iter().map(|k| k.to_string()).collect() }
}

fn text(text: &str) -> Accessory {
    Accessory::Text { text: text.into() }
}

#[test]
fn settings_is_in_general_plugins_and_advanced_sections() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");

    open_settings(&mut launcher);

    assert_eq!(
        launcher.titles(),
        [
            "Hotkey",
            "Theme",
            "Start at Login",
            "Spotlight",
            "Apps",
            "Calculator",
            "Timers",
            "Open Settings File",
            "Open Plugins Folder",
            "Open Themes Folder"
        ]
    );
    assert_eq!(sections(&launcher), [("General".into(), 0), ("Plugins".into(), 3), ("Advanced".into(), 7)]);
    assert_eq!(accessories_of(&launcher, "Hotkey"), [keys(&["Alt", "Space"])]);
    assert_eq!(accessories_of(&launcher, "Theme"), [text("Follow Windows")]);
}

#[test]
fn a_plugin_row_shows_its_own_icon_how_many_commands_it_has_and_whether_it_is_on() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    let spotlight = row_of(&launcher, "Spotlight");
    assert_eq!(spotlight.icon, Some(Icon::Symbol { symbol: Symbol::Search, color: Some("#5b8def".parse().unwrap()) }));
    assert_eq!(spotlight.accessories, [text("3 Commands"), Accessory::State { on: true }]);
    assert_eq!(accessories_of(&launcher, "Calculator"), [Accessory::State { on: true }]);

    select(&mut launcher, "Calculator");
    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert_eq!(accessories_of(&launcher, "Calculator"), [Accessory::State { on: false }]);
}

#[test]
fn the_advanced_rows_open_the_settings_file_and_the_folders() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    for (title, opened) in [
        ("Open Settings File", Effect::OpenSettingsFile),
        ("Open Plugins Folder", Effect::OpenFolder { folder: spotlight_core::AppFolder::Plugins }),
        ("Open Themes Folder", Effect::OpenFolder { folder: spotlight_core::AppFolder::Themes }),
    ] {
        select(&mut launcher, title);
        launcher.press(Key::Enter);
        assert!(launcher.effects().contains(&opened), "{title}: {:?}", launcher.effects());
        open_settings(&mut launcher);
    }
}

#[test]
fn typing_in_settings_finds_any_command_and_enter_turns_it_off() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    launcher.type_over("quit");

    assert_eq!(launcher.titles(), ["Quit Spotlight"]);
    assert_eq!(row_of(&launcher, "Quit Spotlight").subtitle, "Spotlight");
    launcher.press(Key::Enter);
    assert!(launcher.saved_settings().unwrap().disabled.contains("spotlight/quit"));
    assert_eq!(accessories_of(&launcher, "Quit Spotlight"), [Accessory::State { on: false }]);
}

#[test]
fn searching_settings_ranks_by_title_and_breaks_ties_general_then_plugins_then_commands() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    launcher.type_over("theme");

    let rows = launcher.screen().list().results.clone();
    let found: Vec<(&str, &str)> = rows.iter().map(|r| (r.title.as_str(), r.subtitle.as_str())).collect();
    assert_eq!(found, [("Theme", ""), ("Open Themes Folder", ""), ("Open Themes Folder", "Spotlight")]);
}

#[test]
fn settings_shows_what_the_selected_plugin_or_command_is_beside_the_list() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    assert_eq!(launcher.screen().list().layout, Layout::List { detail_pane: true });

    select(&mut launcher, "Clipboard History");
    let detail = launcher.screen().list().detail.clone().expect("a detail pane");
    assert_eq!(detail.markdown, "Keeps what you copy, so you can paste it again later.");
    assert_eq!(
        metadata(&launcher),
        [
            ("Commands".into(), "Clipboard History, Pause Clipboard History".into()),
            ("Permissions".into(), "Read the clipboard, Copy to the clipboard, Paste into apps".into()),
        ]
    );

    launcher.press(Key::Enter);
    select(&mut launcher, "Clipboard History");
    assert_eq!(
        metadata(&launcher),
        [("Status".into(), "On".into())],
        "the Plugin's own row says only whether it is on"
    );
    select(&mut launcher, "Pause Clipboard History");
    assert_eq!(
        metadata(&launcher),
        [
            ("Plugin".into(), "Clipboard History".into()),
            ("Hotkey".into(), "None".into()),
            ("Status".into(), "On".into())
        ]
    );
}

#[test]
fn a_view_commands_row_shows_its_keyword_and_whether_it_is_on() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    choose(&mut launcher, "Clipboard History");

    let command = launcher.screen().list().results[2].clone();
    assert_eq!(command.title, "Clipboard History");
    assert_eq!(command.accessories, [keys(&["clip"]), Accessory::State { on: true }]);
    launcher.click(spotlight_core::Target::Result(2));
    assert_eq!(
        metadata(&launcher),
        [
            ("Plugin".into(), "Clipboard History".into()),
            ("Keyword".into(), "clip".into()),
            ("Hotkey".into(), "None".into()),
            ("Status".into(), "On".into())
        ]
    );
}

fn start_at_login_asked(launcher: &Harness) -> Vec<bool> {
    let asked = launcher.effects().iter().filter_map(|e| match e {
        Effect::SetStartAtLogin { on } => Some(*on),
        _ => None,
    });
    asked.collect()
}

#[test]
fn start_at_login_shows_what_windows_will_do_and_enter_switches_it() {
    let mut launcher = launcher();
    launcher.start_at_login(StartAtLogin::On);
    open_settings(&mut launcher);
    assert_eq!(accessories_of(&launcher, "Start at Login"), [Accessory::State { on: true }]);

    select(&mut launcher, "Start at Login");
    launcher.press(Key::Enter);
    assert_eq!(start_at_login_asked(&launcher), [false]);

    launcher.start_at_login(StartAtLogin::Off);
    assert_eq!(accessories_of(&launcher, "Start at Login"), [Accessory::State { on: false }]);
    launcher.press(Key::Enter);
    assert_eq!(start_at_login_asked(&launcher), [false, true]);
}

#[test]
fn start_at_login_is_only_for_installed_builds() {
    let mut launcher = launcher();
    launcher.start_at_login(StartAtLogin::NotInstalled);
    open_settings(&mut launcher);

    let row = row_of(&launcher, "Start at Login");
    assert_eq!(row.subtitle, "Only in installed builds");
    assert_eq!(row.accessories, [Accessory::State { on: false }]);
    select(&mut launcher, "Start at Login");
    launcher.press(Key::Enter);
    assert_eq!(start_at_login_asked(&launcher), Vec::<bool>::new());
}
