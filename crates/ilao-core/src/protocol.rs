use std::{collections::BTreeMap, sync::Arc, time::Duration};

use serde::{Deserialize, Serialize};

pub const MANIFEST_SCHEMA: &str = include_str!("../plugins/manifest.schema.json");
pub const MANIFEST_SCHEMA_FILE_NAME: &str = "manifest.schema.json";

use crate::{Accessory, Color, Detail, Icon, Layout, Shortcut, Symbol, Timestamp};

pub trait Plugin: Send {
    fn manifest(&self) -> Manifest;

    /// What the Plugin was read from. Empty for one that comes with ilao.
    fn files(&self) -> crate::FileHashes {
        crate::FileHashes::new()
    }

    fn run_command(&mut self, _run: &CommandRun) -> Answer {
        Answer::Now(vec![])
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(vec![])
    }

    fn cancel_root_search(&mut self, _query: QueryId) {}

    fn run_action(&mut self, _run: &ActionRun) -> Answer {
        Answer::Now(vec![])
    }

    fn view_results(&mut self, _query: &ViewQuery) -> ViewAnswer {
        ViewAnswer::Now(ViewSpec::default())
    }

    fn dropdown_changed(&mut self, _value: &str) {}

    fn close_view(&mut self, _still_open: usize) {}

    fn clipboard_changed(&mut self, _copied: &Copied, _from: Option<&CopiedFrom>, _at: Timestamp) {}

    fn settings_changed(&mut self, _values: &SettingValues) {}

    fn turned_on(&mut self, _on: bool) {}

    fn stop(&mut self) {}

    fn color_picked(&mut self, _color: &Color) -> Vec<Request> {
        vec![]
    }

    fn alarm(&mut self, _id: &str, _at: Timestamp) -> Vec<Request> {
        vec![]
    }
}

pub type SettingValues = BTreeMap<String, SettingValue>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copied {
    Text { text: String },
    Image { png: Vec<u8>, width: u32, height: u32 },
    Files { paths: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopiedFrom {
    pub app: String,
    pub exe: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardContent {
    Text { text: String },
    Image { path: String },
    Files { paths: Vec<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewQuery {
    pub id: QueryId,
    pub command_id: String,
    pub text: String,
    pub at: Timestamp,
    pub pushed: Vec<u32>,
    pub selected_text: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ViewAnswer {
    Now(ViewSpec),
    Later,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewSpec {
    pub results: Vec<ResultSpec>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Layout>", optional))]
    pub layout: Layout,
    /// The launcher filters the Results by title as the query changes, without asking the
    /// Plugin again.
    #[serde(default)]
    pub filtering: bool,
    /// Whether the View is still loading. Left out, it is while a request it sent is running.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub loading: Option<bool>,
    /// Shown in place of the Results while there are none: its title, its subtitle beneath, its icon and its Actions.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub empty: Option<ResultSpec>,
    /// Shown in the search box until something is typed. Left out, it is the View's title.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub placeholder: Option<String>,
    /// Put in the search box as the View opens, unless something was typed. The Results already answer it.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub search_text: Option<String>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub dropdown: Option<DropdownSpec>,
    /// Replaces the Command's title above the View, such as "Create Snippet" for a Form.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub title: Option<String>,
    /// The fields of a Form View. Its Actions are on its single Result.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub form: Option<Vec<FieldSpec>>,
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    pub settings: Option<crate::settings_pages::SettingsPages>,
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    pub shelves: Option<crate::Shelves>,
}

impl ViewSpec {
    pub fn searched(results: Vec<ResultSpec>) -> Self {
        Self { results, ..Self::default() }
    }
}

/// A dropdown beside the search box. The Plugin is told of each choice, and draws its View again.
#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DropdownSpec {
    pub items: Vec<DropdownItemSpec>,
    /// The chosen item's value.
    pub value: String,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DropdownItemSpec {
    pub value: String,
    pub title: String,
    /// The heading drawn above the item wherever it differs from the one before.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub section: Option<String>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldSpec {
    pub id: String,
    pub title: String,
    pub kind: FieldKind,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub placeholder: Option<String>,
    /// The value the field starts with, until the user changes it.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub value: Option<FieldValue>,
    /// Shown next to the field, such as "Enter a name".
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub error: Option<String>,
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    pub description: Option<String>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FieldKind {
    Text,
    /// Hidden as it's typed. What's typed is never sent back to the page.
    Password,
    TextArea,
    Dropdown {
        options: Vec<DropdownOption>,
    },
    Checkbox {
        #[serde(default)]
        #[cfg_attr(test, ts(optional))]
        label: Option<String>,
    },
    /// A day, as `YYYY-MM-DD`.
    Date,
    /// A key combination, recorded by pressing it, written like `Ctrl+Shift+K`.
    Hotkey,
    FilePicker {
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<bool>", optional))]
        multiple: bool,
        /// Chooses folders instead of files.
        #[serde(default)]
        #[cfg_attr(test, ts(as = "Option<bool>", optional))]
        folders: bool,
    },
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropdownOption {
    pub value: String,
    pub title: String,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldValue {
    Checked(bool),
    Text(String),
    Files(Vec<String>),
}

impl FieldValue {
    pub fn text(text: &str) -> Self {
        FieldValue::Text(text.into())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub struct CommandRun {
    pub id: RunId,
    pub command_id: String,
    pub query: String,
    pub arguments: BTreeMap<String, String>,
    pub selected_text: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionRun {
    pub id: RunId,
    pub result_id: String,
    pub action_id: String,
    pub in_view: bool,
    pub form: Option<BTreeMap<String, FieldValue>>,
    pub at: Timestamp,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Now(Vec<Request>),
    Later,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootSearchQuery {
    pub id: QueryId,
    pub text: String,
    pub deadline: Duration,
    pub at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub enum RootSearchAnswer {
    Now(Vec<ResultSpec>),
    Later,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversion {
    /// What was asked about, when it is one quantity, such as 2 inches in "2 inches to cm".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub asked: Option<Quantity>,
    pub answer: Quantity,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Quantity {
    /// An amount of money, written the user's own way, such as "₱128.35", with the currency's name beneath.
    /// `currency` is its ISO 4217 code, such as "PHP".
    Money { amount: f64, currency: String },
    /// A measurement written as it is shown, such as "2 in", with its unit's name beneath, such as "Inches".
    Measure { text: String, unit: String },
}

impl Quantity {
    pub fn money(amount: f64, currency: &str) -> Self {
        Self::Money { amount, currency: currency.into() }
    }

    pub fn measure(text: &str, unit: &str) -> Self {
        Self::Measure { text: text.into(), unit: unit.into() }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub subtitle: String,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Ranking>", optional))]
    pub ranking: Ranking,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<ActionSpec>>", optional))]
    pub actions: Vec<ActionSpec>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub completion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub detail: Option<Detail>,
    /// Other words the Result is found by besides its title, such as "wifi" for "Wi-Fi".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(as = "Option<Vec<String>>", optional))]
    pub search_terms: Vec<String>,
    /// Mutes a list row's title and strikes it through, such as a reminder that's done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub done: bool,
    /// Drawn large, as the answer to what was typed, such as a calculation: its subtitle is what it answers,
    /// such as "12 × 4", drawn on the left, and its title the answer, on the right. A `text` Accessory is
    /// drawn small beneath both, such as where the numbers came from.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub answer: bool,
    /// With `answer`, what was converted into what, drawn on either side in place of the subtitle and title,
    /// each with its name beneath, such as "2 in" over "Inches".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub conversion: Option<Conversion>,
    /// The heading of a View's Result, drawn above it wherever it differs from the one before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub section: Option<String>,
    /// Drawn at the right of a list row, before its Keyword and where it comes from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(as = "Option<Vec<Accessory>>", optional))]
    pub accessories: Vec<Accessory>,
}

impl ResultSpec {
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: String::new(),
            icon: None,
            ranking: Ranking::ByTitle,
            actions: vec![],
            completion: None,
            detail: None,
            search_terms: vec![],
            done: false,
            answer: false,
            conversion: None,
            section: None,
            accessories: vec![],
        }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
    /// Ignored on the first Action; the second runs with it as well as with Ctrl+Enter. The
    /// launcher keeps Ctrl+K, Ctrl+P, Shift+Esc, Alt+Up, Alt+Down and the text-editing chords (Ctrl with A,
    /// C, V, X, Y, Z, Backspace, Delete, arrows, Home, End, and Ctrl+Shift+Z) for itself.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub shortcut: Option<Shortcut>,
    /// Asked in the launcher before the Action runs, for one that can't be undone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub confirm: Option<Confirmation>,
    #[serde(default, skip_serializing_if = "ActionStyle::is_normal")]
    #[cfg_attr(test, ts(as = "Option<ActionStyle>", optional))]
    pub style: ActionStyle,
    /// Neighbouring Actions with the same number are one group in the Action Panel, with a line between groups.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<u32>", optional))]
    pub group: u32,
    /// Shown above the group. Give it to every Action of the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub group_title: Option<String>,
    #[serde(skip)]
    #[doc(hidden)]
    pub launchers_own: bool,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionStyle {
    #[default]
    Normal,
    /// Drawn in the Theme's `danger` color, for what deletes or loses something. It doesn't ask first by itself.
    Destructive,
}

impl ActionStyle {
    fn is_normal(&self) -> bool {
        *self == Self::Normal
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Confirmation {
    /// A question, such as "Shut down your PC?".
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub message: Option<String>,
    /// The confirming button, such as "Shut Down".
    pub confirm_title: String,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SystemAction {
    Lock,
    Sleep,
    Restart,
    ShutDown,
    SignOut,
    EmptyRecycleBin,
    PlayPause,
    NextTrack,
    PreviousTrack,
    VolumeUp,
    VolumeDown,
    ToggleMute,
}

impl ActionSpec {
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            shortcut: None,
            confirm: None,
            style: ActionStyle::Normal,
            group: 0,
            group_title: None,
            launchers_own: false,
        }
    }

    pub fn in_group(self, group: u32) -> Self {
        Self { group, ..self }
    }

    pub fn destructive(self) -> Self {
        Self { style: ActionStyle::Destructive, ..self }
    }

    pub fn with_icon(self, symbol: Symbol) -> Self {
        Self { icon: Some(Icon::symbol(symbol)), ..self }
    }

    pub fn with_shortcut(self, shortcut: Shortcut) -> Self {
        Self { shortcut: Some(shortcut), ..self }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ranking {
    /// Matched and ranked by its title against what was typed, with Frecency.
    #[default]
    ByTitle,
    /// Shown first, in the Plugin's order: the Plugin matched it to the query itself. With
    /// nothing typed, shown above Favorites in a section named after the Plugin, such as
    /// running timers.
    FromQuery,
    /// Shown after every other Result but Fallback Commands, in the Plugin's order.
    Last,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PluginFailure {
    Threw(String),
    TookTooLong(Duration),
    TooMuchMemory(usize),
}

impl PluginFailure {
    pub fn stopped(&self) -> bool {
        matches!(self, PluginFailure::TookTooLong(_) | PluginFailure::TooMuchMemory(_))
    }

    pub fn describe(&self) -> String {
        match self {
            PluginFailure::Threw(error) => error.clone(),
            PluginFailure::TookTooLong(limit) => format!("It took longer than {}.", seconds(*limit)),
            PluginFailure::TooMuchMemory(cap) => format!("It used more than {} MB of memory.", cap / (1024 * 1024)),
        }
    }
}

fn seconds(duration: Duration) -> String {
    let ms = duration.as_millis();
    if ms.is_multiple_of(1000) { format!("{} s", ms / 1000) } else { format!("{ms} ms") }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    QuitLauncher,
    LaunchApp { id: String },
    LaunchAppAsAdministrator { id: String },
    ShowInExplorer { path: String },
    CopyToClipboard { text: String },
    Open { target: String },
    OpenWith { path: String },
    SetQuery { text: String },
    Paste { text: String },
    System { action: SystemAction },
    SetVolume { level: u8 },
    PasteContent { content: ClipboardContent },
    CopyContent { content: ClipboardContent },
    PushView { id: u32 },
    PopView,
    ChangeSetting(crate::settings::SettingChange),
    ChangeStore(crate::StoreChange),
    OpenFolder { folder: AppFolder },
    OpenSettingsFile,
    OpenSettings,
    CheckForUpdates,
    InstallUpdate,
    SetUp,
    Hud { message: String },
    Window { window: u64, change: WindowChange },
    EndProcess { process: u32 },
    SetDarkMode { dark: bool },
    PickColor,
    Alarm { id: String, at: Timestamp },
    Remind { title: String, message: String },
    Refresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowChange {
    Focus,
    Close,
    Place(Rect),
    Maximize,
    Restore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppFolder {
    Themes,
    Plugins,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    #[serde(rename = "$schema", default)]
    #[cfg_attr(test, ts(optional))]
    pub schema: Option<String>,
    pub id: String,
    pub name: String,
    pub api_version: u32,
    /// One short sentence saying what the Plugin does, shown in Settings.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub description: Option<String>,
    /// The GitHub username of whoever made the Plugin. The Store needs it.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub author: Option<String>,
    /// The Plugin's license as an SPDX id, such as "MIT". The Store needs it.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub license: Option<String>,
    /// Shown for its Commands that have no icon of their own, and for its Results that have none.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
    /// The tile its symbols are drawn on. Without one, a colour is picked from the Plugin's id.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub color: Option<Color>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<CommandSpec>>", optional))]
    pub commands: Vec<CommandSpec>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub root_search: bool,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub bangs: bool,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<FallbackSpec>>", optional))]
    pub fallbacks: Vec<FallbackSpec>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<Permission>>", optional))]
    pub permissions: Vec<Permission>,
    /// The Plugin's own settings. The launcher draws a form for them in Settings.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<SettingSpec>>", optional))]
    pub settings: Vec<SettingSpec>,
}

impl Manifest {
    pub fn problem(&self) -> Option<String> {
        let may_read = self.permissions.contains(&Permission::SelectedText);
        let refused = self.commands.iter().find(|c| c.selected_text && !may_read).map(|c| {
            let name = Permission::SelectedText.name();
            format!("{} uses Selected Text, so the Plugin needs the \"{name}\" Permission.", c.title)
        });
        let begins_with_a_choice = |c: &&CommandSpec| c.arguments.first().is_some_and(|a| a.kind != ArgumentKind::Text);
        let unfillable = |c: &&CommandSpec| begins_with_a_choice(c) && self.fallbacks.iter().any(|f| f.id == c.id);
        let text_first = |c: &CommandSpec| {
            format!("{} is also a Fallback Command, so its first argument must be a text box.", c.title)
        };
        refused
            .or_else(|| self.commands.iter().find_map(CommandSpec::problem))
            .or_else(|| self.commands.iter().find(unfillable).map(text_first))
    }

    pub fn described(self, description: &str) -> Self {
        Self { description: Some(description.into()), ..self }
    }

    pub fn with_icon_and_color(self, symbol: Symbol, color: &str) -> Self {
        Self { icon: Some(Icon::symbol(symbol)), color: Some(color.parse().expect("a valid colour")), ..self }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSpec {
    /// The setting's key in the Plugin's values, such as "retentionDays".
    pub id: String,
    pub title: String,
    /// One short sentence saying what it's for or where to find it. A checkbox with a label shows the label instead.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub description: Option<String>,
    pub kind: SettingKind,
    /// The value until the user sets one. Left out, it is empty, unchecked, or the first option.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub default: Option<SettingValue>,
    /// The launcher asks for it before opening any of the Plugin's Commands while the user hasn't set it.
    /// Never asked for with a default, nor for a checkbox.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub required: bool,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum SettingKind {
    Text {
        #[serde(default)]
        #[cfg_attr(test, ts(optional))]
        placeholder: Option<String>,
    },
    /// Hidden as it's typed, encrypted by Windows and never in the settings file. It can't have a default:
    /// it is empty until the user sets it.
    Password {
        #[serde(default)]
        #[cfg_attr(test, ts(optional))]
        placeholder: Option<String>,
    },
    /// Inclusive bounds.
    Number {
        #[serde(default)]
        #[cfg_attr(test, ts(optional))]
        min: Option<f64>,
        #[serde(default)]
        #[cfg_attr(test, ts(optional))]
        max: Option<f64>,
    },
    Checkbox {
        #[serde(default)]
        #[cfg_attr(test, ts(optional))]
        label: Option<String>,
    },
    Dropdown {
        options: Vec<DropdownOption>,
    },
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    Checked(bool),
    Number(f64),
    Text(String),
}

impl Serialize for SettingValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            SettingValue::Checked(checked) => serializer.serialize_bool(*checked),
            SettingValue::Number(n) if n.fract() == 0.0 && n.abs() < 9e15 => serializer.serialize_i64(*n as i64),
            SettingValue::Number(n) => serializer.serialize_f64(*n),
            SettingValue::Text(text) => serializer.serialize_str(text),
        }
    }
}

impl SettingValue {
    pub fn text(text: &str) -> Self {
        SettingValue::Text(text.into())
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
    /// One short sentence saying what the Command does, shown in Settings.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub description: Option<String>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<CommandMode>", optional))]
    pub mode: CommandMode,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub keyword: Option<String>,
    /// Asked before a no-view Command runs, for one that can't be undone.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub confirm: Option<Confirmation>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<ActionStyle>", optional))]
    pub style: ActionStyle,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
    /// Boxes beside the search text that the user fills in before a no-view Command runs. At most three.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<ArgumentSpec>>", optional))]
    pub arguments: Vec<ArgumentSpec>,
    /// Reads the text selected in the app the user was in before the Command starts, for `selectedText()` to return.
    /// Needs the `selected-text` Permission.
    #[serde(default, rename = "selectedText")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub selected_text: bool,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArgumentSpec {
    /// The name the Command's function gets its value by.
    pub id: String,
    /// Shown in the box until something is typed, such as "Level".
    pub title: String,
    /// Text when left out.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<ArgumentKind>", optional))]
    pub kind: ArgumentKind,
    /// The Command doesn't run until it's filled in.
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub required: bool,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ArgumentKind {
    #[default]
    Text,
    Dropdown {
        options: Vec<DropdownOption>,
    },
}

const MOST_ARGUMENTS: usize = 3;

impl CommandSpec {
    fn problem(&self) -> Option<String> {
        let (title, arguments) = (&self.title, &self.arguments);
        if !arguments.is_empty() && self.mode == CommandMode::View {
            return Some(format!("{title} opens a View, so it can't have arguments."));
        }
        if arguments.len() > MOST_ARGUMENTS {
            return Some(format!("{title} can have at most {MOST_ARGUMENTS} arguments."));
        }
        arguments.iter().enumerate().find_map(|(at, argument)| {
            let id = &argument.id;
            if arguments[..at].iter().any(|a| a.id == *id) {
                return Some(format!("{title} has two arguments with the id \"{id}\"."));
            }
            let empty = matches!(&argument.kind, ArgumentKind::Dropdown { options } if options.is_empty());
            empty.then(|| format!("{title}'s argument \"{id}\" has no options."))
        })
    }
}

impl CommandSpec {
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            mode: CommandMode::NoView,
            keyword: None,
            confirm: None,
            style: ActionStyle::Normal,
            icon: None,
            arguments: vec![],
            selected_text: false,
        }
    }

    pub fn described(self, description: &str) -> Self {
        Self { description: Some(description.into()), ..self }
    }

    pub fn view(self, keyword: &str) -> Self {
        Self { mode: CommandMode::View, keyword: Some(keyword.into()), ..self }
    }

    pub fn with_icon(self, symbol: Symbol) -> Self {
        Self { icon: Some(Icon::symbol(symbol)), ..self }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CommandMode {
    #[default]
    NoView,
    View,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FallbackSpec {
    /// The Command it runs with what was typed. A View Command opens with it as its search text.
    pub id: String,
    pub title: String,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
    /// Offered only when what was typed is a single word.
    #[serde(default, rename = "singleWord")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub single_word: bool,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    Network,
    ClipboardRead,
    ClipboardWrite,
    Paste,
    Open,
    RunProcess,
    System,
    SelectedText,
}

impl Permission {
    pub fn name(self) -> &'static str {
        match self {
            Permission::Network => "network",
            Permission::ClipboardRead => "clipboard-read",
            Permission::ClipboardWrite => "clipboard-write",
            Permission::Paste => "paste",
            Permission::Open => "open",
            Permission::RunProcess => "run-process",
            Permission::System => "system",
            Permission::SelectedText => "selected-text",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_manifest_schema_matches_the_manifest_type() {
        let schema = serde_json::to_string_pretty(&schemars::schema_for!(Manifest)).unwrap() + "\n";
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/plugins/manifest.schema.json");
        if schema != MANIFEST_SCHEMA.replace("\r\n", "\n") {
            std::fs::write(path, &schema).unwrap();
            panic!("plugins/manifest.schema.json was out of date and has been rewritten. Run the tests again.");
        }
    }

    #[test]
    fn the_bangs_manifest_is_valid() {
        let manifest: Manifest = serde_json::from_str(include_str!("../../../plugins/bangs/manifest.json")).unwrap();
        assert!(manifest.bangs);
    }
}
