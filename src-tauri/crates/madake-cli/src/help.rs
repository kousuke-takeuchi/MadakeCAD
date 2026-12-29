//! `--lang en` のヘルプ。日本語のヘルプは `cli.rs` の文書コメントから clap が作る。英語はここで差し替える。
//! 差し替え漏れは `every_help_screen_has_english_text` が見つける。

use clap::{Command, CommandFactory};

use crate::cli::Cli;
use crate::lang::Lang;

/// 引数の解析より前に、`--lang` の値を読む (`--help` は解析の途中で表示して終わるため)。
pub fn requested_lang<S: AsRef<str>>(args: &[S]) -> Lang {
    let mut lang = Lang::Ja;
    let mut rest = args.iter().map(AsRef::as_ref).take_while(|a| *a != "--");
    while let Some(arg) = rest.next() {
        let value = match arg.strip_prefix("--lang=") {
            Some(value) => Some(value),
            None if arg == "--lang" => rest.next(),
            None => None,
        };
        match value {
            Some("en") => lang = Lang::En,
            Some("ja") => lang = Lang::Ja,
            _ => {}
        }
    }
    lang
}

/// この言語のヘルプを持つコマンド定義。
pub fn command(lang: Lang) -> Command {
    let command = Cli::command();
    match lang {
        Lang::Ja => command,
        Lang::En => english(command),
    }
}

/// 引数の説明だけを差し替える。`mut_arg` は引数を末尾へ移し、位置引数の順が変わるため使わない。
fn describe(command: Command, args: &[(&str, &'static str)]) -> Command {
    command.mut_args(|a| match args.iter().find(|(id, _)| a.get_id() == id) {
        Some((id, help)) => {
            let a = a.help(*help);
            match *id {
                // 選べる値の日本語の説明は出さず、値は説明の文に書く
                "kind" | "format" | "reports" | "mode" if !help.is_empty() => a.hide_possible_values(true),
                "fixed" | "numbers" => a.value_name("NUMBER"),
                _ => a,
            }
        }
        None => a,
    })
}

fn sub(command: Command, name: &str, about: &'static str, args: &[(&str, &'static str)]) -> Command {
    command.mut_subcommand(name, |c| describe(c, args).about(about))
}

fn english(command: Command) -> Command {
    let globals = [
        ("port", "Port of the Link API (the server inside the app)"),
        ("json", "Print the raw JSON instead of a summary"),
        ("lang", "Language of the output"),
    ];
    let mut c = describe(command, &globals).about("Terminal client for MadakeCAD (connects to the running app through the Link API)");
    let sheet_first = "Sheet ID (default: the first sheet)";
    c = sub(c, "status", "Check the connection and show a summary of the drawing (including the file and unsaved changes)", &[]);
    c = sub(c, "project", "Show the whole project (sheets and wire part numbers)", &[]);
    c = sub(c, "netlist", "Show the netlist", &[("sheet", sheet_first)]);
    c = sub(c, "connections", "List the connections (from, to, length, end treatment)", &[
        ("device", "Reference designator of a device"),
        ("strip", "Reference designator of a terminal block"),
        ("cable", "Reference designator of a cable"),
        ("net", "Net name or wire number"),
    ]);
    c = sub(c, "net-order", "Show or set the connection order of a net (name the net by one of its wires; can be undone)", &[
        ("sheet", "Sheet ID"),
        ("wire", "ID of a wire of the net"),
        ("order", "The numbers shown, in the new order (example: 1,3,2,4)"),
        ("reset", "Return to the drawing order"),
    ]);
    c = sub(c, "parts", "Search the parts database (shared by all projects)", &[
        ("query", "Part of the part number, name or maker (default: all parts)"),
        ("category", "Exact category (example: relay, connector)"),
    ]);
    c = sub(c, "sim", "Simulate the DC operating point (ngspice)", &[
        ("sheet", "Sheet ID whose results are shown (default: the whole project; all sheets are always calculated)"),
        ("open", "Reference designators of switches or contacts to open (comma-separated, example: SW1,K1)"),
        ("operate", "Reference designators of devices to operate (comma-separated, example: PB1,K1)"),
        ("set", "Override a part attribute for this run only (repeatable, example: --set M1.current_a=40)"),
        ("short", "Names of nets to short to ground (comma-separated or repeated, example: --short P24)"),
        ("case", "Name or ID of a calculation case saved in the project"),
    ]);
    c = sub(c, "reroute", "Reroute wires automatically (connections stay the same; one undo step)", &[
        ("sheet", sheet_first),
        ("net", "Name of a net to reroute (repeatable; default: all nets)"),
    ]);
    c = sub(c, "arrange", "Arrange the components (keeps their order, makes wiring channels and reroutes all wires; one undo step)", &[
        ("sheet", sheet_first),
        ("channel", "Width of the wiring channel between columns and between rows (mm, default: 8)"),
    ]);
    c = sub(c, "draft", "Draft a function sheet (adds one sheet to the open project from a source drawing file; one undo step)", &[
        ("file", "Request JSON file (source_path, name, columns and so on; a relative source_path starts at the folder of this file)"),
    ]);
    c = sub(c, "draft-check", "Check that the drafted sheets connect like the source drawing (exit code 1 when they do not, or when a tag flag leaves the frame)", &[
        ("source", "Source drawing (.mdkproj)"),
        ("ignore", "Reference designator to leave out of the comparison (repeatable)"),
    ]);
    c = sub(c, "verify", "Verify the drawing (ERC and electrical checks)", &[("sheet", "Sheet ID (default: all sheets)")]);
    c = sub(c, "export", "Export schematics (SVG, PDF, PDF book) and reports", &[
        ("kind", "What to export: svg, pdf, dxf, kicad, bom, wire-list, terminal-chart, terminal-diagram, xref-table, plc-io, panel-placement, cable-list, panel-wiring, load-table, protection-table, harness, mark-tubes, wire-cut, pdf-book"),
        ("format", "Report format: csv or pdf (default: pdf for a .pdf output file, otherwise csv)"),
        ("reports", "Reports to add to the PDF book, comma-separated, in this order (pdf-book only): wire-list, terminal-chart, terminal-diagram, bom, cable-list, xref, plc-io, panel-placement, panel-wiring, load-table, protection-table, harness, mark-tubes, wire-cut, or none. Default: all except load-table, protection-table, harness, mark-tubes and wire-cut"),
        ("path", "Output file"),
        ("sheet", "Sheet ID (the sheet for svg and pdf; for reports, where --terminal is searched)"),
        ("terminal", "Limit to one terminal block (terminal-chart and terminal-diagram only; reference designator such as TB1, or entity ID)"),
        ("no_cover", "Leave out the cover of the PDF book (pdf-book only)"),
    ]);
    c = sub(c, "terminals", "List the terminal blocks (reference designator, poles, jumpers; use them with export --terminal)", &[
        ("sheet", "Sheet ID (default: the whole project)"),
    ]);
    c = sub(c, "save", "Save the project (the saved file becomes the file of the window)", &[
        ("path", "Output .mdkproj (cannot save as .kicad_sch or .dxf)"),
    ]);
    c = sub(c, "open", "Open a project (.mdkproj, .kicad_sch or .dxf)", &[
        ("path", "File to open (.kicad_sch is imported from KiCad, .dxf is imported from DXF)"),
        ("wire_layer", "DXF layers treated as wires (comma-separated; default: layers with WIRE in the name)"),
    ]);
    c = sub(c, "renumber", "Number wires net by net (renumber_wires command; can be undone)", &[
        ("sheet", "Sheet ID (default: unique numbers over the whole project)"),
        ("mode", "Numbering mode: append (new) numbers only nets without a number; except-manual renumbers all but manual numbers; renumber (all) also renumbers manual numbers. Issued numbers are always kept"),
        ("start", "Start number (default: the start number of the wire number format)"),
        ("fixed", "Wire numbers to keep (several, separated by spaces or commas)"),
    ]);
    c = sub(c, "potentials", "List the potential of each net (kind, phase, voltage, source and mismatches)", &[]);
    c = sub(c, "potential-set", "Set the potential of a net label or power mark (set_potential command; can be undone)", &[
        ("sheet", "Sheet ID"),
        ("id", "ID of the net label or mark (labels in madake potentials --json)"),
        ("kind", "Kind of potential: dc, ac, pe, signal or unknown"),
        ("volts", "Nominal voltage (V); line-to-line voltage for three phases"),
        ("pole", "Pole or phase: plus, minus, l, l1, l2, l3 or n"),
        ("clear", "Remove the entry"),
    ]);
    c = sub(c, "wire-numbering", "Show or change the wire number format (set_wire_numbering command; shows only without options; can be undone; existing numbers stay)", &[
        ("preset", "Format type: sequential, sheet-line (sheet and line), by-potential or per-connection"),
        ("scope", "What gets one number: net or connection"),
        ("through_terminal", "Through a terminal: keep the number, or change it on the other side"),
    ]);
    c = sub(c, "wire-numbers", "List the wire numbers (number, state, number of wires)", &[
        ("duplicates", "Only texts used by two or more wire numbers"),
    ]);
    c = sub(c, "wire-number-state", "Change the state of wire numbers (issued numbers never change in any numbering; can be undone)", &[
        ("state", "auto, manual or issued"),
        ("numbers", "Texts of the wire numbers (several, separated by spaces or commas)"),
        ("all", "All wire numbers"),
    ]);
    c = sub(c, "exec", "Run a JSON file with an array of commands (through the command engine)", &[
        ("file", "JSON file with an array of commands"),
    ]);
    c = sub(c, "undo", "Undo the last edit", &[]);
    sub(c, "redo", "Redo the edit that was undone", &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_japanese(c: char) -> bool {
        matches!(c as u32, 0x3000..=0x30FF | 0x3400..=0x9FFF | 0xFF00..=0xFFEF)
    }

    /// With --lang en, the help of the command and of every subcommand has no Japanese text.
    /// --lang en では、コマンド全体とすべてのサブコマンドのヘルプに日本語が出ない。
    #[test]
    fn every_help_screen_has_english_text() {
        let mut root = command(Lang::En);
        root.build();
        let mut screens = vec![root.render_long_help().to_string()];
        for sub in root.get_subcommands_mut() {
            screens.push(sub.render_long_help().to_string());
            screens.push(sub.render_help().to_string());
        }
        for screen in screens {
            assert!(!screen.chars().any(is_japanese), "{screen}");
        }
    }

    /// The English command reads the same arguments as the Japanese one: only the descriptions differ.
    /// 英語のコマンド定義は日本語と同じ引数を受け付け、違うのは説明の文だけになる。
    #[test]
    fn english_help_keeps_the_arguments() {
        let usage = |lang| {
            let mut root = command(lang);
            root.build();
            let mut list: Vec<String> = root
                .get_subcommands_mut()
                .map(|c| c.render_usage().to_string().replace("線番", "NUMBER"))
                .collect();
            list.sort();
            list
        };
        assert_eq!(usage(Lang::En), usage(Lang::Ja));
    }

    /// The help stays Japanese unless English is asked for, with either spelling of the option.
    /// --lang en か --lang=en と指定したときだけ、ヘルプが英語になる。
    #[test]
    fn help_language_is_read_before_parsing() {
        assert_eq!(requested_lang(&["madake", "--help"]), Lang::Ja);
        assert_eq!(requested_lang(&["madake", "--lang", "en", "--help"]), Lang::En);
        assert_eq!(requested_lang(&["madake", "verify", "--lang=en", "-h"]), Lang::En);
        assert_eq!(requested_lang(&["madake", "--lang", "ja", "status"]), Lang::Ja);
        assert!(command(Lang::Ja).render_long_help().to_string().contains("起動中のアプリ"));
    }
}
