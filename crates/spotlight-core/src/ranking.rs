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
    Fuzzy,
}

pub(crate) fn rank(query: &str, results: Vec<RootResult>, frecency: &Frecency, now: Timestamp) -> Vec<RootResult> {
    let (mut from_query, results): (Vec<_>, Vec<_>) =
        results.into_iter().partition(|r| r.ranking == Ranking::FromQuery);
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    let typed = frecency::normalized(query);
    let squashed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    let mut scored: Vec<(Step, f64, RootResult)> = results
        .into_iter()
        .filter_map(|r| {
            let score = best_score(&pattern, &mut matcher, &mut buf, &r.row.title, &r.search_terms)?;
            let step = step_of(&typed, &squashed, &r, frecency.queries(&r.row.id, now));
            if step == Step::Fuzzy && !closely_matches(&pattern, &mut matcher, &mut buf, &r.row.title, &r.search_terms)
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
            .then(ra.row.title.len().cmp(&rb.row.title.len()))
            .then(ra.row.title.cmp(&rb.row.title))
    });
    from_query.extend(scored.into_iter().map(|(_, _, r)| r));
    from_query
}

fn step_of(typed: &str, squashed: &str, result: &RootResult, remembered: &[String]) -> Step {
    let title = result.row.title.to_lowercase();
    if remembered.iter().any(|q| q == typed) {
        Step::RememberedQuery
    } else if title == typed {
        Step::ExactTitle
    } else if remembered.iter().any(|q| q.starts_with(typed)) {
        Step::StartOfRememberedQuery
    } else if squashed.chars().count() >= 2 && initials(&title).starts_with(squashed) {
        Step::Initials
    } else if starts_a_word(&title, typed)
        || result.search_terms.iter().any(|t| starts_a_word(&t.to_lowercase(), typed))
    {
        Step::WordStart
    } else {
        Step::Fuzzy
    }
}

fn starts_a_word(text: &str, typed: &str) -> bool {
    let mut previous: Option<char> = None;
    text.char_indices().any(|(at, c)| {
        let starts = previous.is_none_or(|p| !p.is_alphanumeric()) && c.is_alphanumeric();
        previous = Some(c);
        starts && text[at..].starts_with(typed)
    })
}

fn closely_matches(
    pattern: &Pattern,
    matcher: &mut Matcher,
    buf: &mut Vec<char>,
    title: &str,
    terms: &[String],
) -> bool {
    std::iter::once(title).chain(terms.iter().map(String::as_str)).any(|text| {
        let mut indices = vec![];
        if pattern.indices(Utf32Str::new(text, buf), matcher, &mut indices).is_none() {
            return false;
        }
        indices.sort_unstable();
        indices.dedup();
        in_word_runs(text, &indices)
    })
}

fn in_word_runs(text: &str, indices: &[u32]) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let starts_a_word = |at: usize| {
        at == 0 || !chars[at - 1].is_alphanumeric() || (chars[at].is_uppercase() && chars[at - 1].is_lowercase())
    };
    let runs: Vec<usize> = indices
        .iter()
        .enumerate()
        .filter(|&(k, &at)| k == 0 || indices[k - 1] + 1 != at)
        .map(|(_, &at)| at as usize)
        .collect();
    runs.len() == 1 || runs.into_iter().all(starts_a_word)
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
