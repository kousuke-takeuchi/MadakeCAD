<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/lockup-dark.png">
  <img src="docs/images/lockup-light.png" alt="MadakeCAD" width="300">
</picture>

**An AI-first electrical CAD for industrial equipment, built for JIS / IEC / ISO compliance.**

Draw standards-compliant wiring diagrams for robots, machinery, and control panels —
with an AI assistant that edits through the same undoable command engine as you,
and verification grounded in a real circuit solver (ngspice).

[![CI](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml/badge.svg)](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml)
[![Spec clauses](https://img.shields.io/badge/spec_clauses-1737_tested-blue)](docs/13-specification.md)
![Status](https://img.shields.io/badge/status-alpha-orange)
![Platform](https://img.shields.io/badge/platform-macOS_%7C_Windows_%7C_Linux-lightgrey)
![Built with](https://img.shields.io/badge/built_with-Tauri_2_·_Vue_3_·_Rust-24C8DB)
![Docs](https://img.shields.io/badge/docs-EN_%7C_JA-informational)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](#license)

[Overview](docs/01-overview.md) · [Getting Started](docs/02-getting-started.md) · [Documentation](#documentation) · [Specification](docs/13-specification.md) · [Roadmap](docs/12-roadmap.md) · [日本語](README.ja.md)

<img src="docs/images/sample-drawing.svg" alt="Sample drawing: 48V power and control diagram on a JIS A3 frame" width="820">

*A drawing produced by MadakeCAD: JIS A3 frame with zone references and title block, a revision table, net-based wire numbers, a dashed harness boundary, and cross-sheet references next to the net labels.*

</div>

---

## Why MadakeCAD?

- 🏭 **PCB CADs are the wrong tool for equipment wiring** — no standard drawing frames (JIS/ISO), no wire part management, no terminal-block-centric connections, no wire lists
- 💰 **Industrial CADs (AutoCAD Electrical, EPLAN) are closed and heavyweight** — and have no meaningful AI integration
- 🤝 **Expertise shouldn't be the entry ticket** — with an LLM in the loop, non-experts produce correct drawings while veterans keep a fast, conventional CAD workflow

## Highlights

- ✏️ **Purpose-built schematic editor** — 47 bundled JIS C 0617 / IEC 60617 symbols plus parametric terminal blocks, connectors and PLC modules, orthogonal wiring with grid/pin snap, auto reference designators, multi-sheet, layers, reusable circuit macros with value sets, coil ⇔ contact cross-references, PLC I/O assignment tables with generated ladder pages, and project-wide search with a device navigator
- 🧩 **Draw your own symbols** — a 2.5 mm-grid symbol editor with attribute slots, connection points, derived rotation variants and pre-save checks; start from a copy of any bundled symbol and it lands in your user library, ready to place
- 🗜️ **2D panel layout** — a panel sheet kind with enclosure, DIN rails and ducts, footprints sized from the parts database, click-to-place from the unplaced-parts list with rail snapping, balloon item numbers that match the BOM, and overlap / off-rail / rail-fill checks
- 📐 **Standards-true output** — JIS drawing frame today (zones, title block) from swappable JSON frame templates with property binds, IEC 60617 / IEC 81346 / ISO 7200-series variants on the roadmap; print-quality SVG/PDF with embedded CJK fonts, and reports (from–to wire list, terminal chart, terminal connection diagram, BOM, cable list, cross-reference, PLC I/O, panel layout table, in-panel wiring, harness table, mark tube data, wire cut list) as CSV, as framed drawing sheets, or bound into one PDF with the schematics
- ✅ **Solver-grounded verification** — ERC plus electrical checks (reachability, ampacity, voltage drop, fuse rating) judged from an actual ngspice DC solution
- ⚡ **DC simulation** — net voltages, component currents/power, open-switch what-if analysis
- 🗄️ **Parts database** — local SQLite master with ratings, procurement links, and a wire part master; place parts with ratings applied automatically
- 🤖 **AI assistant built in** — chat drafts and edits your drawing via MCP, knows the JIS/IEC drafting conventions, and verifies its own work (ERC → fix → re-verify) before reporting back; every AI turn is undoable and never swallows your manual edits. One-click tidy-up passes, several conversations working in parallel, and six providers to choose from — Claude Code CLI, Anthropic API, GitHub Copilot CLI, any OpenAI-compatible endpoint, a local Ollama (no key, nothing leaves the machine), or Google Gemini
- 🔌 **Automate everything** — MCP server, REST API + SSE, and a `madake` CLI, all driving the same command engine

## Quick Start

Prerequisites: [Rust](https://rustup.rs), Node.js 20+. Optional: [ngspice](https://ngspice.sourceforge.io/) (circuit-solved verification), and — for the AI chat — **any one** of six providers: [Claude Code](https://claude.com/claude-code) (the default), an Anthropic API key, GitHub Copilot CLI, an OpenAI-compatible endpoint, a local [Ollama](https://ollama.com), or a Gemini key. API keys are kept in your OS keychain; see [AI Assistant → Providers](docs/09-ai-assistant.md#providers).

```bash
git clone <this repository>
cd MadakeCAD
npm install
npm run tauri dev
```

Full instructions, optional components, and troubleshooting: **[Getting Started](docs/02-getting-started.md)**.

## Documentation

Read in order — files are numbered:

| # | Document | What you'll learn |
|---|---|---|
| 01 | [Overview](docs/01-overview.md) | What MadakeCAD is, why it exists, design goals |
| 02 | [Getting Started](docs/02-getting-started.md) | Install, build, run, troubleshoot |
| 03 | [Schematic Editor](docs/03-schematic-editor.md) | Canvas, tools, symbols, sheets, layers, symbol editor, panel layout |
| 04 | [Standards & Output](docs/04-standards-output.md) | JIS frame, PDF/SVG, reports, combined PDF |
| 05 | [Wire Management](docs/05-wire-management.md) | Colors, gauges, part numbers, harnesses, terminal charts |
| 06 | [Verification & Simulation](docs/06-verification-simulation.md) | ERC, electrical checks, DC analysis |
| 07 | [Parts Database](docs/07-parts-database.md) | Part master, ratings, procurement |
| 08 | [Import & Export](docs/08-import-export.md) | KiCad import/export, DXF interop with AutoCAD Electrical / EPLAN, file formats |
| 09 | [AI Assistant](docs/09-ai-assistant.md) | Chat drafting, standards knowledge, verification loop, templates, turn revert, tidy-up passes, parallel conversations, providers |
| 10 | [Automation & APIs](docs/10-automation-api.md) | MCP tools, REST API, CLI |
| 11 | [Mechanical Integration](docs/11-mechanical-integration.md) | FreeCAD add-on "MadakeCAD Link" (netlist view, live follow), linkage roadmap |
| 12 | [Roadmap](docs/12-roadmap.md) | Milestones M1–M6 |
| 13 | [Detailed Specification](docs/13-specification.md) | **Generated from the test suite** — every clause is machine-verified |

Each page has a Japanese twin (`*.ja.md`). Contributor/internal materials (architecture, data model, feature specs, design system) live in [`docs/internal/`](docs/internal/README.md).

## Architecture in one line

```
UI · AI chat · CLI · REST  →  Command(JSON)  →  engine (Rust)  →  patch  →  every client updates live
```

Every edit from every entry point is an undoable command against a single engine — that's what makes AI edits safe. Details: [internal/architecture.md](docs/internal/architecture.md).

## Status & Roadmap

**Alpha.** Milestones M1 (foundation), M2 (industrial drawing parity: revision table, wire numbers, harness boundaries, cross-sheet references), M3 (AI-first drafting: standards knowledge, self-verification loop, safe turn revert, start templates, tidy passes and variants, parallel conversations, six provider routes), **M4 (industrial CAD core)**, M5 (FreeCAD integration) and the M6 release preparation (three-OS CI and release bundles, six UI languages — English and Japanese complete, Chinese/Spanish/French/German partial, contributor docs) are complete — M4 through four phases: terminal charts and the extended report set; circuit macros, coil ⇔ contact cross-references, search and navigation; the expanded symbol library, macro value sets and PLC I/O; and finally frame templates, the symbol editor and 2D panel layout. See the [roadmap](docs/12-roadmap.md). Built with Tauri 2, Vue 3, and Rust.

## Contributing

The project follows a docs-first, design-first (Pencil), TDD workflow. Read [CONTRIBUTING.md](CONTRIBUTING.md) first, then [`docs/internal/`](docs/internal/README.md) — architecture, change recipes, and feature specs are all there. The [code of conduct](CODE_OF_CONDUCT.md) applies to every project space, and [SECURITY.md](SECURITY.md) says how to report a vulnerability. UI translations live in `src/locales/` (see the translator guide in [the i18n spec](docs/internal/specs/i18n.md#6-for-translators)). **English and Japanese are complete; the Chinese, Spanish, French and German catalogs are roughly 60% translated** — the remaining keys are present but still hold the English string, so those parts of the UI render in English. Filling them in is a good first contribution. English is canonical for documentation; Japanese versions are provided as `*.ja.md`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

Dependency licenses are inventoried in [third-party-licenses.md](docs/internal/third-party-licenses.md) (regenerate with `python3 scripts/gen_licenses.py`).

### Trademarks

AutoCAD, AutoCAD Electrical and Autodesk are trademarks of Autodesk, Inc.; EPLAN is a trademark of EPLAN GmbH & Co. KG; SOLIDWORKS is a trademark of Dassault Systèmes; KiCad is a trademark of the KiCad project. MadakeCAD is not affiliated with, endorsed by, or derived from any of them. These names appear only to describe the industry conventions MadakeCAD follows and the tools it interoperates with. No artwork, icons, screenshots, or text from those products are included in this repository.
