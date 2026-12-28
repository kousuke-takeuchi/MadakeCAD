//! 部品DB (SQLite、グローバル共有マスタ)。ドキュメント外なのでCommandエンジンは通らない。
//!
//! パス解決: 環境変数 `MADAKE_PARTS_DB` → OSのアプリデータdir/MadakeCAD/parts.sqlite。
//! 図面(.mdkproj)には型番・定格が書き込まれ自己完結を維持する(DBはマスタ、図面はスナップショット)。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// スキーマバージョン (metaテーブルに保存。変更時はマイグレーションを書く)。
/// v2: partsに`spice_model`列を追加 (過渡解析・非線形モデル用のSPICE素子行)。
/// v3: partsに`contact_config`列を追加 (リレーの接点構成。コイル⇔接点XRefの接点数検証用)。
/// v4: partsに`plc_module`列を追加 (PLC I/Oモジュールの定義JSON。点数・入出力・アドレス体系)。
/// v5: 列は変えず、同梱のPLCモジュールのサンプルを追補する (v4で列だけ足してサンプルを
///     入れ損ねたDBがあり、PLC I/O図面を作るときにモジュールを1つも選べなかったため)。
/// v6: partsに`footprint_w`/`footprint_h`列を追加 (2D盤レイアウトのフットプリント寸法。
///     mm。両方入っているときだけ使う)。同梱サンプルにも寸法を追補する。
/// v7: partsに`terminal_kind`列を追加 (端子台・端子台付属品の種別。M4 §1.1 の部品割当)。
///     同梱の端子台サンプルへ種別を追補し、付属品 (エンドブラケット等) のサンプルを足す。
/// v8: partsに`functions`列を追加 (リレー・電磁接触器の端子の定義。[`crate::device_function`])。
/// v9: partsに`ratings`列を追加 (型付きの定格。[`crate::electrical`])。
/// v10: 端子に接続できる本数と線径の列。
/// v11: partsに`cable_cores`列を追加 (ケーブル部品の芯の表。[`crate::cable_device`])。同梱のデータは無い。
pub const SCHEMA_VERSION: u32 = 11;

#[derive(Debug, thiserror::Error)]
pub enum PartsError {
    #[error("db error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("part number is not registered: {0}")]
    NotRegistered(String),
    #[error("端子の定義を読み取れません: {0}")]
    InvalidFunctions(String),
    #[error("部品 {part_no} の定格 {field}「{text}」を読み取れません: {reason}")]
    InvalidRating { part_no: String, field: String, text: String, reason: crate::electrical::InputError },
    #[error("端子に接続できる本数は1以上の整数、最大の線径は0より大きい数値を指定してください")]
    InvalidCapacity,
}

/// 部品マスタの1行。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Part {
    /// 型番 (一意キー)。
    pub part_no: String,
    #[serde(default)]
    pub maker: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub category: String,
    /// 既定シンボルid (動的ID可。例: "fuse", "terminal_block_8p")。
    #[serde(default)]
    pub symbol_id: String,
    /// 定格電圧 (表記のまま。例: "DC24V")。
    #[serde(default)]
    pub rated_voltage: String,
    /// 定格電流 (A)。検証エンジンのattrs.current_aと連動。
    #[serde(default)]
    pub rated_current_a: Option<f64>,
    #[serde(default)]
    pub purchase_url: String,
    #[serde(default)]
    pub datasheet_url: String,
    /// 参考価格。
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub note: String,
    /// 3Dモデル参照 (STEP/FCStdパス。フェーズM用の予約)。
    #[serde(default)]
    pub model_3d: String,
    /// 取付情報 (DINレール/ねじ等。予約)。
    #[serde(default)]
    pub mounting: String,
    /// SPICEモデル (素子行テンプレート。過渡解析・非線形モデル用、v2)。
    #[serde(default)]
    pub spice_model: String,
    /// 接点構成 (リレー・コンタクタの実装数。例 "2NO+2NC"、v3)。
    /// 図面に置くとシンボルの`attrs["contact_config"]`へ写り、接点数超過の検証に使われる。
    #[serde(default)]
    pub contact_config: String,
    /// PLC I/Oモジュールの定義 (JSON。点数・入出力の種別・アドレス体系、v4)。
    /// 空欄ならPLCモジュールではない。読み方は [`crate::plc::PlcModuleSpec::parse`]。
    #[serde(default)]
    pub plc_module: String,
    /// フットプリントの幅 mm (2D盤レイアウトの外形、v6)。
    #[serde(default)]
    pub footprint_w: Option<f64>,
    /// フットプリントの高さ mm (同上)。
    #[serde(default)]
    pub footprint_h: Option<f64>,
    /// 端子台・端子台付属品の種別 (v7)。端子台なら [`TERMINAL_KINDS`]、付属品なら
    /// `end_bracket` / `partition` / `end_plate`。端子台エディタの部品割当で
    /// 端子台シンボルの`attrs["terminal_kind"]`へ写る。それ以外の部品は空。
    #[serde(default)]
    pub terminal_kind: String,
    /// 端子の定義 (JSON、v8)。リレー・電磁接触器の機能ごとの端子番号で、配置時にシンボルの属性
    /// `function_template`へ写る。読み方は [`crate::device_function::parse_template`]。
    #[serde(default)]
    pub functions: String,
    /// 型付きの定格 (v9。[`crate::electrical::Ratings`])。空なら`rated_voltage`と`rated_current_a`から作る。
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ratings: crate::electrical::Ratings,
    /// 端子1つに接続できる電線の本数 (v10)。無ければ判定しない。配置時にシンボルの属性へ写る。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal_max_wires: Option<u32>,
    /// 端子に接続できる最大の線径 (sq、v10)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal_max_sq: Option<f64>,
    /// ケーブル部品の芯の表 (v11)。利用者が登録する。登録し直すとき、省くと今の表を保ち、空の一覧で削除する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_cores: Option<Vec<crate::cable_content::CoreDef>>,
}

/// 端子台の種別 (部品DBの`terminal_kind`列。M4 §1.1)。
pub const TERMINAL_KINDS: [&str; 4] = ["feed_through", "multi_level", "fuse", "disconnect"];

impl Part {
    /// 盤レイアウトで使えるフットプリント寸法 (幅, 高さ) mm。
    /// **幅と高さの両方が正の値のときだけ**返す (片方だけでは外形を描けないため)。
    /// 寸法の無い型番は [`crate::panel::DEFAULT_FOOTPRINT_SIZE`] で置く。
    pub fn footprint_size(&self) -> Option<(f64, f64)> {
        match (self.footprint_w, self.footprint_h) {
            (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some((w, h)),
            _ => None,
        }
    }
}

/// 以前からの列から作る型付きの定格。役割は既定のシンボルで決め、読み取れない値は入れない。
fn legacy_ratings(part: &Part) -> crate::electrical::Ratings {
    use crate::electrical::{role_of, Field, RatingValue, Role};
    use crate::rating::{is_alternating, parse_quantity, Unit};
    let mut out = crate::electrical::Ratings::new();
    let Some(role) = crate::symbol::resolve_symbol(&part.symbol_id).and_then(|d| role_of(&d)) else { return out };
    let volts = parse_quantity(&part.rated_voltage, Unit::Volt).ok().filter(|v| *v > 0.0);
    let alternating = is_alternating(&part.rated_voltage);
    let amps = part.rated_current_a.filter(|a| a.is_finite() && *a >= 0.0);
    let mut put = |field: Field, value: Option<f64>| {
        if let Some(v) = value {
            out.insert(field, RatingValue::Number(v));
        }
    };
    let system = match role {
        Role::Coil => {
            put(Field::CoilV, volts);
            put(Field::CoilA, amps);
            Some(Field::CoilSystem)
        }
        Role::Protective => {
            put(Field::RatedA, amps);
            None
        }
        Role::Load => {
            // 交流の印を落とした電圧は、直流の電圧として電流の計算に使われてしまう
            put(Field::RatedV, volts.filter(|_| !alternating));
            put(Field::RatedA, amps);
            Some(Field::System)
        }
        Role::Contact => {
            put(Field::ContactA, amps);
            None
        }
        Role::Converter => {
            put(Field::VOut, volts.filter(|_| !alternating));
            put(Field::IOutA, amps);
            None
        }
        Role::Source | Role::Transformer | Role::Passive => None,
    };
    // 直流か交流かは、定格電圧に印があるときだけ (交流の相の数は分からないので入れない)
    if let Some(field) = system.filter(|_| part.rated_voltage.to_ascii_uppercase().contains("DC")) {
        out.insert(field, RatingValue::Text("dc".into()));
    }
    out
}

fn default_currency() -> String {
    "JPY".into()
}

/// サンプルのPLC I/Oモジュール1件を組み立てる (定義JSONと既定シンボルを揃える)。
fn plc_module_part(
    part_no: &str,
    name: &str,
    points: usize,
    kind: crate::plc::PlcIoKind,
    address_prefix: &str,
    address_style: crate::plc::PlcAddressStyle,
) -> Part {
    let spec = crate::plc::PlcModuleSpec {
        points,
        kind,
        address_prefix: address_prefix.into(),
        address_style,
    };
    Part {
        part_no: part_no.into(),
        name: name.into(),
        category: "plc".into(),
        symbol_id: spec.symbol_id(),
        rated_voltage: "DC24V".into(),
        plc_module: spec.to_json(),
        ..Default::default()
    }
}

/// 同梱するPLC I/Oモジュールのサンプル (三菱・Siemens・Allen-Bradleyのアドレス体系)。
/// 新規作成時のサンプル投入と、v3以前のDBをv4へ移行するときの追補の両方で使う。
fn plc_sample_parts() -> Vec<Part> {
    vec![
        plc_module_part(
            "MDK-PLC-DI16-MITSUBISHI",
            "PLC入力ユニット 16点 (三菱 FX5-16EX相当)",
            16,
            crate::plc::PlcIoKind::Di,
            "X",
            crate::plc::PlcAddressStyle::Mitsubishi,
        ),
        plc_module_part(
            "MDK-PLC-DO16-MITSUBISHI",
            "PLC出力ユニット 16点 トランジスタ (三菱 FX5-16EYT相当)",
            16,
            crate::plc::PlcIoKind::Do,
            "Y",
            crate::plc::PlcAddressStyle::Mitsubishi,
        ),
        plc_module_part(
            "MDK-PLC-DI8-SIEMENS",
            "PLC入力ユニット 8点 (Siemens SM1221相当)",
            8,
            crate::plc::PlcIoKind::Di,
            "%I",
            crate::plc::PlcAddressStyle::Siemens,
        ),
        plc_module_part(
            "MDK-PLC-DI16-AB",
            "PLC入力ユニット 16点 (Allen-Bradley 1756-IB16相当)",
            16,
            crate::plc::PlcIoKind::Di,
            "I:",
            crate::plc::PlcAddressStyle::Ab,
        ),
    ]
}

/// 同梱する端子台付属品のサンプル (M4 §1.1 の3種)。新規作成時と、v6以前のDBを
/// v7へ移行するときの追補の両方で使う。型番はダミー。
fn terminal_accessory_sample_parts() -> Vec<Part> {
    [
        ("MDK-TB-EB", "端子台用エンドブラケット", "end_bracket", 30.0),
        ("MDK-TB-PT", "端子台用仕切り板", "partition", 20.0),
        ("MDK-TB-EP", "端子台用エンドプレート", "end_plate", 15.0),
    ]
    .into_iter()
    .map(|(part_no, name, kind, price)| Part {
        part_no: part_no.into(),
        name: name.into(),
        category: "terminal_accessory".into(),
        price: Some(price),
        terminal_kind: kind.into(),
        ..Default::default()
    })
    .collect()
}

/// 同梱サンプルのフットプリント寸法 (型番, 幅mm, 高さmm)。**ダミー寸法**で、実物の
/// カタログ値ではない。盤レイアウトを試すのに十分な大きさを2.5mmグリッドで置いてある。
const SAMPLE_FOOTPRINT_SIZES: &[(&str, f64, f64)] = &[
    ("MDK-FUSE-5A", 20.0, 45.0),
    ("MDK-RLY-24V", 25.0, 65.0),
    ("MDK-RLY-MY2N-DC24", 22.5, 55.0),
    ("MDK-TB-8P", 40.0, 45.0),
    ("MDK-LAMP-24V", 25.0, 25.0),
    ("MDK-CONN-3P", 20.0, 30.0),
    ("MDK-PLC-DI16-MITSUBISHI", 40.0, 90.0),
    ("MDK-PLC-DO16-MITSUBISHI", 40.0, 90.0),
    ("MDK-PLC-DI8-SIEMENS", 30.0, 90.0),
    ("MDK-PLC-DI16-AB", 40.0, 90.0),
];

/// サンプル部品の共通欄 (メーカ名・注記・通貨) と、盤レイアウト用のフットプリント寸法を埋める。
fn as_sample(part: &Part) -> Part {
    let size = SAMPLE_FOOTPRINT_SIZES
        .iter()
        .find(|(no, _, _)| *no == part.part_no);
    Part {
        maker: "サンプル".into(),
        note: "同梱サンプル (ダミー型番)".into(),
        currency: default_currency(),
        footprint_w: part.footprint_w.or(size.map(|s| s.1)),
        footprint_h: part.footprint_h.or(size.map(|s| s.2)),
        ..part.clone()
    }
}

/// 電線品番マスタの1行 (線色+sq→品番)。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WirePartRow {
    pub part_no: String,
    pub color: String,
    pub sq: f64,
    #[serde(default)]
    pub purchase_url: String,
    #[serde(default)]
    pub price_per_m: Option<f64>,
    #[serde(default)]
    pub note: String,
}

/// 部品DB接続。
pub struct PartsDb {
    conn: rusqlite::Connection,
}

/// 版を上げる前の写し (`parts.sqlite` → `parts.v7.sqlite.bak`) を隣に作る。データベースは全部の図面が使うので、
/// 前の版のアプリに戻すときも元の内容を取り出せるようにする。同じ名前の写しがあれば番号を足す。
fn keep_copy(conn: &rusqlite::Connection, path: &Path, version: u32) -> Result<(), PartsError> {
    let part = |name: Option<&std::ffi::OsStr>| name.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, extension) = (part(path.file_stem()), part(path.extension()));
    let copy = (1..)
        .map(|n| {
            let number = if n > 1 { format!("-{n}") } else { String::new() };
            path.with_file_name(format!("{stem}.v{version}{number}.{extension}.bak"))
        })
        .find(|p| !p.exists())
        .expect("空いた名前");
    conn.execute("VACUUM INTO ?1", [copy.to_string_lossy().as_ref()])?;
    Ok(())
}

/// 既定のDBパス (env MADAKE_PARTS_DB優先)。
pub fn default_db_path() -> PathBuf {
    if let Some(p) = std::env::var_os("MADAKE_PARTS_DB") {
        return PathBuf::from(p);
    }
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("MadakeCAD")
        .join("parts.sqlite")
}

const PART_COLUMNS: &str = "part_no, maker, name, category, symbol_id, rated_voltage, \
     rated_current_a, purchase_url, datasheet_url, price, currency, note, model_3d, mounting, \
     spice_model, contact_config, plc_module, footprint_w, footprint_h, terminal_kind, functions, ratings, \
     terminal_max_wires, terminal_max_sq, cable_cores";

fn row_to_part(row: &rusqlite::Row<'_>) -> rusqlite::Result<Part> {
    Ok(Part {
        part_no: row.get(0)?,
        maker: row.get(1)?,
        name: row.get(2)?,
        category: row.get(3)?,
        symbol_id: row.get(4)?,
        rated_voltage: row.get(5)?,
        rated_current_a: row.get(6)?,
        purchase_url: row.get(7)?,
        datasheet_url: row.get(8)?,
        price: row.get(9)?,
        currency: row.get(10)?,
        note: row.get(11)?,
        model_3d: row.get(12)?,
        mounting: row.get(13)?,
        spice_model: row.get(14)?,
        contact_config: row.get(15)?,
        plc_module: row.get(16)?,
        footprint_w: row.get(17)?,
        footprint_h: row.get(18)?,
        terminal_kind: row.get(19)?,
        functions: row.get(20)?,
        ratings: Default::default(),
        terminal_max_wires: row.get(22)?,
        terminal_max_sq: row.get(23)?,
        cable_cores: row
            .get::<_, String>(24)
            .map(|s| serde_json::from_str(&s).ok().filter(|c: &Vec<_>| !c.is_empty()))?,
    })
    .and_then(|mut part| {
        let stored: String = row.get(21)?;
        part.ratings = serde_json::from_str(&stored).unwrap_or_default();
        if part.ratings.is_empty() {
            part.ratings = legacy_ratings(&part);
        }
        Ok(part)
    })
}

impl PartsDb {
    /// 開く (無ければスキーマ作成+サンプル投入)。
    pub fn open(path: &Path) -> Result<Self, PartsError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = rusqlite::Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS parts (
               part_no TEXT PRIMARY KEY,
               maker TEXT NOT NULL DEFAULT '',
               name TEXT NOT NULL DEFAULT '',
               category TEXT NOT NULL DEFAULT '',
               symbol_id TEXT NOT NULL DEFAULT '',
               rated_voltage TEXT NOT NULL DEFAULT '',
               rated_current_a REAL,
               purchase_url TEXT NOT NULL DEFAULT '',
               datasheet_url TEXT NOT NULL DEFAULT '',
               price REAL,
               currency TEXT NOT NULL DEFAULT 'JPY',
               note TEXT NOT NULL DEFAULT '',
               model_3d TEXT NOT NULL DEFAULT '',
               mounting TEXT NOT NULL DEFAULT '',
               spice_model TEXT NOT NULL DEFAULT '',
               contact_config TEXT NOT NULL DEFAULT '',
               plc_module TEXT NOT NULL DEFAULT '',
               footprint_w REAL,
               footprint_h REAL,
               terminal_kind TEXT NOT NULL DEFAULT '',
               functions TEXT NOT NULL DEFAULT '',
               ratings TEXT NOT NULL DEFAULT '',
               terminal_max_wires INTEGER,
               terminal_max_sq REAL,
               cable_cores TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE IF NOT EXISTS wire_parts (
               part_no TEXT PRIMARY KEY,
               color TEXT NOT NULL,
               sq REAL NOT NULL,
               purchase_url TEXT NOT NULL DEFAULT '',
               price_per_m REAL,
               note TEXT NOT NULL DEFAULT ''
             );",
        )?;
        let db = Self { conn };
        // schema_versionが無い = 新規作成。バージョンを記録しサンプルを投入する
        match db.version() {
            None => {
                db.conn.execute(
                    "INSERT INTO meta (key, value) VALUES ('schema_version', ?1)",
                    [SCHEMA_VERSION.to_string()],
                )?;
                db.seed_samples()?;
            }
            Some(v) if v < SCHEMA_VERSION => {
                keep_copy(&db.conn, path, v)?;
                // 途中で失敗したら、列の追加も含めて全部取り消す
                let tx = rusqlite::Transaction::new_unchecked(&db.conn, rusqlite::TransactionBehavior::Immediate)?;
                // 待っている間に、同時に開いた別のアプリが更新し終えていれば何もしない
                if let Some(v) = db.version().filter(|v| *v < SCHEMA_VERSION) {
                    db.migrate(v)?;
                }
                tx.commit()?;
            }
            _ => {}
        }
        Ok(db)
    }

    /// データベースの版。記録が無ければ (新規作成) None。
    fn version(&self) -> Option<u32> {
        let read = |r: &rusqlite::Row| r.get::<_, String>(0);
        let text = self.conn.query_row("SELECT value FROM meta WHERE key='schema_version'", [], read);
        text.ok()?.parse().ok()
    }

    /// 列を1本足す。**既にある列は黙って飛ばす** (列だけ先に足された状態のDBでも移行を
    /// 最後まで通すため。v4→v5でサンプルだけ入っていないDBが実際にあった)。
    fn add_column(&self, ddl: &str) -> Result<(), PartsError> {
        match self.conn.execute(ddl, []) {
            Err(rusqlite::Error::SqliteFailure(_, Some(msg)))
                if msg.contains("duplicate column name") =>
            {
                Ok(())
            }
            Err(e) => Err(e.into()),
            Ok(_) => Ok(()),
        }
    }

    /// 旧スキーマからのマイグレーション。
    ///
    /// **列の追加を先に全部済ませてから、データの追補を行う**。部品の読み書き
    /// ([`Self::get_part`] / [`Self::upsert_part`]) は現行の全列を並べるので、
    /// 途中の版のデータ追補でも最新の列が揃っている必要がある。
    fn migrate(&self, from: u32) -> Result<(), PartsError> {
        if from < 2 {
            // v1→v2: spice_model列を追加
            self.add_column("ALTER TABLE parts ADD COLUMN spice_model TEXT NOT NULL DEFAULT ''")?;
        }
        if from < 3 {
            // v2→v3: contact_config列を追加
            self.add_column("ALTER TABLE parts ADD COLUMN contact_config TEXT NOT NULL DEFAULT ''")?;
        }
        if from < 4 {
            // v3→v4: plc_module列を追加
            self.add_column("ALTER TABLE parts ADD COLUMN plc_module TEXT NOT NULL DEFAULT ''")?;
        }
        if from < 6 {
            // v5→v6: フットプリント寸法 (2D盤レイアウト) の列を追加
            self.add_column("ALTER TABLE parts ADD COLUMN footprint_w REAL")?;
            self.add_column("ALTER TABLE parts ADD COLUMN footprint_h REAL")?;
        }
        if from < 7 {
            // v6→v7: 端子台・付属品の種別列。**列の追加はデータの追補より先**に済ませる
            // (下の追補は全列を読み書きするので、列が欠けたままだと古いDBで失敗する)
            self.add_column("ALTER TABLE parts ADD COLUMN terminal_kind TEXT NOT NULL DEFAULT ''")?;
        }
        if from < 8 {
            // v7→v8: 端子の定義の列
            self.add_column("ALTER TABLE parts ADD COLUMN functions TEXT NOT NULL DEFAULT ''")?;
        }
        if from < 9 {
            // v8→v9: 型付きの定格の列。読み取れる定格は`rated_voltage`と`rated_current_a`から作って読むので、
            // ここでは値を書かない (元の列を直したときに古い値が残らない)
            self.add_column("ALTER TABLE parts ADD COLUMN ratings TEXT NOT NULL DEFAULT ''")?;
        }
        if from < 10 {
            // v9→v10: 端子に接続できる本数と線径の列 (空欄は判定しない)
            self.add_column("ALTER TABLE parts ADD COLUMN terminal_max_wires INTEGER")?;
            self.add_column("ALTER TABLE parts ADD COLUMN terminal_max_sq REAL")?;
        }
        if from < 11 {
            // v10→v11: ケーブル部品の芯の表の列
            self.add_column("ALTER TABLE parts ADD COLUMN cable_cores TEXT NOT NULL DEFAULT ''")?;
        }
        if from < 5 {
            // v4→v5: PLCモジュールのサンプルを追補する。
            // 既に作られていたDBには列が増えただけでサンプルが1件も入らず、そのままでは
            // PLC I/O図面の生成でモジュールを1つも選べなかった。
            // 同じ型番の部品が既にあれば触らない (利用者が直したサンプルを上書きしない)。
            for part in plc_sample_parts() {
                if self.get_part(&part.part_no)?.is_none() {
                    self.upsert_part(&as_sample(&part))?;
                }
            }
        }
        if from < 6 {
            // v5→v6: 寸法の無い同梱サンプルへフットプリント寸法を追補する
            // (自分で入れた寸法は書き換えない)
            for (part_no, w, h) in SAMPLE_FOOTPRINT_SIZES {
                let Some(part) = self.get_part(part_no)? else {
                    continue;
                };
                if part.footprint_size().is_none() {
                    self.upsert_part(&Part {
                        footprint_w: Some(*w),
                        footprint_h: Some(*h),
                        ..part
                    })?;
                }
            }
        }
        if from < 7 {
            // v6→v7: 同梱サンプルを追補する (利用者が直したサンプルは種別が空のときだけ埋め、
            // 付属品は無ければ足す)
            if let Some(tb) = self.get_part("MDK-TB-8P")? {
                if tb.terminal_kind.is_empty() {
                    self.upsert_part(&Part {
                        terminal_kind: "feed_through".into(),
                        ..tb
                    })?;
                }
            }
            for part in terminal_accessory_sample_parts() {
                if self.get_part(&part.part_no)?.is_none() {
                    self.upsert_part(&as_sample(&part))?;
                }
            }
        }
        self.conn.execute(
            "UPDATE meta SET value=?1 WHERE key='schema_version'",
            [SCHEMA_VERSION.to_string()],
        )?;
        Ok(())
    }

    /// サンプル部品 (ダミー型番)。新規作成時のみ呼ばれる。
    fn seed_samples(&self) -> Result<(), PartsError> {
        let samples = [
            Part {
                part_no: "MDK-FUSE-5A".into(),
                name: "ガラス管ヒューズ 5A".into(),
                category: "protection".into(),
                symbol_id: "fuse".into(),
                rated_voltage: "AC250V".into(),
                rated_current_a: Some(5.0),
                price: Some(50.0),
                ..Default::default()
            },
            Part {
                part_no: "MDK-RLY-24V".into(),
                name: "パワーリレー DC24Vコイル".into(),
                category: "relay".into(),
                symbol_id: "relay_coil".into(),
                rated_voltage: "DC24V".into(),
                rated_current_a: Some(0.05),
                price: Some(900.0),
                // 2c接点 (2回路の切替接点) = a接点2 + b接点2
                contact_config: "2NO+2NC".into(),
                ..Default::default()
            },
            Part {
                part_no: "MDK-RLY-MY2N-DC24".into(),
                name: "小型パワーリレー MY2N相当 2c DC24V".into(),
                category: "relay".into(),
                symbol_id: "relay_coil".into(),
                rated_voltage: "DC24V".into(),
                rated_current_a: Some(0.04),
                price: Some(880.0),
                contact_config: "2NO+2NC".into(),
                ..Default::default()
            },
            Part {
                part_no: "MDK-TB-8P".into(),
                name: "端子台 8極".into(),
                category: "connector".into(),
                symbol_id: "terminal_block_8p".into(),
                rated_voltage: "AC600V".into(),
                rated_current_a: Some(20.0),
                price: Some(450.0),
                terminal_kind: "feed_through".into(),
                ..Default::default()
            },
            Part {
                part_no: "MDK-LAMP-24V".into(),
                name: "表示灯 DC24V".into(),
                category: "output".into(),
                symbol_id: "lamp".into(),
                rated_voltage: "DC24V".into(),
                rated_current_a: Some(0.02),
                price: Some(600.0),
                ..Default::default()
            },
            Part {
                part_no: "MDK-CONN-3P".into(),
                name: "コネクタ 3極".into(),
                category: "connector".into(),
                symbol_id: "connector_3p".into(),
                rated_current_a: Some(3.0),
                price: Some(120.0),
                ..Default::default()
            },
        ];
        // PLC I/Oモジュール (M4仕様 §3)。メーカ別のアドレス体系をひと通り揃える
        for p in samples
            .iter()
            .chain(plc_sample_parts().iter())
            .chain(terminal_accessory_sample_parts().iter())
        {
            self.upsert_part(&as_sample(p))?;
        }
        for (part_no, color, sq) in [
            ("MDK-W-03SB", "light_blue", 0.3),
            ("MDK-W-075RD", "red", 0.75),
            ("MDK-W-075BK", "black", 0.75),
            ("MDK-W-20WH", "white", 2.0),
        ] {
            self.upsert_wire_part(&WirePartRow {
                part_no: part_no.into(),
                color: color.into(),
                sq,
                purchase_url: String::new(),
                price_per_m: None,
                note: "同梱サンプル".into(),
            })?;
        }
        Ok(())
    }

    pub fn upsert_part(&self, part: &Part) -> Result<(), PartsError> {
        let functions = part.functions.trim();
        if !functions.is_empty() && crate::device_function::parse_template(functions).is_none() {
            return Err(PartsError::InvalidFunctions(part.part_no.clone()));
        }
        let mut typed = crate::electrical::Ratings::new();
        for (field, value) in &part.ratings {
            let read = crate::electrical::parse_input(*field, value).map_err(|reason| PartsError::InvalidRating {
                part_no: part.part_no.clone(),
                field: field.name(),
                text: match value {
                    crate::electrical::RatingValue::Number(n) => n.to_string(),
                    crate::electrical::RatingValue::Text(t) => t.clone(),
                },
                reason,
            })?;
            typed.insert(*field, read);
        }
        // 以前からの列から作れる定格は書かない (列を直したときに古い値が残らない)
        let ratings = if typed.is_empty() || typed == legacy_ratings(part) {
            String::new()
        } else {
            serde_json::to_string(&typed).unwrap_or_default()
        };
        let cable_cores = part.cable_cores.as_ref().map(|c| {
            if c.is_empty() { String::new() } else { serde_json::to_string(c).unwrap_or_default() }
        });
        self.conn.execute(
            &format!(
                "INSERT INTO parts ({PART_COLUMNS}) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,COALESCE(?25,'')) \
                 ON CONFLICT(part_no) DO UPDATE SET \
                 maker=?2, name=?3, category=?4, symbol_id=?5, rated_voltage=?6, \
                 rated_current_a=?7, purchase_url=?8, datasheet_url=?9, price=?10, \
                 currency=?11, note=?12, model_3d=?13, mounting=?14, spice_model=?15, \
                 contact_config=?16, plc_module=?17, footprint_w=?18, footprint_h=?19, \
                 terminal_kind=?20, functions=?21, ratings=?22, \
                 terminal_max_wires=?23, terminal_max_sq=?24, \
                 cable_cores=COALESCE(?25, cable_cores)"
            ),
            rusqlite::params![
                part.part_no,
                part.maker,
                part.name,
                part.category,
                part.symbol_id,
                part.rated_voltage,
                part.rated_current_a,
                part.purchase_url,
                part.datasheet_url,
                part.price,
                part.currency,
                part.note,
                part.model_3d,
                part.mounting,
                part.spice_model,
                part.contact_config,
                part.plc_module,
                part.footprint_w,
                part.footprint_h,
                part.terminal_kind,
                part.functions,
                ratings,
                part.terminal_max_wires,
                part.terminal_max_sq,
                cable_cores,
            ],
        )?;
        Ok(())
    }

    pub fn get_part(&self, part_no: &str) -> Result<Option<Part>, PartsError> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {PART_COLUMNS} FROM parts WHERE part_no=?1"))?;
        let mut rows = stmt.query_map([part_no], row_to_part)?;
        Ok(rows.next().transpose()?)
    }

    /// 登録済みの型番の`model_3d`だけを書き換える (空文字は登録の解除)。
    /// [`Self::upsert_part`]と違い、ほかの列には触れない。登録の無い型番はエラー。
    pub fn set_model_3d(&self, part_no: &str, model_3d: &str) -> Result<(), PartsError> {
        let updated = self
            .conn
            .execute("UPDATE parts SET model_3d=?2 WHERE part_no=?1", [part_no, model_3d])?;
        if updated == 0 {
            return Err(PartsError::NotRegistered(part_no.into()));
        }
        Ok(())
    }

    /// 端子1つに接続できる本数と最大の線径だけを書き換える (Noneは登録を削除)。
    pub fn set_terminal_capacity(&self, part_no: &str, max_wires: Option<u32>, max_sq: Option<f64>) -> Result<(), PartsError> {
        if max_wires == Some(0) || max_sq.is_some_and(|v| !(v.is_finite() && v > 0.0)) {
            return Err(PartsError::InvalidCapacity);
        }
        let updated = self.conn.execute(
            "UPDATE parts SET terminal_max_wires=?2, terminal_max_sq=?3 WHERE part_no=?1",
            rusqlite::params![part_no, max_wires, max_sq],
        )?;
        if updated == 0 {
            return Err(PartsError::NotRegistered(part_no.into()));
        }
        Ok(())
    }

    /// 部品表 (BOM拡張、M4 §5) の引き当て表。`part_nos`のうち部品DBに登録のある型番だけを
    /// 入れる (無い型番は表に入らず、部品表ではカタログ由来の欄が空欄になる)。
    /// 型番の一覧は [`crate::reports::bom_part_numbers`] で取る。
    pub fn bom_catalog<'a>(
        &self,
        part_nos: impl IntoIterator<Item = &'a str>,
    ) -> Result<crate::reports::BomCatalog, PartsError> {
        let mut catalog = crate::reports::BomCatalog::new();
        for no in part_nos {
            if let Some(part) = self.get_part(no)? {
                catalog.insert(no.to_string(), (&part).into());
            }
        }
        Ok(catalog)
    }

    /// 型番・名称・メーカの部分一致検索。categoryは完全一致で絞り込み。空クエリは全件。
    pub fn search_parts(&self, query: &str, category: Option<&str>) -> Result<Vec<Part>, PartsError> {
        let like = format!("%{}%", query.trim());
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {PART_COLUMNS} FROM parts \
             WHERE (part_no LIKE ?1 OR name LIKE ?1 OR maker LIKE ?1) \
             AND (?2 IS NULL OR category = ?2) \
             ORDER BY part_no"
        ))?;
        let rows = stmt.query_map(rusqlite::params![like, category], row_to_part)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// PLC I/Oモジュールの一覧 (`plc_module`列にモジュール定義が入っている部品だけ)。
    /// PLC I/O図面の生成で「どの機種を置くか」を選ぶモジュールライブラリになる。
    pub fn list_plc_modules(&self) -> Result<Vec<Part>, PartsError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {PART_COLUMNS} FROM parts WHERE plc_module <> '' ORDER BY part_no"
        ))?;
        let rows = stmt.query_map([], row_to_part)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// 型番 → フットプリント寸法 (幅, 高さ) mm の対応表。盤レイアウトの未配置部品一覧
    /// ([`crate::panel::unplaced_components`]) が引く。幅と高さが揃っている部品だけが載る。
    pub fn footprint_sizes(&self) -> Result<crate::panel::FootprintSizes, PartsError> {
        let mut stmt = self.conn.prepare(
            "SELECT part_no, footprint_w, footprint_h FROM parts \
             WHERE footprint_w > 0 AND footprint_h > 0 ORDER BY part_no",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                (row.get::<_, f64>(1)?, row.get::<_, f64>(2)?),
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn delete_part(&self, part_no: &str) -> Result<bool, PartsError> {
        Ok(self
            .conn
            .execute("DELETE FROM parts WHERE part_no=?1", [part_no])?
            > 0)
    }

    pub fn upsert_wire_part(&self, row: &WirePartRow) -> Result<(), PartsError> {
        self.conn.execute(
            "INSERT INTO wire_parts (part_no, color, sq, purchase_url, price_per_m, note) \
             VALUES (?1,?2,?3,?4,?5,?6) \
             ON CONFLICT(part_no) DO UPDATE SET \
             color=?2, sq=?3, purchase_url=?4, price_per_m=?5, note=?6",
            rusqlite::params![
                row.part_no,
                row.color,
                row.sq,
                row.purchase_url,
                row.price_per_m,
                row.note
            ],
        )?;
        Ok(())
    }

    pub fn list_wire_parts(&self) -> Result<Vec<WirePartRow>, PartsError> {
        let mut stmt = self.conn.prepare(
            "SELECT part_no, color, sq, purchase_url, price_per_m, note \
             FROM wire_parts ORDER BY part_no",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(WirePartRow {
                part_no: row.get(0)?,
                color: row.get(1)?,
                sq: row.get(2)?,
                purchase_url: row.get(3)?,
                price_per_m: row.get(4)?,
                note: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// 線色+sqから品番を引く。
    pub fn find_wire_part(&self, color: &str, sq: f64) -> Result<Option<WirePartRow>, PartsError> {
        Ok(self
            .list_wire_parts()?
            .into_iter()
            .find(|w| w.color == color && (w.sq - sq).abs() < 1e-9))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_db(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("madake-parts-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("{name}-{}.sqlite", std::process::id()));
        std::fs::remove_file(&p).ok();
        p
    }

    /// Opening a new database creates the schema and seeds sample parts exactly once; reopening never re-seeds.
    /// 新規DBを開くとスキーマ作成とサンプル投入が一度だけ行われ、開き直しても再投入されない。
    #[test]
    fn open_creates_schema_and_seeds_samples_once() {
        let path = tmp_db("seed");
        let db = PartsDb::open(&path).unwrap();
        let all = db.search_parts("", None).unwrap();
        assert!(all.len() >= 5, "サンプル部品が入る: {}", all.len());
        assert!(!db.list_wire_parts().unwrap().is_empty(), "電線サンプルも入る");
        // 1件消して開き直してもサンプルは再投入されない
        let first = all[0].part_no.clone();
        assert!(db.delete_part(&first).unwrap());
        drop(db);
        let db = PartsDb::open(&path).unwrap();
        assert!(db.get_part(&first).unwrap().is_none(), "再投入されない");
        std::fs::remove_file(&path).ok();
    }

    /// Parts can be inserted, updated by part number, fetched, and searched by partial name match or exact category.
    /// 部品は登録・型番キーでの更新・取得ができ、名称の部分一致やカテゴリ完全一致で検索できる。
    #[test]
    fn upsert_get_and_search() {
        let path = tmp_db("crud");
        let db = PartsDb::open(&path).unwrap();
        let part = Part {
            part_no: "OMR-MY2N-D2-DC24".into(),
            maker: "オムロン".into(),
            name: "ミニパワーリレー 2極".into(),
            category: "relay".into(),
            symbol_id: "relay_coil".into(),
            rated_voltage: "DC24V".into(),
            rated_current_a: Some(0.05),
            purchase_url: "https://example.com/buy".into(),
            datasheet_url: "https://example.com/ds.pdf".into(),
            price: Some(880.0),
            currency: "JPY".into(),
            note: "テスト".into(),
            ..Default::default()
        };
        db.upsert_part(&part).unwrap();
        // 読み戻すと、定格電圧と定格電流から作った型付きの定格が添う
        let read = Part { ratings: legacy_ratings(&part), ..part.clone() };
        assert_eq!(db.get_part("OMR-MY2N-D2-DC24").unwrap(), Some(read));
        // 上書き
        let mut updated = part.clone();
        updated.price = Some(920.0);
        db.upsert_part(&updated).unwrap();
        assert_eq!(db.get_part("OMR-MY2N-D2-DC24").unwrap().unwrap().price, Some(920.0));
        // 検索: 名称部分一致 + カテゴリ絞り込み
        let hits = db.search_parts("ミニパワー", None).unwrap();
        assert_eq!(hits.len(), 1);
        let hits = db.search_parts("", Some("relay")).unwrap();
        assert!(hits.iter().any(|p| p.part_no == "OMR-MY2N-D2-DC24"));
        assert!(db.search_parts("存在しない部品", None).unwrap().is_empty());
        std::fs::remove_file(&path).ok();
    }

    /// Registering a 3D model changes only the model path of that part and leaves every other field as it was.
    /// 3Dモデルの登録は、その部品の3Dモデルのパスだけを変え、ほかの項目は変えません。
    #[test]
    fn setting_the_3d_model_changes_nothing_else() {
        let path = tmp_db("model3d");
        let db = PartsDb::open(&path).unwrap();
        let before = db.get_part("MDK-FUSE-5A").unwrap().unwrap();
        db.set_model_3d("MDK-FUSE-5A", "/models/fuse.step").unwrap();
        let after = db.get_part("MDK-FUSE-5A").unwrap().unwrap();
        assert_eq!(after, Part { model_3d: "/models/fuse.step".into(), ..before });
        std::fs::remove_file(&path).ok();
    }

    /// Saving an empty path removes the registered 3D model.
    /// 空のパスを保存すると、3Dモデルの登録が解除されます。
    #[test]
    fn an_empty_path_unregisters_the_3d_model() {
        let path = tmp_db("model3d-clear");
        let db = PartsDb::open(&path).unwrap();
        db.set_model_3d("MDK-FUSE-5A", "/models/fuse.step").unwrap();
        db.set_model_3d("MDK-FUSE-5A", "").unwrap();
        assert_eq!(db.get_part("MDK-FUSE-5A").unwrap().unwrap().model_3d, "");
        std::fs::remove_file(&path).ok();
    }

    /// A 3D model cannot be registered for a part number that is not in the parts database, and no part is added.
    /// 部品DBにない型番には3Dモデルを登録できず、部品も追加されません。
    #[test]
    fn a_3d_model_needs_a_registered_part_number() {
        let path = tmp_db("model3d-unknown");
        let db = PartsDb::open(&path).unwrap();
        let err = db.set_model_3d("SAMPLE0001", "/models/a.step").unwrap_err();
        assert!(matches!(err, PartsError::NotRegistered(no) if no == "SAMPLE0001"));
        assert!(db.get_part("SAMPLE0001").unwrap().is_none());
        std::fs::remove_file(&path).ok();
    }

    /// Wire parts are registered and looked up by exact color + gauge combination.
    /// 電線品番は登録でき、線色+線径の完全一致で引き当てられる。
    #[test]
    fn wire_parts_crud_and_lookup() {
        let path = tmp_db("wire");
        let db = PartsDb::open(&path).unwrap();
        // サンプルに無い 色+sq の組で登録・検索する
        db.upsert_wire_part(&WirePartRow {
            part_no: "TEST-W-125GN".into(),
            color: "green".into(),
            sq: 1.25,
            purchase_url: String::new(),
            price_per_m: Some(35.0),
            note: String::new(),
        })
        .unwrap();
        let hit = db.find_wire_part("green", 1.25).unwrap().unwrap();
        assert_eq!(hit.part_no, "TEST-W-125GN");
        assert!(db.find_wire_part("green", 2.0).unwrap().is_none());
        std::fs::remove_file(&path).ok();
    }

    /// An old schema-v1 database migrates to v2 on open, preserving existing rows and gaining the spice_model column.
    /// 旧スキーマv1のDBは開いた時点でv2へ移行され、既存データを保持したままspice_model列が使えるようになる。
    #[test]
    fn v1_database_migrates_to_v2_preserving_data() {
        let path = tmp_db("migrate");
        // v1相当のDBを手で作る (spice_model列なし、version=1)
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta VALUES ('schema_version', '1');
                 CREATE TABLE parts (
                   part_no TEXT PRIMARY KEY,
                   maker TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
                   category TEXT NOT NULL DEFAULT '', symbol_id TEXT NOT NULL DEFAULT '',
                   rated_voltage TEXT NOT NULL DEFAULT '', rated_current_a REAL,
                   purchase_url TEXT NOT NULL DEFAULT '', datasheet_url TEXT NOT NULL DEFAULT '',
                   price REAL, currency TEXT NOT NULL DEFAULT 'JPY',
                   note TEXT NOT NULL DEFAULT '', model_3d TEXT NOT NULL DEFAULT '',
                   mounting TEXT NOT NULL DEFAULT ''
                 );
                 INSERT INTO parts (part_no, name) VALUES ('OLD-1', '旧部品');
                 CREATE TABLE wire_parts (
                   part_no TEXT PRIMARY KEY, color TEXT NOT NULL, sq REAL NOT NULL,
                   purchase_url TEXT NOT NULL DEFAULT '', price_per_m REAL,
                   note TEXT NOT NULL DEFAULT ''
                 );",
            )
            .unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        // 既存データが残り、spice_modelは空文字で読める
        let old = db.get_part("OLD-1").unwrap().unwrap();
        assert_eq!(old.name, "旧部品");
        assert_eq!(old.spice_model, "");
        // spice_modelの書き込みも可能
        let mut updated = old.clone();
        updated.spice_model = "D1 {a} {k} DMOD".into();
        db.upsert_part(&updated).unwrap();
        assert_eq!(
            db.get_part("OLD-1").unwrap().unwrap().spice_model,
            "D1 {a} {k} DMOD"
        );
        // サンプルは再投入されない (v1で既にseed済みの想定)
        assert!(db.get_part("MDK-FUSE-5A").unwrap().is_none());
        std::fs::remove_file(&path).ok();
    }

    /// An old schema-v2 database migrates to v3 on open, preserving existing rows and gaining the contact_config column.
    /// 旧スキーマv2のDBは開いた時点でv3へ移行され、既存データを保持したままcontact_config列が使えるようになる。
    #[test]
    fn v2_database_migrates_to_v3_preserving_data() {
        let path = tmp_db("migrate-v3");
        // v2相当のDBを手で作る (contact_config列なし、version=2)
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta VALUES ('schema_version', '2');
                 CREATE TABLE parts (
                   part_no TEXT PRIMARY KEY,
                   maker TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
                   category TEXT NOT NULL DEFAULT '', symbol_id TEXT NOT NULL DEFAULT '',
                   rated_voltage TEXT NOT NULL DEFAULT '', rated_current_a REAL,
                   purchase_url TEXT NOT NULL DEFAULT '', datasheet_url TEXT NOT NULL DEFAULT '',
                   price REAL, currency TEXT NOT NULL DEFAULT 'JPY',
                   note TEXT NOT NULL DEFAULT '', model_3d TEXT NOT NULL DEFAULT '',
                   mounting TEXT NOT NULL DEFAULT '', spice_model TEXT NOT NULL DEFAULT ''
                 );
                 INSERT INTO parts (part_no, name, spice_model) VALUES ('OLD-2', '旧部品', 'R1 a b 1k');
                 CREATE TABLE wire_parts (
                   part_no TEXT PRIMARY KEY, color TEXT NOT NULL, sq REAL NOT NULL,
                   purchase_url TEXT NOT NULL DEFAULT '', price_per_m REAL,
                   note TEXT NOT NULL DEFAULT ''
                 );",
            )
            .unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        // 既存データが残り、contact_configは空文字で読める
        let old = db.get_part("OLD-2").unwrap().unwrap();
        assert_eq!(old.name, "旧部品");
        assert_eq!(old.spice_model, "R1 a b 1k");
        assert_eq!(old.contact_config, "");
        // contact_configの書き込みも可能
        let mut updated = old.clone();
        updated.contact_config = "2NO+2NC".into();
        db.upsert_part(&updated).unwrap();
        assert_eq!(
            db.get_part("OLD-2").unwrap().unwrap().contact_config,
            "2NO+2NC"
        );
        // サンプルは再投入されない (v2で既にseed済みの想定)
        assert!(db.get_part("MDK-FUSE-5A").unwrap().is_none());
        std::fs::remove_file(&path).ok();
    }

    /// The bundled sample relay carries its contact configuration, so a freshly placed relay can be checked for contact overflow.
    /// 同梱のサンプルリレーは接点構成を持っているので、配置直後から接点数超過の検証ができる。
    #[test]
    fn sample_relay_part_has_a_contact_configuration() {
        let path = tmp_db("relay-config");
        let db = PartsDb::open(&path).unwrap();
        let relays = db.search_parts("", Some("relay")).unwrap();
        assert!(!relays.is_empty(), "リレーのサンプルがある");
        assert!(
            relays.iter().all(|p| !p.contact_config.is_empty()),
            "接点構成が入っている: {relays:?}"
        );
        std::fs::remove_file(&path).ok();
    }

    /// An old schema-v3 database migrates to v4 on open, preserving existing rows and gaining the plc_module column.
    /// 旧スキーマv3のDBは開いた時点でv4へ移行され、既存データを保持したままplc_module列が使えるようになる。
    #[test]
    fn v3_database_migrates_to_v4_preserving_data() {
        let path = tmp_db("migrate-v4");
        // v3相当のDBを手で作る (plc_module列なし、version=3)
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta VALUES ('schema_version', '3');
                 CREATE TABLE parts (
                   part_no TEXT PRIMARY KEY,
                   maker TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
                   category TEXT NOT NULL DEFAULT '', symbol_id TEXT NOT NULL DEFAULT '',
                   rated_voltage TEXT NOT NULL DEFAULT '', rated_current_a REAL,
                   purchase_url TEXT NOT NULL DEFAULT '', datasheet_url TEXT NOT NULL DEFAULT '',
                   price REAL, currency TEXT NOT NULL DEFAULT 'JPY',
                   note TEXT NOT NULL DEFAULT '', model_3d TEXT NOT NULL DEFAULT '',
                   mounting TEXT NOT NULL DEFAULT '', spice_model TEXT NOT NULL DEFAULT '',
                   contact_config TEXT NOT NULL DEFAULT ''
                 );
                 INSERT INTO parts (part_no, name, contact_config) VALUES ('OLD-3', '旧部品', '2NO');
                 CREATE TABLE wire_parts (
                   part_no TEXT PRIMARY KEY, color TEXT NOT NULL, sq REAL NOT NULL,
                   purchase_url TEXT NOT NULL DEFAULT '', price_per_m REAL,
                   note TEXT NOT NULL DEFAULT ''
                 );",
            )
            .unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        let old = db.get_part("OLD-3").unwrap().unwrap();
        assert_eq!(old.name, "旧部品");
        assert_eq!(old.contact_config, "2NO");
        assert_eq!(old.plc_module, "", "PLCモジュールでない部品は空欄");
        // plc_moduleの書き込みも可能
        let mut updated = old.clone();
        updated.plc_module =
            r#"{"points":8,"kind":"DI","address_prefix":"X","address_style":"mitsubishi"}"#.into();
        db.upsert_part(&updated).unwrap();
        assert!(db
            .get_part("OLD-3")
            .unwrap()
            .unwrap()
            .plc_module
            .contains("\"points\":8"));
        // サンプルは再投入されない (v3で既にseed済みの想定)
        assert!(db.get_part("MDK-FUSE-5A").unwrap().is_none());
        std::fs::remove_file(&path).ok();
    }

    /// Opening an older parts database adds the bundled PLC module samples, so PLC I/O drawings can be generated without registering a module by hand.
    /// 前のバージョンで作られた部品DBを開くと同梱のPLCモジュールのサンプルが追補されるので、モジュールを手で登録しなくてもPLC I/O図面を作れる。
    #[test]
    fn an_older_database_gains_the_bundled_plc_module_samples() {
        for from in [3, 4] {
            let path = tmp_db(&format!("migrate-v5-plc-samples-{from}"));
            {
                let conn = rusqlite::Connection::open(&path).unwrap();
                conn.execute_batch(&format!(
                    "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                     INSERT INTO meta VALUES ('schema_version', '{from}');
                     CREATE TABLE parts (
                       part_no TEXT PRIMARY KEY,
                       maker TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
                       category TEXT NOT NULL DEFAULT '', symbol_id TEXT NOT NULL DEFAULT '',
                       rated_voltage TEXT NOT NULL DEFAULT '', rated_current_a REAL,
                       purchase_url TEXT NOT NULL DEFAULT '', datasheet_url TEXT NOT NULL DEFAULT '',
                       price REAL, currency TEXT NOT NULL DEFAULT 'JPY',
                       note TEXT NOT NULL DEFAULT '', model_3d TEXT NOT NULL DEFAULT '',
                       mounting TEXT NOT NULL DEFAULT '', spice_model TEXT NOT NULL DEFAULT '',
                       contact_config TEXT NOT NULL DEFAULT ''{plc_column}
                     );
                     -- サンプルと同じ型番を自分で登録済みのケース (上書きされてはいけない)
                     INSERT INTO parts (part_no, name) VALUES ('MDK-PLC-DI8-SIEMENS', '自分で登録した部品');
                     CREATE TABLE wire_parts (
                       part_no TEXT PRIMARY KEY, color TEXT NOT NULL, sq REAL NOT NULL,
                       purchase_url TEXT NOT NULL DEFAULT '', price_per_m REAL,
                       note TEXT NOT NULL DEFAULT ''
                     );",
                    plc_column = if from >= 4 {
                        ", plc_module TEXT NOT NULL DEFAULT ''"
                    } else {
                        ""
                    }
                ))
                .unwrap();
            }
            let db = PartsDb::open(&path).unwrap();
            let modules = db.list_plc_modules().unwrap();
            assert!(
                modules.len() >= 3,
                "v{from}から移行したDBでもPLCモジュールを選べる: {modules:?}"
            );
            // 同じ型番の既存部品はそのまま (PLCモジュール定義も付かない)
            let mine = db.get_part("MDK-PLC-DI8-SIEMENS").unwrap().unwrap();
            assert_eq!(mine.name, "自分で登録した部品");
            assert_eq!(mine.plc_module, "");
            // PLC以外のサンプルは再投入されない (旧版で既にseed済みの想定)
            assert!(db.get_part("MDK-FUSE-5A").unwrap().is_none());
            std::fs::remove_file(&path).ok();
        }
    }

    /// The bundled samples include PLC modules covering the Mitsubishi, Siemens and Allen-Bradley address styles.
    /// 同梱サンプルには三菱・Siemens・Allen-Bradleyのアドレス体系をひと通り含むPLCモジュールが入っている。
    #[test]
    fn sample_plc_modules_cover_the_three_address_styles() {
        let path = tmp_db("plc-samples");
        let db = PartsDb::open(&path).unwrap();
        let modules = db.list_plc_modules().unwrap();
        assert!(modules.len() >= 3, "PLCモジュールのサンプル: {modules:?}");
        let specs: Vec<crate::plc::PlcModuleSpec> = modules
            .iter()
            .map(|p| crate::plc::PlcModuleSpec::parse(&p.plc_module).expect("読める定義"))
            .collect();
        assert!(specs.iter().any(|s| s.kind == crate::plc::PlcIoKind::Di && s.points == 16));
        assert!(specs.iter().any(|s| s.kind == crate::plc::PlcIoKind::Do && s.points == 16));
        assert!(specs
            .iter()
            .any(|s| s.address_style == crate::plc::PlcAddressStyle::Siemens && s.points == 8));
        for style in [
            crate::plc::PlcAddressStyle::Mitsubishi,
            crate::plc::PlcAddressStyle::Siemens,
            crate::plc::PlcAddressStyle::Ab,
        ] {
            assert!(
                specs.iter().any(|s| s.address_style == style),
                "{style:?}のサンプルがある: {specs:?}"
            );
        }
        // モジュールは点数に合った動的シンボルを既定に持つ
        for (part, spec) in modules.iter().zip(&specs) {
            assert_eq!(part.symbol_id, spec.symbol_id(), "{}", part.part_no);
        }
        std::fs::remove_file(&path).ok();
    }

    /// The PLC module list contains only parts that carry a module definition, so ordinary parts never show up in the module library.
    /// PLCモジュールの一覧はモジュール定義を持つ部品だけを返すので、普通の部品がモジュールライブラリに紛れ込まない。
    #[test]
    fn the_plc_module_list_contains_only_parts_with_a_module_definition() {
        let path = tmp_db("plc-only");
        let db = PartsDb::open(&path).unwrap();
        let modules = db.list_plc_modules().unwrap();
        assert!(modules.iter().all(|p| !p.plc_module.is_empty()));
        assert!(
            !modules.iter().any(|p| p.part_no == "MDK-FUSE-5A"),
            "PLCでない部品は出ない"
        );
        std::fs::remove_file(&path).ok();
    }

    /// An old schema-v5 database migrates to v6 on open, preserving existing rows and gaining the footprint size columns used by panel layouts.
    /// 旧スキーマv5のDBは開いた時点でv6へ移行され、既存データを保持したまま盤レイアウト用のフットプリント寸法の列が使えるようになる。
    #[test]
    fn v5_database_migrates_to_v6_preserving_data() {
        let path = tmp_db("migrate-v6");
        // v5相当のDBを手で作る (footprint_w/footprint_h列なし、version=5)
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta VALUES ('schema_version', '5');
                 CREATE TABLE parts (
                   part_no TEXT PRIMARY KEY,
                   maker TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
                   category TEXT NOT NULL DEFAULT '', symbol_id TEXT NOT NULL DEFAULT '',
                   rated_voltage TEXT NOT NULL DEFAULT '', rated_current_a REAL,
                   purchase_url TEXT NOT NULL DEFAULT '', datasheet_url TEXT NOT NULL DEFAULT '',
                   price REAL, currency TEXT NOT NULL DEFAULT 'JPY',
                   note TEXT NOT NULL DEFAULT '', model_3d TEXT NOT NULL DEFAULT '',
                   mounting TEXT NOT NULL DEFAULT '', spice_model TEXT NOT NULL DEFAULT '',
                   contact_config TEXT NOT NULL DEFAULT '', plc_module TEXT NOT NULL DEFAULT ''
                 );
                 INSERT INTO parts (part_no, name, contact_config) VALUES ('OLD-5', '旧部品', '2NO');
                 CREATE TABLE wire_parts (
                   part_no TEXT PRIMARY KEY, color TEXT NOT NULL, sq REAL NOT NULL,
                   purchase_url TEXT NOT NULL DEFAULT '', price_per_m REAL,
                   note TEXT NOT NULL DEFAULT ''
                 );",
            )
            .unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        let old = db.get_part("OLD-5").unwrap().unwrap();
        assert_eq!(old.name, "旧部品");
        assert_eq!(old.contact_config, "2NO");
        assert_eq!(old.footprint_size(), None, "寸法未登録の部品は既定寸法で置く");
        // 寸法の書き込みも可能
        let mut updated = old.clone();
        updated.footprint_w = Some(45.0);
        updated.footprint_h = Some(80.0);
        db.upsert_part(&updated).unwrap();
        assert_eq!(
            db.get_part("OLD-5").unwrap().unwrap().footprint_size(),
            Some((45.0, 80.0))
        );
        std::fs::remove_file(&path).ok();
    }

    /// The bundled sample parts carry footprint sizes, so a part placed on a panel sheet gets its own outline instead of the fallback rectangle.
    /// 同梱のサンプル部品はフットプリント寸法を持っているので、盤シートへ置くと既定の矩形ではなくその部品の外形で入る。
    #[test]
    fn sample_parts_have_footprint_sizes() {
        let path = tmp_db("footprint-samples");
        let db = PartsDb::open(&path).unwrap();
        let relay = db.get_part("MDK-RLY-24V").unwrap().unwrap();
        assert!(relay.footprint_size().is_some(), "{relay:?}");
        let sizes = db.footprint_sizes().unwrap();
        assert!(sizes.contains_key("MDK-RLY-24V"));
        assert!(
            sizes.values().all(|(w, h)| *w > 0.0 && *h > 0.0),
            "寸法は正の値: {sizes:?}"
        );
        std::fs::remove_file(&path).ok();
    }

    /// Opening an older parts database fills in the footprint sizes of the bundled samples that have none yet, without touching sizes someone entered by hand.
    /// 前のバージョンで作られた部品DBを開くと、寸法の無い同梱サンプルにフットプリント寸法が追補される(自分で入れた寸法は書き換えない)。
    #[test]
    fn an_older_database_gains_the_bundled_footprint_sizes() {
        let path = tmp_db("footprint-migrate");
        {
            let db = PartsDb::open(&path).unwrap();
            // 自分で寸法を直したサンプル部品 (移行で上書きされてはいけない)
            let mut mine = db.get_part("MDK-FUSE-5A").unwrap().unwrap();
            mine.footprint_w = Some(99.0);
            mine.footprint_h = Some(99.0);
            db.upsert_part(&mine).unwrap();
            // 寸法の無いv5相当の状態へ戻す
            db.conn
                .execute(
                    "UPDATE parts SET footprint_w=NULL, footprint_h=NULL WHERE part_no<>'MDK-FUSE-5A'",
                    [],
                )
                .unwrap();
            db.conn
                .execute("UPDATE meta SET value='5' WHERE key='schema_version'", [])
                .unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        assert_eq!(
            db.get_part("MDK-FUSE-5A").unwrap().unwrap().footprint_size(),
            Some((99.0, 99.0)),
            "自分で入れた寸法はそのまま"
        );
        assert!(
            db.get_part("MDK-RLY-24V").unwrap().unwrap().footprint_size().is_some(),
            "寸法の無いサンプルには追補される"
        );
        std::fs::remove_file(&path).ok();
    }

    /// A part with only one of the two footprint dimensions filled in has no usable footprint size, because both width and height are needed to draw the outline.
    /// 幅か高さの片方しか入っていない部品はフットプリント寸法を持たない扱いになる(外形を描くには両方必要なため)。
    #[test]
    fn a_half_filled_footprint_size_is_not_used() {
        let half = Part {
            part_no: "HALF".into(),
            footprint_w: Some(30.0),
            ..Default::default()
        };
        assert_eq!(half.footprint_size(), None);
        let zero = Part {
            part_no: "ZERO".into(),
            footprint_w: Some(0.0),
            footprint_h: Some(30.0),
            ..Default::default()
        };
        assert_eq!(zero.footprint_size(), None, "0mmの外形は描けない");
    }

    /// The database path defaults to the OS app-data folder and can be overridden with MADAKE_PARTS_DB.
    /// DBパスの既定はOSのアプリデータフォルダで、MADAKE_PARTS_DBで上書きできる。
    #[test]
    fn default_path_respects_env_override() {
        // 環境変数が設定されていればそれを使う (プロセス全体に影響するのでキーは専用に)
        std::env::set_var("MADAKE_PARTS_DB", "/tmp/custom-parts.sqlite");
        assert_eq!(default_db_path(), PathBuf::from("/tmp/custom-parts.sqlite"));
        std::env::remove_var("MADAKE_PARTS_DB");
        assert!(default_db_path().ends_with("MadakeCAD/parts.sqlite"));
    }
    /// A schema-v7 parts database gains the terminal definition column, and a part keeps the definition it is saved with.
    /// 旧スキーマv7の部品DBは端子の定義の列が足され、登録した端子の定義は読み出せる。
    #[test]
    fn a_terminal_definition_is_stored_and_read_back() {
        let path = tmp_db("functions-v8");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta VALUES ('schema_version', '7');
                 CREATE TABLE parts (
                   part_no TEXT PRIMARY KEY,
                   maker TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
                   category TEXT NOT NULL DEFAULT '', symbol_id TEXT NOT NULL DEFAULT '',
                   rated_voltage TEXT NOT NULL DEFAULT '', rated_current_a REAL,
                   purchase_url TEXT NOT NULL DEFAULT '', datasheet_url TEXT NOT NULL DEFAULT '',
                   price REAL, currency TEXT NOT NULL DEFAULT 'JPY',
                   note TEXT NOT NULL DEFAULT '', model_3d TEXT NOT NULL DEFAULT '',
                   mounting TEXT NOT NULL DEFAULT '', spice_model TEXT NOT NULL DEFAULT '',
                   contact_config TEXT NOT NULL DEFAULT '', plc_module TEXT NOT NULL DEFAULT '',
                   footprint_w REAL, footprint_h REAL, terminal_kind TEXT NOT NULL DEFAULT ''
                 );
                 INSERT INTO parts (part_no, name) VALUES ('OLD-7', '旧部品');",
            )
            .unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        let old = db.get_part("OLD-7").unwrap().unwrap();
        assert_eq!(old.functions, "");
        let functions = r#"[{"kind":"contact_no","terminals":["13","14"]}]"#;
        db.upsert_part(&Part { functions: functions.into(), ..old }).unwrap();
        assert_eq!(db.get_part("OLD-7").unwrap().unwrap().functions, functions);
    }

    /// Saving the terminal capacity of a part changes only those two values, and empty values clear them.
    /// 端子の容量を保存すると、本数と線径だけが変わる。空の値は登録を削除する。
    #[test]
    fn the_terminal_capacity_is_saved_on_its_own() {
        let db = PartsDb::open(&tmp_db("capacity-set")).unwrap();
        let part = Part { part_no: "SAMPLE-TB25".into(), name: "端子台".into(), terminal_kind: "feed_through".into(), ..Default::default() };
        db.upsert_part(&part).unwrap();
        let before = db.get_part("SAMPLE-TB25").unwrap().unwrap();
        db.set_terminal_capacity("SAMPLE-TB25", Some(2), Some(2.5)).unwrap();
        let saved = db.get_part("SAMPLE-TB25").unwrap().unwrap();
        assert_eq!(saved, Part { terminal_max_wires: Some(2), terminal_max_sq: Some(2.5), ..before.clone() });
        db.set_terminal_capacity("SAMPLE-TB25", None, None).unwrap();
        assert_eq!(db.get_part("SAMPLE-TB25").unwrap().unwrap(), before);
    }

    /// A wire count of zero, a wire size that is not above zero and an unknown part number are refused and nothing changes.
    /// 本数0、0以下の線径、登録がない型番は拒否し、何も変わらない。
    #[test]
    fn an_impossible_terminal_capacity_is_refused() {
        let db = PartsDb::open(&tmp_db("capacity-bad")).unwrap();
        db.upsert_part(&Part { part_no: "SAMPLE-TB25".into(), terminal_max_wires: Some(2), ..Default::default() }).unwrap();
        for (wires, sq) in [(Some(0), None), (None, Some(0.0)), (None, Some(-1.0)), (None, Some(f64::NAN)), (None, Some(f64::INFINITY))] {
            assert!(matches!(db.set_terminal_capacity("SAMPLE-TB25", wires, sq), Err(PartsError::InvalidCapacity)), "{wires:?} {sq:?}");
        }
        assert_eq!(db.get_part("SAMPLE-TB25").unwrap().unwrap().terminal_max_wires, Some(2));
        assert!(matches!(db.set_terminal_capacity("SAMPLE-TB99", Some(1), None), Err(PartsError::NotRegistered(_))));
    }

    /// A part keeps the number of wires and the wire size its terminals take, and an older database gets the columns empty.
    /// 部品は端子に接続できる本数と線径を保持し、以前の部品DBの部品は空欄になる。
    #[test]
    fn a_part_keeps_the_capacity_of_its_terminals() {
        let path = tmp_db("capacity");
        {
            let db = PartsDb::open(&path).unwrap();
            db.conn.execute("ALTER TABLE parts DROP COLUMN terminal_max_wires", []).unwrap();
            db.conn.execute("ALTER TABLE parts DROP COLUMN terminal_max_sq", []).unwrap();
            db.conn.execute("UPDATE meta SET value='9' WHERE key='schema_version'", []).unwrap();
            db.conn.execute("INSERT INTO parts (part_no, name) VALUES ('OLD-9', '旧部品')", []).unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        let old = db.get_part("OLD-9").unwrap().unwrap();
        assert_eq!((old.terminal_max_wires, old.terminal_max_sq), (None, None));
        db.upsert_part(&Part { terminal_max_wires: Some(2), terminal_max_sq: Some(2.0), ..old }).unwrap();
        let saved = db.get_part("OLD-9").unwrap().unwrap();
        assert_eq!((saved.terminal_max_wires, saved.terminal_max_sq), (Some(2), Some(2.0)));
    }

    /// Saving a part whose terminal definition cannot be read is refused.
    /// 読み取れない端子の定義を持つ部品は、登録を断る。
    #[test]
    fn an_unreadable_terminal_definition_is_refused() {
        let db = PartsDb::open(&tmp_db("functions-bad")).unwrap();
        let part = Part {
            part_no: "BAD".into(),
            functions: r#"[{"kind":"contact_no","terminals":["13"]}]"#.into(),
            ..Default::default()
        };
        assert!(db.upsert_part(&part).is_err());
        assert!(db.get_part("BAD").unwrap().is_none());
    }

    /// An old schema-v6 database migrates to v7 on open, keeping its rows, gaining the terminal kind column, filling the bundled terminal block's kind and adding the terminal accessory samples.
    /// 旧スキーマv6のDBは開いた時点でv7へ移行され、既存データを保持したまま端子台の種別列が使えるようになり、同梱の端子台サンプルに種別が入り、端子台付属品のサンプルが足される。
    #[test]
    fn v6_database_migrates_to_v7_with_terminal_kinds_and_accessory_samples() {
        let path = tmp_db("migrate-v7");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO meta VALUES ('schema_version', '6');
                 CREATE TABLE parts (
                   part_no TEXT PRIMARY KEY,
                   maker TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '',
                   category TEXT NOT NULL DEFAULT '', symbol_id TEXT NOT NULL DEFAULT '',
                   rated_voltage TEXT NOT NULL DEFAULT '', rated_current_a REAL,
                   purchase_url TEXT NOT NULL DEFAULT '', datasheet_url TEXT NOT NULL DEFAULT '',
                   price REAL, currency TEXT NOT NULL DEFAULT 'JPY',
                   note TEXT NOT NULL DEFAULT '', model_3d TEXT NOT NULL DEFAULT '',
                   mounting TEXT NOT NULL DEFAULT '', spice_model TEXT NOT NULL DEFAULT '',
                   contact_config TEXT NOT NULL DEFAULT '', plc_module TEXT NOT NULL DEFAULT '',
                   footprint_w REAL, footprint_h REAL
                 );
                 INSERT INTO parts (part_no, name, symbol_id) VALUES ('MDK-TB-8P', '端子台 8極', 'terminal_block_8p');
                 INSERT INTO parts (part_no, name) VALUES ('OLD-6', '旧部品');
                 CREATE TABLE wire_parts (
                   part_no TEXT PRIMARY KEY, color TEXT NOT NULL, sq REAL NOT NULL,
                   purchase_url TEXT NOT NULL DEFAULT '', price_per_m REAL,
                   note TEXT NOT NULL DEFAULT ''
                 );",
            )
            .unwrap();
        }
        let db = PartsDb::open(&path).unwrap();
        assert_eq!(db.get_part("OLD-6").unwrap().unwrap().name, "旧部品");
        assert_eq!(db.get_part("OLD-6").unwrap().unwrap().terminal_kind, "");
        assert_eq!(db.get_part("MDK-TB-8P").unwrap().unwrap().terminal_kind, "feed_through");
        for (no, kind) in [("MDK-TB-EB", "end_bracket"), ("MDK-TB-PT", "partition"), ("MDK-TB-EP", "end_plate")] {
            assert_eq!(db.get_part(no).unwrap().expect(no).terminal_kind, kind);
        }
    }

    /// The BOM lookup table built from the parts database holds the maker, name, price, currency and purchase link of every listed part number it knows, and leaves unknown part numbers out.
    /// 部品DBから作る部品表の引き当て表には、登録のある型番ごとにメーカ・品名・価格・通貨・購入先が入り、登録の無い型番は入らない。
    #[test]
    fn the_bom_catalog_holds_only_registered_part_numbers() {
        let path = tmp_db("bom_catalog");
        let db = PartsDb::open(&path).unwrap();
        db.upsert_part(&Part {
            part_no: "SAMPLE-CAT1".into(),
            maker: "MakerA".into(),
            name: "Relay A".into(),
            price: Some(1200.0),
            currency: "JPY".into(),
            purchase_url: "https://example.com/a".into(),
            ..Default::default()
        })
        .unwrap();
        let catalog = db.bom_catalog(["SAMPLE-CAT1", "SAMPLE-NOPE"]).unwrap();
        assert_eq!(catalog.len(), 1);
        let e = &catalog["SAMPLE-CAT1"];
        assert_eq!((e.maker.as_str(), e.name.as_str()), ("MakerA", "Relay A"));
        assert_eq!(e.unit_price, Some(1200.0));
        assert_eq!((e.currency.as_str(), e.purchase_url.as_str()), ("JPY", "https://example.com/a"));
    }

    /// A freshly created parts database already holds the terminal block sample with its kind and the three terminal accessory samples.
    /// 新しく作った部品DBには、種別入りの端子台サンプルと端子台付属品3種のサンプルが最初から入っている。
    #[test]
    fn a_new_database_has_terminal_kinds_and_accessory_samples() {
        let db = PartsDb::open(&tmp_db("v7-new")).unwrap();
        assert_eq!(db.get_part("MDK-TB-8P").unwrap().unwrap().terminal_kind, "feed_through");
        let eb = db.get_part("MDK-TB-EB").unwrap().unwrap();
        assert_eq!(eb.terminal_kind, "end_bracket");
        assert_eq!(eb.category, "terminal_accessory");
    }


    fn backup_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("madake-parts-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 版7のデータベース (端子の定義の列が無い) に、利用者の部品を1件入れたもの。
    fn version_7(path: &Path) {
        drop(PartsDb::open(path).unwrap());
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.execute_batch(
            "ALTER TABLE parts DROP COLUMN functions;
             INSERT INTO parts (part_no, name, contact_config) VALUES ('MINE-1', 'my relay', '2NO');
             UPDATE meta SET value='7' WHERE key='schema_version';",
        )
        .unwrap();
    }

    /// Updating the parts database for a new version keeps the user's parts and leaves a copy of the old file beside it.
    /// 部品データベースを新しい版に更新しても利用者の部品は残り、更新前のファイルの写しも隣に残ります。
    #[test]
    fn updating_the_database_keeps_a_copy_of_the_old_file() {
        let dir = backup_dir("copy");
        let path = dir.join("parts.sqlite");
        version_7(&path);
        let db = PartsDb::open(&path).unwrap();
        let mine = db.get_part("MINE-1").unwrap().unwrap();
        assert_eq!((mine.name.as_str(), mine.contact_config.as_str(), mine.functions.as_str()), ("my relay", "2NO", ""));
        drop(db);
        let copy = rusqlite::Connection::open(dir.join("parts.v7.sqlite.bak")).unwrap();
        let version: String = copy.query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0)).unwrap();
        let count: u32 = copy.query_row("SELECT count(*) FROM parts WHERE part_no='MINE-1'", [], |r| r.get(0)).unwrap();
        assert_eq!((version.as_str(), count), ("7", 1));
        drop(copy);
        // 2回目からは更新しないので、写しも増えない
        drop(PartsDb::open(&path).unwrap());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// If updating the parts database fails halfway, the file stays exactly at the old version.
    /// 部品データベースの更新が途中で失敗したら、元の版のまま何も変わりません。
    #[test]
    fn a_failed_update_leaves_the_database_at_the_old_version() {
        let dir = backup_dir("failed");
        let path = dir.join("parts.sqlite");
        version_7(&path);
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER stop BEFORE UPDATE ON meta BEGIN SELECT RAISE(ABORT, 'no space'); END;",
        )
        .unwrap();
        assert!(PartsDb::open(&path).is_err());
        let columns: u32 = conn
            .query_row("SELECT count(*) FROM pragma_table_info('parts') WHERE name='functions'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(columns, 0, "the added column is taken back");
        conn.execute_batch("DROP TRIGGER stop;").unwrap();
        assert!(PartsDb::open(&path).unwrap().get_part("MINE-1").unwrap().is_some());
        drop(conn);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An older version of the app opens a newer parts database and, when it edits a part, keeps the terminal definition it does not know.
    /// 古い版のアプリで新しい部品データベースを開いて部品を編集しても、知らない端子の定義は消えません。
    #[test]
    fn an_older_app_keeps_the_terminal_definition() {
        let dir = backup_dir("older");
        let path = dir.join("parts.sqlite");
        let functions = r#"[{"kind":"contact_no","terminals":["9","5"]}]"#;
        let db = PartsDb::open(&path).unwrap();
        db.upsert_part(&Part { part_no: "R".into(), functions: functions.into(), ..Default::default() }).unwrap();
        drop(db);
        // 前の版の書き方: `functions` を知らない INSERT ... ON CONFLICT
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute(
            "INSERT INTO parts (part_no, name) VALUES ('R', 'renamed') ON CONFLICT(part_no) DO UPDATE SET name=excluded.name",
            [],
        )
        .unwrap();
        drop(old);
        let part = PartsDb::open(&path).unwrap().get_part("R").unwrap().unwrap();
        assert_eq!((part.name.as_str(), part.functions.as_str()), ("renamed", functions));
        std::fs::remove_dir_all(&dir).ok();
    }
}
