//! 人間向け出力の整形。全て純粋関数なのでHTTP無しでテストできる。

use serde_json::Value;

use crate::client::{ExportKind, ReportFormat};
use crate::lang::{count as counted, tr, Lang};

/// 列の区切り。
const GUTTER: &str = "  ";

/// 端末表示幅 (全角=2)。表の桁揃えに使う。
pub fn disp_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

fn char_width(c: char) -> usize {
    let cp = c as u32;
    let wide = matches!(cp,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE10..=0xFE19
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1F64F
        | 0x1F900..=0x1F9FF
        | 0x20000..=0x3FFFD);
    if wide {
        2
    } else {
        1
    }
}

/// 表示幅がwidthになるまで右側を空白で埋める。
pub fn pad(s: &str, width: usize) -> String {
    let w = disp_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{}{}", s, " ".repeat(width - w))
    }
}

/// 列幅を揃えた素朴なテキスト表。
pub fn table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let cols = headers.len();
    let mut widths: Vec<usize> = headers.iter().map(|h| disp_width(h)).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(cols) {
            widths[i] = widths[i].max(disp_width(cell));
        }
    }
    let render = |cells: &[String]| -> String {
        let line = (0..cols)
            .map(|i| {
                let cell = cells.get(i).map(String::as_str).unwrap_or("");
                pad(cell, widths[i])
            })
            .collect::<Vec<_>>()
            .join(GUTTER);
        line.trim_end().to_string()
    };
    let header: Vec<String> = headers.iter().map(|h| h.to_string()).collect();
    let mut out = vec![render(&header)];
    out.extend(rows.iter().map(|r| render(r)));
    out.join("\n")
}

fn text(v: &Value, key: &str) -> String {
    match &v[key] {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn yes_no(lang: Lang, v: &Value, key: &str) -> &'static str {
    if v[key].as_bool().unwrap_or(false) {
        lang.pick("可", "yes")
    } else {
        lang.pick("不可", "no")
    }
}

/// シートのエンティティ種別ごとの件数 (symbol, wire, junction, net_label, text)。
fn entity_counts(sheet: &Value) -> [usize; 5] {
    let mut counts = [0usize; 5];
    if let Some(map) = sheet["entities"].as_object() {
        for entity in map.values() {
            let idx = match entity["kind"].as_str().unwrap_or("") {
                "symbol" => 0,
                "wire" => 1,
                "junction" => 2,
                "net_label" => 3,
                "text" => 4,
                _ => continue,
            };
            counts[idx] += 1;
        }
    }
    counts
}

fn sheets(snapshot: &Value) -> &[Value] {
    snapshot["project"]["sheets"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

/// `madake status`
pub fn status_in(lang: Lang, health: &Value, snapshot: &Value, port: u16) -> String {
    let sheets = sheets(snapshot);
    let names: Vec<String> = sheets.iter().map(|s| text(s, "name")).collect();
    let entities: usize = sheets
        .iter()
        .map(|s| s["entities"].as_object().map(|m| m.len()).unwrap_or(0))
        .sum();
    let api = format!(
        "{} v{}",
        health["name"].as_str().unwrap_or("Link API"),
        health["version"].as_u64().unwrap_or(1)
    );
    let mut rows = vec![
        (
            lang.pick("接続", "Connection"),
            format!("{} ({})", crate::client::base_url(port), api),
        ),
        (lang.pick("プロジェクト", "Project"), text(&snapshot["project"], "name")),
        (lang.pick("リビジョン", "Revision"), text(snapshot, "revision")),
        (
            lang.pick("シート", "Sheets"),
            match lang {
                Lang::Ja => format!("{} 枚 ({})", sheets.len(), names.join(", ")),
                Lang::En => format!("{} ({})", sheets.len(), names.join(", ")),
            },
        ),
        (lang.pick("エンティティ", "Entities"), entities.to_string()),
        (
            "undo / redo",
            format!(
                "{} / {}",
                yes_no(lang, snapshot, "can_undo"),
                yes_no(lang, snapshot, "can_redo")
            ),
        ),
    ];
    // 古いアプリはファイルの状態を返さない
    if let Some(file) = health.get("file") {
        let path = file["path"].as_str().unwrap_or(lang.pick("(保存先なし)", "(not saved to a file)")).to_string();
        let unsaved = if file["unsaved"].as_bool() == Some(true) { lang.pick("あり", "yes") } else { lang.pick("なし", "no") };
        rows.insert(2, (lang.pick("ファイル", "File"), path));
        rows.insert(3, (lang.pick("未保存の変更", "Unsaved changes"), unsaved.to_string()));
    }
    let label_width = rows.iter().map(|(l, _)| disp_width(l)).max().unwrap_or(0);
    rows.iter()
        .map(|(l, v)| format!("{} : {}", pad(l, label_width), v))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `madake project`
pub fn project_in(lang: Lang, snapshot: &Value) -> String {
    let proj = &snapshot["project"];
    let mut out = vec![
        format!(
            "{}: {} (format_version {}, revision {})",
            lang.pick("プロジェクト", "Project"),
            text(proj, "name"),
            text(proj, "format_version"),
            text(snapshot, "revision")
        ),
        String::new(),
    ];

    let rows: Vec<Vec<String>> = sheets(snapshot)
        .iter()
        .map(|s| {
            let c = entity_counts(s);
            vec![
                text(s, "id"),
                text(s, "name"),
                text(s, "size"),
                text(s, "orientation"),
                c[0].to_string(),
                c[1].to_string(),
                c[2].to_string(),
                c[3].to_string(),
                c[4].to_string(),
            ]
        })
        .collect();
    out.push(table(
        &[
            lang.pick("シートID", "Sheet ID"),
            lang.pick("名前", "Name"),
            lang.pick("用紙", "Paper"),
            lang.pick("向き", "Orientation"),
            lang.pick("シンボル", "Symbols"),
            lang.pick("配線", "Wires"),
            lang.pick("接続点", "Junctions"),
            lang.pick("ラベル", "Labels"),
            lang.pick("テキスト", "Texts"),
        ],
        &rows,
    ));

    let parts = proj["wire_parts"].as_array().cloned().unwrap_or_default();
    if !parts.is_empty() {
        out.push(String::new());
        let n = parts.len();
        out.push(tr!(lang, "電線品番: {n} 件", "Wire part numbers: {n}"));
        let rows: Vec<Vec<String>> = parts
            .iter()
            .map(|p| {
                vec![
                    text(p, "part_no"),
                    text(p, "color"),
                    format!("{}sq", text(p, "sq")),
                    text(p, "note"),
                ]
            })
            .collect();
        let headers = [
            lang.pick("品番", "Part number"),
            lang.pick("色", "Color"),
            lang.pick("線径", "Size"),
            lang.pick("備考", "Note"),
        ];
        out.push(table(&headers, &rows));
    }
    out.join("\n")
}

/// `madake netlist`
/// `madake open <path.kicad_sch|path.dxf>` (KiCad / DXFインポート)。`what`は形式の表示名。
pub fn imported_in(lang: Lang, what: &str, result: &Value, path: &str) -> String {
    let r = &result["report"];
    let count = |k: &str| r[k].as_u64().unwrap_or(0);
    let (symbols, wires, labels, junctions, texts) =
        (count("symbols"), count("wires"), count("labels"), count("junctions"), count("texts"));
    let mut out = tr!(
        lang,
        "{what}を読み込みました: {path}\nシンボル {symbols} / 配線 {wires} / ラベル {labels} / ジャンクション {junctions} / 注記 {texts}",
        "Imported {what}: {path}\nSymbols {symbols} / wires {wires} / labels {labels} / junctions {junctions} / notes {texts}"
    );
    let skipped = r["skipped"].as_array().cloned().unwrap_or_default();
    if !skipped.is_empty() {
        out.push_str(lang.pick("\nスキップ:", "\nSkipped:"));
        for s in &skipped {
            out.push_str(&format!("\n  - {}", s.as_str().unwrap_or("?")));
        }
    }
    for w in r["warnings"].as_array().cloned().unwrap_or_default() {
        out.push_str(&format!("\n⚠ {}", w.as_str().unwrap_or("")));
    }
    out
}

/// `madake sim`
pub fn sim_op_in(lang: Lang, result: &Value) -> String {
    let voltage = result["voltage"].as_f64().unwrap_or(0.0);
    let ac = result.get("ac").filter(|ac| ac.is_object());
    let mut out = match ac.map(|ac| ac["with_dc"].as_bool() == Some(true)) {
        None => tr!(lang, "DC動作点 (電源 {voltage}V)\n", "DC operating point (supply {voltage} V)\n"),
        Some(true) => tr!(
            lang,
            "DC動作点と交流の計算 (直流の電源 {voltage}V)\n",
            "DC operating point and AC calculation (DC supply {voltage} V)\n"
        ),
        Some(false) => lang.pick("交流の計算\n", "AC calculation\n").to_string(),
    };
    if result["status"]["state"].as_str() == Some("not_run") {
        out.push_str(&format!("{}: {}\n", lang.pick("未評価", "Not evaluated"), text(&result["status"], "reason")));
    }
    let nets = result["nets"].as_array().cloned().unwrap_or_default();
    if !nets.is_empty() {
        out.push_str(lang.pick("\nネット電圧:\n", "\nNet voltages:\n"));
        for n in &nets {
            // 電源につながらず、計算していないネットは 0 V ではない
            let (Some(lo), Some(hi)) = (n["volts_min"].as_f64(), n["volts_max"].as_f64()) else {
                out.push_str(&format!("  {:<10} {:>7}\n", text(n, "name"), lang.pick("なし", "none")));
                continue;
            };
            if (hi - lo).abs() < 0.005 {
                out.push_str(&format!("  {:<10} {:>7.2} V\n", text(n, "name"), hi));
            } else {
                let name = text(n, "name");
                out.push_str(&tr!(
                    lang,
                    "  {name:<10} {lo:>7.2} 〜 {hi:.2} V (配線降下)\n",
                    "  {name:<10} {lo:>7.2} to {hi:.2} V (drop in the wires)\n"
                ));
            }
        }
    }
    let comps = result["components"].as_array().cloned().unwrap_or_default();
    if !comps.is_empty() {
        out.push_str(lang.pick("\n部品電流:\n", "\nComponent currents:\n"));
        for c in &comps {
            let (Some(amps), Some(watts)) = (c["amps"].as_f64(), c["watts"].as_f64()) else {
                out.push_str(&format!("  {:<8} {:>7}\n", text(c, "reference"), lang.pick("なし", "none")));
                continue;
            };
            out.push_str(&format!("  {:<8} {amps:>7.3} A  {watts:>8.2} W\n", text(c, "reference")));
        }
    }
    let parts = ac.and_then(|ac| ac["parts"].as_array()).cloned().unwrap_or_default();
    if !parts.is_empty() {
        out.push_str(lang.pick("\n交流の部品 (電流・回路の電圧・電圧降下):\n", "\nAC parts (current, circuit voltage, voltage drop):\n"));
        for p in &parts {
            let shown = |key: &str, digits: usize, unit: &str| p[key].as_f64().map_or_else(|| lang.pick("なし", "none").into(), |v| format!("{v:.digits$} {unit}"));
            out.push_str(&format!(
                "  {:<8} {:>10}  {:>8}  {:>8}\n",
                text(p, "reference"),
                shown("amps", 3, "A"),
                shown("volts", 1, "V"),
                shown("drop_percent", 2, "%")
            ));
        }
    }
    for w in result["warnings"].as_array().cloned().unwrap_or_default() {
        out.push_str(&format!("⚠ {}\n", w.as_str().unwrap_or("")));
    }
    let findings = result["findings"].as_array().cloned().unwrap_or_default();
    if !findings.is_empty() {
        out.push_str(lang.pick("\n定格超過:\n", "\nOver rating:\n"));
        for f in &findings {
            let mark = match f["severity"].as_str().unwrap_or("") {
                "error" => "✗",
                "warning" => "⚠",
                _ => "i",
            };
            out.push_str(&format!("  {mark} [{}] {}\n", text(f, "code"), text(f, "message")));
        }
    }
    let names = |key: &str| -> Vec<&str> {
        result[key].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
    };
    let operated = names("operated");
    if !operated.is_empty() {
        let auto = names("auto_operated");
        let by_coil = match auto.join(", ") {
            list if list.is_empty() => list,
            list => tr!(lang, " (コイルによる動作: {list})", " (operated by a coil: {list})"),
        };
        let list = operated.join(", ");
        out.push_str(&tr!(lang, "\n操作した機器: {list}{by_coil}\n", "\nOperated devices: {list}{by_coil}\n"));
    }
    let assumptions = names("assumptions");
    if !assumptions.is_empty() {
        out.push_str(lang.pick("\n計算の前提:\n", "\nAssumptions:\n"));
        for a in assumptions {
            out.push_str(&format!("- {a}\n"));
        }
    }
    out.trim_end().to_string()
}

/// `madake parts`
pub fn parts_in(lang: Lang, parts: &Value) -> String {
    let rows = parts.as_array().cloned().unwrap_or_default();
    if rows.is_empty() {
        return lang.pick("該当する部品がありません。", "No parts match.").to_string();
    }
    let lines: Vec<String> = rows
        .iter()
        .map(|p| {
            let current = p["rated_current_a"]
                .as_f64()
                .map(|a| tr!(lang, "{a}A", "{a} A"))
                .unwrap_or_default();
            format!(
                "{:<20} {:<10} {} [{}] {} {}",
                text(p, "part_no"),
                text(p, "maker"),
                text(p, "name"),
                text(p, "symbol_id"),
                text(p, "rated_voltage"),
                current
            )
            .trim_end()
            .to_string()
        })
        .collect();
    let (n, lines) = (rows.len(), lines.join("\n"));
    tr!(lang, "部品: {n}件\n\n{lines}", "Parts: {n}\n\n{lines}")
}

/// `madake verify`。`/verify/report` の指摘を並べ、最後に回路計算の状態を1行で示す。
pub fn verification_in(lang: Lang, report: &Value) -> String {
    let solve = &report["solve"];
    let cause = text(solve, "cause");
    let (state, calculated) = match text(solve, "state").as_str() {
        "solved" => (lang.pick("計算済み", "calculated").to_string(), true),
        "failed" => (
            lang.pick("計算できませんでした (近似計算で判定)", "calculation failed (judged by approximate calculation)").to_string(),
            false,
        ),
        _ if cause == "no_solver" => (
            lang.pick("近似計算 (ngspice が見つかりません)", "approximate calculation (ngspice was not found)").to_string(),
            false,
        ),
        _ => {
            let reason = text(solve, "reason");
            (tr!(lang, "評価していません ({reason})", "not evaluated ({reason})"), true)
        }
    };
    let list = diagnostics(lang, &report["diagnostics"], calculated);
    let line = tr!(lang, "電気検証: {state}", "Electrical check: {state}");
    if list.is_empty() { line } else { format!("{list}\n{line}") }
}

/// 「判定できなかった」を表す指摘か。重さに関わらず、合格とは数えない。
///
/// 画面の `src/stores/severity.ts` の `UNEVALUATED_CODES` と同じ一覧。変えるときは両方を直す
/// (このクレートは madake-core に依存しないので、ここに持つ)。
fn is_unevaluated(code: &str) -> bool {
    matches!(
        code,
        "elec.not_evaluated"
            | "elec.wire_unchecked"
            | "elec.voltage_drop_unevaluated"
            | "elec.voltage_drop_unevaluated_load"
            | "elec.no_current_attr"
            | "elec.not_judged"
            | "elec.load_not_energized"
            | "elec.device_excluded"
            | "sim.wire_unchecked"
            | "sim.not_judged"
    )
}

/// 指摘の一覧。情報は問題に数えない。`calculated` でないか、判定できなかった項目があれば、問題がないとは言わない。
fn diagnostics(lang: Lang, diags: &Value, calculated: bool) -> String {
    let diags = diags.as_array().cloned().unwrap_or_default();
    let mark = |sev: &str| match sev {
        "error" => "✗",
        "warning" => "⚠",
        _ => "ℹ",
    };
    let mut errors = 0;
    let mut warnings = 0;
    let lines: Vec<String> = diags
        .iter()
        .map(|d| {
            let sev = text(d, "severity");
            match sev.as_str() {
                "error" => errors += 1,
                "warning" => warnings += 1,
                _ => {}
            }
            format!("{} [{}] {}", mark(&sev), text(d, "code"), text(d, "message"))
        })
        .collect();
    let unevaluated = diags.iter().filter(|d| is_unevaluated(&text(d, "code"))).count();
    let mut out = Vec::new();
    if unevaluated > 0 {
        out.push(match lang {
            Lang::Ja => format!("未評価の項目が {unevaluated} 件あります。"),
            Lang::En if unevaluated == 1 => "1 item was not evaluated.".to_string(),
            Lang::En => format!("{unevaluated} items were not evaluated."),
        });
    } else if calculated && errors == 0 && warnings == 0 {
        out.push(lang.pick("問題は見つかりませんでした。", "No problems were found.").to_string());
    }
    if !diags.is_empty() {
        let (info, lines) = (diags.len() - errors - warnings, lines.join("\n"));
        out.push(tr!(
            lang,
            "検証結果: エラー {errors} / 警告 {warnings} / 情報 {info}\n\n{lines}",
            "Results: errors {errors} / warnings {warnings} / information {info}\n\n{lines}"
        ));
    }
    out.join("\n\n")
}

pub fn netlist_in(lang: Lang, nets: &Value) -> String {
    let nets = nets.as_array().cloned().unwrap_or_default();
    if nets.is_empty() {
        return lang.pick("ネットがありません。", "There are no nets.").to_string();
    }
    let rows: Vec<Vec<String>> = nets
        .iter()
        .map(|net| {
            let pins = net["pins"].as_array().cloned().unwrap_or_default();
            let refs: Vec<String> = pins
                .iter()
                .map(|p| match p["contact"].as_str() {
                    Some(c) => format!("{}:{}/{c}", text(p, "reference"), text(p, "pin")),
                    None => {
                        // 端子番号があれば、帳票と同じ番号で書く
                        let pin = if p["terminal"].is_string() { "terminal" } else { "pin" };
                        format!("{}:{}", text(p, "reference"), text(p, pin))
                    }
                })
                .collect();
            vec![
                text(net, "name"),
                pins.len().to_string(),
                net["wire_ids"]
                    .as_array()
                    .map(|a| a.len())
                    .unwrap_or(0)
                    .to_string(),
                refs.join(", "),
            ]
        })
        .collect();
    let headers = [
        lang.pick("ネット", "Net"),
        lang.pick("ピン", "Pins"),
        lang.pick("配線", "Wires"),
        lang.pick("接続", "Connections"),
    ];
    let (n, body) = (nets.len(), table(&headers, &rows));
    tr!(lang, "ネット数: {n}\n\n{body}", "Nets: {n}\n\n{body}")
}

/// ネットの接続順 (`POST /net-order`)。
pub fn net_order_in(lang: Lang, view: &Value) -> String {
    let rows: Vec<Vec<String>> = view["terminals"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, t)| vec![(i + 1).to_string(), text(t, "text"), text(t, lang.pick("part_ja", "part")), format!("{} · {}", t["sheet"], text(t, "zone"))])
        .collect();
    let order = if view["custom"].as_bool() == Some(true) {
        lang.pick("指定した順", "set order")
    } else {
        lang.pick("図面の順", "drawing order")
    };
    let headers = [
        lang.pick("順序", "Order"),
        lang.pick("端子", "Terminal"),
        lang.pick("部品", "Part"),
        lang.pick("シート・位置", "Sheet / position"),
    ];
    let (body, list) = (table(&headers, &rows), connections_in(lang, view));
    tr!(lang, "順序: {order}\n\n{body}\n\n{list}", "Order: {order}\n\n{body}\n\n{list}")
}

/// 接続の一覧 (`GET /connections`)。
pub fn connections_in(lang: Lang, list: &Value) -> String {
    let rows: Vec<Vec<String>> = list["connections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let join = |key: &str| {
                let items = c[key].as_array().cloned().unwrap_or_default();
                items.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect::<Vec<_>>().join("/")
            };
            let end = |key: &str| {
                let treatment = &c[key]["treatment"];
                let kind = match treatment["kind"].as_str() {
                    Some("none") => lang.pick("なし", "None"),
                    Some("ferrule") => lang.pick("棒端子", "Ferrule"),
                    Some("twin_ferrule") => lang.pick("棒端子 (2線用)", "Twin ferrule"),
                    Some("ring") => lang.pick("丸形端子", "Ring terminal"),
                    Some("fork") => lang.pick("Y形端子", "Fork terminal"),
                    Some("pin") => lang.pick("ピン端子", "Pin terminal"),
                    Some("other") => lang.pick("その他", "Other"),
                    _ => "",
                };
                [kind, &text(treatment, "part_no")].join(" ").trim().to_string()
            };
            let length = c["length_m"].as_f64().map(|m| format!("{m:.2}")).unwrap_or_default();
            vec![text(c, "from"), text(c, "to"), join("colors"), join("sqs"), join("cores"), length, end("from_end"), end("to_end")]
        })
        .collect();
    let mut out = match rows.is_empty() {
        true => lang.pick("接続がありません。", "There are no connections.").to_string(),
        false => {
            let headers = [
                "From",
                "To",
                lang.pick("線色", "Wire color"),
                "sq",
                lang.pick("芯", "Core"),
                lang.pick("長さ m", "Length m"),
                lang.pick("From端末処理", "From end treatment"),
                lang.pick("To端末処理", "To end treatment"),
            ];
            let (n, body) = (rows.len(), table(&headers, &rows));
            tr!(lang, "接続数: {n}\n\n{body}", "Connections: {n}\n\n{body}")
        }
    };
    let orphans = list["orphans"].as_array().map(Vec::len).unwrap_or(0);
    if orphans > 0 {
        out.push_str(&tr!(lang, "\n\n接続がないデータ: {orphans} 件", "\n\nData without a connection: {orphans}"));
    }
    out
}

/// Patch配列から (最終revision, op総数) を取る。
fn patches_summary(patches: &Value) -> Option<(String, usize)> {
    let arr = patches.as_array()?;
    let last = arr.last()?;
    let ops = arr
        .iter()
        .map(|p| p["ops"].as_array().map(|a| a.len()).unwrap_or(0))
        .sum();
    Some((text(last, "revision"), ops))
}

/// `madake exec`
pub fn exec_result_in(lang: Lang, command_count: usize, patches: &Value) -> String {
    match patches_summary(patches) {
        Some((revision, ops)) => match lang {
            Lang::Ja => format!("{command_count} 件のコマンドを実行しました (revision {revision}, 変更 {ops} 件)"),
            Lang::En => format!(
                "Ran {} (revision {revision}, {})",
                counted(command_count as u64, "command", "commands"),
                counted(ops as u64, "change", "changes")
            ),
        },
        None => match lang {
            Lang::Ja => format!("{command_count} 件のコマンドを実行しました (変更なし)"),
            Lang::En => format!("Ran {} (no changes)", counted(command_count as u64, "command", "commands")),
        },
    }
}

/// Patch配列にある、種類が `kind` の変更の数。
fn ops_of(patches: &Value, kind: &str) -> usize {
    let ops = patches.as_array().into_iter().flatten().filter_map(|p| p["ops"].as_array()).flatten();
    ops.filter(|op| op["op"] == kind).count()
}

/// `madake renumber` (Patch配列)。付いていた番号を変えたときは、前後の番号をすべて並べる。
pub fn renumbered_in(lang: Lang, patches: &Value) -> String {
    let revision = match patches_summary(patches) {
        Some((_, 0)) | None => {
            return lang
                .pick(
                    "線番の変更はありません (対象のネットは全て採番済みです)",
                    "No wire numbers changed (every target net already has a number).",
                )
                .to_string()
        }
        Some((revision, _)) => revision,
    };
    let wires = ops_of(patches, "entity_upserted");
    // 接続ごとの採番は番号を接続の表に書くため、配線の変更が無いことがある。
    let written = match lang {
        _ if wires == 0 => String::new(),
        Lang::Ja => format!(", 線番を書いた配線 {wires} 本"),
        Lang::En => format!(", wrote numbers to {}", counted(wires as u64, "wire", "wires")),
    };
    let mut out = tr!(lang, "線番を採番しました (revision {revision}{written})", "Assigned wire numbers (revision {revision}{written})");
    let reports = || patches.as_array().into_iter().flatten().map(|p| &p["renumbered"]);
    let changed: Vec<String> = reports()
        .filter_map(|r| r["changed"].as_array())
        .flatten()
        .map(|c| format!("{} -> {}", text(c, "old"), text(c, "new")))
        .collect();
    if !changed.is_empty() {
        let (n, list) = (changed.len(), changed.join(", "));
        out.push_str(&tr!(lang, "\n変更した既存の線番 {n} 件: {list}", "\nExisting wire numbers changed ({n}): {list}"));
    }
    let others: Vec<&str> =
        reports().filter_map(|r| r["other_sheets"].as_array()).flatten().filter_map(Value::as_str).collect();
    if !others.is_empty() {
        let list = others.join(", ");
        out.push_str(&tr!(lang, "\n線番を書いたほかのシート: {list}", "\nOther sheets with new numbers: {list}"));
    }
    out
}

/// `madake potentials`
pub fn potentials_in(lang: Lang, value: &Value) -> String {
    let word = |v: &Value, pairs: &[(&str, &str)]| {
        pairs.iter().find(|(key, _)| v.as_str() == Some(key)).map_or("-", |p| p.1).to_string()
    };
    let nets = value["nets"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<String> = nets
        .iter()
        .map(|n| {
            let kind = if n["conflicted"].as_bool() == Some(true) {
                lang.pick("不一致", "Mismatch").to_string()
            } else {
                word(
                    &n["kind"],
                    &[
                        ("dc", lang.pick("直流", "DC")),
                        ("ac", lang.pick("交流", "AC")),
                        ("pe", lang.pick("保護接地", "Protective earth")),
                        ("signal", lang.pick("信号", "Signal")),
                        ("unknown", lang.pick("不明", "Unknown")),
                    ],
                )
            };
            let pole = word(&n["pole"], &[("plus", "+"), ("minus", "−"), ("l", "L"), ("l1", "L1"), ("l2", "L2"), ("l3", "L3"), ("n", "N")]);
            let volts = n["nominal_v"].as_f64().map_or_else(|| "-".into(), |v| format!("{v} V"));
            let system = word(
                &n["system"],
                &[("dc", lang.pick("直流", "DC")), ("ac1", lang.pick("単相", "Single-phase")), ("ac3", lang.pick("三相", "Three-phase"))],
            );
            let origin = word(
                &n["origin"],
                &[
                    ("entered", lang.pick("指定", "Entered")),
                    ("supply", lang.pick("電源", "Supply")),
                    ("followed", lang.pick("引き継ぎ", "Carried over")),
                    ("unknown", "-"),
                ],
            );
            let supplies: Vec<&str> = n["supplies"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let name = n["name"].as_str().unwrap_or_default();
            format!("{name}\t{kind}\t{pole}\t{volts}\t{system}\t{origin}\t{}", supplies.join(","))
        })
        .collect();
    if out.is_empty() {
        out.push(lang.pick("ネットがありません。", "There are no nets.").into());
    }
    let conflicts = value["conflicts"].as_array().into_iter().flatten();
    out.extend(conflicts.filter_map(|d| d["message"].as_str()).map(str::to_string));
    out.join("\n")
}

/// `madake wire-numbers`
pub fn wire_numbers_in(lang: Lang, list: &Value) -> String {
    let rows = list.as_array().cloned().unwrap_or_default();
    if rows.is_empty() {
        return lang.pick("線番がありません。", "There are no wire numbers.").to_string();
    }
    let lines: Vec<String> = rows
        .iter()
        .map(|r| {
            let state = match r["state"].as_str() {
                Some("auto") => lang.pick("自動", "auto"),
                Some("issued") => lang.pick("確定", "issued"),
                _ => lang.pick("手動", "manual"),
            };
            let connections = match r["connections"].as_u64().unwrap_or(0) {
                0 => String::new(),
                n => tr!(lang, "  接続 {n} 件", "  connections {n}"),
            };
            let (number, wires) = (text(r, "text"), r["wires"].as_u64().unwrap_or(0));
            tr!(lang, "{number:<12} {state}  配線 {wires} 本{connections}", "{number:<12} {state:<6}  wires {wires}{connections}")
        })
        .collect();
    let (n, lines) = (rows.len(), lines.join("\n"));
    tr!(lang, "線番: {n}件\n\n{lines}", "Wire numbers: {n}\n\n{lines}")
}

/// `madake wire-number-state` (Patch配列)
pub fn wire_number_state_in(lang: Lang, patches: &Value, count: usize, state: &str) -> String {
    let changed = ops_of(patches, "wire_number_upserted");
    match patches_summary(patches) {
        Some((revision, _)) if changed > 0 => match lang {
            Lang::Ja => format!("線番 {changed} 件の状態を{state}にしました (revision {revision})"),
            Lang::En => format!("Set {} to {state} (revision {revision})", counted(changed as u64, "wire number", "wire numbers")),
        },
        _ => match lang {
            Lang::Ja => format!("線番 {count} 件の状態はすでに{state}です"),
            Lang::En if count == 1 => format!("1 wire number is already {state}."),
            Lang::En => format!("{count} wire numbers are already {state}."),
        },
    }
}

/// `madake draft` (Link APIの返り値)
pub fn draft_in(lang: Lang, result: &Value) -> String {
    let count = |key: &str| result[key].as_u64().unwrap_or(0);
    let names = |key: &str| -> Vec<String> {
        result[key].as_array().cloned().unwrap_or_default().iter().filter_map(|n| n.as_str().map(String::from)).collect()
    };
    let (id, units, pins) = (text(result, "sheet_id"), count("units"), count("pins"));
    let mut out = match lang {
        Lang::Ja => format!("機能シートを作りました (シートID {id})。機器 {units} 個・ピン {pins} 本\n"),
        Lang::En => format!(
            "Created a function sheet (sheet ID {id}) with {} and {}.\n",
            counted(units, "device", "devices"),
            counted(pins, "pin", "pins")
        ),
    };
    let wired = names("wired");
    let n = wired.len();
    out.push_str(&tr!(lang, "配線したネット: {n}\n", "Wired nets: {n}\n"));
    let tagged = result["tagged"].as_array().cloned().unwrap_or_default();
    if !tagged.is_empty() {
        let list: Vec<String> = tagged
            .iter()
            .map(|t| {
                let (net, pins) = (text(t, "net"), t["pins"].as_u64().unwrap_or(0));
                match lang {
                    Lang::Ja => format!("{net} ({pins} ピン)"),
                    Lang::En => format!("{net} ({})", counted(pins, "pin", "pins")),
                }
            })
            .collect();
        let list = list.join(", ");
        out.push_str(&tr!(lang, "札を付けたネット: {list}\n", "Tagged nets: {list}\n"));
    }
    let (power, ground) = (result["marked"]["power"].as_u64().unwrap_or(0), result["marked"]["ground"].as_u64().unwrap_or(0));
    out.push_str(&tr!(lang, "電源の印 {power} 個・接地の印 {ground} 個\n", "Power marks: {power} / earth marks: {ground}\n"));
    let labelled = names("labelled");
    if !labelled.is_empty() {
        let list = labelled.join(", ");
        out.push_str(&tr!(lang, "ラベルでつないだネット: {list}\n", "Nets connected by labels: {list}\n"));
    }
    let skipped = result["skipped_pins"].as_array().cloned().unwrap_or_default();
    if !skipped.is_empty() {
        out.push_str(lang.pick("載せなかったピン:\n", "Pins that were not placed:\n"));
        for s in &skipped {
            out.push_str(&format!("  {}.{} ({})\n", text(s, "reference"), text(s, "pin"), text(s, "reason")));
        }
    }
    let metric = |key: &str| result["metrics"][key].as_u64().unwrap_or(0);
    if result["metrics"].is_object() {
        let (a, b, c, d) = (metric("crossings"), metric("label_overlaps"), metric("symbol_overlaps"), metric("off_grid"));
        out.push_str(&tr!(
            lang,
            "整い具合: 交差 {a} / 文字の重なり {b} / シンボルの重なり {c} / グリッド外 {d}\n",
            "Layout: crossings {a} / text overlaps {b} / symbol overlaps {c} / off grid {d}\n"
        ));
    }
    out.trim_end().to_string()
}

/// `madake draft-check` (Link APIの返り値)
pub fn draft_check_in(lang: Lang, result: &Value) -> String {
    let count = |key: &str| result[key].as_u64().unwrap_or(0);
    let ok = result["ok"].as_bool().unwrap_or(false);
    let (total, matched) = (count("source_nets"), count("matched"));
    let verdict = if ok { lang.pick("合っています", "Match") } else { lang.pick("合っていません", "Mismatch") };
    let mut out = tr!(lang, "{verdict}: 元のネット {total} 本のうち {matched} 本が一致\n", "{verdict}: source nets {total}, matched {matched}\n");
    let pins = |key: &str, label: &str, out: &mut String| {
        let list = result[key].as_array().cloned().unwrap_or_default();
        if !list.is_empty() {
            out.push_str(&format!("{label}:\n"));
            for p in &list {
                let net = text(p, "source_net");
                let net = if net.is_empty() { String::new() } else { tr!(lang, " (元のネット {net})", " (source net {net})") };
                out.push_str(&format!("  {}.{}{}\n", text(p, "reference"), text(p, "pin"), net));
            }
        }
    };
    pins("missing_pins", lang.pick("どのシートにも無いピン", "Pins on no sheet"), &mut out);
    pins("extra_pins", lang.pick("元の図に無いピン", "Pins not in the source drawing"), &mut out);
    let split = result["split"].as_array().cloned().unwrap_or_default();
    if !split.is_empty() {
        out.push_str(lang.pick("つながりが分かれたネット:\n", "Split nets:\n"));
        for s in &split {
            let parts: Vec<String> = s["parts"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|p| {
                    let pins: Vec<String> = p.as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect();
                    format!("[{}]", pins.join(" "))
                })
                .collect();
            out.push_str(&format!("  {}: {}\n", text(s, "source_net"), parts.join(" / ")));
        }
    }
    let merged = result["merged"].as_array().cloned().unwrap_or_default();
    if !merged.is_empty() {
        out.push_str(lang.pick("つながってしまったネット:\n", "Merged nets:\n"));
        for m in &merged {
            let join = |key: &str| -> String {
                m[key].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>().join(", ")
            };
            let (nets, pins) = (join("source_nets"), join("pins"));
            out.push_str(&tr!(lang, "  {nets} (ピン {pins})\n", "  {nets} (pins {pins})\n"));
        }
    }
    let outside = result["tags_outside"].as_array().cloned().unwrap_or_default();
    if !outside.is_empty() {
        out.push_str(lang.pick("図枠からはみ出した札:\n", "Tags outside the drawing frame:\n"));
        for t in &outside {
            let excess = t["excess_mm"].as_f64().unwrap_or(0.0);
            let (sheet, net) = (text(t, "sheet"), text(t, "net"));
            out.push_str(&tr!(lang, "  {sheet} の {net} ({excess:.1} mm)\n", "  {sheet}: {net} ({excess:.1} mm)\n"));
        }
    }
    out.trim_end().to_string()
}

/// `madake arrange` (Link APIの返り値)
pub fn arrange_in(lang: Lang, result: &Value) -> String {
    let count = |key: &str| result[key].as_u64().unwrap_or(0);
    let routed = result["routed"].as_array().cloned().unwrap_or_default();
    let (moved, columns, rows, n) = (count("moved"), count("columns"), count("rows"), routed.len());
    let mut out = match lang {
        Lang::Ja => format!("{moved} 単位を動かしました ({columns} 列 x {rows} 行)。引き直したネット: {n}\n"),
        Lang::En => format!(
            "Moved {} ({} x {}). Rerouted nets: {n}\n",
            counted(moved, "unit", "units"),
            counted(columns, "column", "columns"),
            counted(rows, "row", "rows")
        ),
    };
    let labelled = result["labelled"].as_array().cloned().unwrap_or_default();
    if !labelled.is_empty() {
        out.push_str(lang.pick("ラベルでつないだかたまり:\n", "Clusters connected by labels:\n"));
        for l in &labelled {
            out.push_str(&format!("  {} -> {}\n", text(l, "net"), text(l, "label")));
        }
    }
    let kept: Vec<String> =
        result["kept_shape"].as_array().cloned().unwrap_or_default().iter().filter_map(|n| n.as_str().map(String::from)).collect();
    if !kept.is_empty() {
        let list = kept.join(", ");
        out.push_str(&tr!(lang, "元の形のまま伸び縮みさせたネット: {list}\n", "Nets stretched without changing their shape: {list}\n"));
    }
    let metric = |side: &str, key: &str| result[side][key].as_u64().unwrap_or(0);
    if result["before"].is_object() && result["after"].is_object() {
        out.push_str(&format!(
            "{}: {} {} → {} / {} {} → {} / {} {} → {} / {} {} → {}\n",
            lang.pick("整い具合 (前 → 後)", "Layout (before → after)"),
            lang.pick("交差", "crossings"),
            metric("before", "crossings"),
            metric("after", "crossings"),
            lang.pick("文字の重なり", "text overlaps"),
            metric("before", "label_overlaps"),
            metric("after", "label_overlaps"),
            lang.pick("シンボルの重なり", "symbol overlaps"),
            metric("before", "symbol_overlaps"),
            metric("after", "symbol_overlaps"),
            lang.pick("グリッド外", "off grid"),
            metric("before", "off_grid"),
            metric("after", "off_grid"),
        ));
    }
    let len = &result["wire_length_mm"];
    if len.is_object() {
        out.push_str(&format!(
            "{}: {} mm → {} mm\n",
            lang.pick("配線長の合計 (前 → 後)", "Total wire length (before → after)"),
            len["before"].as_f64().unwrap_or(0.0),
            len["after"].as_f64().unwrap_or(0.0)
        ));
    }
    let size = &result["size_mm"];
    if size.is_object() {
        let dim = |side: &str, i: usize| size[side][i].as_f64().unwrap_or(0.0);
        out.push_str(&format!(
            "{}: {} x {} mm → {} x {} mm\n",
            lang.pick("大きさ (前 → 後)", "Size (before → after)"),
            dim("before", 0),
            dim("before", 1),
            dim("after", 0),
            dim("after", 1)
        ));
    }
    out.trim_end().to_string()
}

/// `madake reroute` (Link APIの返り値)
pub fn reroute_in(lang: Lang, result: &Value) -> String {
    let rerouted = result["rerouted"].as_array().cloned().unwrap_or_default();
    let names: Vec<String> = rerouted.iter().filter_map(|n| n.as_str().map(String::from)).collect();
    let mut out = if names.is_empty() {
        lang.pick("引き直したネットはありません\n", "No nets were rerouted.\n").to_string()
    } else {
        let (n, list) = (names.len(), names.join(", "));
        match lang {
            Lang::Ja => format!("{n} ネットを引き直しました: {list}\n"),
            Lang::En => format!("Rerouted {}: {list}\n", counted(n as u64, "net", "nets")),
        }
    };
    let metric = |side: &str, key: &str| result[side][key].as_u64().unwrap_or(0);
    if result["before"].is_object() && result["after"].is_object() {
        out.push_str(&format!(
            "{}: {} {} → {} / {} {} → {} / {} {} → {} / {} {} → {}\n",
            lang.pick("整い具合 (前 → 後)", "Layout (before → after)"),
            lang.pick("交差", "crossings"),
            metric("before", "crossings"),
            metric("after", "crossings"),
            lang.pick("文字の重なり", "text overlaps"),
            metric("before", "label_overlaps"),
            metric("after", "label_overlaps"),
            lang.pick("シンボルの重なり", "symbol overlaps"),
            metric("before", "symbol_overlaps"),
            metric("after", "symbol_overlaps"),
            lang.pick("グリッド外", "off grid"),
            metric("before", "off_grid"),
            metric("after", "off_grid"),
        ));
    }
    let len = &result["wire_length_mm"];
    if len.is_object() {
        out.push_str(&format!(
            "{}: {} mm → {} mm\n",
            lang.pick("配線長の合計 (前 → 後)", "Total wire length (before → after)"),
            len["before"].as_f64().unwrap_or(0.0),
            len["after"].as_f64().unwrap_or(0.0)
        ));
    }
    let unchanged = result["unchanged"].as_array().cloned().unwrap_or_default();
    if !unchanged.is_empty() {
        out.push_str(lang.pick("そのままのネット:\n", "Unchanged nets:\n"));
        for u in &unchanged {
            out.push_str(&format!("  {}  {}\n", text(u, "net"), text(u, "reason")));
        }
    }
    out.trim_end().to_string()
}

/// `madake undo` / `madake redo` (Patch or null)
pub fn history_result_in(lang: Lang, patch: &Value, done: &str, empty: &str) -> String {
    if patch.is_null() {
        return empty.to_string();
    }
    let (revision, ops) = (text(patch, "revision"), patch["ops"].as_array().map(|a| a.len()).unwrap_or(0));
    match lang {
        Lang::Ja => format!("{done} (revision {revision}, 変更 {ops} 件)"),
        Lang::En => format!("{done} (revision {revision}, {})", counted(ops as u64, "change", "changes")),
    }
}

fn written_path(lang: Lang, result: &Value) -> String {
    match result["written"].as_str() {
        Some(p) => p.to_string(),
        None => lang.pick("(不明)", "(unknown)").to_string(),
    }
}

/// `madake save`
pub fn saved_in(lang: Lang, result: &Value) -> String {
    let path = written_path(lang, result);
    tr!(lang, "保存しました: {path}", "Saved: {path}")
}

/// `madake open`
pub fn opened_in(lang: Lang, patch: &Value, path: &str) -> String {
    let revision = text(patch, "revision");
    let mut out = tr!(lang, "読み込みました: {path} (revision {revision})", "Opened: {path} (revision {revision})");
    for note in patch["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        out.push_str(&tr!(lang, "\n注意: {note}", "\nNote: {note}"));
    }
    out
}

/// `madake export ...`。ページ数を返すエクスポート (一括PDF) では枚数も添える。
pub fn exported_in(lang: Lang, kind: ExportKind, result: &Value) -> String {
    let pages = match result["pages"].as_u64() {
        Some(n) => format!(" ({})", ReportFormat::Pdf.counted(n, lang)),
        None => String::new(),
    };
    let (label, path) = (kind.label_in(lang), written_path(lang, result));
    let mut out = tr!(lang, "{label} を書き出しました: {path}{pages}", "Exported {label}: {path}{pages}");
    // DXF / KiCadは種別ごとの件数と、出せなかった種別を返す (無い形式では何も足さない)
    let report = &result["report"];
    if let Some(counts) = report["counts"].as_object() {
        let counts: Vec<String> = counts
            .iter()
            .map(|(kind, n)| format!("{kind} {}", n.as_u64().unwrap_or(0)))
            .collect();
        if !counts.is_empty() {
            let list = counts.join(" / ");
            out.push_str(&tr!(lang, "\n内容: {list}", "\nContents: {list}"));
        }
    }
    for skipped in report["skipped"].as_array().cloned().unwrap_or_default() {
        let item = skipped.as_str().unwrap_or("");
        out.push_str(&tr!(lang, "\n⚠ 出せなかったもの: {item}", "\n⚠ Not exported: {item}"));
    }
    out
}

/// `madake export <帳票>`。件数の単位はCSVなら行、PDFならページ。
pub fn exported_report_in(lang: Lang, kind: ExportKind, format: ReportFormat, result: &Value) -> String {
    let count = match result["count"].as_u64() {
        Some(n) => format!(" ({})", format.counted(n, lang)),
        None => String::new(),
    };
    let (label, kind_name, path) = (kind.label_in(lang), format.as_json().to_uppercase(), written_path(lang, result));
    tr!(lang, "{label} を{kind_name}で書き出しました: {path}{count}", "Exported {label} as {kind_name}: {path}{count}")
}

/// `madake terminals`
pub fn terminals_in(lang: Lang, list: &Value) -> String {
    let blocks = list.as_array().cloned().unwrap_or_default();
    if blocks.is_empty() {
        return lang.pick("端子台がありません。", "There are no terminal blocks.").to_string();
    }
    let rows: Vec<Vec<String>> = blocks
        .iter()
        .map(|b| {
            // 極数と端子数は多段端子台 (G6) で食い違うので、極数と段数を別々に出す
            let levels = b.get("levels").and_then(|v| v.as_u64()).unwrap_or(1);
            vec![
                text(b, "reference"),
                match lang {
                    Lang::Ja => format!("{}極", text(b, "poles")),
                    Lang::En => text(b, "poles"),
                },
                match lang {
                    _ if levels <= 1 => String::new(),
                    Lang::Ja => format!("{levels}段"),
                    Lang::En => levels.to_string(),
                },
                text(b, "value"),
                text(b, "jumpers"),
                text(b, "sheet_name"),
                text(b, "entity_id"),
            ]
        })
        .collect();
    let headers = [
        lang.pick("参照記号", "Reference"),
        lang.pick("極数", "Poles"),
        lang.pick("段数", "Levels"),
        lang.pick("型番", "Part number"),
        lang.pick("ジャンパ", "Jumpers"),
        lang.pick("シート", "Sheet"),
        "entity id",
    ];
    let (n, body) = (blocks.len(), table(&headers, &rows));
    tr!(lang, "端子台: {n} 台\n\n{body}", "Terminal blocks: {n}\n\n{body}")
}

/// 日本語の出力を確かめるテスト用の、言語を省いた呼び方。
#[cfg(test)]
mod japanese {
    use super::*;

    macro_rules! japanese {
        ($($name:ident => $inner:ident($($arg:ident: $ty:ty),*);)*) => {
            $(pub fn $name($($arg: $ty),*) -> String { $inner(Lang::Ja, $($arg),*) })*
        };
    }
    japanese! {
        status => status_in(health: &Value, snapshot: &Value, port: u16);
        project => project_in(snapshot: &Value);
        netlist => netlist_in(nets: &Value);
        sim_op => sim_op_in(result: &Value);
        verification => verification_in(report: &Value);
        potentials => potentials_in(value: &Value);
        arrange => arrange_in(result: &Value);
        exec_result => exec_result_in(command_count: usize, patches: &Value);
        history_result => history_result_in(patch: &Value, done: &str, empty: &str);
        saved => saved_in(result: &Value);
        opened => opened_in(patch: &Value, path: &str);
        exported => exported_in(kind: ExportKind, result: &Value);
        exported_report => exported_report_in(kind: ExportKind, format: ReportFormat, result: &Value);
        terminals => terminals_in(list: &Value);
    }
}
#[cfg(test)]
use japanese::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The arrange summary lists labelled clusters and the size before and after.
    /// 並べ直しの要約は、ラベルでつないだかたまりと前後の大きさを書く。
    #[test]
    fn arrange_summary_lists_labels_and_size() {
        let out = arrange(&json!({
            "moved": 3, "columns": 2, "rows": 2, "routed": ["N1"],
            "labelled": [{"net": "N2", "label": "ARR_1"}],
            "size_mm": {"before": [100.0, 50.0], "after": [120.0, 60.0]},
        }));
        assert!(out.contains("N2 -> ARR_1"), "{out}");
        assert!(out.contains("100 x 50 mm → 120 x 60 mm"), "{out}");
        assert!(out.contains("3 単位") && out.contains("2 列 x 2 行"), "{out}");
    }

    /// The arrange summary lists the nets that kept their wire shape in one line, and omits the line when there are none.
    /// 並べ直しの要約は、元の形のまま伸び縮みさせたネットを1行で書き、無ければその行は出さない。
    #[test]
    fn arrange_summary_lists_nets_kept_in_shape() {
        let out = arrange(&json!({"moved": 1, "columns": 1, "rows": 1, "routed": [], "kept_shape": ["N1", "N3"]}));
        assert!(out.contains("元の形のまま伸び縮みさせたネット: N1, N3"), "{out}");
        let none = arrange(&json!({"moved": 1, "columns": 1, "rows": 1, "routed": [], "kept_shape": []}));
        assert!(!none.contains("伸び縮み"), "{none}");
    }

    fn sample_snapshot() -> Value {
        json!({
            "revision": 12,
            "can_undo": true,
            "can_redo": false,
            "project": {
                "format_version": 1,
                "name": "サンプル図面",
                "wire_parts": [{ "part_no": "SAMPLE0001", "color": "水色", "sq": 0.3, "note": "" }],
                "sheets": [
                    {
                        "id": "2f4e0b9a-0000-4000-8000-000000000001",
                        "name": "Sheet1",
                        "size": "A3",
                        "orientation": "Landscape",
                        "entities": {
                            "a": { "kind": "symbol", "id": "a", "reference": "K1" },
                            "b": { "kind": "wire", "id": "b" },
                            "c": { "kind": "wire", "id": "c" }
                        }
                    },
                    {
                        "id": "2f4e0b9a-0000-4000-8000-000000000002",
                        "name": "電源系統",
                        "size": "A4",
                        "orientation": "Portrait",
                        "entities": {}
                    }
                ]
            }
        })
    }

    fn sample_netlist() -> Value {
        json!([
            {
                "name": "N001",
                "pins": [
                    { "reference": "K1", "entity_id": "a", "pin": "A1" },
                    { "reference": "F2", "entity_id": "b", "pin": "2" }
                ],
                "wire_ids": ["w1"]
            },
            { "name": "GND", "pins": [], "wire_ids": ["w2", "w3"] }
        ])
    }

    /// Display width counts full-width (Japanese) characters as two columns for correct table alignment.
    /// 表示幅は全角文字を2桁として数え、表の桁揃えを正しくする。
    #[test]
    fn disp_width_counts_fullwidth_as_two() {
        assert_eq!(disp_width("abc"), 3);
        assert_eq!(disp_width("シート"), 6);
        assert_eq!(disp_width("K1相"), 4);
    }

    /// Padding is based on display width, so Japanese and ASCII cells align.
    /// パディングは表示幅基準で、日本語とASCIIのセルが揃う。
    #[test]
    fn pad_uses_display_width() {
        assert_eq!(pad("abc", 5), "abc  ");
        assert_eq!(pad("シート", 8), "シート  ");
        // 既に幅を超えている場合は切り詰めない
        assert_eq!(pad("abcdef", 3), "abcdef");
    }

    /// Tables align columns to the widest cell.
    /// 表は最も広いセルに合わせて列を揃える。
    #[test]
    fn table_aligns_columns() {
        let out = table(
            &["名前", "数"],
            &[
                vec!["Sheet1".into(), "3".into()],
                vec!["電源系統".into(), "12".into()],
            ],
        );
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3);
        // 最終列の開始表示位置がヘッダ・全データ行で揃う
        let last_col_offset = |line: &str| {
            let idx = line.rfind(' ').map(|i| i + 1).unwrap_or(0);
            disp_width(&line[..idx])
        };
        assert_eq!(last_col_offset(lines[0]), 10); // 「電源系統」(8) + ガター(2)
        assert_eq!(last_col_offset(lines[1]), 10);
        assert_eq!(last_col_offset(lines[2]), 10);
        assert!(lines[1].contains("Sheet1"));
        // 末尾に余分な空白を残さない
        assert!(lines.iter().all(|l| !l.ends_with(' ')));
    }

    /// madake status shows the open drawing's file and whether it has unsaved changes.
    /// madake statusは、開いている図面のファイルと未保存の変更があるかを表示する。
    #[test]
    fn status_shows_the_file_and_unsaved_changes() {
        let health = serde_json::json!({ "file": { "path": "/work/a.mdkproj", "unsaved": true } });
        let out = status(&health, &sample_snapshot(), 9310);
        assert!(out.contains("/work/a.mdkproj"), "{out}");
        assert!(out.lines().any(|l| l.starts_with("未保存の変更") && l.ends_with("あり")), "{out}");
        let health = serde_json::json!({ "file": { "path": null, "unsaved": false } });
        let out = status(&health, &sample_snapshot(), 9310);
        assert!(out.contains("(保存先なし)"), "{out}");
        assert!(out.lines().any(|l| l.starts_with("未保存の変更") && l.ends_with("なし")), "{out}");
    }

    /// madake status output summarizes the endpoint and the document (sheets, entities).
    /// madake statusの出力は接続先とドキュメント(シート・要素数)を要約する。
    #[test]
    fn status_summarizes_connection_and_document() {
        let health = json!({ "name": "MadakeCAD Link API", "version": 1 });
        let out = status(&health, &sample_snapshot(), 9310);
        assert!(out.contains("127.0.0.1:9310"));
        assert!(out.contains("MadakeCAD Link API"));
        assert!(out.contains("サンプル図面"));
        assert!(out.contains("12")); // revision
        assert!(out.contains("Sheet1"));
        assert!(out.contains("3")); // エンティティ総数
        assert!(out.contains("可 / 不可")); // undo可 / redo不可
    }

    /// madake project lists each sheet with its entity count.
    /// madake projectは各シートを要素数付きで一覧する。
    #[test]
    fn project_lists_sheets_with_entity_counts() {
        let out = project(&sample_snapshot());
        assert!(out.contains("サンプル図面"));
        assert!(out.contains("2f4e0b9a-0000-4000-8000-000000000001"));
        assert!(out.contains("Sheet1"));
        assert!(out.contains("電源系統"));
        assert!(out.contains("A3"));
        assert!(out.contains("SAMPLE0001"));
        // Sheet1: シンボル1 / 配線2
        let row = out
            .lines()
            .find(|l| l.contains("Sheet1"))
            .expect("Sheet1の行");
        let cols: Vec<&str> = row.split_whitespace().collect();
        assert_eq!(cols[cols.len() - 5], "1"); // symbol
        assert_eq!(cols[cols.len() - 4], "2"); // wire
    }

    /// madake netlist renders a table of nets with their pin references (K1:2 style).
    /// madake netlistはネットの表をピン参照(K1:2形式)付きで描画する。
    #[test]
    fn netlist_renders_table_with_pin_references() {
        let out = netlist(&sample_netlist());
        assert!(out.contains("ネット数: 2"));
        let row = out.lines().find(|l| l.contains("N001")).expect("N001の行");
        assert!(row.contains("K1:A1"));
        assert!(row.contains("F2:2"));
        let gnd = out.lines().find(|l| l.contains("GND")).expect("GNDの行");
        assert!(gnd.contains('2')); // wire_ids 2本
    }

    /// madake netlist prints the terminal number of a relay contact instead of the symbol pin.
    /// madake netlistは、リレーの接点をシンボルのピン番号ではなく端子番号で表示する。
    #[test]
    fn netlist_prints_the_terminal_number() {
        let nets = json!([{"name": "N1", "wire_ids": [], "pins": [{"reference": "K1", "pin": "1", "terminal": "13"}]}]);
        assert!(netlist(&nets).contains("K1:13"), "{}", netlist(&nets));
    }

    /// An empty netlist prints a friendly message instead of an empty table.
    /// ネットが無い場合は空の表ではなく分かりやすいメッセージを出す。
    #[test]
    fn netlist_handles_empty() {
        assert!(netlist(&json!([])).contains("ネットがありません"));
    }

    /// madake exec reports how many commands ran and the resulting revision.
    /// madake execは実行したコマンド数と結果のrevisionを報告する。
    #[test]
    fn exec_result_reports_revision_and_op_count() {
        let patches = json!([
            { "revision": 14, "ops": [{ "op": "entity_upserted" }] },
            { "revision": 15, "ops": [{ "op": "entity_upserted" }, { "op": "entity_removed" }] }
        ]);
        let out = exec_result(2, &patches);
        assert!(out.contains("2 件"));
        assert!(out.contains("revision 15"));
        assert!(out.contains("3")); // 変更op合計
    }

    /// Undo/redo formatting handles the 'nothing to do' (null patch) case.
    /// undo/redoの整形は「対象なし」(nullパッチ)の場合を扱う。
    #[test]
    fn history_result_handles_null_patch() {
        let out = history_result(
            &Value::Null,
            "元に戻しました",
            "元に戻せる操作がありません。",
        );
        assert_eq!(out, "元に戻せる操作がありません。");
    }

    /// Undo/redo formatting reports the revision and change count.
    /// undo/redoの整形はrevisionと変更件数を報告する。
    #[test]
    fn history_result_reports_revision() {
        let patch = json!({ "revision": 11, "ops": [{ "op": "entity_removed" }] });
        let out = history_result(&patch, "元に戻しました", "元に戻せる操作がありません。");
        assert!(out.starts_with("元に戻しました"));
        assert!(out.contains("revision 11"));
    }

    /// Save/export messages include the written file path.
    /// 保存・エクスポートのメッセージには書き出したパスが含まれる。
    #[test]
    fn saved_and_exported_report_written_path() {
        let res = json!({ "written": "/tmp/a.mdkproj" });
        assert!(saved(&res).contains("/tmp/a.mdkproj"));
        let svg = json!({ "written": "/tmp/a.svg" });
        let out = exported(ExportKind::Svg, &svg);
        assert!(out.contains("SVG"));
        assert!(out.contains("/tmp/a.svg"));
        let wl = json!({ "written": "/tmp/w.csv" });
        assert!(exported(ExportKind::WireList, &wl).contains("電線リスト"));
    }

    /// A report export message names the report, the format and how much was written (CSV rows / PDF pages).
    /// 帳票の書き出しメッセージは帳票名・形式・分量(CSVは行数、PDFはページ数)を伝える。
    #[test]
    fn exported_report_reports_format_and_count() {
        let csv = json!({ "written": "/tmp/tb.csv", "count": 12 });
        let out = exported_report(ExportKind::TerminalChart, ReportFormat::Csv, &csv);
        assert!(out.contains("端子台チャート"), "{out}");
        assert!(out.contains("CSV"), "{out}");
        assert!(out.contains("/tmp/tb.csv"), "{out}");
        assert!(out.contains("12 行"), "{out}");

        let pdf = json!({ "written": "/tmp/tb.pdf", "count": 2 });
        let out = exported_report(ExportKind::TerminalDiagram, ReportFormat::Pdf, &pdf);
        assert!(out.contains("端子接続図"), "{out}");
        assert!(out.contains("2 ページ"), "{out}");
    }

    /// madake terminals lists every terminal block with its pole count, jumpers, sheet and entity id.
    /// madake terminalsは端子台を極数・ジャンパ・シート・entity id付きで一覧する。
    #[test]
    fn terminals_lists_blocks_with_poles_and_jumpers() {
        let list = json!([
            {
                "entity_id": "2f4e0b9a-0000-4000-8000-000000000009",
                "sheet_id": "2f4e0b9a-0000-4000-8000-000000000001",
                "sheet_name": "Sheet1",
                "reference": "TB1",
                "value": "TB-4P",
                "terminal_count": 4,
                "poles": 4,
                "levels": 1,
                "jumpers": "1-2"
            }
        ]);
        let out = terminals(&list);
        assert!(out.contains("端子台: 1 台"), "{out}");
        let row = out.lines().find(|l| l.contains("TB1")).expect("TB1の行");
        assert!(row.contains("4極"), "{row}");
        assert!(row.contains("TB-4P"), "{row}");
        assert!(row.contains("1-2"), "{row}");
        assert!(row.contains("Sheet1"), "{row}");
        assert!(row.contains("2f4e0b9a-0000-4000-8000-000000000009"), "{row}");
    }

    /// madake terminals counts a multi-level terminal block by its poles and names its level count, so a 4-pole 2-level block is not mistaken for an 8-pole one.
    /// madake terminalsは多段端子台を極数で数えて段数を併記するので、4極2段の端子台が8極の端子台に見えることはない。
    #[test]
    fn terminals_shows_a_multilevel_block_as_poles_and_levels() {
        let list = json!([
            {
                "entity_id": "2f4e0b9a-0000-4000-8000-000000000009",
                "sheet_id": "2f4e0b9a-0000-4000-8000-000000000001",
                "sheet_name": "Sheet1",
                "reference": "TB1",
                "value": "TB-4P2L",
                "terminal_count": 8,
                "poles": 4,
                "levels": 2,
                "jumpers": "1a-1b"
            }
        ]);
        let out = terminals(&list);
        let row = out.lines().find(|l| l.contains("TB1")).expect("TB1の行");
        assert!(row.contains("4極"), "{row}");
        assert!(row.contains("2段"), "{row}");
        assert!(!row.contains("8極"), "端子数を極数として出さない: {row}");
    }

    /// An empty terminal list prints a friendly message instead of an empty table.
    /// 端子台が無い場合は空の表ではなく分かりやすいメッセージを出す。
    #[test]
    fn terminals_handles_empty() {
        assert!(terminals(&json!([])).contains("端子台がありません"));
    }

    /// Open messages include the loaded path and resulting revision.
    /// openのメッセージには読み込んだパスと結果のrevisionが含まれる。
    #[test]
    fn opened_reports_path_and_revision() {
        let patch = json!({ "revision": 1, "ops": [{ "op": "project_replaced" }] });
        let out = opened(&patch, "/tmp/a.mdkproj");
        assert!(out.contains("/tmp/a.mdkproj"));
        assert!(out.contains("revision 1"));
    }

    /// madake open prints the notices of the conversion of an older file below the result.
    /// madake open は、古い形式のファイルを変換したときの知らせを結果の下に表示する。
    #[test]
    fn opened_lists_the_conversion_notices() {
        let patch = json!({ "revision": 1, "ops": [], "notes": ["K1 の番号が変わります"] });
        assert!(opened(&patch, "a.mdkproj").ends_with("\n注意: K1 の番号が変わります"));
    }

    /// madake netlist writes a port pin with its contact (39:U3/VBUS).
    /// madake netlist はポートのピンを接点付き (39:U3/VBUS) で書く。
    #[test]
    fn netlist_shows_port_contacts() {
        let nets = json!([{ "name": "N001.VBUS", "pins": [{ "reference": "39", "pin": "U3", "contact": "VBUS" }, { "reference": "R1", "pin": "1" }], "wire_ids": ["w1"] }]);
        let out = netlist(&nets);
        assert!(out.contains("39:U3/VBUS") && out.contains("R1:1"), "{out}");
    }

    /// The simulation summary lists rating findings after the voltages and currents, marking errors, warnings and notes differently.
    /// シミュレーションの要約は、電圧と電流の後に定格超過を並べ、エラー・警告・情報を別の印で示す。
    #[test]
    fn sim_summary_lists_findings() {
        let out = sim_op(&json!({
            "voltage": 24.0, "nets": [], "components": [], "warnings": [],
            "findings": [
                {"code": "sim.wire_ampacity", "severity": "error", "message": "ワイヤ 2sq の許容電流 22A を電流 40.00A が超えています"},
                {"code": "sim.fuse_rating", "severity": "warning", "message": "F1: 電流 8.00A がヒューズ定格 5A を超えています"}
            ]
        }));
        assert!(out.contains("定格超過:"), "{out}");
        assert!(out.contains("✗ [sim.wire_ampacity]"), "{out}");
        assert!(out.contains("⚠ [sim.fuse_rating] F1"), "{out}");
    }

    /// The simulation summary shows no value for a net and a part that were not calculated, and 0.00 V for a net at 0 V.
    /// シミュレーションの要約は、計算していないネットと部品を「なし」とし、0V のネットは 0.00 V と示す。
    #[test]
    fn sim_summary_shows_no_value_for_uncalculated_nets() {
        let out = sim_op(&json!({
            "voltage": 24.0, "warnings": [],
            "nets": [
                {"name": "N", "volts_min": 0.0, "volts_max": 0.0},
                {"name": "U", "volts_min": null, "volts_max": null}
            ],
            "components": [{"reference": "L2", "amps": null, "watts": null}]
        }));
        let line = |name: &str| out.lines().find(|l| l.trim_start().starts_with(name)).unwrap_or_default().to_string();
        assert!(line("N ").ends_with("0.00 V"), "{out}");
        assert!(line("U ").ends_with("なし"), "{out}");
        assert!(line("L2 ").ends_with("なし"), "{out}");
    }

    /// The simulation summary names the operated devices, saying which of them act because their coil is energized.
    /// シミュレーションの要約は、操作した機器を並べ、そのうちコイルの通電で動いたものを示す。
    #[test]
    fn sim_summary_lists_operated_devices() {
        let out = sim_op(&json!({
            "voltage": 24.0, "nets": [], "components": [], "warnings": [],
            "operated": ["K1", "K2"], "auto_operated": ["K2"]
        }));
        assert!(out.contains("操作した機器: K1, K2 (コイルによる動作: K2)"), "{out}");
    }

    /// When every operated device was operated by hand, the summary does not mention coil-driven ones.
    /// 操作した機器がすべて手で指定したものなら、要約はコイルによる動作を書かない。
    #[test]
    fn sim_summary_omits_the_coil_note_without_coil_driven_devices() {
        let out = sim_op(&json!({
            "voltage": 24.0, "nets": [], "components": [], "warnings": [],
            "operated": ["SW1"], "auto_operated": []
        }));
        assert!(out.ends_with("操作した機器: SW1"), "{out}");
    }

    /// The simulation summary ends with the assumptions of the calculation, one per line under a heading.
    /// シミュレーションの要約の最後には、見出しを付けて、計算の前提を1行ずつ示す。
    #[test]
    fn sim_summary_lists_assumptions() {
        let out = sim_op(&json!({
            "voltage": 24.0, "nets": [], "components": [], "warnings": [],
            "assumptions": ["直流だけを計算しています。", "突入電流は計算していません。"]
        }));
        assert!(out.ends_with("計算の前提:\n- 直流だけを計算しています。\n- 突入電流は計算していません。"), "{out}");
    }

    fn report_of(diagnostics: Value, solve: Value) -> Value {
        json!({ "diagnostics": diagnostics, "solve": solve, "assumptions": [] })
    }

    fn info() -> Value {
        json!([{ "severity": "info", "code": "elec.assumptions", "message": "計算の前提: x" }])
    }

    /// A calculated drawing with no findings says there are no problems and that the calculation ran.
    /// 指摘がなく回路計算ができた図面では、問題がないことと計算済みであることを表示します。
    #[test]
    fn verify_says_no_problems_when_calculated() {
        let out = verification(&report_of(json!([]), json!({"state": "solved"})));
        assert_eq!(out, "問題は見つかりませんでした。\n電気検証: 計算済み");
    }

    /// Informational notes are listed but are not counted as problems.
    /// 情報の指摘は一覧に出しますが、問題には数えません。
    #[test]
    fn verify_does_not_count_notes_as_problems() {
        let out = verification(&report_of(info(), json!({"state": "solved"})));
        assert!(out.starts_with("問題は見つかりませんでした。"), "{out}");
        assert!(out.contains("情報 1") && out.contains("[elec.assumptions]"), "{out}");
        assert!(out.ends_with("電気検証: 計算済み"), "{out}");
    }

    /// Errors and warnings are listed with their counts, without the no problems line.
    /// エラーや警告があるときは件数と内容を表示し、問題がないとは表示しません。
    #[test]
    fn verify_lists_problems() {
        let diags = json!([{ "severity": "error", "code": "elec.wire_ampacity", "message": "超過" }]);
        let out = verification(&report_of(diags, json!({"state": "solved"})));
        assert!(out.starts_with("検証結果: エラー 1 / 警告 0 / 情報 0"), "{out}");
        assert!(out.contains("✗ [elec.wire_ampacity] 超過") && !out.contains("問題は見つかりません"), "{out}");
    }

    /// When the calculation failed or ngspice is missing, no pass is claimed.
    /// 回路計算に失敗したときやngspiceがないときは、問題がないとは表示しません。
    #[test]
    fn verify_claims_no_pass_without_a_calculation() {
        for (solve, line) in [
            (json!({"state": "failed", "reason": "x"}), "電気検証: 計算できませんでした (近似計算で判定)"),
            (json!({"state": "not_run", "reason": "r", "cause": "no_solver"}), "電気検証: 近似計算 (ngspice が見つかりません)"),
        ] {
            for diags in [json!([]), info()] {
                let out = verification(&report_of(diags, solve.clone()));
                assert!(!out.contains("問題は見つかりません"), "{out}");
                assert!(out.ends_with(line), "{out}");
            }
        }
    }

    /// A drawing with nothing to calculate says why the electrical check was not evaluated.
    /// 計算するものがない図面では、電気検証を評価していない理由を表示します。
    #[test]
    fn verify_says_why_it_was_not_evaluated() {
        for cause in ["no_source", "not_applicable"] {
            let out = verification(&report_of(json!([]), json!({"state": "not_run", "reason": "電源がありません", "cause": cause})));
            assert_eq!(out, "問題は見つかりませんでした。\n電気検証: 評価していません (電源がありません)");
        }
    }

    /// Findings that could not be judged are counted on their own line, and the no problems line is not shown.
    /// 判定できなかった指摘があるときは、その件数を表示し、問題がないとは表示しません。
    #[test]
    fn verify_counts_unevaluated_items_instead_of_a_pass() {
        let codes = [
            "elec.not_evaluated",
            "elec.wire_unchecked",
            "elec.voltage_drop_unevaluated",
            "elec.voltage_drop_unevaluated_load",
            "elec.no_current_attr",
            "elec.not_judged",
            "elec.load_not_energized",
            "elec.device_excluded",
            "sim.wire_unchecked",
            "sim.not_judged",
        ];
        for solve in [json!({"state": "solved"}), json!({"state": "not_run", "reason": "r", "cause": "no_source"})] {
            for code in codes {
                let diags = json!([info()[0], { "severity": "info", "code": code, "message": "x" }]);
                let out = verification(&report_of(diags, solve.clone()));
                assert!(out.starts_with("未評価の項目が 1 件あります。\n\n検証結果: "), "{code}: {out}");
                assert!(!out.contains("問題は見つかりません"), "{code}: {out}");
            }
        }
    }

    /// The count of items that were not judged is also shown when there are errors.
    /// エラーがあるときも、判定できなかった項目の件数を表示します。
    #[test]
    fn verify_counts_unevaluated_items_beside_errors() {
        let diags = json!([
            { "severity": "error", "code": "elec.wire_ampacity", "message": "超過" },
            { "severity": "warning", "code": "elec.not_judged", "message": "x" },
            { "severity": "info", "code": "elec.no_current_attr", "message": "y" },
        ]);
        let out = verification(&report_of(diags, json!({"state": "solved"})));
        assert!(out.starts_with("未評価の項目が 2 件あります。\n\n検証結果: エラー 1 / 警告 1 / 情報 1"), "{out}");
    }

    /// An unreadable value is shown as an error, not only counted as an item that was not judged.
    /// 読み取れない値は、未評価の件数ではなくエラーとして表示します。
    #[test]
    fn verify_shows_an_unreadable_value_as_an_error() {
        let diags = json!([{ "severity": "error", "code": "elec.unreadable_value", "message": "x" }]);
        let out = verification(&report_of(diags, json!({"state": "solved"})));
        assert!(out.contains("✗ [elec.unreadable_value] x") && !out.contains("未評価"), "{out}");
    }

    /// A net in conflict is shown as 不一致, not as 不明.
    /// 食い違いのあるネットは、不明ではなく不一致と表示します。
    #[test]
    fn a_conflicted_net_reads_as_mismatch() {
        let value = serde_json::json!({"nets": [{"name": "A", "kind": "unknown", "origin": "entered", "conflicted": true}], "conflicts": []});
        assert!(potentials(&value).starts_with("A\t不一致\t"), "{}", potentials(&value));
    }

    /// An AC result is headed as an AC calculation and lists the current, voltage and drop of each part.
    /// 交流の結果は交流の計算として表示し、部品ごとの電流、電圧、電圧降下を並べます。
    #[test]
    fn an_ac_result_lists_the_parts() {
        let value = serde_json::json!({"voltage": 200.0, "ac": {"with_dc": false, "parts": [{"reference": "H1", "amps": 10.0, "volts": 200.0, "drop_percent": 3.56}]}});
        let shown = sim_op(&value);
        assert!(shown.starts_with("交流の計算") && !shown.contains("DC"), "{shown}");
        assert!(shown.contains("H1") && shown.contains("10.000 A") && shown.contains("3.56 %"), "{shown}");
    }

    /// An AC result without any calculated load is shown as not evaluated.
    /// 計算できた負荷がない交流の結果は、未評価と理由を表示します。
    #[test]
    fn an_ac_result_without_a_load_reads_as_not_evaluated() {
        let value = serde_json::json!({"voltage": 0.0, "status": {"state": "not_run", "reason": "負荷がありません", "cause": "no_source"}, "ac": {"with_dc": false, "parts": []}});
        assert!(sim_op(&value).contains("未評価: 負荷がありません"), "{}", sim_op(&value));
    }

    /// 利用者が入力した名前の代わり。英語の出力にもそのまま出る。
    const USER: &str = "盤の名前";

    /// すべての整形関数を、分岐がひととおり通る内容で呼んだ結果。
    fn every_summary(lang: Lang) -> Vec<String> {
        let metrics = json!({"crossings": 1, "label_overlaps": 0, "symbol_overlaps": 0, "off_grid": 0});
        let routed = json!({
            "moved": 1, "columns": 2, "rows": 1, "routed": ["N1"], "rerouted": ["N1"],
            "labelled": [{"net": USER, "label": "L1"}], "kept_shape": ["N2"],
            "before": metrics, "after": metrics,
            "wire_length_mm": {"before": 10.0, "after": 8.0},
            "size_mm": {"before": [1.0, 2.0], "after": [3.0, 4.0]},
            "unchanged": [{"net": "N3", "reason": "x"}],
        });
        let ends = ["none", "ferrule", "twin_ferrule", "ring", "fork", "pin", "other"]
            .map(|k| json!({"from": USER, "to": "B:1", "from_end": {"treatment": {"kind": k}}}));
        let connections = json!({
            "custom": true,
            "terminals": [{"text": "K1:1", "part": "Relay", "part_ja": "リレー", "sheet": 1, "zone": "A1"}],
            "connections": ends,
            "orphans": [1],
        });
        let patches = json!([{"revision": 4, "ops": [{"op": "entity_upserted"}, {"op": "wire_number_upserted"}],
            "renumbered": {"changed": [{"old": "1", "new": "2"}], "other_sheets": [USER]}}]);
        let no_patches = json!([]);
        let report = |state: &str, cause: &str| {
            verification_in(lang, &json!({"solve": {"state": state, "cause": cause, "reason": "x"}, "diagnostics": []}))
        };
        let mut out = vec![
            status_in(lang, &json!({"name": "Link API", "version": 1, "file": {"path": null, "unsaved": true}}), &sample_snapshot(), 9310)
                .replace("電源系統", "")
                .replace("サンプル図面", ""),
            project_in(lang, &sample_snapshot()).replace("サンプル図面", "").replace("電源系統", "").replace("水色", ""),
            imported_in(lang, "DXF", &json!({"report": {"skipped": ["x"], "warnings": ["y"]}}), "a.dxf"),
            sim_op_in(lang, &json!({
                "voltage": 24.0,
                "status": {"state": "not_run", "reason": "x"},
                "nets": [{"name": "N1"}, {"name": "N2", "volts_min": 24.0, "volts_max": 24.0}, {"name": "N3", "volts_min": 1.0, "volts_max": 2.0}],
                "components": [{"reference": "K1"}, {"reference": "K2", "amps": 1.0, "watts": 2.0}],
                "ac": {"with_dc": true, "parts": [{"reference": "M1"}]},
                "warnings": ["w"], "findings": [{"severity": "error", "code": "c", "message": "m"}],
                "operated": ["PB1"], "auto_operated": ["K1"], "assumptions": ["a"],
            })),
            sim_op_in(lang, &json!({"voltage": 24.0})),
            sim_op_in(lang, &json!({"ac": {"with_dc": false}})),
            parts_in(lang, &json!([])),
            parts_in(lang, &json!([{"part_no": "P1", "name": USER, "rated_current_a": 1.0}])),
            report("solved", ""),
            report("failed", ""),
            report("not_run", "no_solver"),
            report("not_run", ""),
            diagnostics(lang, &json!([{"severity": "error", "code": "elec.not_judged", "message": "m"}]), true),
            netlist_in(lang, &json!([])),
            netlist_in(lang, &sample_netlist()),
            net_order_in(lang, &connections).replace("リレー", ""),
            net_order_in(lang, &json!({"terminals": []})),
            connections_in(lang, &connections),
            exec_result_in(lang, 1, &patches),
            exec_result_in(lang, 2, &no_patches),
            renumbered_in(lang, &patches),
            renumbered_in(lang, &no_patches),
            potentials_in(lang, &json!({"nets": []})),
            potentials_in(lang, &json!({"nets": [
                {"name": "A", "conflicted": true, "system": "dc", "origin": "entered"},
                {"name": "B", "kind": "dc", "system": "ac1", "origin": "supply", "pole": "minus"},
                {"name": "C", "kind": "ac", "system": "ac3", "origin": "followed"},
                {"name": "D", "kind": "pe"}, {"name": "E", "kind": "signal"}, {"name": "F", "kind": "unknown"},
            ]})),
            wire_numbers_in(lang, &json!([])),
            wire_numbers_in(lang, &json!([{"text": "1", "state": "auto"}, {"text": "2", "state": "issued", "connections": 2}, {"text": "3"}])),
            wire_number_state_in(lang, &patches, 1, lang.pick("確定", "issued")),
            wire_number_state_in(lang, &no_patches, 1, lang.pick("確定", "issued")),
            wire_number_state_in(lang, &no_patches, 2, lang.pick("確定", "issued")),
            draft_in(lang, &json!({
                "sheet_id": "s", "units": 1, "pins": 2, "wired": ["N1"], "tagged": [{"net": "N2", "pins": 1}],
                "marked": {"power": 1, "ground": 1}, "labelled": ["N3"],
                "skipped_pins": [{"reference": "U1", "pin": "1", "reason": "x"}], "metrics": metrics,
            })),
            draft_check_in(lang, &json!({"ok": true, "source_nets": 1, "matched": 1})),
            draft_check_in(lang, &json!({
                "ok": false,
                "missing_pins": [{"reference": "U1", "pin": "1", "source_net": "N1"}],
                "extra_pins": [{"reference": "U2", "pin": "2"}],
                "split": [{"source_net": "N1", "parts": [["U1.1"], ["U2.1"]]}],
                "merged": [{"source_nets": ["N1", "N2"], "pins": ["U1.1"]}],
                "tags_outside": [{"sheet": USER, "net": "N1", "excess_mm": 1.5}],
            })),
            arrange_in(lang, &routed),
            reroute_in(lang, &routed),
            reroute_in(lang, &json!({})),
            history_result_in(lang, &json!({"revision": 1, "ops": [1]}), lang.pick("完了", "done"), lang.pick("なし", "empty")),
            history_result_in(lang, &Value::Null, lang.pick("完了", "done"), lang.pick("なし", "empty")),
            saved_in(lang, &json!({})),
            opened_in(lang, &json!({"revision": 1, "notes": ["n"]}), "a.mdkproj"),
            exported_in(lang, ExportKind::Dxf, &json!({"written": "a", "pages": 1, "report": {"counts": {"wire": 1}, "skipped": ["x"]}})),
            terminals_in(lang, &json!([])),
            terminals_in(lang, &json!([{"reference": "TB1", "poles": 8, "levels": 2, "sheet_name": USER}])),
        ];
        let kinds = <ExportKind as clap::ValueEnum>::value_variants();
        out.extend(kinds.iter().map(|k| exported_in(lang, *k, &json!({"written": "a"}))));
        for format in [ReportFormat::Csv, ReportFormat::Pdf] {
            out.push(exported_report_in(lang, ExportKind::Bom, format, &json!({"written": "a", "count": 1})));
        }
        out
    }

    /// With --lang en every summary, table and note is in English; only names the user entered may be Japanese.
    /// --lang en ではすべての要約・表・注意が英語になり、日本語は利用者が入力した名前だけになる。
    #[test]
    fn every_summary_is_in_english() {
        for out in every_summary(Lang::En) {
            let own = out.replace(USER, "");
            let japanese = |c: char| matches!(c as u32, 0x3000..=0x30FF | 0x3400..=0x9FFF | 0xFF00..=0xFFEF);
            assert!(!own.chars().any(japanese), "{out}");
        }
    }

    /// Without --lang every summary stays Japanese.
    /// --lang を指定しないと、要約は日本語のまま。
    #[test]
    fn every_summary_is_japanese_by_default() {
        for (ja, en) in every_summary(Lang::Ja).iter().zip(every_summary(Lang::En)) {
            assert_ne!(*ja, en);
        }
    }

    /// English output uses the same words as the app: electrical check, and a space between a number and its unit.
    /// 英語の出力は、アプリと同じ用語 (Electrical check) を使い、数と単位の間を空ける。
    #[test]
    fn english_output_uses_the_terms_of_the_app() {
        let verify = |solve: Value| verification_in(Lang::En, &report_of(json!([]), solve));
        assert!(verify(json!({"state": "solved"})).ends_with("\nElectrical check: calculated"));
        assert_eq!(verify(json!({"state": "failed"})), "Electrical check: calculation failed (judged by approximate calculation)");
        assert_eq!(
            verify(json!({"state": "not_run", "cause": "no_solver"})),
            "Electrical check: approximate calculation (ngspice was not found)"
        );
        assert!(verify(json!({"state": "not_run", "reason": "x"})).ends_with("Electrical check: not evaluated (x)"));
        assert!(net_order_in(Lang::En, &json!({"terminals": []})).contains("Sheet / position"));
        assert!(parts_in(Lang::En, &json!([{"part_no": "P1", "rated_current_a": 1.5}])).ends_with("1.5 A"));
    }

    /// Counts in English sentences use the singular for one and the plural otherwise.
    /// 英語の文の数え方は、1件は単数形、それ以外は複数形にする。
    #[test]
    fn english_counts_use_singular_and_plural() {
        let patches = |n: usize| json!([{"revision": 1, "ops": vec![json!({}); n]}]);
        assert_eq!(exec_result_in(Lang::En, 1, &patches(1)), "Ran 1 command (revision 1, 1 change)");
        assert_eq!(exec_result_in(Lang::En, 2, &patches(0)), "Ran 2 commands (revision 1, 0 changes)");
        assert_eq!(ReportFormat::Csv.counted(1, Lang::En), "1 row");
        assert_eq!(ReportFormat::Pdf.counted(3, Lang::En), "3 pages");
    }
}
