use std::cmp::Reverse;

use super::FoundFile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    phrase: String,
    words: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    WholeName,
    StartOfName,
    StartsOfWords,
    Anywhere,
}

impl Words {
    pub fn typed(text: &str) -> Option<Self> {
        let words: Vec<String> = text
            .to_lowercase()
            .split(|c: char| c.is_whitespace() || matches!(c, '*' | '"'))
            .filter(|word| !word.is_empty())
            .map(String::from)
            .collect();
        (!words.is_empty()).then(|| Self { phrase: words.join(" "), words })
    }

    pub fn phrase(&self) -> &str {
        &self.phrase
    }

    pub fn each(&self) -> &[String] {
        &self.words
    }

    pub fn longest(&self) -> &str {
        self.words.iter().max_by_key(|word| word.len()).map_or("", String::as_str)
    }

    pub fn fit(&self, lowercase_name: &str) -> Option<Fit> {
        let name = lowercase_name;
        if !self.words.iter().all(|word| places_of(name, word).next().is_some()) {
            return None;
        }
        let without_extension = name.rsplit_once('.').map_or(name, |(before, _)| before);
        Some(if name == self.phrase || without_extension == self.phrase {
            Fit::WholeName
        } else if name.starts_with(&self.phrase) {
            Fit::StartOfName
        } else if self.words.iter().all(|word| starts_a_word(name, word)) {
            Fit::StartsOfWords
        } else {
            Fit::Anywhere
        })
    }
}

fn starts_a_word(name: &str, word: &str) -> bool {
    let apart = !word.starts_with(char::is_alphanumeric);
    apart || places_of(name, word).any(|at| !name[..at].ends_with(char::is_alphanumeric))
}

fn places_of(name: &str, word: &str) -> impl Iterator<Item = usize> {
    let (name, word) = (name.as_bytes(), word.as_bytes());
    let last = (name.len() + 1).saturating_sub(word.len());
    (0..last).filter(move |&at| name[at] == word[0] && name[at..].starts_with(word))
}

pub fn best_first(files: Vec<FoundFile>, words: &Words, limit: usize) -> Vec<FoundFile> {
    let fits = files.into_iter().filter_map(|file| Some((words.fit(&file.name().to_lowercase())?, file)));
    let mut fits: Vec<(Fit, FoundFile)> = fits.collect();
    fits.sort_by(|(a_fit, a), (b_fit, b)| {
        (a_fit, Reverse(a.changed), &a.path).cmp(&(b_fit, Reverse(b.changed), &b.path))
    });
    fits.dedup_by(|(_, a), (_, b)| a.path == b.path);
    fits.into_iter().map(|(_, file)| file).take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(typed: &str, name: &str) -> Option<Fit> {
        Words::typed(typed).unwrap().fit(&name.to_lowercase())
    }

    #[test]
    fn every_word_must_be_in_the_name_in_any_order() {
        assert!(fit("report 2026", "2026-final-Report.pdf").is_some());
        assert!(fit("report 2025", "2026-final-Report.pdf").is_none());
        assert!(fit("ÉTÉ", "été 2026.jpg").is_some());
    }

    #[test]
    fn the_closer_to_the_whole_name_the_better_it_fits() {
        let names = ["Report.docx", "report-2026.docx", "final report.docx", "unreported.txt"];

        let fits = names.map(|name| fit("report", name).unwrap());

        assert_eq!(fits, [Fit::WholeName, Fit::StartOfName, Fit::StartsOfWords, Fit::Anywhere]);
    }

    #[test]
    fn several_words_fit_best_as_the_whole_name_too() {
        assert_eq!(fit("tax return", "Tax Return.pdf"), Some(Fit::WholeName));
        assert_eq!(fit("return tax", "Tax Return.pdf"), Some(Fit::StartsOfWords));
    }

    #[test]
    fn stars_and_quotes_only_separate_words() {
        assert_eq!(Words::typed("*.pdf"), Words::typed(".pdf"));
        assert_eq!(Words::typed(" \"tax  return\""), Words::typed("tax return"));
        assert_eq!(Words::typed(" * "), None);
    }

    #[test]
    fn newer_files_win_among_equal_fits() {
        let file = |name: &str, changed| FoundFile { path: format!(r"C:\a\{name}"), changed };
        let files = vec![file("report-old.txt", 1), file("my report.txt", 9), file("report-new.txt", 5)];

        let best = best_first(files, &Words::typed("report").unwrap(), 2);

        assert_eq!(best.iter().map(FoundFile::name).collect::<Vec<_>>(), ["report-new.txt", "report-old.txt"]);
    }
}
