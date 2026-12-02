//! The "Calculator" Built-in Plugin: the answer to an expression typed in Root
//! Search, worked out by the `fend` calculator.

use std::time::{Duration, Instant};

use spotlight_core::protocol::{Manifest, Plugin, Ranking, Request, ResultSpec, RootSearchAnswer, RootSearchQuery};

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
    fn run_result(&mut self, result_id: &str) -> Vec<Request> {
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
    let answer = fend_core::evaluate_with_interrupt(query, &mut context, &give_up_at).ok()?;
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
        ranking: Ranking::Top,
    })
}

/// Whether the person is clearly asking for a calculation: a number plus an operator,
/// a bracket or a conversion word. `fend` makes sense of far more ("v" is a volt, "3d"
/// three days), but an answer there would push the App they're looking for down.
fn looks_like_an_expression(query: &str) -> bool {
    let has_number = query.chars().any(|c| c.is_ascii_digit());
    let has_operator = query.chars().any(|c| "+-*/^%()".contains(c));
    let has_conversion =
        query.split_whitespace().any(|word| ["to", "in", "as", "of"].contains(&word.to_lowercase().as_str()));
    has_number && (has_operator || has_conversion)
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
