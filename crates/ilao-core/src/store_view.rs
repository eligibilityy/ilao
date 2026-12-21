use std::collections::BTreeMap;

use crate::{
    Accessory, Appearance, Color, Detail, Icon, Layout, MetadataEntry, Symbol, Theme,
    protocol::{
        ActionRun, ActionSpec, Answer, Confirmation, DropdownItemSpec, DropdownSpec, Request, ResultSpec, ViewSpec,
    },
    ranking,
    settings::SettingChange,
    settings_views::permission_title,
    store::{Kind, Status, StoreChange, StoreEntry, StoreSnapshot},
};

const COLUMNS: u8 = 2;
const PREFIX: &str = "store/";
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
const SETTINGS: &str = "plugin-settings";
pub(crate) const UNINSTALL: &str = "uninstall";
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
    Plugins,
    Themes,
    Installed,
}

const FILTERS: [(Filter, &str, &str); 4] = [
    (Filter::All, "all", "All"),
    (Filter::Plugins, "plugins", "Plugins"),
    (Filter::Themes, "themes", "Themes"),
    (Filter::Installed, "installed", "Installed"),
];

impl Filter {
    pub(crate) fn chosen(value: &str) -> Self {
        FILTERS.iter().find(|(_, id, _)| *id == value).map(|(filter, ..)| *filter).unwrap_or_default()
    }

    fn shows(self, entry: &StoreEntry) -> bool {
        match self {
            Filter::All => entry.listed,
            Filter::Plugins => entry.listed && entry.kind == Kind::Plugin,
            Filter::Themes => entry.listed && entry.kind == Kind::Theme,
            Filter::Installed => entry.status.is_installed(),
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Filter::Plugins => "Search plugins…",
            Filter::Themes => "Search themes…",
            Filter::All | Filter::Installed => "Search plugins and themes…",
        }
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
    let of_kind = |kind| {
        let shown: Vec<&StoreEntry> = snapshot.entries.iter().filter(|e| e.kind == kind && filter.shows(e)).collect();
        let terms: Vec<Vec<String>> =
            shown.iter().map(|e| [e.author.clone()].into_iter().chain(e.commands.clone()).collect()).collect();
        let found = ranking::matching(query, shown.iter().zip(&terms).map(|(e, terms)| (e.name.as_str(), &terms[..])));
        found.into_iter().map(|at| shown[at]).collect::<Vec<_>>()
    };
    let found: Vec<&StoreEntry> = [Kind::Plugin, Kind::Theme].into_iter().flat_map(of_kind).collect();
    let themes = found.iter().filter_map(|e| Some((result_id(e), e.theme.clone()?))).collect();
    let notice =
        snapshot.stale.as_deref().map(|at| format!("Couldn't refresh the Store. This list is from {}.", day(at)));
    ViewSpec {
        results: found.into_iter().map(result).collect(),
        layout: Layout::Grid { columns: COLUMNS },
        loading: Some(snapshot.loading && !snapshot.loaded),
        empty: Some(nothing(snapshot, filter, query)),
        placeholder: Some(filter.placeholder().into()),
        dropdown: Some(filter.dropdown()),
        shelves: Some(Shelves { themes, tries_on: filter == Filter::Themes, notice }),
        ..ViewSpec::default()
    }
}

fn nothing(snapshot: &StoreSnapshot, filter: Filter, query: &str) -> ResultSpec {
    let (title, subtitle, symbol) = match (snapshot.loaded, filter) {
        (false, _) => ("Couldn't Load the Store", "Check your connection and try again.", Symbol::Globe),
        (_, Filter::Installed) if query.is_empty() => {
            ("Nothing Installed", "Plugins and Themes you install are listed here.", Symbol::ArrowDown)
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

fn tag(status: &Status, blocked: bool) -> Option<String> {
    Some(match status {
        Status::New => return None,
        Status::Working { updating: true } => "Updating".into(),
        Status::Working { updating: false } => "Installing".into(),
        _ if blocked => "Turned Off".into(),
        Status::NeedsNewer(version) => format!("Needs ilao {version}"),
        Status::Installed | Status::Edited => "Installed".into(),
        Status::UpdateReady => "Update".into(),
        Status::UsersOwn => "Your Own".into(),
    })
}

fn folder(kind: Kind) -> &'static str {
    match kind {
        Kind::Plugin => "plugins",
        Kind::Theme => "themes",
    }
}

fn result_id(entry: &StoreEntry) -> String {
    format!("{PREFIX}{}/{}", folder(entry.kind), entry.id)
}

fn result(entry: &StoreEntry) -> ResultSpec {
    let tag = tag(&entry.status, entry.blocked).map(|text| Accessory::Tag { text, color: None::<Color> });
    ResultSpec {
        subtitle: entry.description.clone(),
        icon: Some(entry.icon.clone().unwrap_or_else(|| Icon::symbol(Symbol::Palette))),
        section: Some(if entry.kind == Kind::Plugin { "Plugins" } else { "Themes" }.into()),
        accessories: tag.into_iter().collect(),
        actions: actions(entry),
        detail: Some(detail(entry)),
        ..ResultSpec::new(&result_id(entry), &entry.name)
    }
}

fn actions(entry: &StoreEntry) -> Vec<ActionSpec> {
    let theme = entry.kind == Kind::Theme;
    let open = || match theme {
        true => ActionSpec::new(USE, "Use Theme").with_icon(Symbol::Palette),
        false => ActionSpec::new(SETTINGS, "Open Settings").with_icon(Symbol::Settings),
    };
    let install = if theme { "Install and Use" } else { "Install" };
    let mut actions = match &entry.status {
        Status::Working { .. } => return vec![],
        Status::New => vec![ActionSpec::new(INSTALL, install).with_icon(Symbol::ArrowDown)],
        Status::NeedsNewer(_) => {
            vec![ActionSpec::new(CHECK_FOR_UPDATES, "Check for Updates").with_icon(Symbol::Restart)]
        }
        Status::UpdateReady => vec![ActionSpec::new(UPDATE, "Update").with_icon(Symbol::ArrowDown), open()],
        Status::Installed | Status::Edited | Status::UsersOwn => vec![open()],
    };
    if entry.listed {
        actions.push(ActionSpec::new(SOURCE, "View Source").with_icon(Symbol::ExternalLink).in_group(1));
        actions.push(ActionSpec::new(REPORT, "Report a Problem").with_icon(Symbol::OctagonX).in_group(1));
    }
    actions.extend(uninstall(entry));
    actions
}

pub(crate) fn uninstall(entry: &StoreEntry) -> Option<ActionSpec> {
    entry.status.is_installed().then(|| {
        let message = match (&entry.status, entry.listed) {
            _ if entry.kind == Kind::Plugin => "This also deletes its data, settings and Hotkeys.",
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
        ActionSpec { confirm: Some(confirm), ..uninstall }
    })
}

fn note(entry: &StoreEntry) -> Option<String> {
    let theme = entry.kind == Kind::Theme;
    Some(match (&entry.status, &entry.removed_because) {
        (_, Some(why)) if entry.blocked => format!("Turned off: {why}"),
        (Status::NeedsNewer(version), _) => format!("Needs ilao {version}. Update ilao to install it."),
        (Status::Edited, _) => format!(
            "You changed this {}, so it isn't updated. To get the latest one, uninstall it and install it again.",
            if theme { "Theme" } else { "Plugin" }
        ),
        (Status::UsersOwn, _) if theme => {
            format!("Your themes folder already has {}.json. Rename or delete it to install this one.", entry.id)
        }
        (Status::UsersOwn, _) => {
            format!("{} is already in your plugins folder. Delete that copy to install this one.", entry.name)
        }
        _ if entry.listed => return None,
        (_, Some(why)) => format!("Removed from the Store: {why}"),
        _ => "No longer in the Store. You can keep using it, but it won't be updated.".into(),
    })
}

fn bullets(title: &str, items: impl Iterator<Item = String>) -> Option<String> {
    let items: Vec<String> = items.map(|item| format!("- {item}")).collect();
    (!items.is_empty()).then(|| format!("### {title}\n\n{}", items.join("\n")))
}

fn detail(entry: &StoreEntry) -> Detail {
    let mut parts = vec![format!("# {}", entry.name), entry.description.clone()];
    parts.extend(note(entry).map(|note| format!("> {note}")));
    parts.extend(bullets("Commands", entry.commands.iter().cloned()));
    parts.extend(bullets("Permissions", entry.permissions.iter().map(|p| permission_title(*p).into())));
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
    let (folder, id) = run.result_id.strip_prefix(PREFIX)?.split_once('/')?;
    let kind = if folder == "plugins" { Kind::Plugin } else { Kind::Theme };
    let entry = snapshot.entries.iter().find(|e| e.kind == kind && e.id == id);
    let request = match run.action_id.as_str() {
        INSTALL => Request::ChangeStore(StoreChange::Install(kind, id.into())),
        UPDATE => Request::ChangeStore(StoreChange::Update(kind, id.into())),
        UNINSTALL => Request::ChangeStore(StoreChange::Uninstall(kind, id.into())),
        SETTINGS => Request::ChangeStore(StoreChange::OpenSettings(id.into())),
        USE => Request::ChangeSetting(SettingChange::Theme(Some(id.into()))),
        CHECK_FOR_UPDATES => Request::CheckForUpdates,
        SOURCE => Request::Open { target: format!("{REPO}/tree/main/{folder}/{id}") },
        REPORT => {
            let name = entry.map_or(id, |e| &e.name).replace(' ', "%20").replace(['&', '#'], "");
            Request::Open { target: format!("{REPO}/issues/new?title={name}%20({folder}/{id}):%20") }
        }
        _ => return Some(Answer::Now(vec![])),
    };
    Some(Answer::Now(vec![request]))
}
