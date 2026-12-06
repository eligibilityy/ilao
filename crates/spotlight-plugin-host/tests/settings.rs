mod common;

use common::{FakeCatalog, START_MENU, launcher, launcher_with_builtins, plugin_inbox, run, wait_until};
use spotlight_core::{
    Appearance, Effect, Key, Shortcut, View,
    protocol::{FieldValue, Manifest, SettingValue},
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

fn subtitle_of(launcher: &Harness, title: &str) -> String {
    let screen = launcher.screen();
    let row = screen.list().results.iter().find(|r| r.title == title).cloned();
    row.unwrap_or_else(|| panic!("no {title} in {:?}", launcher.titles())).subtitle
}

/// Filters the open list down to `title` and runs its primary Action.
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
fn open_settings_shows_the_hotkey_the_theme_and_each_plugin() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");

    open_settings(&mut launcher);

    assert_eq!(view_title(&launcher), "Settings");
    assert_eq!(launcher.titles(), ["Hotkey", "Theme", "Spotlight", "Apps", "Calculator"]);
    assert_eq!(subtitle_of(&launcher, "Hotkey"), "Alt+Space");
    assert_eq!(subtitle_of(&launcher, "Theme"), "Follow Windows");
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

    assert_eq!(subtitle_of(&launcher, "Quit Spotlight"), "Disabled");
    assert!(launcher.saved_settings().unwrap().disabled.contains("spotlight/quit"));
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());
}

#[test]
fn disabling_a_plugin_removes_its_results_from_root_search() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    launcher.type_over("Calculator");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert_eq!(subtitle_of(&launcher, "Calculator"), "Plugin · Disabled");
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
    let command = rows.iter().position(|r| r.subtitle == "Keyword: clip").expect("the Command's row");
    for _ in 0..command {
        launcher.press(Key::Down);
    }

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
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
    assert_eq!(subtitle_of(&launcher, "Hotkey"), "Ctrl+Shift+K");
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
    assert_eq!(subtitle_of(&launcher, "Hotkey"), "Alt+Space");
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
    assert_eq!(subtitle_of(&launcher, "Follow Windows"), "Current");

    choose(&mut launcher, "Midnight");

    assert_eq!(launcher.screen().theme.colors.accent, "#ff3366");
    assert_eq!(launcher.saved_settings().unwrap().theme.as_deref(), Some("midnight"));
    assert_eq!(subtitle_of(&launcher, "Midnight"), "Current");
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
    assert_eq!(subtitle_of(&launcher, "Spotlight"), "Disabled", "the late read of the first save changes nothing");

    launcher.settings_file("{}");
    launcher.settings_file(&second);
    assert_eq!(subtitle_of(&launcher, "Spotlight"), "Disabled", "a hand edit back to a saved file applies");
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

    assert_eq!(subtitle_of(&launcher, "Theme"), "Midnight");
    choose(&mut launcher, "Theme");
    assert_eq!(subtitle_of(&launcher, "Midnight"), "Current");
}
