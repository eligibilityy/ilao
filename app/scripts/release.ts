import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { version } from "../package.json";
import tauri from "../src-tauri/tauri.conf.json";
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

const cargoVersion = readFileSync(join(root, "Cargo.toml"), "utf8").match(/^version = "(.+)"/m)?.[1];
if (tauri.version !== version || cargoVersion !== version) {
  console.error(
    `The versions differ: package.json ${version}, tauri.conf.json ${tauri.version}, Cargo.toml ${cargoVersion}`,
  );
  process.exit(1);
}

const key = process.env.ILAO_UPDATE_KEY ?? join(home, ".tauri", "ilao.key");
const signed = existsSync(key);
if (signed && !tauri.plugins.updater.pubkey) {
  console.error("tauri.conf.json has no pubkey, so this version could never update itself");
  process.exit(1);
}
const signing = signed ? ["--config", JSON.stringify({ bundle: { createUpdaterArtifacts: true } })] : [];

writeNotices(join(root, "app/src-tauri/licenses/Libraries.txt"));

const build = Bun.spawnSync(["bun", "run", "tauri", "build", ...signing], {
  cwd: join(root, "app"),
  env: {
    ...process.env,
    CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f"),
    ...(signed && { TAURI_SIGNING_PRIVATE_KEY: key }),
  },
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

if (signed) {
  const folder = join(root, "target/release/bundle/nsis");
  const installer = `ilao_${version}_x64-setup.exe`;
  const url = `https://github.com/eligibilityy/ilao/releases/download/v${version}/${installer}`;
  const signature = readFileSync(join(folder, `${installer}.sig`), "utf8");
  const latest = {
    version,
    pub_date: new Date().toISOString(),
    platforms: { "windows-x86_64": { signature, url } },
  };
  writeFileSync(join(folder, "latest.json"), `${JSON.stringify(latest, null, 2)}\n`);
  console.log(`Upload ${installer} and latest.json from ${folder} to the release v${version}`);
} else {
  console.log(`There is no key at ${key}, so ilao can't update itself to this build`);
}
