//! 電気特性 (設計 `2026-12-25-electrical-model-design.md` 段階2)。
//!
//! 値の置き場は3つ。機器の[`crate::device::Device::electrical`] (この図面で入力した値)、シンボルの属性
//! `part_ratings` (部品DBから写した値)、そして以前からの属性と値の欄 (Link API・MCP・CLI・マクロが書く)。
//! 回路計算と検証は属性だけを読むので、[`resolved_sheet`]で足りない属性を埋めてから渡す。
//! 強さは 属性 > 入力 > 部品DB > 値の欄 > 既定 の順。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::device::DeviceId;
use crate::model::{Entity, Project, Sheet, SymbolInstance};
use crate::rating::{normalize, parse_quantity, Unit};
use crate::relay_xref::{relay_role, RelayRole};
use crate::symbol::{DefIndex, SimRole, SymbolDef};
use crate::{EntityId, SheetId};

pub use crate::electrical_data::{ElectricalSettings, Field, RatingValue, Ratings, AMPACITY_TABLE, ELECTRICAL_DATA_FORMAT};

/// 部品DBから写した値を持つシンボルの属性 ([`Ratings`]のJSON)。
pub const PART_RATINGS_ATTR: &str = "part_ratings";

/// コイルが動作するとみなす電圧の、定格に対する割合の既定値。規格で確かめた値ではなく、このアプリの既定。
pub const DEFAULT_PICKUP_RATIO: f64 = 0.85;
/// コイルが復帰するとみなす電圧の、定格に対する割合の既定値 (設計の値。規格で確かめた値ではない)。
pub const DEFAULT_DROPOUT_RATIO: f64 = 0.1;

/// 入力の形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 単位の文字 (空は単位なし)。
    Number(&'static str),
    /// kA で持つ電流。
    KiloAmpere,
    /// 0〜1 の割合を % で入力する。
    Percent,
    Choice(&'static [&'static str]),
    Text,
}

const SYSTEMS: &[&str] = &["dc", "ac1", "ac3"];

impl Field {
    pub fn kind(self) -> Kind {
        use Field::*;
        match self {
            System | CoilSystem => Kind::Choice(SYSTEMS),
            Duty => Kind::Choice(&["continuous", "intermittent"]),
            ProtectiveKind => Kind::Choice(&["fuse", "mccb", "mcb", "elcb", "thermal"]),
            Curve => Kind::Text,
            RatedA | CoilA | ContactA | IMaxA | IOutA | ILimitA => Kind::Number("A"),
            RatedV | VMin | CoilV | NominalV | VOut | VInMin | VInMax | PrimaryV | SecondaryV => Kind::Number("V"),
            RatedW => Kind::Number("W"),
            RatedVa => Kind::Number("VA"),
            RIntOhm | ResistanceOhm => Kind::Number("Ω"),
            FrequencyHz => Kind::Number("Hz"),
            PickupRatio | DropoutRatio => Kind::Percent,
            BreakingKa | ShortCircuitKa => Kind::KiloAmpere,
            Poles | PowerFactor | Eta | ImpedancePct => Kind::Number(""),
        }
    }

    /// 属性・JSONの名前。
    pub fn name(self) -> String {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(s)) => s,
            _ => unreachable!("項目名は文字列"),
        }
    }
}

/// 部品の電気の役割。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Coil,
    Protective,
    Source,
    Converter,
    Transformer,
    Load,
    Passive,
    Contact,
}

/// シンボルの役割。電気特性のない部品 (端子・コネクタなど) は None。
pub fn role_of(def: &SymbolDef) -> Option<Role> {
    match relay_role(&def.id) {
        Some(RelayRole::Coil) => return Some(Role::Coil),
        Some(_) => return Some(Role::Contact),
        None => {}
    }
    if def.id == "transformer" {
        return Some(Role::Transformer);
    }
    if def.id == "resistor" {
        return Some(Role::Passive);
    }
    if def.id == "ac_source" || def.id == "ac3_source" {
        return Some(Role::Source);
    }
    if def.id == "rectifier_bridge" {
        return Some(Role::Converter);
    }
    if def.sim.is_none() && def.category == "protection" {
        return Some(Role::Protective);
    }
    match crate::spice::effective_role(def)? {
        SimRole::Source => Some(Role::Source),
        SimRole::Converter => Some(Role::Converter),
        SimRole::Fuse => Some(Role::Protective),
        SimRole::Load => Some(Role::Load),
        SimRole::Conductor if def.category == "protection" => Some(Role::Protective),
        SimRole::Conductor if def.category == "switch" || def.category == "relay" => Some(Role::Contact),
        SimRole::Conductor | SimRole::None => None,
    }
}

/// 役割の項目。前の4つまでを出し、残りは「詳細」。
pub fn fields(role: Role, values: &Ratings) -> (Vec<Field>, Vec<Field>) {
    use Field::*;
    match role {
        Role::Coil => (vec![CoilV, CoilSystem, CoilA, ContactA], vec![PickupRatio, DropoutRatio]),
        Role::Contact => (vec![ContactA], vec![]),
        Role::Protective => (vec![ProtectiveKind, RatedA, Poles, BreakingKa], vec![Curve]),
        Role::Load if values.contains_key(&RatedW) && !values.contains_key(&RatedA) => {
            (vec![System, RatedV, RatedW, PowerFactor], vec![VMin, Duty])
        }
        Role::Load => {
            let mut detail = vec![VMin, Duty];
            if values.contains_key(&PowerFactor) {
                detail.insert(0, PowerFactor);
            }
            (vec![System, RatedV, RatedA, RatedW], detail)
        }
        Role::Converter => (vec![VOut, IOutA], vec![VInMin, VInMax, ILimitA, Eta]),
        Role::Source => (vec![System, NominalV, FrequencyHz, ShortCircuitKa], vec![RIntOhm, IMaxA]),
        Role::Transformer => (vec![PrimaryV, SecondaryV, RatedVa], vec![ImpedancePct]),
        Role::Passive => (vec![ResistanceOhm], vec![]),
    }
}

/// 回路計算と検証が読む属性の名前。None の項目は、計算ではまだ使わない。
pub fn check_attr(role: Role, field: Field) -> Option<&'static str> {
    use Field::*;
    Some(match (role, field) {
        (Role::Coil, CoilA) | (Role::Load, RatedA) => "current_a",
        (Role::Protective, RatedA) => "rating_a",
        (Role::Source, NominalV) => "voltage",
        (Role::Source, System) => "system",
        (Role::Source, RIntOhm) => "r_int_ohm",
        (Role::Source, IMaxA) => "i_max_a",
        (Role::Load, VMin) => "v_min",
        (Role::Converter, VOut) => "v_out",
        (Role::Converter, IOutA) => "i_out_a",
        (Role::Converter, ILimitA) => "i_limit_a",
        (Role::Converter, VInMin) => "v_in_min",
        (Role::Converter, Eta) => "eta",
        (Role::Coil, CoilV) => "coil_v",
        (Role::Coil, CoilSystem) => "coil_system",
        (Role::Coil, PickupRatio) => "pickup_ratio",
        (Role::Coil, DropoutRatio) => "dropout_ratio",
        (Role::Transformer, PrimaryV) => "primary_v",
        (Role::Transformer, SecondaryV) => "secondary_v",
        _ => return None,
    })
}

/// 属性 `attr` の代わりに書ける、型付きの項目の名前 (`--set M1.rated_a=500mA`、マクロが持つ属性)。
pub fn attr_aliases(attr: &str) -> &'static [&'static str] {
    match attr {
        "current_a" => &["rated_a", "coil_a"],
        "rating_a" => &["rated_a"],
        "voltage" => &["nominal_v"],
        _ => &[],
    }
}

/// 入力の文字を読めない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InputError {
    /// 形が違う (「3P 20A」など)。
    Format,
    /// 単位が違う。
    Unit,
    /// 使えない範囲の値。
    Range,
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            InputError::Format => "数値の形式で入力してください",
            InputError::Unit => "単位が合いません",
            InputError::Range => "使える範囲の値を入力してください",
        })
    }
}

/// 入力欄の文字を読む。数値に接頭語と単位を付けた形だけを受け付け、推測はしない。
pub fn parse_input(field: Field, value: &RatingValue) -> Result<RatingValue, InputError> {
    let kind = field.kind();
    let text = match (value, kind) {
        (RatingValue::Number(_), Kind::Choice(_)) => return Err(InputError::Format),
        (RatingValue::Number(n), Kind::Text) => return Ok(RatingValue::Text(n.to_string())),
        (RatingValue::Number(n), _) => return in_range(field, *n),
        (RatingValue::Text(t), _) => t.trim(),
    };
    if text.is_empty() {
        return Err(InputError::Format);
    }
    match kind {
        Kind::Choice(options) => {
            if options.contains(&text) {
                Ok(RatingValue::Text(text.into()))
            } else {
                Err(InputError::Format)
            }
        }
        Kind::Text => Ok(RatingValue::Text(text.into())),
        _ => {
            let chars: String = normalize(text).into_iter().collect();
            let digits = chars.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(chars.len());
            let number: f64 = chars[..digits].parse().map_err(|_| InputError::Format)?;
            let suffix = chars[digits..].trim();
            let scaled = match kind {
                Kind::Percent => match suffix {
                    "" | "%" => number / 100.0,
                    _ => return Err(InputError::Unit),
                },
                Kind::Number(unit) => match suffix {
                    "" => number,
                    _ => number * scale_of(suffix, unit)?,
                },
                Kind::KiloAmpere => match suffix {
                    "" => number,
                    _ => number * scale_of(suffix, "A")? / 1000.0,
                },
                Kind::Choice(_) | Kind::Text => unreachable!(),
            };
            in_range(field, scaled)
        }
    }
}

/// 接頭語つきの単位の倍率。`suffix`が`unit`でなければエラー。
fn scale_of(suffix: &str, unit: &str) -> Result<f64, InputError> {
    const UNITS: &[&str] = &["VA", "ohm", "Ω", "R", "Hz", "A", "V", "W"];
    const PREFIXES: &[(&str, f64)] = &[("", 1.0), ("p", 1e-12), ("n", 1e-9), ("u", 1e-6), ("m", 1e-3), ("k", 1e3), ("M", 1e6), ("G", 1e9)];
    let same = |written: &str| written == unit || (unit == "Ω" && ["ohm", "R"].contains(&written));
    for (prefix, scale) in PREFIXES {
        let Some(rest) = suffix.strip_prefix(prefix) else { continue };
        if same(rest) {
            // M は m (ミリ) の誤記が多いので、抵抗と周波数だけで認める
            return if *prefix == "M" && !["Ω", "Hz"].contains(&unit) { Err(InputError::Format) } else { Ok(*scale) };
        }
    }
    let other = PREFIXES.iter().any(|(p, _)| suffix.strip_prefix(p).is_some_and(|rest| UNITS.contains(&rest)));
    Err(if other { InputError::Unit } else { InputError::Format })
}

fn in_range(field: Field, n: f64) -> Result<RatingValue, InputError> {
    let ok = n.is_finite()
        && match field {
            Field::Eta | Field::PowerFactor | Field::PickupRatio | Field::DropoutRatio => n > 0.0 && n <= 1.0,
            Field::Poles => n >= 1.0 && n.fract() == 0.0,
            _ => n >= 0.0,
        };
    if ok {
        Ok(RatingValue::Number(n))
    } else {
        Err(InputError::Range)
    }
}

/// 表示する文字 (単位つき)。選択肢はそのままの名前 (画面が訳す)。
pub fn format_value(field: Field, value: &RatingValue) -> String {
    let n = match value {
        RatingValue::Text(t) => return t.clone(),
        RatingValue::Number(n) => *n,
    };
    let plain = |v: f64| format!("{}", (v * 1e6).round() / 1e6);
    match field.kind() {
        Kind::Percent => format!("{} %", plain(n * 100.0)),
        Kind::KiloAmpere => format!("{} kA", plain(n)),
        Kind::Number("") => plain(n),
        Kind::Number(unit) => match n.abs() {
            a if a >= 1000.0 => format!("{} k{unit}", plain(n / 1000.0)),
            a if a > 0.0 && a < 1.0 => format!("{} m{unit}", plain(n * 1000.0)),
            _ => format!("{} {unit}", plain(n)),
        },
        Kind::Choice(_) | Kind::Text => plain(n),
    }
}

/// 属性 `attr` の代わりの名前も含めた、項目の属性の名前。計算 ([`crate::spice::DeckOptions::attr`]) と同じ順。
fn attr_names(role: Role, field: Field) -> Vec<String> {
    let key = check_attr(role, field);
    let aliases = key.map(attr_aliases).unwrap_or_default();
    let mut out: Vec<String> = key.into_iter().chain(aliases.iter().copied()).map(str::to_string).collect();
    if !out.contains(&field.name()) {
        out.push(field.name());
    }
    out
}

/// メッセージで示す、属性 `key` の「電気特性」の項目の名前 (画面の表示名と同じ)。項目がなければ None。
pub(crate) fn attr_label(def: &SymbolDef, key: &str) -> Option<crate::lang::Text> {
    let role = role_of(def)?;
    let field = *ALL_FIELDS.iter().find(|f| check_attr(role, **f) == Some(key))?;
    let (ja, en) = match field {
        Field::System => ("電源の種類", "Supply type"),
        Field::RatedA => ("定格電流", "Rated current"),
        Field::VMin => ("最低動作電圧", "Minimum operating voltage"),
        Field::CoilA => ("コイル電流", "Coil current"),
        Field::CoilV => ("コイル電圧", "Coil voltage"),
        Field::CoilSystem => ("コイルの種類", "Coil type"),
        Field::PickupRatio => ("動作電圧", "Pick-up voltage"),
        Field::DropoutRatio => ("復帰電圧", "Drop-out voltage"),
        Field::NominalV => ("電圧", "Voltage"),
        Field::RIntOhm => ("内部抵抗", "Internal resistance"),
        Field::IMaxA => ("最大電流", "Maximum current"),
        Field::VOut => ("出力電圧", "Output voltage"),
        Field::IOutA => ("定格出力電流", "Rated output current"),
        Field::VInMin => ("入力電圧の下限", "Minimum input voltage"),
        Field::ILimitA => ("出力電流の制限値", "Output current limit"),
        Field::Eta => ("効率", "Efficiency"),
        _ => return None,
    };
    Some(crate::lang::Text::new(ja, en))
}

/// 属性へ書く文字 (基本単位の数だけ)。
fn attr_text(value: &RatingValue) -> String {
    match value {
        RatingValue::Number(n) => format!("{n}"),
        RatingValue::Text(t) => t.clone(),
    }
}

/// 複製のために属性へ書く文字。読み戻して同じ値になる書き方にする (表示用の丸めを持ち込まない)。
fn carried_text(field: Field, value: &RatingValue) -> String {
    let shown = format_value(field, value);
    if read_old(field, &shown).as_ref() == Some(value) {
        return shown;
    }
    match (field.kind(), value) {
        (Kind::Number(unit), RatingValue::Number(n)) => format!("{n} {unit}").trim().to_string(),
        _ => attr_text(value),
    }
}

/// シンボルの部品DBの値。読み取れない項目だけを除く。
pub fn part_values(s: &SymbolInstance) -> Ratings {
    let Some(json) = s.attrs.get(PART_RATINGS_ATTR) else { return Ratings::new() };
    let raw: BTreeMap<String, serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    raw.into_iter()
        .filter_map(|(name, value)| {
            let field: Field = serde_json::from_value(serde_json::Value::String(name)).ok()?;
            let value: RatingValue = serde_json::from_value(value).ok()?;
            Some((field, parse_input(field, &value).ok()?))
        })
        .collect()
}

/// 機器ごとの部品DBの値 (機器を描くシンボルの`part_ratings`を合わせたもの)。
fn device_part_values(project: &Project) -> BTreeMap<DeviceId, Ratings> {
    let mut out: BTreeMap<DeviceId, Ratings> = BTreeMap::new();
    for sheet in project.real_sheets() {
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(id) = s.device else { continue };
            let merged = out.entry(id).or_default();
            for (k, v) in part_values(s) {
                merged.entry(k).or_insert(v);
            }
        }
    }
    out
}

/// 属性 `key` (型付きの名前を含む) が書かれているか。
fn has_attr(s: &SymbolInstance, key: &str) -> bool {
    std::iter::once(&key).chain(attr_aliases(key)).any(|k| s.attrs.get(*k).is_some_and(|v| !v.trim().is_empty()))
}

/// 部品ごとの定格 (配置した部品DBの値に、機器の入力値を重ねたもの)。交流の計算が属性に写さない項目も読む。
pub(crate) fn symbol_ratings(project: &Project) -> BTreeMap<EntityId, Ratings> {
    let parts = device_part_values(project);
    let mut out = BTreeMap::new();
    for e in project.real_sheets().flat_map(|s| s.entities.values()) {
        let Entity::Symbol(s) = e else { continue };
        let mut values = part_values(s);
        if let Some(id) = s.device {
            values.extend(parts.get(&id).cloned().unwrap_or_default());
        }
        values.extend(s.device.and_then(|id| project.devices.get(&id)).map(|d| d.electrical.clone()).unwrap_or_default());
        out.insert(s.id, values);
    }
    out
}

/// 回路計算と検証に渡すシート。機器の入力値と部品DBの値を、書かれていない属性に写し、
/// プロジェクトの電気設定を添える。
pub fn resolved_sheet<'a>(project: &Project, sheet: &'a Sheet) -> Cow<'a, Sheet> {
    let parts = device_part_values(project);
    let mut out = sheet.clone();
    out.electrical = project.electrical.clone();
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let defs = DefIndex::new(&defs);
    let mut changed = out.electrical != ElectricalSettings::default();
    for e in out.entities.values_mut() {
        let Entity::Symbol(s) = e else { continue };
        let Some(role) = defs.get(s).and_then(|d| role_of(&d)) else { continue };
        let device = s.device.and_then(|id| project.devices.get(&id));
        let mut values = part_values(s);
        if let Some(id) = s.device {
            values.extend(parts.get(&id).cloned().unwrap_or_default());
        }
        values.extend(device.map(|d| d.electrical.clone()).unwrap_or_default());
        let mut add = Vec::new();
        for (field, value) in &values {
            if let Some(key) = check_attr(role, *field) {
                if !has_attr(s, key) {
                    add.push((key, attr_text(value)));
                }
            }
        }
        // 直流の負荷で電流がなく、消費電力と電圧があれば、その割り算を電流にする
        if role == Role::Load && !has_attr(s, "current_a") && !add.iter().any(|a| a.0 == "current_a") {
            let number = |f| match values.get(&f) {
                Some(RatingValue::Number(n)) => Some(*n),
                _ => None,
            };
            let ac = matches!(values.get(&Field::System), Some(RatingValue::Text(t)) if t != "dc");
            let (watts, volts) = (number(Field::RatedW), number(Field::RatedV));
            // 片方だけの入力は、値の欄のもう片方と合わせる。値の欄だけのときは、値の欄の読み取りにまかせる
            let from_value = |field| match value_field(role, field, s) {
                Some(Ok(RatingValue::Number(n))) => Some(n),
                _ => None,
            };
            let typed = watts.is_some() || (volts.is_some() && from_value(Field::RatedA).is_none());
            let watts = watts.or_else(|| from_value(Field::RatedW));
            let volts = volts.or_else(|| from_value(Field::RatedV)).filter(|v| *v > 0.0);
            if let (true, false, Some(w), Some(v)) = (typed, ac, watts, volts) {
                add.push(("current_a", format!("{}", w / v)));
            }
        }
        for (key, text) in add {
            s.attrs.insert(key.into(), text);
            changed = true;
        }
    }
    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(sheet)
    }
}

/// 許容電流の表の1行。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct AmpacityRow {
    pub sq: f64,
    pub amps: f64,
}

/// 電気の設定の画面が表示する値: 許容電流の表と、設定の初期値。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ElectricalReference {
    pub ampacity: Vec<AmpacityRow>,
    pub defaults: ElectricalSettings,
}

pub fn reference() -> ElectricalReference {
    ElectricalReference {
        ampacity: crate::rating::ampacity_rows().iter().map(|&(sq, amps)| AmpacityRow { sq, amps }).collect(),
        defaults: ElectricalSettings::default(),
    }
}

impl ElectricalSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.ampacity_table != AMPACITY_TABLE {
            return Err(format!("許容電流の表「{}」はありません", self.ampacity_table));
        }
        let positive = |v: f64| v.is_finite() && v > 0.0;
        if !(positive(self.reduction_factor) && self.reduction_factor <= 1.0) {
            return Err("低減係数は 0 より大きく 1 以下で指定してください".into());
        }
        if !(positive(self.voltage_drop_percent) && self.voltage_drop_percent <= 100.0) {
            return Err("電圧降下の限度は 0 より大きく 100 以下の%で指定してください".into());
        }
        if !positive(self.default_source_voltage) {
            return Err("既定の電源電圧は 0 より大きい値を指定してください".into());
        }
        Ok(())
    }
}

/// 値の出所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValueSource {
    Part,
    Input,
    Unset,
    Default,
}

#[derive(Debug, Clone, PartialEq, Serialize, schemars::JsonSchema)]
pub struct FieldView {
    pub field: Field,
    /// "number" / "choice" / "text"。
    pub control: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<&'static str>,
    /// 表示する文字 (単位つき)。値がなければ空。
    pub text: String,
    pub source: ValueSource,
    /// 部品DBの値と違う値を入力しているときの、部品DBの値。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part_text: Option<String>,
    /// 読み取れずに残っている元の文字。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_text: Option<String>,
    /// 下書きの文字を読めない理由。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<InputError>,
    pub detail: bool,
    /// 複数選択で値が違う。
    pub mixed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, schemars::JsonSchema)]
pub struct ElectricalView {
    pub role: Role,
    /// 値を書き込む機器。
    pub devices: Vec<DeviceId>,
    pub fields: Vec<FieldView>,
}

/// 選択したシンボルの電気特性。役割のない部品、機器のない部品 (参照記号が空) や、役割の違う部品を
/// まとめて選んだときは None。`drafts` は入力中の文字で、読めないものに `error` が付く。
pub fn view(project: &Project, sheet_id: SheetId, ids: &[EntityId], drafts: &BTreeMap<Field, String>) -> Option<ElectricalView> {
    let sheet = project.sheet(sheet_id)?;
    let defs = crate::symbol::sheet_symbol_defs(sheet);
    let defs = DefIndex::new(&defs);
    let mut devices = Vec::new();
    for id in ids {
        let Some(Entity::Symbol(s)) = sheet.entities.get(id) else { return None };
        let device = s.device?;
        if !devices.contains(&device) {
            devices.push(device);
        }
    }
    let parts = device_part_values(project);
    let mut per_device = Vec::new();
    for id in &devices {
        per_device.push(device_view(project, &defs, parts.get(id), *id)?);
    }
    let (role, mut fields) = per_device.first()?.clone();
    if per_device.iter().any(|d| d.0 != role) {
        return None;
    }
    for (_, other) in &per_device[1..] {
        fields.retain(|f| other.iter().any(|o| o.field == f.field));
        for f in &mut fields {
            let o = other.iter().find(|o| o.field == f.field).expect("直前に残した項目");
            f.mixed |= o.text != f.text;
            if o.source != f.source || f.mixed {
                f.part_text = None;
            }
        }
    }
    if devices.len() > 1 {
        fields.retain(|f| !f.detail);
    }
    // 違う値の代表として、最初の部品の値を見せない
    for f in fields.iter_mut().filter(|f| f.mixed) {
        f.text.clear();
        f.old_text = None;
    }
    for f in &mut fields {
        if let Some(draft) = drafts.get(&f.field).filter(|d| !d.trim().is_empty()) {
            f.error = parse_input(f.field, &RatingValue::Text(draft.clone())).err();
        }
    }
    Some(ElectricalView { role, devices, fields })
}

fn device_view(
    project: &Project,
    defs: &DefIndex,
    part: Option<&Ratings>,
    id: DeviceId,
) -> Option<(Role, Vec<FieldView>)> {
    let symbols: Vec<(&SymbolInstance, Role)> = project
        .real_sheets()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Symbol(s) if s.device == Some(id) => Some(s),
            _ => None,
        })
        .filter_map(|s| {
            let role = match defs.get(s) {
                Some(def) => role_of(&def),
                None => crate::symbol::resolve_symbol(&s.symbol_id).and_then(|d| role_of(&d)),
            };
            role.map(|r| (s, r))
        })
        .collect();
    let role = symbols.iter().map(|(_, r)| *r).min()?;
    let device = project.devices.get(&id)?;
    let part = part.cloned().unwrap_or_default();

    let mut effective = part.clone();
    effective.extend(device.electrical.clone());
    let (main, detail) = fields(role, &effective);
    let mut out = Vec::new();
    for (field, is_detail) in main.iter().map(|f| (*f, false)).chain(detail.iter().map(|f| (*f, true))) {
        // 属性 (以前からの書き方) が一番強い。値の欄は、部品DBの値もないときに使う
        let keys = attr_names(role, field);
        let written = symbols
            .iter()
            .filter(|(_, r)| *r == role)
            .find_map(|(s, _)| keys.iter().find_map(|k| s.attrs.get(k).map(|v| v.trim()).filter(|v| !v.is_empty())));
        let typed = device.electrical.get(&field);
        let part_value = part.get(&field);
        let mut text = String::new();
        let mut source = ValueSource::Unset;
        let mut old_text = None;
        if let Some(raw) = written {
            source = ValueSource::Input;
            match read_old(field, raw) {
                Some(v) => text = format_value(field, &v),
                None => old_text = Some(raw.to_string()),
            }
        } else if let Some(v) = typed {
            (text, source) = (format_value(field, v), ValueSource::Input);
        } else if let Some(v) = part_value {
            (text, source) = (format_value(field, v), ValueSource::Part);
        } else if let Some(raw) = symbols.iter().filter(|(_, r)| *r == role).find_map(|(s, _)| value_field(role, field, s)) {
            match raw {
                Ok(v) => (text, source) = (format_value(field, &v), ValueSource::Input),
                // 数で始まる文字だけを、読めなかった定格として示す (型番は定格の書き損じではない)
                Err(raw) => old_text = Some(raw).filter(|t| normalize(t).first().is_some_and(char::is_ascii_digit)),
            }
        } else if let Some(ratio) = match field {
            Field::PickupRatio => Some(DEFAULT_PICKUP_RATIO),
            Field::DropoutRatio => Some(DEFAULT_DROPOUT_RATIO),
            _ => None,
        } {
            (text, source) = (format_value(field, &RatingValue::Number(ratio)), ValueSource::Default);
        } else if field == Field::ProtectiveKind && symbols.iter().any(|(s, _)| s.symbol_id == crate::device_table::OVERLOAD_HEATER_ID) {
            (text, source) = ("thermal".to_string(), ValueSource::Default);
        }
        if old_text.is_some() {
            source = ValueSource::Unset;
        }
        let part_text = part_value.map(|v| format_value(field, v)).filter(|p| source == ValueSource::Input && *p != text);
        let (control, options) = match field.kind() {
            Kind::Choice(options) => ("choice", options.to_vec()),
            Kind::Text => ("text", Vec::new()),
            _ => ("number", Vec::new()),
        };
        out.push(FieldView { field, control, options, text, source, part_text, old_text, error: None, detail: is_detail, mixed: false });
    }
    Some((role, out))
}

/// 属性の文字を、検査と同じ読み方で読む。
fn read_old(field: Field, raw: &str) -> Option<RatingValue> {
    let value = match field.kind() {
        Kind::Number(unit) => {
            let unit = match unit {
                "A" => Unit::Ampere,
                "V" => Unit::Volt,
                "W" | "VA" => Unit::Watt,
                "Ω" => Unit::Ohm,
                "" => Unit::Ratio,
                _ => return parse_input(field, &RatingValue::Text(raw.into())).ok(),
            };
            let read = if field == Field::RatedA { crate::rating::rated_current(raw) } else { parse_quantity(raw, unit) };
            RatingValue::Number(read.ok()?)
        }
        // 属性の割合は 0.85 と 85% のどちらでも書ける (検査と同じ)
        Kind::Percent => RatingValue::Number(crate::rating::parse_share(raw).ok()?),
        _ => return parse_input(field, &RatingValue::Text(raw.into())).ok(),
    };
    match value {
        RatingValue::Number(n) => in_range(field, n).ok(),
        text => Some(text),
    }
}

/// 値の欄から読む定格。欄を使わない項目は None、書かれていて読めなければ Err(元の文字)。
fn value_field(role: Role, field: Field, s: &SymbolInstance) -> Option<Result<RatingValue, String>> {
    use crate::rating::{supply_voltage, SupplyKind};
    let value = s.value.trim();
    if value.is_empty() {
        return None;
    }
    let read = match (role, field) {
        (Role::Protective, Field::RatedA) => crate::rating::rated_current(value),
        (Role::Source, Field::NominalV) => supply_voltage(value, SupplyKind::Source),
        (Role::Converter, Field::VOut) => supply_voltage(value, SupplyKind::Converter),
        (Role::Load, Field::RatedA) => return crate::rating::written_current(value).ok().flatten().map(|a| Ok(RatingValue::Number(a))),
        // 値の欄の電力は、同じ欄の直流の電圧で割って電流にする
        (Role::Load, Field::RatedW) => return parse_quantity(value, Unit::Watt).ok().filter(|_| crate::rating::names_direct_power(value)).map(|w| Ok(RatingValue::Number(w))),
        (Role::Passive, Field::ResistanceOhm) => return resistance(value).map(|r| Ok(RatingValue::Number(r))),
        (Role::Coil, Field::CoilV) | (Role::Load, Field::RatedV) => {
            return crate::rating::direct_voltage(value).map(|v| Ok(RatingValue::Number(v)))
        }
        _ => return None,
    };
    Some(read.map(RatingValue::Number).map_err(|_| value.to_string()))
}

/// 抵抗器の値の欄の抵抗値。単位を省いた「10k」「1M」も読む。
fn resistance(value: &str) -> Option<f64> {
    let text: String = normalize(value).into_iter().collect();
    let full = if text.ends_with(['k', 'K', 'M']) { format!("{text}Ω") } else { text };
    parse_quantity(&full, Unit::Ohm).ok().filter(|r| *r >= 0.0)
}

/// 読み方が変わった値を移行の知らせに挙げる件数の上限。読み取れない値は全部挙げる。
const NOTED_VALUES: usize = 30;

/// 以前の版の読み方 (最初に出てくる数字の並び)。
fn first_number(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let rest = &text[start..];
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn differs(old: f64, new: f64) -> bool {
    (old - new).abs() > old.abs().max(new.abs()) * 1e-9
}

/// 版を上げるときの変換 ([`crate::io::MIGRATION_STEPS`])。読み取れる電気の属性を機器の電気特性へ移し、
/// 読み方の変わる値と読み取れない値を`notes`へ書く。
///
/// 移すのは、機器を描くシンボルのうちその属性を使うもの全部が同じ文字を持つときだけ。移せないものは属性のまま残り、
/// 検査は以前と同じ属性を読む。値の欄は部品の表示にも使うので移さず、読み方の変わるものだけを知らせる。
pub(crate) fn migrate(project: &mut Project, notes: &mut Vec<crate::conversion::Note>) -> crate::Result<()> {
    let mut review: BTreeSet<crate::lang::Text> = BTreeSet::new();
    let mut unreadable: BTreeSet<crate::lang::Text> = BTreeSet::new();
    let mut unknown_source: BTreeSet<String> = BTreeSet::new();
    // (機器, 属性) → その属性を使うシンボル。機器のないシンボルは移さず、知らせだけを作る
    let mut groups: BTreeMap<(DeviceId, Field), Vec<(usize, EntityId, &'static str, Option<String>)>> = BTreeMap::new();
    for (index, sheet) in project.sheets.iter().enumerate() {
        let defs = crate::symbol::sheet_symbol_defs(sheet);
        let defs = DefIndex::new(&defs);
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(role) = defs.get(s).and_then(|d| role_of(&d)) else { continue };
            let label = if s.reference.is_empty() { s.symbol_id.as_str() } else { s.reference.as_str() };
            let mut has_voltage_attr = false;
            let mut has_current_attr = false;
            for field in ALL_FIELDS {
                let Some(key) = check_attr(role, *field) else { continue };
                if matches!(*field, Field::System | Field::CoilV | Field::CoilSystem | Field::PickupRatio | Field::DropoutRatio) {
                    continue;
                }
                let raw = s.attrs.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()).map(str::to_string);
                has_voltage_attr |= raw.is_some() && matches!(*field, Field::NominalV | Field::VOut);
                has_current_attr |= raw.is_some() && matches!(*field, Field::RatedA | Field::CoilA);
                if let Some(raw) = &raw {
                    if matches!(*field, Field::NominalV | Field::VOut) && crate::rating::is_alternating(raw) {
                        unreadable.insert(alternating_note(label, raw));
                    } else {
                        review_text(label, key, *field, raw, &mut review, &mut unreadable);
                    }
                }
                if let Some(id) = s.device {
                    groups.entry((id, *field)).or_default().push((index, s.id, key, raw));
                }
            }
            if role == Role::Source && !has_voltage_attr && crate::rating::is_alternating(&s.value) {
                unreadable.insert(alternating_note(label, s.value.trim()));
                continue;
            }
            // 値の欄を定格として読む部品
            let used = match role {
                Role::Source if !has_voltage_attr => Some(Field::NominalV),
                Role::Converter if !has_voltage_attr => Some(Field::VOut),
                // ヒューズでない保護機器の定格は、検査で使わない
                Role::Protective if !has_current_attr && defs.get(s).is_some_and(|d| crate::spice::is_fuse(&d)) => Some(Field::RatedA),
                Role::Load if !has_current_attr => Some(Field::RatedA),
                _ => None,
            };
            if let Some(field) = used {
                match value_field(role, field, s) {
                    Some(Ok(RatingValue::Number(new))) => {
                        let value = s.value.trim();
                        if let Some(old) = first_number(value).filter(|old| differs(*old, new)) {
                            review.insert(crate::t!(
                                "{label}: 値「{value}」は、以前の版では {old}、この版では {} と読み取ります",
                                "{label}: the value \"{value}\" was read as {old} by the previous version and is read as {} by this version";
                                format_value(field, &RatingValue::Number(new))
                            ));
                        }
                    }
                    Some(Err(raw)) => {
                        unreadable.insert(crate::t!("{label}: 値「{raw}」を定格として読み取れません。関係する検査は「未評価」になります", "{label}: the value \"{raw}\" cannot be read as a rating. The related checks become \"not evaluated\""));
                    }
                    _ => {}
                }
            }
        }
    }
    for ((id, field), members) in groups {
        let Some(raw) = members.first().and_then(|m| m.3.clone()) else { continue };
        if members.iter().any(|m| m.3.as_deref() != Some(raw.as_str())) {
            continue;
        }
        // 交流の電圧は、相の数が分からないので数だけを移さない
        if matches!(field, Field::NominalV | Field::VOut) && crate::rating::is_alternating(&raw) {
            continue;
        }
        let Some(value) = read_old(field, &raw) else { continue };
        let Some(device) = project.devices.get_mut(&id) else { continue };
        if device.electrical.contains_key(&field) {
            continue;
        }
        device.electrical.insert(field, value);
        let tag = device.tag.product.clone();
        for (sheet, entity, key, _) in members {
            let Some(Entity::Symbol(s)) = project.sheets[sheet].entities.get_mut(&entity) else { continue };
            s.attrs.remove(key);
            // 部品DBから配置した部品は、以前の版も定格電流だけを属性へ書いた。入力した値と区別する記録はない
            if matches!(field, Field::RatedA | Field::CoilA) && !s.value.trim().is_empty() {
                unknown_source.insert(tag.clone());
            }
        }
    }
    use crate::conversion::Note;
    if !unknown_source.is_empty() {
        let names = unknown_source.into_iter().collect::<Vec<_>>();
        notes.push(Note::check(crate::lang::Text::new(
            format!("{}: 定格電流が部品DBの値か入力した値かを区別できないため、「入力」の値として残します。型番を変更しても変わらないため、変更したときは値を確認してください", names.join("、")),
            format!("{}: it cannot be told whether the rated current came from the parts database or was typed in, so it is kept as an \"Entered\" value. It does not change when you change the part number, so check the value when you do", names.join(", ")),
        )));
    }
    notes.extend(unreadable.into_iter().map(Note::check));
    let more = review.len().saturating_sub(NOTED_VALUES);
    notes.extend(review.into_iter().take(NOTED_VALUES).map(Note::changed));
    if more > 0 {
        notes.push(Note::check(crate::t!("電気特性の確認が必要な値が、ほかに {more} 件あります。図面の検証で確認してください", "Electrical rating values that also need checking: {more}. Check them with drawing verification")));
    }
    Ok(())
}

fn alternating_note(label: &str, raw: &str) -> crate::lang::Text {
    crate::t!("{label}: 電圧「{raw}」は交流のため、この版では直流として計算しません。この電源がある回路は「未評価」になります", "{label}: the voltage \"{raw}\" is AC, so this version does not calculate it as DC. Circuits with this supply become \"not evaluated\"")
}

fn review_text(
    label: &str,
    key: &str,
    field: Field,
    raw: &str,
    review: &mut BTreeSet<crate::lang::Text>,
    unreadable: &mut BTreeSet<crate::lang::Text>,
) {
    match read_old(field, raw) {
        Some(RatingValue::Number(new)) => {
            if let Some(old) = first_number(raw).filter(|old| differs(*old, new)) {
                review.insert(crate::t!(
                    "{label}: 属性 {key}「{raw}」は、以前の版では {old}、この版では {} と読み取ります",
                    "{label}: attribute {key} \"{raw}\" was read as {old} by the previous version and is read as {} by this version";
                    format_value(field, &RatingValue::Number(new))
                ));
            }
        }
        Some(_) => {}
        None => {
            unreadable.insert(crate::t!("{label}: 属性 {key}「{raw}」を読み取れません。値は残し、関係する検査は「未評価」になります", "{label}: attribute {key} \"{raw}\" cannot be read. The value is kept and the related checks become \"not evaluated\""));
        }
    }
}

const ALL_FIELDS: &[Field] = &[
    Field::System, Field::RatedA, Field::VMin, Field::CoilA, Field::CoilV, Field::CoilSystem, Field::PickupRatio,
    Field::DropoutRatio, Field::NominalV, Field::RIntOhm, Field::IMaxA, Field::VOut, Field::IOutA, Field::VInMin, Field::ILimitA, Field::Eta,
];

/// 機器を引き継がない複製 (マクロ、コピー) のために、入力した値をシンボルの属性へ写す。属性があればそちらが先。
pub(crate) fn carry_inputs(project: &Project, entity: &mut Entity) {
    let Entity::Symbol(s) = entity else { return };
    let Some(device) = s.device.and_then(|id| project.devices.get(&id)) else { return };
    let Some(role) = crate::symbol::resolve_symbol(&s.symbol_id).and_then(|d| role_of(&d)) else { return };
    let (main, detail) = fields(role, &device.electrical);
    for field in main.into_iter().chain(detail) {
        let Some(value) = device.electrical.get(&field) else { continue };
        let names = attr_names(role, field);
        if !names.iter().any(|k| s.attrs.get(k).is_some_and(|v| !v.trim().is_empty())) {
            s.attrs.insert(names[0].clone(), carried_text(field, value));
        }
    }
}

/// 別の参照記号になったシンボル `s` が持って行く、元の機器の入力値 (そのシンボルの役割の項目だけ)。
pub(crate) fn inputs_for(s: &SymbolInstance, inputs: &Ratings) -> Ratings {
    if inputs.is_empty() {
        return Ratings::new();
    }
    let Some(role) = crate::symbol::resolve_symbol(&s.symbol_id).and_then(|d| role_of(&d)) else { return Ratings::new() };
    let (main, detail) = fields(role, inputs);
    main.into_iter().chain(detail).filter_map(|f| Some((f, inputs.get(&f)?.clone()))).collect()
}

/// 接点だけのシンボルか (リレーの値を持って行かせない)。
pub(crate) fn is_contact(s: &SymbolInstance) -> bool {
    crate::symbol::resolve_symbol(&s.symbol_id).and_then(|d| role_of(&d)) == Some(Role::Contact)
}

/// 機器の電気特性を書き換える前後で、同じ項目を指す属性 (以前からの書き方) を取り除いたシンボル。
/// 属性が残ると入力値より優先されてしまうため。
pub(crate) fn without_shadowing_attrs(project: &Project, id: DeviceId, changed: &BTreeSet<Field>) -> Vec<(SheetId, SymbolInstance)> {
    let mut out = Vec::new();
    for sheet in &project.sheets {
        let defs = crate::symbol::sheet_symbol_defs(sheet);
        let defs = DefIndex::new(&defs);
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            if s.device != Some(id) {
                continue;
            }
            let Some(role) = defs.get(s).and_then(|d| role_of(&d)) else { continue };
            let mut next = s.clone();
            for field in changed {
                for name in attr_names(role, *field) {
                    next.attrs.remove(&name);
                }
            }
            if next.attrs != s.attrs {
                out.push((sheet.id, next));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "electrical_tests.rs"]
mod tests;
