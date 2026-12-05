use std::collections::BTreeMap;

use serde::Serialize;

use crate::protocol::{FieldKind, FieldSpec, FieldValue};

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
    pub kind: FieldKind,
    pub placeholder: Option<String>,
    pub value: FieldValue,
    pub error: Option<String>,
}

// What the user typed is kept as the Plugin draws the Form again, such as to show an error.
#[derive(Debug, Clone, Default)]
pub(crate) struct FormState {
    fields: Vec<FieldSpec>,
    edited: BTreeMap<String, FieldValue>,
    focused: usize,
}

impl FormState {
    pub(crate) fn drawn(&mut self, fields: Vec<FieldSpec>) {
        self.edited.retain(|id, _| fields.iter().any(|f| f.id == *id));
        self.focused = self.focused.min(fields.len().saturating_sub(1));
        self.fields = fields;
    }

    pub(crate) fn change(&mut self, id: &str, value: FieldValue) {
        if self.fields.iter().any(|f| f.id == id) {
            self.edited.insert(id.into(), value);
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

    pub(crate) fn values(&self) -> BTreeMap<String, FieldValue> {
        self.fields.iter().map(|f| (f.id.clone(), self.value(f))).collect()
    }

    fn value(&self, field: &FieldSpec) -> FieldValue {
        let given = self.edited.get(&field.id).or(field.value.as_ref()).cloned();
        given.unwrap_or_else(|| empty(&field.kind))
    }

    pub(crate) fn screen(&self) -> Form {
        let fields = self
            .fields
            .iter()
            .map(|f| Field {
                id: f.id.clone(),
                title: f.title.clone(),
                kind: f.kind.clone(),
                placeholder: f.placeholder.clone(),
                value: self.value(f),
                error: f.error.clone(),
            })
            .collect();
        Form { fields, focused: self.focused }
    }
}

// A Dropdown starts on its first option, as a select box does.
fn empty(kind: &FieldKind) -> FieldValue {
    match kind {
        FieldKind::Text | FieldKind::TextArea | FieldKind::Date => FieldValue::Text(String::new()),
        FieldKind::Dropdown { options } => {
            FieldValue::Text(options.first().map(|o| o.value.clone()).unwrap_or_default())
        }
        FieldKind::Checkbox { .. } => FieldValue::Checked(false),
        FieldKind::FilePicker { .. } => FieldValue::Files(vec![]),
    }
}
