fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "screen",
        "input",
        "painted",
        "ready_to_suspend",
        "hud_painted",
        "hud_done",
        "page_failed",
        "frame",
    ])))
    .expect("failed to run tauri-build");
}
