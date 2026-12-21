mod common;

use common::{AppData, FakeCatalog, FakeDesktop, FakeNetwork, NoFiles, START_MENU, plugin_inbox, wait_until};
use ilao_core::{
    Accessory, Effect, Key, Layout, Shortcut, ToastKind, View,
    protocol::{FieldKind, FieldValue},
    testing::Harness,
};
use ilao_plugin_host::{Folders, Loaded, load_plugins};

const TOKEN: &str = "ghp_secret";

const MY_PULLS: &str = "https://api.github.com/search/issues?q=is%3Aopen%20is%3Apr%20archived%3Afalse%20author%3A%40me&sort=updated&order=desc&per_page=50";
const TO_REVIEW: &str = "https://api.github.com/search/issues?q=is%3Aopen%20is%3Apr%20archived%3Afalse%20review-requested%3A%40me&sort=updated&order=desc&per_page=50";
const MY_ISSUES: &str = "https://api.github.com/search/issues?q=is%3Aopen%20is%3Aissue%20archived%3Afalse%20assignee%3A%40me&sort=updated&order=desc&per_page=50";

const TWO_PULLS: &str = r#"{ "total_count": 2, "items": [
    { "number": 12, "title": "Fix the login", "html_url": "https://github.com/ada/engine/pull/12",
      "repository_url": "https://api.github.com/repos/ada/engine", "user": { "login": "ada" },
      "labels": [{ "name": "bug", "color": "d73a4a" }], "comments": 3, "draft": true,
      "updated_at": "2020-03-04T12:00:00Z",
      "body": "<!-- say why -->One\r\ntwo\r\n```\r\na <!-- b -->\r\n```" },
    { "number": 7, "title": "Faster start", "html_url": "https://github.com/ada/site/pull/7",
      "repository_url": "https://api.github.com/repos/ada/site", "user": null,
      "labels": [], "comments": 0, "updated_at": "2020-01-02T12:00:00Z", "body": null }
] }"#;

fn one(title: &str) -> String {
    format!(
        r#"{{ "total_count": 1, "items": [{{ "number": 1, "title": "{title}", "html_url": "https://github.com/a/b/issues/1",
            "repository_url": "https://api.github.com/repos/a/b", "user": {{ "login": "ada" }}, "labels": [],
            "comments": 0, "updated_at": "2020-01-02T12:00:00Z", "body": "" }}] }}"#
    )
}

const MANIFEST: &str = include_str!("from-store/github/manifest.json");
const SOURCE: &str = include_str!("from-store/github/index.js");

fn start(app_data: &AppData, network: &FakeNetwork, token: &str) -> Harness {
    app_data.add("github", MANIFEST, SOURCE);
    let (deliver, received) = plugin_inbox();
    let folders = Folders {
        plugins: Some(app_data.folder("plugins")),
        data: Some(app_data.folder("plugin-data")),
        cache: Some(app_data.folder("plugin-cache")),
    };
    let catalog = Box::new(FakeCatalog::with(START_MENU));
    let desktop = FakeDesktop::default().shared();
    let Loaded { plugins, installed, .. } =
        load_plugins(catalog, Box::new(NoFiles), desktop, network.shared(), &folders, deliver);
    let mut launcher = Harness::with_installed(plugins, installed).receiving_from(received);
    if !token.is_empty() {
        launcher.passwords(&[("github", "token", token)]);
    }
    launcher.approve_installed();
    launcher.hotkey();
    launcher
}

fn launcher(test: &str, network: &FakeNetwork) -> (AppData, Harness) {
    let app_data = AppData::new(&format!("github-{test}"));
    let launcher = start(&app_data, network, TOKEN);
    (app_data, launcher)
}

fn open(launcher: &mut Harness, keyword: &str) {
    launcher.type_over(&format!("{keyword} "));
    launcher.settle();
}

fn enter(launcher: &mut Harness) {
    launcher.press(Key::Enter);
    launcher.settle();
}

fn choose(launcher: &mut Harness, option: &str) {
    launcher.press_shortcut(Shortcut::ctrl("P"));
    launcher.type_text(option);
    enter(launcher);
}

fn act(launcher: &mut Harness, action: &str) {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text(action);
    enter(launcher);
}

fn empty_title(launcher: &Harness) -> Option<String> {
    launcher.screen().list().empty.clone().map(|e| e.title)
}

fn opened(launcher: &Harness) -> Vec<String> {
    let target = |e: &Effect| if let Effect::Open { target } = e { Some(target.clone()) } else { None };
    launcher.effects().iter().filter_map(target).collect()
}

fn toast(launcher: &Harness) -> Option<(ToastKind, String, String)> {
    launcher.screen().toast.map(|t| (t.kind, t.title, t.message))
}

fn view_title(launcher: &Harness) -> String {
    match launcher.screen().view {
        View::Command(view) => view.title,
        View::RootSearch(_) => "Root Search".into(),
    }
}

#[test]
fn the_token_is_asked_for_before_anything_is_sent() {
    let network = FakeNetwork::default();
    let app_data = AppData::new("github-asks");
    let mut launcher = start(&app_data, &network, "");

    open(&mut launcher, "prs");

    let form = launcher.screen().list().form.clone().expect("the Form for the token");
    assert_eq!(form.fields.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["Token"]);
    assert!(network.sent_to().is_empty());
}

#[test]
fn my_pull_requests_are_fetched_with_the_token_and_open_in_the_browser() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    let (_data, mut launcher) = launcher("pulls", &network);

    open(&mut launcher, "prs");

    assert_eq!(launcher.titles(), ["Fix the login", "Faster start"]);
    assert_eq!(network.sent_to(), [MY_PULLS]);
    let bearer = ("Authorization".to_string(), "Bearer ghp_secret".to_string());
    assert!(network.state().sent[0].headers.contains(&bearer));
    let row = launcher.screen().list().results[0].clone();
    assert_eq!(row.subtitle, "ada/engine #12");
    let tag = |text: &str, color: Option<&str>| Accessory::Tag {
        text: text.into(),
        color: color.map(|c| c.parse().unwrap()),
    };
    assert_eq!(
        row.accessories,
        [tag("Draft", None), tag("bug", Some("#d73a4a")), Accessory::Text { text: "4 Mar 2020".into() }]
    );

    enter(&mut launcher);
    assert_eq!(opened(&launcher), ["https://github.com/ada/engine/pull/12"]);
}

#[test]
fn typing_finds_by_title_repository_number_and_label() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    let (_data, mut launcher) = launcher("search", &network);
    open(&mut launcher, "prs");

    for (typed, found) in
        [("START", "Faster start"), ("site", "Faster start"), ("#12", "Fix the login"), ("bug", "Fix the login")]
    {
        launcher.type_over(typed);
        launcher.settle();
        assert_eq!(launcher.titles(), [found], "{typed}");
    }
    launcher.type_over("nothing like it");
    launcher.settle();
    assert_eq!(empty_title(&launcher).as_deref(), Some("No pull requests found"));
    assert_eq!(network.sent_to().len(), 1);
}

#[test]
fn the_text_is_shown_in_ilao_without_its_hidden_comments() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    let (_data, mut launcher) = launcher("text", &network);
    open(&mut launcher, "prs");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.settle();

    let list = launcher.screen().list().clone();
    assert_eq!(list.layout, Layout::Detail);
    assert_eq!(list.detail.unwrap().markdown, "# Fix the login\n\nOne  \ntwo  \n```\na <!-- b -->\n```");
    enter(&mut launcher);
    assert_eq!(opened(&launcher), ["https://github.com/ada/engine/pull/12"]);
}

#[test]
fn the_dropdown_chooses_which_and_the_choice_is_kept() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    network.answer(TO_REVIEW, 200, &one("Please look"));
    let (_data, mut launcher) = launcher("filter", &network);
    open(&mut launcher, "prs");

    choose(&mut launcher, "Waiting for My Review");
    assert_eq!(launcher.titles(), ["Please look"]);

    launcher.press(Key::Escape);
    open(&mut launcher, "prs");
    assert_eq!(launcher.titles(), ["Please look"]);
    assert_eq!(network.sent_to(), [MY_PULLS, TO_REVIEW, TO_REVIEW]);
}

#[test]
fn an_answer_for_another_choice_doesnt_show() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    network.answer(TO_REVIEW, 200, &one("Please look"));
    network.hold(MY_PULLS);
    let (_data, mut launcher) = launcher("late", &network);
    open(&mut launcher, "prs");
    choose(&mut launcher, "Waiting for My Review");

    network.release(MY_PULLS);
    launcher.settle();

    assert_eq!(launcher.titles(), ["Please look"]);
}

#[test]
fn my_issues_start_with_those_assigned_to_me() {
    let network = FakeNetwork::answering(MY_ISSUES, 200, &one("Broken"));
    let (_data, mut launcher) = launcher("issues", &network);

    open(&mut launcher, "issues");

    assert_eq!(launcher.titles(), ["Broken"]);
}

#[test]
fn more_than_fit_are_said_to_be_left_out() {
    let body = one("Broken").replace(r#""total_count": 1"#, r#""total_count": 340"#);
    let network = FakeNetwork::answering(MY_ISSUES, 200, &body);
    let (_data, mut launcher) = launcher("more", &network);

    open(&mut launcher, "issues");

    let headings: Vec<_> = launcher.screen().list().sections.iter().map(|s| s.title.clone()).collect();
    assert_eq!(headings, ["Latest 1 of 340"]);
}

#[test]
fn what_was_fetched_last_time_shows_at_once_after_a_restart() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    let (app_data, mut launcher) = launcher("saved", &network);
    open(&mut launcher, "prs");
    drop(launcher);

    network.answer(MY_PULLS, 200, &one("Newer"));
    network.hold(MY_PULLS);
    let mut launcher = start(&app_data, &network, TOKEN);
    open(&mut launcher, "prs");
    assert_eq!(launcher.titles(), ["Fix the login", "Faster start"]);

    network.release(MY_PULLS);
    wait_until(&mut launcher, |l| l.titles() == ["Newer"]);
}

#[test]
fn what_another_token_fetched_is_never_shown() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    let (app_data, mut launcher) = launcher("account", &network);
    open(&mut launcher, "prs");
    drop(launcher);
    let cache = std::fs::read_to_string(app_data.folder("plugin-cache").join("github").join("cache.json")).unwrap();
    assert!(cache.contains("Fix the login") && !cache.contains(TOKEN));

    network.hold(MY_PULLS);
    let mut launcher = start(&app_data, &network, "ghp_other");
    open(&mut launcher, "prs");

    assert_eq!(launcher.titles(), [] as [String; 0]);
    network.release(MY_PULLS);
    launcher.settle();
}

#[test]
fn a_refused_token_says_so_in_place_of_what_was_saved_and_leads_to_the_setting() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    let (_data, mut launcher) = launcher("refused", &network);
    open(&mut launcher, "prs");
    launcher.press(Key::Escape);

    network.answer(MY_PULLS, 401, r#"{ "message": "Bad credentials" }"#);
    open(&mut launcher, "prs");
    assert_eq!(empty_title(&launcher).as_deref(), Some("GitHub doesn't accept your token"));
    assert_eq!(launcher.titles(), [] as [String; 0]);

    enter(&mut launcher);
    let settings = launcher.screen().list().settings.clone().expect("Settings");
    assert_eq!(settings.sidebar[settings.category].title, "GitHub");
}

#[test]
fn a_token_that_cant_be_one_is_refused_without_asking_github() {
    let network = FakeNetwork::default();
    let app_data = AppData::new("github-odd-token");
    let mut launcher = start(&app_data, &network, "ghp_…");

    open(&mut launcher, "prs");

    assert_eq!(empty_title(&launcher).as_deref(), Some("GitHub doesn't accept your token"));
    assert!(network.sent_to().is_empty());
}

#[test]
fn without_anything_saved_a_failure_is_shown_and_can_be_tried_again() {
    let network = FakeNetwork::default();
    network.fail(MY_PULLS, "no connection");
    let (_data, mut launcher) = launcher("offline", &network);
    open(&mut launcher, "prs");
    let empty = launcher.screen().list().empty.clone().unwrap();
    assert_eq!((empty.title.as_str(), empty.description.as_str()), ("Couldn't load from GitHub", "no connection"));

    network.answer(MY_PULLS, 200, TWO_PULLS);
    enter(&mut launcher);

    assert_eq!(launcher.titles(), ["Fix the login", "Faster start"]);
}

#[test]
fn a_failure_keeps_what_was_saved_and_shows_githubs_reason() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    let (_data, mut launcher) = launcher("limit", &network);
    open(&mut launcher, "prs");
    launcher.press(Key::Escape);

    network.answer(MY_PULLS, 403, r#"{ "message": "API rate limit exceeded" }"#);
    open(&mut launcher, "prs");

    assert_eq!(launcher.titles(), ["Fix the login", "Faster start"]);
    let reason = "API rate limit exceeded".to_string();
    assert_eq!(toast(&launcher), Some((ToastKind::Problem, "Couldn't refresh".into(), reason)));
}

const REPOSITORIES: &str = "https://api.github.com/user/repos?sort=pushed&per_page=100&page=1";
const MORE_REPOSITORIES: &str = "https://api.github.com/user/repos?sort=pushed&per_page=100&page=2";
const NEW_ISSUE: &str = "https://api.github.com/repos/ada/engine/issues";

const CREATED: &str = r#"{ "number": 13, "title": "Broken", "html_url": "https://github.com/ada/engine/issues/13",
    "repository_url": "https://api.github.com/repos/ada/engine", "user": { "login": "ada" }, "labels": [],
    "comments": 0, "updated_at": "2020-01-02T12:00:00Z", "body": "It broke" }"#;

fn repository(name: &str, more: &str) -> String {
    format!(
        r#"{{ "full_name": "{name}", "description": null, "html_url": "https://github.com/{name}",
            "clone_url": "https://github.com/{name}.git", "private": false, "archived": false, "has_issues": true,
            "pushed_at": "2020-01-02T12:00:00Z"{more} }}"#
    )
}

fn repositories(names: &[&str]) -> String {
    format!("[{}]", names.iter().map(|n| repository(n, "")).collect::<Vec<_>>().join(","))
}

fn open_create_issue(launcher: &mut Harness) {
    launcher.type_over("create issue");
    launcher.settle();
    enter(launcher);
}

fn options(launcher: &Harness) -> Vec<String> {
    match launcher.screen().list().form.clone().expect("the Form").fields[0].kind.clone() {
        FieldKind::Dropdown { options } => options.into_iter().map(|o| o.value).collect(),
        kind => panic!("expected a dropdown, not {kind:?}"),
    }
}

fn field_values(launcher: &Harness) -> Vec<FieldValue> {
    launcher.screen().list().form.clone().expect("the Form").fields.into_iter().map(|f| f.value).collect()
}

fn errors(launcher: &Harness) -> Vec<Option<String>> {
    launcher.screen().list().form.clone().expect("the Form").fields.into_iter().map(|f| f.error).collect()
}

fn submit(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.settle();
}

fn posted(network: &FakeNetwork) -> Vec<serde_json::Value> {
    let state = network.state();
    let posts = state.sent.iter().filter(|r| r.method == "POST" && r.url == NEW_ISSUE);
    posts.map(|r| serde_json::from_str(r.body.as_deref().unwrap()).unwrap()).collect()
}

#[test]
fn my_repositories_open_at_any_of_their_pages() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    for (action, address) in [
        ("Open in Browser", "https://github.com/ada/engine"),
        ("Open Issues", "https://github.com/ada/engine/issues"),
        ("Open Pull Requests", "https://github.com/ada/engine/pulls"),
    ] {
        let (_data, mut launcher) = launcher("repos", &network);
        open(&mut launcher, "repos");
        assert_eq!(launcher.titles(), ["ada/engine"]);
        act(&mut launcher, action);
        assert_eq!(opened(&launcher), [address]);
    }
}

#[test]
fn a_repositorys_clone_address_can_be_copied() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    let (_data, mut launcher) = launcher("clone", &network);
    open(&mut launcher, "repos");

    launcher.press_shortcut(Shortcut::ctrl_shift("C"));
    launcher.settle();

    let text = "https://github.com/ada/engine.git".into();
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text }));
}

#[test]
fn every_repository_is_listed_when_there_are_more_than_one_answer_holds() {
    let names: Vec<String> = (0..100).map(|i| format!("ada/r{i}")).collect();
    let first: Vec<&str> = names.iter().map(String::as_str).collect();
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&first));
    network.answer(MORE_REPOSITORIES, 200, &repositories(&["ada/last"]));
    let (_data, mut launcher) = launcher("pages", &network);

    open(&mut launcher, "repos");

    wait_until(&mut launcher, |l| !l.titles().is_empty());
    assert_eq!(launcher.titles().len(), 101);
}

#[test]
fn an_issue_is_created_and_shown() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine", "ada/site"]));
    network.answer(NEW_ISSUE, 201, CREATED);
    let (_data, mut launcher) = launcher("create", &network);
    open_create_issue(&mut launcher);
    assert_eq!(view_title(&launcher), "Create Issue");
    assert_eq!(options(&launcher), ["ada/engine", "ada/site"]);

    launcher.fill("title", FieldValue::text(" Broken "));
    launcher.fill("text", FieldValue::text("It broke"));
    submit(&mut launcher);

    assert_eq!(posted(&network), [serde_json::json!({ "title": "Broken", "body": "It broke" })]);
    assert_eq!(toast(&launcher), Some((ToastKind::Done, "Issue created".into(), "ada/engine #13".into())));
    assert_eq!(launcher.screen().list().detail.clone().unwrap().markdown, "# Broken\n\nIt broke");
    enter(&mut launcher);
    assert_eq!(opened(&launcher), ["https://github.com/ada/engine/issues/13"]);
}

#[test]
fn an_issue_needs_a_title() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    let (_data, mut launcher) = launcher("untitled", &network);
    open_create_issue(&mut launcher);

    submit(&mut launcher);

    assert_eq!(errors(&launcher), [None, Some("Enter a title".into()), None]);
    assert_eq!(posted(&network), [] as [serde_json::Value; 0]);
}

#[test]
fn submitting_twice_creates_one_issue() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    network.answer(NEW_ISSUE, 201, CREATED);
    network.hold(NEW_ISSUE);
    let (_data, mut launcher) = launcher("twice", &network);
    open_create_issue(&mut launcher);
    launcher.fill("title", FieldValue::text("Broken"));

    submit(&mut launcher);
    assert_eq!(toast(&launcher).unwrap().0, ToastKind::Working);
    submit(&mut launcher);
    network.release(NEW_ISSUE);
    launcher.settle();

    assert_eq!(posted(&network).len(), 1);
    assert_eq!(toast(&launcher).unwrap().0, ToastKind::Done);
    assert_eq!(launcher.screen().list().layout, Layout::Detail);
}

#[test]
fn an_issue_that_couldnt_be_created_says_why_and_keeps_the_form() {
    for (status, answer, reason) in [
        (
            403,
            r#"{ "message": "Resource not accessible by personal access token" }"#,
            "Resource not accessible by personal access token",
        ),
        (
            422,
            r#"{ "message": "Validation Failed", "errors": [{ "message": "title is too long" }] }"#,
            "title is too long",
        ),
        (502, "<html>", "GitHub answered with 502"),
        (401, "{}", "GitHub doesn't accept your token. Change it in Settings (Ctrl+,)"),
    ] {
        let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
        network.answer(NEW_ISSUE, status, answer);
        let (_data, mut launcher) = launcher("failed", &network);
        open_create_issue(&mut launcher);
        launcher.fill("title", FieldValue::text("Broken"));

        submit(&mut launcher);

        assert_eq!(toast(&launcher), Some((ToastKind::Problem, "Couldn't create the issue".into(), reason.into())));
        assert_eq!(field_values(&launcher)[1], FieldValue::text("Broken"));
        submit(&mut launcher);
        assert_eq!(posted(&network).len(), 2, "it can be tried again");
    }
}

#[test]
fn only_repositories_that_take_issues_are_offered() {
    let all = [
        repository("ada/engine", ""),
        repository("ada/old", "").replace(r#""archived": false"#, r#""archived": true"#),
        repository("ada/fork", "").replace(r#""has_issues": true"#, r#""has_issues": false"#),
    ];
    let network = FakeNetwork::answering(REPOSITORIES, 200, &format!("[{}]", all.join(",")));
    let (_data, mut launcher) = launcher("takes-issues", &network);

    open_create_issue(&mut launcher);

    assert_eq!(options(&launcher), ["ada/engine"]);
}

#[test]
fn a_late_list_of_repositories_never_changes_the_one_shown_as_chosen() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine", "ada/site"]));
    let (_data, mut launcher) = launcher("reordered", &network);
    open_create_issue(&mut launcher);
    launcher.press(Key::Escape);

    network.answer(REPOSITORIES, 200, &repositories(&["ada/new", "ada/site"]));
    network.hold(REPOSITORIES);
    open_create_issue(&mut launcher);
    launcher.fill("title", FieldValue::text("Broken"));
    network.release(REPOSITORIES);
    launcher.settle();

    assert_eq!(options(&launcher), ["ada/new", "ada/site", "ada/engine"]);
    assert_eq!(field_values(&launcher)[..2], [FieldValue::text("ada/engine"), FieldValue::text("Broken")]);
}

#[test]
fn a_refused_token_is_said_before_an_issue_is_written() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    let (_data, mut launcher) = launcher("refused-create", &network);
    open_create_issue(&mut launcher);
    launcher.press(Key::Escape);

    network.answer(REPOSITORIES, 401, "{}");
    network.hold(REPOSITORIES);
    open_create_issue(&mut launcher);
    launcher.fill("title", FieldValue::text("Broken"));
    network.release(REPOSITORIES);
    launcher.settle();

    let refused = "GitHub doesn't accept your token. Change it in Settings (Ctrl+,)";
    assert_eq!(errors(&launcher), [Some(refused.into()), None, None]);
    assert_eq!(field_values(&launcher)[1], FieldValue::text("Broken"));
}

#[test]
fn creating_an_issue_with_a_refused_token_and_nothing_saved_leads_to_the_setting() {
    let network = FakeNetwork::answering(REPOSITORIES, 401, "{}");
    let (_data, mut launcher) = launcher("refused-at-first", &network);

    open_create_issue(&mut launcher);

    assert_eq!(empty_title(&launcher).as_deref(), Some("GitHub doesn't accept your token"));
}

fn shown_text(test: &str, title: &str, body: &str) -> String {
    let mut answer: serde_json::Value = serde_json::from_str(&one("")).unwrap();
    answer["items"][0]["title"] = title.into();
    answer["items"][0]["body"] = body.into();
    let network = FakeNetwork::answering(MY_ISSUES, 200, &answer.to_string());
    let (_data, mut launcher) = launcher(test, &network);
    open(&mut launcher, "issues");
    act(&mut launcher, "Show Text");
    launcher.screen().list().detail.clone().unwrap().markdown
}

#[test]
fn only_real_comments_are_taken_out_of_the_text() {
    for (body, shown) in [
        ("- step\n  ```\n  <!-- kept -->\n  ```", "- step  \n  ```\n  <!-- kept -->\n  ```"),
        ("use `<!--` and `-->` here", "use `<!--` and `-->` here"),
        ("a<!--\n```\nhidden\n```\n-->b", "ab"),
        ("```\nnever closed <!-- x -->", "```\nnever closed <!-- x -->"),
    ] {
        assert_eq!(shown_text("comments", "T", body), format!("# T\n\n{shown}"));
    }
}

#[test]
fn a_title_is_shown_as_written() {
    assert_eq!(shown_text("title", "Fix __init__ <b>", "x"), "# Fix \\_\\_init\\_\\_ \\<b\\>\n\nx");
}

#[test]
fn a_label_without_a_colour_still_shows() {
    let body = one("Broken").replace(r#""labels": []"#, r#""labels": [{ "name": "odd", "color": null }]"#);
    let network = FakeNetwork::answering(MY_ISSUES, 200, &body);
    let (_data, mut launcher) = launcher("label", &network);

    open(&mut launcher, "issues");

    let first = launcher.screen().list().results[0].accessories[0].clone();
    assert_eq!(first, Accessory::Tag { text: "odd".into(), color: None });
}

#[test]
fn pages_still_to_come_are_asked_for_with_the_token_the_first_was() {
    let names: Vec<String> = (0..100).map(|i| format!("ada/r{i}")).collect();
    let first: Vec<&str> = names.iter().map(String::as_str).collect();
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&first));
    network.answer(MORE_REPOSITORIES, 200, "[]");
    network.hold(REPOSITORIES);
    let (app_data, mut launcher) = launcher("switched", &network);
    open(&mut launcher, "repos");
    network.wait_for_request_to(REPOSITORIES);

    launcher.passwords(&[("github", "token", "ghp_other")]);
    launcher.settings_file(r#"{ "approved": { "github": ["network", "open", "clipboard-write"] } }"#);
    network.release(REPOSITORIES);
    launcher.settle();

    let state = network.state();
    assert_eq!(state.sent.len(), 2);
    assert!(state.sent.iter().all(|r| r.headers.iter().any(|(_, value)| value == "Bearer ghp_secret")));
    drop(state);
    assert!(!app_data.folder("plugin-cache").join("github").join("cache.json").exists());
}

#[test]
fn a_form_being_written_stays_when_no_repository_takes_issues_any_more() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    let (_data, mut launcher) = launcher("gone", &network);
    open_create_issue(&mut launcher);
    launcher.press(Key::Escape);

    network.answer(REPOSITORIES, 200, "[]");
    network.hold(REPOSITORIES);
    open_create_issue(&mut launcher);
    launcher.fill("title", FieldValue::text("Broken"));
    network.release(REPOSITORIES);
    launcher.settle();

    assert_eq!(field_values(&launcher)[1], FieldValue::text("Broken"));
}

#[test]
fn without_an_answer_the_issue_may_have_been_created() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    network.fail(NEW_ISSUE, "it took longer than 10 s");
    let (_data, mut launcher) = launcher("no-answer", &network);
    open_create_issue(&mut launcher);
    launcher.fill("title", FieldValue::text("Broken"));

    submit(&mut launcher);

    let said = "It may have been created, so look before trying again: it took longer than 10 s";
    assert_eq!(toast(&launcher), Some((ToastKind::Problem, "GitHub didn't answer".into(), said.into())));
}

#[test]
fn the_form_leads_to_the_tokens_setting() {
    let network = FakeNetwork::answering(REPOSITORIES, 200, &repositories(&["ada/engine"]));
    let (_data, mut launcher) = launcher("form-settings", &network);
    open_create_issue(&mut launcher);

    act(&mut launcher, "Open Settings");

    let settings = launcher.screen().list().settings.clone().expect("Settings");
    assert_eq!(settings.sidebar[settings.category].title, "GitHub");
}

#[test]
fn an_older_answer_never_replaces_a_newer_one() {
    let network = FakeNetwork::answering(MY_PULLS, 200, TWO_PULLS);
    network.answer_in_turn(MY_PULLS, &[(400, &one("Older")), (0, &one("Newer"))]);
    let (_data, mut launcher) = launcher("older", &network);
    open(&mut launcher, "prs");
    launcher.press(Key::Escape);
    open(&mut launcher, "prs");
    wait_until(&mut launcher, |l| l.titles() == ["Newer"]);

    std::thread::sleep(std::time::Duration::from_millis(500));
    launcher.settle();
    launcher.press(Key::Escape);
    network.hold(MY_PULLS);
    open(&mut launcher, "prs");

    assert_eq!(launcher.titles(), ["Newer"]);
    network.release(MY_PULLS);
    launcher.settle();
}
