use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};

use crate::{
    RootResult, Source, Timestamp,
    frecency::{self, Frecency},
    protocol::Ranking,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    RememberedQuery,
    ExactTitle,
    StartOfRememberedQuery,
    Initials,
    WordStart,
    PluginName,
    Fuzzy,
}

pub(crate) fn rank(query: &str, results: Vec<RootResult>, frecency: &Frecency, now: Timestamp) -> Vec<RootResult> {
    let (mut from_query, results): (Vec<_>, Vec<_>) =
        results.into_iter().partition(|r| r.ranking == Ranking::FromQuery);
    let (last, results): (Vec<_>, Vec<_>) = results.into_iter().partition(|r| r.ranking == Ranking::Last);
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    let typed = frecency::normalized(query);
    let squashed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    let mut scored: Vec<(Step, f64, RootResult)> = results
        .into_iter()
        .filter_map(|r| {
            let by_plugin = is_command(&r) && named_after_plugin(&typed, &r.row.subtitle, &r.row.title);
            let score = best_score(&pattern, &mut matcher, &mut buf, &r.row.title, &r.search_terms);
            let score = if by_plugin { score.unwrap_or_default() } else { score? };
            let step = step_of(&typed, &squashed, &r.row.title, &r.search_terms, frecency.queries(&r.row.id, now));
            let step = if by_plugin { step.min(Step::PluginName) } else { step };
            if step == Step::Fuzzy
                && !closely_matches(&pattern, &mut matcher, &mut buf, &typed, &r.row.title, &r.search_terms)
            {
                return None;
            }
            let used = frecency.score(&r.row.id, now);
            let weight = match step {
                Step::Fuzzy => f64::from(score) * (1.0 + frecency.boost(&r.row.id, now)),
                _ => used,
            };
            Some((step, weight, r))
        })
        .collect();
    scored.sort_by(|(sa, a, ra), (sb, b, rb)| {
        sa.cmp(sb)
            .then(b.total_cmp(a))
            .then(is_command(rb).cmp(&is_command(ra)))
            .then(ra.row.title.chars().count().cmp(&rb.row.title.chars().count()))
            .then(ra.row.title.to_lowercase().cmp(&rb.row.title.to_lowercase()))
    });
    from_query.extend(scored.into_iter().map(|(_, _, r)| r));
    from_query.extend(last);
    from_query
}

pub(crate) fn ranked<'a>(query: &str, items: impl IntoIterator<Item = (&'a str, &'a [String])>) -> Vec<usize> {
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    let typed = frecency::normalized(query);
    let squashed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    let mut scored: Vec<(Step, u32, usize)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(index, (title, terms))| {
            let score = best_score(&pattern, &mut matcher, &mut buf, title, terms)?;
            let step = step_of(&typed, &squashed, title, terms, &[]);
            if step == Step::Fuzzy && !closely_matches(&pattern, &mut matcher, &mut buf, &typed, title, terms) {
                return None;
            }
            Some((step, if step == Step::Fuzzy { score } else { 0 }, index))
        })
        .collect();
    scored.sort_by(|(sa, a, _), (sb, b, _)| sa.cmp(sb).then(b.cmp(a)));
    scored.into_iter().map(|(_, _, index)| index).collect()
}

fn step_of(typed: &str, squashed: &str, title: &str, terms: &[String], remembered: &[String]) -> Step {
    if remembered.iter().any(|q| q == typed) {
        Step::RememberedQuery
    } else if std::iter::once(title).chain(terms.iter().map(String::as_str)).any(|t| frecency::normalized(t) == typed) {
        Step::ExactTitle
    } else if remembered.iter().any(|q| q.starts_with(typed)) {
        Step::StartOfRememberedQuery
    } else if squashed.chars().count() >= 2 && initials(title).starts_with(squashed) {
        Step::Initials
    } else if std::iter::once(title).chain(terms.iter().map(String::as_str)).any(|text| starts_a_word(text, typed)) {
        Step::WordStart
    } else {
        Step::Fuzzy
    }
}

const FEWEST_LETTERS_OF_A_PLUGIN: usize = 3;

fn named_after_plugin(typed: &str, plugin: &str, title: &str) -> bool {
    let of_plugin = |word: &str| word.chars().count() >= FEWEST_LETTERS_OF_A_PLUGIN && starts_a_word(plugin, word);
    typed.split_whitespace().any(of_plugin)
        && typed.split_whitespace().all(|word| of_plugin(word) || starts_a_word(title, word))
}

fn is_word_start(previous: Option<char>, c: char) -> bool {
    c.is_alphanumeric() && previous.is_none_or(|p| !p.is_alphanumeric() || (c.is_uppercase() && p.is_lowercase()))
}

fn starts_a_word(text: &str, typed: &str) -> bool {
    let mut previous = None;
    text.char_indices().any(|(at, c)| {
        let starts = is_word_start(previous, c);
        previous = Some(c);
        starts && text[at..].to_lowercase().starts_with(typed)
    })
}

fn closely_matches(
    pattern: &Pattern,
    matcher: &mut Matcher,
    buf: &mut Vec<char>,
    typed: &str,
    title: &str,
    terms: &[String],
) -> bool {
    std::iter::once(title).chain(terms.iter().map(String::as_str)).any(|text| {
        if text.to_lowercase().contains(typed) {
            return true;
        }
        let haystack = Utf32Str::new(text, buf);
        let mut indices = vec![];
        if pattern.indices(haystack, matcher, &mut indices).is_none() {
            return false;
        }
        indices.sort_unstable();
        indices.dedup();
        in_word_runs(haystack, &indices)
    })
}

fn in_word_runs(haystack: Utf32Str, indices: &[u32]) -> bool {
    let runs: Vec<u32> =
        indices.iter().enumerate().filter(|&(k, &at)| k == 0 || indices[k - 1] + 1 != at).map(|(_, &at)| at).collect();
    runs.len() == 1
        || runs.into_iter().all(|at| is_word_start(at.checked_sub(1).map(|p| haystack.get(p)), haystack.get(at)))
}

fn is_command(result: &RootResult) -> bool {
    matches!(result.source, Source::Command { .. })
}

pub(crate) fn matching<'a>(query: &str, items: impl IntoIterator<Item = (&'a str, &'a [String])>) -> Vec<usize> {
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    items
        .into_iter()
        .enumerate()
        .filter(|(_, (title, terms))| best_score(&pattern, &mut matcher, &mut buf, title, terms).is_some())
        .map(|(index, _)| index)
        .collect()
}

fn best_score(
    pattern: &Pattern,
    matcher: &mut Matcher,
    buf: &mut Vec<char>,
    title: &str,
    terms: &[String],
) -> Option<u32> {
    std::iter::once(title)
        .chain(terms.iter().map(String::as_str))
        .filter_map(|text| pattern.score(Utf32Str::new(text, buf), matcher))
        .max()
}

fn initials(title: &str) -> String {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_lowercase)
        .collect()
}
