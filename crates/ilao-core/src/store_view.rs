use std::collections::BTreeMap;

use crate::{
    Accessory, Appearance, Color, Detail, Icon, Layout, MetadataEntry, Symbol, Theme,
    protocol::{
        ActionRun, ActionSpec, Answer, Confirmation, DropdownItemSpec, DropdownSpec, Request, ResultSpec, ViewSpec,
    },
    ranking,
    settings::SettingChange,
    store::{Status, StoreChange, StoreSnapshot, StoreTheme},
};

const COLUMNS: u8 = 2;
const PREFIX: &str = "store/theme/";
const REPO: &str = "https://github.com/getilao/store";

const SHOP: &str = "M5.04 0.6H18.96A2.4 2.4 0 0 1 21.18 2.1L24 8.4A3 3 0 0 1 18 8.4A3 3 0 0 1 12 8.4A3 3 0 0 1 6 8.4A3 3 0 0 1 0 8.4L2.82 2.1A2.4 2.4 0 0 1 5.04 0.6Z \
    M2.64 13.32H21.36V19.8A3.6 3.6 0 0 1 17.76 23.4H6.24A3.6 3.6 0 0 1 2.64 19.8Z \
    M7.62 16.86V19.5A1.26 1.26 0 0 0 10.14 19.5V16.86A1.26 1.26 0 0 0 7.62 16.86ZM13.86 16.86V19.5A1.26 1.26 0 0 0 16.38 19.5V16.86A1.26 1.26 0 0 0 13.86 16.86Z";
const SHOP_COLOR: &str = "#e07f44";

const INSTALL: &str = "install";
const UPDATE: &str = "update";
const USE: &str = "use";
const CHECK_FOR_UPDATES: &str = "check-for-updates";
const SOURCE: &str = "source";
const REPORT: &str = "report";
const UNINSTALL: &str = "uninstall";
const TRY_AGAIN: &str = "try-again";
const NOTHING: &str = "store/nothing";

/// What the Store shows besides its Results. Only ilao's own View can have one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shelves {
    /// The Theme each Result is, by the Result's id.
    pub themes: BTreeMap<String, Theme>,
    /// The selected Theme is tried on.
    pub tries_on: bool,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Filter {
    #[default]
    All,
    Themes,
    Installed,
}

const FILTERS: [(Filter, &str, &str); 3] =
    [(Filter::All, "all", "All"), (Filter::Themes, "themes", "Themes"), (Filter::Installed, "installed", "Installed")];

impl Filter {
    pub(crate) fn chosen(value: &str) -> Self {
        FILTERS.iter().find(|(_, id, _)| *id == value).map(|(filter, ..)| *filter).unwrap_or_default()
    }

    fn dropdown(self) -> DropdownSpec {
        let item = |(_, value, title): &(Filter, &str, &str)| DropdownItemSpec {
            value: value.to_string(),
            title: title.to_string(),
            section: None,
        };
        let value = FILTERS.iter().find(|(filter, ..)| *filter == self).map(|(_, id, _)| id.to_string());
        DropdownSpec { items: FILTERS.iter().map(item).collect(), value: value.unwrap_or_default() }
    }
}

pub(crate) fn icon() -> Icon {
    Icon::Brand { path: SHOP.into(), color: SHOP_COLOR.parse().expect("a color") }
}

pub(crate) fn view(snapshot: &StoreSnapshot, filter: Filter, query: &str) -> ViewSpec {
    let shown: Vec<&StoreTheme> = snapshot
        .entries
        .iter()
        .filter(|e| if filter == Filter::Installed { e.status.is_installed() } else { e.listed })
        .collect();
    let terms: Vec<[String; 1]> = shown.iter().map(|e| [e.author.clone()]).collect();
    let found = ranking::matching(query, shown.iter().zip(&terms).map(|(e, terms)| (e.name.as_str(), &terms[..])));
    let found: Vec<&StoreTheme> = found.into_iter().map(|at| shown[at]).collect();
    let themes = found.iter().filter_map(|e| Some((format!("{PREFIX}{}", e.id), e.theme.clone()?))).collect();
    let notice =
        snapshot.stale.as_deref().map(|at| format!("Couldn't refresh the Store. This list is from {}.", day(at)));
    ViewSpec {
        results: found.into_iter().map(result).collect(),
        layout: Layout::Grid { columns: COLUMNS },
        loading: Some(snapshot.loading && !snapshot.loaded),
        empty: Some(nothing(snapshot, filter, query)),
        placeholder: Some("Search themes…".into()),
        dropdown: Some(filter.dropdown()),
        shelves: Some(Shelves { themes, tries_on: filter == Filter::Themes, notice }),
        ..ViewSpec::default()
    }
}

fn nothing(snapshot: &StoreSnapshot, filter: Filter, query: &str) -> ResultSpec {
    let (title, subtitle, symbol) = match (snapshot.loaded, filter) {
        (false, _) => ("Couldn't Load the Store", "Check your connection and try again.", Symbol::Globe),
        (_, Filter::Installed) if query.is_empty() => {
            ("Nothing Installed", "Themes you install from the Store are listed here.", Symbol::ArrowDown)
        }
        (_, Filter::All) => ("Nothing Found", "Try another search.", Symbol::Search),
        _ => ("Nothing Found", "Try another search, or choose All.", Symbol::Search),
    };
    let try_again = || ActionSpec::new(TRY_AGAIN, "Try Again").with_icon(Symbol::Restart);
    ResultSpec {
        subtitle: subtitle.into(),
        icon: Some(Icon::symbol(symbol)),
        actions: (!snapshot.loaded).then(try_again).into_iter().collect(),
        ..ResultSpec::new(NOTHING, title)
    }
}

fn tag(status: &Status) -> Option<String> {
    Some(match status {
        Status::New => return None,
        Status::NeedsNewer(version) => format!("Needs ilao {version}"),
        Status::Installed | Status::Edited => "Installed".into(),
        Status::UpdateReady => "Update".into(),
        Status::UsersOwn => "Your Own".into(),
    })
}

fn result(entry: &StoreTheme) -> ResultSpec {
    let tag = tag(&entry.status).map(|text| Accessory::Tag { text, color: None::<Color> });
    ResultSpec {
        subtitle: entry.description.clone(),
        icon: Some(Icon::symbol(Symbol::Palette)),
        section: Some("Themes".into()),
        accessories: tag.into_iter().collect(),
        actions: actions(entry),
        detail: Some(detail(entry)),
        ..ResultSpec::new(&format!("{PREFIX}{}", entry.id), &entry.name)
    }
}

fn actions(entry: &StoreTheme) -> Vec<ActionSpec> {
    let use_theme = || ActionSpec::new(USE, "Use Theme").with_icon(Symbol::Palette);
    let mut actions = match &entry.status {
        Status::New => vec![ActionSpec::new(INSTALL, "Install and Use").with_icon(Symbol::ArrowDown)],
        Status::NeedsNewer(_) => {
            vec![ActionSpec::new(CHECK_FOR_UPDATES, "Check for Updates").with_icon(Symbol::Restart)]
        }
        Status::UpdateReady => vec![ActionSpec::new(UPDATE, "Update").with_icon(Symbol::ArrowDown), use_theme()],
        Status::Installed | Status::Edited | Status::UsersOwn => vec![use_theme()],
    };
    if entry.listed {
        actions.push(ActionSpec::new(SOURCE, "View Source").with_icon(Symbol::ExternalLink).in_group(1));
        actions.push(ActionSpec::new(REPORT, "Report a Problem").with_icon(Symbol::OctagonX).in_group(1));
    }
    if entry.status.is_installed() {
        let message = match (&entry.status, entry.listed) {
            (Status::Edited, _) => "This also deletes the changes you made to it.",
            (_, false) => "It's no longer in the Store, so you can't install it again.",
            _ => "You can install it again from the Store.",
        };
        let confirm = Confirmation {
            title: format!("Uninstall {}?", entry.name),
            message: Some(message.into()),
            confirm_title: "Uninstall".into(),
        };
        let uninstall = ActionSpec::new(UNINSTALL, "Uninstall").with_icon(Symbol::Trash).destructive().in_group(2);
        actions.push(ActionSpec { confirm: Some(confirm), ..uninstall });
    }
    actions
}

fn detail(entry: &StoreTheme) -> Detail {
    let mut parts = vec![format!("# {}", entry.name), entry.description.clone()];
    parts.extend(match &entry.status {
        Status::NeedsNewer(version) => Some(format!("> Needs ilao {version}. Update ilao to install it.")),
        Status::Edited => Some(
            "> You changed this Theme, so it isn't updated. To get the latest one, uninstall it and install it again."
                .into(),
        ),
        Status::UsersOwn => Some(format!(
            "> Your themes folder already has {}.json. Rename or delete it to install this one.",
            entry.id
        )),
        _ if !entry.listed => Some(match &entry.removed_because {
            Some(why) => format!("> Removed from the Store: {why}"),
            None => "> No longer in the Store. You can keep using it, but it won't be updated.".into(),
        }),
        _ => None,
    });
    parts.extend(entry.readme.clone());
    let mode = entry.theme.as_ref().map(|t| match t.appearance {
        Appearance::Light => "Light",
        Appearance::Dark => "Dark",
    });
    let fields = [
        ("Author", Some(entry.author.clone())),
        ("Mode", mode.map(String::from)),
        ("Updated", entry.updated.as_deref().map(day)),
        ("License", Some(entry.license.clone())),
    ];
    let filled = fields.into_iter().filter_map(|(label, text)| Some((label, text.filter(|t| !t.is_empty())?)));
    Detail {
        markdown: parts.join("\n\n"),
        metadata: filled.map(|(label, text)| MetadataEntry::new(label, &text)).collect(),
    }
}

fn day(at: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let date = at.split('T').next().unwrap_or(at);
    let parts: Vec<usize> = date.split('-').filter_map(|n| n.parse().ok()).collect();
    match parts[..] {
        [year, month @ 1..=12, day] => format!("{day} {} {year}", MONTHS[month - 1]),
        _ => date.into(),
    }
}

pub(crate) fn act(run: &ActionRun, snapshot: &StoreSnapshot) -> Option<Answer> {
    if run.result_id == NOTHING {
        return Some(Answer::Now(vec![Request::ChangeStore(StoreChange::Refresh)]));
    }
    let id = run.result_id.strip_prefix(PREFIX)?;
    let entry = snapshot.entries.iter().find(|e| e.id == id);
    let request = match run.action_id.as_str() {
        INSTALL => Request::ChangeStore(StoreChange::Install(id.into())),
        UPDATE => Request::ChangeStore(StoreChange::Update(id.into())),
        UNINSTALL => Request::ChangeStore(StoreChange::Uninstall(id.into())),
        USE => Request::ChangeSetting(SettingChange::Theme(Some(id.into()))),
        CHECK_FOR_UPDATES => Request::CheckForUpdates,
        SOURCE => Request::Open { target: format!("{REPO}/tree/main/themes/{id}") },
        REPORT => {
            let name = entry.map_or(id, |e| &e.name).replace(' ', "%20").replace(['&', '#'], "");
            Request::Open { target: format!("{REPO}/issues/new?title={name}%20(themes/{id}):%20") }
        }
        _ => return Some(Answer::Now(vec![])),
    };
    Some(Answer::Now(vec![request]))
}
