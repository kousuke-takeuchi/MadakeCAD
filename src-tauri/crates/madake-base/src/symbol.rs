use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geometry::Point;

mod tutorial;

/// シンボル定義。ローカル座標はmm、原点=配置基準点、ピンは2.5mmグリッド上に置く。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SymbolDef {
    /// ライブラリキー(例: "relay_coil")。
    pub id: String,
    pub name: String,
    pub name_ja: String,
    pub category: String,
    /// 参照記号の接頭辞(例: "R", "K", "J")。
    pub ref_prefix: String,
    /// 部品挿入ダイアログの検索語(英語+日本語+略称)。名称に無い呼び方で探せるようにする。
    #[serde(default)]
    pub keywords: Vec<String>,
    pub primitives: Vec<Primitive>,
    pub pins: Vec<PinDef>,
    /// 属性スロット(M4 §7)。配置時に実値(参照記号・型番・説明・定格)が流し込まれる位置。
    #[serde(default)]
    pub text_slots: Vec<TextSlot>,
    /// 接続点を2.5mmグリッドに縛らない (ユーザーシンボルだけの指定)。既定は false = グリッド上に限る。
    /// グリッドに乗らない他の図面を写すとき、ピン間隔をその図面のとおりにするために使う。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub free_pins: bool,
    /// このシンボルが載るネットの名前 (接地の印・電源の印)。置いたシンボルの全てのピンが、その名前の
    /// ネットラベルと同じ働きをする: 同じ名前を持つシンボルどうし、同じ名前のネットラベルとも1つのネットになる。
    /// 無い・空白だけなら普通のシンボル。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub net: Option<String>,
    /// ネット名を置いた部品の値 (`value`) から取る (電源の印)。`net` が固定の名前なのに対し、こちらは
    /// インスタンスごとに値がネット名になる。同じ値の印どうし・同名のネットラベル・固定の名前の印と
    /// 1つのネットになる (シートを跨いでも)。値が空白だけなら名前が無く、検証が警告する。`net` とは同時に使えない。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub net_from_value: bool,
    /// 貫通: 同じ番号のピンどうしを1つの節点とする (接点つきのコネクタを配線の途中に置くときなど)。
    /// ネットリストは同じ番号のピンを今までも常に結ぶので結び方は変わらず、この印は意図の宣言になる:
    /// 参照記号を共有してもよく (重複を指摘しない)、部品表は同じ参照記号を1つの部品として数え、
    /// 保存時には同じ番号のピンが2つ以上あることを確かめる。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub through: bool,
    /// シミュレーションでの電気的な役割 (電源・負荷・ヒューズ・導通・変換器)。無ければカテゴリで決める従来の扱い。
    /// ユーザーシンボルでもシミュレーションに参加できるようにする。値は置いた部品の属性 (attrs) が持つ。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sim: Option<SimSpec>,
}

/// シミュレーションでの役割。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SimRole {
    /// 直流電源 (pins = [+, −])。属性 voltage / r_int_ohm / i_max_a。
    Source,
    /// 負荷 (pins = [+, −])。属性 current_a (定電流) / v_min。
    Load,
    /// ヒューズ (pins = 導通するピン。空なら同梱と同じ極の規則: 1..2n の番号は 1-2 / 3-4 …、それ以外は全ピン)。属性 rating_a (無ければ値の文字)。
    Fuse,
    /// 導通 (スイッチ・接点・ジャンパ。pins の扱いはヒューズと同じ)。
    Conductor,
    /// DC/DC 変換器 (pins = [入力+, 入力−, 出力+, 出力−])。属性 v_out / eta / i_out_a / i_limit_a / v_in_min。
    Converter,
    /// 電気的に何もしない (同じ番号の貫通ピンだけはつながる)。
    None,
}

/// シンボル定義の `sim`: 役割と、役割が使うピン番号。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SimSpec {
    pub role: SimRole,
    /// 役割が使うピン番号 (順序に意味がある。[`SimRole`] の説明を参照)。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<String>,
}

impl SimSpec {
    /// 役割に必要なピン数 (固定の役割だけ)。fuse / conductor / none は任意。
    pub fn required_pins(&self) -> Option<usize> {
        match self.role {
            SimRole::Source | SimRole::Load => Some(2),
            SimRole::Converter => Some(4),
            SimRole::Fuse | SimRole::Conductor | SimRole::None => None,
        }
    }
}

impl SymbolDef {
    /// ネット名 (前後の空白を落としたもの)。無い・空白だけなら None。
    pub fn net_name(&self) -> Option<&str> {
        self.net.as_deref().map(str::trim).filter(|n| !n.is_empty())
    }

    /// ネット名の印か (固定の名前を持つか、値からネット名を取る)。値が空の `net_from_value` も印として扱い、
    /// 参照記号の検査や部品表から外す。名前そのものは [`DefIndex::get`] が返す定義の [`net_name`](Self::net_name) が持つ。
    pub fn is_net_mark(&self) -> bool {
        self.net_from_value || self.net_name().is_some()
    }
}

/// 属性スロットのキー: 参照記号(TAG1相当)。
pub const SLOT_TAG: &str = "TAG";
/// 属性スロットのキー: 型番・値。
pub const SLOT_PART: &str = "PART";
/// 属性スロットのキー: 説明。
pub const SLOT_DESC: &str = "DESC";
/// 属性スロットのキー: 定格。
pub const SLOT_RATING: &str = "RATING";
/// 属性スロットのキー: 機能ラベル (G4の第3テキスト欄。例「非常停止ボタン」)。
///
/// 値はシンボルインスタンスの`attrs["function_label"]`
/// ([`crate::text_style::FUNCTION_LABEL_ATTR`]) が持つ。このスロットを**定義しなくてよい**:
/// 同梱シンボルのように位置が無いときは外形の下へ自動で置かれる
/// ([`crate::text_style::function_label_placement`])。
pub const SLOT_FUNCTION: &str = "FUNCTION";

/// 部品挿入ダイアログでのカテゴリ表示順。同カテゴリの記号は連続して並べる。
/// 最後の`user` ([`crate::symbol_library::USER_CATEGORY`]) はユーザーが自分で作った
/// シンボル([`crate::symbol_library`])で、同梱の分類の後ろに1グループとして並ぶ。
pub const CATEGORY_ORDER: &[&str] = &[
    "power",
    "protection",
    "switch",
    "relay",
    "semiconductor",
    "passive",
    "output",
    "instrument",
    "plc",
    "block",
    "connector",
    "user",
];

/// 属性テキストの流し込み位置(シンボル外形の外側)。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TextSlot {
    /// [`SLOT_TAG`] などのキー。
    pub key: String,
    pub at: Point,
    pub height: f64,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Primitive {
    /// 折れ線。
    Line { pts: Vec<Point> },
    Circle { center: Point, r: f64, filled: bool },
    Arc {
        center: Point,
        r: f64,
        start_deg: f64,
        end_deg: f64,
    },
    Rect { p1: Point, p2: Point, filled: bool },
    /// 文字。`bold`は太字 (ブロックの見出しの行だけが使う。無ければ今までどおりの細字で、ファイルや書き出し名にも現れない)。
    Text {
        at: Point,
        text: String,
        height: f64,
        #[serde(default, skip_serializing_if = "is_false")]
        bold: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PinDef {
    pub number: String,
    #[serde(default)]
    pub name: String,
    /// 接続点(ローカル座標)。
    pub at: Point,
    /// 接続方向(シンボルの外側へ電線が出る向き)。配線の自動接続・引き出しに使う。
    #[serde(default)]
    pub dir: PinDir,
    /// ポートの接点 (この1本のピンが運ぶ導体の名前、順に)。空 = 普通のピン。
    /// 今はブロック ([`crate::block`]) だけが持つ。ネットリストは接点ごとにネットを分ける。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<String>,
}

impl PinDef {
    /// 接点を持つピン (ポート) か。
    pub fn is_port(&self) -> bool {
        !self.contacts.is_empty()
    }
}

/// ピンの接続方向(回転0度のときの向き)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PinDir {
    Up,
    Down,
    Left,
    Right,
}

impl Default for PinDir {
    fn default() -> Self {
        PinDir::Right
    }
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn line(pts: &[(f64, f64)]) -> Primitive {
    Primitive::Line {
        pts: pts.iter().map(|&(x, y)| p(x, y)).collect(),
    }
}

fn rect(x1: f64, y1: f64, x2: f64, y2: f64, filled: bool) -> Primitive {
    Primitive::Rect { p1: p(x1, y1), p2: p(x2, y2), filled }
}

fn circle(cx: f64, cy: f64, r: f64, filled: bool) -> Primitive {
    Primitive::Circle { center: p(cx, cy), r, filled }
}

/// 弧。角度は用紙座標系(Y下向き)基準で、start→endへ時計回りに描く。
fn arc(cx: f64, cy: f64, r: f64, start_deg: f64, end_deg: f64) -> Primitive {
    Primitive::Arc { center: p(cx, cy), r, start_deg, end_deg }
}

fn text(x: f64, y: f64, t: &str, height: f64) -> Primitive {
    Primitive::Text { at: p(x, y), text: t.into(), height, bold: false }
}

fn pin(number: &str, name: &str, x: f64, y: f64, dir: PinDir) -> PinDef {
    PinDef {
        number: number.into(),
        name: name.into(),
        at: p(x, y),
        dir,
        contacts: Vec::new(),
    }
}

/// シンボルのローカル外形(図形+ピンを含む最小矩形)。属性スロットの位置決めに使う。
pub fn local_bounds(def: &SymbolDef) -> (Point, Point) {
    bounds_of(&def.primitives, &def.pins)
}

fn bounds_of(primitives: &[Primitive], pins: &[PinDef]) -> (Point, Point) {
    let (mut min, mut max) = (p(f64::MAX, f64::MAX), p(f64::MIN, f64::MIN));
    let mut visit = |q: Point| {
        min.x = min.x.min(q.x);
        min.y = min.y.min(q.y);
        max.x = max.x.max(q.x);
        max.y = max.y.max(q.y);
    };
    for prim in primitives {
        match prim {
            Primitive::Line { pts } => pts.iter().copied().for_each(&mut visit),
            Primitive::Circle { center, r, .. } | Primitive::Arc { center, r, .. } => {
                visit(p(center.x - r, center.y - r));
                visit(p(center.x + r, center.y + r));
            }
            Primitive::Rect { p1, p2, .. } => {
                visit(*p1);
                visit(*p2);
            }
            Primitive::Text { at, .. } => visit(*at),
        }
    }
    for pin in pins {
        visit(pin.at);
    }
    if min.x > max.x {
        return (p(0.0, 0.0), p(0.0, 0.0));
    }
    (min, max)
}

/// 標準の属性スロット4種。参照記号・型番は外形の上、説明・定格は下に置く
/// (位置はSVG/キャンバスの注記と同じ規則。シンボルエディタで個別に動かせる)。
fn standard_slots(primitives: &[Primitive], pins: &[PinDef]) -> Vec<TextSlot> {
    use crate::svg::{LABEL_FONT, REF_LABEL_DY, VALUE_LABEL_DY};
    let (min, max) = bounds_of(primitives, pins);
    let slot = |key: &str, y: f64| TextSlot { key: key.into(), at: p(0.0, y), height: LABEL_FONT };
    vec![
        slot(SLOT_TAG, min.y - REF_LABEL_DY),
        slot(SLOT_PART, min.y - VALUE_LABEL_DY),
        slot(SLOT_DESC, max.y + VALUE_LABEL_DY + 2.0),
        slot(SLOT_RATING, max.y + REF_LABEL_DY + 2.0),
    ]
}

/// シンボル定義を組み立てる(属性スロットは外形から自動で決める)。
#[allow(clippy::too_many_arguments)]
fn sym(
    id: &str,
    name: &str,
    name_ja: &str,
    category: &str,
    ref_prefix: &str,
    keywords: &[&str],
    primitives: Vec<Primitive>,
    pins: Vec<PinDef>,
) -> SymbolDef {
    let text_slots = standard_slots(&primitives, &pins);
    SymbolDef {
        id: id.into(),
        name: name.into(),
        name_ja: name_ja.into(),
        category: category.into(),
        ref_prefix: ref_prefix.into(),
        keywords: keywords.iter().map(|k| (*k).to_string()).collect(),
        primitives,
        pins,
        text_slots,
        free_pins: false,
        net: None,
        net_from_value: false,
        through: false,
        sim: None,
    }
}

/// 水平2端子のリード(左右)。
fn leads_lr(inner: f64) -> Vec<Primitive> {
    vec![line(&[(-7.5, 0.0), (-inner, 0.0)]), line(&[(inner, 0.0), (7.5, 0.0)])]
}

/// 水平2端子のピン(左=1・右=2)。
fn pins_lr(n1: &str, name1: &str, n2: &str, name2: &str) -> Vec<PinDef> {
    vec![
        pin(n1, name1, -7.5, 0.0, PinDir::Left),
        pin(n2, name2, 7.5, 0.0, PinDir::Right),
    ]
}

/// a接点(メーク接点)の図形。開いた状態で描く(JIS: 非励磁・非操作)。
fn make_contact() -> Vec<Primitive> {
    vec![
        line(&[(-7.5, 0.0), (-2.5, 0.0)]),
        line(&[(2.5, 0.0), (7.5, 0.0)]),
        line(&[(-2.5, 0.0), (2.5, -3.5)]),
    ]
}

/// b接点(ブレーク接点)の図形。可動接点が固定接点に載っていることを横切り線で示す。
fn break_contact() -> Vec<Primitive> {
    let mut v = make_contact();
    v.push(line(&[(2.5, 0.0), (2.5, -4.5)]));
    v
}

/// 押しボタン・リミットスイッチの操作ロッド(可動接点の中点から上へ)。
fn actuator_rod() -> Primitive {
    line(&[(0.0, -1.75), (0.0, -5.0)])
}

/// 縦向き多極機器の極位置(5mmピッチ・中央揃え)。
fn pole_x(i: usize, n: usize) -> f64 {
    (i as f64 - (n - 1) as f64 / 2.0) * 5.0
}

/// 縦向きの1極(上リード=固定接点まで、下リード=支点まで、開いた可動接点)。
fn vertical_pole(x: f64) -> Vec<Primitive> {
    vec![
        line(&[(x, -7.5), (x, -2.5)]),
        line(&[(x, 7.5), (x, 2.5)]),
        line(&[(x, 2.5), (x + 2.0, -2.0)]),
    ]
}

/// 極をつなぐ連動線(破線。短い線分の並びで表す)。
fn dashed_link(n: usize) -> Vec<Primitive> {
    let (x0, x1) = (pole_x(0, n), pole_x(n - 1, n));
    let mut out = Vec::new();
    let mut x = x0;
    while x < x1 {
        out.push(line(&[(x, 0.0), ((x + 1.0).min(x1), 0.0)]));
        x += 2.0;
    }
    out
}

/// 縦向き多極機器(遮断器・断路器・電磁接触器)の図形とピン。端子は極ごとに1/2, 3/4, …。
fn multipole(n: usize, mark: impl Fn(f64) -> Vec<Primitive>) -> (Vec<Primitive>, Vec<PinDef>) {
    let mut primitives = Vec::new();
    let mut pins = Vec::new();
    for i in 0..n {
        let x = pole_x(i, n);
        primitives.extend(vertical_pole(x));
        primitives.extend(mark(x));
        pins.push(pin(&(2 * i + 1).to_string(), "", x, -7.5, PinDir::Up));
        pins.push(pin(&(2 * i + 2).to_string(), "", x, 7.5, PinDir::Down));
    }
    if n >= 2 {
        primitives.extend(dashed_link(n));
    }
    (primitives, pins)
}

/// 円の中に文字を書く記号(電動機・計器)。
fn circle_with_text(r: f64, marks: &[(f64, &str, f64)]) -> Vec<Primitive> {
    let mut v = vec![circle(0.0, 0.0, r, false)];
    for &(y, t, h) in marks {
        v.push(text(0.0, y, t, h));
    }
    v
}

/// 導通する部品の動き方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    /// 常に閉 (ヒューズ・遮断器・断路器など)。
    Closed,
    /// a接点: 操作すると閉じる。
    Make,
    /// b接点: 操作すると開く。
    Break,
    /// c接点: 共通端子をb接点側とa接点側で切り替える。
    Changeover,
    /// 中立で開く3位置の切替。
    CentreOff,
}

/// 接点の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactPosition {
    /// 操作していない (非励磁)。
    Rest,
    /// 操作した (励磁)。
    Operated,
}

/// 導通する部品の動き方。回路計算が導通部品として扱うシンボルでだけ意味を持つ。
pub fn contact_kind(def: &SymbolDef) -> ContactKind {
    let fuse_role = def.sim.as_ref().is_some_and(|s| s.role == SimRole::Fuse);
    if fuse_role || def.category == "protection" {
        ContactKind::Closed
    } else if changeover_poles(def).is_some() {
        ContactKind::Changeover
    } else if def.id == "switch_3pos" {
        ContactKind::CentreOff
    } else if def.id.ends_with("_nc") || def.id == "emergency_stop" {
        ContactKind::Break
    } else if def.category == "switch" || def.id.contains("contact") || def.id.ends_with("_no") {
        ContactKind::Make
    } else {
        ContactKind::Closed
    }
}

/// ピン番号の一覧 (重複を除き、定義の順)。
fn pin_numbers(def: &SymbolDef) -> Vec<&str> {
    let mut numbers: Vec<&str> = Vec::new();
    for pin in &def.pins {
        if !numbers.contains(&pin.number.as_str()) {
            numbers.push(pin.number.as_str());
        }
    }
    numbers
}

/// 組を決めるときの端子の呼び名。IECの「1/L1」の「1/」は読み飛ばし、大文字にそろえる。
fn terminal_label(number: &str) -> String {
    let t = number.trim();
    let t = match t.split_once('/') {
        Some((n, rest)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => rest,
        _ => t,
    };
    t.to_ascii_uppercase()
}

fn is_coil_label(label: &str) -> bool {
    label == "A1" || label == "A2"
}

/// 端子の呼び名の相手 (L1→T1、R→U、1→2、13→14)。組の先頭側でなければ None。
fn partner_label(label: &str) -> Option<String> {
    Some(match label {
        "L1" => "T1".into(),
        "L2" => "T2".into(),
        "L3" => "T3".into(),
        "R" => "U".into(),
        "S" => "V".into(),
        "T" => "W".into(),
        _ => {
            // 1桁は主回路の 1-2 / 3-4 …、2桁は十の位が同じ補助接点の 1-2 / 3-4
            let n: u32 = label.parse().ok()?;
            let ok = if n < 10 { n % 2 == 1 } else { n < 100 && matches!(n % 10, 1 | 3) };
            if !ok {
                return None;
            }
            (n + 1).to_string()
        }
    })
}

/// 呼び名で全ての端子 (コイルを除く) が組になれば、その組。
fn pairs_by_label<'a>(numbers: &[&'a str]) -> Option<Vec<Vec<&'a str>>> {
    let rest: Vec<(&'a str, String)> =
        numbers.iter().map(|n| (*n, terminal_label(n))).filter(|(_, l)| !is_coil_label(l)).collect();
    let mut used = vec![false; rest.len()];
    let mut pairs = Vec::new();
    for i in 0..rest.len() {
        let Some(want) = partner_label(&rest[i].1) else { continue };
        let found = (0..rest.len()).find(|&j| !used[j] && j != i && rest[j].1 == want);
        if let (false, Some(j)) = (used[i], found) {
            used[i] = true;
            used[j] = true;
            pairs.push(vec![rest[i].0, rest[j].0]);
        }
    }
    (!pairs.is_empty() && used.iter().all(|u| *u)).then_some(pairs)
}

/// 端子が 1 からの通し番号 (偶数個) なら、番号順の2つずつの組。
fn sequential_pairs(def: &SymbolDef) -> Option<Vec<Vec<&str>>> {
    let numbers = pin_numbers(def);
    if numbers.len() != def.pins.len() || numbers.len() % 2 != 0 {
        return None;
    }
    let mut parsed: Vec<(usize, &str)> = numbers.iter().filter_map(|n| n.trim().parse().ok().map(|v| (v, *n))).collect();
    parsed.sort_by_key(|p| p.0);
    let in_sequence = parsed.len() == numbers.len() && parsed.iter().enumerate().all(|(i, p)| p.0 == i + 1);
    in_sequence.then(|| parsed.chunks(2).map(|c| vec![c[0].1, c[1].1]).collect())
}

/// 状態によらない極の組。None は組を決められない。同じ番号だけのピン (貫通) は組なし。
pub fn pole_pairs(def: &SymbolDef) -> Option<Vec<Vec<&str>>> {
    let numbers = pin_numbers(def);
    if numbers.len() < 2 {
        return Some(Vec::new());
    }
    sequential_pairs(def)
        .or_else(|| pairs_by_label(&numbers))
        .or_else(|| (numbers.len() == 2).then(|| vec![numbers]))
}

/// 極の組1つの動き方。IECの2桁の補助接点の番号 (x1-x2 はb接点、x3-x4 はa接点) なら番号で決まり、
/// それ以外は部品の動き方と同じ。通し番号の機器の 11-12 などは補助接点ではない。
pub(crate) fn pole_kind(def: &SymbolDef, pair: &[&str]) -> ContactKind {
    let number = |pin: &str| terminal_label(pin).parse::<u32>().ok().filter(|n| (10..100).contains(n));
    if let [a, b] = pair {
        if let (Some(a), Some(b)) = (number(a), number(b)) {
            if b == a + 1 && matches!(a % 10, 1 | 3) && sequential_pairs(def).is_none() {
                return if a % 10 == 1 { ContactKind::Break } else { ContactKind::Make };
            }
        }
    }
    contact_kind(def)
}

/// c接点の極ごとの (共通端子, a接点側, b接点側)。c接点でなければ None、
/// c接点なのに3端子の組を作れなければ空。
fn changeover_poles(def: &SymbolDef) -> Option<Vec<[&str; 3]>> {
    let named = |name: &str| -> Vec<&str> {
        def.pins.iter().filter(|p| p.name.trim().eq_ignore_ascii_case(name)).map(|p| p.number.as_str()).collect()
    };
    let (com, no, nc) = (named("COM"), named("NO"), named("NC"));
    if !com.is_empty() && !no.is_empty() && !nc.is_empty() {
        let complete = com.len() == no.len() && com.len() == nc.len();
        let poles = if complete { com.len() } else { 0 };
        return Some((0..poles).map(|i| [com[i], no[i], nc[i]]).collect());
    }
    // IECの番号: 十の位が極、一の位は 1 = 共通端子、2 = b接点側、4 = a接点側
    let mut poles: BTreeMap<u32, BTreeMap<u32, &str>> = BTreeMap::new();
    for number in pin_numbers(def) {
        let label = terminal_label(number);
        if is_coil_label(&label) {
            continue;
        }
        let n: u32 = label.parse().ok().filter(|n| (10..100).contains(n))?;
        poles.entry(n / 10).or_default().insert(n % 10, number);
    }
    let iec = !poles.is_empty() && poles.values().all(|p| p.keys().copied().eq([1, 2, 4]));
    iec.then(|| poles.values().map(|p| [p[&1], p[&4], p[&2]]).collect())
}

/// 3位置切替スイッチの、共通端子 (1) と指定した端子の組。
fn centre_off_pair<'a>(def: &'a SymbolDef, other: &str) -> Vec<Vec<&'a str>> {
    let find = |no: &str| def.pins.iter().map(|p| p.number.as_str()).find(|n| n.trim() == no);
    match (find("1"), find(other)) {
        (Some(com), Some(to)) => vec![vec![com, to]],
        _ => Vec::new(),
    }
}

/// 指定した状態でつながるピン番号のまとまり。組を決められない部品は空。
pub fn conducting_pin_groups_at(def: &SymbolDef, position: ContactPosition) -> Vec<Vec<&str>> {
    let operated = position == ContactPosition::Operated;
    match contact_kind(def) {
        ContactKind::Closed | ContactKind::Make | ContactKind::Break => pole_pairs(def)
            .unwrap_or_default()
            .into_iter()
            .filter(|pair| match pole_kind(def, pair) {
                ContactKind::Make => operated,
                ContactKind::Break => !operated,
                _ => true,
            })
            .collect(),
        ContactKind::Changeover => changeover_poles(def)
            .unwrap_or_default()
            .iter()
            .map(|[com, no, nc]| vec![*com, if operated { *no } else { *nc }])
            .collect(),
        ContactKind::CentreOff if operated => centre_off_pair(def, "2"),
        ContactKind::CentreOff => Vec::new(),
    }
}

/// いずれかの状態でつながり得るピン番号のまとまり (電源からの到達性に使う)。
/// 多極機器は極ごとに分かれ、c接点はb接点側とa接点側を別のまとまりにする。
pub fn conducting_pin_groups(def: &SymbolDef) -> Vec<Vec<&str>> {
    match contact_kind(def) {
        ContactKind::Closed | ContactKind::Make | ContactKind::Break => pole_pairs(def).unwrap_or_default(),
        ContactKind::Changeover => {
            let mut groups = conducting_pin_groups_at(def, ContactPosition::Rest);
            groups.extend(conducting_pin_groups_at(def, ContactPosition::Operated));
            groups
        }
        ContactKind::CentreOff => {
            let mut groups = centre_off_pair(def, "2");
            groups.extend(centre_off_pair(def, "3"));
            groups
        }
    }
}

/// 拡声器 (スピーカー)。
///
/// 出典: IEC 60617-S01059:1996-05 "Loudspeaker, general symbol"
/// (<https://products.iec.ch/> — Symbolsタブで"Loudspeaker"を検索し、
/// "IEC 60617 - For diagram"に絞ると出る。2026-09-22参照)。
/// ボイスコイルの箱 (矩形) に、開いたコーン (台形) をつないだ形で描く。
fn loudspeaker_symbol() -> SymbolDef {
    let primitives = vec![
        rect(-5.0, -2.5, -2.5, 2.5, false),
        line(&[(-2.5, -2.5), (2.5, -5.0), (2.5, 5.0), (-2.5, 2.5), (-2.5, -2.5)]),
        line(&[(-7.5, -2.5), (-5.0, -2.5)]),
        line(&[(-7.5, 2.5), (-5.0, 2.5)]),
    ];
    sym(
        "loudspeaker",
        "Loudspeaker",
        "拡声器(スピーカー)",
        "output",
        "LS",
        &["loudspeaker", "speaker", "スピーカー", "拡声器"],
        primitives,
        vec![
            pin("1", "", -7.5, -2.5, PinDir::Left),
            pin("2", "", -7.5, 2.5, PinDir::Left),
        ],
    )
}

/// ブザー。
///
/// 出典: **JIS C 0617-8:2011 第10節「ランプ及び信号報知装置」の「ブザー」**
/// (形状分類「半円」、機能分類「情報の提示(P)」、キーワード「ブザー，表示器，信号報知装置」。
/// 2026-09-22参照)。半円 (フラット側が引き出し線側) で表す。
/// ベルのドーム (底辺=横の平らな辺) とは向きが違うので混同しない。
///
/// 対応するIEC 60617の識別番号はIECの記号データベース上は`S00973`だが、この番号は
/// 第2の出典で裏が取れなかった (JIS本文の識別番号は表の画像側にあり、購読制のIEC
/// データベース以外に照合先が無い)。形そのものは上のJISの項目で確認済み。
fn buzzer_symbol() -> SymbolDef {
    let primitives = vec![
        line(&[(0.0, -4.0), (0.0, 4.0)]),
        arc(0.0, 0.0, 4.0, 270.0, 90.0),
        line(&[(-7.5, 0.0), (0.0, 0.0)]),
        line(&[(4.0, 0.0), (7.5, 0.0)]),
    ];
    sym(
        "buzzer",
        "Buzzer",
        "ブザー",
        "output",
        "BZ",
        &["buzzer", "sounder", "ブザー", "報知器"],
        primitives,
        pins_lr("1", "", "2", ""),
    )
}

/// サイレン。
///
/// 出典: **JIS C 0617-8:2011 第10節「ランプ及び信号報知装置」の「サイレン」**
/// (形状分類「直角三角形」、機能分類「情報の提示(P)」、キーワード「表示器，信号報知装置，
/// サイレン」。2026-09-22参照)。直角三角形 (垂直辺が左、底辺が下) で表す。
///
/// 対応するIEC 60617の識別番号はIECの記号データベース上は`S00972`だが、この番号は
/// 第2の出典で裏が取れなかった (ブザーと同じ事情)。形そのものは上のJISの項目で確認済み。
fn siren_symbol() -> SymbolDef {
    let primitives = vec![
        line(&[(-2.5, -5.0), (-2.5, 2.5), (5.0, 2.5), (-2.5, -5.0)]),
        line(&[(-2.5, 2.5), (-2.5, 5.0)]),
        line(&[(5.0, 2.5), (5.0, 5.0)]),
    ];
    sym(
        "siren",
        "Siren",
        "サイレン",
        "output",
        "SIR",
        &["siren", "horn", "alarm", "サイレン", "警報器"],
        primitives,
        vec![
            pin("1", "", -2.5, 5.0, PinDir::Down),
            pin("2", "", 5.0, 5.0, PinDir::Down),
        ],
    )
}

/// 送風機 (ファン)。
///
/// 出典: IEC 60617-S01421:2002-07 "Fan" (<https://products.iec.ch/> —
/// Symbolsタブで"Fan"を検索、"installations in buildings"分類。2026-09-22参照)。
/// 外囲 (正方形) の中に3枚羽根の風車を描く。
fn fan_symbol() -> SymbolDef {
    let mut primitives = vec![
        rect(-5.0, -5.0, 5.0, 5.0, false),
        circle(0.0, 0.0, 3.75, false),
        line(&[(0.0, 0.0), (0.0, -3.75)]),
        line(&[(0.0, 0.0), (3.25, 1.875)]),
        line(&[(0.0, 0.0), (-3.25, 1.875)]),
    ];
    primitives.extend(leads_lr(5.0));
    sym(
        "fan",
        "Fan",
        "送風機(ファン)",
        "output",
        "FAN",
        &["fan", "blower", "ventilator", "送風機", "ファン", "換気扇"],
        primitives,
        pins_lr("1", "", "2", ""),
    )
}

/// 同梱のJIS C 0617 / IEC 60617系シンボルセット。
///
/// [`CATEGORY_ORDER`]の順に、同じカテゴリの記号を連続して並べる(部品挿入ダイアログの表示順)。
/// 形は一般に確立した図記号のみを収録し、社内様式に依存する記号はユーザーライブラリに委ねる。
pub fn builtin_symbols() -> Vec<SymbolDef> {
    let mut out = Vec::new();

    // ---- power: 電源・変換・接地 ----
    out.push(sym(
        "battery",
        "DC source / Battery",
        "直流電源",
        "power",
        "BT",
        &["battery", "dc", "source", "直流電源", "電池", "バッテリ"],
        vec![
            line(&[(-7.5, 0.0), (-1.0, 0.0)]),
            line(&[(1.0, 0.0), (7.5, 0.0)]),
            line(&[(-1.0, -4.0), (-1.0, 4.0)]),
            line(&[(1.0, -2.0), (1.0, 2.0)]),
            text(-3.0, -5.5, "+", 3.0),
        ],
        pins_lr("1", "+", "2", "-"),
    ));
    // 交流電源: 円の中に正弦波 (IEC 60617 06-01-02)
    let sine: Vec<(f64, f64)> = (0..=12)
        .map(|i| {
            let x = -3.0 + i as f64 * 0.5;
            (x, -2.0 * (std::f64::consts::PI * (x + 3.0) / 3.0).sin())
        })
        .collect();
    let mut ac = vec![circle(0.0, 0.0, 5.0, false), line(&sine)];
    ac.extend(leads_lr(5.0));
    out.push(sym(
        "ac_source",
        "AC source",
        "交流電源",
        "power",
        "G",
        &["ac", "source", "supply", "交流電源", "電源"],
        ac,
        pins_lr("1", "L", "2", "N"),
    ));
    // 三相交流電源: 四角に「3~」と端子の名前。端子は右側に L1 L2 L3 N PE の順で5mmおきに並べる
    let three_phase = [("L1", -10.0), ("L2", -5.0), ("L3", 0.0), ("N", 5.0), ("PE", 10.0)];
    let mut shape = vec![rect(-10.0, -12.5, 7.5, 12.5, false), text(-5.0, 0.0, "3~", 4.0)];
    shape.extend(three_phase.iter().flat_map(|&(name, y)| [line(&[(7.5, y), (10.0, y)]), text(4.0, y, name, 2.5)]));
    out.push(sym(
        "ac3_source",
        "Three-phase AC source",
        "三相交流電源",
        "power",
        "G",
        &["ac", "three", "phase", "3ph", "source", "supply", "三相", "交流電源", "電源", "動力"],
        shape,
        three_phase.iter().map(|&(name, y)| pin(name, name, 10.0, y, PinDir::Right)).collect(),
    ));
    // 変圧器 (2巻線): 鉄心 (縦2本) を挟んで一次・二次の巻線を半円3山で描く
    let mut tr = Vec::new();
    for (x, bulge_left) in [(-2.5, true), (2.5, false)] {
        for i in 0..3 {
            let y = -2.5 + i as f64 * 2.5;
            let (a0, a1) = if bulge_left { (90.0, 270.0) } else { (270.0, 450.0) };
            tr.push(arc(x, y, 1.25, a0, a1));
        }
        tr.push(line(&[(x, -3.75), (x, -7.5)]));
        tr.push(line(&[(x, 3.75), (x, 7.5)]));
    }
    tr.push(line(&[(-0.75, -5.0), (-0.75, 5.0)]));
    tr.push(line(&[(0.75, -5.0), (0.75, 5.0)]));
    out.push(sym(
        "transformer",
        "Transformer (2 windings)",
        "変圧器(2巻線)",
        "power",
        "T",
        &["transformer", "trafo", "変圧器", "トランス"],
        tr,
        vec![
            pin("1", "P1", -2.5, -7.5, PinDir::Up),
            pin("2", "P2", -2.5, 7.5, PinDir::Down),
            pin("3", "S1", 2.5, -7.5, PinDir::Up),
            pin("4", "S2", 2.5, 7.5, PinDir::Down),
        ],
    ));
    // 整流器 (ブリッジ): 菱形の中にダイオード。交流側=左右、直流側=上(+)・下(-)
    out.push(sym(
        "rectifier_bridge",
        "Bridge rectifier",
        "整流器(ブリッジ)",
        "power",
        "D",
        &["rectifier", "bridge", "diode", "整流器", "ブリッジ", "ダイオードブリッジ"],
        vec![
            line(&[(-7.5, 0.0), (0.0, -7.5), (7.5, 0.0), (0.0, 7.5), (-7.5, 0.0)]),
            line(&[(-2.5, 2.5), (2.5, 2.5), (0.0, -1.5), (-2.5, 2.5)]),
            line(&[(-2.5, -1.5), (2.5, -1.5)]),
        ],
        vec![
            pin("1", "~", -7.5, 0.0, PinDir::Left),
            pin("2", "~", 7.5, 0.0, PinDir::Right),
            pin("3", "+", 0.0, -7.5, PinDir::Up),
            pin("4", "-", 0.0, 7.5, PinDir::Down),
        ],
    ));
    let earth = || {
        vec![
            line(&[(0.0, 0.0), (0.0, 2.5)]),
            line(&[(-4.0, 2.5), (4.0, 2.5)]),
            line(&[(-2.5, 4.0), (2.5, 4.0)]),
            line(&[(-1.0, 5.5), (1.0, 5.5)]),
        ]
    };
    out.push(sym(
        "ground",
        "Ground",
        "接地",
        "power",
        "GND",
        &["ground", "earth", "接地", "アース", "コモン"],
        earth(),
        vec![pin("1", "", 0.0, 0.0, PinDir::Up)],
    ));
    // 保護接地 (PE): 接地記号を円で囲む (IEC 60417-5019)
    let mut pe = earth();
    pe.push(circle(0.0, 4.0, 4.5, false));
    out.push(sym(
        "earth_protective",
        "Protective earth (PE)",
        "保護接地",
        "power",
        "PE",
        &["protective", "earth", "pe", "保護接地", "接地", "アース"],
        pe,
        vec![pin("1", "", 0.0, 0.0, PinDir::Up)],
    ));
    // フレーム接地 (機能接地): 横棒+3本の斜線 (IEC 60417-5020)
    let mut fg = vec![line(&[(0.0, 0.0), (0.0, 2.5)]), line(&[(-3.0, 2.5), (3.0, 2.5)])];
    for x0 in [-1.5, 0.75, 3.0] {
        fg.push(line(&[(x0, 2.5), (x0 - 1.5, 5.0)]));
    }
    out.push(sym(
        "frame_ground",
        "Frame / functional earth",
        "フレーム接地(機能接地)",
        "power",
        "FG",
        &["frame", "chassis", "functional", "earth", "フレーム接地", "機能接地", "筐体"],
        fg,
        vec![pin("1", "", 0.0, 0.0, PinDir::Up)],
    ));

    // ---- protection: 保護機器 ----
    out.push(sym(
        "fuse",
        "Fuse",
        "ヒューズ",
        "protection",
        "F",
        &["fuse", "ヒューズ", "保護"],
        vec![rect(-5.0, -2.0, 5.0, 2.0, false), line(&[(-7.5, 0.0), (7.5, 0.0)])],
        pins_lr("1", "", "2", ""),
    ));
    // 遮断器: 固定接点に×印 (IEC 60617 07-13-08)
    let breaker_mark = |x: f64| {
        vec![
            line(&[(x - 1.0, -3.5), (x + 1.0, -1.5)]),
            line(&[(x - 1.0, -1.5), (x + 1.0, -3.5)]),
        ]
    };
    // 断路器: 固定接点に可動接点と直交する短棒 (IEC 60617 07-13-05)
    let disconnector_mark = |x: f64| vec![line(&[(x - 1.5, -2.5), (x + 1.5, -2.5)])];
    for (n, id, name, name_ja) in [
        (1usize, "breaker_1p", "Circuit breaker 1P (MCB)", "配線用遮断器(1極)"),
        (2, "breaker_2p", "Circuit breaker 2P (MCB)", "配線用遮断器(2極)"),
        (3, "breaker_3p", "Circuit breaker 3P (MCB/MCCB)", "配線用遮断器(3極)"),
    ] {
        let (primitives, pins) = multipole(n, breaker_mark);
        out.push(sym(
            id,
            name,
            name_ja,
            "protection",
            "CB",
            &["breaker", "mcb", "mccb", "nfb", "遮断器", "配線用遮断器", "ブレーカ"],
            primitives,
            pins,
        ));
    }
    for (n, id, name, name_ja) in [
        (1usize, "disconnector_1p", "Disconnector 1P", "断路器(1極)"),
        (3, "disconnector_3p", "Disconnector 3P", "断路器(3極)"),
    ] {
        let (primitives, pins) = multipole(n, disconnector_mark);
        out.push(sym(
            id,
            name,
            name_ja,
            "protection",
            "DS",
            &["disconnector", "isolator", "断路器", "アイソレータ", "開閉器"],
            primitives,
            pins,
        ));
    }

    // ---- switch: 操作用スイッチ ----
    let mut spst = make_contact();
    spst.push(circle(-2.5, 0.0, 0.5, false));
    spst.push(circle(2.5, 0.0, 0.5, false));
    out.push(sym(
        "switch_spst",
        "Switch (SPST)",
        "スイッチ",
        "switch",
        "SW",
        &["switch", "spst", "スイッチ", "単極単投"],
        spst,
        pins_lr("1", "", "2", ""),
    ));
    // 切替スイッチ (c接点): 共通端子+固定接点2つ。非操作ではb接点側に載る
    let changeover = |blade: Primitive| {
        vec![
            line(&[(-7.5, 0.0), (-2.5, 0.0)]),
            line(&[(2.5, -2.5), (7.5, -2.5)]),
            line(&[(2.5, 2.5), (7.5, 2.5)]),
            blade,
        ]
    };
    let co_pins = |common: &str, no: &str, nc: &str| {
        vec![
            pin(common, "COM", -7.5, 0.0, PinDir::Left),
            pin(no, "NO", 7.5, -2.5, PinDir::Right),
            pin(nc, "NC", 7.5, 2.5, PinDir::Right),
        ]
    };
    out.push(sym(
        "switch_spdt",
        "Changeover switch (SPDT)",
        "切替スイッチ(c接点)",
        "switch",
        "SW",
        &["switch", "spdt", "changeover", "切替スイッチ", "c接点", "単極双投"],
        changeover(line(&[(-2.5, 0.0), (2.5, 2.5)])),
        co_pins("1", "2", "3"),
    ));
    out.push(sym(
        "switch_3pos",
        "Three-position switch (centre off)",
        "3位置切替スイッチ(中立オフ)",
        "switch",
        "SW",
        &["switch", "3 position", "centre off", "3位置", "中立", "切替スイッチ"],
        changeover(line(&[(-2.5, 0.0), (2.0, 0.0)])),
        vec![
            pin("1", "COM", -7.5, 0.0, PinDir::Left),
            pin("2", "", 7.5, -2.5, PinDir::Right),
            pin("3", "", 7.5, 2.5, PinDir::Right),
        ],
    ));
    out.push(sym(
        "pushbutton_no",
        "Pushbutton (NO)",
        "押しボタン(a接点)",
        "switch",
        "PB",
        &["pushbutton", "button", "no", "押しボタン", "a接点", "ボタン"],
        vec![
            line(&[(-7.5, 0.0), (-2.5, 0.0)]),
            line(&[(2.5, 0.0), (7.5, 0.0)]),
            line(&[(-2.5, -2.5), (2.5, -2.5)]),
            line(&[(0.0, -2.5), (0.0, -5.0)]),
            line(&[(-2.0, -5.0), (2.0, -5.0)]),
            circle(-2.5, 0.0, 0.5, false),
            circle(2.5, 0.0, 0.5, false),
        ],
        pins_lr("1", "", "2", ""),
    ));
    let mut pb_nc = break_contact();
    pb_nc.push(actuator_rod());
    pb_nc.push(line(&[(-2.0, -5.0), (2.0, -5.0)]));
    out.push(sym(
        "pushbutton_nc",
        "Pushbutton (NC)",
        "押しボタン(b接点)",
        "switch",
        "PB",
        &["pushbutton", "button", "nc", "押しボタン", "b接点", "ボタン"],
        pb_nc,
        pins_lr("1", "", "2", ""),
    ));
    // 非常停止: b接点+きのこ形の頭部
    let mut estop = break_contact();
    estop.push(actuator_rod());
    estop.push(line(&[(-2.5, -5.0), (2.5, -5.0)]));
    estop.push(arc(0.0, -5.0, 2.5, 180.0, 360.0));
    out.push(sym(
        "emergency_stop",
        "Emergency stop (mushroom head)",
        "非常停止(きのこ形)",
        "switch",
        "PB",
        &["emergency", "stop", "estop", "mushroom", "非常停止", "きのこ", "b接点"],
        estop,
        pins_lr("1", "", "2", ""),
    ));
    // リミットスイッチ: 操作ロッドの先端に塗りつぶし四角 (位置スイッチの操作子)
    for (id, name, name_ja, base) in [
        ("limit_switch_no", "Limit switch (NO)", "リミットスイッチ(a接点)", make_contact()),
        ("limit_switch_nc", "Limit switch (NC)", "リミットスイッチ(b接点)", break_contact()),
    ] {
        let mut prims = base;
        prims.push(actuator_rod());
        prims.push(rect(-1.0, -7.0, 1.0, -5.0, true));
        out.push(sym(
            id,
            name,
            name_ja,
            "switch",
            "LS",
            &["limit switch", "position switch", "リミットスイッチ", "位置スイッチ", "LS"],
            prims,
            pins_lr("1", "", "2", ""),
        ));
    }

    // ---- relay: リレー・電磁接触器 ----
    out.push(sym(
        "relay_coil",
        "Relay coil",
        "リレーコイル",
        "relay",
        "K",
        &["relay", "coil", "contactor", "リレー", "コイル", "電磁接触器"],
        {
            let mut v = vec![rect(-5.0, -3.0, 5.0, 3.0, false)];
            v.extend(leads_lr(5.0));
            v
        },
        pins_lr("A1", "", "A2", ""),
    ));
    out.push(sym(
        "relay_contact_no",
        "Relay contact (NO)",
        "リレー接点(a接点)",
        "relay",
        "K",
        &["relay", "contact", "no", "make", "リレー接点", "a接点", "メーク接点"],
        make_contact(),
        pins_lr("1", "", "2", ""),
    ));
    out.push(sym(
        "relay_contact_nc",
        "Relay contact (NC)",
        "リレー接点(b接点)",
        "relay",
        "K",
        &["relay", "contact", "nc", "break", "リレー接点", "b接点", "ブレーク接点"],
        break_contact(),
        pins_lr("1", "", "2", ""),
    ));
    out.push(sym(
        "relay_contact_co",
        "Relay contact (changeover)",
        "リレー接点(c接点)",
        "relay",
        "K",
        &["relay", "contact", "changeover", "co", "リレー接点", "c接点", "切替接点"],
        changeover(line(&[(-2.5, 0.0), (2.5, 2.5)])),
        co_pins("11", "14", "12"),
    ));
    // 電磁接触器の主接点 (3極): 固定接点のコンタクタ半円+破線の連動線
    let (contactor, contactor_pins) = multipole(3, |x| vec![arc(x, -2.5, 1.25, 0.0, 180.0)]);
    out.push(sym(
        "contactor_3p",
        "Contactor main contacts 3P",
        "電磁接触器 主接点(3極)",
        "relay",
        "K",
        &["contactor", "magnet", "mc", "電磁接触器", "マグネットスイッチ", "主接点"],
        contactor,
        contactor_pins,
    ));

    // ---- semiconductor: 半導体 ----
    let diode_body = || {
        let mut v = vec![
            line(&[(-7.5, 0.0), (-2.5, 0.0)]),
            line(&[(2.5, 0.0), (7.5, 0.0)]),
            line(&[(-2.5, -3.0), (-2.5, 3.0), (2.5, 0.0), (-2.5, -3.0)]),
        ];
        v.push(line(&[(2.5, -3.0), (2.5, 3.0)]));
        v
    };
    out.push(sym(
        "diode",
        "Diode",
        "ダイオード",
        "semiconductor",
        "D",
        &["diode", "ダイオード", "整流"],
        diode_body(),
        pins_lr("1", "A", "2", "K"),
    ));
    let mut zener = diode_body();
    zener.pop();
    zener.push(line(&[(1.5, -3.0), (2.5, -3.0), (2.5, 3.0), (3.5, 3.0)]));
    out.push(sym(
        "zener_diode",
        "Zener diode",
        "ツェナーダイオード",
        "semiconductor",
        "D",
        &["zener", "diode", "ツェナー", "定電圧ダイオード"],
        zener,
        pins_lr("1", "A", "2", "K"),
    ));
    out.push(sym(
        "led",
        "LED",
        "発光ダイオード",
        "semiconductor",
        "LED",
        &["led", "light emitting diode", "発光ダイオード", "表示"],
        vec![
            line(&[(-7.5, 0.0), (-2.5, 0.0)]),
            line(&[(2.5, 0.0), (7.5, 0.0)]),
            line(&[(-2.5, -3.0), (-2.5, 3.0), (2.5, 0.0), (-2.5, -3.0)]),
            line(&[(2.5, -3.0), (2.5, 3.0)]),
            line(&[(0.0, -3.5), (2.0, -5.5)]),
            line(&[(1.0, -5.5), (2.0, -5.5), (2.0, -4.5)]),
            line(&[(2.5, -3.5), (4.5, -5.5)]),
            line(&[(3.5, -5.5), (4.5, -5.5), (4.5, -4.5)]),
        ],
        pins_lr("1", "A", "2", "K"),
    ));

    // ---- passive: 受動部品 ----
    let resistor_body = || {
        let mut v = vec![rect(-5.0, -2.0, 5.0, 2.0, false)];
        v.extend(leads_lr(5.0));
        v
    };
    out.push(sym(
        "resistor",
        "Resistor",
        "抵抗器",
        "passive",
        "R",
        &["resistor", "抵抗器", "抵抗"],
        resistor_body(),
        pins_lr("1", "", "2", ""),
    ));
    let mut vr = resistor_body();
    vr.push(line(&[(-6.0, 4.0), (6.0, -4.0)]));
    vr.push(line(&[(4.4, -1.9), (6.0, -4.0), (3.4, -3.4)]));
    out.push(sym(
        "resistor_variable",
        "Variable resistor",
        "可変抵抗器",
        "passive",
        "VR",
        &["variable resistor", "rheostat", "可変抵抗器", "ボリューム"],
        vr,
        pins_lr("1", "", "2", ""),
    ));
    let mut varistor = resistor_body();
    varistor.push(line(&[(-5.0, 3.0), (5.0, -3.0)]));
    varistor.push(text(-6.0, 4.3, "U", 2.5));
    out.push(sym(
        "varistor",
        "Varistor (VDR)",
        "バリスタ",
        "passive",
        "RV",
        &["varistor", "vdr", "surge", "バリスタ", "サージ", "電圧依存抵抗"],
        varistor,
        pins_lr("1", "", "2", ""),
    ));
    out.push(sym(
        "capacitor",
        "Capacitor",
        "コンデンサ",
        "passive",
        "C",
        &["capacitor", "コンデンサ", "キャパシタ"],
        vec![
            line(&[(-7.5, 0.0), (-1.0, 0.0)]),
            line(&[(1.0, 0.0), (7.5, 0.0)]),
            line(&[(-1.0, -4.0), (-1.0, 4.0)]),
            line(&[(1.0, -4.0), (1.0, 4.0)]),
        ],
        pins_lr("1", "", "2", ""),
    ));
    out.push(sym(
        "capacitor_polarized",
        "Capacitor (polarized)",
        "有極性コンデンサ",
        "passive",
        "C",
        &["capacitor", "polarized", "electrolytic", "有極性", "電解コンデンサ"],
        vec![
            line(&[(-7.5, 0.0), (-1.0, 0.0)]),
            line(&[(2.0, 0.0), (7.5, 0.0)]),
            line(&[(-1.0, -4.0), (-1.0, 4.0)]),
            rect(1.0, -4.0, 2.0, 4.0, true),
            text(-3.0, -5.5, "+", 3.0),
        ],
        pins_lr("1", "+", "2", "-"),
    ));
    let mut inductor = vec![];
    for i in 0..4 {
        inductor.push(arc(-3.75 + i as f64 * 2.5, 0.0, 1.25, 180.0, 360.0));
    }
    inductor.extend(leads_lr(5.0));
    out.push(sym(
        "inductor",
        "Inductor / reactor",
        "インダクタ(リアクトル)",
        "passive",
        "L",
        &["inductor", "coil", "reactor", "choke", "インダクタ", "リアクトル", "チョーク"],
        inductor,
        pins_lr("1", "", "2", ""),
    ));

    // ---- output: 負荷・報知 ----
    out.push(sym(
        "lamp",
        "Lamp",
        "ランプ",
        "output",
        "L",
        &["lamp", "indicator", "pilot", "ランプ", "表示灯", "パイロットランプ"],
        vec![
            circle(0.0, 0.0, 4.0, false),
            line(&[(-2.83, -2.83), (2.83, 2.83)]),
            line(&[(-2.83, 2.83), (2.83, -2.83)]),
            line(&[(-7.5, 0.0), (-4.0, 0.0)]),
            line(&[(4.0, 0.0), (7.5, 0.0)]),
        ],
        pins_lr("1", "", "2", ""),
    ));
    out.push(sym(
        "motor",
        "Motor",
        "モータ",
        "output",
        "M",
        &["motor", "モータ", "電動機"],
        {
            let mut v = vec![circle(0.0, 0.0, 5.0, false), text(0.0, 0.0, "M", 4.0)];
            v.extend(leads_lr(5.0));
            v
        },
        pins_lr("1", "", "2", ""),
    ));
    // 電動機の相種別: 円の中に「M」と 3~ / 1~ / 直流記号。端子は円の上から出す
    let motor_leads = |xs: &[f64]| -> Vec<Primitive> {
        xs.iter()
            .map(|&x| {
                let y = -(36.0f64 - x * x).sqrt();
                line(&[(x, y), (x, -10.0)])
            })
            .collect()
    };
    let mut m3 = circle_with_text(6.0, &[(-1.5, "M", 4.0), (3.0, "3~", 2.5)]);
    m3.extend(motor_leads(&[-2.5, 0.0, 2.5]));
    out.push(sym(
        "motor_3ph",
        "Motor (3-phase)",
        "三相電動機",
        "output",
        "M",
        &["motor", "three phase", "induction", "三相", "電動機", "モータ"],
        m3,
        vec![
            pin("U", "", -2.5, -10.0, PinDir::Up),
            pin("V", "", 0.0, -10.0, PinDir::Up),
            pin("W", "", 2.5, -10.0, PinDir::Up),
        ],
    ));
    let mut m1 = circle_with_text(6.0, &[(-1.5, "M", 4.0), (3.0, "1~", 2.5)]);
    m1.extend(motor_leads(&[-2.5, 2.5]));
    out.push(sym(
        "motor_1ph",
        "Motor (single-phase)",
        "単相電動機",
        "output",
        "M",
        &["motor", "single phase", "単相", "電動機", "モータ"],
        m1,
        vec![
            pin("1", "U1", -2.5, -10.0, PinDir::Up),
            pin("2", "U2", 2.5, -10.0, PinDir::Up),
        ],
    ));
    let mut mdc = circle_with_text(6.0, &[(-1.5, "M", 4.0)]);
    mdc.push(line(&[(-1.5, 3.0), (1.5, 3.0)]));
    mdc.push(line(&[(-1.5, 4.2), (-0.5, 4.2)]));
    mdc.push(line(&[(0.5, 4.2), (1.5, 4.2)]));
    mdc.extend(motor_leads(&[-2.5, 2.5]));
    out.push(sym(
        "motor_dc",
        "Motor (DC)",
        "直流電動機",
        "output",
        "M",
        &["motor", "dc", "直流", "電動機", "モータ"],
        mdc,
        vec![
            pin("1", "A1", -2.5, -10.0, PinDir::Up),
            pin("2", "A2", 2.5, -10.0, PinDir::Up),
        ],
    ));
    let mut bell = vec![arc(0.0, 0.0, 5.0, 180.0, 360.0), line(&[(-5.0, 0.0), (5.0, 0.0)])];
    bell.extend(leads_lr(5.0));
    out.push(sym(
        "bell",
        "Bell",
        "ベル",
        "output",
        "BL",
        &["bell", "alarm", "ベル", "電鈴", "報知"],
        bell,
        pins_lr("1", "", "2", ""),
    ));

    // ---- G12: 同梱絵記号 (確立した形のみ。IEC 60617データベースで裏取り) ----
    out.push(loudspeaker_symbol());
    out.push(buzzer_symbol());
    out.push(siren_symbol());
    out.push(fan_symbol());

    // ---- instrument: 計測器 ----
    for (id, name, name_ja, prefix, mark, keywords) in [
        (
            "voltmeter",
            "Voltmeter",
            "電圧計",
            "VM",
            "V",
            &["voltmeter", "meter", "電圧計", "計器"][..],
        ),
        (
            "ammeter",
            "Ammeter",
            "電流計",
            "AM",
            "A",
            &["ammeter", "meter", "電流計", "計器"][..],
        ),
    ] {
        let mut prims = circle_with_text(5.0, &[(0.0, mark, 4.0)]);
        prims.extend(leads_lr(5.0));
        out.push(sym(id, name, name_ja, "instrument", prefix, keywords, prims, pins_lr("1", "", "2", "")));
    }
    // 変流器 (CT): 一次導体が鉄心を貫き、二次はS1/S2
    out.push(sym(
        "current_transformer",
        "Current transformer (CT)",
        "変流器(CT)",
        "instrument",
        "CT",
        &["current transformer", "ct", "変流器", "計器用変成器"],
        vec![
            line(&[(0.0, -7.5), (0.0, 7.5)]),
            circle(0.0, 0.0, 4.0, false),
            line(&[(3.12, -2.5), (7.5, -2.5)]),
            line(&[(3.12, 2.5), (7.5, 2.5)]),
        ],
        vec![
            pin("P1", "", 0.0, -7.5, PinDir::Up),
            pin("P2", "", 0.0, 7.5, PinDir::Down),
            pin("S1", "", 7.5, -2.5, PinDir::Right),
            pin("S2", "", 7.5, 2.5, PinDir::Right),
        ],
    ));

    // ---- connector: 端子・接続器 ----
    out.push(sym(
        "terminal",
        "Terminal",
        "端子",
        "connector",
        "T",
        &["terminal", "端子", "接続点"],
        vec![circle(0.0, 0.0, 1.2, false), line(&[(1.2, 0.0), (5.0, 0.0)])],
        vec![pin("1", "", 5.0, 0.0, PinDir::Right)],
    ));
    out.push(sym(
        "connector_plug",
        "Connector plug (male)",
        "差込接続器 プラグ(雄)",
        "connector",
        "J",
        &["plug", "male", "connector", "プラグ", "雄", "コネクタ"],
        vec![
            line(&[(-7.5, 0.0), (-2.5, 0.0)]),
            line(&[(-2.5, -2.5), (2.5, 0.0), (-2.5, 2.5)]),
        ],
        vec![pin("1", "", -7.5, 0.0, PinDir::Left)],
    ));
    out.push(sym(
        "connector_socket",
        "Connector socket (female)",
        "差込接続器 ソケット(雌)",
        "connector",
        "J",
        &["socket", "female", "connector", "ソケット", "雌", "コネクタ"],
        vec![line(&[(2.5, 0.0), (7.5, 0.0)]), arc(0.0, 0.0, 2.5, 270.0, 450.0)],
        vec![pin("1", "", 7.5, 0.0, PinDir::Right)],
    ));

    // ---- 配線の途中のコネクタ接点・半導体・電源の印 (シート分割した図面向け) ----
    out.extend(drawing_aid_symbols());
    // 分類ごとに連続して並べる (安定ソートなので、同じ分類の中の並びは今までどおり。新しい記号は各分類の最後に付く)
    // チュートリアルの回路に使う記号 (画面47)
    out.extend(tutorial::symbols());
    let rank = |c: &str| CATEGORY_ORDER.iter().position(|x| *x == c).unwrap_or(CATEGORY_ORDER.len());
    out.sort_by_key(|d| rank(&d.category));

    out
}

/// 矢じり (中抜きでない線の三角): 先端 `tip` から向き `(dx, dy)` の反対へ長さ `len`、片側の半幅 `half`。
fn arrow_head(tip: (f64, f64), dir: (f64, f64), len: f64, half: f64) -> Primitive {
    let n = (dir.0.hypot(dir.1)).max(1e-9);
    let (ux, uy) = (dir.0 / n, dir.1 / n);
    let (bx, by) = (tip.0 - ux * len, tip.1 - uy * len);
    line(&[(bx - uy * half, by + ux * half), tip, (bx + uy * half, by - ux * half)])
}

/// トランジスタ (JIS C 0617 / IEC 60617 の円の外形つき)。ピン B (左)・C (上)・E (下)。
/// NPN はエミッタの矢が外向き、PNP は内向き (ベースへ向く)。
fn transistor_symbol(npn: bool) -> SymbolDef {
    let mut prims = vec![
        circle(0.0, 0.0, 5.0, false),
        line(&[(-7.5, 0.0), (-2.5, 0.0)]),
        line(&[(-2.5, -3.0), (-2.5, 3.0)]),
        // コレクタ・エミッタ: ベースの板から斜めに出て、2.5mmグリッド上のピンへ垂直に伸びる
        line(&[(-2.5, -1.25), (2.5, -3.75), (2.5, -7.5)]),
        line(&[(-2.5, 1.25), (2.5, 3.75), (2.5, 7.5)]),
    ];
    let d = (2.0, 1.0); // エミッタの斜線の向き (ベース → 外)
    if npn {
        prims.push(arrow_head((1.5, 3.25), d, 2.2, 0.9));
    } else {
        prims.push(arrow_head((-1.0, 2.0), (-d.0, -d.1), 2.2, 0.9));
    }
    let (id, name, name_ja, kw): (&str, &str, &str, &[&str]) = if npn {
        ("transistor_npn", "Transistor (NPN)", "トランジスタ(NPN)", &["transistor", "npn", "トランジスタ"])
    } else {
        ("transistor_pnp", "Transistor (PNP)", "トランジスタ(PNP)", &["transistor", "pnp", "トランジスタ"])
    };
    sym(
        id,
        name,
        name_ja,
        "semiconductor",
        "Q",
        kw,
        prims,
        vec![
            pin("B", "B", -7.5, 0.0, PinDir::Left),
            pin("C", "C", 2.5, -7.5, PinDir::Up),
            pin("E", "E", 2.5, 7.5, PinDir::Down),
        ],
    )
}

fn drawing_aid_symbols() -> Vec<SymbolDef> {
    let mut out = Vec::new();

    // コネクタの接点: 配線の途中の小さな丸。左右のピンは同じ番号 = 1つの節点 (貫通)。
    // 参照記号がコネクタ (J7)、型番が極の番号。同じ参照記号の接点を何個置いてもよい。
    let mut contact = sym(
        "connector_contact",
        "Connector contact (on a wire)",
        "コネクタ接点(配線の途中)",
        "connector",
        "J",
        &["connector", "contact", "pole", "pass-through", "コネクタ", "接点", "極", "中継"],
        vec![
            circle(0.0, 0.0, 1.0, false),
            line(&[(-2.5, 0.0), (-1.0, 0.0)]),
            line(&[(1.0, 0.0), (2.5, 0.0)]),
        ],
        vec![pin("1", "", -2.5, 0.0, PinDir::Left), pin("1", "", 2.5, 0.0, PinDir::Right)],
    );
    contact.through = true;
    out.push(contact);

    out.push(transistor_symbol(true));
    out.push(transistor_symbol(false));

    // フォトカプラ: 発光ダイオードとフォトトランジスタを1つの外形に入れる。A・K は左、C・E は右。
    let mut pc = vec![
        rect(-10.0, -8.75, 10.0, 8.75, false),
        // 発光ダイオード (アノード上・カソード下)
        line(&[(-12.5, -5.0), (-5.0, -5.0), (-5.0, -2.5)]),
        line(&[(-7.0, -2.5), (-3.0, -2.5), (-5.0, 1.5), (-7.0, -2.5)]),
        line(&[(-7.0, 1.5), (-3.0, 1.5)]),
        line(&[(-5.0, 1.5), (-5.0, 5.0), (-12.5, 5.0)]),
        // 光 (発光側 → 受光側)
        line(&[(-2.0, -1.5), (1.0, -1.5)]),
        arrow_head((1.0, -1.5), (1.0, 0.0), 1.2, 0.6),
        line(&[(-2.0, 1.0), (1.0, 1.0)]),
        arrow_head((1.0, 1.0), (1.0, 0.0), 1.2, 0.6),
        // フォトトランジスタ (NPN。ベースは外へ出さない)
        line(&[(3.0, -3.0), (3.0, 3.0)]),
        line(&[(3.0, -1.25), (5.0, -2.25), (5.0, -5.0), (12.5, -5.0)]),
        line(&[(3.0, 1.25), (5.0, 2.25), (5.0, 5.0), (12.5, 5.0)]),
    ];
    pc.push(arrow_head((4.4, 1.95), (2.0, 1.0), 1.8, 0.7));
    out.push(sym(
        "photocoupler",
        "Photocoupler",
        "フォトカプラ",
        "semiconductor",
        "PC",
        &["photocoupler", "optocoupler", "opto", "isolator", "フォトカプラ", "オプトカプラ", "絶縁"],
        pc,
        vec![
            pin("A", "A", -12.5, -5.0, PinDir::Left),
            pin("K", "K", -12.5, 5.0, PinDir::Left),
            pin("C", "C", 12.5, -5.0, PinDir::Right),
            pin("E", "E", 12.5, 5.0, PinDir::Right),
        ],
    ));

    // オペアンプ: 三角形。反転入力 (-) が上、非反転入力 (+) が下。電源 V+ は上、V- は下。
    out.push(sym(
        "opamp",
        "Operational amplifier",
        "オペアンプ",
        "semiconductor",
        "U",
        &["opamp", "operational amplifier", "オペアンプ", "演算増幅器"],
        vec![
            line(&[(-7.5, -10.0), (-7.5, 10.0), (10.0, 0.0), (-7.5, -10.0)]),
            line(&[(-12.5, -5.0), (-7.5, -5.0)]),
            line(&[(-12.5, 5.0), (-7.5, 5.0)]),
            line(&[(10.0, 0.0), (12.5, 0.0)]),
            line(&[(0.0, -10.0), (0.0, -5.7)]),
            line(&[(0.0, 10.0), (0.0, 5.7)]),
            text(-5.0, -5.0, "-", 2.5),
            text(-5.0, 5.0, "+", 2.5),
        ],
        vec![
            pin("-", "IN-", -12.5, -5.0, PinDir::Left),
            pin("+", "IN+", -12.5, 5.0, PinDir::Left),
            pin("OUT", "OUT", 12.5, 0.0, PinDir::Right),
            pin("V+", "V+", 0.0, -10.0, PinDir::Up),
            pin("V-", "V-", 0.0, 10.0, PinDir::Down),
        ],
    ));

    // 双方向サージ吸収ダイオード (TVS): ツェナーを背中合わせ (アノード同士) に並べる。
    out.push(sym(
        "tvs_diode",
        "TVS diode (bidirectional)",
        "サージ吸収ダイオード(双方向)",
        "semiconductor",
        "D",
        &["tvs", "surge", "suppressor", "transient", "サージ", "サージ吸収", "双方向"],
        vec![
            line(&[(-7.5, 0.0), (-5.0, 0.0)]),
            line(&[(5.0, 0.0), (7.5, 0.0)]),
            line(&[(0.0, -3.0), (0.0, 3.0), (-5.0, 0.0), (0.0, -3.0)]),
            line(&[(0.0, -3.0), (0.0, 3.0), (5.0, 0.0), (0.0, -3.0)]),
            line(&[(-6.0, -3.0), (-5.0, -3.0), (-5.0, 3.0), (-4.0, 3.0)]),
            line(&[(4.0, -3.0), (5.0, -3.0), (5.0, 3.0), (6.0, 3.0)]),
        ],
        pins_lr("1", "", "2", ""),
    ));

    // 電源の印: 置いた部品の値がネット名。同じ値の印どうし (シートを跨いでも) が1つのネットになる。
    // 値は棒の上に印字される。参照記号は付けない (部品ではなく、部品表・参照記号の検査の対象外)。
    let mut rail = sym(
        "power_rail",
        "Power rail (net name = value)",
        "電源の印(値がネット名)",
        "power",
        "PWR",
        &["power", "rail", "vcc", "supply", "net", "電源", "電源レール", "ネット名"],
        vec![line(&[(0.0, 0.0), (0.0, -2.5)]), line(&[(-3.0, -2.5), (3.0, -2.5)])],
        vec![pin("1", "", 0.0, 0.0, PinDir::Down)],
    );
    rail.net_from_value = true;
    out.push(rail);

    out
}

/// 動的シンボルの最大極数。
pub const DYNAMIC_PIN_MAX: usize = 50;

/// 多段端子台 (`terminal_block_{n}p_{levels}l`、G6) の最大段数。
pub const TERMINAL_LEVEL_MAX: usize = 3;

/// 端子の印 (貫通端子を表す丸) の半径 (mm)。
pub(crate) const TERMINAL_MARK_R: f64 = 1.8;

/// 端子番号の文字高さ (mm)。文字は端子の印の中心に中心揃えで置く。
///
/// テキストの基準点は**印の中心そのもの**にする。描画側 (SVG・キャンバス) は
/// ベースラインを基準点から文字高の半分だけ用紙の下へ取るので、こうしておくと
/// 端子台を回しても反転しても番号は自分の印の中に留まる。
pub(crate) const TERMINAL_NUMBER_HEIGHT: f64 = 2.0;

/// 多段端子台の段(=列)の中心間隔 (mm)。列そのものの幅は単段の端子台と同じ5mmなので、
/// 10mm間隔にすると隣り合う列の内側の接続点 (`1a`の右と`1b`の左) が5mm離れた**別の**
/// 2.5mmグリッド点になり、2つの端子が同じ点を共有しない。
/// ただし段をまたぐジャンパ (`1a-1b`) を持つ極では、その行の列と列の間をジャンパバーが
/// 占める (両側の内側ピンの上を通る) ので、その行に配線を通す余地は無い。
pub const TERMINAL_LEVEL_PITCH: f64 = 10.0;

/// 段数を`old_levels`から`new_levels`へ変えたとき、**段aのピンを用紙上の同じ座標に
/// 留めるために**インスタンスの`at`をずらすべき量 (シンボルのローカルX方向, mm)。
///
/// [`terminal_block_symbol`]の列は原点を中心に左右対称に並ぶので (`column_x`)、段数が
/// 変わると段aの列の中心が `-(levels - 1) / 2 * ピッチ` だけ動く。段数変更コマンド
/// ([`crate::command::Engine`]の`SetTerminalLevels`) はこの符号を反転した量だけ
/// インスタンスを平行移動して、**段aの端子に繋がっている既存の配線が外れない**ようにする
/// (フェーズ6の列ジオメトリはそのまま残す)。呼び出し側はこの値を
/// [`crate::netlist::rotate_local`]に通してから`at`へ足すこと (回転・反転を通した向きで
/// 動かす必要がある)。
///
/// 戻り値はピッチの半整数倍 (1<->2で±5mm、1<->3で±10mm) なのでf64で正確に表せ、
/// 逆方向の変更がちょうど打ち消す。
pub fn level_origin_shift(old_levels: usize, new_levels: usize) -> f64 {
    (new_levels as f64 - old_levels as f64) / 2.0 * TERMINAL_LEVEL_PITCH
}

/// 端子台の極 (行) の縦ピッチ (mm)。[`terminal_block_symbol`]の`offset`が使う。
pub const TERMINAL_POLE_PITCH: f64 = 5.0;

/// 極数を`old_poles`から`new_poles`へ変えたとき、既存の極 (1..old_poles) を用紙上の同じ
/// 座標に留めるためにインスタンスの`at`をずらすべき量 (シンボルのローカルY方向, mm)。
///
/// [`terminal_block_symbol`]の行 (`offset`) は原点を中心に上下対称に並ぶので、極数が
/// 変わると**全ての行が一律に** `(new_poles - old_poles) / 2 * ピッチ` だけ動く
/// ([`level_origin_shift`]と同じ理屈で、対称配置ゆえに全インデックスへの補正量が
/// 一定になる)。予備端子挿入コマンド (`Command::InsertSpareTerminals`, Task 4) は
/// この符号を反転した量だけインスタンスを平行移動して、既存の極の結線が外れない
/// ようにする (新しく増える極は常に**末尾**に置かれる。呼び出し側は
/// [`crate::netlist::rotate_local`]に通してから`at`へ足すこと)。
pub fn pole_origin_shift(old_poles: usize, new_poles: usize) -> f64 {
    (new_poles as f64 - old_poles as f64) / 2.0 * TERMINAL_POLE_PITCH
}

/// PLCモジュール(`plc_di_{n}p` / `plc_do_{n}p`)の最大点数。
pub const PLC_POINT_MAX: usize = 64;

/// 極数可変シンボル (`connector_{n}p` など) の一族: (idの接頭辞, 極数の上限)。
pub const DYNAMIC_FAMILIES: &[(&str, usize)] = &[
    ("connector_", DYNAMIC_PIN_MAX),
    ("terminal_block_", DYNAMIC_PIN_MAX),
    ("plc_di_", PLC_POINT_MAX),
    ("plc_do_", PLC_POINT_MAX),
];

/// `symbol_id`が極数可変シンボルの一族のものなら (接頭辞, 極数の上限) を返す。
///
/// 「`connector_99p`は極数が範囲外」と「`connectr_3p`はそんなシンボルが無い」を
/// 言い分けるために使う ([`crate::command::Engine::execute`]のエラー文)。
pub fn dynamic_family(id: &str) -> Option<(&'static str, usize)> {
    DYNAMIC_FAMILIES
        .iter()
        .find(|(prefix, _)| id.starts_with(prefix))
        .copied()
}
/// PLCモジュールのI/O点の縦ピッチ (mm)。2.5mmグリッドの倍数。
pub const PLC_POINT_PITCH_MM: f64 = 5.0;

/// `plc_di_{n}p` / `plc_do_{n}p` 形式のIDからPLC I/Oモジュールのシンボルを生成する。
///
/// 縦長の箱の**左側にI/O点ぶんの接続点**を [`PLC_POINT_PITCH_MM`] ピッチで並べる
/// (入力は外部の機器から信号が入ってくる側、出力も同じ側にまとめて配線しやすくする)。
/// 箱の中には点番号 (1〜n) と種別 (DI/DO) を書く。参照記号の接頭辞は `PLC`。
///
/// **分割片** `plc_di_{n}p_s{start}` (I/O図面の生成で、1つのモジュールを複数ページへ分けたとき
/// の1ページぶん): 点番号を`start`から振る (`plc_di_4p_s13` = 点13〜16の4点)。ピン番号も
/// 同じ番号なので、割付表の点番号でそのまま結線を引ける ([`crate::plc::plc_points`])。
/// `start + n - 1`が [`PLC_POINT_MAX`] を超える指定は読まない。
fn plc_module_symbol(id: &str) -> Option<SymbolDef> {
    let (rest, input) = match (id.strip_prefix("plc_di_"), id.strip_prefix("plc_do_")) {
        (Some(rest), _) => (rest, true),
        (_, Some(rest)) => (rest, false),
        _ => return None,
    };
    let (count, start) = match rest.split_once("p_s") {
        Some((count, start)) => (count, start.parse::<usize>().ok().filter(|s| *s >= 1)?),
        None => (rest.strip_suffix('p')?, 1),
    };
    let n: usize = count.parse().ok()?;
    if !(1..=PLC_POINT_MAX).contains(&n) || start + n - 1 > PLC_POINT_MAX {
        return None;
    }
    let pitch = PLC_POINT_PITCH_MM;
    let offset = |i: usize| (i as f64 - (n - 1) as f64 / 2.0) * pitch;
    let (top, bottom) = (offset(0) - pitch, offset(n - 1) + pitch);
    let mut primitives = vec![
        Primitive::Rect {
            p1: p(-5.0, top),
            p2: p(5.0, bottom),
            filled: false,
        },
        text(0.0, top + 3.5, if input { "DI" } else { "DO" }, 3.0),
    ];
    let mut pins = Vec::with_capacity(n);
    for i in 0..n {
        let y = offset(i);
        let no = (start + i).to_string();
        primitives.push(text(-2.5, y + 1.0, &no, 2.0));
        primitives.push(line(&[(-7.5, y), (-5.0, y)]));
        pins.push(pin(&no, "", -7.5, y, PinDir::Left));
    }
    let (name, name_ja) = if input {
        (format!("PLC input module {n} points"), format!("PLC入力モジュール({n}点)"))
    } else {
        (format!("PLC output module {n} points"), format!("PLC出力モジュール({n}点)"))
    };
    let keywords: Vec<&str> = if input {
        vec!["plc", "input", "di", "module", "PLC", "入力", "モジュール", "シーケンサ"]
    } else {
        vec!["plc", "output", "do", "module", "PLC", "出力", "モジュール", "シーケンサ"]
    };
    Some(sym(id, &name, &name_ja, "plc", "PLC", &keywords, primitives, pins))
}

/// 段番号 (0始まり) を段記号 ('a', 'b', 'c', …) にする。
pub(crate) fn level_letter(level_index: usize) -> char {
    (b'a' + level_index as u8) as char
}

/// 端子番号の表記から (極番号, 段記号) を取り出す。[`level_letter`] の逆変換で、
/// 端子番号の読み方をこの1か所に集めるためのもの (チャートの並べ替え・ジャンパの解析が使う)。
///
/// 単段の端子台の番号は数字だけ (例 "8" → (8, None))。多段端子台 (G6) の番号は
/// 末尾に段記号のアルファベット1文字が付く (例 "8a" → (8, Some('a')))。
/// 読み取れない番号は極番号を[`u32::MAX`]として末尾に回す (パニックしない)。
pub(crate) fn parse_terminal_no(no: &str) -> (u32, Option<char>) {
    if let Some(last) = no.chars().last() {
        if last.is_ascii_alphabetic() {
            let digits = &no[..no.len() - last.len_utf8()];
            if let Ok(n) = digits.parse::<u32>() {
                return (n, Some(last));
            }
        }
    }
    (no.parse::<u32>().unwrap_or(u32::MAX), None)
}

/// `terminal_block_`の後ろ (`rest`) を多段端子台の (極数, 段数) にパースする。
/// `{n}p_{levels}l` の形だけを受け付け (例 "8p_2l")、単段の `{n}p` はNoneを返す
/// (単段は呼び出し側で[`dynamic_symbol`]の既存経路がそのまま扱う=互換性を保つ)。
///
/// **段数は2以上だけを受け付ける** (`_1l`という別名idは作らない。Task 3
/// 多段端子の生成・解除)。単段は常に`terminal_block_{n}p`という1つのidだけで表す
/// ([`crate::terminal_chart::multilevel_id`]が段数変更時にこの正規化をする)。
/// `terminal_block_8p_1l`のような別名idをここで受け付けてしまうと、図面に保存された
/// `symbol_id`が2通りの綴りを持ててしまい (`resolve_symbol`は両方解決できるが同じ図形)、
/// 検索・部品DB突き合わせ・段数の判定がidの綴りで割れる。呼び出し側
/// ([`crate::command::validate_symbol_id`]) はこの関数がNoneを返すことで
/// `terminal_block_8p_1l`を「知らないシンボル」として拒む。
fn parse_multilevel_terminal_block(rest: &str) -> Option<(usize, usize)> {
    let (poles_part, levels_part) = rest.split_once('_')?;
    let n: usize = poles_part.strip_suffix('p')?.parse().ok()?;
    let levels: usize = levels_part.strip_suffix('l')?.parse().ok()?;
    if !(1..=DYNAMIC_PIN_MAX).contains(&n) || !(2..=TERMINAL_LEVEL_MAX).contains(&levels) {
        return None;
    }
    Some((n, levels))
}

/// 端子台シンボルを生成する (`terminal_block_{n}p` と多段の `terminal_block_{n}p_{levels}l`)。
///
/// 端子は縦にn行 (5mmピッチ・2.5mmグリッド)、**段 (レベル) は横に並ぶ列**で表す (G6):
/// 2段なら2列、3段なら3列で、列の中心間隔は[`TERMINAL_LEVEL_PITCH`]。
/// 同じ極の端子は段が違っても同じ行に載るので、`1a`と`1b`は横に並ぶ。
/// ピン番号の末尾アルファベットが段を表す: 同じ極でも段が違えば別のピン番号になるので、
/// 貫通端子の内部短絡 (同一ピン番号どうし) は段をまたがず、**段ごとに独立したネット**になる。
/// 総端子数は極数×段数だが、あくまで**1個のシンボルインスタンス**なので、
/// チャート・BOMには常に1デバイスとして載る。
///
/// `levels == 1` では列が1本・ピン番号は数字だけになり、従来の単段端子台と同一の図形になる。
fn terminal_block_symbol(id: &str, n: usize, levels: usize) -> SymbolDef {
    let offset = |i: usize| (i as f64 - (n - 1) as f64 / 2.0) * TERMINAL_POLE_PITCH;
    let column_x = |j: usize| (j as f64 - (levels - 1) as f64 / 2.0) * TERMINAL_LEVEL_PITCH;
    let mut primitives: Vec<Primitive> = Vec::new();
    let mut pins = Vec::with_capacity(n * levels * 2);
    for j in 0..levels {
        let cx = column_x(j);
        primitives.push(Primitive::Rect {
            p1: p(cx - 2.5, offset(0) - 2.5),
            p2: p(cx + 2.5, offset(n - 1) + 2.5),
            filled: false,
        });
        for i in 0..n {
            let y = offset(i);
            let no = if levels == 1 {
                (i + 1).to_string()
            } else {
                format!("{}{}", i + 1, level_letter(j))
            };
            primitives.push(Primitive::Circle {
                center: p(cx, y),
                r: TERMINAL_MARK_R,
                filled: false,
            });
            // 基準点は印の中心。ベースラインは描画側が用紙の下向きに文字高の半分ずらす
            primitives.push(Primitive::Text {
                at: p(cx, y),
                text: no.clone(),
                height: TERMINAL_NUMBER_HEIGHT,
                bold: false,
            });
            primitives.push(line(&[(cx - 2.5, y), (cx - TERMINAL_MARK_R, y)]));
            primitives.push(line(&[(cx + TERMINAL_MARK_R, y), (cx + 2.5, y)]));
            // 貫通端子: 左右2接続点に同一ピン番号(段が違えば番号も違うのでネットも独立)
            pins.push(pin(&no, "", cx - 2.5, y, PinDir::Left));
            pins.push(pin(&no, "", cx + 2.5, y, PinDir::Right));
        }
    }
    let mut keywords = vec!["terminal block", "tb", "端子台", "端子"];
    let (name, name_ja) = if levels == 1 {
        (format!("Terminal block {n}P"), format!("端子台({n}極)"))
    } else {
        keywords.extend(["多段", "multilevel", "段"]);
        (
            format!("Terminal block {n}P {levels}-level"),
            format!("端子台({n}極 {levels}段)"),
        )
    };
    sym(id, &name, &name_ja, "connector", "TB", &keywords, primitives, pins)
}

/// `connector_{n}p` / `terminal_block_{n}p` / `plc_di_{n}p` / `plc_do_{n}p` / `block` から
/// ピン数可変シンボルを生成する。
/// 端子は縦並び・ピッチ5mm・中央揃え(オフセットは常に2.5mmグリッド倍数)。
///
/// `block` ([`crate::block`]) だけはピンをインスタンスの属性が決めるので、ここでは
/// **ピンの無い見本**(部品挿入ダイアログ・id存在確認用)を返す。実際に描く定義は
/// [`instance_symbol_def`] がインスタンスごとに生成する。
pub fn dynamic_symbol(id: &str) -> Option<SymbolDef> {
    if id == crate::block::BLOCK_SYMBOL_ID {
        return Some(crate::block::block_template());
    }
    let parse = |rest: &str| -> Option<usize> {
        let n: usize = rest.strip_suffix('p')?.parse().ok()?;
        (1..=DYNAMIC_PIN_MAX).contains(&n).then_some(n)
    };
    let offset = |i: usize, n: usize| (i as f64 - (n - 1) as f64 / 2.0) * 5.0;

    if let Some(n) = id.strip_prefix("connector_").and_then(parse) {
        let mut primitives = vec![Primitive::Rect {
            p1: p(-4.0, offset(0, n) - 2.5),
            p2: p(4.0, offset(n - 1, n) + 2.5),
            filled: false,
        }];
        let mut pins = Vec::with_capacity(n);
        for i in 0..n {
            let y = offset(i, n);
            primitives.push(Primitive::Text {
                at: p(-2.0, y),
                text: (i + 1).to_string(),
                height: 2.0,
                bold: false,
            });
            primitives.push(line(&[(4.0, y), (7.5, y)]));
            pins.push(pin(&(i + 1).to_string(), "", 7.5, y, PinDir::Right));
        }
        return Some(sym(
            id,
            &format!("Connector {n}P"),
            &format!("コネクタ({n}極)"),
            "connector",
            "J",
            &["connector", "plug", "コネクタ", "接続器"],
            primitives,
            pins,
        ));
    }
    if let Some(rest) = id.strip_prefix("terminal_block_") {
        if let Some((n, levels)) = parse_multilevel_terminal_block(rest) {
            return Some(terminal_block_symbol(id, n, levels));
        }
        if let Some(n) = parse(rest) {
            return Some(terminal_block_symbol(id, n, 1));
        }
    }
    plc_module_symbol(id)
}

/// symbol_idから定義を解決する。**同梱 → 動的生成 → ユーザーライブラリ**の順。
///
/// 同梱を最優先にするのは、ユーザーが置いたファイルで同梱の記号が黙って
/// 差し替わらないようにするため (id衝突は[`crate::symbol_library::validate`]が拒否する)。
pub fn resolve_symbol(id: &str) -> Option<SymbolDef> {
    builtin_symbols()
        .into_iter()
        .find(|s| s.id == id)
        .or_else(|| dynamic_symbol(id))
        .or_else(|| crate::symbol_library::find(id))
}

/// 配置済みシンボル1個の定義を解決する。
///
/// ふつうは`symbol_id`でライブラリを引くだけだが、ブロック ([`crate::block`]) は
/// 形がインスタンスの属性 (`block_pins` / `block_size`) で決まるので、そこから生成する。
/// 属性が壊れていて生成できないブロックは`None`(描かれない)。
/// 図面へ入る前に [`crate::command::Engine`] が同じ検証で弾くので、通常は起こらない。
pub fn instance_symbol_def<'a>(
    inst: &crate::model::SymbolInstance,
    defs: &'a [SymbolDef],
) -> Option<std::borrow::Cow<'a, SymbolDef>> {
    if inst.symbol_id == crate::block::BLOCK_SYMBOL_ID {
        return crate::block::block_symbol(&inst.attrs)
            .ok()
            .map(std::borrow::Cow::Owned);
    }
    defs.iter()
        .find(|d| d.id == inst.symbol_id)
        .map(|d| keyed_def(inst, d))
}

/// ピンの鍵 (ネットリスト・`get_pins`・`connect_pins`・電線リストが使う番号) を決める。
/// 貫通のシンボル (コネクタの接点) は、インスタンスの値 (極の番号) の前後の空白を除いたものが鍵で、
/// 値が空なら定義のピン番号 (今までの 1) のまま。ほかのシンボルは定義のピン番号そのもの。
/// 参照記号 (コネクタ名) が同じ接点どうしを、極の番号で区別するための唯一の決め方で、全ての呼び出し側がこれを通る。
pub fn through_pin_key(inst: &crate::model::SymbolInstance, def: &SymbolDef, pin_no: &str) -> String {
    if def.through {
        let pole = inst.value.trim();
        if !pole.is_empty() {
            return pole.to_string();
        }
    }
    pin_no.to_string()
}

/// インスタンスに合わせてピン番号を [`through_pin_key`] にした定義。貫通でない定義や極の無い接点は借りたまま返す。
fn keyed_def<'a>(inst: &crate::model::SymbolInstance, def: &'a SymbolDef) -> std::borrow::Cow<'a, SymbolDef> {
    if !def.through || inst.value.trim().is_empty() {
        return std::borrow::Cow::Borrowed(def);
    }
    let mut own = def.clone();
    for pin in &mut own.pins {
        pin.number = through_pin_key(inst, def, &pin.number);
    }
    std::borrow::Cow::Owned(own)
}

/// シンボル定義の索引。`symbol_id`引きを速くしつつ、ブロックだけはインスタンスの
/// 属性から定義を作る ([`instance_symbol_def`] と同じ規則)。
pub struct DefIndex<'a> {
    by_id: std::collections::BTreeMap<&'a str, &'a SymbolDef>,
}

impl<'a> DefIndex<'a> {
    pub fn new(defs: &'a [SymbolDef]) -> Self {
        Self {
            by_id: defs.iter().map(|d| (d.id.as_str(), d)).collect(),
        }
    }

    /// 登録された定義そのもの (ピン番号を極の番号にしていない)。ブロックは対象外で`None`。
    /// KiCad・DXFへの書き出しが、1つのライブラリ記号を全インスタンスで共有するために使う。
    pub fn library_def(&self, inst: &crate::model::SymbolInstance) -> Option<&'a SymbolDef> {
        if inst.symbol_id == crate::block::BLOCK_SYMBOL_ID {
            return None;
        }
        self.by_id.get(inst.symbol_id.as_str()).copied()
    }

    /// 配置済みシンボルの定義。貫通のシンボルは、ピン番号を極の番号にした写し。
    pub fn get(
        &self,
        inst: &crate::model::SymbolInstance,
    ) -> Option<std::borrow::Cow<'a, SymbolDef>> {
        if inst.symbol_id == crate::block::BLOCK_SYMBOL_ID {
            return crate::block::block_symbol(&inst.attrs)
                .ok()
                .map(std::borrow::Cow::Owned);
        }
        let def = self.by_id.get(inst.symbol_id.as_str()).copied()?;
        if def.net_from_value {
            // 値から取るネット名は、インスタンスごとに違う。名前を入れた写しを返す (空白だけなら名前なし)
            let mut own = def.clone();
            own.net = Some(inst.value.trim().to_string());
            return Some(std::borrow::Cow::Owned(own));
        }
        Some(keyed_def(inst, def))
    }

    /// `symbol_id`だけで引く(ブロックは見本の定義になる)。
    pub fn by_id(&self, id: &str) -> Option<&'a SymbolDef> {
        self.by_id.get(id).copied()
    }
}

/// シートの描画・ネットリストに必要な全シンボル定義
/// (同梱+使用中の動的+使用中のユーザーシンボル)を集める。
///
/// 図面はシンボル定義のスナップショットを持たず`symbol_id`で参照するだけなので、
/// ユーザーシンボルを編集すると**すでに置いてある部品もここから新しい定義で描かれる**。
pub fn sheet_symbol_defs(sheet: &crate::model::Sheet) -> Vec<SymbolDef> {
    let mut defs = builtin_symbols();
    let mut seen: std::collections::BTreeSet<&str> =
        defs.iter().map(|d| d.id.as_str()).collect();
    let mut ids: Vec<&str> = Vec::new();
    for e in sheet.entities.values() {
        if let crate::model::Entity::Symbol(s) = e {
            if !seen.contains(s.symbol_id.as_str()) {
                seen.insert(s.symbol_id.as_str());
                ids.push(s.symbol_id.as_str());
            }
        }
    }
    if ids.is_empty() {
        return defs;
    }
    // 動的生成で解決できないidだけユーザーライブラリを1回読む
    let mut user: Option<crate::symbol_library::SymbolLibrary> = None;
    for id in ids {
        if let Some(def) = dynamic_symbol(id) {
            defs.push(def);
            continue;
        }
        let library = user.get_or_insert_with(crate::symbol_library::list);
        if let Some(def) = library.symbols.iter().find(|s| s.id == id) {
            defs.push(def.clone());
        }
    }
    defs
}

/// 図面の計算がユーザーシンボルの置き場を読むか。同梱でも極数可変でもないidの部品が1つでもあれば読む
/// (置き場に無いidでも、後からファイルを置けば結果が変わる)。
pub fn reads_user_library(project: &crate::model::Project) -> bool {
    let mut seen: std::collections::HashSet<String> = builtin_symbols().into_iter().map(|d| d.id).collect();
    project.sheets.iter().flat_map(|s| s.entities.values()).any(|e| match e {
        crate::model::Entity::Symbol(s) if !seen.contains(&s.symbol_id) => {
            seen.insert(s.symbol_id.clone());
            dynamic_symbol(&s.symbol_id).is_none()
        }
        _ => false,
    })
}

/// テスト用: ピン1本 (ローカル原点) で、指定のネット名を持つ印のシンボル定義。
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub fn test_net_mark(id: &str, net: &str) -> SymbolDef {
    SymbolDef {
        id: id.into(),
        name: "Net mark".into(),
        name_ja: "ネットの印".into(),
        category: "user".into(),
        ref_prefix: "GND".into(),
        keywords: vec![],
        primitives: vec![Primitive::Line { pts: vec![p(-2.5, 0.0), p(2.5, 0.0)] }],
        pins: vec![PinDef { number: "1".into(), name: String::new(), at: p(0.0, 0.0), dir: PinDir::Up, contacts: vec![] }],
        text_slots: vec![],
        free_pins: false,
        net: Some(net.into()),
        net_from_value: false,
        through: false,
        sim: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every bundled symbol has a unique id and at least one pin.
    /// 同梱シンボルはすべて一意のidを持ち、最低1つのピンを持つ。
    #[test]
    fn builtin_symbols_have_unique_ids_and_pins() {
        let syms = builtin_symbols();
        assert!(syms.len() >= 10);
        let mut ids: Vec<_> = syms.iter().map(|s| s.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), syms.len(), "duplicate symbol ids");
        for s in &syms {
            assert!(!s.pins.is_empty(), "symbol {} has no pins", s.id);
        }
    }

    /// A parametric terminal block (e.g. 8 poles) has one left and one right connection point per terminal, all on the 2.5 mm grid and vertically centered.
    /// ピン数可変の端子台(例: 8極)は端子ごとに左右1点ずつの接続点を持ち、すべて2.5mmグリッド上・上下中央揃えになる。
    #[test]
    fn dynamic_terminal_block_has_through_pins_on_grid() {
        let def = resolve_symbol("terminal_block_8p").expect("dynamic terminal block");
        assert_eq!(def.ref_prefix, "TB");
        // 8端子 x 左右2接続点 = 16ピン、各番号がちょうど2回
        assert_eq!(def.pins.len(), 16);
        for i in 1..=8 {
            let same: Vec<_> = def
                .pins
                .iter()
                .filter(|p| p.number == i.to_string())
                .collect();
            assert_eq!(same.len(), 2, "terminal {i}");
            // 左右対称
            assert!((same[0].at.x + same[1].at.x).abs() < 1e-9);
            assert!((same[0].at.y - same[1].at.y).abs() < 1e-9);
        }
        // 全ピン2.5mmグリッド上、中央揃え(y合計=0)
        let mut ysum: f64 = 0.0;
        for p in &def.pins {
            assert!((p.at.x / 2.5 - (p.at.x / 2.5).round()).abs() < 1e-9, "{:?}", p.at);
            assert!((p.at.y / 2.5 - (p.at.y / 2.5).round()).abs() < 1e-9, "{:?}", p.at);
            ysum += p.at.y;
        }
        assert!(ysum.abs() < 1e-9);
    }

    /// A multi-level terminal block (8 poles, 2 levels) numbers its pins with a level letter (1a, 1b, 2a, ... 8b), one pin number per terminal and two connection points each, like a single-level block.
    /// 多段端子台(8極2段)は段記号付きのピン番号(1a,1b,2a,…8b)を持ち、単段と同じく1端子=1ピン番号・左右2接続点になる。
    #[test]
    fn dynamic_multilevel_terminal_block_numbers_pins_with_level_letters() {
        let def = resolve_symbol("terminal_block_8p_2l").expect("多段端子台");
        assert_eq!(def.ref_prefix, "TB");
        assert_eq!(def.pins.len(), 8 * 2 * 2, "8極x2段 x 左右2接続点");
        let numbers: std::collections::BTreeSet<String> =
            def.pins.iter().map(|p| p.number.clone()).collect();
        let expected: std::collections::BTreeSet<String> = (1..=8)
            .flat_map(|n| [format!("{n}a"), format!("{n}b")])
            .collect();
        assert_eq!(numbers, expected);
        // 貫通端子: 同じ番号の左右ピンは端子の中心をはさんで向かい合う
        for no in &numbers {
            let same: Vec<_> = def.pins.iter().filter(|p| &p.number == no).collect();
            assert_eq!(same.len(), 2, "{no}");
            assert!((same[1].at.x - same[0].at.x - 5.0).abs() < 1e-9, "{no}");
            assert!((same[0].at.y - same[1].at.y).abs() < 1e-9, "{no}");
        }
    }

    /// A multi-level terminal block is drawn as side-by-side terminal columns, one column per level, so a 3-level block has three columns of terminals evenly spaced left to right.
    /// 多段端子台は段ごとに1列の端子が横に並ぶ形で描かれ、3段なら3列が左から等間隔に並ぶ。
    #[test]
    fn a_multilevel_terminal_block_draws_one_terminal_column_per_level() {
        for (levels, letters) in [(2usize, vec!['a', 'b']), (3, vec!['a', 'b', 'c'])] {
            let def = resolve_symbol(&format!("terminal_block_4p_{levels}l")).expect("多段端子台");
            // 段ごとに外形が1本 (=列が1本) ある
            let rects = def
                .primitives
                .iter()
                .filter(|p| matches!(p, Primitive::Rect { .. }))
                .count();
            assert_eq!(rects, levels, "{levels}段=外形{levels}本");
            // 各段の列の中心Xは TERMINAL_LEVEL_PITCH 間隔で左から順に並ぶ
            let centers: Vec<f64> = letters
                .iter()
                .map(|letter| {
                    let xs: Vec<f64> = def
                        .pins
                        .iter()
                        .filter(|p| p.number.ends_with(*letter))
                        .map(|p| p.at.x)
                        .collect();
                    let lo = xs.iter().cloned().fold(f64::INFINITY, f64::min);
                    let hi = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                    assert!((hi - lo - 5.0).abs() < 1e-9, "1列の幅は5mm: {xs:?}");
                    (lo + hi) / 2.0
                })
                .collect();
            for w in centers.windows(2) {
                assert!(
                    (w[1] - w[0] - TERMINAL_LEVEL_PITCH).abs() < 1e-9,
                    "列の間隔: {centers:?}"
                );
            }
            let sum: f64 = centers.iter().sum();
            assert!(sum.abs() < 1e-9, "列全体は左右中央揃え: {centers:?}");
        }
    }

    /// Every terminal of the same pole sits on one row across all levels, so 1a and 1b share a row and the rows keep the 5 mm pitch of a single-level block.
    /// 同じ極の端子は段が違っても同じ行に並ぶので、1aと1bは同じ高さになり、行のピッチは単段と同じ5mmのままになる。
    #[test]
    fn every_level_of_the_same_pole_sits_on_one_row() {
        let def = resolve_symbol("terminal_block_4p_2l").expect("多段端子台");
        let row_y = |no: &str| {
            def.pins
                .iter()
                .find(|p| p.number == no)
                .unwrap_or_else(|| panic!("端子 {no}"))
                .at
                .y
        };
        for pole in 1..=4 {
            assert!(
                (row_y(&format!("{pole}a")) - row_y(&format!("{pole}b"))).abs() < 1e-9,
                "{pole}aと{pole}bは同じ行"
            );
        }
        for pole in 1..4 {
            assert!((row_y(&format!("{}a", pole + 1)) - row_y(&format!("{pole}a")) - 5.0).abs() < 1e-9);
        }
    }

    /// Every connection point of a multi-level terminal block sits on the 2.5 mm grid, and no two terminals share a connection point, so a wire can always reach each terminal on its own.
    /// 多段端子台の接続点はすべて2.5mmグリッド上にあり、別の端子どうしが同じ点を共有することはないので、どの端子にも別々に配線できる。
    #[test]
    fn multilevel_terminal_block_pins_are_on_the_grid_and_never_coincide() {
        // 段数1は`_1l`という別名idを作らないので対象外 (単段は`terminal_block_4p`で別に検証済み)。
        for levels in 2..=TERMINAL_LEVEL_MAX {
            let def = resolve_symbol(&format!("terminal_block_4p_{levels}l")).expect("端子台");
            let mut seen: std::collections::HashMap<(i64, i64), String> = Default::default();
            for p in &def.pins {
                assert!((p.at.x / 2.5 - (p.at.x / 2.5).round()).abs() < 1e-9, "{:?}", p.at);
                assert!((p.at.y / 2.5 - (p.at.y / 2.5).round()).abs() < 1e-9, "{:?}", p.at);
                let key = ((p.at.x * 1000.0).round() as i64, (p.at.y * 1000.0).round() as i64);
                if let Some(other) = seen.insert(key, p.number.clone()) {
                    assert_eq!(other, p.number, "別の端子が同じ接続点を共有している: {:?}", p.at);
                }
            }
        }
    }

    /// A terminal block asking for 0 or 4 levels (outside the 1-3 range) is rejected as an unknown symbol, the same way an out-of-range pole count is.
    /// 段数が0や4(1〜3の範囲外)の端子台は、極数が範囲外のときと同様に未知のシンボルとして拒否される。
    #[test]
    fn multilevel_terminal_block_rejects_level_count_outside_one_to_three() {
        assert!(resolve_symbol("terminal_block_8p_0l").is_none());
        assert!(resolve_symbol("terminal_block_8p_4l").is_none());
    }

    /// "terminal_block_8p_1l" is rejected as an unknown symbol, not accepted as an alias of "terminal_block_8p": a single-level terminal block has exactly one spelling of its symbol_id (Task 3).
    /// `terminal_block_8p_1l`は`terminal_block_8p`の別名として受け付けず、未知のシンボルとして拒否する: 単段端子台のsymbol_idの綴りは1通りだけにする (Task 3 多段端子の生成・解除)。
    #[test]
    fn multilevel_terminal_block_rejects_the_one_level_alias_spelling() {
        assert!(resolve_symbol("terminal_block_8p_1l").is_none());
    }

    /// The single-level terminal block id keeps its plain numeric pin numbers (1, 2, ...) exactly as before, unaffected by the new multi-level id shape, so existing projects stay valid.
    /// 単段の端子台id(`terminal_block_{n}p`)は多段対応の追加後もそのままの数字だけのピン番号(1,2,…)を持ち、既存プロジェクトは有効なまま使える。
    #[test]
    fn single_level_terminal_block_id_is_unaffected_by_multilevel_support() {
        let def = resolve_symbol("terminal_block_8p").expect("単段端子台");
        assert!(def.pins.iter().all(|p| p.number.chars().all(|c| c.is_ascii_digit())));
        assert_eq!(
            def.pins.iter().map(|p| p.number.clone()).collect::<std::collections::BTreeSet<_>>().len(),
            8
        );
    }

    /// connector_2p generated dynamically has exactly the same pin coordinates as the old static definition, so existing drawings are unaffected.
    /// 動的生成のconnector_2pは旧静的定義と完全に同じピン座標を持ち、既存図面に影響しない。
    #[test]
    fn dynamic_connector_2p_matches_legacy_static_def() {
        // 旧静的connector_2pと同一のピン座標(既存図面の互換性)
        let def = resolve_symbol("connector_2p").expect("dynamic connector");
        assert_eq!(def.ref_prefix, "J");
        let pins: Vec<_> = def.pins.iter().map(|p| (p.number.as_str(), p.at.x, p.at.y)).collect();
        assert_eq!(pins, vec![("1", 7.5, -2.5), ("2", 7.5, 2.5)]);
    }

    /// resolve_symbol finds built-in ids, and rejects malformed or out-of-range dynamic ids (0 poles, 51 poles, missing count).
    /// resolve_symbolは同梱idを見つけ、不正・範囲外の動的ID(0極・51極・数値なし)は拒否する。
    #[test]
    fn resolve_symbol_rejects_invalid_ids_and_finds_builtins() {
        assert!(resolve_symbol("resistor").is_some());
        assert!(resolve_symbol("connector_0p").is_none());
        assert!(resolve_symbol("connector_51p").is_none());
        assert!(resolve_symbol("connector_p").is_none());
        assert!(resolve_symbol("terminal_block_xp").is_none());
        assert!(resolve_symbol("unknown").is_none());
    }

    /// sheet_symbol_defs returns the built-in library plus definitions for every dynamic symbol actually used on the sheet.
    /// sheet_symbol_defsは同梱ライブラリに加え、シートで実際に使われている動的シンボルの定義を返す。
    #[test]
    fn sheet_symbol_defs_includes_dynamic_ids_in_use() {
        use crate::model::*;
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let s = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: uuid::Uuid::new_v4(),
            symbol_id: "terminal_block_3p".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        sheet.entities.insert(s.id(), s);
        let defs = sheet_symbol_defs(&sheet);
        assert!(defs.iter().any(|d| d.id == "resistor"), "builtin含む");
        assert!(defs.iter().any(|d| d.id == "terminal_block_3p"), "使用中の動的ID含む");
    }

    /// Only a drawing with a part that is neither built in nor made on the fly depends on the user's symbol folder, even if that symbol is missing there.
    /// ユーザーシンボルの置き場に左右されるのは、同梱でも極数可変でもない記号の部品がある図面だけ (置き場にその記号が無い場合も含む)。
    #[test]
    fn only_a_drawing_with_user_symbols_reads_the_library() {
        let mut project = crate::model::Project::new("a");
        let mut add = |symbol_id: &str| {
            let part: crate::model::Entity = serde_json::from_value(serde_json::json!({
                "kind": "symbol", "id": uuid::Uuid::new_v4(), "symbol_id": symbol_id, "at": { "x": 50.0, "y": 50.0 },
                "rotation": 0, "mirror": false, "reference": "X1", "value": "",
            }))
            .unwrap();
            project.sheets[0].entities.insert(part.id(), part);
            reads_user_library(&project)
        };
        assert!(!add("resistor"));
        assert!(!add("terminal_block_8p"));
        assert!(add("my_missing_symbol"));
    }

    /// A PLC input module symbol (e.g. 16 points) is a tall box with one connection point per I/O point on its left side, all on the 2.5 mm grid.
    /// PLC入力モジュールのシンボル (例: 16点) は縦長の箱で、左側に点数ぶんの接続点が2.5mmグリッド上に並ぶ。
    #[test]
    fn a_plc_input_module_has_one_connection_point_per_io_point() {
        let def = resolve_symbol("plc_di_16p").expect("PLC入力モジュール");
        assert_eq!(def.ref_prefix, "PLC");
        assert_eq!(def.category, "plc");
        assert_eq!(def.pins.len(), 16);
        // ピン番号は点番号 (1〜16)、全て左向き・左端に揃う
        let numbers: Vec<String> = def.pins.iter().map(|p| p.number.clone()).collect();
        assert_eq!(numbers[0], "1");
        assert_eq!(numbers[15], "16");
        assert!(def.pins.iter().all(|p| p.dir == PinDir::Left));
        assert!(def.pins.windows(2).all(|w| w[0].at.x == w[1].at.x), "左端に一列");
        // 点ピッチは一定で、全ピンが2.5mmグリッド上・上下中央揃え
        let pitch = def.pins[1].at.y - def.pins[0].at.y;
        assert!((pitch - PLC_POINT_PITCH_MM).abs() < 1e-9, "点ピッチ: {pitch}");
        let mut ysum = 0.0;
        for p in &def.pins {
            assert!((p.at.x / 2.5 - (p.at.x / 2.5).round()).abs() < 1e-9, "{:?}", p.at);
            assert!((p.at.y / 2.5 - (p.at.y / 2.5).round()).abs() < 1e-9, "{:?}", p.at);
            ysum += p.at.y;
        }
        assert!(ysum.abs() < 1e-9, "上下中央揃え");
    }

    /// A split piece of a PLC module, plc_di_{n}p_s{start}, numbers its points from the start point, so its pins carry the module's own point numbers.
    /// PLCモジュールの分割片 plc_di_{n}p_s{start} は点番号を開始点から振るので、ピンにはモジュール本来の点番号が付く。
    #[test]
    fn a_split_plc_module_piece_numbers_its_points_from_the_start() {
        let piece = resolve_symbol("plc_di_4p_s13").expect("分割片");
        let numbers: Vec<&str> = piece.pins.iter().map(|p| p.number.as_str()).collect();
        assert_eq!(numbers, ["13", "14", "15", "16"]);
        let whole = resolve_symbol("plc_di_4p").unwrap();
        assert_eq!(
            piece.pins.iter().map(|p| p.at).collect::<Vec<_>>(),
            whole.pins.iter().map(|p| p.at).collect::<Vec<_>>(),
            "形は同じ点数のモジュールと同じ"
        );
        assert!(resolve_symbol("plc_do_8p_s57").is_some(), "57〜64は上限内");
        for bad in ["plc_di_8p_s58", "plc_di_4p_s0", "plc_di_4p_sx"] {
            assert!(resolve_symbol(bad).is_none(), "{bad}");
        }
    }

    /// PLC modules come in an input and an output flavour, and both carry the PLC reference prefix.
    /// PLCモジュールには入力用と出力用があり、どちらも参照記号の接頭辞はPLCになる。
    #[test]
    fn plc_modules_come_in_input_and_output_flavours() {
        let di = resolve_symbol("plc_di_8p").expect("入力8点");
        let d_o = resolve_symbol("plc_do_8p").expect("出力8点");
        assert_eq!(di.pins.len(), 8);
        assert_eq!(d_o.pins.len(), 8);
        assert_eq!(d_o.ref_prefix, "PLC");
        assert_ne!(di.name, d_o.name, "名称で入出力が区別できる");
        assert!(d_o.name.contains("output") || d_o.name_ja.contains("出力"));
    }

    /// PLC module symbols exist from 1 to 64 points; anything outside that range is not a symbol.
    /// PLCモジュールのシンボルは1〜64点まで作れ、その外の点数はシンボルとして存在しない。
    #[test]
    fn plc_module_point_counts_are_limited_to_one_through_sixty_four() {
        assert!(resolve_symbol("plc_di_1p").is_some());
        assert!(resolve_symbol("plc_di_64p").is_some());
        assert!(resolve_symbol("plc_di_0p").is_none());
        assert!(resolve_symbol("plc_di_65p").is_none());
        assert!(resolve_symbol("plc_do_xp").is_none());
    }

    /// The relay coil symbol carries the JIS coil terminal names A1 and A2 and the reference prefix K.
    /// リレーコイルのシンボルは、JISのコイル端子記号A1・A2と参照記号の接頭辞Kを持つ。
    #[test]
    fn relay_coil_has_a1_a2_terminals() {
        let def = resolve_symbol("relay_coil").expect("relay coil");
        assert_eq!(def.ref_prefix, "K");
        assert_eq!(def.category, "relay");
        let numbers: Vec<&str> = def.pins.iter().map(|p| p.number.as_str()).collect();
        assert_eq!(numbers, vec!["A1", "A2"]);
    }

    /// Both relay contact types (make and break) exist, share the coil's reference prefix, and have their two connection points on the 2.5 mm grid.
    /// リレー接点はa接点・b接点の2種類があり、コイルと同じ参照記号の接頭辞を持ち、2つの接続点が2.5mmグリッド上にある。
    #[test]
    fn relay_contacts_come_in_make_and_break_types() {
        let no = resolve_symbol("relay_contact_no").expect("a接点");
        let nc = resolve_symbol("relay_contact_nc").expect("b接点");
        for def in [&no, &nc] {
            assert_eq!(def.ref_prefix, "K");
            assert_eq!(def.category, "relay");
            assert_eq!(def.pins.len(), 2, "{}", def.id);
            for pin in &def.pins {
                assert!((pin.at.x.abs() - 7.5).abs() < 1e-9, "{} {:?}", def.id, pin.at);
                assert!((pin.at.y / 2.5 - (pin.at.y / 2.5).round()).abs() < 1e-9);
            }
        }
        // b接点は接点を横切る線が1本多く、a接点と図形が違う
        assert!(nc.primitives.len() > no.primitives.len(), "b接点はa接点と区別できる図形");
    }

    /// Symbol definitions serialize to JSON and back without loss.
    /// シンボル定義はJSONに往復変換しても失われない。
    #[test]
    fn symbol_json_roundtrip() {
        let syms = builtin_symbols();
        let json = serde_json::to_string(&syms).unwrap();
        let back: Vec<SymbolDef> = serde_json::from_str(&json).unwrap();
        assert_eq!(back.len(), syms.len());
    }

    // ---- M4フェーズ3: ライブラリ拡充 (JIS C 0617 / IEC 60617) ----

    fn def(id: &str) -> SymbolDef {
        resolve_symbol(id).unwrap_or_else(|| panic!("シンボル {id} が無い"))
    }

    /// ピン番号→座標の一覧 (番号順)。
    fn pin_map(def: &SymbolDef) -> Vec<(String, f64, f64)> {
        let mut v: Vec<(String, f64, f64)> = def
            .pins
            .iter()
            .map(|p| (p.number.clone(), p.at.x, p.at.y))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.total_cmp(&b.2)));
        v
    }

    fn dir_of(def: &SymbolDef, number: &str) -> PinDir {
        def.pins.iter().find(|p| p.number == number).expect("pin").dir
    }

    /// The bundled library covers the JIS C 0617 main symbols at a 50-symbol scale, with unique ids.
    /// 同梱ライブラリはJIS C 0617の主要記号を50種規模で網羅し、idはすべて一意である。
    #[test]
    fn library_covers_the_main_jis_symbols() {
        let syms = builtin_symbols();
        assert!(syms.len() >= 45, "同梱記号は45種以上 (実際 {})", syms.len());
        let mut ids: Vec<&str> = syms.iter().map(|s| s.id.as_str()).collect();
        ids.sort_unstable();
        let unique = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), unique, "idの重複");
    }

    /// Every pin sits on the 2.5 mm grid, has a unique number per connection point, and points away from the body of the symbol.
    /// すべてのピンは2.5mmグリッド上にあり、接続点ごとに番号が決まっていて、シンボル本体の外側を向いている。
    #[test]
    fn every_pin_is_on_the_grid_and_points_outwards() {
        for s in builtin_symbols() {
            let (min, max) = local_bounds(&s);
            let cx = (min.x + max.x) / 2.0;
            let cy = (min.y + max.y) / 2.0;
            for pin in &s.pins {
                assert!(!pin.number.is_empty(), "{}: 空のピン番号", s.id);
                for v in [pin.at.x, pin.at.y] {
                    assert!(
                        (v / 2.5 - (v / 2.5).round()).abs() < 1e-9,
                        "{}: ピン{}がグリッド外 {:?}",
                        s.id,
                        pin.number,
                        pin.at
                    );
                }
                let (dx, dy) = (pin.at.x - cx, pin.at.y - cy);
                let expect = if dx.abs() >= dy.abs() {
                    if dx >= 0.0 { PinDir::Right } else { PinDir::Left }
                } else if dy >= 0.0 {
                    PinDir::Down
                } else {
                    PinDir::Up
                };
                assert_eq!(pin.dir, expect, "{}: ピン{}の方向", s.id, pin.number);
            }
        }
    }

    /// Every symbol carries the four attribute slots (reference, part number, description, rating) placed clear of its outline.
    /// すべてのシンボルは4つの属性スロット(参照記号・型番・説明・定格)を持ち、外形に重ならない位置に置かれる。
    #[test]
    fn every_symbol_exposes_the_standard_attribute_slots() {
        for s in builtin_symbols() {
            let keys: Vec<&str> = s.text_slots.iter().map(|t| t.key.as_str()).collect();
            assert_eq!(keys, vec![SLOT_TAG, SLOT_PART, SLOT_DESC, SLOT_RATING], "{}", s.id);
            let (min, max) = local_bounds(&s);
            for slot in &s.text_slots {
                assert!(slot.height > 0.0, "{}: スロット{}の文字高", s.id, slot.key);
                let above = slot.at.y < min.y;
                let below = slot.at.y > max.y;
                assert!(above || below, "{}: スロット{}が外形に重なる", s.id, slot.key);
            }
        }
    }

    /// Symbols are listed grouped by category in the display order used by the insert dialog, and every symbol is searchable by English and Japanese keywords.
    /// シンボルは部品挿入ダイアログの表示順にカテゴリごとまとまって並び、英語・日本語のキーワードで検索できる。
    #[test]
    fn symbols_are_grouped_by_category_in_display_order() {
        let syms = builtin_symbols();
        let mut seen: Vec<&str> = Vec::new();
        for s in &syms {
            assert!(
                CATEGORY_ORDER.contains(&s.category.as_str()),
                "{}: 未知のカテゴリ {}",
                s.id,
                s.category
            );
            if seen.last() != Some(&s.category.as_str()) {
                assert!(
                    !seen.contains(&s.category.as_str()),
                    "{}: カテゴリ {} が離れて現れる",
                    s.id,
                    s.category
                );
                seen.push(s.category.as_str());
            }
        }
        let order: Vec<&str> = CATEGORY_ORDER
            .iter()
            .copied()
            .filter(|c| seen.contains(c))
            .collect();
        assert_eq!(seen, order, "カテゴリの並び順");
        for s in &syms {
            assert!(!s.keywords.is_empty(), "{}: 検索キーワードが無い", s.id);
            assert!(
                s.keywords.iter().any(|k| k.is_ascii()),
                "{}: 英語キーワードが無い",
                s.id
            );
            assert!(
                s.keywords.iter().any(|k| !k.is_ascii()),
                "{}: 日本語キーワードが無い",
                s.id
            );
        }
    }

    /// The symbols shipped in the first version keep their id, category, reference prefix, pin numbers and pin positions, so drawings made before the library grew still render identically.
    /// 初版から同梱している記号はid・カテゴリ・参照記号の接頭辞・ピン番号・ピン位置が変わらないため、ライブラリ拡充前に描いた図面もそのまま同じに描画される。
    #[test]
    fn legacy_symbols_keep_their_definition() {
        let lr = |n1: &str, n2: &str| {
            vec![(n1.to_string(), -7.5, 0.0), (n2.to_string(), 7.5, 0.0)]
        };
        let legacy: Vec<(&str, &str, &str, usize, Vec<(String, f64, f64)>)> = vec![
            ("resistor", "passive", "R", 3, lr("1", "2")),
            ("fuse", "protection", "F", 2, lr("1", "2")),
            ("capacitor", "passive", "C", 4, lr("1", "2")),
            ("diode", "semiconductor", "D", 4, lr("1", "2")),
            ("led", "semiconductor", "LED", 8, lr("1", "2")),
            ("switch_spst", "switch", "SW", 5, lr("1", "2")),
            ("pushbutton_no", "switch", "PB", 7, lr("1", "2")),
            ("relay_coil", "relay", "K", 3, lr("A1", "A2")),
            ("relay_contact_no", "relay", "K", 3, lr("1", "2")),
            ("relay_contact_nc", "relay", "K", 4, lr("1", "2")),
            ("lamp", "output", "L", 5, lr("1", "2")),
            ("motor", "output", "M", 4, lr("1", "2")),
            ("battery", "power", "BT", 5, lr("1", "2")),
            ("ground", "power", "GND", 4, vec![("1".into(), 0.0, 0.0)]),
            ("terminal", "connector", "T", 2, vec![("1".into(), 5.0, 0.0)]),
        ];
        for (id, category, prefix, prims, pins) in legacy {
            let d = def(id);
            assert_eq!(d.category, category, "{id}");
            assert_eq!(d.ref_prefix, prefix, "{id}");
            assert_eq!(d.primitives.len(), prims, "{id}: 図形の数");
            assert_eq!(pin_map(&d), pins, "{id}: ピン");
        }
    }

    /// The three-pole contactor draws one make contact per pole with the contactor半円, terminals 1/2, 3/4, 5/6 and a dashed mechanical link.
    /// 電磁接触器(3極)は極ごとにコンタクタの半円付きa接点を描き、端子は1/2・3/4・5/6、極をつなぐ連動線は破線で表す。
    #[test]
    fn contactor_3p_has_three_ganged_main_contacts() {
        let d = def("contactor_3p");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("relay", "K"));
        assert_eq!(
            pin_map(&d),
            vec![
                ("1".into(), -5.0, -7.5),
                ("2".into(), -5.0, 7.5),
                ("3".into(), 0.0, -7.5),
                ("4".into(), 0.0, 7.5),
                ("5".into(), 5.0, -7.5),
                ("6".into(), 5.0, 7.5),
            ]
        );
        assert_eq!(dir_of(&d, "1"), PinDir::Up);
        assert_eq!(dir_of(&d, "2"), PinDir::Down);
        // 極ごとに1つ、固定接点のコンタクタ半円
        let arcs = d.primitives.iter().filter(|p| matches!(p, Primitive::Arc { .. })).count();
        assert_eq!(arcs, 3, "コンタクタ半円は極ごとに1つ");
    }

    /// The single-pole circuit breaker (MCB) is a make contact whose fixed contact carries the breaker cross, with terminals 1 and 2.
    /// 単極の配線用遮断器(MCB)は固定接点に遮断器の×印を付けたa接点で、端子は1と2である。
    #[test]
    fn circuit_breaker_1p_marks_the_fixed_contact_with_a_cross() {
        let d = def("breaker_1p");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("protection", "CB"));
        assert_eq!(pin_map(&d), vec![("1".into(), 0.0, -7.5), ("2".into(), 0.0, 7.5)]);
        assert_eq!(dir_of(&d, "1"), PinDir::Up);
    }

    /// The two- and three-pole circuit breakers repeat the pole at a 5 mm pitch and number the terminals 1/2, 3/4 (and 5/6).
    /// 2極・3極の配線用遮断器は極を5mmピッチで並べ、端子を1/2・3/4(・5/6)と振る。
    #[test]
    fn circuit_breaker_multipole_numbers_terminals_by_pole() {
        let d2 = def("breaker_2p");
        assert_eq!(
            pin_map(&d2),
            vec![
                ("1".into(), -2.5, -7.5),
                ("2".into(), -2.5, 7.5),
                ("3".into(), 2.5, -7.5),
                ("4".into(), 2.5, 7.5),
            ]
        );
        let d3 = def("breaker_3p");
        assert_eq!(d3.pins.len(), 6);
        assert_eq!(pin_map(&d3)[4], ("5".into(), 5.0, -7.5));
    }

    /// The disconnector marks its fixed contact with a short bar at right angles to the blade instead of the breaker cross.
    /// 断路器は固定接点を、遮断器の×印ではなく可動接点に直交する短い棒で表す。
    #[test]
    fn disconnector_marks_the_fixed_contact_with_a_bar() {
        let d = def("disconnector_1p");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("protection", "DS"));
        assert_eq!(pin_map(&d), vec![("1".into(), 0.0, -7.5), ("2".into(), 0.0, 7.5)]);
        // ×印(2本)を持つ遮断器より図形が少ない = 短棒1本で表している
        assert!(d.primitives.len() < def("breaker_1p").primitives.len());
    }

    /// The three-pole disconnector gangs three blades with terminals 1/2, 3/4, 5/6.
    /// 3極の断路器は3つの可動接点を連動させ、端子は1/2・3/4・5/6になる。
    #[test]
    fn disconnector_3p_gangs_three_blades() {
        let d = def("disconnector_3p");
        assert_eq!(d.ref_prefix, "DS");
        assert_eq!(d.pins.len(), 6);
        assert_eq!(pin_map(&d)[5], ("6".into(), 5.0, 7.5));
    }

    /// The break-contact pushbutton keeps the two connection points of the make type and adds the button actuator.
    /// b接点の押しボタンは、a接点と同じ2つの接続点を持ち、押しボタンの操作子が付く。
    #[test]
    fn pushbutton_nc_is_a_break_contact_with_a_button_actuator() {
        let d = def("pushbutton_nc");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("switch", "PB"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(d.primitives.len() > def("relay_contact_nc").primitives.len(), "操作子の分だけ図形が多い");
    }

    /// The emergency stop is a break contact with the mushroom head actuator, so it opens the circuit when hit.
    /// 非常停止は、きのこ形の頭部を持つb接点で、叩くと回路が開く。
    #[test]
    fn emergency_stop_is_a_break_contact_with_a_mushroom_head() {
        let d = def("emergency_stop");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("switch", "PB"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(
            d.primitives.iter().any(|p| matches!(p, Primitive::Arc { .. })),
            "きのこ形の頭部は半円で描く"
        );
    }

    /// The changeover switch has one common terminal and two fixed contacts, with the blade resting on the break side while it is not operated.
    /// 切替スイッチは共通端子1つと固定接点2つを持ち、操作していない状態では可動接点がb接点側に載っている。
    #[test]
    fn switch_spdt_has_a_common_and_two_fixed_contacts() {
        let d = def("switch_spdt");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("switch", "SW"));
        assert_eq!(
            pin_map(&d),
            vec![
                ("1".into(), -7.5, 0.0),
                ("2".into(), 7.5, -2.5),
                ("3".into(), 7.5, 2.5),
            ]
        );
        assert_eq!(dir_of(&d, "1"), PinDir::Left);
        assert_eq!(dir_of(&d, "2"), PinDir::Right);
    }

    /// The three-position switch shows the blade in the neutral centre position, touching neither fixed contact.
    /// 3位置切替スイッチは可動接点が中立位置にあり、どちらの固定接点にも接触していない状態で描く。
    #[test]
    fn switch_3pos_shows_the_blade_in_neutral() {
        let d = def("switch_3pos");
        assert_eq!(d.pins.len(), 3);
        assert_eq!(d.ref_prefix, "SW");
        // 中立の可動接点は水平 (y=0のまま終わる)
        let neutral = d.primitives.iter().any(|p| match p {
            Primitive::Line { pts } => {
                pts.len() == 2 && pts[0].y == 0.0 && pts[1].y == 0.0 && pts[1].x > 0.0 && pts[1].x < 2.5
            }
            _ => false,
        });
        assert!(neutral, "中立位置の可動接点");
    }

    /// The limit switch comes as a make and a break type, both driven by the position-switch actuator (a filled square on the rod).
    /// リミットスイッチはa接点・b接点の2種類があり、どちらも位置スイッチの操作子(ロッド先端の塗りつぶし四角)で動く。
    #[test]
    fn limit_switch_comes_in_make_and_break_types() {
        for id in ["limit_switch_no", "limit_switch_nc"] {
            let d = def(id);
            assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("switch", "LS"), "{id}");
            assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)], "{id}");
            assert!(
                d.primitives
                    .iter()
                    .any(|p| matches!(p, Primitive::Rect { filled: true, .. })),
                "{id}: 操作子の塗り四角"
            );
        }
        assert!(
            def("limit_switch_nc").primitives.len() > def("limit_switch_no").primitives.len(),
            "b接点はa接点と区別できる図形"
        );
    }

    /// The relay changeover contact uses the IEC terminal numbers 11 (common), 12 (break) and 14 (make).
    /// リレーの切替接点(c接点)は、IECの端子番号11(共通)・12(b接点)・14(a接点)を使う。
    #[test]
    fn relay_contact_co_uses_iec_terminal_numbers() {
        let d = def("relay_contact_co");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("relay", "K"));
        assert_eq!(
            pin_map(&d),
            vec![
                ("11".into(), -7.5, 0.0),
                ("12".into(), 7.5, 2.5),
                ("14".into(), 7.5, -2.5),
            ]
        );
    }

    /// The two-winding transformer draws both windings as arcs on either side of the core, with primary terminals 1/2 and secondary 3/4.
    /// 変圧器(2巻線)は鉄心を挟んで両側に巻線を半円で描き、一次側が端子1/2、二次側が端子3/4になる。
    #[test]
    fn transformer_has_two_windings_around_a_core() {
        let d = def("transformer");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("power", "T"));
        assert_eq!(
            pin_map(&d),
            vec![
                ("1".into(), -2.5, -7.5),
                ("2".into(), -2.5, 7.5),
                ("3".into(), 2.5, -7.5),
                ("4".into(), 2.5, 7.5),
            ]
        );
        let arcs = d.primitives.iter().filter(|p| matches!(p, Primitive::Arc { .. })).count();
        assert!(arcs >= 6, "巻線は片側3山ずつ (実際 {arcs})");
    }

    /// The AC source is a circle with a sine wave inside and two connection points.
    /// 交流電源は円の中に正弦波を描いた記号で、接続点は2つである。
    #[test]
    fn ac_source_is_a_circle_with_a_sine_wave() {
        let d = def("ac_source");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("power", "G"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Circle { .. })));
    }

    /// The three-phase supply is a plain box marked "3~" with the terminals L1, L2, L3, N and PE on the 2.5 mm grid, each with its name beside it.
    /// 三相交流電源は「3~」と書いた四角の記号で、L1、L2、L3、N、PEの端子が2.5mmグリッドに並び、端子の横に名前を書く。
    #[test]
    fn the_three_phase_source_has_five_terminals_on_the_grid() {
        let d = def("ac3_source");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str(), d.name_ja.as_str()), ("power", "G", "三相交流電源"));
        let numbers: Vec<&str> = d.pins.iter().map(|p| p.number.as_str()).collect();
        assert_eq!(numbers, ["L1", "L2", "L3", "N", "PE"]);
        assert!(d.pins.iter().all(|p| (p.at.x / 2.5).fract() == 0.0 && (p.at.y / 2.5).fract() == 0.0));
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Text { text, .. } if text == "3~")));
        for pin in &d.pins {
            let named = |p: &Primitive| matches!(p, Primitive::Text { at, text, .. } if *text == pin.number && at.y == pin.at.y);
            assert!(d.primitives.iter().any(named), "{}", pin.number);
        }
    }

    /// The bridge rectifier is a diamond with a diode inside, the AC terminals on the left and right and the DC terminals on top (+) and bottom (-).
    /// 整流器(ブリッジ)は菱形の中にダイオードを描いた記号で、交流側が左右、直流側が上(+)と下(-)の端子になる。
    #[test]
    fn rectifier_bridge_has_ac_and_dc_terminals() {
        let d = def("rectifier_bridge");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("power", "D"));
        assert_eq!(
            pin_map(&d),
            vec![
                ("1".into(), -7.5, 0.0),
                ("2".into(), 7.5, 0.0),
                ("3".into(), 0.0, -7.5),
                ("4".into(), 0.0, 7.5),
            ]
        );
        let names: Vec<&str> = d.pins.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"+") && names.contains(&"-"), "直流側の極性を名前で示す");
    }

    /// Protective earth encloses the earth symbol in a circle, while functional (frame) earth uses the chassis symbol; both have a single connection point.
    /// 保護接地は接地記号を円で囲み、機能接地(フレーム接地)はシャーシ記号で表す。どちらも接続点は1つ。
    #[test]
    fn earth_symbols_distinguish_protective_and_frame_earth() {
        let pe = def("earth_protective");
        assert_eq!((pe.category.as_str(), pe.ref_prefix.as_str()), ("power", "PE"));
        assert_eq!(pin_map(&pe), vec![("1".into(), 0.0, 0.0)]);
        assert!(pe.primitives.iter().any(|p| matches!(p, Primitive::Circle { .. })), "囲みの円");
        let fg = def("frame_ground");
        assert_eq!((fg.category.as_str(), fg.ref_prefix.as_str()), ("power", "FG"));
        assert_eq!(pin_map(&fg), vec![("1".into(), 0.0, 0.0)]);
        assert!(!fg.primitives.iter().any(|p| matches!(p, Primitive::Circle { .. })));
    }

    /// The zener diode keeps the diode outline and bends both ends of the cathode bar.
    /// ツェナーダイオードはダイオードの形を保ちつつ、陰極バーの両端を折り曲げた形で描く。
    #[test]
    fn zener_diode_bends_the_cathode_bar() {
        let d = def("zener_diode");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("semiconductor", "D"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        let names: Vec<&str> = d.pins.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["A", "K"], "陽極・陰極");
    }

    /// The polarized capacitor draws one plate solid and marks the positive terminal.
    /// 有極性コンデンサは片方の極板を塗りつぶし、プラス側の端子を「+」で示す。
    #[test]
    fn capacitor_polarized_marks_the_positive_plate() {
        let d = def("capacitor_polarized");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("passive", "C"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Rect { filled: true, .. })));
    }

    /// The inductor is drawn as a row of half circles on the conductor.
    /// インダクタ(コイル)は導線の上に並んだ半円で描く。
    #[test]
    fn inductor_is_a_row_of_half_circles() {
        let d = def("inductor");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("passive", "L"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        let arcs = d.primitives.iter().filter(|p| matches!(p, Primitive::Arc { .. })).count();
        assert_eq!(arcs, 4);
    }

    /// The variable resistor adds an arrow across the resistor body.
    /// 可変抵抗器は抵抗器の外形を斜めに貫く矢印を加えた形で描く。
    #[test]
    fn resistor_variable_adds_an_arrow_across_the_body() {
        let d = def("resistor_variable");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("passive", "VR"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(d.primitives.len() > def("resistor").primitives.len());
    }

    /// The varistor is a resistor crossed by an oblique line and labelled U, marking it as voltage dependent.
    /// バリスタは抵抗器を斜線が貫き「U」を添えた形で、電圧に依存する抵抗であることを示す。
    #[test]
    fn varistor_is_a_voltage_dependent_resistor() {
        let d = def("varistor");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("passive", "RV"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(
            d.primitives
                .iter()
                .any(|p| matches!(p, Primitive::Text { text, .. } if text == "U")),
            "電圧依存を示すU"
        );
    }

    /// The three-phase motor has the three phase terminals U, V and W leaving the top of the circle.
    /// 三相電動機は円の上側にU・V・Wの3つの相端子を持つ。
    #[test]
    fn motor_3ph_has_u_v_w_terminals() {
        let d = def("motor_3ph");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("output", "M"));
        assert_eq!(
            pin_map(&d),
            vec![
                ("U".into(), -2.5, -10.0),
                ("V".into(), 0.0, -10.0),
                ("W".into(), 2.5, -10.0),
            ]
        );
        assert_eq!(dir_of(&d, "U"), PinDir::Up);
        assert!(
            d.primitives
                .iter()
                .any(|p| matches!(p, Primitive::Text { text, .. } if text == "3~")),
            "三相を示す3~"
        );
    }

    /// The single-phase and DC motors share the motor circle and are told apart by the 1~ and DC marks inside.
    /// 単相電動機と直流電動機は電動機の円を共有し、中に書く「1~」と直流記号で区別する。
    #[test]
    fn motor_1ph_and_dc_are_told_apart_by_the_mark_inside() {
        let ac = def("motor_1ph");
        let dc = def("motor_dc");
        for d in [&ac, &dc] {
            assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("output", "M"), "{}", d.id);
            assert_eq!(d.pins.len(), 2, "{}", d.id);
        }
        assert!(ac
            .primitives
            .iter()
            .any(|p| matches!(p, Primitive::Text { text, .. } if text == "1~")));
        assert!(!dc
            .primitives
            .iter()
            .any(|p| matches!(p, Primitive::Text { text, .. } if text == "1~")));
    }

    /// The bell is a dome (half circle on its base line) with two connection points.
    /// ベルは底辺の上に半円を載せたドーム形で、接続点は2つである。
    #[test]
    fn bell_is_a_dome_with_two_terminals() {
        let d = def("bell");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("output", "BL"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Arc { .. })));
    }

    /// The loudspeaker is a coil box joined to a widening cone, with two connection points on its flat (coil) side.
    /// 拡声器はコイルの箱と開いたコーンをつないだ形で、接続点は平らな (コイル側の) 辺に2つある。
    #[test]
    fn loudspeaker_is_a_coil_box_joined_to_a_cone() {
        let d = def("loudspeaker");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("output", "LS"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, -2.5), ("2".into(), -7.5, 2.5)]);
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Rect { .. })), "コイルの箱");
    }

    /// The buzzer is a half circle whose flat edge faces its two connection points, distinguishing it from the bell's dome (flat edge on the base, not the side).
    /// ブザーは接続点の側に平らな辺を向けた半円で、ベルのドーム (底辺が平ら) とは向きが違う。
    #[test]
    fn buzzer_is_a_half_circle_facing_its_terminals() {
        let d = def("buzzer");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("output", "BZ"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Arc { .. })));
        // ベルは底辺 (y=0, x=-5..5) の上にドームを載せる形。ブザーは縦の直線 (x=0, y=-4..4)
        // が平らな辺になっており、ベルと同じ縦横比の底辺を持たない
        assert!(
            d.primitives.iter().any(
                |p| matches!(p, Primitive::Line { pts } if pts.len() == 2 && (pts[0].x - pts[1].x).abs() < 1e-9)
            ),
            "縦の平らな辺を持つ (ベルは横の底辺)"
        );
    }

    /// The siren is a right triangle, with its two connection points below the triangle's base corners.
    /// サイレンは直角三角形で、接続点は三角形の底辺の両角の下にある。
    #[test]
    fn siren_is_a_right_triangle() {
        let d = def("siren");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("output", "SIR"));
        assert_eq!(pin_map(&d), vec![("1".into(), -2.5, 5.0), ("2".into(), 5.0, 5.0)]);
        assert_eq!(d.pins.iter().map(|p| p.dir).collect::<Vec<_>>(), vec![PinDir::Down, PinDir::Down]);
    }

    /// The fan is a square housing around a 3-blade pinwheel, with two connection points on either side.
    /// 送風機は3枚羽根の風車を正方形の外囲で囲んだ形で、接続点は左右にある。
    #[test]
    fn fan_is_a_pinwheel_in_a_square_housing() {
        let d = def("fan");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("output", "FAN"));
        assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)]);
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Rect { .. })), "外囲の正方形");
        assert!(d.primitives.iter().any(|p| matches!(p, Primitive::Circle { .. })), "羽根の円");
        let line_count = d.primitives.iter().filter(|p| matches!(p, Primitive::Line { .. })).count();
        assert!(line_count >= 2 + 3, "リード線2本+羽根3本 ({line_count})");
    }

    /// The voltmeter and ammeter are circles marked V and A, wired in the circuit like any two-terminal instrument.
    /// 電圧計・電流計は「V」「A」を書いた円で、2端子の計器として回路に入れる。
    #[test]
    fn voltmeter_and_ammeter_are_circles_marked_v_and_a() {
        for (id, mark, prefix) in [("voltmeter", "V", "VM"), ("ammeter", "A", "AM")] {
            let d = def(id);
            assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("instrument", prefix), "{id}");
            assert_eq!(pin_map(&d), vec![("1".into(), -7.5, 0.0), ("2".into(), 7.5, 0.0)], "{id}");
            assert!(
                d.primitives
                    .iter()
                    .any(|p| matches!(p, Primitive::Text { text, .. } if text == mark)),
                "{id}: 計器の文字"
            );
        }
    }

    /// The current transformer has the primary conductor passing through the core and two secondary terminals S1/S2.
    /// 変流器は一次導体が鉄心を貫き、二次側にS1・S2の2端子を持つ。
    #[test]
    fn current_transformer_has_primary_through_and_secondary_terminals() {
        let d = def("current_transformer");
        assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("instrument", "CT"));
        assert_eq!(
            pin_map(&d),
            vec![
                ("P1".into(), 0.0, -7.5),
                ("P2".into(), 0.0, 7.5),
                ("S1".into(), 7.5, -2.5),
                ("S2".into(), 7.5, 2.5),
            ]
        );
        assert_eq!(dir_of(&d, "S1"), PinDir::Right);
    }

    /// The plug and the socket of a connector pair face each other: the plug is a wedge, the socket the cup that receives it.
    /// 差込接続器のプラグとソケットは向かい合う形で、プラグはくさび形、ソケットはそれを受ける半円形になる。
    #[test]
    fn connector_plug_and_socket_face_each_other() {
        let plug = def("connector_plug");
        let socket = def("connector_socket");
        for d in [&plug, &socket] {
            assert_eq!((d.category.as_str(), d.ref_prefix.as_str()), ("connector", "J"), "{}", d.id);
            assert_eq!(d.pins.len(), 1, "{}", d.id);
        }
        assert_eq!(pin_map(&plug), vec![("1".into(), -7.5, 0.0)]);
        assert_eq!(pin_map(&socket), vec![("1".into(), 7.5, 0.0)]);
        assert_eq!(dir_of(&plug, "1"), PinDir::Left);
        assert_eq!(dir_of(&socket, "1"), PinDir::Right);
    }

    /// A multi-pole device conducts pole by pole (terminals 1-2, 3-4, 5-6), so the phases are never treated as connected to each other.
    /// 多極機器は極ごと(端子1-2・3-4・5-6)に導通するため、相どうしがつながっている扱いにはならない。
    #[test]
    fn multipole_devices_conduct_pole_by_pole() {
        let breaker = def("breaker_3p");
        assert_eq!(
            conducting_pin_groups(&breaker),
            vec![vec!["1", "2"], vec!["3", "4"], vec!["5", "6"]]
        );
        // 2端子の機器は従来どおり1グループ
        let spst = def("switch_spst");
        assert_eq!(conducting_pin_groups(&spst), vec![vec!["1", "2"]]);
    }

    /// 指定した番号 (名前なし) のピンを持つ、導通部品のテスト用シンボル。
    fn lettered(numbers: &[&str]) -> SymbolDef {
        let pins: Vec<serde_json::Value> = numbers
            .iter()
            .enumerate()
            .map(|(i, n)| serde_json::json!({"number": n, "at": {"x": 0.0, "y": 2.5 * i as f64}}))
            .collect();
        serde_json::from_value(serde_json::json!({
            "id": "u_switch", "name": "u", "name_ja": "u", "category": "switch", "ref_prefix": "Q",
            "primitives": [], "pins": pins
        }))
        .unwrap()
    }

    /// A changeover contact that is not operated connects the common terminal to the break side only.
    /// 操作していないc接点は、共通端子とb接点側だけがつながります。
    #[test]
    fn a_changeover_at_rest_conducts_to_the_break_side() {
        for (id, com, fixed) in [("relay_contact_co", "11", "12"), ("switch_spdt", "1", "3")] {
            assert_eq!(conducting_pin_groups_at(&def(id), ContactPosition::Rest), vec![vec![com, fixed]], "{id}");
        }
    }

    /// An operated changeover contact connects the common terminal to the make side only.
    /// 操作したc接点は、共通端子とa接点側だけがつながります。
    #[test]
    fn an_operated_changeover_conducts_to_the_make_side() {
        for (id, com, fixed) in [("relay_contact_co", "11", "14"), ("switch_spdt", "1", "2")] {
            assert_eq!(conducting_pin_groups_at(&def(id), ContactPosition::Operated), vec![vec![com, fixed]], "{id}");
        }
    }

    /// The paths a changeover contact can take are two separate ones, so the make side and the break side are never connected to each other.
    /// c接点がとり得るつながりは2通りに分かれ、a接点側とb接点側がつながることはありません。
    #[test]
    fn a_changeover_never_joins_its_two_fixed_contacts() {
        assert_eq!(conducting_pin_groups(&def("relay_contact_co")), vec![vec!["11", "12"], vec!["11", "14"]]);
        assert_eq!(conducting_pin_groups(&def("switch_spdt")), vec![vec!["1", "3"], vec!["1", "2"]]);
    }

    /// Changeover contacts numbered the IEC way (11/12/14, 21/22/24) switch pole by pole.
    /// 11・12・14、21・22・24 の番号を持つc接点は、極ごとに切り替わります。
    #[test]
    fn iec_numbered_changeover_contacts_switch_per_pole() {
        let d = lettered(&["11", "12", "14", "21", "22", "24"]);
        assert_eq!(contact_kind(&d), ContactKind::Changeover);
        assert_eq!(conducting_pin_groups_at(&d, ContactPosition::Rest), vec![vec!["11", "12"], vec!["21", "22"]]);
        assert_eq!(conducting_pin_groups_at(&d, ContactPosition::Operated), vec![vec!["11", "14"], vec!["21", "24"]]);
    }

    /// A device with terminals R, S, T, U, V, W connects R-U, S-V and T-W, never one phase to another.
    /// R・S・T・U・V・W の端子を持つ機器は、R-U・S-V・T-W がつながり、相どうしはつながりません。
    #[test]
    fn rst_uvw_terminals_pair_by_phase() {
        let d = lettered(&["R", "S", "T", "U", "V", "W"]);
        assert_eq!(pole_pairs(&d), Some(vec![vec!["R", "U"], vec!["S", "V"], vec!["T", "W"]]));
    }

    /// A device with terminals L1, L2, L3, T1, T2, T3 connects each L terminal to the T terminal of the same number.
    /// L1〜L3・T1〜T3 の端子を持つ機器は、同じ番号のLとTがつながります。
    #[test]
    fn line_and_load_terminals_pair_by_number() {
        let d = lettered(&["L1", "L2", "L3", "T1", "T2", "T3"]);
        assert_eq!(pole_pairs(&d), Some(vec![vec!["L1", "T1"], vec!["L2", "T2"], vec!["L3", "T3"]]));
    }

    /// Terminals written like 1/L1 and 2/T1 are paired by the part after the slash.
    /// 「1/L1」「2/T1」のように書いた端子は、L1-T1 のように組になります。
    #[test]
    fn terminals_with_a_number_prefix_pair_by_label() {
        let d = lettered(&["1/L1", "3/L2", "5/L3", "2/T1", "4/T2", "6/T3"]);
        assert_eq!(pole_pairs(&d), Some(vec![vec!["1/L1", "2/T1"], vec!["3/L2", "4/T2"], vec!["5/L3", "6/T3"]]));
    }

    /// Main poles 1 to 6 and an auxiliary contact 13-14 are paired separately, and the coil terminals A1 and A2 are left alone.
    /// 主回路の1〜6と補助接点の13-14は別々の組になり、コイル端子 A1・A2 はつなぎません。
    #[test]
    fn main_poles_and_an_auxiliary_contact_pair_separately() {
        let d = lettered(&["A1", "A2", "1", "2", "3", "4", "5", "6", "13", "14"]);
        assert_eq!(pole_pairs(&d), Some(vec![vec!["1", "2"], vec!["3", "4"], vec!["5", "6"], vec!["13", "14"]]));
    }

    /// A contactor has main poles, a make auxiliary contact 13-14 and a break auxiliary contact 21-22: at rest only 21-22 conducts, and operating it reverses all of them.
    /// 主回路と補助a接点13-14・補助b接点21-22を持つ電磁接触器は、操作していないときは21-22だけがつながり、操作すると入れ替わります。
    #[test]
    fn auxiliary_contact_numbers_decide_make_or_break() {
        let d = lettered(&["1", "2", "3", "4", "5", "6", "13", "14", "21", "22"]);
        assert_eq!(contact_kind(&d), ContactKind::Make);
        assert_eq!(conducting_pin_groups_at(&d, ContactPosition::Rest), vec![vec!["21", "22"]]);
        assert_eq!(
            conducting_pin_groups_at(&d, ContactPosition::Operated),
            vec![vec!["1", "2"], vec!["3", "4"], vec!["5", "6"], vec!["13", "14"]]
        );
    }

    /// Terminals 11 and 12 of a device numbered from 1 to 12 without gaps are its sixth pole, not an auxiliary break contact.
    /// 1〜12 の通し番号を持つ機器の端子11-12は6極目として扱い、補助b接点とはみなしません。
    #[test]
    fn terminals_numbered_in_sequence_are_main_poles() {
        let numbers: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
        let d = lettered(&numbers.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(conducting_pin_groups_at(&d, ContactPosition::Rest).is_empty());
        assert_eq!(conducting_pin_groups_at(&d, ContactPosition::Operated).len(), 6);
    }

    /// When the terminals of a three-terminal device cannot be paired, nothing is connected.
    /// 端子の組を決められない3端子の機器は、どの端子もつながりません。
    #[test]
    fn an_unknown_three_pin_device_has_no_pairs() {
        let d = lettered(&["X", "Y", "Z"]);
        assert_eq!(pole_pairs(&d), None);
        assert!(conducting_pin_groups(&d).is_empty());
        assert!(conducting_pin_groups_at(&d, ContactPosition::Operated).is_empty());
    }

    /// Each built-in switch, contact and protective device behaves as a make, break, changeover, centre-off or always-closed contact.
    /// 同梱のスイッチ・接点・保護機器は、a接点・b接点・c接点・中立オフ・常時閉のいずれかとして扱います。
    #[test]
    fn built_in_devices_have_a_contact_kind() {
        use ContactKind::*;
        for (id, kind) in [
            ("pushbutton_no", Make),
            ("switch_spst", Make),
            ("relay_contact_no", Make),
            ("contactor_3p", Make),
            ("pushbutton_nc", Break),
            ("relay_contact_nc", Break),
            ("emergency_stop", Break),
            ("fuse", Closed),
            ("breaker_3p", Closed),
            ("switch_3pos", CentreOff),
            ("relay_contact_co", Changeover),
            ("switch_spdt", Changeover),
        ] {
            assert_eq!(contact_kind(&def(id)), kind, "{id}");
        }
    }

    /// A three-position switch is open in the centre and connects the common terminal to the first contact when operated.
    /// 3位置切替スイッチは中立では開き、操作すると共通端子と端子2がつながります。
    #[test]
    fn a_three_position_switch_is_open_at_rest() {
        let d = def("switch_3pos");
        assert!(conducting_pin_groups_at(&d, ContactPosition::Rest).is_empty());
        assert_eq!(conducting_pin_groups_at(&d, ContactPosition::Operated), vec![vec!["1", "2"]]);
        assert_eq!(conducting_pin_groups(&d), vec![vec!["1", "2"], vec!["1", "3"]]);
    }

    /// The drawing-aid symbols exist with the pins a reader expects: transistors B C E, photocoupler A K C E, op-amp - + OUT V+ V-, two-pin TVS diode, one-pin power rail, two same-numbered contact pins.
    /// 図面の補助の記号は、期待するピンを持つ: トランジスタは B C E、フォトカプラは A K C E、オペアンプは - + OUT V+ V-、TVS ダイオードは2ピン、電源の印は1ピン、コネクタ接点は同じ番号の左右2ピン。
    #[test]
    fn the_drawing_aid_symbols_have_their_pins() {
        let numbers = |id: &str| -> Vec<String> { resolve_symbol(id).unwrap_or_else(|| panic!("{id}")).pins.iter().map(|p| p.number.clone()).collect() };
        assert_eq!(numbers("transistor_npn"), ["B", "C", "E"]);
        assert_eq!(numbers("transistor_pnp"), ["B", "C", "E"]);
        assert_eq!(numbers("photocoupler"), ["A", "K", "C", "E"]);
        assert_eq!(numbers("opamp"), ["-", "+", "OUT", "V+", "V-"]);
        assert_eq!(numbers("tvs_diode"), ["1", "2"]);
        assert_eq!(numbers("power_rail"), ["1"]);
        assert_eq!(numbers("connector_contact"), ["1", "1"]);
    }

    /// Every pin of the drawing-aid symbols is on the 2.5 mm grid and is the end of a drawn lead line (no pin floats away from the outline).
    /// 図面の補助の記号のピンは、すべて2.5mmグリッド上にあり、描かれたリード線の端に一致する (ピンが外形から離れて浮かない)。
    #[test]
    fn drawing_aid_symbol_pins_are_on_the_grid_and_at_lead_ends() {
        for id in ["transistor_npn", "transistor_pnp", "photocoupler", "opamp", "tvs_diode", "power_rail", "connector_contact"] {
            let def = resolve_symbol(id).unwrap();
            for pin in &def.pins {
                assert!((pin.at.x / 2.5 - (pin.at.x / 2.5).round()).abs() < 1e-9 && (pin.at.y / 2.5 - (pin.at.y / 2.5).round()).abs() < 1e-9, "{id} {}", pin.number);
                let at_end = def.primitives.iter().any(|prim| match prim {
                    Primitive::Line { pts } => {
                        let near = |q: &Point| (q.x - pin.at.x).abs() < 1e-9 && (q.y - pin.at.y).abs() < 1e-9;
                        near(&pts[0]) || near(pts.last().unwrap())
                    }
                    _ => false,
                });
                assert!(at_end, "{id}: pin {} is not at the end of a lead line", pin.number);
            }
        }
    }

    /// Definition properties: the power rail takes its net name from the value, the connector contact is a pass-through, and both are in their natural categories; nothing else uses these properties.
    /// 定義の性質: 電源の印は値からネット名を取り、コネクタ接点は貫通で、それぞれ自然な分類に入る。ほかの同梱シンボルはこの性質を使わない。
    #[test]
    fn net_from_value_and_through_belong_only_to_the_new_marks() {
        let rail = resolve_symbol("power_rail").unwrap();
        assert!(rail.net_from_value && rail.net.is_none() && rail.is_net_mark());
        assert_eq!(rail.category, "power");
        let contact = resolve_symbol("connector_contact").unwrap();
        assert!(contact.through && !contact.net_from_value);
        assert_eq!((contact.category.as_str(), contact.ref_prefix.as_str()), ("connector", "J"));
        for d in builtin_symbols() {
            if d.id != "power_rail" {
                assert!(!d.net_from_value, "{}", d.id);
            }
            if d.id != "connector_contact" {
                assert!(!d.through, "{}", d.id);
            }
        }
    }

    /// A placed power rail takes its net name from its own value: two instances give two different names, and a blank value gives none.
    /// 置いた電源の印は、自分の値からネット名を取る。2つの印は別々の名前になり、値が空なら名前は無い。
    #[test]
    fn a_placed_power_rail_is_named_by_its_value() {
        let defs = builtin_symbols();
        let idx = DefIndex::new(&defs);
        let inst = |v: &str| crate::model::SymbolInstance {
            device: None,
            function: None,
            id: uuid::Uuid::new_v4(),
            symbol_id: "power_rail".into(),
            at: Point::new(0.0, 0.0),
            rotation: 0,
            mirror: false,
            reference: String::new(),
            value: v.into(),
            attrs: Default::default(),
        };
        assert_eq!(idx.get(&inst(" V24 ")).unwrap().net_name(), Some("V24"));
        assert_eq!(idx.get(&inst("V5")).unwrap().net_name(), Some("V5"));
        assert_eq!(idx.get(&inst("  ")).unwrap().net_name(), None);
        assert!(idx.get(&inst("")).unwrap().is_net_mark());
    }
}
