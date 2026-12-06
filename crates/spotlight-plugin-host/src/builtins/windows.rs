use std::sync::Arc;

use spotlight_core::{
    Icon, Shortcut, Symbol, WindowChange,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandSpec, Manifest, Plugin, Request, ResultSpec, ViewAnswer, ViewQuery,
        ViewSpec,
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
            commands: vec![CommandSpec::new("switch-windows", "Switch Windows").view("w")],
            ..Manifest::default()
        }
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
        icon: Some(app_icon(&window)),
        subtitle: window.app.clone(),
        actions: vec![
            ActionSpec::new(SWITCH, "Switch to Window").with_icon(Icon::symbol(Symbol::Window)),
            ActionSpec::new(CLOSE, "Close Window"),
            ActionSpec::new(QUIT_APP, "Quit App").with_shortcut(Shortcut::ctrl_shift("Q")),
        ],
        search_terms: vec![window.app],
        ..ResultSpec::new(&window.id.to_string(), &window.title)
    }
}

fn app_icon(window: &OpenWindow) -> Icon {
    match &window.exe {
        Some(path) => Icon::File { path: path.clone() },
        None => Icon::symbol(Symbol::Window),
    }
}
