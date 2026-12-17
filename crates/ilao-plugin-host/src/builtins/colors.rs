use std::path::PathBuf;

use ilao_core::{
    Color, Icon, Layout, Shortcut, Symbol,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandMode, CommandRun, CommandSpec, Confirmation, DropdownOption, Manifest,
        Permission, Plugin, Request, ResultSpec, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer,
        ViewQuery, ViewSpec,
    },
};

use crate::storage::Store;

pub const ID: &str = "color-picker";
const PICK: &str = "pick-color";
const PICKED: &str = "picked-colors";
const KEY: &str = "colors";
const FORMAT: &str = "format";
const MOST_KEPT: usize = 100;
const COLUMNS: u8 = 5;

const COPY: &str = "copy";
const PASTE: &str = "paste";
const COPY_AS: &str = "copy-as-";
const REMOVE: &str = "remove";
const REMOVE_ALL: &str = "remove-all";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Hex,
    Rgb,
    Hsl,
}

impl Format {
    const ALL: [Format; 3] = [Format::Hex, Format::Rgb, Format::Hsl];

    fn id(self) -> &'static str {
        match self {
            Format::Hex => "hex",
            Format::Rgb => "rgb",
            Format::Hsl => "hsl",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.id() == id)
    }

    fn write(self, color: &Color) -> String {
        let [r, g, b] = color.rgb();
        match self {
            Format::Hex => format!("#{r:02X}{g:02X}{b:02X}"),
            Format::Rgb => format!("rgb({r}, {g}, {b})"),
            Format::Hsl => {
                let [hue, saturation, lightness] = hsl([r, g, b]);
                format!("hsl({hue}, {saturation}%, {lightness}%)")
            }
        }
    }
}

fn hsl(rgb: [u8; 3]) -> [u32; 3] {
    let [r, g, b] = rgb.map(|part| f64::from(part) / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (sum, spread) = (most + least, most - least);
    let percent = |part: f64| (part * 100.0).round() as u32;
    if spread == 0.0 {
        return [0, 0, percent(sum / 2.0)];
    }
    let sixths = if most == r {
        (g - b) / spread
    } else if most == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    let hue = (sixths * 60.0).rem_euclid(360.0).round() as u32 % 360;
    [hue, percent(spread / (1.0 - (sum - 1.0).abs())), percent(sum / 2.0)]
}

pub struct ColorPickerPlugin {
    colors: Vec<Color>,
    store: Store,
    format: Format,
}

impl ColorPickerPlugin {
    pub fn new(data_folder: Option<PathBuf>) -> Self {
        let store = Store::open(data_folder.map(|folder| folder.join("colors.json")));
        let colors = store.get(KEY).and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        Self { colors, store, format: Format::Hex }
    }

    fn save(&mut self) {
        let json = serde_json::to_string(&self.colors).expect("colours serialize");
        if let Err(e) = self.store.set(KEY.into(), &json) {
            log::warn!("could not save the picked colours: {e}");
        }
    }

    fn result(&self, color: &Color) -> ResultSpec {
        let others = Format::ALL.into_iter().filter(|format| *format != self.format).map(|format| {
            ActionSpec::new(&format!("{COPY_AS}{}", format.id()), &format!("Copy as {}", format.id().to_uppercase()))
                .with_icon(Symbol::Copy)
                .in_group(1)
        });
        let mut actions = vec![
            ActionSpec::new(COPY, "Copy to Clipboard").with_icon(Symbol::Copy),
            ActionSpec::new(PASTE, "Paste").with_icon(Symbol::ClipboardPaste),
        ];
        actions.extend(others);
        actions.extend([
            ActionSpec::new(REMOVE, "Remove Color")
                .with_icon(Symbol::Trash)
                .with_shortcut(Shortcut::ctrl_shift("X"))
                .in_group(2)
                .destructive(),
            ActionSpec {
                confirm: Some(Confirmation {
                    title: "Remove all picked colors?".into(),
                    message: None,
                    confirm_title: "Remove All".into(),
                }),
                ..ActionSpec::new(REMOVE_ALL, "Remove All Colors").with_icon(Symbol::ListX).in_group(2).destructive()
            },
        ]);
        ResultSpec {
            icon: Some(Icon::Color { color: color.clone() }),
            search_terms: Format::ALL.map(|format| format.write(color)).to_vec(),
            actions,
            ..ResultSpec::new(&Format::Hex.write(color), &self.format.write(color))
        }
    }
}

impl Plugin for ColorPickerPlugin {
    fn manifest(&self) -> Manifest {
        let formats = Format::ALL.map(|f| DropdownOption { value: f.id().into(), title: f.id().to_uppercase() });
        Manifest {
            id: ID.into(),
            name: "Color Picker".into(),
            commands: vec![
                CommandSpec::new(PICK, PICK_TITLE).described("Copies the color of any pixel on your screen."),
                CommandSpec {
                    mode: CommandMode::View,
                    ..CommandSpec::new(PICKED, "Picked Colors")
                        .with_icon(Symbol::Palette)
                        .described("Shows the colors you picked, to copy or paste one again.")
                },
            ],
            permissions: vec![Permission::ClipboardWrite, Permission::Paste],
            settings: vec![SettingSpec {
                id: FORMAT.into(),
                title: "Copy As".into(),
                kind: SettingKind::Dropdown { options: formats.to_vec() },
                description: None,
                default: Some(SettingValue::text(Format::Hex.id())),
                required: false,
            }],
            ..Manifest::default()
        }
        .described("Picks colors from your screen and keeps them.")
        .with_icon_and_color(Symbol::Pipette, "#f76b15")
    }

    fn run_command(&mut self, _run: &CommandRun) -> Answer {
        Answer::Now(vec![Request::PickColor])
    }

    fn color_picked(&mut self, color: &Color) -> Vec<Request> {
        self.colors.retain(|kept| kept != color);
        self.colors.insert(0, color.clone());
        self.colors.truncate(MOST_KEPT);
        self.save();
        copy(self.format.write(color))
    }

    fn view_results(&mut self, _query: &ViewQuery) -> ViewAnswer {
        ViewAnswer::Now(ViewSpec {
            results: self.colors.iter().map(|color| self.result(color)).collect(),
            layout: Layout::Grid { columns: COLUMNS },
            filtering: true,
            empty: self.colors.is_empty().then(|| ResultSpec {
                subtitle: "Colors you pick show up here".into(),
                icon: Some(Icon::symbol(Symbol::Pipette)),
                actions: vec![ActionSpec::new(PICK, PICK_TITLE).with_icon(Symbol::Pipette)],
                ..ResultSpec::new("empty", "No colors picked yet")
            }),
            ..ViewSpec::default()
        })
    }

    fn settings_changed(&mut self, values: &SettingValues) {
        if let Some(SettingValue::Text(id)) = values.get(FORMAT)
            && let Some(format) = Format::from_id(id)
        {
            self.format = format;
        }
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        if run.action_id == PICK {
            return Answer::Now(vec![Request::PickColor]);
        }
        if run.action_id == REMOVE_ALL {
            self.colors.clear();
            self.save();
            return Answer::Now(vec![Request::Refresh]);
        }
        let Ok(color) = run.result_id.parse::<Color>() else { return Answer::Now(vec![]) };
        Answer::Now(match run.action_id.as_str() {
            COPY => copy(self.format.write(&color)),
            PASTE => vec![Request::Paste { text: self.format.write(&color) }],
            REMOVE => {
                self.colors.retain(|kept| *kept != color);
                self.save();
                vec![Request::Refresh]
            }
            other => match other.strip_prefix(COPY_AS).and_then(Format::from_id) {
                Some(format) => copy(format.write(&color)),
                None => vec![],
            },
        })
    }
}

const PICK_TITLE: &str = "Pick Color";

fn copy(text: String) -> Vec<Request> {
    let message = format!("Copied {text}");
    vec![Request::CopyToClipboard { text }, Request::Hud { message }]
}
