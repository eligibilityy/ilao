mod common;

use std::{fs, path::PathBuf, time::Duration};

use common::{FakeNetwork, plugin_inbox};
use spotlight_core::{Shortcut, testing::Harness};
use spotlight_plugin_host::CalculatorPlugin;

const RATES: &str = "https://open.er-api.com/v6/latest/EUR";

fn rates(date: &str, usd: f64) -> String {
    let updated = match date {
        "2025-12-31" => 1767139200,
        "2026-01-01" => 1767225600,
        other => panic!("no time for {other}"),
    };
    format!(
        r#"{{ "result": "success", "base_code": "EUR", "time_last_update_unix": {updated}, "rates": {{ "EUR": 1, "USD": {usd}, "GBP": 0.8, "AED": 4.0 }} }}"#
    )
}

struct AppData(PathBuf);

impl AppData {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("spotlight-currency-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    fn launcher(&self, network: &FakeNetwork) -> Harness {
        let (deliver, received) = plugin_inbox();
        let calculator =
            CalculatorPlugin::with_currency(network.shared(), Some(self.0.clone()), Some("EUR".into()), deliver);
        let mut launcher = Harness::new(vec![Box::new(calculator)]).receiving_from(received);
        launcher.hotkey();
        launcher
    }
}

impl Drop for AppData {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn answer(launcher: &Harness) -> Option<(String, String)> {
    let screen = launcher.screen();
    let row = screen.root_search().results.iter().find(|r| r.answer)?;
    Some((row.title.clone(), row.subtitle.clone()))
}

fn ask(launcher: &mut Harness, query: &str) {
    launcher.type_over(query);
}

#[test]
fn the_first_conversion_fetches_rates_and_answers_once_they_arrive() {
    let data = AppData::new("first");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    assert_eq!(
        answer(&launcher),
        Some(("80 EUR".into(), "100 usd to eur = · ExchangeRate-API rates from 31 Dec".into()))
    );
    assert_eq!(network.sent_to(), [RATES]);
}

#[test]
fn rates_under_twelve_hours_old_answer_at_once_without_fetching() {
    let data = AppData::new("fresh");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);
    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    launcher.advance(Duration::from_secs(11 * 3600));
    ask(&mut launcher, "8 gbp to eur");

    assert_eq!(
        answer(&launcher),
        Some(("10 EUR".into(), "8 gbp to eur = · ExchangeRate-API rates from 31 Dec".into()))
    );
    assert_eq!(network.sent_to(), [RATES]);
}

#[test]
fn older_rates_are_fetched_again() {
    let data = AppData::new("stale");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);
    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    launcher.advance(Duration::from_secs(13 * 3600));
    network.answer(RATES, 200, &rates("2026-01-01", 2.0));
    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    assert_eq!(
        answer(&launcher),
        Some(("50 EUR".into(), "100 usd to eur = · ExchangeRate-API rates from 1 Jan".into()))
    );
    assert_eq!(network.sent_to().len(), 2);
}

#[test]
fn when_fetching_fails_the_saved_rates_answer_even_after_a_restart() {
    let data = AppData::new("offline");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);
    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    network.fail(RATES, "there is no network");
    let mut launcher = data.launcher(&network);
    launcher.advance(Duration::from_secs(24 * 3600));
    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    assert_eq!(
        answer(&launcher),
        Some(("80 EUR".into(), "100 usd to eur = · ExchangeRate-API rates from 31 Dec".into()))
    );
}

#[test]
fn with_no_rates_at_all_there_is_no_currency_answer() {
    let data = AppData::new("none");
    let network = FakeNetwork::default();
    network.fail(RATES, "there is no network");
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    assert_eq!(answer(&launcher), None);
}

#[test]
fn calculations_without_currencies_never_use_the_network() {
    let data = AppData::new("plain");
    let network = FakeNetwork::default();
    let mut launcher = data.launcher(&network);

    for query in ["2+2", "10 kg to lb", "visual studio"] {
        ask(&mut launcher, query);
    }

    assert_eq!(answer(&launcher), None);
    ask(&mut launcher, "2+2");
    assert_eq!(answer(&launcher).map(|(title, _)| title), Some("4".into()));
    assert!(network.sent_to().is_empty());
}

#[test]
fn refresh_rates_fetches_again_and_updates_the_answer() {
    let data = AppData::new("refresh");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);
    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    network.answer(RATES, 200, &rates("2026-01-01", 2.0));
    launcher.press_shortcut(Shortcut::ctrl("R"));
    launcher.wait_for_run_answer();

    assert_eq!(
        answer(&launcher),
        Some(("50 EUR".into(), "100 usd to eur = · ExchangeRate-API rates from 1 Jan".into()))
    );
}

#[test]
fn a_conversion_typed_while_rates_are_still_coming_is_answered_when_they_arrive() {
    let data = AppData::new("in-flight");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    network.state().delay = Duration::from_millis(300);
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "100 usd to eur");
    ask(&mut launcher, "200 usd to eur");
    launcher.wait_for_answer();

    assert_eq!(
        answer(&launcher),
        Some(("160 EUR".into(), "200 usd to eur = · ExchangeRate-API rates from 31 Dec".into()))
    );
    assert_eq!(network.sent_to(), [RATES]);
}

#[test]
fn currencies_beyond_the_big_ones_convert_too() {
    let data = AppData::new("more");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "100 aed to eur");
    launcher.wait_for_answer();

    assert_eq!(
        answer(&launcher),
        Some(("25 EUR".into(), "100 aed to eur = · ExchangeRate-API rates from 31 Dec".into()))
    );
}

#[test]
fn an_amount_in_another_currency_converts_to_the_local_one() {
    let data = AppData::new("local");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "2 usd");
    launcher.wait_for_answer();

    assert_eq!(answer(&launcher), Some(("1.6 EUR".into(), "2 usd = · ExchangeRate-API rates from 31 Dec".into())));
}

#[test]
fn an_amount_in_the_local_currency_has_nothing_to_convert() {
    let data = AppData::new("same");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "2 eur");

    assert_eq!(answer(&launcher), None);
    assert!(network.sent_to().is_empty());
}

#[test]
fn an_amount_of_something_else_is_not_taken_for_money() {
    let data = AppData::new("units");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "5 min");

    assert_eq!(answer(&launcher), None);
    assert!(network.sent_to().is_empty());
}
