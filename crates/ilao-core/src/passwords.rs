use std::{collections::BTreeMap, fmt};

use crate::{
    Effect, Launcher,
    protocol::{Manifest, SettingKind, SettingValue, SettingValues},
};

#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

impl Password {
    pub fn new(password: impl Into<String>) -> Self {
        Self(password.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Password(…)")
    }
}

/// Each password setting the user has set, by the Plugin's id and then the setting's.
pub type Passwords = BTreeMap<String, BTreeMap<String, Password>>;

pub(crate) fn setting_key(plugin: &str, setting: &str) -> String {
    format!("{plugin}/{setting}")
}

impl Launcher {
    pub(crate) fn add_passwords(&self, manifest: &Manifest, values: &mut SettingValues) {
        let Some(passwords) = self.passwords.get(&manifest.id) else { return };
        for spec in manifest.settings.iter().filter(|s| s.kind.is_password()) {
            if let Some(password) = passwords.get(&spec.id) {
                values.insert(spec.id.clone(), SettingValue::text(password.reveal()));
            }
        }
    }

    pub(crate) fn passwords_set(&self) -> Vec<String> {
        let of_plugin = |(plugin, passwords): (&String, &BTreeMap<String, Password>)| -> Vec<String> {
            passwords.keys().map(|setting| setting_key(plugin, setting)).collect()
        };
        self.passwords.iter().flat_map(of_plugin).collect()
    }

    pub(crate) fn set_password(&mut self, plugin: String, setting: String, password: Option<Password>) -> Vec<Effect> {
        let passwords = self.passwords.entry(plugin.clone()).or_default();
        match &password {
            Some(password) => passwords.insert(setting.clone(), password.clone()),
            None => passwords.remove(&setting),
        };
        let mut effects = self.send_plugin_settings();
        self.settings_changed();
        effects.push(Effect::SavePassword { plugin, setting, password });
        effects
    }
}

impl SettingKind {
    pub fn is_password(&self) -> bool {
        matches!(self, SettingKind::Password { .. })
    }
}
