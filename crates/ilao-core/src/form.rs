use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    protocol::{FieldKind, FieldSpec, FieldValue},
    settings::normalize_hotkey,
};

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    pub fields: Vec<Field>,
    pub focused: usize,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub kind: FieldKind,
    pub placeholder: Option<String>,
    pub value: FieldValue,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct FormState {
    fields: Vec<FieldSpec>,
    edited: BTreeMap<String, FieldValue>,
    refused: BTreeMap<String, String>,
    focused: usize,
    being_submitted: bool,
}

impl FormState {
    pub(crate) fn drawn(&mut self, fields: Vec<FieldSpec>) {
        self.edited.retain(|id, _| fields.iter().any(|f| f.id == *id));
        self.refused.retain(|id, _| fields.iter().any(|f| f.id == *id && f.kind == FieldKind::Hotkey));
        self.focused = self.focused.min(fields.len().saturating_sub(1));
        self.fields = fields;
    }

    pub(crate) fn change(&mut self, id: &str, value: FieldValue) {
        let Some(field) = self.fields.iter().find(|f| f.id == id) else { return };
        let value = match (&field.kind, value) {
            (FieldKind::Hotkey, FieldValue::Text(text)) if !text.is_empty() => match normalize_hotkey(&text) {
                Ok(hotkey) => FieldValue::Text(hotkey),
                Err(why) => {
                    self.refused.insert(id.into(), why);
                    return;
                }
            },
            (_, value) => value,
        };
        self.refused.remove(id);
        self.being_submitted = false;
        self.edited.insert(id.into(), value);
    }

    pub(crate) fn refuse(&mut self, problems: BTreeMap<String, String>) {
        if let Some(first) = self.fields.iter().position(|f| problems.contains_key(&f.id)) {
            self.focused = first;
        }
        self.refused = problems;
    }

    pub(crate) fn has_password(&self) -> bool {
        self.fields.iter().any(|f| f.kind == FieldKind::Password)
    }

    pub(crate) fn has_unsaved(&self) -> bool {
        !self.being_submitted && self.fields.iter().any(|f| self.value(f) != initial(f))
    }

    pub(crate) fn submitting(&mut self, being_submitted: bool) {
        self.being_submitted = being_submitted;
    }

    pub(crate) fn forget_passwords(&mut self) {
        for field in self.fields.iter().filter(|f| f.kind == FieldKind::Password) {
            self.edited.remove(&field.id);
        }
    }

    pub(crate) fn focus(&mut self, index: usize) {
        if index < self.fields.len() {
            self.focused = index;
        }
    }

    pub(crate) fn focus_next(&mut self) {
        self.focus(self.focused + 1);
    }

    pub(crate) fn focus_previous(&mut self) {
        self.focused = self.focused.saturating_sub(1);
    }

    pub(crate) fn field(&self, index: usize) -> Option<&FieldSpec> {
        self.fields.get(index)
    }

    pub(crate) fn recording(&self) -> Option<&FieldSpec> {
        self.field(self.focused).filter(|f| f.kind == FieldKind::Hotkey)
    }

    pub(crate) fn refuses(&self) -> bool {
        !self.refused.is_empty()
    }

    pub(crate) fn values(&self) -> BTreeMap<String, FieldValue> {
        self.fields.iter().map(|f| (f.id.clone(), self.value(f))).collect()
    }

    fn value(&self, field: &FieldSpec) -> FieldValue {
        self.edited.get(&field.id).cloned().unwrap_or_else(|| initial(field))
    }

    pub(crate) fn screen(&self) -> Form {
        let fields = self
            .fields
            .iter()
            .map(|f| Field {
                id: f.id.clone(),
                title: f.title.clone(),
                description: f.description.clone(),
                kind: f.kind.clone(),
                placeholder: f.placeholder.clone(),
                value: if f.kind == FieldKind::Password { empty(&f.kind) } else { self.value(f) },
                error: self.refused.get(&f.id).or(f.error.as_ref()).cloned(),
            })
            .collect();
        Form { fields, focused: self.focused }
    }
}

fn initial(field: &FieldSpec) -> FieldValue {
    field.value.clone().unwrap_or_else(|| empty(&field.kind))
}

fn empty(kind: &FieldKind) -> FieldValue {
    match kind {
        FieldKind::Text | FieldKind::Password | FieldKind::TextArea | FieldKind::Date | FieldKind::Hotkey => {
            FieldValue::Text(String::new())
        }
        FieldKind::Dropdown { options } => {
            FieldValue::Text(options.first().map(|o| o.value.clone()).unwrap_or_default())
        }
        FieldKind::Checkbox { .. } => FieldValue::Checked(false),
        FieldKind::FilePicker { .. } => FieldValue::Files(vec![]),
    }
}
