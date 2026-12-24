//! 線番(ワイヤ番号)の自動採番。
//!
//! 線番は**ネット単位**の属性で、同一ネットの全Wireの [`crate::model::Wire::net`] へ
//! 同じ文字列を書き込む。採番順は「上→下、同じ高さなら左→右」で決定的。

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::model::{Entity, EntityId, Project, Sheet, SheetId, WireNumber};
use crate::netlist::extract_wire_nets;
use crate::symbol::sheet_symbol_defs;

/// 自動採番の方式 (IEC 62491 / ACADE慣行: 既定は連番)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RenumberMode {
    /// 追い番: 既存の線番・ネットラベルを保持し、未採番のネットにだけ新しい番号を振る。
    Append,
    /// 振り直し: 数字の線番を全て捨てて振り直す。数字でない手動の名前は保持する。
    Renumber,
}

/// 開始番号の既定値 (JSONで省略されたとき)。
pub fn default_start() -> u32 {
    1
}

/// 自動採番が生成する形 (数字だけ) の線番か。手動で付けた名前と区別するために使う。
pub fn is_generated_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// 採番対象のネット1件。
pub struct NumberingNet {
    /// 線番を書き込むWireのid。空 = 書き込み対象外 (ネットラベル付きネット)。
    pub wire_ids: Vec<EntityId>,
    /// 保持する既存の名前・線番。Noneなら新規に番号を振る対象。
    pub keep: Option<String>,
}

/// ネットの代表位置 (最も上、同じ高さなら最も左の点)。採番順の基準。
fn net_anchor(sheet: &Sheet, wire_ids: &[EntityId]) -> (f64, f64) {
    let mut best = (f64::MAX, f64::MAX);
    for id in wire_ids {
        if let Some(Entity::Wire(w)) = sheet.entities.get(id) {
            for p in &w.points {
                if (p.y, p.x) < best {
                    best = (p.y, p.x);
                }
            }
        }
    }
    best
}

/// シートのネットを採番順 (上→下、同じ高さなら左→右) に並べ、
/// 各ネットが既存の名前・線番を保持するかどうかを判定する。
pub fn numbering_nets(sheet: &Sheet, mode: RenumberMode) -> Vec<NumberingNet> {
    numbering_nets_with(sheet, mode, &BTreeSet::new())
}

/// [`numbering_nets`] に、固定する線番を加えたもの。`fixed` にある線番のネットは、
/// 振り直し ([`RenumberMode::Renumber`]) でも保持する。
pub fn numbering_nets_with(sheet: &Sheet, mode: RenumberMode, fixed: &BTreeSet<String>) -> Vec<NumberingNet> {
    let nets = extract_wire_nets(sheet, &sheet_symbol_defs(sheet));
    let mut ordered: Vec<(f64, f64, EntityId, NumberingNet)> = nets
        .into_iter()
        .map(|net| {
            let (y, x) = net_anchor(sheet, &net.wire_ids);
            let tie = net.wire_ids.iter().min().copied().unwrap_or_default();
            let item = if net.label.is_some() {
                // ネットラベル付きは名前が確定しているので触らない (番号は予約だけする)
                NumberingNet {
                    wire_ids: Vec::new(),
                    keep: net.label.clone(),
                }
            } else {
                let keep = match (&net.wire_no, mode) {
                    (Some(no), RenumberMode::Append) => Some(no.clone()),
                    (Some(no), RenumberMode::Renumber)
                        if !is_generated_number(no) || fixed.iter().any(|f| f.trim() == no) =>
                    {
                        Some(no.clone())
                    }
                    _ => None,
                };
                NumberingNet {
                    wire_ids: net.wire_ids.clone(),
                    keep,
                }
            };
            (y, x, tie, item)
        })
        .collect();
    ordered.sort_by(|a, b| {
        (a.0, a.1)
            .partial_cmp(&(b.0, b.1))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.2.cmp(&b.2))
    });
    // 同じ数字の線番を持つ別々のネット (ネットを分けた後など) は、順で最初のネットだけが保持する。
    // 数字のラベル名は変えられないので、同じ番号のネットより先に数える
    let mut seen: BTreeSet<String> = ordered
        .iter()
        .filter(|(_, _, _, n)| n.wire_ids.is_empty())
        .filter_map(|(_, _, _, n)| n.keep.clone())
        .filter(|k| is_generated_number(k))
        .collect();
    ordered
        .into_iter()
        .map(|(_, _, _, mut n)| {
            if !n.wire_ids.is_empty() && n.keep.as_ref().is_some_and(|k| is_generated_number(k) && !seen.insert(k.clone())) {
                n.keep = None;
            }
            n
        })
        .collect()
}

/// 連番の発行器。既に使われている名前・線番を避けて番号を配る。
pub struct Numberer {
    next: u32,
    used: BTreeSet<String>,
}

impl Numberer {
    pub fn new(start: u32) -> Self {
        Self {
            next: start,
            used: BTreeSet::new(),
        }
    }

    /// 保持する名前・線番を予約し、以後その番号を配らないようにする。
    pub fn reserve(&mut self, name: &str) {
        self.used.insert(name.to_string());
    }

    /// 次の未使用番号を発行する。
    pub fn issue(&mut self) -> String {
        loop {
            let candidate = self.next.to_string();
            self.next = self.next.saturating_add(1);
            if !self.used.contains(&candidate) {
                self.used.insert(candidate.clone());
                return candidate;
            }
        }
    }
}

/// 1シート分の採番結果 (wire id, 新しい線番) を返す。
/// 保持するネットも同値へ揃えるため、ネット内の全Wireが結果に含まれる。
pub fn plan_sheet(sheet: &Sheet, mode: RenumberMode, numberer: &mut Numberer) -> Vec<(EntityId, String)> {
    plan_sheet_with(sheet, mode, numberer, &BTreeSet::new())
}

/// [`plan_sheet`] に、固定する線番を加えたもの ([`numbering_nets_with`])。
pub fn plan_sheet_with(
    sheet: &Sheet,
    mode: RenumberMode,
    numberer: &mut Numberer,
    fixed: &BTreeSet<String>,
) -> Vec<(EntityId, String)> {
    let nets = numbering_nets_with(sheet, mode, fixed);
    let mut out = Vec::new();
    for net in &nets {
        if let Some(keep) = &net.keep {
            for id in &net.wire_ids {
                out.push((*id, keep.clone()));
            }
        }
    }
    for net in &nets {
        if net.keep.is_none() && !net.wire_ids.is_empty() {
            let number = numberer.issue();
            for id in &net.wire_ids {
                out.push((*id, number.clone()));
            }
        }
    }
    out
}

/// 採番前に、対象シートで既に使われている名前・線番を予約する。
pub fn reserve_sheet(sheet: &Sheet, mode: RenumberMode, numberer: &mut Numberer) {
    reserve_sheet_with(sheet, mode, numberer, &BTreeSet::new())
}

/// [`reserve_sheet`] に、固定する線番を加えたもの ([`numbering_nets_with`])。
pub fn reserve_sheet_with(sheet: &Sheet, mode: RenumberMode, numberer: &mut Numberer, fixed: &BTreeSet<String>) {
    for net in numbering_nets_with(sheet, mode, fixed) {
        if let Some(keep) = net.keep {
            numberer.reserve(&keep);
        }
    }
}

/// 採番で変わる線番1件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberChange {
    pub sheet_id: SheetId,
    pub wire_id: EntityId,
    pub old: Option<String>,
    pub new: String,
}

/// 採番を実行せずに、変わる線番だけを返す。手順は `Command::RenumberWires` と同じ
/// (対象シート全体の予約のあと、シート順に採番)。`fixed` の線番は保持し、ほかのネットには配らない。
/// `sheet_id` が None なら複製シートを除く全シート。存在しないシートなら空。
pub fn preview_renumber(
    project: &Project,
    sheet_id: Option<SheetId>,
    mode: RenumberMode,
    start: u32,
    fixed: &BTreeSet<String>,
) -> Vec<WireNumberChange> {
    let targets: Vec<&Sheet> = match sheet_id {
        Some(id) => project.sheet(id).into_iter().collect(),
        None => project.real_sheets().collect(),
    };
    let mut numberer = Numberer::new(start);
    for number in fixed {
        numberer.reserve(number.trim());
    }
    for sheet in &targets {
        reserve_sheet_with(sheet, mode, &mut numberer, fixed);
    }
    let mut out = Vec::new();
    for sheet in &targets {
        for (wire_id, new) in plan_sheet_with(sheet, mode, &mut numberer, fixed) {
            let Some(Entity::Wire(w)) = sheet.entities.get(&wire_id) else { continue };
            if w.net.as_deref().map(str::trim) != Some(new.as_str()) {
                out.push(WireNumberChange { sheet_id: sheet.id, wire_id, old: w.net.clone(), new });
            }
        }
    }
    out
}

/// preview の結果をそのまま書き込むコマンド列 (シートごとに `Command::SetWireNumbers` 1件)。
pub fn changes_to_commands(changes: &[WireNumberChange]) -> Vec<Command> {
    let mut by_sheet: Vec<(SheetId, Vec<WireNumber>)> = Vec::new();
    for change in changes {
        let number = WireNumber { wire_id: change.wire_id, number: Some(change.new.clone()) };
        match by_sheet.iter_mut().find(|(id, _)| *id == change.sheet_id) {
            Some((_, numbers)) => numbers.push(number),
            None => by_sheet.push((change.sheet_id, vec![number])),
        }
    }
    by_sheet
        .into_iter()
        .map(|(sheet_id, numbers)| Command::SetWireNumbers { sheet_id, numbers })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::command::{Command, Engine};
    use crate::geometry::Point;
    use crate::model::*;
    use crate::wire_no::{changes_to_commands, preview_renumber, RenumberMode, WireNumberChange};
    use std::collections::BTreeSet;
    use uuid::Uuid;

    fn wire(points: &[(f64, f64)], net: Option<&str>) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            color: "black".into(),
            sq: 0.3,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: net.map(|s| s.to_string()),
            dashed: false, weight_mm: None,
        })
    }

    /// 横一直線のワイヤ (id順に返す) をシートへ入れ、engineとwire idを返す。
    fn engine_with(wires: Vec<Entity>) -> (Engine, SheetId, Vec<EntityId>) {
        let mut project = Project::new("t");
        let sheet_id = project.sheets[0].id;
        let ids: Vec<EntityId> = wires.iter().map(|e| e.id()).collect();
        let sheet = project.sheet_mut(sheet_id).unwrap();
        for e in wires {
            sheet.entities.insert(e.id(), e);
        }
        (Engine::new(project), sheet_id, ids)
    }

    /// 3本の独立した横線 (y=10 / 20 / 30)。真ん中だけ既存線番を持たせられる。
    fn three_rows(middle_net: Option<&str>) -> (Engine, SheetId, Vec<EntityId>) {
        engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
            wire(&[(0.0, 20.0), (20.0, 20.0)], middle_net),
            wire(&[(0.0, 30.0), (20.0, 30.0)], None),
        ])
    }

    fn net_of(engine: &Engine, sheet_id: SheetId, id: EntityId) -> Option<String> {
        let Entity::Wire(w) = &engine.project().sheet(sheet_id).unwrap().entities[&id] else {
            panic!("not a wire")
        };
        w.net.clone()
    }

    fn renumber(engine: &mut Engine, sheet_id: Option<SheetId>, mode: RenumberMode, start: u32) {
        engine
            .execute(Command::RenumberWires {
                sheet_id,
                mode,
                start,
            })
            .unwrap();
    }

    /// Append mode numbers only the nets that have no number yet, leaving already numbered nets untouched.
    /// 追い番モードは線番の無いネットにだけ番号を振り、すでに線番を持つネットはそのまま残す。
    #[test]
    fn append_numbers_only_unnumbered_nets() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"), "既存線番は保持");
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("2"));
    }

    /// New numbers never collide with numbers that are already used on the drawing.
    /// 新しく振る番号は、図面ですでに使われている番号とは決して衝突しない。
    #[test]
    fn append_skips_numbers_already_in_use() {
        let (mut engine, sid, ids) = three_rows(Some("1"));
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("2"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("3"));
    }

    /// Renumber mode throws away every numeric wire number and assigns fresh consecutive numbers from the start value.
    /// 振り直しモードは数字の線番を全て捨て、開始番号から順に新しい連番を振り直す。
    #[test]
    fn renumber_reassigns_every_numeric_wire_number() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("2"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("3"));
    }

    /// A hand-written name that is not a plain number (for example "24V_1") survives a full renumber.
    /// 数字ではない手書きの名前 (例: "24V_1") は、全振り直しをしても消えずに残る。
    #[test]
    fn renumber_keeps_manual_non_numeric_names() {
        let (mut engine, sid, ids) = three_rows(Some("24V_1"));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("24V_1"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("2"));
    }

    /// A net that carries a net label keeps the label as its name and is never given a wire number.
    /// ネットラベルが付いたネットはラベル名がそのまま名前になり、線番は振られない。
    #[test]
    fn nets_with_a_net_label_are_never_numbered() {
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 20.0),
            name: "N-P1".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
            wire(&[(0.0, 20.0), (20.0, 20.0)], None),
            label,
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]), None, "ラベル付きネットは無採番");
    }

    /// All wires of one net receive the very same wire number, even when they were drawn as separate segments.
    /// 1つのネットに属する全ワイヤには、別々に描かれていても同じ線番が入る。
    #[test]
    fn every_wire_of_a_net_gets_the_same_number() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
            wire(&[(20.0, 10.0), (20.0, 40.0)], None),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("1"));
    }

    /// Undo after an automatic renumbering restores every previous wire number, including wires that had none.
    /// 自動採番のundoは、線番が無かったワイヤも含めて全ての線番を元の状態へ戻す。
    #[test]
    fn undo_restores_previous_wire_numbers() {
        let (mut engine, sid, ids) = three_rows(Some("5"));
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        engine.undo().unwrap().unwrap();
        assert_eq!(net_of(&engine, sid, ids[0]), None);
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"));
        assert_eq!(net_of(&engine, sid, ids[2]), None);
    }

    /// Numbering runs top to bottom, and left to right within the same height, so the same drawing always yields the same numbers.
    /// 採番は上から下へ、同じ高さなら左から右へ進むため、同じ図面なら常に同じ線番になる。
    #[test]
    fn numbering_order_is_top_to_bottom_then_left_to_right() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 30.0), (20.0, 30.0)], None),
            wire(&[(50.0, 10.0), (70.0, 10.0)], None),
            wire(&[(0.0, 10.0), (20.0, 10.0)], None),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("1"), "最上段の左");
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("2"), "最上段の右");
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("3"), "下の段");
    }

    /// Numbering can start from any number, for example 100 for a second panel.
    /// 開始番号は自由に指定でき、例えば2面目の盤を100番から始められる。
    #[test]
    fn numbering_starts_at_the_given_start_number() {
        let (mut engine, sid, ids) = three_rows(None);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 100);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("100"));
        assert_eq!(net_of(&engine, sid, ids[2]).as_deref(), Some("102"));
    }

    /// Without a sheet id every sheet of the project is numbered in sheet order with numbers unique across the whole project.
    /// シートを指定しない採番はプロジェクトの全シートをシート順に処理し、番号は図面全体で重複しない。
    #[test]
    fn numbering_without_a_sheet_covers_the_whole_project() {
        let mut project = Project::new("t");
        let s1 = project.sheets[0].id;
        let w1 = wire(&[(0.0, 10.0), (20.0, 10.0)], None);
        let (id1, id2) = (w1.id(), Uuid::new_v4());
        project.sheet_mut(s1).unwrap().entities.insert(w1.id(), w1);
        let mut sheet2 = Sheet::new("S2", PaperSize::A3, Orientation::Landscape);
        let s2 = sheet2.id;
        let mut w2 = wire(&[(0.0, 10.0), (20.0, 10.0)], None);
        if let Entity::Wire(w) = &mut w2 {
            w.id = id2;
        }
        sheet2.entities.insert(id2, w2);
        project.sheets.push(sheet2);

        let mut engine = Engine::new(project);
        renumber(&mut engine, None, RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, s1, id1).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, s2, id2).as_deref(), Some("2"), "シートを跨いで一意");
    }

    /// A single wire number can be edited directly, and undo puts the previous value back.
    /// 線番は1本ずつ直接編集でき、undoで以前の値に戻る。
    #[test]
    fn set_wire_numbers_edits_one_wire_and_is_undoable() {
        let (mut engine, sid, ids) = three_rows(None);
        engine
            .execute(Command::SetWireNumbers {
                sheet_id: sid,
                numbers: vec![WireNumber {
                    wire_id: ids[0],
                    number: Some("W7".into()),
                }],
            })
            .unwrap();
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("W7"));
        engine.undo().unwrap().unwrap();
        assert_eq!(net_of(&engine, sid, ids[0]), None);
    }

    /// The renumber command is plain JSON ({"type":"renumber_wires","mode":"append","start":1}), so AI agents and the CLI can send it.
    /// 採番コマンドは素のJSON ({"type":"renumber_wires","mode":"append","start":1}) で表現でき、AIやCLIから送れる。
    #[test]
    fn renumber_command_is_plain_json() {
        let cmd: Command =
            serde_json::from_str(r#"{"type":"renumber_wires","mode":"append","start":1}"#).unwrap();
        let Command::RenumberWires {
            sheet_id,
            mode,
            start,
        } = cmd
        else {
            panic!("renumber_wiresとして解釈されない")
        };
        assert_eq!(sheet_id, None, "省略時は全シート");
        assert_eq!(mode, RenumberMode::Append);
        assert_eq!(start, 1);
        let back = serde_json::to_string(&Command::RenumberWires {
            sheet_id: None,
            mode: RenumberMode::Renumber,
            start: 10,
        })
        .unwrap();
        assert!(back.contains("\"mode\":\"renumber\""), "{back}");
    }

    /// Renumbering wires on a sheet with a connector-to-connector single-line cable numbers the drawn wires 1, 2 with no gap left by the cable's wire-less core nets.
    /// コネクタ同士を結ぶ1本線ケーブルがあるシートで線番を振り直しても、配線は1, 2と飛ばずに番号が付く (配線の無い芯のネットは番号を使わない)。
    #[test]
    fn core_only_nets_take_no_wire_number() {
        let (aux, _) = crate::cable::test_support::aux_sheet();
        let w1 = wire(&[(0.0, 200.0), (20.0, 200.0)], None);
        let w2 = wire(&[(0.0, 210.0), (20.0, 210.0)], None);
        let (id1, id2) = (w1.id(), w2.id());
        let mut all: Vec<Entity> = aux.entities.into_values().collect();
        all.push(w1);
        all.push(w2);
        let (mut engine, sid, _) = engine_with(all);
        renumber(&mut engine, Some(sid), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sid, id1).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, id2).as_deref(), Some("2"));
    }

    /// A wire between two USB ports carries four contact nets but gets one wire number, and the next wire gets the next number.
    /// 2つの USB ポートの間の配線は接点のネットを4つ運ぶが線番は1つで、次の配線には次の番号が付く。
    #[test]
    fn a_usb_wire_between_two_ports_gets_one_wire_number() {
        use crate::block::port_fixtures::{port_block, USB};
        let hub = Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB));
        let dongle = Entity::Symbol(port_block("LTE1", 200.0, 100.0, "left", "P1", &USB));
        // ブロックのピンは外形から 2.5mm 外 (右ピン = x+10、左ピン = x-10)
        let usb = wire(&[(110.0, 100.0), (190.0, 100.0)], None);
        let other = wire(&[(0.0, 150.0), (20.0, 150.0)], None);
        let (mut engine, sheet_id, ids) = engine_with(vec![hub, dongle, usb, other]);
        renumber(&mut engine, Some(sheet_id), RenumberMode::Renumber, 1);
        assert_eq!(net_of(&engine, sheet_id, ids[2]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sheet_id, ids[3]).as_deref(), Some("2"));
    }

    /// Terminals joined by a jumper are one net, so automatic numbering gives the wires on both of them the same number.
    /// 渡りでつないだ端子は1つのネットなので、自動採番では両方の端子の配線に同じ線番が入る。
    #[test]
    fn jumpered_terminals_get_one_wire_number() {
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let tb = SymbolInstance {
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_3p".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: [("jumpers".to_string(), "1-2".to_string())].into_iter().collect(),
        };
        let pins = crate::netlist::pin_positions(&tb, &def);
        let wires: Vec<Entity> = ["1", "2"]
            .iter()
            .map(|no| {
                let at = pins
                    .iter()
                    .filter(|(n, _)| n == no)
                    .map(|(_, p)| *p)
                    .min_by(|p, q| p.x.total_cmp(&q.x))
                    .unwrap();
                wire(&[(at.x - 20.0, at.y), (at.x, at.y)], None)
            })
            .collect();
        let (id1, id2) = (wires[0].id(), wires[1].id());
        let mut all = wires;
        all.push(Entity::Symbol(tb));
        let (mut engine, sid, _) = engine_with(all);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, id1).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, id2).as_deref(), Some("1"));
        assert_eq!(crate::xref::extract_netlist_project(engine.project()).nets.len(), 1);
    }

    /// When two separate nets carry the same number (for example after a net was cut in two), append mode keeps it on the upper net and gives the lower one a new number.
    /// 別々の2つのネットに同じ番号がある場合 (ネットを2つに分けた後など)、追い番では上のネットが番号を保ち、下のネットには新しい番号が付く。
    #[test]
    fn append_renumbers_the_second_net_with_a_duplicate_number() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 20.0), (20.0, 20.0)], Some("5")),
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5")),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("5"));
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
    }

    /// The same hand-written name on two separate nets is left as it is.
    /// 別々の2つのネットに付いた同じ手書きの名前は、そのまま残る。
    #[test]
    fn a_hand_written_name_on_two_nets_is_left_alone() {
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("P24")),
            wire(&[(0.0, 20.0), (20.0, 20.0)], Some("P24")),
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("P24"));
        assert_eq!(net_of(&engine, sid, ids[1]).as_deref(), Some("P24"));
    }

    fn fixed(numbers: &[&str]) -> BTreeSet<String> {
        numbers.iter().map(|s| s.to_string()).collect()
    }

    fn numbers_of(engine: &Engine, sid: SheetId, ids: &[EntityId]) -> Vec<Option<String>> {
        ids.iter().map(|id| net_of(engine, sid, *id)).collect()
    }

    /// The renumber preview lists a hand-typed number as changing when it is not on the fixed list.
    /// 固定する線番に入れていない手入力の番号は、振り直しのプレビューに「変わる線番」として出る。
    #[test]
    fn preview_lists_a_number_that_is_not_fixed() {
        let (engine, sid, ids) = three_rows(Some("100"));
        let changes = preview_renumber(engine.project(), Some(sid), RenumberMode::Renumber, 1, &fixed(&[]));
        assert!(changes.contains(&WireNumberChange { sheet_id: sid, wire_id: ids[1], old: Some("100".into()), new: "2".into() }));
        assert_eq!(changes.len(), 3);
    }

    /// A fixed number stays on its wire and is not given to any other net.
    /// 固定した線番はその配線に残り、ほかのネットには使われない。
    #[test]
    fn a_fixed_number_is_kept_and_not_reused() {
        let (engine, sid, ids) = three_rows(Some("100"));
        let changes = preview_renumber(engine.project(), Some(sid), RenumberMode::Renumber, 100, &fixed(&["100"]));
        let new: Vec<(EntityId, &str)> = changes.iter().map(|c| (c.wire_id, c.new.as_str())).collect();
        assert_eq!(new, vec![(ids[0], "101"), (ids[2], "102")]);
    }

    /// Previewing a renumber does not change the drawing.
    /// 振り直しのプレビューをしても、図面は変わらない。
    #[test]
    fn preview_changes_nothing() {
        let (engine, sid, ids) = three_rows(Some("100"));
        preview_renumber(engine.project(), None, RenumberMode::Renumber, 1, &fixed(&[]));
        assert_eq!(numbers_of(&engine, sid, &ids), vec![None, Some("100".into()), None]);
    }

    /// Applying the previewed changes writes exactly the numbers the preview showed.
    /// プレビューの内容を反映すると、プレビューに出たとおりの線番が書き込まれる。
    #[test]
    fn applying_the_preview_writes_the_previewed_numbers() {
        let (mut engine, sid, ids) = three_rows(Some("100"));
        let changes = preview_renumber(engine.project(), None, RenumberMode::Renumber, 100, &fixed(&["100"]));
        for command in changes_to_commands(&changes) {
            engine.execute(command).unwrap();
        }
        assert_eq!(
            numbers_of(&engine, sid, &ids),
            vec![Some("101".into()), Some("100".into()), Some("102".into())]
        );
    }

    /// With no fixed numbers the preview gives the same result as actually renumbering.
    /// 固定する線番が無ければ、プレビューは実際の振り直しと同じ結果になる。
    #[test]
    fn preview_without_fixed_numbers_matches_renumbering() {
        for mode in [RenumberMode::Append, RenumberMode::Renumber] {
            let (engine, sid, ids) = three_rows(Some("2"));
            let changes = preview_renumber(engine.project(), None, mode, 1, &fixed(&[]));
            let mut applied = Engine::new(engine.project().clone());
            for command in changes_to_commands(&changes) {
                applied.execute(command).unwrap();
            }
            let mut renumbered = Engine::new(engine.project().clone());
            renumber(&mut renumbered, None, mode, 1);
            assert_eq!(numbers_of(&applied, sid, &ids), numbers_of(&renumbered, sid, &ids));
        }
    }

    /// Numbering the whole project leaves the wires on a layout-comparison copy sheet untouched.
    /// 図面全体の採番では、配置比較用の複製シートの配線は変わらない。
    #[test]
    fn numbering_the_project_skips_layout_comparison_copies() {
        let (engine, s1, ids) = three_rows(None);
        let mut project = engine.project().clone();
        let mut copy = Sheet::new("案1", PaperSize::A3, Orientation::Landscape);
        copy.variant_of = Some(s1);
        let extra = wire(&[(0.0, 10.0), (20.0, 10.0)], None);
        let (copy_id, extra_id) = (copy.id, extra.id());
        copy.entities.insert(extra_id, extra);
        project.sheets.push(copy);
        let mut engine = Engine::new(project);
        renumber(&mut engine, None, RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, s1, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, copy_id, extra_id), None);
    }

    /// In append mode, a net numbered 5 gets a new number when another net on the sheet is labelled 5.
    /// 追い番では、ラベル名が5のネットが別にあるとき、線番5のネットに新しい番号が付く。
    #[test]
    fn append_renumbers_a_net_whose_number_is_the_label_of_another_net() {
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 20.0),
            name: "5".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let (mut engine, sid, ids) = engine_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], Some("5")),
            wire(&[(0.0, 20.0), (20.0, 20.0)], None),
            label,
        ]);
        renumber(&mut engine, Some(sid), RenumberMode::Append, 1);
        assert_eq!(net_of(&engine, sid, ids[0]).as_deref(), Some("1"));
        assert_eq!(net_of(&engine, sid, ids[1]), None);
    }
}
