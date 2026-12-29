//! SPICEネットリスト生成 (spec §3.5)。電気検証のngspiceバックエンド用。
//!
//! ノードは「接続点クラスタ」(座標一致するピン・ジャンクション・ワイヤ端点)。
//! ネット単位ではない: ワイヤは抵抗素子になり、ワイヤ抵抗でノードが分かれる。
//!
//! シンボル定義に `sim` (役割) があれば、それに従って電源・負荷・ヒューズ・導通・変換器を作る
//! (ユーザーシンボルでもシミュレーションできる。値は置いた部品の属性)。無ければカテゴリで決める従来の扱い。

use crate::lang::{Lang, Text};
use std::collections::{BTreeMap, BTreeSet};

use crate::geometry::Point;
use crate::model::{Sheet, SymbolInstance};
use crate::rating::{parse_quantity, rated_current, supply_voltage, RatingError, SupplyKind, Unit};
use crate::symbol::{
    conducting_pin_groups, conducting_pin_groups_at, contact_kind, pole_kind, pole_pairs, ContactKind, ContactPosition,
    SimRole, SymbolDef,
};
use crate::EntityId;

/// 銅の抵抗率 (Ω·mm²/m)。verify.rsと共通。
pub const COPPER_RESISTIVITY: f64 = 0.0175;
/// 長さ未設定ワイヤ・導通部品の微小抵抗 (Ω)。
pub const BRIDGE_OHMS: f64 = 1e-3;
/// current_a未設定の負荷の等価抵抗 (Ω)。存在だけ表現する。
pub const UNKNOWN_LOAD_OHMS: f64 = 1e6;
/// 役割付きの部品がある図面で、全ノードから接地へ入れる漏れ抵抗 (Ω)。浮いた回路でも解けるようにする。
pub const SHUNT_OHMS: f64 = 1e9;
/// 変換器の効率の既定値。
pub const DEFAULT_ETA: f64 = 0.9;
/// 電圧の指定がない電源の電圧 (V)。
pub const DEFAULT_VOLTAGE: f64 = crate::electrical_data::DEFAULT_SOURCE_VOLTAGE;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SpiceError {
    #[error("このシートに電源がありません")]
    NoSource,
    #[error("プロジェクトに電源がありません")]
    NoProjectSource,
    /// ほかのシートには電源があるが、このシートの回路はつながっていない。
    #[error("このシートの回路は、どの電源にもつながっていません")]
    NotFed,
    /// 電源のシンボルはあるが、役割が使うピンが見つからない。部品ごとの注意が付く。
    #[error("このシートに電源がありません。{}", .devices.iter().map(|d| d.1.as_str()).collect::<Vec<_>>().join("。"))]
    SourceExcluded { devices: Vec<(EntityId, Text)> },
    /// 電源か変換器の値を読み取れないか、電源が交流だけ。推定した値では計算しない。理由は部品ごとの文が示す。
    #[error("回路を計算できません。{}", .devices.iter().map(|d| d.1.as_str()).collect::<Vec<_>>().join("。"))]
    UnreadableValue { devices: Vec<(EntityId, Text)> },
}

impl SpiceError {
    /// 理由の文章 (日本語は [`std::fmt::Display`] と同じ)。
    pub fn text(&self) -> Text {
        let en = match self {
            SpiceError::NoSource => "This sheet has no power supply".to_string(),
            SpiceError::NoProjectSource => "The project has no power supply".to_string(),
            SpiceError::NotFed => "The circuit on this sheet is not connected to any supply".to_string(),
            SpiceError::SourceExcluded { devices } => format!("This sheet has no power supply. {}", joined(devices)),
            SpiceError::UnreadableValue { devices } => format!("The circuit cannot be calculated. {}", joined(devices)),
        };
        Text::new(self.to_string(), en)
    }
}

fn joined(devices: &[(EntityId, Text)]) -> String {
    devices.iter().map(|d| d.1.get(Lang::En)).collect::<Vec<_>>().join(". ")
}

/// 抵抗素子の由来の種類 (判定で使う)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementKind {
    /// ワイヤの区間。
    Wire,
    /// 同じ番号のピンどうしの内部短絡 (端子台・コネクタの貫通)。ピン番号付き。
    Pin(String),
    /// 導通部品・ヒューズの橋。
    Bridge,
    /// 端子台の渡り。
    Jumper,
    /// 区間ケーブルの芯。芯の呼び付き。
    CableCore(String),
    /// 負荷 (等価抵抗、または定電流源の直列の検出抵抗)。
    Load,
    /// 電源の内部抵抗。
    Source,
    /// 変換器の入力側の検出抵抗。
    ConverterIn,
    /// 変換器の出力側の検出抵抗。
    ConverterOut,
    /// 短絡指定 (ネットから接地へ)。ネット名付き。
    Short(Text),
    /// 接地につながっていない回路 (絶縁された変換器の出力など) の負極を接地へ結ぶ基準。電流は数えない。
    Tie,
}

impl ElementKind {
    /// 導体か (電線・芯・端子の貫通・渡り・閉じた接点)。負荷・電源・変換器ではない。
    pub(crate) fn conducts(&self) -> bool {
        matches!(self, Self::Wire | Self::CableCore(_) | Self::Pin(_) | Self::Jumper | Self::Bridge)
    }
}

/// デッキ中の抵抗素子1つ。電流はノード電圧差/ohmsで後計算する。
#[derive(Debug, Clone)]
pub struct SpiceElement {
    /// 由来エンティティ(ワイヤ/シンボル)。
    pub entity_id: EntityId,
    /// SPICE素子名 (例: "R3")。
    pub name: String,
    pub node_a: String,
    pub node_b: String,
    pub ohms: f64,
    pub kind: ElementKind,
}

/// 負荷の部品 (役割が負荷、または従来の扱いの負荷) の端子 (端子電圧の判定に使う)。
/// 従来の扱いの負荷はピン番号の順で、極性は分からない。
#[derive(Debug, Clone)]
pub struct LoadTerminals {
    pub entity_id: EntityId,
    pub plus: String,
    pub minus: String,
}

/// 電源 (電池・電源の役割の部品・変換器の出力) の端子。
#[derive(Debug, Clone)]
pub struct SupplyTerminals {
    pub entity_id: EntityId,
    pub plus: String,
    pub minus: String,
    /// 電源の電流が解に出るときのキー (例: "v1#branch")。同梱の電池だけ。
    pub branch: Option<String>,
    /// 電源の電圧 (V)。
    pub volts: f64,
}

#[derive(Debug)]
pub struct SpiceDeck {
    /// 電源の端子ノード。
    pub supplies: Vec<SupplyTerminals>,
    /// SPICEネットリスト本文 (.end含まず。解析コマンドはランナーが付ける)。
    pub deck: String,
    /// 電源電圧 (V)。最初の電源の電圧。
    pub voltage: f64,
    /// ワイヤ由来の抵抗素子 (分割されたワイヤは複数エントリ)。
    pub wire_elements: Vec<SpiceElement>,
    /// 部品由来の抵抗素子 (ヒューズ電流の算出などに使う)。
    pub component_elements: Vec<SpiceElement>,
    /// 区間ケーブルの芯の抵抗素子 (`entity_id` はケーブル)。
    pub cable_elements: Vec<SpiceElement>,
    /// 負荷の部品の端子ノード。
    pub load_terminals: Vec<LoadTerminals>,
    /// 変換器の入力の端子ノード。
    pub(crate) converter_inputs: Vec<LoadTerminals>,
    /// 部品ごとのピンのノード (定義のピンの順、同じ番号は最初の点)。回路につながらないピンは入らない。
    pub pin_nodes: Vec<(EntityId, Vec<(String, String)>)>,
    /// 組み立て時の注意 (見つからない短絡ネット・参照記号など)。
    pub warnings: Vec<Text>,
    /// 回路計算から外した部品・開路にした部品の注意 (`warnings` にも入る)。検証が部品ごとの指摘にする。
    pub device_warnings: Vec<(EntityId, Text)>,
    /// 図面の状態で開いている接点を持ち、操作すると閉じる機器の参照記号 (昇順・重複なし)。
    /// 操作した機器と開路に指定した機器は入らない。
    pub open_at_rest: Vec<String>,
    /// デッキ本文に出てくる節点名 (接地の "0" を除く。小文字・昇順・重複なし)。解に値が要る節点。
    pub nodes: Vec<String>,
}

impl SpiceDeck {
    /// 節点 → まとまりの番号。電線・芯・端子の貫通・渡り・接点だけをたどり、負荷・電源・変換器はまたがない。
    pub(crate) fn conductor_groups(&self) -> BTreeMap<&str, usize> {
        let mut groups: Groups<&str> = Groups::new();
        let mut nodes: Vec<&str> = Vec::new();
        for el in self.wire_elements.iter().chain(&self.cable_elements).chain(&self.component_elements) {
            if el.kind.conducts() {
                groups.union(&el.node_a.as_str(), &el.node_b.as_str());
                nodes.extend([el.node_a.as_str(), el.node_b.as_str()]);
            }
        }
        let mut roots: BTreeMap<&str, usize> = BTreeMap::new();
        nodes
            .into_iter()
            .map(|node| {
                let root = groups.find(&node);
                let next = roots.len();
                (node, *roots.entry(root).or_insert(next))
            })
            .collect()
    }
}

/// 座標→ノードクラスタキー (0.01mm量子化。実座標は2.5mmグリッド上なので十分)。
pub(crate) fn point_key(p: Point) -> (i64, i64) {
    (((p.x * 100.0).round()) as i64, ((p.y * 100.0).round()) as i64)
}

/// つながったキーのまとまり。
pub(crate) struct Groups<K> {
    parent: BTreeMap<K, K>,
}

impl<K: Ord + Clone> Groups<K> {
    pub(crate) fn new() -> Self {
        Self { parent: BTreeMap::new() }
    }

    /// まとまりの代表。
    pub(crate) fn find(&mut self, key: &K) -> K {
        let mut root = key.clone();
        while let Some(next) = self.parent.get(&root) {
            root = next.clone();
        }
        // 次から速くたどれるように、途中のキーを代表へ直接つなぐ
        let mut at = key.clone();
        while at != root {
            at = self.parent.insert(at, root.clone()).unwrap_or_else(|| root.clone());
        }
        root
    }

    /// 2つをつなぐ。代表は小さいほうのキー。すでに同じまとまりなら false。
    pub(crate) fn union(&mut self, a: &K, b: &K) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        let (root, child) = if a < b { (a, b) } else { (b, a) };
        self.parent.insert(child, root);
        true
    }
}

/// 回路計算での接点の扱い。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ContactMode {
    /// 図面の状態 (a接点は開、b接点は閉、c接点はb接点側)。操作指定した機器は切り替わる。
    #[default]
    AsDrawn,
    /// a接点とb接点は閉じ、c接点は指定した側につなぐ (電線の太さの検証に使う)。
    AllClosed { changeover: ContactPosition },
}

/// デッキ生成オプション。
#[derive(Debug, Default, Clone)]
pub struct DeckOptions {
    /// 開路として扱う導通部品の参照記号 (スイッチ/接点のwhat-if)。
    pub open_switches: Vec<String>,
    /// 部品の属性の置き換え (参照記号 → {属性: 値})。同じ参照記号の全部品に効く。
    pub overrides: BTreeMap<String, BTreeMap<String, String>>,
    /// 接地へ短絡させるネットの名前 (1mΩ)。
    pub shorts: Vec<String>,
    /// 故障 (電線・ピンで指定した短絡、電線の断線)。
    pub faults: Vec<crate::model::SimFault>,
    /// 接点の扱い。
    pub contacts: ContactMode,
    /// 操作した状態にする機器の参照記号。
    pub operated: Vec<String>,
    /// コイルに電圧がかかって動作した機器の参照記号 ([`crate::relay_xref::switched`])。
    pub energized: Vec<String>,
    /// 直流の電圧でコイルを判定するタイマの参照記号。遅延のない接点はコイルだけで切り替わる。
    pub instant_by_coil: Vec<String>,
    /// 故障のピンの、図面に印字した端子番号 (シンボルのピン番号と違うものだけ)。文にだけ使う。
    pub pin_names: BTreeMap<(EntityId, String), String>,
    /// 電源を選ぶ順 (部品 → シートの順番)。無い部品は0。接地と `voltage` は、順番が一番前の電源で決める。
    pub source_rank: BTreeMap<EntityId, usize>,
    /// 計算しない交流の電源。電源として扱わず、部品とピンは残す。これにつながる変換器は入力があるとみなす。
    pub left_out: BTreeSet<EntityId>,
    /// 短絡指定の名前を探すネット。None なら `sheet` のネットリスト。
    pub short_nets: Option<Vec<crate::netlist::Net>>,
}

impl DeckOptions {
    /// シンボル`s`の接点を操作した状態にするか。`manual`は利用者の操作 (操作指定か属性 sim_state)。
    pub(crate) fn switched(&self, s: &SymbolInstance, manual: bool) -> bool {
        let has = |list: &[String]| list.iter().any(|r| !r.is_empty() && *r == s.reference);
        let state = crate::relay_xref::Operation {
            operated: manual,
            energized: has(&self.energized),
            instant_by_coil: has(&self.instant_by_coil),
        };
        crate::relay_xref::switched(&s.symbol_id, state)
    }

    /// 部品の属性 (置き換えがあればそちら)。
    pub fn attr<'a>(&'a self, s: &'a SymbolInstance, key: &str) -> Option<&'a str> {
        // 型付きの項目の名前 (rated_a など) で書いた置き換えと属性も、同じ値として読む
        let names = || std::iter::once(key).chain(crate::electrical::attr_aliases(key).iter().copied());
        self.overrides
            .get(&s.reference)
            .and_then(|m| names().find_map(|k| m.get(k)))
            // 空欄の属性は、別の名前で書いた値を隠さない
            .or_else(|| names().find_map(|k| s.attrs.get(k).filter(|v| !v.trim().is_empty())).or_else(|| s.attrs.get(key)))
            .map(String::as_str)
    }

    // 定格と値は、ここから読む (型付きの電気データに切り替えるときは、ここだけを変える)。

    /// 部品の属性を、キーの単位の数で読む (例: current_a の "500mA" → 0.5)。読み取れないものと負の値は None。
    pub fn number(&self, s: &SymbolInstance, key: &str) -> Option<f64> {
        if key == "pickup_ratio" || key == "dropout_ratio" {
            return self.attr(s, key).and_then(|text| crate::rating::parse_share(text).ok());
        }
        let unit = if key.ends_with("_a") {
            Unit::Ampere
        } else if key == "voltage" || key.starts_with("v_") || key.ends_with("_v") {
            Unit::Volt
        } else if key.ends_with("_ohm") {
            Unit::Ohm
        } else {
            Unit::Ratio
        };
        self.attr(s, key).and_then(|text| parse_quantity(text, unit).ok()).filter(|v| *v >= 0.0)
    }

    /// 属性 `key`、空欄なら値の欄の定格。どちらも空欄なら `Some(None)`。書かれていて読み取れなければ None で、
    /// 別の欄や既定の値には置き換えない。
    fn written(
        &self,
        s: &SymbolInstance,
        key: &str,
        read_attr: impl Fn(&str) -> Result<f64, RatingError>,
        read_value: impl Fn(&str) -> Result<f64, RatingError>,
    ) -> Option<Option<f64>> {
        let filled = |t: &&str| !t.trim().is_empty();
        let read = match (self.attr(s, key).filter(filled), Some(s.value.as_str()).filter(filled)) {
            (Some(text), _) => read_attr(text),
            (None, Some(text)) => read_value(text),
            (None, None) => return Some(None),
        };
        read.ok().filter(|v| *v >= 0.0).map(Some)
    }

    /// ヒューズの定格電流 (A)。属性 `rating_a`、空欄なら値の欄。
    pub fn fuse_rating(&self, s: &SymbolInstance) -> Option<f64> {
        self.written(s, "rating_a", rated_current, rated_current).flatten()
    }

    /// ヒューズの定格電流が、属性にも値の欄にも書かれていない (書かれていて読み取れないものは含まない)。
    pub(crate) fn fuse_rating_missing(&self, s: &SymbolInstance) -> bool {
        s.value.trim().is_empty() && self.attr(s, "rating_a").is_none_or(|t| t.trim().is_empty())
    }

    /// 電源の電圧 (V)。属性 `voltage`、空欄なら値の欄、どちらも空欄なら [`DEFAULT_VOLTAGE`]。読み取れなければ None。
    pub fn source_volts(&self, s: &SymbolInstance) -> Option<f64> {
        self.source_volts_or(s, DEFAULT_VOLTAGE)
    }

    /// [`Self::source_volts`]で、電圧の指定がないときの値を指定する。交流の電源は直流として計算せず None。
    pub fn source_volts_or(&self, s: &SymbolInstance, default: f64) -> Option<f64> {
        if self.alternating_supply(s, "voltage") {
            return None;
        }
        self.written(s, "voltage", |t| parse_quantity(t, Unit::Volt), |t| supply_voltage(t, SupplyKind::Source))
            .map(|v| v.unwrap_or(default))
    }

    /// 交流の電源か。電源の種類 (`system`) があればそれに従い、無ければ電圧の文字 (属性 `key`、空欄なら値の欄) の印。
    pub(crate) fn alternating_supply(&self, s: &SymbolInstance, key: &str) -> bool {
        if key == "voltage" {
            match self.attr(s, "system").map(str::trim) {
                Some("ac1" | "ac3") => return true,
                Some("dc") => return false,
                // 「AC」「AC 三相」など、選択肢にない書き方でも、交流を直流として計算しない
                Some(t) if t.to_ascii_lowercase().starts_with("ac") || t.contains("交流") => return true,
                _ => {}
            }
        }
        let filled = self.attr(s, key).filter(|t| !t.trim().is_empty());
        // 変換器の値の欄の交流の電圧は入力なので、出力の指定 (v_out) だけを見る
        match filled {
            Some(text) => crate::rating::is_alternating(text),
            None => key == "voltage" && crate::rating::is_alternating(&s.value),
        }
    }

    /// 変換器の出力電圧 (V)。属性 `v_out`、空欄なら値の欄、どちらも空欄か、読み取れなければ None。
    pub fn converter_volts(&self, s: &SymbolInstance) -> Option<f64> {
        if self.alternating_supply(s, "v_out") {
            return None;
        }
        self.written(s, "v_out", |t| parse_quantity(t, Unit::Volt), |t| supply_voltage(t, SupplyKind::Converter))
            .flatten()
    }
}

/// ヒューズとして定格を判定するシンボルか (役割がヒューズ、または役割のない同梱の fuse)。
pub(crate) fn is_fuse(def: &SymbolDef) -> bool {
    match &def.sim {
        Some(sim) => sim.role == SimRole::Fuse,
        None => def.id == "fuse",
    }
}

/// 定格の判定に使う役割。シンボル定義の役割、無ければ同梱シンボルの従来の扱い。
/// 回路の組み立てには使わない (役割の経路は極性の扱いが違うため)。
pub(crate) fn effective_role(def: &SymbolDef) -> Option<SimRole> {
    if let Some(sim) = &def.sim {
        return Some(sim.role);
    }
    if def.id == "battery" {
        Some(SimRole::Source)
    } else if is_fuse(def) {
        Some(SimRole::Fuse)
    } else if crate::verify::is_load(def) {
        Some(SimRole::Load)
    } else if crate::verify::is_conductor(def) {
        Some(SimRole::Conductor)
    } else {
        None
    }
}

/// 負荷の部品に流れる電流 (A)。属性 `current_a` (置き換え後)、無ければ値の欄の電流 ("DC24V 20mA")、
/// それも無ければ値の欄の電力を、同じ値の欄の直流の電圧で割った値 ("24V 5W")。正の値が読めなければ None。
///
/// リレーのコイルでは、値の欄の電流は接点の定格なので使わない。
/// `current_a` が読み取れないときは値の欄を使わない (読み取れない定格として指摘する)。
pub fn load_current(s: &SymbolInstance, opts: &DeckOptions) -> Option<f64> {
    use crate::rating::{current_from_power, written_current};
    use crate::relay_xref::{relay_role, RelayRole};
    let positive = |a: &f64| a.is_finite() && *a > 0.0;
    if opts.attr(s, "current_a").is_some_and(|t| !t.trim().is_empty()) {
        return opts.number(s, "current_a").filter(positive);
    }
    let coil = relay_role(&s.symbol_id) == Some(RelayRole::Coil);
    let written = if coil { None } else { written_current(&s.value).ok()? };
    written.or_else(|| current_from_power(&s.value)).filter(positive)
}

/// 導通部品がつなぐピンのまとまり。None は組を決められない。
/// `explicit` はシンボル定義で指定した導通ピン (空なら指定なし)。
pub(crate) fn contact_groups<'a>(
    def: &'a SymbolDef,
    explicit: &'a [String],
    mode: ContactMode,
    operated: bool,
) -> Option<Vec<Vec<&'a str>>> {
    let kind = contact_kind(def);
    let position = if operated { ContactPosition::Operated } else { ContactPosition::Rest };
    if matches!(kind, ContactKind::Changeover | ContactKind::CentreOff) {
        if conducting_pin_groups(def).is_empty() {
            return None;
        }
        let groups = match (mode, kind) {
            (ContactMode::AsDrawn, _) => conducting_pin_groups_at(def, position),
            // 中立では閉じた側が無いので、端子3側 (b接点側にあたる) と端子2側を計算する
            (ContactMode::AllClosed { changeover: ContactPosition::Rest }, ContactKind::CentreOff) => {
                conducting_pin_groups(def).into_iter().skip(1).collect()
            }
            (ContactMode::AllClosed { changeover }, _) => conducting_pin_groups_at(def, changeover),
        };
        return Some(only_explicit(groups, explicit));
    }
    if !explicit.is_empty() {
        let pins: Vec<&str> = explicit.iter().map(String::as_str).collect();
        let closed = mode != ContactMode::AsDrawn
            || match pole_kind(def, &pins) {
                ContactKind::Make => operated,
                ContactKind::Break => !operated,
                _ => true,
            };
        return Some(if closed { vec![pins] } else { Vec::new() });
    }
    let all = pole_pairs(def)?;
    Some(match mode {
        ContactMode::AsDrawn => conducting_pin_groups_at(def, position),
        ContactMode::AllClosed { .. } => all,
    })
}

/// まとまりを、シンボル定義で指定した導通ピンだけにする (指定がなければそのまま)。
fn only_explicit<'a>(groups: Vec<Vec<&'a str>>, explicit: &[String]) -> Vec<Vec<&'a str>> {
    if explicit.is_empty() {
        return groups;
    }
    groups
        .into_iter()
        .map(|g| g.into_iter().filter(|n| explicit.iter().any(|e| e.trim() == n.trim())).collect::<Vec<_>>())
        .filter(|g| g.len() >= 2)
        .collect()
}

/// シンボル定義で指定した導通ピン (役割がヒューズか導通のとき)。
pub(crate) fn explicit_pins(def: &SymbolDef) -> &[String] {
    match &def.sim {
        Some(sim) if matches!(sim.role, SimRole::Fuse | SimRole::Conductor) => &sim.pins,
        _ => &[],
    }
}

/// いずれかの状態でつながり得るピンのまとまり (電源からの到達性に使う)。回路計算と同じ規則で、指定した導通ピンに従う。
pub(crate) fn potential_groups(def: &SymbolDef) -> Vec<Vec<&str>> {
    let explicit = explicit_pins(def);
    let switching = matches!(contact_kind(def), ContactKind::Changeover | ContactKind::CentreOff);
    if explicit.is_empty() || switching {
        only_explicit(conducting_pin_groups(def), explicit)
    } else {
        vec![explicit.iter().map(String::as_str).collect()]
    }
}

/// 操作していないときに開いていて、操作すると閉じる接点があるか。
fn closes_when_operated(def: &SymbolDef) -> bool {
    let groups = |operated| contact_groups(def, explicit_pins(def), ContactMode::AsDrawn, operated).unwrap_or_default();
    let rest = groups(false);
    groups(true).iter().any(|g| !rest.contains(g))
}

pub(crate) fn label_of<'a>(s: &'a SymbolInstance, def: &'a SymbolDef) -> &'a str {
    if s.reference.is_empty() { &def.id } else { &s.reference }
}

/// 役割が使うピンのうち、シンボルにないものがあれば、その部品を除いたという注意。
fn missing_pin_message(s: &SymbolInstance, def: &SymbolDef) -> Option<Text> {
    let has = |number: &str| def.pins.iter().any(|p| p.number.trim() == number.trim());
    let missing = def.sim.as_ref()?.pins.iter().find(|n| !has(n))?;
    Some(crate::t!(
        "{}: シミュレーションの役割が使うピン{missing}が見つからないため、この部品を除きました",
        "{}: this part was left out because pin {missing} used by its simulation role was not found";
        label_of(s, def)
    ))
}

/// 両端の行き先が分かる、区間ケーブルの芯。
pub(crate) struct CoreRun {
    pub(crate) cable: EntityId,
    pub(crate) core: String,
    /// 芯の太さ (芯ごとの太さがなければケーブルの線径)。
    pub(crate) sq: f64,
    ohms: f64,
    pub(crate) a: Point,
    pub(crate) b: Point,
}

/// 区間ケーブルの芯の端の点と抵抗 (銅の抵抗。長さか太さが未入力なら 1mΩ)。端が分からない芯は ERC が
/// 知らせるので黙って飛ばす。ピンの点は電線の分割点 (`attachments`) に足す。分岐の配線の端は、
/// その配線の端点なので足さない (下を通るだけの別の配線とつながってしまう)。
pub(crate) fn cable_cores(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    attachments: &mut Vec<Point>,
    warnings: &mut Vec<Text>,
) -> Vec<CoreRun> {
    use crate::model::{CoreEnd, Entity, RunEnd};
    // ブロックのピンは、置いた部品ごとの定義にある
    let defs = crate::symbol::DefIndex::new(symbols);
    let mut out = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Cable(c) = e else { continue };
        if !c.is_run() {
            continue;
        }
        let ohms = |sq: f64| match c.length_m {
            Some(l) if l > 0.0 && sq > 0.0 => COPPER_RESISTIVITY * l / sq,
            _ => BRIDGE_OHMS,
        };
        let mut on_port = false;
        for core in &c.cores {
            let mut end_point = |end: RunEnd| -> Option<Point> {
                match core.end(end)? {
                    CoreEnd::Wire { wire } => crate::cable::breakout_point(sheet, c, end, *wire),
                    CoreEnd::Pin { part, pin, .. } => {
                        let Some(Entity::Symbol(s)) = sheet.entities.get(part) else { return None };
                        let def = defs.get(s)?;
                        if def.pins.iter().any(|p| p.number.trim() == pin.trim() && !p.contacts.is_empty()) {
                            on_port = true;
                            return None;
                        }
                        let at = crate::netlist::pin_positions(s, &def).into_iter().find(|(n, _)| n.trim() == pin.trim())?.1;
                        attachments.push(at);
                        Some(at)
                    }
                }
            };
            // 両端を見てから判断する (片方がポートでも注意を出す)
            let (a, b) = (end_point(RunEnd::A), end_point(RunEnd::B));
            if let (Some(a), Some(b)) = (a, b) {
                out.push(CoreRun { cable: c.id, core: core.core.clone(), sq: core.sq_in(c), ohms: ohms(core.sq_in(c)), a, b });
            }
        }
        if on_port {
            warnings.push(crate::t!("{}: ポートのピンに着く芯は、回路計算に含めていません", "{}: cores that land on port pins are not included in the circuit calculation"; c.reference));
        }
    }
    out
}

/// シートからSPICEデッキを組み立てる。
pub fn build_deck(sheet: &Sheet, symbols: &[SymbolDef]) -> Result<SpiceDeck, SpiceError> {
    build_deck_with(sheet, symbols, &DeckOptions::default())
}

/// デッキのノード: 接続点クラスタか、部品の内部ノード。
#[derive(Debug, Clone)]
enum Node {
    Key((i64, i64)),
    Internal(String),
}

/// 抵抗以外の素子 (ノード名が決まってから書く)。
enum Extra {
    /// 電圧源 (+, −, 電圧)。
    Volt { name: String, plus: Node, minus: Node, volts: f64, owner: (EntityId, String), limit: Option<OutLimit> },
    /// 負荷の電流源 (端子電圧 1V 以上で定電流)。電流は from から素子を通って to へ流れる。
    /// `both_ways` は極性のない負荷で、端子電圧が逆なら電流も逆に流れる。
    Amp { name: String, from: Node, to: Node, amps: f64, both_ways: bool },
    /// 変換器の入力 (定電力の電流源)。出力側の電圧源の電流から入力電流を決める。
    ConverterInput {
        name: String,
        from: Node,
        to: Node,
        out_src: String,
        out_p: Node,
        out_m: Node,
        eta: f64,
        limit: Option<OutLimit>,
    },
}

/// 変換器の出力の制限 (電流制限・入力の低電圧停止)。あれば出力は電圧源でなく電流源の式になる。
#[derive(Debug, Clone)]
struct OutLimit {
    /// 出力電流の上限 (A)。
    amps: f64,
    /// 入力電圧の下限 (V、0 なら無し)。下回ると出力も入力も止まる。
    v_in_min: f64,
    /// 入力の + / − ノード (低電圧停止の判定に使う)。
    in_p: Node,
    in_m: Node,
}

/// 電流制限つき変換器の出力電圧の式。出力電流 (0V の検出電源 `sense` の電流) が上限を超えた分だけ
/// 電圧を急に下げる (1A 超えるごとに 100V)。入力が下限を下回ると出力電圧も 0 にする。
/// 電流源の式で書くと動作点の反復が振動して解けないため、電圧源の式にしている。
fn limited_out_voltage(volts: f64, sense: &str, lim: &OutLimit, in_p: &str, in_m: &str) -> String {
    let mut expr = format!("({volts}-100*max(i({sense})-{},0))", lim.amps);
    if lim.v_in_min > 0.0 {
        expr = format!("{expr}*min(max(v({in_p},{in_m})-{}+1,0),1)", lim.v_in_min);
    }
    expr
}

/// 値を読み取れず、回路を計算できない電源と変換器。部品ごとの理由が付く。
pub(crate) fn unreadable_supplies(sheet: &Sheet, symbols: &[SymbolDef], opts: &DeckOptions) -> Vec<(EntityId, Text)> {
    let defs = crate::symbol::DefIndex::new(symbols);
    crate::rating::rating_issues(sheet, symbols, opts)
        .into_iter()
        .filter(|issue| {
            let Some(crate::model::Entity::Symbol(s)) = sheet.entities.get(&issue.entity_id) else { return false };
            issue.blocks_solve && !opts.left_out.contains(&s.id) && defs.get(s).is_some_and(|def| missing_pin_message(s, &def).is_none())
        })
        .map(|issue| (issue.entity_id, issue.message))
        .collect()
}

/// 電線を、上に乗る接続点 (`attachments`、`by_x` は x の順の索引) で区切った点の列と全長 (mm)。
/// 長さのない電線は None。点は (始点からの弧長, 座標) で、弧長の順。
pub(crate) fn wire_cuts(
    w: &crate::model::Wire,
    attachments: &[Point],
    by_x: &[(f64, usize)],
) -> Option<(Vec<(f64, Point)>, f64)> {
    use crate::netlist::{segment_distance, CONNECT_EPS};
    // ポリラインの弧長パラメータ
    let mut cum = vec![0.0f64];
    for seg in w.points.windows(2) {
        cum.push(cum.last().unwrap() + seg[0].distance_to(&seg[1]));
    }
    let total = *cum.last().unwrap();
    if total < 1e-9 {
        return None;
    }
    // 分割点: 端点 + ワイヤ上に乗る接続点(射影で弧長tを求める)
    let mut cuts: Vec<(f64, crate::geometry::Point)> = vec![
        (0.0, w.points[0]),
        (total, *w.points.last().unwrap()),
    ];
    let mut hits: Vec<(usize, usize)> = Vec::new(); // (分割点, 線分)
    for (i, seg) in w.points.windows(2).enumerate() {
        let (min_x, max_x) = (seg[0].x.min(seg[1].x) - CONNECT_EPS, seg[0].x.max(seg[1].x) + CONNECT_EPS);
        let (min_y, max_y) = (seg[0].y.min(seg[1].y) - CONNECT_EPS, seg[0].y.max(seg[1].y) + CONNECT_EPS);
        let from = by_x.partition_point(|(x, _)| *x < min_x);
        for &(_, index) in by_x[from..].iter().take_while(|(x, _)| *x <= max_x) {
            let ap = &attachments[index];
            if (min_y..=max_y).contains(&ap.y) && segment_distance(ap, &seg[0], &seg[1]) < CONNECT_EPS {
                hits.push((index, i));
            }
        }
    }
    hits.sort_unstable();
    hits.dedup_by_key(|h| h.0);
    for (index, i) in hits {
        let (ap, seg) = (&attachments[index], &w.points[i..i + 2]);
        let (dx, dy) = (seg[1].x - seg[0].x, seg[1].y - seg[0].y);
        let len2 = dx * dx + dy * dy;
        let t = if len2 < 1e-12 {
            0.0
        } else {
            (((ap.x - seg[0].x) * dx + (ap.y - seg[0].y) * dy) / len2).clamp(0.0, 1.0)
        };
        cuts.push((cum[i] + t * (cum[i + 1] - cum[i]), *ap));
    }
    cuts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    cuts.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
    Some((cuts, total))
}

/// オプション付きでSPICEデッキを組み立てる。
pub fn build_deck_with(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    opts: &DeckOptions,
) -> Result<SpiceDeck, SpiceError> {
    use crate::model::Entity;
    use crate::netlist::pin_positions;
    use crate::verify::{is_conductor, is_load};

    let defs: BTreeMap<&str, &SymbolDef> = symbols.iter().map(|d| (d.id.as_str(), d)).collect();
    let mut warnings: Vec<Text> = Vec::new();

    // 電源: 同梱の battery と役割 source (BTreeMap順で決定的)。最初の電源の負極が接地
    let mut batteries = Vec::new();
    let mut role_sources: Vec<(&SymbolInstance, Vec<(String, Point)>, Point, Point)> = Vec::new();
    let mut has_roles = false;
    let mut attachments: Vec<crate::geometry::Point> = Vec::new(); // ワイヤ分割点になる点
    let mut labels: BTreeMap<&str, Vec<(EntityId, crate::geometry::Point)>> = BTreeMap::new();
    let pin_of = |pins: &[(String, Point)], no: &str| pins.iter().find(|(n, _)| n.trim() == no.trim()).map(|(_, p)| *p);
    for e in sheet.entities.values() {
        match e {
            Entity::Symbol(s) => {
                if let Some(&def) = defs.get(s.symbol_id.as_str()) {
                    let pins = pin_positions(s, def);
                    attachments.extend(pins.iter().map(|(_, p)| *p));
                    // ネット名を持つシンボル (接地の印など) のピンは、その名前のネットラベルとして橋を張る
                    // 値からネット名を取る印 (電源の印) は、置いた部品の値がその名前
                    let net = if def.net_from_value {
                        Some(s.value.trim()).filter(|v| !v.is_empty())
                    } else {
                        def.net_name()
                    };
                    if let Some(name) = net {
                        labels.entry(name).or_default().extend(pins.iter().map(|(_, p)| (s.id, *p)));
                    }
                    if let Some(sim) = &def.sim {
                        has_roles = true;
                        if sim.role == SimRole::Source && !opts.left_out.contains(&s.id) {
                            if let (Some(p), Some(m)) = (
                                sim.pins.first().and_then(|n| pin_of(&pins, n)),
                                sim.pins.get(1).and_then(|n| pin_of(&pins, n)),
                            ) {
                                role_sources.push((s, pins.clone(), p, m));
                            }
                        }
                    } else if def.id == "battery" && !opts.left_out.contains(&s.id) {
                        batteries.push((s, def, pins));
                    }
                }
            }
            Entity::Junction(j) => attachments.push(j.at),
            Entity::NetLabel(l) => {
                attachments.push(l.at);
                // 名前が空のラベルは、ネットリストと同じく無いものとして扱う
                if !l.name.trim().is_empty() {
                    labels.entry(l.name.trim()).or_default().push((l.id, l.at));
                }
            }
            Entity::Wire(_)
            | Entity::Text(_)
            | Entity::Shape(_)
            | Entity::Harness(_)
            | Entity::PanelOutline(_)
            | Entity::DinRail(_)
            | Entity::Duct(_)
            | Entity::Footprint(_)
            | Entity::PanelLegend(_)
            | Entity::WireLegend(_)
            | Entity::Cable(_) | Entity::Nameplate(_)
            | Entity::Dimension(_) => {}
        }
    }
    let cores = cable_cores(sheet, symbols, &mut attachments, &mut warnings);
    let rank = |id: EntityId| opts.source_rank.get(&id).copied().unwrap_or(0);
    batteries.sort_by_key(|(s, ..)| rank(s.id));
    role_sources.sort_by_key(|(s, ..)| rank(s.id));
    // 同じ名前のネットラベル (と印) の点は、間に抵抗を入れず1つの節点にする
    let alias: BTreeMap<(i64, i64), (i64, i64)> = {
        let mut groups = Groups::new();
        for points in labels.values() {
            for (_, p) in points {
                groups.union(&point_key(points[0].1), &point_key(*p));
            }
        }
        labels.values().flatten().map(|(_, p)| (point_key(*p), groups.find(&point_key(*p)))).collect()
    };
    let node_key = |p: Point| {
        let key = point_key(p);
        alias.get(&key).copied().unwrap_or(key)
    };
    // 読み取れない値は、この後の確認でエラーにする (NaN の回路は返さない)
    let default_volts = sheet.electrical.default_source_voltage;
    let source_volts = |s: &SymbolInstance| opts.source_volts_or(s, default_volts).unwrap_or(f64::NAN);
    // 電池も役割の電源も無いシートは、変換器の出力を電源にする
    let converter_of = |e: &'_ Entity| {
        let Entity::Symbol(s) = e else { return None };
        if opts.left_out.contains(&s.id) {
            return None;
        }
        let def = defs.get(s.symbol_id.as_str())?;
        let sim = def.sim.as_ref().filter(|sim| sim.role == SimRole::Converter)?;
        let pins = pin_positions(s, def);
        let ends: Option<Vec<Point>> = sim.pins.iter().map(|n| pin_of(&pins, n)).collect();
        ends.filter(|e| e.len() == 4).map(|e| (s.id, e[3]))
    };
    let first_converter = sheet.entities.values().filter_map(converter_of).min_by_key(|(id, _)| rank(*id));
    let converter_volts = |s: &SymbolInstance| opts.converter_volts(s).unwrap_or(f64::NAN);
    let (voltage, gnd_key) = if let Some((s, _, pins)) = batteries.first() {
        let minus = pins.last().map(|(_, p)| *p).expect("battery has pins");
        (source_volts(s), node_key(minus))
    } else if let Some((s, _, _, m)) = role_sources.first() {
        (source_volts(s), node_key(*m))
    } else if let Some((id, m)) = first_converter {
        let Some(Entity::Symbol(s)) = sheet.entities.get(&id) else { unreachable!("変換器はシンボル") };
        (converter_volts(s), node_key(m))
    } else {
        // 電源のシンボルがあるのに使えないときは、その理由を知らせる
        let devices: Vec<(EntityId, Text)> = sheet
            .entities
            .values()
            .filter_map(|e| {
                let Entity::Symbol(s) = e else { return None };
                let def = defs.get(s.symbol_id.as_str())?;
                def.sim.as_ref().filter(|sim| matches!(sim.role, SimRole::Source | SimRole::Converter))?;
                missing_pin_message(s, def).map(|message| (s.id, message))
            })
            .collect();
        return Err(if devices.is_empty() { SpiceError::NoSource } else { SpiceError::SourceExcluded { devices } });
    };
    let unreadable = unreadable_supplies(sheet, symbols, opts);
    if !unreadable.is_empty() {
        return Err(SpiceError::UnreadableValue { devices: unreadable });
    }
    for r in opts.overrides.keys() {
        let found = sheet
            .entities
            .values()
            .any(|e| matches!(e, Entity::Symbol(s) if &s.reference == r));
        if !found {
            warnings.push(crate::t!("置き換え指定の参照記号 {r} が図面にありません", "Reference {r} given for a value override is not on the drawing"));
        }
    }

    let mut used_keys: BTreeSet<(i64, i64)> = BTreeSet::new();
    let mut seq = 0usize;
    let mut wire_elements = Vec::new();
    let mut component_elements = Vec::new();
    let mut extras: Vec<Extra> = Vec::new();
    let mut raw_loads: Vec<(EntityId, (i64, i64), (i64, i64))> = Vec::new();
    let mut raw_inputs: Vec<(EntityId, (i64, i64), (i64, i64))> = Vec::new();
    let mut raw_supplies: Vec<(EntityId, Node, Node, f64)> = Vec::new();
    let mut device_warnings: Vec<(EntityId, Text)> = Vec::new();
    let mut raw_pin_nodes: Vec<(EntityId, Vec<(String, String)>)> = Vec::new();
    let next_name = |seq: &mut usize| {
        *seq += 1;
        format!("R{seq}")
    };
    let mut internal_seq = 0usize;
    let mut next_internal = |prefix: &str| {
        internal_seq += 1;
        format!("{prefix}{internal_seq}")
    };

    // 断線を指定した電線 (抵抗を作らない)。無い電線は注意して飛ばす
    let mut opened: BTreeSet<EntityId> = BTreeSet::new();
    for f in &opts.faults {
        if let crate::model::SimFault::Open { wire_id } = f {
            if matches!(sheet.entities.get(wire_id), Some(Entity::Wire(_))) {
                opened.insert(*wire_id);
                warnings.push(Text::new("断線指定: 電線", "Open-circuit fault: wire"));
            } else {
                warnings.push(crate::t!("断線の電線 {wire_id} が見つかりません", "Wire {wire_id} for the open-circuit fault was not found"));
            }
        }
    }

    // 分割点を x 座標の順に並べ、電線ごとに近くの点だけを調べる
    let mut by_x: Vec<(f64, usize)> = attachments.iter().enumerate().map(|(i, p)| (p.x, i)).collect();
    by_x.sort_by(|a, b| a.0.total_cmp(&b.0));

    // ワイヤ → 分割点で区切った抵抗列
    for e in sheet.entities.values() {
        let Entity::Wire(w) = e else { continue };
        if w.points.len() < 2 || opened.contains(&w.id) {
            continue;
        }
        let Some((cuts, total)) = wire_cuts(w, &attachments, &by_x) else { continue };
        let r_total = match (w.length_m, w.sq) {
            (Some(l), sq) if l > 0.0 && sq > 0.0 => COPPER_RESISTIVITY * l / sq,
            _ => BRIDGE_OHMS,
        };
        for pair in cuts.windows(2) {
            let (t0, p0) = pair[0];
            let (t1, p1) = pair[1];
            if point_key(p0) == point_key(p1) {
                continue;
            }
            // 両端が同じ名前のラベルなら ka == kb で、電流は流れない (デッキには書かない)
            let (ka, kb) = (node_key(p0), node_key(p1));
            used_keys.insert(ka);
            used_keys.insert(kb);
            wire_elements.push(SpiceElement {
                entity_id: w.id,
                name: next_name(&mut seq),
                node_a: format!("{ka:?}"),
                node_b: format!("{kb:?}"),
                ohms: r_total * (t1 - t0) / total,
                kind: ElementKind::Wire,
            });
        }
    }

    // 操作した状態の参照記号 (操作指定と、属性 sim_state)。同じ参照記号の部品は一緒に切り替わる
    let state_operated = |s: &SymbolInstance| opts.attr(s, "sim_state").is_some_and(|v| v.trim() == "operated");
    let operated_refs: BTreeSet<&str> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) if state_operated(s) => Some(s.reference.as_str()),
            _ => None,
        })
        .chain(opts.operated.iter().map(String::as_str))
        .filter(|r| !r.is_empty())
        .collect();
    let undecided_warning = |s: &SymbolInstance, def: &SymbolDef| {
        let label = label_of(s, def);
        crate::t!("{label}: 導通するピンの組を決められないため、開路として計算しています。シンボルのシミュレーションの設定で、導通するピンを指定してください", "{label}: the conducting pin pair cannot be determined, so it is calculated as open. Specify the conducting pins in the simulation settings of the symbol")
    };

    let mut open_at_rest: BTreeSet<String> = BTreeSet::new();

    // シンボル → 導通橋(1mΩ)・端子台の同番号貫通・負荷・電源・変換器
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s.symbol_id.as_str()) else { continue };
        let pins = pin_positions(s, def);
        // 抵抗素子 (a, b はキーか内部ノードの名前)
        let mut push = |a: String, b: String, ohms: f64, kind: ElementKind, used: &mut BTreeSet<(i64, i64)>| {
            if a == b {
                return;
            }
            for n in [&a, &b] {
                if let Some(k) = parse_key(n) {
                    used.insert(k);
                }
            }
            component_elements.push(SpiceElement {
                entity_id: s.id,
                name: next_name(&mut seq),
                node_a: a,
                node_b: b,
                ohms,
                kind,
            });
        };
        let key = |p: Point| format!("{:?}", node_key(p));
        // 同一ピン番号の複数接続点(端子台・コネクタの左右)は内部短絡
        let mut by_no: BTreeMap<&str, Vec<crate::geometry::Point>> = BTreeMap::new();
        for (no, p) in &pins {
            by_no.entry(no.trim()).or_default().push(*p);
        }
        for (no, pts) in &by_no {
            for pair in pts.windows(2) {
                if node_key(pair[0]) != node_key(pair[1]) {
                    push(key(pair[0]), key(pair[1]), BRIDGE_OHMS, ElementKind::Pin(no.to_string()), &mut used_keys);
                }
            }
        }
        let first_of = |no: &str| by_no.get(no.trim()).map(|v| v[0]);
        {
            let mut seen: Vec<&str> = Vec::new();
            let mut list: Vec<(String, String)> = Vec::new();
            for (no, p) in &pins {
                let no = no.trim();
                if seen.contains(&no) {
                    continue;
                }
                seen.push(no);
                list.push((no.to_string(), format!("{:?}", node_key(*p))));
            }
            raw_pin_nodes.push((s.id, list));
        }
        // 役割が使うピンが見つからなければ、黙って落とさず知らせる
        if let Some(message) = missing_pin_message(s, def) {
            device_warnings.push((s.id, message.clone()));
            warnings.push(message);
        }
        let is_open = opts.open_switches.iter().any(|r| r == &s.reference);
        let manual = state_operated(s) || operated_refs.contains(s.reference.as_str());
        let operated = opts.switched(s, manual);
        if opts.contacts == ContactMode::AsDrawn
            && !is_open
            && !operated
            && crate::verify::is_bridging(def)
            && closes_when_operated(def)
        {
            open_at_rest.insert(label_of(s, def).to_string());
        }
        // 負荷の端子 (+, −, 極性がない)
        let mut load: Option<(Point, Point, bool)> = None;
        if let Some(sim) = &def.sim {
            match sim.role {
                SimRole::None => {}
                SimRole::Source | SimRole::Converter if opts.left_out.contains(&s.id) => {}
                SimRole::Fuse | SimRole::Conductor => {
                    if !is_open {
                        // ピン指定が無ければ同梱と同じ極の規則と接点の状態
                        match contact_groups(def, &sim.pins, opts.contacts, operated) {
                            Some(groups) => {
                                for numbers in groups {
                                    let pts: Vec<Point> = numbers.iter().filter_map(|n| first_of(n)).collect();
                                    for p in pts.iter().skip(1) {
                                        push(key(pts[0]), key(*p), BRIDGE_OHMS, ElementKind::Bridge, &mut used_keys);
                                    }
                                }
                            }
                            None => {
                                let message = undecided_warning(s, def);
                                device_warnings.push((s.id, message.clone()));
                                warnings.push(message);
                            }
                        }
                    }
                }
                SimRole::Source => {
                    let (Some(p), Some(m)) = (sim.pins.first().and_then(|n| first_of(n)), sim.pins.get(1).and_then(|n| first_of(n))) else { continue };
                    let inner = next_internal("s");
                    let r = opts.number(s, "r_int_ohm").filter(|r| *r > 0.0).unwrap_or(BRIDGE_OHMS);
                    used_keys.insert(node_key(m));
                    extras.push(Extra::Volt {
                        name: format!("V{}", inner.to_uppercase()),
                        plus: Node::Internal(inner.clone()),
                        minus: Node::Key(node_key(m)),
                        volts: source_volts(s),
                        owner: (s.id, s.reference.clone()),
                        limit: None,
                    });
                    raw_supplies.push((s.id, Node::Key(node_key(p)), Node::Key(node_key(m)), source_volts(s)));
                    push(inner, key(p), r, ElementKind::Source, &mut used_keys);
                }
                SimRole::Load => {
                    let (Some(p), Some(m)) = (sim.pins.first().and_then(|n| first_of(n)), sim.pins.get(1).and_then(|n| first_of(n))) else { continue };
                    load = Some((p, m, false));
                }
                SimRole::Converter => {
                    let ends: Option<Vec<Point>> = sim.pins.iter().map(|n| first_of(n)).collect();
                    let Some(ends) = ends.filter(|e| e.len() == 4) else { continue };
                    let (ip, im, op, om) = (ends[0], ends[1], ends[2], ends[3]);
                    let v_out = converter_volts(s);
                    // 範囲外の効率は、読み取れない値としてここまでにエラーにしている
                    let eta = opts.number(s, "eta").unwrap_or(DEFAULT_ETA);
                    let (ci, co) = (next_internal("ci"), next_internal("co"));
                    // 電流制限 (i_limit_a) か入力の低電圧停止 (v_in_min) があれば、出力は制限つきの電流源
                    let i_limit = opts.number(s, "i_limit_a").filter(|a| *a > 0.0);
                    let v_in_min = opts.number(s, "v_in_min").filter(|v| *v > 0.0).unwrap_or(0.0);
                    let limit = (i_limit.is_some() || v_in_min > 0.0).then(|| OutLimit {
                        amps: i_limit.unwrap_or(1e6),
                        v_in_min,
                        in_p: Node::Internal(ci.clone()),
                        in_m: Node::Key(node_key(im)),
                    });
                    let out_src = format!("V{}", co.to_uppercase());
                    raw_inputs.push((s.id, node_key(ip), node_key(im)));
                    used_keys.insert(node_key(im));
                    used_keys.insert(node_key(om));
                    extras.push(Extra::Volt {
                        name: out_src.clone(),
                        plus: Node::Internal(co.clone()),
                        minus: Node::Key(node_key(om)),
                        volts: v_out,
                        owner: (s.id, s.reference.clone()),
                        limit: limit.clone(),
                    });
                    extras.push(Extra::ConverterInput {
                        name: format!("B{}", ci.to_uppercase()),
                        from: Node::Internal(ci.clone()),
                        to: Node::Key(node_key(im)),
                        out_src,
                        out_p: Node::Internal(co.clone()),
                        out_m: Node::Key(node_key(om)),
                        eta,
                        limit: limit.clone(),
                    });
                    push(key(ip), ci, BRIDGE_OHMS, ElementKind::ConverterIn, &mut used_keys);
                    push(co, key(op), BRIDGE_OHMS, ElementKind::ConverterOut, &mut used_keys);
                    raw_supplies.push((s.id, Node::Key(node_key(op)), Node::Key(node_key(om)), v_out));
                }
            }
        } else if is_conductor(def) {
            // what-if: 指定された参照記号の導通部品は開路扱い(橋を張らない)
            if !is_open {
                // 多極機器は極ごと(1-2 / 3-4 / …)に橋を張り、相どうしは短絡させない
                match contact_groups(def, &[], opts.contacts, operated) {
                    Some(groups) => {
                        for group in groups {
                            let pts: Vec<Point> = group.iter().filter_map(|no| first_of(no)).collect();
                            for p in pts.iter().skip(1) {
                                push(key(pts[0]), key(*p), BRIDGE_OHMS, ElementKind::Bridge, &mut used_keys);
                            }
                        }
                    }
                    None => {
                        let message = undecided_warning(s, def);
                        device_warnings.push((s.id, message.clone()));
                        warnings.push(message);
                    }
                }
            }
        } else if is_load(def) {
            // 番号の昇順の最初の2つが端子。定義に極性がないので、逆向きにつないでも同じ電流が流れる
            let mut ends = by_no.values().map(|pts| pts[0]);
            if let (Some(p), Some(m)) = (ends.next(), ends.next()) {
                load = (node_key(p) != node_key(m)).then_some((p, m, true));
            }
        }
        if let Some((p, m, both_ways)) = load {
            raw_loads.push((s.id, node_key(p), node_key(m)));
            match load_current(s, opts) {
                Some(amps) => {
                    let inner = next_internal("l");
                    used_keys.insert(node_key(m));
                    extras.push(Extra::Amp {
                        name: format!("B{}", inner.to_uppercase()),
                        from: Node::Internal(inner.clone()),
                        to: Node::Key(node_key(m)),
                        amps,
                        both_ways,
                    });
                    push(key(p), inner, BRIDGE_OHMS, ElementKind::Load, &mut used_keys);
                }
                None => push(key(p), key(m), UNKNOWN_LOAD_OHMS, ElementKind::Load, &mut used_keys),
            }
        }
    }

    // 端子台の渡り: 2つの端子の最初の接続点を 1mΩ で結ぶ
    let terminal = |id: EntityId, no: &str| -> Option<(i64, i64)> {
        let Some(Entity::Symbol(s)) = sheet.entities.get(&id) else { return None };
        let def = defs.get(s.symbol_id.as_str())?;
        pin_of(&pin_positions(s, def), no).map(node_key)
    };
    let mut bridges: Vec<(EntityId, (i64, i64), (i64, i64))> = Vec::new();
    for link in crate::netlist::terminal_jumper_links(sheet, symbols) {
        if let (Some(a), Some(b)) = (terminal(link.entity_id, &link.pin_a), terminal(link.entity_id, &link.pin_b)) {
            bridges.push((link.entity_id, a, b));
        }
    }
    // ほかのシンボルへ渡るジャンパ: 同じ名前を持つ端子を、最初の1つと結ぶ
    let mut tied: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    for entity in sheet.entities.values() {
        let Entity::Symbol(s) = entity else { continue };
        for (no, tie) in crate::strip::ties_of(s) {
            let Some(at) = terminal(s.id, no) else { continue };
            match tied.get(tie) {
                Some(first) => bridges.push((s.id, *first, at)),
                None => {
                    tied.insert(tie, at);
                }
            }
        }
    }
    for (entity_id, a, b) in bridges {
        if a == b {
            continue;
        }
        used_keys.extend([a, b]);
        component_elements.push(SpiceElement {
            entity_id,
            name: next_name(&mut seq),
            node_a: format!("{a:?}"),
            node_b: format!("{b:?}"),
            ohms: BRIDGE_OHMS,
            kind: ElementKind::Jumper,
        });
    }

    // 区間ケーブルの芯
    let mut cable_elements = Vec::new();
    for core in cores {
        let (a, b) = (node_key(core.a), node_key(core.b));
        if a == b {
            continue;
        }
        used_keys.extend([a, b]);
        cable_elements.push(SpiceElement {
            entity_id: core.cable,
            name: next_name(&mut seq),
            node_a: format!("{a:?}"),
            node_b: format!("{b:?}"),
            ohms: core.ohms,
            kind: ElementKind::CableCore(core.core),
        });
    }

    // 計算しない交流の電源に、閉じた回路でつながる変換器は、入力の電圧が足りているとみなす
    if !opts.left_out.is_empty() {
        let mut joined: Groups<String> = Groups::new();
        let conductors = wire_elements.iter().chain(&component_elements).chain(&cable_elements);
        for el in conductors.filter(|el| el.kind.conducts()) {
            joined.union(&el.node_a, &el.node_b);
        }
        // 交流は変圧器と整流器の先へも届く
        for (id, pins) in &raw_pin_nodes {
            let passes = matches!(sheet.entities.get(id), Some(Entity::Symbol(s)) if matches!(s.symbol_id.as_str(), "transformer" | "rectifier_bridge"));
            for pair in pins.windows(2).filter(|_| passes) {
                joined.union(&pair[0].1, &pair[1].1);
            }
        }
        let mut supplied: BTreeSet<EntityId> = BTreeSet::new();
        for (_, pins) in raw_pin_nodes.iter().filter(|(id, _)| opts.left_out.contains(id)) {
            let ends: BTreeSet<String> = pins.iter().map(|(_, node)| joined.find(node)).collect();
            let mut fed = |key: &(i64, i64)| ends.contains(&joined.find(&format!("{key:?}")));
            supplied.extend(raw_inputs.iter().filter(|(_, p, m)| fed(p) && fed(m)).map(|(id, ..)| *id));
        }
        for x in &mut extras {
            match x {
                Extra::Volt { owner, limit: Some(limit), .. } if supplied.contains(&owner.0) => limit.v_in_min = 0.0,
                _ => {}
            }
        }
    }

    // 並列の電池などで電圧源だけの閉路ができると解けないので、閉路を作る電池には内部抵抗を入れる
    let mut battery_inner: BTreeMap<EntityId, String> = BTreeMap::new();
    let mut joined: Groups<(i64, i64)> = Groups::new();
    for (s, _, pins) in &batteries {
        let (Some((_, p)), Some((_, m))) = (pins.first(), pins.last()) else { continue };
        if !joined.union(&node_key(*p), &node_key(*m)) {
            let inner = next_internal("b");
            used_keys.insert(node_key(*p));
            component_elements.push(SpiceElement {
                entity_id: s.id,
                name: next_name(&mut seq),
                node_a: inner.clone(),
                node_b: format!("{:?}", node_key(*p)),
                ohms: BRIDGE_OHMS,
                kind: ElementKind::Source,
            });
            battery_inner.insert(s.id, inner);
        }
    }

    // 接地につながっていない回路の基準: 電圧源 (電源・変換器の出力) の負極が接地へ届かなければ 1mΩ で結ぶ。
    // 絶縁された変換器の出力が漏れ抵抗だけで決まる変な電位にならないようにする (共通の帰路を持つ機器と同じ扱い)
    {
        let gnd = format!("{gnd_key:?}");
        let mut groups: Groups<String> = Groups::new();
        let raw = |n: &Node| match n {
            Node::Key(k) => format!("{k:?}"),
            Node::Internal(s) => s.clone(),
        };
        for el in wire_elements.iter().chain(component_elements.iter()).chain(cable_elements.iter()) {
            groups.union(&el.node_a, &el.node_b);
        }
        for x in &extras {
            if let Extra::Volt { plus, minus, .. } = x {
                groups.union(&raw(plus), &raw(minus));
            }
        }
        let battery_ends = |pins: &[(String, Point)]| {
            let end = |p: Point| format!("{:?}", node_key(p));
            Some((end(pins.first()?.1), end(pins.last()?.1)))
        };
        // 配線につながった電池だけを基準に結ぶ (どこにもつながらない電池は、下の漏れ抵抗で解く)
        let wired: BTreeSet<&str> = wire_elements
            .iter()
            .chain(component_elements.iter())
            .chain(cable_elements.iter())
            .flat_map(|el| [el.node_a.as_str(), el.node_b.as_str()])
            .collect();
        let isolated: Vec<(EntityId, String, String)> = batteries
            .iter()
            .filter_map(|(s, _, pins)| {
                let (p, m) = battery_ends(pins)?;
                (wired.contains(p.as_str()) || wired.contains(m.as_str())).then(|| (s.id, m, s.reference.clone()))
            })
            .collect();
        for (_, _, pins) in &batteries {
            if let Some((p, m)) = battery_ends(pins) {
                groups.union(&p, &m);
            }
        }
        if let Some((_, _, pins)) = batteries.first() {
            groups.union(&format!("{:?}", node_key(pins[0].1)), &gnd);
        }
        let mut ties: Vec<(EntityId, String, String)> = Vec::new();
        for (id, m, reference) in isolated {
            if groups.union(&m, &gnd) {
                ties.push((id, m, reference));
            }
        }
        for (id, m, reference) in ties {
            used_keys.insert(gnd_key);
            used_keys.extend(parse_key(&m));
            component_elements.push(SpiceElement {
                entity_id: id,
                name: next_name(&mut seq),
                node_a: m,
                node_b: gnd.clone(),
                ohms: BRIDGE_OHMS,
                kind: ElementKind::Tie,
            });
            warnings.push(crate::t!("{reference}: 接地につながっていない回路のため、負極を接地の基準にしました", "{reference}: the circuit is not connected to ground, so the negative terminal was used as the ground reference"));
        }
        for x in &extras {
            let Extra::Volt { minus, owner, .. } = x else { continue };
            let m = raw(minus);
            if groups.union(&m, &gnd) {
                used_keys.insert(gnd_key);
                component_elements.push(SpiceElement {
                    entity_id: owner.0,
                    name: next_name(&mut seq),
                    node_a: m,
                    node_b: gnd.clone(),
                    ohms: BRIDGE_OHMS,
                    kind: ElementKind::Tie,
                });
                warnings.push(crate::t!("{}: 接地につながっていない回路のため、負極を接地の基準にしました", "{}: the circuit is not connected to ground, so the negative terminal was used as the ground reference"; owner.1));
            }
        }
    }

    // 短絡指定: ネットの最初の接続点から接地へ 1mΩ
    if !opts.shorts.is_empty() {
        let nets = opts.short_nets.clone().unwrap_or_else(|| crate::netlist::extract_netlist(sheet, symbols));
        for name in &opts.shorts {
            // 名前で探し、なければ線番の文字で探す
            let found = nets
                .iter()
                .find(|n| &n.name == name || n.label.as_deref() == Some(name.as_str()))
                .or_else(|| nets.iter().find(|n| n.wire_no.as_deref() == Some(name.as_str())));
            let Some(net) = found else {
                warnings.push(crate::t!("短絡指定のネット {name} が図面にありません", "Net {name} of the short-circuit fault is not on the drawing"));
                continue;
            };
            let point = net.wire_ids.iter().find_map(|id| match sheet.entities.get(id) {
                Some(Entity::Wire(w)) => w.points.first().copied(),
                _ => None,
            });
            let point = point.or_else(|| {
                net.pins.iter().find_map(|np| match sheet.entities.get(&np.entity_id) {
                    Some(Entity::Symbol(s)) => defs
                        .get(s.symbol_id.as_str())
                        .and_then(|d| pin_positions(s, d).into_iter().find(|(n, _)| n == &np.pin).map(|(_, p)| p)),
                    _ => None,
                })
            });
            let Some(point) = point else {
                warnings.push(crate::t!("短絡指定のネット {name} に接続点がありません", "Net {name} of the short-circuit fault has no connection point"));
                continue;
            };
            let k = node_key(point);
            used_keys.insert(k);
            used_keys.insert(gnd_key);
            component_elements.push(SpiceElement {
                entity_id: net.wire_ids.first().copied().unwrap_or_else(|| net.pins[0].entity_id),
                name: next_name(&mut seq),
                node_a: format!("{k:?}"),
                node_b: format!("{gnd_key:?}"),
                ohms: BRIDGE_OHMS,
                kind: ElementKind::Short(name.clone().into()),
            });
            warnings.push(crate::t!("短絡指定: {name}", "Short-circuit fault: {name}"));
        }
    }

    // 故障の短絡: 電線なら始点、ピンならそのピンの点を接地へ 1mΩ
    let pin_name = |id: EntityId, pin: &str| match opts.pin_names.get(&(id, pin.trim().to_string())) {
        Some(name) => name.clone(),
        None => pin.trim().to_string(),
    };
    for f in &opts.faults {
        let crate::model::SimFault::Short { target } = f else { continue };
        let found: Option<(EntityId, Point, Text)> = match target {
            crate::model::FaultTarget::Wire { wire_id } => match sheet.entities.get(wire_id) {
                Some(Entity::Wire(w)) => w.points.first().map(|p| (w.id, *p, Text::new("電線", "wire"))),
                _ => None,
            },
            crate::model::FaultTarget::Pin { entity_id, pin } => match sheet.entities.get(entity_id) {
                Some(Entity::Symbol(s)) => defs.get(s.symbol_id.as_str()).and_then(|d| {
                    pin_positions(s, d)
                        .into_iter()
                        .find(|(n, _)| n.trim() == pin.trim())
                        .map(|(_, p)| (s.id, p, crate::t!("{} ピン{}", "{} pin {}"; s.reference, pin_name(s.id, pin))))
                }),
                _ => None,
            },
        };
        let Some((entity_id, point, label)) = found else {
            let what = match target {
                crate::model::FaultTarget::Wire { wire_id } => crate::t!("電線 {wire_id}", "wire {wire_id}"),
                crate::model::FaultTarget::Pin { entity_id, pin } => crate::t!("部品 {entity_id} のピン{}", "pin {} of part {entity_id}"; pin_name(*entity_id, pin)),
            };
            warnings.push(Text::new(format!("短絡の対象 ({what}) が見つかりません"), format!("The target of the short-circuit fault ({}) was not found", what.get(Lang::En))));
            continue;
        };
        let k = node_key(point);
        used_keys.insert(k);
        used_keys.insert(gnd_key);
        component_elements.push(SpiceElement {
            entity_id,
            name: next_name(&mut seq),
            node_a: format!("{k:?}"),
            node_b: format!("{gnd_key:?}"),
            ohms: BRIDGE_OHMS,
            kind: ElementKind::Short(label.clone()),
        });
        warnings.push(Text::new(format!("短絡指定: {label}"), format!("Short-circuit fault: {}", label.get(Lang::En))));
    }

    // 配線していない電源のピンにも節点を割り当てる (接地とみなすと電源の短絡になり、計算できない)。
    // 両方のピンがどこにもつながらない電源は接地から浮くので、漏れ抵抗を入れて解けるようにする
    let mut floating_source = false;
    for (_, _, pins) in &batteries {
        let mut unwired = true;
        for (_, p) in pins {
            let key = node_key(*p);
            unwired &= used_keys.insert(key) && key != gnd_key;
        }
        floating_source |= unwired;
    }

    // 外した電源と、交流を通す部品のピンも、どこにつながるかを調べられるように節点にする
    if !opts.left_out.is_empty() {
        for (id, pins) in &raw_pin_nodes {
            let passes = matches!(sheet.entities.get(id), Some(Entity::Symbol(s)) if matches!(s.symbol_id.as_str(), "transformer" | "rectifier_bridge"));
            if passes || opts.left_out.contains(id) {
                used_keys.extend(pins.iter().filter_map(|(_, node)| parse_key(node)));
            }
        }
    }

    // ノード命名: GND=0、その他はキー昇順にn1..
    let mut names: BTreeMap<(i64, i64), String> = BTreeMap::new();
    names.insert(gnd_key, "0".into());
    let mut n = 0usize;
    for key in &used_keys {
        names.entry(*key).or_insert_with(|| {
            n += 1;
            format!("n{n}")
        });
    }
    let resolve = |raw: &str, names: &BTreeMap<(i64, i64), String>| -> String {
        match parse_key(raw) {
            Some(key) => names.get(&key).cloned().unwrap_or_else(|| "0".into()),
            None => raw.to_string(), // 部品の内部ノード
        }
    };
    let node_name = |node: &Node| match node {
        Node::Key(k) => names.get(k).cloned().unwrap_or_else(|| "0".into()),
        Node::Internal(s) => s.clone(),
    };
    for el in wire_elements.iter_mut().chain(component_elements.iter_mut()).chain(cable_elements.iter_mut()) {
        el.node_a = resolve(&el.node_a, &names);
        el.node_b = resolve(&el.node_b, &names);
    }
    let terminals = |raw: Vec<(EntityId, (i64, i64), (i64, i64))>| -> Vec<LoadTerminals> {
        raw.into_iter()
            .map(|(entity_id, p, m)| LoadTerminals {
                entity_id,
                plus: node_name(&Node::Key(p)),
                minus: node_name(&Node::Key(m)),
            })
            .collect()
    };
    let (load_terminals, converter_inputs) = (terminals(raw_loads), terminals(raw_inputs));
    let mut supplies: Vec<SupplyTerminals> = batteries
        .iter()
        .enumerate()
        .filter_map(|(i, (s, _, pins))| {
            let (p, m) = (pins.first()?.1, pins.last()?.1);
            Some(SupplyTerminals {
                entity_id: s.id,
                plus: node_name(&Node::Key(node_key(p))),
                minus: node_name(&Node::Key(node_key(m))),
                branch: Some(format!("v{}#branch", i + 1)),
                volts: source_volts(s),
            })
        })
        .collect();
    supplies.extend(raw_supplies.iter().map(|(id, p, m, volts)| SupplyTerminals {
        entity_id: *id,
        plus: node_name(p),
        minus: node_name(m),
        branch: None,
        volts: *volts,
    }));
    supplies.sort_by_key(|s| rank(s.entity_id));
    let pin_nodes = raw_pin_nodes
        .into_iter()
        .map(|(id, list)| {
            let list = list
                .into_iter()
                .filter_map(|(no, raw)| {
                    let key = parse_key(&raw)?;
                    names.get(&key).map(|n| (no, n.clone()))
                })
                .collect();
            (id, list)
        })
        .collect();

    // デッキ本文
    let mut deck = String::from("* MadakeCAD verification\n");
    for (i, (s, _, pins)) in batteries.iter().enumerate() {
        let v = source_volts(s);
        let plus = names
            .get(&node_key(pins[0].1))
            .cloned()
            .unwrap_or_else(|| "0".into());
        let plus = battery_inner.get(&s.id).cloned().unwrap_or(plus);
        let minus = names
            .get(&node_key(pins.last().unwrap().1))
            .cloned()
            .unwrap_or_else(|| "0".into());
        deck.push_str(&format!("V{} {} {} DC {}\n", i + 1, plus, minus, v));
    }
    for x in &extras {
        match x {
            Extra::Volt { name, plus, minus, volts, limit: None, .. } => {
                deck.push_str(&format!("{name} {} {} DC {volts}\n", node_name(plus), node_name(minus)));
            }
            Extra::Volt { name, plus, minus, volts, limit: Some(lim), .. } => {
                // 式の電圧源 (内部ノード {plus}x) → 0V の検出電源 (name) → 出力。検出電源の電流が出力電流
                let (p, m) = (node_name(plus), node_name(minus));
                let v = limited_out_voltage(*volts, name, lim, &node_name(&lim.in_p), &node_name(&lim.in_m));
                deck.push_str(&format!("B{name} {p}x {m} V = {v}\n"));
                deck.push_str(&format!("{name} {p}x {p} DC 0\n"));
            }
            Extra::Amp { name, from, to, amps, both_ways } => {
                // 定電流。ただし端子電圧が 1V を下回ると電流も比例して減る (経路が切れたとき電圧が暴れないように)
                let (f, t) = (node_name(from), node_name(to));
                let lowest = if *both_ways { -1 } else { 0 };
                deck.push_str(&format!("{name} {f} {t} I = {amps}*min(max(v({f},{t}),{lowest}),1)\n"));
            }
            Extra::ConverterInput { name, from, to, out_src, out_p, out_m, eta, limit } => {
                // 入力電流 = 出力電力 / (効率 × 入力電圧)。電圧源の電流は流れ込む向きが正なので符号を反転
                let (f, t) = (node_name(from), node_name(to));
                let (op, om) = (node_name(out_p), node_name(out_m));
                // 理想の出力電圧源は流れ込む向きが正なので反転。制限つきは検出電源 (出力へ流れ出る向きが正)
                let out_i = match limit {
                    None => format!("max(-i({out_src}),0)"),
                    Some(_) => format!("max(i({out_src}),0)"),
                };
                // 入力がつながっていないシートでも解けるように、入力電圧が 1V を下回ると電流も比例して減らす
                deck.push_str(&format!(
                    "{name} {f} {t} I = max(v({op},{om}),0)*{out_i}/({eta}*max(v({f},{t}),1))*min(max(v({f},{t}),0),1)\n"
                ));
            }
        }
    }
    for el in wire_elements.iter().chain(&component_elements).chain(&cable_elements).filter(|el| el.node_a != el.node_b) {
        deck.push_str(&format!(
            "{} {} {} {}\n",
            el.name, el.node_a, el.node_b, el.ohms
        ));
    }
    // 負荷の電流源の先が開いていても解けるように、漏れ抵抗を入れる
    let has_loads = extras.iter().any(|x| matches!(x, Extra::Amp { .. }));
    if has_roles || floating_source || has_loads {
        deck.push_str(&format!(".options rshunt={SHUNT_OHMS}\n"));
    }

    // 素子の行 (名前 節点 節点 …) の節点が、解に値が要る節点
    let nodes: BTreeSet<String> = deck
        .lines()
        .filter(|line| !line.starts_with(['*', '.']))
        .flat_map(|line| line.split_whitespace().skip(1).take(2))
        .filter(|node| *node != "0")
        .map(str::to_ascii_lowercase)
        .collect();
    // 両端が同じ節点で、ほかに何もつながらない電線は、電圧が決まらないので除く
    wire_elements.retain(|el| el.node_a != el.node_b || el.node_a == "0" || nodes.contains(&el.node_a));
    let nodes = nodes.into_iter().collect();

    Ok(SpiceDeck {
        supplies,
        device_warnings,
        open_at_rest: open_at_rest.into_iter().collect(),
        deck,
        voltage,
        wire_elements,
        component_elements,
        cable_elements,
        load_terminals,
        converter_inputs,
        pin_nodes,
        warnings,
        nodes,
    })
}

/// "(x, y)" 形式のデバッグキーを読む。内部ノード名なら None。
fn parse_key(raw: &str) -> Option<(i64, i64)> {
    let t = raw.strip_prefix('(')?.strip_suffix(')')?;
    let mut it = t.split(',').map(|s| s.trim().parse::<i64>());
    match (it.next(), it.next()) {
        (Some(Ok(x)), Some(Ok(y))) => Some((x, y)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::model::*;
    use crate::symbol::ContactPosition;
    use crate::symbol::sheet_symbol_defs;
    use std::collections::BTreeMap;
    use uuid::Uuid;

    fn symbol(sym: &str, reference: &str, x: f64, y: f64, value: &str) -> Entity {
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: sym.into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: Default::default(),
        })
    }

    fn wire(points: &[(f64, f64)], sq: f64, length_m: Option<f64>) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            color: "red".into(),
            sq,
            length_m,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    }

    fn sheet_with(entities: Vec<Entity>) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        for e in entities {
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    /// A series circuit with its switch operated converts to a SPICE deck: one voltage source, ground at the battery minus pin, one resistor per wire (rho*L/A) plus component bridges, and a current source that draws the load's current_a.
    /// スイッチを操作した直列回路はSPICEデッキに変換される: 電圧源1つ・battery負極がGND・ワイヤごとの抵抗(ρL/A)・部品の橋・負荷の属性 current_a を流す電流源。
    #[test]
    fn series_circuit_builds_deck_with_source_ground_and_resistors() {
        let mut lamp = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "lamp".into(),
            at: Point::new(190.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "L1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        lamp.attrs.insert("current_a".into(), "2".into());
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 60.0, 100.0, "DC24V"),
            symbol("fuse", "F1", 100.0, 100.0, "5A"),
            symbol("switch_spst", "SW1", 140.0, 100.0, ""),
            Entity::Symbol(lamp),
            wire(&[(67.5, 100.0), (92.5, 100.0)], 0.75, Some(2.0)),
            wire(&[(107.5, 100.0), (132.5, 100.0)], 0.75, Some(2.0)),
            wire(&[(147.5, 100.0), (182.5, 100.0)], 0.75, Some(2.0)),
            wire(
                &[
                    (197.5, 100.0),
                    (220.0, 100.0),
                    (220.0, 140.0),
                    (40.0, 140.0),
                    (40.0, 100.0),
                    (52.5, 100.0),
                ],
                0.75,
                Some(2.0),
            ),
        ]);
        let opts = DeckOptions { operated: vec!["SW1".into()], ..Default::default() };
        let deck = build_deck_with(&sheet, &sheet_symbol_defs(&sheet), &opts).expect("deck");
        assert!((deck.voltage - 24.0).abs() < 1e-9);
        // 電圧源とGND(0)がある
        assert!(deck.deck.contains("DC 24"), "{}", deck.deck);
        assert!(deck.deck.lines().any(|l| l.starts_with('V') && l.contains(" 0 ")), "{}", deck.deck);
        // ワイヤ4本 → 抵抗4本、R = 0.0175*2/0.75
        assert_eq!(deck.wire_elements.len(), 4);
        for el in &deck.wire_elements {
            assert!((el.ohms - 0.0175 * 2.0 / 0.75).abs() < 1e-9, "{el:?}");
        }
        // 部品: ヒューズ・スイッチ・負荷の電流の検出 (どれも1mΩ) と、負荷の電流源
        let ohms: Vec<f64> = deck.component_elements.iter().map(|e| e.ohms).collect();
        assert_eq!(ohms.iter().filter(|&&o| (o - BRIDGE_OHMS).abs() < 1e-12).count(), 3, "{ohms:?}");
        assert_eq!(deck.deck.lines().filter(|l| l.starts_with("BL") && l.contains("I = 2*")).count(), 1, "{}", deck.deck);
        // デッキの素子行数 = 電圧源1 + 抵抗7
        let elems = deck.deck.lines().filter(|l| l.starts_with('R') || l.starts_with('V')).count();
        assert_eq!(elems, 8, "{}", deck.deck);
    }

    /// A junction resting mid-wire splits that wire's resistance proportionally to the geometric length on each side.
    /// ワイヤ途中のジャンクションは、その位置の幾何学的長さ比でワイヤ抵抗を分割する。
    #[test]
    fn junction_splits_wire_resistance_proportionally() {
        let j = Entity::Junction(Junction {
            id: Uuid::new_v4(),
            at: Point::new(40.0, 0.0),
        });
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", -10.0, 0.0, "24"),
            wire(&[(-2.5, 0.0), (0.0, 0.0)], 0.75, None),
            // 全長100mm=実長10m。ジャンクション位置40mmで 4m:6m に分割される
            wire(&[(0.0, 0.0), (100.0, 0.0)], 1.0, Some(10.0)),
            j,
            wire(&[(40.0, 0.0), (40.0, 20.0)], 0.75, None),
        ]);
        let deck = build_deck(&sheet, &sheet_symbol_defs(&sheet)).expect("deck");
        let split: Vec<f64> = deck
            .wire_elements
            .iter()
            .filter(|e| (e.ohms - 0.07).abs() < 1e-9 || (e.ohms - 0.105).abs() < 1e-9)
            .map(|e| e.ohms)
            .collect();
        assert_eq!(split.len(), 2, "{:?}", deck.wire_elements);
        // 長さ未設定のワイヤは微小抵抗
        assert!(
            deck.wire_elements.iter().filter(|e| (e.ohms - BRIDGE_OHMS).abs() < 1e-12).count() >= 2,
            "{:?}",
            deck.wire_elements
        );
    }

    /// Same-named net labels in different places are one node, with no resistance between them.
    /// 離れた場所にある同じ名前のネットラベルは1つの節点になり、間に抵抗は入りません。
    #[test]
    fn same_name_labels_are_one_node() {
        let mk_label = |x: f64, y: f64| {
            Entity::NetLabel(NetLabel {
                id: Uuid::new_v4(),
                at: Point::new(x, y),
                name: "N-P1".into(),
                rotation: 0,
                attrs: Default::default(),
            })
        };
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", -10.0, 0.0, "24"),
            wire(&[(-2.5, 0.0), (20.0, 0.0)], 0.75, None),
            mk_label(20.0, 0.0),
            wire(&[(100.0, 50.0), (120.0, 50.0)], 0.75, None),
            mk_label(100.0, 50.0),
        ]);
        let deck = build_deck(&sheet, &sheet_symbol_defs(&sheet)).expect("deck");
        assert!(deck.component_elements.is_empty(), "{:?}", deck.component_elements);
        let [a, b] = &deck.wire_elements[..] else { panic!("{:?}", deck.wire_elements) };
        assert!([&a.node_a, &a.node_b].iter().any(|n| [&b.node_a, &b.node_b].contains(n)), "{}", deck.deck);
    }

    /// Spaces around a label name do not make another net: " P24 " and "P24" are one node, as in the netlist.
    /// ラベル名の前後の空白では別のネットにならない。「 P24 」と「P24」はネットリストと同じく1つのノードになる。
    #[test]
    fn spaces_around_a_label_name_do_not_split_the_node() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", -10.0, 0.0, "24"),
            wire(&[(-2.5, 0.0), (50.0, 0.0)], 0.75, None),
            wire(&[(100.0, 50.0), (150.0, 50.0)], 0.75, None),
            label("P24", 50.0, 0.0),
            label(" P24 ", 100.0, 50.0),
        ]);
        let deck = build_deck(&sheet, &sheet_symbol_defs(&sheet)).expect("deck");
        let [a, b] = &deck.wire_elements[..] else { panic!("{:?}", deck.wire_elements) };
        assert!([&a.node_a, &a.node_b].iter().any(|n| [&b.node_a, &b.node_b].contains(n)), "{}", deck.deck);
    }

    fn label(name: &str, x: f64, y: f64) -> Entity {
        Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(x, y), name: name.into(), rotation: 0, attrs: Default::default() })
    }

    fn lamp(reference: &str, x: f64, y: f64, current: &str) -> Entity {
        let mut e = symbol("lamp", reference, x, y, "");
        if let Entity::Symbol(s) = &mut e {
            s.attrs.insert("current_a".into(), current.into());
        }
        e
    }

    /// 解いて、部品ごとの負荷の電流 (参照記号 → A) と端子電圧を返す。ngspice が無ければ None。
    fn solved_loads(sheet: &Sheet, defs: &[SymbolDef]) -> Option<BTreeMap<String, (f64, f64)>> {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return None;
        };
        let deck = build_deck(sheet, defs).unwrap();
        let volts = crate::ngspice::run_op(&exe, &deck.deck, &deck.nodes).unwrap_or_else(|e| panic!("{e}\n{}", deck.deck));
        let at = |n: &str| if n == "0" { 0.0 } else { volts[n] };
        let mut out = BTreeMap::new();
        for t in &deck.load_terminals {
            let Some(Entity::Symbol(s)) = sheet.entities.get(&t.entity_id) else { continue };
            let el = deck.component_elements.iter().find(|e| e.entity_id == s.id && e.kind == ElementKind::Load).unwrap();
            let amps = (at(&el.node_a) - at(&el.node_b)).abs() / el.ohms;
            out.insert(s.reference.clone(), (amps, (at(&t.plus) - at(&t.minus)).abs()));
        }
        Some(out)
    }

    /// Forty 1 A lamps connected through net labels each see the full source voltage, however many labels there are.
    /// ネットラベルでつないだ 1A のランプが40個あっても、どのランプにも電源とほぼ同じ電圧がかかります。
    #[test]
    fn many_labelled_loads_see_the_source_voltage() {
        let mut entities = vec![
            symbol("battery", "BT1", 20.0, 0.0, "24"),
            wire(&[(12.5, 0.0), (0.0, 0.0)], 100.0, None),
            label("P24", 0.0, 0.0),
            wire(&[(27.5, 0.0), (40.0, 0.0)], 100.0, None),
            label("N24", 40.0, 0.0),
        ];
        for i in 1..=40 {
            let y = 20.0 * i as f64;
            entities.extend([
                lamp(&format!("L{i}"), 20.0, y, "1"),
                wire(&[(12.5, y), (0.0, y)], 0.75, None),
                label("P24", 0.0, y),
                wire(&[(27.5, y), (40.0, y)], 0.75, None),
                label("N24", 40.0, y),
            ]);
        }
        let sheet = sheet_with(entities);
        let Some(loads) = solved_loads(&sheet, &sheet_symbol_defs(&sheet)) else { return };
        assert_eq!(loads.len(), 40);
        for (reference, (amps, volts)) in loads {
            assert!((amps - 1.0).abs() < 1e-3 && volts > 23.9, "{reference}: {amps}A {volts}V");
        }
    }

    /// Two batteries joined in parallel by labels placed directly on their terminals are still calculated.
    /// 端子に直接置いたネットラベルで2つの電池を並列につないでも、回路計算ができます。
    #[test]
    fn batteries_in_parallel_through_labels_are_solved() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 0.0, "24"),
            label("P24", 12.5, 0.0),
            label("N24", 27.5, 0.0),
            symbol("battery", "BT2", 20.0, 40.0, "24"),
            label("P24", 12.5, 40.0),
            label("N24", 27.5, 40.0),
            lamp("L1", 20.0, 80.0, "2"),
            label("P24", 12.5, 80.0),
            label("N24", 27.5, 80.0),
        ]);
        let Some(loads) = solved_loads(&sheet, &sheet_symbol_defs(&sheet)) else { return };
        assert!((loads["L1"].0 - 2.0).abs() < 1e-3, "{loads:?}");
    }

    /// A wire whose two ends carry the same net label is short-circuited by the label and does not stop the calculation.
    /// 両端に同じ名前のネットラベルがある電線があっても、回路計算ができます。
    #[test]
    fn a_wire_between_two_labels_of_one_name_is_harmless() {
        for connected in [true, false] {
            let name = if connected { "P24" } else { "X" };
            let sheet = sheet_with(vec![
                symbol("battery", "BT1", 20.0, 0.0, "24"),
                label("P24", 12.5, 0.0),
                label("N24", 27.5, 0.0),
                lamp("L1", 20.0, 80.0, "2"),
                label("P24", 12.5, 80.0),
                label("N24", 27.5, 80.0),
                label(name, 0.0, 120.0),
                wire(&[(0.0, 120.0), (40.0, 120.0)], 0.75, None),
                label(name, 40.0, 120.0),
            ]);
            let Some(loads) = solved_loads(&sheet, &sheet_symbol_defs(&sheet)) else { return };
            assert!((loads["L1"].0 - 2.0).abs() < 1e-3, "{loads:?}");
        }
    }

    /// Two separate circuits of 24 V and 12 V on one drawing each give their lamp its own current.
    /// 24V と 12V の別々の回路があっても、それぞれのランプには属性 current_a の電流が流れます。
    #[test]
    fn a_lamp_draws_its_own_current_whatever_the_other_supply() {
        let mut entities = Vec::new();
        for (i, volts) in ["24", "12"].iter().enumerate() {
            let y = 50.0 * i as f64;
            entities.extend([
                symbol("battery", &format!("BT{i}"), 20.0, y, volts),
                lamp(&format!("L{i}"), 80.0, y, "10"),
                wire(&[(27.5, y), (72.5, y)], 5.5, None),
                wire(&[(87.5, y), (87.5, y + 20.0), (12.5, y + 20.0), (12.5, y)], 5.5, None),
            ]);
        }
        let sheet = sheet_with(entities);
        let Some(loads) = solved_loads(&sheet, &sheet_symbol_defs(&sheet)) else { return };
        assert!((loads["L0"].0 - 10.0).abs() < 1e-3 && (loads["L0"].1 - 24.0).abs() < 0.1, "{loads:?}");
        assert!((loads["L1"].0 - 10.0).abs() < 1e-3 && (loads["L1"].1 - 12.0).abs() < 0.1, "{loads:?}");
    }

    /// A lamp draws its current whichever of its two terminals is on the plus side.
    /// ランプは、2つの端子のどちらを電源の + 側につないでも同じ電流が流れます。
    #[test]
    fn a_lamp_has_no_polarity() {
        for (plus, minus) in [("P24", "N24"), ("N24", "P24")] {
            let sheet = sheet_with(vec![
                symbol("battery", "BT1", 20.0, 0.0, "24"),
                label("P24", 12.5, 0.0),
                label("N24", 27.5, 0.0),
                lamp("L1", 20.0, 80.0, "2"),
                label(plus, 12.5, 80.0),
                label(minus, 27.5, 80.0),
            ]);
            let Some(loads) = solved_loads(&sheet, &sheet_symbol_defs(&sheet)) else { return };
            assert!((loads["L1"].0 - 2.0).abs() < 1e-3, "{plus}: {loads:?}");
        }
    }

    /// Two lamps in series are solved, and the current of the smaller lamp flows through both.
    /// 直列の2つのランプも計算でき、どちらにも電流の小さいほうの値が流れます。
    #[test]
    fn lamps_in_series_are_solved() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 20.0, 0.0, "24"),
            label("P24", 12.5, 0.0),
            label("N24", 27.5, 0.0),
            lamp("L1", 20.0, 80.0, "1"),
            lamp("L2", 60.0, 80.0, "2"),
            label("P24", 12.5, 80.0),
            wire(&[(27.5, 80.0), (52.5, 80.0)], 0.75, None),
            label("N24", 67.5, 80.0),
        ]);
        let Some(loads) = solved_loads(&sheet, &sheet_symbol_defs(&sheet)) else { return };
        assert!(loads.values().all(|(amps, _)| (amps - 1.0).abs() < 1e-3), "{loads:?}");
    }

    /// A return path through two ground marks (symbols with a net name) with no wire between them is one connected node in the deck.
    /// 間に配線の無い2つの接地の印 (ネット名を持つシンボル) を通る帰り道は、デッキでも1つにつながったノードになる。
    #[test]
    fn a_return_path_through_two_ground_marks_is_one_node() {
        let far = wire(&[(100.0, 50.0), (120.0, 50.0)], 0.75, None);
        let far_id = far.id();
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", -10.0, 0.0, "24"),
            // battery負極 (-2.5,0) から1つ目の印へ
            wire(&[(-2.5, 0.0), (20.0, 0.0)], 0.75, None),
            symbol("test_ground_mark", "", 20.0, 0.0, ""),
            // 離れた2つ目の印から先の配線
            far,
            symbol("test_ground_mark", "", 100.0, 50.0, ""),
        ]);
        let mut symbols = crate::symbol::builtin_symbols();
        symbols.push(crate::symbol::test_net_mark("test_ground_mark", "GND"));
        let deck = build_deck(&sheet, &symbols).expect("deck");
        // 素子の両端を結んで、GND (0) と同じかたまりに入るノードを集める
        let elements: Vec<&SpiceElement> = deck.wire_elements.iter().chain(&deck.component_elements).collect();
        let mut joined: std::collections::BTreeSet<&str> = ["0"].into();
        loop {
            let before = joined.len();
            for e in &elements {
                if joined.contains(e.node_a.as_str()) || joined.contains(e.node_b.as_str()) {
                    joined.insert(&e.node_a);
                    joined.insert(&e.node_b);
                }
            }
            if joined.len() == before {
                break;
            }
        }
        let far_el = deck.wire_elements.iter().find(|e| e.entity_id == far_id).expect("far wire element");
        assert!(joined.contains(far_el.node_a.as_str()) && joined.contains(far_el.node_b.as_str()), "{}", deck.deck);
    }

    /// 素子の両端を結んで、GND (0) と同じかたまりに入るノード。
    fn ground_cluster(deck: &SpiceDeck) -> std::collections::BTreeSet<String> {
        let elements: Vec<&SpiceElement> = deck.wire_elements.iter().chain(&deck.component_elements).collect();
        let mut joined: std::collections::BTreeSet<String> = ["0".to_string()].into();
        loop {
            let before = joined.len();
            for e in &elements {
                if joined.contains(&e.node_a) || joined.contains(&e.node_b) {
                    joined.insert(e.node_a.clone());
                    joined.insert(e.node_b.clone());
                }
            }
            if joined.len() == before {
                return joined;
            }
        }
    }

    /// Two power rails with the same value and no wire between them are one node in the deck, like two ground marks; a different value is not joined.
    /// 間に配線の無い、同じ値の2つの電源の印は、接地の印と同じにデッキでも1つのノードになる。値が違えばつながらない。
    #[test]
    fn power_rails_with_the_same_value_are_one_node_in_the_deck() {
        for (second, joined) in [("GND", true), ("V5", false)] {
            let far = wire(&[(100.0, 50.0), (120.0, 50.0)], 0.75, None);
            let far_id = far.id();
            let sheet = sheet_with(vec![
                symbol("battery", "BT1", -10.0, 0.0, "24"),
                wire(&[(-2.5, 0.0), (20.0, 0.0)], 0.75, None),
                symbol("power_rail", "", 20.0, 0.0, "GND"),
                far,
                symbol("power_rail", "", 100.0, 50.0, second),
            ]);
            let deck = build_deck(&sheet, &crate::symbol::builtin_symbols()).expect("deck");
            let cluster = ground_cluster(&deck);
            let el = deck.wire_elements.iter().find(|e| e.entity_id == far_id).expect("far wire element");
            assert_eq!(cluster.contains(&el.node_a) && cluster.contains(&el.node_b), joined, "{second}: {}", deck.deck);
        }
    }

    /// A connector contact on a wire is a zero-ohm pass-through in the deck: the wire beyond it is in the same node cluster as the wire before it.
    /// 配線の途中のコネクタ接点は、デッキでは 0Ω の素通し (同番号ピンの橋) になり、接点の先の配線は手前の配線と同じかたまりに入る。
    #[test]
    fn a_connector_contact_is_a_pass_through_in_the_deck() {
        let far = wire(&[(32.5, 0.0), (60.0, 0.0)], 0.75, None);
        let far_id = far.id();
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", -10.0, 0.0, "24"),
            wire(&[(-2.5, 0.0), (27.5, 0.0)], 0.75, None),
            symbol("connector_contact", "J7", 30.0, 0.0, "1"),
            far,
        ]);
        let deck = build_deck(&sheet, &crate::symbol::builtin_symbols()).expect("deck");
        let cluster = ground_cluster(&deck);
        let el = deck.wire_elements.iter().find(|e| e.entity_id == far_id).expect("far wire element");
        assert!(cluster.contains(&el.node_a) && cluster.contains(&el.node_b), "{}", deck.deck);
        assert!(deck.component_elements.iter().any(|e| matches!(&e.kind, ElementKind::Pin(n) if n == "1") && (e.ohms - BRIDGE_OHMS).abs() < 1e-12));
    }

    /// Parts the simulator has no model for (transistor, photocoupler, op-amp, TVS diode) put no element in the deck, as every role-less part does today: current does not flow through them.
    /// シミュレーションに模型の無い部品 (トランジスタ・フォトカプラ・オペアンプ・TVS) は、役割の無い部品が今そうであるように、デッキに素子を作らない。電流はその部品を通らない。
    #[test]
    fn parts_without_a_model_add_no_elements() {
        let base = vec![symbol("battery", "BT1", -10.0, 0.0, "24"), wire(&[(-2.5, 0.0), (20.0, 0.0)], 0.75, None)];
        let plain = build_deck(&sheet_with(base.clone()), &crate::symbol::builtin_symbols()).expect("deck");
        for id in ["transistor_npn", "transistor_pnp", "photocoupler", "opamp", "tvs_diode"] {
            let mut v = base.clone();
            v.push(symbol(id, "Q1", 60.0, 40.0, ""));
            let deck = build_deck(&sheet_with(v), &crate::symbol::builtin_symbols()).expect("deck");
            assert_eq!(deck.component_elements.len(), plain.component_elements.len(), "{id}");
        }
    }

    /// A drawing without a power source cannot be converted (explicit NoSource error).
    /// 電源の無い図面は変換できない(明示的なNoSourceエラー)。
    #[test]
    fn no_battery_is_an_error() {
        let sheet = sheet_with(vec![wire(&[(0.0, 0.0), (10.0, 0.0)], 0.75, None)]);
        assert_eq!(
            build_deck(&sheet, &sheet_symbol_defs(&sheet)).unwrap_err(),
            SpiceError::NoSource
        );
    }

    /// 役割付きのユーザーシンボル (JSON で定義)。
    fn role_symbol(id: &str, role: &str, pins: &[(&str, f64)], sim_pins: &[&str]) -> SymbolDef {
        let pins: Vec<serde_json::Value> =
            pins.iter().map(|(n, y)| serde_json::json!({"number": n, "at": {"x": 0.0, "y": y}})).collect();
        serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "name_ja": id, "category": "user", "ref_prefix": "X",
            "primitives": [], "pins": pins, "free_pins": true,
            "sim": {"role": role, "pins": sim_pins}
        }))
        .unwrap()
    }

    /// A drawing whose only source is a user symbol with the source role can be converted: the source's minus pin is ground, the load becomes a constant current source, and every node gets a high-value shunt so isolated parts still solve.
    /// 電源が「電源の役割を付けたユーザーシンボル」だけの図面も変換できる: 電源の負極が接地になり、負荷は定電流源になり、浮いた部分も解けるよう全ノードに大きな漏れ抵抗が入る。
    #[test]
    fn a_user_source_and_load_become_spice_sources() {
        let defs = vec![
            role_symbol("u_src", "source", &[("+", 0.0), ("-", 10.0)], &["+", "-"]),
            role_symbol("u_load", "load", &[("+", 0.0), ("-", 10.0)], &["+", "-"]),
        ];
        let mut load = symbol("u_load", "LD1", 50.0, 100.0, "");
        if let Entity::Symbol(s) = &mut load {
            s.attrs.insert("current_a".into(), "2".into());
        }
        let sheet = sheet_with(vec![
            symbol("u_src", "BT1", 0.0, 100.0, "DC12V"),
            load,
            wire(&[(0.0, 100.0), (50.0, 100.0)], 0.75, None),
            wire(&[(50.0, 110.0), (0.0, 110.0)], 0.75, None),
        ]);
        let deck = build_deck(&sheet, &defs).unwrap();
        assert!((deck.voltage - 12.0).abs() < 1e-9, "電圧は値の文字から");
        assert!(deck.deck.lines().any(|l| l.starts_with('V') && l.contains(" DC 12")), "{}", deck.deck);
        assert!(deck.deck.lines().any(|l| l.starts_with("BL") && l.contains("I = 2*")), "{}", deck.deck);
        assert!(deck.deck.contains(".options rshunt="), "{}", deck.deck);
        assert_eq!(deck.load_terminals.len(), 1);
        // 負荷の − から電線1本で電源の − (接地 0) へ戻る
        let minus = &deck.load_terminals[0].minus;
        assert!(
            deck.wire_elements.iter().any(|w| (w.node_a == *minus && w.node_b == "0") || (w.node_b == *minus && w.node_a == "0")),
            "{}",
            deck.deck
        );
    }

    /// When a built-in battery and a user source are both on the sheet, ground is the battery's minus pin.
    /// 同梱の battery と電源の役割のユーザーシンボルが両方あるときは、battery の負極が接地になる。
    #[test]
    fn a_built_in_battery_is_ground_before_a_user_source() {
        let defs: Vec<SymbolDef> = sheet_symbol_defs(&sheet_with(vec![symbol("battery", "BT1", 0.0, 0.0, "DC24V")]))
            .into_iter()
            .chain([role_symbol("u_src", "source", &[("+", 0.0), ("-", 10.0)], &["+", "-"])])
            .collect();
        let sheet = sheet_with(vec![
            symbol("u_src", "BT2", 100.0, 100.0, "12"),
            symbol("battery", "BT1", 0.0, 0.0, "DC24V"),
        ]);
        let deck = build_deck(&sheet, &defs).unwrap();
        assert!((deck.voltage - 24.0).abs() < 1e-9, "{}", deck.deck);
        assert!(deck.deck.lines().any(|l| l.starts_with("V1 ") && l.contains(" 0 DC 24")), "{}", deck.deck);
    }

    /// A drawing of built-in symbols without a load that has a current gets no shunt option.
    /// 電流を入力した負荷がない、同梱シンボルだけの図面には、漏れ抵抗の指定を足さない。
    #[test]
    fn a_built_in_only_drawing_gets_no_shunt_option() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 0.0, 0.0, "DC24V"),
            wire(&[(0.0, 0.0), (10.0, 0.0)], 0.75, None),
        ]);
        let deck = build_deck(&sheet, &sheet_symbol_defs(&sheet)).unwrap();
        assert!(!deck.deck.contains("rshunt"), "{}", deck.deck);
    }

    /// A two-pole breaker with the fuse role and pins numbered 1 to 4 conducts per pole (1-2 and 3-4), never between the poles, as built-in multi-pole devices do.
    /// ヒューズの役割を付けたピン番号1〜4の2極ブレーカーは、同梱の多極機器と同じく極ごと (1-2 と 3-4) に導通し、極どうしはつながない。
    #[test]
    fn a_two_pole_protective_device_conducts_per_pole() {
        let pins: Vec<serde_json::Value> = [("1", 0.0, 0.0), ("2", 10.0, 0.0), ("3", 0.0, 5.0), ("4", 10.0, 5.0)]
            .iter()
            .map(|(n, x, y)| serde_json::json!({"number": n, "at": {"x": x, "y": y}}))
            .collect();
        let breaker: SymbolDef = serde_json::from_value(serde_json::json!({
            "id": "u_mcb", "name": "mcb", "name_ja": "mcb", "category": "user", "ref_prefix": "Q",
            "primitives": [], "pins": pins, "free_pins": true, "sim": {"role": "fuse"}
        }))
        .unwrap();
        let defs = vec![role_symbol("u_src", "source", &[("+", 0.0), ("-", 10.0)], &["+", "-"]), breaker];
        let sheet = sheet_with(vec![symbol("u_src", "BT1", 0.0, 100.0, "24"), symbol("u_mcb", "Q1", 40.0, 100.0, "")]);
        let deck = build_deck(&sheet, &defs).unwrap();
        let bridges: Vec<&SpiceElement> =
            deck.component_elements.iter().filter(|e| e.kind == ElementKind::Bridge).collect();
        assert_eq!(bridges.len(), 2, "{bridges:?}");
        assert_ne!(bridges[0].node_a, bridges[1].node_a, "極どうしはつながない");
    }

    /// A symbol with the "none" role takes no part in the circuit: it neither bridges its pins nor acts as a load.
    /// 役割「なし」のシンボルは回路に加わらない: ピンどうしをつながず、負荷にもならない。
    #[test]
    fn a_symbol_with_no_role_adds_no_element() {
        let defs = vec![
            role_symbol("u_src", "source", &[("+", 0.0), ("-", 10.0)], &["+", "-"]),
            role_symbol("u_lamp", "none", &[("1", 0.0), ("2", 10.0)], &[]),
        ];
        let sheet = sheet_with(vec![symbol("u_src", "BT1", 0.0, 100.0, "24"), symbol("u_lamp", "H1", 40.0, 100.0, "")]);
        let deck = build_deck(&sheet, &defs).unwrap();
        let h1 = match sheet.entities.values().find(|e| matches!(e, Entity::Symbol(s) if s.reference == "H1")) {
            Some(e) => e.id(),
            None => unreachable!(),
        };
        assert!(deck.component_elements.iter().all(|el| el.entity_id != h1), "{:?}", deck.component_elements);
    }

    /// Deck output is deterministic across runs, and the ground node 0 is the battery's minus pin.
    /// デッキ出力は毎回同一(決定的)で、GNDノード0はbatteryの負極ピンになる。
    #[test]
    fn node_names_are_deterministic_and_ground_is_battery_minus() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 60.0, 100.0, "DC24V"),
            wire(&[(67.5, 100.0), (92.5, 100.0)], 0.75, None),
        ]);
        let d1 = build_deck(&sheet, &sheet_symbol_defs(&sheet)).expect("deck");
        let d2 = build_deck(&sheet, &sheet_symbol_defs(&sheet)).expect("deck");
        assert_eq!(d1.deck, d2.deck, "決定的な出力");
        // battery負極(pin2 = 67.5,100)がGND → ワイヤ素子の片側が"0"
        let w = &d1.wire_elements[0];
        assert!(w.node_a == "0" || w.node_b == "0", "{w:?}");
        let _ = BTreeMap::<String, f64>::new();
    }

    /// The deck lists every node the solver has to give a value for, and ground is not in the list.
    /// SPICEの回路には値が必要な節点の一覧が付き、接地は一覧に入らない。
    #[test]
    fn the_deck_lists_its_nodes_without_ground() {
        let sheet = sheet_with(vec![
            symbol("battery", "BT1", 60.0, 100.0, "DC24V"),
            symbol("fuse", "F1", 100.0, 100.0, "5A"),
            wire(&[(67.5, 100.0), (92.5, 100.0)], 0.75, None),
            wire(&[(107.5, 100.0), (120.0, 100.0), (120.0, 140.0), (52.5, 140.0), (52.5, 100.0)], 0.75, None),
        ]);
        let deck = build_deck(&sheet, &sheet_symbol_defs(&sheet)).unwrap();
        assert_eq!(deck.nodes, ["n1", "n2", "n3"].map(String::from), "{}", deck.deck);
    }

    /// The nodes inside a current-limited converter are in the list too.
    /// 電流制限のある変換器の内部の節点も、一覧に入る。
    #[test]
    fn the_nodes_inside_a_limited_converter_are_listed() {
        let conv = role_symbol("t_conv", "converter", &[("1", 0.0), ("2", 10.0), ("3", 20.0), ("4", 30.0)], &["1", "2", "3", "4"]);
        let mut sheet = sheet_with(vec![
            symbol("battery", "BT1", 60.0, 100.0, "DC24V"),
            symbol("t_conv", "U1", 150.0, 100.0, "12"),
        ]);
        for e in sheet.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == "U1" {
                    s.attrs.insert("i_limit_a".into(), "1".into());
                }
            }
        }
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(conv);
        let deck = build_deck(&sheet, &defs).unwrap();
        for node in ["ci1", "co2", "co2x"] {
            assert!(deck.nodes.iter().any(|n| n == node), "{node}: {:?}\n{}", deck.nodes, deck.deck);
        }
        assert!(deck.nodes.iter().all(|n| n != "0"));
    }

    /// 電源と指定したシンボル1つ (参照記号 K1) の図面のデッキを作り、その部品の橋がつなぐピンの組を返す。
    fn bridged_pins(symbol_id: &str, extra: Vec<Entity>, defs: &[SymbolDef], opts: &DeckOptions) -> (Vec<(String, String)>, Vec<String>) {
        let device = symbol(symbol_id, "K1", 100.0, 100.0, "");
        let id = device.id();
        let mut entities = vec![symbol("battery", "BT1", 0.0, 0.0, "DC24V"), device];
        entities.extend(extra);
        let sheet = sheet_with(entities);
        let mut all = crate::symbol::builtin_symbols();
        all.extend(defs.iter().cloned());
        let deck = build_deck_with(&sheet, &all, opts).expect("deck");
        let nodes = &deck.pin_nodes.iter().find(|(e, _)| *e == id).expect("pin nodes").1;
        let pin_at = |node: &str| nodes.iter().find(|(_, n)| n == node).map(|(no, _)| no.clone()).unwrap_or_default();
        let pairs = deck
            .component_elements
            .iter()
            .filter(|e| e.entity_id == id && e.kind == ElementKind::Bridge)
            .map(|e| (pin_at(&e.node_a), pin_at(&e.node_b)))
            .collect();
        (pairs, deck.warnings.into_iter().map(String::from).collect())
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    fn operate(reference: &str) -> DeckOptions {
        DeckOptions { operated: vec![reference.into()], ..Default::default() }
    }

    fn all_closed(changeover: ContactPosition) -> DeckOptions {
        DeckOptions { contacts: ContactMode::AllClosed { changeover }, ..Default::default() }
    }

    fn sim_state_override() -> DeckOptions {
        let attrs = [("sim_state".to_string(), "operated".to_string())].into_iter().collect();
        DeckOptions { overrides: [("K1".to_string(), attrs)].into_iter().collect(), ..Default::default() }
    }

    /// In the calculation a changeover contact that is not operated connects only the common terminal and the break side.
    /// 回路計算では、操作していないc接点は共通端子とb接点側だけをつなぎます。
    #[test]
    fn a_changeover_at_rest_bridges_the_break_side() {
        let (got, _) = bridged_pins("relay_contact_co", vec![], &[], &DeckOptions::default());
        assert_eq!(got, pairs(&[("11", "12")]));
    }

    /// In the calculation an operated changeover contact connects only the common terminal and the make side.
    /// 回路計算では、操作したc接点は共通端子とa接点側だけをつなぎます。
    #[test]
    fn an_operated_changeover_bridges_the_make_side() {
        let (got, _) = bridged_pins("relay_contact_co", vec![], &[], &operate("K1"));
        assert_eq!(got, pairs(&[("11", "14")]));
    }

    /// A make contact is open in the calculation until the device is operated.
    /// a接点は、機器を操作するまで回路計算では開いています。
    #[test]
    fn a_make_contact_closes_only_when_operated() {
        assert!(bridged_pins("relay_contact_no", vec![], &[], &DeckOptions::default()).0.is_empty());
        assert_eq!(bridged_pins("relay_contact_no", vec![], &[], &operate("K1")).0, pairs(&[("1", "2")]));
    }

    /// Replacing the attribute sim_state with operated for one run also operates the device.
    /// 属性 sim_state を operated に置き換えても、機器を操作した状態で計算します。
    #[test]
    fn a_sim_state_override_operates_the_device() {
        assert_eq!(bridged_pins("relay_contact_no", vec![], &[], &sim_state_override()).0, pairs(&[("1", "2")]));
    }

    /// Operating one symbol of a reference through its attribute operates every symbol with that reference, such as a relay coil and its contacts.
    /// 1つのシンボルの属性で操作状態にすると、コイルと接点のように同じ参照記号のシンボルがすべて操作状態になります。
    #[test]
    fn symbols_sharing_a_reference_move_together() {
        let mut coil = symbol("relay_coil", "K1", 200.0, 200.0, "");
        if let Entity::Symbol(s) = &mut coil {
            s.attrs.insert("sim_state".into(), "operated".into());
        }
        assert_eq!(bridged_pins("relay_contact_no", vec![coil], &[], &DeckOptions::default()).0, pairs(&[("1", "2")]));
    }

    /// A break contact is closed in the calculation until the device is operated.
    /// b接点は、機器を操作するまで回路計算では閉じています。
    #[test]
    fn a_break_contact_opens_when_operated() {
        assert_eq!(bridged_pins("relay_contact_nc", vec![], &[], &DeckOptions::default()).0, pairs(&[("1", "2")]));
        assert!(bridged_pins("relay_contact_nc", vec![], &[], &operate("K1")).0.is_empty());
    }

    /// A device given as open stays open even when it is also operated.
    /// 開路に指定した機器は、操作状態にしても開いたままです。
    #[test]
    fn an_open_switch_wins_over_the_operated_state() {
        let opts = DeckOptions { open_switches: vec!["K1".into()], ..operate("K1") };
        assert!(bridged_pins("relay_contact_no", vec![], &[], &opts).0.is_empty());
    }

    /// When contacts are all taken as closed, both make and break contacts connect.
    /// 接点をすべて閉じて計算するときは、a接点もb接点もつながります。
    #[test]
    fn all_closed_closes_make_and_break_contacts() {
        for id in ["relay_contact_no", "relay_contact_nc"] {
            assert_eq!(bridged_pins(id, vec![], &[], &all_closed(ContactPosition::Rest)).0, pairs(&[("1", "2")]), "{id}");
        }
    }

    /// When contacts are all taken as closed, a changeover contact is calculated on the side that was asked for.
    /// 接点をすべて閉じて計算するときも、c接点は指定した側だけをつなぎます。
    #[test]
    fn all_closed_keeps_one_side_of_a_changeover() {
        for (side, fixed) in [(ContactPosition::Rest, "12"), (ContactPosition::Operated, "14")] {
            assert_eq!(bridged_pins("relay_contact_co", vec![], &[], &all_closed(side)).0, pairs(&[("11", fixed)]));
        }
    }

    /// When contacts are all taken as closed, a three-position switch is calculated on the side that was asked for: terminal 3 or terminal 2.
    /// 接点をすべて閉じて計算するとき、3位置切替スイッチは指定した側 (端子3側または端子2側) をつなぎます。
    #[test]
    fn all_closed_picks_a_side_of_a_three_position_switch() {
        for (side, fixed) in [(ContactPosition::Rest, "3"), (ContactPosition::Operated, "2")] {
            assert_eq!(bridged_pins("switch_3pos", vec![], &[], &all_closed(side)).0, pairs(&[("1", fixed)]));
        }
    }

    /// When contacts are all taken as closed, both the make and the break auxiliary contact of a contactor connect.
    /// 接点をすべて閉じて計算するとき、電磁接触器の補助a接点と補助b接点はどちらもつながります。
    #[test]
    fn all_closed_closes_both_kinds_of_auxiliary_contact() {
        let numbers = ["1", "2", "13", "14", "21", "22"];
        let pins: Vec<(&str, f64)> = numbers.iter().enumerate().map(|(i, n)| (*n, 5.0 * i as f64)).collect();
        let mut def = role_symbol("u_contactor", "conductor", &pins, &[]);
        def.category = "switch".into();
        let (got, _) = bridged_pins("u_contactor", vec![], &[def], &all_closed(ContactPosition::Rest));
        assert_eq!(got, pairs(&[("1", "2"), ("13", "14"), ("21", "22")]));
    }

    /// 端子 11 (共通)・12 (b接点側)・14 (a接点側) を持ち、導通するピンを指定したc接点。
    fn explicit_changeover(sim_pins: &[&str]) -> SymbolDef {
        let mut def = role_symbol("u_co", "conductor", &[("11", 0.0), ("12", 10.0), ("14", 20.0)], sim_pins);
        def.category = "switch".into();
        def
    }

    /// A changeover contact whose three pins are all named in the simulation setting still connects only one side at a time.
    /// シミュレーションの設定で3端子すべてを指定したc接点も、つながるのは片側だけです。
    #[test]
    fn a_changeover_with_all_pins_named_connects_one_side() {
        let defs = [explicit_changeover(&["11", "12", "14"])];
        assert_eq!(bridged_pins("u_co", vec![], &defs, &DeckOptions::default()).0, pairs(&[("11", "12")]));
        assert_eq!(bridged_pins("u_co", vec![], &defs, &operate("K1")).0, pairs(&[("11", "14")]));
        assert_eq!(bridged_pins("u_co", vec![], &defs, &all_closed(ContactPosition::Operated)).0, pairs(&[("11", "14")]));
    }

    /// A changeover contact of which only the common and make terminals are named is open until it is operated.
    /// 共通端子とa接点側だけを指定したc接点は、操作するまで開いています。
    #[test]
    fn a_changeover_with_the_make_side_named_is_open_at_rest() {
        let defs = [explicit_changeover(&["11", "14"])];
        assert!(bridged_pins("u_co", vec![], &defs, &DeckOptions::default()).0.is_empty());
        assert_eq!(bridged_pins("u_co", vec![], &defs, &operate("K1")).0, pairs(&[("11", "14")]));
    }

    /// When the only source names a pin that it does not have, the error says which device and pin are wrong.
    /// 1つしかない電源のシミュレーションの設定に存在しないピンがあると、エラーに機器名とピン番号が示されます。
    #[test]
    fn a_source_with_a_missing_pin_is_named_in_the_error() {
        let defs = [role_symbol("u_src", "source", &[("+", 0.0), ("-", 10.0)], &["+", "9"])];
        let source = symbol("u_src", "PS1", 0.0, 0.0, "24");
        let id = source.id();
        let err = build_deck(&sheet_with(vec![source]), &defs).unwrap_err();
        assert!(matches!(&err, SpiceError::SourceExcluded { devices } if devices.len() == 1 && devices[0].0 == id), "{err:?}");
        assert_eq!(
            err.to_string(),
            "このシートに電源がありません。PS1: シミュレーションの役割が使うピン9が見つからないため、この部品を除きました"
        );
    }

    /// A device whose terminals cannot be paired connects nothing and the result warns about it by name.
    /// 導通するピンの組を決められない機器はどこもつながず、機器を挙げて注意を出します。
    #[test]
    fn an_undecidable_device_is_left_open_with_a_warning() {
        let defs = [role_symbol("u_cond", "conductor", &[("X", 0.0), ("Y", 10.0), ("Z", 20.0)], &[])];
        let (got, warnings) = bridged_pins("u_cond", vec![], &defs, &DeckOptions::default());
        assert!(got.is_empty());
        assert_eq!(
            warnings,
            ["K1: 導通するピンの組を決められないため、開路として計算しています。シンボルのシミュレーションの設定で、導通するピンを指定してください"]
        );
    }

    /// Terminals named in the symbol's simulation setting still follow the contact type: a switch stays open until operated.
    /// シミュレーションの設定で導通するピンを指定したスイッチも、操作するまでは開いています。
    #[test]
    fn explicit_pins_still_follow_the_contact_type() {
        let mut def = role_symbol("u_sw_no", "conductor", &[("X", 0.0), ("Y", 10.0), ("Z", 20.0)], &["X", "Y"]);
        def.category = "switch".into();
        let defs = [def];
        assert!(bridged_pins("u_sw_no", vec![], &defs, &DeckOptions::default()).0.is_empty());
        assert_eq!(bridged_pins("u_sw_no", vec![], &defs, &operate("K1")).0, pairs(&[("X", "Y")]));
    }

    /// The deck lists the output terminals of the battery, of a user power supply and of a converter, and the terminals of plain lamps.
    /// 電池・電源の役割の部品・変換器の出力端子と、通常のランプの端子が一覧になります。
    #[test]
    fn the_deck_lists_supplies_and_lamp_terminals() {
        let def = |id: &str, role: &str, pins: &[(&str, f64, f64)]| -> SymbolDef {
            serde_json::from_value(serde_json::json!({
                "id": id, "name": id, "name_ja": id, "category": "user", "ref_prefix": "X",
                "primitives": [], "free_pins": true,
                "sim": {"role": role, "pins": pins.iter().map(|p| p.0).collect::<Vec<_>>()},
                "pins": pins.iter().map(|p| serde_json::json!({"number": p.0, "at": {"x": p.1, "y": p.2}})).collect::<Vec<_>>()
            }))
            .unwrap()
        };
        let battery = symbol("battery", "BT1", 20.0, 20.0, "24");
        let source = symbol("u_src", "PS1", 20.0, 60.0, "12");
        let converter = symbol("u_conv", "U1", 80.0, 60.0, "5");
        let lamp = symbol("lamp", "L1", 80.0, 20.0, "");
        let ids = [battery.id(), source.id(), converter.id()];
        let lamp_id = lamp.id();
        let sheet = sheet_with(vec![battery, source, converter, lamp]);
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(def("u_src", "source", &[("1", 0.0, 0.0), ("2", 0.0, 10.0)]));
        defs.push(def("u_conv", "converter", &[("a", 0.0, 0.0), ("b", 0.0, 10.0), ("c", 10.0, 0.0), ("d", 10.0, 10.0)]));
        let deck = build_deck(&sheet, &defs).unwrap();
        for id in ids {
            let s = deck.supplies.iter().find(|s| s.entity_id == id).expect("supply");
            assert_ne!(s.plus, s.minus);
        }
        assert_eq!(deck.supplies.len(), 3);
        assert!(deck.load_terminals.iter().any(|t| t.entity_id == lamp_id));
    }

    /// A converter whose input is not wired on the sheet draws no current, so no voltage becomes absurd.
    /// 入力がつながっていない変換器は入力電流を引かないので、電圧が異常な値になりません。
    #[test]
    fn an_unfed_converter_input_keeps_voltages_sane() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let def: SymbolDef = serde_json::from_value(serde_json::json!({
            "id": "u_conv", "name": "u", "name_ja": "u", "category": "user", "ref_prefix": "U",
            "primitives": [], "free_pins": true, "sim": {"role": "converter", "pins": ["a", "b", "c", "d"]},
            "pins": [
                {"number": "a", "at": {"x": 0.0, "y": 0.0}}, {"number": "b", "at": {"x": 0.0, "y": 10.0}},
                {"number": "c", "at": {"x": 10.0, "y": 0.0}}, {"number": "d", "at": {"x": 10.0, "y": 10.0}}
            ]
        }))
        .unwrap();
        let sheet = sheet_with(vec![
            symbol("u_conv", "U1", 40.0, 40.0, "12"),
            wire(&[(40.0, 40.0), (20.0, 40.0)], 0.75, None),
            wire(&[(40.0, 50.0), (20.0, 50.0)], 0.75, None),
            symbol("resistor", "R1", 100.0, 40.0, ""),
            symbol("lamp", "L1", 100.0, 80.0, ""),
            wire(&[(50.0, 40.0), (70.0, 40.0), (70.0, 80.0), (92.5, 80.0)], 0.75, None),
            wire(&[(107.5, 80.0), (120.0, 80.0), (120.0, 50.0), (50.0, 50.0)], 0.75, None),
        ]);
        let mut sheet = sheet;
        for e in sheet.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == "L1" {
                    s.attrs.insert("current_a".into(), "1".into());
                }
            }
        }
        let mut defs = sheet_symbol_defs(&sheet);
        defs.push(def);
        let deck = build_deck(&sheet, &defs).unwrap();
        let volts = crate::ngspice::run_op(&exe, &deck.deck, &deck.nodes).unwrap();
        assert!(volts.values().all(|v| v.abs() < 100.0), "{volts:?}");
    }

    fn loaded_as(symbol_id: &str, value: &str, attrs: &[(&str, &str)]) -> Option<f64> {
        let Entity::Symbol(mut s) = symbol(symbol_id, "X1", 0.0, 0.0, value) else { panic!("シンボル") };
        s.attrs = attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect();
        load_current(&s, &DeckOptions::default())
    }

    fn loaded(value: &str, attrs: &[(&str, &str)]) -> Option<f64> {
        loaded_as("lamp", value, attrs)
    }

    /// The current_a attribute wins over what the value field says.
    /// 属性 current_a があれば、値の欄より優先します。
    #[test]
    fn the_current_attribute_wins_over_the_value() {
        assert_eq!(loaded("0.5A", &[("current_a", "2")]), Some(2.0));
    }

    /// An unreadable current_a gives no current; the value field is not used instead.
    /// 属性 current_a が読み取れないときは電流なしとし、値の欄は代わりに使いません。
    #[test]
    fn an_unreadable_current_attribute_does_not_fall_back() {
        assert_eq!(loaded("0.5A", &[("current_a", "abc")]), None);
    }

    /// A blank current_a counts as not entered, so the value field is used.
    /// 空欄の current_a は未入力として扱い、値の欄を使います。
    #[test]
    fn a_blank_current_attribute_uses_the_value() {
        assert_eq!(loaded("DC24V 20mA", &[("current_a", " ")]), Some(0.02));
    }

    /// Watts or volt-amperes are divided by the direct voltage written next to them.
    /// 電力 (W、kW、VA) は、同じ値の欄に書いた直流の電圧で割ります。
    #[test]
    fn watts_use_the_voltage_in_the_value() {
        for (value, amps) in [("24V 6W", 0.25), ("DC100V 1kW", 10.0), ("DC24V 12VA", 0.5), ("AC/DC24V 6W", 0.25)] {
            assert_eq!(loaded(value, &[]), Some(amps), "{value}");
        }
    }

    /// Watts without a voltage give no current, because the voltage they are meant for is not known.
    /// 電圧の書いていない電力からは電流を計算しません。何Vで使う値か分からないためです。
    #[test]
    fn watts_without_a_voltage_give_no_current() {
        for value in ["5W", "3.7kW", "10VA"] {
            assert_eq!(loaded(value, &[]), None, "{value}");
        }
    }

    /// Watts of an alternating current device give no current.
    /// 交流の機器の電力からは電流を計算しません。
    #[test]
    fn watts_of_an_ac_device_give_no_current() {
        for value in ["AC100V 40W", "200VAC 3.7kW", "200V AC 400W", "三相 200V 3.7kW", "3φ 200V 3.7kW", "200V 3φ3.7kW"] {
            assert_eq!(loaded(value, &[]), None, "{value}");
        }
    }

    /// Amperes in the value of a relay coil are contact ratings or contact counts, never the coil current.
    /// リレーコイルの値の欄の「5A」や「2a」は接点の定格や数なので、コイルの電流としては読みません。
    #[test]
    fn a_coil_never_reads_amperes_from_its_value() {
        for value in ["MY2N DC24V 5A", "DC24V 2a", "5A 250V", "SC-03 11A", "1a+1b DC24V", "4a", "DC24V 20mA"] {
            assert_eq!(loaded_as("relay_coil", value, &[]), None, "{value}");
        }
    }

    /// The current of a relay coil comes from its attribute, or from its power and direct voltage.
    /// リレーコイルの電流は、属性 current_a か、値の欄の電力と直流の電圧から求めます。
    #[test]
    fn a_coil_current_comes_from_its_attribute_or_power() {
        assert_eq!(loaded_as("relay_coil", "MY2N 5A", &[("current_a", "37mA")]), Some(0.037));
        assert_eq!(loaded_as("relay_coil", "DC24V 1.2W 5A", &[]), Some(1.2 / 24.0));
        assert_eq!(loaded_as("relay_coil", "24VDC 1.2W 250VAC", &[]), Some(1.2 / 24.0));
    }

    /// A load reads a current written with an upper-case A or with a prefix such as mA.
    /// 負荷の値の欄からは、大文字の A や mA などで書いた電流を読み取ります。
    #[test]
    fn a_load_reads_amperes_with_an_upper_case_a() {
        for (value, amps) in [("0.5A", 0.5), ("DC24V 20mA", 0.02), ("0.002kA", 2.0)] {
            assert_eq!(loaded(value, &[]), Some(amps), "{value}");
        }
    }

    /// A lower-case a is a contact count, and two currents in one value cannot be told apart, so neither is read.
    /// 小文字の a は接点の数とみなし、電流が2つある値はどちらか決められないので、電流として読み取りません。
    #[test]
    fn a_load_ignores_contact_counts_and_double_currents() {
        for value in ["2a", "1a1b", "DC24V 2a", "0.5A 2a", "0.5A 5A"] {
            assert_eq!(loaded(value, &[]), None, "{value}");
        }
    }

    /// A bare number, a part number, zero or a negative value gives no current.
    /// 単位のない数字、型番、0、負の値からは電流を読み取りません。
    #[test]
    fn values_without_a_positive_rating_give_no_current() {
        for value in ["5", "MY2N", "0A", "-1A", ""] {
            assert_eq!(loaded(value, &[]), None, "{value}");
        }
    }

    /// Bundled parts without a simulation role are still judged as a source, fuse, load or conductor.
    /// シミュレーションの役割を持たない同梱部品も、電源、ヒューズ、負荷、導通部品として判定します。
    #[test]
    fn bundled_symbols_have_an_effective_role() {
        let role = |id: &str| effective_role(&crate::symbol::resolve_symbol(id).expect("同梱"));
        assert_eq!(role("battery"), Some(SimRole::Source));
        assert_eq!(role("fuse"), Some(SimRole::Fuse));
        assert_eq!(role("lamp"), Some(SimRole::Load));
        assert_eq!(role("relay_coil"), Some(SimRole::Load));
        assert_eq!(role("switch_spst"), Some(SimRole::Conductor));
        assert_eq!(role("resistor"), None);
    }

    /// A rating that cannot be read, or is negative, is not replaced by the value field or by a default.
    /// 読み取れない定格や負の定格は、値の欄や既定の値に置き換えません。
    #[test]
    fn an_unreadable_rating_is_not_replaced() {
        let part = |value: &str, attrs: &[(&str, &str)]| SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "battery".into(),
            at: Point::new(0.0, 0.0),
            rotation: 0,
            mirror: false,
            reference: "X1".into(),
            value: value.into(),
            attrs: attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
        };
        let opts = DeckOptions::default();
        assert_eq!(opts.fuse_rating(&part("5A", &[])), Some(5.0));
        assert_eq!(opts.fuse_rating(&part("5A", &[("rating_a", "3")])), Some(3.0));
        for attrs in [[("rating_a", "abc")], [("rating_a", "-3")]] {
            assert_eq!(opts.fuse_rating(&part("5A", &attrs)), None, "{attrs:?}");
        }
        assert_eq!(opts.source_volts(&part("", &[])), Some(DEFAULT_VOLTAGE));
        assert_eq!(opts.source_volts(&part("DC12V", &[])), Some(12.0));
        assert_eq!(opts.source_volts(&part("FA-2015", &[])), None);
        assert_eq!(opts.source_volts(&part("12V", &[("voltage", "abc")])), None);
        assert_eq!(opts.converter_volts(&part("", &[])), None);
        assert_eq!(opts.converter_volts(&part("DC5V", &[("v_out", "abc")])), None);
        assert_eq!(opts.converter_volts(&part("SD-25B-12", &[])), None);
    }
}
