mod common;

use common::{FakeDesktop, plugin_inbox};
use ilao_core::{
    Effect, Icon, Key, Shortcut, Symbol, Target, Toast,
    protocol::{Manifest, Permission},
    testing::Harness,
};
use ilao_plugin_host::typescript::{Options, TypeScriptPlugin};

const MANIFEST: &str = include_str!("plugins/opener/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/opener.js"));

fn opened(desktop: &FakeDesktop, permissions: &[Permission]) -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest = Manifest { permissions: permissions.to_vec(), ..serde_json::from_str(MANIFEST).unwrap() };
    let options = Options { desktop: Some(desktop.shared()), ..Options::default() };
    let plugin = TypeScriptPlugin::with_options(manifest, SOURCE.into(), deliver, options);
    let mut launcher = Harness::new(vec![Box::new(plugin)]).receiving_from(received);
    launcher.hotkey();
    launcher.type_text("links ");
    launcher.wait_for_answer();
    launcher
}

fn run(launcher: &mut Harness, link: usize, action: &str) {
    launcher.click(Target::Result(link));
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text(action);
    launcher.press(Key::Enter);
    launcher.settle();
}

fn targets(launcher: &Harness) -> Vec<String> {
    let target = |e: &Effect| if let Effect::Open { target } = e { Some(target.clone()) } else { None };
    launcher.effects().iter().filter_map(target).collect()
}

fn read(text: Option<&str>, permissions: &[Permission]) -> Option<Toast> {
    let desktop = FakeDesktop::default();
    desktop.state().clipboard = text.map(Into::into);
    let mut launcher = opened(&desktop, permissions);
    run(&mut launcher, 0, "Read Clipboard");
    launcher.screen().toast
}

#[test]
fn open_actions_bring_a_title_and_an_icon_that_props_replace() {
    let mut launcher = opened(&FakeDesktop::default(), &[Permission::Open]);

    launcher.press_shortcut(Shortcut::ctrl("K"));

    let panel = launcher.screen().action_panel.expect("the Action Panel is open");
    let drawn: Vec<_> = panel.actions.iter().take(3).map(|a| (a.title.as_str(), a.icon.clone().unwrap())).collect();
    let symbol = |symbol| Icon::Symbol { symbol, color: None, tile: None };
    assert_eq!(
        drawn,
        [
            ("Open in Browser", symbol(Symbol::Globe)),
            ("Open", symbol(Symbol::ExternalLink)),
            ("Open Notes", symbol(Symbol::File)),
        ]
    );
}

#[test]
fn open_opens_any_target_and_hides_the_launcher() {
    let mut launcher = opened(&FakeDesktop::default(), &[Permission::Open]);

    run(&mut launcher, 3, "Open Notes");

    assert_eq!(targets(&launcher), [r"C:\notes.txt"]);
    assert!(!launcher.screen().visible);
}

#[test]
fn open_in_browser_opens_http_and_https_addresses() {
    for (link, address) in [(0, "https://example.test/"), (1, "HTTP://example.test/")] {
        let mut launcher = opened(&FakeDesktop::default(), &[Permission::Open]);
        run(&mut launcher, link, "Open in Browser");
        assert_eq!(targets(&launcher), [address]);
    }
}

#[test]
fn open_in_browser_refuses_any_other_address() {
    for link in 2..=5 {
        let mut launcher = opened(&FakeDesktop::default(), &[Permission::Open]);
        let address = launcher.screen().list().results[link].title.clone();

        run(&mut launcher, link, "Open in Browser");

        assert_eq!(targets(&launcher), [""; 0]);
        let problem = format!("Error: Action.OpenInBrowser only opens http and https addresses, not \"{address}\"");
        assert_eq!(launcher.screen().toast, Some(Toast::problem("Opener failed", &problem)));
    }
}

#[test]
fn open_actions_need_the_open_permission() {
    for action in ["Open in Browser", "Open Notes"] {
        let mut launcher = opened(&FakeDesktop::default(), &[Permission::ClipboardRead]);

        run(&mut launcher, 0, action);

        assert_eq!(targets(&launcher), [""; 0]);
        let missing = Toast::problem("Opener failed", "Error: missing Permission: open");
        assert_eq!(launcher.screen().toast, Some(missing));
    }
}

#[test]
fn a_plugin_reads_the_clipboards_current_text() {
    let toast = read(Some("héllo\r\n"), &[Permission::ClipboardRead]);

    assert_eq!(toast, Some(Toast::done(r#"Read "héllo\r\n""#, "")));
}

#[test]
fn reading_a_clipboard_without_text_gives_nothing() {
    assert_eq!(read(None, &[Permission::ClipboardRead]), Some(Toast::done("Nothing", "")));
}

#[test]
fn reading_the_clipboard_needs_its_own_permission() {
    let toast = read(Some("secret"), &[Permission::Open, Permission::ClipboardWrite, Permission::Paste]);

    assert_eq!(toast, Some(Toast::problem("Opener failed", "Error: missing Permission: clipboard-read")));
}

#[test]
fn a_busy_clipboard_is_a_failure_rather_than_nothing() {
    let desktop = FakeDesktop::default();
    desktop.state().clipboard_busy = true;
    let mut launcher = opened(&desktop, &[Permission::ClipboardRead]);

    run(&mut launcher, 0, "Read Clipboard");

    let busy = Toast::problem("Opener failed", "Error: the clipboard is busy with another app");
    assert_eq!(launcher.screen().toast, Some(busy));
}
