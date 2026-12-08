mod common;

use common::{FakeCatalog, launcher, launcher_with};
use spotlight_core::{Conversion, Effect, Key, Quantity, testing::Harness};

fn type_in(query: &str) -> Harness {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text(query);
    launcher
}

fn calculator_answer(launcher: &Harness) -> Option<(String, usize)> {
    let screen = launcher.screen();
    let rows = &screen.root_search().results;
    rows.iter().position(|r| r.answer).map(|at| (rows[at].title.clone(), at))
}

#[test]
fn arithmetic_shows_the_answer_first() {
    let launcher = type_in("2+2");

    assert_eq!(calculator_answer(&launcher), Some(("4".to_string(), 0)));
}

#[test]
fn text_that_is_not_an_expression_gets_no_answer() {
    for query in ["visual studio", "v", "3d", "2024", "Windows 11", "7-zip"] {
        assert_eq!(calculator_answer(&type_in(query)), None, "{query}");
    }
}

#[test]
fn percentages() {
    assert_eq!(calculator_answer(&type_in("15% of 80")), Some(("12".to_string(), 0)));
}

#[test]
fn unit_conversion() {
    let (answer, _) = calculator_answer(&type_in("10 kg to lb")).expect("an answer");
    assert!(answer.contains("22.046") && answer.contains("lb"), "{answer}");
}

#[test]
fn base_conversion() {
    assert_eq!(calculator_answer(&type_in("0x1F in decimal")), Some(("31".to_string(), 0)));
}

#[test]
fn the_answer_ranks_above_an_app_that_matches_the_expression() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Pocket 1+1 Tutor"]));
    launcher.hotkey();
    launcher.type_text("1+1");

    assert_eq!(launcher.titles(), ["2", "Pocket 1+1 Tutor"]);
}

#[test]
fn enter_copies_the_answer_and_gives_focus_back_for_pasting() {
    let mut launcher = type_in("6*7");

    launcher.press(Key::Enter);

    let effects = launcher.effects();
    let copy = effects.iter().position(|e| e == &Effect::CopyToClipboard { text: "42".into() }).expect("copied");
    let hide = effects.iter().position(|e| e == &Effect::Hide { give_focus_back: true }).expect("hidden");
    assert!(copy < hide, "copied before giving focus back: {effects:?}");
    assert!(!launcher.screen().visible);
}

#[test]
fn an_approximate_answer_is_copied_as_just_the_number() {
    let mut launcher = type_in("1/3");

    launcher.press(Key::Enter);

    let copied = launcher.effects().iter().find_map(|e| match e {
        Effect::CopyToClipboard { text } => Some(text.clone()),
        _ => None,
    });
    assert!(copied.as_deref().is_some_and(|t| t.starts_with("0.333")), "{copied:?}");
}

#[test]
fn an_expression_too_big_to_work_out_quickly_gets_no_answer_and_does_not_hang() {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(calculator_answer(&type_in("9^9^9")));
    });
    let answer = receiver.recv_timeout(std::time::Duration::from_secs(2)).expect("gave up quickly");
    assert_eq!(answer, None);
}

#[test]
fn functions_work_without_brackets() {
    assert_eq!(calculator_answer(&type_in("sqrt 16")).map(|(a, _)| a), Some("4".to_string()));
    assert_eq!(calculator_answer(&type_in("5!")).map(|(a, _)| a), Some("120".to_string()));
}

#[test]
fn data_sizes_typed_in_lowercase_mean_bytes() {
    let (answer, _) = calculator_answer(&type_in("2 gb in mb")).expect("an answer");
    assert_eq!(answer, "2000 MB");
}

#[test]
fn temperatures_can_be_typed_as_f_and_c() {
    let (answer, _) = calculator_answer(&type_in("100 f to c")).expect("an answer");
    assert!(answer.contains("37.77") && answer.contains("°C"), "{answer}");
}

#[test]
fn a_date_is_not_a_subtraction() {
    assert_eq!(calculator_answer(&type_in("2024-01-15")), None);
}

#[test]
fn shorthand_works_with_or_without_a_space_after_the_number() {
    for (spaced, joined) in [("2 gb in mb", "2gb in mb"), ("100 f to c", "100f to c"), ("1.5 tb to gb", "1.5tb to gb")]
    {
        let answer = |query| calculator_answer(&type_in(query)).map(|(a, _)| a);
        assert_eq!(answer(joined), answer(spaced), "{joined}");
        assert!(answer(spaced).is_some(), "{spaced}");
    }
}

#[test]
fn the_answer_is_marked_as_one_so_it_can_be_drawn_as_an_answer() {
    let launcher = type_in("2+2");

    let rows = launcher.screen().root_search().results.clone();
    let answers: Vec<&str> = rows.iter().filter(|r| r.answer).map(|r| r.title.as_str()).collect();
    assert_eq!(answers, ["4"]);
}

#[test]
fn copied_answers_are_not_remembered() {
    let mut launcher = type_in("2+2");
    launcher.press(Key::Enter);

    launcher.hotkey();

    assert_eq!(calculator_answer(&launcher), None);
}

fn expression_shown(query: &str) -> Option<String> {
    let launcher = type_in(query);
    let rows = launcher.screen().root_search().results.clone();
    rows.into_iter().find(|r| r.answer).map(|r| r.subtitle)
}

#[test]
fn the_answer_shows_what_was_typed_beside_it() {
    assert_eq!(expression_shown("2+2").as_deref(), Some("2+2"));
    assert_eq!(expression_shown("10 km to miles").as_deref(), Some("10 km to miles"));
}

#[test]
fn times_and_divide_are_shown_as_people_write_them() {
    assert_eq!(expression_shown("12*4").as_deref(), Some("12 × 4"));
    assert_eq!(expression_shown("(1+2) /3").as_deref(), Some("(1+2) ÷ 3"));
    assert_eq!(expression_shown("100 km/h to mph").as_deref(), Some("100 km/h to mph"), "a unit keeps its slash");
}

fn conversion_shown(query: &str) -> Option<(String, Option<Conversion>)> {
    let launcher = type_in(query);
    let rows = launcher.screen().root_search().results.clone();
    rows.into_iter().find(|r| r.answer).map(|r| (r.title, r.conversion))
}

fn measured(asked: (&str, &str), answer: (&str, &str)) -> Option<Conversion> {
    Some(Conversion { asked: Some(Quantity::measure(asked.0, asked.1)), answer: Quantity::measure(answer.0, answer.1) })
}

#[test]
fn a_unit_on_its_own_converts_to_its_usual_counterpart() {
    assert_eq!(
        conversion_shown("2 kg"),
        Some(("4.409245 lb".into(), measured(("2 kg", "Kilograms"), ("4.409245 lb", "Pounds"))))
    );
    assert_eq!(
        conversion_shown("30 celsius"),
        Some(("86 °F".into(), measured(("30 °C", "Celsius"), ("86 °F", "Fahrenheit"))))
    );
    assert_eq!(
        conversion_shown("1 L"),
        Some(("0.264172 gal".into(), measured(("1 L", "Liters"), ("0.264172 gal", "Gallons"))))
    );
    assert_eq!(
        conversion_shown("100 km/h"),
        Some((
            "62.137119 mph".into(),
            measured(("100 km/h", "Kilometers per Hour"), ("62.137119 mph", "Miles per Hour"))
        ))
    );
}

#[test]
fn a_conversion_shows_each_side_on_its_own() {
    let inches = Some(("5.08 cm".into(), measured(("2 in", "Inches"), ("5.08 cm", "Centimeters"))));
    assert_eq!(conversion_shown("2 inches to cm"), inches);
    assert_eq!(conversion_shown("2 in to cm"), inches);
}

#[test]
fn arithmetic_has_no_conversion() {
    assert_eq!(conversion_shown("2+2"), Some(("4".into(), None)));
}

#[test]
fn a_number_with_a_k_is_not_taken_for_kelvin() {
    assert_eq!(conversion_shown("5k"), None);
}
