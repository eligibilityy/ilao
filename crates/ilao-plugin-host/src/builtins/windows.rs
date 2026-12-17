use std::{collections::HashMap, sync::Arc};

use ilao_core::{
    Icon, Rect, Shortcut, Symbol, WindowChange,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandMode, CommandRun, CommandSpec, Confirmation, Manifest, Plugin, Request,
        ResultSpec, ViewAnswer, ViewQuery, ViewSpec,
    },
};

use crate::{Desktop, OpenWindow};

pub struct SwitchWindowsPlugin {
    pub desktop: Arc<dyn Desktop>,
}

const SWITCH: &str = "switch";
const CLOSE: &str = "close";
const QUIT_APP: &str = "quit-app";

impl Plugin for SwitchWindowsPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "switch-windows".into(),
            name: "Switch Windows".into(),
            commands: vec![
                CommandSpec::new("switch-windows", "Switch Windows")
                    .view("w")
                    .described("Lists the open windows, to bring one to the front."),
            ],
            ..Manifest::default()
        }
        .described("Jumps to any open window.")
        .with_icon_and_color(Symbol::Window, "#12a594")
    }

    fn view_results(&mut self, _query: &ViewQuery) -> ViewAnswer {
        let results = self.desktop.windows().into_iter().map(window_result).collect();
        ViewAnswer::Now(ViewSpec { results, filtering: true, ..ViewSpec::default() })
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let Ok(id) = run.result_id.parse::<u64>() else { return Answer::Now(vec![]) };
        let windows = self.desktop.windows();
        let Some(window) = windows.iter().find(|w| w.id == id) else { return Answer::Now(vec![]) };
        let change = |window: u64, change| Request::Window { window, change };
        Answer::Now(match run.action_id.as_str() {
            SWITCH => vec![change(id, WindowChange::Focus)],
            CLOSE => vec![change(id, WindowChange::Close)],
            QUIT_APP if window.process.is_none() => vec![change(id, WindowChange::Close)],
            QUIT_APP => windows
                .iter()
                .filter(|w| w.process == window.process)
                .map(|w| change(w.id, WindowChange::Close))
                .collect(),
            _ => vec![],
        })
    }
}

fn window_result(window: OpenWindow) -> ResultSpec {
    ResultSpec {
        icon: Some(app_icon(&window.exe)),
        subtitle: window.app.clone(),
        actions: vec![
            ActionSpec::new(SWITCH, "Switch to Window").with_icon(Symbol::Window),
            ActionSpec::new(CLOSE, "Close Window").with_icon(Symbol::Close),
            ActionSpec::new(QUIT_APP, "Quit App").with_icon(Symbol::CircleX).with_shortcut(Shortcut::ctrl_shift("Q")),
        ],
        search_terms: vec![window.app],
        ..ResultSpec::new(&window.id.to_string(), &window.title)
    }
}

fn app_icon(exe: &Option<String>) -> Icon {
    match exe {
        Some(path) => Icon::File { path: path.clone() },
        None => Icon::symbol(Symbol::Window),
    }
}

pub struct WindowManagementPlugin {
    pub desktop: Arc<dyn Desktop>,
    moved: HashMap<u64, Moved>,
}

impl WindowManagementPlugin {
    pub fn new(desktop: Arc<dyn Desktop>) -> Self {
        Self { desktop, moved: HashMap::new() }
    }
}

struct Moved {
    before: Rect,
    placed: Rect,
}

const ARRANGEMENTS: [(&str, &str, Symbol, &str); 9] = [
    ("left-half", "Left Half", Symbol::WindowLeftHalf, "Fills the left half of the screen with the window."),
    ("right-half", "Right Half", Symbol::WindowRightHalf, "Fills the right half of the screen with the window."),
    ("top-half", "Top Half", Symbol::WindowTopHalf, "Fills the top half of the screen with the window."),
    ("bottom-half", "Bottom Half", Symbol::WindowBottomHalf, "Fills the bottom half of the screen with the window."),
    ("maximize", "Maximize", Symbol::WindowMaximize, "Fills the screen with the window."),
    (
        "almost-maximize",
        "Almost Maximize",
        Symbol::WindowAlmostMaximize,
        "Fills the screen but for a margin around it.",
    ),
    ("center", "Center", Symbol::WindowCenter, "Moves the window to the middle of the screen."),
    ("restore", "Restore", Symbol::WindowRestore, "Puts the window back where it was before ilao moved it."),
    ("next-display", "Next Display", Symbol::WindowNextDisplay, "Moves the window to the next screen."),
];

impl Plugin for WindowManagementPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "window-management".into(),
            name: "Window Management".into(),
            commands: ARRANGEMENTS
                .iter()
                .map(|(id, title, symbol, description)| {
                    CommandSpec::new(id, title).with_icon(*symbol).described(description)
                })
                .collect(),
            ..Manifest::default()
        }
        .described("Moves and resizes the window you were in before opening ilao.")
        .with_icon_and_color(Symbol::Window, "#30a46c")
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        let window = self.desktop.window_before_launcher();
        let Some((window, frame)) = window.and_then(|w| Some((w, self.desktop.frame(w)?))) else {
            return Answer::Now(vec![Request::Hud { message: "No window to move".into() }]);
        };
        let areas = self.desktop.work_areas();
        let Some(on) = monitor_of(frame, &areas) else { return Answer::Now(vec![]) };
        let area = areas[on];
        let change = match run.command_id.as_str() {
            "left-half" => WindowChange::Place(Rect::new(area.x, area.y, area.width / 2, area.height)),
            "right-half" => {
                let half = area.width / 2;
                WindowChange::Place(Rect::new(area.x + half, area.y, area.width - half, area.height))
            }
            "top-half" => WindowChange::Place(Rect::new(area.x, area.y, area.width, area.height / 2)),
            "bottom-half" => {
                let half = area.height / 2;
                WindowChange::Place(Rect::new(area.x, area.y + half, area.width, area.height - half))
            }
            "maximize" => WindowChange::Maximize,
            "almost-maximize" => WindowChange::Place(centred(area, area.width * 9 / 10, area.height * 9 / 10)),
            "center" => WindowChange::Place(centred(area, frame.width.min(area.width), frame.height.min(area.height))),
            "restore" => match self.moved.remove(&window) {
                Some(moved) if near(moved.placed, frame) => WindowChange::Place(moved.before),
                _ => WindowChange::Restore,
            },
            "next-display" if areas.len() > 1 => {
                WindowChange::Place(carried(frame, area, areas[(on + 1) % areas.len()]))
            }
            "next-display" => return Answer::Now(vec![Request::Hud { message: "No other display".into() }]),
            _ => return Answer::Now(vec![]),
        };
        if let WindowChange::Place(placed) = change
            && run.command_id != "restore"
        {
            let before = match self.moved.get(&window) {
                Some(moved) if near(moved.placed, frame) => moved.before,
                _ => frame,
            };
            self.moved.insert(window, Moved { before, placed });
        }
        Answer::Now(vec![Request::Window { window, change }])
    }
}

const PIXELS_OFF: i32 = 2;

fn near(placed: Rect, frame: Rect) -> bool {
    let off = |a: i32, b: i32| (a - b).abs() <= PIXELS_OFF;
    off(placed.x, frame.x)
        && off(placed.y, frame.y)
        && off(placed.width, frame.width)
        && off(placed.height, frame.height)
}

fn monitor_of(frame: Rect, areas: &[Rect]) -> Option<usize> {
    let overlap = |a: &Rect| {
        let width = (frame.x + frame.width).min(a.x + a.width) - frame.x.max(a.x);
        let height = (frame.y + frame.height).min(a.y + a.height) - frame.y.max(a.y);
        i64::from(width.max(0)) * i64::from(height.max(0))
    };
    let best = (0..areas.len()).max_by_key(|&i| (overlap(&areas[i]), std::cmp::Reverse(i)))?;
    Some(best)
}

fn centred(area: Rect, width: i32, height: i32) -> Rect {
    Rect::new(area.x + (area.width - width) / 2, area.y + (area.height - height) / 2, width, height)
}

fn carried(frame: Rect, from: Rect, to: Rect) -> Rect {
    let scale = |value: i32, from_size: i32, to_size: i32| {
        (i64::from(value) * i64::from(to_size) / i64::from(from_size.max(1))) as i32
    };
    Rect::new(
        to.x + scale(frame.x - from.x, from.width, to.width),
        to.y + scale(frame.y - from.y, from.height, to.height),
        scale(frame.width, from.width, to.width),
        scale(frame.height, from.height, to.height),
    )
}

pub struct QuitAppsPlugin {
    pub desktop: Arc<dyn Desktop>,
}

const QUIT: &str = "quit";
const FORCE_QUIT: &str = "force-quit";

struct RunningApp {
    process: u32,
    name: String,
    exe: Option<String>,
    windows: Vec<u64>,
}

impl QuitAppsPlugin {
    fn running(&self) -> Vec<RunningApp> {
        let mut apps: Vec<RunningApp> = vec![];
        for window in self.desktop.windows() {
            let Some(process) = window.process else { continue };
            match apps.iter_mut().find(|a| a.process == process) {
                Some(app) => app.windows.push(window.id),
                None => apps.push(RunningApp { process, name: window.app, exe: window.exe, windows: vec![window.id] }),
            }
        }
        apps
    }
}

impl Plugin for QuitAppsPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "quit-apps".into(),
            name: "Quit Apps".into(),
            commands: vec![CommandSpec {
                mode: CommandMode::View,
                ..CommandSpec::new("quit-apps", "Quit Apps").described("Lists the running apps, to quit one or more.")
            }],
            ..Manifest::default()
        }
        .described("Quits running apps without hunting for their windows.")
        .with_icon_and_color(Symbol::Close, "#d6409f")
    }

    fn view_results(&mut self, _query: &ViewQuery) -> ViewAnswer {
        let results = self.running().into_iter().map(app_result).collect();
        ViewAnswer::Now(ViewSpec { results, filtering: true, ..ViewSpec::default() })
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let apps = self.running();
        let Some(app) = apps.iter().find(|a| a.process.to_string() == run.result_id) else {
            return Answer::Now(vec![]);
        };
        Answer::Now(match run.action_id.as_str() {
            QUIT => app.windows.iter().map(|&window| Request::Window { window, change: WindowChange::Close }).collect(),
            FORCE_QUIT => vec![Request::EndProcess { process: app.process }],
            _ => vec![],
        })
    }
}

fn app_result(app: RunningApp) -> ResultSpec {
    let count = app.windows.len();
    let force_quit = ActionSpec {
        confirm: Some(Confirmation {
            title: format!("Force quit {}?", app.name),
            message: Some("Anything unsaved in it will be lost.".into()),
            confirm_title: "Force Quit".into(),
        }),
        ..ActionSpec::new(FORCE_QUIT, "Force Quit").with_icon(Symbol::OctagonX).in_group(1).destructive()
    };
    ResultSpec {
        subtitle: if count == 1 { "1 window".into() } else { format!("{count} windows") },
        icon: Some(app_icon(&app.exe)),
        actions: vec![ActionSpec::new(QUIT, "Quit App").with_icon(Symbol::CircleX), force_quit],
        ..ResultSpec::new(&app.process.to_string(), &app.name)
    }
}

pub struct AppearancePlugin {
    pub desktop: Arc<dyn Desktop>,
}

impl Plugin for AppearancePlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "appearance".into(),
            name: "Appearance".into(),
            commands: vec![
                CommandSpec::new("toggle-dark-mode", "Toggle Dark Mode")
                    .with_icon(Symbol::Sun)
                    .described("Switches Windows between light and dark mode."),
            ],
            ..Manifest::default()
        }
        .described("Changes how Windows looks.")
        .with_icon_and_color(Symbol::Moon, "#454f5b")
    }

    fn run_command(&mut self, _run: &CommandRun) -> Answer {
        let dark = !self.desktop.dark_mode();
        let message = if dark { "Dark mode on" } else { "Light mode on" };
        Answer::Now(vec![Request::SetDarkMode { dark }, Request::Hud { message: message.into() }])
    }
}
