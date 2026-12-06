use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};

use crate::{RootResult, Timestamp, frecency::Frecency, protocol::Ranking};

pub(crate) fn rank(query: &str, results: Vec<RootResult>, frecency: &Frecency, now: Timestamp) -> Vec<RootResult> {
    let (mut from_query, results): (Vec<_>, Vec<_>) =
        results.into_iter().partition(|r| r.ranking == Ranking::FromQuery);
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    let typed: String = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    let mut scored: Vec<(bool, f64, RootResult)> = results
        .into_iter()
        .filter_map(|r| {
            let score = best_score(&pattern, &mut matcher, &mut buf, &r.row.title, &r.search_terms)?;
            let by_initials = typed.chars().count() >= 2 && initials(&r.row.title).starts_with(&typed);
            let boosted = f64::from(score) * (1.0 + frecency.boost(&r.row.id, now));
            Some((by_initials, boosted, r))
        })
        .collect();
    scored.sort_by(|(ia, a, ra), (ib, b, rb)| {
        ib.cmp(ia)
            .then(b.total_cmp(a))
            .then(ra.row.title.len().cmp(&rb.row.title.len()))
            .then(ra.row.title.cmp(&rb.row.title))
    });
    from_query.extend(scored.into_iter().map(|(_, _, r)| r));
    from_query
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
