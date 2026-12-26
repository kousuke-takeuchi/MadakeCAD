# Getting Started

**日本語: [02-getting-started.ja.md](02-getting-started.ja.md)** | ← [Overview](01-overview.md) | Next: [Schematic Editor →](03-schematic-editor.md)

Builds and runs on macOS, Windows 10/11 and Linux (Debian/Ubuntu). Each OS has its own build dependencies — see the table in §1. CI runs the test suite on all three (`.github/workflows/ci.yml`) and `release.yml` builds the bundles on all three; day-to-day development happens on macOS, so a fresh Windows/Linux clone is the least-travelled path — if something in these steps does not work there, please open an issue.

## 1. Prerequisites

| Software | Required | Get it | Check |
|---|---|---|---|
| Rust (rustup) | ✅ | https://rustup.rs | `cargo --version` |
| Node.js 20+ | ✅ | https://nodejs.org | `node --version` |
| ngspice | optional | `brew install ngspice` | `ngspice --version` |
| Claude Code CLI | optional | https://claude.com/claude-code | `claude --version` |
| GitHub Copilot CLI | optional | `npm i -g @github/copilot` | `copilot --version` |
| Ollama | optional | https://ollama.com | `ollama list` |

- **ngspice** powers circuit-solved verification and DC simulation. Without it, verification falls back to a graph approximation (an Info diagnostic tells you); simulation asks you to install it. Linux: `apt install ngspice`; Windows: official installer. A custom binary can be set via `MADAKE_NGSPICE`
- **The AI chat needs one provider, not a specific one.** The Claude Code CLI is the default and reuses your Claude Pro/Max sign-in (no API key), but an Anthropic API key, the GitHub Copilot CLI, any OpenAI-compatible endpoint, a local Ollama, or a Gemini key work just as well — pick one in Settings → Agent. Nothing here is required to draw by hand. See [AI Assistant → Providers](09-ai-assistant.md#providers)
- rustup installs `cargo` into `~/.cargo/bin`; add it to PATH if needed

**Per-OS build dependencies** (Tauri 2):

| OS | Install |
|---|---|
| macOS | Xcode Command Line Tools (`xcode-select --install`) |
| Windows 10/11 | Visual Studio 2022 Build Tools with the "Desktop development with C++" workload; WebView2 runtime (preinstalled on Windows 11) |
| Linux (Debian/Ubuntu) | `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` — and `fonts-noto-cjk` so PDF export has a Japanese-capable font (the app maps `sans-serif` to Noto Sans CJK JP on Linux, Yu Gothic UI on Windows, Hiragino Sans on macOS) |

## 2. Build & run

```bash
git clone <this repository>
cd MadakeCAD
npm install
npm run tauri dev        # vite (port 1420) + cargo build + native window
```

Run the tests:

```bash
cd src-tauri && cargo test          # Rust workspace (all crates; first run compiles, a few minutes)
cd .. && npx vitest run             # frontend
npx vue-tsc --noEmit                # type check
python3 scripts/gen_spec.py --check # Detailed Specification is generated from tests; this fails if it is stale
python3 -m unittest discover -s freecad-addon/tests   # FreeCAD add-on's pure-Python modules
```

`cargo test` from `src-tauri` already covers the whole workspace (`Cargo.toml` has no `default-members`), so it is equivalent to `cargo test --workspace`.

`scripts/check-all.sh` runs the checks above at the same time and prints one table with the result and the seconds of each check (one to two minutes once the Rust build is warm). Its Rust step tests the four library crates, as CI does, and then compile-checks the Tauri shell with `cargo check -p madake-cad`; the installers of CI's `bundle` job are not built. `--fast` leaves out the API and agent crates and the shell check. Run it once per branch before a push. The time budget is 180 seconds for the whole run; when a run goes over it, find the slow step and fix it instead of waiting.

The development profile keeps only line numbers as debug information and builds the dependencies and the core crates (`madake-base`, `madake-layout`, `madake-interop`, `madake-output`, `madake-core`) with `opt-level = 1` (the tests run about ten times faster). A debugger therefore shows no local variables; set `CARGO_PROFILE_DEV_DEBUG=full` for a run where you need them.

Integration tests of `madake-mcp` and `madake-agent` are not picked up by file name: a new file under `tests/` must be added as `mod <name>;` in `tests/it.rs` (one merged binary), or, when it sets environment variables, as its own `[[test]]` in the crate's `Cargo.toml`. A test in `it.rs` fails when a file is in neither. Run one file of the merged binary with `cargo test -p madake-mcp --test it <file name>::`.

While the app runs, a built-in server listens on `127.0.0.1:9310` (MCP at `/mcp`, REST at `/api/v1`).

Release bundles (`.dmg` / `.msi` + `.exe` installer / `.AppImage` + `.deb`) are built with `npm run tauri build`; CI does the same on all three platforms whenever a GitHub release is published (`.github/workflows/release.yml`): the release tag `vX.Y.Z` sets the version, and the macOS `.dmg` (Apple silicon and Intel), Windows `.msi`/`.exe` and Linux `.AppImage`/`.deb`/`.rpm` are attached to that release. When the signing secret is configured, the release also carries signed update archives and `latest.json`, which installed apps use for in-app updates (Settings → General → Updates). The macOS app is only ad-hoc signed (not signed with an Apple Developer ID or notarized), so the first launch shows "Apple could not verify..."; allow it under System Settings → Privacy & Security → Open Anyway. Windows and Linux bundles are not code-signed yet. The installers built by `release.yml` also carry the `madake` command line tool as a bundled external binary: `scripts/prepare-sidecar.mjs` builds it into `src-tauri/binaries/` and the workflow lists it in `bundle.externalBin` on the runner (it is not listed in the repository's `tauri.conf.json`, because every `cargo test` and `tauri dev` would then need the file). For a local installer with the CLI, run `node scripts/prepare-sidecar.mjs` and then `npx tauri build --config '{"bundle":{"externalBin":["binaries/madake"]}}'`. To just verify the app compiles without producing installers (faster, no packaging/signing step), build the Tauri crate alone: `cd src-tauri && cargo build -p madake-cad`.

## 3. Optional: the `madake` CLI

```bash
cd src-tauri && cargo install --path crates/madake-cli
madake status            # verify connection to the running app
```

## 4. Optional: AI integration

- **From Claude Code**: with the app running, just open `claude` in this repository — `.mcp.json` connects it automatically and it can edit your drawing
- **In-app chat**: works out of the box if you are signed in to `claude`. To use another route, open **Settings → Agent → Provider**, fill in the path / URL / model, save the key if the route needs one (it goes to the OS keychain), and press **Test connection**. The keyless option is **Ollama (local)**: run `ollama serve`, pull a model whose capabilities include `tools`, then press the *Ollama (local)* preset button

## 5. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| `cargo: command not found` | rustup missing or PATH: `export PATH="$HOME/.cargo/bin:$PATH"` |
| Port 9310 in use | another instance running; use `MADAKE_MCP_PORT=19310 npm run tauri dev` (CLI: `--port 19310`) |
| Port 1420 in use | stale vite process; kill it and restart |
| Verification says "approximate mode" (Info) | ngspice not found — install it (search order: `MADAKE_NGSPICE` → PATH → OS default paths) |
| Simulation error "ngspice not found" | same as above (simulation does not fall back by design) |
| Browser shows "startup error: Failed to fetch" | page opened before the backend was up; reload after the app starts |
| CLI says the app is not running | start `npm run tauri dev` first; use `--port` when using a non-default port |
| Reset the parts database | quit the app, delete `~/Library/Application Support/MadakeCAD/parts.sqlite` (samples reseed on creation) |

## 6. UI development notes

With `npm run tauri dev` running, opening http://localhost:1420 in a browser connects the frontend to the real backend over the REST API — handy for screenshots and click-through testing. Visual changes are designed first in OpenDesign (`design/opendesign/`); see the internal [design system](internal/design-system.md).
