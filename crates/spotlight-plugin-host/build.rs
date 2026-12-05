use std::{fmt::Write, fs, path::Path, process::Command};

fn main() {
    let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    let api = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/api/src");
    println!("cargo:rerun-if-changed={}", plugins.display());
    println!("cargo:rerun-if-changed={}", api.display());
    let out = std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR");
    let out = Path::new(&out);

    let mut list = String::from("pub const BUILTIN_TYPESCRIPT: &[(&str, &str)] = &[\n");
    let mut folders: Vec<_> = fs::read_dir(&plugins).expect("plugins/ exists").flatten().map(|e| e.path()).collect();
    folders.sort();
    for folder in folders.into_iter().filter(|f| f.join("manifest.json").exists()) {
        println!("cargo:rerun-if-changed={}", folder.join("src").display());
        println!("cargo:rerun-if-changed={}", folder.join("manifest.json").display());
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        let bundle = out.join(format!("{name}.js"));
        let entry = ["src/index.tsx", "src/index.ts"].map(|e| folder.join(e)).into_iter().find(|e| e.exists());
        let entry = entry.unwrap_or_else(|| panic!("plugins/{name} has no src/index.tsx or src/index.ts"));
        let built = Command::new("bun")
            .args(["build", "--format", "esm", "--target", "browser", "--outfile"])
            .arg(&bundle)
            .arg(entry)
            .output()
            .unwrap_or_else(|e| panic!("Building the TypeScript Built-in Plugins needs Bun on the PATH: {e}"));
        if !built.status.success() {
            panic!(
                "bun build failed for plugins/{name}. Run `bun install` at the repository root first.\n{}",
                String::from_utf8_lossy(&built.stderr)
            );
        }
        let manifest = folder.join("manifest.json").canonicalize().unwrap();
        writeln!(list, "    (include_str!({:?}), include_str!({:?})),", manifest, bundle).unwrap();
    }
    list.push_str("];\n");
    fs::write(out.join("builtin_typescript.rs"), list).unwrap();
}
