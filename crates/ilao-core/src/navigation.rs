use crate::{
    Effect, Key, Launcher, Layout, Shortcut, actions::action_panel_shortcut, dropdown::dropdown_shortcut,
    frecency::normalized,
};

pub(crate) fn kept_by_launcher(shortcut: &Shortcut) -> bool {
    *shortcut == action_panel_shortcut()
        || *shortcut == dropdown_shortcut()
        || *shortcut == root_search_shortcut()
        || is_vertical_arrow_chord(shortcut)
}

pub(crate) fn root_search_shortcut() -> Shortcut {
    Shortcut::shift("Escape")
}

pub(crate) fn is_vertical_arrow_chord(shortcut: &Shortcut) -> bool {
    ["ArrowUp", "ArrowDown"].iter().any(|key| *shortcut == Shortcut::ctrl(key) || *shortcut == Shortcut::alt(key))
}

fn paged(selected: usize, down: bool, rows: usize, count: usize) -> usize {
    if down { selected.saturating_add(rows).min(count.saturating_sub(1)) } else { selected.saturating_sub(rows) }
}

impl Launcher {
    pub(crate) fn at_top_of_root_search(&self) -> bool {
        self.selected == 0 && !self.in_command_view() && self.action_panel.is_none()
    }

    pub(crate) fn search_again(&mut self) -> Vec<Effect> {
        if self.setup.is_some() {
            return vec![];
        }
        let next = self.earlier_search.map_or(0, |at| at + 1);
        let typed = normalized(&self.query);
        let older = self.frecency.searches_newest_first().skip(next).find(|(_, text)| normalized(text) != typed);
        let Some((at, text)) = older.map(|(at, text)| (at, text.clone())) else { return vec![] };
        let effects = self.set_query(text);
        self.earlier_search = Some(at);
        effects
    }

    pub(crate) fn page(&mut self, down: bool, rows: usize) {
        if self.page_action_panel(|selected, count| paged(selected, down, rows, count))
            || self.page_dropdown(|selected, count| paged(selected, down, rows, count))
            || self.in_settings()
            || self.in_form()
            || self.results.is_empty()
        {
            return;
        }
        match self.layout() {
            Layout::Grid { columns } => {
                let rows = rows.min(self.results.len());
                self.page_in_grid(usize::from(columns.max(1)), if down { Key::Down } else { Key::Up }, rows);
            }
            _ => self.selected = paged(self.selected, down, rows, self.results.len()),
        }
    }

    pub(crate) fn jump_section(&mut self, shortcut: &Shortcut) {
        if self.in_settings() || self.in_form() || self.results.is_empty() {
            return;
        }
        let starts: Vec<usize> = self.sections(self.results.len()).iter().map(|s| s.start).collect();
        self.selected = jumped(shortcut, starts, self.selected, self.results.len());
    }
}

pub(crate) fn jumped(shortcut: &Shortcut, starts: Vec<usize>, selected: usize, len: usize) -> usize {
    if *shortcut == Shortcut::ctrl("ArrowDown") {
        let next = starts.into_iter().find(|start| *start > selected);
        next.unwrap_or(len.saturating_sub(1))
    } else if *shortcut == Shortcut::ctrl("ArrowUp") {
        let above = starts.into_iter().rev().find(|start| *start < selected);
        above.unwrap_or(0)
    } else {
        selected
    }
}
