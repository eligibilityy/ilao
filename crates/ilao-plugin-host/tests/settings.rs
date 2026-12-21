mod common;

use common::{FakeCatalog, START_MENU, launcher, launcher_with_builtins, plugin_inbox, run, wait_until};
use ilao_core::{
    AppFolder, Appearance, Control, ControlKind, Effect, Key, RecordingVerdict, SettingsScreen, Shortcut, StartAtLogin,
    Target, View,
    protocol::{FieldKind, FieldValue, Manifest, Plugin, SettingValue},
    testing::Harness,
    theme,
};
use ilao_plugin_host::{
    rust_plugins,
    typescript::{Deliver, TypeScriptPlugin},
};

const GREETER_MANIFEST: &str = include_str!("plugins/greeter/manifest.json");
const KEEPER_MANIFEST: &str = include_str!("plugins/keeper/manifest.json");
const KEEPER: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/keeper.js"));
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

fn settings(launcher: &Harness) -> SettingsScreen {
    launcher.screen().list().settings.clone().expect("Settings' sidebar and page")
}

fn refusal(launcher: &Harness) -> Option<String> {
    match settings(launcher).recording?.verdict? {
        RecordingVerdict::Refused { problem } => Some(problem),
        _ => None,
    }
}

fn sidebar(launcher: &Harness) -> Vec<(Option<String>, String)> {
    settings(launcher).sidebar.into_iter().map(|i| (i.group, i.title)).collect()
}

fn category(launcher: &Harness) -> String {
    let settings = settings(launcher);
    settings.sidebar[settings.category].title.clone()
}

fn go_to(launcher: &mut Harness, title: &str) {
    while settings(launcher).in_page {
        launcher.press(Key::Escape);
    }
    while settings(launcher).category > 0 {
        launcher.press(Key::Up);
    }
    while category(launcher) != title {
        let before = settings(launcher).category;
        launcher.press(Key::Down);
        assert_ne!(settings(launcher).category, before, "no {title} in {:?}", sidebar(launcher));
    }
}

fn selected_title(launcher: &Harness) -> String {
    launcher.titles()[launcher.screen().list().selected.expect("a focused row")].clone()
}

fn focus(launcher: &mut Harness, row: &str, control: usize) {
    if !settings(launcher).in_page {
        launcher.press(Key::Tab);
    }
    let (back, on) = if settings(launcher).columns > 1 { (Key::Left, Key::Right) } else { (Key::Up, Key::Down) };
    while launcher.screen().list().selected.is_some_and(|at| at > 0) {
        launcher.press(back);
    }
    while selected_title(launcher) != row {
        let before = launcher.screen().list().selected;
        launcher.press(on);
        assert_ne!(launcher.screen().list().selected, before, "no {row} in {:?}", launcher.titles());
    }
    while settings(launcher).control > 0 {
        launcher.press(Key::Left);
    }
    for _ in 0..control {
        launcher.press(Key::Right);
    }
}

fn controls(launcher: &Harness, row: &str) -> Vec<Control> {
    let at = launcher.titles().iter().rposition(|t| t == row);
    let at = at.unwrap_or_else(|| panic!("no {row} in {:?}", launcher.titles()));
    settings(launcher).controls[at].clone()
}

fn kinds(launcher: &Harness, row: &str) -> Vec<ControlKind> {
    controls(launcher, row).into_iter().map(|c| c.kind).collect()
}

fn switch(on: bool) -> ControlKind {
    ControlKind::Switch { on, disabled: false }
}

fn is_on(launcher: &Harness, row: &str) -> bool {
    kinds(launcher, row).into_iter().any(|k| matches!(k, ControlKind::Switch { on: true, .. }))
}

fn error_of(launcher: &Harness, row: &str) -> Option<String> {
    controls(launcher, row).into_iter().find_map(|c| c.error)
}

fn editing_field(launcher: &Harness) -> ilao_core::Field {
    assert!(settings(launcher).editing, "a control being edited");
    launcher.screen().list().form.clone().expect("the editor").fields[0].clone()
}

fn edit(launcher: &mut Harness, row: &str, control: usize, value: &str) {
    focus(launcher, row, control);
    launcher.press(Key::Enter);
    let field = editing_field(launcher).id;
    launcher.fill(&field, FieldValue::text(value));
    if settings(launcher).editing {
        launcher.press(Key::Enter);
    }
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

fn hotkey(value: &str) -> ControlKind {
    ControlKind::Hotkey { value: Some(value.into()), dimmed: false }
}

#[test]
fn the_tray_menus_settings_item_opens_settings_at_general() {
    let mut launcher = launcher();

    launcher.open_settings_from_tray();

    assert!(launcher.screen().visible);
    assert!(launcher.effects().contains(&Effect::Show));
    assert_eq!(view_title(&launcher), "Settings");
    assert_eq!(category(&launcher), "General");
    assert!(!settings(&launcher).in_page, "the sidebar has the keyboard");
}

#[test]
fn the_sidebar_lists_general_themes_every_plugin_by_name_then_advanced_and_about() {
    let mut launcher = launcher();

    open_settings(&mut launcher);

    let plugins = Some("Plugins".to_string());
    assert_eq!(
        sidebar(&launcher),
        [
            (None, "General".into()),
            (None, "Themes".into()),
            (plugins.clone(), "Apps".into()),
            (plugins.clone(), "Calculator".into()),
            (plugins.clone(), "ilao".into()),
            (plugins, "Timers".into()),
            (None, "Advanced".into()),
            (None, "About".into()),
        ]
    );
}

#[test]
fn the_window_is_wider_while_settings_is_open() {
    let mut launcher = launcher();
    launcher.hotkey();
    assert!(!launcher.screen().wide);

    open_settings(&mut launcher);
    assert!(launcher.screen().wide);
    launcher.type_over("hot");
    assert!(launcher.screen().wide, "searching Settings keeps its size");

    launcher.press(Key::Escape);
    launcher.press(Key::Escape);
    assert!(!launcher.screen().wide);
}

#[test]
fn a_plugins_page_puts_its_commands_and_its_settings_under_headings() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);

    go_to(&mut launcher, "Clipboard History");

    let sections: Vec<(String, usize)> =
        launcher.screen().list().sections.iter().map(|s| (s.title.clone(), s.start)).collect();
    let settings_at = launcher.titles().iter().position(|t| t == "Keep Copies For (Days)").expect("a Plugin setting");
    assert_eq!(sections, [("".into(), 0), ("Commands".into(), 1), ("Settings".into(), settings_at)]);
}

#[test]
fn the_general_page_holds_the_hotkey_start_at_login_and_updates_from_the_store() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");

    open_settings(&mut launcher);

    assert_eq!(launcher.titles(), ["Hotkey", "Start at Login", "Update Plugins and Themes Automatically"]);
    let sections: Vec<String> = launcher.screen().list().sections.iter().map(|s| s.title.clone()).collect();
    assert_eq!(sections, [""], "one card, under the page's own title");
    assert_eq!(kinds(&launcher, "Hotkey"), [hotkey("Alt+Space")]);

    launcher.press(Key::Tab);
    launcher.press(Key::Down);
    launcher.press(Key::Down);
    launcher.press(Key::Enter);
    assert_eq!(launcher.saved_settings().unwrap().update_from_store, Some(false));
    launcher.press(Key::Enter);
    assert_eq!(launcher.saved_settings().unwrap().update_from_store, None);
}

#[test]
fn up_and_down_move_through_the_sidebar_and_tab_and_escape_move_between_it_and_the_page() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    launcher.press(Key::Down);
    assert_eq!(category(&launcher), "Themes");
    assert_eq!(launcher.titles()[0], "Follow Windows", "the page shows at once");
    assert_eq!(launcher.screen().list().selected, None, "no row is focused while the sidebar has the keyboard");

    launcher.press(Key::Tab);
    assert!(settings(&launcher).in_page);
    assert_eq!(launcher.screen().list().selected, Some(0));

    launcher.press(Key::Escape);
    assert!(!settings(&launcher).in_page);
    assert_eq!(category(&launcher), "Themes");

    launcher.press(Key::Escape);
    assert_eq!(view_title(&launcher), "Root Search");
}

#[test]
fn a_plugins_page_has_its_own_switch_then_its_commands_with_keyword_hotkey_and_switch() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);

    go_to(&mut launcher, "Clipboard History");

    let titles = launcher.titles();
    assert_eq!(titles[..3], ["Clipboard History", "Clipboard History", "Pause Clipboard History"]);
    assert_eq!(launcher.screen().list().results[0].subtitle, "Keeps what you copy, so you can paste it again later.");
    let page = settings(&launcher).controls;
    assert_eq!(page[0].iter().map(|c| c.kind.clone()).collect::<Vec<_>>(), [switch(true)]);
    assert_eq!(
        page[1].iter().map(|c| c.kind.clone()).collect::<Vec<_>>(),
        [
            ControlKind::Text {
                title: "Keyword".into(),
                value: "clip".into(),
                placeholder: Some("Add Keyword".into())
            },
            ControlKind::Hotkey { value: None, dimmed: false },
            switch(true),
        ]
    );
    assert_eq!(
        kinds(&launcher, "Pause Clipboard History"),
        [ControlKind::Hotkey { value: None, dimmed: false }, switch(true)]
    );
    let notes = settings(&launcher).notes;
    assert_eq!(notes[0].label, "Permissions");
    assert_eq!(
        notes[0].text,
        "Read your clipboard, Copy to your clipboard, Paste into other apps, Open files and links"
    );
}

#[test]
fn space_flips_a_commands_switch_and_it_leaves_root_search() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    go_to(&mut launcher, "ilao");
    focus(&mut launcher, "Quit ilao", 0);

    launcher.press(Key::Space);

    assert!(!is_on(&launcher, "Quit ilao"));
    assert!(launcher.saved_settings().unwrap().disabled.contains("ilao/quit"));
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());
}

#[test]
fn turning_a_plugin_off_dims_it_and_removes_its_results_from_root_search() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    go_to(&mut launcher, "Calculator");
    focus(&mut launcher, "Calculator", 0);

    launcher.press(Key::Enter);

    assert!(!is_on(&launcher, "Calculator"));
    assert!(settings(&launcher).dimmed);
    assert!(settings(&launcher).sidebar.iter().any(|i| i.title == "Calculator" && i.dimmed));
    assert_eq!(searched(&mut launcher, "2+2"), Vec::<String>::new());
}

const CLIPBOARD_KEYWORD: &str = "command/clipboard-history/clipboard-history/keyword";

#[test]
fn a_keyword_is_edited_in_place_and_one_in_use_is_refused_under_its_row() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    focus(&mut launcher, "Pause Clipboard History", 0);
    launcher.press(Key::Up);
    assert_eq!(launcher.screen().list().primary_action.as_deref(), Some("Edit Keyword"));

    launcher.press(Key::Enter);
    assert_eq!(editing_field(&launcher).kind, FieldKind::Text);
    assert_eq!(editing_field(&launcher).value, FieldValue::text("clip"));
    launcher.fill(CLIPBOARD_KEYWORD, FieldValue::text("f"));
    launcher.press(Key::Enter);
    assert_eq!(settings(&launcher).controls[1][0].error.as_deref(), Some("Already the Keyword for Search Files"));
    assert_eq!(launcher.saved_settings(), None);

    launcher.press(Key::Enter);
    launcher.fill(CLIPBOARD_KEYWORD, FieldValue::text("cb"));
    launcher.press(Key::Enter);

    let saved = launcher.saved_settings().unwrap();
    assert_eq!(saved.keywords.get("clipboard-history/clipboard-history").map(String::as_str), Some("cb"));
    assert_eq!(settings(&launcher).controls[1][0].error, None);
    assert!(!settings(&launcher).editing);
}

#[test]
fn escape_while_editing_puts_the_old_value_back() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    focus(&mut launcher, "Pause Clipboard History", 0);
    launcher.press(Key::Up);
    launcher.press(Key::Enter);
    launcher.fill(CLIPBOARD_KEYWORD, FieldValue::text("cb"));

    launcher.press(Key::Escape);

    assert!(!settings(&launcher).editing);
    assert!(settings(&launcher).in_page, "the first Escape only stops editing");
    assert_eq!(launcher.saved_settings(), None);
}

#[test]
fn clicking_another_row_while_editing_saves_the_edit() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    focus(&mut launcher, "Pause Clipboard History", 0);
    launcher.press(Key::Up);
    launcher.press(Key::Enter);
    launcher.fill(CLIPBOARD_KEYWORD, FieldValue::text("cb"));

    launcher.click(Target::Result(0));

    let saved = launcher.saved_settings().unwrap();
    assert_eq!(saved.keywords.get("clipboard-history/clipboard-history").map(String::as_str), Some("cb"));
}

fn hotkey_editor(launcher: &mut Harness) {
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");
    open_settings(launcher);
    focus(launcher, "Hotkey", 0);
    assert_eq!(launcher.screen().list().primary_action.as_deref(), Some("Record Hotkey"));
    launcher.press(Key::Enter);
    assert_eq!(editing_field(launcher).kind, FieldKind::Hotkey);
}

#[test]
fn a_recorded_hotkey_is_registered_at_once_and_saved_once_windows_gives_it() {
    let mut launcher = launcher();
    hotkey_editor(&mut launcher);
    assert_eq!(registered(&launcher), ["Alt+Space"], "at startup");

    launcher.fill("hotkey", FieldValue::text("shift+ctrl+alt+k"));
    assert_eq!(registered(&launcher), ["Alt+Space", "Ctrl+Alt+Shift+K"], "no Enter needed");
    assert!(settings(&launcher).editing, "still recording until Windows answers");
    assert_eq!(launcher.saved_settings(), None, "not until Windows gives it");

    launcher.hotkey_registered("Ctrl+Alt+Shift+K");

    assert!(!settings(&launcher).editing);
    assert_eq!(launcher.saved_settings().unwrap().hotkey.as_deref(), Some("Ctrl+Alt+Shift+K"));
    assert_eq!(kinds(&launcher, "Hotkey"), [hotkey("Ctrl+Alt+Shift+K")]);
}

#[test]
fn recording_a_hotkey_has_nothing_to_save_by_hand() {
    let mut launcher = launcher();
    hotkey_editor(&mut launcher);

    assert_eq!(launcher.screen().list().primary_action, None);
}

#[test]
fn a_hotkey_another_app_uses_is_rejected_with_a_message() {
    let mut launcher = launcher();
    hotkey_editor(&mut launcher);
    launcher.fill("hotkey", FieldValue::text("Ctrl+Space"));

    launcher.hotkey_unavailable("Ctrl+Space");

    assert_eq!(refusal(&launcher).as_deref(), Some("Another app uses Ctrl+Space. Try another Hotkey"));
    assert_eq!(launcher.screen().toast, None);
    assert_eq!(launcher.saved_settings(), None);
    assert_eq!(kinds(&launcher, "Hotkey"), [hotkey("Alt+Space")]);
}

#[test]
fn a_hotkey_needs_ctrl_alt_or_win_so_typing_still_works() {
    for (chord, error) in [
        ("K", "needs Ctrl, Alt or Win"),
        ("Shift+K", "needs Ctrl, Alt or Win"),
        ("Enter", "needs Ctrl, Alt or Win"),
        ("Win+L", "Windows uses Win+L. Try another Hotkey"),
        ("Ctrl+Alt+Delete", "Windows uses Ctrl+Alt+Delete. Try another Hotkey"),
        ("Ctrl+Spice", "isn't a Hotkey"),
    ] {
        let mut launcher = launcher();
        hotkey_editor(&mut launcher);

        launcher.fill("hotkey", FieldValue::text(chord));

        let shown = refusal(&launcher).unwrap_or_default();
        assert!(shown.contains(error), "{chord}: {shown}");
        assert_eq!(registered(&launcher), ["Alt+Space"], "{chord}");
    }
}

#[test]
fn a_function_key_past_f12_is_a_hotkey_on_its_own() {
    let mut launcher = launcher();
    hotkey_editor(&mut launcher);

    launcher.fill("hotkey", FieldValue::text("F13"));

    assert_eq!(registered(&launcher), ["Alt+Space", "F13"]);
}

#[test]
fn a_hotkey_refused_in_settings_says_so_even_when_none_could_be_registered_at_startup() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_unavailable("Alt+Space");
    launcher.open_settings_from_tray();
    focus(&mut launcher, "Hotkey", 0);
    launcher.press(Key::Enter);
    launcher.fill("hotkey", FieldValue::text("Ctrl+Space"));

    launcher.hotkey_unavailable("Ctrl+Space");

    assert_eq!(refusal(&launcher).as_deref(), Some("Another app uses Ctrl+Space. Try another Hotkey"));
}

fn with_midnight() -> Harness {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Dark);
    let midnight = r##"{ "name": "Midnight", "appearance": "dark", "colors": { "accent": "#ff3366" } }"##;
    let [(light, light_text), (dark, dark_text)] = theme::SHIPPED;
    launcher.themes_folder(&[(light, light_text), (dark, dark_text), ("midnight.json", midnight)]);
    open_settings(&mut launcher);
    go_to(&mut launcher, "Themes");
    launcher
}

fn is_current(launcher: &Harness, row: &str) -> bool {
    kinds(launcher, row).into_iter().any(|k| matches!(k, ControlKind::Theme { current: true, .. }))
}

#[test]
fn the_appearance_page_lists_the_themes_and_a_focused_one_is_tried_on() {
    let mut launcher = with_midnight();
    let dark = launcher.screen().theme.colors.accent.clone();
    assert_eq!(launcher.titles(), ["Follow Windows", "Dark", "Light", "Midnight"]);
    assert!(is_current(&launcher, "Follow Windows"));

    focus(&mut launcher, "Midnight", 0);
    assert_eq!(launcher.screen().theme.colors.accent, "#ff3366", "tried on");
    assert_eq!(launcher.saved_settings(), None, "but not kept");

    launcher.press(Key::Left);
    assert_ne!(launcher.screen().theme.colors.accent, "#ff3366");
    launcher.press(Key::Right);
    launcher.press(Key::Escape);
    assert_eq!(launcher.screen().theme.colors.accent, dark, "leaving the page puts the kept one back");
}

#[test]
fn the_arrows_move_through_the_themes_as_a_grid_and_left_of_the_first_is_the_sidebar() {
    let mut launcher = with_midnight();
    launcher.press(Key::Tab);
    assert_eq!(settings(&launcher).columns, 3);

    launcher.press(Key::Right);
    assert_eq!(selected_title(&launcher), "Dark");
    launcher.press(Key::Down);
    assert_eq!(selected_title(&launcher), "Midnight", "the last one, when nothing is right below");
    launcher.press(Key::Down);
    assert_eq!(selected_title(&launcher), "Midnight");
    launcher.press(Key::Up);
    assert_eq!(selected_title(&launcher), "Follow Windows");
    launcher.press(Key::Up);
    assert_eq!(selected_title(&launcher), "Follow Windows");
    launcher.press(Key::Right);
    launcher.press(Key::Right);
    launcher.press(Key::Down);
    launcher.press(Key::Left);
    assert_eq!(selected_title(&launcher), "Light");

    launcher.press(Key::Left);
    launcher.press(Key::Left);
    assert!(settings(&launcher).in_page);
    launcher.press(Key::Left);
    assert!(!settings(&launcher).in_page);
}

#[test]
fn down_stays_put_in_the_last_row_of_themes() {
    let mut launcher = launcher();
    launcher.themes_folder(&theme::SHIPPED);
    open_settings(&mut launcher);
    go_to(&mut launcher, "Themes");
    launcher.press(Key::Tab);

    launcher.press(Key::Down);

    assert_eq!(selected_title(&launcher), "Follow Windows");
}

fn preview(launcher: &Harness, row: &str) -> Vec<String> {
    match &kinds(launcher, row)[0] {
        ControlKind::Theme { preview, .. } => preview.iter().map(|c| c.accent.clone()).collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_theme_is_previewed_in_its_own_colors_and_follow_windows_in_light_and_dark() {
    let [light, dark] = [Appearance::Light, Appearance::Dark].map(|a| theme::shipped(a).colors.accent);
    let mut launcher = with_midnight();
    assert_eq!(preview(&launcher, "Midnight"), ["#ff3366"]);
    assert_eq!(preview(&launcher, "Light"), std::slice::from_ref(&light));
    assert_eq!(preview(&launcher, "Follow Windows"), [light.clone(), dark]);

    let own_dark = r##"{ "name": "Dark", "appearance": "dark", "colors": { "accent": "#00ff00" } }"##;
    launcher.themes_folder(&[("dark.json", own_dark)]);

    assert_eq!(preview(&launcher, "Dark"), ["#00ff00"]);
    assert_eq!(preview(&launcher, "Follow Windows"), [light, "#00ff00".into()], "the folder's copies");
}

#[test]
fn enter_keeps_the_focused_theme() {
    let mut launcher = with_midnight();
    focus(&mut launcher, "Midnight", 0);

    launcher.press(Key::Enter);
    launcher.press(Key::Escape);
    launcher.press(Key::Escape);

    assert_eq!(launcher.screen().theme.colors.accent, "#ff3366");
    assert_eq!(launcher.saved_settings().unwrap().theme.as_deref(), Some("midnight"));
}

#[test]
fn trying_on_a_theme_of_the_other_appearance_changes_the_window_too() {
    let mut launcher = with_midnight();
    let looks =
        |launcher: &Harness| launcher.effects().iter().filter(|e| matches!(e, Effect::SetWindowLook { .. })).count();
    let before = looks(&launcher);

    focus(&mut launcher, "Light", 0);
    assert_eq!(looks(&launcher), before + 1);
    launcher.press(Key::Escape);
    assert_eq!(looks(&launcher), before + 2);
}

#[test]
fn a_theme_named_with_capitals_by_hand_is_current() {
    let mut launcher = launcher();
    let midnight = r##"{ "name": "Midnight", "appearance": "dark" }"##;
    launcher.themes_folder(&[("midnight.json", midnight)]);
    launcher.settings_file(r#"{ "theme": "Midnight" }"#);

    open_settings(&mut launcher);
    go_to(&mut launcher, "Themes");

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
fn a_plugins_own_settings_come_from_its_manifest_and_change_in_place() {
    let mut launcher = with_greeter();
    launcher.hotkey();
    assert_eq!(greeting(&mut launcher), ["Hello, world"], "the default");
    back_to_root_search(&mut launcher);
    open_settings(&mut launcher);
    go_to(&mut launcher, "Greeter");
    assert_eq!(
        kinds(&launcher, "Greeting"),
        [ControlKind::Text { title: "Greeting".into(), value: "Hello".into(), placeholder: None }]
    );
    assert_eq!(kinds(&launcher, "Excited"), [switch(false)]);

    edit(&mut launcher, "Greeting", 0, "Hi");
    focus(&mut launcher, "Excited", 0);
    launcher.press(Key::Space);

    let saved = launcher.saved_settings().unwrap().plugins["greeter"].clone();
    assert_eq!(saved.get("greeting"), Some(&SettingValue::text("Hi")));
    assert_eq!(saved.get("excited"), Some(&SettingValue::Checked(true)));
    assert_eq!(greeting(&mut launcher), ["Hi, world!"]);
}

#[test]
fn a_number_setting_that_isnt_one_is_shown_under_its_row() {
    let mut launcher = launcher_with_builtins();
    launcher.no_settings_file();
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    let setting = launcher.titles().last().cloned().unwrap();

    edit(&mut launcher, &setting, 0, "a week");

    assert_eq!(error_of(&launcher, &setting).as_deref(), Some("Enter a number"));
    assert_eq!(launcher.saved_settings(), None);
}

#[test]
fn reset_to_default_is_in_the_action_panel_of_a_changed_row() {
    let mut launcher = launcher_with_builtins();
    launcher.settings_file(r#"{ "keywords": { "clipboard-history/clipboard-history": "cb" } }"#);
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    focus(&mut launcher, "Pause Clipboard History", 0);
    launcher.press(Key::Up);
    assert!(launcher.screen().list().has_actions);

    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("Reset Keyword");
    launcher.press(Key::Enter);

    let saved = launcher.saved_settings().unwrap();
    assert_eq!(saved.keywords.get("clipboard-history/clipboard-history"), None);
    assert!(matches!(&settings(&launcher).controls[1][0].kind, ControlKind::Text { value, .. } if value == "clip"));
}

#[test]
fn a_row_with_nothing_to_undo_has_no_action_panel() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    focus(&mut launcher, "Pause Clipboard History", 0);
    assert!(!launcher.screen().list().has_actions);

    launcher.press_shortcut(Shortcut::ctrl("K"));
    assert_eq!(launcher.screen().action_panel, None);
    launcher.click(Target::ActionsButton);
    assert_eq!(launcher.screen().action_panel, None);
}

#[test]
fn the_sidebar_has_no_action_panel() {
    let mut launcher = launcher_with_builtins();
    launcher.settings_file(r#"{ "keywords": { "clipboard-history/clipboard-history": "cb" } }"#);
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    assert!(!launcher.screen().list().has_actions);

    launcher.press_shortcut(Shortcut::ctrl("K"));
    assert_eq!(launcher.screen().action_panel, None);
}

#[test]
fn the_advanced_page_opens_the_settings_file_and_the_folders() {
    let mut launcher = launcher();

    for (title, opened) in [
        ("Settings File", Effect::OpenSettingsFile),
        ("Plugins Folder", Effect::OpenFolder { folder: AppFolder::Plugins }),
        ("Themes Folder", Effect::OpenFolder { folder: AppFolder::Themes }),
    ] {
        open_settings(&mut launcher);
        go_to(&mut launcher, "Advanced");
        focus(&mut launcher, title, 0);
        launcher.press(Key::Enter);
        assert!(launcher.effects().contains(&opened), "{title}: {:?}", launcher.effects());
    }
}

#[test]
fn the_about_page_says_which_build_this_is_and_credits_what_ilao_uses() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    go_to(&mut launcher, "About");

    assert_eq!(
        launcher.titles(),
        [
            "ilao",
            "Check for Updates Daily",
            "fend",
            "Frankfurter",
            "Catppuccin",
            "Gruvbox",
            "Nord",
            "Rosé Pine",
            "Tokyo Night",
            "Commit Mono",
            "coolicons"
        ]
    );
    let version = launcher.screen().list().results[0].subtitle.clone();
    assert!(version.starts_with("Version ") && version.ends_with("Development build"), "{version}");
    focus(&mut launcher, "Frankfurter", 0);
    launcher.press(Key::Enter);
    assert!(launcher.effects().contains(&Effect::Open { target: "https://frankfurter.dev".into() }));
}

#[test]
fn typing_in_settings_finds_any_row_and_enter_opens_its_page_with_it_focused() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    launcher.type_over("quit");

    assert_eq!(launcher.titles(), ["Quit ilao"]);
    assert_eq!(launcher.screen().list().results[0].subtitle, "Command in ilao");
    assert_eq!(launcher.screen().list().settings, None, "a plain list while searching");
    launcher.press(Key::Enter);
    assert_eq!(launcher.screen().list().query, "");
    assert_eq!(category(&launcher), "ilao");
    assert!(settings(&launcher).in_page);
    assert_eq!(selected_title(&launcher), "Quit ilao");
}

#[test]
fn searching_settings_ranks_by_title_and_breaks_ties_general_then_plugins_then_commands() {
    let mut launcher = launcher();
    open_settings(&mut launcher);

    launcher.type_over("themes folder");

    let rows = launcher.screen().list().results.clone();
    let found: Vec<(&str, &str)> = rows.iter().map(|r| (r.title.as_str(), r.subtitle.as_str())).collect();
    assert_eq!(found, [("Themes Folder", "Advanced"), ("Open Themes Folder", "Command in ilao")]);
}

#[test]
fn searching_settings_tells_a_plugin_its_commands_and_its_settings_apart() {
    let mut launcher = launcher_with_builtins();
    open_settings(&mut launcher);
    let mut found = |query: &str| -> Vec<(String, String)> {
        launcher.type_over(query);
        launcher.screen().list().results.iter().map(|r| (r.title.clone(), r.subtitle.clone())).collect()
    };

    let timers = found("timers");
    assert_eq!(timers[0], ("Timers".into(), "Plugin".into()));
    assert_eq!(timers[1], ("Timers".into(), "Command in Timers".into()));
    assert_eq!(found("keep copies")[0].1, "Setting in Clipboard History");
}

#[test]
fn clicking_a_sidebar_item_shows_its_page_and_clicking_a_switch_flips_it() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    let at = settings(&launcher).sidebar.iter().position(|i| i.title == "ilao").unwrap();

    launcher.click(Target::Sidebar(at));
    assert_eq!(category(&launcher), "ilao");
    let row = launcher.titles().iter().position(|t| t == "Quit ilao").unwrap();
    let switch_at =
        settings(&launcher).controls[row].iter().position(|c| matches!(c.kind, ControlKind::Switch { .. })).unwrap();
    launcher.click(Target::Control([row, switch_at]));

    assert!(!is_on(&launcher, "Quit ilao"));
}

#[test]
fn ctrl_comma_opens_settings_from_root_search_and_at_a_plugins_page_from_its_view() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();

    launcher.press_shortcut(Shortcut::ctrl(","));
    assert_eq!(view_title(&launcher), "Settings");
    assert_eq!(category(&launcher), "General");

    back_to_root_search(&mut launcher);
    run(&mut launcher, "Clipboard History");
    launcher.press_shortcut(Shortcut::ctrl(","));
    assert_eq!(category(&launcher), "Clipboard History");
}

#[test]
fn ctrl_comma_on_a_result_found_by_typing_opens_its_plugins_page() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_over("2+2");

    launcher.press_shortcut(Shortcut::ctrl(","));

    assert_eq!(category(&launcher), "Calculator");
}

#[test]
fn the_footers_action_and_a_double_click_act_on_the_focused_control_and_never_reset() {
    let mut launcher = launcher_with_builtins();
    launcher.settings_file(r#"{ "keywords": { "clipboard-history/clipboard-history": "cb" } }"#);
    open_settings(&mut launcher);
    go_to(&mut launcher, "Clipboard History");
    focus(&mut launcher, "Pause Clipboard History", 0);
    launcher.press(Key::Up);

    launcher.click(Target::PrimaryAction);
    assert!(settings(&launcher).editing, "Edit Keyword, as the footer says");
    launcher.press(Key::Escape);

    launcher.double_click(Target::Result(1));
    assert_eq!(launcher.saved_settings(), None, "the Keyword isn't reset");
}

#[test]
fn the_action_panel_offers_settings_for_the_selected_results_plugin() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_over("2+2");

    launcher.press_shortcut(Shortcut::ctrl("K"));
    let panel = launcher.screen().action_panel.expect("the Action Panel");
    assert!(panel.actions.iter().any(|a| a.title == "Settings"), "{:?}", panel.actions);
    launcher.type_text("Settings");
    launcher.press(Key::Enter);

    assert_eq!(category(&launcher), "Calculator");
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
    assert_eq!(kinds(&launcher, "Start at Login"), [switch(true)]);

    focus(&mut launcher, "Start at Login", 0);
    launcher.press(Key::Enter);
    assert_eq!(start_at_login_asked(&launcher), [false]);

    launcher.start_at_login(StartAtLogin::Off);
    assert_eq!(kinds(&launcher, "Start at Login"), [switch(false)]);
    launcher.press(Key::Space);
    assert_eq!(start_at_login_asked(&launcher), [false, true]);
}

#[test]
fn start_at_login_is_only_for_installed_builds() {
    let mut launcher = launcher();
    launcher.start_at_login(StartAtLogin::NotInstalled);
    open_settings(&mut launcher);

    assert_eq!(launcher.screen().list().results[1].subtitle, "Only in installed builds");
    assert_eq!(kinds(&launcher, "Start at Login"), [ControlKind::Switch { on: false, disabled: true }]);
    focus(&mut launcher, "Start at Login", 0);
    launcher.press(Key::Enter);
    assert_eq!(start_at_login_asked(&launcher), Vec::<bool>::new());
}

#[test]
fn reading_back_its_own_saves_never_undoes_a_change_or_a_hand_edit() {
    let mut launcher = launcher();
    open_settings(&mut launcher);
    go_to(&mut launcher, "ilao");
    focus(&mut launcher, "Quit ilao", 0);
    launcher.press(Key::Space);
    let first = launcher.saved_settings().unwrap().to_file();
    focus(&mut launcher, "ilao", 0);
    launcher.press(Key::Space);
    let second = launcher.saved_settings().unwrap().to_file();

    launcher.settings_file(&first);
    launcher.settings_file(&second);
    assert!(!is_on(&launcher, "ilao"), "the late read of the first save changes nothing");

    launcher.settings_file("{}");
    launcher.settings_file(&second);
    assert!(!is_on(&launcher, "ilao"), "a hand edit back to a saved file applies");
}

#[test]
fn hand_edits_to_the_settings_file_apply_while_the_launcher_runs() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.settings_file(r#"{ "disabled": ["ilao/quit"] }"#);
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());

    launcher.settings_file("{}");
    assert_eq!(searched(&mut launcher, "quit"), ["Quit ilao"]);
}

#[test]
fn a_settings_file_with_a_mistake_is_told_and_the_settings_are_kept() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.settings_file(r#"{ "disabled": ["ilao/quit"] }"#);

    launcher.settings_file(r#"{ "disabled": ["ilao/quit"], }"#);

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
fn the_hotkey_in_the_settings_file_is_registered_and_a_taken_one_is_told() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");

    launcher.settings_file(r#"{ "hotkey": "ctrl+space" }"#);
    assert_eq!(registered(&launcher), ["Alt+Space", "Ctrl+Space"]);
    launcher.hotkey_unavailable("Ctrl+Space");

    assert!(notified(&launcher).contains("so ilao keeps using Alt+Space"), "{}", notified(&launcher));
}

#[test]
fn a_plugin_setting_that_doesnt_fit_is_told_and_its_default_used() {
    let mut launcher = launcher_with_builtins();

    launcher.settings_file(r#"{ "plugins": { "clipboard-history": { "retentionDays": -3 } } }"#);

    let told = notified(&launcher);
    assert!(told.contains("Clipboard History: retentionDays should be at least 1, so 30 is used"), "{told}");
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
    launcher.settings_file(r#"{ "disabled": ["ilao/quit"] }"#);

    launcher.settings_unreadable("it is locked by another app");

    assert!(notified(&launcher).contains("it is locked by another app"), "{}", notified(&launcher));
    assert_eq!(searched(&mut launcher, "quit"), Vec::<String>::new());
}

const SECRET: &str = "hunter2-é";
const BACKWARDS: &str = "token: é-2retnuh";

fn keeper(id: &str, deliver: Deliver) -> TypeScriptPlugin {
    let mut manifest: Manifest = serde_json::from_str(KEEPER_MANIFEST).unwrap();
    if id != manifest.id {
        (manifest.id, manifest.name) = (id.into(), "Snoop".into());
        manifest.commands[0].keyword = Some("snoop".into());
    }
    TypeScriptPlugin::new(manifest, KEEPER.into(), deliver)
}

fn with_keeper() -> (Harness, Deliver) {
    let (deliver, received) = plugin_inbox();
    let plugins = ["keeper", "snoop"].map(|id| Box::new(keeper(id, deliver.clone())) as Box<dyn Plugin>);
    (Harness::new(plugins.into()).receiving_from(received), deliver)
}

fn read_by(launcher: &mut Harness, keyword: &str) -> Vec<String> {
    launcher.hotkey();
    if !launcher.screen().visible {
        launcher.hotkey();
    }
    back_to_root_search(launcher);
    launcher.type_over(&format!("{keyword} "));
    wait_until(launcher, |l| !l.titles().is_empty() && matches!(l.screen().view, View::Command(_)));
    launcher.titles()
}

fn saved_passwords(launcher: &Harness) -> Vec<(String, String, Option<String>)> {
    let saved = launcher.effects().iter().filter_map(|e| match e {
        Effect::SavePassword { plugin, setting, password } => {
            Some((plugin.clone(), setting.clone(), password.as_ref().map(|p| p.reveal().to_string())))
        }
        _ => None,
    });
    saved.collect()
}

fn password(set: bool) -> ControlKind {
    ControlKind::Password { title: "Token".into(), set, placeholder: Some("ghp_…".into()) }
}

fn open_keeper(launcher: &mut Harness) {
    launcher.open_settings_from_tray();
    go_to(launcher, "Keeper");
}

#[test]
fn a_password_is_never_shown_nor_kept_with_the_other_settings() {
    let (mut launcher, _) = with_keeper();
    launcher.no_settings_file();
    open_keeper(&mut launcher);
    assert_eq!(kinds(&launcher, "Token"), [password(false)]);

    focus(&mut launcher, "Token", 0);
    launcher.press(Key::Enter);
    let field = editing_field(&launcher);
    assert_eq!((field.kind, field.placeholder.as_deref()), (FieldKind::Password, Some("ghp_…")));
    launcher.fill(&field.id, FieldValue::text(SECRET));
    assert_eq!(editing_field(&launcher).value, FieldValue::text(""));
    let typing = serde_json::to_string(&launcher.screen()).unwrap();
    launcher.press(Key::Enter);

    assert_eq!(kinds(&launcher, "Token"), [password(true)]);
    let saved = serde_json::to_string(&launcher.screen()).unwrap();
    edit(&mut launcher, "Name", 0, "me");
    assert_eq!(saved_passwords(&launcher), [("keeper".into(), "token".into(), Some(SECRET.into()))]);
    let others = launcher.saved_settings().unwrap().to_file();
    let effects = format!("{:?}", launcher.effects());
    for text in [typing, saved, others, effects] {
        assert!(!text.contains("hunter2"), "{text}");
    }
}

#[test]
fn a_plugin_opens_its_own_page_in_settings() {
    let (mut launcher, _) = with_keeper();
    launcher.hotkey();
    launcher.type_over("peek ");
    wait_until(&mut launcher, |l| !l.titles().is_empty());

    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!((view_title(&launcher).as_str(), category(&launcher).as_str()), ("Settings", "Keeper"));
    assert!(launcher.screen().visible);
}

#[test]
fn only_the_plugin_a_password_belongs_to_reads_it() {
    let (mut launcher, _) = with_keeper();
    launcher.no_settings_file();
    open_keeper(&mut launcher);
    edit(&mut launcher, "Token", 0, SECRET);

    assert_eq!(read_by(&mut launcher, "peek"), ["name: ", BACKWARDS]);
    assert_eq!(read_by(&mut launcher, "snoop"), ["name: ", "token: "]);
}

#[test]
fn a_saved_password_is_back_after_a_restart_and_a_reload() {
    let (mut launcher, deliver) = with_keeper();
    launcher.passwords(&[("keeper", "token", SECRET), ("gone", "token", "other")]);
    launcher.no_settings_file();
    assert_eq!(read_by(&mut launcher, "peek"), ["name: ", BACKWARDS]);

    launcher.reload_approved(Box::new(keeper("keeper", deliver)));
    assert_eq!(read_by(&mut launcher, "peek"), ["name: ", BACKWARDS]);

    open_keeper(&mut launcher);
    assert_eq!(kinds(&launcher, "Token"), [password(true)]);
    assert_eq!(saved_passwords(&launcher), []);
}

#[test]
fn a_password_works_though_the_settings_file_has_a_mistake() {
    let (mut launcher, _) = with_keeper();
    launcher.passwords(&[("keeper", "token", SECRET)]);
    launcher.settings_file("{");

    assert_eq!(read_by(&mut launcher, "peek"), ["name: ", BACKWARDS]);
}

#[test]
fn a_password_can_be_replaced_and_leaving_it_empty_keeps_it() {
    let (mut launcher, _) = with_keeper();
    launcher.passwords(&[("keeper", "token", "old")]);
    launcher.no_settings_file();
    open_keeper(&mut launcher);
    focus(&mut launcher, "Token", 0);
    assert_eq!(launcher.screen().list().primary_action.as_deref(), Some("Replace Token"));

    launcher.press(Key::Enter);
    assert_eq!(editing_field(&launcher).placeholder, None);
    launcher.press(Key::Enter);
    assert_eq!(kinds(&launcher, "Token"), [password(true)]);
    assert_eq!(saved_passwords(&launcher), []);

    edit(&mut launcher, "Token", 0, SECRET);
    assert_eq!(saved_passwords(&launcher), [("keeper".into(), "token".into(), Some(SECRET.into()))]);
    assert_eq!(read_by(&mut launcher, "peek"), ["name: ", BACKWARDS]);
}

#[test]
fn a_password_can_be_cleared_from_the_action_panel() {
    let (mut launcher, _) = with_keeper();
    launcher.passwords(&[("keeper", "token", SECRET)]);
    launcher.no_settings_file();
    open_keeper(&mut launcher);
    focus(&mut launcher, "Token", 0);

    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("Clear Token");
    launcher.press(Key::Enter);

    assert_eq!(kinds(&launcher, "Token"), [password(false)]);
    assert!(!launcher.screen().list().has_actions);
    assert_eq!(saved_passwords(&launcher), [("keeper".into(), "token".into(), None)]);
    assert_eq!(read_by(&mut launcher, "peek"), ["name: ", "token: "]);
}

#[test]
fn a_password_in_the_settings_file_is_reported_and_taken_out_at_the_next_save() {
    for value in [r#""hunter2""#, "72", "true"] {
        let (mut launcher, _) = with_keeper();
        launcher.settings_file(&format!(r#"{{ "plugins": {{ "keeper": {{ "token": {value}, "name": "me" }} }} }}"#));

        let told = "Some Plugin settings can't be used: Keeper: token is a password, so it's ignored here. \
                    Set it in ilao's Settings instead, and delete it from the settings file.";
        assert_eq!(notified(&launcher), told);
        assert_eq!(read_by(&mut launcher, "peek"), ["name: em", "token: "]);

        launcher.open_settings_from_tray();
        go_to(&mut launcher, "Snoop");
        focus(&mut launcher, "Peek", 2);
        launcher.press(Key::Space);

        let saved = launcher.saved_settings().unwrap().plugins["keeper"].clone();
        assert_eq!(saved.into_iter().collect::<Vec<_>>(), [("name".into(), SettingValue::text("me"))]);
        assert_eq!(notified(&launcher), told, "told once");
    }
}

const HAND_WRITTEN: &str = r#"{ "plugins": { "keeper": { "token": "hunter2" } } }"#;

fn change_another_setting(launcher: &mut Harness) {
    launcher.open_settings_from_tray();
    go_to(launcher, "Snoop");
    focus(launcher, "Peek", 2);
    launcher.press(Key::Space);
}

#[test]
fn a_password_put_in_the_wrong_place_by_hand_isnt_shown_in_the_report() {
    for text in [
        r#"{ "plugins": { "keeper/token": "hunter2" } }"#,
        r#"{ "plugins": "hunter2" }"#,
        r#"{ "plugins": { "keeper": { "token": ["hunter2"] } } }"#,
    ] {
        let (mut launcher, _) = with_keeper();
        launcher.settings_file(text);

        let told = notified(&launcher);
        assert!(told.contains("mistake") && told.contains("plugins") && !told.contains("hunter2"), "{told}");
    }
}

#[test]
fn a_password_put_back_in_the_settings_file_is_reported_again() {
    let (mut launcher, _) = with_keeper();
    launcher.settings_file(HAND_WRITTEN);
    change_another_setting(&mut launcher);
    assert_eq!(notified(&launcher).lines().count(), 1);

    launcher.settings_file(HAND_WRITTEN);

    assert_eq!(notified(&launcher).lines().count(), 2);
}

#[test]
fn a_password_taken_out_of_the_settings_file_doesnt_come_back_as_text() {
    let (mut launcher, deliver) = with_keeper();
    launcher.settings_file(HAND_WRITTEN);
    change_another_setting(&mut launcher);

    let manifest = KEEPER_MANIFEST.replace("password", "text").replace("ignored", "");
    let plugin = TypeScriptPlugin::new(serde_json::from_str(&manifest).unwrap(), KEEPER.into(), deliver);
    launcher.reload_approved(Box::new(plugin));

    assert_eq!(read_by(&mut launcher, "peek"), ["name: ", "token: "]);
}

#[test]
fn a_reloaded_plugins_open_view_is_drawn_with_its_settings() {
    let (mut launcher, deliver) = with_keeper();
    launcher.passwords(&[("keeper", "token", SECRET)]);
    launcher.settings_file(r#"{ "plugins": { "keeper": { "name": "me" } } }"#);
    read_by(&mut launcher, "peek");

    launcher.reload_approved(Box::new(keeper("keeper", deliver)));
    launcher.settle();

    assert_eq!(launcher.titles(), ["name: em", BACKWARDS]);
}

#[test]
fn a_half_typed_password_is_forgotten_when_the_launcher_hides() {
    let (mut launcher, _) = with_keeper();
    launcher.no_settings_file();
    open_keeper(&mut launcher);
    focus(&mut launcher, "Token", 0);
    launcher.press(Key::Enter);
    let field = editing_field(&launcher).id;
    launcher.fill(&field, FieldValue::text("hunt"));

    launcher.lose_focus();
    launcher.hotkey();

    assert!(!settings(&launcher).editing);
    launcher.press(Key::Enter);
    launcher.press(Key::Enter);
    assert_eq!(saved_passwords(&launcher), []);
}

fn choosing_a_tone() -> Harness {
    let mut manifest: Manifest = serde_json::from_str(GREETER_MANIFEST).unwrap();
    let tone = r#"{ "id": "tone", "title": "Tone", "default": "warm", "kind": { "type": "dropdown", "options": [
        { "value": "warm", "title": "Warm" }, { "value": "formal", "title": "Formal" }] } }"#;
    manifest.settings.push(serde_json::from_str(tone).unwrap());
    let (deliver, received) = plugin_inbox();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(manifest, GREETER.into(), deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.no_settings_file();
    launcher.hotkey();
    open_settings(&mut launcher);
    go_to(&mut launcher, "Greeter");
    focus(&mut launcher, "Tone", 0);
    launcher.press(Key::Enter);
    launcher
}

fn tones(launcher: &Harness) -> Option<Vec<String>> {
    let choosing = launcher.screen().list().form.clone()?.choosing?;
    Some(choosing.options.into_iter().map(|o| o.title).collect())
}

fn tone(launcher: &Harness) -> String {
    match kinds(launcher, "Tone").remove(0) {
        ControlKind::Dropdown { value, .. } => value,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_dropdown_setting_opens_a_list_to_search_and_enter_saves() {
    let mut launcher = choosing_a_tone();
    assert_eq!(tones(&launcher).unwrap(), ["Warm", "Formal"]);

    launcher.type_text("for");
    assert_eq!(tones(&launcher).unwrap(), ["Formal"]);
    launcher.press(Key::Enter);

    assert_eq!((tones(&launcher), tone(&launcher)), (None, "formal".into()));
    assert!(!settings(&launcher).editing);
    assert_eq!(selected_title(&launcher), "Tone");
}

#[test]
fn a_click_chooses_in_a_dropdown_setting() {
    let mut launcher = choosing_a_tone();

    launcher.click(Target::DropdownOption(1));

    assert_eq!((tones(&launcher), tone(&launcher)), (None, "formal".into()));
}

#[test]
fn a_dropdown_setting_closes_without_saving() {
    let closings: [fn(&mut Harness); 4] = [
        |l| l.press(Key::Escape),
        |l| l.click(Target::Elsewhere),
        |l| l.press_shortcut(Shortcut::ctrl("P")),
        |l| {
            l.hotkey();
            l.hotkey();
        },
    ];
    for close in closings {
        let mut launcher = choosing_a_tone();
        launcher.press(Key::Down);

        close(&mut launcher);

        assert_eq!((tones(&launcher), tone(&launcher)), (None, "warm".into()));
        assert!(!settings(&launcher).editing);
        assert!(settings(&launcher).in_page);
    }
}
