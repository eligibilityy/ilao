mod common;

use common::launcher;
use ilao_core::{Appearance, Backdrop, Effect, testing::Harness};

#[test]
fn the_launcher_follows_windows_light_or_dark_mode() {
    let mut launcher = launcher();

    launcher.windows_appearance(Appearance::Light);
    let theme = launcher.screen().theme;
    assert_eq!(theme.appearance, Appearance::Light);
    assert_eq!(theme.colors.text, "#1b1b1f");
    assert_eq!(theme.backdrop, Backdrop::Solid);
    assert_eq!(theme.colors.backdrop, "#f3f3f1");

    launcher.windows_appearance(Appearance::Dark);
    let theme = launcher.screen().theme;
    assert_eq!(theme.appearance, Appearance::Dark);
    assert_eq!(theme.colors.text, "#f2f2f2");
    assert_eq!(theme.backdrop, Backdrop::Solid);
    assert_eq!(theme.colors.backdrop, "#1b1b1d");
    assert_eq!(theme.colors.selection, "#303034");
}

fn window_looks(launcher: &Harness) -> Vec<(Backdrop, Appearance)> {
    let effects = launcher.effects().iter();
    effects
        .filter_map(|e| match e {
            Effect::SetWindowLook { backdrop, appearance } => Some((*backdrop, *appearance)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_window_backdrop_is_set_at_startup_and_whenever_it_changes() {
    let mut launcher = launcher();

    launcher.windows_appearance(Appearance::Dark);
    assert_eq!(window_looks(&launcher), [(Backdrop::Solid, Appearance::Dark)]);

    launcher.windows_appearance(Appearance::Dark);
    launcher.hotkey();
    assert_eq!(window_looks(&launcher).len(), 1, "nothing changed");

    launcher.windows_appearance(Appearance::Light);
    assert_eq!(window_looks(&launcher)[1], (Backdrop::Solid, Appearance::Light));
}

#[test]
fn saving_the_active_theme_file_applies_it_and_fills_in_what_it_leaves_out() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Dark);

    launcher.themes_folder(&[(
        "dark.json",
        r##"{ "name": "Midnight", "appearance": "dark", "backdrop": "mica", "colors": { "accent": "#ff3366" } }"##,
    )]);

    let theme = launcher.screen().theme;
    assert_eq!(theme.colors.accent, "#ff3366");
    assert_eq!(theme.colors.text, "#f2f2f2", "from the built-in Dark Theme");
    assert_eq!(theme.colors.danger, "#ec5a5e", "from the built-in Dark Theme");
    assert_eq!(theme.backdrop, Backdrop::Mica);
    assert_eq!(window_looks(&launcher).last(), Some(&(Backdrop::Mica, Appearance::Dark)));
}

#[test]
fn only_the_theme_file_for_windows_current_mode_is_active() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Light);
    launcher.themes_folder(&[
        ("dark.json", r##"{ "name": "Midnight", "appearance": "dark", "colors": { "accent": "#ff3366" } }"##),
        ("light.json", r##"{ "name": "Paper", "appearance": "light", "colors": { "accent": "#118844" } }"##),
    ]);
    assert_eq!(launcher.screen().theme.colors.accent, "#118844");

    launcher.windows_appearance(Appearance::Dark);
    assert_eq!(launcher.screen().theme.colors.accent, "#ff3366");
}

#[test]
fn a_light_theme_file_fills_in_from_the_built_in_light_theme() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Dark);

    launcher.themes_folder(&[("dark.json", r#"{ "name": "Inverted", "appearance": "light" }"#)]);

    let theme = launcher.screen().theme;
    assert_eq!(theme.appearance, Appearance::Light);
    assert_eq!(theme.colors.text, "#1b1b1f");
    assert_eq!(theme.backdrop, Backdrop::Solid);
    assert_eq!(theme.colors.backdrop, "#f3f3f1");
}

fn messages(launcher: &Harness) -> Vec<String> {
    let effects = launcher.effects().iter();
    effects
        .filter_map(|e| match e {
            Effect::Notify { title, message } => Some(format!("{title}: {message}")),
            _ => None,
        })
        .collect()
}

#[test]
fn a_broken_theme_falls_back_to_the_default_and_says_what_is_wrong() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Dark);

    launcher.themes_folder(&[(
        "dark.json",
        r#"{ "name": "Oops", "appearance": "dark", "colors": { "accent": "red-ish" } }"#,
    )]);

    let theme = launcher.screen().theme;
    assert_eq!(theme.colors.accent, "#5b8def", "the built-in Dark Theme's");
    let messages = messages(&launcher);
    assert_eq!(messages.len(), 1);
    assert!(messages[0].contains("dark.json"), "names the file: {}", messages[0]);
    assert!(messages[0].contains("\"red-ish\" is not a color"), "says what's wrong: {}", messages[0]);
}

#[test]
fn a_theme_that_is_not_even_json_falls_back_too() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Light);

    launcher.themes_folder(&[("light.json", r#"{ "name": "Half-saved", "#)]);

    assert_eq!(launcher.screen().theme.colors.text, "#1b1b1f");
    assert_eq!(messages(&launcher).len(), 1);
}

#[test]
fn saving_the_same_mistake_again_does_not_repeat_the_message_but_a_new_one_does() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Dark);
    let broken = r#"{ "name": "Oops", "appearance": "dusk" }"#;

    launcher.themes_folder(&[("dark.json", broken)]);
    launcher.themes_folder(&[("dark.json", broken)]);
    assert_eq!(messages(&launcher).len(), 1);

    launcher.themes_folder(&[("dark.json", r#"{ "name": "Fixed", "appearance": "dark" }"#)]);
    launcher.themes_folder(&[("dark.json", broken)]);
    assert_eq!(messages(&launcher).len(), 2, "broken again after a fix");
}

#[test]
fn a_broken_theme_that_is_not_active_says_nothing() {
    let mut launcher = launcher();
    launcher.windows_appearance(Appearance::Dark);

    launcher.themes_folder(&[("light.json", "not json at all")]);

    assert_eq!(messages(&launcher), Vec::<String>::new());
}
