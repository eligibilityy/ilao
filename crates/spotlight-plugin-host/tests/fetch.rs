mod common;

use std::time::Duration;

use common::{FakeCatalog, FakeNetwork, START_MENU, plugin_inbox, run};
use spotlight_core::{Effect, Toast, protocol::Manifest, testing::Harness};
use spotlight_plugin_host::{
    HttpRequest, rust_plugins,
    typescript::{Limits, Options, TypeScriptPlugin},
};

const MANIFEST: &str = include_str!("plugins/fetcher/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/fetcher.js"));

fn launcher_fetching_from(network: &FakeNetwork, manifest: Manifest, limits: Limits) -> Harness {
    let (deliver, received) = plugin_inbox();
    let options = Options { limits, network: network.shared(), ..Options::default() };
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::with_options(manifest, SOURCE.into(), deliver, options)));
    Harness::new(plugins).receiving_from(received)
}

fn launcher(network: &FakeNetwork) -> Harness {
    launcher_fetching_from(network, serde_json::from_str(MANIFEST).unwrap(), Limits::default())
}

fn copied(launcher: &Harness) -> Option<String> {
    launcher.effects().iter().rev().find_map(|e| match e {
        Effect::CopyToClipboard { text } => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn a_plugin_sends_a_request_and_reads_the_answer() {
    let network = FakeNetwork::answering("https://example.test/echo", 201, "hi back");
    let mut launcher = launcher(&network);

    run(&mut launcher, "post hello");
    launcher.wait_for_run_answer();

    assert_eq!(copied(&launcher).as_deref(), Some("201 true hi back"));
    let sent = network.state().sent.clone();
    assert_eq!(
        sent,
        [HttpRequest {
            method: "POST".into(),
            url: "https://example.test/echo".into(),
            headers: vec![("Content-Type".into(), "text/plain".into())],
            body: Some("hello".into()),
        }]
    );
}

#[test]
fn a_request_without_options_is_a_get_and_json_reads_the_body() {
    let network = FakeNetwork::answering("https://example.test/word", 200, r#"{ "word": "serendipity" }"#);
    let mut launcher = launcher(&network);

    run(&mut launcher, "get json");
    launcher.wait_for_run_answer();

    assert_eq!(copied(&launcher).as_deref(), Some("serendipity"));
    assert_eq!(network.state().sent[0].method, "GET");
    assert_eq!(network.state().sent[0].body, None);
}

#[test]
fn an_error_status_is_an_answer_that_is_not_ok() {
    let network = FakeNetwork::answering("https://example.test/echo", 404, "not here");
    let mut launcher = launcher(&network);

    run(&mut launcher, "post hello");
    launcher.wait_for_run_answer();

    assert_eq!(copied(&launcher).as_deref(), Some("404 false not here"));
}

#[test]
fn a_request_that_fails_rejects_with_the_reason() {
    let network = FakeNetwork::default();
    network.fail("https://example.test/echo", "it took longer than 10 s");
    let mut launcher = launcher(&network);

    run(&mut launcher, "post hello");
    launcher.wait_for_run_answer();

    assert_eq!(copied(&launcher).as_deref(), Some("failed: it took longer than 10 s"));
}

#[test]
fn without_the_network_permission_fetch_is_refused() {
    let network = FakeNetwork::answering("https://example.test/word", 200, r#"{ "word": "x" }"#);
    let mut manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    manifest.permissions.retain(|p| p.name() != "network");
    let mut launcher = launcher_fetching_from(&network, manifest, Limits::default());

    run(&mut launcher, "get json");
    launcher.wait_for_run_answer();

    assert_eq!(launcher.screen().toast, Some(Toast::problem("Fetcher failed", "Error: missing Permission: network")));
    assert!(network.state().sent.is_empty());
}

#[test]
fn waiting_for_the_network_does_not_count_against_the_plugins_time() {
    let network = FakeNetwork::answering("https://example.test/word", 200, r#"{ "word": "patience" }"#);
    network.state().delay = Duration::from_millis(400);
    let limits = Limits { run: Duration::from_millis(150), ..Limits::default() };
    let mut launcher = launcher_fetching_from(&network, serde_json::from_str(MANIFEST).unwrap(), limits);

    run(&mut launcher, "get json");
    launcher.wait_for_run_answer();

    assert_eq!(copied(&launcher).as_deref(), Some("patience"));
}
