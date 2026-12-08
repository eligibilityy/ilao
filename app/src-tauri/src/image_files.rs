pub const PREFIX: &str = "image:";

const KINDS: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
];

pub fn read(id: &str) -> Option<(&'static str, Vec<u8>)> {
    let path = std::path::Path::new(id.strip_prefix(PREFIX)?);
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let (_, kind) = KINDS.iter().find(|(known, _)| *known == extension)?;
    Some((kind, std::fs::read(path).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("spotlight-image-files-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn an_image_is_served_whole_with_its_type() {
        let folder = folder("whole");
        let path = folder.join("shot.PNG");
        std::fs::write(&path, b"png bytes").unwrap();

        let served = read(&format!("{PREFIX}{}", path.display()));

        assert_eq!(served, Some(("image/png", b"png bytes".to_vec())));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn jpegs_gifs_webps_and_bitmaps_are_images_too() {
        for (name, kind) in [
            ("a.jpg", "image/jpeg"),
            ("a.jpeg", "image/jpeg"),
            ("a.gif", "image/gif"),
            ("a.webp", "image/webp"),
            ("a.bmp", "image/bmp"),
        ] {
            let folder = folder(name);
            let path = folder.join(name);
            std::fs::write(&path, b"x").unwrap();
            assert_eq!(read(&format!("{PREFIX}{}", path.display())).map(|(k, _)| k), Some(kind), "{name}");
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    #[test]
    fn other_files_are_never_served() {
        let folder = folder("other");
        let path = folder.join("secrets.txt");
        std::fs::write(&path, b"password").unwrap();

        assert_eq!(read(&format!("{PREFIX}{}", path.display())), None);
        assert_eq!(read(&path.display().to_string()), None);
        let _ = std::fs::remove_dir_all(folder);
    }
}
