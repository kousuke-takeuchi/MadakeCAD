//! 帳票とネット抽出が共有する小さな土台: 実シートの列挙と、端子の表記。
//!
//! - [`Project::real_sheets`]: 配置比較用の複製シート ([`Sheet::variant_of`]) を除いたシート。
//!   部品表・接点表・線番の採番・ケーブル一覧など、図面全体を数える処理は必ずこれを通す
//!   (複製は元シートの写しなので、数えると二重になる)。
//! - [`pin_label`]: 端子の表記。端子番号の振り直し ([`TerminalLabels`]) とコネクタの極番号を
//!   反映する。`参照記号:端子` を書く出力は必ずこれを通す (電線リスト・端子台チャートの接続先・
//!   PLC入出力表の接続先・盤内配線図・クロスリファレンス表)。

use crate::cable::{breakout_far_point, effective_wire};
use crate::draft::natural_cmp;
use crate::geometry::Point;
use crate::harness::harness_name_of_wire;
use crate::model::{Cable, CableCore, CoreEnd, Entity, EntityId, Project, RunEnd, Sheet, SymbolInstance};
use crate::netlist::{on_wire, CONNECT_EPS};
use crate::reports::endpoint_label;
use crate::symbol::SymbolDef;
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

/// 端子1つに繋がる電線1本ぶん (配線、または区間ケーブルの芯)。
#[derive(Debug, Clone, PartialEq)]
pub struct PinConnection {
    /// 図面の配線のid。端子に直接着くケーブルの芯は None。
    pub wire_id: Option<EntityId>,
    /// 線番 (前後の空白なし)。芯は反対側の分岐の配線の線番。無ければ空。
    pub wire_no: String,
    /// 反対側にあるもの (`参照記号:端子` かネットラベル名)。空と重複は含まない。
    pub dests: Vec<String>,
    /// 反対側の端の位置 (端子台チャートのページ順が使う)。芯では空。
    pub far_points: Vec<Point>,
    pub color: String,
    pub sq: f64,
    pub part_no: String,
    /// ハーネス名。芯はケーブルの参照記号。
    pub harness: String,
    /// `W45/D-` の形のケーブル芯。配線では空。
    pub cable_core: String,
}

/// 接続点 `at` (シンボル `part` の端子 `raw_pin`) に繋がる電線を集める。
///
/// - 配線は、ネットリストと同じく `at` が線分上のどこかにあれば繋がる ([`on_wire`])。
///   反対側は配線の端点のうち `at` でないもの (途中にある端子は両端)。
/// - 区間ケーブルの芯は、端がこの端子に直接着くもの。反対側は芯のもう一方の端。
/// - `index` は同じ番号の接続点が複数あるときの何番目か (1始まり。定義順、[`CoreEnd::Pin`] と同じ)。
///   `Some` はその接続点に着く芯だけ、`None` は番号が同じ接続点すべての芯。配線には効かない。
///
/// 並びは配線 (id順) が先、そのあと芯 (ケーブルの参照記号→芯の呼び名の順)。
pub fn pin_connections(
    sheet: &Sheet,
    defs: &[SymbolDef],
    part: EntityId,
    raw_pin: &str,
    at: &Point,
    index: Option<u32>,
) -> Vec<PinConnection> {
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
                .filter(|p| p.distance_to(at) >= CONNECT_EPS)
                .copied()
                .collect();
            let spec = effective_wire(sheet, w);
            PinConnection {
                wire_id: Some(w.id),
                wire_no: w.net.as_deref().unwrap_or("").trim().to_string(),
                dests: unique_names(far_points.iter().map(|p| endpoint_label(sheet, defs, p))),
                far_points,
                color: spec.color,
                sq: spec.sq,
                part_no: spec.part_no.unwrap_or_default(),
                harness: harness_name_of_wire(sheet, w),
                cable_core: String::new(),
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
        let other = match end {
            RunEnd::A => RunEnd::B,
            RunEnd::B => RunEnd::A,
        };
        let (dest, wire_no) = core_far_end(sheet, defs, c, core, other);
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
    out
}

/// 空と重複を除いた名前の列 (出た順)。
fn unique_names(names: impl IntoIterator<Item = String>) -> Vec<String> {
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
            let mut dest = pin_ref(sheet, *part, &s.reference, pin);
            if let Some(contact) = contact {
                dest = format!("{dest}/{contact}");
            }
            (dest, String::new())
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
}

