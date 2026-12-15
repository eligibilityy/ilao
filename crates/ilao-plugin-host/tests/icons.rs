mod common;

use common::launcher_plus;
use ilao_core::{
    Color, Icon, Symbol,
    protocol::{CommandSpec, FallbackSpec, Manifest, Plugin, ResultSpec, RootSearchAnswer, RootSearchQuery},
    testing::Harness,
};

struct Declared(Manifest);

impl Plugin for Declared {
    fn manifest(&self) -> Manifest {
        self.0.clone()
    }
}

fn color(hex: &str) -> Color {
    hex.parse().unwrap()
}

fn symbol(symbol: Symbol) -> Option<Icon> {
    Some(Icon::Symbol { symbol, color: None, tile: None })
}

fn system(icon: Option<Icon>, color: Option<Color>, command_icon: Option<Icon>) -> Manifest {
    Manifest {
        id: "system".into(),
        name: "System".into(),
        icon,
        color,
        commands: vec![CommandSpec { icon: command_icon, ..CommandSpec::new("lock", "Lock Screen") }],
        ..Manifest::default()
    }
}

fn icon_of(manifest: Manifest, title: &str) -> Option<Icon> {
    let mut launcher: Harness = launcher_plus(vec![Box::new(Declared(manifest))]);
    launcher.hotkey();
    let list = launcher.screen().root_search().clone();
    list.results.into_iter().find(|r| r.title == title).expect(title).icon
}

#[test]
fn a_command_shows_its_own_symbol_on_its_plugins_colour() {
    let manifest = system(symbol(Symbol::Power), Some(color("#e5484d")), symbol(Symbol::Lock));

    let icon = icon_of(manifest, "Lock Screen");

    assert_eq!(icon, Some(Icon::Symbol { symbol: Symbol::Lock, color: Some(color("#e5484d")), tile: None }));
}

#[test]
fn a_command_without_an_icon_shows_its_plugins() {
    let manifest = system(symbol(Symbol::Power), Some(color("#e5484d")), None);

    let icon = icon_of(manifest, "Lock Screen");

    assert_eq!(icon, Some(Icon::Symbol { symbol: Symbol::Power, color: Some(color("#e5484d")), tile: None }));
}

#[test]
fn with_no_icon_anywhere_a_command_shows_its_plugins_first_letter() {
    let manifest = system(None, Some(color("#e5484d")), None);

    let icon = icon_of(manifest, "Lock Screen");

    assert_eq!(icon, Some(Icon::Letter { letter: "S".into(), color: color("#e5484d") }));
}

#[test]
fn a_plugin_without_a_colour_gets_the_same_one_from_the_palette_every_time() {
    let tile = || match icon_of(system(None, None, None), "Lock Screen") {
        Some(Icon::Letter { color, .. }) => color,
        other => panic!("{other:?}"),
    };

    assert_eq!(tile(), color("#12a594"));
    assert_eq!(tile(), tile());
}

#[test]
fn a_fallback_command_shows_its_own_icon() {
    let google = Icon::Brand { path: "M0 0h24v24H0z".into(), color: color("#4285f4") };
    let manifest = Manifest {
        id: "web".into(),
        name: "Web".into(),
        fallbacks: vec![FallbackSpec {
            id: "google".into(),
            title: "Search Google for {query}".into(),
            icon: Some(google.clone()),
            single_word: false,
        }],
        ..Manifest::default()
    };
    let mut launcher: Harness = launcher_plus(vec![Box::new(Declared(manifest))]);
    launcher.hotkey();
    launcher.type_text("zzz");

    let list = launcher.screen().root_search().clone();
    let row = list.results.into_iter().find(|r| r.title == "Search Google for zzz").expect("the fallback");
    assert_eq!(row.icon, Some(google));
}

struct Answering(Manifest, Option<Icon>);

impl Plugin for Answering {
    fn manifest(&self) -> Manifest {
        self.0.clone()
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(vec![ResultSpec { icon: self.1.clone(), ..ResultSpec::new("wifi", "Wi-Fi") }])
    }
}

fn result_icon(own: Option<Icon>) -> Option<Icon> {
    let manifest = Manifest { root_search: true, ..system(symbol(Symbol::Settings), Some(color("#0078d4")), None) };
    let mut launcher: Harness = launcher_plus(vec![Box::new(Answering(manifest, own))]);
    launcher.hotkey();
    launcher.type_text("wi-fi");
    let list = launcher.screen().root_search().clone();
    list.results.into_iter().find(|r| r.title == "Wi-Fi").expect("Wi-Fi").icon
}

#[test]
fn a_result_symbol_without_a_colour_takes_its_plugins() {
    assert_eq!(
        result_icon(symbol(Symbol::Search)),
        Some(Icon::Symbol { symbol: Symbol::Search, color: Some(color("#0078d4")), tile: None })
    );
}

#[test]
fn a_result_without_an_icon_shows_its_plugins() {
    assert_eq!(
        result_icon(None),
        Some(Icon::Symbol { symbol: Symbol::Settings, color: Some(color("#0078d4")), tile: None })
    );
}

#[test]
fn every_built_in_command_has_an_icon_of_its_own_plugins_choosing() {
    let mut launcher = common::launcher_with_builtins();
    launcher.hotkey();

    let list = launcher.screen().root_search().clone();
    let start = list.sections.iter().find(|s| s.title == "Commands").expect("Commands").start;
    let end = list.sections.iter().find(|s| s.start > start).map_or(list.results.len(), |s| s.start);
    let lettered: Vec<&str> = list.results[start..end]
        .iter()
        .filter(|r| matches!(r.icon, Some(Icon::Letter { .. }) | None))
        .map(|r| r.title.as_str())
        .collect();
    assert_eq!(lettered, Vec::<&str>::new());
}

#[test]
fn each_window_management_command_pictures_the_part_of_the_screen_it_fills() {
    let mut launcher = common::launcher_with_builtins();
    launcher.hotkey();
    let list = launcher.screen().root_search().clone();
    let symbol_of = |title: &str| match list.results.iter().find(|r| r.title == title).and_then(|r| r.icon.clone()) {
        Some(Icon::Symbol { symbol, .. }) => symbol,
        other => panic!("{title}: {other:?}"),
    };

    assert_eq!(symbol_of("Left Half"), Symbol::WindowLeftHalf);
    assert_eq!(symbol_of("Maximize"), Symbol::WindowMaximize);
    assert_eq!(symbol_of("Next Display"), Symbol::WindowNextDisplay);
    let titles = [
        "Left Half",
        "Right Half",
        "Top Half",
        "Bottom Half",
        "Maximize",
        "Almost Maximize",
        "Center",
        "Restore",
        "Next Display",
    ];
    let symbols: Vec<Symbol> = titles.iter().map(|t| symbol_of(t)).collect();
    assert!(symbols.iter().enumerate().all(|(i, s)| !symbols[..i].contains(s)), "{symbols:?}");
}
