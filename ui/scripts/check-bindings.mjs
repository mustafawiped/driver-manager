// Fails when the TypeScript bindings in src/bindings differ from what ts-rs generates from
// crates/dm-core, so a change to a Rust type (or to its doc comments) cannot leave the UI's
// copy behind. Needs the Rust toolchain.
//
//   npm run check:bindings
//     Regenerates the bindings into a temporary folder (`cargo test -p dm-core
//     export_bindings` with TS_RS_EXPORT_DIR pointing there; a value in the environment
//     wins over the one in .cargo/config.toml) and compares the two folders file by file.
//
//   node scripts/check-bindings.mjs --generated <folder>
//     Compares a folder that was generated some other way, without running cargo.
//
// Exit code 0: in sync. 1: they differ (each file is listed). 2: the bindings could not be
// generated.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const root = resolve(ui, "..");
const committed = join(ui, "src", "bindings");

/** Every .ts file under `dir`, by path relative to it, with line endings normalised. */
function readTree(dir) {
  const files = new Map();
  const walk = (at) => {
    for (const entry of readdirSync(at, { withFileTypes: true })) {
      const path = join(at, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.name.endsWith(".ts")) {
        files.set(relative(dir, path).replaceAll("\\", "/"), readFileSync(path, "utf8").replace(/\r\n/g, "\n"));
      }
    }
  };
  walk(dir);
  return files;
}

function generate() {
  const out = mkdtempSync(join(tmpdir(), "dm-bindings-"));
  const run = spawnSync("cargo", ["test", "-p", "dm-core", "export_bindings"], {
    cwd: root,
    env: { ...process.env, TS_RS_EXPORT_DIR: out },
    stdio: "inherit",
  });
  if (run.error !== undefined || run.status !== 0) {
    rmSync(out, { recursive: true, force: true });
    console.error(run.error?.message ?? `cargo test exited with code ${run.status}.`);
    console.error("Could not generate the bindings; nothing was compared.");
    process.exit(2);
  }
  return out;
}

const flag = process.argv.indexOf("--generated");
const given = flag >= 0 ? process.argv[flag + 1] : undefined;
if (flag >= 0 && given === undefined) {
  console.error("--generated needs a folder.");
  process.exit(2);
}

const generatedDir = given === undefined ? generate() : resolve(given);
let generated;
try {
  generated = readTree(generatedDir);
} finally {
  if (given === undefined) rmSync(generatedDir, { recursive: true, force: true });
}
const current = readTree(committed);

if (generated.size === 0) {
  console.error(`No bindings were generated in ${generatedDir}; nothing was compared.`);
  process.exit(2);
}

const changed = [...generated.keys()].filter((f) => current.has(f) && current.get(f) !== generated.get(f));
const missing = [...generated.keys()].filter((f) => !current.has(f));
const stale = [...current.keys()].filter((f) => !generated.has(f));

if (changed.length + missing.length + stale.length === 0) {
  console.log(`src/bindings matches crates/dm-core (${generated.size} files).`);
  process.exit(0);
}

const list = (title, files) => {
  if (files.length > 0) console.error(`${title}:\n${files.map((f) => `  ${f}`).join("\n")}`);
};
console.error("src/bindings is out of date with crates/dm-core.");
list("Different from the generated file", changed);
list("Generated, but missing from src/bindings", missing);
list("In src/bindings, but no longer generated", stale);
console.error("Regenerate them with `cargo test -p dm-core export_bindings` from the repository root.");
process.exit(1);
