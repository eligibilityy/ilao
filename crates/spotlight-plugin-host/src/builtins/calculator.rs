use std::time::{Duration, Instant};

use spotlight_core::{
    Symbol,
    protocol::{
        ActionRun, ActionSpec, Answer, Manifest, Permission, Plugin, Ranking, Request, ResultSpec, RootSearchAnswer,
        RootSearchQuery,
    },
};

const CALCULATION_TIME_LIMIT: Duration = Duration::from_millis(if cfg!(debug_assertions) { 50 } else { 5 });

pub struct CalculatorPlugin;

impl Plugin for CalculatorPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "calculator".into(),
            name: "Calculator".into(),
            commands: vec![],
            root_search: true,
            permissions: vec![Permission::ClipboardWrite],
            ..Manifest::default()
        }
        .described("Answers sums, unit conversions and other calculations as you type them.")
        .with_icon_and_color(Symbol::Calculator, "#636e7b")
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(calculate(&query.text).into_iter().collect())
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        Answer::Now(vec![Request::CopyToClipboard { text: run.result_id.clone() }])
    }
}

fn calculate(query: &str) -> Option<ResultSpec> {
    if !looks_like_an_expression(query) {
        return None;
    }
    let mut context = fend_core::Context::new();
    let give_up_at = GiveUpAt(Instant::now() + CALCULATION_TIME_LIMIT);
    let answer = fend_core::evaluate_with_interrupt(&as_people_mean_it(query), &mut context, &give_up_at).ok()?;
    let answer = answer.get_main_result();
    if answer.is_empty() || answer == query.trim() {
        return None;
    }
    let to_copy = answer.strip_prefix("approx. ").unwrap_or(answer);
    Some(ResultSpec {
        subtitle: format!("{} =", as_written(query)),
        ranking: Ranking::FromQuery,
        actions: vec![ActionSpec::new("copy", "Copy Answer").with_icon(Symbol::Copy)],
        answer: true,
        ..ResultSpec::new(to_copy, answer)
    })
}

fn as_written(query: &str) -> String {
    let chars: Vec<char> = query.chars().collect();
    let neighbour = |from: usize, step: isize| {
        let mut at = from as isize + step;
        while at >= 0 && (at as usize) < chars.len() && chars[at as usize] == ' ' {
            at += step;
        }
        usize::try_from(at).ok().and_then(|at| chars.get(at).copied())
    };
    let numberish = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit() || "().".contains(c));
    let mut written = String::new();
    for (at, &c) in chars.iter().enumerate() {
        let operator = match c {
            '*' => Some('×'),
            '/' if numberish(neighbour(at, -1)) && numberish(neighbour(at, 1)) => Some('÷'),
            _ => None,
        };
        match operator {
            Some(sign) => {
                written.truncate(written.trim_end().len());
                written.push_str(&format!(" {sign} "));
            }
            None if c == ' ' && written.ends_with(' ') => {}
            None => written.push(c),
        }
    }
    written.split_whitespace().collect::<Vec<_>>().join(" ")
}

const CALCULATION_WORDS: &[&str] = &[
    "to", "in", "as", "of", "sqrt", "cbrt", "log", "ln", "exp", "abs", "sin", "cos", "tan", "asin", "acos", "atan",
    "floor", "ceil", "round",
];

fn looks_like_an_expression(query: &str) -> bool {
    let has_number = query.chars().any(|c| c.is_ascii_digit());
    let has_operator = query.chars().any(|c| "+-*/^%()!".contains(c));
    let has_calculation_word =
        query.split_whitespace().any(|word| CALCULATION_WORDS.contains(&word.to_lowercase().as_str()));
    has_number && (has_operator || has_calculation_word) && !looks_like_a_date(query)
}

fn looks_like_a_date(query: &str) -> bool {
    let parts: Vec<&str> = query.trim().split('-').collect();
    let only_digits = parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    only_digits && (parts.len() > 2 || parts[1..].iter().any(|p| p.len() > 1 && p.starts_with('0')))
}

fn as_people_mean_it(query: &str) -> String {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|word| {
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

struct GiveUpAt(Instant);

impl fend_core::Interrupt for GiveUpAt {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.0
    }
}
