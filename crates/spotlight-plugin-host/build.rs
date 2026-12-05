use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let api = crate_dir.join("../../packages/api/src");
    println!("cargo:rerun-if-changed={}", api.display());
    let out = std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR");
    let out = Path::new(&out);

    let mut list = String::from("pub const BUILTIN_TYPESCRIPT: &[(&str, &str)] = &[\n");
    for folder in plugin_folders(&crate_dir.join("../../plugins")) {
        let (manifest, bundle) = bundle(&folder, out);
        writeln!(list, "    (include_str!({manifest:?}), include_str!({bundle:?})),").unwrap();
    }
    list.push_str("];\n");
    fs::write(out.join("builtin_typescript.rs"), list).unwrap();

    // Plugins written only for tests, which tests read from OUT_DIR/test-plugins.
    let test_out = out.join("test-plugins");
    fs::create_dir_all(&test_out).unwrap();
    for folder in plugin_folders(&crate_dir.join("tests/plugins")) {
        bundle(&folder, &test_out);
    }
}

fn plugin_folders(root: &Path) -> Vec<PathBuf> {
    println!("cargo:rerun-if-changed={}", root.display());
    let Ok(entries) = fs::read_dir(root) else { return vec![] };
    let mut folders: Vec<_> =
        entries.flatten().map(|e| e.path()).filter(|f| f.join("manifest.json").exists()).collect();
    folders.sort();
    folders
}

fn bundle(folder: &Path, out: &Path) -> (PathBuf, PathBuf) {
    println!("cargo:rerun-if-changed={}", folder.join("src").display());
    println!("cargo:rerun-if-changed={}", folder.join("manifest.json").display());
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    let bundle = out.join(format!("{name}.js"));
    let entry = ["src/index.tsx", "src/index.ts"].map(|e| folder.join(e)).into_iter().find(|e| e.exists());
    let entry = entry.unwrap_or_else(|| panic!("{} has no src/index.tsx or src/index.ts", folder.display()));
    let built = Command::new("bun")
        .args(["build", "--format", "esm", "--target", "browser", "--outfile"])
        .arg(&bundle)
        .arg(entry)
        .output()
        .unwrap_or_else(|e| panic!("Building the TypeScript Plugins needs Bun on the PATH: {e}"));
    if !built.status.success() {
        panic!(
            "bun build failed for {}. Run `bun install` at the repository root first.\n{}",
            folder.display(),
            String::from_utf8_lossy(&built.stderr)
        );
    }
    (folder.join("manifest.json").canonicalize().unwrap(), bundle)
}
