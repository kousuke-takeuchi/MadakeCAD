//! ネットリスト抽出: 配置済みシンボルのピン座標解決と、配線・ジャンクション・
//! ネットラベルからの接続グラフ導出。
//!
//! 接続を決めるのはこのモジュールだけ (接続モデルの段階1)。
//!
//! - シート1枚ぶんは [`sheet_netlist`] が作る: 配線、接続点、ラベル、端子の貫通、渡り、区間ケーブルの芯。
//!   線を描いた上に定義する方のケーブルは、配線そのものが接続なので、配線として入る。
//! - プロジェクト全体は [`extract_netlist_project`] が、シートごとのネットを同じ名前のラベルで結ぶ。
//!   シートごとのネットリスト ([`extract_netlist`] など) は、その中の1シートぶんの見え方と同じ。
//! - 「この導体がこの端子に着いている」の判定は、配線は [`on_wire`]、点どうし (ピン・ラベル) は
//!   [`same_point`] の2つだけ。区間ケーブルの芯は割り当て ([`CoreEnd`]) で決まる。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::geometry::Point;
pub use crate::geometry::{rotate_arc_angles, rotate_local, transform_local};
use crate::model::{Cable, CableCore, CoreEnd, Entity, EntityId, Project, Sheet, SymbolInstance};
use crate::symbol::SymbolDef;
use crate::xref::{NetMember, NetSite, ProjectNet, ProjectNetlist};

/// 接続判定の座標一致許容誤差 (mm)。
pub const CONNECT_EPS: f64 = 0.01;

/// シンボルインスタンスの各ピンの (ピン番号, 用紙上絶対座標) を返す。
pub fn pin_positions(inst: &SymbolInstance, def: &SymbolDef) -> Vec<(String, Point)> {
    def.pins
        .iter()
        .map(|pin| (crate::symbol::through_pin_key(inst, def, &pin.number), transform_local(pin.at, inst)))
        .collect()
}

/// ネットに属するシンボルピン。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NetPin {
    /// 参照記号 (例: "K1")。
    pub reference: String,
    /// シンボルインスタンスのentity id。
    pub entity_id: EntityId,
    /// ピン番号。
    pub pin: String,
    /// このネットで運ぶポートの接点 (ポートのピン・かみ合わせの片側だけ。例 "VBUS")。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
    /// 実際の端子番号 (`pin`と違うときだけ。[`crate::device_function::annotate_nets`]が添える)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal: Option<String>,
}

/// 電気的に接続された1ネット。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Net {
    /// 表示名。優先順は ネットラベル > 線番 > 自動名 (N001…)。ポートの接点のネットは「<名前>.<接点>」。
    pub name: String,
    pub pins: Vec<NetPin>,
    pub wire_ids: Vec<EntityId>,
    /// ネットラベル由来の名前 (手動指定)。接点のネットでは「<ラベル>.<接点>」。
    #[serde(default)]
    pub label: Option<String>,
    /// 線番 (`Wire::net`)。ネット内の全Wireで同値になる。
    #[serde(default)]
    pub wire_no: Option<String>,
    /// 同じネットに書かれた、`wire_no` 以外の線番 (食い違いがあるときだけ)。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_wire_nos: Vec<String>,
    /// このネットを通る区間ケーブルの芯 (v17)。ケーブルid・参照記号・芯の呼びの順に並ぶ。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cable_cores: Vec<NetCableCore>,
    /// ポートから分けたネットなら、その接点 (v18。例 "VBUS")。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
    /// ポートから分けたネットが、シートを跨いで呼ばれる名前 (ポートのラベルは「L.接点」、導体1本の部分の
    /// ラベルはそのまま)。ポートから分けたネットでなければ空。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contact_labels: Vec<String>,
}

impl std::fmt::Display for NetPin {
    /// `REF:PIN`、接点を運ぶなら `REF:PIN/接点` (例 `39:U3/VBUS`)。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.reference, self.pin)?;
        match &self.contact {
            Some(c) => write!(f, "/{c}"),
            None => Ok(()),
        }
    }
}

/// ネットを通る区間ケーブルの芯1本。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NetCableCore {
    pub cable_id: EntityId,
    /// ケーブルの参照記号 (例 "W45")。
    pub reference: String,
    /// 芯の呼び (例 "D-")。
    pub core: String,
}

/// ポート (接点を持つピン) のまわりで ERC が知らせること ([`crate::port::check_ports`])。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PortReport {
    /// ポートのかたまりに載っているネットラベルの名前。
    pub port_labels: BTreeSet<String>,
    /// ポートのかたまりの中で、どの接点とも名前が合わない普通のピン。
    pub plain_pins: Vec<PlainOnPort>,
    /// ポートのピンが2本以上あるかたまりで、1本にしか無い接点。
    pub lonely_contacts: Vec<LonelyContact>,
    /// 接点を決められない区間ケーブルの芯の端。
    pub stray_cores: Vec<StrayCore>,
}

/// ポートのネットにいる、接点の分からない普通のピン。
#[derive(Debug, Clone, PartialEq)]
pub struct PlainOnPort {
    pub entity_id: EntityId,
    /// "J45:1"
    pub pin: String,
    /// 同じかたまりのポートのピン ("39:U3")。
    pub ports: Vec<String>,
    /// そのかたまりの接点の並び。
    pub contacts: Vec<String>,
}

/// 1本のポートのピンにしか無い接点。
#[derive(Debug, Clone, PartialEq)]
pub struct LonelyContact {
    pub contact: String,
    /// "39:U3"
    pub port: String,
    pub entity_ids: Vec<EntityId>,
}

/// 接点を決められない区間ケーブルの芯。
#[derive(Debug, Clone, PartialEq)]
pub struct StrayCore {
    pub cable_id: EntityId,
    pub reference: String,
    pub core: String,
    pub why: String,
}

/// 端子台の渡り1本 (同じ端子台の2つの端子を短絡する)。
#[derive(Debug, Clone, PartialEq)]
pub struct JumperLink {
    pub entity_id: EntityId,
    /// 端子台の参照記号。
    pub reference: String,
    /// 渡りの片側の端子 (シンボル定義のピン番号。振り直した端子番号ではない)。
    pub pin_a: String,
    /// 渡りのもう片側の端子 (同上)。
    pub pin_b: String,
}

/// シート上の端子台の渡り (`attrs["jumpers"]`) の一覧。読めない指定は含まない
/// (診断は端子台チャート [`crate::terminal_chart::terminal_chart`] が出す)。
pub fn terminal_jumper_links(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<JumperLink> {
    use crate::terminal_chart::{
        is_terminal_block, parse_jumpers, terminal_numbers_of, terminal_numbers_of_instance, TerminalLabels,
    };
    let defs = crate::symbol::DefIndex::new(symbols);
    let mut out = Vec::new();
    for entity in sheet.entities.values() {
        let Entity::Symbol(s) = entity else { continue };
        if !is_terminal_block(&s.symbol_id) {
            continue;
        }
        let Some(spec) = s.attrs.get("jumpers") else { continue };
        let Some(def) = defs.get(s) else { continue };
        let jumpers = parse_jumpers(spec, &terminal_numbers_of_instance(&def, &s.attrs), &terminal_numbers_of(&def));
        let labels = TerminalLabels::of(&def, &s.attrs);
        out.extend(jumpers.pairs.iter().map(|(a, b)| JumperLink {
            entity_id: s.id,
            reference: s.reference.clone(),
            pin_a: labels.raw_of(a),
            pin_b: labels.raw_of(b),
        }));
    }
    out
}

/// ネット1本をシートを跨いで結ぶための名前。
#[derive(Debug, Clone, Default)]
pub(crate) struct NetNames {
    /// ネットが持つ全ラベル名 (配線の上、ピンの上、ネット名を持つシンボル。ポートの接点では「L.接点」) と、
    /// ほかのシンボルへ渡るジャンパの名前 ([`is_tie`]。ネットの名前にはしない)。
    pub names: BTreeSet<String>,
    /// その名前を作っているラベル・シンボルの entity id。
    pub label_ids: BTreeSet<EntityId>,
    /// ラベルがなければ離れている端子のまとまりの数 (渡りでつながった端子は1つ)。
    places: usize,
    /// `places` のうち、ネット名の印 (電源・接地の印) のものの数。
    marks: usize,
}

/// シート1枚ぶんのネットと、他のシートと結ぶための名前。
#[derive(Debug, Clone, Default)]
pub(crate) struct SheetNetlist {
    /// [`extract_netlist`] (または [`extract_wire_nets`]) と同じ並びのネット。
    pub nets: Vec<Net>,
    /// `nets` と同じ並びの名前。
    pub names: Vec<NetNames>,
    /// ラベルを置いただけの端子で、このシートにはつなぐ相手がないもの。シートのネットには出ないが、
    /// 別のシートに同じ名前の相手があれば、プロジェクト全体ではそのネットの一員になる。
    pub loose: Vec<(Net, NetNames)>,
}

impl SheetNetlist {
    /// 名前を持つまとまりすべて: シートのネットと、ラベルを置いただけの端子。
    pub fn named(&self) -> impl Iterator<Item = (&Net, &NetNames)> {
        self.nets.iter().zip(&self.names).chain(self.loose.iter().map(|(net, names)| (net, names)))
    }
}

/// ジャンパの名前の先頭 (ラベル名に使えない制御文字)。
const TIE_PREFIX: char = '\u{1}';

/// ほかのシートの部品へ行くケーブルの芯の名前の先頭。区切りは`TIE_PREFIX`。
const CROSS_PREFIX: &str = "\u{1}x\u{1}";

/// 区間ケーブルの芯が、ほかのシートの部品のピンへ行くネットを、そのピンのネットと結べるようにする。
/// 芯の側の名前はネットリストを作るときに付いている ([`CROSS_PREFIX`])。ここでは、ピンの側のネットへ同じ名前を
/// 付け、ネットの無いピンは名前だけの端子として足す。
pub(crate) fn link_sheets(sheets: &mut [(&Sheet, &[SymbolDef], &mut SheetNetlist)]) {
    let wanted: BTreeSet<String> = sheets
        .iter()
        .flat_map(|s| s.2.names.iter().flat_map(|n| n.names.iter()))
        .filter(|n| n.starts_with(CROSS_PREFIX))
        .cloned()
        .collect();
    for name in wanted {
        let mut fields = name[CROSS_PREFIX.len()..].split(TIE_PREFIX);
        let (Some(part), Some(pin), Some(contact), Some(core)) = (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Ok(part) = part.parse::<EntityId>() else { continue };
        for (sheet, symbols, list) in sheets.iter_mut() {
            let Some(Entity::Symbol(s)) = sheet.entities.get(&part) else { continue };
            let Some(def) = crate::symbol::DefIndex::new(symbols).get(s) else { continue };
            let Some(found) = def.pins.iter().find(|p| p.number == pin) else { continue };
            let contact = match contact {
                "" if found.contacts.iter().any(|c| c == core) => Some(core.to_string()),
                "" => None,
                c => Some(c.to_string()),
            };
            let holds = |net: &Net| net.pins.iter().any(|p| p.entity_id == part && p.pin == pin && p.contact == contact);
            if let Some(i) = list.nets.iter().position(holds) {
                list.names[i].names.insert(name.clone());
            } else if let Some(i) = list.loose.iter().position(|l| holds(&l.0)) {
                list.loose[i].1.names.insert(name.clone());
            } else {
                let net = Net {
                    name: String::new(),
                    pins: vec![NetPin {
                        reference: s.reference.clone(),
                        entity_id: part,
                        pin: pin.to_string(),
                        contact,
                        terminal: None,
                    }],
                    wire_ids: Vec::new(),
                    label: None,
                    wire_no: None,
                    other_wire_nos: Vec::new(),
                    cable_cores: Vec::new(),
                    contact: None,
                    contact_labels: Vec::new(),
                };
                let names = NetNames { names: [name.clone()].into(), label_ids: BTreeSet::new(), places: 1, marks: 0 };
                list.loose.push((net, names));
            }
            break;
        }
    }
}

/// [`NetNames::names`]の名前がジャンパのものか。
pub(crate) fn is_tie(name: &str) -> bool {
    name.starts_with(TIE_PREFIX)
}

/// ラベルだけで集まった端子がネットになるか: ラベルが離れた2か所以上をつなぎ、機器の端子を含む。
/// 渡りでつながった端子は1か所と数える (相手のないラベルが、渡りがあるだけで接続済みに見えないように)。
/// 機器のない電源の印どうしは、つなぐものがない。
fn labels_make_a_net(places: usize, marks: usize) -> bool {
    places >= 2 && places > marks
}

/// シート1枚のネットを、名前と一緒に作る。`split`ならポートを接点ごとに分ける。
pub(crate) fn sheet_netlist(sheet: &Sheet, symbols: &[SymbolDef], split: bool) -> SheetNetlist {
    build(sheet, symbols, split, true).0
}

/// [`sheet_netlist`] (ポートを分けない) の、端子台の渡りを越えない版。
pub(crate) fn sheet_netlist_without_jumpers(sheet: &Sheet, symbols: &[SymbolDef]) -> SheetNetlist {
    build(sheet, symbols, false, false).0
}

/// 名前を1つでも共有するネット同士をまとめ、ネットごとに代表の番号を返す
/// (`names[i]` はi番目のネットに付いている全名前)。
pub(crate) fn merge_by_name(names: &[&BTreeSet<String>]) -> Vec<usize> {
    let mut ds = DisjointSet::new(names.len());
    let mut first_by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, own) in names.iter().enumerate() {
        for name in own.iter() {
            // 同じ名前を持つ最初のネットへ寄せる
            let j = *first_by_name.entry(name.as_str()).or_insert(i);
            ds.union(i, j);
        }
    }
    (0..names.len()).map(|i| ds.find(i)).collect()
}

/// まとめたネットの一員: (シートの番号, ネット, 名前)。
pub(crate) type Joined<'a> = (usize, &'a Net, &'a NetNames);

/// シートごとのネットを名前でまとめる。並びは最初に現れた順で、1つのまとまりの中は、シートのネット
/// (シート順) の後にラベルだけの端子。ラベルだけの端子しかないまとまりは、つなぐ相手があるときだけ出す
/// ([`labels_make_a_net`])。
pub(crate) fn join_sheets<'a>(sheets: &[&'a SheetNetlist]) -> Vec<Vec<Joined<'a>>> {
    let mut members: Vec<Joined<'a>> = Vec::new();
    for (i, s) in sheets.iter().enumerate() {
        members.extend(s.nets.iter().zip(&s.names).map(|(net, names)| (i, net, names)));
    }
    let real = members.len();
    for (i, s) in sheets.iter().enumerate() {
        members.extend(s.loose.iter().map(|(net, names)| (i, net, names)));
    }
    let names: Vec<&BTreeSet<String>> = members.iter().map(|m| &m.2.names).collect();
    let mut order: Vec<usize> = Vec::new();
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, root) in merge_by_name(&names).into_iter().enumerate() {
        let group = groups.entry(root).or_default();
        if group.is_empty() {
            order.push(root);
        }
        group.push(i);
    }
    order
        .into_iter()
        .filter_map(|root| {
            let group: Vec<Joined<'a>> = groups[&root].iter().map(|&i| members[i]).collect();
            let places = group.iter().map(|m| m.2.places).sum();
            let marks = group.iter().map(|m| m.2.marks).sum();
            let labelled = group.iter().any(|m| m.2.names.iter().any(|n| !is_tie(n)));
            (groups[&root][0] < real || (labelled && labels_make_a_net(places, marks))).then_some(group)
        })
        .collect()
}

/// プロジェクト全体を1枚の図面として見たネットリスト ([`join_sheets`] のまとまりごとに1ネット)。
/// ラベルを持つネットの名前は、名前順で最初のもの。
pub(crate) fn flat_nets(sheets: &[&SheetNetlist]) -> Vec<Net> {
    let mut out: Vec<Net> = join_sheets(sheets)
        .into_iter()
        .map(|group| {
            let mut net = group[0].1.clone();
            for (_, other, _) in &group[1..] {
                net.wire_ids.extend(&other.wire_ids);
                net.pins.extend(other.pins.iter().cloned());
                net.cable_cores.extend(other.cable_cores.iter().cloned());
                net.contact = net.contact.or_else(|| other.contact.clone());
            }
            net.wire_ids.sort();
            net.wire_ids.dedup();
            if let Some(name) = group.iter().flat_map(|m| m.2.names.iter()).filter(|n| !is_tie(n)).min() {
                net.name = name.clone();
                net.label = Some(name.clone());
            }
            net
        })
        .collect();
    // 1枚の図面のネットリストと同じ並び (配線の id の順、配線のないネットは後ろ)。同じ配線を持つポートのネットは元の順のまま
    out.sort_by_key(|n| (n.wire_ids.is_empty(), n.wire_ids.first().copied()));
    out
}

/// プロジェクト全体のネットリスト。シートごとのネット ([`extract_netlist`]) を取り、**同じ名前の
/// ネットラベル** (ピンの上に置いただけのもの、ネット名を持つシンボルを含む) を持つネット同士を
/// シートを跨いで1つにまとめる。渡りと両方の種類のケーブルの芯はシートのネットに入っている。
/// 配置比較用の複製シートは含まない。
pub fn extract_netlist_project(project: &Project) -> ProjectNetlist {
    crate::derived::project_netlist(project, || extract_netlist_project_with(project, crate::symbol::sheet_symbol_defs))
}

/// [`extract_netlist_project`] の本体。シートごとのシンボル定義を `defs_for` で引く (テストで定義を足すため)。
pub(crate) fn extract_netlist_project_with(
    project: &Project,
    defs_for: impl Fn(&Sheet) -> Vec<SymbolDef>,
) -> ProjectNetlist {
    let drawn: Vec<(usize, &Sheet, Vec<SymbolDef>)> =
        project.real_sheets_numbered().map(|(sheet_no, sheet)| (sheet_no, sheet, defs_for(sheet))).collect();
    let ids: Vec<_> = drawn.iter().map(|(sheet_no, sheet, _)| (sheet.id, *sheet_no)).collect();
    let mut sheets: Vec<SheetNetlist> = drawn.iter().map(|(_, sheet, defs)| sheet_netlist(sheet, defs, true)).collect();
    link_sheets(&mut drawn.iter().zip(&mut sheets).map(|((_, s, d), l)| (*s, d.as_slice(), l)).collect::<Vec<_>>());
    let sites_by_name = crate::xref::label_sites(project);
    let placed = crate::xref::label_points(project);
    let nets = join_sheets(&sheets.iter().collect::<Vec<_>>())
        .into_iter()
        .map(|group| {
            let label_names: BTreeSet<String> =
                group.iter().flat_map(|m| m.2.names.iter().filter(|n| !is_tie(n)).cloned()).collect();
            let mut sites: Vec<NetSite> =
                label_names.iter().filter_map(|n| sites_by_name.get(n)).flatten().cloned().collect();
            sites.sort_by(|a, b| {
                crate::xref::site_order((a.sheet_no, &a.zone, a.label_id), (b.sheet_no, &b.zone, b.label_id), &placed)
            });
            let name = label_names
                .first()
                .cloned()
                .or_else(|| group.iter().find_map(|m| m.1.wire_no.clone()))
                .unwrap_or_else(|| group[0].1.name.clone());
            let members = group
                .iter()
                .map(|&(i, net, names)| NetMember {
                    sheet_id: ids[i].0,
                    sheet_no: ids[i].1,
                    net: net.clone(),
                    label_ids: names.label_ids.iter().copied().collect(),
                })
                .collect();
            ProjectNet { name, label_names: label_names.into_iter().collect(), sites, members }
        })
        .collect();
    ProjectNetlist { nets }
}

/// 2本の配線の端点どうしが一致するか (接続点がなくてもつながる)。
pub(crate) fn ends_touch(a: &crate::model::Wire, b: &crate::model::Wire) -> bool {
    let ends = |w: &crate::model::Wire| [w.points.first().copied(), w.points.last().copied()];
    ends(a).into_iter().flatten().any(|p| ends(b).into_iter().flatten().any(|q| same_point(&p, &q)))
}

/// 配置済みピン1本 (ネットリストのノード)。
struct PinNode {
    entity_id: EntityId,
    reference: String,
    no: String,
    /// ピン名 (前後の空白を落としたもの)。ポートの接点と名前で合わせる。
    name: String,
    /// ポートの接点。空 = 普通のピン。
    contacts: Vec<String>,
    /// かみ合わせの片側のピン (ポートの接点を全部素通しにする)。
    pass: bool,
    pos: Point,
}

impl PinNode {
    fn label(&self) -> String {
        format!("{}:{}", self.reference, self.no)
    }
}

/// かたまり (芯を入れずに作った接続のまとまり) ごとの枠の割り振り。導体1本のかたまりは枠1つ、
/// ポートのかたまりは接点ごとに1つと残りの枠1つ (最後)。
struct Slots {
    first: BTreeMap<usize, usize>,
    contacts: BTreeMap<usize, Vec<String>>,
    count: usize,
}

impl Slots {
    fn new(roots: &[usize], contacts: BTreeMap<usize, Vec<String>>) -> Self {
        let mut first = BTreeMap::new();
        let mut count = 0;
        for &r in roots {
            if let std::collections::btree_map::Entry::Vacant(v) = first.entry(r) {
                v.insert(count);
                count += contacts.get(&r).map_or(1, |l| l.len() + 1);
            }
        }
        Self { first, contacts, count }
    }

    fn is_port(&self, root: usize) -> bool {
        self.contacts.contains_key(&root)
    }

    /// 導体1本のかたまりならその枠、ポートのかたまりなら残りの枠。
    fn single_or_residual(&self, root: usize) -> usize {
        self.first[&root] + self.contacts.get(&root).map_or(0, Vec::len)
    }

    fn contact(&self, root: usize, name: &str) -> Option<usize> {
        let i = self.contacts.get(&root)?.iter().position(|c| c == name)?;
        Some(self.first[&root] + i)
    }

    /// 配線・ラベルが入る枠 (導体1本ならその枠、ポートなら接点の枠全部と残りの枠)。
    fn every(&self, root: usize) -> std::ops::RangeInclusive<usize> {
        self.first[&root]..=self.single_or_residual(root)
    }
}

/// 線番の優先順: 手動の名前 (数字以外) を自動採番より先に、同じ種類どうしは数の大きさを
/// 考えた順 (「9」は「10」の前)、それも同じなら文字列の順。
pub(crate) fn wire_no_order(a: &str, b: &str) -> std::cmp::Ordering {
    let generated = crate::wire_no::is_generated_number;
    generated(a)
        .cmp(&generated(b))
        .then_with(|| crate::natural::natural_cmp(a, b))
        .then_with(|| a.cmp(b))
}

/// 線番の候補: (表の優先順, 文字)。表を指さない線番は、表にある番号の後。
type Candidate = ((u8, u64), String);

fn candidate(w: &crate::model::Wire, no: &str) -> Candidate {
    (w.number.and_then(|r| r.rank).unwrap_or((u8::MAX, u64::MAX)), no.to_string())
}

fn candidate_order(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    a.0.cmp(&b.0).then_with(|| wire_no_order(&a.1, &b.1))
}

/// ネットに使う線番 ([`candidate_order`] で最初のもの: 状態、発行順の順。表の無い図面は [`wire_no_order`])。
fn pick_wire_no(nos: &[Candidate]) -> Option<String> {
    nos.iter().min_by(|a, b| candidate_order(a, b)).map(|c| c.1.clone())
}

/// 1つのネットに2種類以上の線番が書かれている箇所。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberConflict {
    pub net_name: String,
    /// ネットの線番として使われるもの。
    pub chosen: String,
    /// 書かれている線番 (重複なし、優先順)。
    pub numbers: Vec<String>,
    /// ネットの配線すべて。
    pub wire_ids: Vec<EntityId>,
}

/// 線番が食い違っているネットの一覧 (配線ごとのネット [`extract_wire_nets`] で調べる)。
pub fn wire_number_conflicts(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<WireNumberConflict> {
    extract_wire_nets(sheet, symbols)
        .into_iter()
        .filter_map(|net| {
            let mut numbers: Vec<Candidate> = net
                .wire_ids
                .iter()
                .filter_map(|id| match sheet.entities.get(id) {
                    Some(Entity::Wire(w)) => {
                        w.net.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|no| candidate(w, no))
                    }
                    _ => None,
                })
                .collect();
            numbers.sort_by(candidate_order);
            let mut seen = BTreeSet::new();
            let numbers: Vec<String> = numbers.into_iter().map(|c| c.1).filter(|n| seen.insert(n.clone())).collect();
            (numbers.len() > 1).then(|| WireNumberConflict {
                net_name: net.name,
                chosen: numbers[0].clone(),
                numbers,
                wire_ids: net.wire_ids,
            })
        })
        .collect()
}

fn stray(report: &mut PortReport, c: &Cable, core: &CableCore, why: String) {
    report.stray_cores.push(StrayCore { cable_id: c.id, reference: c.reference.clone(), core: core.core.clone(), why });
}

struct DisjointSet {
    parent: Vec<usize>,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }
    fn find(&mut self, i: usize) -> usize {
        if self.parent[i] != i {
            let r = self.find(self.parent[i]);
            self.parent[i] = r;
        }
        self.parent[i]
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent[ra] = rb;
        }
    }
}

/// 2点が同じ位置か ([`CONNECT_EPS`] 未満)。ピン・ラベル・接続点どうしが着いているかの判定はこれ1つ。
pub fn same_point(a: &Point, b: &Point) -> bool {
    a.distance_to(b) < CONNECT_EPS
}

/// 点pから線分ab までの距離。
#[doc(hidden)]
pub fn segment_distance(p: &Point, a: &Point, b: &Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-12 {
        return p.distance_to(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    p.distance_to(&Point::new(a.x + t * dx, a.y + t * dy))
}

/// 点がWireのいずれかの線分上(許容誤差内)にあるか。
pub fn on_wire(w: &crate::model::Wire, p: &Point) -> bool {
    w.points
        .windows(2)
        .any(|seg| segment_distance(p, &seg[0], &seg[1]) < CONNECT_EPS)
}

/// ネットラベルが図面に**載っている**か = ラベルの位置が配線の線分上 (頂点を含む) か、
/// シンボルのピンにあるか。
///
/// ネットリスト ([`extract_netlist`]) がラベルをネットへ繋ぐ判定と、ERCの浮きラベル判定
/// ([`crate::verify`] の `erc.dangling_label`) は**この関数を共有する**。
/// 判定が2か所に分かれていると「ERCは黙っているのに繋がっていない」ラベルが生まれるため。
pub fn label_is_attached(sheet: &Sheet, symbols: &[SymbolDef], at: &Point) -> bool {
    let defs = crate::symbol::DefIndex::new(symbols);
    sheet.entities.values().any(|entity| match entity {
        Entity::Wire(w) => on_wire(w, at),
        Entity::Symbol(s) => defs
            .get(s)
            .is_some_and(|def| pin_positions(s, &def).iter().any(|(_, pos)| same_point(pos, at))),
        _ => false,
    })
}

/// 点`at`に**電気的な接続物が載っているか** (座標一致の判定)。
///
/// [`extract_netlist`]がネットを繋ぐのと同じ4通りを見る: 配線の線分上 ([`on_wire`]。
/// 端点だけでなく途中も含む)・ジャンクション・ネットラベル・**他のシンボルのピン**。
/// `exclude`に渡したエンティティ (通常は判定対象の端子台そのもの) は無視するので、
/// 「自分のピンがそこにある」ことは接続とは数えない。
///
/// 端子台チャートの`spare`は配線 (`Entity::Wire`) だけを数えるので、ネットラベルや
/// ジャンクションだけが載っている端子を「予備」と見てしまう。段数を減らす
/// ([`crate::command::Engine`]の`SetTerminalLevels`) ときの拒否判定は、
/// **図面から消えるピンに何か繋がっていないか**をこの関数で見る。
pub fn point_is_attached(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    at: &Point,
    exclude: Option<EntityId>,
) -> bool {
    let defs = crate::symbol::DefIndex::new(symbols);
    sheet.entities.values().any(|entity| {
        if Some(entity.id()) == exclude {
            return false;
        }
        match entity {
            Entity::Wire(w) => on_wire(w, at),
            Entity::Junction(j) => same_point(&j.at, at),
            Entity::NetLabel(l) => same_point(&l.at, at),
            Entity::Symbol(s) => defs
                .get(s)
                .is_some_and(|def| pin_positions(s, &def).iter().any(|(_, pos)| same_point(pos, at))),
            _ => false,
        }
    })
}

/// シートからネットリストを導出する (ポートは接点ごとに分ける)。
///
/// 接続ルール:
/// - Wire同士は「端点同士の一致」または「一致点上のJunction経由」でのみ接続(交差だけでは非接続)
/// - シンボルピン・NetLabelはWireの任意の頂点との一致で接続
/// - 同じ位置 ([`CONNECT_EPS`]) に重ねたシンボルピンどうしは、配線が無くても接続 (そのネットの `wire_ids` は空)
/// - 端子台の渡り ([`terminal_jumper_links`]) は2つの端子をつなぐ
/// - 同名NetLabelのネットは統合され、ネット名はラベル名(辞書順最小)になる
/// - 区間ケーブル ([`crate::model::Cable::run`]) の芯は、芯の行き先 ([`CoreEnd`]) が指すピン・配線と
///   だけ繋がる。区間の線は位置では何にも繋がらない (ピン列の上を通っても短絡しない)
/// - 配線か区間ケーブルの芯を1つ以上含むまとまり、重ねたピンのまとまり、同じ名前のラベルで
///   2か所以上の端子が集まったまとまりをネットにする。並びは配線のあるネット、芯だけのネット、どちらもないネットの順
/// - 無名ネットは決定的な順序で "N001" から連番
/// - **ポート** (接点を持つピン、[`crate::symbol::PinDef::contacts`]) を含むまとまりは接点ごとのネット
///   「<名前>.<接点>」に分かれる。配線・ラベル・かみ合わせの片側は全部の接点を運び、普通のピンは
///   ピン名と同じ接点に入る (仕様 2026-10-25-port-contacts-design §2)。ポートが無ければ
///   [`extract_wire_nets`] と全く同じ
pub fn extract_netlist(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<Net> {
    build(sheet, symbols, true, true).0.nets
}

/// [`extract_netlist`] から端子台の渡りを除いたもの。渡りは意図した共通接続なので、
/// ケーブルの芯の短絡の検査 ([`crate::cable::check_cables`]) は渡りでつながっただけの芯を数えない。
#[doc(hidden)]
pub fn extract_netlist_without_jumpers(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<Net> {
    build(sheet, symbols, true, false).0.nets
}

/// 描いた配線のまとまりごとに1ネットのネットリスト (ポートを分けない、v17までの [`extract_netlist`])。
/// 線番の採番・線番の描画・電線リストのように、配線1本を1件として扱う所が使う。
pub fn extract_wire_nets(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<Net> {
    build(sheet, symbols, false, true).0.nets
}

/// [`extract_wire_nets`] から端子台の渡りを除いたもの。追い番 ([`crate::wire_no`]) が、渡りを
/// 越えずに直接つながった配線を調べるのに使う。
pub(crate) fn extract_wire_nets_without_jumpers(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<Net> {
    build(sheet, symbols, false, false).0.nets
}

/// ポートのまわりの ERC の材料 ([`crate::port::check_ports`])。
pub(crate) fn port_report(sheet: &Sheet, symbols: &[SymbolDef]) -> PortReport {
    build(sheet, symbols, true, true).1
}

/// ネットリストの本体。`split`ならポートを接点ごとに分け、`jumpers`なら端子台の渡りで端子をつなぐ。
fn build(sheet: &Sheet, symbols: &[SymbolDef], split: bool, jumpers: bool) -> (SheetNetlist, PortReport) {
    let defs = crate::symbol::DefIndex::new(symbols);

    // ノード列挙 (BTreeMap順なので決定的)
    // ネットラベルは (位置, 前後の空白を落とした名前)。名前が空のものは無いものとして扱う
    let mut implicit: Vec<(Point, String, EntityId)> = Vec::new();
    let mut wires = Vec::new();
    let mut junctions = Vec::new();
    let mut labels: Vec<(Point, &str)> = Vec::new();
    // labels と同じ並びの、ラベル (または印のシンボル) の entity id
    let mut label_ids: Vec<EntityId> = Vec::new();
    let mut cables = Vec::new();
    let mut pins: Vec<PinNode> = Vec::new();
    // ネット名の印 (電源・接地の印) の entity id
    let mut marks: BTreeSet<EntityId> = BTreeSet::new();
    for entity in sheet.entities.values() {
        match entity {
            Entity::Wire(w) => wires.push(w),
            Entity::Junction(j) => junctions.push(j),
            Entity::NetLabel(l) => {
                let name = l.name.trim();
                if !name.is_empty() {
                    labels.push((l.at, name));
                    label_ids.push(l.id);
                }
            }
            Entity::Cable(c) if c.is_run() => cables.push(c),
            Entity::Symbol(s) => {
                if let Some(def) = defs.get(s) {
                    if def.is_net_mark() {
                        marks.insert(s.id);
                    }
                    let pass = crate::mate::is_mate_half(&s.symbol_id);
                    for pin in &def.pins {
                        pins.push(PinNode {
                            entity_id: s.id,
                            reference: s.reference.clone(),
                            no: pin.number.clone(),
                            name: pin.name.trim().to_string(),
                            contacts: pin.contacts.clone(),
                            pass,
                            pos: transform_local(pin.at, s),
                        });
                    }
                }
            }
            // 注記・図形・ハーネス境界・盤レイアウトの要素は電気的な接続を持たない
            Entity::Text(_)
            | Entity::Shape(_)
            | Entity::Harness(_)
            | Entity::PanelOutline(_)
            | Entity::DinRail(_)
            | Entity::Duct(_)
            | Entity::Footprint(_)
            | Entity::PanelLegend(_)
            | Entity::WireLegend(_)
            | Entity::Cable(_)
            | Entity::Nameplate(_)
            | Entity::Dimension(_) => {}
        }
    }

    // ネット名を持つシンボル (接地の印など) のピンは、その名前のネットラベルと同じ働きをする
    for entity in sheet.entities.values() {
        if let Entity::Symbol(s) = entity {
            if let Some(def) = defs.get(s) {
                if let Some(name) = def.net_name() {
                    for pin in &def.pins {
                        implicit.push((transform_local(pin.at, s), name.trim().to_string(), s.id));
                    }
                }
            }
        }
    }
    for (at, name, id) in implicit.iter().filter(|(_, n, _)| !n.is_empty()) {
        labels.push((*at, name.as_str()));
        label_ids.push(*id);
    }

    // ノード番号: [wires][pins][junctions][labels]。芯はかたまりを作った後で枠どうしを結ぶ
    let wi = 0;
    let pi = wi + wires.len();
    let ji = pi + pins.len();
    let li = ji + junctions.len();
    let ci = li + labels.len();
    let cores: Vec<(&Cable, &CableCore)> = cables
        .iter()
        .flat_map(|c| c.cores.iter().map(move |k| (*c, k)))
        .collect();
    let mut ds = DisjointSet::new(ci);

    // Wire端点同士
    for (a, wa) in wires.iter().enumerate() {
        for (b, wb) in wires.iter().enumerate().skip(a + 1) {
            if ends_touch(wa, wb) {
                ds.union(wi + a, wi + b);
            }
        }
    }
    // Junction ⇔ Wire上の任意点(線分途中も可)
    for (j, junc) in junctions.iter().enumerate() {
        for (a, w) in wires.iter().enumerate() {
            if on_wire(w, &junc.at) {
                ds.union(ji + j, wi + a);
            }
        }
    }
    // ピン ⇔ Wire上の任意点
    for (p, node) in pins.iter().enumerate() {
        for (a, w) in wires.iter().enumerate() {
            if on_wire(w, &node.pos) {
                ds.union(pi + p, wi + a);
            }
        }
    }
    // 同一シンボル内の同一ピン番号の接続点は内部短絡(端子台の左右貫通)。
    // 同じ位置に重ねた別々のピンは、配線が無くてもつながる (接続点どうしの一致)
    let mut touching: BTreeSet<usize> = BTreeSet::new();
    for (p, a) in pins.iter().enumerate() {
        for (p2, b) in pins.iter().enumerate().skip(p + 1) {
            let same_terminal = a.entity_id == b.entity_id && a.no == b.no;
            let coincide = same_point(&a.pos, &b.pos);
            if same_terminal || coincide {
                ds.union(pi + p, pi + p2);
            }
            if coincide && !same_terminal {
                touching.extend([p, p2]);
            }
        }
    }
    // 端子台の渡りは2つの端子を短絡する
    let links = if jumpers { terminal_jumper_links(sheet, symbols) } else { Vec::new() };
    for link in links {
        let find = |no: &str| pins.iter().position(|n| n.entity_id == link.entity_id && n.no == no);
        if let (Some(a), Some(b)) = (find(&link.pin_a), find(&link.pin_b)) {
            ds.union(pi + a, pi + b);
        }
    }
    // ラベルでつなぐ前の、ピンごとのまとまり
    // ほかのシンボルへ渡るジャンパ ([`crate::strip`]) は、同じ名前を持つ端子どうしをつなぐ。
    // ほかのシートの端子は、この名前でまとめる ([`join_sheets`])
    let mut ties: Vec<(usize, String)> = Vec::new();
    if jumpers {
        for entity in sheet.entities.values() {
            let Entity::Symbol(s) = entity else { continue };
            for (no, tie) in crate::strip::ties_of(s) {
                if let Some(p) = pins.iter().position(|n| n.entity_id == s.id && n.no == no) {
                    ties.push((p, format!("{TIE_PREFIX}{tie}")));
                }
            }
        }
        for (i, (p, name)) in ties.iter().enumerate() {
            if let Some((other, _)) = ties[i + 1..].iter().find(|t| t.1 == *name) {
                ds.union(pi + p, pi + other);
            }
        }
    }
    let places: Vec<usize> = (0..pins.len()).map(|p| ds.find(pi + p)).collect();
    // ラベル ⇔ Wire上の任意点 / シンボルピン、同名ラベル同士
    // (載り判定は[`label_is_attached`]と同じ2つの述語。ERCの浮きラベル判定と揃える)
    for (l, (at, name)) in labels.iter().enumerate() {
        for (a, w) in wires.iter().enumerate() {
            if on_wire(w, at) {
                ds.union(li + l, wi + a);
            }
        }
        for (p, node) in pins.iter().enumerate() {
            if same_point(&node.pos, at) {
                ds.union(li + l, pi + p);
            }
        }
        for (l2, (_, name2)) in labels.iter().enumerate().skip(l + 1) {
            if name == name2 {
                ds.union(li + l, li + l2);
            }
        }
    }

    // かたまり (芯を入れない) と、ポートのかたまりの接点の並び
    let roots: Vec<usize> = (0..ci).map(|i| ds.find(i)).collect();
    let mut port_contacts: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    if split {
        let mut order: Vec<usize> = (0..pins.len()).filter(|&p| !pins[p].contacts.is_empty()).collect();
        order.sort_by(|&a, &b| {
            (&pins[a].reference, &pins[a].no, pins[a].entity_id).cmp(&(&pins[b].reference, &pins[b].no, pins[b].entity_id))
        });
        for p in order {
            let list = port_contacts.entry(roots[pi + p]).or_default();
            for c in &pins[p].contacts {
                if !list.contains(c) {
                    list.push(c.clone());
                }
            }
        }
    }
    let slots = Slots::new(&roots, port_contacts);
    // 枠どうしを結ぶ。枠番号 slots.count + k が芯 k
    let mut sd = DisjointSet::new(slots.count + cores.len());
    let mut report = PortReport::default();

    // ピン p が入る枠と、そこで運ぶ接点
    let pin_slots = |p: usize| -> Vec<(usize, Option<String>)> {
        let node = &pins[p];
        let r = roots[pi + p];
        let Some(list) = slots.contacts.get(&r) else {
            return vec![(slots.first[&r], None)];
        };
        if !node.contacts.is_empty() {
            node.contacts.iter().filter_map(|c| slots.contact(r, c).map(|s| (s, Some(c.clone())))).collect()
        } else if node.pass {
            list.iter().enumerate().map(|(i, c)| (slots.first[&r] + i, Some(c.clone()))).collect()
        } else {
            vec![(slots.contact(r, &node.name).unwrap_or_else(|| slots.single_or_residual(r)), None)]
        }
    };

    // ほかのシートの部品へ行く芯 (芯の番号, 結ぶための名前)
    let mut cross: Vec<(usize, String)> = Vec::new();

    // 芯 ⇔ 行き先 (割当てだけで結ぶ。区間の線はどの位置判定にも出てこない)
    for (k, (c, core)) in cores.iter().enumerate() {
        let me = slots.count + k;
        for end in [&core.end_a, &core.end_b].into_iter().flatten() {
            let target = match end {
                CoreEnd::Wire { wire } => match wires.iter().position(|w| w.id == *wire) {
                    Some(a) => {
                        let r = roots[wi + a];
                        if slots.is_port(r) {
                            stray(&mut report, c, core, "分岐の配線がポートのネットに触れています".into());
                        }
                        Some(slots.single_or_residual(r))
                    }
                    None => None,
                },
                // 同じ番号の接続点は内部短絡済みなので、最初の1つを見れば足りる (index は描画用)
                CoreEnd::Pin { part, pin, contact, .. } => match pins.iter().position(|n| n.entity_id == *part && n.no == *pin) {
                    None => {
                        if !sheet.entities.contains_key(part) {
                            let contact = contact.as_deref().unwrap_or("");
                            let core = core.core.trim();
                            cross.push((k, format!("{CROSS_PREFIX}{part}\u{1}{pin}\u{1}{contact}\u{1}{core}")));
                        }
                        None
                    }
                    Some(p) => {
                        let node = &pins[p];
                        let r = roots[pi + p];
                        // 指定の接点がこのピンに無い (接点をすべて消したピンも含む)。かみ合わせの片側は下で扱う
                        let missing = contact
                            .as_ref()
                            .filter(|x| !node.contacts.contains(x) && !(node.pass && node.contacts.is_empty() && slots.is_port(r)));
                        if let Some(x) = missing {
                            let list = if node.contacts.is_empty() { "なし".to_string() } else { node.contacts.join(", ") };
                            stray(&mut report, c, core, format!("接点 {x} は {} にありません (接点: {list})", node.label()));
                            Some(slots.single_or_residual(r))
                        } else if !slots.is_port(r) {
                            Some(slots.first[&r])
                        } else if node.contacts.is_empty() && node.pass {
                            stray(&mut report, c, core, format!("{} はかみ合わせの片側なので、どの接点か決められません", node.label()));
                            Some(slots.single_or_residual(r))
                        } else if node.contacts.is_empty() {
                            Some(pin_slots(p)[0].0)
                        } else {
                            let want = contact.clone().unwrap_or_else(|| core.core.trim().to_string());
                            let found = if node.contacts.contains(&want) { slots.contact(r, &want) } else { None };
                            match found {
                                Some(s) => Some(s),
                                None => {
                                    // 接点の指定があればここに来る前に報告済み
                                    let why = format!(
                                        "{} はポート (接点: {}) ですが、芯に接点の指定が無く、芯の名前もどの接点でもありません",
                                        node.label(),
                                        node.contacts.join(", ")
                                    );
                                    stray(&mut report, c, core, why);
                                    Some(slots.single_or_residual(r))
                                }
                            }
                        }
                    }
                },
            };
            if let Some(s) = target {
                sd.union(me, s);
            }
        }
    }

    // 点付きラベル: 導体1本のかたまりの「L.接点」は、ラベル L のポートのかたまりのその接点の枠へ
    if !slots.contacts.is_empty() {
        let port_labels: Vec<(&str, usize)> = labels
            .iter()
            .enumerate()
            .filter(|(l, _)| slots.is_port(roots[li + l]))
            .map(|(l, (_, name))| (*name, roots[li + l]))
            .collect();
        for (l, (_, own)) in labels.iter().enumerate() {
            let r = roots[li + l];
            if slots.is_port(r) {
                continue;
            }
            for (name, pr) in &port_labels {
                for c in &slots.contacts[pr] {
                    if *own == format!("{name}.{c}") {
                        if let Some(s) = slots.contact(*pr, c) {
                            sd.union(slots.first[&r], s);
                        }
                    }
                }
            }
        }
    }

    // グループ化 (ネットにするのは、配線か区間ケーブルの芯を1つ以上含むグループ、重ねたピンのグループ、
    // ラベルで2か所以上の端子が集まったグループ)
    #[derive(Default)]
    struct Group {
        /// 配線か芯を含むか、重ねたピンのグループ。
        drawn: bool,
        wire_ids: Vec<EntityId>,
        pins: Vec<NetPin>,
        /// ラベルがなければ離れている端子のまとまり。値は、ネット名の印のものか。
        places: BTreeMap<usize, bool>,
        /// 名前の候補になるラベル (ポートの接点の枠では「L.接点」)。
        labels: BTreeSet<String>,
        label_ids: BTreeSet<EntityId>,
        /// ほかのシンボルへ渡るジャンパの名前。
        ties: BTreeSet<String>,
        /// グループ内のWireに書かれた生の線番 (重複可)。
        wire_nos: Vec<Candidate>,
        /// 名前の候補になる線番 (ポートの接点の枠では「W.接点」)。
        name_wire_nos: Vec<Candidate>,
        /// 配線に付けたネットの名前 ([`crate::model::Wire::net_name`])。線番より先に名前にする。
        net_names: BTreeSet<String>,
        cable_cores: Vec<NetCableCore>,
        /// このまとまりのポートの枠: (かたまりの根, 接点の順位, 接点名。残りの枠は None)。
        ports: Vec<(usize, usize, Option<String>)>,
    }
    let mut groups: BTreeMap<usize, Group> = BTreeMap::new();
    let mut cluster_nos: BTreeMap<usize, Vec<Candidate>> = BTreeMap::new();
    for (a, w) in wires.iter().enumerate() {
        let r = roots[wi + a];
        let no = w.net.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty());
        if let Some(no) = no {
            cluster_nos.entry(r).or_default().push(candidate(w, no));
        }
        for s in slots.every(r) {
            let g = groups.entry(sd.find(s)).or_default();
            g.drawn = true;
            g.wire_ids.push(w.id);
            if !slots.is_port(r) {
                g.net_names.extend(w.net_name.clone().filter(|n| !n.trim().is_empty()));
            }
            if let Some(no) = no {
                g.wire_nos.push(candidate(w, no));
                if !slots.is_port(r) {
                    g.name_wire_nos.push(candidate(w, no));
                }
            }
        }
    }
    for (k, (c, core)) in cores.iter().enumerate() {
        let g = groups.entry(sd.find(slots.count + k)).or_default();
        g.drawn = true;
        g.cable_cores.push(NetCableCore {
            cable_id: c.id,
            reference: c.reference.clone(),
            core: core.core.clone(),
        });
    }
    for &p in &touching {
        for (s, _) in pin_slots(p) {
            groups.entry(sd.find(s)).or_default().drawn = true;
        }
    }
    // 配線も芯もない枠も、ラベルがあれば名前で結ぶ
    for (l, (_, name)) in labels.iter().enumerate() {
        let r = roots[li + l];
        let mut add = |slot: usize, name: String| {
            let g = groups.entry(sd.find(slot)).or_default();
            g.labels.insert(name);
            g.label_ids.insert(label_ids[l]);
        };
        match slots.contacts.get(&r) {
            None => add(slots.first[&r], name.to_string()),
            Some(list) => {
                for (i, c) in list.iter().enumerate() {
                    add(slots.first[&r] + i, format!("{name}.{c}"));
                }
                // 残りの枠は、ほかの枠のほかに配線や重ねたピンがあるときだけ名前を持つ
                if let Some(g) = groups.get_mut(&sd.find(slots.single_or_residual(r))) {
                    g.labels.insert(name.to_string());
                    g.label_ids.insert(label_ids[l]);
                }
            }
        }
    }
    for (k, name) in cross {
        groups.entry(sd.find(slots.count + k)).or_default().ties.insert(name);
    }
    for (p, name) in &ties {
        for (s, _) in pin_slots(*p) {
            groups.entry(sd.find(s)).or_default().ties.insert(name.clone());
        }
    }
    for (p, node) in pins.iter().enumerate() {
        for (s, contact) in pin_slots(p) {
            if let Some(g) = groups.get_mut(&sd.find(s)) {
                g.places.insert(places[p], marks.contains(&node.entity_id));
                // 同一シンボル同一番号の接続点(内部短絡済み)は1エントリに集約
                if !g.pins.iter().any(|np| np.entity_id == node.entity_id && np.pin == node.no && np.contact == contact) {
                    g.pins.push(NetPin {
                        terminal: None,
                        reference: node.reference.clone(),
                        entity_id: node.entity_id,
                        pin: node.no.clone(),
                        contact,
                    });
                }
            }
        }
    }
    for (&r, list) in &slots.contacts {
        let base_no = pick_wire_no(cluster_nos.get(&r).map(Vec::as_slice).unwrap_or_default());
        for (i, c) in list.iter().enumerate() {
            if let Some(g) = groups.get_mut(&sd.find(slots.first[&r] + i)) {
                g.ports.push((r, i, Some(c.clone())));
                if let Some(w) = &base_no {
                    g.name_wire_nos.push(((u8::MAX, u64::MAX), format!("{w}.{c}")));
                }
            }
        }
        if let Some(g) = groups.get_mut(&sd.find(slots.single_or_residual(r))) {
            g.ports.push((r, list.len(), None));
            if let Some(w) = &base_no {
                g.name_wire_nos.push(((u8::MAX, u64::MAX), w.clone()));
            }
        }
    }
    // 普通のピンも芯も無い残りの枠は出さない (共有の配線は接点のネット全部に入っている)
    groups.retain(|_, g| {
        let residual_only = !g.ports.is_empty() && g.ports.iter().all(|(_, _, c)| c.is_none());
        !(residual_only && g.pins.is_empty() && g.cable_cores.is_empty()) && (g.drawn || !g.pins.is_empty())
    });

    // ポートの報告
    if !slots.contacts.is_empty() {
        let mut port_pins_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (p, node) in pins.iter().enumerate() {
            let r = roots[pi + p];
            if slots.is_port(r) && !node.contacts.is_empty() {
                let list = port_pins_of.entry(r).or_default();
                if !list.iter().any(|&q| pins[q].entity_id == node.entity_id && pins[q].no == node.no) {
                    list.push(p);
                }
            }
        }
        for (l, (_, name)) in labels.iter().enumerate() {
            if slots.is_port(roots[li + l]) {
                report.port_labels.insert(name.to_string());
            }
        }
        for (p, node) in pins.iter().enumerate() {
            let r = roots[pi + p];
            let Some(list) = slots.contacts.get(&r) else { continue };
            let label = node.label();
            if node.contacts.is_empty()
                && !node.pass
                && !list.contains(&node.name)
                && !report.plain_pins.iter().any(|x| x.entity_id == node.entity_id && x.pin == label)
            {
                report.plain_pins.push(PlainOnPort {
                    entity_id: node.entity_id,
                    pin: label,
                    ports: port_pins_of.get(&r).map(|v| v.iter().map(|&q| pins[q].label()).collect()).unwrap_or_default(),
                    contacts: list.clone(),
                });
            }
        }
        for (&r, list) in &port_pins_of {
            if list.len() < 2 {
                continue;
            }
            for c in &slots.contacts[&r] {
                let holders: Vec<usize> = list.iter().copied().filter(|&q| pins[q].contacts.contains(c)).collect();
                if let [only] = holders.as_slice() {
                    report.lonely_contacts.push(LonelyContact {
                        contact: c.clone(),
                        port: pins[*only].label(),
                        entity_ids: vec![pins[*only].entity_id],
                    });
                }
            }
        }
    }

    // 決定的順序: 配線のあるネットが先 (最小wire id)、芯だけのネット、どちらもないネットの順、
    // 同じかたまりの接点は接点の順
    let mut ordered: Vec<Group> = groups.into_values().collect();
    for g in &mut ordered {
        g.ports.sort();
    }
    ordered.sort_by_key(|g| {
        (
            g.wire_ids.is_empty(),
            g.wire_ids.is_empty() && g.cable_cores.is_empty(),
            g.wire_ids.iter().min().copied(),
            g.cable_cores.iter().map(|c| (c.cable_id, c.core.clone())).min(),
            g.ports.first().map_or(0, |p| p.1),
        )
    });
    let mut seq = 0;
    // ポートのかたまりの根 → (付けた順の番号, 元の名前 Nxxx)
    let mut port_base: BTreeMap<usize, (usize, String)> = BTreeMap::new();
    let mut nets = Vec::with_capacity(ordered.len());
    let mut names = Vec::with_capacity(ordered.len());
    let mut loose = Vec::new();
    for mut g in ordered {
        g.wire_ids.sort();
        g.pins.sort_by(|a, b| (&a.reference, &a.pin, &a.contact).cmp(&(&b.reference, &b.pin, &b.contact)));
        g.cable_cores.sort_by(|a, b| (a.cable_id, &a.core).cmp(&(b.cable_id, &b.core)));
        let wire_no = pick_wire_no(&g.wire_nos);
        let label = g.labels.iter().next().cloned();
        let contact = g.ports.iter().find_map(|(_, _, c)| c.clone());
        g.wire_nos.sort_by(candidate_order);
        let mut other_wire_nos: Vec<String> = Vec::new();
        for (_, no) in &g.wire_nos {
            if Some(no) != wire_no.as_ref() && !other_wire_nos.contains(no) {
                other_wire_nos.push(no.clone());
            }
        }
        let net_name = g.net_names.iter().min_by(|a, b| wire_no_order(a, b)).cloned();
        let name = match label.clone().or(net_name).or_else(|| pick_wire_no(&g.name_wire_nos)) {
            Some(n) => n,
            None => match g.ports.first() {
                Some((first, ..)) => {
                    // 芯で2つ以上のポートのかたまりが繋がったら、ネットの順で先のかたまりの元の名前を使う
                    // (既に付いた名前があればそれ。新しい番号は使わない。仕様 §2.3)
                    let earlier = g.ports.iter().filter_map(|(r, ..)| port_base.get(r)).min_by_key(|(n, _)| *n);
                    let base = match earlier {
                        Some((_, b)) => b.clone(),
                        None => {
                            seq += 1;
                            let b = format!("N{seq:03}");
                            port_base.insert(*first, (seq, b.clone()));
                            b
                        }
                    };
                    match &contact {
                        Some(c) => format!("{base}.{c}"),
                        None => base,
                    }
                }
                None => {
                    seq += 1;
                    format!("N{seq:03}")
                }
            },
        };
        let contact_labels = if g.ports.is_empty() { Vec::new() } else { g.labels.iter().cloned().collect() };
        let mut joined = g.labels;
        joined.extend(g.ties);
        let tag = NetNames {
            names: joined,
            label_ids: g.label_ids,
            places: g.places.len(),
            marks: g.places.values().filter(|mark| **mark).count(),
        };
        let own = g.drawn || labels_make_a_net(tag.places, tag.marks);
        let net = Net {
            name,
            pins: g.pins,
            wire_ids: g.wire_ids,
            label,
            wire_no,
            other_wire_nos,
            cable_cores: g.cable_cores,
            contact,
            contact_labels,
        };
        if own {
            nets.push(net);
            names.push(tag);
        } else {
            loose.push((net, tag));
        }
    }
    (SheetNetlist { nets, names, loose }, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::model::*;
    use crate::symbol::builtin_symbols;
    use uuid::Uuid;

    fn wire(points: &[(f64, f64)]) -> Entity {
        Entity::Wire(Wire {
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
        })
    }

    fn symbol(sym: &str, reference: &str, x: f64, y: f64) -> Entity {
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: sym.into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: Default::default(),
        })
    }

    /// A wire whose endpoints touch two symbol pins joins those pins into one net.
    /// 両端がシンボルのピンに一致するワイヤは、それらのピンを1つのネットに結合する。
    #[test]
    fn wires_connect_symbol_pins_into_one_net() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        // R1のピン2(x=107.5)とR2のピン1(x=142.5)を配線で接続
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 150.0, 50.0),
            wire(&[(107.5, 50.0), (142.5, 50.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let net = nets.iter().find(|n| n.pins.len() == 2).expect("connected net");
        let mut refs: Vec<_> = net
            .pins
            .iter()
            .map(|p| format!("{}:{}", p.reference, p.pin))
            .collect();
        refs.sort();
        assert_eq!(refs, vec!["R1:2", "R2:1"]);
    }

    /// A wire that meets a block pin joins that pin to the net under the pin's own name, not a number.
    /// ブロックのピンに届いた配線は、そのピンを番号ではなくピン名(例 "OUT1")でネットに参加させる。
    #[test]
    fn block_pins_join_nets_under_their_own_names() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let block = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: crate::block::BLOCK_SYMBOL_ID.into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "CTRL1".into(),
            value: "MainController".into(),
            attrs: [(
                "block_pins".to_string(),
                r#"{"left":[{"no":"IN1","name":"入力1"}],"right":[{"no":"OUT1","name":"出力1"}]}"#
                    .to_string(),
            )]
            .into_iter()
            .collect(),
        });
        // 幅20mm・左右1ピンずつ → 右ピンは (112.5, 50)。R1のピン1 (x=142.5) へ配線
        for e in [
            block,
            symbol("resistor", "R1", 150.0, 50.0),
            wire(&[(112.5, 50.0), (142.5, 50.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        let net = nets.iter().find(|n| n.pins.len() == 2).expect("接続ネット");
        let mut refs: Vec<_> = net
            .pins
            .iter()
            .map(|p| format!("{}:{}", p.reference, p.pin))
            .collect();
        refs.sort();
        assert_eq!(refs, vec!["CTRL1:OUT1", "R1:1"]);
    }

    /// Wires drawn to the pins of a 2.5 mm block connect: two blocks placed on the grid, one of them turned 90 degrees, joined pin to pin by two wires, give two nets with two pins each and no unconnected pin.
    /// 2.5mm間隔のブロックのピンへ引いた配線はつながる: グリッドに置いた2つのブロック (片方は90度回転) をピンどうし2本の配線で結ぶと、2ピンずつのネットが2つでき、未接続のピンは無い。
    #[test]
    fn wires_to_the_pins_of_a_fine_block_connect() {
        let attrs: std::collections::BTreeMap<String, String> = [
            ("block_pins", r#"{"left":[{"no":"1"},{"no":"2"}]}"#),
            ("block_pitch", "2.5"),
            ("block_size", r#"{"w":5,"h":7.5}"#),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let block = |reference: &str, x: f64, rotation: u16| SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: crate::block::BLOCK_SYMBOL_ID.into(),
            at: Point::new(x, 50.0),
            rotation,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: attrs.clone(),
        };
        let (a, b) = (block("A", 50.0, 0), block("B", 100.0, 90));
        let def = crate::block::block_symbol(&attrs).unwrap();
        let (pa, pb) = (pin_positions(&a, &def), pin_positions(&b, &def));
        for (_, p) in pa.iter().chain(pb.iter()) {
            let on_grid = |v: f64| ((v / 2.5) - (v / 2.5).round()).abs() < 1e-9;
            assert!(on_grid(p.x) && on_grid(p.y), "ピンがグリッドに乗る: {p:?}");
        }
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mut entities = vec![Entity::Symbol(a.clone()), Entity::Symbol(b.clone())];
        for ((_, from), (_, to)) in pa.iter().zip(pb.iter()) {
            // L字: Aのピンから横へ、Bのピンの桁まで行き、縦へ上る (2本は交差するだけで端点は触れない)
            entities.push(wire(&[(from.x, from.y), (to.x, from.y), (to.x, to.y)]));
        }
        for e in entities {
            sheet.entities.insert(e.id(), e);
        }
        let defs = crate::symbol::sheet_symbol_defs(&sheet);
        let nets = extract_netlist(&sheet, &defs);
        assert_eq!(nets.len(), 2, "{nets:?}");
        assert!(nets.iter().all(|n| n.pins.len() == 2), "{nets:?}");
        let diags = crate::verify::verify_sheet(&sheet, &defs);
        assert!(diags.iter().all(|d| d.code != "erc.unconnected_pin"), "{diags:?}");
    }

    /// Wires that merely cross do NOT connect; a net label attached to a wire names its net.
    /// 単に交差しただけのワイヤは接続されない。ワイヤに付いたネットラベルはそのネットの名前になる。
    #[test]
    fn crossing_without_junction_stays_separate_and_label_names_net() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        // 十字交差(端点は不一致) + 横線にラベル
        let w1 = wire(&[(0.0, 10.0), (20.0, 10.0)]);
        let w2 = wire(&[(10.0, 0.0), (10.0, 20.0)]);
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 10.0),
            name: "N-P1".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        for e in [w1, w2, label] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        assert_eq!(nets.len(), 2, "交差のみでは接続しない");
        assert!(nets.iter().any(|n| n.name == "N-P1"));
    }

    /// A junction dot connects crossing wires, and same-named labels merge distant nets into one.
    /// ジャンクションは交差ワイヤを接続し、同名ラベルは離れたネットを1つに統合する。
    #[test]
    fn junction_connects_crossing_wires_and_same_labels_merge() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let w1 = wire(&[(0.0, 10.0), (20.0, 10.0)]);
        let w2 = wire(&[(10.0, 0.0), (10.0, 20.0)]);
        let j = Entity::Junction(Junction {
            id: Uuid::new_v4(),
            at: Point::new(10.0, 10.0),
        });
        // 離れた2本を同名ラベルで論理接続
        let w3 = wire(&[(100.0, 100.0), (120.0, 100.0)]);
        let l1 = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 10.0),
            name: "48-P1".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let l2 = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(100.0, 100.0),
            name: "48-P1".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        for e in [w1, w2, j, w3, l1, l2] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        assert_eq!(nets.len(), 1, "ジャンクション+同名ラベルで全て1ネット");
        assert_eq!(nets[0].name, "48-P1");
        assert_eq!(nets[0].wire_ids.len(), 3);
    }

    /// A net label placed exactly on a symbol pin connects that pin to the net of the same name elsewhere, without a wire stub.
    /// シンボルのピンにぴったり置いたネットラベルは、配線を引かなくても同じ名前のネットへそのピンを繋ぐ。
    #[test]
    fn a_label_on_a_pin_joins_that_pin_to_the_net_of_the_same_name() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        // R1のピン2 (x=107.5) の上にラベル。離れた場所の同名ラベルは配線に載っている
        let label_on_pin = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(107.5, 50.0),
            name: "24V".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let label_on_wire = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 0.0),
            name: "24V".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            wire(&[(0.0, 0.0), (20.0, 0.0)]),
            label_on_pin,
            label_on_wire,
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let net = nets.iter().find(|n| n.name == "24V").expect("24Vのネット");
        assert!(
            net.pins.iter().any(|p| p.reference == "R1" && p.pin == "2"),
            "ピンに置いたラベルでR1:2が繋がる: {net:?}"
        );
    }

    /// The attachment test used by the netlist accepts a label on a wire vertex, in the middle of a wire segment, or on a symbol pin, and rejects one that floats even slightly off.
    /// ネットリストが使う載り判定は、配線の頂点上・線分の途中・シンボルのピン上のラベルを載っていると認め、わずかでも浮いたラベルは認めない。
    #[test]
    fn the_label_attachment_test_accepts_vertices_segments_and_pins() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            wire(&[(0.0, 0.0), (20.0, 0.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let defs = builtin_symbols();
        assert!(label_is_attached(&sheet, &defs, &Point::new(0.0, 0.0)), "頂点上");
        assert!(label_is_attached(&sheet, &defs, &Point::new(10.0, 0.0)), "線分の途中");
        assert!(label_is_attached(&sheet, &defs, &Point::new(107.5, 50.0)), "ピン上");
        assert!(
            label_is_attached(&sheet, &defs, &Point::new(10.0, 0.005)),
            "許容誤差 (0.01mm) の内側は載っている扱い"
        );
        assert!(!label_is_attached(&sheet, &defs, &Point::new(10.0, 0.5)), "0.5mm浮き");
    }

    /// Unnamed nets receive deterministic sequential names (N001, N002, ...).
    /// 無名ネットには決定的な連番名(N001, N002, …)が付く。
    #[test]
    fn unnamed_nets_get_deterministic_sequential_names() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        sheet.entities.extend(
            [wire(&[(0.0, 0.0), (10.0, 0.0)]), wire(&[(0.0, 20.0), (10.0, 20.0)])]
                .map(|e| (e.id(), e)),
        );
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let mut names: Vec<_> = nets.iter().map(|n| n.name.clone()).collect();
        names.sort();
        assert_eq!(names, vec!["N001", "N002"]);
    }

    /// Two connection points of the same symbol sharing a pin number (a feed-through terminal) are internally shorted, and appear once in the net's pin list.
    /// 同一シンボルで同じピン番号を持つ2つの接続点(貫通端子)は内部短絡され、ネットのピン一覧には1回だけ載る。
    #[test]
    fn same_pin_number_points_short_internally() {
        // 貫通端子: 同一シンボル内の同一ピン番号の接続点(左右)は内部短絡される
        let def = SymbolDef {
            id: "tb_test".into(),
            name: "TB test".into(),
            name_ja: "端子台テスト".into(),
            category: "connector".into(),
            ref_prefix: "T".into(),
            keywords: vec![],
            primitives: vec![],
            pins: vec![
                crate::symbol::PinDef {
                    number: "1".into(),
                    name: String::new(),
                    at: Point::new(-2.5, 0.0),
                    dir: crate::symbol::PinDir::Left,
                    contacts: Vec::new(),
                },
                crate::symbol::PinDef {
                    number: "1".into(),
                    name: String::new(),
                    at: Point::new(2.5, 0.0),
                    dir: crate::symbol::PinDir::Right,
                    contacts: Vec::new(),
                },
            ],
            text_slots: vec![],
            free_pins: false,
            net: None,
            net_from_value: false,
            through: false,
            sim: None,
        };
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for e in [
            symbol("tb_test", "T1", 100.0, 50.0),
            wire(&[(80.0, 50.0), (97.5, 50.0)]),
            wire(&[(102.5, 50.0), (120.0, 50.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &[def]);
        assert_eq!(nets.len(), 1, "左右のワイヤは端子貫通で1ネット: {nets:?}");
        assert_eq!(nets[0].wire_ids.len(), 2);
        // pinsは重複排除され1エントリ
        assert_eq!(nets[0].pins.len(), 1);
        assert_eq!(nets[0].pins[0].reference, "T1");
        assert_eq!(nets[0].pins[0].pin, "1");
    }

    /// Nets of a block whose pins are laid out as feed-through pairs: a wire on each pin, pointing away from the block.
    /// 貫通ピンの組を持つブロックの各ピンに、ブロックから離れる向きの配線を1本ずつ付けた図面のネット。
    fn feedthrough_block_nets(pins_json: &str) -> Vec<Net> {
        let block = crate::block::test_block("U1", "", 100.0, 50.0, pins_json);
        let Entity::Symbol(inst) = &block else { panic!("ブロックはシンボル") };
        let def = crate::block::block_symbol(&inst.attrs).expect("ブロック定義");
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        sheet.entities.insert(block.id(), block.clone());
        for (_, at) in pin_positions(inst, &def) {
            let out = if at.x < 100.0 { -10.0 } else { 10.0 };
            let w = wire(&[(at.x, at.y), (at.x + out, at.y)]);
            sheet.entities.insert(w.id(), w);
        }
        extract_netlist(&sheet, &[def])
    }

    /// A block with a feed-through pin 1 and a plain pin 2: the wires on the left and right of pin 1 are one net that names pin 1 once, and pin 2 is not in it.
    /// 貫通ピン1と普通のピン2を持つブロックでは、ピン1の左右の配線は1つのネットになりピン1は1回だけ載り、ピン2はそのネットに入らない。
    #[test]
    fn a_block_feedthrough_pin_joins_its_two_wires_into_one_net() {
        let nets = feedthrough_block_nets(r#"{"left":[{"no":"1"},{"no":"2"}],"right":[{"no":"1"}]}"#);
        assert_eq!(nets.len(), 2, "{nets:?}");
        let one = nets.iter().find(|n| n.wire_ids.len() == 2).expect("ピン1の左右の配線は1ネット");
        assert_eq!(one.pins.len(), 1);
        assert_eq!(one.pins[0].pin, "1");
        let two = nets.iter().find(|n| n.wire_ids.len() == 1).expect("ピン2は別ネット");
        assert_eq!(two.pins.len(), 1);
        assert_eq!(two.pins[0].pin, "2");
    }

    /// A block with feed-through pins 1 and 2: each pair is its own net, so the two pairs are never shorted together.
    /// 貫通ピン1と2を持つブロックでは、組ごとに別のネットになり、2つの組どうしは短絡しない。
    #[test]
    fn two_block_feedthrough_pins_make_two_separate_nets() {
        let nets = feedthrough_block_nets(r#"{"left":[{"no":"1"},{"no":"2"}],"right":[{"no":"1"},{"no":"2"}]}"#);
        assert_eq!(nets.len(), 2, "{nets:?}");
        let mut names: Vec<&str> = nets.iter().map(|n| n.pins[0].pin.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["1", "2"]);
        for n in &nets {
            assert_eq!((n.wire_ids.len(), n.pins.len()), (2, 1), "{n:?}");
        }
    }

    /// A multi-level terminal block never shorts its levels together: level a and level b of the same pole end up on two separate nets, even though each level's own left and right connection points are still shorted internally (through-terminal).
    /// 多段端子台は段どうしを決して短絡しない: 同じ極でも段aと段bは別々のネットになる(各段自身の左右接続点は貫通端子として今までどおり内部短絡される)。
    #[test]
    fn each_level_of_a_multilevel_terminal_block_is_an_independent_net() {
        let def = crate::symbol::resolve_symbol("terminal_block_1p_2l").expect("多段端子台");
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        // TB1 (100,50): 1極2段なので段aの列は x=92.5/97.5、段bの列は x=102.5/107.5 (同じ行 y=50)
        for e in [
            symbol("terminal_block_1p_2l", "TB1", 100.0, 50.0),
            wire(&[(80.0, 50.0), (92.5, 50.0)]),   // 1a 左 (外部側)
            wire(&[(97.5, 50.0), (97.5, 30.0)]),   // 1a 右 (内部側、列の間を上へ抜ける)
            wire(&[(102.5, 50.0), (102.5, 30.0)]), // 1b 左 (列の間を上へ抜ける)
            wire(&[(107.5, 50.0), (120.0, 50.0)]), // 1b 右
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &[def]);
        assert_eq!(nets.len(), 2, "段a・段bは別ネットになる: {nets:?}");
        let mut pin_names: Vec<String> = nets
            .iter()
            .flat_map(|n| n.pins.iter().map(|p| p.pin.clone()))
            .collect();
        pin_names.sort();
        assert_eq!(pin_names, vec!["1a", "1b"]);
        for net in &nets {
            assert_eq!(net.wire_ids.len(), 2, "各段は左右2本の配線を持つ: {net:?}");
            assert_eq!(net.pins.len(), 1, "各段のピンは貫通端子として1つにまとまる: {net:?}");
        }
    }

    /// A wire number written on the wires becomes the net's displayed name when the net has no net label.
    /// ワイヤに書かれた線番は、ネットラベルが無いネットの表示名になる。
    #[test]
    fn wire_number_names_a_net_without_a_label() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mut w = wire(&[(0.0, 0.0), (10.0, 0.0)]);
        if let Entity::Wire(inner) = &mut w {
            inner.net = Some("12".into());
        }
        sheet.entities.insert(w.id(), w);
        let nets = extract_netlist(&sheet, &builtin_symbols());
        assert_eq!(nets[0].name, "12");
        assert_eq!(nets[0].wire_no.as_deref(), Some("12"));
        assert_eq!(nets[0].label, None);
    }

    /// A net label always wins over the wire number, which in turn wins over the automatic N001 name.
    /// ネットラベルは常に線番より優先され、線番は自動名 (N001) より優先される。
    #[test]
    fn net_name_prefers_label_then_wire_number_then_auto_name() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mut labeled = wire(&[(0.0, 0.0), (10.0, 0.0)]);
        if let Entity::Wire(inner) = &mut labeled {
            inner.net = Some("12".into());
        }
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 0.0),
            name: "N-P1".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        let plain = wire(&[(0.0, 50.0), (10.0, 50.0)]);
        let plain_id = plain.id();
        for e in [labeled, label, plain] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let labeled_net = nets.iter().find(|n| n.label.is_some()).unwrap();
        assert_eq!(labeled_net.name, "N-P1", "ラベルが線番に勝つ");
        assert_eq!(labeled_net.wire_no.as_deref(), Some("12"), "線番自体は保持される");
        let plain_net = nets.iter().find(|n| n.wire_ids == vec![plain_id]).unwrap();
        assert_eq!(plain_net.name, "N001", "名前も線番も無ければ自動名");
    }

    /// Pin positions honor the symbol's rotation (clockwise in the Y-down paper coordinate system) and placement.
    /// ピン座標はシンボルの回転(Y下向き座標系で時計回り)と配置位置を反映する。
    #[test]
    fn pin_positions_apply_rotation_and_translation() {
        let def = builtin_symbols()
            .into_iter()
            .find(|s| s.id == "resistor")
            .unwrap();
        // resistorのピン: ("1", (-7.5, 0)), ("2", (7.5, 0))
        let inst = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(100.0, 50.0),
            rotation: 90,
            mirror: false,
            reference: "R1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        let pins = pin_positions(&inst, &def);
        // 90度回転(時計回り、Y下向き座標系): (x,y) -> (-y, x)
        assert!((pins[0].1.x - 100.0).abs() < 1e-9);
        assert!((pins[0].1.y - (50.0 - 7.5)).abs() < 1e-9);
        assert!((pins[1].1.x - 100.0).abs() < 1e-9);
        assert!((pins[1].1.y - (50.0 + 7.5)).abs() < 1e-9);
    }

    /// Mirroring flips pins across the vertical axis before rotation is applied.
    /// ミラーは回転より先に、縦軸に対してピンを反転する。
    #[test]
    fn pin_positions_apply_mirror_before_rotation() {
        let def = builtin_symbols()
            .into_iter()
            .find(|s| s.id == "resistor")
            .unwrap();
        let inst = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(10.0, 20.0),
            rotation: 0,
            mirror: true,
            reference: "R2".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        let pins = pin_positions(&inst, &def);
        // ミラーでピン1(-7.5,0)は(+7.5,0)へ
        assert!((pins[0].1.x - 17.5).abs() < 1e-9);
        assert!((pins[0].1.y - 20.0).abs() < 1e-9);
    }

    /// The LTE harness (four board wires breaking out of a single line that lands on the USB plug) gives four separate nets, each joining one board pin to the matching plug pin through its cable core.
    /// LTEハーネス (基板側の配線4本が1本線に分岐し、その線がUSBプラグに着く) は別々の4ネットになり、各ネットは芯を通して基板のピン1本とプラグの同じ番号のピンを結ぶ。
    #[test]
    fn a_run_cable_keeps_each_core_its_own_net() {
        let lte = crate::cable::test_support::lte_sheet();
        let nets = extract_netlist(&lte.sheet, &crate::symbol::sheet_symbol_defs(&lte.sheet));
        assert_eq!(nets.len(), 4, "{nets:?}");
        for (i, (core, _)) in crate::cable::test_support::LTE_CORES.into_iter().enumerate() {
            let pin = (i + 1).to_string();
            let net = nets
                .iter()
                .find(|n| n.cable_cores.iter().any(|c| c.core == core))
                .expect(core);
            let pins: Vec<(String, String)> =
                net.pins.iter().map(|p| (p.reference.clone(), p.pin.clone())).collect();
            assert_eq!(pins, vec![("J45".to_string(), pin.clone()), ("USB1".to_string(), pin)]);
            assert_eq!(net.wire_ids, vec![lte.wires[i]]);
            assert_eq!(net.cable_cores[0].reference, "W45");
        }
    }

    /// A single line lying across every pin of a connector joins none of them: a cable's run never connects by position.
    /// コネクタの全ピンの上を通る1本線でも、どのピンも繋がない (ケーブルの区間は位置では繋がらない)。
    #[test]
    fn a_run_over_a_pin_column_joins_nothing() {
        let mut lte = crate::cable::test_support::lte_sheet();
        let Some(Entity::Cable(c)) = lte.sheet.entities.get_mut(&lte.cable) else { panic!("ケーブル") };
        // USB1 のピン列 (x=192.5、y=92.5〜107.5) に沿って区間を引き直す
        c.run = vec![
            Point::new(80.0, 100.0),
            Point::new(192.5, 100.0),
            Point::new(192.5, 85.0),
            Point::new(192.5, 115.0),
        ];
        let nets = extract_netlist(&lte.sheet, &crate::symbol::sheet_symbol_defs(&lte.sheet));
        assert_eq!(nets.len(), 4);
        assert!(
            nets.iter().all(|n| n.pins.iter().filter(|p| p.reference == "USB1").count() == 1),
            "{nets:?}"
        );
    }

    /// A single-line cable between two connectors (3.5 mm AUX: L, R, GND) gives one net per core even though no wire is drawn.
    /// 2つのコネクタを全長1本線で結ぶケーブル (3.5mm AUX の L・R・GND) は、配線が1本も無くても芯ごとに1ネットになる。
    #[test]
    fn a_connector_to_connector_run_gives_one_net_per_core() {
        let (sheet, _) = crate::cable::test_support::aux_sheet();
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        assert_eq!(nets.len(), 3, "{nets:?}");
        for net in &nets {
            assert!(net.wire_ids.is_empty());
            assert_eq!(net.pins.len(), 2);
            assert_eq!(net.pins[0].pin, net.pins[1].pin);
        }
    }

    /// Nets made only of cable cores are named after the nets that have wires, so adding such a cable does not rename existing nets.
    /// 芯だけのネットは配線のあるネットの後ろに名前が付くので、そういうケーブルを足しても今あるネットの名前は変わらない。
    #[test]
    fn core_only_nets_are_named_after_wire_nets() {
        let (mut sheet, _) = crate::cable::test_support::aux_sheet();
        for e in [
            symbol("resistor", "R1", 100.0, 150.0),
            symbol("resistor", "R2", 150.0, 150.0),
            wire(&[(107.5, 150.0), (142.5, 150.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        assert_eq!(nets[0].wire_ids.len(), 1);
        assert!(nets[1..].iter().all(|n| n.wire_ids.is_empty()));
        assert_eq!(
            nets.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(),
            ["N001", "N002", "N003", "N004"]
        );
    }

    /// Moving the part a single line lands on keeps every core connected to the same pin: connectivity follows the assignment, not the drawing.
    /// 1本線が着く部品を動かしても、どの芯も同じピンに繋がったまま (接続は割当てで決まり、描いた位置では決まらない)。
    #[test]
    fn moving_the_landing_part_keeps_core_connectivity() {
        let mut lte = crate::cable::test_support::lte_sheet();
        lte.sheet.entities.get_mut(&lte.usb).unwrap().translate(0.0, 40.0);
        let nets = extract_netlist(&lte.sheet, &crate::symbol::sheet_symbol_defs(&lte.sheet));
        assert_eq!(nets.len(), 4);
        assert!(nets.iter().all(|n| n.pins.len() == 2 && n.pins[0].pin == n.pins[1].pin), "{nets:?}");
    }

    use crate::block::port_fixtures::{pin_at, port_block, USB};
    use crate::cable::test_support::insert as put;


    /// Hub port 39.U3 and dongle port LTE1.P1 joined by one wire (A3 sheet).
    fn usb_link() -> (Sheet, EntityId, EntityId, EntityId) {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let hub = put(&mut sheet, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let dongle = put(&mut sheet, Entity::Symbol(port_block("LTE1", 200.0, 100.0, "left", "P1", &USB)));
        let (a, b) = (pin_at(&sheet, hub, "U3"), pin_at(&sheet, dongle, "P1"));
        let w = put(&mut sheet, wire(&[(a.x, a.y), (b.x, b.y)]));
        (sheet, hub, dongle, w)
    }

    fn pins_of(net: &Net) -> Vec<String> {
        net.pins.iter().map(ToString::to_string).collect()
    }

    /// Two port pins joined by one wire give one net per contact, named N001.<contact> in contact order, each holding both pins with that contact and the shared wire.
    /// 2本のポートのピンを配線1本で結ぶと接点ごとに1ネットになり、名前は接点の順に N001.<接点>、どれにも両方のピンがその接点付きで、共有の配線と一緒に載る。
    #[test]
    fn two_ports_joined_by_one_wire_split_into_one_net_per_contact() {
        let (sheet, _, _, w) = usb_link();
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        let names: Vec<&str> = nets.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["N001.VBUS", "N001.D-", "N001.D+", "N001.GND"]);
        assert_eq!(pins_of(&nets[2]), vec!["39:U3/D+", "LTE1:P1/D+"]);
        assert_eq!(nets[2].contact.as_deref(), Some("D+"));
        assert!(nets.iter().all(|n| n.wire_ids == vec![w]));
    }

    /// The unsplit view keeps one net for the USB wire, and a drawing without ports gives exactly the same nets (and JSON, with no contact keys) from both functions.
    /// 分けない方では USB の配線は1ネットのまま。ポートの無い図面は、どちらの関数でも全く同じネット (JSON も同じで、contact のキーは無い) になる。
    #[test]
    fn without_ports_nothing_changes() {
        let (sheet, ..) = usb_link();
        let defs = crate::symbol::sheet_symbol_defs(&sheet);
        let one = extract_wire_nets(&sheet, &defs);
        assert_eq!(one.len(), 1);
        assert!(one[0].pins.iter().all(|p| p.contact.is_none()));
        let lte = crate::cable::test_support::lte_sheet().sheet;
        let defs = crate::symbol::sheet_symbol_defs(&lte);
        let split = serde_json::to_string(&extract_netlist(&lte, &defs)).unwrap();
        let wire = serde_json::to_string(&extract_wire_nets(&lte, &defs)).unwrap();
        assert_eq!(split, wire);
        assert!(!split.contains("contact"), "{split}");
    }

    /// A mate half passes every contact through inside its own net, but plug and socket are still not joined: port → socket | plug → label … port gives two groups of contact nets.
    /// かみ合わせの片側は自分のネットの中で全部の接点を素通しにするが、プラグとソケットは今も繋がらない: ポート → ソケット | プラグ → ラベル … ポートは接点のネットの組2つになる。
    #[test]
    fn a_mate_half_passes_contacts_through_but_does_not_conduct() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let hub = put(&mut sheet, Entity::Symbol(port_block("39", 50.0, 100.0, "right", "U3", &USB)));
        let socket = put(&mut sheet, symbol("connector_socket", "J1", 100.0, 100.0));
        let plug = put(&mut sheet, symbol("connector_plug", "J1", 140.0, 100.0));
        let dongle = put(&mut sheet, Entity::Symbol(port_block("LTE1", 250.0, 100.0, "left", "P1", &USB)));
        let (h, s) = (pin_at(&sheet, hub, "U3"), pin_at(&sheet, socket, "1"));
        let (p, d) = (pin_at(&sheet, plug, "1"), pin_at(&sheet, dongle, "P1"));
        put(&mut sheet, wire(&[(h.x, h.y), (s.x, s.y)]));
        put(&mut sheet, wire(&[(p.x, p.y), (p.x, 120.0)]));
        put(&mut sheet, wire(&[(d.x, d.y), (d.x, 120.0)]));
        for (x, y) in [(p.x, 120.0), (d.x, 120.0)] {
            put(&mut sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(x, y), name: "USB_MIC".into(), rotation: 0, attrs: Default::default() }));
        }
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        assert_eq!(nets.len(), 8, "{:?}", nets.iter().map(|n| &n.name).collect::<Vec<_>>());
        let vbus = nets.iter().find(|n| n.name == "USB_MIC.VBUS").expect("USB_MIC.VBUS");
        assert!(vbus.pins.iter().any(|x| x.entity_id == plug && x.contact.as_deref() == Some("VBUS")));
        assert!(vbus.pins.iter().any(|x| x.entity_id == dongle));
        assert!(!vbus.pins.iter().any(|x| x.entity_id == socket || x.entity_id == hub));
        let hub_side = nets.iter().find(|n| n.pins.iter().any(|x| x.entity_id == hub) && n.contact.as_deref() == Some("GND")).unwrap();
        assert!(hub_side.pins.iter().any(|x| x.entity_id == socket));
    }

    /// In a port net a plain pin named like a contact joins that contact; a plain pin with another name goes to a residual net named like the base and is listed in the port report.
    /// ポートのネットの中で、接点と同じ名前の普通のピンはその接点に入る。名前の違う普通のピンは元の名前の残りのネットに入り、ポートの報告に載る。
    #[test]
    fn a_plain_pin_joins_the_contact_with_its_name() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let hub = put(&mut sheet, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let pwr = put(&mut sheet, crate::block::test_block("PWR", "", 200.0, 100.0, r#"{"left":[{"no":"3","name":"GND"}]}"#));
        let r1 = put(&mut sheet, symbol("resistor", "R1", 150.0, 140.0));
        let (h, g, r) = (pin_at(&sheet, hub, "U3"), pin_at(&sheet, pwr, "3"), pin_at(&sheet, r1, "1"));
        put(&mut sheet, wire(&[(h.x, h.y), (g.x, g.y)]));
        put(&mut sheet, wire(&[(h.x, h.y), (h.x, r.y), (r.x, r.y)]));
        let defs = crate::symbol::sheet_symbol_defs(&sheet);
        let nets = extract_netlist(&sheet, &defs);
        let gnd = nets.iter().find(|n| n.name == "N001.GND").unwrap();
        assert_eq!(pins_of(gnd), vec!["39:U3/GND", "PWR:3"]);
        let residual = nets.iter().find(|n| n.name == "N001").expect("残りのネット");
        assert_eq!(pins_of(residual), vec!["R1:1"]);
        assert_eq!(residual.contact, None);
        let report = port_report(&sheet, &defs);
        assert_eq!(report.plain_pins.len(), 1);
        assert_eq!(report.plain_pins[0].pin, "R1:1");
        assert_eq!(report.plain_pins[0].ports, vec!["39:U3"]);
    }

    /// The LTE harness drawn as four board wires into one run that ends on the single port pin 39.U3 gives four nets, each one board pin and one contact of the port.
    /// LTE ハーネスを、基板側4本の配線から1本線になってポートのピン 39.U3 1本で終わる形で描くと4ネットになり、どれも基板のピン1本とポートの接点1つを持つ。
    #[test]
    fn the_lte_harness_lands_on_one_port_pin() {
        let mut lte = crate::cable::test_support::lte_sheet();
        let mut hub = port_block("39", 200.0, 100.0, "left", "U3", &USB);
        hub.id = lte.usb;
        lte.sheet.entities.insert(lte.usb, Entity::Symbol(hub));
        let Entity::Cable(c) = lte.sheet.entities.get_mut(&lte.cable).unwrap() else { panic!() };
        for core in &mut c.cores {
            core.end_b = Some(CoreEnd::Pin { part: lte.usb, pin: "U3".into(), index: None, contact: Some(core.core.clone()) });
        }
        let nets = extract_netlist(&lte.sheet, &crate::symbol::sheet_symbol_defs(&lte.sheet));
        let mut got: Vec<Vec<String>> = nets.iter().map(pins_of).collect();
        got.sort();
        assert_eq!(
            got,
            vec![
                vec!["39:U3/D+".to_string(), "J45:3".to_string()],
                vec!["39:U3/D-".to_string(), "J45:2".to_string()],
                vec!["39:U3/GND".to_string(), "J45:4".to_string()],
                vec!["39:U3/VBUS".to_string(), "J45:1".to_string()],
            ]
        );
    }

    /// A label named <port label>.<contact> on a plain wire joins that one contact of the port net.
    /// 普通の配線に「<ポートのラベル>.<接点>」という名前のラベルを置くと、ポートのネットのその接点1つに繋がる。
    #[test]
    fn a_dotted_label_taps_one_contact() {
        let (mut sheet, hub, ..) = usb_link();
        let h = pin_at(&sheet, hub, "U3");
        put(&mut sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(h.x + 10.0, h.y), name: "USB_MIC".into(), rotation: 0, attrs: Default::default() }));
        let r1 = put(&mut sheet, symbol("resistor", "R1", 150.0, 150.0));
        let r = pin_at(&sheet, r1, "1");
        put(&mut sheet, wire(&[(r.x, r.y), (r.x - 20.0, r.y)]));
        put(&mut sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(r.x - 20.0, r.y), name: "USB_MIC.VBUS".into(), rotation: 0, attrs: Default::default() }));
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        let vbus = nets.iter().find(|n| n.name == "USB_MIC.VBUS").unwrap();
        assert!(pins_of(vbus).contains(&"R1:1".to_string()), "{:?}", pins_of(vbus));
        assert_eq!(vbus.contact_labels, vec!["USB_MIC.VBUS"]);
        assert_eq!(vbus.label.as_deref(), Some("USB_MIC.VBUS"));
    }

    /// A single-line run between two port pins with no wire at all still gives one net per core, each with both ports.
    /// 配線が1本も無く、2本のポートのピンの間を1本線で結んでも、芯ごとに1ネットになり、どれにも両方のポートが載る。
    #[test]
    fn a_run_between_two_ports_gives_one_net_per_core() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let hub = put(&mut sheet, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let dongle = put(&mut sheet, Entity::Symbol(port_block("LTE1", 200.0, 100.0, "left", "P1", &USB)));
        let (a, b) = (pin_at(&sheet, hub, "U3"), pin_at(&sheet, dongle, "P1"));
        let cores = USB
            .iter()
            .map(|c| CableCore {
                core: (*c).into(),
                end_a: Some(CoreEnd::Pin { part: hub, pin: "U3".into(), index: None, contact: Some((*c).into()) }),
                end_b: Some(CoreEnd::Pin { part: dongle, pin: "P1".into(), index: None, contact: Some((*c).into()) }),
                ..Default::default()
            })
            .collect();
        put(&mut sheet, Entity::Cable(Cable {
            id: Uuid::new_v4(), reference: "W1".into(), part_no: String::new(), core_count: 4, sq: 0.0,
            points: Vec::new(), cores, shield: None, length_m: None, run: vec![a, b],
            device: None,
        }));
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        assert_eq!(nets.len(), 4);
        for n in &nets {
            let c = n.contact.clone().expect("接点のネット");
            assert_eq!(pins_of(n), vec![format!("39:U3/{c}"), format!("LTE1:P1/{c}")]);
            assert!(n.wire_ids.is_empty() && n.cable_cores.len() == 1);
        }
    }

    /// Two ports with different contact sets join only the shared contacts; the others stay alone on their port, with no residual net, and the report lists them.
    /// 接点の組が違う2つのポートは共通の接点だけが繋がる。それ以外は自分のポートだけのネットになり、残りのネットは出ず、報告に載る。
    #[test]
    fn ports_with_different_contacts_join_only_the_shared_ones() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let hub = put(&mut sheet, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let otg = put(&mut sheet, Entity::Symbol(port_block("OTG1", 200.0, 100.0, "left", "P1", &["VBUS", "GND", "ID"])));
        let (a, b) = (pin_at(&sheet, hub, "U3"), pin_at(&sheet, otg, "P1"));
        put(&mut sheet, wire(&[(a.x, a.y), (b.x, b.y)]));
        let defs = crate::symbol::sheet_symbol_defs(&sheet);
        let nets = extract_netlist(&sheet, &defs);
        let names: Vec<&str> = nets.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["N001.VBUS", "N001.D-", "N001.D+", "N001.GND", "N001.ID"]);
        assert_eq!(pins_of(&nets[0]), vec!["39:U3/VBUS", "OTG1:P1/VBUS"]);
        assert_eq!(pins_of(&nets[1]), vec!["39:U3/D-"]);
        let lonely: Vec<(String, String)> = port_report(&sheet, &defs).lonely_contacts.into_iter().map(|l| (l.contact, l.port)).collect();
        assert_eq!(
            lonely,
            vec![("D-".into(), "39:U3".into()), ("D+".into(), "39:U3".into()), ("ID".into(), "OTG1:P1".into())]
        );
    }

    /// When a core joins two port clusters, the contact net takes the base name a cluster already has from an earlier net, and no new number is used for it.
    /// 芯が2つのポートのかたまりを繋ぐと、接点のネットは前のネットで付いた元の名前をそのまま使い、新しい番号は使わない。
    #[test]
    fn a_contact_net_across_two_port_clusters_reuses_the_earlier_base() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let hub = put(&mut sheet, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let otg = put(&mut sheet, Entity::Symbol(port_block("OTG1", 200.0, 100.0, "left", "P1", &["VBUS", "GND", "ID"])));
        let (h, o) = (pin_at(&sheet, hub, "U3"), pin_at(&sheet, otg, "P1"));
        let with_id = |n: u128, mut e: Entity| {
            if let Entity::Wire(w) = &mut e {
                w.id = Uuid::from_u128(n);
            }
            e
        };
        // ハブ側は配線 1 と 3、OTG 側は配線 2。ハブのネットが先に並ぶ
        put(&mut sheet, with_id(1, wire(&[(h.x, h.y), (h.x + 10.0, h.y)])));
        put(&mut sheet, with_id(3, wire(&[(h.x + 10.0, h.y), (h.x + 10.0, h.y + 10.0)])));
        put(&mut sheet, with_id(2, wire(&[(o.x, o.y), (o.x - 10.0, o.y)])));
        let cores = ["VBUS", "GND"]
            .iter()
            .map(|c| CableCore {
                core: (*c).into(),
                end_a: Some(CoreEnd::Pin { part: hub, pin: "U3".into(), index: None, contact: Some((*c).into()) }),
                end_b: Some(CoreEnd::Pin { part: otg, pin: "P1".into(), index: None, contact: Some((*c).into()) }),
                ..Default::default()
            })
            .collect();
        put(&mut sheet, Entity::Cable(Cable {
            id: Uuid::new_v4(), reference: "W1".into(), part_no: String::new(), core_count: 2, sq: 0.0,
            points: Vec::new(), cores, shield: None, length_m: None, run: vec![Point::new(130.0, 120.0), Point::new(170.0, 120.0)],
            device: None,
        }));
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        let names: Vec<&str> = nets.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, vec!["N001.D-", "N001.D+", "N001.GND", "N001.VBUS", "N002.ID"]);
        assert_eq!(pins_of(&nets[3]), vec!["39:U3/VBUS", "OTG1:P1/VBUS"]);
    }

    /// A net pin prints as REF:PIN, with /CONTACT added when it carries a port contact.
    /// ネットのピンは「参照記号:ピン」と書き、ポートの接点を運ぶなら「/接点」を添える。
    #[test]
    fn a_net_pin_prints_with_its_contact() {
        let mut p = NetPin { reference: "39".into(), entity_id: Uuid::nil(), pin: "U3".into(), contact: None, terminal: None };
        assert_eq!(p.to_string(), "39:U3");
        p.contact = Some("VBUS".into());
        assert_eq!(p.to_string(), "39:U3/VBUS");
    }

    /// Wires drawn to the off-grid connection points of a free-pin symbol connect: two wires ending on its two points 3.3 mm apart give two separate nets, each with that symbol's pin.
    /// free_pins のシンボルのグリッド外の接続点へ引いた配線はつながる: 3.3mm 離れた2つの接続点に終わる2本の配線は、それぞれそのシンボルのピンを持つ別々のネットになる。
    #[test]
    fn wires_connect_to_off_grid_pins_of_a_free_pin_symbol() {
        use crate::symbol::{PinDef, PinDir, Primitive, SymbolDef};
        let def = SymbolDef {
            id: "user_free_conn".into(),
            name: "Free connector".into(),
            name_ja: "自由ピンのコネクタ".into(),
            category: "user".into(),
            ref_prefix: "CN".into(),
            keywords: vec![],
            primitives: vec![Primitive::Rect { p1: Point::new(-1.95, -2.0), p2: Point::new(1.95, 5.3), filled: false }],
            pins: vec![
                PinDef { number: "1".into(), name: String::new(), at: Point::new(-1.95, 0.0), dir: PinDir::Left, contacts: vec![] },
                PinDef { number: "2".into(), name: String::new(), at: Point::new(-1.95, 3.3), dir: PinDir::Left, contacts: vec![] },
            ],
            text_slots: vec![],
            free_pins: true,
            net: None,
            net_from_value: false,
            through: false,
            sim: None,
        };
        let mut sheet = Sheet::new("S", crate::model::PaperSize::A3, crate::model::Orientation::Landscape);
        let inst = Entity::Symbol(crate::model::SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: def.id.clone(),
            at: Point::new(120.65, 63.1),
            rotation: 0,
            mirror: false,
            reference: "CN9".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        sheet.entities.insert(inst.id(), inst);
        for y in [63.1, 66.4] {
            let w = Entity::Wire(Wire {
                id: Uuid::new_v4(),
                points: vec![Point::new(60.0, y), Point::new(118.7, y)],
                color: String::new(),
                sq: 0.0,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: None,
                dashed: false,
                weight_mm: None,
                net_fixed: false,
                number: None,
                net_name: None,
            });
            sheet.entities.insert(w.id(), w);
        }
        let nets = extract_netlist(&sheet, std::slice::from_ref(&def));
        let with_pins: Vec<Vec<String>> = nets
            .iter()
            .map(|n| n.pins.iter().map(|p| format!("{}.{}", p.reference, p.pin)).collect::<Vec<_>>())
            .filter(|p| !p.is_empty())
            .collect();
        assert_eq!(with_pins.len(), 2, "{nets:?}");
        assert!(with_pins.contains(&vec!["CN9.1".to_string()]) && with_pins.contains(&vec!["CN9.2".to_string()]), "{with_pins:?}");
    }

    fn net_symbol_def(net: Option<&str>) -> crate::symbol::SymbolDef {
        use crate::symbol::{PinDef, PinDir, Primitive, SymbolDef};
        SymbolDef {
            id: "user_ground_mark".into(),
            name: "Ground mark".into(),
            name_ja: "接地の印".into(),
            category: "user".into(),
            ref_prefix: "GND".into(),
            keywords: vec![],
            primitives: vec![Primitive::Line { pts: vec![Point::new(-2.5, 0.0), Point::new(2.5, 0.0)] }],
            pins: vec![PinDef { number: "1".into(), name: String::new(), at: Point::new(0.0, 0.0), dir: PinDir::Up, contacts: vec![] }],
            text_slots: vec![],
            free_pins: false,
            net: net.map(str::to_string),
            net_from_value: false,
            through: false,
            sim: None,
        }
    }

    fn net_symbol_sheet(with_label: bool) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        // R1 のピン2 と R2 のピン2 から、それぞれ接地の印へ下ろす。2つの印の間に配線は無い
        let mut entities = vec![
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 100.0, 100.0),
            symbol("user_ground_mark", "", 120.0, 60.0),
            symbol("user_ground_mark", "", 120.0, 110.0),
            wire(&[(107.5, 50.0), (120.0, 50.0), (120.0, 60.0)]),
            wire(&[(107.5, 100.0), (120.0, 100.0), (120.0, 110.0)]),
        ];
        if with_label {
            entities.push(symbol("resistor", "R3", 100.0, 150.0));
            entities.push(wire(&[(107.5, 150.0), (130.0, 150.0)]));
            entities.push(Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(130.0, 150.0), name: "GND".into(), rotation: 0, attrs: Default::default() }));
        }
        for e in entities {
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    fn net_of<'a>(nets: &'a [Net], pin: &str) -> &'a Net {
        nets.iter().find(|n| n.pins.iter().any(|p| format!("{}:{}", p.reference, p.pin) == pin)).expect("net with the pin")
    }

    /// Symbols whose definition carries a net name (a ground mark) join their pins into one net of that name even with no wire between them.
    /// 定義がネット名を持つシンボル (接地の印) は、間に配線が無くても、そのピンどうしをその名前の1つのネットにまとめる。
    #[test]
    fn symbols_with_a_net_name_join_into_one_net() {
        let mut symbols = builtin_symbols();
        symbols.push(net_symbol_def(Some("GND")));
        let nets = extract_netlist(&net_symbol_sheet(false), &symbols);
        let net = net_of(&nets, "R1:2");
        assert!(net.pins.iter().any(|p| p.reference == "R2" && p.pin == "2"), "{net:?}");
        assert_eq!(net.name, "GND");
        assert_eq!(net.label.as_deref(), Some("GND"));
    }

    /// Without a net name the same marks stay separate: each wire is its own net.
    /// ネット名が無ければ、同じ印でもつながらない: 配線ごとに別のネットになる。
    #[test]
    fn symbols_without_a_net_name_stay_separate() {
        for net in [None, Some("   ")] {
            let mut symbols = builtin_symbols();
            symbols.push(net_symbol_def(net));
            let nets = extract_netlist(&net_symbol_sheet(false), &symbols);
            let n = net_of(&nets, "R1:2");
            assert!(!n.pins.iter().any(|p| p.reference == "R2"), "{n:?}");
            assert_eq!(n.label, None);
        }
    }

    /// A symbol's net name also joins a plain net label of the same name placed elsewhere.
    /// シンボルのネット名は、離れた場所に置いた同じ名前のネットラベルともつながる。
    #[test]
    fn a_symbol_net_name_joins_a_label_of_the_same_name() {
        let mut symbols = builtin_symbols();
        symbols.push(net_symbol_def(Some("GND")));
        let nets = extract_netlist(&net_symbol_sheet(true), &symbols);
        let net = net_of(&nets, "R3:2");
        assert!(net.pins.iter().any(|p| p.reference == "R1") && net.pins.iter().any(|p| p.reference == "R2"), "{net:?}");
        assert_eq!(net.name, "GND");
    }

    fn with_value(mut e: Entity, value: &str) -> Entity {
        if let Entity::Symbol(s) = &mut e {
            s.value = value.into();
        }
        e
    }

    /// R1 and R2 each hang from a power rail mark with the given value (no wire between the marks); R3 is tied to a net label named `label_name` when given.
    fn rail_sheet(v1: &str, v2: &str, label_name: Option<&str>) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mut entities = vec![
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 100.0, 100.0),
            with_value(symbol("power_rail", "", 120.0, 60.0), v1),
            with_value(symbol("power_rail", "", 120.0, 110.0), v2),
            wire(&[(107.5, 50.0), (120.0, 50.0), (120.0, 60.0)]),
            wire(&[(107.5, 100.0), (120.0, 100.0), (120.0, 110.0)]),
        ];
        if let Some(name) = label_name {
            entities.push(symbol("resistor", "R3", 100.0, 150.0));
            entities.push(wire(&[(107.5, 150.0), (130.0, 150.0)]));
            entities.push(Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(130.0, 150.0), name: name.into(), rotation: 0, attrs: Default::default() }));
        }
        for e in entities {
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    /// Two power rail marks with the same value join into one net named after that value, with no wire between them.
    /// 同じ値の電源の印が2つあれば、間に配線が無くても、その値の名前の1つのネットにまとまる。
    #[test]
    fn two_power_rails_with_the_same_value_join_into_one_net() {
        let nets = extract_netlist(&rail_sheet("V24", "V24", None), &builtin_symbols());
        let net = net_of(&nets, "R1:2");
        assert!(net.pins.iter().any(|p| p.reference == "R2" && p.pin == "2"), "{net:?}");
        assert_eq!(net.name, "V24");
    }

    /// Power rails with different values stay separate nets, each named by its own value.
    /// 値の違う電源の印どうしはつながらず、それぞれの値の名前の別のネットになる。
    #[test]
    fn power_rails_with_different_values_stay_separate() {
        let nets = extract_netlist(&rail_sheet("V24", "V5", None), &builtin_symbols());
        let a = net_of(&nets, "R1:2");
        assert!(!a.pins.iter().any(|p| p.reference == "R2"), "{a:?}");
        assert_eq!(a.name, "V24");
        assert_eq!(net_of(&nets, "R2:2").name, "V5");
    }

    /// A power rail with a blank value has no net name: it joins nothing, and a value of only spaces counts as blank.
    /// 値が空の電源の印はネット名を持たず、何ともつながらない。空白だけの値も空とみなす。
    #[test]
    fn a_power_rail_with_a_blank_value_joins_nothing() {
        for blank in ["", "   "] {
            let nets = extract_netlist(&rail_sheet(blank, blank, None), &builtin_symbols());
            let a = net_of(&nets, "R1:2");
            assert!(!a.pins.iter().any(|p| p.reference == "R2"), "{a:?}");
            assert_eq!(a.label, None);
        }
    }

    /// A power rail joins a net label of the same name and a fixed-net mark of the same name into one net.
    /// 電源の印は、同じ名前のネットラベルとも、同じ名前を固定で持つ印とも、1つのネットにまとまる。
    #[test]
    fn a_power_rail_joins_a_label_and_a_fixed_net_mark_of_the_same_name() {
        let nets = extract_netlist(&rail_sheet("V24", "V24", Some("V24")), &builtin_symbols());
        let net = net_of(&nets, "R3:2");
        assert!(net.pins.iter().any(|p| p.reference == "R1") && net.pins.iter().any(|p| p.reference == "R2"), "{net:?}");
        // 固定の名前の印 (GND の印の定義に V24 を持たせる) とも同じネット
        let mut symbols = builtin_symbols();
        let mut mark = net_symbol_def(Some("V24"));
        mark.id = "user_v24_mark".into();
        symbols.push(mark);
        let mut sheet = rail_sheet("V24", "V5", None);
        let m = symbol("user_v24_mark", "", 120.0, 110.0);
        // R2 の下の印を、値 V5 の印から固定名 V24 の印へ付け替える
        let rail2 = sheet.entities.values().find(|e| matches!(e, Entity::Symbol(s) if s.value == "V5")).map(|e| e.id()).unwrap();
        sheet.entities.remove(&rail2);
        sheet.entities.insert(m.id(), m);
        let nets = extract_netlist(&sheet, &symbols);
        let net = net_of(&nets, "R1:2");
        assert!(net.pins.iter().any(|p| p.reference == "R2" && p.pin == "2"), "{net:?}");
    }

    /// A connector contact on a wire is a pass-through: the wires on its left and right are one net, and the net lists the contact once under its designator and pole.
    /// 配線の途中のコネクタ接点は素通しで、左右の配線は1つのネットになり、ネットには接点が参照記号とピン1つ分だけ載る。
    #[test]
    fn a_connector_contact_passes_the_wire_through_and_is_listed_once() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        // R1 のピン2 (107.5,50) — 接点 J7 (原点120,50: ピンは117.5 と 122.5) — R2 のピン1 (142.5,50 は 150 に置く)
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            with_value(symbol("connector_contact", "J7", 120.0, 50.0), "3"),
            symbol("resistor", "R2", 150.0, 50.0),
            wire(&[(107.5, 50.0), (117.5, 50.0)]),
            wire(&[(122.5, 50.0), (142.5, 50.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let net = net_of(&nets, "R1:2");
        assert!(net.pins.iter().any(|p| p.reference == "R2" && p.pin == "1"), "{net:?}");
        let contacts: Vec<_> = net.pins.iter().filter(|p| p.reference == "J7").collect();
        assert_eq!(contacts.len(), 1, "{net:?}");
        assert_eq!(contacts[0].pin, "3");
    }

    /// Two contacts of one connector on different nets are listed by their poles, so the netlist shows J7:2 on one net and J7:5 on the other instead of J7:1 twice.
    /// 同じコネクタの2つの接点が別々のネットにあるとき、ネットリストは極の番号で J7:2 と J7:5 のように区別して載せ、J7:1 が2つ並ぶことはない。
    #[test]
    fn two_contacts_of_one_connector_are_listed_by_their_poles() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            with_value(symbol("connector_contact", "J7", 120.0, 50.0), "2"),
            symbol("resistor", "R2", 150.0, 50.0),
            wire(&[(107.5, 50.0), (117.5, 50.0)]),
            wire(&[(122.5, 50.0), (142.5, 50.0)]),
            symbol("resistor", "R3", 100.0, 100.0),
            with_value(symbol("connector_contact", "J7", 120.0, 100.0), "5"),
            symbol("resistor", "R4", 150.0, 100.0),
            wire(&[(107.5, 100.0), (117.5, 100.0)]),
            wire(&[(122.5, 100.0), (142.5, 100.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let upper = net_of(&nets, "R1:2");
        let lower = net_of(&nets, "R3:2");
        let keys = |n: &Net| n.pins.iter().filter(|p| p.reference == "J7").map(|p| p.pin.clone()).collect::<Vec<_>>();
        assert_eq!(keys(upper), ["2"], "{upper:?}");
        assert_eq!(keys(lower), ["5"], "{lower:?}");
    }

    /// A contact whose value is empty or only spaces keeps the pin key 1, as before.
    /// 値が空 (または空白だけ) の接点は、これまでどおりピンの鍵が 1 のままになる。
    #[test]
    fn a_contact_without_a_pole_keeps_the_key_one() {
        for value in ["", "   "] {
            let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
            for e in [
                symbol("resistor", "R1", 100.0, 50.0),
                with_value(symbol("connector_contact", "J7", 120.0, 50.0), value),
                wire(&[(107.5, 50.0), (117.5, 50.0)]),
            ] {
                sheet.entities.insert(e.id(), e);
            }
            let nets = extract_netlist(&sheet, &builtin_symbols());
            let net = net_of(&nets, "R1:2");
            assert!(net.pins.iter().any(|p| p.reference == "J7" && p.pin == "1"), "{value:?}: {net:?}");
        }
    }

    /// The pole is written with the spaces around it removed, so " 5 " and "5" are the same pole.
    /// 極の番号は前後の空白を除いて使うので、「 5 」と「5」は同じ極になる。
    #[test]
    fn spaces_around_a_pole_are_ignored() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            with_value(symbol("connector_contact", "J7", 120.0, 50.0), " 5 "),
            wire(&[(107.5, 50.0), (117.5, 50.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let net = net_of(&nets, "R1:2");
        assert!(net.pins.iter().any(|p| p.reference == "J7" && p.pin == "5"), "{net:?}");
    }

    /// Every pin of a rotated two-pin symbol with a net name joins that net at its rotated position.
    /// 回転して置いた2ピンのネット名付きシンボルは、回転後の位置にあるどちらのピンもその名前のネットにつながる。
    #[test]
    fn a_rotated_two_pin_net_symbol_joins_both_pins() {
        use crate::symbol::{PinDef, PinDir};
        let mut def = net_symbol_def(Some("GND"));
        def.pins = vec![
            PinDef { number: "1".into(), name: String::new(), at: Point::new(-5.0, 0.0), dir: PinDir::Left, contacts: vec![] },
            PinDef { number: "2".into(), name: String::new(), at: Point::new(5.0, 0.0), dir: PinDir::Right, contacts: vec![] },
        ];
        let mut symbols = builtin_symbols();
        symbols.push(def);
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        // 90度回転で、ピンは (130,45) と (130,55) に来る (回転しなければ (125,50) と (135,50))
        let mut mark = symbol("user_ground_mark", "", 130.0, 50.0);
        if let Entity::Symbol(s) = &mut mark {
            s.rotation = 90;
        }
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 100.0, 100.0),
            mark,
            wire(&[(107.5, 50.0), (120.0, 50.0), (120.0, 45.0), (130.0, 45.0)]),
            wire(&[(107.5, 100.0), (130.0, 100.0), (130.0, 55.0)]),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &symbols);
        let net = net_of(&nets, "R1:2");
        assert_eq!(net.name, "GND", "{net:?}");
        assert!(net.pins.iter().any(|p| p.reference == "R2" && p.pin == "2"), "{net:?}");
        assert!(net.pins.iter().filter(|p| p.reference.is_empty()).count() == 2, "{net:?}");
    }

    /// A net-name symbol that touches no wire does not pull any other part's pin into a net.
    /// どの配線にも触れていないネット名付きシンボルは、ほかの部品のピンをネットへ引き込まない。
    #[test]
    fn a_lone_net_symbol_joins_no_other_part() {
        let mut symbols = builtin_symbols();
        symbols.push(net_symbol_def(Some("GND")));
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mark = symbol("user_ground_mark", "", 200.0, 150.0);
        let mark_id = mark.id();
        for e in [symbol("resistor", "R1", 100.0, 50.0), wire(&[(107.5, 50.0), (120.0, 50.0)]), mark] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &symbols);
        for net in &nets {
            if net.pins.iter().any(|p| p.entity_id == mark_id) {
                assert!(net.pins.iter().all(|p| p.entity_id == mark_id), "{net:?}");
            } else {
                assert_ne!(net.label.as_deref(), Some("GND"), "{net:?}");
            }
        }
    }

    /// A plain wire labelled J7.2 on a sheet that also has a port labelled J7 stays an ordinary net named J7.2 when the port has no contact 2, and the port's nets do not take its pins.
    /// J7 というラベルのポートがあるシートでも、ポートに接点2が無ければ、普通の配線の J7.2 ラベルは J7.2 という普通のネットのままで、ポートのネットにその配線のピンは入らない。
    #[test]
    fn a_dotted_label_with_no_matching_contact_is_an_ordinary_net_name() {
        let (mut sheet, hub, ..) = usb_link();
        let h = pin_at(&sheet, hub, "U3");
        put(&mut sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(h.x + 10.0, h.y), name: "J7".into(), rotation: 0, attrs: Default::default() }));
        let r1 = put(&mut sheet, symbol("resistor", "R1", 150.0, 150.0));
        let r = pin_at(&sheet, r1, "1");
        put(&mut sheet, wire(&[(r.x, r.y), (r.x - 20.0, r.y)]));
        put(&mut sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(r.x - 20.0, r.y), name: "J7.2".into(), rotation: 0, attrs: Default::default() }));
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        let plain = nets.iter().find(|n| n.name == "J7.2").expect("普通のネット J7.2");
        assert_eq!(pins_of(plain), vec!["R1:1"]);
        assert_eq!(plain.contact, None);
        assert!(plain.contact_labels.is_empty());
        assert!(nets.iter().filter(|n| n.contact.is_some()).all(|n| !pins_of(n).contains(&"R1:1".to_string())));
    }

    /// When the port labelled J7 does have a contact named 2, a plain wire labelled J7.2 taps that contact and joins its net.
    /// J7 というラベルのポートに接点「2」があれば、普通の配線の J7.2 ラベルはその接点に繋がり、接点のネットに入る。
    #[test]
    fn a_dotted_label_on_a_real_port_net_still_taps_the_contact() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let hub = put(&mut sheet, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &["1", "2"])));
        let h = pin_at(&sheet, hub, "U3");
        put(&mut sheet, wire(&[(h.x, h.y), (h.x + 20.0, h.y)]));
        put(&mut sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(h.x + 20.0, h.y), name: "J7".into(), rotation: 0, attrs: Default::default() }));
        let r1 = put(&mut sheet, symbol("resistor", "R1", 150.0, 150.0));
        let r = pin_at(&sheet, r1, "1");
        put(&mut sheet, wire(&[(r.x, r.y), (r.x - 20.0, r.y)]));
        put(&mut sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(r.x - 20.0, r.y), name: "J7.2".into(), rotation: 0, attrs: Default::default() }));
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        let tapped = nets.iter().find(|n| n.name == "J7.2").expect("接点2のネット");
        assert_eq!(pins_of(tapped), vec!["39:U3/2", "R1:1"]);
        let other = nets.iter().find(|n| n.name == "J7.1").expect("接点1のネット");
        assert_eq!(pins_of(other), vec!["39:U3/1"]);
    }

    /// A block whose only pins have no numbers joins nets under the pin names, so a wire to such a pin is a named net pin and not an unconnected one.
    /// 番号のあるピンが1つも無いブロックは、ピン名でネットに参加する。そのピンへ届いた配線は、名前のついたネットのピンになり、未接続にはならない。
    #[test]
    fn unnumbered_block_pins_join_nets_under_their_names() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let block = crate::block::test_block("CTRL1", "", 100.0, 50.0, r#"{"left":[{"name":"EN"}],"right":[{"name":"OUT"}]}"#);
        // 右ピンの位置はブロックの定義から読む。R1のピン1 (x=142.5) へ配線
        let Entity::Symbol(inst) = &block else { unreachable!() };
        let out = crate::block::block_symbol(&inst.attrs).unwrap().pins.iter().find(|p| p.number == "OUT").unwrap().at;
        for e in [block, symbol("resistor", "R1", 150.0, 50.0), wire(&[(100.0 + out.x, 50.0 + out.y), (142.5, 50.0)])] {
            sheet.entities.insert(e.id(), e);
        }
        let nets = extract_netlist(&sheet, &crate::symbol::sheet_symbol_defs(&sheet));
        let net = nets.iter().find(|n| n.pins.len() == 2).expect("接続ネット");
        let mut refs: Vec<_> = net.pins.iter().map(|p| format!("{}:{}", p.reference, p.pin)).collect();
        refs.sort();
        assert_eq!(refs, vec!["CTRL1:OUT", "R1:1"]);
    }

    /// 3極端子台 TB1 の端子 `a` と `b` の内部側に、抵抗 R1・R2 を配線したシート。
    fn jumpered_sheet(attrs: &[(&str, &str)], a: &str, b: &str) -> (Sheet, EntityId) {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mut tb = symbol("terminal_block_3p", "TB1", 100.0, 50.0);
        let Entity::Symbol(inst) = &mut tb else { unreachable!() };
        inst.attrs = attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let tb_id = inst.id;
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let pins = pin_positions(inst, &def);
        sheet.entities.insert(tb_id, tb);
        for (reference, no) in [("R1", a), ("R2", b)] {
            let at = pins
                .iter()
                .filter(|(n, _)| n == no)
                .map(|(_, p)| *p)
                .min_by(|p, q| p.x.total_cmp(&q.x))
                .unwrap();
            for e in [
                symbol("resistor", reference, at.x - 27.5, at.y),
                wire(&[(at.x - 20.0, at.y), (at.x, at.y)]),
            ] {
                sheet.entities.insert(e.id(), e);
            }
        }
        (sheet, tb_id)
    }

    fn pin_sets(sheet: &Sheet) -> Vec<Vec<String>> {
        let mut sets: Vec<Vec<String>> = extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet))
            .iter()
            .map(|n| n.pins.iter().map(|p| p.to_string()).collect())
            .collect();
        sets.sort();
        sets
    }

    /// A jumper between two terminals of a terminal block joins the wires on both terminals into one net.
    /// 端子台の2つの端子に渡りを入れると、両方の端子の配線が1つのネットになる。
    #[test]
    fn a_terminal_jumper_joins_the_two_terminals_into_one_net() {
        let (sheet, _) = jumpered_sheet(&[], "1", "2");
        assert_eq!(pin_sets(&sheet), vec![vec!["R1:2", "TB1:1"], vec!["R2:2", "TB1:2"]]);
        let (sheet, _) = jumpered_sheet(&[("jumpers", "1-2")], "1", "2");
        assert_eq!(pin_sets(&sheet), vec![vec!["R1:2", "R2:2", "TB1:1", "TB1:2"]]);
    }

    /// A jumper written with renumbered terminal numbers joins those terminals.
    /// 端子番号を振り直した端子台では、振り直した番号で書いた渡りが効く。
    #[test]
    fn a_jumper_on_renumbered_terminals_joins_them() {
        let (sheet, _) = jumpered_sheet(&[("terminal_numbers", "11,12,13"), ("jumpers", "11-12")], "1", "2");
        assert_eq!(pin_sets(&sheet), vec![vec!["R1:2", "R2:2", "TB1:1", "TB1:2"]]);
    }

    /// A jumper between terminals that are not next to each other joins them.
    /// 隣り合わない端子の渡りも、その2つの端子をつなぐ。
    #[test]
    fn a_jumper_between_distant_terminals_joins_them() {
        let (sheet, _) = jumpered_sheet(&[("jumpers", "1-3")], "1", "3");
        assert_eq!(pin_sets(&sheet), vec![vec!["R1:2", "R2:2", "TB1:1", "TB1:3"]]);
    }

    /// A jumper to a terminal the block does not have joins nothing.
    /// 端子台に無い端子を指す渡りは、何もつながない。
    #[test]
    fn a_jumper_to_a_missing_terminal_joins_nothing() {
        let (sheet, _) = jumpered_sheet(&[("jumpers", "1-9")], "1", "3");
        assert_eq!(pin_sets(&sheet), vec![vec!["R1:2", "TB1:1"], vec!["R2:2", "TB1:3"]]);
    }

    /// The list of jumpers on a sheet names the terminal block and the two terminals each jumper shorts.
    /// シートの渡りの一覧には、端子台と、渡りでつながる2つの端子が並ぶ。
    #[test]
    fn jumper_links_list_the_shorted_terminals() {
        let (sheet, tb_id) = jumpered_sheet(&[("terminal_numbers", "11,12,13"), ("jumpers", "11-12")], "1", "2");
        assert_eq!(
            terminal_jumper_links(&sheet, &crate::symbol::sheet_symbol_defs(&sheet)),
            vec![JumperLink { entity_id: tb_id, reference: "TB1".into(), pin_a: "1".into(), pin_b: "2".into() }]
        );
    }

    /// 2本の独立した配線の左端に、それぞれネットラベルを置いたシート。
    fn two_labelled_wires(a: &str, b: &str) -> Vec<Net> {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for (name, y) in [(a, 50.0), (b, 70.0)] {
            let label = Entity::NetLabel(NetLabel {
                id: Uuid::new_v4(),
                at: Point::new(10.0, y),
                name: name.into(),
                rotation: 0,
                attrs: Default::default(),
            });
            for e in [wire(&[(10.0, y), (40.0, y)]), label] {
                sheet.entities.insert(e.id(), e);
            }
        }
        extract_netlist(&sheet, &builtin_symbols())
    }

    /// Spaces before or after a net label name are ignored, so "P24 " and "P24" are the same net.
    /// ネットラベル名の前後の空白は無視するので、「P24 」と「P24」は同じネットになる。
    #[test]
    fn net_label_names_ignore_surrounding_spaces() {
        let nets = two_labelled_wires("P24 ", "P24");
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].name, "P24");
        assert_eq!(nets[0].label.as_deref(), Some("P24"));
    }

    /// Net labels with a blank name neither join wires nor name a net.
    /// 名前が空白だけのネットラベルは、配線をつながず、ネットの名前にもならない。
    #[test]
    fn blank_net_labels_are_ignored() {
        let nets = two_labelled_wires("  ", "  ");
        let mut names: Vec<&str> = nets.iter().map(|n| n.name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["N001", "N002"]);
        assert!(nets.iter().all(|n| n.label.is_none()));
    }

    /// つながった2本の配線に、それぞれ線番を書いたシート。
    fn joined_wires(a: &str, b: &str) -> (Sheet, Vec<EntityId>) {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mut ids = Vec::new();
        for (no, x0, x1) in [(a, 10.0, 40.0), (b, 40.0, 70.0)] {
            let mut e = wire(&[(x0, 50.0), (x1, 50.0)]);
            let Entity::Wire(w) = &mut e else { unreachable!() };
            w.net = Some(no.into());
            ids.push(w.id);
            sheet.entities.insert(e.id(), e);
        }
        ids.sort();
        (sheet, ids)
    }

    fn joined_wire_no(a: &str, b: &str) -> Option<String> {
        extract_netlist(&joined_wires(a, b).0, &builtin_symbols())[0].wire_no.clone()
    }

    /// When wires with different numbers are joined, the numerically smaller number is used ("9" before "10", "W9" before "W10").
    /// 線番の違う配線がつながると、数として小さい番号が使われる (「10」より「9」、「W10」より「W9」)。
    #[test]
    fn the_numerically_smaller_wire_number_wins() {
        assert_eq!(joined_wire_no("9", "10").as_deref(), Some("9"));
        assert_eq!(joined_wire_no("10", "9").as_deref(), Some("9"));
        assert_eq!(joined_wire_no("W10", "W9").as_deref(), Some("W9"));
    }

    /// A hand-written name wins over a plain number when wires are joined.
    /// 配線がつながるとき、手書きの名前は数字だけの線番より優先される。
    #[test]
    fn a_hand_written_wire_name_wins_over_a_number() {
        assert_eq!(joined_wire_no("5", "A1").as_deref(), Some("A1"));
    }

    /// A net that has two different wire numbers written on it is reported, with the number that is used listed first.
    /// 1つのネットに2種類の線番があると報告され、使われる線番が先頭に並ぶ。
    #[test]
    fn a_net_with_two_wire_numbers_is_reported() {
        let (sheet, ids) = joined_wires("10", "9");
        assert_eq!(
            wire_number_conflicts(&sheet, &builtin_symbols()),
            vec![WireNumberConflict {
                net_name: "9".into(),
                chosen: "9".into(),
                numbers: vec!["9".into(), "10".into()],
                wire_ids: ids,
            }]
        );
    }

    /// A net whose wires all carry the same number is not reported.
    /// 配線の線番がすべて同じネットは、報告されない。
    #[test]
    fn a_net_with_one_wire_number_is_not_reported() {
        let (sheet, _) = joined_wires("9", " 9 ");
        assert!(wire_number_conflicts(&sheet, &builtin_symbols()).is_empty());
    }

    /// A jumper between two levels of one pole of a multi-level terminal block joins those two terminals into one net.
    /// 多段端子台の同じ極の段と段に渡りを入れると、その2つの端子が1つのネットになる。
    #[test]
    fn a_jumper_between_levels_joins_the_two_terminals() {
        let nets = |jumpers: &str| {
            let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
            let mut tb = symbol("terminal_block_2p_2l", "TB1", 100.0, 50.0);
            let Entity::Symbol(inst) = &mut tb else { unreachable!() };
            inst.attrs.insert("jumpers".into(), jumpers.into());
            let def = crate::symbol::resolve_symbol("terminal_block_2p_2l").unwrap();
            let pins = pin_positions(inst, &def);
            let xs = |no: &str| pins.iter().filter(|(n, _)| n == no).map(|(_, p)| *p).collect::<Vec<_>>();
            let a = xs("1a").into_iter().min_by(|p, q| p.x.total_cmp(&q.x)).unwrap();
            let b = xs("1b").into_iter().max_by(|p, q| p.x.total_cmp(&q.x)).unwrap();
            for e in [tb, wire(&[(a.x - 20.0, a.y), (a.x, a.y)]), wire(&[(b.x, b.y), (b.x + 20.0, b.y)])] {
                sheet.entities.insert(e.id(), e);
            }
            pin_sets(&sheet)
        };
        assert_eq!(nets(""), vec![vec!["TB1:1a"], vec!["TB1:1b"]]);
        assert_eq!(nets("1a-1b"), vec![vec!["TB1:1a", "TB1:1b"]]);
    }

    /// ピンを "R1:2" の形にして、ネットごとに並べた一覧。
    fn stacked_sets(nets: &[Net]) -> Vec<Vec<String>> {
        let mut sets: Vec<Vec<String>> = nets.iter().map(|n| n.pins.iter().map(|p| p.to_string()).collect()).collect();
        sets.sort();
        sets
    }

    fn stacked_sheet(entities: impl IntoIterator<Item = Entity>) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for e in entities {
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    /// Two pins placed on exactly the same point are connected, even without a wire.
    /// 2つのピンをまったく同じ位置に重ねると、配線が無くてもつながります。
    #[test]
    fn two_pins_on_one_point_form_one_net() {
        // R1のピン2とR2のピン1はどちらも (107.5, 50)
        let sheet = stacked_sheet([symbol("resistor", "R1", 100.0, 50.0), symbol("resistor", "R2", 115.0, 50.0)]);
        let nets = extract_netlist(&sheet, &builtin_symbols());
        assert_eq!(stacked_sets(&nets), vec![vec!["R1:2", "R2:1"]]);
        assert!(nets[0].wire_ids.is_empty());
    }

    /// Three pins stacked on one point form a single net.
    /// 3つのピンが同じ位置に重なると、1つのネットになります。
    #[test]
    fn three_pins_on_one_point_form_one_net() {
        let mut down = symbol("resistor", "R3", 107.5, 57.5);
        let Entity::Symbol(s) = &mut down else { unreachable!() };
        s.rotation = 90;
        let sheet = stacked_sheet([symbol("resistor", "R1", 100.0, 50.0), symbol("resistor", "R2", 115.0, 50.0), down]);
        let nets = extract_netlist(&sheet, &builtin_symbols());
        assert_eq!(stacked_sets(&nets), vec![vec!["R1:2", "R2:1", "R3:1"]]);
    }

    /// A wire that reaches two stacked pins joins its far end to both of them.
    /// 重なった2つのピンに配線をつなぐと、配線の先のピンも同じネットになります。
    #[test]
    fn a_wire_to_stacked_pins_joins_one_net() {
        let sheet = stacked_sheet([
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 115.0, 50.0),
            symbol("resistor", "R3", 150.0, 50.0),
            wire(&[(107.5, 50.0), (107.5, 60.0), (142.5, 60.0), (142.5, 50.0)]),
        ]);
        let nets = extract_netlist(&sheet, &builtin_symbols());
        assert_eq!(stacked_sets(&nets), vec![vec!["R1:2", "R2:1", "R3:1"]]);
        assert_eq!(nets[0].wire_ids.len(), 1);
    }

    /// Two different pins of one part that sit on the same point are connected.
    /// 1つの部品の別々のピンが同じ位置にあるときも、つながります。
    #[test]
    fn pins_of_one_symbol_on_one_point_are_connected() {
        let mut symbols = builtin_symbols();
        let def = symbols.iter_mut().find(|d| d.id == "resistor").unwrap();
        def.pins[1].at = def.pins[0].at;
        let sheet = stacked_sheet([symbol("resistor", "R1", 100.0, 50.0)]);
        assert_eq!(stacked_sets(&extract_netlist(&sheet, &symbols)), vec![vec!["R1:1", "R1:2"]]);
    }

    /// Pins that are 2.5 mm apart are not connected without a wire.
    /// 2.5mm離れたピンどうしは、配線が無ければつながりません。
    #[test]
    fn pins_one_grid_apart_are_not_connected() {
        let sheet = stacked_sheet([symbol("resistor", "R1", 100.0, 50.0), symbol("resistor", "R2", 117.5, 50.0)]);
        assert!(extract_netlist(&sheet, &builtin_symbols()).is_empty());
    }

    /// A net made only of stacked pins is numbered after the wired nets, so their automatic names do not change.
    /// ピンを重ねただけのネットの自動名は配線のあるネットの後ろになり、配線のあるネットの名前は変わりません。
    #[test]
    fn a_stacked_pin_net_is_named_after_the_wired_nets() {
        let sheet = stacked_sheet([
            symbol("resistor", "R1", 100.0, 50.0),
            symbol("resistor", "R2", 115.0, 50.0),
            wire(&[(0.0, 10.0), (20.0, 10.0)]),
        ]);
        let nets = extract_netlist(&sheet, &builtin_symbols());
        let names: Vec<(&str, usize)> = nets.iter().map(|n| (n.name.as_str(), n.pins.len())).collect();
        assert_eq!(names, vec![("N001", 0), ("N002", 2)]);
    }

    /// A net label placed on stacked pins gives the net its name.
    /// 重ねたピンの位置にネットラベルを置くと、そのネットの名前になります。
    #[test]
    fn a_label_on_stacked_pins_names_the_net() {
        let label = Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(107.5, 50.0), name: "P24".into(), rotation: 0, attrs: Default::default() });
        let sheet = stacked_sheet([symbol("resistor", "R1", 100.0, 50.0), symbol("resistor", "R2", 115.0, 50.0), label]);
        let nets = extract_netlist(&sheet, &builtin_symbols());
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].name, "P24");
    }

    /// Stacked pins give the same pins per net as the same drawing with a zero-length wire, in every kind of netlist.
    /// ピンを重ねた図面は、長さ0の配線を置いた図面と同じつながりになり、どの方法で調べても変わりません。
    #[test]
    fn stacked_pins_need_no_zero_length_wire() {
        let parts = [symbol("resistor", "R1", 100.0, 50.0), symbol("resistor", "R2", 115.0, 50.0)];
        let bare = stacked_sheet(parts.clone());
        let wired = stacked_sheet(parts.into_iter().chain([wire(&[(107.5, 50.0), (107.5, 50.0)])]));
        let symbols = builtin_symbols();
        let want = vec![vec!["R1:2".to_string(), "R2:1".to_string()]];
        for sheet in [&bare, &wired] {
            assert_eq!(stacked_sets(&extract_netlist(sheet, &symbols)), want);
            assert_eq!(stacked_sets(&extract_wire_nets(sheet, &symbols)), want);
            assert_eq!(stacked_sets(&extract_netlist_without_jumpers(sheet, &symbols)), want);
        }
    }
}

#[cfg(test)]
mod project_tests {
    use super::*;
    use crate::cable::test_support::{aux_sheet, insert, wire};
    use crate::model::*;
    use crate::symbol::sheet_symbol_defs;
    use crate::xref::{extract_netlist_project, xref_table_rows, ProjectNet};
    use uuid::Uuid;

    fn part(sheet: &mut Sheet, symbol_id: &str, reference: &str, x: f64, y: f64, attrs: &[(&str, &str)]) -> EntityId {
        insert(
            sheet,
            Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: symbol_id.into(),
                at: Point::new(x, y),
                rotation: 0,
                mirror: false,
                reference: reference.into(),
                value: String::new(),
                attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            }),
        )
    }

    /// 部品`id`の端子`no`の接続点 (定義順)。
    fn points(sheet: &Sheet, id: EntityId, no: &str) -> Vec<Point> {
        let Some(Entity::Symbol(s)) = sheet.entities.get(&id) else { panic!("シンボル") };
        let defs = sheet_symbol_defs(sheet);
        let def = crate::symbol::DefIndex::new(&defs).get(s).expect("定義");
        pin_positions(s, &def).into_iter().filter(|(n, _)| n == no).map(|(_, p)| p).collect()
    }

    fn label(sheet: &mut Sheet, name: &str, at: Point) {
        insert(sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at, name: name.into(), rotation: 0, attrs: Default::default() }));
    }

    fn two_sheets() -> (Project, Sheet, Sheet) {
        let mut project = Project::new("t");
        project.sheets.clear();
        let sheet = |name: &str| Sheet::new(name, PaperSize::A3, Orientation::Landscape);
        (project, sheet("1"), sheet("2"))
    }

    fn net_named<'a>(nets: &'a [ProjectNet], name: &str) -> &'a ProjectNet {
        nets.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("{name}: {:?}", nets.iter().map(|n| &n.name).collect::<Vec<_>>()))
    }

    fn pins(net: &ProjectNet) -> BTreeSet<String> {
        net.members.iter().flat_map(|m| m.net.pins.iter().map(ToString::to_string)).collect()
    }

    fn set(pins: &[&str]) -> BTreeSet<String> {
        pins.iter().map(ToString::to_string).collect()
    }

    /// Sheet 1: R1 pin 2 is wired to the label X. Sheet 2: the label X sits on R2 pin 1, with no wire.
    fn label_on_a_pin_of_another_sheet() -> Project {
        let (mut project, mut one, mut two) = two_sheets();
        let r1 = part(&mut one, "resistor", "R1", 100.0, 50.0, &[]);
        let at = points(&one, r1, "2")[0];
        insert(&mut one, Entity::Wire(wire(&[(at.x, at.y), (at.x + 20.0, at.y)])));
        label(&mut one, "X", Point::new(at.x + 20.0, at.y));
        let r2 = part(&mut two, "resistor", "R2", 100.0, 50.0, &[]);
        let at = points(&two, r2, "1")[0];
        label(&mut two, "X", at);
        project.sheets = vec![one, two];
        project
    }

    /// A terminal that only has a net label on it, with no wire, belongs to the project net of that name, together with the parts on other sheets.
    /// 配線がなくネットラベルを置いただけの端子は、別のシートの部品と一緒に、その名前のプロジェクト全体のネットに入ります。
    #[test]
    fn a_label_on_an_unwired_pin_joins_the_net_across_sheets() {
        let project = label_on_a_pin_of_another_sheet();
        let nets = extract_netlist_project(&project).nets;
        assert_eq!(nets.len(), 1);
        assert_eq!(pins(net_named(&nets, "X")), set(&["R1:2", "R2:1"]));
    }

    /// The net cross-reference table lists a terminal that only has a net label on it, with its sheet.
    /// ネット所在一覧には、ネットラベルを置いただけの端子も、そのシート番号と一緒に載ります。
    #[test]
    fn the_cross_reference_table_lists_a_pin_that_only_has_a_label() {
        let rows = xref_table_rows(&label_on_a_pin_of_another_sheet());
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0][2].as_str(), rows[0][3].as_str()), ("R1:2, R2:1", "1, 2"));
    }

    /// The wire list follows a label to the terminal on another sheet that only has that label on it.
    /// 電線リストは、ラベルの先にある、別のシートでラベルを置いただけの端子まで辿ります。
    #[test]
    fn the_wire_list_reaches_a_pin_that_only_has_a_label() {
        let rows = crate::reports::wire_list_rows(&label_on_a_pin_of_another_sheet());
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0][1].as_str(), rows[0][2].as_str(), rows[0][4].as_str()), ("R1:2", "R2:1", ""));
    }

    /// A terminal block whose terminals 1 and 2 are jumpered, a wire from R1 to terminal 1 and the label `name` on terminal 2 (no wire).
    fn jumpered_block_with_a_label(sheet: &mut Sheet, name: &str) {
        let tb = part(sheet, "terminal_block_3p", "TB1", 150.0, 100.0, &[("jumpers", "1-2")]);
        let one = points(sheet, tb, "1")[0];
        let r1 = part(sheet, "resistor", "R1", one.x - 40.0, one.y, &[]);
        let from = points(sheet, r1, "2")[0];
        insert(sheet, Entity::Wire(wire(&[(from.x, from.y), (one.x, one.y)])));
        let two = points(sheet, tb, "2")[0];
        label(sheet, name, two);
    }

    /// A net label on a jumpered terminal names the whole jumpered net on the other sheets too, not only on its own sheet.
    /// 渡りでつながった端子に置いたネットラベルは、そのシートだけでなく別のシートに対しても、渡りを含むネット全体の名前になります。
    #[test]
    fn a_label_on_a_jumpered_terminal_joins_across_sheets() {
        let (mut project, mut one, mut two) = two_sheets();
        jumpered_block_with_a_label(&mut one, "P24");
        let l1 = part(&mut two, "lamp", "L1", 100.0, 50.0, &[]);
        let at = points(&two, l1, "1")[0];
        insert(&mut two, Entity::Wire(wire(&[(at.x, at.y), (at.x - 20.0, at.y)])));
        label(&mut two, "P24", Point::new(at.x - 20.0, at.y));
        project.sheets = vec![one, two];
        let nets = extract_netlist_project(&project).nets;
        assert_eq!(pins(net_named(&nets, "P24")), set(&["L1:1", "R1:2", "TB1:1", "TB1:2"]));
    }

    /// Two different labels on one net are reported even when one of them sits on a terminal that no wire reaches.
    /// 1つのネットに違うラベルが2つあれば、片方が配線の届かない端子に置いてあっても指摘します。
    #[test]
    fn a_label_conflict_through_a_jumper_is_reported_for_the_project() {
        let (mut project, mut one, _) = two_sheets();
        jumpered_block_with_a_label(&mut one, "B");
        let from = one.entities.values().find_map(|e| if let Entity::Wire(w) = e { Some(w.points[0]) } else { None }).unwrap();
        label(&mut one, "A", from);
        project.sheets = vec![one];
        let found = crate::verify::verify_project(&project);
        assert!(found.iter().any(|d| d.code == "erc.label_conflict" && d.entity_ids.len() == 2), "{found:?}");
    }

    /// Wire numbers that differ on two sheets are reported when the sheets are joined by a label on a jumpered terminal.
    /// 渡りでつながった端子に置いたラベルでシートがつながるとき、2つのシートで違う線番を指摘します。
    #[test]
    fn wire_numbers_are_compared_through_a_label_on_a_jumpered_terminal() {
        let (mut project, mut one, mut two) = two_sheets();
        jumpered_block_with_a_label(&mut one, "P24");
        let l1 = part(&mut two, "lamp", "L1", 100.0, 50.0, &[]);
        let at = points(&two, l1, "1")[0];
        insert(&mut two, Entity::Wire(wire(&[(at.x, at.y), (at.x - 20.0, at.y)])));
        label(&mut two, "P24", Point::new(at.x - 20.0, at.y));
        for (sheet, no) in [(&mut one, "1"), (&mut two, "2")] {
            for e in sheet.entities.values_mut() {
                if let Entity::Wire(w) = e {
                    w.net = Some(no.into());
                }
            }
        }
        project.sheets = vec![one, two];
        let found = crate::verify::verify_project(&project);
        assert!(found.iter().any(|d| d.code == "wireno.net_has_two" && d.entity_ids.len() == 2), "{found:?}");
    }

    /// A label of a USB port net placed on a jumpered terminal of another sheet gets the warning that the sheets are not connected.
    /// ポートのネットのラベル名を、別のシートの渡りでつながった端子に置くと、シートがつながらないと警告します。
    #[test]
    fn a_port_label_on_a_jumpered_terminal_is_warned() {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let (mut project, mut one, mut two) = two_sheets();
        let hub = insert(&mut one, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let h = pin_at(&one, hub, "U3");
        insert(&mut one, Entity::Wire(wire(&[(h.x, h.y), (h.x + 20.0, h.y)])));
        label(&mut one, "USB_MIC", Point::new(h.x + 20.0, h.y));
        jumpered_block_with_a_label(&mut two, "USB_MIC");
        let second = two.id;
        project.sheets = vec![one, two];
        let found = crate::port::port_label_diagnostics(&project);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].code.as_str(), found[0].sheet_id, found[0].entity_ids.len()), (crate::port::PORT_LABEL_UNSPLIT, second, 1));
    }

    /// Terminals with the same net label are joined even when no wire is drawn on any sheet, and the cross-reference table lists that net.
    /// 同じ名前のネットラベルを置いた端子は、どのシートにも配線がなくてもつながり、クロスリファレンス表にもそのネットが載ります。
    #[test]
    fn labels_join_terminals_across_sheets_without_any_wire() {
        let (mut project, mut one, mut two) = two_sheets();
        for (sheet, reference, no) in [(&mut one, "R1", "2"), (&mut two, "R2", "1")] {
            let id = part(sheet, "resistor", reference, 100.0, 50.0, &[]);
            let at = points(sheet, id, no)[0];
            label(sheet, "X", at);
        }
        project.sheets = vec![one, two];
        let nets = extract_netlist_project(&project).nets;
        assert_eq!(nets.len(), 1);
        assert_eq!(pins(net_named(&nets, "X")), set(&["R1:2", "R2:1"]));
        let rows = xref_table_rows(&project);
        assert_eq!((rows[0][0].as_str(), rows[0][2].as_str(), rows[0][3].as_str()), ("X", "R1:2, R2:1", "1, 2"));
    }

    /// Two terminals of one sheet that have the same net label and no wire form a net; the names of the other nets stay the same.
    /// 1枚のシートで、配線のない2つの端子に同じネットラベルを置くと、1つのネットになります。ほかのネットの名前は変わりません。
    #[test]
    fn labels_join_unwired_terminals_of_one_sheet() {
        let (_, mut sheet, _) = two_sheets();
        for (reference, y) in [("R1", 50.0), ("R2", 80.0)] {
            let id = part(&mut sheet, "resistor", reference, 100.0, y, &[]);
            let at = points(&sheet, id, "1")[0];
            label(&mut sheet, "X", at);
        }
        insert(&mut sheet, Entity::Wire(wire(&[(200.0, 200.0), (220.0, 200.0)])));
        let nets = extract_netlist(&sheet, &sheet_symbol_defs(&sheet));
        assert_eq!(nets.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["N001", "X"]);
        assert_eq!(nets[1].pins.iter().map(ToString::to_string).collect::<Vec<_>>(), ["R1:1", "R2:1"]);
        assert!(nets[1].wire_ids.is_empty());
    }

    /// A label on a single unwired terminal, and power marks with no device, connect nothing and form no net.
    /// 配線のない端子1つだけに置いたラベルと、機器のない電源の印は、つなぐ相手がないのでネットになりません。
    #[test]
    fn a_lone_label_and_lone_power_marks_form_no_net() {
        let (mut project, mut one, mut two) = two_sheets();
        let r1 = part(&mut one, "resistor", "R1", 100.0, 50.0, &[]);
        let at = points(&one, r1, "1")[0];
        label(&mut one, "ALONE", at);
        for (first, x) in [(true, 200.0), (true, 250.0), (false, 200.0)] {
            let sheet = if first { &mut one } else { &mut two };
            let id = part(sheet, "power_rail", "", x, 50.0, &[]);
            let Some(Entity::Symbol(s)) = sheet.entities.get_mut(&id) else { panic!("シンボル") };
            s.value = "P24".into();
        }
        assert!(extract_netlist(&one, &sheet_symbol_defs(&one)).is_empty());
        project.sheets = vec![one, two];
        assert!(extract_netlist_project(&project).nets.is_empty());
    }

    /// A label with no partner on jumpered terminals forms no net, so the terminals are still reported as unconnected; a partner on another sheet joins them all.
    /// 渡りでつながった端子に置いたラベルに相手がなければネットにならず、端子は未接続と指摘されます。別のシートに相手があれば、渡りの端子もすべてつながります。
    #[test]
    fn a_lone_label_on_jumpered_terminals_forms_no_net() {
        let (mut project, mut one, mut two) = two_sheets();
        let tb = part(&mut one, "terminal_block_3p", "TB1", 150.0, 100.0, &[("jumpers", "1-2")]);
        let at = points(&one, tb, "2")[0];
        label(&mut one, "P24", at);
        let r1 = part(&mut two, "resistor", "R1", 100.0, 50.0, &[]);
        project.sheets = vec![one, two];
        let unconnected = |project: &Project| -> Vec<String> {
            let found = crate::verify::verify_project(project);
            found.into_iter().filter(|d| d.code == "erc.unconnected_pin").map(|d| d.message).collect()
        };
        assert!(extract_netlist_project(&project).nets.is_empty());
        assert_eq!(unconnected(&project), ["TB1: 未接続のピン: 1, 2, 3", "R1: 未接続のピン: 1, 2"]);
        let at = points(&project.sheets[1], r1, "1")[0];
        label(&mut project.sheets[1], "P24", at);
        assert_eq!(pins(net_named(&extract_netlist_project(&project).nets, "P24")), set(&["TB1:1", "TB1:2", "R1:1"]));
        assert_eq!(unconnected(&project), ["TB1: 未接続のピン: 3", "R1: 未接続のピン: 2"]);
    }

    /// A label of a USB port net placed on a terminal without a wire on another sheet gets the same warning that the sheets are not connected.
    /// ポートのネットのラベル名を、別のシートの配線のない端子に置いたときも、シートがつながらないと警告します。
    #[test]
    fn a_port_label_on_an_unwired_terminal_is_warned() {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let (mut project, mut one, mut two) = two_sheets();
        let hub = insert(&mut one, Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let h = pin_at(&one, hub, "U3");
        label(&mut one, "USB_MIC", h);
        let r1 = part(&mut two, "resistor", "R1", 100.0, 50.0, &[]);
        let at = points(&two, r1, "1")[0];
        label(&mut two, "USB_MIC", at);
        let second = two.id;
        project.sheets = vec![one, two];
        let found = crate::port::port_label_diagnostics(&project);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].code.as_str(), found[0].sheet_id), (crate::port::PORT_LABEL_UNSPLIT, second));
    }

    /// Checking one sheet alone reports two different labels on one net also when a label sits on a jumpered terminal without a wire.
    /// シート1枚だけの検証でも、配線のない渡りの端子に置いたラベルを含めて、1つのネットにある違うラベルを指摘します。
    #[test]
    fn a_label_conflict_through_a_jumper_is_reported_for_one_sheet() {
        let (_, mut one, _) = two_sheets();
        jumpered_block_with_a_label(&mut one, "B");
        let from = one.entities.values().find_map(|e| if let Entity::Wire(w) = e { Some(w.points[0]) } else { None }).unwrap();
        label(&mut one, "A", from);
        let found = crate::verify::verify_sheet(&one, &sheet_symbol_defs(&one));
        assert!(found.iter().any(|d| d.code == "erc.label_conflict" && d.entity_ids.len() == 2), "{found:?}");
    }

    /// Checking the project does not call a terminal unconnected when its label joins it to a terminal of another sheet; a label with no partner is still reported.
    /// プロジェクトの検証では、ラベルで別のシートの端子とつながる端子を未接続と指摘しません。相手のないラベルを置いた端子は、今までどおり指摘します。
    #[test]
    fn a_terminal_joined_by_a_label_to_another_sheet_is_not_reported_as_unconnected() {
        let (mut project, mut one, mut two) = two_sheets();
        for (sheet, reference, no) in [(&mut one, "R1", "2"), (&mut two, "R2", "1")] {
            let id = part(sheet, "resistor", reference, 100.0, 50.0, &[]);
            let (joined, other) = (points(sheet, id, no)[0], points(sheet, id, if no == "1" { "2" } else { "1" })[0]);
            label(sheet, "X", joined);
            label(sheet, &format!("ALONE_{reference}"), other);
        }
        project.sheets = vec![one, two];
        let mut found: Vec<String> = crate::verify::verify_project(&project)
            .into_iter()
            .filter(|d| d.code == "erc.unconnected_pin")
            .map(|d| d.message)
            .collect();
        found.sort();
        assert_eq!(found, ["R1: 未接続のピン: 1", "R2: 未接続のピン: 2"]);
    }

    /// A project net holds every net of each sheet exactly as the netlist of that sheet lists it.
    /// プロジェクト全体のネットは、各シートのネットリストに出るネットをそのまま持ちます。
    #[test]
    fn the_netlist_of_a_sheet_is_a_view_of_the_project_netlist() {
        let (mut project, mut one, _) = two_sheets();
        jumpered_block_with_a_label(&mut one, "P24");
        let (cable, _) = aux_sheet();
        project.sheets = vec![one, cable];
        let nets = extract_netlist_project(&project).nets;
        for sheet in &project.sheets {
            let mut own: Vec<String> = extract_netlist(sheet, &sheet_symbol_defs(sheet)).iter().map(|n| format!("{n:?}")).collect();
            let mut view: Vec<String> = nets
                .iter()
                .flat_map(|n| n.members.iter().filter(|m| m.sheet_id == sheet.id).map(|m| format!("{:?}", m.net)))
                .collect();
            own.sort();
            view.sort();
            assert_eq!(view, own);
        }
    }

    /// A terminal jumper and a cable core keep their terminals in one net of the project netlist.
    /// プロジェクト全体のネットでも、端子の渡りとケーブルの芯は端子どうしを1つのネットにします。
    #[test]
    fn jumpers_and_cable_cores_join_in_the_project_netlist() {
        let (mut project, mut one, _) = two_sheets();
        jumpered_block_with_a_label(&mut one, "P24");
        let (cable, _) = aux_sheet();
        project.sheets = vec![one, cable];
        let nets = extract_netlist_project(&project).nets;
        assert_eq!(pins(net_named(&nets, "P24")), set(&["R1:2", "TB1:1", "TB1:2"]));
        assert!(nets.iter().any(|n| pins(n) == set(&["J1:1", "J2:1"])));
    }

    /// Points less than 0.01 mm apart are the same point for wire ends, pins and labels; points 0.02 mm apart are not connected.
    /// 配線の端、ピン、ラベルは、離れが0.01mm未満なら同じ位置としてつながり、0.02mm離れているとつながりません。
    #[test]
    fn wire_ends_pins_and_labels_share_one_tolerance() {
        let pins_of = |gap: f64| {
            let (_, mut sheet, _) = two_sheets();
            let r1 = part(&mut sheet, "resistor", "R1", 100.0, 50.0, &[]);
            let from = points(&sheet, r1, "2")[0];
            // R1 → 配線 → 配線 → R2 のピンに重ねた R3 と、離れた位置のラベルでつながる R4
            let r2 = part(&mut sheet, "resistor", "R2", from.x + 47.5 + gap, 50.0, &[]);
            part(&mut sheet, "resistor", "R3", from.x + 47.5, 50.0 + gap, &[]);
            let at = points(&sheet, r2, "1")[0];
            insert(&mut sheet, Entity::Wire(wire(&[(from.x, from.y + gap), (from.x + 20.0, from.y)])));
            insert(&mut sheet, Entity::Wire(wire(&[(from.x + 20.0, from.y + gap), (from.x + 40.0, from.y)])));
            label(&mut sheet, "X", Point::new(at.x, at.y - gap));
            let r4 = part(&mut sheet, "resistor", "R4", 100.0, 150.0, &[]);
            let at = points(&sheet, r4, "1")[0];
            label(&mut sheet, "X", Point::new(at.x, at.y + gap));
            let nets = extract_netlist(&sheet, &sheet_symbol_defs(&sheet));
            nets.iter().map(|n| n.pins.iter().map(ToString::to_string).collect::<Vec<_>>()).collect::<Vec<_>>()
        };
        let joined = pins_of(0.005);
        assert!(joined.contains(&["R1:2", "R2:1", "R3:1", "R4:1"].map(String::from).to_vec()), "{joined:?}");
        let apart = pins_of(0.02);
        assert!(apart.iter().all(|pins| pins.len() < 2), "{apart:?}");
    }

    /// A wire that ends in the middle of another wire is not joined to it without a junction dot.
    /// 別の配線の途中で終わる配線は、接続点がなければつながりません。
    #[test]
    fn a_wire_ending_on_the_middle_of_a_wire_does_not_join() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        insert(&mut sheet, Entity::Wire(wire(&[(0.0, 0.0), (20.0, 0.0)])));
        insert(&mut sheet, Entity::Wire(wire(&[(10.0, 0.0), (10.0, 20.0)])));
        assert_eq!(extract_netlist(&sheet, &sheet_symbol_defs(&sheet)).len(), 2);
    }
}
