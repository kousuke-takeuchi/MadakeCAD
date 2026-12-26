//! 帳票とネット抽出が共有する小さな土台: 実シートの列挙と、端子の表記。
//!
//! - [`Project::real_sheets`]: 配置比較用の複製シート ([`Sheet::variant_of`]) を除いたシート。
//!   部品表・接点表・線番の採番・ケーブル一覧など、図面全体を数える処理は必ずこれを通す
//!   (複製は元シートの写しなので、数えると二重になる)。
//! - [`pin_label`]: 端子の表記。端子番号の振り直し ([`TerminalLabels`]) とコネクタの極番号を
//!   反映する。`参照記号:端子` を書く出力は必ずこれを通す (電線リスト・端子台チャートの接続先・
//!   PLC入出力表の接続先・盤内配線図・クロスリファレンス表)。

use crate::cable::{breakout_far_point, breakout_point, effective_wire};
use crate::natural::natural_cmp;
use crate::geometry::Point;
use crate::harness::harness_name_of_wire;
use crate::model::{Cable, CableCore, CoreEnd, Entity, EntityId, Project, RunEnd, Sheet, SymbolInstance, Wire};
use crate::netlist::{on_wire, pin_positions, same_point};
use crate::reports::endpoint_label;
use crate::symbol::{DefIndex, SymbolDef};
use crate::terminal_chart::{is_terminal_block, TerminalLabels};

impl Project {
    /// 配置比較用の複製シートを除いたシート (プロジェクトの並び順)。
    pub fn real_sheets(&self) -> impl Iterator<Item = &Sheet> {
        self.sheets.iter().filter(|s| !s.is_variant())
    }

    /// [`Project::real_sheets`] に、シート番号 (プロジェクトの並びで1始まり。複製シートも
    /// 番号を1つ使う) を添えたもの。図面上の住所 (`/2.B3`) の番号と一致する。
    pub fn real_sheets_numbered(&self) -> impl Iterator<Item = (usize, &Sheet)> {
        self.sheets
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.is_variant())
            .map(|(i, s)| (i + 1, s))
    }
}

/// 配置済みシンボルの端子`raw_pin` (シンボル定義のピン番号) の、帳票に書く表記。
///
/// - 端子台: 端子番号の振り直し (`attrs["terminal_numbers"]`) があればその表示ラベル
/// - プラグ・ソケット: 極番号 (`attrs["pole"]`) があればその極番号
/// - それ以外: ピン番号のまま
pub fn instance_pin_label(inst: &SymbolInstance, raw_pin: &str) -> String {
    if is_terminal_block(&inst.symbol_id) {
        if let Some(def) = crate::symbol::resolve_symbol(&inst.symbol_id) {
            return TerminalLabels::of(&def, &inst.attrs).display_of(raw_pin);
        }
    }
    if matches!(inst.symbol_id.as_str(), "connector_plug" | "connector_socket") {
        if let Some(pole) = inst.attrs.get(crate::mate::POLE_ATTR).map(|p| p.trim()).filter(|p| !p.is_empty()) {
            return pole.to_string();
        }
    }
    raw_pin.to_string()
}

/// シート上のシンボル`entity_id`の端子`raw_pin`の表記 ([`instance_pin_label`])。
/// シンボルが見つからなければピン番号のまま返す。
pub fn pin_label(sheet: &Sheet, entity_id: EntityId, raw_pin: &str) -> String {
    match sheet.entities.get(&entity_id) {
        Some(Entity::Symbol(s)) => instance_pin_label(s, raw_pin),
        _ => raw_pin.to_string(),
    }
}

/// `参照記号:端子` の表記 ([`pin_label`] を通した端子)。
pub fn pin_ref(sheet: &Sheet, entity_id: EntityId, reference: &str, raw_pin: &str) -> String {
    format!("{reference}:{}", pin_label(sheet, entity_id, raw_pin))
}

/// 配線や芯の端に書く端子の名前: `参照記号:端子` ([`pin_ref`])、ポートの接点を運ぶなら `/接点` を添える。
/// 出力が端の端子を書くときはすべてこれを通す (機器と端子の決め方を変えるときはここだけを変える)。
pub fn end_ref(sheet: &Sheet, entity_id: EntityId, reference: &str, raw_pin: &str, contact: Option<&str>) -> String {
    let text = pin_ref(sheet, entity_id, reference, raw_pin);
    match contact {
        Some(c) => format!("{text}/{c}"),
        None => text,
    }
}

/// 端子1つに繋がるもの1つぶん (配線、区間ケーブルの芯、または直接重なった他のピン)。
#[derive(Debug, Clone, PartialEq)]
pub struct PinConnection {
    /// 図面の配線のid。端子に直接着くケーブルの芯と、直接重なった他のピンは None。
    pub wire_id: Option<EntityId>,
    /// 線番 (前後の空白なし)。芯は反対側の分岐の配線の線番。無ければ空。
    pub wire_no: String,
    /// 反対側にあるもの (`参照記号:端子` かネットラベル名)。空と重複は含まない。
    pub dests: Vec<String>,
    /// 反対側の端の位置 (端子台チャートのページ順が使う)。芯と、直接重なったピンでは空。
    pub far_points: Vec<Point>,
    pub color: String,
    pub sq: f64,
    pub part_no: String,
    /// ハーネス名。芯と、芯から分かれた配線はケーブルの参照記号。
    pub harness: String,
    /// `W45/D-` の形のケーブル芯。芯から分かれた配線でもその芯。それ以外の配線では空。
    pub cable_core: String,
}

/// 接続点 `at` (シンボル `part` の端子 `raw_pin`) に繋がるものを集める。
///
/// - 配線は、ネットリストと同じく `at` が線分上のどこかにあれば繋がる ([`on_wire`])。
///   反対側は配線の端点のうち、この端子の接続点でないもの (途中にある端子は両端)。端子台の
///   左右の接続点は同じ端子なので、片側を通ってもう片側で終わる配線でも自分自身は反対側に数えない。
///   区間ケーブルの芯から分かれた配線なら、分岐の先は芯のもう一方の端になる ([`wire_far_dest`])。
/// - 区間ケーブルの芯は、端がこの端子に直接着くもの。反対側は芯のもう一方の端。
/// - `index` は同じ番号の接続点が複数あるときの何番目か (1始まり。定義順、[`CoreEnd::Pin`] と同じ)。
///   `Some` はその接続点に着く芯だけ、`None` は番号が同じ接続点すべての芯。配線には効かない。
/// - 同じ位置に重なった他のピンは、ネットリストと同じく配線が無くても繋がる ([`stacked_dests`])。
///   ピン1つを1件とし、電線が無いので線番・線色・線径・品番・ハーネスは空。
///
/// 並びは配線 (id順)、芯 (ケーブルの参照記号→芯の呼び名の順)、重なったピン (表記順)。
pub fn pin_connections(
    sheet: &Sheet,
    defs: &[SymbolDef],
    part: EntityId,
    raw_pin: &str,
    at: &Point,
    index: Option<u32>,
) -> Vec<PinConnection> {
    let def_index = DefIndex::new(defs);
    // この端子の接続点すべて (端子台の左右など)
    let own: Vec<Point> = match sheet.entities.get(&part) {
        Some(Entity::Symbol(s)) => def_index
            .get(s)
            .map(|def| pin_positions(s, &def).into_iter().filter(|(no, _)| no == raw_pin).map(|(_, p)| p).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut out: Vec<PinConnection> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Wire(w) if on_wire(w, at) => Some(w),
            _ => None,
        })
        .map(|w| {
            let far_points: Vec<Point> = [w.points.first(), w.points.last()]
                .into_iter()
                .flatten()
                .filter(|p| !same_point(p, at) && own.iter().all(|o| !same_point(p, o)))
                .copied()
                .collect();
            let spec = effective_wire(sheet, w);
            let core = core_of_breakout(sheet, w.id);
            PinConnection {
                wire_id: Some(w.id),
                wire_no: w.net.as_deref().unwrap_or("").trim().to_string(),
                dests: unique_names(far_points.iter().map(|p| wire_far_dest(sheet, defs, w, p))),
                far_points,
                color: spec.color,
                sq: spec.sq,
                part_no: spec.part_no.unwrap_or_default(),
                harness: core.map_or_else(|| harness_name_of_wire(sheet, w), |(c, ..)| c.reference.clone()),
                cable_core: core.map(|(c, k, _)| format!("{}/{}", c.reference, k.core)).unwrap_or_default(),
            }
        })
        .collect();

    // 芯: (ケーブル, 芯, この端子に着く端)
    let mut cores: Vec<(&Cable, &CableCore, RunEnd)> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        if !c.is_run() {
            continue;
        }
        for core in &c.cores {
            for end in RunEnd::BOTH {
                let Some(CoreEnd::Pin { part: p, pin, index: i, .. }) = core.end(end) else { continue };
                if *p == part && pin == raw_pin && index.is_none_or(|n| i.unwrap_or(1) == n) {
                    cores.push((c, core, end));
                }
            }
        }
    }
    cores.sort_by(|a, b| {
        natural_cmp(&a.0.reference, &b.0.reference)
            .then_with(|| natural_cmp(&a.1.core, &b.1.core))
            .then(a.0.id.cmp(&b.0.id))
    });
    out.extend(cores.into_iter().map(|(c, core, end)| {
        let (dest, wire_no) = core_far_end(sheet, defs, c, core, other_end(end));
        PinConnection {
            wire_id: None,
            wire_no,
            dests: unique_names([dest]),
            far_points: Vec::new(),
            color: core.color.clone(),
            sq: c.sq,
            part_no: c.part_no.trim().to_string(),
            harness: c.reference.clone(),
            cable_core: format!("{}/{}", c.reference, core.core),
        }
    }));
    out.extend(stacked_dests(sheet, &def_index, part, raw_pin, at).into_iter().map(|dest| PinConnection {
        wire_id: None,
        wire_no: String::new(),
        dests: unique_names([dest]),
        far_points: Vec::new(),
        color: String::new(),
        sq: 0.0,
        part_no: String::new(),
        harness: String::new(),
        cable_core: String::new(),
    }));
    out
}

/// 接続点`at`に直接重なっている、端子`raw_pin`以外のピンの表記 (重複なし、表記順)。
///
/// 接地の印のようにネット名を持つシンボルのピンは、そのネット名。同じ端子を同じ位置に2回描いたものは
/// 自分自身なので数えない。
fn stacked_dests(sheet: &Sheet, defs: &DefIndex, part: EntityId, raw_pin: &str, at: &Point) -> Vec<String> {
    let me = match sheet.entities.get(&part) {
        Some(Entity::Symbol(s)) if !s.reference.trim().is_empty() => Some(pin_ref(sheet, part, &s.reference, raw_pin)),
        _ => None,
    };
    let mut out: Vec<String> = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        for (no, pos) in pin_positions(s, &def) {
            if !same_point(&pos, at) || (s.id == part && no == raw_pin) {
                continue;
            }
            let text = match def.net_name() {
                Some(name) => name.trim().to_string(),
                None => pin_ref(sheet, s.id, &s.reference, &no),
            };
            if me.as_ref() != Some(&text) {
                out.push(text);
            }
        }
    }
    out.sort_by(|a, b| natural_cmp(a, b).then_with(|| a.cmp(b)));
    out.dedup();
    out
}

/// 区間ケーブルのもう一方の端。
pub(crate) fn other_end(end: RunEnd) -> RunEnd {
    match end {
        RunEnd::A => RunEnd::B,
        RunEnd::B => RunEnd::A,
    }
}

/// 配線`wire`が区間ケーブルの芯から分かれたものなら、その (ケーブル, 芯, 配線が着く端)。
pub(crate) fn core_of_breakout(sheet: &Sheet, wire: EntityId) -> Option<(&Cable, &CableCore, RunEnd)> {
    sheet.entities.values().find_map(|e| {
        let Entity::Cable(c) = e else { return None };
        if !c.is_run() {
            return None;
        }
        c.cores.iter().find_map(|core| {
            RunEnd::BOTH
                .into_iter()
                .find(|&end| matches!(core.end(end), Some(CoreEnd::Wire { wire: w }) if *w == wire))
                .map(|end| (c, core, end))
        })
    })
}

/// 配線`w`の端`far`にあるものの表記。芯から分かれた配線の分岐側の端なら、芯のもう一方の端にあるもの。
pub(crate) fn wire_far_dest(sheet: &Sheet, defs: &[SymbolDef], w: &Wire, far: &Point) -> String {
    if let Some((c, core, end)) = core_of_breakout(sheet, w.id) {
        if breakout_point(sheet, c, end, w.id).is_some_and(|p| same_point(&p, far)) {
            let (dest, _) = core_far_end(sheet, defs, c, core, other_end(end));
            if !dest.is_empty() {
                return dest;
            }
        }
    }
    endpoint_label(sheet, defs, far)
}

/// 空と重複を除いた名前の列 (出た順)。
pub(crate) fn unique_names(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

/// 芯の端`end`の (接続先の表記, 分岐の配線の線番)。無いものは空文字。
fn core_far_end(sheet: &Sheet, defs: &[SymbolDef], c: &Cable, core: &CableCore, end: RunEnd) -> (String, String) {
    match core.end(end) {
        Some(CoreEnd::Pin { part, pin, contact, .. }) => {
            let Some(Entity::Symbol(s)) = sheet.entities.get(part) else {
                return Default::default();
            };
            (end_ref(sheet, *part, &s.reference, pin, contact.as_deref()), String::new())
        }
        Some(CoreEnd::Wire { wire }) => {
            let dest = breakout_far_point(sheet, c, end, *wire)
                .map(|p| endpoint_label(sheet, defs, &p))
                .unwrap_or_default();
            let wire_no = match sheet.entities.get(wire) {
                Some(Entity::Wire(w)) => w.net.as_deref().unwrap_or("").trim().to_string(),
                _ => String::new(),
            };
            (dest, wire_no)
        }
        None => Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cable::test_support::{aux_sheet, lte_sheet};
    use crate::symbol::sheet_symbol_defs;
    use crate::model::*;
    use uuid::Uuid;

    fn symbol(symbol_id: &str, reference: &str, attrs: &[(&str, &str)]) -> SymbolInstance {
        SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    /// A layout-comparison copy of a sheet is not one of the real sheets, and the remaining sheets keep their sheet numbers.
    /// 配置比較用の複製シートは実シートに含まれず、残りのシートのシート番号は変わらない。
    #[test]
    fn real_sheets_skip_layout_comparison_copies() {
        let mut project = Project::new("t");
        let original = project.sheets[0].id;
        let mut copy = Sheet::new("案1", PaperSize::A3, Orientation::Landscape);
        copy.variant_of = Some(original);
        project.sheets.push(copy);
        project.sheets.push(Sheet::new("3枚目", PaperSize::A3, Orientation::Landscape));

        let names: Vec<&str> = project.real_sheets().map(|s| s.name.as_str()).collect();
        assert_eq!(names.len(), 2);
        assert_eq!(names[1], "3枚目");
        let numbers: Vec<usize> = project.real_sheets_numbered().map(|(n, _)| n).collect();
        assert_eq!(numbers, vec![1, 3]);
    }

    /// A terminal whose numbers were renumbered is written with its new number.
    /// 端子番号を振り直した端子台の端子は、新しい端子番号で表記される。
    #[test]
    fn a_renumbered_terminal_is_written_with_its_new_number() {
        let tb = symbol("terminal_block_3p", "TB1", &[("terminal_numbers", "11,12,13")]);
        assert_eq!(instance_pin_label(&tb, "2"), "12");
    }

    /// A terminal block without renumbering, and any other symbol, keeps the pin number of its symbol.
    /// 振り直しの無い端子台とその他のシンボルは、シンボルのピン番号のまま表記される。
    #[test]
    fn pins_without_an_override_keep_their_number() {
        assert_eq!(instance_pin_label(&symbol("terminal_block_3p", "TB1", &[]), "2"), "2");
        // 端子台でないシンボルに terminal_numbers があっても無視する
        assert_eq!(instance_pin_label(&symbol("resistor", "R1", &[("terminal_numbers", "8,9")]), "1"), "1");
    }

    /// A plug or socket that has a pole number is written with the pole number instead of its only pin number.
    /// 極番号を持つプラグ・ソケットは、ピン番号の代わりに極番号で表記される。
    #[test]
    fn a_plug_with_a_pole_number_is_written_with_the_pole() {
        let plug = symbol("connector_plug", "X1", &[("pole", "4")]);
        assert_eq!(instance_pin_label(&plug, "1"), "4");
    }

    /// On a sheet, a pin is written as reference and terminal joined by a colon, with the renumbered terminal number; an unknown entity keeps the raw pin.
    /// シート上の端子は「参照記号:端子」で表記され、振り直した端子番号が使われる。見つからないシンボルはピン番号のままになる。
    #[test]
    fn pin_ref_joins_reference_and_label() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let tb = symbol("terminal_block_3p", "TB1", &[("terminal_numbers", "11,12,13")]);
        let id = tb.id;
        sheet.entities.insert(id, Entity::Symbol(tb));
        assert_eq!(pin_ref(&sheet, id, "TB1", "3"), "TB1:13");
        assert_eq!(pin_ref(&sheet, Uuid::new_v4(), "K1", "A1"), "K1:A1");
    }

    /// `reference`の部品の端子`pin`に繋がるもの (番号の同じ接続点の指定なし)。
    fn connections_of(sheet: &Sheet, reference: &str, pin: &str) -> Vec<PinConnection> {
        let defs = sheet_symbol_defs(sheet);
        let inst = sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == reference => Some(s),
                _ => None,
            })
            .expect("部品");
        let def = crate::symbol::DefIndex::new(&defs).get(inst).expect("定義");
        let (_, at) = crate::netlist::pin_positions(inst, &def).into_iter().find(|(no, _)| no == pin).expect("端子");
        pin_connections(sheet, &defs, inst.id, pin, &at, None)
    }

    /// R1 (ピン2が107.5,50) と R2 (ピン1が122.5,50) を置き、`points`の配線 (線番7・赤0.5sq) を引いたシート。
    fn wired(points: &[(f64, f64)]) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        for (r, x) in [("R1", 100.0), ("R2", 130.0)] {
            let mut s = symbol("resistor", r, &[]);
            s.at = Point::new(x, 50.0);
            sheet.entities.insert(s.id, Entity::Symbol(s));
        }
        let mut w = crate::cable::test_support::wire(points);
        w.net = Some(" 7 ".into());
        w.color = "red".into();
        w.sq = 0.5;
        sheet.entities.insert(w.id, Entity::Wire(w));
        sheet
    }

    /// A wire ending on a terminal is one connection, with the wire number, the wire itself and what is at its other end.
    /// 端子に着く配線は1本の接続になり、線番・電線の仕様・反対側の接続先が分かる。
    #[test]
    fn a_wire_ending_on_the_pin_leads_to_its_other_end() {
        let sheet = wired(&[(107.5, 50.0), (122.5, 50.0)]);
        let c = connections_of(&sheet, "R1", "2");
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].wire_no.as_str(), c[0].color.as_str(), c[0].sq), ("7", "red", 0.5));
        assert_eq!(c[0].dests, ["R2:1"]);
        assert_eq!(c[0].far_points, [Point::new(122.5, 50.0)]);
        assert!(c[0].wire_id.is_some() && c[0].cable_core.is_empty());
    }

    /// A terminal that sits in the middle of a wire is connected to both ends of that wire.
    /// 配線の途中にある端子は、その配線の両方の端につながる。
    #[test]
    fn a_pin_in_the_middle_of_a_wire_leads_to_both_ends() {
        let sheet = wired(&[(92.5, 50.0), (122.5, 50.0)]);
        let c = connections_of(&sheet, "R1", "2");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["R1:1", "R2:1"]);
    }

    /// A cable core that lands directly on a terminal is a connection to the other end of that core, even though no wire is drawn.
    /// 端子に直接着くケーブルの芯は、配線が描かれていなくても、芯の反対側への接続になる。
    #[test]
    fn a_cable_core_landing_on_the_pin_leads_to_its_other_end() {
        let (mut sheet, cable) = aux_sheet();
        if let Some(Entity::Cable(c)) = sheet.entities.get_mut(&cable) {
            c.cores[0].color = "white".into();
            c.sq = 0.2;
        }
        let c = connections_of(&sheet, "J1", "1");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["J2:1"]);
        assert_eq!((c[0].cable_core.as_str(), c[0].harness.as_str()), ("W58/L", "W58"));
        assert_eq!((c[0].color.as_str(), c[0].sq, c[0].wire_no.as_str()), ("white", 0.2, ""));
        assert!(c[0].wire_id.is_none() && c[0].far_points.is_empty());
    }

    /// When the other end of a core continues as a wire, the destination is what that wire reaches and the wire number is the one written on it.
    /// 芯の反対側が配線に分かれている場合は、その配線の先が接続先になり、その配線の線番が使われる。
    #[test]
    fn a_core_with_a_breakout_wire_takes_its_destination_and_number_from_the_wire() {
        let mut lte = lte_sheet();
        if let Some(Entity::Wire(w)) = lte.sheet.entities.get_mut(&lte.wires[0]) {
            w.net = Some("15".into());
        }
        let c = connections_of(&lte.sheet, "USB1", "1");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["J45:1"]);
        assert_eq!((c[0].wire_no.as_str(), c[0].cable_core.as_str()), ("15", "W45/VBUS"));
    }

    /// When a part has two connection points with the same number, a core is found only at the point it lands on.
    /// 同じ番号の接続点が2つある部品では、芯はそれが着いている方の接続点でだけ見つかる。
    #[test]
    fn a_core_is_found_only_at_its_own_connection_point() {
        let (mut sheet, cable) = aux_sheet();
        let j1 = match sheet.entities.get_mut(&cable) {
            Some(Entity::Cable(c)) => match c.cores[0].end_a.as_mut() {
                Some(CoreEnd::Pin { part, index, .. }) => {
                    *index = Some(2);
                    *part
                }
                _ => panic!("ピンの端"),
            },
            _ => panic!("ケーブル"),
        };
        let defs = sheet_symbol_defs(&sheet);
        let away = Point::new(0.0, 0.0);
        assert_eq!(pin_connections(&sheet, &defs, j1, "1", &away, Some(1)).len(), 0);
        assert_eq!(pin_connections(&sheet, &defs, j1, "1", &away, Some(2)).len(), 1);
    }

    /// A wire that crosses one side of a terminal and ends on its other side does not list the terminal itself as a destination.
    /// 端子の片側を通ってもう片側で終わる配線では、その端子自身は接続先に出ない。
    #[test]
    fn a_terminal_is_never_its_own_destination() {
        let mut sheet = wired(&[(107.5, 50.0), (152.5, 50.0)]);
        sheet.entities.retain(|_, e| !matches!(e, Entity::Symbol(s) if s.reference == "R2"));
        let mut tb = symbol("terminal_block_1p", "TB1", &[]);
        tb.at = Point::new(150.0, 50.0);
        let (id, def) = (tb.id, crate::symbol::resolve_symbol("terminal_block_1p").unwrap());
        let points = crate::netlist::pin_positions(&tb, &def);
        sheet.entities.insert(id, Entity::Symbol(tb));
        let defs = sheet_symbol_defs(&sheet);
        assert_eq!(points.len(), 2);
        for (pin, at) in points {
            let c = pin_connections(&sheet, &defs, id, &pin, &at, None);
            assert_eq!(c.len(), 1, "{at:?}");
            assert_eq!(c[0].dests, ["R1:2"], "{at:?}");
        }
    }

    /// From the terminal where a cable core's breakout wire ends, the destination is the far end of the core, with the core and cable names.
    /// ケーブルの芯から分かれた配線が着く端子では、芯の反対側が接続先になり、芯とケーブルの名前も分かる。
    #[test]
    fn a_breakout_wire_leads_through_the_core_to_its_other_end() {
        let lte = lte_sheet();
        let c = connections_of(&lte.sheet, "J45", "2");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["USB1:2"]);
        assert_eq!((c[0].cable_core.as_str(), c[0].harness.as_str()), ("W45/D-", "W45"));
    }

    /// When a core continues as a wire at both ends, each terminal leads to the terminal at the end of the other wire.
    /// 芯の両側が配線に分かれている場合は、もう片方の配線の先の端子が接続先になる。
    #[test]
    fn a_core_with_wires_at_both_ends_leads_from_terminal_to_terminal() {
        use crate::cable::test_support::{core, insert, run_cable, wire};
        let mut sheet = wired(&[(107.5, 50.0), (110.0, 50.0)]);
        let left = sheet.entities.values().find_map(|e| if let Entity::Wire(w) = e { Some(w.id) } else { None }).unwrap();
        let right = insert(&mut sheet, Entity::Wire(wire(&[(122.5, 50.0), (120.0, 50.0)])));
        let mut cable = run_cable("W1", 0.2, vec![core("1", "red", CoreEnd::Wire { wire: left }, CoreEnd::Wire { wire: right })]);
        if let Entity::Cable(c) = &mut cable {
            c.run = vec![Point::new(111.0, 50.0), Point::new(119.0, 50.0)];
        }
        insert(&mut sheet, cable);
        assert_eq!(connections_of(&sheet, "R1", "2")[0].dests, ["R2:1"]);
        assert_eq!(connections_of(&sheet, "R2", "1")[0].dests, ["R1:2"]);
    }

    /// R1 (ピン2が107.5,50) と、`x`に中心を置いた`reference`の抵抗だけのシート (配線なし)。
    fn beside_r1(reference: &str, x: f64) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        for (r, x) in [("R1", 100.0), (reference, x)] {
            let mut s = symbol("resistor", r, &[]);
            s.at = Point::new(x, 50.0);
            sheet.entities.insert(s.id, Entity::Symbol(s));
        }
        sheet
    }

    /// Two terminals placed on exactly the same point are connected to each other without a wire, so there is no wire number, colour or gauge.
    /// 同じ位置に重ねた2つの端子は、配線が無くても互いの接続先になる。線番・線色・線径は無い。
    #[test]
    fn a_pin_stacked_on_another_pin_leads_to_that_pin() {
        let sheet = beside_r1("R2", 115.0);
        let c = connections_of(&sheet, "R1", "2");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].dests, ["R2:1"]);
        assert_eq!((c[0].wire_id, c[0].wire_no.as_str(), c[0].color.as_str(), c[0].sq), (None, "", "", 0.0));
        assert_eq!(connections_of(&sheet, "R2", "1")[0].dests, ["R1:2"]);
        assert!(connections_of(&sheet, "R1", "1").is_empty());
    }

    /// Terminals that are close together but not on the same point are not connected.
    /// 近くにあっても同じ位置にない端子どうしは、接続先にならない。
    #[test]
    fn a_pin_next_to_another_pin_is_not_connected() {
        assert!(connections_of(&beside_r1("R2", 116.0), "R1", "2").is_empty());
    }

    /// A terminal that has both a wire and another part's terminal on it leads to the far end of the wire and to that terminal.
    /// 配線と他の部品の端子の両方が重なっている端子は、配線の反対側と、重なった端子の両方につながる。
    #[test]
    fn a_stacked_pin_with_a_wire_leads_to_both() {
        let mut sheet = beside_r1("R2", 115.0);
        let mut r3 = symbol("resistor", "R3", &[]);
        r3.at = Point::new(100.0, 90.0);
        sheet.entities.insert(r3.id, Entity::Symbol(r3));
        let w = crate::cable::test_support::wire(&[(107.5, 50.0), (107.5, 90.0)]);
        sheet.entities.insert(w.id, Entity::Wire(w));
        let dests: Vec<Vec<String>> = connections_of(&sheet, "R1", "2").into_iter().map(|c| c.dests).collect();
        assert_eq!(dests, [["R3:2"], ["R2:1"]]);
    }

    /// The same terminal drawn twice on one point is not listed as its own destination.
    /// 同じ端子を同じ位置に2回描いても、その端子自身は接続先に出ない。
    #[test]
    fn a_terminal_drawn_twice_on_one_point_is_not_its_own_destination() {
        assert!(connections_of(&beside_r1("R1", 100.0), "R1", "2").is_empty());
    }

    /// A terminal placed directly on a ground mark leads to the net name of the mark.
    /// 接地の印に直接重ねた端子は、印のネット名が接続先になる。
    #[test]
    fn a_pin_on_a_ground_mark_leads_to_its_net_name() {
        let mut sheet = beside_r1("R2", 200.0);
        let mut mark = symbol("test_gnd_mark", "", &[]);
        mark.at = Point::new(107.5, 50.0);
        sheet.entities.insert(mark.id, Entity::Symbol(mark));
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(crate::symbol::test_net_mark("test_gnd_mark", "GND"));
        let r1 = sheet.entities.values().find(|e| matches!(e, Entity::Symbol(s) if s.reference == "R1")).unwrap().id();
        let c = pin_connections(&sheet, &defs, r1, "2", &Point::new(107.5, 50.0), None);
        assert_eq!(c.iter().map(|c| c.dests.clone()).collect::<Vec<_>>(), [["GND"]]);
    }
}
