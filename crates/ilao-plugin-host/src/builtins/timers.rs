use std::time::Duration;

use ilao_core::{
    Accessory, Shortcut, Symbol, Timestamp,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandMode, CommandSpec, Manifest, Plugin, Ranking, Request, ResultSpec,
        RootSearchAnswer, RootSearchQuery, ViewAnswer, ViewQuery, ViewSpec,
    },
};

const ID: &str = "timers";
const START: &str = "start";
const PAUSE: &str = "pause";
const RESUME: &str = "resume";
const RESTART: &str = "restart";
const CANCEL: &str = "cancel";
const NONE_RUNNING: &str = "none";

#[derive(Default)]
pub struct TimersPlugin {
    timers: Vec<Timer>,
    next_id: u32,
}

struct Timer {
    id: u32,
    name: Option<String>,
    length: Duration,
    state: State,
    runs: u32,
}

enum State {
    Running { ends_at: Timestamp },
    Paused { left: Duration },
}

impl Timer {
    fn left(&self, at: Timestamp) -> Duration {
        match self.state {
            State::Running { ends_at } => ends_at.since(at),
            State::Paused { left } => left,
        }
    }

    fn run_for(&mut self, left: Duration, at: Timestamp) -> Request {
        let ends_at = at.plus(left);
        self.state = State::Running { ends_at };
        self.runs += 1;
        self.alarm(ends_at)
    }

    fn alarm(&self, at: Timestamp) -> Request {
        Request::Alarm { id: format!("{}:{}", self.id, self.runs), at }
    }

    fn result(&self) -> ResultSpec {
        let (accessories, first) = match self.state {
            State::Running { ends_at } => (
                vec![Accessory::Countdown { until: ends_at }],
                ActionSpec::new(PAUSE, "Pause").with_icon(Symbol::Pause),
            ),
            State::Paused { left } => (
                vec![Accessory::Text { text: clock(left) }, Accessory::Tag { text: "Paused".into(), color: None }],
                ActionSpec::new(RESUME, "Resume").with_icon(Symbol::Play),
            ),
        };
        ResultSpec {
            subtitle: called(self.length, None),
            icon: Some(ilao_core::Icon::symbol(Symbol::Timer)),
            accessories,
            ranking: Ranking::FromQuery,
            actions: vec![
                first,
                ActionSpec::new(RESTART, "Restart").with_icon(Symbol::Restart).with_shortcut(Shortcut::ctrl("R")),
                ActionSpec::new(CANCEL, "Cancel Timer")
                    .with_icon(Symbol::CircleX)
                    .with_shortcut(Shortcut::ctrl_shift("X"))
                    .in_group(1)
                    .destructive(),
            ],
            ..ResultSpec::new(&self.id.to_string(), self.name.as_deref().unwrap_or("Timer"))
        }
    }
}

impl Plugin for TimersPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: ID.into(),
            name: "Timers".into(),
            commands: vec![CommandSpec {
                mode: CommandMode::View,
                ..CommandSpec::new(ID, "Timers").described("Lists the running timers, to pause, restart or cancel one.")
            }],
            root_search: true,
            ..Manifest::default()
        }
        .described("Counts down and tells you when the time is up.")
        .with_icon_and_color(Symbol::Timer, "#e5484d")
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        if query.text.is_empty() {
            return RootSearchAnswer::Now(self.listed(query.at).iter().map(|t| t.result()).collect());
        }
        let Some((length, name)) = asked_for(&query.text) else { return RootSearchAnswer::Now(vec![]) };
        let title = format!("Start {}", called(length, name.as_deref()));
        let id = format!("{}:{}", length.as_secs(), name.unwrap_or_default());
        RootSearchAnswer::Now(vec![ResultSpec {
            ranking: Ranking::FromQuery,
            actions: vec![ActionSpec::new(START, "Start Timer").with_icon(Symbol::Play)],
            ..ResultSpec::new(&id, &title)
        }])
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        let mut results: Vec<ResultSpec> = self.listed(query.at).iter().map(|t| t.result()).collect();
        if results.is_empty() {
            results.push(ResultSpec {
                subtitle: "Start one by typing \"timer 5m tea\"".into(),
                ..ResultSpec::new(NONE_RUNNING, "No timers running")
            });
        }
        ViewAnswer::Now(ViewSpec { results, filtering: true, ..ViewSpec::default() })
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        if run.action_id != START {
            return Answer::Now(self.change(run));
        }
        let Some((seconds, name)) = run.result_id.split_once(':') else { return Answer::Now(vec![]) };
        let Ok(seconds) = seconds.parse() else { return Answer::Now(vec![]) };
        let length = Duration::from_secs(seconds);
        let name = (!name.is_empty()).then(|| name.to_string());
        let mut timer = Timer { id: self.next_id, name, length, state: State::Paused { left: length }, runs: 0 };
        self.next_id += 1;
        let requests = vec![
            timer.run_for(length, run.at),
            Request::Hud { message: format!("Started {}", called(timer.length, timer.name.as_deref())) },
        ];
        self.timers.push(timer);
        Answer::Now(requests)
    }

    fn alarm(&mut self, id: &str, at: Timestamp) -> Vec<Request> {
        let current = self.timers.iter().position(|t| format!("{}:{}", t.id, t.runs) == id);
        let Some(current) = current else { return vec![] };
        let timer = &self.timers[current];
        match timer.state {
            State::Running { ends_at } if ends_at > at => return vec![timer.alarm(ends_at)],
            State::Running { .. } => {}
            State::Paused { .. } => return vec![],
        }
        let timer = self.timers.remove(current);
        let title = match &timer.name {
            Some(name) => format!("Timer done: {name}"),
            None => "Timer done".into(),
        };
        vec![Request::Remind { title, message: called(timer.length, None) }]
    }
}

impl TimersPlugin {
    fn listed(&self, at: Timestamp) -> Vec<&Timer> {
        let mut timers: Vec<&Timer> = self.timers.iter().collect();
        timers.sort_by_key(|t| (matches!(t.state, State::Paused { .. }), t.left(at)));
        timers
    }

    fn change(&mut self, run: &ActionRun) -> Vec<Request> {
        let Some(at) = self.timers.iter().position(|t| t.id.to_string() == run.result_id) else { return vec![] };
        let timer = &mut self.timers[at];
        let change = match run.action_id.as_str() {
            PAUSE => {
                timer.state = State::Paused { left: timer.left(run.at) };
                None
            }
            RESUME => Some(timer.run_for(timer.left(run.at), run.at)),
            RESTART => Some(timer.run_for(timer.length, run.at)),
            CANCEL => {
                self.timers.remove(at);
                None
            }
            _ => return vec![],
        };
        change.into_iter().chain([Request::Refresh]).collect()
    }
}

fn clock(left: Duration) -> String {
    let seconds = left.as_secs() + u64::from(left.subsec_millis() > 0);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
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
