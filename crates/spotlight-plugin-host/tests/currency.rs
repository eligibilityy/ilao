mod common;

use std::{fs, path::PathBuf, time::Duration};

use common::{FakeNetwork, plugin_inbox};
use spotlight_core::{
    Accessory, Conversion, Quantity, Shortcut,
    testing::{Harness, START},
};
use spotlight_plugin_host::CalculatorPlugin;

const RATES: &str = "https://api.frankfurter.dev/v2/rates?base=EUR";

fn rates(date: &str, usd: f64) -> String {
    let quotes =
        [("USD", usd), ("GBP", 0.8), ("AED", 4.0), ("PHP", 60.0), ("KHR", 4000.0), ("BTC", 0.00002), ("USDT", usd)];
    let rows: Vec<String> = quotes
        .iter()
        .map(|(quote, rate)| format!(r#"{{ "date": "{date}", "base": "EUR", "quote": "{quote}", "rate": {rate} }}"#))
        .collect();
    format!("[{}]", rows.join(", "))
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
    let note = row.accessories.iter().find_map(|a| match a {
        Accessory::Text { text } => Some(text.clone()),
        _ => None,
    });
    Some((row.title.clone(), format!("{} · {}", row.subtitle, note.unwrap_or_default())))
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

    assert_eq!(answer(&launcher), Some(("80.00 EUR".into(), "100 usd to eur · Rates updated 31 Dec".into())));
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

    assert_eq!(answer(&launcher), Some(("10.00 EUR".into(), "8 gbp to eur · Rates updated 31 Dec".into())));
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

    assert_eq!(answer(&launcher), Some(("50.00 EUR".into(), "100 usd to eur · Rates updated 1 Jan".into())));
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

    assert_eq!(answer(&launcher), Some(("80.00 EUR".into(), "100 usd to eur · Rates updated 31 Dec".into())));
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

    assert_eq!(answer(&launcher), Some(("50.00 EUR".into(), "100 usd to eur · Rates updated 1 Jan".into())));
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

    assert_eq!(answer(&launcher), Some(("160.00 EUR".into(), "200 usd to eur · Rates updated 31 Dec".into())));
    assert_eq!(network.sent_to(), [RATES]);
}

#[test]
fn currencies_beyond_the_big_ones_convert_too() {
    let data = AppData::new("more");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "100 aed to eur");
    launcher.wait_for_answer();

    assert_eq!(answer(&launcher), Some(("25.00 EUR".into(), "100 aed to eur · Rates updated 31 Dec".into())));
}

#[test]
fn an_amount_in_another_currency_converts_to_the_local_one() {
    let data = AppData::new("local");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "2 usd");
    launcher.wait_for_answer();

    assert_eq!(answer(&launcher), Some(("1.60 EUR".into(), "2 usd · Rates updated 31 Dec".into())));
}

#[test]
fn an_amount_in_the_local_currency_converts_to_us_dollars() {
    let data = AppData::new("same");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "2 eur");
    launcher.wait_for_answer();

    assert_eq!(answer(&launcher), Some(("2.50 USD".into(), "2 eur · Rates updated 31 Dec".into())));
}

#[test]
fn a_conversion_names_both_amounts_for_the_ui_to_write_its_own_way() {
    let data = AppData::new("money");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "100 usd to eur");
    launcher.wait_for_answer();

    let screen = launcher.screen();
    let row = screen.root_search().results.iter().find(|r| r.answer).expect("an answer");
    assert_eq!(
        row.conversion,
        Some(Conversion { asked: Some(Quantity::money(100.0, "USD")), answer: Quantity::money(80.0, "EUR") })
    );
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

#[test]
fn currency_codes_that_are_also_units_are_read_as_money() {
    let data = AppData::new("php");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "120 php");
    launcher.wait_for_answer();
    assert_eq!(answer(&launcher), Some(("2.00 EUR".into(), "120 php · Rates updated 31 Dec".into())));

    ask(&mut launcher, "120 php to usd");
    assert_eq!(answer(&launcher), Some(("2.50 USD".into(), "120 php to usd · Rates updated 31 Dec".into())));
}

#[test]
fn saved_rates_without_the_currency_asked_for_are_fetched_again() {
    let data = AppData::new("missing");
    fs::create_dir_all(&data.0).unwrap();
    let saved = format!(r#"{{ "date": "2025-12-31", "fetched_at": {}, "rates": {{ "USD": 1.25 }} }}"#, START.0);
    fs::write(data.0.join("rates.json"), saved).unwrap();
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "100 khr");
    launcher.wait_for_answer();

    assert_eq!(answer(&launcher), Some(("0.03 EUR".into(), "100 khr · Rates updated 31 Dec".into())));
    assert_eq!(network.sent_to(), [RATES]);
}

#[test]
fn the_currency_can_come_before_the_amount() {
    let data = AppData::new("code-first");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "usd 2");
    launcher.wait_for_answer();
    assert_eq!(answer(&launcher), Some(("1.60 EUR".into(), "usd 2 · Rates updated 31 Dec".into())));

    ask(&mut launcher, "php 120 to usd");
    assert_eq!(answer(&launcher), Some(("2.50 USD".into(), "php 120 to usd · Rates updated 31 Dec".into())));
}

#[test]
fn crypto_converts_like_any_currency() {
    let data = AppData::new("crypto");
    let network = FakeNetwork::answering(RATES, 200, &rates("2025-12-31", 1.25));
    let mut launcher = data.launcher(&network);

    ask(&mut launcher, "0.5 btc");
    launcher.wait_for_answer();
    assert_eq!(answer(&launcher), Some(("25000.00 EUR".into(), "0.5 btc · Rates updated 31 Dec".into())));
    let screen = launcher.screen();
    let row = screen.root_search().results.iter().find(|r| r.answer).expect("an answer");
    assert_eq!(
        row.conversion,
        Some(Conversion {
            asked: Some(Quantity::measure("0.5 BTC", "Bitcoin")),
            answer: Quantity::money(25000.0, "EUR")
        })
    );

    ask(&mut launcher, "100 eur to btc");
    assert_eq!(answer(&launcher), Some(("0.002 BTC".into(), "100 eur to btc · Rates updated 31 Dec".into())));

    ask(&mut launcher, "10 USDT to usd");
    assert_eq!(answer(&launcher), Some(("10.00 USD".into(), "10 USDT to usd · Rates updated 31 Dec".into())));
}
