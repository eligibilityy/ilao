import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { readFileSync } from "node:fs";
import { writeNotices } from "./notices";

const root = resolve(import.meta.dir, "../..");
const home = homedir();
const cargo = process.env.CARGO_HOME ?? join(home, ".cargo");
const shortened = [
  [home, "~"],
  [root, "ilao"],
  [cargo, "cargo"],
];
const flags = shortened.map(([from, to]) => `--remap-path-prefix=${from}=${to}`);

writeNotices(join(root, "app/src-tauri/licences/Libraries.txt"));

const build = Bun.spawnSync(["bun", "run", "tauri", "build"], {
  cwd: join(root, "app"),
  env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") },
  stdio: ["inherit", "inherit", "inherit"],
});
if (!build.success) process.exit(build.exitCode);

const program = readFileSync(join(root, "target/release/ilao.exe"));
const found = [home, root].filter((path) => program.includes(path) || program.includes(path.replaceAll("\\", "/")));
if (found.length > 0) {
  console.error(`Don't share this build: ilao.exe contains ${found.join(" and ")}`);
  process.exit(1);
}
console.log("No paths from this PC are in ilao.exe");
