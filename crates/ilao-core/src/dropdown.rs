use crate::{
    Dropdown, DropdownList, DropdownRow, Effect, Key, Launcher, Shortcut,
    protocol::{DropdownItemSpec, DropdownSpec},
    ranking,
    views::headings,
};

pub(crate) struct ViewDropdown {
    spec: DropdownSpec,
    open: Option<OpenList>,
}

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

    fn open(&mut self) {
        let selected = self.spec.items.iter().position(|item| item.value == self.spec.value).unwrap_or(0);
        self.open = Some(OpenList { filter: String::new(), selected });
    }

    fn screen(&self) -> Dropdown {
        let chosen = self.spec.items.iter().find(|item| item.value == self.spec.value);
        let list = self.open.as_ref().map(|open| {
            let shown = self.shown();
            let row = |item: &&DropdownItemSpec| DropdownRow {
                value: item.value.clone(),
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
        self.views.last_mut()?.dropdown.as_mut()
    }

    pub(crate) fn dropdown_open(&self) -> bool {
        self.views.last().and_then(|v| v.dropdown.as_ref()).is_some_and(|d| d.open.is_some())
    }

    pub(crate) fn dropdown_screen(&self) -> Option<Dropdown> {
        self.views.last()?.dropdown.as_ref().map(ViewDropdown::screen)
    }

    pub(crate) fn close_dropdown(&mut self) {
        if let Some(dropdown) = self.dropdown() {
            dropdown.open = None;
        }
    }

    pub(crate) fn toggle_dropdown(&mut self) {
        if self.dropdown_open() {
            return self.close_dropdown();
        }
        self.action_panel = None;
        if let Some(dropdown) = self.dropdown() {
            dropdown.open();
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
            Key::Tab | Key::Left | Key::Right | Key::Space => {}
            Key::Enter => {
                let selected = open.selected;
                self.choose_option(selected);
            }
        }
        vec![]
    }

    pub(crate) fn filter_options(&mut self, filter: String) {
        if let Some(open) = self.dropdown().and_then(|d| d.open.as_mut()) {
            (open.filter, open.selected) = (filter, 0);
        }
    }

    pub(crate) fn choose_option(&mut self, place: usize) {
        let Some(dropdown) = self.dropdown() else { return };
        let Some(value) = dropdown.shown().get(place).map(|item| item.value.clone()) else { return };
        dropdown.open = None;
        if value != dropdown.spec.value {
            let plugin = self.views.last().expect("an open View").plugin;
            self.plugins[plugin].dropdown_changed(&value);
        }
    }
}
