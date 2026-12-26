//! ブロックシンボルの保存される仕様: 属性のキー、ピン表の型、読み取りと検査。
//!
//! ファイルの形 ([`crate::model`] の `port_block`) を決めるのに要るのでモデル層に置く。
//! 形を作るのは [`crate::block`]、コネクタの絵を描くのは [`crate::connector`] (どちらもここの名前を再公開する)。

use std::collections::BTreeMap;

use serde::Deserialize;

/// ブロックシンボルの`symbol_id`。
pub const BLOCK_SYMBOL_ID: &str = "block";
/// ピン表を持つ属性キー(JSON)。
pub const BLOCK_PINS_ATTR: &str = "block_pins";
/// 外形寸法を持つ属性キー(JSON `{"w":mm,"h":mm}`)。
pub const BLOCK_SIZE_ATTR: &str = "block_size";

/// ピン間隔を持つ属性キー (`"5"` か `"2.5"`。無ければ5)。
pub const BLOCK_PITCH_ATTR: &str = "block_pitch";
/// ピン番号を外形の外に描くか内に描くかを持つ属性キー (`"outside"` か `"inside"`。無ければ外)。
pub const BLOCK_NUMBERS_ATTR: &str = "block_numbers";
/// リード線 (外形からピン接続点までの線) を描くかを持つ属性キー (`"lead"` か `"none"`。無ければ描く)。
/// `"none"` はピンを外形の辺の上に置く: 配線が箱に直接つながる。番号を内側に描くブロックだけで使える。
pub const BLOCK_LEADS_ATTR: &str = "block_leads";
/// 参照記号・型番を外形の上に描くか中に描くかを持つ属性キー (`"above"` か `"inside"`。無ければ上)。
pub const BLOCK_CAPTION_ATTR: &str = "block_caption";
/// ピン名・見出し・ピン番号の文字の高さを持つ属性キー (mm、1.5〜5.0。無ければ [`BLOCK_PIN_TEXT_MM`])。
pub const BLOCK_PIN_TEXT_ATTR: &str = "block_pin_text";
/// 部分表示 (1つの機器を複数の図に分けて描くブロック) の印を持つ属性キー (`"1"` で部分表示。無ければ普通のブロック)。
pub const BLOCK_VIEW_ATTR: &str = "block_view";
/// 外に描く左右のピン番号の寄せ方の属性キー。`"edge"` なら番号の終わりを外形の辺から [`BLOCK_NUMBER_EDGE_GAP_MM`] 外に置き、
/// 文字は箱から離れる向きへ伸びる。無い・他の値なら今までどおりリードの中央 (断らない)。
pub const BLOCK_NUMBER_ALIGN_ATTR: &str = "block_number_align";
/// `block_number_align` = `"edge"` の番号の終わりと外形の辺のあいだ (mm)。
pub const BLOCK_NUMBER_EDGE_GAP_MM: f64 = 0.5;
/// `block_pin_text` の下限 (mm)。
pub const BLOCK_PIN_TEXT_MIN_MM: f64 = 1.5;
/// `block_pin_text` の上限 (mm)。
pub const BLOCK_PIN_TEXT_MAX_MM: f64 = 5.0;
/// 1つのすき間の行 (`{"gap": n}`) の最大の行数。
pub const BLOCK_GAP_MAX: u32 = 20;
/// 1つのブロックの行の最大数 (全辺の合計。ピン・見出し・すき間の行を数える)。
pub const BLOCK_ROW_MAX: usize = 400;
/// 細かいピン間隔 (mm)。グリッドと同じ。
pub const BLOCK_FINE_PITCH_MM: f64 = 2.5;
/// 細かい間隔のブロックの最小の外形 (mm、幅・高さとも)。
pub const BLOCK_FINE_MIN_MM: f64 = 5.0;
/// 番号を内側に描くとき、左右の番号のあいだに空けるすき間 (mm)。
pub const BLOCK_INSIDE_GAP_MM: f64 = 1.0;

/// ブロックのピン間隔。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockPitch {
    /// 5mm (これまでどおり)。
    #[default]
    Coarse,
    /// 2.5mm。
    Fine,
}

impl BlockPitch {
    /// ピン間隔 (mm)。
    pub fn mm(self) -> f64 {
        match self {
            BlockPitch::Coarse => BLOCK_PIN_PITCH_MM,
            BlockPitch::Fine => BLOCK_FINE_PITCH_MM,
        }
    }
    /// 外形寸法の刻み (mm)。
    pub fn size_step(self) -> f64 {
        match self {
            BlockPitch::Coarse => BLOCK_SIZE_STEP_MM,
            BlockPitch::Fine => BLOCK_FINE_PITCH_MM,
        }
    }
}

/// リード線の有無。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockLeads {
    /// 外形から [`BLOCK_LEAD_MM`] のリード線を描き、その先がピン接続点 (これまでどおり)。
    #[default]
    Lead,
    /// リード線なし。ピン接続点は外形の辺の上。
    None,
}

impl BlockLeads {
    /// 外形からピン接続点までの長さ (mm)。
    pub fn mm(self) -> f64 {
        match self {
            BlockLeads::Lead => BLOCK_LEAD_MM,
            BlockLeads::None => 0.0,
        }
    }
}

/// 参照記号・型番を描く場所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockCaption {
    /// 外形の上 (これまでどおり。上辺にピンがあれば左上の角)。
    #[default]
    Above,
    /// 外形の中央。
    Inside,
}

/// ピン番号を描く場所 (左右の辺)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockNumbers {
    /// 外形の外、リードの上 (これまでどおり)。
    #[default]
    Outside,
    /// 外形の内側、辺のすぐ内。ピン名は描かない。
    Inside,
}

/// 外に描く左右のピン番号の寄せ方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlockNumberAlign {
    /// リードの中央 (これまでどおり)。
    #[default]
    Centre,
    /// 番号の終わりを外形の辺から [`BLOCK_NUMBER_EDGE_GAP_MM`] 外に置く (文字は箱から離れる向きへ伸びる)。
    Edge,
}

/// ピンの並びピッチ (mm)。2.5mmグリッドの倍数。
pub const BLOCK_PIN_PITCH_MM: f64 = 5.0;
/// 外形からピン接続点までのリード長 (mm)。
pub const BLOCK_LEAD_MM: f64 = 2.5;
/// ピン番号・ピン名の文字高さ (mm)。
pub const BLOCK_PIN_TEXT_MM: f64 = 2.0;
/// 外形の内側にピン名を置くときの余白 (mm)。
pub const BLOCK_TEXT_PAD_MM: f64 = 1.5;
/// 外形寸法の刻み (mm)。半分にしても2.5mmグリッドに載るように5mm刻みで丸める。
pub const BLOCK_SIZE_STEP_MM: f64 = 5.0;
/// 外形の最小幅 (mm)。
pub const BLOCK_MIN_W_MM: f64 = 15.0;
/// 外形の最小高さ (mm)。
pub const BLOCK_MIN_H_MM: f64 = 10.0;
/// 1つのブロックに置けるピンの最大数(全辺の合計)。
pub const BLOCK_PIN_MAX: usize = 200;
/// 1本のピンが持てる接点の最大数。
pub const BLOCK_CONTACT_MAX: usize = 32;
/// 属性スロット(TAG/型番/機能/定格)の行送り (mm)。
pub const BLOCK_SLOT_PITCH_MM: f64 = 2.5;

/// ブロックの1ピン。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockPin {
    /// ピン番号(文字列。数字に限らず "A0" "VIN" など)。シンボル内で一意。空なら番号なしのピンで、
    /// ピン名 (`name`、ブロックの中で一意) がピンの鍵 (get_pins・ネットリスト・connect_pins) になる。
    /// すき間・見出しの行 (`gap` / `caption`) では使わない。
    #[serde(default)]
    pub no: String,
    /// ピン名(空可)。外形の内側に書く。
    #[serde(default)]
    pub name: String,
    /// ポートの接点 (例 `["VBUS","D-","D+","GND"]`)。空 = 普通のピン。描き方は変わらない。
    #[serde(default)]
    pub contacts: Vec<String>,
    /// 外形の辺に描くコネクタの形。`None` = 普通のピン (今までどおりに描く)。絵だけで、接点・ネットは変えない。
    #[serde(default)]
    pub connector: Option<ConnectorKind>,
    /// まとめて1つの本体に描くコネクタ (端子台・JST) の名前 (例 `"J3"`, `"TB1"`)。
    #[serde(default)]
    pub connector_ref: Option<String>,
    /// すき間の行 (`{"gap": n}`): その辺のピンの位置を n 行 (1〜20) 空ける。ピンではない。
    #[serde(default)]
    pub gap: Option<u32>,
    /// 見出しの行 (`{"caption": "文字"}`): その辺の1行を使い、箱の内側にピン名と同じ大きさの太字で書く。ピンではない。
    #[serde(default)]
    pub caption: Option<String>,
}

impl BlockPin {
    /// 普通のピンか (すき間・見出しの行ではない)。
    pub(crate) fn is_pin(&self) -> bool {
        self.gap.is_none() && self.caption.is_none()
    }

    /// この項目がその辺で使う行の数 (ピン・見出しは1、すき間は n)。
    pub(crate) fn rows(&self) -> usize {
        self.gap.map_or(1, |n| n as usize)
    }

    /// 番号があるか (前後の空白を除いて空でない)。
    pub(crate) fn numbered(&self) -> bool {
        !self.no.trim().is_empty()
    }

    /// ピンの鍵: 番号 (前後の空白を除く)。番号が無ければピン名 (同じく)。
    pub(crate) fn key(&self) -> &str {
        if self.numbered() { self.no.trim() } else { self.name.trim() }
    }
}

/// ブロックのピン配置(辺ごと)。各辺は上→下 / 左→右の順。
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockPins {
    #[serde(default)]
    pub left: Vec<BlockPin>,
    #[serde(default)]
    pub right: Vec<BlockPin>,
    #[serde(default)]
    pub top: Vec<BlockPin>,
    #[serde(default)]
    pub bottom: Vec<BlockPin>,
}

/// ブロックの外形寸法 (mm)。
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockSize {
    pub w: f64,
    pub h: f64,
}

/// 属性から読み取ったブロックの仕様。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BlockSpec {
    pub pins: BlockPins,
    /// 明示指定の外形寸法(ピン間隔の刻みへ切り上げ済み: 5mm間隔は5mm刻み、2.5mm間隔は2.5mm刻み)。未指定なら`None`。
    pub size: Option<BlockSize>,
    /// ピン間隔。
    pub pitch: BlockPitch,
    /// ピン番号を描く場所。
    pub numbers: BlockNumbers,
    /// 参照記号・型番を描く場所。
    pub caption: BlockCaption,
    /// リード線の有無。
    pub leads: BlockLeads,
    /// ピン名・見出し・番号の文字の高さ (mm)。属性が無ければ`None` (今までの [`BLOCK_PIN_TEXT_MM`])。
    pub pin_text: Option<f64>,
    /// 外に描く左右のピン番号の寄せ方 (`block_number_align`)。
    pub number_align: BlockNumberAlign,
}

impl BlockSpec {
    /// ピン名・見出し・番号の文字の高さ (mm)。
    pub fn text_height(&self) -> f64 {
        self.pin_text.unwrap_or(BLOCK_PIN_TEXT_MM)
    }

    /// どれかのピンが接点を持つか (ファイルでは種類 `port_block` で書く。[`crate::model::EntityRepr`])。
    pub fn has_contacts(&self) -> bool {
        self.pins.all().any(|p| !p.contacts.is_empty())
    }

    /// どれかのピンがコネクタの絵を持つか (外形を線分で描き、ファイルでは種類 `port_block` で書く)。
    pub fn has_connectors(&self) -> bool {
        self.pins.all().any(|p| p.connector.is_some())
    }
}

impl BlockPins {
    /// 全辺のピンを (辺, ピン) の順に列挙する。
    pub(crate) fn all(&self) -> impl Iterator<Item = &BlockPin> {
        self.left
            .iter()
            .chain(&self.right)
            .chain(&self.top)
            .chain(&self.bottom)
    }
}

/// コネクタの形 (13種、決め打ち)。`_f` = メス (機器側の口)、`_m` = オス (プラグ)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorKind {
    UsbAF,
    UsbAM,
    UsbCF,
    UsbCM,
    MicroBF,
    MicroBM,
    Jack35F,
    Jack35M,
    DcF,
    DcM,
    Screw,
    JstPhF,
    JstXhF,
}

impl ConnectorKind {
    /// 全種類 (仕様の表の順。エディタの選択肢もこの順)。
    pub const ALL: [ConnectorKind; 13] = [
        ConnectorKind::UsbAF,
        ConnectorKind::UsbAM,
        ConnectorKind::UsbCF,
        ConnectorKind::UsbCM,
        ConnectorKind::MicroBF,
        ConnectorKind::MicroBM,
        ConnectorKind::Jack35F,
        ConnectorKind::Jack35M,
        ConnectorKind::DcF,
        ConnectorKind::DcM,
        ConnectorKind::Screw,
        ConnectorKind::JstPhF,
        ConnectorKind::JstXhF,
    ];

    /// JSON での名前 (`usb_a_f` など)。
    pub fn name(self) -> &'static str {
        match self {
            ConnectorKind::UsbAF => "usb_a_f",
            ConnectorKind::UsbAM => "usb_a_m",
            ConnectorKind::UsbCF => "usb_c_f",
            ConnectorKind::UsbCM => "usb_c_m",
            ConnectorKind::MicroBF => "micro_b_f",
            ConnectorKind::MicroBM => "micro_b_m",
            ConnectorKind::Jack35F => "jack35_f",
            ConnectorKind::Jack35M => "jack35_m",
            ConnectorKind::DcF => "dc_f",
            ConnectorKind::DcM => "dc_m",
            ConnectorKind::Screw => "screw",
            ConnectorKind::JstPhF => "jst_ph_f",
            ConnectorKind::JstXhF => "jst_xh_f",
        }
    }

    /// 並んだ数本のピンで1つの本体を描く種類 (端子台・JST)。`connector_ref` はこれだけが持てる。
    pub fn is_grouped(self) -> bool {
        matches!(self, ConnectorKind::Screw | ConnectorKind::JstPhF | ConnectorKind::JstXhF)
    }

    /// JST のシリーズ名 (`PH` / `XH`)。他は `None`。
    pub fn series(self) -> Option<&'static str> {
        match self {
            ConnectorKind::JstPhF => Some("PH"),
            ConnectorKind::JstXhF => Some("XH"),
            _ => None,
        }
    }
}

/// 1辺の中の、1つの絵で描くピンのまとまり (`start..end` は辺のピン表の添字)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorGroup {
    pub kind: ConnectorKind,
    /// 前後の空白を落とした `connector_ref`。無ければ `None`。
    pub reference: Option<String>,
    pub start: usize,
    pub end: usize,
}

/// 1辺のピンをまとまりに分ける。まとめる種類のピンは、すぐ前のピンと種類も `connector_ref` も
/// 同じなら同じまとまりに入る (無い同士も同じ)。まとめない種類は1本で1つ。`connector` の無いピンは入らない。
pub fn connector_groups(side: &[BlockPin]) -> Vec<ConnectorGroup> {
    let mut groups: Vec<ConnectorGroup> = Vec::new();
    for (i, pin) in side.iter().enumerate() {
        let Some(kind) = pin.connector else { continue };
        let reference = pin.connector_ref.as_deref().map(|r| r.trim().to_string());
        if kind.is_grouped() {
            if let Some(last) = groups.last_mut() {
                if last.end == i && last.kind == kind && last.reference == reference {
                    last.end = i + 1;
                    continue;
                }
            }
        }
        groups.push(ConnectorGroup { kind, reference, start: i, end: i + 1 });
    }
    groups
}

/// まとまりの名前: JST は `<ref> PH` / `<ref> XH` (ref が無ければ `PH` / `XH`)、端子台は `<ref>` (無ければ書かない)。
pub fn group_label(group: &ConnectorGroup) -> Option<String> {
    match (group.kind.series(), &group.reference) {
        (Some(series), Some(r)) => Some(format!("{r} {series}")),
        (Some(series), None) => Some(series.to_string()),
        (None, Some(r)) if group.kind.is_grouped() => Some(r.clone()),
        _ => None,
    }
}

/// `v`を`step`刻みへ切り上げる(浮動小数の誤差ぶんは切り上げない)。
pub(crate) fn snap_up(v: f64, step: f64) -> f64 {
    (v / step - 1e-9).ceil() * step
}

/// 辺の行の数 (ピン・見出しは1行、すき間は n 行)。
pub(crate) fn side_rows(side: &[BlockPin]) -> usize {
    side.iter().map(BlockPin::rows).sum()
}

/// 属性からブロックの仕様を読み取る。
///
/// - `block_pins`が無ければピン0本(注記だけの箱)
/// - JSONが壊れている・知らないキーがある・ピン番号が空または重複・ピンが多すぎる → エラー
///   (同じ番号は向かい合う辺に1回ずつだけ置ける貫通ピン。両側で同じ名前にし、接点・コネクタの絵は付けない)
/// - `block_pitch` / `block_numbers` が知らない値 → エラー
/// - `block_size`はピン間隔の刻み (5mmまたは2.5mm) へ切り上げ、ピンが収まらない大きさならエラー
/// - `connector_ref` が空・まとめない種類に付いている・2つのまとまりに使われている → エラー ([`check_connectors`])
/// - `block_pitch` 2.5 または `block_numbers` inside のブロックに、コネクタの絵を持つピンがある → エラー
pub fn parse_block_spec(attrs: &BTreeMap<String, String>) -> Result<BlockSpec, String> {
    let pins: BlockPins = match attrs.get(BLOCK_PINS_ATTR) {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str(raw)
            .map_err(|e| format!("{BLOCK_PINS_ATTR} is not valid JSON: {e}"))?,
        _ => BlockPins::default(),
    };
    let count = pins.all().filter(|p| p.is_pin()).count();
    if count > BLOCK_PIN_MAX {
        return Err(format!(
            "block has too many pins: {count} (max {BLOCK_PIN_MAX})"
        ));
    }
    // 同じ番号は、向かい合う辺に1回ずつだけ置ける (貫通ピン)。辺は左・右・上・下の順
    let sides: [&Vec<BlockPin>; 4] = [&pins.left, &pins.right, &pins.top, &pins.bottom];
    let mut seen: std::collections::BTreeMap<&str, (usize, &BlockPin, bool)> = Default::default();
    for (side, list) in sides.iter().enumerate() {
        for pin in list.iter() {
            // すき間・見出しの行は、他の項目を混ぜず・範囲内なら、ピンの決まりの外
            if !pin.is_pin() {
                check_entry(pin)?;
                continue;
            }
            // 番号が無いピンは名前が鍵。どちらも無ければ断る
            let no = pin.key();
            if no.is_empty() {
                return Err("block pin number must not be empty".into());
            }
            match seen.get_mut(no) {
                None => {
                    seen.insert(no, (side, pin, false));
                }
                // 2本目は、1本目と向かい合う辺 (左右・上下) で、まだ3本目でないときだけ通す。番号の無いピンは貫通できない
                Some((first_side, first, paired)) => {
                    if !pin.numbered() || !first.numbered() {
                        return Err(format!("duplicate block pin name: {no}"));
                    }
                    if *paired || *first_side / 2 != side / 2 || *first_side == side {
                        return Err(format!("duplicate block pin number: {no}"));
                    }
                    if first.name.trim() != pin.name.trim() {
                        return Err(format!(
                            "block pin {no}: both sides of a feed-through pin must have the same name"
                        ));
                    }
                    let plain = |p: &BlockPin| p.contacts.is_empty() && p.connector.is_none();
                    if !plain(first) || !plain(pin) {
                        return Err(format!(
                            "block pin {no}: a feed-through pin cannot have contacts or a connector picture"
                        ));
                    }
                    *paired = true;
                }
            }
            check_contacts(no, &pin.contacts)?;
        }
    }
    // 番号の無いピンの名前は、番号付きのピンの名前とも重ならない (名前がそのピンの唯一の名札だから)
    let numbered_names: std::collections::BTreeSet<&str> =
        pins.all().filter(|p| p.is_pin() && p.numbered()).map(|p| p.name.trim()).collect();
    if let Some(pin) = pins.all().find(|p| p.is_pin() && !p.numbered() && numbered_names.contains(p.key())) {
        return Err(format!("duplicate block pin name: {}", pin.key()));
    }
    check_connectors(&pins)?;
    let rows: usize = sides.iter().map(|list| side_rows(list)).sum();
    if rows > BLOCK_ROW_MAX {
        return Err(format!("block has too many rows: {rows} (max {BLOCK_ROW_MAX})"));
    }

    let pitch = match attrs.get(BLOCK_PITCH_ATTR).map(|s| s.trim()) {
        None | Some("5") => BlockPitch::Coarse,
        Some("2.5") => BlockPitch::Fine,
        Some(other) => return Err(format!("{BLOCK_PITCH_ATTR} must be \"5\" or \"2.5\": {other:?}")),
    };
    let numbers = match attrs.get(BLOCK_NUMBERS_ATTR).map(|s| s.trim()) {
        None | Some("outside") => BlockNumbers::Outside,
        Some("inside") => BlockNumbers::Inside,
        Some(other) => return Err(format!("{BLOCK_NUMBERS_ATTR} must be \"outside\" or \"inside\": {other:?}")),
    };
    let caption = match attrs.get(BLOCK_CAPTION_ATTR).map(|s| s.trim()) {
        None | Some("above") => BlockCaption::Above,
        Some("inside") => BlockCaption::Inside,
        Some(other) => return Err(format!("{BLOCK_CAPTION_ATTR} must be \"above\" or \"inside\": {other:?}")),
    };
    let pin_text = match attrs.get(BLOCK_PIN_TEXT_ATTR).map(|s| s.trim()) {
        None => None,
        Some(raw) => match raw.parse::<f64>() {
            Ok(v) if v.is_finite() && (BLOCK_PIN_TEXT_MIN_MM..=BLOCK_PIN_TEXT_MAX_MM).contains(&v) => Some(v),
            _ => {
                return Err(format!(
                    "{BLOCK_PIN_TEXT_ATTR} must be between {BLOCK_PIN_TEXT_MIN_MM:.1} and {BLOCK_PIN_TEXT_MAX_MM:.1} mm: {raw:?}"
                ))
            }
        },
    };
    if pitch == BlockPitch::Fine {
        if let Some(pin) = pins.all().find(|p| p.connector.is_some()) {
            return Err(format!(
                "block pin {}: a connector picture cannot be used with {BLOCK_PITCH_ATTR} 2.5",
                pin.key()
            ));
        }
    }
    // コネクタのピンは番号を絵の外に描き、内側の番号の幅も絵の深さを数えないので、組み合わせない
    if numbers == BlockNumbers::Inside {
        if let Some(pin) = pins.all().find(|p| p.connector.is_some()) {
            return Err(format!(
                "block pin {}: a connector picture cannot be used with {BLOCK_NUMBERS_ATTR} inside",
                pin.key()
            ));
        }
    }

    let size = match attrs.get(BLOCK_SIZE_ATTR) {
        Some(raw) if !raw.trim().is_empty() => {
            let s: BlockSize = serde_json::from_str(raw)
                .map_err(|e| format!("{BLOCK_SIZE_ATTR} is not valid JSON: {e}"))?;
            if !(s.w.is_finite() && s.h.is_finite()) || s.w <= 0.0 || s.h <= 0.0 {
                return Err("block_size must be positive".into());
            }
            Some(BlockSize {
                w: snap_up(s.w, pitch.size_step()),
                h: snap_up(s.h, pitch.size_step()),
            })
        }
        _ => None,
    };
    if let Some(size) = size {
        let (need_w, need_h) = min_size(&pins, pitch);
        if size.w < need_w - 1e-9 || size.h < need_h - 1e-9 {
            return Err(format!(
                "block_size {}x{}mm is too small for its pins (needs at least {}x{}mm)",
                size.w, size.h, need_w, need_h
            ));
        }
    }
    let leads = match attrs.get(BLOCK_LEADS_ATTR).map(|s| s.trim()) {
        None | Some("lead") => BlockLeads::Lead,
        Some("none") => BlockLeads::None,
        Some(other) => return Err(format!("{BLOCK_LEADS_ATTR} must be \"lead\" or \"none\": {other:?}")),
    };
    if leads == BlockLeads::None && numbers != BlockNumbers::Inside {
        return Err(format!("{BLOCK_LEADS_ATTR} none needs {BLOCK_NUMBERS_ATTR} inside"));
    }
    // 寄せ方は "edge" だけを読み、他の値は断らずに今までの中央寄せにする
    let number_align = match attrs.get(BLOCK_NUMBER_ALIGN_ATTR).map(|s| s.trim()) {
        Some("edge") => BlockNumberAlign::Edge,
        _ => BlockNumberAlign::Centre,
    };
    Ok(BlockSpec { pins, size, pitch, numbers, caption, leads, pin_text, number_align })
}

/// すき間・見出しの行 (`gap` / `caption`) を調べる: 他の項目を混ぜない・すき間は1〜[`BLOCK_GAP_MAX`]行・見出しは空でない。
fn check_entry(e: &BlockPin) -> Result<(), String> {
    let mixed = e.gap.is_some() && e.caption.is_some()
        || e.numbered()
        || !e.name.trim().is_empty()
        || !e.contacts.is_empty()
        || e.connector.is_some()
        || e.connector_ref.is_some();
    if mixed {
        return Err("block gap or caption entry cannot have other fields".into());
    }
    if let Some(n) = e.gap {
        if !(1..=BLOCK_GAP_MAX).contains(&n) {
            return Err(format!("block gap must be 1 to {BLOCK_GAP_MAX} rows: {n}"));
        }
    }
    if e.caption.as_deref().is_some_and(|c| c.trim().is_empty()) {
        return Err("block caption must not be blank".into());
    }
    Ok(())
}

/// ピン`no`の接点を調べる: 空でない・ピンの中で重ならない・2つ以上・[`BLOCK_CONTACT_MAX`]まで。
/// 接点が無いのは普通のピンなので通す。
fn check_contacts(no: &str, contacts: &[String]) -> Result<(), String> {
    if contacts.is_empty() {
        return Ok(());
    }
    if contacts.len() > BLOCK_CONTACT_MAX {
        return Err(format!(
            "block pin {no}: too many contacts: {} (max {BLOCK_CONTACT_MAX})",
            contacts.len()
        ));
    }
    if contacts.len() < 2 {
        return Err(format!(
            "block pin {no}: a port needs at least two contacts (one conductor is a plain pin)"
        ));
    }
    let mut seen: std::collections::BTreeSet<&str> = Default::default();
    for c in contacts {
        let c = c.trim();
        if c.is_empty() {
            return Err(format!("block pin {no}: contact names must not be empty"));
        }
        if !seen.insert(c) {
            return Err(format!("block pin {no}: duplicate contact {c}"));
        }
    }
    Ok(())
}

/// コネクタの名前 (`connector_ref`) を調べる: 空でない・まとめる種類 (端子台・JST) だけが持つ・
/// 1つの名前は1つのまとまり (1辺の隣り合うピン、同じ種類) だけが使う。
fn check_connectors(pins: &BlockPins) -> Result<(), String> {
    for pin in pins.all() {
        let Some(reference) = &pin.connector_ref else { continue };
        let no = pin.key();
        if reference.trim().is_empty() {
            return Err(format!("block pin {no}: connector_ref must not be empty"));
        }
        match pin.connector {
            None => {
                return Err(format!(
                    "block pin {no}: connector_ref needs a grouped connector (screw, jst_ph_f, jst_xh_f)"
                ))
            }
            Some(kind) if !kind.is_grouped() => {
                return Err(format!(
                    "block pin {no}: connector_ref is only for screw, jst_ph_f and jst_xh_f, not {}",
                    kind.name()
                ))
            }
            Some(_) => {}
        }
    }
    let mut seen: std::collections::BTreeSet<String> = Default::default();
    for side in [&pins.left, &pins.right, &pins.top, &pins.bottom] {
        for group in connector_groups(side) {
            let Some(reference) = group.reference else { continue };
            if !seen.insert(reference.clone()) {
                return Err(format!(
                    "block pin {}: connector_ref {reference} is used by another group; its pins must be next to each other on one side",
                    side[group.start].key()
                ));
            }
        }
    }
    Ok(())
}

/// ピンがn本の辺に要る長さ (mm)。5mm間隔は n×5 (最小5)、2.5mm間隔は (n+1)×2.5 (最小5)。
pub(crate) fn side_need(n: usize, pitch: BlockPitch) -> f64 {
    match pitch {
        BlockPitch::Coarse => (n as f64 * BLOCK_PIN_PITCH_MM).max(BLOCK_SIZE_STEP_MM),
        BlockPitch::Fine => ((n + 1) as f64 * BLOCK_FINE_PITCH_MM).max(BLOCK_FINE_MIN_MM),
    }
}

/// ピンが収まる最小の外形寸法 (mm)。
pub(crate) fn min_size(pins: &BlockPins, pitch: BlockPitch) -> (f64, f64) {
    let rows = side_rows(&pins.left).max(side_rows(&pins.right));
    let cols = side_rows(&pins.top).max(side_rows(&pins.bottom));
    (side_need(cols, pitch), side_need(rows, pitch))
}
