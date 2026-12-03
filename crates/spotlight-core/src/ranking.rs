//! Root Search ranking: which Results match a query, and in what order.

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{CaseMatching, Normalization, Pattern},
};

use crate::{RootResult, protocol::Ranking};

/// Fuzzy-match `query` against each Result's title and keep the matches, best first.
/// Results a Plugin worked out from the query itself ([`Ranking::FromQuery`]) skip
/// matching and go first, in the order they came.
///
/// Typing a title's initials beats any other match (`vsc` puts Visual Studio Code
/// above VSCodium), as long as the query is at least two letters. Then the fuzzy
/// score decides; ties go to the shorter title, then alphabetical order, so the
/// order is stable.
pub(crate) fn rank(query: &str, results: Vec<RootResult>) -> Vec<RootResult> {
    // Rust lesson: `partition` splits one iterator into two collections by a test,
    // like two `filter`s in one pass.
    let (mut from_query, results): (Vec<_>, Vec<_>) =
        results.into_iter().partition(|r| r.ranking == Ranking::FromQuery);
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    let typed: String = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    let mut scored: Vec<(bool, u32, RootResult)> = results
        .into_iter()
        .filter_map(|r| {
            let score = pattern.score(Utf32Str::new(&r.row.title, &mut buf), &mut matcher)?;
            let by_initials = typed.chars().count() >= 2 && initials(&r.row.title).starts_with(&typed);
            Some((by_initials, score, r))
        })
        .collect();
    // Rust lesson: tuples and bools compare field by field (`true > false`), so
    // `b.cmp(a)` on the first two fields sorts initials first, then highest score.
    scored.sort_by(|(ia, a, ra), (ib, b, rb)| {
        (ib, b).cmp(&(ia, a)).then(ra.row.title.len().cmp(&rb.row.title.len())).then(ra.row.title.cmp(&rb.row.title))
    });
    from_query.extend(scored.into_iter().map(|(_, _, r)| r));
    from_query
}

/// The first letter of each word, lowercased: "Visual Studio Code - Insiders" → "vsci".
fn initials(title: &str) -> String {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_lowercase)
        .collect()
}
