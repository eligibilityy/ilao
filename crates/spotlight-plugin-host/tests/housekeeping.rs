mod common;

use common::launcher;
use spotlight_core::Key;
use spotlight_core::{AppFolder, Effect};

#[test]
fn the_folder_commands_open_their_folders_and_hide_the_launcher() {
    for (title, folder) in [("Open Themes Folder", AppFolder::Themes), ("Open Plugins Folder", AppFolder::Plugins)] {
        let mut launcher = launcher();
        launcher.hotkey();
        launcher.type_text(&title[..9]);
        assert!(launcher.titles().contains(&title.to_string()), "{title} in {:?}", launcher.titles());

        launcher.type_over(title);
        launcher.press(Key::Enter);

        assert!(launcher.effects().contains(&Effect::OpenFolder { folder }), "{title}: {:?}", launcher.effects());
        assert!(!launcher.screen().visible, "{title} hides the launcher");
    }
}
