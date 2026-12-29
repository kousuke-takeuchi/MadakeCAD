//! DC動作点シミュレーション (spec §3.6)。ngspice(サブプロセス)で解き、
//! 各ネットの電圧・各部品の電流/電力をユーザー向けに返す。
//!
//! 検証エンジン(verify)と違い近似フォールバックはしない: シミュレーションは
//! 「実解を見る」機能なので、ngspice未導入は明示エラーで導入を案内する。
//!
//! 条件 ([`SimOptions`]): スイッチの開路と操作指定、部品の属性の置き換え (例: モーターの拘束電流)、
//! ネットの地絡。結果の [`SimFinding`] は定格を超えた所 (ヒューズ・ピン・電源・変換器・電線・負荷の電圧)。

use crate::lang::{Lang, Text};
use crate::t;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::timer::{delay_of, Delay};
use crate::model::{Entity, Sheet};
use crate::relay_xref::{relay_role, RelayRole};
use crate::rating::{ampacity, rating_issues, tighter, unchecked_message, AMPACITY_SHORT, AMPACITY_SHORT_EN};
use crate::spice::{effective_role, ContactMode, ElementKind};
use crate::symbol::{SimRole, SymbolDef};
use crate::verify::Severity;
use crate::EntityId;

#[derive(Debug, thiserror::Error)]
pub enum SimError {
    #[error(
        "ngspiceが見つかりません。導入してください (macOS: brew install ngspice / Linux: apt install ngspice / Windows: 公式インストーラ)。実行ファイルは環境変数MADAKE_NGSPICEでも指定できます"
    )]
    NgspiceNotFound,
    #[error("{0}")]
    Deck(#[from] crate::spice::SpiceError),
    #[error("ngspiceの実行に失敗しました: {0}")]
    Ngspice(#[from] crate::ngspice::NgspiceError),
}

impl SimError {
    /// 計算できない理由の文章 (日本語は [`std::fmt::Display`] と同じ)。
    pub fn text(&self) -> Text {
        let en = match self {
            SimError::NgspiceNotFound => "ngspice was not found. Install it (macOS: brew install ngspice / Linux: apt install ngspice / Windows: official installer). The executable can also be given in the MADAKE_NGSPICE environment variable".to_string(),
            SimError::Deck(e) => e.text().get(Lang::En).to_string(),
            SimError::Ngspice(e) => format!("ngspice could not be run: {}", e.text().get(Lang::En)),
        };
        Text::new(self.to_string(), en)
    }
}

/// 計算の前提のうち、シミュレーションと図面の検証が同じ文を出すもの。`volts` は電圧が未入力の電源の電圧。
fn base_assumptions(volts: f64) -> Vec<Text> {
    vec![
        Text::new(
            "回路の解析は直流の動作点だけです。交流は、単相と平衡した三相を式で計算します。不平衡の三相と過渡現象は計算していません。",
            "The circuit analysis covers the DC operating point only. Single-phase AC and balanced three-phase AC are calculated with formulas. Unbalanced three-phase and transient behaviour are not calculated.",
        ),
        Text::new("電流 (「電気特性」の電流か消費電力、または値の欄の電流か電力) が分からない負荷は、電流が流れないもの (1 MΩ) として計算しています。", "Loads whose current is unknown (current or power in \"Electrical ratings\", or current or power in the value field) are calculated as drawing no current (1 MΩ)."),
        t!("電圧が未入力の電源は {volts}V、効率が未入力の変換器は 90% として計算しています。", "Supplies with no voltage are calculated as {volts} V and converters with no efficiency as 90%."),
        Text::new("突入電流と始動電流は計算していません。", "Inrush and starting currents are not calculated."),
        Text::new("ヒューズと遮断器は定格電流との比較だけを行っています。動作特性 (時間-電流特性) は計算していません。", "Fuses and breakers are only compared with their rated current. Trip characteristics (time-current curves) are not calculated."),
        Text::new(crate::rating::AMPACITY_NOTE, crate::rating::AMPACITY_NOTE_EN),
    ]
}

fn assumptions_with(contacts: ContactMode, volts: f64) -> Vec<Text> {
    let contact_note = match contacts {
        ContactMode::AsDrawn => Text::new(
            "スイッチと接点は図面の状態 (a接点は開、b接点は閉、c接点はb接点側) で計算し、定格電圧の動作電圧 (既定は85%) 以上がかかったコイルと同じ参照記号の接点は、状態が安定するまで (最大でリレーの数+2回) 切り替えて計算しています。動作したコイルは、電圧が復帰電圧 (既定は10%) 以下になると復帰します。定格電圧はコイル電圧の指定、無ければ値の欄の電圧、どちらも無ければ電源電圧です。タイマの遅れは計算せず、操作指定した機器は操作した状態のままにします。",
            "Switches and contacts are calculated as drawn (NO open, NC closed, changeover on the NC side). Contacts with the same reference as a coil that receives at least its pick-up voltage (85% of rated by default) are switched until the state settles (at most the number of relays + 2 times). An operated coil drops out when its voltage falls to the drop-out voltage (10% by default) or below. The rated voltage is the coil voltage setting, otherwise the voltage in the value field, otherwise the supply voltage. Timer delays are not calculated, and operated devices stay operated.",
        ),
        ContactMode::AllClosed { .. } => Text::new(
            "スイッチと接点は閉じた状態で計算しています。c接点は、b接点側とa接点側の両方を計算しています。",
            "Switches and contacts are calculated as closed. Changeover contacts are calculated on both the NC and NO sides.",
        ),
    };
    base_assumptions(volts).into_iter().chain([contact_note]).collect()
}

/// 計算の前提。共通の文に、接点の扱いの文を足す。
pub fn assumptions(contacts: ContactMode) -> Vec<Text> {
    assumptions_with(contacts, crate::spice::DEFAULT_VOLTAGE)
}

/// [`assumptions`]に、プロジェクトの電気の設定を反映したもの。
pub fn assumptions_for(contacts: ContactMode, settings: &crate::electrical::ElectricalSettings) -> Vec<Text> {
    let mut out = assumptions_with(contacts, settings.default_source_voltage);
    if settings.reduction_factor < 1.0 {
        out.push(t!("許容電流には、このプロジェクトの低減係数 {} を掛けています。", "The ampacity is multiplied by the derating factor {} of this project."; settings.reduction_factor));
    }
    out
}

/// シミュレーションの条件。全項目が省略可 (省略 = 図面のまま)。
#[derive(Debug, Clone, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SimOptions {
    /// 開路として扱う導通部品の参照記号。
    #[serde(default)]
    pub open_switches: Vec<String>,
    /// 部品の属性の置き換え (参照記号 → {属性: 値})。例: {"M1": {"current_a": "40"}}。
    #[serde(default)]
    pub overrides: BTreeMap<String, BTreeMap<String, String>>,
    /// 接地へ短絡させるネットの名前。
    #[serde(default)]
    pub shorts: Vec<String>,
    /// 故障 (電線・ピンで指定した短絡、電線の断線)。
    #[serde(default)]
    pub faults: Vec<crate::model::SimFault>,
    /// 操作した状態にする機器の参照記号 (a接点は閉、b接点は開、c接点はa接点側)。
    #[serde(default)]
    pub operated: Vec<String>,
    /// 故障のピンの、図面に印字した端子番号。[`options_for_case`] が入れる。
    #[serde(skip)]
    pub pin_names: BTreeMap<(EntityId, String), String>,
    /// 計算できる電源がないときに、エラーにせず「計算していない」結果と部品の一覧を返す (画面が使う)。
    #[serde(default)]
    #[schemars(skip)]
    pub list_without_source: bool,
}

impl SimOptions {
    /// 計算ケースの条件を足す (直接指定した置き換えはケースより優先)。
    pub fn with_case(mut self, case: &crate::model::SimCase) -> Self {
        for s in &case.open_switches {
            if !self.open_switches.contains(s) {
                self.open_switches.push(s.clone());
            }
        }
        for (r, attrs) in &case.overrides {
            let slot = self.overrides.entry(r.clone()).or_default();
            for (k, v) in attrs {
                slot.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        self.faults.extend(case.faults.iter().cloned());
        for r in &case.operated {
            if !self.operated.contains(r) {
                self.operated.push(r.clone());
            }
        }
        self
    }
}

/// ネット1つの電圧。配線抵抗でノードが分かれるため範囲(min/max)で報告する。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct NetVoltage {
    pub name: String,
    /// 一番低い電圧 (V)。電源につながらず、計算していないネットは None。
    pub volts_min: Option<f64>,
    /// 一番高い電圧 (V)。計算していないネットは None。
    pub volts_max: Option<f64>,
    pub wire_ids: Vec<EntityId>,
}

/// 部品1つの電流と電力。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct ComponentCurrent {
    pub reference: String,
    pub entity_id: EntityId,
    /// 電源につながらず、計算していない部品は None。
    pub amps: Option<f64>,
    pub watts: Option<f64>,
}

/// 定格を超えた所1件。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct SimFinding {
    /// 安定コード (`sim.fuse_rating` など)。
    pub code: String,
    pub severity: Severity,
    /// 部品の参照記号 (電線なら空)。
    pub reference: String,
    pub entity_ids: Vec<EntityId>,
    /// 測った値 (A または V)。
    pub value: f64,
    /// 比べた限度 (A または V)。
    pub limit: f64,
    pub message: Text,
}


/// 電線か部品か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LoadKind {
    Wire,
    Component,
}

/// 負荷率の限度の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LimitKind {
    WireAmpacity,
    FuseRating,
    PinRating,
    SourceMax,
    ConverterOut,
}

/// 電線・部品1つの電流・電圧・限度 (図面に重ねる表示とプローブに使う)。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct EntityLoad {
    pub entity_id: EntityId,
    pub kind: LoadKind,
    /// 電線は区間の最大、部品は素子の最大、区間ケーブルは芯の最大 (A)。
    /// 電源につながらず、計算していないものは None。
    pub amps: Option<f64>,
    /// 電線は [始点, 終点]、区間ケーブルは電流が最大の芯の [A側, B側]、部品はピンの順の電圧 (V)。
    /// 計算していない所は None。
    pub volts: Vec<Option<f64>>,
    pub limit: Option<f64>,
    pub limit_kind: Option<LimitKind>,
    /// amps / limit。
    pub ratio: Option<f64>,
}

/// 定格を判定できなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Unjudged {
    /// 負荷の電流が分からない。
    NoCurrent,
    /// 比べる定格がない。
    NoRating,
    /// 回路につながっていないか、計算に含めていない。
    NotInCircuit,
    /// 接点が開いているか、開路に指定されている。
    Open,
}

/// 定格の単位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub enum RatingUnit {
    A,
    V,
}

/// 電源・変換器・ヒューズ・負荷と、ピン定格のある部品の、電圧・電流・比べた定格 (部品ごとの結果の表)。
/// 超過したかどうかは [`SimOpResult::findings`] が持つ。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct DeviceResult {
    pub entity_id: EntityId,
    pub reference: String,
    pub symbol_id: String,
    /// 端子間の電圧 (V)。求められなければ None。
    pub volts: Option<f64>,
    /// 電流 (A)。電流が分からない負荷と、回路にない部品は None。
    pub amps: Option<f64>,
    pub rating: Option<f64>,
    pub rating_unit: Option<RatingUnit>,
    /// 判定していない理由。None なら `rating` と比べている。
    pub unjudged: Option<Unjudged>,
}

#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct SimOpResult {
    /// 電源電圧 (V)。最初の電源の電圧。
    pub voltage: f64,
    pub nets: Vec<NetVoltage>,
    pub components: Vec<ComponentCurrent>,
    pub warnings: Vec<Text>,
    /// 定格を超えた所 (重い順: エラー → 警告 → 情報)。
    pub findings: Vec<SimFinding>,
    /// 電線・区間ケーブル・部品ごとの電流・電圧・限度・負荷率 (図面に重ねる表示とプローブ)。
    /// 電線、区間ケーブル (kind は wire)、部品の順で、それぞれ id 順。
    pub loads: Vec<EntityLoad>,
    /// 部品ごとの電圧・電流・定格 (参照記号順)。
    pub devices: Vec<DeviceResult>,
    /// 計算の状態。結果が返るときは常に計算できている。
    pub status: crate::verify::SolveStatus,
    /// 計算の前提。
    pub assumptions: Vec<Text>,
    /// 最後の状態で操作している機器の参照記号 (操作指定・属性 sim_state・コイルの通電。昇順・重複なし)。
    /// 開路に指定した機器の接点は、ここに含まれていても開いたまま。
    pub operated: Vec<String>,
    /// `operated` のうち、コイルに電圧がかかったことだけで操作している機器の参照記号 (昇順)。
    pub auto_operated: Vec<String>,
    /// 交流の計算の要約。交流の電源がない図面では出さない。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ac: Option<crate::ac_calc::AcSummary>,
    /// 計算していない部品 (参照記号順) と理由。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_calculated: Vec<crate::not_calculated::NotCalculated>,
    /// 接点の状態が安定しなかったとき。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unstable: Option<crate::not_calculated::UnstableContacts>,
}

impl crate::lang::Localize for SimOpResult {
    fn localize(&mut self, lang: Lang) {
        self.warnings.localize(lang);
        self.findings.iter_mut().for_each(|f| f.message.localize(lang));
        self.status.localize(lang);
        self.assumptions.localize(lang);
        self.not_calculated.iter_mut().for_each(|n| n.message.localize(lang));
    }
}

/// コイルが動作したとみなす、定格電圧に対する割合。
pub const PICKUP_RATIO: f64 = crate::electrical::DEFAULT_PICKUP_RATIO;
/// 動作したコイルが復帰するとみなす、定格電圧に対する割合。
pub const DROPOUT_RATIO: f64 = crate::electrical::DEFAULT_DROPOUT_RATIO;
/// 動作しないコイルを知らせる電圧の下限 (電源電圧に対する割合)。
const LOW_COIL_RATIO: f64 = 0.1;
/// 接点の状態を決めるために解く回数の、図面によらない上限。
pub const MAX_CONTACT_PASSES: usize = 200;

/// シートの部品。
fn symbols_of(sheet: &Sheet) -> impl Iterator<Item = &crate::model::SymbolInstance> {
    sheet.entities.values().filter_map(|e| match e {
        Entity::Symbol(s) => Some(s),
        _ => None,
    })
}

/// 参照記号`reference`のタイマの遅延の区分。タイマでなければ[`Delay::None`]。
fn timer_delay(sheet: &Sheet, reference: &str) -> Delay {
    let coils = named_coils(sheet).filter(|s| s.reference == reference);
    coils.map(|s| delay_of(&s.symbol_id)).find(|d| !d.is_none()).unwrap_or_default()
}

/// 参照記号のあるリレーのコイル。
fn named_coils(sheet: &Sheet) -> impl Iterator<Item = &crate::model::SymbolInstance> {
    symbols_of(sheet).filter(|s| !s.reference.is_empty() && relay_role(&s.symbol_id) == Some(RelayRole::Coil))
}

/// 計算ケースを指定した依頼の条件。ケースの開路・置き換え・故障を `base` に足す (直接指定が優先)。
/// 無いケースの id はエラー。
///
/// ケースはプロジェクト全体のもので、故障はどれか1枚のシートの電線・部品を指す。計算するシート
/// (`sheet_id`、None なら先頭) に無く、別のシートにある対象の故障は外す (そのシートでは関係が無い)。
/// どのシートにも無い対象の故障は残し、計算が「見つかりません」の注意を出す。
/// 参照記号で指定する開路・操作・置き換えも同じ。
pub fn options_for_case(
    project: &crate::model::Project,
    sheet_id: Option<crate::SheetId>,
    case_id: Option<uuid::Uuid>,
    base: SimOptions,
) -> Result<SimOptions, Text> {
    let here = match sheet_id {
        Some(sid) => project.sheet(sid),
        None => project.sheets.first(),
    };
    options_for_sheets(project, here.as_slice(), case_id, base)
}

/// [`options_for_case`] の、計算するシートを並べて渡す版。
pub(crate) fn options_for_sheets(
    project: &crate::model::Project,
    here: &[&Sheet],
    case_id: Option<uuid::Uuid>,
    base: SimOptions,
) -> Result<SimOptions, Text> {
    let mut opts = case_options(project, here, case_id, base)?;
    opts.pin_names = crate::device_function::fault_pin_names(project, &opts.faults);
    Ok(opts)
}

fn case_options(
    project: &crate::model::Project,
    here: &[&Sheet],
    case_id: Option<uuid::Uuid>,
    base: SimOptions,
) -> Result<SimOptions, Text> {
    use crate::model::{FaultTarget, SimFault};
    let Some(id) = case_id else { return Ok(base) };
    let case = project
        .sim_cases
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| t!("計算ケース {id} がありません", "There is no study case {id}"))?;
    let target_of = |f: &SimFault| match f {
        SimFault::Open { wire_id } => *wire_id,
        SimFault::Short { target: FaultTarget::Wire { wire_id } } => *wire_id,
        SimFault::Short { target: FaultTarget::Pin { entity_id, .. } } => *entity_id,
    };
    let mut case = case.clone();
    case.faults.retain(|f| {
        let id = target_of(f);
        let on_here = here.iter().any(|s| s.entities.contains_key(&id));
        let elsewhere = project.sheets.iter().any(|s| s.entities.contains_key(&id));
        on_here || !elsewhere
    });
    let placed = |sheet: &Sheet, r: &str| symbols_of(sheet).any(|s| s.reference == r);
    let belongs = |r: &String| here.iter().any(|s| placed(s, r)) || !project.sheets.iter().any(|s| placed(s, r));
    case.open_switches.retain(belongs);
    case.operated.retain(belongs);
    case.overrides.retain(|r, _| belongs(r));
    Ok(base.with_case(&case))
}

/// DC動作点を解く。`open_switches`の参照記号の導通部品は開路として扱う。
pub fn simulate_op(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    open_switches: &[String],
) -> Result<SimOpResult, SimError> {
    let opts = SimOptions { open_switches: open_switches.to_vec(), ..Default::default() };
    simulate_op_opts(sheet, symbols, &opts)
}

/// 条件付きで DC 動作点を解く。
pub fn simulate_op_opts(sheet: &Sheet, symbols: &[SymbolDef], opts: &SimOptions) -> Result<SimOpResult, SimError> {
    let exe = crate::ngspice::find_ngspice().ok_or(SimError::NgspiceNotFound)?;
    simulate_op_opts_with(&exe, sheet, symbols, opts)
}

/// 実行ファイルを指定して解く (テスト・カスタムパス用)。
pub fn simulate_op_with(
    exe: &std::path::Path,
    sheet: &Sheet,
    symbols: &[SymbolDef],
    open_switches: &[String],
) -> Result<SimOpResult, SimError> {
    let opts = SimOptions { open_switches: open_switches.to_vec(), ..Default::default() };
    simulate_op_opts_with(exe, sheet, symbols, &opts)
}

/// 図面の状態で開いている接点の注意。開いている接点がなければ None。
fn open_contacts_warning(references: &[String]) -> Option<Text> {
    /// 参照記号を示す数の上限。
    const LISTED: usize = 20;
    if references.is_empty() {
        return None;
    }
    let listed = references[..references.len().min(LISTED)].join(", ");
    let (rest, rest_en) = match references.len().saturating_sub(LISTED) {
        0 => (String::new(), String::new()),
        n => (format!(" ほか{n}個"), format!(" and {n} more")),
    };
    Some(Text::new(
        format!("図面の状態で開いている接点: {listed}{rest} (操作指定で閉じた状態を計算できます)"),
        format!("Contacts open as drawn: {listed}{rest_en} (set them as operated to calculate the closed state)"),
    ))
}

/// 解の節点の電圧。
fn solved_voltage(volts: &BTreeMap<String, f64>, node: &str) -> f64 {
    if node == "0" {
        0.0
    } else {
        // run_op が全節点の値を確かめているので、ここで欠けるのは不具合。0V とは読まない
        volts.get(node).copied().unwrap_or_else(|| {
            debug_assert!(false, "解にない節点: {node}");
            f64::NAN
        })
    }
}

/// 接点の状態が決まった (または打ち切った) ときの計算。
struct Settled {
    deck_opts: crate::spice::DeckOptions,
    deck: crate::spice::SpiceDeck,
    volts: BTreeMap<String, f64>,
    /// この解での、コイルごとの電圧。
    coils: Vec<CoilVoltage>,
    /// 安定しなかったときの状態。
    unstable: Option<Unstable>,
}

struct Unstable {
    /// 解いた回数。
    passes: usize,
    /// 同じ状態に戻った (false は、戻らないまま上限に達した)。
    repeated: bool,
    /// 状態が変わり続けた参照記号。
    changing: BTreeSet<String>,
}

/// コイルにかかっている電圧と定格電圧。
struct CoilVoltage {
    reference: String,
    volts: f64,
    rated: f64,
    /// 動作するとみなす、定格に対する割合。
    ratio: f64,
    /// 復帰するとみなす、定格に対する割合。
    dropout: f64,
    /// このコイルにつながる電源の電圧。分からなければ、最初の電源の電圧。
    supply: f64,
    /// 交流のコイル。直流の電圧では動かさない。
    alternating: bool,
}

impl CoilVoltage {
    fn pickup(&self) -> f64 {
        self.ratio * self.rated
    }

    /// 接点を動かせるか (定格電圧の [`PICKUP_RATIO`] 以上)。
    fn is_energized(&self) -> bool {
        // 橋の 1mΩ の降下で、ちょうど80%が下回らないように余裕を持たせる
        !self.alternating && self.volts > 1e-9 && self.volts >= self.pickup() - 1e-6
    }

    /// 動作したあと、動作したままでいるか (復帰電圧を超えている)。
    fn holds(&self) -> bool {
        !self.alternating && self.volts > self.dropout * self.rated + 1e-6
    }
}

/// 参照記号のあるコイルの電圧。定格電圧は値の欄の直流の電圧、決められなければ、コイルにつながる電源の電圧。
fn coil_voltages(
    sheet: &Sheet,
    opts: &crate::spice::DeckOptions,
    deck: &crate::spice::SpiceDeck,
    volts: &BTreeMap<String, f64>,
) -> Vec<CoilVoltage> {
    let nodes: BTreeMap<EntityId, &Vec<(String, String)>> = deck.pin_nodes.iter().map(|(id, pins)| (*id, pins)).collect();
    let groups = deck.conductor_groups();
    let same = |a: &str, b: &str| a == b || groups.get(a).is_some_and(|g| groups.get(b) == Some(g));
    // 両端が同じ電源の両側につながっていれば、その電源の電圧。片側だけなら、そちらにつながる電源の電圧
    let supply_volts = |a: &str, b: &str| {
        let touches = |node: &str| same(a, node) || same(b, node);
        let supplies = || deck.supplies.iter();
        supplies()
            .find(|s| (same(a, &s.plus) && same(b, &s.minus)) || (same(b, &s.plus) && same(a, &s.minus)))
            .or_else(|| supplies().find(|s| touches(&s.plus)))
            .or_else(|| supplies().find(|s| touches(&s.minus)))
            .map_or(deck.voltage, |s| s.volts)
    };
    named_coils(sheet)
        .filter_map(|s| {
            let [(_, a), (_, b), ..] = nodes.get(&s.id)?.as_slice() else { return None };
            let supply = supply_volts(a, b);
            Some(CoilVoltage {
                reference: s.reference.clone(),
                volts: (solved_voltage(volts, a) - solved_voltage(volts, b)).abs(),
                rated: rated_coil_voltage(opts, s).unwrap_or(supply),
                supply,
                ratio: pickup_ratio(opts, s),
                dropout: dropout_ratio(opts, s),
                alternating: alternating_coil(opts, s),
            })
        })
        .collect()
}

/// 交流のコイルか。コイルの種類の指定が先で、無ければ値の欄の交流の印で決める。
pub(crate) fn alternating_coil(opts: &crate::spice::DeckOptions, s: &crate::model::SymbolInstance) -> bool {
    match opts.attr(s, "coil_system").map(str::trim) {
        Some(t) if t.eq_ignore_ascii_case("dc") => false,
        // 「AC」など、選択肢にない書き方でも、交流を直流として扱わない (電源の種類と同じ読み方)
        Some(t) if t.to_ascii_lowercase().starts_with("ac") || t.contains("交流") => true,
        _ => {
            let written = opts.attr(s, "coil_v").filter(|t| !t.trim().is_empty());
            // 数字だけの入力は交流か直流かを言っていないので、値の欄で判断する
            match written {
                Some(t) if t.trim().parse::<f64>().is_err() => crate::rating::is_alternating_coil(t),
                _ => crate::rating::is_alternating_coil_value(&s.value),
            }
        }
    }
}

/// コイルの定格電圧。指定 (`coil_v`)、無ければ値の欄の直流の電圧。
pub(crate) fn rated_coil_voltage(opts: &crate::spice::DeckOptions, s: &crate::model::SymbolInstance) -> Option<f64> {
    opts.number(s, "coil_v").or_else(|| crate::rating::direct_voltage(&s.value)).filter(|v| *v > 0.0)
}

/// コイルが動作するとみなす割合 (属性 `pickup_ratio`、無ければ既定値)。
pub(crate) fn pickup_ratio(opts: &crate::spice::DeckOptions, s: &crate::model::SymbolInstance) -> f64 {
    opts.number(s, "pickup_ratio").filter(|r| *r > 0.0 && *r <= 1.0).unwrap_or(PICKUP_RATIO)
}

/// コイルが復帰するとみなす割合 (属性 `dropout_ratio`、無ければ既定値)。
pub(crate) fn dropout_ratio(opts: &crate::spice::DeckOptions, s: &crate::model::SymbolInstance) -> f64 {
    opts.number(s, "dropout_ratio").filter(|r| *r > 0.0 && *r <= 1.0).unwrap_or(DROPOUT_RATIO)
}

/// 電圧がかかっているコイルの参照記号。
fn energized_references(coils: &[CoilVoltage]) -> BTreeSet<String> {
    coils.iter().filter(|c| c.is_energized()).map(|c| c.reference.clone()).collect()
}

/// コイルに電圧がかかった機器を操作した状態にして解き直し、状態が変わらなくなるまで繰り返す。
/// 同じ状態に戻るか、上限 (リレーの数+2回) に達したら、最後の解で打ち切る。
fn settle_contacts(
    exe: &std::path::Path,
    sheet: &Sheet,
    symbols: &[SymbolDef],
    opts: &SimOptions,
    project: &Project,
) -> Result<Settled, SimError> {
    let user: BTreeSet<String> = opts.operated.iter().cloned().collect();
    let relays = named_coils(sheet).map(|s| s.reference.as_str()).collect::<BTreeSet<_>>().len();
    let limit = (relays + 2).min(MAX_CONTACT_PASSES);
    let timers: BTreeSet<String> = named_coils(sheet)
        .filter(|s| !delay_of(&s.symbol_id).is_none())
        .map(|s| s.reference.clone())
        .collect();
    // 解いた順の状態 (最後が今回の状態): (操作か動作で切り替える機器, コイルで動作した機器)
    let mut history: Vec<(BTreeSet<String>, BTreeSet<String>)> = vec![(user.clone(), BTreeSet::new())];
    // タイマは操作とコイルを分けて数える (ほかの機器は、どちらでも同じ接点の状態になる)
    let same = |a: &(BTreeSet<String>, BTreeSet<String>), b: &(BTreeSet<String>, BTreeSet<String>)| {
        a.0 == b.0 && a.1.intersection(&timers).eq(b.1.intersection(&timers))
    };
    loop {
        let (state, driven) = history.last().expect("状態").clone();
        let mut deck_opts = crate::spice::DeckOptions {
            open_switches: opts.open_switches.clone(),
            overrides: opts.overrides.clone(),
            shorts: opts.shorts.clone(),
            faults: opts.faults.clone(),
            contacts: ContactMode::AsDrawn,
            operated: user.iter().cloned().collect(),
            energized: driven.iter().cloned().collect(),
            instant_by_coil: Vec::new(),
            pin_names: opts.pin_names.clone(),
            source_rank: project.source_rank.clone(),
            left_out: project.left_out.clone(),
            short_nets: project.short_nets.clone(),
        };
        deck_opts.instant_by_coil = named_coils(sheet)
            .filter(|s| timers.contains(&s.reference) && !alternating_coil(&deck_opts, s))
            .map(|s| s.reference.clone())
            .collect();
        let deck = crate::spice::build_deck_with(sheet, symbols, &deck_opts)?;
        let volts = crate::ngspice::run_op(exe, &deck.deck, &deck.nodes)?;
        let coils = coil_voltages(sheet, &deck_opts, &deck, &volts);
        // 動作電圧に届いたコイルは動作し、動作しているコイルは復帰電圧を超える間そのまま
        let held = coils.iter().filter(|c| c.holds() && state.contains(&c.reference)).map(|c| c.reference.clone());
        let driven: BTreeSet<String> = energized_references(&coils).into_iter().chain(held).collect();
        let next = (user.union(&driven).cloned().collect(), driven);
        let seen = history.iter().position(|s| same(s, &next));
        let passes = history.len();
        let stable = same(&next, history.last().expect("状態"));
        if stable || seen.is_some() || passes >= limit {
            let unstable = (!stable).then(|| {
                history.push(next);
                // 操作指定したタイマは、コイルの動作だけが変わる
                let changing = history[seen.unwrap_or(0)..]
                    .windows(2)
                    .flat_map(|w| {
                        let coils = w[0].1.symmetric_difference(&w[1].1).filter(|r| timers.contains(*r));
                        w[0].0.symmetric_difference(&w[1].0).chain(coils).cloned().collect::<Vec<_>>()
                    })
                    .collect();
                Unstable { passes, repeated: seen.is_some(), changing }
            });
            return Ok(Settled { deck_opts, deck, volts, coils, unstable });
        }
        history.push(next);
    }
}

/// 電源が交流だけのシートでは、「電源がありません」ではなく、計算できない電源を示す。
pub(crate) fn name_ac_source(error: SimError, sheet: &Sheet, symbols: &[SymbolDef]) -> SimError {
    use crate::spice::SpiceError;
    if !matches!(error, SimError::Deck(SpiceError::NoSource)) {
        return error;
    }
    let devices: Vec<(EntityId, Text)> = rating_issues(sheet, symbols, &Default::default())
        .into_iter()
        .filter(|i| i.error == crate::rating::RatingError::Alternating)
        .map(|i| (i.entity_id, i.message))
        .collect();
    if devices.is_empty() { error } else { SimError::Deck(SpiceError::UnreadableValue { devices }) }
}

/// 実行ファイルと条件を指定して解く。
pub fn simulate_op_opts_with(
    exe: &std::path::Path,
    sheet: &Sheet,
    symbols: &[SymbolDef],
    opts: &SimOptions,
) -> Result<SimOpResult, SimError> {
    solve(exe, sheet, symbols, opts, &Project::default()).map(|solved| solved.result)
}

/// プロジェクト全体を1枚にまとめて解くときに足すもの。既定値はシート1枚の計算。
#[derive(Debug, Default)]
pub(crate) struct Project {
    /// 電源を選ぶ順。
    pub source_rank: BTreeMap<EntityId, usize>,
    /// 計算しない交流の電源。
    pub left_out: BTreeSet<EntityId>,
    /// 短絡指定の名前を探すネット。
    pub short_nets: Option<Vec<crate::netlist::Net>>,
    /// ネットの電圧を返すネット。None なら `sheet` の配線ごと。
    pub nets: Option<Vec<crate::netlist::Net>>,
    /// 図面の状態で開いている接点の注意に挙げる参照記号。None はすべて。
    pub listed: Option<BTreeSet<String>>,
}

/// 解いた結果と、その回路。
pub(crate) struct Solved {
    pub result: SimOpResult,
    pub deck: crate::spice::SpiceDeck,
    /// 回路を作った条件 (最後の接点の状態)。
    pub deck_opts: crate::spice::DeckOptions,
}

pub(crate) fn solve(
    exe: &std::path::Path,
    sheet: &Sheet,
    symbols: &[SymbolDef],
    opts: &SimOptions,
    project: &Project,
) -> Result<Solved, SimError> {
    let mut warnings = Vec::new();
    // シートに無い参照記号の指定は、注意を出して外す
    let mut opts = opts.clone();
    let references: BTreeSet<&str> = symbols_of(sheet).map(|s| s.reference.as_str()).collect();
    for (kind, kind_en, list) in [("開路", "open", &mut opts.open_switches), ("操作", "operated", &mut opts.operated)] {
        list.retain(|r| {
            let known = references.contains(r.as_str());
            if !known {
                warnings.push(t!("{kind}指定の参照記号 {r} が図面にありません", "Reference {r} set as {kind_en} is not on the drawing"));
            }
            known
        });
    }
    let opts = &opts;
    let open_switches = &opts.open_switches;
    let Settled { deck_opts, deck, volts, coils, unstable } = settle_contacts(exe, sheet, symbols, opts, project).map_err(|e| name_ac_source(e, sheet, symbols))?;
    let energized = energized_references(&coils);
    let volt_of = |node: &str| solved_voltage(&volts, node);

    if !open_switches.is_empty() {
        warnings.push(t!("開路指定: {}", "Opened: {}"; open_switches.join(", ")));
    }
    if !opts.operated.is_empty() {
        warnings.push(t!("操作指定: {}", "Operated: {}"; opts.operated.join(", ")));
    }
    for (r, attrs) in &opts.overrides {
        let list: Vec<String> = attrs.iter().map(|(k, v)| format!("{k}={v}")).collect();
        warnings.push(t!("置き換え: {r} {}", "Override: {r} {}"; list.join(" ")));
    }
    let open_at_rest: Vec<String> = deck
        .open_at_rest
        .iter()
        .filter(|r| project.listed.as_ref().is_none_or(|listed| listed.contains(*r)))
        .cloned()
        .collect();
    warnings.extend(open_contacts_warning(&open_at_rest));
    warnings.extend(deck.warnings.iter().cloned());

    let user: BTreeSet<String> = symbols_of(sheet)
        .filter(|s| !s.reference.is_empty() && deck_opts.attr(s, "sim_state").is_some_and(|v| v.trim() == "operated"))
        .map(|s| s.reference.clone())
        .chain(opts.operated.iter().cloned())
        .collect();
    let held: BTreeSet<&String> = coils.iter().filter(|c| c.holds()).map(|c| &c.reference).collect();
    // 限時動作のタイマは、コイルが動作しても設定時間の経過前なので、操作した機器に数えない
    let on_delay = |reference: &str| named_coils(sheet).any(|s| s.reference == reference && delay_of(&s.symbol_id) == Delay::On);
    let auto_operated: Vec<String> = deck_opts
        .energized
        .iter()
        .filter(|r| (energized.contains(*r) || held.contains(r)) && !user.contains(*r) && !on_delay(r))
        .cloned()
        .collect();
    let operated: Vec<String> = user.iter().chain(&auto_operated).cloned().collect::<BTreeSet<_>>().into_iter().collect();
    let has_coil = |reference: &str| named_coils(sheet).any(|s| s.reference == reference);
    for r in opts.operated.iter().collect::<BTreeSet<_>>() {
        let ac_only = coils.iter().any(|c| &c.reference == r && c.alternating);
        if has_coil(r) && !ac_only && !energized.contains(r) {
            warnings.push(match timer_delay(sheet, r) {
                Delay::On => t!("{r}: コイルに電圧がない状態で、設定時間の経過後として計算しています", "{r}: with no voltage on the coil, calculated as after the set time has elapsed"),
                Delay::Off => t!("{r}: コイルに電圧がない状態で、設定時間の経過前として計算しています", "{r}: with no voltage on the coil, calculated as before the set time elapses"),
                Delay::None => t!("{r}: 操作指定していますが、コイルに電圧がかかっていません (手動で操作した状態として計算しています)", "{r}: it is set as operated, but the coil has no voltage (calculated as manually operated)"),
            });
        }
    }
    // タイマ付きの電磁接触器のように、リレーのコイルで動く限時動作の接点も経過前
    let waits = |r: &str| symbols_of(sheet).any(|s| s.reference == r && relay_role(&s.symbol_id) != Some(RelayRole::Coil) && delay_of(&s.symbol_id) == Delay::On);
    let waiting: BTreeSet<&String> = energized.iter().filter(|r| waits(r) && !user.contains(*r)).collect();
    warnings.extend(waiting.iter().map(|r| t!("{r}: 限時接点は、設定時間の経過前の状態で計算しています", "{r}: timed contacts are calculated in the state before the set time elapses")));
    for c in &coils {
        if c.alternating {
            // 直流の電圧がかかっている交流のコイルは、判定できない
            continue;
        }
        let switched = energized.contains(&c.reference) || user.contains(&c.reference) || deck_opts.energized.contains(&c.reference);
        if !switched && c.volts > LOW_COIL_RATIO * c.supply {
            warnings.push(t!(
                "{}: コイルの電圧 {:.1}V が動作電圧 ({:.1}V = 定格 {}V の{}%) に届かないため、接点を切り替えていません",
                "{}: the coil voltage {:.1} V does not reach the pick-up voltage ({:.1} V = {4}% of the {3} V rating), so the contacts are not switched";
                c.reference,
                c.volts,
                c.pickup(),
                c.rated,
                (c.ratio * 1000.0).round() / 10.0
            ));
        }
    }
    let unstable_devices = unstable.as_ref().map(|u| {
        let mut devices: Vec<crate::not_calculated::UnstableDevice> = u
            .changing
            .iter()
            .filter_map(|reference| {
                let coil = named_coils(sheet).find(|s| &s.reference == reference)?;
                Some(crate::not_calculated::UnstableDevice { reference: reference.clone(), entity_id: coil.id })
            })
            .collect();
        devices.sort_by(|a, b| crate::natural::natural_cmp(&a.reference, &b.reference));
        crate::not_calculated::UnstableContacts { passes: u.passes, devices }
    });
    let unstable_finding = unstable.map(|Unstable { passes, repeated, changing }| {
        let message = if repeated {
            t!("接点の状態が安定しないため、{passes}回目の計算結果を表示しています (コイルが自分の接点で切れる回路など)。機器を操作指定して状態を固定してください", "The contact states do not settle, so the result of calculation {passes} is shown (for example a coil that opens its own contact). Set devices as operated to fix their states")
        } else {
            t!("接点の状態が {passes} 回の計算で落ち着かなかったため、最後の計算結果を表示しています", "The contact states did not settle after {passes} calculations, so the last result is shown")
        };
        warnings.push(message.clone());
        SimFinding {
            code: "sim.contacts_unstable".into(),
            severity: Severity::Warning,
            reference: String::new(),
            entity_ids: named_coils(sheet).filter(|s| changing.contains(&s.reference)).map(|s| s.id).collect(),
            value: 0.0,
            limit: 0.0,
            message,
        }
    });

    // ネット電圧: ネットの配線に対応するSPICE素子の両端ノード電圧のmin/max
    // SPICE はポートを知らないので、描いた配線のまとまりごと (接点に分けない)
    let nets = project.nets.clone().unwrap_or_else(|| crate::netlist::extract_wire_nets(sheet, symbols));
    let mut of_wire: BTreeMap<EntityId, (f64, f64)> = BTreeMap::new();
    for el in &deck.wire_elements {
        let range = of_wire.entry(el.entity_id).or_insert((f64::INFINITY, f64::NEG_INFINITY));
        for node in [&el.node_a, &el.node_b] {
            let v = volt_of(node);
            *range = (range.0.min(v), range.1.max(v));
        }
    }
    let mut net_voltages = Vec::new();
    for net in &nets {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for (low, high) in net.wire_ids.iter().filter_map(|id| of_wire.get(id)) {
            min = min.min(*low);
            max = max.max(*high);
        }
        if min.is_finite() {
            net_voltages.push(NetVoltage {
                name: net.name.clone(),
                volts_min: Some(min),
                volts_max: Some(max),
                wire_ids: net.wire_ids.clone(),
            });
        }
    }

    let amps_of = |el: &crate::spice::SpiceElement| -> f64 {
        let dv = (volt_of(&el.node_a) - volt_of(&el.node_b)).abs();
        if el.ohms > 0.0 { dv / el.ohms } else { 0.0 }
    };

    // 部品電流・電力: 部品由来の橋/負荷素子から算出
    let mut per_component: BTreeMap<EntityId, (f64, f64)> = BTreeMap::new();
    for el in &deck.component_elements {
        if matches!(el.kind, ElementKind::Short(_) | ElementKind::Tie) {
            continue;
        }
        let dv = (volt_of(&el.node_a) - volt_of(&el.node_b)).abs();
        let amps = amps_of(el);
        let e = per_component.entry(el.entity_id).or_insert((0.0, 0.0));
        e.0 = e.0.max(amps);
        e.1 += dv * amps;
    }
    // 役割が負荷の部品の電力は端子電圧 × 電流 (定電流源の電力は検出抵抗に出ないため)
    for t in &deck.load_terminals {
        if let Some(e) = per_component.get_mut(&t.entity_id) {
            e.1 = (volt_of(&t.plus) - volt_of(&t.minus)).abs() * e.0;
        }
    }
    let mut components = Vec::new();
    for (entity_id, (amps, watts)) in per_component {
        let Some(Entity::Symbol(s)) = sheet.entities.get(&entity_id) else { continue };
        let reference = if s.reference.is_empty() {
            s.symbol_id.clone()
        } else {
            s.reference.clone()
        };
        components.push(ComponentCurrent {
            reference,
            entity_id,
            amps: Some(amps),
            watts: Some(watts),
        });
    }
    components.sort_by(|a, b| a.reference.cmp(&b.reference));

    // 電池の電流は、電圧源の枝電流
    let supply_amps: BTreeMap<EntityId, f64> = deck
        .supplies
        .iter()
        .filter_map(|t| Some((t.entity_id, volts.get(t.branch.as_ref()?)?.abs())))
        .collect();
    let mut findings = findings(sheet, symbols, &deck_opts, &deck, &volt_of, &amps_of, &supply_amps);
    // 並び順はエラー → 警告 → 情報。参照記号のない指摘なので、警告の先頭に入る
    // 交流のコイルに直流の電圧がかかっていても、動作させたことにしない
    for c in coils.iter().filter(|c| c.alternating && c.volts > LOW_COIL_RATIO * c.supply) {
        findings.push(SimFinding {
            code: "sim.not_judged".into(),
            severity: Severity::Warning,
            reference: c.reference.clone(),
            entity_ids: named_coils(sheet).filter(|s| s.reference == c.reference).map(|s| s.id).collect(),
            value: c.volts,
            limit: 0.0,
            message: t!("{}: 交流のコイルのため、直流の計算では動作させていません", "{}: AC coil, so it is not operated in the DC calculation"; c.reference),
        });
    }
    if let Some(f) = unstable_finding {
        let at = findings.iter().take_while(|x| x.severity == Severity::Error).count();
        findings.insert(at, f);
    }
    // 6端子の電動機は、直流の計算の対象外
    findings.extend(symbols_of(sheet).filter(|s| s.symbol_id == crate::verify::SIX_LEAD_MOTOR_ID).map(|s| {
        let label = if s.reference.is_empty() { s.symbol_id.as_str() } else { s.reference.as_str() };
        SimFinding {
            code: "sim.not_judged".into(),
            severity: Severity::Warning,
            reference: s.reference.clone(),
            entity_ids: vec![s.id],
            value: 0.0,
            limit: 0.0,
            message: { let why = crate::verify::six_lead_motor_reason(); Text::new(format!("{label}: {why}"), format!("{label}: {}", why.get(Lang::En))) },
        }
    }));
    let loads = loads(sheet, symbols, &deck_opts, &deck, &volt_of, &amps_of, &supply_amps);

    let devices = device_results(sheet, symbols, &deck_opts, &deck, &volt_of, &loads);

    let result = SimOpResult {
        voltage: deck.voltage,
        nets: net_voltages,
        components,
        warnings,
        findings,
        loads,
        devices,
        status: crate::verify::SolveStatus::Solved,
        assumptions: assumptions_for(ContactMode::AsDrawn, &sheet.electrical),
        operated,
        auto_operated,
        ac: None,
        not_calculated: Vec::new(),
        unstable: unstable_devices,
    };
    Ok(Solved { result, deck, deck_opts })
}


/// 電線・部品ごとの負荷。限度は判定 (findings) と同じ規則で、部品で複数あれば負荷率の一番高いもの。
fn loads(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    opts: &crate::spice::DeckOptions,
    deck: &crate::spice::SpiceDeck,
    volt_of: &dyn Fn(&str) -> f64,
    amps_of: &dyn Fn(&crate::spice::SpiceElement) -> f64,
    supply_amps: &BTreeMap<EntityId, f64>,
) -> Vec<EntityLoad> {
    let defs: BTreeMap<&str, &SymbolDef> = symbols.iter().map(|d| (d.id.as_str(), d)).collect();
    let mut out = Vec::new();

    // 電線: 区間を弧長の順に並べてあるので、最初の区間の node_a が始点、最後の区間の node_b が終点
    let mut by_wire: BTreeMap<EntityId, Vec<&crate::spice::SpiceElement>> = BTreeMap::new();
    for el in &deck.wire_elements {
        by_wire.entry(el.entity_id).or_default().push(el);
    }
    for (id, els) in by_wire {
        let Some(Entity::Wire(w)) = sheet.entities.get(&id) else { continue };
        let amps = els.iter().map(|e| amps_of(e)).fold(0.0, f64::max);
        let volts = vec![Some(volt_of(&els[0].node_a)), Some(volt_of(&els[els.len() - 1].node_b))];
        let limit = ampacity(w.sq).map(|a| a * sheet.electrical.reduction_factor);
        out.push(EntityLoad {
            entity_id: id,
            kind: LoadKind::Wire,
            amps: Some(amps),
            volts,
            limit,
            limit_kind: limit.map(|_| LimitKind::WireAmpacity),
            ratio: limit.map(|l| amps / l),
        });
    }

    // 区間ケーブル: 芯のうち許容電流に対する余裕の一番少ないもの
    let mut by_cable: BTreeMap<EntityId, (&crate::spice::SpiceElement, f64, Option<f64>)> = BTreeMap::new();
    for el in &deck.cable_elements {
        let Some(Entity::Cable(c)) = sheet.entities.get(&el.entity_id) else { continue };
        let ElementKind::CableCore(core) = &el.kind else { continue };
        let sq = c.core_sq(core);
        let limit = (sq > 0.0).then(|| ampacity(sq).map(|a| a * sheet.electrical.reduction_factor)).flatten();
        let amps = amps_of(el);
        match by_cable.entry(el.entity_id) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert((el, amps, limit));
            }
            std::collections::btree_map::Entry::Occupied(mut e) => {
                if tighter((amps, limit), (e.get().1, e.get().2)) {
                    e.insert((el, amps, limit));
                }
            }
        }
    }
    for (id, (el, amps, limit)) in by_cable {
        out.push(EntityLoad {
            entity_id: id,
            kind: LoadKind::Wire,
            amps: Some(amps),
            volts: vec![Some(volt_of(&el.node_a)), Some(volt_of(&el.node_b))],
            limit,
            limit_kind: limit.map(|_| LimitKind::WireAmpacity),
            ratio: limit.map(|l| amps / l),
        });
    }

    // 部品: 短絡・接地の基準は数えない
    let mut by_symbol: BTreeMap<EntityId, Vec<&crate::spice::SpiceElement>> = BTreeMap::new();
    for el in &deck.component_elements {
        if matches!(el.kind, ElementKind::Short(_) | ElementKind::Tie) {
            continue;
        }
        by_symbol.entry(el.entity_id).or_default().push(el);
    }
    // 電池は素子を持たない (並列のときの内部抵抗を除く) が、電流と限度を持つ
    for id in supply_amps.keys() {
        by_symbol.entry(*id).or_default();
    }
    let pin_nodes: BTreeMap<EntityId, &Vec<(String, String)>> = deck.pin_nodes.iter().map(|(id, l)| (*id, l)).collect();
    for (id, els) in by_symbol {
        let Some(Entity::Symbol(s)) = sheet.entities.get(&id) else { continue };
        let Some(def) = defs.get(s.symbol_id.as_str()) else { continue };
        let role = effective_role(def);
        let source_amps = supply_amps.get(&id).copied();
        let max_kind = |pred: &dyn Fn(&ElementKind) -> bool| -> f64 {
            els.iter().filter(|e| pred(&e.kind)).map(|e| amps_of(e)).fold(0.0, f64::max)
        };
        let amps = els.iter().map(|e| amps_of(e)).fold(source_amps.unwrap_or(0.0), f64::max);
        let mut candidates: Vec<(LimitKind, f64, f64)> = Vec::new(); // (種類, 限度, その限度と比べる電流)
        if crate::spice::is_fuse(def) {
            if let Some(r) = opts.fuse_rating(s) {
                candidates.push((LimitKind::FuseRating, r, max_kind(&|k| matches!(k, ElementKind::Bridge))));
            }
        }
        // ピンや接点を通る電流がない部品 (負荷・電源など) では、ピン定格と比べるものがない
        let through_pins = |k: &ElementKind| matches!(k, ElementKind::Pin(_) | ElementKind::Bridge);
        if let Some(r) = opts.number(s, "pin_rating_a").filter(|_| els.iter().any(|e| through_pins(&e.kind))) {
            candidates.push((LimitKind::PinRating, r, max_kind(&through_pins)));
        }
        if role == Some(SimRole::Source) {
            if let Some(r) = opts.number(s, "i_max_a") {
                let amps = source_amps.unwrap_or_else(|| max_kind(&|k| matches!(k, ElementKind::Source)));
                candidates.push((LimitKind::SourceMax, r, amps));
            }
        }
        if role == Some(SimRole::Converter) {
            if let Some(r) = opts.number(s, "i_out_a") {
                candidates.push((LimitKind::ConverterOut, r, max_kind(&|k| matches!(k, ElementKind::ConverterOut))));
            }
        }
        let best = candidates
            .into_iter()
            .filter(|(_, limit, _)| *limit > 0.0)
            .max_by(|a, b| (a.2 / a.1).total_cmp(&(b.2 / b.1)));
        let volts = pin_nodes.get(&id).map(|l| l.iter().map(|(_, n)| Some(volt_of(n))).collect()).unwrap_or_default();
        out.push(EntityLoad {
            entity_id: id,
            kind: LoadKind::Component,
            amps: Some(amps),
            volts,
            limit: best.map(|b| b.1),
            limit_kind: best.map(|b| b.0),
            ratio: best.map(|b| b.2 / b.1),
        });
    }
    out
}

/// 部品ごとの結果。限度は [`loads`]、負荷の下限の電圧は [`findings`] と同じ値を使う。
fn device_results(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    opts: &crate::spice::DeckOptions,
    deck: &crate::spice::SpiceDeck,
    volt_of: &dyn Fn(&str) -> f64,
    loads: &[EntityLoad],
) -> Vec<DeviceResult> {
    let defs: BTreeMap<&str, &SymbolDef> = symbols.iter().map(|d| (d.id.as_str(), d)).collect();
    // 配線かほかの端子につながっているピンの数 (つながっていないピンにも解の節点はある)
    let mut wired: BTreeMap<EntityId, BTreeSet<String>> = BTreeMap::new();
    for net in crate::netlist::extract_netlist(sheet, symbols) {
        if net.pins.len() > 1 || !net.wire_ids.is_empty() || !net.cable_cores.is_empty() {
            for p in net.pins {
                wired.entry(p.entity_id).or_default().insert(p.pin);
            }
        }
    }
    // 節点につながる電線・部品
    let mut at_node: BTreeMap<&str, BTreeSet<EntityId>> = BTreeMap::new();
    let mut elements: BTreeMap<EntityId, Vec<&crate::spice::SpiceElement>> = BTreeMap::new();
    for el in deck.wire_elements.iter().chain(&deck.component_elements).chain(&deck.cable_elements) {
        if matches!(el.kind, ElementKind::Short(_) | ElementKind::Tie) {
            continue;
        }
        for node in [&el.node_a, &el.node_b] {
            at_node.entry(node).or_default().insert(el.entity_id);
        }
        elements.entry(el.entity_id).or_default().push(el);
    }
    for t in &deck.supplies {
        for node in [&t.plus, &t.minus] {
            at_node.entry(node).or_default().insert(t.entity_id);
        }
    }
    let loads: BTreeMap<EntityId, &EntityLoad> = loads.iter().map(|l| (l.entity_id, l)).collect();
    let load_ends: BTreeMap<EntityId, (&str, &str)> =
        deck.load_terminals.iter().map(|t| (t.entity_id, (t.plus.as_str(), t.minus.as_str()))).collect();
    let supply_ends: BTreeMap<EntityId, (&str, &str)> =
        deck.supplies.iter().map(|t| (t.entity_id, (t.plus.as_str(), t.minus.as_str()))).collect();
    let pin_nodes: BTreeMap<EntityId, &[(String, String)]> = deck.pin_nodes.iter().map(|(id, l)| (*id, l.as_slice())).collect();

    let mut out: Vec<DeviceResult> = Vec::new();
    for s in symbols_of(sheet) {
        let Some(def) = defs.get(s.symbol_id.as_str()) else { continue };
        let role = effective_role(def);
        let rated_role = matches!(role, Some(SimRole::Source | SimRole::Converter | SimRole::Fuse | SimRole::Load));
        if !rated_role && opts.number(s, "pin_rating_a").is_none() {
            continue;
        }
        let els = elements.get(&s.id).map(Vec::as_slice).unwrap_or(&[]);
        // 2つ以上の端子か、同じ番号のピンの両側が回路につながっている部品だけを、回路にあるとする
        let two_pins = wired.get(&s.id).is_some_and(|pins| pins.len() >= 2);
        let shared = |node: &str| at_node.get(node).is_some_and(|ids| ids.len() > 1);
        let both_sides = els.iter().any(|e| matches!(e.kind, ElementKind::Pin(_)) && shared(&e.node_a) && shared(&e.node_b));
        let load = loads.get(&s.id).filter(|_| two_pins || both_sides);
        // 極性のある負荷の電圧は、下限の判定 (findings) と同じく向きを付ける
        let volts = load.and_then(|_| {
            if let Some((plus, minus)) = load_ends.get(&s.id) {
                let v = volt_of(plus) - volt_of(minus);
                return Some(if def.sim.is_none() { v.abs() } else { v });
            }
            let (plus, minus) = supply_ends.get(&s.id).copied().or(match pin_nodes.get(&s.id) {
                Some([a, b]) => Some((a.1.as_str(), b.1.as_str())),
                _ => None,
            })?;
            Some((volt_of(plus) - volt_of(minus)).abs())
        });
        let unknown_current = role == Some(SimRole::Load) && crate::spice::load_current(s, opts).is_none();
        let amps = load.filter(|_| !unknown_current).and_then(|l| match role {
            // 変換器は、定格と比べる出力の電流
            Some(SimRole::Converter) => Some(
                els.iter()
                    .filter(|e| matches!(e.kind, ElementKind::ConverterOut))
                    .map(|e| (volt_of(&e.node_a) - volt_of(&e.node_b)).abs() / e.ohms)
                    .fold(0.0, f64::max),
            ),
            _ => l.amps,
        });
        // 役割の定格が分からなければ、ピン定格の内側でも判定したことにしない
        let own_rating_missing = match role {
            Some(SimRole::Fuse) => opts.fuse_rating(s).is_none(),
            Some(SimRole::Source) => opts.number(s, "i_max_a").is_none(),
            Some(SimRole::Converter) => opts.number(s, "i_out_a").is_none(),
            _ => false,
        };
        let current_limit = load.filter(|l| !own_rating_missing || l.ratio.unwrap_or(0.0) > 1.0).and_then(|l| l.limit);
        let v_min = (role == Some(SimRole::Load) && load_ends.contains_key(&s.id))
            .then(|| opts.number(s, "v_min"))
            .flatten();
        // 電圧の下限を割っていれば、その値を定格の欄に出す
        let low = matches!((v_min, volts), (Some(min), Some(v)) if v < min - 1e-9);
        let (rating, rating_unit) = match (current_limit, v_min) {
            (_, Some(min)) if low => (Some(min), Some(RatingUnit::V)),
            (Some(limit), _) => (Some(limit), Some(RatingUnit::A)),
            (None, Some(min)) => (Some(min), Some(RatingUnit::V)),
            (None, None) => (None, None),
        };
        let unjudged = if two_pins && els.is_empty() && matches!(role, Some(SimRole::Fuse | SimRole::Conductor)) {
            Some(Unjudged::Open)
        } else if load.is_none() {
            Some(Unjudged::NotInCircuit)
        } else if unknown_current {
            Some(Unjudged::NoCurrent)
        } else if rating.is_none() {
            Some(Unjudged::NoRating)
        } else {
            None
        };
        out.push(DeviceResult {
            entity_id: s.id,
            reference: s.reference.clone(),
            symbol_id: s.symbol_id.clone(),
            volts,
            amps,
            rating,
            rating_unit,
            unjudged,
        });
    }
    out.sort_by(|a, b| crate::natural::natural_cmp(&a.reference, &b.reference).then(a.entity_id.cmp(&b.entity_id)));
    out
}

/// 定格の判定。属性 (置き換え後) の限度と、シミュレーションの電流・電圧を比べる。
fn findings(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    opts: &crate::spice::DeckOptions,
    deck: &crate::spice::SpiceDeck,
    volt_of: &dyn Fn(&str) -> f64,
    amps_of: &dyn Fn(&crate::spice::SpiceElement) -> f64,
    supply_amps: &BTreeMap<EntityId, f64>,
) -> Vec<SimFinding> {
    let defs: BTreeMap<&str, &SymbolDef> = symbols.iter().map(|d| (d.id.as_str(), d)).collect();
    let mut out: Vec<SimFinding> = Vec::new();
    // 部品ごとの素子
    let mut by_symbol: BTreeMap<EntityId, Vec<&crate::spice::SpiceElement>> = BTreeMap::new();
    for el in &deck.component_elements {
        by_symbol.entry(el.entity_id).or_default().push(el);
    }
    let max_of = |els: &[&crate::spice::SpiceElement], pred: &dyn Fn(&ElementKind) -> bool| -> f64 {
        els.iter().filter(|e| pred(&e.kind)).map(|e| amps_of(e)).fold(0.0, f64::max)
    };
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s.symbol_id.as_str()) else { continue };
        let els = by_symbol.get(&s.id).map(Vec::as_slice).unwrap_or(&[]);
        let label = if s.reference.is_empty() { def.id.as_str() } else { s.reference.as_str() };
        let role = effective_role(def);
        let mut push = |code: &str, severity: Severity, value: f64, limit: f64, message: Text| {
            out.push(SimFinding {
                code: code.into(),
                severity,
                reference: s.reference.clone(),
                entity_ids: vec![s.id],
                value,
                limit,
                message,
            });
        };
        // ヒューズ: 役割 fuse か同梱の fuse。定格は rating_a、無ければ値の文字
        if crate::spice::is_fuse(def) {
            let rating = opts.fuse_rating(s);
            if let Some(rating) = rating {
                let amps = max_of(els, &|k| matches!(k, ElementKind::Bridge));
                if amps > rating + 1e-9 {
                    push("sim.fuse_rating", Severity::Warning, amps, rating,
                        t!("{label}: 電流 {amps:.2}A がヒューズ定格 {rating}A を超えています", "{label}: the current {amps:.2} A exceeds the fuse rating of {rating} A"));
                }
            } else if opts.fuse_rating_missing(s) {
                let amps = max_of(els, &|k| matches!(k, ElementKind::Bridge));
                if amps > 1e-6 {
                    push("sim.not_judged", Severity::Info, amps, 0.0, crate::rating::no_fuse_rating_message(label));
                }
            }
        }
        // ピン定格: 同じ番号の貫通・導通の橋を流れる電流
        if let Some(limit) = opts.number(s, "pin_rating_a") {
            for el in els.iter().filter(|e| matches!(e.kind, ElementKind::Pin(_) | ElementKind::Bridge)) {
                let amps = amps_of(el);
                if amps > limit + 1e-9 {
                    let (pin, pin_en) = match &el.kind {
                        ElementKind::Pin(no) => (format!("ピン{no}"), format!("pin {no}")),
                        _ => ("接点".to_string(), "contact".to_string()),
                    };
                    push("sim.pin_rating", Severity::Warning, amps, limit,
                        Text::new(format!("{label} {pin}: 電流 {amps:.2}A がピン定格 {limit}A を超えています"), format!("{label} {pin_en}: the current {amps:.2} A exceeds the pin rating of {limit} A")));
                }
            }
        }
        match role {
            Some(SimRole::Source) => {
                if let Some(limit) = opts.number(s, "i_max_a") {
                    let amps = supply_amps
                        .get(&s.id)
                        .copied()
                        .unwrap_or_else(|| max_of(els, &|k| matches!(k, ElementKind::Source)));
                    if amps > limit + 1e-9 {
                        push("sim.source_overload", Severity::Warning, amps, limit,
                            t!("{label}: 電源の電流 {amps:.2}A が許容 {limit}A を超えています", "{label}: the supply current {amps:.2} A exceeds the maximum of {limit} A"));
                    }
                }
            }
            Some(SimRole::Converter) => {
                if let Some(limit) = opts.number(s, "i_out_a") {
                    let amps = max_of(els, &|k| matches!(k, ElementKind::ConverterOut));
                    if amps > limit + 1e-9 {
                        push("sim.converter_overload", Severity::Warning, amps, limit,
                            t!("{label}: 変換器の出力電流 {amps:.2}A が定格 {limit}A を超えています", "{label}: the converter output current {amps:.2} A exceeds the rating of {limit} A"));
                    }
                }
            }
            Some(SimRole::Load) => {
                if let (Some(v_min), Some(t)) =
                    (opts.number(s, "v_min"), deck.load_terminals.iter().find(|t| t.entity_id == s.id))
                {
                    let v = volt_of(&t.plus) - volt_of(&t.minus);
                    // 同梱の負荷には極性がない
                    let v = if def.sim.is_none() { v.abs() } else { v };
                    if v < v_min - 1e-9 {
                        push("sim.load_voltage", Severity::Warning, v, v_min,
                            t!("{label}: 端子電圧 {v:.2}V が下限 {v_min}V を下回っています", "{label}: the terminal voltage {v:.2} V is below the minimum of {v_min} V"));
                    }
                }
            }
            _ => {}
        }
    }
    // 電線の許容電流 (sq の表)。表の範囲外の太さは、電流が流れていれば判定していないことを知らせる
    let mut per_wire: BTreeMap<EntityId, f64> = BTreeMap::new();
    for el in &deck.wire_elements {
        let e = per_wire.entry(el.entity_id).or_insert(0.0);
        *e = e.max(amps_of(el));
    }
    for (wid, amps) in per_wire {
        let Some(Entity::Wire(w)) = sheet.entities.get(&wid) else { continue };
        if w.sq <= 0.0 || amps <= 1e-6 {
            continue;
        }
        let (code, severity, limit, message) = match ampacity(w.sq).map(|a| a * sheet.electrical.reduction_factor) {
            Some(cap) if amps > cap + 1e-9 => (
                "sim.wire_ampacity",
                Severity::Error,
                cap,
                t!("電線 {}sq の許容電流 {cap}A を、電流 {amps:.2}A が超えています ({AMPACITY_SHORT})", "The current {amps:.2} A exceeds the ampacity {cap} A of the {} sq wire ({AMPACITY_SHORT_EN})"; w.sq),
            ),
            Some(_) => continue,
            None => ("sim.wire_unchecked", Severity::Info, 0.0, unchecked_message(w.sq, amps)),
        };
        out.push(SimFinding {
            code: code.into(),
            severity,
            reference: String::new(),
            entity_ids: vec![w.id],
            value: amps,
            limit,
            message,
        });
    }
    for el in &deck.cable_elements {
        let Some(Entity::Cable(c)) = sheet.entities.get(&el.entity_id) else { continue };
        let ElementKind::CableCore(core) = &el.kind else { continue };
        let (amps, sq) = (amps_of(el), c.core_sq(core));
        if sq <= 0.0 || amps <= 1e-6 {
            continue;
        }
        let head = t!("ケーブル {} の芯 {core}", "core {core} of cable {}"; c.reference);
        let (code, severity, limit, message) = match ampacity(sq).map(|a| a * sheet.electrical.reduction_factor) {
            Some(cap) if amps > cap + 1e-9 => (
                "sim.wire_ampacity",
                Severity::Error,
                cap,
                Text::new(format!("{head} ({sq}sq) の許容電流 {cap}A を、電流 {amps:.2}A が超えています ({AMPACITY_SHORT})"), format!("The current {amps:.2} A exceeds the ampacity {cap} A of {} ({sq} sq) ({AMPACITY_SHORT_EN})", head.get(Lang::En))),
            ),
            Some(_) => continue,
            None => ("sim.wire_unchecked", Severity::Info, 0.0, { let why = unchecked_message(sq, amps); Text::new(format!("{head}: {why}"), format!("{}: {}", head.get(Lang::En), why.get(Lang::En))) }),
        };
        out.push(SimFinding {
            code: code.into(),
            severity,
            reference: c.reference.clone(),
            entity_ids: vec![c.id],
            value: amps,
            limit,
            message,
        });
    }
    for issue in rating_issues(sheet, symbols, opts) {
        let alternating = issue.error == crate::rating::RatingError::Alternating;
        out.push(SimFinding {
            code: if alternating { "sim.not_judged" } else { "sim.unreadable_value" }.into(),
            severity: if alternating { Severity::Warning } else { Severity::Error },
            reference: issue.reference,
            entity_ids: vec![issue.entity_id],
            value: 0.0,
            limit: 0.0,
            message: issue.message,
        });
    }
    let rank = |s: &Severity| match s {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    };
    out.sort_by(|a, b| rank(&a.severity).cmp(&rank(&b.severity)).then(a.reference.cmp(&b.reference)));
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::model::*;
    use crate::symbol::sheet_symbol_defs;
    use uuid::Uuid;

    fn series_circuit(lamp_current: &str) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let mut lamp_attrs = std::collections::BTreeMap::new();
        lamp_attrs.insert("current_a".to_string(), lamp_current.to_string());
        let syms = [
            ("battery", "BT1", 60.0, "DC24V", std::collections::BTreeMap::new()),
            ("fuse", "F1", 100.0, "10A", std::collections::BTreeMap::new()),
            ("switch_spst", "SW1", 140.0, "", std::collections::BTreeMap::new()),
            ("lamp", "L1", 190.0, "", lamp_attrs),
        ];
        for (sid, r, x, v, attrs) in syms {
            let e = Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: sid.into(),
                at: Point::new(x, 100.0),
                rotation: 0,
                mirror: false,
                reference: r.into(),
                value: v.into(),
                attrs,
            });
            sheet.entities.insert(e.id(), e);
        }
        let wires = [
            vec![(67.5, 100.0), (92.5, 100.0)],
            vec![(107.5, 100.0), (132.5, 100.0)],
            vec![(147.5, 100.0), (182.5, 100.0)],
            vec![
                (197.5, 100.0),
                (220.0, 100.0),
                (220.0, 140.0),
                (40.0, 140.0),
                (40.0, 100.0),
                (52.5, 100.0),
            ],
        ];
        for pts in wires {
            let e = Entity::Wire(Wire {
                id: Uuid::new_v4(),
                points: pts.into_iter().map(|(x, y)| Point::new(x, y)).collect(),
                color: "red".into(),
                sq: 0.75,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: None,
                dashed: false, weight_mm: None,
                net_fixed: false,
                number: None,
                net_name: None,
            });
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    /// The stated assumptions say that the circuit analysis is DC only while single-phase and balanced three-phase AC are calculated by formulas, and never that AC or three-phase is not calculated.
    /// 計算の前提は、回路の解析が直流だけで、単相と平衡した三相の交流は式で計算すると示す。交流や三相を計算しないとは示さない。
    #[test]
    fn the_assumptions_do_not_deny_the_ac_calculation() {
        let all = assumptions(ContactMode::AsDrawn);
        assert_eq!(all[0], "回路の解析は直流の動作点だけです。交流は、単相と平衡した三相を式で計算します。不平衡の三相と過渡現象は計算していません。");
        assert!(!all.iter().any(|a| a.contains("交流、三相")), "{all:?}");
    }

    /// A coil whose entered voltage is a bare number takes AC or DC from the value field.
    /// コイルの入力電圧が数字だけのときは、交流か直流かを値の欄で判断します。
    #[test]
    fn a_bare_coil_voltage_takes_the_kind_from_the_value() {
        let coil = |value: &str, coil_v: &str| SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "relay_coil".into(),
            at: Point::new(0.0, 0.0),
            rotation: 0,
            mirror: false,
            reference: "K1".into(),
            value: value.into(),
            attrs: [("coil_v".to_string(), coil_v.to_string())].into(),
        };
        let opts = crate::spice::DeckOptions::default();
        assert!(alternating_coil(&opts, &coil("AC200V", "200")));
        assert!(!alternating_coil(&opts, &coil("AC200V", "DC24V")));
        assert!(!alternating_coil(&opts, &coil("DC24V", "24")));
    }

    /// Simulation with an invalid ngspice binary fails with an explicit error (no silent fallback).
    /// 不正なngspice実行ファイルでのシミュレーションは明示的なエラーになる(暗黙のフォールバックはしない)。
    #[test]
    fn missing_ngspice_is_an_explicit_error() {
        let sheet = series_circuit("2");
        let err = simulate_op_with(
            std::path::Path::new("/nonexistent/ngspice"),
            &sheet,
            &sheet_symbol_defs(&sheet),
            &[],
        )
        .unwrap_err();
        assert!(matches!(err, SimError::Ngspice(_)), "{err:?}");
    }

    /// With the switch operated, the DC operating point reports per-net voltages (0-24 V here) and per-component current and power (a 2 A lamp shows ~2 A / ~48 W).
    /// スイッチを操作すると、DC動作点はネットごとの電圧(この例では0〜24V)と部品ごとの電流・電力を報告する(2Aランプは約2A/約48W)。
    #[test]
    fn op_reports_net_voltages_and_component_currents() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let sheet = series_circuit("2");
        let opts = SimOptions { operated: vec!["SW1".into()], ..Default::default() };
        let r = simulate_op_opts_with(&exe, &sheet, &sheet_symbol_defs(&sheet), &opts).unwrap();
        assert!((r.voltage - 24.0).abs() < 1e-9);
        // 2A負荷 (24V/12Ω)。配線・橋は1mΩなのでほぼ2A
        let l1 = r.components.iter().find(|c| c.reference == "L1").unwrap();
        assert!((l1.amps.unwrap() - 2.0).abs() < 0.01, "{l1:?}");
        assert!((l1.watts.unwrap() - 48.0).abs() < 0.5, "{l1:?}");
        let f1 = r.components.iter().find(|c| c.reference == "F1").unwrap();
        assert!((f1.amps.unwrap() - 2.0).abs() < 0.01, "{f1:?}");
        // ネットは4つ、電圧は0V〜24Vの範囲
        assert_eq!(r.nets.len(), 4, "{:?}", r.nets);
        let vmax = r.nets.iter().filter_map(|n| n.volts_max).fold(0.0, f64::max);
        assert!((vmax - 24.0).abs() < 0.01, "{vmax}");
    }

    /// Declaring an operated switch open in the what-if analysis drops the load current to zero, and the result notes which switches were opened.
    /// what-ifで操作状態のスイッチを開路指定すると負荷電流はゼロになり、結果にどのスイッチを開いたかが明記される。
    #[test]
    fn open_switch_cuts_the_current() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let sheet = series_circuit("2");
        let opts = SimOptions { open_switches: vec!["SW1".into()], operated: vec!["SW1".into()], ..Default::default() };
        let r = simulate_op_opts_with(&exe, &sheet, &sheet_symbol_defs(&sheet), &opts).unwrap();
        let l1 = r.components.iter().find(|c| c.reference == "L1").unwrap();
        assert!(l1.amps.unwrap() < 1e-3, "開路で電流はほぼ0: {l1:?}");
        assert!(r.warnings.iter().any(|w| w.contains("SW1")));
    }

    /// A wire between two ports is one net in the voltage list, not one per contact with the same copied voltage, because SPICE does not know ports.
    /// 2つのポートを結ぶ配線は、電圧の一覧で1ネットになる (SPICE はポートを知らないので、接点ごとに同じ電圧を写したネットにはしない)。
    #[test]
    fn a_port_wire_is_one_net_in_the_voltages() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        use crate::cable::test_support::{insert, wire};
        let mut sheet = series_circuit("2");
        let a = insert(&mut sheet, Entity::Symbol(port_block("39", 100.0, 200.0, "right", "U3", &USB)));
        let b = insert(&mut sheet, Entity::Symbol(port_block("40", 200.0, 200.0, "left", "U1", &USB)));
        let (pa, pb) = (pin_at(&sheet, a, "U3"), pin_at(&sheet, b, "U1"));
        let w = insert(&mut sheet, Entity::Wire(wire(&[(pa.x, pa.y), (pb.x, pb.y)])));
        let r = simulate_op_with(&exe, &sheet, &sheet_symbol_defs(&sheet), &[]).unwrap();
        let on_port: Vec<&NetVoltage> = r.nets.iter().filter(|n| n.wire_ids.contains(&w)).collect();
        assert_eq!(on_port.len(), 1, "{on_port:?}");
    }

    // ---- 役割付きシンボル (ユーザーシンボルのシミュレーション) ----

    use crate::symbol::{PinDef, PinDir, Primitive, SimRole, SimSpec, TextSlot};

    /// 役割付きのテスト用シンボル。ピンは (番号, x, y)。
    pub(crate) fn role_def(id: &str, role: SimRole, pins: &[(&str, f64, f64)], sim_pins: &[&str]) -> SymbolDef {
        SymbolDef {
            id: id.into(),
            name: id.into(),
            name_ja: id.into(),
            category: "user".into(),
            ref_prefix: "X".into(),
            keywords: vec![],
            primitives: vec![Primitive::Rect { p1: Point::new(-1.0, -1.0), p2: Point::new(1.0, 1.0), filled: false }],
            pins: pins
                .iter()
                .map(|(n, x, y)| PinDef {
                    number: (*n).into(),
                    name: String::new(),
                    at: Point::new(*x, *y),
                    dir: PinDir::default(),
                    contacts: vec![],
                })
                .collect(),
            text_slots: vec![TextSlot { key: crate::symbol::SLOT_TAG.into(), at: Point::new(0.0, -3.0), height: 2.5 }],
            free_pins: true,
            net: None,
            net_from_value: false,
            through: false,
            sim: Some(SimSpec { role, pins: sim_pins.iter().map(|p| (*p).into()).collect() }),
        }
    }

    /// テスト用のシンボル定義一式: 電源・負荷・ヒューズ・変換器・貫通コネクタ (役割なし)。
    fn role_defs() -> Vec<SymbolDef> {
        vec![
            role_def("t_src", SimRole::Source, &[("+", 0.0, 0.0), ("-", 0.0, 10.0)], &["+", "-"]),
            role_def("t_load", SimRole::Load, &[("+", 0.0, 0.0), ("-", 0.0, 10.0)], &["+", "-"]),
            role_def("t_fuse", SimRole::Fuse, &[("1", 0.0, 0.0), ("2", 10.0, 0.0)], &[]),
            role_def(
                "t_conv",
                SimRole::Converter,
                &[("i+", 0.0, 0.0), ("i-", 0.0, 10.0), ("o+", 20.0, 0.0), ("o-", 20.0, 10.0)],
                &["i+", "i-", "o+", "o-"],
            ),
            role_def("t_cn", SimRole::None, &[("1", 0.0, 0.0), ("1", 10.0, 0.0)], &[]),
        ]
    }

    fn place(sheet: &mut Sheet, symbol_id: &str, reference: &str, x: f64, y: f64, attrs: &[(&str, &str)]) -> EntityId {
        let e = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
        });
        let id = e.id();
        sheet.entities.insert(id, e);
        id
    }

    fn add_wire(sheet: &mut Sheet, pts: &[(f64, f64)], sq: f64, length_m: Option<f64>) -> EntityId {
        let e = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: pts.iter().map(|(x, y)| Point::new(*x, *y)).collect(),
            color: String::new(),
            sq,
            length_m,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false,
            weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        });
        let id = e.id();
        sheet.entities.insert(id, e);
        id
    }

    /// 電源 BT1 → ヒューズ F1 → 負荷 LD1 の直列回路 (電線は 0.75sq、長さなし)。
    fn role_series(src: &[(&str, &str)], fuse: &[(&str, &str)], load: &[(&str, &str)]) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, src);
        place(&mut sheet, "t_fuse", "F1", 20.0, 100.0, fuse);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, load);
        add_wire(&mut sheet, &[(0.0, 100.0), (20.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(30.0, 100.0), (50.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], 0.75, None);
        sheet
    }

    fn run(sheet: &Sheet, opts: &SimOptions) -> Option<SimOpResult> {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return None;
        };
        Some(simulate_op_opts_with(&exe, sheet, &role_defs(), opts).unwrap())
    }

    fn amps(r: &SimOpResult, reference: &str) -> f64 {
        r.components.iter().find(|c| c.reference == reference).and_then(|c| c.amps).unwrap_or(0.0)
    }

    /// A user symbol marked as a source drives a user symbol marked as a load: the load draws exactly its current_a (2 A) and the source and fuse carry the same current.
    /// 電源の役割を付けたユーザーシンボルが、負荷の役割を付けたユーザーシンボルに電流を流す: 負荷は属性 current_a どおり 2A を流し、電源とヒューズも同じ電流になる。
    #[test]
    fn a_user_source_feeds_a_user_load_at_its_current() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "10")], &[("current_a", "2")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert!((r.voltage - 24.0).abs() < 1e-9);
        for reference in ["LD1", "F1", "BT1"] {
            assert!((amps(&r, reference) - 2.0).abs() < 0.01, "{reference}: {:?}", r.components);
        }
        let ld = r.components.iter().find(|c| c.reference == "LD1").unwrap();
        assert!((ld.watts.unwrap() - 48.0).abs() < 0.5, "{ld:?}");
        assert!(r.findings.is_empty(), "{:?}", r.findings);
    }

    /// A load without current_a only marks its presence (a tiny placeholder current), as before.
    /// current_a の無い負荷は、これまでどおり存在を示すだけ (ごく小さい電流) になる。
    #[test]
    fn a_user_load_without_current_draws_almost_nothing() {
        let sheet = role_series(&[("voltage", "24")], &[], &[]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert!(amps(&r, "LD1") < 1e-3, "{:?}", r.components);
    }

    /// A current above the fuse's rating_a is reported as a fuse finding with the measured current and the rating.
    /// ヒューズの属性 rating_a を超える電流は、測った電流と定格を添えたヒューズの指摘になる。
    #[test]
    fn a_current_above_the_fuse_rating_is_a_finding() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "5")], &[("current_a", "8")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.fuse_rating").expect("fuse finding");
        assert_eq!(f.reference, "F1");
        assert!((f.value - 8.0).abs() < 0.01 && (f.limit - 5.0).abs() < 1e-9, "{f:?}");
    }

    /// A fuse without rating_a takes its rating from the value text (for example "5A").
    /// rating_a の無いヒューズは、値の文字 (例 "5A") を定格として使う。
    #[test]
    fn a_fuse_without_rating_uses_its_value_text() {
        let mut sheet = role_series(&[("voltage", "24")], &[], &[("current_a", "8")]);
        for e in sheet.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == "F1" {
                    s.value = "5A".into();
                }
            }
        }
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert!(r.findings.iter().any(|f| f.code == "sim.fuse_rating" && (f.limit - 5.0).abs() < 1e-9), "{:?}", r.findings);
    }

    /// An override replaces a part's attribute for one run only (here a stalled load drawing 9 A), the result names the override, and the fuse finding follows the new current.
    /// 置き換えは部品の属性をその1回だけ差し替える (ここでは拘束で 9A 流れる負荷)。結果に置き換えが書かれ、ヒューズの指摘は新しい電流で出る。
    #[test]
    fn an_override_changes_a_load_for_one_run() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "5")], &[("current_a", "2")]);
        let mut opts = SimOptions::default();
        opts.overrides.insert("LD1".into(), [("current_a".to_string(), "9".to_string())].into_iter().collect());
        let Some(r) = run(&sheet, &opts) else { return };
        assert!((amps(&r, "LD1") - 9.0).abs() < 0.01, "{:?}", r.components);
        assert!(r.warnings.iter().any(|w| w.contains("LD1") && w.contains("current_a=9")), "{:?}", r.warnings);
        assert!(r.findings.iter().any(|f| f.code == "sim.fuse_rating"));
        // 図面そのものは変わらない
        let Some(again) = run(&sheet, &SimOptions::default()) else { return };
        assert!((amps(&again, "LD1") - 2.0).abs() < 0.01);
    }

    /// An override for a reference that is not on the sheet is reported as a warning instead of being silently ignored.
    /// 図面に無い参照記号への置き換えは、黙って無視せず注意として知らせる。
    #[test]
    fn an_override_for_an_unknown_reference_is_a_warning() {
        let sheet = role_series(&[("voltage", "24")], &[], &[("current_a", "2")]);
        let mut opts = SimOptions::default();
        opts.overrides.insert("M99".into(), [("current_a".to_string(), "1".to_string())].into_iter().collect());
        let Some(r) = run(&sheet, &opts) else { return };
        assert!(r.warnings.iter().any(|w| w.contains("M99") && w.contains("ありません")), "{:?}", r.warnings);
    }

    /// Shorting the load's supply net to ground makes the source's internal resistance limit the current, so the fuse sees the fault current; an unknown net name is a warning.
    /// 負荷の電源側のネットを接地へ短絡させると、電流は電源の内部抵抗で決まり、ヒューズは事故電流を見る。図面に無いネット名は注意になる。
    #[test]
    fn a_short_to_ground_shows_the_fault_current() {
        let sheet = role_series(&[("voltage", "24"), ("r_int_ohm", "0.1")], &[("rating_a", "30")], &[("current_a", "2")]);
        let nets = crate::netlist::extract_netlist(&sheet, &role_defs());
        // F1 の出口と LD1 の + をつなぐネット
        let net = nets
            .iter()
            .find(|n| n.pins.iter().any(|p| p.reference == "LD1" && p.pin == "+"))
            .unwrap()
            .name
            .clone();
        let opts = SimOptions { shorts: vec![net.clone(), "NOPE".into()], ..Default::default() };
        let Some(r) = run(&sheet, &opts) else { return };
        // 24V / (0.1Ω + 配線・橋の数mΩ) ≈ 200A 強
        let f1 = amps(&r, "F1");
        assert!(f1 > 200.0 && f1 < 240.0, "{f1}");
        assert!(r.findings.iter().any(|f| f.code == "sim.fuse_rating" && f.reference == "F1"));
        assert!(r.warnings.iter().any(|w| w.contains(&net)), "{:?}", r.warnings);
        assert!(r.warnings.iter().any(|w| w.contains("NOPE") && w.contains("ありません")), "{:?}", r.warnings);
    }

    /// A source carrying more than its i_max_a is reported as a source overload.
    /// 電源の属性 i_max_a を超える電流は、電源の過負荷として指摘される。
    #[test]
    fn a_source_above_its_maximum_current_is_a_finding() {
        let sheet = role_series(&[("voltage", "24"), ("i_max_a", "3")], &[], &[("current_a", "4")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.source_overload").expect("source finding");
        assert_eq!(f.reference, "BT1");
        assert!((f.value - 4.0).abs() < 0.01, "{f:?}");
    }

    /// A load whose terminal voltage falls below its v_min because of long thin wires is reported with the voltage it actually gets.
    /// 長く細い電線のせいで端子電圧が属性 v_min を下回る負荷は、実際に受ける電圧を添えて指摘される。
    #[test]
    fn a_load_below_its_minimum_voltage_is_a_finding() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "12")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", "5"), ("v_min", "11")]);
        // 0.3sq × 20m の往復: 1.17Ω × 2 → 5A で約 11.7V 落ちる
        add_wire(&mut sheet, &[(0.0, 100.0), (50.0, 100.0)], 0.3, Some(20.0));
        add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], 0.3, Some(20.0));
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.load_voltage").expect("voltage finding");
        assert!(f.value < 11.0 && (f.limit - 11.0).abs() < 1e-9, "{f:?}");
    }

    /// A converter makes a second supply voltage: its output holds v_out for the load, and its input draws output power divided by efficiency and input voltage.
    /// 変換器は2つ目の電源電圧を作る: 出力は負荷に対して v_out を保ち、入力は「出力電力 ÷ (効率 × 入力電圧)」の電流を引く。
    #[test]
    fn a_converter_feeds_a_second_voltage_and_loads_its_input() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_conv", "U1", 20.0, 100.0, &[("v_out", "12"), ("eta", "0.8"), ("i_out_a", "3")]);
        place(&mut sheet, "t_load", "LD1", 60.0, 100.0, &[("current_a", "4")]);
        add_wire(&mut sheet, &[(0.0, 100.0), (20.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(0.0, 110.0), (20.0, 110.0)], 0.75, None);
        add_wire(&mut sheet, &[(40.0, 100.0), (60.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(40.0, 110.0), (60.0, 110.0)], 0.75, None);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        // 12V × 4A / (0.8 × 24V) = 2.5A
        assert!((amps(&r, "BT1") - 2.5).abs() < 0.02, "{:?}", r.components);
        let ld = r.components.iter().find(|c| c.reference == "LD1").unwrap();
        assert!((ld.watts.unwrap() - 48.0).abs() < 0.5, "{ld:?}");
        // 出力 4A は定格 3A を超える
        let f = r.findings.iter().find(|f| f.code == "sim.converter_overload").expect("converter finding");
        assert!((f.value - 4.0).abs() < 0.01 && (f.limit - 3.0).abs() < 1e-9, "{f:?}");
    }

    /// A connector symbol with no role still passes current through its same-numbered pins, and a pin current above pin_rating_a is reported with the pin number.
    /// 役割「なし」のコネクタでも同じ番号のピンは電流を通し、属性 pin_rating_a を超えるピン電流はピン番号付きで指摘される。
    #[test]
    fn a_connector_pin_above_its_rating_is_a_finding() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_cn", "CN1", 20.0, 100.0, &[("pin_rating_a", "3")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", "5")]);
        add_wire(&mut sheet, &[(0.0, 100.0), (20.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(30.0, 100.0), (50.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], 0.75, None);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert!((amps(&r, "LD1") - 5.0).abs() < 0.01, "{:?}", r.components);
        let f = r.findings.iter().find(|f| f.code == "sim.pin_rating").expect("pin finding");
        assert!(f.reference == "CN1" && f.message.contains("ピン1"), "{f:?}");
    }

    /// A wire carrying more than the ampacity of its size is an error; a wire outside the ampacity table is not judged and is noted as information.
    /// 太さの許容電流を超えて流れる電線はエラーになる。許容電流の表の範囲外の電線は判定せず、情報で知らせる。
    #[test]
    fn wire_currents_are_checked_against_their_size() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", "40")]);
        let thin = add_wire(&mut sheet, &[(0.0, 100.0), (50.0, 100.0)], 2.0, None);
        let thick = add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], 400.0, None);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let e = r.findings.iter().find(|f| f.code == "sim.wire_ampacity").expect("ampacity finding");
        assert_eq!(e.entity_ids, vec![thin]);
        assert_eq!(e.severity, Severity::Error);
        let i = r.findings.iter().find(|f| f.code == "sim.wire_unchecked").expect("unchecked note");
        assert_eq!(i.entity_ids, vec![thick]);
        assert_eq!(i.severity, Severity::Info);
        // 重い順に並ぶ
        assert_eq!(r.findings[0].severity, Severity::Error);
    }

    /// Simulation options can be sent with any field left out; an empty object means "the drawing as it is".
    /// シミュレーションの条件はどの項目も省略して送れる。空のオブジェクトは「図面のまま」を意味する。
    #[test]
    fn simulation_options_default_to_the_drawing_as_it_is() {
        let o: SimOptions = serde_json::from_str("{}").unwrap();
        assert!(o.open_switches.is_empty() && o.overrides.is_empty() && o.shorts.is_empty());
        let o: SimOptions = serde_json::from_str(r#"{"overrides":{"M1":{"current_a":"40"}},"shorts":["P24"]}"#).unwrap();
        assert_eq!(o.overrides["M1"]["current_a"], "40");
        assert_eq!(o.shorts, vec!["P24".to_string()]);
    }

    /// 変換器 U1 (24V → 12V) と、出力側の負荷 LD1。出力の帰路は入力側とつながっていない (絶縁型)。
    fn converter_sheet(conv_attrs: &[(&str, &str)]) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_conv", "U1", 20.0, 100.0, conv_attrs);
        place(&mut sheet, "t_load", "LD1", 60.0, 100.0, &[("current_a", "4")]);
        add_wire(&mut sheet, &[(0.0, 100.0), (20.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(0.0, 110.0), (20.0, 110.0)], 0.75, None);
        add_wire(&mut sheet, &[(40.0, 100.0), (60.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(40.0, 110.0), (60.0, 110.0)], 0.75, None);
        sheet
    }

    /// An isolated converter output (its return not tied to the input side) is referenced to ground at its minus, so its nets read 0 V and 12 V instead of floating values, and the result says so.
    /// 絶縁された変換器の出力 (帰路が入力側とつながっていない) は負極を接地の基準にするので、ネットは浮いた値でなく 0V と 12V になり、結果にもそう書かれる。
    #[test]
    fn an_isolated_converter_output_is_referenced_to_ground() {
        let sheet = converter_sheet(&[("v_out", "12")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let mut volts: Vec<f64> = r.nets.iter().filter_map(|n| n.volts_max).collect();
        volts.sort_by(f64::total_cmp);
        assert!(volts.iter().all(|v| *v > -0.01), "{volts:?}");
        assert!(volts.iter().any(|v| (v - 12.0).abs() < 0.05), "{volts:?}");
        assert!(r.warnings.iter().any(|w| w.contains("U1") && w.contains("接地")), "{:?}", r.warnings);
        // 出力の短絡は事故電流になる (帰路が接地の基準を通って閉じる)
        let nets = crate::netlist::extract_netlist(&sheet, &role_defs());
        let out = nets.iter().find(|n| n.pins.iter().any(|p| p.reference == "LD1" && p.pin == "+")).unwrap().name.clone();
        let Some(r) = run(&sheet, &SimOptions { shorts: vec![out], ..Default::default() }) else { return };
        assert!(amps(&r, "U1") > 1000.0, "{:?}", r.components);
    }

    /// A converter without eta uses 90 % efficiency, and the assumptions say so.
    /// eta の無い変換器は効率 90% で計算し、計算の前提でそのことを示します。
    #[test]
    fn a_converter_without_an_efficiency_uses_ninety_percent() {
        // 12V × 4A / (0.9 × 24V) = 2.22A
        let Some(r) = run(&converter_sheet(&[("v_out", "12")]), &SimOptions::default()) else { return };
        assert!((amps(&r, "BT1") - 2.222).abs() < 0.02, "{:?}", r.components);
        assert!(r.assumptions.iter().any(|a| a.contains("効率が未入力の変換器は 90%")), "{:?}", r.assumptions);
    }

    /// A converter with an efficiency outside 0 to 1, or without an output voltage, is not simulated.
    /// 効率が 0〜1 の範囲にない変換器と、出力電圧が未入力の変換器は、シミュレーションしません。
    #[test]
    fn a_converter_with_unusable_values_stops_the_simulation() {
        let Some(exe) = crate::ngspice::find_ngspice() else { return };
        for (attrs, text) in [(vec![("v_out", "12"), ("eta", "85")], "「効率」の値「85」"), (vec![], "出力電圧が未入力")] {
            let err = simulate_op_opts_with(&exe, &converter_sheet(&attrs), &role_defs(), &SimOptions::default()).unwrap_err();
            assert!(err.to_string().contains(text), "{err}");
        }
    }

    /// A fuse that carries current but has no rating is listed as not judged.
    /// 電流が流れるヒューズの定格が未入力のときは、判定していないことを知らせます。
    #[test]
    fn a_fuse_without_a_rating_is_listed_as_not_judged() {
        let sheet = role_series(&[("voltage", "24")], &[], &[("current_a", "2")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.not_judged").expect("not judged finding");
        assert_eq!((f.severity, f.reference.as_str()), (Severity::Info, "F1"));
        assert_eq!(f.message, "F1: 定格電流が未入力のため、ヒューズの定格は判定していません。「電気特性」の「定格電流」を入力してください");
    }

    /// Opening a part with the fuse role (a blown fuse or an open breaker) cuts the load current.
    /// ヒューズの役割の部品を開路にすると (切れたヒューズ・切ったブレーカー)、負荷の電流は止まる。
    #[test]
    fn opening_a_fuse_role_part_cuts_the_current() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "10")], &[("current_a", "2")]);
        let Some(r) = run(&sheet, &SimOptions { open_switches: vec!["F1".into()], ..Default::default() }) else { return };
        assert!(amps(&r, "BT1") < 1e-3, "{:?}", r.components);
        assert!(amps(&r, "LD1") < 1e-3, "{:?}", r.components);
        // 経路が切れても電圧は暴れない (負荷は端子電圧が無くなると電流も止まる)
        assert!(r.nets.iter().all(|n| n.volts_min.unwrap() > -1.0 && n.volts_max.unwrap() < 25.0), "{:?}", r.nets);
    }

    /// An override reaches every part that shares the reference (for example a relay coil and its contact drawn apart).
    /// 置き換えは、同じ参照記号を持つ全ての部品に効く (例: 離して描いたリレーのコイルと接点)。
    #[test]
    fn an_override_reaches_every_part_with_the_reference() {
        let mut sheet = role_series(&[("voltage", "24")], &[], &[("current_a", "1")]);
        place(&mut sheet, "t_load", "LD1", 80.0, 100.0, &[("current_a", "1")]);
        add_wire(&mut sheet, &[(50.0, 100.0), (80.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(80.0, 110.0), (50.0, 110.0)], 0.75, None);
        let mut opts = SimOptions::default();
        opts.overrides.insert("LD1".into(), [("current_a".to_string(), "3".to_string())].into_iter().collect());
        let Some(r) = run(&sheet, &opts) else { return };
        assert!((amps(&r, "BT1") - 6.0).abs() < 0.02, "{:?}", r.components);
    }

    /// The built-in battery's voltage can be overridden too (attribute voltage), for example to run at a low state of charge.
    /// 同梱の battery の電圧も置き換えられる (属性 voltage)。例: 残量が少ないときの電圧で計算する。
    #[test]
    fn the_built_in_battery_voltage_can_be_overridden() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let sheet = series_circuit("2");
        let mut opts = SimOptions::default();
        opts.overrides.insert("BT1".into(), [("voltage".to_string(), "20".to_string())].into_iter().collect());
        let r = simulate_op_opts_with(&exe, &sheet, &sheet_symbol_defs(&sheet), &opts).unwrap();
        assert!((r.voltage - 20.0).abs() < 1e-9);
        let vmax = r.nets.iter().filter_map(|n| n.volts_max).fold(0.0, f64::max);
        assert!((vmax - 20.0).abs() < 0.05, "{vmax}");
    }

    /// A part whose role names a pin the placed symbol does not have is left out with a warning instead of vanishing silently.
    /// 役割が指すピンを持たない部品は、黙って消さず、注意を出して計算から除く。
    #[test]
    fn a_role_pin_that_is_missing_is_a_warning() {
        let mut defs = role_defs();
        defs.push(role_def("t_bad", SimRole::Load, &[("1", 0.0, 0.0), ("2", 0.0, 10.0)], &["1", "9"]));
        let mut sheet = role_series(&[("voltage", "24")], &[], &[("current_a", "2")]);
        place(&mut sheet, "t_bad", "LD9", 90.0, 100.0, &[("current_a", "5")]);
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let r = simulate_op_opts_with(&exe, &sheet, &defs, &SimOptions::default()).unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("LD9") && w.contains("ピン9")), "{:?}", r.warnings);
        assert!((amps(&r, "BT1") - 2.0).abs() < 0.02);
    }

    /// A converter with i_limit_a holds its output current at the limit when its output is shorted, instead of an ideal source driving an endless current; below the limit it behaves as before.
    /// i_limit_a を持つ変換器は、出力を短絡すると出力電流が上限で止まる (理想電源のように際限なく流さない)。上限より下ではこれまでどおり動く。
    #[test]
    fn a_current_limited_converter_stops_at_its_limit() {
        let sheet = converter_sheet(&[("v_out", "12"), ("eta", "0.8"), ("i_limit_a", "6")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert!((amps(&r, "LD1") - 4.0).abs() < 0.02, "{:?}", r.components);
        assert!((amps(&r, "BT1") - 2.5).abs() < 0.05, "{:?}", r.components);
        let nets = crate::netlist::extract_netlist(&sheet, &role_defs());
        let out = nets.iter().find(|n| n.pins.iter().any(|p| p.reference == "LD1" && p.pin == "+")).unwrap().name.clone();
        let Some(r) = run(&sheet, &SimOptions { shorts: vec![out], ..Default::default() }) else { return };
        // 上限 6A をわずかに超えた所で止まる (超えた分だけ出力電圧を急に下げる特性)
        let u1 = amps(&r, "U1");
        assert!((6.0..6.3).contains(&u1), "{:?}", r.components);
    }

    /// A converter with v_in_min stops (no output, no input current) when its input voltage is below that value, like a real converter's undervoltage lockout.
    /// v_in_min を持つ変換器は、入力電圧がその値より低いと止まる (出力も入力電流も無い)。実際の変換器の低電圧停止と同じ。
    #[test]
    fn a_converter_below_its_minimum_input_voltage_stops() {
        let mut sheet = converter_sheet(&[("v_out", "12"), ("v_in_min", "18")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert!((amps(&r, "LD1") - 4.0).abs() < 0.05, "24V では動く: {:?}", r.components);
        for e in sheet.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == "BT1" {
                    s.attrs.insert("voltage".into(), "15".into());
                }
            }
        }
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert!(amps(&r, "BT1") < 0.01 && amps(&r, "LD1") < 0.01, "{:?}", r.components);
    }

    fn load_of<'a>(r: &'a SimOpResult, id: EntityId) -> &'a EntityLoad {
        r.loads.iter().find(|l| l.entity_id == id).expect("load entry")
    }

    fn id_of(sheet: &Sheet, reference: &str) -> EntityId {
        sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == reference => Some(s.id),
                _ => None,
            })
            .unwrap()
    }

    /// Each wire reports its current, the voltage at both ends and, from its size, the ampacity limit and the load ratio.
    /// 電線ごとに、電流・両端の電圧・太さから決まる許容電流と負荷率が出る。
    #[test]
    fn a_wire_load_has_current_end_voltages_and_ampacity() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", "6")]);
        let w = add_wire(&mut sheet, &[(0.0, 100.0), (50.0, 100.0)], 0.75, Some(10.0));
        add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], 0.75, None);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let l = load_of(&r, w);
        assert_eq!(l.kind, LoadKind::Wire);
        assert!((l.amps.unwrap() - 6.0).abs() < 0.01, "{l:?}");
        assert_eq!(l.volts.len(), 2);
        // 0.0175 × 10m / 0.75sq = 0.233Ω → 6A で 1.4V 落ちる
        assert!((l.volts[0].unwrap() - l.volts[1].unwrap() - 1.4).abs() < 0.05, "{l:?}");
        assert_eq!(l.limit, Some(12.0));
        assert_eq!(l.limit_kind, Some(LimitKind::WireAmpacity));
        assert!((l.ratio.unwrap() - 0.5).abs() < 0.01);
    }

    /// A wire without a size, or outside the ampacity table, still reports its current but has no limit and no ratio.
    /// 太さの無い電線と、許容電流の表の範囲外の電線も電流は出るが、限度と負荷率は無い。
    #[test]
    fn a_wire_without_a_known_ampacity_has_no_limit() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", "6")]);
        let bare = add_wire(&mut sheet, &[(0.0, 100.0), (50.0, 100.0)], 0.0, None);
        let thick = add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], 400.0, None);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        for id in [bare, thick] {
            let l = load_of(&r, id);
            assert!((l.amps.unwrap() - 6.0).abs() < 0.01 && l.limit.is_none() && l.ratio.is_none(), "{l:?}");
        }
    }

    /// A fuse reports its rating as the limit, and the voltage at each of its pins in pin order.
    /// ヒューズは定格を限度として出し、ピンごとの電圧をピンの順に出す。
    #[test]
    fn a_fuse_load_uses_its_rating() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "5")], &[("current_a", "8")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let l = load_of(&r, id_of(&sheet, "F1"));
        assert_eq!(l.kind, LoadKind::Component);
        assert_eq!((l.limit, l.limit_kind), (Some(5.0), Some(LimitKind::FuseRating)));
        assert!((l.ratio.unwrap() - 1.6).abs() < 0.01);
        assert_eq!(l.volts.len(), 2);
    }

    /// A connector without a role still gets a load entry, limited by its pin rating, because current flows through its same-numbered pins.
    /// 役割の無いコネクタも、同じ番号のピンを電流が通るので負荷の行が出て、ピン定格が限度になる。
    #[test]
    fn a_connector_load_uses_its_pin_rating() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_cn", "CN1", 20.0, 100.0, &[("pin_rating_a", "10")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", "4")]);
        add_wire(&mut sheet, &[(0.0, 100.0), (20.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(30.0, 100.0), (50.0, 100.0)], 0.75, None);
        add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], 0.75, None);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let l = load_of(&r, id_of(&sheet, "CN1"));
        assert_eq!((l.limit, l.limit_kind), (Some(10.0), Some(LimitKind::PinRating)));
        assert!((l.ratio.unwrap() - 0.4).abs() < 0.01);
    }

    /// A source reports its maximum current as the limit and a converter its rated output current.
    /// 電源は許容電流を、変換器は定格の出力電流を限度として出す。
    #[test]
    fn source_and_converter_loads_use_their_ratings() {
        let mut sheet = converter_sheet(&[("v_out", "12"), ("eta", "0.8"), ("i_out_a", "5")]);
        for e in sheet.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == "BT1" {
                    s.attrs.insert("i_max_a".into(), "2".into());
                }
            }
        }
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let bt = load_of(&r, id_of(&sheet, "BT1"));
        assert_eq!((bt.limit, bt.limit_kind), (Some(2.0), Some(LimitKind::SourceMax)));
        assert!((bt.ratio.unwrap() - 1.25).abs() < 0.02, "{bt:?}");
        let u1 = load_of(&r, id_of(&sheet, "U1"));
        assert_eq!((u1.limit, u1.limit_kind), (Some(5.0), Some(LimitKind::ConverterOut)));
        assert!((u1.ratio.unwrap() - 0.8).abs() < 0.01, "{u1:?}");
    }

    /// A part with several limits (a fuse that also has a pin rating) reports the one it is closest to exceeding.
    /// 限度を複数持つ部品 (ピン定格もあるヒューズ) は、一番超えそうな限度を出す。
    #[test]
    fn the_highest_ratio_limit_wins() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "10"), ("pin_rating_a", "5")], &[("current_a", "4")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let l = load_of(&r, id_of(&sheet, "F1"));
        assert_eq!((l.limit, l.limit_kind), (Some(5.0), Some(LimitKind::PinRating)));
    }

    /// Exactly the parts whose ratio exceeds 1 have a fuse, pin, source or converter finding.
    /// 負荷率が 1 を超えた部品と、ヒューズ・ピン・電源・変換器の指摘が出る部品は一致する。
    #[test]
    fn loads_over_one_match_the_findings() {
        let sheet = role_series(&[("voltage", "24"), ("i_max_a", "3")], &[("rating_a", "5")], &[("current_a", "8")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let mut over: Vec<EntityId> =
            r.loads.iter().filter(|l| l.kind == LoadKind::Component && l.ratio.unwrap_or(0.0) > 1.0).map(|l| l.entity_id).collect();
        let mut found: Vec<EntityId> = r
            .findings
            .iter()
            .filter(|f| !f.code.starts_with("sim.wire") && f.code != "sim.load_voltage")
            .flat_map(|f| f.entity_ids.clone())
            .collect();
        over.sort();
        over.dedup();
        found.sort();
        found.dedup();
        assert_eq!(over, found);
    }

    use crate::model::{FaultTarget, SimCase, SimFault};

    fn first_wire_into(sheet: &Sheet, reference: &str, pin: &str) -> EntityId {
        let nets = crate::netlist::extract_netlist(sheet, &role_defs());
        let net = nets.iter().find(|n| n.pins.iter().any(|p| p.reference == reference && p.pin == pin)).unwrap();
        net.wire_ids[0]
    }

    /// A short chosen on a wire joins that wire to ground, so the fuse in front of it carries the fault current.
    /// 電線で指定した短絡はその電線を接地へつなぎ、手前のヒューズに事故電流が流れる。
    #[test]
    fn a_short_on_a_wire_gives_the_fault_current() {
        let sheet = role_series(&[("voltage", "24"), ("r_int_ohm", "0.1")], &[("rating_a", "30")], &[("current_a", "2")]);
        let w = first_wire_into(&sheet, "LD1", "+");
        let opts = SimOptions { faults: vec![SimFault::Short { target: FaultTarget::Wire { wire_id: w } }], ..Default::default() };
        let Some(r) = run(&sheet, &opts) else { return };
        assert!(amps(&r, "F1") > 200.0, "{:?}", r.components);
    }

    /// A short chosen on a part's pin joins that pin to ground the same way.
    /// 部品のピンで指定した短絡も、同じようにそのピンを接地へつなぐ。
    #[test]
    fn a_short_on_a_pin_gives_the_fault_current() {
        let sheet = role_series(&[("voltage", "24"), ("r_int_ohm", "0.1")], &[("rating_a", "30")], &[("current_a", "2")]);
        let target = FaultTarget::Pin { entity_id: id_of(&sheet, "F1"), pin: "2".into() };
        let opts = SimOptions { faults: vec![SimFault::Short { target }], ..Default::default() };
        let Some(r) = run(&sheet, &opts) else { return };
        assert!(amps(&r, "F1") > 200.0, "{:?}", r.components);
    }

    /// A break chosen on a wire removes it from the circuit, so the load behind it gets no current.
    /// 電線で指定した断線はその電線を回路から外し、その先の負荷には電流が流れない。
    #[test]
    fn an_open_wire_stops_the_current() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "30")], &[("current_a", "2")]);
        let w = first_wire_into(&sheet, "LD1", "+");
        let opts = SimOptions { faults: vec![SimFault::Open { wire_id: w }], ..Default::default() };
        let Some(r) = run(&sheet, &opts) else { return };
        assert!(amps(&r, "BT1") < 1e-3, "{:?}", r.components);
    }

    /// A fault whose wire, part or pin no longer exists is skipped with a warning and the run still succeeds.
    /// 電線・部品・ピンが無くなった故障は、注意を出して飛ばし、計算はそのまま成功する。
    #[test]
    fn faults_on_missing_targets_are_skipped_with_warnings() {
        let sheet = role_series(&[("voltage", "24")], &[], &[("current_a", "2")]);
        let gone = Uuid::new_v4();
        let opts = SimOptions {
            faults: vec![
                SimFault::Short { target: FaultTarget::Wire { wire_id: gone } },
                SimFault::Short { target: FaultTarget::Pin { entity_id: id_of(&sheet, "F1"), pin: "9".into() } },
                SimFault::Open { wire_id: gone },
            ],
            ..Default::default()
        };
        let Some(r) = run(&sheet, &opts) else { return };
        assert!((amps(&r, "LD1") - 2.0).abs() < 0.01);
        assert_eq!(r.warnings.iter().filter(|w| w.contains("見つかりません")).count(), 3, "{:?}", r.warnings);
    }

    /// Applying a study case adds its switches, overrides and faults; values given explicitly in the same request win over the case.
    /// 計算ケースを当てると、その開路・置き換え・故障が足される。同じ依頼で直接指定した値はケースより優先する。
    #[test]
    fn a_study_case_is_applied_on_top_of_explicit_options() {
        let case = SimCase {
            id: Uuid::new_v4(),
            name: "c".into(),
            open_switches: vec!["SW1".into()],
            overrides: [("M1".to_string(), [("current_a".to_string(), "40".to_string()), ("v_min".to_string(), "20".to_string())].into_iter().collect())].into_iter().collect(),
            faults: vec![SimFault::Open { wire_id: Uuid::nil() }],
            operated: vec![],
        };
        let explicit = SimOptions {
            overrides: [("M1".to_string(), [("current_a".to_string(), "31".to_string())].into_iter().collect())].into_iter().collect(),
            ..Default::default()
        };
        let o = explicit.with_case(&case);
        assert_eq!(o.open_switches, vec!["SW1".to_string()]);
        assert_eq!(o.overrides["M1"]["current_a"], "31");
        assert_eq!(o.overrides["M1"]["v_min"], "20");
        assert_eq!(o.faults.len(), 1);
    }

    /// A study case's operated devices are added to the ones given in the request, without duplicates.
    /// 計算ケースの操作する機器は、依頼で指定した機器に重複なく足されます。
    #[test]
    fn a_study_case_adds_its_operated_devices() {
        let case = SimCase {
            id: Uuid::new_v4(),
            name: "c".into(),
            open_switches: vec![],
            overrides: Default::default(),
            faults: vec![],
            operated: vec!["K1".into(), "K2".into()],
        };
        let explicit = SimOptions { operated: vec!["K2".into()], ..Default::default() };
        assert_eq!(explicit.with_case(&case).operated, vec!["K2".to_string(), "K1".to_string()]);
    }

    /// A simulation request naming a study case uses that case's conditions, and an unknown case id is an error.
    /// 計算ケースを指定した依頼はそのケースの条件で計算し、無いケースの id はエラーになる。
    #[test]
    fn options_for_case_applies_the_named_case() {
        let mut p = crate::model::Project::new("t");
        let case = SimCase { id: Uuid::new_v4(), name: "c".into(), open_switches: vec!["SW1".into()], overrides: Default::default(), faults: vec![], operated: vec![] };
        p.sim_cases.push(case.clone());
        let o = options_for_case(&p, None, Some(case.id), SimOptions::default()).unwrap();
        assert_eq!(o.open_switches, vec!["SW1".to_string()]);
        assert!(options_for_case(&p, None, None, SimOptions::default()).unwrap().open_switches.is_empty());
        assert!(options_for_case(&p, None, Some(Uuid::new_v4()), SimOptions::default()).unwrap_err().contains("ありません"));
    }

    /// The error for a study case that does not exist is available in English.
    /// 無い計算ケースを指定したときのエラーは、英語でも受け取れます。
    #[test]
    fn an_unknown_study_case_is_reported_in_english() {
        let id = Uuid::from_u128(1);
        let error = Text::from(options_for_case(&crate::model::Project::new("t"), None, Some(id), SimOptions::default()).unwrap_err());
        assert_eq!(error.get(crate::lang::Lang::En), format!("There is no study case {id}"));
    }

    /// A study case's faults that sit on another sheet of the project are left out when simulating this sheet (no "not found" warning); faults whose target is on no sheet are kept so the simulation can warn about them.
    /// 計算ケースの故障のうち、プロジェクトの別のシートにあるものは、このシートの計算では外す (「見つかりません」と言わない)。どのシートにも無い対象の故障は残し、計算で注意を出す。
    #[test]
    fn faults_on_other_sheets_are_left_out() {
        let mut p = crate::model::Project::new("t");
        let s1 = p.sheets[0].id;
        let mut sheet2 = Sheet::new("2", PaperSize::A3, Orientation::Landscape);
        let w2 = add_wire(&mut sheet2, &[(0.0, 0.0), (10.0, 0.0)], 0.75, None);
        let s2 = sheet2.id;
        p.sheets.push(sheet2);
        let gone = Uuid::new_v4();
        let case = SimCase {
            id: Uuid::new_v4(),
            name: "c".into(),
            open_switches: vec![],
            overrides: Default::default(),
            faults: vec![SimFault::Short { target: FaultTarget::Wire { wire_id: w2 } }, SimFault::Open { wire_id: gone }],
            operated: vec![],
        };
        p.sim_cases.push(case.clone());
        let on1 = options_for_case(&p, Some(s1), Some(case.id), SimOptions::default()).unwrap();
        assert_eq!(on1.faults, vec![SimFault::Open { wire_id: gone }]);
        let on2 = options_for_case(&p, Some(s2), Some(case.id), SimOptions::default()).unwrap();
        assert_eq!(on2.faults.len(), 2);
    }

    /// Devices of a study case that are on another sheet are left out for this sheet; a device on no sheet is kept so a warning can be given.
    /// 計算ケースで指定した機器のうち、別のシートにあるものは、このシートの計算では外します。どのシートにもない機器は残し、注意を出します。
    #[test]
    fn devices_on_other_sheets_are_left_out() {
        let mut p = crate::model::Project::new("t");
        let s1 = p.sheets[0].id;
        let mut sheet2 = Sheet::new("2", PaperSize::A3, Orientation::Landscape);
        let s2 = sheet2.id;
        let sw = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "switch_spst".into(),
            at: Point::new(50.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "SW2".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        sheet2.entities.insert(sw.id(), sw);
        p.sheets.push(sheet2);
        let refs = vec!["SW2".to_string(), "SW9".to_string()];
        let case = SimCase {
            id: Uuid::new_v4(),
            name: "c".into(),
            open_switches: refs.clone(),
            overrides: refs.iter().map(|r| (r.clone(), Default::default())).collect(),
            faults: vec![],
            operated: refs.clone(),
        };
        p.sim_cases.push(case.clone());
        let on1 = options_for_case(&p, Some(s1), Some(case.id), SimOptions::default()).unwrap();
        assert_eq!((&on1.open_switches, &on1.operated), (&refs[1..].to_vec(), &refs[1..].to_vec()));
        assert_eq!(on1.overrides.keys().collect::<Vec<_>>(), ["SW9"]);
        let on2 = options_for_case(&p, Some(s2), Some(case.id), SimOptions::default()).unwrap();
        assert_eq!((&on2.open_switches, &on2.operated), (&refs, &refs));
    }

    /// A solver that returns only part of the circuit makes the simulation fail instead of showing 0 V.
    /// ngspiceが一部の値しか返さないときは、0Vを表示せずにシミュレーションがエラーになる。
    #[test]
    #[cfg(unix)]
    fn a_partial_solution_fails_the_simulation() {
        let ng = crate::ngspice::fake::exe("echo 'v(n1) = 2.400000e+01'\nexit 0");
        let sheet = series_circuit("2");
        let err = simulate_op_with(&ng.path, &sheet, &sheet_symbol_defs(&sheet), &[]).unwrap_err();
        assert!(
            matches!(err, SimError::Ngspice(crate::ngspice::NgspiceError::Incomplete { .. })),
            "{err:?}"
        );
    }

    /// A successful simulation says that it was solved and lists the assumptions of the calculation.
    /// シミュレーションに成功した結果には、計算できたことと計算の前提が示される。
    #[test]
    fn a_solved_result_states_its_status_and_assumptions() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let sheet = series_circuit("2");
        let r = simulate_op_with(&exe, &sheet, &sheet_symbol_defs(&sheet), &[]).unwrap();
        assert_eq!(r.status, crate::verify::SolveStatus::Solved);
        assert!(!r.assumptions.is_empty());
        assert_eq!(r.assumptions, assumptions(ContactMode::AsDrawn));
    }

    /// 電源 → ヒューズ (定格 500A) → 負荷の直列回路で、電線の太さと負荷の電流を指定する。
    fn loop_of(sq: f64, current: &str) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", current)]);
        add_wire(&mut sheet, &[(0.0, 100.0), (50.0, 100.0)], sq, None);
        add_wire(&mut sheet, &[(50.0, 110.0), (0.0, 110.0)], sq, None);
        sheet
    }

    /// On a 200 V circuit a wire without a length that is split by a junction close to its end carries the load current in every segment.
    /// 200V の回路で、長さが未入力の電線を端の近くの接続点で分けても、どの区間の電流も負荷の電流と同じになります。
    #[test]
    fn a_short_wire_segment_on_a_high_voltage_has_the_load_current() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "200")]);
        place(&mut sheet, "t_load", "LD1", 250.0, 100.0, &[("current_a", "1")]);
        add_wire(&mut sheet, &[(0.0, 100.0), (250.0, 100.0)], 0.3, None);
        add_wire(&mut sheet, &[(250.0, 110.0), (0.0, 110.0)], 0.3, None);
        let j = Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(2.5, 100.0) });
        sheet.entities.insert(j.id(), j);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let wires: Vec<&EntityLoad> = r.loads.iter().filter(|l| l.kind == LoadKind::Wire).collect();
        assert_eq!(wires.len(), 2);
        assert!(wires.iter().all(|l| (l.amps.unwrap() - 1.0).abs() < 0.01), "{wires:?}");
        // 区間ごとの電流も確かめる
        let deck = crate::spice::build_deck(&sheet, &role_defs()).unwrap();
        assert_eq!(deck.wire_elements.len(), 3);
        let volts = crate::ngspice::run_op(&crate::ngspice::find_ngspice().unwrap(), &deck.deck, &deck.nodes).unwrap();
        let at = |n: &str| volts.get(n).copied().unwrap_or(0.0);
        for el in &deck.wire_elements {
            let amps = (at(&el.node_a) - at(&el.node_b)).abs() / el.ohms;
            assert!((amps - 1.0).abs() < 0.01, "{el:?}: {amps}");
        }
    }

    /// A 14 sq wire carrying 60 A has no finding.
    /// 14sq の電線に 60A が流れても指摘はありません。
    #[test]
    fn a_14_sq_wire_at_60_a_has_no_finding() {
        let Some(r) = run(&loop_of(14.0, "60"), &SimOptions::default()) else { return };
        assert!(r.findings.is_empty(), "{:?}", r.findings);
    }

    /// A 14 sq wire carrying 90 A is an error that states the conditions of the allowable current.
    /// 14sq の電線に 90A が流れるとエラーになり、許容電流の条件も示されます。
    #[test]
    fn a_14_sq_wire_at_90_a_is_a_finding_with_the_conditions() {
        let Some(r) = run(&loop_of(14.0, "90"), &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.wire_ampacity").expect("ampacity finding");
        assert_eq!((f.severity, f.limit), (Severity::Error, 83.0));
        assert_eq!(
            f.message,
            "電線 14sq の許容電流 83A を、電流 90.00A が超えています (ビニル絶縁電線、周囲温度30℃、気中1条布設の値。絶縁体の種類、周囲温度、束ね配線による低減は考慮していません)"
        );
    }

    /// A 400 sq wire carrying current is noted as not judged and has no limit.
    /// 400sq の電線に電流が流れると、判定していないことを知らせ、限度は出しません。
    #[test]
    fn a_400_sq_wire_is_unchecked_and_has_no_limit() {
        let Some(r) = run(&loop_of(400.0, "12"), &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.wire_unchecked").expect("unchecked note");
        assert_eq!(f.severity, Severity::Info);
        assert_eq!(f.message, "電線 400sq (電流 12.00A): 許容電流の表 (0.3〜325sq) の範囲外のため、判定していません");
        assert!(r.loads.iter().filter(|l| l.kind == LoadKind::Wire).all(|l| l.limit.is_none()), "{:?}", r.loads);
        assert!(r.findings.iter().all(|f| f.code != "sim.wire_ampacity"));
    }

    /// A source whose voltage cannot be read is not simulated with a guessed voltage.
    /// 電圧を読み取れない電源は、電圧を推定して計算することはしません。
    #[test]
    fn an_unreadable_source_voltage_stops_the_simulation() {
        let sheet = role_series(&[("voltage", "abc")], &[("rating_a", "5")], &[("current_a", "2")]);
        let Some(exe) = crate::ngspice::find_ngspice() else { return };
        let err = simulate_op_opts_with(&exe, &sheet, &role_defs(), &SimOptions::default()).unwrap_err();
        let message = err.to_string();
        assert!(matches!(err, SimError::Deck(crate::spice::SpiceError::UnreadableValue { .. })), "{message}");
        assert!(message.contains("BT1: 「電気特性」の「電圧」の値「abc」"), "{message}");
    }

    /// When the only supply is AC, the message says that the AC supply is not calculated and does not blame an unreadable rating.
    /// 電源が交流だけのときの文は、交流を計算しないことを示し、値を読み取れないとは書きません。
    #[test]
    fn an_ac_only_circuit_is_refused_with_the_real_reason() {
        let sheet = role_series(&[("voltage", "AC200V")], &[("rating_a", "5")], &[("current_a", "2")]);
        let Some(exe) = crate::ngspice::find_ngspice() else { return };
        let message = simulate_op_opts_with(&exe, &sheet, &role_defs(), &SimOptions::default()).unwrap_err().to_string();
        assert!(message.starts_with("回路を計算できません。") && message.contains("BT1") && message.contains("交流"), "{message}");
        assert!(!message.contains("読み取れない") && !message.contains("SPICE"), "{message}");
    }

    /// A replaced rating that cannot be read is an error with the device name, and the rating is not judged.
    /// 置き換えた定格が読み取れないときは、機器名つきのエラーにし、その定格は判定しません。
    #[test]
    fn an_unreadable_replaced_rating_is_a_finding() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "5")], &[("current_a", "2")]);
        let attrs: BTreeMap<String, String> = [("rating_a".to_string(), "abc".to_string())].into_iter().collect();
        let opts = SimOptions { overrides: [("F1".to_string(), attrs)].into_iter().collect(), ..Default::default() };
        let Some(r) = run(&sheet, &opts) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.unreadable_value").expect("unreadable finding");
        assert_eq!((f.severity, f.value, f.limit), (Severity::Error, 0.0, 0.0));
        assert!(r.findings.iter().all(|f| f.code != "sim.fuse_rating"), "{:?}", r.findings);
        assert_eq!(f.reference, "F1");
        assert_eq!(f.entity_ids, vec![id_of(&sheet, "F1")]);
        assert!(f.message.starts_with("F1: 「電気特性」の「定格電流」の値「abc」"), "{f:?}");
    }

    /// battery - F1 - (指定の接点 SW1) - 2A のランプ の直列回路を、操作指定を付けて解く。
    fn run_contact(symbol_id: &str, operated: &[&str]) -> Option<SimOpResult> {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return None;
        };
        let mut sheet = series_circuit("2");
        for e in sheet.entities.values_mut() {
            if let Entity::Symbol(s) = e {
                if s.reference == "SW1" {
                    s.symbol_id = symbol_id.into();
                }
            }
        }
        let opts = SimOptions { operated: operated.iter().map(|r| r.to_string()).collect(), ..Default::default() };
        Some(simulate_op_opts_with(&exe, &sheet, &sheet_symbol_defs(&sheet), &opts).unwrap())
    }

    /// A lamp behind a make pushbutton draws no current until the pushbutton is operated.
    /// a接点の押しボタンの先のランプは、押しボタンを操作すると電流が流れます。
    #[test]
    fn a_make_pushbutton_passes_current_only_when_operated() {
        let Some(rest) = run_contact("pushbutton_no", &[]) else { return };
        assert!(amps(&rest, "L1") < 1e-3, "{:?}", rest.components);
        let Some(pushed) = run_contact("pushbutton_no", &["SW1"]) else { return };
        assert!((amps(&pushed, "L1") - 2.0).abs() < 0.01, "{:?}", pushed.components);
    }

    /// A lamp behind an emergency stop draws current until the emergency stop is operated.
    /// 非常停止の先のランプは、非常停止を操作すると電流が止まります。
    #[test]
    fn an_emergency_stop_cuts_the_current_when_operated() {
        let Some(rest) = run_contact("emergency_stop", &[]) else { return };
        assert!((amps(&rest, "L1") - 2.0).abs() < 0.01, "{:?}", rest.components);
        let Some(pushed) = run_contact("emergency_stop", &["SW1"]) else { return };
        assert!(amps(&pushed, "L1") < 1e-3, "{:?}", pushed.components);
    }

    /// The result names the devices that were operated.
    /// 結果には、操作指定した機器が示されます。
    #[test]
    fn the_result_names_the_operated_devices() {
        let Some(r) = run_contact("pushbutton_no", &["L1", "SW1"]) else { return };
        assert!(r.warnings.iter().any(|w| w == "操作指定: L1, SW1"), "{:?}", r.warnings);
    }

    /// The assumptions of a simulation say which state the switches and contacts are calculated in.
    /// シミュレーションの計算の前提には、スイッチと接点をどの状態で計算したかが示されます。
    #[test]
    fn the_assumptions_state_the_contact_positions() {
        let Some(r) = run_contact("pushbutton_no", &[]) else { return };
        let sentence = "スイッチと接点は図面の状態 (a接点は開、b接点は閉、c接点はb接点側) で計算し、";
        assert!(r.assumptions.iter().any(|a| a.starts_with(sentence)), "{:?}", r.assumptions);
    }

    fn open_contacts(r: &SimOpResult) -> Vec<&Text> {
        r.warnings.iter().filter(|w| w.contains("開いている接点")).collect()
    }

    /// The result names the make contact that is open in the drawing, so the user knows why no current flows.
    /// 図面の状態で開いているa接点の参照記号が結果に示され、電流が流れない理由が分かります。
    #[test]
    fn a_make_contact_open_at_rest_is_named() {
        let Some(r) = run_contact("pushbutton_no", &[]) else { return };
        assert_eq!(open_contacts(&r), ["図面の状態で開いている接点: SW1 (操作指定で閉じた状態を計算できます)"]);
    }

    /// A contact that is operated is no longer named as open.
    /// 操作指定した接点は、開いている接点として示されません。
    #[test]
    fn an_operated_contact_is_not_named_as_open() {
        let Some(r) = run_contact("pushbutton_no", &["SW1"]) else { return };
        assert!(open_contacts(&r).is_empty(), "{:?}", r.warnings);
    }

    /// A break contact is closed in the drawing and is not named as open.
    /// 図面の状態で閉じているb接点は、開いている接点として示されません。
    #[test]
    fn a_break_contact_is_not_named_as_open() {
        let Some(r) = run_contact("emergency_stop", &[]) else { return };
        assert!(open_contacts(&r).is_empty(), "{:?}", r.warnings);
    }

    /// A changeover contact is named because its make side is open in the drawing.
    /// c接点は、a接点側が図面の状態で開いているため、参照記号が示されます。
    #[test]
    fn a_changeover_at_rest_is_named() {
        let Some(r) = run_contact("relay_contact_co", &[]) else { return };
        assert_eq!(open_contacts(&r).len(), 1, "{:?}", r.warnings);
    }

    /// Up to twenty open contacts are named, and the rest are given as a number.
    /// 開いている接点は20個まで参照記号を示し、残りは個数で示します。
    #[test]
    fn many_open_contacts_are_shortened() {
        let references: Vec<String> = (10..33).map(|n| format!("K{n}")).collect();
        let text = open_contacts_warning(&references).unwrap();
        assert!(text.contains("K29 ほか3個 (") && !text.contains("K30"), "{text}");
        assert!(!open_contacts_warning(&references[..20]).unwrap().contains("ほか"));
    }

    /// When the only source names a pin that does not exist, the simulation error names the device and the pin.
    /// 1つしかない電源の設定に存在しないピンがあると、シミュレーションのエラーに機器名とピン番号が示されます。
    #[test]
    fn a_source_with_a_missing_pin_is_named_in_the_simulation_error() {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let defs = [role_def("u_bad", SimRole::Source, &[("1", 0.0, 0.0), ("2", 10.0, 0.0)], &["1", "9"])];
        let mut sheet = Sheet::new("s", crate::model::PaperSize::A3, crate::model::Orientation::Landscape);
        place(&mut sheet, "u_bad", "PS1", 20.0, 20.0, &[]);
        let err = simulate_op_opts_with(&exe, &sheet, &defs, &SimOptions::default()).unwrap_err().to_string();
        assert!(err.contains("PS1") && err.contains("ピン9"), "{err}");
    }

    fn device<'a>(r: &'a SimOpResult, reference: &str) -> &'a DeviceResult {
        r.devices.iter().find(|d| d.reference == reference).unwrap_or_else(|| panic!("{reference}: {:?}", r.devices))
    }

    /// Each source, fuse and load gets one result with its voltage, current and the rating it was compared with.
    /// 電源、ヒューズ、負荷は部品ごとに、電圧、電流、比べた定格を返します。
    #[test]
    fn each_rated_device_has_voltage_current_and_rating() {
        let sheet = role_series(&[("voltage", "24"), ("i_max_a", "5")], &[("rating_a", "10")], &[("current_a", "2"), ("v_min", "20")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let names: Vec<&str> = r.devices.iter().map(|d| d.reference.as_str()).collect();
        assert_eq!(names, ["BT1", "F1", "LD1"]);
        let source = device(&r, "BT1");
        assert_eq!((source.rating, source.rating_unit, source.unjudged), (Some(5.0), Some(RatingUnit::A), None));
        assert!((source.volts.unwrap() - 24.0).abs() < 0.1 && (source.amps.unwrap() - 2.0).abs() < 0.01, "{source:?}");
        let fuse = device(&r, "F1");
        assert_eq!((fuse.rating, fuse.unjudged), (Some(10.0), None));
        let load = device(&r, "LD1");
        assert_eq!((load.rating, load.rating_unit, load.unjudged), (Some(20.0), Some(RatingUnit::V), None));
        assert!((load.volts.unwrap() - 24.0).abs() < 0.1, "{load:?}");
    }

    /// A load whose current is unknown has no current value and is not judged.
    /// 電流が分からない負荷は、電流の値を返さず、未評価にします。
    #[test]
    fn a_load_without_current_has_no_current_value_and_is_not_judged() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "10")], &[("v_min", "20")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let load = device(&r, "LD1");
        assert_eq!((load.amps, load.unjudged), (None, Some(Unjudged::NoCurrent)));
    }

    /// A device with no rating to compare with is not judged.
    /// 比べる定格がない部品は、未評価にします。
    #[test]
    fn a_device_without_a_rating_is_not_judged() {
        let sheet = role_series(&[("voltage", "24")], &[], &[("current_a", "2")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        for reference in ["BT1", "F1", "LD1"] {
            let d = device(&r, reference);
            assert_eq!((d.rating, d.unjudged), (None, Some(Unjudged::NoRating)), "{d:?}");
        }
    }

    /// A rated device that is not wired has no values and is not judged.
    /// 配線していない部品は、値を返さず、未評価にします。
    #[test]
    fn an_unwired_device_has_no_values() {
        let mut sheet = role_series(&[("voltage", "24")], &[("rating_a", "10")], &[("current_a", "2")]);
        place(&mut sheet, "t_fuse", "F2", 200.0, 200.0, &[("rating_a", "1")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let d = device(&r, "F2");
        assert_eq!((d.volts, d.amps, d.unjudged), (None, None, Some(Unjudged::NotInCircuit)), "{d:?}");
    }

    /// A load wired backwards shows the same negative voltage as its low voltage finding.
    /// 逆向きにつないだ負荷の電圧は、電圧不足の指摘と同じ負の値になります。
    #[test]
    fn a_reversed_load_shows_the_voltage_of_its_finding() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        place(&mut sheet, "t_src", "BT1", 0.0, 100.0, &[("voltage", "24")]);
        place(&mut sheet, "t_load", "LD1", 50.0, 100.0, &[("current_a", "2"), ("v_min", "20")]);
        add_wire(&mut sheet, &[(0.0, 100.0), (0.0, 50.0), (90.0, 50.0), (90.0, 110.0), (50.0, 110.0)], 0.75, None);
        add_wire(&mut sheet, &[(0.0, 110.0), (0.0, 150.0), (30.0, 150.0), (30.0, 100.0), (50.0, 100.0)], 0.75, None);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.load_voltage").expect("finding");
        let d = device(&r, "LD1");
        assert!(f.value < -20.0 && (d.volts.unwrap() - f.value).abs() < 1e-9, "{d:?} {f:?}");
        assert_eq!((d.rating, d.rating_unit), (Some(20.0), Some(RatingUnit::V)));
    }

    /// A pin rating on a part without a current path through a pin or a contact is not compared, so the part is not judged.
    /// 電流の通るピンや接点がない部品のピン定格は比べる電流がないので、部品は未評価にします。
    #[test]
    fn a_pin_rating_without_a_pin_current_is_not_judged() {
        let sheet = role_series(&[("voltage", "24"), ("pin_rating_a", "1")], &[], &[("current_a", "2"), ("pin_rating_a", "1")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        for reference in ["BT1", "LD1"] {
            let d = device(&r, reference);
            assert_eq!((d.rating, d.unjudged), (None, Some(Unjudged::NoRating)), "{d:?}");
            let load = r.loads.iter().find(|l| l.entity_id == d.entity_id).unwrap();
            assert_eq!((load.limit, load.ratio), (None, None), "{load:?}");
        }
    }

    /// A fuse with a pin rating but no fuse rating is not judged, also when no current flows.
    /// ピン定格だけがあり、ヒューズ定格がないヒューズは、電流が流れていなくても未評価にします。
    #[test]
    fn a_fuse_with_only_a_pin_rating_is_not_judged() {
        let sheet = role_series(&[("voltage", "24")], &[("pin_rating_a", "5")], &[]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        assert_eq!(device(&r, "F1").unjudged, Some(Unjudged::NoRating), "{:?}", device(&r, "F1"));
    }

    /// A connector with one pin number wired on both sides is in the circuit, and its pin rating is compared.
    /// 1つのピン番号の両側に配線したコネクタは回路にあり、ピン定格と比べます。
    #[test]
    fn a_pass_through_connector_is_compared_with_its_pin_rating() {
        let mut sheet = role_series(&[("voltage", "24")], &[("rating_a", "10")], &[("current_a", "2")]);
        sheet.entities.retain(|_, e| !matches!(e, Entity::Symbol(s) if s.reference == "F1"));
        place(&mut sheet, "t_cn", "CN1", 20.0, 100.0, &[("pin_rating_a", "5")]);
        place(&mut sheet, "t_cn", "CN2", 200.0, 200.0, &[("pin_rating_a", "5")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let d = device(&r, "CN1");
        assert_eq!((d.rating, d.unjudged), (Some(5.0), None), "{d:?}");
        assert!((d.amps.unwrap() - 2.0).abs() < 0.01, "{d:?}");
        assert_eq!(device(&r, "CN2").unjudged, Some(Unjudged::NotInCircuit));
    }

    /// A converter shows its output current, the one compared with its rating, even when its input current is larger.
    /// 変換器の電流は、入力の電流のほうが大きくても、定格と比べる出力の電流です。
    #[test]
    fn a_converter_shows_the_output_current_that_is_compared() {
        let sheet = converter_sheet(&[("v_out", "48"), ("eta", "0.8"), ("i_out_a", "5")]);
        let Some(r) = run(&sheet, &SimOptions::default()) else { return };
        let d = r.devices.iter().find(|d| d.symbol_id == "t_conv").unwrap();
        let load = r.loads.iter().find(|l| l.entity_id == d.entity_id).unwrap();
        assert!(load.amps.unwrap() > d.amps.unwrap() + 1.0, "{load:?} {d:?}");
        assert!((d.amps.unwrap() - load.ratio.unwrap() * 5.0).abs() < 1e-9, "{load:?} {d:?}");
        assert_eq!((d.rating, d.unjudged), (Some(5.0), None));
    }

    /// A wired fuse that is set open is not judged, and the reason is that it is open.
    /// 配線したヒューズを開路にすると未評価になり、理由は開いていることです。
    #[test]
    fn an_open_fuse_gives_open_as_the_reason() {
        let sheet = role_series(&[("voltage", "24")], &[("rating_a", "10")], &[("current_a", "2")]);
        let opts = SimOptions { open_switches: vec!["F1".into()], ..Default::default() };
        let Some(r) = run(&sheet, &opts) else { return };
        let d = device(&r, "F1");
        assert_eq!((d.amps, d.unjudged), (None, Some(Unjudged::Open)), "{d:?}");
    }
}

/// 同梱シンボルを離して置き、ネットラベルでつないだ図面でのテスト (渡り・区間ケーブル・コイルと接点・定格)。
#[cfg(test)]
mod wiring_tests {
    use super::*;
    use crate::cable::test_support::{core, insert, pin_end, run_cable};
    use crate::geometry::Point;
    use crate::model::*;
    use crate::symbol::sheet_symbol_defs;
    use uuid::Uuid;

    fn sheet() -> Sheet {
        Sheet::new("t", PaperSize::A3, Orientation::Landscape)
    }

    fn label(sheet: &mut Sheet, name: &str, at: Point) {
        insert(sheet, Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at, name: name.into(), rotation: 0, attrs: Default::default() }));
    }

    /// 部品を他と離して置き、`nets` の (ピン番号, ネット名) にネットラベルを付ける。
    fn part(sheet: &mut Sheet, symbol_id: &str, reference: &str, value: &str, attrs: &[(&str, &str)], nets: &[(&str, &str)]) -> EntityId {
        let n = sheet.entities.values().filter(|e| matches!(e, Entity::Symbol(_))).count();
        let s = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(100.0, 40.0 * (n + 1) as f64),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
        };
        let id = insert(sheet, Entity::Symbol(s.clone()));
        let defs = sheet_symbol_defs(sheet);
        let def = defs.iter().find(|d| d.id == symbol_id).expect("同梱シンボル");
        let pins = crate::netlist::pin_positions(&s, def);
        for (no, net) in nets {
            let at = pins.iter().find(|(n, _)| n == no).expect("ピン").1;
            label(sheet, net, at);
        }
        id
    }

    /// 電池 BT1 (+ は P、- は N)。
    fn battery(sheet: &mut Sheet, attrs: &[(&str, &str)]) -> EntityId {
        part(sheet, "battery", "BT1", "DC24V", attrs, &[("1", "P"), ("2", "N")])
    }

    /// ランプ L1 (`from` と N の間、`current` A)。
    fn lamp(sheet: &mut Sheet, from: &str, current: &str) -> EntityId {
        part(sheet, "lamp", "L1", "", &[("current_a", current)], &[("1", from), ("2", "N")])
    }

    fn solve(sheet: &Sheet, opts: &SimOptions) -> Option<SimOpResult> {
        let Some(exe) = crate::ngspice::find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return None;
        };
        Some(simulate_op_opts_with(&exe, sheet, &sheet_symbol_defs(sheet), opts).unwrap())
    }

    fn amps(r: &SimOpResult, reference: &str) -> f64 {
        r.components.iter().find(|c| c.reference == reference).and_then(|c| c.amps).unwrap_or(0.0)
    }

    fn voltage_across(r: &SimOpResult, id: EntityId) -> f64 {
        let l = r.loads.iter().find(|l| l.entity_id == id).expect("load");
        (l.volts[0].unwrap() - l.volts[1].unwrap()).abs()
    }

    fn finding<'a>(r: &'a SimOpResult, code: &str) -> Option<&'a SimFinding> {
        r.findings.iter().find(|f| f.code == code)
    }

    // ---- 端子台の渡りと区間ケーブル ----

    /// Two terminals joined only by a terminal block jumper carry the current to the lamp behind them.
    /// 端子台の渡りだけでつながった2つの端子を通って、その先のランプに電流が流れます。
    #[test]
    fn a_terminal_jumper_carries_current() {
        let mut s = sheet();
        battery(&mut s, &[]);
        part(&mut s, "terminal_block_3p", "TB1", "", &[("jumpers", "1-2")], &[("1", "P"), ("2", "L")]);
        lamp(&mut s, "L", "1");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
    }

    /// 電源 P → TB1.1 =区間ケーブル W1 の芯= TB2.1 → ランプ。
    fn cabled(sq: f64, length_m: Option<f64>, current: &str) -> (Sheet, EntityId, EntityId) {
        let mut s = sheet();
        battery(&mut s, &[]);
        let a = part(&mut s, "terminal_block_3p", "TB1", "", &[], &[("1", "P")]);
        let b = part(&mut s, "terminal_block_3p", "TB2", "", &[], &[("1", "L")]);
        let l = lamp(&mut s, "L", current);
        let mut cable = run_cable("W1", sq, vec![core("1", "red", pin_end(a, "1"), pin_end(b, "1"))]);
        if let Entity::Cable(c) = &mut cable {
            c.length_m = length_m;
        }
        let w = insert(&mut s, cable);
        (s, w, l)
    }

    /// A lamp fed only through a core of a run cable lights: the supply voltage reaches it.
    /// 区間ケーブルの芯だけでつながったランプは点灯し、電源の電圧がそのまま届きます。
    #[test]
    fn a_run_cable_core_feeds_a_lamp() {
        let (s, _, l) = cabled(0.75, None, "1");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
        assert!((voltage_across(&r, l) - 24.0).abs() < 0.05);
    }

    /// A cable with a length and a wire size drops voltage by its copper resistance (100 m of 0.75 sq at 2 A drops about 4.67 V).
    /// 長さと太さのあるケーブルは、銅の抵抗の分だけ電圧が下がります (0.75sq で 100 m、2A なら約 4.67V)。
    #[test]
    fn a_run_cable_drops_voltage_by_its_length_and_size() {
        let (s, _, l) = cabled(0.75, Some(100.0), "2");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert!((voltage_across(&r, l) - (24.0 - 2.0 * 0.0175 * 100.0 / 0.75)).abs() < 0.05, "{}", voltage_across(&r, l));
    }

    /// 0.75sq のケーブルの芯1を 0.3sq にした図。
    fn thin_core(length_m: Option<f64>, current: &str) -> (Sheet, EntityId, EntityId) {
        let (mut s, w, l) = cabled(0.75, length_m, current);
        let Some(Entity::Cable(c)) = s.entities.get_mut(&w) else { panic!("ケーブル") };
        c.cores[0].sq = Some(0.3);
        (s, w, l)
    }

    /// A core that is thinner than the rest of the cable drops voltage by its own size.
    /// ケーブルの線径より細い芯の電圧降下は、その芯の太さで計算します。
    #[test]
    fn a_thin_core_drops_voltage_by_its_own_size() {
        let (s, _, l) = thin_core(Some(20.0), "2");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert!((voltage_across(&r, l) - (24.0 - 2.0 * 0.0175 * 20.0 / 0.3)).abs() < 0.05, "{}", voltage_across(&r, l));
    }

    /// The allowable current of a core comes from its own size, not from the size of the cable.
    /// 芯の許容電流は、ケーブルの線径ではなく、その芯の太さで判定します。
    #[test]
    fn a_thin_core_is_judged_by_its_own_size() {
        let cap = ampacity(0.3).unwrap();
        let amps = cap + 0.5;
        assert!(amps < ampacity(0.75).unwrap(), "ケーブルの線径なら合格する電流");
        let (s, w, _) = thin_core(None, &amps.to_string());
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let f = r.findings.iter().find(|f| f.code == "sim.wire_ampacity").unwrap_or_else(|| panic!("{:?}", r.findings));
        assert!(f.message.contains("W1") && f.message.contains("0.3sq"), "{}", f.message);
        let load = r.loads.iter().find(|l| l.entity_id == w).unwrap();
        assert_eq!(load.limit, Some(cap));
    }

    /// A core end that points at a pin that does not exist is skipped silently, and the calculation still succeeds.
    /// 存在しないピンを指す芯の端は、何も言わずに飛ばし、計算はそのまま成功します。
    #[test]
    fn a_core_with_an_unresolvable_end_is_ignored() {
        let (mut s, w, _) = cabled(0.75, None, "1");
        let Some(Entity::Cable(c)) = s.entities.get_mut(&w) else { panic!("ケーブル") };
        let Some(CoreEnd::Pin { pin, .. }) = &mut c.cores[0].end_b else { panic!("ピン") };
        *pin = "9".into();
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert!(amps(&r, "L1") < 1e-3, "{:?}", r.components);
        assert!(!r.warnings.iter().any(|w| w.contains("W1")), "{:?}", r.warnings);
    }

    /// Cores that land on a port pin are not calculated, and one warning is given for the cable however many such cores it has.
    /// ポートのピンに着く芯は計算せず、その芯が何本あっても注意はケーブルごとに1件だけ出します。
    #[test]
    fn a_core_on_a_port_pin_is_a_warning() {
        use crate::block::port_fixtures::{port_block, USB};
        let mut s = sheet();
        battery(&mut s, &[]);
        let port = insert(&mut s, Entity::Symbol(port_block("39", 200.0, 200.0, "right", "U3", &USB)));
        let tb = part(&mut s, "terminal_block_3p", "TB1", "", &[], &[("1", "P")]);
        let cores = vec![core("1", "red", pin_end(tb, "1"), pin_end(port, "U3")), core("2", "black", pin_end(tb, "2"), pin_end(port, "U3"))];
        insert(&mut s, run_cable("W1", 0.75, cores));
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let found: Vec<&Text> = r.warnings.iter().filter(|w| w.contains("ポート")).collect();
        assert_eq!(found, vec!["W1: ポートのピンに着く芯は、回路計算に含めていません"], "{:?}", r.warnings);
    }

    /// A core that lands on an ordinary pin of a block is calculated like any other pin.
    /// ブロックの普通のピンに着く芯は、ほかのピンと同じように計算します。
    #[test]
    fn a_core_on_a_block_pin_is_calculated() {
        use crate::block::port_fixtures::{pin_at, port_block};
        let mut s = sheet();
        battery(&mut s, &[]);
        let block = insert(&mut s, Entity::Symbol(port_block("39", 200.0, 200.0, "right", "U3", &[])));
        let at = pin_at(&s, block, "U3");
        label(&mut s, "L", at);
        let tb = part(&mut s, "terminal_block_3p", "TB1", "", &[], &[("1", "P")]);
        lamp(&mut s, "L", "1");
        insert(&mut s, run_cable("W1", 0.75, vec![core("1", "red", pin_end(tb, "1"), pin_end(block, "U3"))]));
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert!((amps(&r, "L1") - 1.0).abs() < 0.01, "{:?}", r.components);
    }

    /// A cable core carrying more than the allowable current of its size is an error on the cable, naming the cable and the core.
    /// 太さの許容電流を超えて電流が流れるケーブルの芯は、ケーブル名と芯の名前を示すエラーになります。
    #[test]
    fn a_cable_core_above_its_ampacity_is_an_error() {
        let (s, w, _) = cabled(0.3, None, "5");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let f = finding(&r, "sim.wire_ampacity").expect("指摘");
        assert_eq!((f.severity, f.entity_ids.clone(), f.limit), (Severity::Error, vec![w], 3.0));
        assert!(f.message.starts_with("ケーブル W1 の芯 1"), "{}", f.message);
    }

    /// A cable core thicker than the allowable current table is reported as not judged, not as passed.
    /// 許容電流の表より太いケーブルの芯は、合格ではなく「判定していない」と知らせます。
    #[test]
    fn a_cable_core_outside_the_table_is_unchecked() {
        let (s, w, _) = cabled(500.0, None, "5");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let f = finding(&r, "sim.wire_unchecked").expect("指摘");
        assert_eq!((f.severity, f.entity_ids.clone()), (Severity::Info, vec![w]));
        assert!(f.message.starts_with("ケーブル W1 の芯 1"), "{}", f.message);
    }

    /// A run cable is listed among the loads with its core current and the allowable current of its size.
    /// 区間ケーブルは、芯の電流と太さの許容電流を持つ項目として、負荷の一覧に並びます。
    #[test]
    fn a_cable_has_a_load_entry() {
        let (s, w, _) = cabled(0.75, None, "2");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let l = r.loads.iter().find(|l| l.entity_id == w).expect("load");
        assert_eq!((l.kind, l.limit, l.limit_kind), (LoadKind::Wire, Some(12.0), Some(LimitKind::WireAmpacity)));
        assert!((l.amps.unwrap() - 2.0).abs() < 0.01, "{l:?}");
    }

    // ---- コイルと接点 ----

    fn operate(refs: &[&str]) -> SimOptions {
        SimOptions { operated: refs.iter().map(|r| r.to_string()).collect(), ..Default::default() }
    }

    fn coil(sheet: &mut Sheet, reference: &str, value: &str, a1: &str, a2: &str) -> EntityId {
        part(sheet, "relay_coil", reference, value, &[], &[("A1", a1), ("A2", a2)])
    }

    fn contact(sheet: &mut Sheet, symbol_id: &str, reference: &str, a: &str, b: &str) -> EntityId {
        part(sheet, symbol_id, reference, "", &[], &[("1", a), ("2", b)])
    }

    /// 押しボタン PB1 → コイル K1、K1 の a接点 → ランプ L1。
    fn relay_circuit() -> Sheet {
        let mut s = sheet();
        battery(&mut s, &[]);
        contact(&mut s, "pushbutton_no", "PB1", "P", "A");
        coil(&mut s, "K1", "MY2N DC24V", "A", "N");
        contact(&mut s, "relay_contact_no", "K1", "P", "L");
        lamp(&mut s, "L", "0.5");
        s
    }

    /// Pressing the button energizes the coil, and the make contact with the same reference closes and lights the lamp.
    /// 押しボタンを操作するとコイルに電圧がかかり、同じ参照記号のa接点が閉じてランプが点灯します。
    #[test]
    fn an_energized_coil_closes_its_contact() {
        let Some(r) = solve(&relay_circuit(), &operate(&["PB1"])) else { return };
        assert!((amps(&r, "L1") - 0.5).abs() < 0.01, "{:?}", r.components);
        assert_eq!(r.auto_operated, vec!["K1".to_string()]);
        assert_eq!(r.operated, vec!["K1".to_string(), "PB1".to_string()]);
    }

    /// With nothing operated, no coil is energized and the lamp stays dark.
    /// 何も操作していなければコイルに電圧はかからず、ランプは消えたままです。
    #[test]
    fn nothing_operates_at_rest() {
        let Some(r) = solve(&relay_circuit(), &SimOptions::default()) else { return };
        assert!(amps(&r, "L1") < 1e-3, "{:?}", r.components);
        assert!(r.operated.is_empty() && r.auto_operated.is_empty());
    }

    /// The warning about open contacts lists only the contacts that are still open after the coils have acted.
    /// 開いている接点の注意には、コイルが動いた後もまだ開いている接点だけを並べます。
    #[test]
    fn the_open_contact_warning_lists_the_final_state() {
        let Some(rest) = solve(&relay_circuit(), &SimOptions::default()) else { return };
        assert!(rest.warnings.iter().any(|w| w.starts_with("図面の状態で開いている接点: K1, PB1")), "{:?}", rest.warnings);
        let Some(pressed) = solve(&relay_circuit(), &operate(&["PB1"])) else { return };
        assert!(!pressed.warnings.iter().any(|w| w.contains("開いている接点")), "{:?}", pressed.warnings);
    }

    /// A self-holding relay operated by hand keeps its coil energized through its own contact.
    /// 手で操作した自己保持のリレーは、自分の接点を通ってコイルに電圧がかかり続けます。
    #[test]
    fn a_self_holding_relay_stays_energized() {
        let mut s = sheet();
        battery(&mut s, &[]);
        contact(&mut s, "pushbutton_no", "PB1", "P", "A");
        contact(&mut s, "relay_contact_no", "K1", "P", "A");
        let k = coil(&mut s, "K1", "", "A", "N");
        let Some(r) = solve(&s, &operate(&["K1"])) else { return };
        assert!((voltage_across(&r, k) - 24.0).abs() < 0.1);
        assert_eq!(r.operated, vec!["K1".to_string()]);
        assert!(r.auto_operated.is_empty());
        assert!(!r.warnings.iter().any(|w| w.contains("コイルに電圧がかかっていません")), "{:?}", r.warnings);
    }

    /// An interlock works: while K1 is energized its break contact keeps K2 from picking up.
    /// インターロックが働き、K1 に電圧がかかっている間は、K1 の b接点が K2 を動かしません。
    #[test]
    fn a_break_contact_interlocks_another_coil() {
        let mut s = sheet();
        battery(&mut s, &[]);
        contact(&mut s, "pushbutton_no", "PB1", "P", "A");
        coil(&mut s, "K1", "", "A", "N");
        contact(&mut s, "relay_contact_nc", "K1", "P", "B");
        coil(&mut s, "K2", "", "B", "N");
        contact(&mut s, "relay_contact_no", "K2", "P", "L");
        lamp(&mut s, "L", "0.5");
        let Some(r) = solve(&s, &operate(&["PB1"])) else { return };
        assert_eq!(r.auto_operated, vec!["K1".to_string()]);
        assert!(amps(&r, "L1") < 1e-3, "{:?}", r.components);
        assert!(finding(&r, "sim.contacts_unstable").is_none());
    }

    /// 2つの同じコイルを直列にした回路 (各コイルは 12V)。K1 の a接点がランプにつながる。
    fn series_coils() -> Sheet {
        let mut s = sheet();
        battery(&mut s, &[]);
        coil(&mut s, "K1", "DC24V", "P", "M");
        coil(&mut s, "K2", "DC24V", "M", "N");
        contact(&mut s, "relay_contact_no", "K1", "P", "L");
        lamp(&mut s, "L", "0.5");
        s
    }

    /// A coil that gets only half of its rated voltage does not operate its contact.
    /// 定格の半分の電圧しかかからないコイルは、接点を動かしません。
    #[test]
    fn a_coil_at_half_voltage_does_not_operate() {
        let Some(r) = solve(&series_coils(), &SimOptions::default()) else { return };
        assert!(r.auto_operated.is_empty(), "{:?}", r.auto_operated);
        assert!(amps(&r, "L1") < 1e-3);
    }

    /// 24V にコイル1つ (値 `value`) をつないだ図面。
    fn lone_coil(value: &str) -> Sheet {
        let mut s = sheet();
        battery(&mut s, &[]);
        coil(&mut s, "K1", value, "P", "N");
        s
    }

    /// Verification warns about a coil below its pick-up voltage exactly when the simulation does not switch it.
    /// 図面の検証がコイルの電圧不足を警告するのは、シミュレーションで接点が切り替わらないときと一致します。
    #[test]
    fn verification_and_simulation_use_the_same_pickup_voltage() {
        // 30V のコイルに 24V (定格の80%)
        for (ratio, operates) in [("", false), ("0.7", true), ("70 %", true), ("80%", true), ("0.9", false)] {
            let mut s = sheet();
            battery(&mut s, &[]);
            part(&mut s, "relay_coil", "K1", "", &[("coil_v", "30"), ("pickup_ratio", ratio)], &[("A1", "P"), ("A2", "N")]);
            let Some(r) = solve(&s, &SimOptions::default()) else { return };
            assert_eq!(!r.auto_operated.is_empty(), operates, "{ratio}");
            let found = crate::verify::verify_sheet(&s, &sheet_symbol_defs(&s));
            assert_eq!(found.iter().any(|d| d.code == "elec.coil_voltage"), !operates, "{ratio}: {found:?}");
        }
    }

    /// A drawing fed only by an AC source is not simulated, and the message names the source as not calculated.
    /// 交流の電源だけの図面はシミュレーションせず、その電源を計算できないことを示します。
    #[test]
    fn an_ac_source_is_named_instead_of_a_missing_source() {
        let mut s = sheet();
        part(&mut s, "ac_source", "G1", "", &[], &[("1", "P"), ("2", "N")]);
        lamp(&mut s, "P", "1");
        let found = crate::verify::verify_sheet(&s, &sheet_symbol_defs(&s));
        assert!(found.iter().any(|d| d.code == "elec.not_judged" && d.message.starts_with("G1: 交流の電源")), "{found:?}");
        assert!(found.iter().all(|d| d.code != "elec.not_evaluated"), "{found:?}");
        let Some(exe) = crate::ngspice::find_ngspice() else { return };
        let err = simulate_op_opts_with(&exe, &s, &sheet_symbol_defs(&s), &SimOptions::default()).unwrap_err();
        assert!(err.to_string().contains("G1: 交流の電源は直流の回路計算に含めない"), "{err}");
    }

    /// An AC source beside a DC circuit is listed as not judged, so the result is not taken for the whole drawing.
    /// 直流の回路と並ぶ交流の電源は「判定できなかった項目」に示し、図面全体の結果と区別します。
    #[test]
    fn an_ac_source_beside_a_dc_circuit_is_listed() {
        let mut s = sheet();
        battery(&mut s, &[]);
        lamp(&mut s, "P", "1");
        part(&mut s, "ac_source", "G1", "", &[], &[("1", "X"), ("2", "Y")]);
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert!(r.findings.iter().any(|f| f.code == "sim.not_judged" && f.reference == "G1"), "{:?}", r.findings);
    }

    /// A supply whose kind says AC in any wording is never calculated as DC.
    /// 電源の種類が、どの書き方でも交流なら、直流としては計算しません。
    #[test]
    fn a_supply_marked_ac_is_never_dc() {
        let Some(exe) = crate::ngspice::find_ngspice() else { return };
        for system in ["ac1", "ac3", "AC", "三相交流"] {
            let mut s = sheet();
            battery(&mut s, &[("system", system)]);
            lamp(&mut s, "P", "1");
            assert!(simulate_op_opts_with(&exe, &s, &sheet_symbol_defs(&s), &SimOptions::default()).is_err(), "{system}");
        }
    }

    /// The rated voltage is read from the value field: a 48 V coil does not operate on a 24 V supply.
    /// 定格電圧は値の欄から読むので、48V のコイルは 24V の電源では動きません。
    #[test]
    fn a_coil_rated_above_the_supply_does_not_operate() {
        let Some(r) = solve(&lone_coil("DC48V"), &SimOptions::default()) else { return };
        assert!(r.auto_operated.is_empty());
    }

    /// A coil operates at exactly 85 % of its rated voltage (25.5 V on a 30 V coil).
    /// コイルは定格電圧のちょうど85%で動きます (30V のコイルに 25.5V)。
    #[test]
    fn a_coil_operates_at_eighty_five_percent_of_its_rating() {
        let mut s = sheet();
        battery(&mut s, &[("voltage", "25.5V")]);
        coil(&mut s, "K1", "DC30V", "P", "N");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert_eq!(r.auto_operated, vec!["K1".to_string()]);
    }

    /// Only a direct voltage in the value is the coil rating. An alternating voltage next to a current is the contact rating and is ignored, and an alternating voltage alone makes it an AC coil.
    /// 値の欄の電圧のうち、コイルの定格として使うのは直流だけです。電流と並ぶ交流の電圧は接点の定格として使わず、交流の電圧だけなら交流のコイルとします。
    #[test]
    fn the_coil_rating_is_the_direct_voltage() {
        for (value, operates) in [
            ("G2R-1 24VDC 10A 250VAC", true),
            ("G2R-1 48VDC 10A 250VAC", false),
            ("10A 250VAC", true),
            ("AC200V", false),
            ("48V 100V", true),
            ("48V", false),
        ] {
            let Some(r) = solve(&lone_coil(value), &SimOptions::default()) else { return };
            assert_eq!(!r.auto_operated.is_empty(), operates, "{value}: {:?}", r.warnings);
        }
    }

    /// A coil that has some voltage but less than it needs is named in a warning with both voltages.
    /// 電圧がかかっているのに動作電圧に届かないコイルは、両方の電圧を示して注意します。
    #[test]
    fn a_coil_below_its_pickup_voltage_is_a_warning() {
        let Some(r) = solve(&lone_coil("5A 250V"), &SimOptions::default()) else { return };
        let message = "K1: コイルの電圧 24.0V が動作電圧 (212.5V = 定格 250V の85%) に届かないため、接点を切り替えていません";
        assert!(r.warnings.iter().any(|w| w == message), "{:?}", r.warnings);
    }

    /// A coil that operates, one without voltage, and one operated by hand get no pickup warning.
    /// 動作したコイル、電圧のないコイル、手で操作したコイルには、動作電圧の注意を出しません。
    #[test]
    fn a_coil_that_needs_no_notice_has_no_pickup_warning() {
        let cases = [
            (lone_coil("DC24V"), SimOptions::default()),
            (relay_circuit(), SimOptions::default()),
            (lone_coil("DC48V"), operate(&["K1"])),
        ];
        for (sheet, opts) in cases {
            let Some(r) = solve(&sheet, &opts) else { return };
            assert!(!r.warnings.iter().any(|w| w.contains("動作電圧")), "{:?}", r.warnings);
        }
    }

    /// K1 から `stages` 段のリレーが、前の段のa接点で順に動く回路。
    fn relay_chain(stages: usize) -> Sheet {
        let mut s = sheet();
        battery(&mut s, &[]);
        coil(&mut s, "K1", "", "P", "N");
        for i in 2..=stages {
            let net = format!("A{i}");
            contact(&mut s, "relay_contact_no", &format!("K{}", i - 1), "P", &net);
            coil(&mut s, &format!("K{i}"), "", &net, "N");
        }
        s
    }

    /// Twelve relays that switch on one after another all operate, and the result is not called unstable.
    /// 12個のリレーが順に動く回路は、すべて動作した状態に落ち着き、安定しないとは知らせません。
    #[test]
    fn a_chain_of_twelve_relays_settles() {
        let Some(r) = solve(&relay_chain(12), &SimOptions::default()) else { return };
        assert_eq!(r.auto_operated.len(), 12, "{:?}", r.auto_operated);
        assert!(finding(&r, "sim.contacts_unstable").is_none(), "{:?}", r.findings);
    }

    /// When the limit is reached before any state repeats, the notice says how many times it was calculated.
    /// 同じ状態に戻らないまま上限の回数に達したときは、計算した回数を示して最後の結果を表示します。
    #[test]
    fn reaching_the_limit_without_a_repeat_has_its_own_text() {
        // K3 が切れている間は K1 が動き、K1 → K2 → K3 と順に動いた後、同じ順に切れる
        let mut s = sheet();
        battery(&mut s, &[]);
        for (symbol_id, from, to) in [("relay_contact_nc", "K3", "K1"), ("relay_contact_no", "K1", "K2"), ("relay_contact_no", "K2", "K3")] {
            let net = format!("A{to}");
            contact(&mut s, symbol_id, from, "P", &net);
            coil(&mut s, to, "", &net, "N");
        }
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let f = finding(&r, "sim.contacts_unstable").expect("指摘");
        assert_eq!(f.message, "接点の状態が 5 回の計算で落ち着かなかったため、最後の計算結果を表示しています");
        assert_eq!(f.severity, Severity::Warning);
    }

    /// A reference that is not on the sheet is a warning and is not listed among the operated devices.
    /// 図面にない参照記号を指定すると注意を出し、操作した機器の一覧には入れません。
    #[test]
    fn unknown_references_are_warnings() {
        let opts = SimOptions { open_switches: vec!["SW8".into()], ..operate(&["PB1", "SW9"]) };
        let Some(r) = solve(&relay_circuit(), &opts) else { return };
        for message in ["操作指定の参照記号 SW9 が図面にありません", "開路指定の参照記号 SW8 が図面にありません"] {
            assert!(r.warnings.iter().any(|w| w == message), "{:?}", r.warnings);
        }
        assert_eq!(r.operated, vec!["K1".to_string(), "PB1".to_string()]);
    }

    /// A coil fed through its own break contact never settles: the run stops, keeps the last result and says so.
    /// 自分の b接点で切れるコイルは状態が安定しないので、計算を打ち切って最後の結果を返し、そのことを知らせます。
    #[test]
    fn a_buzzer_circuit_stops_with_an_unstable_finding() {
        let mut s = sheet();
        battery(&mut s, &[]);
        contact(&mut s, "relay_contact_nc", "K1", "P", "A");
        let k = coil(&mut s, "K1", "", "A", "N");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let f = finding(&r, "sim.contacts_unstable").expect("指摘");
        assert_eq!((f.severity, f.entity_ids.clone()), (Severity::Warning, vec![k]));
        assert_eq!(
            f.message,
            "接点の状態が安定しないため、2回目の計算結果を表示しています (コイルが自分の接点で切れる回路など)。機器を操作指定して状態を固定してください"
        );
        assert!(r.warnings.contains(&f.message), "{:?}", r.warnings);
    }

    /// An AC coil in a DC circuit does not move its contacts and is told as not judged.
    /// 直流の回路にある交流のコイルは接点を動かさず、判定していないことを知らせます。
    #[test]
    fn an_ac_coil_is_not_operated_by_direct_current() {
        for (value, attrs) in [
            ("AC100V", &[][..]),
            ("AC200/220V 2a", &[]),
            ("", &[("coil_system", "ac1")]),
            ("", &[("coil_system", "AC")]),
        ] {
            let mut s = sheet();
            battery(&mut s, &[]);
            part(&mut s, "relay_coil", "K1", value, attrs, &[("A1", "P"), ("A2", "N")]);
            contact(&mut s, "relay_contact_no", "K1", "P", "L");
            lamp(&mut s, "L", "0.5");
            let Some(r) = solve(&s, &SimOptions::default()) else { return };
            assert!(amps(&r, "L1") < 0.01 && r.auto_operated.is_empty(), "{:?}", r.auto_operated);
            let f = finding(&r, "sim.not_judged").expect("指摘");
            assert!(f.message.starts_with("K1: 交流のコイル"), "{}", f.message);
        }
    }

    /// A coil whose type is entered as DC is operated even when its value text mentions AC.
    /// コイルの種類に直流を指定したコイルは、値の欄に交流とあっても動作させます。
    #[test]
    fn a_coil_entered_as_dc_is_operated() {
        let mut s = sheet();
        battery(&mut s, &[]);
        part(&mut s, "relay_coil", "K1", "AC100V", &[("coil_system", "dc")], &[("A1", "P"), ("A2", "N")]);
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert_eq!(r.auto_operated, vec!["K1".to_string()]);
    }

    /// Operating by hand a relay whose coil has no voltage is calculated as asked, with a warning.
    /// コイルに電圧がかからないリレーを手で操作すると、指定どおりに計算して注意を出します。
    #[test]
    fn operating_an_unpowered_relay_is_a_warning() {
        let mut s = sheet();
        battery(&mut s, &[]);
        coil(&mut s, "K1", "", "X", "N");
        contact(&mut s, "relay_contact_no", "K1", "P", "L");
        lamp(&mut s, "L", "0.5");
        let Some(r) = solve(&s, &operate(&["K1"])) else { return };
        assert!((amps(&r, "L1") - 0.5).abs() < 0.01);
        assert!(
            r.warnings.iter().any(|w| w == "K1: 操作指定していますが、コイルに電圧がかかっていません (手動で操作した状態として計算しています)"),
            "{:?}",
            r.warnings
        );
    }

    /// A device listed both as operated and as open stays open.
    /// 操作と開路の両方に指定した機器は、開いたままです。
    #[test]
    fn open_wins_over_an_energized_coil() {
        let opts = SimOptions { open_switches: vec!["K1".into()], ..operate(&["PB1"]) };
        let Some(r) = solve(&relay_circuit(), &opts) else { return };
        assert!(amps(&r, "L1") < 1e-3, "{:?}", r.components);
    }

    /// A device operated by its drawing attribute is listed among the operated ones.
    /// 図面の属性で操作状態にした機器も、操作した機器の一覧に並びます。
    #[test]
    fn a_device_operated_by_attribute_is_listed() {
        let mut s = sheet();
        battery(&mut s, &[]);
        part(&mut s, "switch_spst", "SW1", "", &[("sim_state", "operated")], &[("1", "P"), ("2", "L")]);
        lamp(&mut s, "L", "0.5");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        assert_eq!(r.operated, vec!["SW1".to_string()]);
        assert!(r.auto_operated.is_empty());
    }

    /// The assumptions say that contacts follow their coil once it has the pick-up voltage, 85 % by default.
    /// 計算の前提には、動作電圧 (既定は定格の85%) 以上がかかったコイルに接点が連動することを示します。
    #[test]
    fn the_assumptions_describe_the_coil_rule() {
        let list = assumptions(ContactMode::AsDrawn);
        assert!(list.iter().any(|a| a.contains("85%") && a.contains("コイル") && a.contains("リレーの数+2回")), "{list:?}");
    }

    // ---- 値の欄の定格と同梱シンボルの役割 ----

    /// 電池 → ランプ L1 (値 `value`、属性 `attrs`)。
    fn lamp_by_value(value: &str, attrs: &[(&str, &str)]) -> Sheet {
        let mut s = sheet();
        battery(&mut s, &[]);
        part(&mut s, "lamp", "L1", value, attrs, &[("1", "P"), ("2", "N")]);
        s
    }

    /// A lamp with a wattage in its value draws the watts divided by the volts.
    /// 値の欄に電力があるランプは、電力を電圧で割った電流が流れます。
    #[test]
    fn a_lamp_draws_the_current_of_its_wattage() {
        let Some(r) = solve(&lamp_by_value("24V 5W", &[]), &SimOptions::default()) else { return };
        assert!((amps(&r, "L1") - 5.0 / 24.0).abs() < 0.001, "{:?}", r.components);
    }

    /// A lamp with a current in its value draws that current.
    /// 値の欄に電流があるランプは、その電流が流れます。
    #[test]
    fn a_lamp_draws_the_current_in_its_value() {
        let Some(r) = solve(&lamp_by_value("0.5A", &[]), &SimOptions::default()) else { return };
        assert!((amps(&r, "L1") - 0.5).abs() < 0.001, "{:?}", r.components);
    }

    /// A part number in the value draws nothing and is not reported as an unreadable rating.
    /// 値の欄が型番だけなら電流は流れず、読み取れない定格としても指摘しません。
    #[test]
    fn a_part_number_in_the_value_is_not_a_rating() {
        let Some(r) = solve(&lamp_by_value("MY2N", &[]), &SimOptions::default()) else { return };
        assert!(amps(&r, "L1") < 1e-3);
        assert!(finding(&r, "sim.unreadable_value").is_none(), "{:?}", r.findings);
    }

    /// The bundled battery reports an overload when the load draws more than its maximum current.
    /// 同梱の電池は、負荷の電流が最大電流を超えると過負荷を指摘します。
    #[test]
    fn a_bundled_battery_above_its_maximum_current_is_a_finding() {
        let mut s = sheet();
        let bt = battery(&mut s, &[("i_max_a", "1")]);
        lamp(&mut s, "P", "2");
        let Some(r) = solve(&s, &SimOptions::default()) else { return };
        let f = finding(&r, "sim.source_overload").expect("指摘");
        assert_eq!((f.entity_ids.clone(), f.limit), (vec![bt], 1.0));
        assert!((f.value - 2.0).abs() < 0.01, "{f:?}");
        let l = r.loads.iter().find(|l| l.entity_id == bt).expect("load");
        assert_eq!(l.limit_kind, Some(LimitKind::SourceMax));
        assert!((l.ratio.unwrap() - 2.0).abs() < 0.01, "{l:?}");
    }

    /// 電池 → 長さ `length_m` の 0.3sq の電線 → ランプ (下限 20V)。`reversed` はランプの向きを逆にする。
    fn far_lamp(length_m: f64, reversed: bool) -> Sheet {
        let mut s = sheet();
        battery(&mut s, &[]);
        let (a, b) = if reversed { ("N", "L") } else { ("L", "N") };
        part(&mut s, "lamp", "L1", "", &[("current_a", "2"), ("v_min", "20")], &[("1", a), ("2", b)]);
        let w = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(300.0, 10.0), Point::new(320.0, 10.0)],
            color: String::new(),
            sq: 0.3,
            length_m: Some(length_m),
            length_source: Default::default(),
            part_no: None,
            net: None,
            net_fixed: false,
            number: None,
            net_name: None,
            dashed: false,
            weight_mm: None,
        });
        insert(&mut s, w);
        label(&mut s, "P", Point::new(300.0, 10.0));
        label(&mut s, "L", Point::new(320.0, 10.0));
        s
    }

    /// A bundled lamp below its minimum voltage at the end of a long thin wire is a finding.
    /// 長くて細い電線の先で下限の電圧に届かない同梱のランプは、指摘になります。
    #[test]
    fn a_bundled_load_below_its_minimum_voltage_is_a_finding() {
        let Some(r) = solve(&far_lamp(100.0, false), &SimOptions::default()) else { return };
        let f = finding(&r, "sim.load_voltage").expect("指摘");
        assert!((f.value - (24.0 - 2.0 * 0.0175 * 100.0 / 0.3)).abs() < 0.1, "{f:?}");
    }

    /// A bundled lamp has no polarity, so connecting it the other way round with enough voltage is not a finding.
    /// 同梱のランプには極性がないので、逆向きにつないでも電圧が足りていれば指摘しません。
    #[test]
    fn a_reversed_bundled_load_is_compared_by_absolute_voltage() {
        let Some(r) = solve(&far_lamp(1.0, true), &SimOptions::default()) else { return };
        assert!(finding(&r, "sim.load_voltage").is_none(), "{:?}", r.findings);
    }
}
