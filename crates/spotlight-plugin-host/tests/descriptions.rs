mod common;

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU, plugin_inbox};
use spotlight_plugin_host::builtin_plugins;

#[test]
fn every_built_in_plugin_and_command_says_what_it_does() {
    let (deliver, _received) = plugin_inbox();
    let plugins = builtin_plugins(
        Box::new(FakeCatalog::with(START_MENU)),
        Box::new(NoFiles),
        FakeDesktop::default().shared(),
        common::offline(),
        deliver,
    );

    let mut missing = vec![];
    for manifest in plugins.iter().map(|p| p.manifest()) {
        if manifest.description.as_deref().is_none_or(str::is_empty) {
            missing.push(manifest.name.clone());
        }
        for command in &manifest.commands {
            if command.description.as_deref().is_none_or(str::is_empty) {
                missing.push(format!("{} → {}", manifest.name, command.title));
            }
        }
    }
    assert!(missing.is_empty(), "without a description: {missing:#?}");
}
