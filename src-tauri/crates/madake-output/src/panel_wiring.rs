//! 盤内配線図 (M4仕様 §8、.pen「M4残りデザイン⑤」`B2gfQZ`)。
//!
//! 盤レイアウトシートに置いた部品ごとに、**回路図**でその部品のピンに繋がっている電線を
//! 端子ごとに並べる: 端子 → 線番・行き先 (相手の`参照記号:ピン`かネットラベル)・線色/sq。
//! ACADEのパネル配線注記 (回路図の線番・線色・接続順をフットプリントの端子に注記) に相当する。
//!
//! 中身は毎回図面から導出する派生帳票で、編集はしない (線番・行き先を直すのは回路図)。
//! CSV ([`panel_wiring_csv`]) と図枠付きの図面ページ ([`panel_wiring_svg`]) の2様式。

use madake_base::Lang;
use std::collections::BTreeSet;

use madake_base::conn::instance_pin_label;
use madake_base::connection::connection_table;
use madake_base::model::{Entity, Project, SheetKind};
use madake_base::netlist::pin_positions;
use crate::report_sheet::{body_bottom, page_open, report_title_block, table_top, ReportKind, ReportMeta, REPORT_PAPER};
use madake_base::reports::csv_row;
use madake_base::wire_note::color_report_in;
use madake_base::svg::{line_el, rect_el, text_el, FRAME_MARGIN};
use madake_base::symbol::{sheet_symbol_defs, DefIndex};

/// 盤内配線図 (CSV) の列見出し。
pub const PANEL_WIRING_COLUMNS: [&str; 8] =
    ["盤", "機器", "型番", "端子", "線番", "行き先", "線色", "線径sq"];
const PANEL_WIRING_COLUMNS_EN: [&str; 8] =
    ["Panel", "Device", "Part number", "Terminal", "Wire number", "Destination", "Wire color", "Wire size (sq)"];

/// 端子1つに繋がる電線1本。
#[derive(Debug, Clone, PartialEq)]
pub struct WiringRow {
    pub pin: String,
    pub wire_no: String,
    pub dest: String,
    pub color: String,
    /// 線径の表記。違う線径の配線が混じる接続は " / " で全部並べる (線色と同じ)。
    pub sq: String,
}

/// 盤上の部品1つぶん。
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceWiring {
    /// 盤レイアウトシートの名前。
    pub panel: String,
    pub reference: String,
    pub part_no: String,
    pub rows: Vec<WiringRow>,
}

/// ピン番号の並べ方 (数字は数値順、それ以外は文字順で後ろ)。
fn pin_key(pin: &str) -> (u32, String) {
    (pin.parse::<u32>().unwrap_or(u32::MAX), pin.to_string())
}

/// 盤レイアウトシートごと・部品ごと (盤の読み順) の配線。回路図に無い部品は端子の行が無い。
pub fn panel_wiring(project: &Project) -> Vec<DeviceWiring> {
    // 接続先・線番・線色は接続の表から読む (表は1回だけ作る)
    let table = connection_table(project);
    let mut out = Vec::new();
    // 配置比較用の複製シートは、盤も回路図も数えない
    for panel in project.real_sheets().filter(|s| s.kind == SheetKind::Panel) {
        for fp in madake_base::panel::item_order(panel) {
            let reference = fp.reference.trim();
            if reference.is_empty() {
                continue;
            }
            let mut rows: Vec<WiringRow> = Vec::new();
            let mut seen = BTreeSet::new();
            for sheet in project.real_sheets().filter(|s| s.kind != SheetKind::Panel) {
                let defs = sheet_symbol_defs(sheet);
                let index = DefIndex::new(&defs);
                for e in sheet.entities.values() {
                    let Entity::Symbol(s) = e else { continue };
                    if s.reference.trim() != reference {
                        continue;
                    }
                    let Some(def) = index.get(s) else { continue };
                    for (pin, at) in pin_positions(s, &def) {
                        let label = instance_pin_label(&project.devices, s, &pin);
                        for c in table.at(s.id, &pin, Some(&at)) {
                            // 同じ接続は、端子の左右の接続点や描き直しがあっても1行
                            if !seen.insert((label.clone(), c.id)) {
                                continue;
                            }
                            rows.push(WiringRow {
                                pin: label.clone(),
                                wire_no: c.wire_no,
                                dest: c.dests.join(", "),
                                color: c.color,
                                sq: c.sq_text,
                            });
                        }
                    }
                }
            }
            rows.sort_by(|a, b| pin_key(&a.pin).cmp(&pin_key(&b.pin)).then_with(|| a.wire_no.cmp(&b.wire_no)).then_with(|| a.dest.cmp(&b.dest)));
            out.push(DeviceWiring {
                panel: panel.name.clone(),
                reference: reference.to_string(),
                part_no: fp.part_no.trim().to_string(),
                rows,
            });
        }
    }
    out
}

/// 盤内配線図のCSV (見出しは [`PANEL_WIRING_COLUMNS`]、端子1本の電線=1行)。
pub fn panel_wiring_csv(project: &Project) -> String {
    let mut out = match project.lang {
        Lang::Ja => PANEL_WIRING_COLUMNS,
        Lang::En => PANEL_WIRING_COLUMNS_EN,
    }
    .join(",");
    out.push('\n');
    for d in panel_wiring(project) {
        for r in &d.rows {
            out.push_str(&csv_row(&[
                d.panel.clone(),
                d.reference.clone(),
                d.part_no.clone(),
                r.pin.clone(),
                r.wire_no.clone(),
                r.dest.clone(),
                color_report_in(&r.color, project.lang),
                r.sq.clone(),
            ]));
            out.push('\n');
        }
    }
    out
}

/// 部品の箱の幅 (mm)。
const BOX_W: f64 = 24.0;
/// 端子1行の高さ (mm)。
const ROW_H: f64 = 6.0;
/// 引出線の長さ (mm)。
const LEAD: f64 = 10.0;
/// 文字の高さ (mm)。
const FONT: f64 = 2.5;
/// 部品の見出しの文字高さ (mm)。
const HEAD_FONT: f64 = 3.0;
/// 部品どうしの縦の隙間 (mm)。
const GAP: f64 = 6.0;
/// 列の数 (A4横に2列)。
const COLUMNS: usize = 2;

/// 盤内配線図の図面ページ。部品を2列に流し込み、入りきらなければ次のページへ送る。
/// 盤に部品が無ければ見出しだけの空のページを1枚返す。
pub fn panel_wiring_svg(project: &Project) -> Vec<String> {
    let meta = ReportMeta::from_project(project);
    let title = ReportKind::PanelWiring.title_in(project.lang);
    let devices = panel_wiring(project);
    let (pw, _) = REPORT_PAPER.dimensions_mm();
    let col_w = (pw - 2.0 * FRAME_MARGIN) / COLUMNS as f64;
    let (top, bottom) = (table_top(), body_bottom());
    // ページ割り: (ページ番号, 列, 上端y) を部品ごとに決める
    let mut placed: Vec<(usize, usize, f64)> = Vec::new();
    let (mut page, mut col, mut y) = (0usize, 0usize, top);
    for d in &devices {
        let h = HEAD_FONT + 2.0 + (d.rows.len().max(1) as f64) * ROW_H;
        if y + h > bottom && y > top {
            col += 1;
            y = top;
            if col == COLUMNS {
                col = 0;
                page += 1;
            }
        }
        placed.push((page, col, y));
        y += h + GAP;
    }
    let pages = placed.last().map_or(1, |p| p.0 + 1);
    (0..pages)
        .map(|p| {
            let mut out = page_open(title);
            for (d, (_, c, y)) in devices.iter().zip(&placed).filter(|(_, (pg, _, _))| *pg == p) {
                let x = FRAME_MARGIN + 6.0 + *c as f64 * col_w;
                let head = if d.part_no.is_empty() {
                    d.reference.clone()
                } else {
                    format!("{}  {}", d.reference, d.part_no)
                };
                text_el(&mut out, x, y + HEAD_FONT, HEAD_FONT, "#000", "start", &head);
                let box_top = y + HEAD_FONT + 2.0;
                let rows = d.rows.len().max(1) as f64;
                rect_el(&mut out, x, box_top, BOX_W, rows * ROW_H, "#fff", "#000", 0.35);
                for (i, r) in d.rows.iter().enumerate() {
                    let cy = box_top + (i as f64 + 0.5) * ROW_H;
                    let edge = x + BOX_W;
                    text_el(&mut out, edge - 1.5, cy + FONT * 0.35, FONT, "#000", "end", &r.pin);
                    line_el(&mut out, edge, cy, edge + LEAD, cy, 0.25, "#000");
                    let spec = [color_report_in(&r.color, project.lang).as_str(), &r.sq].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                    let label = [r.wire_no.as_str(), &format!("→{}", r.dest), spec.as_str()]
                        .into_iter()
                        .filter(|s| !s.is_empty() && *s != "→")
                        .collect::<Vec<_>>()
                        .join("  ");
                    text_el(&mut out, edge + LEAD + 1.5, cy + FONT * 0.35, FONT, "#000", "start", &label);
                }
            }
            report_title_block(&mut out, title, &meta, p + 1, pages);
            out.push_str("</svg>\n");
            out
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use madake_base::geometry::Point;
    use madake_base::model::*;
    use uuid::Uuid;

    /// 回路図にK1 (抵抗: ピン1=(92.5,50)、ピン2=(107.5,50)) と F1 を置き、K1:2→F1:1 を線番101・黒1.25sqで結ぶ。
    /// 盤シートにはK1 (型番 SAMPLE-K) のフットプリントだけを置く。
    fn project() -> Project {
        let mut p = Project::new("盤内配線");
        let sch = &mut p.sheets[0];
        for (r, x) in [("K1", 100.0), ("F1", 130.0)] {
            let s = Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: "resistor".into(),
                at: Point::new(x, 50.0),
                rotation: 0,
                mirror: false,
                reference: r.into(),
                value: String::new(),
                attrs: Default::default(),
            });
            sch.entities.insert(s.id(), s);
        }
        let w = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(107.5, 50.0), Point::new(122.5, 50.0)],
            color: "black".into(),
            sq: 1.25,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: Some("101".into()),
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        });
        sch.entities.insert(w.id(), w);
        let mut panel = Sheet::new_kind("盤 CP-1", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        let fp = Entity::Footprint(Footprint {
            device: None,
            id: Uuid::new_v4(),
            at: Point::new(100.0, 100.0),
            w: 20.0,
            h: 40.0,
            rotation: 0,
            reference: "K1".into(),
            part_no: "SAMPLE-K".into(),
            item_no: None,
        });
        panel.entities.insert(fp.id(), fp);
        p.sheets.push(panel);
        p
    }

    /// The panel wiring lists, for each part on a panel sheet, every wire on its pins in the schematic: pin, wire number, the other end, colour and gauge.
    /// 盤内配線図は、盤に置いた部品ごとに、回路図でそのピンに繋がる電線を端子・線番・行き先・線色・線径で並べる。
    #[test]
    fn the_panel_wiring_lists_each_pin_wire_with_its_destination() {
        let wiring = panel_wiring(&project());
        assert_eq!(wiring.len(), 1);
        let d = &wiring[0];
        assert_eq!((d.panel.as_str(), d.reference.as_str(), d.part_no.as_str()), ("盤 CP-1", "K1", "SAMPLE-K"));
        assert_eq!(
            d.rows,
            vec![WiringRow { pin: "2".into(), wire_no: "101".into(), dest: "F1:1".into(), color: "black".into(), sq: "1.25".into() }]
        );
        let csv = panel_wiring_csv(&project());
        assert!(csv.starts_with(&PANEL_WIRING_COLUMNS.join(",")));
        assert!(csv.contains("盤 CP-1,K1,SAMPLE-K,2,101,F1:1,黒,1.25\n"), "{csv}");
    }

    /// The colour column and the sheet of the panel wiring print the Japanese colour name.
    /// 盤内配線図の線色の列と図面ページには、日本語の色名が出る。
    #[test]
    fn the_panel_wiring_prints_japanese_colour_names() {
        let csv = panel_wiring_csv(&project());
        assert!(csv.contains(",F1:1,黒,1.25\n"), "{csv}");
        let pages = panel_wiring_svg(&project()).join("");
        assert!(pages.contains("黒 1.25") && !pages.contains("black 1.25"), "{pages}");
    }

    /// A run-cable breakout wire on a pin is listed with its core's colour and the cable's gauge, not blank.
    /// ピンに着く区間ケーブルの分岐の配線は、空欄ではなく芯の線色とケーブルの線径で並ぶ。
    #[test]
    fn a_breakout_wire_is_listed_with_the_core_colour_and_cable_gauge() {
        let mut p = project();
        let sch = &mut p.sheets[0];
        let wire = sch.entities.values().find_map(|e| if let Entity::Wire(w) = e { Some(w.id) } else { None }).unwrap();
        if let Some(Entity::Wire(w)) = sch.entities.get_mut(&wire) {
            w.color = String::new();
            w.sq = 0.0;
        }
        madake_base::cable::test_support::attach_breakout_core(sch, wire, "green", 0.2, "");
        let rows = &panel_wiring(&p)[0].rows;
        assert_eq!((rows[0].color.as_str(), rows[0].sq.as_str()), ("green", "0.2"));
    }

    /// The panel wiring sheet draws each part with its terminal rows, and is an empty heading page when no panel has parts.
    /// 盤内配線図の図面ページは部品ごとに端子の行を描き、盤に部品が無ければ見出しだけのページになる。
    #[test]
    fn the_panel_wiring_sheet_draws_parts_or_an_empty_page() {
        let pages = panel_wiring_svg(&project());
        assert_eq!(pages.len(), 1);
        assert!(pages[0].contains("K1  SAMPLE-K"));
        assert!(pages[0].contains("101  →F1:1  黒 1.25"), "{}", pages[0]);
        let empty = panel_wiring_svg(&Project::new("空"));
        assert_eq!(empty.len(), 1);
    }

    /// 盤シートに参照記号`reference`のフットプリントを足す。
    fn add_footprint(p: &mut Project, reference: &str) {
        let fp = Entity::Footprint(Footprint {
            device: None,
            id: Uuid::new_v4(),
            at: Point::new(150.0, 100.0),
            w: 20.0,
            h: 40.0,
            rotation: 0,
            reference: reference.into(),
            part_no: String::new(),
            item_no: None,
        });
        p.sheets[1].entities.insert(fp.id(), fp);
    }

    fn rows_of(p: &Project, reference: &str) -> Vec<WiringRow> {
        panel_wiring(p).into_iter().find(|d| d.reference == reference).expect("機器").rows
    }

    /// A block part is listed with its own pin names and what each pin is wired to.
    /// ブロックの部品は、そのブロック自身の端子名と接続先が並ぶ。
    #[test]
    fn a_block_is_listed_under_its_own_pin_names() {
        let mut p = project();
        let attrs = [("block_pins".to_string(), r#"{"left":[{"no":"IN1"}],"right":[{"no":"OUT1"}]}"#.to_string())];
        let block = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: madake_base::block::BLOCK_SYMBOL_ID.into(),
            at: Point::new(100.0, 150.0),
            rotation: 0,
            mirror: false,
            reference: "CTRL1".into(),
            value: String::new(),
            attrs: attrs.into_iter().collect(),
        });
        let r = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(150.0, 150.0),
            rotation: 0,
            mirror: false,
            reference: "R1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        let Entity::Symbol(inst) = &block else { panic!("ブロック") };
        let def = madake_base::block::block_symbol(&inst.attrs).expect("ブロックの定義");
        let out1 = pin_positions(inst, &def).into_iter().find(|(no, _)| no == "OUT1").unwrap().1;
        // R1のピン1 (x=142.5) へ配線
        let r = {
            let mut r = r;
            if let Entity::Symbol(s) = &mut r {
                s.at.y = out1.y;
            }
            r
        };
        let w = Entity::Wire(madake_base::cable::test_support::wire(&[(out1.x, out1.y), (142.5, out1.y)]));
        for e in [block, r, w] {
            p.sheets[0].entities.insert(e.id(), e);
        }
        add_footprint(&mut p, "CTRL1");
        let rows = rows_of(&p, "CTRL1");
        let listed: Vec<(&str, &str)> = rows.iter().map(|r| (r.pin.as_str(), r.dest.as_str())).collect();
        assert_eq!(listed, [("OUT1", "R1:1")]);
    }

    /// A renumbered terminal block is listed with its new terminal numbers.
    /// 端子番号を振り直した端子台は、新しい端子番号で並ぶ。
    #[test]
    fn a_renumbered_terminal_block_is_listed_with_its_new_numbers() {
        let mut p = project();
        let tb = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_3p".into(),
            at: Point::new(100.0, 150.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: [("terminal_numbers".to_string(), "11,12,13".to_string())].into_iter().collect(),
        };
        let def = madake_base::symbol::resolve_symbol(&tb.symbol_id).unwrap();
        let at = pin_positions(&tb, &def).into_iter().find(|(no, _)| no == "1").unwrap().1;
        let w = Entity::Wire(madake_base::cable::test_support::wire(&[(at.x, at.y), (at.x - 20.0, at.y)]));
        for e in [Entity::Symbol(tb), w] {
            p.sheets[0].entities.insert(e.id(), e);
        }
        add_footprint(&mut p, "TB1");
        assert_eq!(rows_of(&p, "TB1")[0].pin, "11");
    }

    /// A part wired only by a cable core gets a row with the core's destination, colour and gauge.
    /// ケーブルの芯だけでつながる部品にも、芯の行き先・線色・線径の行が出る。
    #[test]
    fn a_part_fed_only_by_a_cable_core_gets_a_row() {
        use madake_base::cable::test_support::{core, pin_end, run_cable};
        let mut p = project();
        let id = |p: &Project, r: &str| {
            p.sheets[0]
                .entities
                .values()
                .find_map(|e| match e {
                    Entity::Symbol(s) if s.reference == r => Some(s.id),
                    _ => None,
                })
                .unwrap()
        };
        let (k1, f1) = (id(&p, "K1"), id(&p, "F1"));
        let cable = run_cable("W1", 0.2, vec![core("1", "red", pin_end(k1, "1"), pin_end(f1, "2"))]);
        p.sheets[0].entities.insert(cable.id(), cable);
        assert_eq!(
            rows_of(&p, "K1")[0],
            WiringRow { pin: "1".into(), wire_no: String::new(), dest: "F1:2".into(), color: "red".into(), sq: "0.2".into() }
        );
    }

    /// Layout-comparison copies of the schematic and panel sheets do not add the same wiring again.
    /// 回路図や盤の配置比較用の複製シートがあっても、同じ配線が重ねて並ばない。
    #[test]
    fn layout_copies_do_not_double_the_panel_wiring() {
        let mut p = project();
        madake_base::cable::test_support::add_layout_copy(&mut p, 0);
        madake_base::cable::test_support::add_layout_copy(&mut p, 1);
        let wiring = panel_wiring(&p);
        assert_eq!(wiring.len(), 1);
        assert_eq!(wiring[0].rows.len(), 1);
    }

    /// A part on a cable core's breakout wire is listed with the part at the other end of the cable as its destination.
    /// ケーブルの芯から分かれた配線が着く部品には、ケーブルの反対側の機器が行き先として並ぶ。
    #[test]
    fn a_part_on_a_breakout_wire_lists_the_other_end_of_the_cable() {
        let mut p = project();
        p.sheets[0] = madake_base::cable::test_support::lte_sheet().sheet;
        add_footprint(&mut p, "J45");
        let rows = rows_of(&p, "J45");
        let listed: Vec<(&str, &str)> = rows.iter().map(|r| (r.pin.as_str(), r.dest.as_str())).collect();
        assert_eq!(listed, [("1", "USB1:1"), ("2", "USB1:2"), ("3", "USB1:3"), ("4", "USB1:4")]);
    }

    /// A wire touching both sides of one terminal is listed once, and the terminal itself is not its destination.
    /// 端子の両側の接続点に触れる配線は1行だけ並び、その端子自身は行き先に出ない。
    #[test]
    fn a_wire_across_a_terminal_is_listed_once_without_the_terminal_itself() {
        let mut p = project();
        let tb = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_1p".into(),
            at: Point::new(200.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        let def = madake_base::symbol::resolve_symbol(&tb.symbol_id).unwrap();
        let right = pin_positions(&tb, &def).into_iter().map(|(_, p)| p).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        // F1のピン2 (137.5,50) から、左の接続点を通って右の接続点まで
        let w = Entity::Wire(madake_base::cable::test_support::wire(&[(137.5, 50.0), (right.x, right.y)]));
        for e in [Entity::Symbol(tb), w] {
            p.sheets[0].entities.insert(e.id(), e);
        }
        add_footprint(&mut p, "TB1");
        let rows = rows_of(&p, "TB1");
        assert_eq!(rows.iter().map(|r| r.dest.as_str()).collect::<Vec<_>>(), ["F1:2"]);
    }

    /// A pin placed directly on another part's pin is listed with that pin as its destination, and the wire number, colour and gauge stay empty.
    /// 他の部品の端子に直接重ねた端子は、その端子を行き先として並び、線番・線色・線径は空欄になる。
    #[test]
    fn a_stacked_pin_is_listed_without_a_wire() {
        let mut p = project();
        let sch = &mut p.sheets[0];
        sch.entities.retain(|_, e| !matches!(e, Entity::Wire(_)));
        for e in sch.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == "F1" {
                    s.at = Point::new(115.0, 50.0);
                }
            }
        }
        assert_eq!(
            panel_wiring(&p)[0].rows,
            vec![WiringRow { pin: "2".into(), wire_no: String::new(), dest: "F1:1".into(), color: String::new(), sq: String::new() }]
        );
    }

    /// When the wires between two terminals have different colours and sizes, the row prints all of them in both columns.
    /// 2つの端子の間の配線で線色と線径が違うときは、線色の欄と線径の欄の両方に、すべての値を出力する。
    #[test]
    fn mixed_colours_and_sizes_are_all_printed() {
        let mut p = project();
        let sch = &mut p.sheets[0];
        let Some(Entity::Wire(mut a)) = sch.entities.values().find(|e| matches!(e, Entity::Wire(_))).cloned() else {
            unreachable!()
        };
        let mut b = Wire { id: Uuid::new_v4(), color: "red".into(), sq: 2.0, ..a.clone() };
        a.points[1] = Point::new(115.0, 50.0);
        b.points[0] = Point::new(115.0, 50.0);
        for w in [a, b] {
            sch.entities.insert(w.id, Entity::Wire(w));
        }
        // 並びは電線リストと同じで、From (表記の順で先のF1:1) の側から
        let csv = panel_wiring_csv(&p);
        assert!(csv.lines().any(|l| l.ends_with("2,101,F1:1,赤 / 黒,2 / 1.25")), "{csv}");
    }
}
