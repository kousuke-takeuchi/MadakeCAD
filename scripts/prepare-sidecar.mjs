#!/usr/bin/env node
// Build the `madake` command line tool and put it where the Tauri bundler looks for bundled
// external binaries (sidecars): src-tauri/binaries/madake-<target triple>[.exe].
//
//   node scripts/prepare-sidecar.mjs                      build for this machine
//   node scripts/prepare-sidecar.mjs --target <triple>    cross-build (e.g. x86_64-apple-darwin)
//
// The installers include the file when the Tauri configuration lists it:
//   bundle.externalBin = ["binaries/madake"]
// The release workflow adds that entry on the runner. The entry is NOT in
// src-tauri/tauri.conf.json, because tauri-build copies every listed sidecar in every build
// (`cargo test`, `tauri dev`) and fails when the file is missing. For a local installer:
//   node scripts/prepare-sidecar.mjs
//   npx tauri build --config '{"bundle":{"externalBin":["binaries/madake"]}}'
// Without --target the Tauri CLI bundles for the architecture of the Node.js that runs it, and
// this script builds for the architecture of rustc. They differ when an x64 Node.js runs on an
// Apple silicon Mac (Rosetta): pass the same --target to both commands there.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** File name of the sidecar for a target triple (Tauri's rule: `<name>-<triple>`, `.exe` on Windows). */
export function sidecarFileName(triple) {
  return `madake-${triple}${triple.includes("windows") ? ".exe" : ""}`;
}

/** The `host:` line of `rustc -vV`. */
export function hostTriple(rustcVerbose) {
  const line = rustcVerbose.split(/\r?\n/).find((l) => l.startsWith("host:"));
  if (!line) throw new Error("rustc -vV printed no host line");
  return line.slice("host:".length).trim();
}

/** The first part of a Rust target triple for a Node.js `process.arch` value. */
export function rustArch(nodeArch) {
  return { x64: "x86_64", arm64: "aarch64", ia32: "i686" }[nodeArch] ?? nodeArch;
}

/** `--target <triple>` from the arguments, or null. */
export function targetArg(argv) {
  const i = argv.indexOf("--target");
  if (i < 0) return null;
  const value = argv[i + 1];
  if (!value || value.startsWith("-")) throw new Error("--target needs a target triple");
  return value;
}

function main() {
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const tauriDir = join(root, "src-tauri");
  const explicit = targetArg(process.argv.slice(2));
  const triple = explicit ?? hostTriple(execFileSync("rustc", ["-vV"], { encoding: "utf8" }));
  if (!explicit && !triple.startsWith(rustArch(process.arch))) {
    console.warn(
      `warning: Node.js is ${process.arch} but rustc builds for ${triple}. ` +
        "The Tauri CLI looks for the sidecar of the Node.js architecture: pass the same --target to this script and to tauri build.",
    );
  }
  const args = ["build", "--release", "-p", "madake-cli"];
  if (explicit) args.push("--target", explicit);
  execFileSync("cargo", args, { cwd: tauriDir, stdio: "inherit" });

  // Where cargo put the binary (honours CARGO_TARGET_DIR and .cargo/config.toml)
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], {
      cwd: tauriDir,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  const exe = triple.includes("windows") ? "madake.exe" : "madake";
  const built = explicit
    ? join(metadata.target_directory, explicit, "release", exe)
    : join(metadata.target_directory, "release", exe);
  const dest = join(tauriDir, "binaries", sidecarFileName(triple));
  mkdirSync(dirname(dest), { recursive: true });
  copyFileSync(built, dest);
  console.log(`sidecar: ${dest}`);
}

// Run only as a script (not when a test imports the helpers). Compare real paths: the checkout
// may be reached through a symlink.
if (process.argv[1] && realpathSync(fileURLToPath(import.meta.url)) === realpathSync(process.argv[1])) main();
