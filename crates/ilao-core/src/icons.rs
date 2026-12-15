use crate::{Color, Icon, protocol::Manifest};

const PALETTE: [&str; 10] =
    ["#e5484d", "#f76b15", "#f5a524", "#30a46c", "#12a594", "#0090ff", "#3e63dd", "#8e4ec6", "#d6409f", "#636e7b"];

pub(crate) fn color_of(manifest: &Manifest) -> Color {
    manifest.color.clone().unwrap_or_else(|| {
        let hash = manifest.id.bytes().fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193));
        PALETTE[hash as usize % PALETTE.len()].parse().expect("the palette holds colours")
    })
}

pub(crate) fn icon_for(manifest: &Manifest, own: Option<Icon>) -> Icon {
    let color = color_of(manifest);
    match own.or_else(|| manifest.icon.clone()) {
        Some(Icon::Symbol { symbol, color: None, tile }) if tile != Some(false) => {
            Icon::Symbol { symbol, color: Some(color), tile }
        }
        Some(icon) => icon,
        None => {
            let first = manifest.name.chars().chain(manifest.id.chars()).next();
            let letter = first.map(|c| c.to_uppercase().collect()).unwrap_or_default();
            Icon::Letter { letter, color }
        }
    }
}
