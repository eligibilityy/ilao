//! The "Calculator" Built-in Plugin: the answer to an expression typed in Root
//! Search, worked out by the `fend` calculator.

use std::time::{Duration, Instant};

use spotlight_core::{
    Icon, Symbol,
    protocol::{ActionSpec, Manifest, Plugin, Ranking, Request, ResultSpec, RootSearchAnswer, RootSearchQuery},
};

/// The longest a calculation may take before it's given up. The Calculator answers
/// Root Search at once, so this comes out of the keystroke's 16 ms; everyday
/// expressions take well under a millisecond, but `9^9^9` would never finish.
const CALCULATION_TIME_LIMIT: Duration = Duration::from_millis(5);

pub struct CalculatorPlugin;

impl Plugin for CalculatorPlugin {
    fn manifest(&self) -> Manifest {
        Manifest { id: "calculator".into(), name: "Calculator".into(), commands: vec![], root_search: true }
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(calculate(&query.text).into_iter().collect())
    }

    /// Copy the answer. Its Result's id is the text to copy, so there's nothing to
    /// remember between showing it and running it.
    fn run_action(&mut self, result_id: &str, _action_id: &str) -> Vec<Request> {
        vec![Request::CopyToClipboard { text: result_id.into() }]
    }
}

/// The answer to `query` as a Result, if it's clearly an expression.
fn calculate(query: &str) -> Option<ResultSpec> {
    if !looks_like_an_expression(query) {
        return None;
    }
    let mut context = fend_core::Context::new();
    let give_up_at = GiveUpAt(Instant::now() + CALCULATION_TIME_LIMIT);
    let answer = fend_core::evaluate_with_interrupt(&as_people_mean_it(query), &mut context, &give_up_at).ok()?;
    let answer = answer.get_main_result();
    if answer.is_empty() || answer == query.trim() {
        return None; // nothing worked out ("2024" is just 2024)
    }
    // fend marks an inexact answer "approx. 0.3333333333"; only the number is pasted.
    let to_copy = answer.strip_prefix("approx. ").unwrap_or(answer);
    Some(ResultSpec {
        id: to_copy.into(),
        title: answer.into(),
        subtitle: "Calculator".into(),
        icon: None,
        ranking: Ranking::FromQuery,
        actions: vec![ActionSpec::new("copy", "Copy Answer").with_icon(Icon::Symbol { symbol: Symbol::Copy })],
    })
}

/// Words that make a number a calculation: conversions ("10 kg to lb") and functions
/// written without brackets ("sqrt 16").
const CALCULATION_WORDS: &[&str] = &[
    "to", "in", "as", "of", "sqrt", "cbrt", "log", "ln", "exp", "abs", "sin", "cos", "tan", "asin", "acos", "atan",
    "floor", "ceil", "round",
];

/// Whether the person is clearly asking for a calculation: a number plus an operator,
/// a bracket or a calculation word, and not a date. `fend` makes sense of far more ("v"
/// is a volt, "3d" three days, "2024-01-15" a subtraction), but an answer there would
/// push the App they're looking for down.
fn looks_like_an_expression(query: &str) -> bool {
    let has_number = query.chars().any(|c| c.is_ascii_digit());
    let has_operator = query.chars().any(|c| "+-*/^%()!".contains(c));
    let has_calculation_word =
        query.split_whitespace().any(|word| CALCULATION_WORDS.contains(&word.to_lowercase().as_str()));
    has_number && (has_operator || has_calculation_word) && !looks_like_a_date(query)
}

/// Digits joined by dashes with a part like "01", or more than one dash: "2024-01-15",
/// "555-123-4567". (A plain "10-3" is still a subtraction.)
fn looks_like_a_date(query: &str) -> bool {
    let parts: Vec<&str> = query.trim().split('-').collect();
    let only_digits = parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    only_digits && (parts.len() > 2 || parts[1..].iter().any(|p| p.len() > 1 && p.starts_with('0')))
}

/// `query` with the shorthand people type rewritten the way `fend` reads it: "gb" and
/// "mb" mean gigabytes and megabytes (to `fend`, lowercase is gigabits and millibits),
/// and a lone "f" or "c" means degrees Fahrenheit or Celsius. A unit stuck to its number
/// ("2gb", "100f") counts too.
fn as_people_mean_it(query: &str) -> String {
    // Rust lesson: `split_whitespace` + `map` + `collect::<Vec<_>>().join(" ")` is
    // TypeScript's `query.trim().split(/\s+/).map(...).join(" ")`.
    let words: Vec<String> = query
        .split_whitespace()
        .map(|word| {
            // "2gb" → number "2", unit "gb". `find` gives the byte index of the first
            // character that isn't part of the number (or None if it's all number).
            let unit_at = word.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(word.len());
            let (number, unit) = word.split_at(unit_at);
            match (number, as_people_mean_unit(unit)) {
                ("", Some(unit)) => unit.to_string(),
                (number, Some(unit)) => format!("{number} {unit}"),
                (_, None) => word.to_string(),
            }
        })
        .collect();
    words.join(" ")
}

/// The unit `fend` should read for one people type, if it differs.
fn as_people_mean_unit(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "kb" => "KB",
        "mb" => "MB",
        "gb" => "GB",
        "tb" => "TB",
        "pb" => "PB",
        "f" | "F" => "°F",
        "c" | "C" => "°C",
        _ => return None,
    })
}

/// Tells `fend` to stop once the time is up.
///
/// Rust lesson: `fend` asks "should I stop?" through its `Interrupt` trait, the way a
/// TypeScript library might take an `AbortSignal`. Implementing the trait for our own
/// small type is how we answer.
struct GiveUpAt(Instant);

impl fend_core::Interrupt for GiveUpAt {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.0
    }
}
