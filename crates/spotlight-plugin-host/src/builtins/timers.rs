use std::time::Duration;

use spotlight_core::{
    Symbol, Timestamp,
    protocol::{
        ActionRun, ActionSpec, Answer, Manifest, Plugin, Ranking, Request, ResultSpec, RootSearchAnswer,
        RootSearchQuery,
    },
};

const ID: &str = "timers";
const START: &str = "start";

#[derive(Default)]
pub struct TimersPlugin {
    timers: Vec<Timer>,
    next_id: u32,
}

struct Timer {
    id: u32,
    name: Option<String>,
    length: Duration,
    ends_at: Timestamp,
}

impl Plugin for TimersPlugin {
    fn manifest(&self) -> Manifest {
        Manifest { id: ID.into(), name: "Timers".into(), root_search: true, ..Manifest::default() }
            .described("Counts down and tells you when the time is up.")
            .with_icon_and_color(Symbol::Timer, "#e5484d")
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        let Some((length, name)) = asked_for(&query.text) else { return RootSearchAnswer::Now(vec![]) };
        let title = format!("Start {}", called(length, name.as_deref()));
        let id = format!("{}:{}", length.as_secs(), name.unwrap_or_default());
        RootSearchAnswer::Now(vec![ResultSpec {
            ranking: Ranking::FromQuery,
            actions: vec![ActionSpec::new(START, "Start Timer").with_icon(Symbol::Play)],
            ..ResultSpec::new(&id, &title)
        }])
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        if run.action_id != START {
            return Answer::Now(vec![]);
        }
        let Some((seconds, name)) = run.result_id.split_once(':') else { return Answer::Now(vec![]) };
        let Ok(seconds) = seconds.parse() else { return Answer::Now(vec![]) };
        let length = Duration::from_secs(seconds);
        let name = (!name.is_empty()).then(|| name.to_string());
        let timer = Timer { id: self.next_id, name, length, ends_at: run.at.plus(length) };
        self.next_id += 1;
        let requests = vec![
            Request::Alarm { id: timer.id.to_string(), at: timer.ends_at },
            Request::Hud { message: format!("Started {}", called(timer.length, timer.name.as_deref())) },
        ];
        self.timers.push(timer);
        Answer::Now(requests)
    }

    fn alarm(&mut self, id: &str, at: Timestamp) -> Vec<Request> {
        let due = self.timers.iter().position(|t| t.id.to_string() == id && t.ends_at <= at);
        let Some(due) = due else { return vec![] };
        let timer = self.timers.remove(due);
        let title = match &timer.name {
            Some(name) => format!("Timer done: {name}"),
            None => "Timer done".into(),
        };
        vec![Request::Notify { title, message: called(timer.length, None) }]
    }
}

fn called(length: Duration, name: Option<&str>) -> String {
    let length = format!("{} timer", spelled_out(length));
    match name {
        Some(name) => format!("{length}: {name}"),
        None => length,
    }
}

fn spelled_out(length: Duration) -> String {
    let seconds = length.as_secs();
    let parts = [(seconds / 3600, "hour"), (seconds / 60 % 60, "minute"), (seconds % 60, "second")];
    let parts: Vec<String> = parts.iter().filter(|(n, _)| *n > 0).map(|(n, unit)| format!("{n} {unit}")).collect();
    parts.join(" ")
}

fn asked_for(query: &str) -> Option<(Duration, Option<String>)> {
    let mut words = query.trim_start().splitn(3, ' ');
    if !words.next()?.eq_ignore_ascii_case("timer") {
        return None;
    }
    let length = length_of(words.next()?)?;
    let name = words.next().map(str::trim).filter(|n| !n.is_empty()).map(String::from);
    Some((length, name))
}

fn length_of(text: &str) -> Option<Duration> {
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        let minutes: u64 = text.parse().ok()?;
        return (minutes > 0).then(|| Duration::from_secs(minutes * 60));
    }
    let mut seconds = 0u64;
    let mut number = String::new();
    for c in text.to_ascii_lowercase().chars() {
        match c {
            '0'..='9' => number.push(c),
            'h' | 'm' | 's' if !number.is_empty() => {
                let unit = match c {
                    'h' => 3600,
                    'm' => 60,
                    _ => 1,
                };
                seconds = seconds.checked_add(number.parse::<u64>().ok()?.checked_mul(unit)?)?;
                number.clear();
            }
            _ => return None,
        }
    }
    (number.is_empty() && seconds > 0).then(|| Duration::from_secs(seconds))
}
