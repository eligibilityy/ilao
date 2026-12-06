mod common;

use common::{FakeDesktop, launcher_plus, run};
use spotlight_core::{Effect, testing::Harness};
use spotlight_plugin_host::desktop_plugins;

fn toggled(dark: bool) -> Harness {
    let desktop = FakeDesktop::default();
    desktop.state().dark = dark;
    let mut launcher = launcher_plus(desktop_plugins(desktop.shared()));
    run(&mut launcher, "toggle dark mode");
    launcher
}

#[test]
fn light_mode_becomes_dark_and_a_hud_says_so() {
    let launcher = toggled(false);

    let effects = launcher.effects();
    let set = effects.iter().position(|e| *e == Effect::SetDarkMode { dark: true }).expect("set dark");
    let hud = effects.iter().position(|e| *e == Effect::Hud { message: "Dark mode on".into() }).expect("said so");
    assert!(set < hud);
    assert!(!launcher.screen().visible);
}

#[test]
fn dark_mode_becomes_light_and_a_hud_says_so() {
    let launcher = toggled(true);

    assert!(launcher.effects().contains(&Effect::SetDarkMode { dark: false }));
    assert!(launcher.effects().contains(&Effect::Hud { message: "Light mode on".into() }));
}
