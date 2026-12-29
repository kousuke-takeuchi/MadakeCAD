<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/lockup-dark.png">
  <img src="docs/images/lockup-light.png" alt="MadakeCAD" width="300">
</picture>

**An open-source desktop CAD for the electrical drawings of control panels and machines.**

Draw schematics with JIS C 0617 symbols, check the wiring, calculate the circuit and write the reports from one project file.

[![CI](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml/badge.svg)](https://github.com/kousuke-takeuchi/MadakeCAD/actions/workflows/ci.yml)
![Status](https://img.shields.io/badge/status-alpha-orange)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](#license)

[Download](#install) · [Quick start](#quick-start) · [User manual (Japanese)](manual/index.md) · [Documentation](#documentation) · [日本語](README.ja.md)

<img src="manual/_images/tutorials-forward-reverse-finished.png" alt="Forward/reverse motor circuit in MadakeCAD: main circuit on the left, 24 V control circuit on the right, with wire numbers, wire sizes, contact references and a JIS title block" width="860">

*Sample circuit 05, forward/reverse control of a three-phase motor. All samples use invented data.*

</div>

## Draw by chat

Describe the circuit in the chat. The AI places the symbols, connects the wires, adds wire numbers and runs the checks. You can edit the result by hand or undo it.

<div align="center">
<img src="design/opendesign/site/assets/chat-en.gif" alt="Screen recording: an instruction for a start/stop circuit is typed in the chat, then the push buttons, the relay, the lamp and the wires appear on the sheet step by step" width="860">

*Recorded with Claude Code. Waiting time is cut: the drawing took about 60 seconds. AI results vary, so check the drawing.*
</div>

## Features

- **Schematics**: 74 bundled symbols of the JIS C 0617 / IEC 60617 family, a symbol editor, JIS frames with zones, title block and revision table, several sheets per project.
- **Wire data on the drawing**: wire numbers, colour and size per wire, cables, harnesses and terminal strips. Relay coils list their contacts with sheet and zone.
- **Checks**: unconnected pins, duplicate references, net conflicts, ampacity, voltage drop, fuse and breaker ratings. What could not be judged is listed as not evaluated, not as passed.
- **Simulation**: DC operating point with [ngspice](https://ngspice.sourceforge.io/), with contacts that follow their coils. Single-phase and balanced three-phase AC is calculated by formula.
- **PLC I/O and panel layout**: an I/O table that generates the I/O sheets, and a 2D panel sheet with rails, ducts and item balloons that match the bill of materials.
- **Fourteen reports**: from-to wire list, terminal chart and diagram, bill of materials, cable list, mark tube data and more, as framed pages in one PDF with the schematics, or as CSV (except the terminal diagram).
- **AI assistant, MCP, REST API and CLI**: every edit goes through the same commands as an edit by hand, so it can be undone.
- **Data exchange**: KiCad schematics and DXF in both directions, and an add-on that links parts and wire lengths with FreeCAD (checked with FreeCAD 26.3 on macOS only).

<div align="center">
<img src="docs/images/drawing-set.png" alt="Eight of the 24 pages of a drawing set: cover, main circuit, control circuit, panel layout, wire list, terminal chart, terminal diagram and bill of materials" width="860">

*Eight of the 24 pages that `madake export pdf-book` writes from sample 10, a conveyor panel.*
</div>

## Before you use it

- **Alpha.** The file format still changes. Newer versions open older files, but not the other way round.
- The checks support the review of a drawing and do not replace it. A designer has to judge everything that concerns safety.
- Not calculated: unbalanced three-phase, inrush and starting current, short-circuit current, transients, timer delays, trip curves of fuses and breakers. See [Limits](docs/06-verification-simulation.md#limits).
- `.dwg` files and EPLAN project files cannot be read. DXF import reads wires, wire numbers and text; symbols of other CAD programs are not converted.
- The installers are not signed by Apple or Microsoft. The systems show a warning at the first start.

## Install

Download the installer from the [latest release](https://github.com/kousuke-takeuchi/MadakeCAD/releases/latest).

| System | File |
|---|---|
| macOS, Apple silicon | `MadakeCAD_<version>_aarch64.dmg` |
| macOS, Intel | `MadakeCAD_<version>_x64.dmg` |
| Windows 10 / 11, 64-bit | `MadakeCAD_<version>_x64-setup.exe` or `.msi` |
| Linux, x86-64 | `.AppImage`, `.deb` or `.rpm` |

On macOS, allow the first start in System Settings → Privacy & Security → *Open Anyway*.

> **Note (2026-12-29):** the latest release, v0.5.0, is older than this page. It cannot open the sample circuits and does not have all functions described here. Until the next release, [build from source](#development) to use them.

Optional programs: [ngspice](https://ngspice.sourceforge.io/) for the simulation and the circuit-based checks (`brew install ngspice`, `apt install ngspice`), and one [AI provider](docs/09-ai-assistant.md#providers) for the assistant. With Ollama the AI runs on your computer. With the other providers, the contents of the drawing are sent to the provider you choose.

## Quick start

1. Start MadakeCAD and select **Home → Open**.
2. Open [`manual/samples/05-forward-reverse.mdkproj`](manual/samples/05-forward-reverse.mdkproj) from this repository.
3. Select **Schematic → Verify**. The result shows no errors, one warning (the unused N pin of the supply) and the items that were not evaluated.
4. Select **Schematic → Simulation** to calculate the circuit. This needs ngspice.

The same from a terminal, while the app is running. The installers contain the [`madake` command](docs/10-automation-api.md#madake-cli); on macOS and Windows it is not in the PATH ([location](manual/how-to/automation/cli.md), Japanese). In a source checkout, use `cargo install --path crates/madake-cli` in `src-tauri`.

```bash
madake open manual/samples/05-forward-reverse.mdkproj
madake verify
madake sim --operate PB2          # press the forward button
madake export pdf-book drawings.pdf
```

The ten samples in [`manual/samples/`](manual/samples/) go from a push button with a lamp to a conveyor panel. The [tutorials](manual/tutorials/index.md) of the manual build each of them step by step.

## Documentation

- **[User manual](manual/index.md)** (Japanese): installation, tutorials, how-to pages and reference. Build it as HTML with [`tools/manual`](tools/manual/README.md).
- **Chapters**, in reading order. Each has a Japanese twin (`*.ja.md`).

| # | Document | Contents |
|---|---|---|
| 01 | [Overview](docs/01-overview.md) | What MadakeCAD is, design goals |
| 02 | [Getting Started](docs/02-getting-started.md) | Build, run, troubleshoot |
| 03 | [Schematic Editor](docs/03-schematic-editor.md) | Canvas, tools, symbols, sheets, symbol editor, panel layout |
| 04 | [Standards & Output](docs/04-standards-output.md) | JIS frame, PDF/SVG, reports |
| 05 | [Wire Management](docs/05-wire-management.md) | Colours, sizes, part numbers, harnesses, terminal charts |
| 06 | [Verification & Simulation](docs/06-verification-simulation.md) | Checks, DC and AC calculation, limits |
| 07 | [Parts Database](docs/07-parts-database.md) | Part master, ratings, procurement |
| 08 | [Import & Export](docs/08-import-export.md) | KiCad, DXF, file formats |
| 09 | [AI Assistant](docs/09-ai-assistant.md) | Chat, providers, turn revert, tidy-up |
| 10 | [Automation & APIs](docs/10-automation-api.md) | MCP tools, REST API, CLI |
| 11 | [Mechanical Integration](docs/11-mechanical-integration.md) | FreeCAD add-on "MadakeCAD Link" |
| 12 | [Roadmap](docs/12-roadmap.md) | What is done and what is planned |
| 13 | [Detailed Specification](docs/13-specification.md) | Generated from the test suite |

Documents for contributors (architecture, data model, feature specs, design system) are in [`docs/internal/`](docs/internal/README.md).

## Development

You need [Rust](https://rustup.rs), Node.js 20 or later, and the [build tools of your system](docs/02-getting-started.md#1-prerequisites).

```bash
git clone https://github.com/kousuke-takeuchi/MadakeCAD.git
cd MadakeCAD
npm install
npm run tauri dev        # builds and starts the app
scripts/check-all.sh     # runs all checks before a pull request
```

MadakeCAD is built with Tauri 2, Vue 3 and Rust. Every edit, from the screen, the AI, the CLI or the API, is a command that one engine executes ([architecture](docs/internal/architecture.md)).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. [Translations of the user interface](CONTRIBUTING.md#translating-the-user-interface) are a good first contribution. The [code of conduct](CODE_OF_CONDUCT.md) applies to every project space. Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

## License

Licensed under either of the [Apache License 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option. Contributions are dual licensed in the same way, without additional terms. The licenses of the dependencies are listed in [third-party-licenses.md](docs/internal/third-party-licenses.md).

AutoCAD, AutoCAD Electrical and Autodesk are trademarks of Autodesk, Inc.; EPLAN is a trademark of EPLAN GmbH & Co. KG; KiCad is a trademark of the KiCad project. Other company and product names are trademarks of their owners. MadakeCAD is not affiliated with, endorsed by, or derived from any of them. The names only describe the conventions MadakeCAD follows and the tools it exchanges data with. This repository contains no artwork, icons, screenshots or text from those products.
