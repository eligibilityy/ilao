mod common;

use common::{FakeCatalog, launcher_with, run};
use spotlight_core::testing::Harness;

fn search(launcher: &mut Harness, query: &str) -> Vec<String> {
    launcher.hotkey();
    launcher.type_over(query);
    let titles = launcher.titles();
    launcher.type_over("");
    launcher.hotkey();
    titles
}

fn run_times(launcher: &mut Harness, query: &str, times: usize) {
    for _ in 0..times {
        run(launcher, query);
    }
}

#[test]
fn an_exact_title_beats_a_more_used_row_that_only_starts_with_it() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    run_times(&mut launcher, "paint 3d", 10);

    assert_eq!(search(&mut launcher, "paint"), ["Paint", "Paint 3D"]);
}

#[test]
fn rows_that_both_start_a_word_with_the_query_are_ordered_by_use() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Code Runner", "Visual Studio Code"]));
    run_times(&mut launcher, "visual", 1);

    assert_eq!(search(&mut launcher, "code"), ["Visual Studio Code", "Code Runner"]);
}

#[test]
fn a_word_start_beats_a_scattered_match_however_often_it_was_used() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Tetris Remake", "Windows Terminal"]));
    run_times(&mut launcher, "tetris", 30);

    assert_eq!(search(&mut launcher, "term")[0], "Windows Terminal");
}
