//! Root Search ranking: which Results match a query, and in what order.

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};

use crate::{RootResult, Timestamp, frecency::Frecency, protocol::Ranking};

/// Fuzzy-match `query` against each Result's title and keep the matches, best first.
/// Results a Plugin worked out from the query itself ([`Ranking::FromQuery`]) skip
/// matching and go first, in the order they came.
///
/// Typing a title's initials beats any other match (`vsc` puts Visual Studio Code
/// above VSCodium), as long as the query is at least two letters. Then the fuzzy
/// score, boosted by frecency (by up to a quarter for a favorite), decides; ties go to the
/// shorter title, then alphabetical order, so the order is stable.
pub(crate) fn rank(query: &str, results: Vec<RootResult>, frecency: &Frecency, now: Timestamp) -> Vec<RootResult> {
    // Rust lesson: `partition` splits one iterator into two collections by a test,
    // like two `filter`s in one pass.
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
    // Rust lesson: bools compare `true > false`, so `ib.cmp(ia)` sorts initials first.
    // Floats only have a partial order (NaN), so they compare with `total_cmp`.
    scored.sort_by(|(ia, a, ra), (ib, b, rb)| {
        ib.cmp(ia)
            .then(b.total_cmp(a))
            .then(ra.row.title.len().cmp(&rb.row.title.len()))
            .then(ra.row.title.cmp(&rb.row.title))
    });
    from_query.extend(scored.into_iter().map(|(_, _, r)| r));
    from_query
}

/// The indices of the `titles` that fuzzy-match `query`, in their own order. An empty
/// query matches them all.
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

/// The first letter of each word, lowercased: "Visual Studio Code - Insiders" → "vsci".
fn initials(title: &str) -> String {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_lowercase)
        .collect()
}
