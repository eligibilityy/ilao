mod builtins;

use spotlight_core::protocol::Plugin;

pub fn builtin_plugins(catalog: Box<dyn AppCatalog>) -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(builtins::launcher::LauncherPlugin),
        Box::new(builtins::apps::AppsPlugin { catalog }),
        Box::new(builtins::calculator::CalculatorPlugin),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
}

pub trait AppCatalog: Send {
    fn apps(&self) -> Vec<App>;
}
