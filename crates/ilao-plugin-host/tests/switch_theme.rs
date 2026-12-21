mod common;

use common::launcher;
use ilao_core::{Accessory, Appearance, Effect, Icon, Key, Shortcut, testing::Harness, theme};

fn with_themes() -> Harness {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.windows_appearance(Appearance::Dark);
    let themes: Vec<_> = theme::SHIPPED.into_iter().chain(theme::EXTRA).collect();
    launcher.themes_folder(&themes);
    launcher.hotkey();
    launcher
}

fn switching() -> Harness {
    let mut launcher = with_themes();
    open(&mut launcher);
    launcher
}

fn open(launcher: &mut Harness) {
    launcher.type_over("switch theme");
    launcher.press(Key::Enter);
}

fn accent(launcher: &Harness) -> String {
    launcher.screen().theme.colors.accent
}

fn accent_of(file: &str) -> String {
    let (_, text) = theme::SHIPPED.into_iter().chain(theme::EXTRA).find(|(name, _)| *name == file).unwrap();
    theme::from_file(text).unwrap().colors.accent
}

fn act(launcher: &mut Harness, action: &str) {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let panel = launcher.screen().action_panel.expect("the panel");
    let at = panel.actions.iter().position(|a| a.title == action).unwrap_or_else(|| panic!("{:?}", panel.actions));
    for _ in panel.selected.unwrap_or(0)..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
}

fn offered(launcher: &mut Harness) -> Vec<String> {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let actions = launcher.screen().action_panel.expect("the panel").actions;
    launcher.press(Key::Escape);
    actions.into_iter().map(|a| a.title).collect()
}

#[test]
fn opening_it_changes_nothing_and_moving_tries_themes_on() {
    let mut launcher = switching();
    assert_eq!(launcher.titles()[0], "Follow Windows");
    let row = launcher.screen().list().results[0].clone();
    assert_eq!(row.accessories, [Accessory::Tag { text: "Current".into(), color: None }]);
    assert_eq!(accent(&launcher), accent_of("dark.json"));

    launcher.type_text("nord");
    assert_eq!(launcher.titles(), ["Nord"]);
    assert_eq!(accent(&launcher), accent_of("nord.json"));
    assert_eq!(launcher.saved_settings(), None);

    launcher.press(Key::Escape);
    launcher.press(Key::Escape);
    assert_eq!(accent(&launcher), accent_of("dark.json"), "Esc puts it back");
    assert_eq!(launcher.saved_settings(), None);
}

fn swatches(launcher: &Harness, title: &str) -> Vec<String> {
    let results = launcher.screen().list().results.clone();
    match results.into_iter().find(|r| r.title == title).unwrap().icon {
        Some(Icon::Theme { themes }) => themes.into_iter().map(|t| t.accent).collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_theme_shows_its_own_colors_and_follow_windows_the_two_it_uses() {
    let mut launcher = with_themes();
    launcher.settings_file(r#"{ "darkTheme": "nord" }"#);
    open(&mut launcher);

    assert_eq!(swatches(&launcher, "Gruvbox Dark"), [accent_of("gruvbox-dark.json")]);
    assert_eq!(swatches(&launcher, "Follow Windows"), [accent_of("light.json"), accent_of("nord.json")]);
}

#[test]
fn enter_uses_the_theme_and_goes_back() {
    let mut launcher = switching();
    launcher.type_text("nord");
    launcher.press(Key::Enter);

    assert_eq!(launcher.saved_settings().unwrap().theme.as_deref(), Some("nord"));
    assert_eq!(accent(&launcher), accent_of("nord.json"));
    assert!(launcher.screen().visible);
    open(&mut launcher);
    assert_eq!(launcher.titles()[0], "Nord", "the current one comes first");
}

#[test]
fn following_windows_uses_the_theme_chosen_for_each_mode() {
    let mut launcher = switching();
    launcher.type_text("nord");
    act(&mut launcher, "Use as Dark Theme");
    assert_eq!(accent(&launcher), accent_of("nord.json"));
    open(&mut launcher);
    launcher.type_text("dawn");
    act(&mut launcher, "Use as Light Theme");
    assert_eq!(accent(&launcher), accent_of("nord.json"), "Windows is still dark");

    let saved = launcher.saved_settings().unwrap();
    assert_eq!((saved.theme, saved.light_theme.as_deref()), (None, Some("rose-pine-dawn")));
    assert_eq!(saved.dark_theme.as_deref(), Some("nord"));
    launcher.windows_appearance(Appearance::Light);
    assert_eq!(accent(&launcher), accent_of("rose-pine-dawn.json"));

    open(&mut launcher);
    let follow = launcher.screen().list().results[0].clone();
    assert_eq!(follow.subtitle, "Rosé Pine Dawn or Nord, to match Windows");
}

#[test]
fn choosing_a_theme_for_a_mode_follows_windows_again_and_ilaos_own_leaves_the_file() {
    let mut launcher = with_themes();
    launcher.settings_file(r#"{ "theme": "nord", "darkTheme": "Nord" }"#);
    open(&mut launcher);
    assert!(offered(&mut launcher).contains(&"Use as Dark Theme".into()), "it isn't followed yet");
    launcher.type_text("dark");
    while launcher.screen().list().results[launcher.screen().list().selected.unwrap()].title != "Dark" {
        launcher.press(Key::Down);
    }
    act(&mut launcher, "Use as Dark Theme");

    let saved = launcher.saved_settings().unwrap();
    assert_eq!((saved.theme, saved.dark_theme), (None, None));
    assert_eq!(accent(&launcher), accent_of("dark.json"));
}

#[test]
fn a_missing_theme_for_a_mode_falls_back_and_says_so() {
    let mut launcher = with_themes();
    launcher.settings_file(r#"{ "darkTheme": "gone" }"#);
    assert_eq!(accent(&launcher), accent_of("dark.json"));
    let said = |e: &Effect| matches!(e, Effect::Notify { message, .. } if message.contains("gone.json isn't in"));
    assert!(launcher.effects().iter().any(said), "{:?}", launcher.effects());
}

fn channels(color: &str) -> [f64; 3] {
    let part = |at: usize| u8::from_str_radix(&color[at..at + 2], 16).unwrap() as f64;
    if color.starts_with('#') {
        return [part(1), part(3), part(5)];
    }
    let parts: Vec<f64> =
        color.trim_start_matches("rgba(").trim_end_matches(')').split(", ").map(|p| p.parse().unwrap()).collect();
    [parts[0], parts[1], parts[2]]
}

fn contrast(ink: &str, paper: &str) -> f64 {
    let over = channels(paper);
    let alpha = ink
        .strip_prefix("rgba(")
        .map_or(1.0, |c| c.trim_end_matches(')').rsplit(", ").next().unwrap().parse().unwrap());
    let ink = channels(ink);
    let mixed = [0, 1, 2].map(|i| ink[i] * alpha + over[i] * (1.0 - alpha));
    let light = |[r, g, b]: [f64; 3]| {
        let linear = |c: f64| {
            let c = c / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) + 0.05
    };
    let (a, b) = (light(mixed), light(over));
    a.max(b) / a.min(b)
}

#[test]
fn every_theme_ilao_comes_with_is_readable() {
    let mut faint = vec![];
    for (file, text) in theme::SHIPPED.into_iter().chain(theme::EXTRA) {
        let c = theme::from_file(text).unwrap().colors;
        let pairs = [
            ("text", &c.text, &c.background, 4.5),
            ("text on a selected row", &c.text, &c.selection, 3.8),
            ("secondary text", &c.text_secondary, &c.background, 3.6),
            ("secondary text on a selected row", &c.text_secondary, &c.selection, 3.2),
            ("accent", &c.accent, &c.background, 3.0),
            ("danger", &c.danger, &c.background, 3.0),
        ];
        for (what, ink, paper, least) in pairs {
            let found = contrast(ink, paper);
            if found < least {
                faint.push(format!("{file}: {what} is {found:.2}, not {least}"));
            }
        }
    }
    assert!(faint.is_empty(), "{faint:#?}");
}
