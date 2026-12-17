mod common;

use common::{AppData, launcher_with_builtins, wait_until};
use ilao_core::{
    Accessory, Effect, Icon, Key, Shortcut, Symbol, ToastKind, View, protocol::FieldValue, testing::Harness,
};

const SEED_MANIFEST: &str = r#"{ "id": "reminders", "name": "Seed", "apiVersion": 1,
    "commands": [{ "id": "seed", "title": "Seed" }] }"#;

fn seeded(test: &str, reminders: &str) -> (AppData, Harness) {
    let app_data = AppData::new(&format!("reminders-{test}"));
    let source = format!(
        r#"const day = (days) => {{
            const at = new Date();
            at.setDate(at.getDate() + days);
            const two = (n) => String(n).padStart(2, "0");
            return `${{at.getFullYear()}}-${{two(at.getMonth() + 1)}}-${{two(at.getDate())}}`;
        }};
        const daysAgo = (days) => Date.now() - days * 24 * 60 * 60 * 1000;
        export default {{ commands: {{ seed: () => {{
            const seeds = {reminders};
            const all = seeds.map((r, i) => ({{ id: `r${{i}}`, created: i, ...r }}));
            __ilao.storageSet("reminders", JSON.stringify(all));
            __ilao.hud("Seeded");
        }} }} }};"#
    );
    app_data.add("seed", SEED_MANIFEST, &source);
    let (mut launcher, problems) = app_data.start();
    assert_eq!(problems, [] as [String; 0]);
    launcher.type_text("seed");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
    app_data.remove("seed");
    let mut launcher = app_data.start().0;
    open(&mut launcher);
    (app_data, launcher)
}

fn open(launcher: &mut Harness) {
    launcher.type_over("rem ");
    launcher.settle();
}

fn opened() -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    open(&mut launcher);
    launcher
}

fn sections(launcher: &Harness) -> Vec<(String, Vec<String>)> {
    let list = launcher.screen();
    let list = list.list();
    let ends = list.sections.iter().skip(1).map(|s| s.start).chain([list.results.len()]);
    let titles = |from: usize, to: usize| list.results[from..to].iter().map(|r| r.title.clone()).collect();
    list.sections.iter().zip(ends).map(|(s, end)| (s.title.clone(), titles(s.start, end))).collect()
}

fn section(title: &str, reminders: &[&str]) -> (String, Vec<String>) {
    (title.into(), reminders.iter().map(|r| r.to_string()).collect())
}

fn accessories_of(launcher: &Harness, title: &str) -> Vec<String> {
    let screen = launcher.screen();
    let row = screen.list().results.iter().find(|r| r.title == title).expect("the reminder");
    let texts = row.accessories.iter().map(|a| match a {
        Accessory::Text { text } | Accessory::Tag { text, .. } => text.clone(),
        other => panic!("{other:?}"),
    });
    texts.collect()
}

fn selected(launcher: &Harness) -> String {
    launcher.titles()[launcher.screen().list().selected.expect("a selected row")].clone()
}

fn in_form(launcher: &Harness) -> bool {
    launcher.screen().list().form.is_some()
}

fn toast(launcher: &Harness) -> Option<(ToastKind, String)> {
    launcher.screen().toast.map(|t| (t.kind, t.title))
}

fn huds(launcher: &Harness) -> Vec<String> {
    let huds = launcher.effects().iter().filter_map(|e| match e {
        Effect::Hud { message, .. } => Some(message.clone()),
        _ => None,
    });
    huds.collect()
}

#[test]
fn with_no_reminders_it_says_how_to_add_one() {
    let launcher = opened();

    let empty = launcher.screen().list().empty.clone().expect("an empty View");
    assert_eq!(
        (empty.title.as_str(), empty.description.as_str()),
        ("No reminders", "Type one and press Enter to add it")
    );
}

#[test]
fn typing_in_the_view_and_pressing_enter_adds_a_reminder() {
    let mut launcher = opened();
    launcher.type_over("Buy milk");
    launcher.settle();
    assert_eq!(launcher.titles(), ["Add Reminder \"Buy milk\""]);

    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(sections(&launcher), [section("No Date", &["Buy milk"])]);
    assert_eq!(launcher.screen().list().query, "");
    assert_eq!(toast(&launcher), Some((ToastKind::Done, "Reminder added".into())));
}

#[test]
fn adding_is_offered_below_open_reminders_that_match_but_above_finished_ones() {
    let (_data, mut launcher) = seeded(
        "match",
        r#"[{ title: "Buy milk" }, { title: "Call Ada" }, { title: "Milk the cow", doneAt: daysAgo(1) }]"#,
    );

    launcher.type_over("milk");
    launcher.settle();
    assert_eq!(launcher.titles(), ["Buy milk", "Add Reminder \"milk\"", "Milk the cow"]);

    launcher.type_over("milk the cow");
    launcher.settle();
    launcher.press(Key::Enter);
    launcher.settle();
    let open = section("No Date", &["Buy milk", "Call Ada", "milk the cow"]);
    assert_eq!(sections(&launcher), [open, section("Done", &["Milk the cow"])]);
}

#[test]
fn enter_right_after_typing_waits_for_the_new_rows() {
    let (_data, mut launcher) = seeded("quick", r#"[{ title: "Buy milk" }]"#);

    launcher.type_over("Call Ada");
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(sections(&launcher), [section("No Date", &["Buy milk", "Call Ada"])]);
}

#[test]
fn a_waiting_enter_is_forgotten_when_the_user_types_on_or_hides() {
    for hides in [false, true] {
        let (_data, mut launcher) = seeded(&format!("typed-on-{hides}"), r#"[{ title: "Buy milk" }]"#);
        launcher.type_over("Call");
        launcher.press(Key::Enter);
        if hides {
            launcher.lose_focus();
            launcher.hotkey();
        } else {
            launcher.type_over("Call Ada");
        }
        launcher.settle();

        launcher.type_over("");
        launcher.settle();
        assert_eq!(launcher.titles(), ["Buy milk"]);
    }
}

#[test]
fn a_second_enter_doesnt_act_on_the_view_the_first_one_opened() {
    let (_data, mut launcher) = seeded("double", r#"[{ title: "Buy milk" }]"#);
    launcher.press(Key::Escape);
    launcher.type_over("reminders");
    launcher.settle();
    launcher.press(Key::Enter);
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(sections(&launcher), [section("No Date", &["Buy milk"])]);
}

#[test]
fn the_shortcut_for_adding_works_in_the_empty_view_too() {
    let mut launcher = opened();

    launcher.press_shortcut(Shortcut::ctrl("N"));

    wait_until(&mut launcher, in_form);
}

#[test]
fn the_fallback_command_adds_what_was_typed_and_says_so() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("  Water the plants ");
    launcher.settle();
    let at = launcher.titles().iter().position(|t| t.starts_with("Add Reminder")).expect("the Fallback Command");
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(huds(&launcher), ["Reminder added: Water the plants"]);
    launcher.hotkey();
    open(&mut launcher);
    assert_eq!(launcher.titles(), ["Water the plants"]);
}

#[test]
fn the_add_reminder_command_asks_what_to_do_beside_the_search() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("Add Reminder");
    launcher.settle();
    launcher.press(Key::Enter);
    assert_eq!(huds(&launcher), [] as [String; 0]);

    launcher.fill("title", FieldValue::text(" Water the plants "));
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(huds(&launcher), ["Reminder added: Water the plants"]);
}

#[test]
fn reminders_are_grouped_by_day_and_sorted_by_date_then_priority() {
    let (_data, launcher) = seeded(
        "grouped",
        r#"[
            { title: "someday" },
            { title: "next week", due: day(7) },
            { title: "tomorrow, low", due: day(1), priority: "low" },
            { title: "tomorrow, high", due: day(1), priority: "high" },
            { title: "today" , due: day(0) },
            { title: "today, medium", due: day(0), priority: "medium" },
            { title: "yesterday", due: day(-1) },
            { title: "long ago", due: "2020-02-29" },
            { title: "finished first", doneAt: daysAgo(2) },
            { title: "finished last", doneAt: daysAgo(1), due: day(-5) },
            { title: "someday, high", priority: "high" },
        ]"#,
    );

    assert_eq!(
        sections(&launcher),
        [
            section("Overdue", &["long ago", "yesterday"]),
            section("Today", &["today, medium", "today"]),
            section("Upcoming", &["tomorrow, high", "tomorrow, low", "next week"]),
            section("No Date", &["someday, high", "someday"]),
            section("Done", &["finished last", "finished first"]),
        ]
    );
    assert_eq!(accessories_of(&launcher, "long ago"), ["Sat 29 Feb 2020"]);
    assert_eq!(accessories_of(&launcher, "yesterday"), ["Yesterday"]);
    assert_eq!(accessories_of(&launcher, "tomorrow, high"), ["High", "Tomorrow"]);
    assert_eq!(accessories_of(&launcher, "today, medium"), ["Medium"]);
    assert_eq!(accessories_of(&launcher, "someday"), [] as [String; 0]);
}

#[test]
fn enter_ticks_a_reminder_off_and_brings_it_back() {
    let (_data, mut launcher) = seeded("tick", r#"[{ title: "one" }, { title: "two" }, { title: "three" }]"#);
    launcher.press(Key::Down);
    assert_eq!(selected(&launcher), "two");

    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(sections(&launcher), [section("No Date", &["one", "three"]), section("Done", &["two"])]);
    assert_eq!(selected(&launcher), "three");
    assert_eq!(toast(&launcher), Some((ToastKind::Done, "Reminder done".into())));

    launcher.press(Key::Down);
    launcher.press(Key::Enter);
    launcher.settle();
    assert_eq!(sections(&launcher), [section("No Date", &["one", "two", "three"])]);
}

#[test]
fn a_finished_reminder_is_deleted_after_30_days() {
    let (data, launcher) = seeded(
        "expired",
        r#"[{ title: "old", doneAt: daysAgo(31) }, { title: "recent", doneAt: daysAgo(29) }, { title: "open" }]"#,
    );

    assert_eq!(launcher.titles(), ["open", "recent"]);
    let saved = std::fs::read_to_string(data.folder("plugin-data").join("reminders").join("storage.json")).unwrap();
    assert!(saved.contains("recent") && !saved.contains("old"), "{saved}");
}

#[test]
fn a_form_adds_a_reminder_with_a_date_and_a_priority() {
    let mut launcher = opened();
    launcher.type_over("Renew passport");
    launcher.settle();
    launcher.press_shortcut(Shortcut::ctrl("N"));
    wait_until(&mut launcher, in_form);
    let form = launcher.screen().list().form.clone().unwrap();
    assert_eq!(form.fields[0].value, FieldValue::text("Renew passport"));

    launcher.fill("due", FieldValue::text("2999-01-02"));
    launcher.fill("priority", FieldValue::text("high"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.settle();

    assert!(!in_form(&launcher));
    assert_eq!(sections(&launcher), [section("Upcoming", &["Renew passport"])]);
    assert_eq!(accessories_of(&launcher, "Renew passport"), ["High", "Wed 2 Jan 2999"]);
    assert_eq!(launcher.screen().list().query, "");
}

#[test]
fn a_reminder_needs_a_title() {
    let mut launcher = opened();
    launcher.press(Key::Enter);
    wait_until(&mut launcher, in_form);

    launcher.fill("title", FieldValue::text("  "));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.settle();

    let form = launcher.screen().list().form.clone().expect("still the Form");
    assert_eq!(form.fields[0].error.as_deref(), Some("Enter what to remember"));
}

#[test]
fn editing_starts_from_the_reminder_and_can_clear_its_date() {
    let (_data, mut launcher) = seeded("edit", r#"[{ title: "one", due: day(0), priority: "low" }, { title: "two" }]"#);
    launcher.press_shortcut(Shortcut::ctrl("E"));
    wait_until(&mut launcher, in_form);
    let form = launcher.screen().list().form.clone().unwrap();
    assert_eq!(
        (form.fields[0].value.clone(), form.fields[2].value.clone()),
        (FieldValue::text("one"), FieldValue::text("low"))
    );

    launcher.fill("title", FieldValue::text("first"));
    launcher.fill("due", FieldValue::text(""));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.settle();

    assert_eq!(sections(&launcher), [section("No Date", &["first", "two"])]);
    assert_eq!(selected(&launcher), "first");
}

#[test]
fn deleting_a_reminder_asks_first() {
    let (_data, mut launcher) = seeded("delete", r#"[{ title: "one" }, { title: "two" }]"#);

    launcher.press_shortcut(Shortcut::ctrl_shift("X"));
    assert_eq!(launcher.screen().confirmation.unwrap().title, "Delete \"one\"?");
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(launcher.titles(), ["two"]);
}

#[test]
fn clearing_done_reminders_asks_first_and_keeps_the_open_ones() {
    let (_data, mut launcher) = seeded(
        "clear",
        r#"[{ title: "open" }, { title: "one", doneAt: daysAgo(1) }, { title: "two", doneAt: daysAgo(2) }]"#,
    );
    launcher.type_over("one");
    launcher.settle();

    launcher.press_shortcut(Shortcut::ctrl_shift("D"));
    assert_eq!(launcher.screen().confirmation.unwrap().title, "Clear 2 done reminders?");
    launcher.press(Key::Escape);
    assert_eq!(launcher.titles(), ["Add Reminder \"one\"", "one"]);

    launcher.press_shortcut(Shortcut::ctrl_shift("D"));
    launcher.press(Key::Enter);
    launcher.settle();
    assert_eq!(toast(&launcher), Some((ToastKind::Done, "Done reminders cleared".into())));

    launcher.type_over("");
    launcher.settle();
    assert_eq!(sections(&launcher), [section("No Date", &["open"])]);

    launcher.press_shortcut(Shortcut::ctrl_shift("D"));
    assert_eq!(launcher.screen().confirmation, None);
}

#[test]
fn reminders_stay_out_of_root_search() {
    let (_data, mut launcher) = seeded("root", r#"[{ title: "Buy milk" }]"#);
    launcher.press(Key::Escape);
    assert!(matches!(launcher.screen().view, View::RootSearch(_)));

    launcher.type_over("milk");
    launcher.settle();

    assert!(!launcher.titles().contains(&"Buy milk".to_string()));
}

#[test]
fn a_reminders_icon_is_its_state_without_a_tile() {
    let (_data, mut launcher) =
        seeded("icons", r#"[{ title: "open" }, { title: "opened before", doneAt: daysAgo(1) }]"#);
    launcher.type_over("open");
    launcher.settle();

    let icon = |title: &str| {
        let screen = launcher.screen();
        screen.list().results.iter().find(|r| r.title == title).and_then(|r| r.icon.clone()).expect("an icon")
    };
    assert_eq!(icon("open"), Icon::Symbol { symbol: Symbol::Circle, color: None, tile: Some(false) });
    assert!(matches!(
        icon("opened before"),
        Icon::Symbol { symbol: Symbol::CircleCheckFilled, color: Some(_), tile: Some(false) }
    ));
    assert!(matches!(icon("Add Reminder \"open\""), Icon::Symbol { symbol: Symbol::Plus, color: Some(_), tile: None }));
}

#[test]
fn only_a_done_reminder_is_drawn_as_done() {
    let (_data, mut launcher) = seeded("struck", r#"[{ title: "one" }, { title: "two", doneAt: daysAgo(1) }]"#);
    let drawn_as_done = |launcher: &Harness| {
        let results = launcher.screen().list().results.clone();
        results.into_iter().filter(|r| r.done).map(|r| r.title).collect::<Vec<_>>()
    };
    assert_eq!(drawn_as_done(&launcher), ["two"]);

    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(drawn_as_done(&launcher), ["one", "two"]);
}
