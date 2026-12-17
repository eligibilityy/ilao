const SKIPPED: &[&str] = &["appdata", "node_modules", "target", "__pycache__", "$recycle.bin"];
const SKIPPED_AT_TOP: &[&str] =
    &["windows", "program files", "program files (x86)", "programdata", "system volume information"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileScope {
    also: Vec<String>,
    never: Vec<String>,
}

impl FileScope {
    pub fn new(also: &str, never: &str) -> Self {
        Self { also: folders_in(also), never: folders_in(never) }
    }

    pub fn also(&self) -> &[String] {
        &self.also
    }

    pub fn never(&self) -> &[String] {
        &self.never
    }

    pub fn skipped_anywhere() -> &'static [&'static str] {
        SKIPPED
    }

    pub fn skipped_at_top() -> &'static [&'static str] {
        SKIPPED_AT_TOP
    }

    pub fn added_folder_of(&self, path: &str) -> Option<&str> {
        let holding = self.also.iter().filter(|folder| is_inside(path, folder));
        holding.max_by_key(|folder| folder.len()).map(String::as_str)
    }

    pub fn skips(&self, path: &str) -> bool {
        if self.never.iter().any(|folder| is_inside(path, folder)) {
            return true;
        }
        let added = self.added_folder_of(path).map(str::len);
        let parts = path.get(added.unwrap_or(0)..).unwrap_or_default().split('\\').filter(|part| !part.is_empty());
        parts.enumerate().any(|(depth, part)| is_skipped_name(part, added.is_none() && depth == 1))
    }
}

fn is_skipped_name(name: &str, at_top: bool) -> bool {
    let is = |skipped: &&str| skipped.eq_ignore_ascii_case(name);
    name.starts_with('.') || SKIPPED.iter().any(is) || at_top && SKIPPED_AT_TOP.iter().any(is)
}

pub fn is_inside(path: &str, folder: &str) -> bool {
    let mut letters = path.chars();
    let same = folder.chars().all(|c| letters.next().is_some_and(|p| p == c || p.to_lowercase().eq(c.to_lowercase())));
    same && matches!(letters.next(), None | Some('\\'))
}

fn folders_in(typed: &str) -> Vec<String> {
    let folders = typed.split(';').map(|folder| folder.trim().trim_matches('"').trim().replace('/', "\\"));
    let folders = folders.map(|folder| folder.trim_end_matches('\\').to_string());
    folders.filter(|folder| folder.get(1..2) == Some(":") || folder.starts_with(r"\\")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_nobody_searches_for_are_skipped() {
        let scope = FileScope::default();

        for path in [
            r"C:\Users\eli\AppData",
            r"C:\Users\eli\AppData\Local\a.txt",
            r"D:\site\node_modules\x\index.js",
            r"D:\.git\config",
            r"C:\Windows\notepad.exe",
            r"D:\Program Files\x.exe",
        ] {
            assert!(scope.skips(path), "{path}");
        }
        for path in [r"D:\site\build\a.js", r"D:\work\Windows\a.txt", r"C:\Users\eli\my target.txt"] {
            assert!(!scope.skips(path), "{path}");
        }
    }

    #[test]
    fn an_added_folder_is_searched_even_inside_a_skipped_one() {
        let scope = FileScope::new(r#" "c:/users/eli/.notes/" ; D:\Windows"#, "");

        assert!(!scope.skips(r"C:\Users\Eli\.notes"));
        assert!(!scope.skips(r"C:\Users\Eli\.notes\a.md"));
        assert!(scope.skips(r"C:\Users\Eli\.notes\.git\config"));
        assert!(scope.skips(r"C:\Users\Eli\.notes-old\a.md"));
        assert!(!scope.skips(r"D:\Windows\a.txt"));
    }

    #[test]
    fn a_folder_never_searched_stays_out_even_when_it_holds_an_added_one() {
        let scope = FileScope::new(r"D:\Games\Saves", r"D:\Games; not a folder");

        assert!(scope.skips(r"D:\games\Saves\a.sav"));
        assert!(!scope.skips(r"D:\Games 2\a.sav"));
        assert_eq!(scope.never(), [r"D:\Games"]);
    }
}
