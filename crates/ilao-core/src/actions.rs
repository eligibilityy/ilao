use std::{sync::Arc, time::Duration};

use crate::{
    ActionPanel, ActionRow, Effect, HotkeyRecording, Input, Key, Launcher, PRIMARY, RootResult, SECONDARY, Section,
    Shortcut, Source, Target, Timer, Toast,
    dropdown::dropdown_shortcut,
    favorites::is_launchers_own,
    navigation::{is_vertical_arrow_chord, jumped, kept_by_launcher, root_search_shortcut},
    protocol::{
        ActionRun, ActionStyle, Answer, ClipboardContent, CommandRun, Confirmation, FieldValue, PluginFailure, Ranking,
        Request, RunId, WindowChange,
    },
    ranking,
    settings::SettingChange,
    settings_views::checked_hotkey,
    updates,
};

pub(crate) const BUSY_AFTER: Duration = Duration::from_millis(150);

pub(crate) struct Running {
    id: RunId,
    plugin: usize,
    result: RootResult,
    searched: Option<String>,
}

pub(crate) struct Opened {
    target: String,
    title: String,
}

pub(crate) enum Confirming {
    Action { result: Box<RootResult>, index: usize, by_hotkey: bool, alone: bool },
    Discard { to_root_search: bool },
}

pub(crate) struct OpenActionPanel {
    result: RootResult,
    filter: String,
    selected: usize,
    recording: Option<Recording>,
}

#[derive(Default)]
struct Recording {
    waits_for: Option<String>,
    error: Option<String>,
}

pub(crate) fn action_panel_shortcut() -> Shortcut {
    Shortcut::ctrl("K")
}

pub(crate) fn settings_shortcut() -> Shortcut {
    Shortcut::ctrl(",")
}

impl OpenActionPanel {
    fn shown(&self) -> Vec<usize> {
        ranking::matching(&self.filter, self.result.actions.iter().map(|a| (a.title.as_str(), &[][..])))
    }

    fn sections(&self) -> Vec<Section> {
        let mut sections = vec![];
        let mut last = None;
        for (place, index) in self.shown().into_iter().enumerate() {
            let action = &self.result.actions[index];
            let group = Some((is_launchers_own(action), action.group));
            if group != last {
                sections.push(Section::new(action.group_title.as_deref().unwrap_or_default(), place));
                last = group;
            }
        }
        sections
    }
}

impl Launcher {
    pub(crate) fn run_acted_on(&mut self, index: usize) -> Vec<Effect> {
        let Some(result) = self.acted_on() else { return vec![] };
        if result.actions.get(index).is_some_and(is_launchers_own) {
            return vec![];
        }
        self.run_action(result, index)
    }

    fn acted_on(&self) -> Option<RootResult> {
        match &self.action_panel {
            Some(panel) => Some(panel.result.clone()),
            None if self.settings_screen().is_some_and(|s| !s.in_page) => None,
            None => self.selected_result().cloned().map(|r| self.with_launchers_actions(r)),
        }
    }

    pub(crate) fn shortcut_pressed(&mut self, shortcut: &Shortcut) -> Vec<Effect> {
        if *shortcut == action_panel_shortcut() {
            return self.toggle_action_panel();
        }
        if *shortcut == root_search_shortcut() {
            return self.leave_for_root_search();
        }
        if *shortcut == dropdown_shortcut() {
            self.toggle_dropdown();
            return vec![];
        }
        if self.dropdown_open() && *shortcut != settings_shortcut() {
            return vec![];
        }
        if *shortcut == settings_shortcut() && !self.in_settings() {
            let typed_for = self.results.get(self.selected).filter(|_| !self.query.is_empty());
            let plugin = match self.views.last() {
                Some(view) => Some(view.plugin()),
                None => typed_for.map(|r| r.source.plugin()),
            };
            let category = plugin.and_then(|plugin| self.settings_category_of(plugin));
            return self.open_settings_at(category);
        }
        if let Some(effects) = self.settings_shortcut(shortcut) {
            return effects;
        }
        if is_vertical_arrow_chord(shortcut) {
            if !self.jump_action_section(shortcut) {
                self.jump_section(shortcut);
            }
            return vec![];
        }
        if *shortcut == Shortcut::ctrl("Enter") {
            return self.run_acted_on(if self.in_form() { PRIMARY } else { SECONDARY });
        }
        if *shortcut == Shortcut::shift("Tab") && self.in_form() {
            self.focus_previous_field();
            return vec![];
        }
        if *shortcut == Shortcut::shift("Tab") && self.action_panel.is_none() && self.focus_previous_argument() {
            return vec![];
        }
        let Some(result) = self.acted_on() else { return vec![] };
        let own_shortcut = |(_, a): &(usize, &crate::protocol::ActionSpec)| a.shortcut.as_ref() == Some(shortcut);
        let launchers_first = result.actions.iter().enumerate().rev().filter(|(_, a)| is_launchers_own(a));
        let plugins = result.actions.iter().enumerate().filter(|(_, a)| !is_launchers_own(a));
        match launchers_first.chain(plugins).find(own_shortcut).map(|(index, _)| index) {
            Some(index) => self.run_action(result, index),
            None => vec![],
        }
    }

    pub(crate) fn action_panel_key(&mut self, key: Key) -> Vec<Effect> {
        let Some(panel) = self.action_panel.as_mut() else { return vec![] };
        if panel.recording.is_some() {
            panel.recording.take_if(|_| key == Key::Escape);
            return vec![];
        }
        let shown = panel.shown();
        match key {
            Key::Up => panel.selected = panel.selected.saturating_sub(1),
            Key::Down => panel.selected = (panel.selected + 1).min(shown.len().saturating_sub(1)),
            Key::Escape => self.action_panel = None,
            Key::Tab | Key::Left | Key::Right | Key::Space | Key::Backspace => {}
            Key::Enter => {
                let selected = panel.selected;
                return self.run_shown_action(selected);
            }
        }
        vec![]
    }

    pub(crate) fn page_action_panel(&mut self, paged: impl Fn(usize, usize) -> usize) -> bool {
        let Some(panel) = self.action_panel.as_mut() else { return false };
        panel.selected = paged(panel.selected, panel.shown().len());
        true
    }

    fn jump_action_section(&mut self, shortcut: &Shortcut) -> bool {
        let Some(panel) = self.action_panel.as_mut() else { return false };
        let starts = panel.sections().into_iter().map(|s| s.start).collect();
        panel.selected = jumped(shortcut, starts, panel.selected, panel.shown().len());
        true
    }

    pub(crate) fn run_shown_action(&mut self, place: usize) -> Vec<Effect> {
        let Some(panel) = self.action_panel.as_ref() else { return vec![] };
        let Some(&index) = panel.shown().get(place) else { return vec![] };
        let result = panel.result.clone();
        self.run_action(result, index)
    }

    pub(crate) fn select_shown_action(&mut self, place: usize) {
        if let Some(panel) = self.action_panel.as_mut()
            && place < panel.shown().len()
        {
            panel.selected = place;
        }
    }

    pub(crate) fn filter_actions(&mut self, filter: String) {
        if let Some(panel) = self.action_panel.as_mut() {
            panel.filter = filter;
            panel.selected = 0;
        }
    }

    pub(crate) fn toggle_action_panel(&mut self) -> Vec<Effect> {
        if self.action_panel.take().is_some() {
            return vec![];
        }
        self.close_dropdown();
        if let Some(result) = self.acted_on().filter(|r| !r.actions.is_empty()) {
            self.action_panel = Some(OpenActionPanel { result, filter: String::new(), selected: 0, recording: None });
        }
        vec![]
    }

    pub(crate) fn has_actions(&self) -> bool {
        self.acted_on().is_some_and(|r| !r.actions.is_empty())
    }

    pub(crate) fn primary_shortcut(&self) -> Shortcut {
        if self.in_form() { Shortcut::ctrl("Enter") } else { Shortcut::plain("Enter") }
    }

    pub(crate) fn action_panel_screen(&self) -> Option<ActionPanel> {
        let panel = self.action_panel.as_ref()?;
        let in_form = self.in_form();
        let actions: Vec<ActionRow> = panel
            .shown()
            .into_iter()
            .map(|index| (index, &panel.result.actions[index]))
            .map(|(index, a)| ActionRow {
                id: a.id.clone(),
                title: a.title.clone(),
                icon: a.icon.clone(),
                style: a.style,
                shortcut: match index {
                    _ if is_launchers_own(a) => a.shortcut.clone(),
                    PRIMARY => Some(self.primary_shortcut()),
                    SECONDARY if in_form => None,
                    SECONDARY => Some(Shortcut::ctrl("Enter")),
                    _ => a.shortcut.clone().filter(|s| !kept_by_launcher(s)),
                },
            })
            .collect();
        let selected = (!actions.is_empty()).then_some(panel.selected);
        let recording = panel.recording.as_ref().map(|recording| HotkeyRecording {
            hotkey: self.hotkey_of(&panel.result.row.id).map(String::from),
            error: recording.error.clone(),
        });
        Some(ActionPanel { filter: panel.filter.clone(), actions, sections: panel.sections(), selected, recording })
    }

    pub(crate) fn start_recording(&mut self, result: RootResult, action: &str) {
        let selected = result.actions.iter().position(|a| a.id == action).unwrap_or(0);
        let recording = Some(Recording::default());
        self.action_panel = Some(OpenActionPanel { result, filter: String::new(), selected, recording });
    }

    pub(crate) fn panel_records(&self) -> bool {
        self.action_panel.as_ref().is_some_and(|p| p.recording.is_some())
    }

    pub(crate) fn record_in_panel(&mut self, value: FieldValue) -> Vec<Effect> {
        let FieldValue::Text(entered) = value else { return vec![] };
        let Some(panel) = self.action_panel.as_mut() else { return vec![] };
        let command = panel.result.row.id.clone();
        let Some(recording) = panel.recording.as_mut().filter(|r| r.waits_for.is_none()) else { return vec![] };
        if entered.is_empty() {
            if self.hotkey_of(&command).is_none() {
                return vec![];
            }
            let Some(panel) = self.action_panel.take() else { return vec![] };
            return self.remove_command_hotkey(&panel.result);
        }
        let checked = checked_hotkey(&self.settings_snapshot.lock().unwrap(), Some(&command), &entered);
        match checked {
            Ok(hotkey) => {
                *recording = Recording { waits_for: Some(hotkey.clone()), error: None };
                let effects = self.change_setting(SettingChange::CommandHotkey { command, hotkey: Some(hotkey) });
                if effects.is_empty() {
                    self.action_panel = None;
                }
                effects
            }
            Err(problem) => {
                recording.error = Some(problem);
                vec![]
            }
        }
    }

    pub(crate) fn recorded_hotkey_set(&mut self, hotkey: &str) {
        let waited =
            |p: &mut OpenActionPanel| p.recording.as_ref().is_some_and(|r| r.waits_for.as_deref() == Some(hotkey));
        if let Some(panel) = self.action_panel.take_if(waited) {
            self.toast = Some(Toast::done("Hotkey set", &panel.result.row.title));
        }
    }

    pub(crate) fn recorded_hotkey_refused(&mut self, hotkey: &str) -> bool {
        let recording = self.action_panel.as_mut().and_then(|p| p.recording.as_mut());
        let Some(recording) = recording.filter(|r| r.waits_for.as_deref() == Some(hotkey)) else { return false };
        *recording = Recording { waits_for: None, error: Some(format!("Another app uses {hotkey}")) };
        true
    }

    pub(crate) fn answer_confirmation(&mut self, input: &Input) -> Option<Vec<Effect>> {
        self.confirming.as_ref()?;
        if *input == Input::Shortcut(root_search_shortcut()) {
            return self.answer_confirmation(&Input::Key(Key::Escape));
        }
        match input {
            Input::Key(Key::Enter) | Input::Clicked(Target::Confirm) => Some(match self.confirming.take()? {
                Confirming::Action { result, index, by_hotkey, .. } => self.run_confirmed(*result, index, by_hotkey),
                Confirming::Discard { to_root_search: true } => self.back_to_root_search(),
                Confirming::Discard { to_root_search: false } => self.go_back(),
            }),
            Input::Key(Key::Escape) | Input::Clicked(Target::Cancel | Target::Elsewhere) => {
                let by_hotkey = matches!(self.confirming.take(), Some(Confirming::Action { by_hotkey: true, .. }));
                Some(if by_hotkey { self.hide(true) } else { vec![] })
            }
            input if input.is_key() || input.is_click() => Some(vec![]),
            Input::QueryChanged(_) => {
                self.confirming = None;
                None
            }
            _ => None,
        }
    }

    pub(crate) fn asking_alone(&self) -> bool {
        matches!(self.confirming, Some(Confirming::Action { alone: true, .. }))
    }

    pub(crate) fn confirmation_screen(&self) -> Option<Confirmation> {
        match self.confirming.as_ref()? {
            Confirming::Action { result, index, .. } => result.actions.get(*index)?.confirm.clone(),
            Confirming::Discard { .. } => Some(Confirmation {
                title: "Discard what you entered?".into(),
                message: None,
                confirm_title: "Discard".into(),
            }),
        }
    }

    pub(crate) fn confirmation_style(&self) -> ActionStyle {
        match &self.confirming {
            Some(Confirming::Action { result, index, .. }) => {
                result.actions.get(*index).map(|a| a.style).unwrap_or_default()
            }
            Some(Confirming::Discard { .. }) => ActionStyle::Destructive,
            None => ActionStyle::Normal,
        }
    }

    pub(crate) fn run_action(&mut self, result: RootResult, index: usize) -> Vec<Effect> {
        self.start_action(result, index, false)
    }

    fn start_action(&mut self, mut result: RootResult, index: usize, by_hotkey: bool) -> Vec<Effect> {
        let Some(action) = result.actions.get(index) else { return vec![] };
        self.action_panel = None;
        self.close_dropdown();
        if self.is_asking() && matches!(result.source, Source::ViewResult { .. }) && !is_launchers_own(action) {
            return self.save_asked();
        }
        if !is_launchers_own(action)
            && let Some(effects) = self.ask_for_missing_argument(&mut result)
        {
            return effects;
        }
        if let Some(effects) = self.ask_before_running(&result, index) {
            return effects;
        }
        if result.actions[index].confirm.is_some() {
            self.confirming = Some(Confirming::Action { result: Box::new(result), index, by_hotkey, alone: false });
            return vec![];
        }
        self.run_confirmed(result, index, by_hotkey)
    }

    pub(crate) fn run_by_hotkey(&mut self, result: RootResult, index: usize) -> Vec<Effect> {
        let effects = self.start_action(result, index, true);
        let hidden = !self.visible;
        if let Some(Confirming::Action { alone, .. }) = self.confirming.as_mut() {
            *alone = hidden;
        }
        effects
    }

    fn run_confirmed(&mut self, result: RootResult, index: usize, by_hotkey: bool) -> Vec<Effect> {
        let Some(action) = result.actions.get(index) else { return vec![] };
        if is_launchers_own(action) {
            let action = action.id.clone();
            return self.run_launchers_action(&result, &action);
        }
        if let Some(effects) = self.read_before_running(&result, index, by_hotkey) {
            return effects;
        }
        self.run_with_selected_text(result, index, by_hotkey, None)
    }

    pub(crate) fn run_with_selected_text(
        &mut self,
        result: RootResult,
        index: usize,
        by_hotkey: bool,
        selected_text: Option<Arc<str>>,
    ) -> Vec<Effect> {
        let Some(action) = result.actions.get(index) else { return vec![] };
        let typed = self.query.trim();
        let searched = (!by_hotkey && !self.in_command_view() && !typed.is_empty()).then(|| typed.to_string());
        if let Source::Command { plugin, command_id } = &result.source
            && let Some(command) = self.view_command(*plugin, command_id)
        {
            self.remember(&result);
            self.keep_search(searched);
            let mut effects = self.open_view_with_selected_text(*plugin, command, selected_text, self.query.clone());
            effects.push(Effect::SaveFrecency(self.frecency.clone()));
            return effects;
        }
        if let Source::Fallback { plugin, command_id } = &result.source
            && let Some(command) = self.view_command(*plugin, command_id)
        {
            let typed = typed.to_string();
            let kept = self.keep_search(searched);
            let mut effects = self.open_view(*plugin, command, None, typed, self.query.clone(), None);
            effects.extend(kept.then(|| Effect::SaveFrecency(self.frecency.clone())));
            return effects;
        }
        if matches!(result.source, Source::ViewResult { .. }) && self.form_refuses() {
            return vec![];
        }
        let id = RunId(self.next_run);
        self.next_run = self.next_run.wrapping_add(1);
        let (plugin, answer) = match &result.source {
            Source::Command { plugin, command_id } | Source::Fallback { plugin, command_id } => {
                let (command_id, arguments) = (command_id.clone(), result.arguments.clone());
                let run = CommandRun { id, command_id, query: self.query.clone(), arguments, selected_text };
                (*plugin, self.plugins[*plugin].run_command(&run))
            }
            Source::PluginResult { plugin, result_id } | Source::ViewResult { plugin, result_id } => {
                let in_view = matches!(result.source, Source::ViewResult { .. });
                let form = self.form_values().filter(|_| in_view);
                let (result_id, action_id) = (result_id.clone(), action.id.clone());
                let run = ActionRun { id, result_id, action_id, in_view, form, at: self.now };
                (*plugin, self.plugins[*plugin].run_action(&run))
            }
        };
        match answer {
            Answer::Now(requests) => self.carry_out(result, requests, searched),
            Answer::Later => {
                self.abandon_run();
                if index == PRIMARY && matches!(result.source, Source::ViewResult { .. }) {
                    self.submitting_form(true);
                }
                self.running = Some(Running { id, plugin, result, searched });
                vec![Effect::StartTimer { timer: Timer::Busy(id), after: BUSY_AFTER }]
            }
        }
    }

    pub(crate) fn answered(&mut self, plugin_id: &str, run: RunId, requests: Vec<Request>) -> Vec<Effect> {
        let plugin = self.plugin_index(plugin_id);
        let in_foreground = self.running.take_if(|r| r.id == run && Some(r.plugin) == plugin);
        if in_foreground.is_some() {
            self.busy = false;
            self.submitting_form(false);
        }
        if !self.settings.enabled(plugin_id) {
            self.take_from_background(plugin, run);
            return vec![];
        }
        match in_foreground {
            Some(running) => self.carry_out(running.result, requests, running.searched),
            None => match self.take_from_background(plugin, run) {
                Some(finished) => {
                    let sets_query = requests.iter().any(|r| matches!(r, Request::SetQuery { .. }));
                    let kept = self.keep_search(finished.searched.filter(|_| !sets_query));
                    let mut effects = self.carry_out_in_background(&finished.result.row.title, requests);
                    effects.extend(kept.then(|| Effect::SaveFrecency(self.frecency.clone())));
                    effects
                }
                None => vec![],
            },
        }
    }

    fn take_from_background(&mut self, plugin: Option<usize>, run: RunId) -> Option<Running> {
        let at = self.finishing_in_background.iter().position(|r| r.id == run && Some(r.plugin) == plugin)?;
        Some(self.finishing_in_background.remove(at))
    }

    pub(crate) fn carry_out_in_background(&mut self, title: &str, requests: Vec<Request>) -> Vec<Effect> {
        let mut effects = vec![];
        let mut hud = None;
        for request in requests {
            if let Some(target) = opened_by(&request) {
                self.remember_opened(target, title);
            }
            match request {
                Request::CopyToClipboard { text } => {
                    hud.get_or_insert(COPIED.to_string());
                    effects.push(Effect::CopyToClipboard { text });
                }
                Request::Hud { message } => hud = Some(message),
                Request::Open { target } => effects.push(Effect::Open { target }),
                Request::ShowInExplorer { path } => effects.push(Effect::ShowInExplorer { path }),
                Request::System { action } => effects.push(Effect::System { action }),
                Request::SetVolume { level } => effects.push(Effect::SetVolume { level }),
                _ => {}
            }
        }
        effects.extend(hud.as_deref().map(Effect::hud));
        effects
    }

    pub(crate) fn run_failed(&mut self, plugin_id: &str, run: RunId, failure: &PluginFailure) {
        let plugin = self.plugin_index(plugin_id);
        if self.running.take_if(|r| r.id == run && Some(r.plugin) == plugin).is_some() {
            self.busy = false;
            self.submitting_form(false);
            self.toast = plugin.map(|p| Toast::failure(&self.plugins[p].manifest().name, failure));
        } else if self.take_from_background(plugin, run).is_none() {
            return;
        }
        if let Some(plugin) = plugin.filter(|_| failure.stopped()) {
            self.reopen_view_of(plugin);
        }
    }

    pub(crate) fn busy_timer_fired(&mut self, run: RunId) {
        if self.running.as_ref().is_some_and(|r| r.id == run) {
            self.busy = true;
        }
    }

    fn hide_once(&mut self, give_focus_back: bool) -> Vec<Effect> {
        if self.visible { self.hide(give_focus_back) } else { vec![] }
    }

    pub(crate) fn abandon_run(&mut self) {
        let is_action =
            |r: &Running| matches!(r.result.source, Source::PluginResult { .. } | Source::ViewResult { .. });
        self.finishing_in_background.extend(self.running.take().filter(is_action));
        self.reading = None;
        self.busy = false;
    }

    fn remember_opened(&mut self, target: &str, title: &str) {
        self.opened.retain(|o| o.target != target);
        self.opened.push(Opened { target: target.into(), title: title.into() });
        if self.opened.len() > MOST_REMEMBERED_OPENS {
            self.opened.remove(0);
        }
    }

    pub(crate) fn open_failed(&mut self, target: &str) -> Vec<Effect> {
        let name = self.opened.iter().rev().find(|o| o.target == target).map_or(target, |o| o.title.as_str());
        vec![Effect::Notify {
            title: format!("Couldn't open {name}"),
            message: "It may have been moved, renamed or deleted.".into(),
        }]
    }

    fn keep_search(&mut self, searched: Option<String>) -> bool {
        let Some(text) = searched else { return false };
        self.frecency.keep_search(text);
        self.earlier_search = None;
        true
    }

    pub(crate) fn carry_out(
        &mut self,
        result: RootResult,
        requests: Vec<Request>,
        searched: Option<String>,
    ) -> Vec<Effect> {
        let from_query = result.ranking == Ranking::FromQuery || matches!(result.source, Source::Fallback { .. });
        let sets_query = requests.iter().any(|r| matches!(r, Request::SetQuery { .. }));
        let in_view = matches!(result.source, Source::ViewResult { .. });
        let remembered = !from_query && !sets_query && !in_view && !requests.contains(&Request::QuitLauncher);
        if remembered {
            self.remember(&result);
        }
        let kept = self.keep_search(searched.filter(|_| !sets_query));
        let hides = requests.iter().any(hides_launcher);
        let changes_view = requests.iter().any(|r| matches!(r, Request::PushView { .. } | Request::PopView));
        let requests_refresh = requests.contains(&Request::Refresh);
        let keeps_form = !in_view && self.has_unsaved_form();
        if hides && !keeps_form {
            self.leave_command_views();
        }
        let copies =
            requests.iter().any(|r| matches!(r, Request::CopyToClipboard { .. } | Request::CopyContent { .. }));
        let mut hud = copies.then(|| COPIED.to_string());
        let mut effects = if (in_view && !hides) || keeps_form { vec![] } else { self.set_query(String::new()) };
        for request in requests {
            if let Some(target) = opened_by(&request) {
                self.remember_opened(target, &result.row.title);
            }
            match request {
                Request::QuitLauncher => effects.push(Effect::Quit),
                Request::LaunchApp { id } => {
                    effects.push(Effect::LaunchApp { id });
                    effects.extend(self.hide(false));
                }
                Request::LaunchAppAsAdministrator { id } => {
                    effects.push(Effect::LaunchAppAsAdministrator { id });
                    effects.extend(self.hide(false));
                }
                Request::ShowInExplorer { path } => {
                    effects.push(Effect::ShowInExplorer { path });
                    effects.extend(self.hide(false));
                }
                Request::CopyToClipboard { text } => {
                    effects.push(Effect::CopyToClipboard { text });
                    effects.extend(self.hide(true));
                }
                Request::Open { target } => {
                    effects.push(Effect::Open { target });
                    effects.extend(self.hide(false));
                }
                Request::OpenWith { path } => {
                    effects.push(Effect::OpenWith { path });
                    effects.extend(self.hide(false));
                }
                Request::SetQuery { text } => effects.extend(self.set_query(text)),
                Request::Paste { text } => {
                    effects.extend(self.hide(true));
                    effects.push(Effect::Paste { text });
                }
                Request::PasteContent { content: ClipboardContent::Text { text } } => {
                    effects.extend(self.hide(true));
                    effects.push(Effect::Paste { text });
                }
                Request::PasteContent { content } => {
                    effects.extend(self.hide(true));
                    effects.push(Effect::PasteContent { content });
                }
                Request::CopyContent { content: ClipboardContent::Text { text } } => {
                    effects.push(Effect::CopyToClipboard { text });
                    effects.extend(self.hide(true));
                }
                Request::CopyContent { content } => {
                    effects.push(Effect::CopyContent { content });
                    effects.extend(self.hide(true));
                }
                Request::System { action } => {
                    effects.extend(self.hide(true));
                    effects.push(Effect::System { action });
                }
                Request::SetVolume { level } => {
                    effects.extend(self.hide_once(true));
                    effects.push(Effect::SetVolume { level });
                }
                Request::PushView { id } => effects.extend(self.push_view_of(result.source.plugin(), id)),
                Request::PopView => effects.extend(self.pop_view_of(result.source.plugin())),
                Request::ChangeSetting(change) => effects.extend(self.change_setting(change)),
                Request::OpenFolder { folder } => {
                    effects.push(Effect::OpenFolder { folder });
                    effects.extend(self.hide(false));
                }
                Request::OpenSettingsFile => {
                    effects.push(Effect::OpenSettingsFile);
                    effects.extend(self.hide(false));
                }
                Request::OpenSettings => {
                    let category = self.settings_category_of(result.source.plugin());
                    effects.extend(self.open_settings_at(category));
                }
                Request::CheckForUpdates => {
                    if !self.in_settings() {
                        effects.extend(self.open_settings_at(Some(updates::ABOUT.into())));
                    }
                    if !matches!(self.updates.state, updates::UpdateState::Available(_)) {
                        effects.extend(self.check_for_updates());
                    }
                }
                Request::InstallUpdate => effects.extend(self.install_update()),
                Request::SetUp => effects.extend(self.set_up()),
                Request::Hud { message } => {
                    effects.extend(self.hide_once(true));
                    hud = Some(message);
                }
                Request::Window { window, change } => {
                    effects.extend(self.hide_once(change != WindowChange::Focus));
                    effects.push(Effect::Window { window, change });
                }
                Request::EndProcess { process } => {
                    effects.extend(self.hide_once(true));
                    effects.push(Effect::EndProcess { process });
                }
                Request::SetDarkMode { dark } => {
                    effects.extend(self.hide_once(true));
                    effects.push(Effect::SetDarkMode { dark });
                }
                Request::PickColor => {
                    effects.extend(self.hide_once(true));
                    effects.extend(self.pick_color(result.source.plugin()));
                }
                request @ (Request::Alarm { .. } | Request::Remind { .. }) => {
                    effects.extend(self.timed(result.source.plugin(), request));
                }
                Request::Refresh => {}
            }
        }
        effects.extend(hud.as_deref().map(Effect::hud));
        let refreshes = requests_refresh || result.source.plugin() == self.settings_plugin;
        if in_view && !hides && !changes_view && refreshes {
            self.show_view_again();
        }
        if remembered || kept {
            effects.push(Effect::SaveFrecency(self.frecency.clone()));
        }
        effects
    }
}

const COPIED: &str = "Copied to Clipboard";

fn hides_launcher(request: &Request) -> bool {
    !matches!(
        request,
        Request::SetQuery { .. }
            | Request::QuitLauncher
            | Request::OpenSettings
            | Request::CheckForUpdates
            | Request::InstallUpdate
            | Request::SetUp
            | Request::PushView { .. }
            | Request::PopView
            | Request::ChangeSetting(_)
            | Request::Alarm { .. }
            | Request::Remind { .. }
            | Request::Refresh
    )
}

const MOST_REMEMBERED_OPENS: usize = 16;

fn opened_by(request: &Request) -> Option<&str> {
    match request {
        Request::Open { target } => Some(target),
        Request::OpenWith { path } | Request::ShowInExplorer { path } => Some(path),
        Request::LaunchApp { id } | Request::LaunchAppAsAdministrator { id } => Some(id),
        _ => None,
    }
}
