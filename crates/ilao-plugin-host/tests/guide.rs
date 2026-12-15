mod common;

use std::{fs, path::Path, process::Command};

use common::{FakeCatalog, START_MENU, plugin_inbox};
use ilao_core::{
    Effect, Key, Shortcut,
    protocol::{FieldValue, Manifest},
    testing::Harness,
};
use ilao_plugin_host::{rust_plugins, typescript::TypeScriptPlugin};

#[test]
fn the_guides_examples_build_and_its_first_plugin_works() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/api/check-guide.ts");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("guide");
    let checked = Command::new("bun").arg(script).arg(&out).output().expect("Bun on the PATH");
    assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stderr));

    let read = |file: &str| fs::read_to_string(out.join("first-plugin").join(file)).unwrap();
    let manifest: Manifest = serde_json::from_str(&read("manifest.json")).unwrap();
    let (deliver, received) = plugin_inbox();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(manifest, read("index.js"), deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher.type_text("read ");
    launcher.settle();
    assert_eq!(launcher.screen().list().empty.as_ref().expect("an Empty View").title, "Nothing to read");

    launcher.press(Key::Enter);
    launcher.settle();
    let submit = |launcher: &mut Harness| {
        launcher.press_shortcut(Shortcut::ctrl("Enter"));
        launcher.settle();
    };
    launcher.fill("url", FieldValue::text("lucide.dev"));
    submit(&mut launcher);
    let form = launcher.screen().list().form.clone().expect("still the Form");
    assert_eq!(form.fields[0].error.as_deref(), Some("Enter an address starting with https://"));

    launcher.fill("url", FieldValue::text("https://lucide.dev"));
    launcher.fill("title", FieldValue::text("Lucide"));
    submit(&mut launcher);
    assert_eq!(launcher.titles(), ["Lucide"]);

    submit(&mut launcher);
    assert!(launcher.screen().list().results[0].done);

    launcher.press_shortcut(Shortcut::ctrl_shift("X"));
    launcher.press(Key::Enter);
    launcher.settle();
    assert_eq!(launcher.titles(), [""; 0]);

    launcher.press(Key::Enter);
    launcher.settle();
    launcher.fill("url", FieldValue::text("https://lucide.dev"));
    submit(&mut launcher);
    launcher.press(Key::Enter);
    launcher.settle();
    assert!(launcher.effects().contains(&Effect::Open { target: "https://lucide.dev".into() }));
}
