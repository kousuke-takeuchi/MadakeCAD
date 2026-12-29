//! 多芯ケーブル (M4仕様 §5「ケーブル一覧」、.pen「M4残りデザイン④」)。
//!
//! - **定義線** ([`crate::model::Cable::points`]): まとめる配線を斜めに横切る線。芯線は定義線が
//!   横切った配線に交差順で割り当てる ([`crossed_wires`])
//! - **注記** ([`cable_label`]): `W1  CVV-S 4C×1.25sq  12.5m`
//! - **シールド** ([`shield_ellipse`]): 定義線を囲む楕円
//! - **ケーブル一覧** ([`cable_list_rows`]) と部品表のケーブル行 ([`cable_bom_rows`])
//! - **ERC** ([`check_cables`]): 型番の芯数を超える割当は Error
//!
//! ベンチマーク: EPLANのケーブル定義 (ケーブル=複数の芯線をまとめた1機器、定義線とシールドで図示)。

use crate::lang::Lang;
use std::collections::{BTreeMap, BTreeSet};

use crate::cable_check::{CableIndex, Far};
use crate::diagnostic::{Diagnostic, Severity};
use crate::natural::natural_cmp;
use crate::geometry::Point;
use crate::model::{Cable, CoreEnd, Entity, EntityId, Project, RunEnd, Sheet};
use crate::netlist::pin_positions;
use crate::reports::csv_row;
use crate::device_function::Devices;
use crate::symbol::{sheet_symbol_defs, SymbolDef};

/// ERC: ケーブルに割り当てた芯が芯数を超えている。
pub const CABLE_CORE_OVERFLOW: &str = "erc.cable_core_overflow";
/// ERC: 1本のケーブルの芯2本が同じネットにある (短絡)。
pub const CABLE_CORES_SHORTED: &str = "erc.cable_cores_shorted";
/// ERC: 区間ケーブルの芯の行き先が無い (端が未設定、または指す部品・ピン・配線が消えた)。
pub const CABLE_CORE_UNASSIGNED: &str = "erc.cable_core_unassigned";
/// ERC (警告): 芯が着く部品から1本線の端が離れている。
pub const CABLE_RUN_END_DETACHED: &str = "erc.cable_run_end_detached";
/// 1本線の端が部品の外形からこれより離れていたら警告する (mm)。
pub const RUN_END_DETACH_MM: f64 = 2.5;

/// ケーブル一覧の列見出し。
pub const CABLE_LIST_COLUMNS: [&str; 11] = [
    "ケーブル",
    "型番",
    "芯数",
    "線径sq",
    "長さm",
    "From機器",
    "To機器",
    "使用芯",
    "予備芯",
    "シールド",
    "シート",
];

/// [`CABLE_LIST_COLUMNS`] の英語。
const CABLE_LIST_COLUMNS_EN: [&str; 11] = ["Cable", "Part number", "Cores", "Wire size (sq)", "Length (m)", "From device", "To device", "Used cores", "Spare cores", "Shield", "Sheet"];

/// `lang` の列見出し ([`CABLE_LIST_COLUMNS`] と同じ並び)。
pub fn cable_list_columns(lang: Lang) -> &'static [&'static str; 11] {
    match lang {
        Lang::Ja => &CABLE_LIST_COLUMNS,
        Lang::En => &CABLE_LIST_COLUMNS_EN,
    }
}

/// 部品表でケーブル行の「シンボル」欄に立てる印。
pub const BOM_CABLE_KIND: &str = "ケーブル";

/// 数値の表記 (末尾の0と小数点を書かない)。
fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// 定義線に添える注記 (参照記号・型番・芯数×線径・長さを2つの空白で区切る。空の項は飛ばす)。
pub fn cable_label(c: &Cable) -> String {
    let spec = if c.sq > 0.0 {
        format!("{}C×{}sq", c.core_count, num(c.sq))
    } else {
        format!("{}C", c.core_count)
    };
    [
        c.reference.clone(),
        c.part_no.trim().to_string(),
        spec,
        c.length_m.map(|m| format!("{}m", num(m))).unwrap_or_default(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("  ")
}

/// シート上の次のケーブル参照記号 (ケーブルとハーネスの W 番号の続き。作図領域の`nextCableReference`と同じ)。
pub fn next_cable_reference(sheet: &Sheet) -> String {
    let prefix = crate::harness::HARNESS_PREFIX;
    let max = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Cable(c) => Some(c.reference.as_str()),
            Entity::Harness(h) => Some(h.name.as_str()),
            _ => None,
        })
        .filter_map(|n| n.strip_prefix(prefix))
        .filter_map(|n| n.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{}", max + 1)
}

/// [`next_cable_reference`]に、図面全体のケーブルのデバイスの番号も数えたもの (ほかのシートのケーブルと
/// 同じ番号にしない)。
pub fn next_cable_reference_in(devices: &Devices, sheet: &Sheet) -> String {
    let prefix = crate::harness::HARNESS_PREFIX;
    let number = |name: &str| name.strip_prefix(prefix).and_then(|n| n.parse::<u32>().ok());
    let used = devices
        .values()
        .filter(|d| d.kind == crate::device::DeviceKind::Cable)
        .filter_map(|d| number(&d.tag.product))
        .max()
        .unwrap_or(0);
    let here = number(&next_cable_reference(sheet)).unwrap_or(1);
    format!("{prefix}{}", here.max(used + 1))
}

/// 着いたピンの位置から、部品に着く端の棒の両端 (上→下、同じ高さなら左→右に並べた最初と最後)。
pub fn bar_ends(positions: &[Point]) -> Option<(Point, Point)> {
    let order = |a: &&Point, b: &&Point| {
        (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap_or(std::cmp::Ordering::Equal)
    };
    let first = positions.iter().min_by(order)?;
    let last = positions.iter().max_by(order)?;
    Some((*first, *last))
}

/// 区間の線の太さ (mm)。配線 (0.35mm) より太く描く。
pub const RUN_STROKE_MM: f64 = 0.7;
/// 区間の斜線の印の半分の長さ (x・y方向それぞれ、mm)。
pub const RUN_SLASH_HALF_MM: f64 = 1.5;
/// 分岐の配線の端に添える芯の呼び名の文字高 (mm)。
pub const CORE_LABEL_MM: f64 = 1.5;

/// 区間のいちばん長い線分の中点 (同じ長さなら後ろの線分)。斜線の印・芯数・注記の基準。
pub fn run_mid(c: &Cable) -> Option<Point> {
    c.run
        .windows(2)
        .max_by(|a, b| {
            a[0].distance_to(&a[1])
                .partial_cmp(&b[0].distance_to(&b[1]))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|s| Point::new((s[0].x + s[1].x) / 2.0, (s[0].y + s[1].y) / 2.0))
}

/// 単線図の印: 区間の中点を通る45度の短い斜線。
pub fn run_slash(c: &Cable) -> Option<(Point, Point)> {
    let m = run_mid(c)?;
    let h = RUN_SLASH_HALF_MM;
    Some((Point::new(m.x - h, m.y + h), Point::new(m.x + h, m.y - h)))
}

/// 芯数の文字の位置 (斜線の右上)。
pub fn run_count_at(c: &Cable) -> Option<Point> {
    run_mid(c).map(|m| Point::new(m.x + 2.0, m.y - 2.0))
}

/// ケーブル注記の位置 (斜線の右下)。
pub fn run_label_at(c: &Cable) -> Option<Point> {
    run_mid(c).map(|m| Point::new(m.x + 3.5, m.y + 4.0))
}

/// 部品に着く端の棒: 端ごとに、着いたピンの先を結ぶ線分 (ピンが1本だけなら描かない)。
pub fn run_bars(sheet: &Sheet, defs: &[SymbolDef], c: &Cable) -> Vec<(Point, Point)> {
    RunEnd::BOTH
        .iter()
        .filter_map(|&end| {
            let positions: Vec<Point> = c
                .cores
                .iter()
                .filter_map(|k| k.end(end))
                .filter_map(|e| pin_end_position(sheet, defs, e))
                .collect();
            let (a, b) = bar_ends(&positions)?;
            (a.distance_to(&b) > 1e-6).then_some((a, b))
        })
        .collect()
}

/// 分岐の扇: 区間の端から各芯の配線の分岐側の端への線と、その芯の呼び名。
pub fn run_fans(sheet: &Sheet, c: &Cable) -> Vec<(Point, Point, String)> {
    let mut out = Vec::new();
    for end in RunEnd::BOTH {
        let Some(at) = c.run_end(end) else { continue };
        for core in &c.cores {
            if let Some(CoreEnd::Wire { wire }) = core.end(end) {
                if let Some(p) = breakout_point(sheet, c, end, *wire) {
                    out.push((at, p, core.core.clone()));
                }
            }
        }
    }
    out
}

/// 線分 `a-b` と `c-d` の交点の、`a-b` 上の位置 (0〜1)。交わらなければNone。
fn segment_hit(a: Point, b: Point, c: Point, d: Point) -> Option<f64> {
    let r = (b.x - a.x, b.y - a.y);
    let s = (d.x - c.x, d.y - c.y);
    let denom = r.0 * s.1 - r.1 * s.0;
    if denom.abs() < 1e-12 {
        return None;
    }
    let t = ((c.x - a.x) * s.1 - (c.y - a.y) * s.0) / denom;
    let u = ((c.x - a.x) * r.1 - (c.y - a.y) * r.0) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// 定義線 `a-b` が折れ線 `path` を横切るか。
pub(crate) fn crosses(a: Point, b: Point, path: &[Point]) -> bool {
    path.windows(2).any(|seg| segment_hit(a, b, seg[0], seg[1]).is_some())
}

/// 定義線 `a-b` が横切る配線を、`a`に近い順に返す (配線id, 線色)。1本の配線は1回だけ数える。
pub fn crossed_wires(sheet: &Sheet, a: Point, b: Point) -> Vec<(EntityId, String)> {
    let mut hits: Vec<(f64, EntityId, String)> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Wire(w) = e else { continue };
        let first = w
            .points
            .windows(2)
            .filter_map(|seg| segment_hit(a, b, seg[0], seg[1]))
            .fold(None::<f64>, |m, t| Some(m.map_or(t, |m| m.min(t))));
        if let Some(t) = first {
            hits.push((t, w.id, w.color.clone()));
        }
    }
    hits.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal).then(x.1.cmp(&y.1)));
    hits.into_iter().map(|(_, id, color)| (id, color)).collect()
}

/// シールドの楕円 (中心, 長半径, 短半径, 向きの角度 [度])。定義線ケーブルは定義線を少し長めに囲み、
/// 区間ケーブルは区間の斜線の印を囲む。
pub fn shield_ellipse(c: &Cable) -> Option<(Point, f64, f64, f64)> {
    if c.is_run() {
        return run_mid(c).map(|m| (m, 3.0, 2.0, -45.0));
    }
    let (a, b) = (c.points.first()?, c.points.get(1)?);
    let center = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    let angle = (b.y - a.y).atan2(b.x - a.x).to_degrees();
    Some((center, len / 2.0 + 2.5, 3.0, angle))
}

/// 使っている芯の呼び (ドレイン線を除く)。[`used_cores`]と同じ数え方。
fn used_core_names<'a>(sheet: &Sheet, c: &'a Cable) -> impl Iterator<Item = &'a str> {
    let live = |k: &crate::model::CableCore| {
        if c.is_run() {
            return k.end_a.is_some() && k.end_b.is_some();
        }
        k.wire.is_some_and(|w| matches!(sheet.entities.get(&w), Some(Entity::Wire(_))))
    };
    let names: Vec<&str> = c.cores.iter().filter(|k| !c.is_drain(k) && live(k)).map(|k| k.core.trim()).collect();
    names.into_iter()
}

/// 割り当てた芯のうち、配線が今もシートにあるもの。
fn live_cores<'a>(sheet: &'a Sheet, c: &'a Cable) -> impl Iterator<Item = &'a crate::model::Wire> + 'a {
    c.cores.iter().filter_map(move |core| match core.wire.and_then(|id| sheet.entities.get(&id)) {
        Some(Entity::Wire(w)) => Some(w),
        _ => None,
    })
}

/// 配線の端にある機器の参照記号 (ピンの参照記号部分。ネットラベルならその名前)。
fn end_devices(devices: &Devices, sheet: &Sheet, wires: &[&crate::model::Wire], first: bool) -> String {
    let defs = sheet_symbol_defs(sheet);
    let mut out: Vec<String> = Vec::new();
    for w in wires {
        let end = if first { w.points.first() } else { w.points.last() };
        let Some(end) = end else { continue };
        let label = endpoint_label(devices, sheet, &defs, end);
        let device = label.split(':').next().unwrap_or("").trim().to_string();
        if !device.is_empty() && !out.contains(&device) {
            out.push(device);
        }
    }
    out.sort_by(|a, b| natural_cmp(a, b));
    out.join(", ")
}

/// "A, B" の形の2つの欄を、重ねずに1つにする。
fn join_names(a: &str, b: &str) -> String {
    let mut out: Vec<&str> = a.split(", ").chain(b.split(", ")).filter(|s| !s.is_empty()).collect();
    out.sort_by(|a, b| natural_cmp(a, b));
    out.dedup();
    out.join(", ")
}

/// ケーブル一覧の行 ([`CABLE_LIST_COLUMNS`] と同じ並び)。全シート (配置比較用の複製は除く) の
/// ケーブルを参照記号順 (数字は数値順) に。
pub fn cable_list_rows(project: &Project) -> Vec<Vec<String>> {
    let mut rows: Vec<(String, Vec<String>)> = Vec::new();
    for drawings in crate::cable_device::cables(project) {
        let mut merged: Vec<String> = Vec::new();
        let mut used_names: BTreeSet<&str> = BTreeSet::new();
        for &(sheet, c) in &drawings {
            let (from, to) = if c.is_run() {
                (run_end_devices(project, sheet, c, RunEnd::A), run_end_devices(project, sheet, c, RunEnd::B))
            } else {
                let wires: Vec<&crate::model::Wire> = live_cores(sheet, c).collect();
                (end_devices(&project.devices, sheet, &wires, true), end_devices(&project.devices, sheet, &wires, false))
            };
            let used = used_cores(sheet, c);
            used_names.extend(used_core_names(sheet, c));
            let row = vec![
                    c.reference.clone(),
                    c.part_no.clone(),
                    c.core_count.to_string(),
                    if c.sq > 0.0 { num(c.sq) } else { String::new() },
                    c.length_m.map(num).unwrap_or_default(),
                    from,
                    to,
                    used.to_string(),
                    c.core_count.saturating_sub(used).to_string(),
                    match &c.shield {
                        Some(s) if s.grounded => project.lang.pick("あり (接地)", "Yes (grounded)").to_string(),
                        Some(_) => project.lang.pick("あり", "Yes").to_string(),
                        None => String::new(),
                    },
                    sheet.name.clone(),
                ];
            if merged.is_empty() {
                merged = row;
            } else {
                for column in [5, 6, 10] {
                    merged[column] = join_names(&merged[column], &row[column]);
                }
            }
        }
        let Some(&(_, first)) = drawings.first() else { continue };
        // 図が2つ以上のケーブルは、使っている芯を呼びで数える
        if drawings.len() > 1 {
            merged[7] = used_names.len().to_string();
            merged[8] = first.core_count.saturating_sub(used_names.len()).to_string();
        }
        rows.push((first.reference.clone(), merged));
    }
    rows.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    rows.into_iter().map(|(_, r)| r).collect()
}

/// ケーブル一覧CSV。見出しは [`CABLE_LIST_COLUMNS`]。
pub fn cable_list_csv(project: &Project) -> String {
    let mut out = cable_list_columns(project.lang).join(",");
    out.push('\n');
    for row in cable_list_rows(project) {
        out.push_str(&csv_row(&row));
        out.push('\n');
    }
    out
}

/// 部品表のケーブル行 (型番ごと。部品表の先頭5列の形)。数量は長さが全部分かっていれば
/// 合計の長さ (`12.50 m`)、1本でも長さが無ければ本数。型番の無いケーブルは載せない。
pub fn cable_bom_rows(project: &Project) -> Vec<Vec<String>> {
    let mut groups: BTreeMap<String, (Vec<String>, Vec<Option<f64>>)> = BTreeMap::new();
    for drawings in crate::cable_device::cables(project) {
        let Some(&(_, c)) = drawings.first() else { continue };
        let part = c.part_no.trim();
        if part.is_empty() {
            continue;
        }
        let g = groups.entry(part.to_string()).or_default();
        g.0.push(c.reference.clone());
        g.1.push(c.length_m);
    }
    groups
        .into_iter()
        .map(|(part, (mut refs, lengths))| {
            refs.sort_by(|a, b| natural_cmp(a, b));
            let qty = if lengths.iter().all(Option::is_some) {
                format!("{:.2} m", lengths.iter().flatten().sum::<f64>())
            } else {
                lengths.len().to_string()
            };
            vec![String::new(), crate::reports::join_references(&refs), part, project.lang.pick(BOM_CABLE_KIND, "Cable").to_string(), qty]
        })
        .collect()
}

/// シート上のケーブルのERC:
/// - 割り当てた芯が芯数を超えていれば Error ([`CABLE_CORE_OVERFLOW`]。区間ケーブルは芯の数)
/// - 1本のケーブルの芯2本が同じネットにあれば Error ([`CABLE_CORES_SHORTED`]。端子台の渡りだけで
///   つながる芯は意図した共通接続なので数えない)
/// - 区間ケーブルの芯の行き先が無ければ Error ([`CABLE_CORE_UNASSIGNED`])
/// - 芯が着く部品から1本線の端が [`RUN_END_DETACH_MM`] より離れていれば Warning ([`CABLE_RUN_END_DETACHED`])
pub fn check_cables(sheet: &Sheet) -> Vec<Diagnostic> {
    check_sheet(sheet, None)
}

/// [`check_cables`]に、ほかのシートと突き合わせて分かる指摘 ([`crate::cable_device::check_devices`]) を
/// 足したもの。ほかのシートの部品へ行く芯は、外れた端にしない。
pub fn check_cables_in(project: &Project, sheet: &Sheet) -> Vec<Diagnostic> {
    check_cables_with(&CableIndex::new(project), sheet)
}

/// [`check_cables_in`]の、作っておいた索引を使う版。
pub(crate) fn check_cables_with(index: &CableIndex, sheet: &Sheet) -> Vec<Diagnostic> {
    let mut out = check_sheet(sheet, Some(index));
    out.extend(index.check_devices(sheet));
    out
}

/// シートだけで調べたケーブルの指摘を、ほかのシートも見たものに置き換える。
pub(crate) fn recheck_cables(index: &CableIndex, sheet: &Sheet, diags: &mut Vec<Diagnostic>) {
    let local = check_cables(sheet);
    diags.retain(|d| !local.iter().any(|l| l.code == d.code && l.entity_ids == d.entity_ids && l.message == d.message));
    diags.extend(check_cables_with(index, sheet));
}

fn check_sheet(sheet: &Sheet, index: Option<&CableIndex>) -> Vec<Diagnostic> {
    let defs = sheet_symbol_defs(sheet);
    let nets = crate::netlist::extract_netlist_without_jumpers(sheet, &defs);
    let mut out = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        let diag = |severity: Severity, code: &str, message: crate::lang::Text| Diagnostic {
            severity,
            code: code.into(),
            message,
            sheet_id: sheet.id,
            entity_ids: vec![c.id],
        };
        let used = if c.is_run() {
            c.cores.iter().filter(|k| !c.is_drain(k)).count()
        } else {
            live_cores(sheet, c).count() - c.cores.iter().filter(|k| c.is_drain(k) && k.wire.is_some()).count()
        };
        if used > c.core_count {
            out.push(diag(
                Severity::Error,
                CABLE_CORE_OVERFLOW,
                crate::t!("ケーブル {} に {} 本の配線が割り当てられていますが、芯数は {} です", "Cable {} has {} wires assigned, but its core count is {}"; c.reference, used, c.core_count),
            ));
        }
        // 芯2本が同じネット = 短絡 (偽の分岐ブロックや、1本の配線を複数のピンに触れさせた図で起こる)
        let mut by_net: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
        for core in &c.cores {
            let net = nets.iter().position(|n| {
                if c.is_run() {
                    n.cable_cores.iter().any(|k| k.cable_id == c.id && k.core == core.core)
                } else {
                    core.wire.is_some_and(|w| n.wire_ids.contains(&w))
                }
            });
            if let Some(i) = net {
                by_net.entry(i).or_default().push(core.core.as_str());
            }
        }
        for names in by_net.values().filter(|v| v.len() >= 2) {
            out.push(diag(
                Severity::Error,
                CABLE_CORES_SHORTED,
                crate::t!("ケーブル {} の芯 {} が同じネットに繋がっています (短絡)", "Cores {1} of cable {0} are on the same net (short circuit)"; c.reference,
                    names.join(", ")),
            ));
        }
        if !c.is_run() {
            continue;
        }
        let mut missing: Vec<&str> = Vec::new();
        for k in &c.cores {
            let drain = c.is_drain(k) && (k.end_a.is_some() || k.end_b.is_some());
            let mut gone = false;
            for end in RunEnd::BOTH.into_iter().map(|end| k.end(end)) {
                let Some(e) = end else {
                    gone |= !drain;
                    continue;
                };
                if end_is_live(sheet, &defs, end) {
                    continue;
                }
                match index.map_or(Far::Missing, |i| i.far(e, &k.core)) {
                    Far::Connected => {}
                    Far::Missing => gone = true,
                    Far::NoContact(why) => {
                        out.push(diag(Severity::Error, CABLE_CORE_UNASSIGNED, crate::lang::Text::new(format!("ケーブル {} の芯 {}: {why}", c.reference, k.core), format!("Cable {} core {}: {}", c.reference, k.core, why.get(crate::lang::Lang::En)))));
                    }
                }
            }
            if gone {
                missing.push(k.core.as_str());
            }
        }
        if !missing.is_empty() {
            let (reference, list) = (&c.reference, missing.join(", "));
            let are = crate::lang::cores_of(&list, missing.len(), reference);
            out.push(diag(
                Severity::Error,
                CABLE_CORE_UNASSIGNED,
                crate::t!("ケーブル {reference} の芯 {list} の行き先がありません (端が未設定か、指す部品・ピン・配線が消えています)", "{are} missing a destination (an end is not set, or the part, pin or wire it points to has been removed)"),
            ));
        }
        for end in RunEnd::BOTH {
            let Some(at) = c.run_end(end) else { continue };
            let mut parts: Vec<EntityId> = Vec::new();
            for core in &c.cores {
                if let Some(CoreEnd::Pin { part, .. }) = core.end(end) {
                    if !parts.contains(part) {
                        parts.push(*part);
                    }
                }
            }
            for part in parts {
                let Some(d) = distance_to_part(sheet, &defs, part, at) else { continue };
                if d > RUN_END_DETACH_MM {
                    let reference = match sheet.entities.get(&part) {
                        Some(Entity::Symbol(s)) => s.reference.clone(),
                        _ => part.to_string(),
                    };
                    out.push(diag(
                        Severity::Warning,
                        CABLE_RUN_END_DETACHED,
                        crate::t!("ケーブル {} の1本線の端 {} が {} から {:.1}mm 離れています (線がどこへ行くか図から読めません)", "End {1} of the single line of cable {0} is {3:.1} mm away from {2} (the drawing does not show where the line goes)"; c.reference,
                            end.letter().to_uppercase(),
                            reference,
                            d),
                    ));
                }
            }
        }
    }
    out
}

/// 芯の行き先が今もシートにあるか (配線がある・部品にそのピンがある)。
fn end_is_live(sheet: &Sheet, defs: &[SymbolDef], end: Option<&CoreEnd>) -> bool {
    match end {
        None => false,
        Some(CoreEnd::Wire { wire }) => matches!(sheet.entities.get(wire), Some(Entity::Wire(_))),
        Some(pin @ CoreEnd::Pin { .. }) => pin_end_position(sheet, defs, pin).is_some(),
    }
}

/// 点から部品の外形 (図形とピンを含む外接矩形) までの距離 mm。部品が無ければNone。
fn distance_to_part(sheet: &Sheet, defs: &[SymbolDef], part: EntityId, at: Point) -> Option<f64> {
    let Some(Entity::Symbol(s)) = sheet.entities.get(&part) else {
        return None;
    };
    let def = crate::symbol::instance_symbol_def(s, defs)?;
    let pins = crate::pin_wiring::part_pins(s, &def);
    let mut points: Vec<Point> = pins.pins.iter().map(|p| Point::new(p.x, p.y)).collect();
    if let Some(b) = pins.bbox {
        points.push(b.min);
        points.push(b.max);
    }
    let first = *points.first()?;
    let mut rect = crate::tidy::Rect::from_corners(first, first);
    for p in points {
        rect.extend(p);
    }
    let dx = (rect.min.x - at.x).max(0.0).max(at.x - rect.max.x);
    let dy = (rect.min.y - at.y).max(0.0).max(at.y - rect.max.y);
    Some((dx * dx + dy * dy).sqrt())
}

/// 分岐側の端点: 芯の配線`wire`の端点のうち、区間の端`end`に近い方。配線か区間が無ければNone。
pub fn breakout_point(sheet: &Sheet, c: &Cable, end: RunEnd, wire: EntityId) -> Option<Point> {
    let at = c.run_end(end)?;
    let Some(Entity::Wire(w)) = sheet.entities.get(&wire) else {
        return None;
    };
    let (first, last) = (w.points.first()?, w.points.last()?);
    Some(if first.distance_to(&at) <= last.distance_to(&at) { *first } else { *last })
}

/// シート上の区間ケーブルの芯の配線の、分岐側の端点すべて (ERCの宙ぶらりん判定はここを繋がっていると数える)。
pub fn breakout_points(sheet: &Sheet) -> Vec<Point> {
    let mut out = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        for core in &c.cores {
            for end in RunEnd::BOTH {
                if let Some(CoreEnd::Wire { wire }) = core.end(end) {
                    out.extend(breakout_point(sheet, c, end, *wire));
                }
            }
        }
    }
    out
}

/// 分岐の配線の反対側 (部品や端子台へ行く側) の端点。
pub fn breakout_far_point(sheet: &Sheet, c: &Cable, end: RunEnd, wire: EntityId) -> Option<Point> {
    let near = breakout_point(sheet, c, end, wire)?;
    let Some(Entity::Wire(w)) = sheet.entities.get(&wire) else {
        return None;
    };
    let (a, b) = (w.points.first()?, w.points.last()?);
    Some(if a.distance_to(&near) < 1e-9 { *b } else { *a })
}

/// 区間ケーブルの分岐の配線 (芯そのもの。電線リストでは芯の行に畳み込む)。
pub fn breakout_wire_ids(sheet: &Sheet) -> BTreeSet<EntityId> {
    let mut out = BTreeSet::new();
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        for core in &c.cores {
            for end in RunEnd::BOTH {
                if let Some(CoreEnd::Wire { wire }) = core.end(end) {
                    out.insert(*wire);
                }
            }
        }
    }
    out
}

/// 帳票に載せる配線の仕様: 区間ケーブルの分岐の配線は線色・線径・品番を持たない (芯とケーブルが持つ) ので、
/// 空の項目を芯の線色・ケーブルの線径・型番で補った写しを返す。分岐の配線でなければそのまま。
pub fn effective_wire(sheet: &Sheet, w: &crate::model::Wire) -> crate::model::Wire {
    let mut out = w.clone();
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        for core in &c.cores {
            let hit = RunEnd::BOTH
                .iter()
                .any(|&end| matches!(core.end(end), Some(CoreEnd::Wire { wire }) if *wire == w.id));
            if !hit || !c.is_run() {
                continue;
            }
            if out.color.trim().is_empty() {
                out.color = core.color.clone();
            }
            if out.sq <= 0.0 {
                out.sq = core.sq_in(c);
            }
            if out.part_no.as_deref().is_none_or(|p| p.trim().is_empty()) && !c.part_no.trim().is_empty() {
                out.part_no = Some(c.part_no.trim().to_string());
            }
            return out;
        }
    }
    out
}

/// 点`at`にある端子 (`参照記号:端子`) かラベル名 (ケーブル一覧の両端の機器を書くために使う)。
///
/// ピンがあればピン (重なっていれば表記の辞書順で先のもの)、無ければラベル・印の名前、どちらも無ければ空。
pub(crate) fn endpoint_label(devices: &Devices, sheet: &Sheet, defs: &[SymbolDef], at: &Point) -> String {
    let by_id = crate::symbol::DefIndex::new(defs);
    let mut pins: Vec<(String, EntityId, String, String)> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for entity in sheet.entities.values() {
        match entity {
            Entity::Symbol(s) => {
                let Some(def) = by_id.get(s) else { continue };
                let here: Vec<String> = crate::netlist::pin_positions(s, &def)
                    .into_iter()
                    .filter(|(_, pos)| crate::netlist::same_point(pos, at))
                    .map(|p| p.0)
                    .collect();
                match def.net_name() {
                    Some(name) if !here.is_empty() => names.push(name.to_string()),
                    Some(_) => {}
                    None => pins.extend(here.into_iter().map(|no| (format!("{}:{no}", s.reference), s.id, s.reference.clone(), no))),
                }
            }
            Entity::NetLabel(l) if crate::netlist::same_point(&l.at, at) && !l.name.trim().is_empty() => {
                names.push(l.name.trim().to_string())
            }
            _ => {}
        }
    }
    match pins.into_iter().min_by(|a, b| a.0.cmp(&b.0)) {
        Some((_, id, reference, no)) => crate::conn::end_ref(devices, sheet, id, &reference, &no, None),
        None => names.into_iter().min().unwrap_or_default(),
    }
}

/// どれかのケーブルの芯になっている配線 (定義線ケーブルの芯の配線と、区間ケーブルの分岐の配線)。
/// 部品表の電線集約から除く (ケーブル行がもう数えている)。
pub fn core_wire_ids(sheet: &Sheet) -> BTreeSet<EntityId> {
    let mut out = breakout_wire_ids(sheet);
    out.extend(definition_core_labels(sheet).into_keys());
    out
}

/// 定義線ケーブルの芯の配線 → "W1/1" (電線リストの「ケーブル芯」列)。
pub fn definition_core_labels(sheet: &Sheet) -> BTreeMap<EntityId, String> {
    let mut out = BTreeMap::new();
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        for core in &c.cores {
            if let Some(w) = core.wire {
                out.insert(w, format!("{}/{}", c.reference, core.core));
            }
        }
    }
    out
}

/// 使っている芯の数: 定義線ケーブルは配線が今もある芯、区間ケーブルは両端のある芯。
fn used_cores(sheet: &Sheet, c: &Cable) -> usize {
    if c.is_run() {
        c.cores.iter().filter(|k| k.end_a.is_some() && k.end_b.is_some() && !c.is_drain(k)).count()
    } else {
        let drain = c.cores.iter().filter(|k| c.is_drain(k)).filter_map(|k| k.wire);
        let drain = drain.filter(|w| matches!(sheet.entities.get(w), Some(Entity::Wire(_)))).count();
        live_cores(sheet, c).count() - drain
    }
}

/// 区間ケーブルの端`end`側の機器 (ピンの行き先は部品の参照記号、分岐の配線は反対側の端の機器)。
fn run_end_devices(project: &Project, sheet: &Sheet, c: &Cable, end: RunEnd) -> String {
    let defs = sheet_symbol_defs(sheet);
    let mut out: Vec<String> = Vec::new();
    for core in &c.cores {
        let device = match core.end(end) {
            Some(CoreEnd::Pin { part, .. }) => match sheet
                .entities
                .get(part)
                .or_else(|| project.real_sheets().find_map(|s| s.entities.get(part)))
            {
                Some(Entity::Symbol(s)) => s.reference.clone(),
                _ => String::new(),
            },
            Some(CoreEnd::Wire { wire }) => breakout_far_point(sheet, c, end, *wire)
                .map(|far| endpoint_label(&project.devices, sheet, &defs, &far))
                .and_then(|label| label.split(':').next().map(|d| d.trim().to_string()))
                .unwrap_or_default(),
            None => String::new(),
        };
        if !device.is_empty() && !out.contains(&device) {
            out.push(device);
        }
    }
    out.sort_by(|a, b| natural_cmp(a, b));
    out.join(", ")
}

/// `CoreEnd::Pin`が指すピンの用紙上の位置 (`index`番目、省略 = 最初の接続点)。
/// 部品・ピンが無いとき、ピンでない行き先のときはNone。
pub fn pin_end_position(sheet: &Sheet, defs: &[SymbolDef], end: &CoreEnd) -> Option<Point> {
    let CoreEnd::Pin { part, pin, index, .. } = end else {
        return None;
    };
    let Some(Entity::Symbol(s)) = sheet.entities.get(part) else {
        return None;
    };
    let def = crate::symbol::instance_symbol_def(s, defs)?;
    pin_positions(s, &def)
        .into_iter()
        .filter(|(no, _)| no == pin)
        .nth(index.unwrap_or(1).saturating_sub(1) as usize)
        .map(|(_, p)| p)
}

/// 区間ケーブルの形を調べる ([`crate::command::Engine`]が置く・更新するときに通す)。
///
/// 区間が2点以上・どの芯も両端を持つ・芯の`wire` (定義線ケーブルの欄) は使わない・芯の呼び名が
/// 重ならない・1本の配線/1つのピンを2本の芯で使わない・配線の端が部品を、ピンの端が配線を指さない。
///
/// **行き先が今シートにあるかは調べない**: 部品や分岐の配線を先に消してからケーブルを消し、
/// 両方を元に戻すと、ケーブルは行き先より先に戻る。ここで断ると undo が失敗してケーブルが
/// 失われる。行き先の無い芯は ERC ([`CABLE_CORE_UNASSIGNED`]) が知らせる (仕様 §1)。
pub fn validate_run_cable(sheet: &Sheet, c: &Cable) -> Result<(), String> {
    if c.run.len() < 2 {
        return Err(format!("cable {} needs a run of at least two points", c.reference));
    }
    if let Some(name) = duplicate_core_name(c.cores.iter().map(|k| k.core.as_str())) {
        return Err(format!("ケーブル {} に芯の呼び名 {name} が2本あります。呼び名は芯ごとに変える", c.reference));
    }
    let mut used_wires: Vec<EntityId> = Vec::new();
    let mut used_pins: Vec<(EntityId, String, u32, Option<String>)> = Vec::new();
    for core in &c.cores {
        if core.wire.is_some() {
            return Err(format!(
                "cable {} core {}: a run cable assigns cores with end_a/end_b, not wire",
                c.reference, core.core
            ));
        }
        let drain = c.is_drain(core);
        for end in RunEnd::BOTH {
            let Some(e) = core.end(end) else {
                if drain && (core.end_a.is_some() || core.end_b.is_some()) {
                    continue;
                }
                return Err(format!("cable {} core {} has no end_{}", c.reference, core.core, end.letter()));
            };
            match e {
                CoreEnd::Wire { wire } => {
                    if matches!(sheet.entities.get(wire), Some(other) if !matches!(other, Entity::Wire(_))) {
                        return Err(format!(
                            "cable {} core {} end_{} points at {wire}, which is not a wire",
                            c.reference,
                            core.core,
                            end.letter()
                        ));
                    }
                    if used_wires.contains(wire) {
                        return Err(format!("cable {}: wire {wire} is used by two cores", c.reference));
                    }
                    used_wires.push(*wire);
                }
                CoreEnd::Pin { part, pin, index, contact } => {
                    if matches!(sheet.entities.get(part), Some(other) if !matches!(other, Entity::Symbol(_))) {
                        return Err(format!(
                            "cable {} core {} end_{} points at {part}, which is not a part",
                            c.reference,
                            core.core,
                            end.letter()
                        ));
                    }
                    // 1本のポートのピンには接点が違えば何本でも着く (接点がブロックにあるかは ERC が見る)
                    let key = (*part, pin.clone(), index.unwrap_or(1), contact.clone());
                    if used_pins.contains(&key) {
                        return Err(format!("cable {}: pin {pin} of {part} is used by two cores", c.reference));
                    }
                    used_pins.push(key);
                }
            }
        }
    }
    Ok(())
}

/// 前後の空白を除いて2回出てくる芯の呼び名 (最初に重なったもの)。重なりが無ければNone。
pub fn duplicate_core_name<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    names.into_iter().map(str::trim).find(|n| !seen.insert(*n)).map(str::to_string)
}

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_support {
    //! 区間ケーブルのテスト用の図面 (model・io・command・netlist・verify・reports・svg・cable_run のテストが共有する)。
    use crate::command::{Command, Engine};
    use crate::geometry::Point;
    use crate::model::*;
    use uuid::Uuid;

    /// `connector_{n}p` のインスタンス。`mirror`ならピンが左向き (x - 7.5) になる。
    pub fn connector(n: usize, reference: &str, x: f64, y: f64, mirror: bool) -> SymbolInstance {
        SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: format!("connector_{n}p"),
            at: Point::new(x, y),
            rotation: 0,
            mirror,
            reference: reference.into(),
            value: String::new(),
            attrs: Default::default(),
        }
    }

    /// 黒 0.3sq の配線。
    pub fn wire(points: &[(f64, f64)]) -> Wire {
        Wire {
            id: Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            color: "black".into(),
            sq: 0.3,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        }
    }

    /// 配線 `wire` を芯 (線色 `color`) の端にもつ区間ケーブル (線径 `sq`・型番 `part_no`) をシートへ入れる。
    pub fn attach_breakout_core(sheet: &mut Sheet, wire: EntityId, color: &str, sq: f64, part_no: &str) {
        let cable = Cable {
            id: Uuid::new_v4(),
            reference: "W1".into(),
            part_no: part_no.into(),
            core_count: 1,
            sq,
            points: Vec::new(),
            cores: vec![CableCore {
                core: "C1".into(),
                color: color.into(),
                wire: None,
                end_a: Some(CoreEnd::Wire { wire }),
                end_b: None,
                sq: None,
            }],
            shield: None,
            length_m: None,
            run: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)],
            device: None,
        };
        insert(sheet, Entity::Cable(cable));
    }

    /// エンティティをシートへ入れてidを返す。
    pub fn insert(sheet: &mut Sheet, e: Entity) -> EntityId {
        let id = e.id();
        sheet.entities.insert(id, e);
        id
    }

    /// 部品`part`の端子`pin`に直接着く芯の端。
    pub fn pin_end(part: EntityId, pin: &str) -> CoreEnd {
        CoreEnd::Pin { part, pin: pin.into(), index: None, contact: None }
    }

    /// 芯1本。
    pub fn core(name: &str, color: &str, a: CoreEnd, b: CoreEnd) -> CableCore {
        CableCore { core: name.into(), color: color.into(), wire: None, end_a: Some(a), end_b: Some(b), sq: None }
    }

    /// 区間ケーブル (型番`CAB`、長さ未記入)。区間は (0,0)→(10,0) に固定。分岐の配線を持つ芯を
    /// 使うテストは、配線のどちらの端が分岐側かを決めるために`run`を置き直す。
    pub fn run_cable(reference: &str, sq: f64, cores: Vec<CableCore>) -> Entity {
        Entity::Cable(Cable {
            id: Uuid::new_v4(),
            reference: reference.into(),
            part_no: "CAB".into(),
            core_count: cores.len(),
            sq,
            points: Vec::new(),
            cores,
            shield: None,
            length_m: None,
            run: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)],
            device: None,
        })
    }

    /// `original`の配置比較用の複製シートをプロジェクトの末尾に足す。
    pub fn add_layout_copy(project: &mut Project, original: usize) {
        let mut copy = project.sheets[original].clone();
        copy.id = Uuid::new_v4();
        copy.variant_of = Some(project.sheets[original].id);
        project.sheets.push(copy);
    }

    /// LTEハーネス45の芯 (呼び名, 線色)。
    pub const LTE_CORES: [(&str, &str); 4] =
        [("VBUS", "red"), ("D-", "white"), ("D+", "green"), ("GND", "black")];

    /// LTEハーネス45の図面とid。
    pub struct Lte {
        pub sheet: Sheet,
        pub cable: EntityId,
        pub usb: EntityId,
        pub wires: Vec<EntityId>,
    }

    /// 基板 J45 (connector_4p、(50,100)、ピンは x=57.5 の y=92.5/97.5/102.5/107.5 で右向き) から
    /// 芯ごとの配線4本が x=77.5 まで出て、区間 (80,100)→(192.5,100) が USB1 (connector_4p を
    /// 反転して (200,100)、ピンは x=192.5 で左向き) に着く。芯は VBUS / D- / D+ / GND をピン順に。
    pub fn lte_sheet() -> Lte {
        let mut sheet = Sheet::new("Sheet1", PaperSize::A3, Orientation::Landscape);
        insert(&mut sheet, Entity::Symbol(connector(4, "J45", 50.0, 100.0, false)));
        let usb = insert(&mut sheet, Entity::Symbol(connector(4, "USB1", 200.0, 100.0, true)));
        let mut wires = Vec::new();
        let mut cores = Vec::new();
        for (i, (name, color)) in LTE_CORES.into_iter().enumerate() {
            let y = 92.5 + 5.0 * i as f64;
            let mut w = wire(&[(57.5, y), (77.5, y)]);
            w.color = color.into();
            let id = insert(&mut sheet, Entity::Wire(w));
            wires.push(id);
            cores.push(CableCore {
                core: name.into(),
                color: color.into(),
                wire: None,
                end_a: Some(CoreEnd::Wire { wire: id }),
                end_b: Some(CoreEnd::Pin { part: usb, pin: (i + 1).to_string(), index: None, contact: None }),
                sq: None,
            });
        }
        let cable = Cable {
            id: Uuid::new_v4(),
            reference: "W45".into(),
            part_no: String::new(),
            core_count: 4,
            sq: 0.2,
            points: Vec::new(),
            cores,
            shield: None,
            length_m: Some(0.3),
            run: vec![Point::new(80.0, 100.0), Point::new(192.5, 100.0)],
            device: None,
        };
        let cable = insert(&mut sheet, Entity::Cable(cable));
        Lte { sheet, cable, usb, wires }
    }

    /// 3.5mm AUXケーブル: J1 (connector_3p、(50,50)、ピン x=57.5 の y=45/50/55) と J2 (反転、(150,50)、
    /// ピン x=142.5) を全長1本線の区間 (57.5,50)→(142.5,50) で結ぶ。芯 L / R / GND はどちらの端もピン。
    /// 戻り値は (シート, ケーブルid)。
    pub fn aux_sheet() -> (Sheet, EntityId) {
        let mut sheet = Sheet::new("Sheet1", PaperSize::A3, Orientation::Landscape);
        let j1 = insert(&mut sheet, Entity::Symbol(connector(3, "J1", 50.0, 50.0, false)));
        let j2 = insert(&mut sheet, Entity::Symbol(connector(3, "J2", 150.0, 50.0, true)));
        let cores = ["L", "R", "GND"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| CableCore {
                core: name.into(),
                end_a: Some(CoreEnd::Pin { part: j1, pin: (i + 1).to_string(), index: None, contact: None }),
                end_b: Some(CoreEnd::Pin { part: j2, pin: (i + 1).to_string(), index: None, contact: None }),
                ..Default::default()
            })
            .collect();
        let cable = Cable {
            id: Uuid::new_v4(),
            reference: "W58".into(),
            part_no: String::new(),
            core_count: 3,
            sq: 0.0,
            points: Vec::new(),
            cores,
            shield: None,
            length_m: None,
            run: vec![Point::new(57.5, 50.0), Point::new(142.5, 50.0)],
            device: None,
        };
        let id = insert(&mut sheet, Entity::Cable(cable));
        (sheet, id)
    }

    /// シート上のケーブル。
    pub fn cable_of(sheet: &Sheet, id: EntityId) -> &Cable {
        match &sheet.entities[&id] {
            Entity::Cable(c) => c,
            other => panic!("ケーブルではない: {other:?}"),
        }
    }

    /// シートを1枚だけ持つプロジェクト (シートのidはプロジェクトの先頭シートのものにそろえる)。
    pub fn project_with(mut sheet: Sheet) -> Project {
        let mut project = Project::new("t");
        sheet.id = project.sheets[0].id;
        project.sheets[0] = sheet;
        project
    }

    /// シートを1枚だけ持つエンジンと、そのシートid。
    pub fn engine_with(sheet: Sheet) -> (Engine, SheetId) {
        let project = project_with(sheet);
        let id = project.sheets[0].id;
        (Engine::new(project), id)
    }

    /// 横3本の配線 (y=10,20,30)。各配線は左の抵抗 L{i} と右の抵抗 R{i} を繋ぐ。
    /// 線色は黒・白・赤。戻り値は (エンジン, シートid, 配線id 3本)。
    pub fn three_wires() -> (Engine, crate::model::SheetId, Vec<EntityId>) {
        let mut engine = Engine::new(Project::new("ケーブル"));
        let sheet_id = engine.project().sheets[0].id;
        let mut wires = Vec::new();
        for (i, color) in ["black", "white", "red"].into_iter().enumerate() {
            let y = 10.0 * (i + 1) as f64;
            for (r, x) in [(format!("L{}", i + 1), 7.5), (format!("R{}", i + 1), 92.5)] {
                let s = Entity::Symbol(SymbolInstance {
                    device: None,
                    function: None,
                    id: Uuid::new_v4(),
                    symbol_id: "resistor".into(),
                    at: Point::new(x, y),
                    rotation: 0,
                    mirror: false,
                    reference: r,
                    value: String::new(),
                    attrs: Default::default(),
                });
                engine.execute(Command::AddEntity { sheet_id, entity: s }).unwrap();
            }
            let w = Wire {
                id: Uuid::new_v4(),
                points: vec![Point::new(15.0, y), Point::new(85.0, y)],
                color: color.into(),
                sq: 1.25,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: None,
                dashed: false, weight_mm: None,
                net_fixed: false,
                number: None,
                net_name: None,
            };
            wires.push(w.id);
            engine.execute(Command::AddEntity { sheet_id, entity: Entity::Wire(w) }).unwrap();
        }
        (engine, sheet_id, wires)
    }

    pub fn cable(core_count: usize, a: (f64, f64), b: (f64, f64)) -> Cable {
        Cable {
            id: Uuid::new_v4(),
            reference: "W1".into(),
            part_no: "SAMPLE-CBL".into(),
            core_count,
            sq: 1.25,
            points: vec![Point::new(a.0, a.1), Point::new(b.0, b.1)],
            cores: Vec::new(),
            shield: None,
            length_m: Some(12.5),
            run: Vec::new(),
            device: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{cable, three_wires};
    use super::*;
    use crate::command::{Command, Engine};
    use crate::model::{CableShield, CoreEnd};
    use uuid::Uuid;

    fn placed(engine: &Engine, sheet_id: crate::model::SheetId) -> Cable {
        engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Cable(c) => Some(c.clone()),
                _ => None,
            })
            .expect("ケーブル")
    }

    /// Placing a cable assigns the wires its definition line crosses as cores 1, 2, 3 in order from the line's start, each with the wire's colour; one undo removes the cable.
    /// ケーブルを置くと、定義線が横切った配線が始点に近い順に芯1・2・3として割り当たり、芯の色は配線の線色になる。undo一発でケーブルが消える。
    #[test]
    fn placing_a_cable_assigns_the_crossed_wires_as_cores_in_order() {
        let (mut engine, sheet_id, wires) = three_wires();
        // 下 (y=35) から上 (y=5) へ引く: 始点に近いのは赤 (y=30)
        engine
            .execute(Command::AddCable { sheet_id, cable: cable(4, (55.0, 35.0), (45.0, 5.0)) })
            .unwrap();
        let c = placed(&engine, sheet_id);
        let cores: Vec<(&str, &str, Option<EntityId>)> =
            c.cores.iter().map(|k| (k.core.as_str(), k.color.as_str(), k.wire)).collect();
        assert_eq!(
            cores,
            [("1", "red", Some(wires[2])), ("2", "white", Some(wires[1])), ("3", "black", Some(wires[0]))]
        );
        engine.undo().unwrap();
        assert!(engine.project().sheet(sheet_id).unwrap().entities.values().all(|e| !matches!(e, Entity::Cable(_))));
    }

    /// A cable placed with no core count takes as many cores as wires it crosses; wires the line does not reach are left out.
    /// 芯数を指定せずに置いたケーブルは、横切った配線の本数を芯数にする。定義線が届かない配線は入らない。
    #[test]
    fn a_cable_without_a_core_count_takes_the_number_of_crossed_wires() {
        let (mut engine, sheet_id, _) = three_wires();
        engine
            .execute(Command::AddCable { sheet_id, cable: cable(0, (50.0, 5.0), (50.0, 25.0)) })
            .unwrap();
        let c = placed(&engine, sheet_id);
        assert_eq!(c.cores.len(), 2, "y=30の配線には届かない");
        assert_eq!(c.core_count, 2);
    }

    /// The label next to a cable reads designator, part number, cores times gauge and length.
    /// ケーブルの注記は参照記号・型番・芯数×線径・長さの順に並ぶ。
    #[test]
    fn the_cable_label_reads_designator_part_cores_gauge_and_length() {
        assert_eq!(cable_label(&cable(4, (0.0, 0.0), (1.0, 1.0))), "W1  SAMPLE-CBL  4C×1.25sq  12.5m");
        let bare = Cable { part_no: String::new(), sq: 0.0, length_m: None, ..cable(2, (0.0, 0.0), (1.0, 1.0)) };
        assert_eq!(cable_label(&bare), "W1  2C");
    }

    /// Assigning more wires than the cable has cores is an ERC error naming the cable.
    /// ケーブルの芯数より多い配線を割り当てるとERCのErrorになり、そのケーブルを指す。
    #[test]
    fn more_assigned_wires_than_cores_is_an_erc_error() {
        let (mut engine, sheet_id, _) = three_wires();
        engine
            .execute(Command::AddCable { sheet_id, cable: cable(2, (50.0, 5.0), (50.0, 35.0)) })
            .unwrap();
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let diags = check_cables(sheet);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, CABLE_CORE_OVERFLOW);
        assert_eq!(diags[0].severity, Severity::Error);
        assert!(diags[0].message.contains("W1"));
    }

    /// In the BOM, cables are counted per part number: by total length when every cable has a length, otherwise by the number of cables; a cable without a part number is left out.
    /// 部品表ではケーブルを型番ごとに数え、全部に長さがあれば合計の長さ、1本でも無ければ本数にする。型番の無いケーブルは載せない。
    #[test]
    fn the_bom_counts_cables_per_part_number() {
        let (mut engine, sheet_id, _) = three_wires();
        for (r, len, part) in [("W1", Some(12.5), "SAMPLE-CBL"), ("W2", Some(3.0), "SAMPLE-CBL"), ("W3", None, "SAMPLE-X"), ("W4", None, "")] {
            let c = Cable { reference: r.into(), length_m: len, part_no: part.into(), ..cable(2, (50.0, 5.0), (50.0, 25.0)) };
            engine.execute(Command::AddCable { sheet_id, cable: c }).unwrap();
        }
        assert_eq!(
            cable_bom_rows(engine.project()),
            vec![
                vec![String::new(), "W1, W2".into(), "SAMPLE-CBL".into(), BOM_CABLE_KIND.into(), "15.50 m".into()],
                vec![String::new(), "W3".into(), "SAMPLE-X".into(), BOM_CABLE_KIND.into(), "1".into()],
            ]
        );
        assert!(crate::reports::bom_rows(engine.project()).iter().any(|r| r[2] == "SAMPLE-CBL"), "部品表に載る");
    }

    /// The printed sheet draws the cable's definition line, the shield ellipse when it has a shield, and the label.
    /// 印刷される図面には、ケーブルの定義線と、シールドがあればシールドの楕円、注記が描かれる。
    #[test]
    fn the_printed_sheet_draws_the_definition_line_shield_and_label() {
        let (mut engine, sheet_id, _) = three_wires();
        let mut c = cable(4, (50.0, 5.0), (50.0, 35.0));
        c.shield = Some(CableShield { grounded: false, ..Default::default() });
        engine.execute(Command::AddCable { sheet_id, cable: c }).unwrap();
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let svg = crate::svg::project_sheet_to_svg(engine.project(), sheet_id, &sheet_symbol_defs(sheet)).unwrap();
        assert!(svg.contains("<ellipse"), "シールド");
        assert!(svg.contains("W1  SAMPLE-CBL  4C×1.25sq  12.5m"), "注記");
    }

    /// The printed sheet of a definition-line cable without a shield has no ellipse, as on the screen.
    /// シールドのない定義線ケーブルは、画面と同じく、印刷される図面に楕円を描かない。
    #[test]
    fn the_printed_sheet_of_an_unshielded_cable_has_no_ellipse() {
        let (mut engine, sheet_id, _) = three_wires();
        engine.execute(Command::AddCable { sheet_id, cable: cable(4, (50.0, 5.0), (50.0, 35.0)) }).unwrap();
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let svg = crate::svg::project_sheet_to_svg(engine.project(), sheet_id, &sheet_symbol_defs(sheet)).unwrap();
        assert!(!svg.contains("<ellipse"), "シールドなし");
        assert!(svg.contains("W1  SAMPLE-CBL"), "注記");
    }

    /// A cable whose definition line does not have two points or that has no cores is refused; a core whose wire is not on the sheet (deleted earlier) is accepted and left to ERC, so undoing a cable deletion never fails.
    /// 定義線が2点でない・芯数が0のケーブルは拒否される。芯の配線がシートに無い (先に消された) だけなら受け付けてERCに任せる (ケーブルの削除の取り消しが失敗しないように)。
    #[test]
    fn a_malformed_cable_is_refused() {
        let (mut engine, sheet_id, _) = three_wires();
        let mut one_point = cable(2, (0.0, 0.0), (1.0, 1.0));
        one_point.points.pop();
        let zero = cable(0, (0.0, 0.0), (1.0, 1.0));
        for c in [one_point, zero] {
            assert!(engine.execute(Command::AddEntity { sheet_id, entity: Entity::Cable(c) }).is_err());
        }
        let mut stray = cable(2, (0.0, 0.0), (1.0, 1.0));
        stray.cores = vec![crate::model::CableCore { core: "1".into(), color: String::new(), wire: Some(Uuid::new_v4()), ..Default::default() }];
        engine.execute(Command::AddEntity { sheet_id, entity: Entity::Cable(stray) }).unwrap();
    }

    /// A definition-line cable whose core wire was deleted still renders in the netlist, ERC, cable list, wire list, BOM and printed sheet without panicking; it can be renamed, and deleting it then undoing twice brings back both the cable and the wire.
    /// 芯の配線が消えた定義線ケーブルでも、ネットリスト・ERC・ケーブル一覧・電線リスト・部品表・印刷図面は落ちずに作れる。名前も変えられ、ケーブルを消してから2回元に戻すとケーブルも配線も戻る。
    #[test]
    fn a_definition_cable_whose_wire_is_gone_still_works() {
        let (mut engine, sheet_id, wires) = three_wires();
        engine.execute(Command::AddCable { sheet_id, cable: cable(3, (50.0, 5.0), (50.0, 35.0)) }).unwrap();
        let before = engine.project().sheet(sheet_id).unwrap().entities.len();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![wires[1]] }).unwrap();
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let defs = sheet_symbol_defs(sheet);
        let _ = crate::netlist::extract_netlist(sheet, &defs);
        let _ = check_cables(sheet);
        let _ = crate::verify::verify_sheet(sheet, &defs);
        let _ = cable_list_rows(engine.project());
        let _ = crate::reports::wire_list_csv(engine.project());
        let _ = cable_bom_rows(engine.project());
        let _ = crate::svg::project_sheet_to_svg(engine.project(), sheet_id, &defs).unwrap();
        let mut c = placed(&engine, sheet_id);
        c.reference = "W2".into();
        let cable_id = c.id;
        engine.execute(Command::UpdateEntity { sheet_id, entity: Entity::Cable(c) }).unwrap();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![cable_id] }).unwrap();
        engine.undo().unwrap();
        engine.undo().unwrap();
        engine.undo().unwrap();
        assert_eq!(engine.project().sheet(sheet_id).unwrap().entities.len(), before);
    }

    /// A run cable is refused when a core lacks an end, reuses a wire or a pin, points a wire end at a part or a pin end at a wire, still uses the definition-line field, or the run has fewer than two points; a definition-line cable with core ends is refused too. An end whose wire, part or pin is not on the sheet is accepted (ERC reports it).
    /// 区間ケーブルは、端の無い芯・同じ配線やピンの使い回し・配線の端が部品を指す/ピンの端が配線を指す芯・定義線用の欄を使った芯・2点未満の区間があれば断る。芯の行き先を持つ定義線ケーブルも断る。行き先の配線・部品・ピンがシートに無いだけなら受け付ける (ERCが知らせる)。
    #[test]
    fn a_run_cable_is_checked_when_placed() {
        let lte = test_support::lte_sheet();
        let mut sheet = lte.sheet.clone();
        let cable = test_support::cable_of(&sheet, lte.cable).clone();
        sheet.entities.remove(&lte.cable);
        let (mut engine, sheet_id) = test_support::engine_with(sheet);
        let bad = |f: &dyn Fn(&mut Cable)| {
            let mut c = cable.clone();
            c.id = Uuid::new_v4();
            f(&mut c);
            c
        };
        let refused = [
            bad(&|c| c.cores[0].end_a = None),
            bad(&|c| c.cores[3].end_a = Some(CoreEnd::Wire { wire: lte.wires[0] })),
            bad(&|c| c.cores[3].end_b = Some(CoreEnd::Pin { part: lte.usb, pin: "1".into(), index: None, contact: None })),
            bad(&|c| c.cores[1].end_a = Some(CoreEnd::Wire { wire: lte.usb })),
            bad(&|c| c.cores[1].end_b = Some(CoreEnd::Pin { part: lte.wires[0], pin: "1".into(), index: None, contact: None })),
            bad(&|c| c.cores[0].wire = Some(lte.wires[0])),
            bad(&|c| c.run.truncate(1)),
            bad(&|c| {
                c.run.clear();
                c.points = vec![Point::new(0.0, 0.0), Point::new(1.0, 1.0)];
            }),
        ];
        for c in refused {
            assert!(
                engine.execute(Command::AddEntity { sheet_id, entity: Entity::Cable(c) }).is_err(),
                "断るはず"
            );
        }
        // 行き先がシートに無い (先に消された) だけの芯は形として正しいので受け付け、ERCが知らせる
        let gone = [
            bad(&|c| c.cores[1].end_b = Some(CoreEnd::Pin { part: lte.usb, pin: "9".into(), index: None, contact: None })),
            bad(&|c| c.cores[2].end_a = Some(CoreEnd::Wire { wire: Uuid::new_v4() })),
            bad(&|c| c.cores[2].end_b = Some(CoreEnd::Pin { part: Uuid::new_v4(), pin: "1".into(), index: None, contact: None })),
        ];
        for c in gone {
            let id = c.id;
            engine.execute(Command::AddEntity { sheet_id, entity: Entity::Cable(c) }).unwrap();
            engine.execute(Command::DeleteEntities { sheet_id, ids: vec![id] }).unwrap();
        }
        engine.execute(Command::AddEntity { sheet_id, entity: Entity::Cable(cable) }).unwrap();
    }

    /// Two cores of a run cable with the same name (after trimming spaces) are refused when placed, naming the duplicate.
    /// 区間ケーブルの芯2本が同じ呼び名 (前後の空白を除いて) なら置くときに断り、重なった呼び名を示す。
    #[test]
    fn a_run_cable_with_duplicate_core_names_is_refused() {
        let lte = test_support::lte_sheet();
        let mut sheet = lte.sheet.clone();
        let mut cable = test_support::cable_of(&sheet, lte.cable).clone();
        sheet.entities.remove(&lte.cable);
        let (mut engine, sheet_id) = test_support::engine_with(sheet);
        cable.cores[1].core = " GND ".into();
        let err = engine.execute(Command::AddEntity { sheet_id, entity: Entity::Cable(cable) }).unwrap_err();
        assert!(err.to_string().contains("GND"), "{err}");
        assert!(err.to_string().contains("呼び名"), "{err}");
    }

    /// Deleting one breakout wire, then the cable as a separate edit, then undoing twice brings back the cable and the wire; redo deletes them again.
    /// 分岐の配線を1本消し、別の編集でケーブルを消してから2回元に戻すと、ケーブルも配線も戻り、やり直すとまた消える。
    #[test]
    fn deleting_a_breakout_wire_then_the_cable_can_be_undone() {
        let lte = test_support::lte_sheet();
        let (mut engine, sheet_id) = test_support::engine_with(lte.sheet);
        let count = |e: &Engine| e.project().sheet(sheet_id).unwrap().entities.len();
        let before = count(&engine);
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![lte.wires[0]] }).unwrap();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![lte.cable] }).unwrap();
        engine.undo().unwrap();
        assert!(engine.project().sheet(sheet_id).unwrap().entities.contains_key(&lte.cable));
        engine.undo().unwrap();
        assert_eq!(count(&engine), before);
        assert!(check_cables(engine.project().sheet(sheet_id).unwrap()).is_empty());
        engine.redo().unwrap();
        engine.redo().unwrap();
        assert_eq!(count(&engine), before - 2);
    }

    /// Deleting the part a run cable lands on, then the cable as a separate edit, then undoing twice brings back both; redo deletes them again.
    /// 区間ケーブルが着く部品を消し、別の編集でケーブルを消してから2回元に戻すと両方が戻り、やり直すとまた消える。
    #[test]
    fn deleting_the_landing_part_then_the_cable_can_be_undone() {
        let lte = test_support::lte_sheet();
        let (mut engine, sheet_id) = test_support::engine_with(lte.sheet);
        let count = |e: &Engine| e.project().sheet(sheet_id).unwrap().entities.len();
        let before = count(&engine);
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![lte.usb] }).unwrap();
        let diags = check_cables(engine.project().sheet(sheet_id).unwrap());
        assert!(diags.iter().any(|d| d.code == CABLE_CORE_UNASSIGNED), "{diags:?}");
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![lte.cable] }).unwrap();
        engine.undo().unwrap();
        engine.undo().unwrap();
        assert_eq!(count(&engine), before);
        engine.redo().unwrap();
        engine.redo().unwrap();
        assert_eq!(count(&engine), before - 2);
    }

    /// A run cable whose breakout wire was deleted can still be updated (renamed); ERC keeps reporting the missing core.
    /// 分岐の配線が消えた区間ケーブルも更新 (名前の変更) ができ、ERCは行き先の無い芯を知らせ続ける。
    #[test]
    fn a_run_cable_whose_wire_is_gone_can_be_updated() {
        let lte = test_support::lte_sheet();
        let (mut engine, sheet_id) = test_support::engine_with(lte.sheet);
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![lte.wires[0]] }).unwrap();
        let mut c = test_support::cable_of(engine.project().sheet(sheet_id).unwrap(), lte.cable).clone();
        c.reference = "W46".into();
        engine.execute(Command::UpdateEntity { sheet_id, entity: Entity::Cable(c) }).unwrap();
        let diags = check_cables(engine.project().sheet(sheet_id).unwrap());
        let hit = diags.iter().find(|d| d.code == CABLE_CORE_UNASSIGNED).expect("行き先なし");
        assert!(hit.message.contains("W46") && hit.message.contains("VBUS"), "{}", hit.message);
    }

    /// Deleting a run cable together with its breakout wires and the part it lands on, then undoing, brings all of them back, and redo deletes them again (the cable is restored after what it points at).
    /// 区間ケーブルを分岐の配線と着く先の部品と一緒に消してから元に戻すと全部が戻り、やり直すとまた消える (ケーブルは指す相手の後に戻す)。
    #[test]
    fn deleting_a_run_cable_with_its_wires_can_be_undone() {
        let lte = test_support::lte_sheet();
        let (mut engine, sheet_id) = test_support::engine_with(lte.sheet);
        let count = |e: &Engine| e.project().sheet(sheet_id).unwrap().entities.len();
        let before = count(&engine);
        let mut ids = lte.wires.clone();
        ids.push(lte.cable);
        ids.push(lte.usb);
        engine.execute(Command::DeleteEntities { sheet_id, ids }).unwrap();
        assert_eq!(count(&engine), before - 6);
        engine.undo().unwrap();
        assert_eq!(count(&engine), before);
        assert!(engine.project().sheet(sheet_id).unwrap().entities.contains_key(&lte.cable));
        engine.redo().unwrap();
        assert_eq!(count(&engine), before - 6);
    }
    /// The LTE harness drawn with a single-line run passes ERC: no short, no unconnected plug pin, no dangling breakout wire and no cable finding.
    /// 1本線の区間で描いたLTEハーネスはERCを通る: 短絡も、未接続のプラグのピンも、宙ぶらりんの分岐の配線も、ケーブルの指摘も出ない。
    #[test]
    fn the_lte_harness_passes_erc() {
        let lte = test_support::lte_sheet();
        let diags = crate::verify::verify_sheet(&lte.sheet, &sheet_symbol_defs(&lte.sheet));
        let erc: Vec<_> = diags.iter().filter(|d| d.code.starts_with("erc.")).collect();
        assert!(erc.is_empty(), "{erc:?}");
    }

    /// Two cores of one cable that end up in the same net are an ERC error naming the cable and both cores, for a run cable and for a definition-line cable alike.
    /// 1本のケーブルの芯2本が同じネットにあるとERCのエラーになり、ケーブルと両方の芯を示す (区間ケーブルでも定義線ケーブルでも)。
    #[test]
    fn two_cores_in_one_net_is_a_short() {
        let mut lte = test_support::lte_sheet();
        // J45 のピン1 (VBUS) とピン2 (D-) を配線で直結する
        test_support::insert(&mut lte.sheet, Entity::Wire(test_support::wire(&[(57.5, 92.5), (57.5, 97.5)])));
        let diags = check_cables(&lte.sheet);
        let short: Vec<_> = diags.iter().filter(|d| d.code == CABLE_CORES_SHORTED).collect();
        assert_eq!(short.len(), 1, "{diags:?}");
        assert_eq!(short[0].severity, Severity::Error);
        assert!(short[0].message.contains("W45") && short[0].message.contains("VBUS, D-"), "{}", short[0].message);

        let (mut engine, sheet_id, _) = three_wires();
        // 黒 (y=10) と白 (y=20) の配線を左端で繋ぐ
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: Entity::Wire(test_support::wire(&[(15.0, 10.0), (15.0, 20.0)])),
            })
            .unwrap();
        engine.execute(Command::AddCable { sheet_id, cable: cable(3, (50.0, 5.0), (50.0, 35.0)) }).unwrap();
        let diags = check_cables(engine.project().sheet(sheet_id).unwrap());
        assert!(diags.iter().any(|d| d.code == CABLE_CORES_SHORTED && d.message.contains("1, 2")), "{diags:?}");
    }

    /// A run-cable core whose wire or part has been deleted is an ERC error naming the cores.
    /// 区間ケーブルの芯が指す配線や部品が消えているとERCのエラーになり、その芯を示す。
    #[test]
    fn a_core_whose_target_is_gone_is_unassigned() {
        let mut lte = test_support::lte_sheet();
        lte.sheet.entities.remove(&lte.wires[2]);
        let diags = check_cables(&lte.sheet);
        let hit: Vec<_> = diags.iter().filter(|d| d.code == CABLE_CORE_UNASSIGNED).collect();
        assert_eq!(hit.len(), 1, "{diags:?}");
        assert_eq!(hit[0].severity, Severity::Error);
        assert!(hit[0].message.contains("D+"), "{}", hit[0].message);
        lte.sheet.entities.remove(&lte.usb);
        let diags = check_cables(&lte.sheet);
        let hit = diags.iter().find(|d| d.code == CABLE_CORE_UNASSIGNED).expect("未割当");
        assert!(hit.message.contains("VBUS, D-, D+, GND"), "{}", hit.message);
    }

    /// A single-line run whose end is far from the part its cores land on is warned about; one that touches the part is not.
    /// 芯が着く部品から1本線の端が離れていると警告になり、部品に触れていれば警告しない。
    #[test]
    fn a_run_end_away_from_its_part_is_warned() {
        let mut lte = test_support::lte_sheet();
        assert!(!check_cables(&lte.sheet).iter().any(|d| d.code == CABLE_RUN_END_DETACHED));
        lte.sheet.entities.get_mut(&lte.usb).unwrap().translate(40.0, 0.0);
        let diags = check_cables(&lte.sheet);
        let hit: Vec<_> = diags.iter().filter(|d| d.code == CABLE_RUN_END_DETACHED).collect();
        assert_eq!(hit.len(), 1, "{diags:?}");
        assert_eq!(hit[0].severity, Severity::Warning);
        assert!(hit[0].message.contains("USB1"), "{}", hit[0].message);
    }

    /// The breakout ends of a run cable's wires are not dangling; without the cable they would be.
    /// 区間ケーブルの芯の配線の分岐側の端は宙ぶらりんにならない (ケーブルが無ければ宙ぶらりん)。
    #[test]
    fn breakout_ends_are_not_dangling() {
        let mut lte = test_support::lte_sheet();
        let dangling = |sheet: &Sheet| {
            crate::verify::verify_sheet(sheet, &sheet_symbol_defs(sheet))
                .into_iter()
                .filter(|d| d.code == "erc.dangling_wire")
                .count()
        };
        assert_eq!(dangling(&lte.sheet), 0);
        lte.sheet.entities.remove(&lte.cable);
        assert_eq!(dangling(&lte.sheet), 4);
    }

    /// A run cable with more cores than its core count is the same core-overflow error as a definition-line cable.
    /// 芯数より多い芯を持つ区間ケーブルは、定義線ケーブルと同じ芯数超過のエラーになる。
    #[test]
    fn a_run_cable_with_too_many_cores_overflows() {
        let mut lte = test_support::lte_sheet();
        let Some(Entity::Cable(c)) = lte.sheet.entities.get_mut(&lte.cable) else { panic!("ケーブル") };
        c.core_count = 3;
        assert!(check_cables(&lte.sheet).iter().any(|d| d.code == CABLE_CORE_OVERFLOW));
    }

    /// A run-cable core with both ends unassigned is reported as unassigned, with no extra floating-net or short finding.
    /// 両端とも未割当の区間ケーブルの芯は「行き先なし」で報告し、浮いたネットや短絡など別の指摘を重ねない。
    #[test]
    fn a_core_with_both_ends_unassigned_is_only_unassigned() {
        let mut lte = test_support::lte_sheet();
        let Some(Entity::Cable(c)) = lte.sheet.entities.get_mut(&lte.cable) else { panic!("ケーブル") };
        c.cores[0].end_a = None;
        c.cores[0].end_b = None;
        let diags = check_cables(&lte.sheet);
        let hit: Vec<_> = diags.iter().filter(|d| d.code == CABLE_CORE_UNASSIGNED).collect();
        assert_eq!(hit.len(), 1, "{diags:?}");
        assert!(hit[0].message.contains("VBUS"), "{}", hit[0].message);
        assert_eq!(diags.len(), 1, "{diags:?}");
        let all = crate::verify::verify_sheet(&lte.sheet, &sheet_symbol_defs(&lte.sheet));
        // 芯が無くなった結果の未接続ピン・宙ぶらりんの配線は本当の指摘。それ以外 (浮いたネットや短絡など) は出ない
        let other: Vec<_> = all
            .iter()
            .filter(|d| d.code.starts_with("erc."))
            .filter(|d| ![CABLE_CORE_UNASSIGNED, "erc.unconnected_pin", "erc.dangling_wire"].contains(&d.code.as_str()))
            .collect();
        assert!(other.is_empty(), "{other:?}");
    }

    /// The cable list names the devices at each end of a single-line cable (the board its breakout wires go to, the plug its run lands on) and counts the cores that have both ends as used.
    /// ケーブル一覧は1本線のケーブルの両端の機器 (分岐の配線が行く基板、1本線が着くプラグ) を示し、両端のある芯を使用芯と数える。
    #[test]
    fn the_cable_list_shows_the_ends_of_a_run_cable() {
        let lte = test_support::lte_sheet();
        let project = test_support::project_with(lte.sheet);
        assert_eq!(
            cable_list_rows(&project),
            vec![["W45", "", "4", "0.2", "0.3", "J45", "USB1", "4", "0", "", "Sheet1"].map(String::from).to_vec()]
        );
    }

    /// The printed sheet draws a single-line cable as a thick line with a slash, a bar across the plug pins it lands on, fan lines to the breakout wires with the core names, and the cable label.
    /// 印刷される図面は、1本線のケーブルを太い線と斜線、着いたプラグのピンを横切る棒、分岐の配線への扇と芯の呼び名、注記で描く。
    #[test]
    fn the_printed_sheet_draws_a_run_cable() {
        let lte = test_support::lte_sheet();
        let project = test_support::project_with(lte.sheet);
        let sid = project.sheets[0].id;
        let defs = sheet_symbol_defs(&project.sheets[0]);
        let svg = crate::svg::project_sheet_to_svg(&project, sid, &defs).unwrap();
        assert!(
            svg.contains("<polyline points=\"80,100 192.500,100\" fill=\"none\" stroke=\"#000\" stroke-width=\"0.700\"/>"),
            "区間"
        );
        assert!(svg.contains("x1=\"134.750\" y1=\"101.500\" x2=\"137.750\" y2=\"98.500\""), "斜線");
        assert!(svg.contains("x1=\"192.500\" y1=\"92.500\" x2=\"192.500\" y2=\"107.500\""), "棒");
        assert!(svg.contains("x1=\"80\" y1=\"100\" x2=\"77.500\" y2=\"97.500\""), "扇");
        assert!(svg.contains(">D-</text>"), "芯の呼び名");
        assert!(svg.contains("W45  4C×0.2sq  0.3m"), "注記");
        assert!(!svg.contains("<ellipse"), "シールドが無ければ楕円は描かない");
    }

    /// Several cores may land on one port pin as long as each names a different contact; two cores on the same contact are refused.
    /// 1本のポートのピンには、接点が違えば芯を何本でも着けられる。同じ接点に芯2本は断る。
    #[test]
    fn cores_on_one_port_pin_need_different_contacts() {
        let mut lte = test_support::lte_sheet();
        let usb = lte.usb;
        let on_port = |c: &mut Cable, contacts: [&str; 4]| {
            for (core, contact) in c.cores.iter_mut().zip(contacts) {
                core.end_b = Some(CoreEnd::Pin { part: usb, pin: "1".into(), index: None, contact: Some(contact.into()) });
            }
        };
        let Entity::Cable(c) = lte.sheet.entities.get_mut(&lte.cable).unwrap() else { panic!() };
        on_port(c, ["VBUS", "D-", "D+", "GND"]);
        let c = test_support::cable_of(&lte.sheet, lte.cable).clone();
        validate_run_cable(&lte.sheet, &c).expect("接点が違えば同じピンでよい");
        let mut twice = c.clone();
        on_port(&mut twice, ["VBUS", "VBUS", "D+", "GND"]);
        let err = validate_run_cable(&lte.sheet, &twice).expect_err("同じ接点に2本");
        assert!(err.contains("used by two cores"), "{err}");
    }

    /// A core end without a contact is written without a "contact" key, so files without ports do not change.
    /// 接点の無い芯の端は「contact」キーを書かないので、ポートの無いファイルは変わらない。
    #[test]
    fn a_pin_end_without_contact_has_no_contact_key() {
        let end = CoreEnd::Pin { part: uuid::Uuid::nil(), pin: "1".into(), index: None, contact: None };
        let json = serde_json::to_string(&end).unwrap();
        assert!(!json.contains("contact"), "{json}");
        let back: CoreEnd = serde_json::from_str(r#"{"kind":"pin","part":"00000000-0000-0000-0000-000000000000","pin":"U3","contact":"D+"}"#).unwrap();
        assert!(matches!(back, CoreEnd::Pin { contact: Some(c), .. } if c == "D+"));
    }

    /// ケーブル`refs`を1枚のシートに置いたプロジェクト (型番はすべて同じ)。
    fn project_with_cables(refs: &[&str]) -> Project {
        let mut p = Project::new("ケーブル");
        for r in refs {
            let e = test_support::run_cable(r, 0.3, Vec::new());
            p.sheets[0].entities.insert(e.id(), e);
        }
        p
    }

    /// A cable on a layout-comparison copy of a sheet is not counted again in the cable list or in the parts list.
    /// 配置比較用の複製シートにあるケーブルは、ケーブル一覧にも部品表にも重ねて数えられない。
    #[test]
    fn a_layout_copy_does_not_double_the_cables() {
        let mut p = project_with_cables(&["W1"]);
        test_support::add_layout_copy(&mut p, 0);
        assert_eq!(cable_list_rows(&p).len(), 1);
        assert_eq!(cable_bom_rows(&p)[0][4], "1");
    }

    /// Cable numbers are listed in numeric order, so W2 comes before W10, both in the cable list and in the parts list.
    /// ケーブルの記号は数の順に並ぶので、ケーブル一覧でも部品表でも W2 が W10 より先になる。
    #[test]
    fn cable_references_are_listed_in_numeric_order() {
        let p = project_with_cables(&["W10", "W2"]);
        let listed: Vec<String> = cable_list_rows(&p).into_iter().map(|r| r[0].clone()).collect();
        assert_eq!(listed, ["W2", "W10"]);
        assert_eq!(cable_bom_rows(&p)[0][1], "W2, W10");
    }

    /// 渡り1-2を入れた端子台TB1の端子1・2と、J1の端子1・2を、ケーブルW1の芯1・2で結んだシート。
    fn two_cores_on_jumpered_terminals() -> Sheet {
        use test_support::{connector, core, insert, pin_end, run_cable};
        let mut sheet = Sheet::new("t", crate::model::PaperSize::A3, crate::model::Orientation::Landscape);
        let j1 = insert(&mut sheet, Entity::Symbol(connector(3, "J1", 50.0, 50.0, false)));
        let mut tb = connector(3, "TB1", 150.0, 50.0, false);
        tb.symbol_id = "terminal_block_3p".into();
        tb.attrs.insert("jumpers".into(), "1-2".into());
        let tb = insert(&mut sheet, Entity::Symbol(tb));
        let cores = ["1", "2"].map(|n| core(n, "", pin_end(j1, n), pin_end(tb, n))).to_vec();
        insert(&mut sheet, run_cable("W1", 0.3, cores));
        sheet
    }

    /// Two cores landing on terminals that are joined only by a terminal block jumper are not reported as a short.
    /// 端子台の渡りだけでつながる2つの端子に芯が1本ずつ着いていても、短絡とは報告されない。
    #[test]
    fn cores_joined_only_by_a_terminal_jumper_are_not_a_short() {
        let diags = check_cables(&two_cores_on_jumpered_terminals());
        assert!(diags.iter().all(|d| d.code != CABLE_CORES_SHORTED), "{diags:?}");
    }

    /// Two cores tied together by a wire are still reported as a short even when a terminal block jumper is present.
    /// 端子台に渡りがあっても、配線で直結された2本の芯は短絡として報告される。
    #[test]
    fn cores_joined_by_a_wire_are_a_short_even_with_a_jumper() {
        let mut sheet = two_cores_on_jumpered_terminals();
        test_support::insert(&mut sheet, Entity::Wire(test_support::wire(&[(57.5, 45.0), (57.5, 50.0)])));
        assert!(check_cables(&sheet).iter().any(|d| d.code == CABLE_CORES_SHORTED));
    }
}
