//! 端子台のジャンパのうち、隣り合う端子の太線 ([`crate::terminal_chart::jumper_bars`]) で描けないものの図形。
//! 画面・SVG・PDF・DXF・KiCad で同じ図形を描く (画面側の同じ計算は `src/canvas/jumperMarks.ts`)。
//! 図形を足すだけで、接続 (ネットリスト) には関わらない。
//!
//! - 同じシンボルの離れた端子: 内部側の外形の外に線を引き、両端に黒丸。範囲が重なる線は外へずらす。
//! - 別のシンボル・別のシートの端子: 黒丸と短い線と相手先の文字 (`X1:7 /3.B5`、相手が
//!   複数なら1行に続ける)。両方の端子に描く。端子の行にほかのジャンパの線が通るときは、その外に黒丸を置く。

use std::collections::{BTreeMap, BTreeSet};

use crate::geometry::Point;
use crate::model::{Entity, Project, SheetId, SymbolInstance};
use crate::netlist::transform_local;
use crate::strip::{self, JumperKind, Member, PinSide};
use crate::symbol::{parse_terminal_no, Primitive};
use crate::terminal_chart::{jumper_bars, terminals_are_adjacent};

/// 外形から線までの距離と、重なる線どうしの間隔 (mm)。
pub const JUMPER_LANE: f64 = 1.25;
pub const JUMPER_DOT_R: f64 = 0.6;
pub const JUMPER_BAR_WIDTH: f64 = 0.8;
pub const JUMPER_WIRE_WIDTH: f64 = 0.3;
pub const JUMPER_TEXT_HEIGHT: f64 = 2.0;
/// 短い線の長さ (外側へ、用紙の上へ。端子が横に並ぶシンボルでは外側へ、用紙の左へ)。
const STUB: (f64, f64) = (4.0 / 3.0, 1.5);
const TEXT_GAP: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub enum JumperMark {
    Line {
        from: Point,
        to: Point,
        width: f64,
    },
    Dot {
        at: Point,
    },
    /// `at`は文字の基準線の端。`end`なら文字の終わり、そうでなければ始まり。`vertical`なら下から上へ書く。
    Text {
        at: Point,
        text: String,
        end: bool,
        vertical: bool,
    },
}

fn width(kind: JumperKind) -> f64 {
    match kind {
        JumperKind::Wire => JUMPER_WIRE_WIDTH,
        JumperKind::Bar | JumperKind::Plug => JUMPER_BAR_WIDTH,
    }
}

/// 端子の印の中心 (シンボルの座標)。
fn row_y(m: &Member, raw: &str) -> Option<f64> {
    m.def.pins.iter().find(|p| p.number == raw).map(|p| p.at.y)
}

/// 内部側の外形の辺から`lane`本目の線のX (シンボルの座標)。
fn lane_x(m: &Member, side: PinSide, lane: usize) -> f64 {
    let xs = m.def.primitives.iter().filter_map(|p| match p {
        Primitive::Rect { p1, p2, .. } => Some([p1.x, p2.x]),
        _ => None,
    });
    let out = JUMPER_LANE * lane as f64;
    match side {
        PinSide::Left => xs.flatten().fold(f64::INFINITY, f64::min) - out,
        PinSide::Right => xs.flatten().fold(f64::NEG_INFINITY, f64::max) + out,
    }
}

fn symbol<'a>(project: &'a Project, m: &Member) -> Option<&'a SymbolInstance> {
    match project.sheets.get(m.sheet)?.entities.get(&m.id)? {
        Entity::Symbol(s) => Some(s),
        _ => None,
    }
}

/// シート`sheet_id`に描くジャンパの図形。隣の端子の太線はシンボルと一緒に描くので入れない。
pub fn jumper_marks(project: &Project, sheet_id: SheetId) -> Vec<JumperMark> {
    marks(project, sheet_id, false)
}

/// [`jumper_marks`]に隣の端子の太線を足したもの (太線をシンボルと一緒に描かない DXF・KiCad 用)。
pub fn jumper_marks_with_bars(project: &Project, sheet_id: SheetId) -> Vec<JumperMark> {
    marks(project, sheet_id, true)
}

fn marks(project: &Project, sheet_id: SheetId, bars: bool) -> Vec<JumperMark> {
    let Some(index) = project.sheets.iter().position(|s| s.id == sheet_id) else {
        return Vec::new();
    };
    let devices: BTreeSet<_> = project.sheets[index]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) if crate::terminal_chart::is_terminal_block(&s.symbol_id) => s.device,
            _ => None,
        })
        .collect();
    let numbers: BTreeMap<SheetId, usize> = project
        .real_sheets_numbered()
        .map(|(n, s)| (s.id, n))
        .collect();
    let mut out = Vec::new();
    for (device, members) in strip::members_by_device(project, &devices) {
        let Some(content) = project.devices.get(&device).and_then(|d| d.content.strip()) else {
            continue;
        };
        // 鍵を描くシンボル。同じシートのもの、次に比較用でないシートのもの
        let holder = |key: &str| {
            let has = |m: &&Member| m.keys.iter().any(|k| k == key);
            members
                .iter()
                .filter(|m| m.sheet == index)
                .find(has)
                .or_else(|| members.iter().filter(|m| !m.variant).find(has))
        };
        let jumpers: Vec<_> = content
            .jumpers
            .iter()
            .filter(|j| !j.rejected && !j.to.is_empty())
            .collect();
        for m in members.iter().filter(|m| m.sheet == index) {
            let Some(inst) = symbol(project, m) else {
                continue;
            };
            let side = content.sides.internal.unwrap_or(m.paper);
            let raws = crate::terminal_chart::terminal_numbers_of(&m.def);
            let raw_of = |key: &str| {
                m.keys
                    .iter()
                    .position(|k| k == key)
                    .map(|i| raws[i].as_str())
            };
            let paper = |x: f64, y: f64| transform_local(Point::new(x, y), inst);
            let mut spans: Vec<(f64, f64, JumperKind)> = Vec::new();
            // 端子の行 (ピン番号) → (行のY, 内外スワップの指定, 太さ, 相手先の文字)
            let mut stubs: BTreeMap<(u32, Option<char>), (f64, bool, f64, Vec<String>)> =
                BTreeMap::new();
            for j in &jumpers {
                match (raw_of(&j.from), raw_of(&j.to)) {
                    (Some(a), Some(b)) => {
                        if terminals_are_adjacent(a, b) {
                            if bars {
                                for (p, q) in jumper_bars(&m.def, &[(a.to_string(), b.to_string())])
                                {
                                    let (from, to) =
                                        (transform_local(p, inst), transform_local(q, inst));
                                    out.push(JumperMark::Line {
                                        from,
                                        to,
                                        width: JUMPER_BAR_WIDTH,
                                    });
                                }
                            }
                            continue;
                        }
                        let (Some(ya), Some(yb)) = (row_y(m, a), row_y(m, b)) else {
                            continue;
                        };
                        spans.push((ya.min(yb), ya.max(yb), j.kind));
                    }
                    (None, None) => {}
                    (from, to) => {
                        let (here, there) = if from.is_some() {
                            (&j.from, &j.to)
                        } else {
                            (&j.to, &j.from)
                        };
                        let Some(raw) = from.or(to) else { continue };
                        let Some(other) = holder(there) else { continue };
                        let (Some(y), Some(partner), Some(no)) = (
                            row_y(m, raw),
                            symbol(project, other),
                            numbers.get(&project.sheets[other.sheet].id),
                        ) else {
                            continue;
                        };
                        let zone = crate::xref::zone_at(&project.sheets[other.sheet], partner.at);
                        let text = format!(
                            "{}:{} /{no}.{zone}",
                            partner.reference,
                            content.number_of(there)
                        );
                        let swapped = content.sides.swapped.contains(here);
                        let entry = stubs.entry(parse_terminal_no(raw)).or_insert((
                            y,
                            swapped,
                            0.0,
                            Vec::new(),
                        ));
                        entry.2 = entry.2.max(width(j.kind));
                        entry.3.push(text);
                    }
                }
            }

            spans.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let mut lanes: Vec<f64> = Vec::new();
            let mut placed: Vec<(f64, f64, usize)> = Vec::new();
            for (top, bottom, kind) in spans {
                let lane = lanes
                    .iter()
                    .position(|&end| end < top - 1e-9)
                    .unwrap_or(lanes.len());
                match lanes.get_mut(lane) {
                    Some(end) => *end = bottom,
                    None => lanes.push(bottom),
                }
                placed.push((top, bottom, lane + 1));
                let x = lane_x(m, side, lane + 1);
                out.push(JumperMark::Line {
                    from: paper(x, top),
                    to: paper(x, bottom),
                    width: width(kind),
                });
                out.push(JumperMark::Dot { at: paper(x, top) });
                out.push(JumperMark::Dot {
                    at: paper(x, bottom),
                });
            }

            for (y, swapped, stroke, texts) in stubs.into_values() {
                // 途中を通る線の上に黒丸を置くと、その線につながって見える。線の端なら同じ端子なので重ねる
                let lane = placed
                    .iter()
                    .filter(|(top, bottom, _)| *top <= y && y <= *bottom);
                let lane = lane
                    .map(|&(top, bottom, l)| if y == top || y == bottom { l } else { l + 1 })
                    .max();
                let (side, lane) = match (swapped, side) {
                    (false, side) => (side, lane.unwrap_or(1)),
                    (true, PinSide::Left) => (PinSide::Right, 1),
                    (true, PinSide::Right) => (PinSide::Left, 1),
                };
                let (dot, next) = (
                    paper(lane_x(m, side, lane), y),
                    paper(lane_x(m, side, lane + 1), y),
                );
                let out_x = ((next.x - dot.x) / JUMPER_LANE).round();
                let out_y = ((next.y - dot.y) / JUMPER_LANE).round();
                let vertical = out_x == 0.0;
                let (tip, at) = if vertical {
                    let tip = Point::new(dot.x - STUB.1, dot.y + out_y * STUB.0);
                    (tip, Point::new(tip.x + TEXT_GAP, tip.y + out_y * TEXT_GAP))
                } else {
                    let tip = Point::new(dot.x + out_x * STUB.0, dot.y - STUB.1);
                    (tip, Point::new(tip.x + out_x * TEXT_GAP, tip.y + TEXT_GAP))
                };
                out.push(JumperMark::Dot { at: dot });
                out.push(JumperMark::Line {
                    from: dot,
                    to: tip,
                    width: stroke,
                });
                let end = if vertical { out_y > 0.0 } else { out_x < 0.0 };
                out.push(JumperMark::Text {
                    at,
                    text: texts.join(" "),
                    end,
                    vertical,
                });
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "strip_drawing_tests.rs"]
mod tests;
