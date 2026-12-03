//! Themes: JSON files that set the launcher's colors, light or dark appearance and
//! window backdrop. The published schema is `themes/theme.schema.json`; Light and
//! Dark ship built in.

use serde::{Deserialize, Serialize};

/// The published Theme schema, for the themes folder (editors use it to autocomplete).
pub const SCHEMA: &str = include_str!("../themes/theme.schema.json");
/// The schema's file name in the themes folder; the shipped Themes point at it.
pub const SCHEMA_FILE_NAME: &str = "theme.schema.json";

const LIGHT: &str = include_str!("../themes/light.json");
const DARK: &str = include_str!("../themes/dark.json");

/// The Themes that ship, as file name and contents, for the themes folder.
pub const SHIPPED: [(&str, &str); 2] = [("light.json", LIGHT), ("dark.json", DARK)];

/// Whether a Theme is light or dark.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

/// What shows through behind the launcher.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    /// Windows' Mica: the desktop wallpaper, heavily blurred and tinted.
    Mica,
    /// Windows' Acrylic: whatever is behind the window, blurred.
    Acrylic,
    /// No see-through: the Theme's `backdrop` color.
    Solid,
}

/// The active Theme, every color filled in, as the page applies it.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub appearance: Appearance,
    pub backdrop: Backdrop,
    pub colors: Colors,
}

/// A Theme's palette, as CSS colors. The page sets each as a custom property named
/// after it: `textSecondary` becomes `--sl-text-secondary`.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Colors {
    pub backdrop: String,
    pub background: String,
    pub surface: String,
    pub bar: String,
    pub text: String,
    pub text_secondary: String,
    pub accent: String,
    pub selection: String,
    pub border: String,
    pub key_cap: String,
    pub shadow: String,
}

/// The built-in Theme for `appearance`.
pub fn shipped(appearance: Appearance) -> Theme {
    let text = match appearance {
        Appearance::Light => LIGHT,
        Appearance::Dark => DARK,
    };
    let file = parse(text).expect("the shipped Themes are valid");
    let colors = file.colors;
    // Rust lesson: `expect` on each color is safe here because a test checks that the
    // shipped Themes set every one.
    let color = |c: Option<Color>| c.expect("the shipped Themes set every color").0;
    Theme {
        appearance: file.appearance,
        backdrop: file.backdrop.expect("the shipped Themes set a backdrop"),
        colors: Colors {
            backdrop: color(colors.backdrop),
            background: color(colors.background),
            surface: color(colors.surface),
            bar: color(colors.bar),
            text: color(colors.text),
            text_secondary: color(colors.text_secondary),
            accent: color(colors.accent),
            selection: color(colors.selection),
            border: color(colors.border),
            key_cap: color(colors.key_cap),
            shadow: color(colors.shadow),
        },
    }
}

/// The Theme in a Theme file's `text`, with anything it leaves out taken from the
/// built-in Theme of its appearance; or what's wrong with it.
pub fn from_file(text: &str) -> Result<Theme, String> {
    let file = parse(text)?;
    let base = shipped(file.appearance);
    let colors = file.colors;
    // Rust lesson: a closure that takes ownership of each optional color and falls
    // back to the base's, so each line below reads like the schema.
    let or_base = |c: Option<Color>, base: String| c.map(|c| c.0).unwrap_or(base);
    let base_colors = base.colors;
    Ok(Theme {
        appearance: file.appearance,
        backdrop: file.backdrop.unwrap_or(base.backdrop),
        colors: Colors {
            backdrop: or_base(colors.backdrop, base_colors.backdrop),
            background: or_base(colors.background, base_colors.background),
            surface: or_base(colors.surface, base_colors.surface),
            bar: or_base(colors.bar, base_colors.bar),
            text: or_base(colors.text, base_colors.text),
            text_secondary: or_base(colors.text_secondary, base_colors.text_secondary),
            accent: or_base(colors.accent, base_colors.accent),
            selection: or_base(colors.selection, base_colors.selection),
            border: or_base(colors.border, base_colors.border),
            key_cap: or_base(colors.key_cap, base_colors.key_cap),
            shadow: or_base(colors.shadow, base_colors.shadow),
        },
    })
}

/// The Theme file that is active while Windows' app mode is `appearance` (until
/// Settings lets the person pick one).
pub fn active_file_name(appearance: Appearance) -> &'static str {
    match appearance {
        Appearance::Light => "light.json",
        Appearance::Dark => "dark.json",
    }
}

/// A Theme file as written: anything left out comes from the built-in Theme.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ThemeFile {
    #[serde(rename = "$schema", default, deserialize_with = "not_null")]
    _schema: Option<String>,
    #[serde(rename = "name")]
    _name: Name,
    appearance: Appearance,
    #[serde(default, deserialize_with = "not_null")]
    backdrop: Option<Backdrop>,
    #[serde(default)]
    colors: FileColors,
    // Reserved in the schema for later versions: checked, not yet applied.
    #[serde(rename = "fonts", default, deserialize_with = "not_null")]
    _fonts: Option<Fonts>,
    #[serde(rename = "cornerRadius", default, deserialize_with = "not_null")]
    _corner_radius: Option<NonNegative>,
    #[serde(rename = "layout", default, deserialize_with = "not_null")]
    _layout: Option<Layout>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct FileColors {
    #[serde(default, deserialize_with = "not_null")]
    backdrop: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    background: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    surface: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    bar: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    text: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    text_secondary: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    accent: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    selection: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    border: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    key_cap: Option<Color>,
    #[serde(default, deserialize_with = "not_null")]
    shadow: Option<Color>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fonts {
    #[serde(rename = "text", default, deserialize_with = "not_null")]
    _text: Option<String>,
    #[serde(rename = "icons", default, deserialize_with = "not_null")]
    _icons: Option<String>,
    #[serde(rename = "size", default, deserialize_with = "not_null")]
    _size: Option<Positive>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Layout {
    Compact,
    Comfortable,
}

/// For a key that may be left out but, as in the schema, never set to null (serde
/// would otherwise read null as left out).
fn not_null<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// A Theme's name: not empty.
#[derive(Debug)]
struct Name;

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        if name.is_empty() { Err(serde::de::Error::custom("the name is empty")) } else { Ok(Self) }
    }
}

/// A number of at least zero.
#[derive(Debug)]
struct NonNegative;

impl<'de> Deserialize<'de> for NonNegative {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = f64::deserialize(d)?;
        if n >= 0.0 { Ok(Self) } else { Err(serde::de::Error::custom(format!("{n} is less than 0"))) }
    }
}

/// A number above zero.
#[derive(Debug)]
struct Positive;

impl<'de> Deserialize<'de> for Positive {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = f64::deserialize(d)?;
        if n > 0.0 { Ok(Self) } else { Err(serde::de::Error::custom(format!("{n} is not above 0"))) }
    }
}

/// A CSS color, in one of the forms the schema allows.
#[derive(Debug, Clone)]
struct Color(String);

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        if is_color(&text) {
            Ok(Self(text))
        } else {
            Err(serde::de::Error::custom(format!(
                "\"{text}\" is not a color: use #rrggbb, #rrggbbaa, rgb(), rgba(), hsl(), hsla() or transparent"
            )))
        }
    }
}

/// The same rule as the schema's `color` pattern.
fn is_color(text: &str) -> bool {
    if let Some(hex) = text.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    if text == "transparent" {
        return true;
    }
    let Some((function, rest)) = text.split_once('(') else { return false };
    let Some(inside) = rest.strip_suffix(')') else { return false };
    matches!(function, "rgb" | "rgba" | "hsl" | "hsla")
        && inside.chars().all(|c| c.is_ascii_digit() || " .,%/+-deg".contains(c))
}

fn parse(text: &str) -> Result<ThemeFile, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> jsonschema::Validator {
        let schema: serde_json::Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
        jsonschema::validator_for(&schema).expect("the schema is a valid JSON Schema")
    }

    /// The schema's verdict on `text`: valid, or the first thing wrong.
    fn schema_says(text: &str) -> Result<(), String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        schema().validate(&value).map_err(|e| e.to_string())
    }

    #[test]
    fn the_shipped_themes_follow_the_published_schema_and_set_every_color() {
        for (name, text) in SHIPPED {
            assert_eq!(schema_says(text), Ok(()), "{name}");
        }
        // Panics if a shipped Theme leaves anything out.
        assert_eq!(shipped(Appearance::Light).appearance, Appearance::Light);
        assert_eq!(shipped(Appearance::Dark).appearance, Appearance::Dark);
    }

    #[test]
    fn the_launcher_accepts_exactly_the_themes_the_schema_accepts() {
        let themes = [
            r##"{ "name": "Bare", "appearance": "light" }"##,
            r##"{ "$schema": "./theme.schema.json", "name": "Hex", "appearance": "dark", "colors": { "text": "#fff", "border": "#ffffff20", "bar": "#abcd" } }"##,
            r##"{ "name": "Functions", "appearance": "dark", "colors": { "text": "rgb(10 20 30 / 50%)", "accent": "hsl(210deg, 80%, 60%)", "shadow": "transparent" } }"##,
            r##"{ "name": "Reserved", "appearance": "dark", "fonts": { "text": "Inter", "size": 14 }, "cornerRadius": 6, "layout": "compact" }"##,
            r##"{ "name": "Solid", "appearance": "light", "backdrop": "solid" }"##,
            // Mistakes:
            r##"{ "appearance": "dark" }"##,
            r##"{ "name": "", "appearance": "dark" }"##,
            r##"{ "name": "Dusk", "appearance": "dusk" }"##,
            r##"{ "name": "Glass", "appearance": "dark", "backdrop": "glass" }"##,
            r##"{ "name": "Typo", "appearance": "dark", "colours": {} }"##,
            r##"{ "name": "Typo", "appearance": "dark", "colors": { "txt": "#fff" } }"##,
            r##"{ "name": "Named", "appearance": "dark", "colors": { "text": "white" } }"##,
            r##"{ "name": "Short", "appearance": "dark", "colors": { "text": "#ff" } }"##,
            r##"{ "name": "Hex", "appearance": "dark", "colors": { "text": "#ggg" } }"##,
            r##"{ "name": "Escape", "appearance": "dark", "colors": { "text": "rgb(0 0 0); background: url(x)" } }"##,
            r##"{ "name": "Url", "appearance": "dark", "colors": { "text": "url(x)" } }"##,
            r##"{ "name": "Radius", "appearance": "dark", "cornerRadius": -1 }"##,
            r##"{ "name": "Size", "appearance": "dark", "fonts": { "size": 0 } }"##,
            r##"{ "name": "Layout", "appearance": "dark", "layout": "roomy" }"##,
            r##"[]"##,
            // Leaving something out is fine; null is not.
            r##"{ "name": "Null", "appearance": "dark", "backdrop": null }"##,
            r##"{ "name": "Null", "appearance": "dark", "colors": { "text": null } }"##,
            r##"{ "name": "Null", "appearance": "dark", "colors": null }"##,
            r##"{ "name": "Null", "appearance": "dark", "fonts": null }"##,
            r##"{ "name": "Null", "appearance": "dark", "fonts": { "text": null } }"##,
            r##"{ "name": "Null", "appearance": "dark", "cornerRadius": null }"##,
            r##"{ "name": "Null", "appearance": "dark", "layout": null }"##,
            r##"{ "$schema": null, "name": "Null", "appearance": "dark" }"##,
        ];
        for text in themes {
            let schema = schema_says(text).is_ok();
            let launcher = from_file(text).is_ok();
            assert_eq!(launcher, schema, "the launcher says {launcher}, the schema {schema}: {text}");
        }
    }
}
