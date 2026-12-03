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
            let score = pattern.score(Utf32Str::new(&r.row.title, &mut buf), &mut matcher)?;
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

pub(crate) fn matching<'a>(query: &str, titles: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    titles
        .into_iter()
        .enumerate()
        .filter(|(_, title)| pattern.score(Utf32Str::new(title, &mut buf), &mut matcher).is_some())
        .map(|(index, _)| index)
        .collect()
}

fn initials(title: &str) -> String {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_lowercase)
        .collect()
}
