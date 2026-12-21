mod actions;
mod alarms;
mod approval;
mod arguments;
mod color_picking;
mod command_hotkeys;
mod dropdown;
mod favorites;
mod form;
mod frecency;
mod icons;
mod mouse;
mod navigation;
mod passwords;
pub mod protocol;
mod ranking;
mod recorder;
mod reload;
mod required_settings;
mod search;
mod selected_text;
pub mod settings;
mod settings_pages;
mod settings_views;
mod setup;
mod store;
mod store_plugins;
mod store_view;
#[cfg(feature = "testing")]
pub mod testing;
pub mod theme;
mod toasts;
mod updates;
mod views;

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

pub use approval::Approval;
pub use form::{Field, Form};
pub use frecency::{DecayingScore, Frecency};
pub use passwords::{Password, Passwords};
use protocol::{
    ActionSpec, FieldValue, Plugin, PluginFailure, QueryId, Ranking, Request, ResultSpec, RunId, SettingValues,
    ViewSpec,
};
pub use protocol::{
    ActionStyle, AppFolder, ClipboardContent, Confirmation, Conversion, Copied, CopiedFrom, Quantity, Rect,
    SystemAction, WindowChange,
};
pub use reload::Reload;
use serde::{Deserialize, Serialize};
pub use settings::Settings;
pub use settings_pages::{Category, Control, ControlKind, SettingsPages, SettingsRow, SettingsScreen, SidebarItem};
pub use settings_views::ID as SETTINGS_PLUGIN_ID;
pub use setup::{SetupScreen, SetupStep, SetupTheme};
pub use store::{CATALOGUE_URL, StoreChange};
pub use store_plugins::{FileHashes, NotPlaced, PackedFile};
pub use store_view::Shelves;
pub use theme::{Appearance, Backdrop, Colors, Theme};
pub use toasts::ToastId;
pub use updates::UpdateState;

pub const ROOT_SEARCH_DEADLINE: Duration = Duration::from_millis(8);

pub const KEEP_PLACE_FOR: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Timestamp(pub u64);

impl Timestamp {
    pub fn since(self, earlier: Timestamp) -> Duration {
        Duration::from_millis(self.0.saturating_sub(earlier.0))
    }

    pub fn plus(self, by: Duration) -> Timestamp {
        Timestamp(self.0 + by.as_millis() as u64)
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Input {
    Hotkey,
    QueryChanged(String),
    Key(Key),
    /// A key sent again because it's held down.
    KeyRepeated(Key),
    Shortcut(Shortcut),
    /// Move the selection by a page, where `rows` is how many rows fit in what is scrolled.
    Page {
        down: bool,
        rows: usize,
    },
    ActionFilterChanged(String),
    DropdownFilterChanged(String),
    FieldChanged {
        field: String,
        value: FieldValue,
    },
    Clicked(Target),
    DoubleClicked(Target),
    RightClicked(Target),
    /// A link in a Detail, by its address.
    LinkClicked(String),
    FocusLost,
    TrayQuit,
    #[serde(skip)]
    TrayClicked,
    #[serde(skip)]
    TraySettings,
    #[serde(skip)]
    SelectedTextRead {
        id: u32,
        text: Option<String>,
    },
    /// The colour the user picked, as an `Effect::PickColor` asked. None when they cancelled.
    #[serde(skip)]
    ColorPicked(Option<Color>),
    #[serde(skip)]
    ClipboardChanged {
        copied: Copied,
        from: Option<CopiedFrom>,
        excluded: bool,
    },
    LaunchedAgain,
    #[serde(skip)]
    RootSearchResults {
        plugin: String,
        query: QueryId,
        results: Vec<ResultSpec>,
    },
    #[serde(skip)]
    RootSearchFailed {
        plugin: String,
        query: QueryId,
        failure: PluginFailure,
    },
    #[serde(skip)]
    ViewResults {
        plugin: String,
        query: QueryId,
        list: ViewSpec,
    },
    #[serde(skip)]
    ViewFailed {
        plugin: String,
        query: QueryId,
        failure: PluginFailure,
    },
    /// The open View failed after it was drawn. It keeps showing what it last drew.
    #[serde(skip)]
    RedrawFailed {
        plugin: String,
        query: QueryId,
        failure: PluginFailure,
    },
    #[serde(skip)]
    Answered {
        plugin: String,
        run: RunId,
        requests: Vec<Request>,
    },
    #[serde(skip)]
    RunFailed {
        plugin: String,
        run: RunId,
        failure: PluginFailure,
    },
    /// A Plugin showed a toast or changed one. `news` is false for a change to one that already said its outcome,
    /// which the user may have dismissed.
    #[serde(skip)]
    Toast {
        plugin: String,
        id: ToastId,
        toast: Toast,
        news: bool,
    },
    /// Nothing can change a working toast any more, because of `failure` if there is one.
    #[serde(skip)]
    ToastEnded {
        id: ToastId,
        failure: Option<PluginFailure>,
    },
    #[serde(skip)]
    HotkeyUnavailable(String),
    /// Windows gave the launcher this hotkey, as an `Effect::RegisterHotkey` asked.
    #[serde(skip)]
    HotkeyRegistered(String),
    /// Windows gave the launcher a Command's Hotkey, as an `Effect::RegisterCommandHotkey` asked.
    #[serde(skip)]
    CommandHotkeyRegistered(String),
    /// Another app holds a Command's Hotkey.
    #[serde(skip)]
    CommandHotkeyUnavailable(String),
    /// A Command's Hotkey was pressed, anywhere in Windows.
    #[serde(skip)]
    CommandHotkeyPressed(String),
    /// Windows couldn't open what an `Effect::Open`, `OpenWith`, `ShowInExplorer`, `LaunchApp` or
    /// `LaunchAppAsAdministrator` named, given as the effect gave it.
    #[serde(skip)]
    OpenFailed {
        target: String,
    },
    /// ilao runs for the first time on this PC.
    #[serde(skip)]
    FirstStart,
    /// Whether Windows will start ilao when the user signs in, at startup and after each change.
    #[serde(skip)]
    StartAtLogin(StartAtLogin),
    /// Whether this copy can be updated, at startup, and then what each check or install came to.
    #[serde(skip)]
    UpdateState(UpdateState),
    /// Sent now and then, for the launcher to check for updates if it's time to.
    #[serde(skip)]
    UpdateCheckDue,
    /// The passwords saved before, at startup and ahead of the settings file.
    #[serde(skip)]
    Passwords(Passwords),
    /// The settings file as it is now, at startup and whenever it's saved. None when there is none.
    #[serde(skip)]
    SettingsFile(Option<String>),
    /// The settings file is there but couldn't be read.
    #[serde(skip)]
    SettingsUnreadable(String),
    #[serde(skip)]
    TimerFired(Timer),
    #[serde(skip)]
    WindowsAppearance(Appearance),
    #[serde(skip)]
    ThemesFolder(BTreeMap<String, String>),
    /// What was saved by `Effect::SaveInstalled` and `Effect::SaveCatalogue`, at startup.
    #[serde(skip)]
    StoreFiles {
        installed: Option<String>,
        catalogue: Option<String>,
    },
    /// The signed Catalogue, as an `Effect::FetchCatalogue` asked. None when it couldn't be fetched.
    #[serde(skip)]
    CatalogueFetched(Option<String>),
    /// An `Effect::SaveTheme` failed. `on_disk` is what the file still holds, if it's there.
    #[serde(skip)]
    ThemeNotSaved {
        file: String,
        on_disk: Option<String>,
    },
    /// Whether every file an `Effect::DownloadPlugin` asked for arrived as the Catalogue says it is.
    #[serde(skip)]
    PluginDownloaded {
        id: String,
        arrived: bool,
    },
    #[serde(skip)]
    PluginNotPlaced {
        id: String,
        why: NotPlaced,
    },
    /// Something uninstalled is still there.
    #[serde(skip)]
    NotDeleted {
        path: String,
    },
    /// Where the images an `Effect::FetchStoreIcons` asked for are, by SHA-256.
    #[serde(skip)]
    StoreIcons(BTreeMap<String, String>),
    /// What the file dialog for a FilePicker field answered. No paths means it was cancelled.
    #[serde(skip)]
    FilesChosen {
        field: String,
        paths: Vec<String>,
    },
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", content = "index", rename_all = "camelCase")]
pub enum Target {
    Result(usize),
    Action(usize),
    PrimaryAction,
    ActionsButton,
    Dropdown,
    DropdownOption(usize),
    Elsewhere,
    SearchBox,
    Argument(usize),
    Confirm,
    Cancel,
    Field(usize),
    Back,
    Sidebar(usize),
    Control([usize; 2]),
    TakeHotkey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    Alarm(u32),
    RootSearchDeadline(QueryId),
    Busy(RunId),
    Loading(u32),
    Idle(Timestamp),
    Recorded(u32),
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Key {
    Enter,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Tab,
    Space,
    /// Pressed in an Argument's box that has nothing to delete.
    Backspace,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

impl Shortcut {
    pub fn plain(key: &str) -> Self {
        Self { ctrl: false, shift: false, alt: false, key: key.into() }
    }

    pub fn ctrl(key: &str) -> Self {
        Self { ctrl: true, ..Self::plain(key) }
    }

    pub fn shift(key: &str) -> Self {
        Self { shift: true, ..Self::plain(key) }
    }

    pub fn ctrl_shift(key: &str) -> Self {
        Self { shift: true, ..Self::ctrl(key) }
    }

    pub fn alt(key: &str) -> Self {
        Self { alt: true, ..Self::plain(key) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Show,
    Hide {
        give_focus_back: bool,
    },
    LaunchApp {
        id: String,
    },
    LaunchAppAsAdministrator {
        id: String,
    },
    ShowInExplorer {
        path: String,
    },
    CopyToClipboard {
        text: String,
    },
    Open {
        target: String,
    },
    OpenWith {
        path: String,
    },
    Paste {
        text: String,
    },
    System {
        action: SystemAction,
    },
    SetVolume {
        level: u8,
    },
    PasteContent {
        content: ClipboardContent,
    },
    CopyContent {
        content: ClipboardContent,
    },
    ReadSelectedText {
        id: u32,
    },
    Suspend,
    Quit,
    Notify {
        title: String,
        message: String,
    },
    Remind {
        title: String,
        message: String,
    },
    ChooseFiles {
        field: String,
        multiple: bool,
        folders: bool,
    },
    StartTimer {
        timer: Timer,
        after: Duration,
    },
    SaveFrecency(Frecency),
    SetWindowLook {
        backdrop: Backdrop,
        appearance: Appearance,
    },
    RegisterHotkey {
        hotkey: String,
    },
    SaveSettings {
        text: String,
    },
    SavePassword {
        plugin: String,
        setting: String,
        password: Option<Password>,
    },
    RegisterCommandHotkey {
        hotkey: String,
    },
    UnregisterCommandHotkey {
        hotkey: String,
    },
    SetStartAtLogin {
        on: bool,
    },
    OpenFolder {
        folder: AppFolder,
    },
    OpenSettingsFile,
    /// Answered with an `Input::UpdateState`.
    CheckForUpdates,
    /// Installs the update the last check found, which restarts ilao. Answered only if that fails.
    InstallUpdate,
    Hud {
        message: String,
        kind: ToastKind,
    },
    Window {
        window: u64,
        change: WindowChange,
    },
    EndProcess {
        process: u32,
    },
    SetDarkMode {
        dark: bool,
    },
    /// Answered with an `Input::ColorPicked`.
    PickColor,
    /// Answered with an `Input::CatalogueFetched`.
    FetchCatalogue,
    SaveCatalogue {
        text: String,
    },
    SaveInstalled {
        text: String,
    },
    /// Writes a Theme to the themes folder. Answered only if that fails.
    SaveTheme {
        file: String,
        text: String,
    },
    DeleteTheme {
        file: String,
    },
    /// Downloads a Plugin's files to where `PlacePlugin` finds them. Answered with an `Input::PluginDownloaded`.
    DownloadPlugin {
        id: String,
        files: Vec<PackedFile>,
    },
    /// Puts a downloaded Plugin in the plugins folder and reloads it. Its folder may only be replaced if it holds
    /// exactly `replacing`. Answered with a reload, or an `Input::PluginNotPlaced`.
    PlacePlugin {
        id: String,
        replacing: Option<FileHashes>,
    },
    DeletePlugin {
        id: String,
        and_data: bool,
    },
    /// Answered with an `Input::StoreIcons`.
    FetchStoreIcons {
        files: Vec<PackedFile>,
    },
    /// The setup was finished or skipped, so it isn't shown at the next start.
    SetupFinished,
}

impl Effect {
    pub fn hud(message: &str) -> Self {
        Effect::Hud { message: message.into(), kind: ToastKind::Done }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenModel {
    pub visible: bool,
    pub busy: bool,
    pub view: View,
    pub action_panel: Option<ActionPanel>,
    pub action_panel_shortcut: Shortcut,
    pub toast: Option<Toast>,
    pub confirmation: Option<Confirmation>,
    pub confirmation_style: ActionStyle,
    /// Only `confirmation` shows, without the search box or Results behind it, in a window shrunk to it.
    pub only_confirmation: bool,
    pub approval: Option<Approval>,
    /// Settings or the Store is open, in a window larger than the launcher's.
    pub wide: bool,
    pub setup: Option<SetupScreen>,
    pub theme: Theme,
}

/// Where the page draws the launcher, in CSS pixels, in a window with room for every size it takes. `time` is how many
/// milliseconds it takes to get there.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub time: u32,
}

/// What the Shell's HUD window draws for an `Effect::Hud`. A newer `id` replaces an older one.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hud {
    pub id: u32,
    pub message: String,
    pub kind: ToastKind,
    pub theme: Theme,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    pub title: String,
    #[serde(default)]
    pub message: String,
    pub kind: ToastKind,
}

/// Whether a toast tells of something under way, of something done or of a problem.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToastKind {
    Working,
    Problem,
    Done,
}

impl Toast {
    pub fn problem(title: &str, message: &str) -> Self {
        Toast { title: title.into(), message: message.into(), kind: ToastKind::Problem }
    }

    pub fn done(title: &str, message: &str) -> Self {
        Toast { title: title.into(), message: message.into(), kind: ToastKind::Done }
    }

    fn failure(plugin_name: &str, failure: &PluginFailure) -> Self {
        let message = failure.describe();
        let verb = if failure.stopped() { "stopped" } else { "failed" };
        Toast::problem(&format!("{plugin_name} {verb}"), &message)
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionPanel {
    pub filter: String,
    pub actions: Vec<ActionRow>,
    /// The groups, each from the Action at its `start`, split by a line. One without a title has an empty one.
    pub sections: Vec<Section>,
    pub selected: Option<usize>,
    /// Shown in place of `actions` while a Command's Hotkey is recorded, which comes back as a change to the field
    /// "hotkey".
    pub recording: Option<HotkeyRecording>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HotkeyRecording {
    /// The Hotkey it has now.
    pub hotkey: Option<String>,
    /// What became of the last chord pressed. None while waiting for one, or for Windows' answer.
    pub verdict: Option<RecordingVerdict>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RecordingVerdict {
    /// Saved, and shown for a moment because of a warning or a Hotkey taken from another Command.
    Saved {
        hotkey: String,
        warning: Option<String>,
        taken_from: Option<String>,
    },
    /// Another Command has it. `Target::TakeHotkey` or Enter moves it here.
    Clash {
        hotkey: String,
        command: String,
        plugin: String,
    },
    Refused {
        problem: String,
    },
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActionRow {
    pub id: String,
    pub title: String,
    pub icon: Option<Icon>,
    pub shortcut: Option<Shortcut>,
    pub style: ActionStyle,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum View {
    RootSearch(ListView),
    Command(CommandView),
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandView {
    pub title: String,
    #[serde(flatten)]
    pub list: ListView,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListView {
    pub query: String,
    pub query_revision: u32,
    pub results: Vec<ResultRow>,
    /// Nothing was found for `query`. False while more may still be found.
    pub no_results: bool,
    /// Drawn in place of the Results when there are none.
    pub empty: Option<EmptyView>,
    pub placeholder: Option<String>,
    pub dropdown: Option<Dropdown>,
    pub sections: Vec<Section>,
    pub selected: Option<usize>,
    pub primary_action: Option<String>,
    pub primary_shortcut: Shortcut,
    pub has_actions: bool,
    pub layout: Layout,
    pub detail: Option<Detail>,
    pub form: Option<Form>,
    pub settings: Option<SettingsScreen>,
    pub shelves: Option<ShelvesScreen>,
    /// The boxes beside the search text for the selected Command's Arguments, each changed as a field with its id.
    pub arguments: Option<Arguments>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Arguments {
    pub fields: Vec<ArgumentField>,
    /// The box with the keyboard focus. The search box has it when there is none.
    pub focused: Option<usize>,
    /// The focused dropdown's options, while they are listed.
    pub choosing: Option<DropdownList>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArgumentField {
    pub id: String,
    pub title: String,
    pub required: bool,
    pub value: String,
    /// For a dropdown, the title of its choice, empty until one is made.
    pub chosen: Option<String>,
    /// It has to be filled in before the Command can run, and the user tried to.
    pub missing: bool,
}

/// The Store: its Results as cards, beside the selected one's Detail.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShelvesScreen {
    /// The colors to preview for each Result, for one that is a Theme.
    pub previews: Vec<Option<Colors>>,
    /// Shown above the cards.
    pub notice: Option<String>,
}

/// What a View shows when it has no Results.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EmptyView {
    pub title: String,
    pub description: String,
    pub icon: Option<Icon>,
}

/// What a View's Results are narrowed by, beside the search box. `title` is the chosen option's.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dropdown {
    pub title: String,
    pub shortcut: Shortcut,
    /// The options to choose from, while it is open.
    pub list: Option<DropdownList>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DropdownList {
    pub filter: String,
    pub options: Vec<DropdownRow>,
    pub sections: Vec<Section>,
    pub selected: Option<usize>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DropdownRow {
    pub title: String,
    pub chosen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartAtLogin {
    On,
    Off,
    #[default]
    NotInstalled,
}

/// A heading drawn above the Result at `start`, until the next one.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Section {
    pub title: String,
    pub start: usize,
}

impl Section {
    pub(crate) fn new(title: &str, start: usize) -> Self {
        Self { title: title.into(), start }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Layout {
    List {
        #[serde(default)]
        detail_pane: bool,
    },
    Grid {
        columns: u8,
    },
    Detail,
    Form,
}

impl Default for Layout {
    fn default() -> Self {
        Layout::List { detail_pane: false }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub markdown: String,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<MetadataEntry>>", optional))]
    pub metadata: Vec<MetadataEntry>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataEntry {
    pub label: String,
    pub text: String,
    /// Shown before the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
}

impl MetadataEntry {
    pub fn new(label: &str, text: &str) -> Self {
        Self { label: label.into(), text: text.into(), icon: None }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultRow {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<Icon>,
    /// Its title is muted and struck through.
    pub done: bool,
    pub answer: bool,
    pub conversion: Option<Conversion>,
    pub keyword: Option<String>,
    pub accessories: Vec<Accessory>,
    /// Where the row comes from, shown once something is typed: "Command", or the name of the Plugin that added it.
    pub source: Option<String>,
}

/// A small piece of information drawn at the right of a list row.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Accessory {
    /// Muted text, such as "12 MB".
    Text { text: String },
    /// A small rounded label, tinted with `color` when it has one.
    Tag {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        color: Option<Color>,
    },
    /// Key caps, such as `["Ctrl", "Alt", "V"]`.
    Keys { keys: Vec<String> },
    /// Whether something is on, drawn as a small switch.
    State { on: bool },
    /// The time left until `until`, in milliseconds since 1970, counting down as it's shown.
    Countdown {
        #[cfg_attr(test, ts(type = "number"))]
        until: Timestamp,
    },
}

#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Icon {
    App {
        id: String,
    },
    File {
        path: String,
    },
    Image {
        path: String,
    },
    Symbol {
        symbol: Symbol,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        color: Option<Color>,
        /// `false` draws the symbol itself in `color` instead of white on a tile of it, for one that shows a state,
        /// such as done. Without a `color` it takes the Theme's secondary text colour.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        tile: Option<bool>,
    },
    Emoji {
        emoji: String,
    },
    /// A one-colour logo: SVG path data in a 24×24 box, drawn white on a tile of `color`.
    Brand {
        path: String,
        color: Color,
    },
    /// A plain tile of `color`, for a Result that is a colour itself.
    Color {
        color: Color,
    },
    /// A letter on a tile of `color`, for a Plugin with no icon of its own.
    Letter {
        letter: String,
        color: Color,
    },
    /// The main colours of a Theme, or of a light and a dark one side by side. Only ilao's own Commands can use it.
    #[serde(skip_deserializing)]
    Theme {
        themes: Vec<ThemeSwatch>,
    },
}

/// A Theme's main colours, as CSS colours.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThemeSwatch {
    pub backdrop: String,
    pub background: String,
    pub accent: String,
}

impl Icon {
    pub fn symbol(symbol: Symbol) -> Self {
        Icon::Symbol { symbol, color: None, tile: None }
    }
}

/// A colour written `#rgb` or `#rrggbb`.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, type = "string"))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color(String);

impl Color {
    pub fn from_rgb([r, g, b]: [u8; 3]) -> Self {
        Color(format!("#{r:02x}{g:02x}{b:02x}"))
    }

    pub fn rgb(&self) -> [u8; 3] {
        let digits = self.0.trim_start_matches('#');
        let each = digits.len() / 3;
        std::array::from_fn(|part| {
            let digits = &digits[part * each..(part + 1) * each];
            let value = u8::from_str_radix(digits, 16).expect("a Color holds hex digits");
            if each == 1 { value * 17 } else { value }
        })
    }
}

impl std::str::FromStr for Color {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.strip_prefix('#').unwrap_or_default();
        if matches!(digits.len(), 3 | 6) && digits.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(Color(text.to_ascii_lowercase()))
        } else {
            Err(format!("\"{text}\" isn't a colour; write it as #rgb or #rrggbb"))
        }
    }
}

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.0
    }
}

#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Symbol {
    Window,
    Shield,
    Folder,
    Copy,
    Globe,
    Text,
    Settings,
    Clipboard,
    Search,
    Power,
    Moon,
    Sun,
    Lock,
    Trash,
    Refresh,
    Smile,
    Quote,
    Calculator,
    File,
    Image,
    Plus,
    Pencil,
    ExternalLink,
    Check,
    Close,
    Info,
    Play,
    Keyboard,
    Palette,
    List,
    ToggleLeft,
    ToggleRight,
    Type,
    ClipboardPaste,
    ListX,
    CircleX,
    Circle,
    CircleCheck,
    CircleCheckFilled,
    OctagonX,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Star,
    StarOff,
    Mail,
    Link,
    Timer,
    Pause,
    Restart,
    Book,
    Note,
    Pin,
    PinOff,
    Archive,
    ArchiveRestore,
    GitPullRequest,
    CircleDot,
    BookMarked,
    WindowLeftHalf,
    WindowRightHalf,
    WindowTopHalf,
    WindowBottomHalf,
    WindowMaximize,
    WindowAlmostMaximize,
    WindowCenter,
    WindowRestore,
    WindowNextDisplay,
    Pipette,
    Screenshot,
    PlayPause,
    NextTrack,
    PreviousTrack,
    VolumeUp,
    VolumeDown,
    VolumeMute,
}

impl ScreenModel {
    pub fn root_search(&self) -> &ListView {
        match &self.view {
            View::RootSearch(list) => list,
            View::Command(view) => panic!("expected Root Search, but {} is open", view.title),
        }
    }

    pub fn list(&self) -> &ListView {
        match &self.view {
            View::RootSearch(list) => list,
            View::Command(view) => &view.list,
        }
    }
}

pub struct Launcher {
    plugins: Vec<Box<dyn Plugin>>,
    installed: Vec<approval::Installed>,
    visible: bool,
    query: String,
    query_revision: u32,
    results: Vec<RootResult>,
    empty_sections: Vec<Section>,
    selected: usize,
    next_query: u32,
    pending: Option<search::Pending>,
    next_run: u32,
    running: Option<actions::Running>,
    finishing_in_background: Vec<actions::Running>,
    busy: bool,
    loading_bar: Option<views::LoadingBar>,
    next_loading: u32,
    next_recorder: u32,
    frecency: Frecency,
    now: Timestamp,
    action_panel: Option<actions::OpenActionPanel>,
    click_spent: bool,
    confirming: Option<actions::Confirming>,
    opened: Vec<actions::Opened>,
    reselect: Option<String>,
    earlier_search: Option<usize>,
    arguments: Option<arguments::TypedArguments>,
    reading: Option<selected_text::Reading>,
    next_reading: u32,
    picking_color: Option<String>,
    hidden_at: Option<Timestamp>,
    windows_appearance: Appearance,
    theme_files: BTreeMap<String, String>,
    theme: Theme,
    theme_problem: Option<String>,
    window_look: Option<(Backdrop, Appearance)>,
    toast: Option<Toast>,
    outcome_shown: Option<(ToastId, Toast)>,
    working_toasts: Vec<toasts::PluginToast>,
    choosing_files: bool,
    views: Vec<views::OpenView>,
    view_query: Option<QueryId>,
    settings: Settings,
    passwords: Passwords,
    settings_problem: Option<String>,
    plugin_settings_problems: Vec<String>,
    unread_saves: Vec<String>,
    delivered_settings: BTreeMap<String, SettingValues>,
    told_on: BTreeMap<String, bool>,
    hotkey: settings::HotkeyState,
    command_hotkeys: command_hotkeys::CommandHotkeys,
    start_at_login: StartAtLogin,
    updates: updates::Updates,
    settings_plugin: usize,
    settings_snapshot: Arc<Mutex<settings_views::SettingsSnapshot>>,
    alarms: alarms::Alarms,
    setup: Option<setup::Setup>,
    store: store::Store,
}

const RECENT_LIMIT: usize = 5;

impl Launcher {
    pub fn new(plugins: Vec<Box<dyn Plugin>>, frecency: Frecency) -> Self {
        Self::with_installed(plugins, vec![], frecency)
    }

    pub fn with_installed(
        mut plugins: Vec<Box<dyn Plugin>>,
        installed: Vec<Box<dyn Plugin>>,
        frecency: Frecency,
    ) -> Self {
        let settings_snapshot = Arc::new(Mutex::new(settings_views::SettingsSnapshot::default()));
        let settings_plugin = plugins.len();
        plugins.push(Box::new(settings_views::SettingsPlugin::new(settings_snapshot.clone())));
        let mut launcher = Self {
            plugins,
            installed: vec![],
            visible: false,
            query: String::new(),
            query_revision: 0,
            results: vec![],
            empty_sections: vec![],
            selected: 0,
            next_query: 0,
            pending: None,
            next_run: 0,
            running: None,
            finishing_in_background: vec![],
            busy: false,
            loading_bar: None,
            next_loading: 0,
            next_recorder: 0,
            frecency,
            now: Timestamp(0),
            action_panel: None,
            click_spent: false,
            confirming: None,
            opened: vec![],
            reselect: None,
            earlier_search: None,
            arguments: None,
            reading: None,
            next_reading: 0,
            picking_color: None,
            hidden_at: None,
            windows_appearance: Appearance::Dark,
            theme_files: BTreeMap::new(),
            theme: theme::shipped(Appearance::Dark),
            theme_problem: None,
            window_look: None,
            toast: None,
            outcome_shown: None,
            working_toasts: vec![],
            choosing_files: false,
            views: vec![],
            view_query: None,
            settings: Settings::default(),
            passwords: Passwords::new(),
            settings_problem: None,
            plugin_settings_problems: vec![],
            unread_saves: vec![],
            delivered_settings: BTreeMap::new(),
            told_on: BTreeMap::new(),
            hotkey: settings::HotkeyState::default(),
            command_hotkeys: command_hotkeys::CommandHotkeys::default(),
            start_at_login: StartAtLogin::NotInstalled,
            updates: updates::Updates::default(),
            settings_plugin,
            settings_snapshot,
            alarms: alarms::Alarms::default(),
            setup: None,
            store: store::Store::default(),
        };
        for plugin in installed {
            launcher.install(plugin);
        }
        launcher.settle_installed();
        launcher.settings_changed();
        launcher
    }

    pub fn handle(&mut self, input: Input, now: Timestamp) -> Vec<Effect> {
        let mut effects = self.take_in(input, now);
        self.follow_arguments();
        self.follow_practice();
        effects.extend(self.follow_loading());
        if self.window_look.is_some() {
            effects.extend(self.follow_shown_theme());
        }
        effects
    }

    fn take_in(&mut self, input: Input, now: Timestamp) -> Vec<Effect> {
        let input = match input {
            Input::KeyRepeated(_) if self.approval_screen().is_some() => return vec![],
            Input::KeyRepeated(Key::Up) if self.at_top_of_root_search() && !self.in_argument() => return vec![],
            Input::KeyRepeated(key) => Input::Key(key),
            input => input,
        };
        self.now = now;
        if self.reading.is_some() && input == Input::Key(Key::Enter) {
            return vec![];
        }
        if input.is_key() || input.is_click() || input.is_typing() {
            self.reading = None;
        }
        if input.is_key() {
            self.stop_waiting();
        }
        let mut click_spent = false;
        if input.is_key() || input.is_click() {
            self.reselect = None;
            self.selection_moves_freely();
        }
        if input.is_key() || input.is_click() || input.is_typing() {
            self.toast = None;
            self.forget_held_enter();
            click_spent = std::mem::take(&mut self.click_spent);
        }
        if let Some(effects) = self.recorder_input(&input) {
            return effects;
        }
        if let Some(effects) = self.setup_input(&input) {
            return effects;
        }
        if let Some(effects) = self.answer_approval(&input) {
            return effects;
        }
        if let Some(effects) = self.answer_confirmation(&input) {
            return effects;
        }
        if let Input::Key(key) = &input
            && self.action_panel.is_none()
            && !self.dropdown_open()
            && self.argument_key(*key)
        {
            return vec![];
        }
        match self.recorded(input) {
            Input::Hotkey if self.choosing_files => vec![],
            Input::Hotkey if self.visible => self.hide(true),
            Input::Hotkey => self.open(),
            Input::QueryChanged(text) => {
                self.earlier_search = None;
                self.focus_argument(None);
                self.action_panel = None;
                self.close_dropdown();
                self.abandon_run();
                if let Some(effects) = self.open_by_keyword(&text) {
                    return effects;
                }
                if let Some(effects) = self.query_changed_while_asking(&text) {
                    return effects;
                }
                let (text, keyword_dropped) = self.without_keyword(text);
                let effects = if keyword_dropped {
                    self.set_query(text)
                } else {
                    self.query = text;
                    self.select_top();
                    self.search()
                };
                self.typed_in_view();
                effects
            }
            Input::Key(key) if self.action_panel.is_some() => self.action_panel_key(key),
            Input::Key(key) if self.dropdown_open() => self.dropdown_key(key),
            Input::Key(key) if self.in_settings() => self.settings_key(key),
            Input::DoubleClicked(_) if click_spent => vec![],
            Input::DoubleClicked(target) => self.double_clicked(target),
            Input::Clicked(target) => self.clicked(target),
            Input::RightClicked(target) => self.right_clicked(target),
            Input::LinkClicked(address) => self.link_clicked(address),
            Input::ActionFilterChanged(text) => {
                self.filter_actions(text);
                vec![]
            }
            Input::DropdownFilterChanged(text) => {
                self.filter_options(text);
                vec![]
            }
            Input::FieldChanged { field, value: FieldValue::Text(value) } if !self.in_command_view() => {
                self.change_argument(&field, value);
                vec![]
            }
            Input::FieldChanged { field, value } => {
                if let Some(effects) = self.settings_field_changed(&field, value.clone()) {
                    return effects;
                }
                self.change_field(&field, value);
                vec![]
            }
            Input::FilesChosen { field, paths } => {
                self.choosing_files = false;
                if !paths.is_empty() {
                    self.change_field(&field, FieldValue::Files(paths));
                }
                vec![]
            }
            Input::Key(Key::Enter) if self.in_form() => vec![],
            Input::Key(Key::Tab) if self.in_form() => {
                self.focus_next_field();
                vec![]
            }
            Input::Key(Key::Enter) if self.hold_enter_for_bang() || self.hold_enter_for_view() => vec![],
            Input::Key(Key::Enter) => self.run_acted_on(PRIMARY),
            Input::Shortcut(shortcut) => self.shortcut_pressed(&shortcut),
            Input::Key(Key::Escape) if self.in_command_view() => self.leave_view(),
            Input::Key(Key::Escape) => self.hide(true),
            Input::Key(Key::Tab) => match self.results.get(self.selected).and_then(|r| r.completion.clone()) {
                Some(completion) => self.set_query(completion),
                None => vec![],
            },
            Input::Key(Key::Up) if self.at_top_of_root_search() => self.search_again(),
            Input::Key(key @ (Key::Up | Key::Down | Key::Left | Key::Right)) => {
                self.move_selection(key);
                vec![]
            }
            Input::Page { down, rows } => {
                self.page(down, rows);
                vec![]
            }
            Input::Key(Key::Space | Key::Backspace) | Input::KeyRepeated(_) => vec![],
            Input::FocusLost if self.choosing_files => vec![],
            Input::FocusLost if self.visible => self.hide(true),
            Input::FocusLost => vec![],
            Input::SelectedTextRead { id, text } => self.selected_text_read(id, text),
            Input::ColorPicked(color) => self.color_picked(color),
            Input::TrayQuit => vec![Effect::Quit],
            Input::TraySettings => self.open_settings(),
            Input::ClipboardChanged { excluded: true, .. } => vec![],
            Input::ClipboardChanged { copied, from, .. } => {
                for plugin in 0..self.plugins.len() {
                    let manifest = self.plugins[plugin].manifest();
                    let reads = manifest.permissions.contains(&protocol::Permission::ClipboardRead);
                    if reads && self.settings.enabled(&manifest.id) {
                        self.plugins[plugin].clipboard_changed(&copied, from.as_ref(), self.now);
                    }
                }
                vec![]
            }
            Input::LaunchedAgain | Input::TrayClicked => self.open(),
            Input::RootSearchResults { plugin, query, results } => self.answer_arrived(&plugin, query, results),
            Input::RootSearchFailed { plugin, query, failure } => self.root_search_failed(&plugin, query, &failure),
            Input::ViewResults { plugin, query, list } => self.view_results_arrived(&plugin, query, list),
            Input::ViewFailed { plugin, query, failure } => {
                self.view_failed(&plugin, query, &failure);
                vec![]
            }
            Input::RedrawFailed { plugin, query, failure } => {
                self.redraw_failed(&plugin, query, &failure);
                vec![]
            }
            Input::Answered { plugin, run, requests } => self.answered(&plugin, run, requests),
            Input::RunFailed { plugin, run, failure } => {
                self.run_failed(&plugin, run, &failure);
                vec![]
            }
            Input::TimerFired(Timer::Busy(run)) => {
                self.busy_timer_fired(run);
                vec![]
            }
            Input::TimerFired(Timer::Loading(id)) => {
                self.loading_timer_fired(id);
                vec![]
            }
            Input::Toast { plugin, id, toast, news } => self.plugin_toast(plugin, id, toast, news),
            Input::ToastEnded { id, failure } => self.plugin_toast_ended(id, failure.as_ref()),
            Input::HotkeyUnavailable(hotkey) => self.hotkey_unavailable(hotkey),
            Input::HotkeyRegistered(hotkey) => self.hotkey_registered(hotkey),
            Input::CommandHotkeyRegistered(hotkey) => self.command_hotkey_registered(hotkey),
            Input::CommandHotkeyUnavailable(hotkey) => self.command_hotkey_unavailable(hotkey),
            Input::CommandHotkeyPressed(hotkey) => self.command_hotkey_pressed(&hotkey),
            Input::OpenFailed { target } => self.open_failed(&target),
            Input::FirstStart => self.set_up(),
            Input::StartAtLogin(state) => {
                self.start_at_login = state;
                self.settings_changed();
                vec![]
            }
            Input::UpdateState(state) => self.update_state_changed(state),
            Input::UpdateCheckDue => {
                let mut effects = self.update_check_due();
                effects.extend(self.store_check_due());
                effects
            }
            Input::StoreFiles { installed, catalogue } => {
                self.store_read(installed, catalogue);
                vec![]
            }
            Input::CatalogueFetched(text) => self.catalogue_fetched(text),
            Input::ThemeNotSaved { file, on_disk } => self.theme_not_saved(&file, on_disk),
            Input::PluginDownloaded { id, arrived } => self.plugin_downloaded(&id, arrived),
            Input::PluginNotPlaced { id, why } => self.plugin_not_placed(&id, why),
            Input::NotDeleted { path } => {
                self.toast = Some(Toast::problem("Couldn't delete everything", &format!("Delete {path} yourself.")));
                vec![]
            }
            Input::StoreIcons(icons) => {
                self.store.icons.extend(icons);
                self.settings_changed();
                vec![]
            }
            Input::Passwords(passwords) => {
                self.passwords = passwords;
                vec![]
            }
            Input::SettingsFile(text) => self.settings_file_read(text),
            Input::SettingsUnreadable(problem) => self.settings_unreadable(problem),
            Input::TimerFired(Timer::Idle(hid_at)) if !self.visible && self.hidden_at == Some(hid_at) => {
                if self.has_unsaved_form() {
                    return vec![Effect::Suspend];
                }
                self.leave_command_views();
                let mut effects = self.set_query(String::new());
                effects.push(Effect::Suspend);
                effects
            }
            Input::TimerFired(Timer::Idle(_) | Timer::Recorded(_)) => vec![],
            Input::TimerFired(Timer::Alarm(key)) => self.alarm_went_off(key),
            Input::TimerFired(Timer::RootSearchDeadline(query)) => {
                self.deadline_passed(query);
                vec![]
            }
            Input::WindowsAppearance(appearance) => {
                self.windows_appearance = appearance;
                self.retheme()
            }
            Input::ThemesFolder(files) => {
                self.theme_files = files;
                let effects = self.retheme();
                self.settings_changed();
                effects
            }
        }
    }

    fn show(&mut self) -> Vec<Effect> {
        let hidden_for = self.hidden_at.filter(|_| !self.visible).map(|at| self.now.since(at));
        let moved_on = hidden_for.is_some_and(|hidden_for| hidden_for >= KEEP_PLACE_FOR) && !self.has_unsaved_form();
        self.visible = true;
        self.reading = None;
        let mut effects = vec![Effect::Show];
        if moved_on {
            self.leave_command_views();
            effects.extend(self.set_query(String::new()));
        } else {
            self.reselect = self.results.get(self.selected).map(|r| r.row.id.clone());
            effects.extend(self.search());
        }
        effects
    }

    fn hide(&mut self, give_focus_back: bool) -> Vec<Effect> {
        self.visible = false;
        self.hidden_at = Some(self.now);
        self.choosing_files = false;
        self.earlier_search = None;
        self.arguments = None;
        self.action_panel = None;
        self.close_dropdown();
        self.confirming = None;
        self.toast = None;
        self.forget_typed_passwords();
        self.forget_held_enter();
        self.abandon_run();
        self.cancel_pending();
        vec![
            Effect::Hide { give_focus_back },
            Effect::StartTimer { timer: Timer::Idle(self.now), after: KEEP_PLACE_FOR },
        ]
    }

    pub(crate) fn resolved_theme(&self, chosen: Option<&str>) -> (Theme, Option<String>) {
        let Some(chosen) = chosen else { return self.windows_theme(self.windows_appearance) };
        let file = format!("{}.json", chosen.to_lowercase());
        self.theme_in(&file, self.windows_appearance)
            .unwrap_or_else(|| (theme::shipped(self.windows_appearance), Some(not_in_folder(&file))))
    }

    pub(crate) fn windows_theme(&self, appearance: Appearance) -> (Theme, Option<String>) {
        let chosen = self.settings.windows_theme(appearance);
        let file = format!("{chosen}.json");
        self.theme_in(&file, appearance).unwrap_or_else(|| {
            let missing = (chosen != theme::default_file(appearance)).then(|| not_in_folder(&file));
            (theme::shipped(appearance), missing)
        })
    }

    fn theme_in(&self, file: &str, otherwise: Appearance) -> Option<(Theme, Option<String>)> {
        Some(match theme::from_file(self.theme_files.get(file)?) {
            Ok(theme) => (theme, None),
            Err(mistake) => (theme::shipped(otherwise), Some(format!("{file}: {mistake}"))),
        })
    }

    fn follow_shown_theme(&mut self) -> Option<Effect> {
        let shown = self.shown_theme();
        let look = (shown.backdrop, shown.appearance);
        if self.window_look == Some(look) {
            return None;
        }
        self.window_look = Some(look);
        Some(Effect::SetWindowLook { backdrop: look.0, appearance: look.1 })
    }

    fn retheme(&mut self) -> Vec<Effect> {
        let mut effects = vec![];
        let (theme, problem) = self.resolved_theme(self.settings.theme.clone().as_deref());
        if problem.is_some() && problem != self.theme_problem {
            effects.push(broken_theme(problem.as_deref().unwrap_or_default(), &theme));
        }
        self.theme_problem = problem;
        self.theme = theme;
        effects.extend(self.follow_shown_theme());
        effects
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn screen(&self) -> ScreenModel {
        ScreenModel {
            visible: self.visible,
            busy: self.busy || self.shows_loading(),
            view: self.view_screen(),
            action_panel: self.action_panel_screen(),
            action_panel_shortcut: actions::action_panel_shortcut(),
            toast: self.shown_toast(),
            confirmation: self.confirmation_screen(),
            confirmation_style: self.confirmation_style(),
            only_confirmation: self.asking_alone(),
            approval: self.approval_screen(),
            wide: self.in_settings() || self.shelves().is_some(),
            setup: self.setup_screen(),
            theme: self.shown_theme(),
        }
    }

    fn list_screen(&self) -> ListView {
        let labelled = !self.in_command_view() && !self.query.is_empty();
        let results: Vec<ResultRow> = self
            .results
            .iter()
            .map(|r| ResultRow { source: labelled.then(|| self.source_label(&r.source)), ..r.row.clone() })
            .collect();
        let settings = self.settings_screen();
        let in_sidebar = settings.as_ref().is_some_and(|s| !s.in_page);
        let selected = (!results.is_empty() && !in_sidebar).then_some(self.selected);
        let primary_action = self
            .settings_primary_action()
            .unwrap_or_else(|| self.selected_result().and_then(|r| r.actions.get(PRIMARY)).map(|a| a.title.clone()));
        let layout = self.layout();
        let shelves = self.shelves_screen();
        let shows_detail = shelves.is_some() || matches!(layout, Layout::List { detail_pane: true } | Layout::Detail);
        let detail = self.results.get(self.selected).and_then(|r| r.detail.clone()).filter(|_| shows_detail);
        let empty = self.empty_result().map(|r| EmptyView {
            title: r.row.title.clone(),
            description: r.row.subtitle.clone(),
            icon: r.row.icon.clone(),
        });
        ListView {
            query: self.query.clone(),
            query_revision: self.query_revision,
            no_results: results.is_empty() && !self.query.is_empty() && !self.may_find_more() && empty.is_none(),
            empty,
            placeholder: self.placeholder(),
            dropdown: self.dropdown_screen(),
            sections: self.sections(results.len()),
            results,
            selected,
            primary_action,
            primary_shortcut: self.primary_shortcut(),
            has_actions: self.has_actions(),
            layout,
            detail,
            form: self.form_screen(),
            settings,
            shelves,
            arguments: self.arguments_screen(),
        }
    }

    fn source_label(&self, source: &Source) -> String {
        match source {
            Source::Command { .. } | Source::Fallback { .. } => "Command".into(),
            Source::PluginResult { plugin, .. } | Source::ViewResult { plugin, .. } => self.manifest_of(*plugin).name,
        }
    }

    fn remember(&mut self, result: &RootResult) {
        let query = if result.ranking == Ranking::ByTitle { self.query.as_str() } else { "" };
        self.frecency.pick(&result.row.id, query, self.now);
        if let Some(seen) = self.saved_copy_of(result) {
            self.frecency.favorites_mut().refresh(&result.row.id, seen.clone());
            self.frecency.see(&result.row.id, seen);
        }
    }

    pub(crate) fn saved_copy_of(&self, result: &RootResult) -> Option<frecency::Seen> {
        let Source::PluginResult { plugin, result_id } = &result.source else { return None };
        Some(frecency::Seen {
            plugin: self.plugins[*plugin].manifest().id,
            result: ResultSpec {
                id: result_id.clone(),
                title: result.row.title.clone(),
                subtitle: result.row.subtitle.clone(),
                icon: result.row.icon.clone(),
                ranking: result.ranking,
                actions: result.actions.iter().filter(|a| !favorites::is_launchers_own(a)).cloned().collect(),
                completion: result.completion.clone(),
                detail: None,
                search_terms: result.search_terms.clone(),
                done: result.row.done,
                answer: result.row.answer,
                conversion: result.row.conversion.clone(),
                section: None,
                accessories: result.row.accessories.clone(),
            },
        })
    }

    fn select_top(&mut self) {
        self.selected = 0;
        self.reselect = None;
    }

    fn replace_query(&mut self, query: String) {
        self.earlier_search = None;
        self.query = query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.select_top();
    }

    fn set_query(&mut self, query: String) -> Vec<Effect> {
        self.replace_query(query);
        self.arguments = None;
        self.search()
    }

    fn set_query_at(&mut self, query: String, row: String) -> Vec<Effect> {
        self.replace_query(query);
        self.reselect = Some(row);
        let effects = self.search();
        self.stop_waiting();
        effects
    }
}

impl Input {
    fn is_key(&self) -> bool {
        matches!(self, Input::Key(_) | Input::Shortcut(_) | Input::Page { .. })
    }

    fn is_typing(&self) -> bool {
        matches!(self, Input::QueryChanged(_) | Input::ActionFilterChanged(_) | Input::DropdownFilterChanged(_))
    }

    fn is_click(&self) -> bool {
        matches!(self, Input::Clicked(_) | Input::DoubleClicked(_) | Input::RightClicked(_) | Input::LinkClicked(_))
    }
}

fn hotkey_unavailable(hotkey: &str) -> Effect {
    Effect::Notify {
        title: format!("ilao can't use {hotkey}"),
        message: format!(
            "Another app is using {hotkey}. Click ilao's tray icon to open it for now, or close that app and start ilao again."
        ),
    }
}

fn not_in_folder(file: &str) -> String {
    format!("{file} isn't in the themes folder")
}

fn broken_theme(problem: &str, instead: &Theme) -> Effect {
    let instead = match instead.appearance {
        Appearance::Light => "Light",
        Appearance::Dark => "Dark",
    };
    Effect::Notify {
        title: "ilao can't use your Theme".into(),
        message: format!("{problem}. Using the built-in {instead} Theme until it's fixed."),
    }
}

#[derive(Clone)]
struct RootResult {
    row: ResultRow,
    source: Source,
    ranking: Ranking,
    actions: Vec<ActionSpec>,
    completion: Option<String>,
    detail: Option<Detail>,
    search_terms: Vec<String>,
    section: Option<String>,
    arguments: BTreeMap<String, String>,
}

const PRIMARY: usize = 0;
const SECONDARY: usize = 1;

#[derive(Clone)]
enum Source {
    Command { plugin: usize, command_id: String },
    PluginResult { plugin: usize, result_id: String },
    ViewResult { plugin: usize, result_id: String },
    Fallback { plugin: usize, command_id: String },
}

impl Source {
    fn plugin(&self) -> usize {
        match self {
            Source::Command { plugin, .. }
            | Source::PluginResult { plugin, .. }
            | Source::ViewResult { plugin, .. }
            | Source::Fallback { plugin, .. } => *plugin,
        }
    }
}
