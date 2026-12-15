use std::{collections::BTreeMap, fs, io, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use ilao_core::{Password, Passwords};
use ilao_windows::secrets;

use crate::{busy_file::read_when_free, settings_file};

pub const FILE_NAME: &str = "passwords.json";

type Encrypted = BTreeMap<String, BTreeMap<String, String>>;

pub fn read(path: &Path) -> Passwords {
    let encrypted = read_encrypted(path).unwrap_or_else(|e| {
        log::warn!("could not read {}: {e}", path.display());
        Encrypted::new()
    });
    let mut passwords = Passwords::new();
    for (plugin, settings) in encrypted {
        for (setting, password) in settings {
            match decrypted(&password) {
                Some(password) => {
                    passwords.entry(plugin.clone()).or_default().insert(setting, password);
                }
                None => log::warn!("Windows can't decrypt {plugin}'s {setting}, so it counts as empty"),
            }
        }
    }
    passwords
}

pub fn save(path: &Path, plugin: &str, setting: &str, password: Option<&Password>) -> io::Result<()> {
    let mut encrypted = read_encrypted(path)?;
    let settings = encrypted.entry(plugin.into()).or_default();
    match password {
        Some(password) => {
            settings.insert(setting.into(), STANDARD.encode(secrets::encrypt(password.reveal().as_bytes())?));
        }
        None => {
            settings.remove(setting);
        }
    }
    encrypted.retain(|_, settings| !settings.is_empty());
    settings_file::save(path, &(serde_json::to_string_pretty(&encrypted)? + "\n"))
}

fn read_encrypted(path: &Path) -> io::Result<Encrypted> {
    match read_when_free(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(encrypted) => Ok(encrypted),
            Err(_) => {
                let damaged = path.with_extension("damaged.json");
                log::warn!("{} isn't what ilao wrote, so it was renamed to {}", path.display(), damaged.display());
                fs::rename(path, &damaged)?;
                Ok(Encrypted::new())
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Encrypted::new()),
        Err(e) => Err(e),
    }
}

fn decrypted(encrypted: &str) -> Option<Password> {
    let bytes = secrets::decrypt(&STANDARD.decode(encrypted).ok()?).ok()?;
    String::from_utf8(bytes).ok().map(Password::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("ilao-test-passwords-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder.join(FILE_NAME)
    }

    fn read_back(path: &Path) -> Vec<(String, String, String)> {
        let each = |(plugin, settings): (String, BTreeMap<String, Password>)| {
            settings.into_iter().map(move |(setting, p)| (plugin.clone(), setting, p.reveal().to_string()))
        };
        read(path).into_iter().flat_map(each).collect()
    }

    fn entry(plugin: &str, setting: &str, password: &str) -> (String, String, String) {
        (plugin.into(), setting.into(), password.into())
    }

    #[test]
    fn saved_passwords_read_back_and_arent_in_the_file_as_written() {
        let path = file("saved");
        assert_eq!(read_back(&path), []);

        save(&path, "github", "token", Some(&Password::new("hunter2-é"))).unwrap();
        save(&path, "notes", "key", Some(&Password::new("abc"))).unwrap();
        save(&path, "github", "token", Some(&Password::new("hunter3"))).unwrap();

        assert_eq!(read_back(&path), [entry("github", "token", "hunter3"), entry("notes", "key", "abc")]);
        assert!(!fs::read_to_string(&path).unwrap().contains("hunter"));
    }

    #[test]
    fn a_cleared_password_leaves_the_file() {
        let path = file("cleared");
        save(&path, "github", "token", Some(&Password::new("hunter2"))).unwrap();

        save(&path, "github", "token", None).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "{}\n");
    }

    #[test]
    fn a_password_from_another_pc_counts_as_empty_and_the_others_still_work() {
        let path = file("moved");
        save(&path, "notes", "key", Some(&Password::new("abc"))).unwrap();
        let own = fs::read_to_string(&path).unwrap();
        let moved = own.replacen('{', r#"{ "github": { "token": "AQAAANCMnd8BFdER", "other": "%" },"#, 1);
        fs::write(&path, moved).unwrap();

        assert_eq!(read_back(&path), [entry("notes", "key", "abc")]);
    }

    #[test]
    fn a_damaged_file_counts_as_empty_and_is_kept_aside() {
        let path = file("broken");
        fs::write(&path, "[").unwrap();
        assert_eq!(read_back(&path), []);

        save(&path, "github", "token", Some(&Password::new("abc"))).unwrap();

        assert_eq!(read_back(&path), [entry("github", "token", "abc")]);
        assert_eq!(fs::read_to_string(path.with_extension("damaged.json")).unwrap(), "[");
    }
}
