//! 人間向け出力の整形。全て純粋関数なのでHTTP無しでテストできる。

use serde_json::Value;

use crate::client::{ExportKind, ReportFormat};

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

fn yes_no(v: &Value, key: &str) -> &'static str {
    if v[key].as_bool().unwrap_or(false) {
        "可"
    } else {
        "不可"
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
pub fn status(health: &Value, snapshot: &Value, port: u16) -> String {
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
            "接続",
            format!("{} ({})", crate::client::base_url(port), api),
        ),
        ("プロジェクト", text(&snapshot["project"], "name")),
        ("リビジョン", text(snapshot, "revision")),
        (
            "シート",
            format!("{} 枚 ({})", sheets.len(), names.join(", ")),
        ),
        ("エンティティ", entities.to_string()),
        (
            "undo / redo",
            format!(
                "{} / {}",
                yes_no(snapshot, "can_undo"),
                yes_no(snapshot, "can_redo")
            ),
        ),
    ];
    // 古いアプリはファイルの状態を返さない
    if let Some(file) = health.get("file") {
        let path = file["path"].as_str().unwrap_or("(保存先なし)").to_string();
        let unsaved = if file["unsaved"].as_bool() == Some(true) { "あり" } else { "なし" };
        rows.insert(2, ("ファイル", path));
        rows.insert(3, ("未保存の変更", unsaved.to_string()));
    }
    let label_width = rows.iter().map(|(l, _)| disp_width(l)).max().unwrap_or(0);
    rows.iter()
        .map(|(l, v)| format!("{} : {}", pad(l, label_width), v))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `madake project`
pub fn project(snapshot: &Value) -> String {
    let proj = &snapshot["project"];
    let mut out = vec![
        format!(
            "プロジェクト: {} (format_version {}, revision {})",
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
            "シートID",
            "名前",
            "用紙",
            "向き",
            "シンボル",
            "配線",
            "接続点",
            "ラベル",
            "テキスト",
        ],
        &rows,
    ));

    let parts = proj["wire_parts"].as_array().cloned().unwrap_or_default();
    if !parts.is_empty() {
        out.push(String::new());
        out.push(format!("電線品番: {} 件", parts.len()));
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
        out.push(table(&["品番", "色", "線径", "備考"], &rows));
    }
    out.join("\n")
}

/// `madake netlist`
/// `madake open <path.kicad_sch|path.dxf>` (KiCad / DXFインポート)。`what`は形式の表示名。
pub fn imported(what: &str, result: &Value, path: &str) -> String {
    let r = &result["report"];
    let count = |k: &str| r[k].as_u64().unwrap_or(0);
    let mut out = format!(
        "{what}を読み込みました: {path}\nシンボル {} / 配線 {} / ラベル {} / ジャンクション {} / 注記 {}",
        count("symbols"),
        count("wires"),
        count("labels"),
        count("junctions"),
        count("texts"),
    );
    let skipped = r["skipped"].as_array().cloned().unwrap_or_default();
    if !skipped.is_empty() {
        out.push_str("\nスキップ:");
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
pub fn sim_op(result: &Value) -> String {
    let voltage = result["voltage"].as_f64().unwrap_or(0.0);
    let ac = result.get("ac").filter(|ac| ac.is_object());
    let mut out = match ac.map(|ac| ac["with_dc"].as_bool() == Some(true)) {
        None => format!("DC動作点 (電源 {voltage}V)\n"),
        Some(true) => format!("DC動作点と交流の計算 (直流の電源 {voltage}V)\n"),
        Some(false) => "交流の計算\n".to_string(),
    };
    if result["status"]["state"].as_str() == Some("not_run") {
        out.push_str(&format!("未評価: {}\n", text(&result["status"], "reason")));
    }
    let nets = result["nets"].as_array().cloned().unwrap_or_default();
    if !nets.is_empty() {
        out.push_str("\nネット電圧:\n");
        for n in &nets {
            // 電源につながらず、計算していないネットは 0 V ではない
            let (Some(lo), Some(hi)) = (n["volts_min"].as_f64(), n["volts_max"].as_f64()) else {
                out.push_str(&format!("  {:<10} {:>7}\n", text(n, "name"), "なし"));
                continue;
            };
            if (hi - lo).abs() < 0.005 {
                out.push_str(&format!("  {:<10} {:>7.2} V\n", text(n, "name"), hi));
            } else {
                out.push_str(&format!(
                    "  {:<10} {:>7.2} 〜 {:.2} V (配線降下)\n",
                    text(n, "name"),
                    lo,
                    hi
                ));
            }
        }
    }
    let comps = result["components"].as_array().cloned().unwrap_or_default();
    if !comps.is_empty() {
        out.push_str("\n部品電流:\n");
        for c in &comps {
            let (Some(amps), Some(watts)) = (c["amps"].as_f64(), c["watts"].as_f64()) else {
                out.push_str(&format!("  {:<8} {:>7}\n", text(c, "reference"), "なし"));
                continue;
            };
            out.push_str(&format!("  {:<8} {amps:>7.3} A  {watts:>8.2} W\n", text(c, "reference")));
        }
    }
    let parts = ac.and_then(|ac| ac["parts"].as_array()).cloned().unwrap_or_default();
    if !parts.is_empty() {
        out.push_str("\n交流の部品 (電流・回路の電圧・電圧降下):\n");
        for p in &parts {
            let shown = |key: &str, digits: usize, unit: &str| p[key].as_f64().map_or_else(|| "なし".into(), |v| format!("{v:.digits$} {unit}"));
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
        out.push_str("\n定格超過:\n");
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
        let by_coil = if auto.is_empty() { String::new() } else { format!(" (コイルによる動作: {})", auto.join(", ")) };
        out.push_str(&format!("\n操作した機器: {}{by_coil}\n", operated.join(", ")));
    }
    let assumptions = names("assumptions");
    if !assumptions.is_empty() {
        out.push_str("\n計算の前提:\n");
        for a in assumptions {
            out.push_str(&format!("- {a}\n"));
        }
    }
    out.trim_end().to_string()
}

/// `madake parts`
pub fn parts(parts: &Value) -> String {
    let rows = parts.as_array().cloned().unwrap_or_default();
    if rows.is_empty() {
        return "該当する部品がありません。".to_string();
    }
    let lines: Vec<String> = rows
        .iter()
        .map(|p| {
            let current = p["rated_current_a"]
                .as_f64()
                .map(|a| format!("{a}A"))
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
    format!("部品: {}件\n\n{}", rows.len(), lines.join("\n"))
}

/// `madake verify`。`/verify/report` の指摘を並べ、最後に回路計算の状態を1行で示す。
pub fn verification(report: &Value) -> String {
    let solve = &report["solve"];
    let cause = text(solve, "cause");
    let (state, calculated) = match text(solve, "state").as_str() {
        "solved" => ("計算済み".to_string(), true),
        "failed" => ("計算できませんでした (近似計算で判定)".to_string(), false),
        _ if cause == "no_solver" => ("近似計算 (ngspice が見つかりません)".to_string(), false),
        _ => (format!("評価していません ({})", text(solve, "reason")), true),
    };
    let list = diagnostics(&report["diagnostics"], calculated);
    let line = format!("電気検証: {state}");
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
fn diagnostics(diags: &Value, calculated: bool) -> String {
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
        out.push(format!("未評価の項目が {unevaluated} 件あります。"));
    } else if calculated && errors == 0 && warnings == 0 {
        out.push("問題は見つかりませんでした。".to_string());
    }
    if !diags.is_empty() {
        out.push(format!(
            "検証結果: エラー {errors} / 警告 {warnings} / 情報 {}\n\n{}",
            diags.len() - errors - warnings,
            lines.join("\n")
        ));
    }
    out.join("\n\n")
}

pub fn netlist(nets: &Value) -> String {
    let nets = nets.as_array().cloned().unwrap_or_default();
    if nets.is_empty() {
        return "ネットがありません。".to_string();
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
    format!(
        "ネット数: {}\n\n{}",
        nets.len(),
        table(&["ネット", "ピン", "配線", "接続"], &rows)
    )
}

/// ネットの接続順 (`POST /net-order`)。
pub fn net_order(view: &Value) -> String {
    let rows: Vec<Vec<String>> = view["terminals"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, t)| vec![(i + 1).to_string(), text(t, "text"), text(t, "part_ja"), format!("{} · {}", t["sheet"], text(t, "zone"))])
        .collect();
    let order = if view["custom"].as_bool() == Some(true) { "指定した順" } else { "図面の順" };
    format!("順序: {order}\n\n{}\n\n{}", table(&["順序", "端子", "部品", "シート・位置"], &rows), connections(view))
}

/// 接続の一覧 (`GET /connections`)。
pub fn connections(list: &Value) -> String {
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
                    Some("none") => "なし",
                    Some("ferrule") => "棒端子",
                    Some("twin_ferrule") => "棒端子 (2線用)",
                    Some("ring") => "丸形端子",
                    Some("fork") => "Y形端子",
                    Some("pin") => "ピン端子",
                    Some("other") => "その他",
                    _ => "",
                };
                [kind, &text(treatment, "part_no")].join(" ").trim().to_string()
            };
            let length = c["length_m"].as_f64().map(|m| format!("{m:.2}")).unwrap_or_default();
            vec![text(c, "from"), text(c, "to"), join("colors"), join("sqs"), join("cores"), length, end("from_end"), end("to_end")]
        })
        .collect();
    let mut out = match rows.is_empty() {
        true => "接続がありません。".to_string(),
        false => format!(
            "接続数: {}\n\n{}",
            rows.len(),
            table(&["From", "To", "線色", "sq", "芯", "長さ m", "From端末処理", "To端末処理"], &rows)
        ),
    };
    let orphans = list["orphans"].as_array().map(Vec::len).unwrap_or(0);
    if orphans > 0 {
        out.push_str(&format!("\n\n接続がないデータ: {orphans} 件"));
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
pub fn exec_result(command_count: usize, patches: &Value) -> String {
    match patches_summary(patches) {
        Some((revision, ops)) => format!(
            "{command_count} 件のコマンドを実行しました (revision {revision}, 変更 {ops} 件)"
        ),
        None => format!("{command_count} 件のコマンドを実行しました (変更なし)"),
    }
}

/// Patch配列にある、種類が `kind` の変更の数。
fn ops_of(patches: &Value, kind: &str) -> usize {
    let ops = patches.as_array().into_iter().flatten().filter_map(|p| p["ops"].as_array()).flatten();
    ops.filter(|op| op["op"] == kind).count()
}

/// `madake renumber` (Patch配列)。付いていた番号を変えたときは、前後の番号をすべて並べる。
pub fn renumbered(patches: &Value) -> String {
    let revision = match patches_summary(patches) {
        Some((_, 0)) | None => return "線番の変更はありません (対象のネットは全て採番済みです)".to_string(),
        Some((revision, _)) => revision,
    };
    let wires = ops_of(patches, "entity_upserted");
    // 接続ごとの採番は番号を接続の表に書くため、配線の変更が無いことがある。
    let written = if wires == 0 { String::new() } else { format!(", 線番を書いた配線 {wires} 本") };
    let mut out = format!("線番を採番しました (revision {revision}{written})");
    let reports = || patches.as_array().into_iter().flatten().map(|p| &p["renumbered"]);
    let changed: Vec<String> = reports()
        .filter_map(|r| r["changed"].as_array())
        .flatten()
        .map(|c| format!("{} -> {}", text(c, "old"), text(c, "new")))
        .collect();
    if !changed.is_empty() {
        out.push_str(&format!("\n変更した既存の線番 {} 件: {}", changed.len(), changed.join(", ")));
    }
    let others: Vec<&str> =
        reports().filter_map(|r| r["other_sheets"].as_array()).flatten().filter_map(Value::as_str).collect();
    if !others.is_empty() {
        out.push_str(&format!("\n線番を書いたほかのシート: {}", others.join(", ")));
    }
    out
}

/// `madake potentials`
pub fn potentials(value: &Value) -> String {
    let word = |v: &Value, pairs: &[(&str, &str)]| {
        pairs.iter().find(|(key, _)| v.as_str() == Some(key)).map_or("-", |p| p.1).to_string()
    };
    let nets = value["nets"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<String> = nets
        .iter()
        .map(|n| {
            let kind = if n["conflicted"].as_bool() == Some(true) {
                "不一致".to_string()
            } else {
                word(&n["kind"], &[("dc", "直流"), ("ac", "交流"), ("pe", "保護接地"), ("signal", "信号"), ("unknown", "不明")])
            };
            let pole = word(&n["pole"], &[("plus", "+"), ("minus", "−"), ("l", "L"), ("l1", "L1"), ("l2", "L2"), ("l3", "L3"), ("n", "N")]);
            let volts = n["nominal_v"].as_f64().map_or_else(|| "-".into(), |v| format!("{v} V"));
            let system = word(&n["system"], &[("dc", "直流"), ("ac1", "単相"), ("ac3", "三相")]);
            let origin = word(&n["origin"], &[("entered", "指定"), ("supply", "電源"), ("followed", "引き継ぎ"), ("unknown", "-")]);
            let supplies: Vec<&str> = n["supplies"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let name = n["name"].as_str().unwrap_or_default();
            format!("{name}\t{kind}\t{pole}\t{volts}\t{system}\t{origin}\t{}", supplies.join(","))
        })
        .collect();
    if out.is_empty() {
        out.push("ネットがありません。".into());
    }
    let conflicts = value["conflicts"].as_array().into_iter().flatten();
    out.extend(conflicts.filter_map(|d| d["message"].as_str()).map(str::to_string));
    out.join("\n")
}

/// `madake wire-numbers`
pub fn wire_numbers(list: &Value) -> String {
    let rows = list.as_array().cloned().unwrap_or_default();
    if rows.is_empty() {
        return "線番がありません。".to_string();
    }
    let lines: Vec<String> = rows
        .iter()
        .map(|r| {
            let state = match r["state"].as_str() {
                Some("auto") => "自動",
                Some("issued") => "確定",
                _ => "手動",
            };
            let connections = match r["connections"].as_u64().unwrap_or(0) {
                0 => String::new(),
                n => format!("  接続 {n} 件"),
            };
            format!("{:<12} {state}  配線 {} 本{connections}", text(r, "text"), r["wires"].as_u64().unwrap_or(0))
        })
        .collect();
    format!("線番: {}件\n\n{}", rows.len(), lines.join("\n"))
}

/// `madake wire-number-state` (Patch配列)
pub fn wire_number_state(patches: &Value, count: usize, state: &str) -> String {
    let changed = ops_of(patches, "wire_number_upserted");
    match patches_summary(patches) {
        Some((revision, _)) if changed > 0 => {
            format!("線番 {changed} 件の状態を{state}にしました (revision {revision})")
        }
        _ => format!("線番 {count} 件の状態はすでに{state}です"),
    }
}

/// `madake draft` (Link APIの返り値)
pub fn draft(result: &Value) -> String {
    let count = |key: &str| result[key].as_u64().unwrap_or(0);
    let names = |key: &str| -> Vec<String> {
        result[key].as_array().cloned().unwrap_or_default().iter().filter_map(|n| n.as_str().map(String::from)).collect()
    };
    let mut out = format!(
        "機能シートを作りました (シートID {})。機器 {} 個・ピン {} 本\n",
        text(result, "sheet_id"),
        count("units"),
        count("pins")
    );
    let wired = names("wired");
    out.push_str(&format!("配線したネット: {}\n", wired.len()));
    let tagged = result["tagged"].as_array().cloned().unwrap_or_default();
    if !tagged.is_empty() {
        let list: Vec<String> = tagged.iter().map(|t| format!("{} ({} ピン)", text(t, "net"), t["pins"].as_u64().unwrap_or(0))).collect();
        out.push_str(&format!("札を付けたネット: {}\n", list.join(", ")));
    }
    out.push_str(&format!(
        "電源の印 {} 個・接地の印 {} 個\n",
        result["marked"]["power"].as_u64().unwrap_or(0),
        result["marked"]["ground"].as_u64().unwrap_or(0)
    ));
    let labelled = names("labelled");
    if !labelled.is_empty() {
        out.push_str(&format!("ラベルでつないだネット: {}\n", labelled.join(", ")));
    }
    let skipped = result["skipped_pins"].as_array().cloned().unwrap_or_default();
    if !skipped.is_empty() {
        out.push_str("載せなかったピン:\n");
        for s in &skipped {
            out.push_str(&format!("  {}.{} ({})\n", text(s, "reference"), text(s, "pin"), text(s, "reason")));
        }
    }
    let metric = |key: &str| result["metrics"][key].as_u64().unwrap_or(0);
    if result["metrics"].is_object() {
        out.push_str(&format!(
            "整い具合: 交差 {} / 文字の重なり {} / シンボルの重なり {} / グリッド外 {}\n",
            metric("crossings"),
            metric("label_overlaps"),
            metric("symbol_overlaps"),
            metric("off_grid")
        ));
    }
    out.trim_end().to_string()
}

/// `madake draft-check` (Link APIの返り値)
pub fn draft_check(result: &Value) -> String {
    let count = |key: &str| result[key].as_u64().unwrap_or(0);
    let ok = result["ok"].as_bool().unwrap_or(false);
    let mut out = format!(
        "{}: 元のネット {} 本のうち {} 本が一致\n",
        if ok { "合っています" } else { "合っていません" },
        count("source_nets"),
        count("matched")
    );
    let pins = |key: &str, label: &str, out: &mut String| {
        let list = result[key].as_array().cloned().unwrap_or_default();
        if !list.is_empty() {
            out.push_str(&format!("{label}:\n"));
            for p in &list {
                let net = text(p, "source_net");
                let net = if net.is_empty() { String::new() } else { format!(" (元のネット {net})") };
                out.push_str(&format!("  {}.{}{}\n", text(p, "reference"), text(p, "pin"), net));
            }
        }
    };
    pins("missing_pins", "どのシートにも無いピン", &mut out);
    pins("extra_pins", "元の図に無いピン", &mut out);
    let split = result["split"].as_array().cloned().unwrap_or_default();
    if !split.is_empty() {
        out.push_str("つながりが分かれたネット:\n");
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
        out.push_str("つながってしまったネット:\n");
        for m in &merged {
            let join = |key: &str| -> String {
                m[key].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>().join(", ")
            };
            out.push_str(&format!("  {} (ピン {})\n", join("source_nets"), join("pins")));
        }
    }
    let outside = result["tags_outside"].as_array().cloned().unwrap_or_default();
    if !outside.is_empty() {
        out.push_str("図枠からはみ出した札:\n");
        for t in &outside {
            let excess = t["excess_mm"].as_f64().unwrap_or(0.0);
            out.push_str(&format!("  {} の {} ({:.1} mm)\n", text(t, "sheet"), text(t, "net"), excess));
        }
    }
    out.trim_end().to_string()
}

/// `madake arrange` (Link APIの返り値)
pub fn arrange(result: &Value) -> String {
    let count = |key: &str| result[key].as_u64().unwrap_or(0);
    let routed = result["routed"].as_array().cloned().unwrap_or_default();
    let mut out = format!(
        "{} 単位を動かしました ({} 列 x {} 行)。引き直したネット: {}\n",
        count("moved"),
        count("columns"),
        count("rows"),
        routed.len()
    );
    let labelled = result["labelled"].as_array().cloned().unwrap_or_default();
    if !labelled.is_empty() {
        out.push_str("ラベルでつないだかたまり:\n");
        for l in &labelled {
            out.push_str(&format!("  {} -> {}\n", text(l, "net"), text(l, "label")));
        }
    }
    let kept: Vec<String> =
        result["kept_shape"].as_array().cloned().unwrap_or_default().iter().filter_map(|n| n.as_str().map(String::from)).collect();
    if !kept.is_empty() {
        out.push_str(&format!("元の形のまま伸び縮みさせたネット: {}\n", kept.join(", ")));
    }
    let metric = |side: &str, key: &str| result[side][key].as_u64().unwrap_or(0);
    if result["before"].is_object() && result["after"].is_object() {
        out.push_str(&format!(
            "整い具合 (前 → 後): 交差 {} → {} / 文字の重なり {} → {} / シンボルの重なり {} → {} / グリッド外 {} → {}\n",
            metric("before", "crossings"),
            metric("after", "crossings"),
            metric("before", "label_overlaps"),
            metric("after", "label_overlaps"),
            metric("before", "symbol_overlaps"),
            metric("after", "symbol_overlaps"),
            metric("before", "off_grid"),
            metric("after", "off_grid"),
        ));
    }
    let len = &result["wire_length_mm"];
    if len.is_object() {
        out.push_str(&format!(
            "配線長の合計 (前 → 後): {} mm → {} mm\n",
            len["before"].as_f64().unwrap_or(0.0),
            len["after"].as_f64().unwrap_or(0.0)
        ));
    }
    let size = &result["size_mm"];
    if size.is_object() {
        let dim = |side: &str, i: usize| size[side][i].as_f64().unwrap_or(0.0);
        out.push_str(&format!(
            "大きさ (前 → 後): {} x {} mm → {} x {} mm\n",
            dim("before", 0),
            dim("before", 1),
            dim("after", 0),
            dim("after", 1)
        ));
    }
    out.trim_end().to_string()
}

/// `madake reroute` (Link APIの返り値)
pub fn reroute(result: &Value) -> String {
    let rerouted = result["rerouted"].as_array().cloned().unwrap_or_default();
    let names: Vec<String> = rerouted.iter().filter_map(|n| n.as_str().map(String::from)).collect();
    let mut out = if names.is_empty() {
        "引き直したネットはありません\n".to_string()
    } else {
        format!("{} ネットを引き直しました: {}\n", names.len(), names.join(", "))
    };
    let metric = |side: &str, key: &str| result[side][key].as_u64().unwrap_or(0);
    if result["before"].is_object() && result["after"].is_object() {
        out.push_str(&format!(
            "整い具合 (前 → 後): 交差 {} → {} / 文字の重なり {} → {} / シンボルの重なり {} → {} / グリッド外 {} → {}\n",
            metric("before", "crossings"),
            metric("after", "crossings"),
            metric("before", "label_overlaps"),
            metric("after", "label_overlaps"),
            metric("before", "symbol_overlaps"),
            metric("after", "symbol_overlaps"),
            metric("before", "off_grid"),
            metric("after", "off_grid"),
        ));
    }
    let len = &result["wire_length_mm"];
    if len.is_object() {
        out.push_str(&format!(
            "配線長の合計 (前 → 後): {} mm → {} mm\n",
            len["before"].as_f64().unwrap_or(0.0),
            len["after"].as_f64().unwrap_or(0.0)
        ));
    }
    let unchanged = result["unchanged"].as_array().cloned().unwrap_or_default();
    if !unchanged.is_empty() {
        out.push_str("そのままのネット:\n");
        for u in &unchanged {
            out.push_str(&format!("  {}  {}\n", text(u, "net"), text(u, "reason")));
        }
    }
    out.trim_end().to_string()
}

/// `madake undo` / `madake redo` (Patch or null)
pub fn history_result(patch: &Value, done: &str, empty: &str) -> String {
    if patch.is_null() {
        return empty.to_string();
    }
    format!(
        "{done} (revision {}, 変更 {} 件)",
        text(patch, "revision"),
        patch["ops"].as_array().map(|a| a.len()).unwrap_or(0)
    )
}

fn written_path(result: &Value) -> String {
    match result["written"].as_str() {
        Some(p) => p.to_string(),
        None => "(不明)".to_string(),
    }
}

/// `madake save`
pub fn saved(result: &Value) -> String {
    format!("保存しました: {}", written_path(result))
}

/// `madake open`
pub fn opened(patch: &Value, path: &str) -> String {
    let mut out = format!("読み込みました: {} (revision {})", path, text(patch, "revision"));
    for note in patch["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        out.push_str(&format!("\n注意: {note}"));
    }
    out
}

/// `madake export ...`。ページ数を返すエクスポート (一括PDF) では枚数も添える。
pub fn exported(kind: ExportKind, result: &Value) -> String {
    let pages = match result["pages"].as_u64() {
        Some(n) => format!(" ({n} ページ)"),
        None => String::new(),
    };
    let mut out = format!(
        "{} を書き出しました: {}{}",
        kind.label(),
        written_path(result),
        pages
    );
    // DXF / KiCadは種別ごとの件数と、出せなかった種別を返す (無い形式では何も足さない)
    let report = &result["report"];
    if let Some(counts) = report["counts"].as_object() {
        let counts: Vec<String> = counts
            .iter()
            .map(|(kind, n)| format!("{kind} {}", n.as_u64().unwrap_or(0)))
            .collect();
        if !counts.is_empty() {
            out.push_str(&format!("\n内容: {}", counts.join(" / ")));
        }
    }
    for skipped in report["skipped"].as_array().cloned().unwrap_or_default() {
        out.push_str(&format!("\n⚠ 出せなかったもの: {}", skipped.as_str().unwrap_or("")));
    }
    out
}

/// `madake export <帳票>`。件数の単位はCSVなら行、PDFならページ。
pub fn exported_report(kind: ExportKind, format: ReportFormat, result: &Value) -> String {
    let count = match result["count"].as_u64() {
        Some(n) => format!(" ({n} {})", format.count_unit()),
        None => String::new(),
    };
    format!(
        "{} を{}で書き出しました: {}{}",
        kind.label(),
        format.as_json().to_uppercase(),
        written_path(result),
        count
    )
}

/// `madake terminals`
pub fn terminals(list: &Value) -> String {
    let blocks = list.as_array().cloned().unwrap_or_default();
    if blocks.is_empty() {
        return "端子台がありません。".to_string();
    }
    let rows: Vec<Vec<String>> = blocks
        .iter()
        .map(|b| {
            // 極数と端子数は多段端子台 (G6) で食い違うので、極数と段数を別々に出す
            let levels = b.get("levels").and_then(|v| v.as_u64()).unwrap_or(1);
            vec![
                text(b, "reference"),
                format!("{}極", text(b, "poles")),
                if levels > 1 { format!("{levels}段") } else { String::new() },
                text(b, "value"),
                text(b, "jumpers"),
                text(b, "sheet_name"),
                text(b, "entity_id"),
            ]
        })
        .collect();
    format!(
        "端子台: {} 台\n\n{}",
        blocks.len(),
        table(
            &["参照記号", "極数", "段数", "型番", "ジャンパ", "シート", "entity id"],
            &rows
        )
    )
}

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
}
