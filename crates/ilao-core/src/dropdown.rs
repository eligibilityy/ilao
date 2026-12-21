use crate::{
    Dropdown, DropdownList, DropdownRow, Effect, Key, Launcher, Shortcut,
    protocol::{DropdownItemSpec, DropdownSpec},
    ranking,
    views::headings,
};

#[derive(Debug, Clone)]
pub(crate) struct ViewDropdown {
    spec: DropdownSpec,
    open: Option<OpenList>,
}

#[derive(Debug, Clone)]
struct OpenList {
    filter: String,
    selected: usize,
}

pub(crate) fn dropdown_shortcut() -> Shortcut {
    Shortcut::ctrl("P")
}

impl ViewDropdown {
    pub(crate) fn redrawn(before: Option<Self>, spec: Option<DropdownSpec>) -> Option<Self> {
        let Some(mut dropdown) = before else { return spec.map(|spec| Self { spec, open: None }) };
        let selected = dropdown.selected_value().map(String::from);
        dropdown.spec = spec?;
        let shown = dropdown.shown();
        let again = shown.iter().position(|item| Some(&item.value) == selected.as_ref());
        let last = shown.len().saturating_sub(1);
        if let Some(open) = &mut dropdown.open {
            open.selected = again.unwrap_or(open.selected.min(last));
        }
        Some(dropdown)
    }

    pub(crate) fn value(&self) -> &str {
        &self.spec.value
    }

    fn shown(&self) -> Vec<&DropdownItemSpec> {
        let filter = self.open.as_ref().map_or("", |open| &open.filter);
        let titles = self.spec.items.iter().map(|item| (item.title.as_str(), &[][..]));
        ranking::matching(filter, titles).into_iter().map(|at| &self.spec.items[at]).collect()
    }

    fn selected_value(&self) -> Option<&str> {
        let open = self.open.as_ref()?;
        self.shown().get(open.selected).map(|item| item.value.as_str())
    }

    pub(crate) fn opened(spec: DropdownSpec) -> Self {
        let mut dropdown = Self { spec, open: None };
        dropdown.open();
        dropdown
    }

    fn open(&mut self) {
        let selected = self.spec.items.iter().position(|item| item.value == self.spec.value).unwrap_or(0);
        self.open = Some(OpenList { filter: String::new(), selected });
    }

    pub(crate) fn screen(&self) -> Dropdown {
        let chosen = self.spec.items.iter().find(|item| item.value == self.spec.value);
        let list = self.open.as_ref().map(|open| {
            let shown = self.shown();
            let row = |item: &&DropdownItemSpec| DropdownRow {
                title: item.title.clone(),
                chosen: item.value == self.spec.value,
            };
            DropdownList {
                filter: open.filter.clone(),
                options: shown.iter().map(row).collect(),
                sections: headings(shown.iter().map(|item| item.section.as_deref().unwrap_or_default())),
                selected: (!shown.is_empty()).then_some(open.selected),
            }
        });
        Dropdown {
            title: chosen.map(|item| item.title.clone()).unwrap_or_default(),
            shortcut: dropdown_shortcut(),
            list,
        }
    }
}

impl Launcher {
    fn dropdown(&mut self) -> Option<&mut ViewDropdown> {
        if self.shown_form().is_some() {
            return self.shown_form_mut()?.dropdown_mut();
        }
        if self.views.is_empty() {
            return self.argument_dropdown_mut();
        }
        self.views.last_mut()?.dropdown.as_mut()
    }

    pub(crate) fn dropdown_open(&self) -> bool {
        let dropdown = match self.shown_form() {
            Some(form) => form.dropdown(),
            None => self.views.last().map_or_else(|| self.argument_dropdown(), |view| view.dropdown.as_ref()),
        };
        dropdown.is_some_and(|d| d.open.is_some())
    }

    pub(crate) fn dropdown_screen(&self) -> Option<Dropdown> {
        self.views.last()?.dropdown.as_ref().map(ViewDropdown::screen)
    }

    pub(crate) fn close_dropdown(&mut self) {
        if self.stop_choosing_argument() || self.stop_choosing_setting() {
            return;
        }
        if let Some(form) = self.open_form() {
            return form.close_options();
        }
        if let Some(dropdown) = self.dropdown() {
            dropdown.open = None;
        }
    }

    pub(crate) fn toggle_dropdown(&mut self) {
        if self.dropdown_open() {
            return self.close_dropdown();
        }
        if let Some(form) = self.open_form() {
            if form.open_options() {
                self.action_panel = None;
            }
            return;
        }
        if let Some(dropdown) = self.dropdown() {
            dropdown.open();
            self.action_panel = None;
        }
    }

    pub(crate) fn dropdown_key(&mut self, key: Key) -> Vec<Effect> {
        let Some(dropdown) = self.dropdown() else { return vec![] };
        let last = dropdown.shown().len().saturating_sub(1);
        let Some(open) = dropdown.open.as_mut() else { return vec![] };
        match key {
            Key::Up => open.selected = open.selected.saturating_sub(1),
            Key::Down => open.selected = (open.selected + 1).min(last),
            Key::Escape => self.close_dropdown(),
            Key::Tab | Key::Left | Key::Right | Key::Space | Key::Backspace => {}
            Key::Enter => {
                let selected = open.selected;
                return self.choose_option(selected);
            }
        }
        vec![]
    }

    pub(crate) fn page_dropdown(&mut self, paged: impl Fn(usize, usize) -> usize) -> bool {
        if !self.dropdown_open() {
            return false;
        }
        if let Some(dropdown) = self.dropdown() {
            let count = dropdown.shown().len();
            if let Some(open) = dropdown.open.as_mut() {
                open.selected = paged(open.selected, count);
            }
        }
        true
    }

    pub(crate) fn filter_options(&mut self, filter: String) {
        if let Some(open) = self.dropdown().and_then(|d| d.open.as_mut()) {
            (open.filter, open.selected) = (filter, 0);
        }
    }

    pub(crate) fn choose_option(&mut self, place: usize) -> Vec<Effect> {
        let Some(dropdown) = self.dropdown() else { return vec![] };
        let Some(value) = dropdown.shown().get(place).map(|item| item.value.clone()) else { return vec![] };
        dropdown.open = None;
        if self.choose_argument(&value) {
            return vec![];
        }
        if self.in_settings() {
            return self.choose_setting(value);
        }
        if let Some(form) = self.open_form() {
            form.choose(value);
            return vec![];
        }
        let plugin = self.views.last().expect("an open View").plugin;
        self.plugins[plugin].dropdown_changed(&value);
        if plugin == self.settings_plugin {
            self.show_view_again();
        }
        vec![]
    }
}
