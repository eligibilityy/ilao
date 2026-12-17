mod matching;
mod scope;

pub use matching::{Fit, Words, best_first};
pub use scope::{FileScope, is_inside};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFile {
    pub path: String,
    pub changed: u32,
}

impl FoundFile {
    pub fn name(&self) -> &str {
        name_of(&self.path)
    }
}

pub fn name_of(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or_default()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub files: Vec<FoundFile>,
    pub still_reading: bool,
}

pub trait FileIndex: Send {
    fn search(&mut self, words: &Words, limit: usize) -> Found;
    fn recently_changed(&mut self, limit: usize) -> Found;
    fn look_up(&mut self, paths: &[String]) -> Vec<FoundFile>;
    fn cover(&mut self, scope: Option<FileScope>);
}
