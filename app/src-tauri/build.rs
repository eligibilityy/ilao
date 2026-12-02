fn main() {
    // Our own commands are callable only where a capability allows them
    // (capabilities/default.json), instead of from every window by default.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["screen", "input", "painted"])),
    )
    .expect("failed to run tauri-build");
}
