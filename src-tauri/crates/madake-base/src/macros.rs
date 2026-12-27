//! 回路マクロ (M4仕様 §2): 図面の一部を**そのまま再利用できる回路の部品**として
//! 保存し、別の場所・別のシートへ何度でも挿入する。
//!
//! 開始テンプレート ([`crate::templates`]) と同じ「Command列のJSON」形式で、次を足したもの:
//!
//! - `base_point`: 挿入時にカーソルへ来る基準点。座標はここからの**相対座標**で保存する
//! - `variants`: 同じ回路の代替形 (例 直入れ/正逆転/スターデルタ)。`commands`が既定
//!   (バリアント`"A"`相当) で、`variants`はその代わりに使う
//!
//! ```json
//! {
//!   "id": "motor_dol",
//!   "name": "Motor starter (DOL)",
//!   "name_ja": "モータ直入れ起動",
//!   "category": "motor",
//!   "base_point": { "x": 0.0, "y": 0.0 },
//!   "commands": [ { "type": "add_entity", "sheet_id": "00000000-…", "entity": { … } } ],
//!   "variants": [ { "key": "B", "name": "Reversing", "name_ja": "正逆転", "commands": [ … ] } ]
//! }
//! ```
//!
//! テンプレートと同じく、コマンド中のUUIDは**プレースホルダ**として扱う (nil = 挿入先
//! シート、それ以外 = 挿入のたびに新しいidへ振り直し。[`crate::templates::substitute`])。
//! 挿入は[`crate::command::Engine::execute_batch`]なので**undo一発**で全体が戻る。
//!
//! 保存先はユーザー領域 (`~/MadakeCAD/macros/*.json`) のみ。同梱マクロは無く、
//! 現場で作った回路がそのままライブラリになる。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, EditOrigin, Engine, Patch};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Orientation, PaperSize, Project, Sheet, SheetId};
use crate::netlist::rotate_local;
use crate::symbol::resolve_symbol;
use crate::templates::TemplateIssue;
use crate::{CoreError, Result};

/// ユーザーマクロの置き場を差し替える環境変数(既定は`~/MadakeCAD/macros`)。
pub const USER_MACROS_PATH_ENV: &str = "MADAKE_USER_MACROS_PATH";

/// 既定バリアントのキー。`variants`に無い場合、`commands`本体がこのキーとして扱われる。
pub const DEFAULT_VARIANT: &str = "A";

/// 読み込めなかったマクロファイル1件(壊れたJSON・未知のコマンド)。
/// 形はテンプレートの[`TemplateIssue`]と同じ(パス+理由)。
pub type MacroIssue = TemplateIssue;

/// 回路マクロ1件。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Macro {
    /// 安定ID (例: "motor_dol")。挿入時の指定に使う。
    pub id: String,
    /// 英語名。
    pub name: String,
    /// 日本語名。
    #[serde(default)]
    pub name_ja: String,
    /// 英語の説明。
    #[serde(default)]
    pub description: String,
    /// 日本語の説明。
    #[serde(default)]
    pub description_ja: String,
    /// 挿入ダイアログのツリーで束ねるための分類 (任意)。
    #[serde(default)]
    pub category: String,
    /// 基準点。保存時の座標原点であり、挿入時はここがカーソル位置へ来る。
    #[serde(default)]
    pub base_point: Point,
    /// 既定バリアント(`"A"`)のCommand列。座標は`base_point`からの相対。
    pub commands: Vec<serde_json::Value>,
    /// 代替バリアント(`"B"`以降)。
    #[serde(default)]
    pub variants: Vec<MacroVariant>,
    /// 可変値のスロット (定格・型番・信号名など)。省略可。
    #[serde(default)]
    pub placeholders: Vec<MacroPlaceholder>,
    /// 値セット (プレースホルダの値の組。挿入時に選ぶと一括設定される)。省略可。
    #[serde(default)]
    pub value_sets: Vec<MacroValueSet>,
}

/// マクロの**プレースホルダ**1件 = 「この回路のこの値は現場で決める」というスロット。
///
/// `key`が値セット側との合言葉で、`targets`がその値の行き先 (どのシンボルのどの欄か)。
/// 1つのkeyが複数の行き先を持てるので、「モータ容量」を選ぶだけでモータの型番・
/// ブレーカの定格・電線sqがまとめて決まる、という書き方ができる。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
pub struct MacroPlaceholder {
    /// 値セットから参照される名前 (例: "motor_rating")。マクロ内で一意。
    pub key: String,
    /// 英語の表示名。
    #[serde(default)]
    pub label: String,
    /// 日本語の表示名。
    #[serde(default)]
    pub label_ja: String,
    /// 値の行き先。
    #[serde(default)]
    pub targets: Vec<PlaceholderTarget>,
}

/// プレースホルダの値の行き先1つ (どのシンボルのどの欄へ書くか)。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
pub struct PlaceholderTarget {
    /// 保存時のエンティティid。マクロファイルの中では安定していて、挿入のたびに
    /// 新しいidへ振り直される ([`crate::templates::substitute`])。
    pub entity: EntityId,
    /// 書き込む欄: `"value"` (型番・値) または `"attrs.<名前>"` (名前付きの属性)。
    pub field: String,
}

/// **値セット**1件 = プレースホルダの値の組 (例: 「1.5kW」を選ぶと決まる値ぜんぶ)。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
pub struct MacroValueSet {
    /// 挿入時に指定するid (例: "1.5kw")。マクロ内で一意。
    pub id: String,
    /// 英語の表示名 (例: "1.5 kW (MMP 2.5-4A / 0.75sq)")。
    #[serde(default)]
    pub label: String,
    /// 日本語の表示名。
    #[serde(default)]
    pub label_ja: String,
    /// プレースホルダの`key` → 値。
    #[serde(default)]
    pub values: BTreeMap<String, String>,
}

/// プレースホルダの書き込み先の欄。
enum TargetField {
    /// シンボルの型番・値。
    Value,
    /// シンボルの名前付き属性。
    Attr(String),
}

/// `"value"` / `"attrs.<名前>"` を解釈する。それ以外は理由を添えて拒否する。
fn parse_field(field: &str) -> Result<TargetField> {
    if field == "value" {
        return Ok(TargetField::Value);
    }
    if let Some(name) = field.strip_prefix("attrs.") {
        if !name.is_empty() {
            return Ok(TargetField::Attr(name.to_string()));
        }
    }
    Err(CoreError::InvalidCommand(format!(
        "unknown macro placeholder field: {field} (expected \"value\" or \"attrs.<name>\")"
    )))
}

/// プレースホルダと値セットの**形**を確かめる (キーの空・重複、欄の書き方、
/// 値セットが宣言されていないキーを使っていないか)。行き先のエンティティが実在するかは
/// 保存時 ([`save_macro`]) と挿入時 ([`insert_macro`]) が見る。
pub fn validate_placeholders(
    placeholders: &[MacroPlaceholder],
    value_sets: &[MacroValueSet],
) -> Result<()> {
    let mut keys: BTreeSet<&str> = BTreeSet::new();
    for p in placeholders {
        if p.key.trim().is_empty() {
            return Err(CoreError::InvalidCommand(
                "macro placeholder key is empty".into(),
            ));
        }
        if !keys.insert(p.key.as_str()) {
            return Err(CoreError::InvalidCommand(format!(
                "duplicate macro placeholder key: {}",
                p.key
            )));
        }
        for t in &p.targets {
            parse_field(&t.field)?;
        }
    }
    let mut ids: BTreeSet<&str> = BTreeSet::new();
    for vs in value_sets {
        if vs.id.trim().is_empty() {
            return Err(CoreError::InvalidCommand("macro value set id is empty".into()));
        }
        if !ids.insert(vs.id.as_str()) {
            return Err(CoreError::InvalidCommand(format!(
                "duplicate macro value set id: {}",
                vs.id
            )));
        }
        for key in vs.values.keys() {
            if !keys.contains(key.as_str()) {
                return Err(CoreError::InvalidCommand(format!(
                    "macro value set {} uses an undeclared placeholder key: {key}",
                    vs.id
                )));
            }
        }
    }
    Ok(())
}

/// マクロの代替バリアント1件 (EPLANのマクロバリアントA〜Hに相当)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacroVariant {
    /// バリアントキー (例: "B")。
    pub key: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_ja: String,
    /// このバリアントのCommand列 (既定と同じく`base_point`からの相対座標)。
    pub commands: Vec<serde_json::Value>,
}

/// マクロ保存時に付ける情報 (名前・分類)。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacroMeta {
    /// 安定ID。空なら名前から自動生成する。
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_ja: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub description_ja: String,
    #[serde(default)]
    pub category: String,
    /// 可変値のスロット (保存ダイアログの「プレースホルダ」節)。省略可。
    #[serde(default)]
    pub placeholders: Vec<MacroPlaceholder>,
    /// 値セット (保存ダイアログの「値セット」節)。省略可。
    #[serde(default)]
    pub value_sets: Vec<MacroValueSet>,
    /// 既存のマクロ (`id`) へ足すバリアントのキー (`"A"`〜`"Z"`、EPLANのバリアントA〜Z)。
    /// 省略すると新しいマクロとして保存する。`id`のマクロが見つからないときも新しいマクロになる
    /// ([`save_macro_into`])。
    #[serde(default)]
    pub variant: Option<String>,
}

/// マクロの一覧と、読み込めなかったファイルの理由。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacroList {
    pub macros: Vec<Macro>,
    pub issues: Vec<MacroIssue>,
    /// ユーザーマクロの置き場 (UIが「ここにJSONを置けば並ぶ」と案内する)。
    #[serde(default)]
    pub user_dir: Option<String>,
}

impl Macro {
    /// 使えるバリアントキーを並び順で返す (既定の`"A"` + `variants`のキー)。
    /// 挿入プレビュー中のTab切替はこの並びを巡回する。
    pub fn variant_keys(&self) -> Vec<String> {
        let mut keys = vec![DEFAULT_VARIANT.to_string()];
        for v in &self.variants {
            if !keys.iter().any(|k| k.eq_ignore_ascii_case(&v.key)) {
                keys.push(v.key.clone());
            }
        }
        keys
    }

    /// 指定バリアントのCommand列 (JSONのまま)。`None`と`"A"`は既定の`commands`。
    fn variant_commands(&self, variant_key: Option<&str>) -> Result<&[serde_json::Value]> {
        let Some(key) = variant_key else {
            return Ok(&self.commands);
        };
        if let Some(v) = self.variants.iter().find(|v| v.key.eq_ignore_ascii_case(key)) {
            return Ok(&v.commands);
        }
        if key.eq_ignore_ascii_case(DEFAULT_VARIANT) {
            return Ok(&self.commands);
        }
        Err(CoreError::InvalidCommand(format!(
            "unknown macro variant: {key} (macro {})",
            self.id
        )))
    }

    /// 値セットのidを並び順で返す (挿入UIのドロップダウンの並び)。
    pub fn value_set_ids(&self) -> Vec<String> {
        self.value_sets.iter().map(|v| v.id.clone()).collect()
    }

    /// 値セットをidで引く (大文字小文字は区別しない)。
    pub fn value_set(&self, id: &str) -> Option<&MacroValueSet> {
        self.value_sets
            .iter()
            .find(|v| v.id.eq_ignore_ascii_case(id))
    }

    /// 挿入先シート向けにUUIDを差し替えたCommand列を組み立てる。
    ///
    /// 座標はまだ`base_point`基準の相対のまま。配置(平行移動・回転)と参照記号の
    /// 再採番は[`insert_macro`]が行う。
    pub fn commands_for(
        &self,
        sheet_id: SheetId,
        variant_key: Option<&str>,
    ) -> Result<Vec<Command>> {
        Ok(self.commands_and_remap(sheet_id, variant_key)?.0)
    }

    /// [`Self::commands_for`] に、保存時のid → 挿入後のidの対応表を添えたもの。
    /// プレースホルダの行き先 ([`PlaceholderTarget::entity`]) を引くのに使う。
    fn commands_and_remap(
        &self,
        sheet_id: SheetId,
        variant_key: Option<&str>,
    ) -> Result<(Vec<Command>, BTreeMap<Uuid, Uuid>)> {
        let mut value = serde_json::Value::Array(self.variant_commands(variant_key)?.to_vec());
        let mut remap: BTreeMap<Uuid, Uuid> = BTreeMap::new();
        crate::templates::substitute(&mut value, sheet_id, &mut remap);
        Ok((serde_json::from_value(value)?, remap))
    }
}

/// ユーザーマクロの置き場 (`~/MadakeCAD/macros`)。ホームが分からなければNone。
pub fn user_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(USER_MACROS_PATH_ENV) {
        return Some(PathBuf::from(p));
    }
    dirs::home_dir().map(|h| h.join("MadakeCAD").join("macros"))
}

/// 使えるマクロを列挙する(同梱は無く、ユーザー領域のみ)。
pub fn list() -> MacroList {
    list_from(user_dir().as_deref())
}

/// ディレクトリを明示して列挙する(テスト・組み込み用)。
///
/// 壊れたファイルが1つあっても残りは使えるように、**列挙は止めずに理由を持ち帰る**
/// (テンプレートと同じ方針)。
pub fn list_from(dir: Option<&Path>) -> MacroList {
    let mut out = MacroList::default();
    let Some(dir) = dir else {
        return out;
    };
    out.user_dir = Some(dir.display().to_string());
    for path in crate::templates::json_files(dir) {
        let loaded = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| parse(&text).map_err(|e| e.to_string()));
        match loaded {
            Ok(m) => match out.macros.iter_mut().find(|x| x.id == m.id) {
                Some(slot) => *slot = m,
                None => out.macros.push(m),
            },
            Err(message) => out.issues.push(MacroIssue {
                path: path.display().to_string(),
                message,
            }),
        }
    }
    out
}

/// 1つのマクロをidで取得する。
pub fn find(id: &str) -> Option<Macro> {
    list().macros.into_iter().find(|m| m.id == id)
}

/// JSONを読み、コマンド列 (既定・全バリアント) が本当にCommandとして読めるか、
/// プレースホルダ・値セットの形が通っているかまで確かめる。
fn parse(text: &str) -> Result<Macro> {
    let m: Macro = serde_json::from_str(text)?;
    let _: Vec<Command> = serde_json::from_value(serde_json::Value::Array(m.commands.clone()))?;
    for v in &m.variants {
        let _: Vec<Command> =
            serde_json::from_value(serde_json::Value::Array(v.commands.clone()))?;
    }
    validate_placeholders(&m.placeholders, &m.value_sets)?;
    Ok(m)
}

/// 選択したエンティティを回路マクロへ逆変換する。
///
/// - 座標は基準点 ([`base_point`]) からの**相対座標**になる
/// - ワイヤの線番 ([`crate::model::Wire::net`]) は**捨てる** (挿入先の図面で振り直す)。
///   ネットラベルは回路の一部なのでそのまま残る (挿入時の付け替えは [`rename_inserted`])
/// - エンティティidはプレースホルダとして保存し、挿入のたびに振り直される
///
/// 選択が空、または対象シートに無いidが混ざっているとエラー。
pub fn save_macro(
    project: &Project,
    sheet_id: SheetId,
    entity_ids: &[EntityId],
    meta: &MacroMeta,
) -> Result<Macro> {
    let sheet = project
        .sheet(sheet_id)
        .ok_or(CoreError::SheetNotFound(sheet_id))?;
    if entity_ids.is_empty() {
        return Err(CoreError::InvalidCommand(
            "macro selection is empty".into(),
        ));
    }
    let mut seen: BTreeSet<EntityId> = BTreeSet::new();
    let mut picked: Vec<&Entity> = Vec::new();
    for id in entity_ids {
        let entity = sheet
            .entities
            .get(id)
            .ok_or(CoreError::EntityNotFound(*id))?;
        if seen.insert(*id) {
            picked.push(entity);
        }
    }

    validate_placeholders(&meta.placeholders, &meta.value_sets)?;
    for p in &meta.placeholders {
        for t in &p.targets {
            let ok = picked
                .iter()
                .any(|e| matches!(e, Entity::Symbol(s) if s.id == t.entity));
            if !ok {
                return Err(CoreError::InvalidCommand(format!(
                    "macro placeholder {} points at an entity outside the selection: {}",
                    p.key, t.entity
                )));
            }
        }
    }

    let (base, commands) = relative_commands(project, &picked)?;

    let id = if meta.id.trim().is_empty() {
        derive_id(&meta.name)
    } else {
        meta.id.trim().to_string()
    };
    Ok(Macro {
        id,
        name: meta.name.clone(),
        name_ja: meta.name_ja.clone(),
        description: meta.description.clone(),
        description_ja: meta.description_ja.clone(),
        category: meta.category.clone(),
        base_point: base,
        commands,
        variants: Vec::new(),
        placeholders: meta.placeholders.clone(),
        value_sets: meta.value_sets.clone(),
    })
}

/// 選択したエンティティを、選択範囲の基準点 ([`base_point`]) からの相対座標の
/// `add_entity`列にする (線番は捨てる)。新規保存とバリアント追加で共通。
///
/// 他のエンティティを指すもの ([`Entity::refs`]。ケーブル・引き出し線付きの注記など) は
/// 指す相手より後に並べる (選択順のままだと、ケーブルを先に選んだハーネスの貼り付けで
/// ケーブルが配線や部品より先に置かれる。削除の逆コマンドと同じ並べ方)。
fn relative_commands(project: &Project, picked: &[&Entity]) -> Result<(Point, Vec<serde_json::Value>)> {
    let base = base_point(picked);
    let mut ordered: Vec<&Entity> = picked.to_vec();
    ordered.sort_by_key(|e| !e.refs().is_empty());
    let mut commands = Vec::with_capacity(ordered.len());
    for entity in ordered {
        let mut entity = (*entity).clone();
        // 貼り付けた部品は別の機器になるので、入力した電気の値は属性で持って行く
        crate::electrical::carry_inputs(project, &mut entity);
        // 元の機器を指したままだと、貼り付けたときに、保存した後に入力した値まで引き継いでしまう
        match &mut entity {
            Entity::Symbol(s) => s.device = None,
            Entity::Cable(c) => c.device = None,
            _ => {}
        }
        entity.translate(-base.x, -base.y);
        if let Entity::Wire(w) = &mut entity {
            w.net = None;
            w.net_fixed = false;
            w.number = None;
            w.net_name = None;
        }
        commands.push(serde_json::to_value(Command::AddEntity {
            sheet_id: Uuid::nil(),
            entity,
        })?);
    }
    // 両端を選んだ接続の長さと端末処理も持って行く (id は貼り付けのたびに付け替わる)
    let picked_ids: BTreeSet<EntityId> = picked.iter().map(|e| e.id()).collect();
    // 端子が全部選ばれた接続順も持って行く。長さと端末処理は順の接続に記録するので、順が先
    for sequence in &project.net_sequences {
        if sequence.ends.iter().all(|e| picked_ids.contains(&e.entity)) {
            let command = Command::SetNetSequence { ends: sequence.ends.clone(), skip_unfit: true };
            commands.push(serde_json::to_value(command)?);
        }
    }
    let entries: Vec<crate::connection_data::ConnectionDataChange> = project
        .connection_data
        .iter()
        .filter(|e| picked_ids.contains(&e.key.a.entity) && picked_ids.contains(&e.key.b.entity))
        .map(|e| crate::connection_data::ConnectionDataChange { key: e.key.clone(), data: Some(e.data.clone()) })
        .collect();
    if !entries.is_empty() {
        commands.push(serde_json::to_value(Command::SetConnectionData { entries, skip_missing: true })?);
    }
    Ok((base, commands))
}

/// バリアントキーを正規化する (`"a"`→`"A"`)。A〜Zの1文字だけを受け付ける。
fn variant_key(key: &str) -> Result<String> {
    let k = key.trim().to_ascii_uppercase();
    if k.len() == 1 && k.chars().all(|c| c.is_ascii_uppercase()) {
        Ok(k)
    } else {
        Err(CoreError::InvalidCommand(format!(
            "macro variant key must be one letter A-Z: {key:?}"
        )))
    }
}

/// マクロのコマンド列 (既定と全バリアント) に入っているシンボルの 保存時id → 参照記号。
fn saved_symbol_references(m: &Macro) -> BTreeMap<Uuid, String> {
    let mut out = BTreeMap::new();
    let all = m.commands.iter().chain(m.variants.iter().flat_map(|v| v.commands.iter()));
    for value in all {
        if let Ok(Command::AddEntity { entity: Entity::Symbol(s), .. }) =
            serde_json::from_value::<Command>(value.clone())
        {
            out.insert(s.id, s.reference.clone());
        }
    }
    out
}

/// 保存ダイアログの入口。`meta.variant`があり、`existing` (= `meta.id`で見つけた既存マクロ) が
/// あれば [`add_macro_variant`]、そうでなければ新しいマクロ ([`save_macro`])。
pub fn save_macro_into(
    existing: Option<&Macro>,
    project: &Project,
    sheet_id: SheetId,
    entity_ids: &[EntityId],
    meta: &MacroMeta,
) -> Result<Macro> {
    match (existing, meta.variant.as_deref()) {
        (Some(m), Some(key)) => add_macro_variant(m, project, sheet_id, entity_ids, key),
        _ => save_macro(project, sheet_id, entity_ids, meta),
    }
}

/// 既存のマクロへ、選択したエンティティをバリアント`key`として足す (EPLANの「名前を付けて
/// 保存」で既存のマクロ名を選んだときと同じ)。
///
/// - 登録済みのキーなら**そのバリアントだけ**を置き換える。`"A"`は既定のコマンド列を置き換える。
///   他のバリアント・名前・分類・値セットはそのまま
/// - プレースホルダの行き先は、**参照記号が同じシンボル**へ新しいバリアントでも結び付ける
///   (バリアントBを値セット付きで挿入しても、Aと同じキーで値が入る)。どのバリアントにも
///   無くなった行き先は捨てる
/// - キーはA〜Zの1文字 (大文字小文字は区別しない)。選択が空・シートに無いidはエラー
pub fn add_macro_variant(
    existing: &Macro,
    project: &Project,
    sheet_id: SheetId,
    entity_ids: &[EntityId],
    key: &str,
) -> Result<Macro> {
    let key = variant_key(key)?;
    let sheet = project
        .sheet(sheet_id)
        .ok_or(CoreError::SheetNotFound(sheet_id))?;
    if entity_ids.is_empty() {
        return Err(CoreError::InvalidCommand("macro selection is empty".into()));
    }
    let mut seen: BTreeSet<EntityId> = BTreeSet::new();
    let mut picked: Vec<&Entity> = Vec::new();
    for id in entity_ids {
        let entity = sheet.entities.get(id).ok_or(CoreError::EntityNotFound(*id))?;
        if seen.insert(*id) {
            picked.push(entity);
        }
    }
    let (base, commands) = relative_commands(project, &picked)?;
    // 置き換える前の 参照記号 → (欄, キー) を覚えておく
    let before = saved_symbol_references(existing);
    let mut m = existing.clone();
    if key == DEFAULT_VARIANT {
        m.commands = commands;
        m.base_point = base;
    } else if let Some(v) = m.variants.iter_mut().find(|v| v.key.eq_ignore_ascii_case(&key)) {
        v.commands = commands;
    } else {
        m.variants.push(MacroVariant {
            key: key.clone(),
            name: String::new(),
            name_ja: String::new(),
            commands,
        });
        m.variants.sort_by(|a, b| a.key.cmp(&b.key));
    }
    let after = saved_symbol_references(&m);
    let new_symbols: Vec<(Uuid, String)> = picked
        .iter()
        .filter_map(|e| match e {
            Entity::Symbol(s) => Some((s.id, s.reference.clone())),
            _ => None,
        })
        .collect();
    for p in &mut m.placeholders {
        let mut targets: Vec<PlaceholderTarget> = Vec::new();
        let mut push = |t: PlaceholderTarget| {
            if !targets.iter().any(|x| x.entity == t.entity && x.field == t.field) {
                targets.push(t);
            }
        };
        for t in &p.targets {
            if after.contains_key(&t.entity) {
                push(t.clone());
            }
            let Some(reference) = before.get(&t.entity) else { continue };
            for (id, r) in &new_symbols {
                if r == reference {
                    push(PlaceholderTarget { entity: *id, field: t.field.clone() });
                }
            }
        }
        p.targets = targets;
    }
    Ok(m)
}

/// 選択範囲の基準点: **左下に最も近いピン**。ピンが1つも無ければバウンディング
/// ボックスの左下角 (用紙座標系はY下向きなので x最小・y最大)。
///
/// 挿入時にこの点がカーソル位置へ来るので、ピンに合わせておくと配線の接続位置が
/// グリッドに乗ったまま置ける。
pub fn base_point(entities: &[&Entity]) -> Point {
    let mut pins: Vec<Point> = Vec::new();
    let mut pts: Vec<Point> = Vec::new();
    for entity in entities {
        match entity {
            Entity::Symbol(s) => {
                pts.push(s.at);
                if let Some(def) = resolve_symbol(&s.symbol_id) {
                    for (_, p) in crate::netlist::pin_positions(s, &def) {
                        pins.push(p);
                        pts.push(p);
                    }
                }
            }
            Entity::Wire(w) => pts.extend(w.points.iter().copied()),
            Entity::Harness(h) => pts.extend(h.points.iter().copied()),
            Entity::Shape(s) => pts.extend(s.points.iter().copied()),
            Entity::Junction(j) => pts.push(j.at),
            Entity::NetLabel(l) => pts.push(l.at),
            Entity::Text(t) => pts.push(t.at),
            Entity::WireLegend(l) => pts.push(l.at),
            Entity::Cable(c) => pts.extend(c.points.iter().chain(&c.run).copied()),
            // 盤レイアウトの要素はマクロ(回路の部分図)には入らない
            Entity::PanelOutline(_)
            | Entity::DinRail(_)
            | Entity::Duct(_)
            | Entity::Footprint(_)
            | Entity::PanelLegend(_)
            | Entity::Nameplate(_)
            | Entity::Dimension(_) => {}
        }
    }
    if pts.is_empty() {
        return Point::default();
    }
    let min_x = pts.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let max_y = pts.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let corner = Point::new(min_x, max_y);
    pins.into_iter()
        .min_by(|a, b| {
            a.distance_to(&corner)
                .total_cmp(&b.distance_to(&corner))
                .then(a.x.total_cmp(&b.x))
                .then(b.y.total_cmp(&a.y))
        })
        .unwrap_or(corner)
}

/// 名前から安定したidを作る (英数字以外は`_`)。英数字が無い名前(日本語だけ等)は
/// 重複しないidを振る。
fn derive_id(name: &str) -> String {
    let mut id = String::new();
    for ch in name.chars() {
        // 日本語などの文字も残す (英数字だけにすると「モータ1」と「ポンプ1」が同じ「1」になり、保存で上書きし合う)
        if ch.is_alphanumeric() {
            id.push(ch.to_ascii_lowercase());
        } else if !id.ends_with('_') {
            id.push('_');
        }
    }
    let id = id.trim_matches('_').to_string();
    if id.is_empty() {
        format!("macro_{}", Uuid::new_v4().simple())
    } else {
        id
    }
}

/// マクロをユーザー領域(`~/MadakeCAD/macros`)へJSONとして書き出す。
pub fn write_macro(m: &Macro) -> Result<PathBuf> {
    let dir = user_dir().ok_or_else(|| {
        CoreError::InvalidCommand("home directory not found for the macros folder".into())
    })?;
    write_macro_to(&dir, m)
}

/// ディレクトリを明示してマクロを書き出す。ファイル名は`{id}.json`。
pub fn write_macro_to(dir: &Path, m: &Macro) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let file: String = m
        .id
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let path = dir.join(format!("{file}.json"));
    std::fs::write(&path, serde_json::to_string_pretty(m)?)?;
    Ok(path)
}

/// 挿入時の反転 (既定は反転なし)。`x` = 左右、`y` = 上下。基準点を中心に、回転の**前**に反転する
/// (シンボルの「ローカルXの反転 → 回転」と同じ順)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mirror {
    pub x: bool,
    pub y: bool,
}

/// [`insert_macro_mirrored`] の反転なし。
#[allow(clippy::too_many_arguments)]
pub fn insert_macro(
    engine: &mut Engine,
    m: &Macro,
    variant_key: Option<&str>,
    value_set: Option<&str>,
    sheet_id: SheetId,
    at: Point,
    rotation: u16,
    origin: EditOrigin,
) -> Result<Patch> {
    insert_macro_mirrored(engine, m, variant_key, value_set, sheet_id, at, rotation, Mirror::default(), origin)
}

/// 読み込み済みのマクロを図面へ挿入する。**undo一発**で全体が戻る1件の編集になる。
///
/// - `at`: 基準点が来る位置 (カーソル位置)
/// - `rotation`: 0/90/180/270。回路全体を`at`まわりに回し、各シンボルの向きも回す
/// - `value_set`: 選んだ値セットのid。指定するとプレースホルダの行き先へ値が一括で入る
///   (省略すると保存時の値のまま)。値は挿入と同じ1回の編集に含まれるので**undo一発**
/// - 名前の付け替えは [`rename_inserted`] の規則:
///   - シンボルとケーブルの参照記号は、図面で使用済みの最大番号の次から**自動再採番**される
///     (マクロ内の相対関係とゼロ埋めの桁は保たれる。嵌合相手の指定も追従する)
///   - ワイヤの線番は消える (図面ごとに振り直すもののため)
///   - マクロ内に2つ以上あり図面に無いネットラベル名は `名前_番号` になる (2回挿入した
///     回路どうしがつながらないように)。それ以外のラベル名は変えない
///
/// 知らない値セットid・届かない行き先は**図面を変えずに**エラーになる (値が半分だけ
/// 入った回路は残さない)。
#[allow(clippy::too_many_arguments)]
pub fn insert_macro_mirrored(
    engine: &mut Engine,
    m: &Macro,
    variant_key: Option<&str>,
    value_set: Option<&str>,
    sheet_id: SheetId,
    at: Point,
    rotation: u16,
    mirror: Mirror,
    origin: EditOrigin,
) -> Result<Patch> {
    if engine.project().sheet(sheet_id).is_none() {
        return Err(CoreError::SheetNotFound(sheet_id));
    }
    let (mut commands, remap) = m.commands_and_remap(sheet_id, variant_key)?;
    if let Some(value_set) = value_set {
        apply_value_set(m, value_set, &remap, &mut commands)?;
    }
    let mut entities: Vec<&mut Entity> = commands
        .iter_mut()
        .filter_map(|cmd| match cmd {
            Command::AddEntity { entity, .. } => Some(entity),
            _ => None,
        })
        .collect();
    for entity in entities.iter_mut() {
        mirror_entity(entity, mirror)?;
        place_entity(entity, rotation, at);
    }
    rename_inserted(engine.project(), None, &mut entities);
    engine.execute_batch(commands, origin)
}

/// マクロをidで挿入する。未知のidは[`CoreError::InvalidCommand`]。
#[allow(clippy::too_many_arguments)]
pub fn apply(
    engine: &mut Engine,
    id: &str,
    variant_key: Option<&str>,
    value_set: Option<&str>,
    sheet_id: SheetId,
    at: Point,
    rotation: u16,
    origin: EditOrigin,
) -> Result<Patch> {
    apply_mirrored(engine, id, variant_key, value_set, sheet_id, at, rotation, Mirror::default(), origin)
}

/// [`apply`] の反転つき。
#[allow(clippy::too_many_arguments)]
pub fn apply_mirrored(
    engine: &mut Engine,
    id: &str,
    variant_key: Option<&str>,
    value_set: Option<&str>,
    sheet_id: SheetId,
    at: Point,
    rotation: u16,
    mirror: Mirror,
    origin: EditOrigin,
) -> Result<Patch> {
    let m = find(id).ok_or_else(|| CoreError::InvalidCommand(format!("unknown macro: {id}")))?;
    insert_macro_mirrored(engine, &m, variant_key, value_set, sheet_id, at, rotation, mirror, origin)
}

/// 選んだ値セットの値を、プレースホルダの行き先へ書き込む。
///
/// **全部書けると分かってから書く**: 知らない値セットid・宣言されていないキー・
/// このバリアントに無いエンティティ・シンボル以外への書き込みは、1つでもあれば
/// エラーになり、コマンド列には一切手を入れない (値が半分だけ入った回路を作らない)。
fn apply_value_set(
    m: &Macro,
    value_set: &str,
    remap: &BTreeMap<Uuid, Uuid>,
    commands: &mut [Command],
) -> Result<()> {
    let set = m.value_set(value_set).ok_or_else(|| {
        CoreError::InvalidCommand(format!(
            "unknown macro value set: {value_set} (macro {})",
            m.id
        ))
    })?;
    // (行き先のエンティティid, 欄, 値) をすべて解決してから書き込む。
    // 他のバリアントにだけある行き先は、このバリアントには関係が無いので飛ばす
    // (どのバリアントにも無い行き先は従来どおりエラー)。
    let in_macro = saved_symbol_references(m);
    let mut writes: Vec<(EntityId, TargetField, &str)> = Vec::new();
    for (key, value) in &set.values {
        let placeholder = m
            .placeholders
            .iter()
            .find(|p| &p.key == key)
            .ok_or_else(|| {
                CoreError::InvalidCommand(format!(
                    "macro value set {} uses an undeclared placeholder key: {key} (macro {})",
                    set.id, m.id
                ))
            })?;
        for target in &placeholder.targets {
            if !remap.contains_key(&target.entity) && in_macro.contains_key(&target.entity) {
                continue;
            }
            let entity_id = remap.get(&target.entity).copied().ok_or_else(|| {
                CoreError::InvalidCommand(format!(
                    "macro placeholder {key} points at an entity that is not in this macro: {} (macro {})",
                    target.entity, m.id
                ))
            })?;
            writes.push((entity_id, parse_field(&target.field)?, value.as_str()));
        }
    }
    for (entity_id, field, value) in writes {
        let mut done = false;
        for cmd in commands.iter_mut() {
            let Command::AddEntity {
                entity: Entity::Symbol(s),
                ..
            } = cmd
            else {
                continue;
            };
            if s.id != entity_id {
                continue;
            }
            match &field {
                TargetField::Value => s.value = value.to_string(),
                TargetField::Attr(name) => {
                    s.attrs.insert(name.clone(), value.to_string());
                }
            }
            done = true;
            break;
        }
        if !done {
            return Err(CoreError::InvalidCommand(format!(
                "macro placeholder target is not a symbol of this macro: {entity_id} (macro {})",
                m.id
            )));
        }
    }
    Ok(())
}

/// 相対座標 (基準点が原点) のエンティティを反転する。文字・表は位置だけが移る。
fn mirror_entity(entity: &mut Entity, mirror: Mirror) -> Result<()> {
    use crate::transform::{transform_entity, Transform};
    let pivot = Some(Point::new(0.0, 0.0));
    if mirror.x {
        *entity = transform_entity(entity, &Transform::MirrorX { pivot }, None)?;
    }
    if mirror.y {
        *entity = transform_entity(entity, &Transform::MirrorY { pivot }, None)?;
    }
    Ok(())
}

/// 相対座標のエンティティを挿入位置へ置く (回転 → 平行移動)。
/// 回転規則はシンボルのピン解決と共通 ([`rotate_local`])。
fn place_entity(entity: &mut Entity, rotation: u16, at: Point) {
    let map = |p: Point| {
        let r = rotate_local(p, rotation, false);
        Point::new(at.x + r.x, at.y + r.y)
    };
    match entity {
        Entity::Symbol(s) => {
            s.at = map(s.at);
            s.rotation = (s.rotation + rotation) % 360;
        }
        Entity::Wire(w) => {
            for p in &mut w.points {
                *p = map(*p);
            }
        }
        Entity::Harness(h) => {
            for p in &mut h.points {
                *p = map(*p);
            }
        }
        Entity::Shape(s) => {
            for p in &mut s.points {
                *p = map(*p);
            }
        }
        Entity::Junction(j) => j.at = map(j.at),
        Entity::NetLabel(l) => {
            l.at = map(l.at);
            l.rotation = (l.rotation + rotation) % 360;
        }
        Entity::Text(t) => {
            t.at = map(t.at);
            t.rotation = (t.rotation + rotation) % 360;
        }
        Entity::WireLegend(l) => l.at = map(l.at),
        Entity::Cable(c) => {
            for p in c.points.iter_mut().chain(c.run.iter_mut()) {
                *p = map(*p);
            }
        }
        // 盤レイアウトの要素はマクロ(回路の部分図)には入らない
        Entity::PanelOutline(_)
        | Entity::DinRail(_)
        | Entity::Duct(_)
        | Entity::Footprint(_)
        | Entity::PanelLegend(_)
        | Entity::Nameplate(_)
        | Entity::Dimension(_) => {}
    }
}

/// 挿入する一群のエンティティの名前を、図面と重ならないように付け替える (マクロ挿入・シート複製の共通の規則)。
///
/// - **参照記号** (シンボルとケーブル。盤のフットプリントは回路図の機器を指すので触らない):
///   接頭辞ごとに、プロジェクトの全シートで使用済みの最大番号の次から振り直す
///   (`rename_references`)。嵌合相手 ([`crate::mate::MATES_WITH_ATTR`]) も同じ対応で書き換える
/// - **ワイヤの線番**: 消す (図面ごとに振り直すもの)
/// - **ネットラベル**: 一群の中だけで閉じる名前は、挿入のたびに別の名前にする (`rename_labels`)
///
/// `exclude_sheet`は「一群の複製元」のように、ネット名の比較から外すシート。そのシートの名前は
/// 既存のネットとは見なさないが、新しい名前には使わない。参照記号の使用済み番号には数える。
pub fn rename_inserted(project: &Project, exclude_sheet: Option<SheetId>, entities: &mut [&mut Entity]) {
    rename_references(project, entities);
    rename_labels(project, exclude_sheet, entities);
    for entity in entities.iter_mut() {
        if let Entity::Wire(w) = &mut **entity {
            w.net = None;
            w.net_fixed = false;
            w.number = None;
            w.net_name = None;
        }
    }
}

/// 一群の参照記号のどれかが図面で使われていれば、[`rename_inserted`]と同じ規則で振り直す。
pub(crate) fn rename_if_used(project: &Project, entities: &mut [&mut Entity]) {
    let used: BTreeSet<&str> = used_references(project);
    let collides = entities.iter().filter_map(|e| device_reference(e)).any(|r| used.contains(r.trim()));
    if collides {
        rename_references(project, entities);
    }
}

fn used_references(project: &Project) -> BTreeSet<&str> {
    let entities = project.sheets.iter().flat_map(|s| s.entities.values());
    entities.filter_map(device_reference).map(str::trim).filter(|r| !r.is_empty()).collect()
}

/// 名前を付け替える対象の参照記号 (シンボルとケーブル)。
fn device_reference(entity: &Entity) -> Option<&str> {
    match entity {
        Entity::Symbol(s) => Some(&s.reference),
        Entity::Cable(c) => Some(&c.reference),
        _ => None,
    }
}

/// 参照記号の再採番。
///
/// 接頭辞ごとに、図面で使用済みの最大番号の次から、一群の中の番号の**小さい順**に連番を
/// 割り当てる。対応は元の文字列ごとなので、コイルK1とその接点K1は同じ記号のまま、
/// K1とK01は別の記号になる。ゼロ埋めの桁は保つ (K01 → K05)。番号の無い記号はそのまま。
fn rename_references(project: &Project, entities: &mut [&mut Entity]) {
    let mut used: BTreeMap<String, u32> = BTreeMap::new();
    for entity in project.sheets.iter().flat_map(|s| s.entities.values()) {
        if let Some((prefix, n, _)) = device_reference(entity).and_then(split_reference) {
            let slot = used.entry(prefix).or_insert(0);
            *slot = (*slot).max(n);
        }
    }
    // 接頭辞 → (番号, 元の記号, 桁数)
    let mut wanted: BTreeMap<String, BTreeSet<(u32, String, usize)>> = BTreeMap::new();
    for reference in entities.iter().filter_map(|e| device_reference(e)) {
        if let Some((prefix, n, width)) = split_reference(reference) {
            wanted.entry(prefix).or_default().insert((n, reference.trim().to_string(), width));
        }
    }
    let mut renames: BTreeMap<String, String> = BTreeMap::new();
    for (prefix, numbers) in wanted {
        let mut next = used.get(&prefix).copied().unwrap_or(0);
        for (_, old, width) in numbers {
            next = next.saturating_add(1);
            renames.insert(old, format!("{prefix}{next:0width$}"));
        }
    }
    // 番号の無い参照記号が図面にもあれば、図面にも一群にも無い番号を付けて別の機器にする
    let taken = used_references(project);
    let bare: BTreeSet<String> = entities
        .iter()
        .filter_map(|e| device_reference(e))
        .map(str::trim)
        .filter(|r| split_reference(r).is_none() && taken.contains(r))
        .map(str::to_string)
        .collect();
    for reference in bare {
        let given: BTreeSet<&str> = renames.values().map(String::as_str).collect();
        let next = (2u32..)
            .map(|n| format!("{reference}{n}"))
            .find(|r| !taken.contains(r.as_str()) && !given.contains(r.as_str()))
            .expect("空いた番号");
        renames.insert(reference, next);
    }
    // 相手のコネクタは、参照記号だけでは区別できないと`+MP1-CN1`で書いてある。写しは元の機能と位置を引き継ぐ
    if project.tag_style == crate::device::TagStyle::Plain {
        let named = entities.iter().filter_map(|e| match &**e {
            Entity::Symbol(s) => project.devices.get(&s.device?),
            _ => None,
        });
        let full: Vec<(String, String)> = named
            .filter(|d| d.tag.has_aspects())
            .filter_map(|d| {
                let product = renames.get(&d.tag.product)?.clone();
                Some((d.tag.designation(), crate::device::DeviceTag { product, ..d.tag.clone() }.designation()))
            })
            .collect();
        renames.extend(full);
    }
    let rename = |reference: &mut String| {
        if let Some(new) = renames.get(reference.trim()) {
            reference.clone_from(new);
        }
    };
    for entity in entities.iter_mut() {
        match &mut **entity {
            Entity::Symbol(s) => {
                rename(&mut s.reference);
                if let Some(mate) = s.attrs.get_mut(crate::mate::MATES_WITH_ATTR) {
                    rename(mate);
                }
            }
            Entity::Cable(c) => rename(&mut c.reference),
            _ => {}
        }
    }
}

/// 一群のエンティティが使っているシンボルの定義。ユーザーシンボルの読み込みが1回で済むように、
/// シンボルの種類ごとに1つずつ仮のシートへ集めて [`crate::symbol::sheet_symbol_defs`] で引く。
fn symbol_defs_in_use<'a>(entities: impl Iterator<Item = &'a Entity>) -> Vec<crate::symbol::SymbolDef> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut sheet = Sheet::new("", PaperSize::A4, Orientation::Landscape);
    for entity in entities {
        if let Entity::Symbol(s) = entity {
            if seen.insert(&s.symbol_id) {
                sheet.entities.insert(Uuid::new_v4(), entity.clone());
            }
        }
    }
    crate::symbol::sheet_symbol_defs(&sheet)
}

/// ネットラベル名の付け替え。
///
/// 一群の中に2つ以上あり、図面 (`exclude_sheet`を除く) のラベル名にも線番にも無い名前は
/// 一群の内部の配線とみなし、`名前_番号` (空いている最小の番号) に変える。そのままにすると
/// 2回挿入した回路どうしが同じネットになるため。1つしか無いラベル (外への接続口) と、
/// 図面にすでにある名前 (そのネットへつなぐ) は変えない。
///
/// ネット名の印 (電源・接地の印。[`crate::symbol::SymbolDef::net_name`]) は、ネットリストで
/// ネットラベルと同じ働きをするので、図面の印の名前も一群の中の印の名前も「すでにある名前」に数える。
///
/// ポートのラベル`名前`は「名前.接点」のネットに分かれ、`名前.接点`のラベルはその接点につながる
/// ([`crate::netlist::extract_netlist`])。そこで一群に`名前`のラベルがあれば、`名前.…`のラベルと
/// 合わせて1つの組とみなす。変えるかどうかは組の全体で決め、変えるときは`名前`の部分だけを揃えて変える。
fn rename_labels(project: &Project, exclude_sheet: Option<SheetId>, entities: &mut [&mut Entity]) {
    let defs = {
        let drawing = project.sheets.iter().flat_map(|s| s.entities.values());
        symbol_defs_in_use(drawing.chain(entities.iter().map(|e| &**e)))
    };
    let marks = crate::symbol::DefIndex::new(&defs);
    let mark_name = |entity: &Entity| match entity {
        Entity::Symbol(s) => marks.get(s).and_then(|def| def.net_name().map(str::to_string)),
        _ => None,
    };
    let mut outside: BTreeSet<String> = entities.iter().filter_map(|e| mark_name(e)).collect();
    let mut excluded: BTreeSet<String> = BTreeSet::new();
    for sheet in &project.sheets {
        let names = if Some(sheet.id) == exclude_sheet {
            &mut excluded
        } else {
            &mut outside
        };
        for entity in sheet.entities.values() {
            match entity {
                Entity::NetLabel(l) => {
                    names.insert(l.name.clone());
                }
                Entity::Wire(w) => names.extend(w.net.clone().filter(|n| !n.is_empty())),
                _ => names.extend(mark_name(entity)),
            }
        }
    }
    let labels: BTreeSet<String> = entities
        .iter()
        .filter_map(|e| match &**e {
            Entity::NetLabel(l) if !l.name.trim().is_empty() => Some(l.name.clone()),
            _ => None,
        })
        .collect();
    // 組の名前: 点の前がラベルにあるうちで最も短いもの。無ければそのラベル自身
    let family_of = |name: &str| -> String {
        name.match_indices('.')
            .map(|(dot, _)| &name[..dot])
            .find(|base| labels.contains(*base))
            .unwrap_or(name)
            .to_string()
    };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entity in entities.iter() {
        if let Entity::NetLabel(l) = &**entity {
            if labels.contains(&l.name) {
                *counts.entry(family_of(&l.name)).or_default() += 1;
            }
        }
    }
    // `base`か`base.…`の名前がすでに使われているか
    let used = |names: &BTreeSet<String>, base: &str| {
        names
            .iter()
            .any(|n| n.strip_prefix(base).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')))
    };
    let mut chosen: BTreeSet<String> = BTreeSet::new();
    let mut renames: BTreeMap<&str, String> = BTreeMap::new();
    for (base, count) in &counts {
        if *count < 2 || used(&outside, base) {
            continue;
        }
        let mut n = 1u32;
        let new = loop {
            let candidate = format!("{base}_{n}");
            if ![&outside, &excluded, &labels, &chosen].iter().any(|names| used(names, &candidate)) {
                break candidate;
            }
            n += 1;
        };
        chosen.insert(new.clone());
        renames.insert(base, new);
    }
    for entity in entities.iter_mut() {
        if let Entity::NetLabel(l) = &mut **entity {
            let base = family_of(&l.name);
            if let Some(new) = renames.get(base.as_str()) {
                l.name.replace_range(..base.len(), new);
            }
        }
    }
}

/// 参照記号を接頭辞・番号・番号の桁数へ分ける ("K012" → ("K", 12, 3))。末尾が数字でない、
/// または数字しかない記号はNone。
fn split_reference(reference: &str) -> Option<(String, u32, usize)> {
    let r = reference.trim();
    let split = r
        .char_indices()
        .rev()
        .find(|(_, c)| !c.is_ascii_digit())
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    let (prefix, number) = r.split_at(split);
    if prefix.is_empty() || number.is_empty() {
        return None;
    }
    number.parse::<u32>().ok().map(|n| (prefix.to_string(), n, number.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TextEntity;
    use crate::model::{NetLabel, SymbolInstance, Wire};
    use crate::netlist::pin_positions;
    use crate::verify::{verify_project, Severity};

    fn new_engine() -> (Engine, SheetId) {
        let project = Project::new("test");
        let sheet_id = project.sheets[0].id;
        (Engine::new(project), sheet_id)
    }

    fn add(engine: &mut Engine, sheet_id: SheetId, entity: Entity) -> EntityId {
        let id = entity.id();
        engine
            .execute(Command::AddEntity { sheet_id, entity })
            .expect("エンティティ追加");
        id
    }

    fn symbol(engine: &mut Engine, sheet_id: SheetId, symbol_id: &str, reference: &str, x: f64, y: f64) -> EntityId {
        add(
            engine,
            sheet_id,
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
                attrs: Default::default(),
            }),
        )
    }

    fn wire(engine: &mut Engine, sheet_id: SheetId, pts: &[(f64, f64)], net: Option<&str>) -> EntityId {
        add(
            engine,
            sheet_id,
            Entity::Wire(Wire {
                id: Uuid::new_v4(),
                points: pts.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                color: "red".into(),
                sq: 0.75,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: net.map(|s| s.to_string()),
                dashed: false, weight_mm: None,
                net_fixed: false,
                number: None,
                net_name: None,
            }),
        )
    }

    fn meta(id: &str) -> MacroMeta {
        MacroMeta {
            id: id.into(),
            name: "Test macro".into(),
            name_ja: "テストマクロ".into(),
            ..Default::default()
        }
    }

    /// シンボルの型番・値の欄を書き換える (保存時点の値を作るため)。
    fn set_value(engine: &mut Engine, sheet_id: SheetId, id: EntityId, value: &str) {
        let mut entity = engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .get(&id)
            .unwrap()
            .clone();
        if let Entity::Symbol(s) = &mut entity {
            s.value = value.into();
        }
        engine
            .execute(Command::UpdateEntity { sheet_id, entity })
            .expect("値の更新");
    }

    /// プレースホルダ1件 (keyと対象フィールドの並び)。
    fn placeholder(key: &str, targets: &[(EntityId, &str)]) -> MacroPlaceholder {
        MacroPlaceholder {
            key: key.into(),
            label: key.to_uppercase(),
            label_ja: format!("{key}(日本語)"),
            targets: targets
                .iter()
                .map(|(entity, field)| PlaceholderTarget {
                    entity: *entity,
                    field: (*field).into(),
                })
                .collect(),
        }
    }

    /// 値セット1件 (idとkey→値)。
    fn value_set(id: &str, values: &[(&str, &str)]) -> MacroValueSet {
        MacroValueSet {
            id: id.into(),
            label: id.to_uppercase(),
            label_ja: format!("{id}(日本語)"),
            values: values
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        }
    }

    /// シート上のシンボルを symbol_id → (value, attrs) で拾う (値セットの適用確認用)。
    fn values(engine: &Engine, sheet_id: SheetId) -> BTreeMap<String, (String, BTreeMap<String, String>)> {
        engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => {
                    Some((s.symbol_id.clone(), (s.value.clone(), s.attrs.clone())))
                }
                _ => None,
            })
            .collect()
    }

    fn sheet_ids(engine: &Engine, sheet_id: SheetId) -> Vec<EntityId> {
        engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .keys()
            .copied()
            .collect()
    }

    /// Commandへ読み戻す(保存されたJSONが本当にCommand列であることの確認を兼ねる)。
    fn as_commands(values: &[serde_json::Value]) -> Vec<Command> {
        serde_json::from_value(serde_json::Value::Array(values.to_vec())).expect("Command列")
    }

    /// シート上のシンボルを (参照記号, symbol_id, 位置, 回転) で拾う。
    fn symbols(engine: &Engine, sheet_id: SheetId) -> Vec<(String, String, Point, u16)> {
        let mut out: Vec<(String, String, Point, u16)> = engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some((
                    s.reference.clone(),
                    s.symbol_id.clone(),
                    s.at,
                    s.rotation,
                )),
                _ => None,
            })
            .collect();
        out.sort_by(|a, b| (a.2.x, a.2.y, &a.0).partial_cmp(&(b.2.x, b.2.y, &b.0)).unwrap());
        out
    }

    /// 図面の幾何(全シンボルのピン絶対座標と全ワイヤ頂点)を並べ替え済みで返す。
    fn geometry(engine: &Engine, sheet_id: SheetId) -> Vec<(String, String)> {
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let mut out = Vec::new();
        for e in sheet.entities.values() {
            match e {
                Entity::Symbol(s) => {
                    if let Some(def) = resolve_symbol(&s.symbol_id) {
                        for (pin, p) in pin_positions(s, &def) {
                            out.push((
                                format!("{}:{}", s.symbol_id, pin),
                                format!("{:.3},{:.3}", p.x, p.y),
                            ));
                        }
                    }
                }
                Entity::Wire(w) => {
                    for p in &w.points {
                        out.push(("wire".into(), format!("{:.3},{:.3}", p.x, p.y)));
                    }
                }
                Entity::Junction(j) => {
                    out.push(("junction".into(), format!("{:.3},{:.3}", j.at.x, j.at.y)))
                }
                Entity::NetLabel(l) => out.push((
                    format!("label:{}", l.name),
                    format!("{:.3},{:.3}", l.at.x, l.at.y),
                )),
                _ => {}
            }
        }
        out.sort();
        out
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("madake-macros-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Saving a macro stores every coordinate relative to the base point, which is the pin closest to the bottom-left of the selection.
    /// マクロの保存では全座標が基準点からの相対座標になり、基準点は選択範囲の左下に最も近いピンになる。
    #[test]
    fn saving_a_macro_uses_the_bottom_left_pin_as_the_base_point() {
        let (mut engine, sheet_id) = new_engine();
        let coil = symbol(&mut engine, sheet_id, "relay_coil", "K1", 100.0, 100.0);
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 100.0, 130.0);
        let w = wire(
            &mut engine,
            sheet_id,
            &[(92.5, 130.0), (80.0, 130.0), (80.0, 100.0), (92.5, 100.0)],
            None,
        );

        let m = save_macro(
            engine.project(),
            sheet_id,
            &[coil, lamp, w],
            &meta("bottom_left"),
        )
        .expect("マクロ保存");

        // ランプの左ピン (92.5, 130) が選択範囲の左下角 (80, 130) に最も近い
        assert_eq!(m.base_point, Point::new(92.5, 130.0));

        let cmds = as_commands(&m.commands);
        assert_eq!(cmds.len(), 3);
        let mut placed = Vec::new();
        for cmd in &cmds {
            let Command::AddEntity { sheet_id, entity } = cmd else {
                panic!("マクロはadd_entityのCommand列 {cmd:?}");
            };
            assert!(sheet_id.is_nil(), "シートidはプレースホルダ(nil)");
            match entity {
                Entity::Symbol(s) => placed.push((s.reference.clone(), s.at)),
                Entity::Wire(w) => {
                    assert_eq!(w.points[0], Point::new(0.0, 0.0), "基準点が原点になる");
                }
                _ => {}
            }
        }
        placed.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            placed,
            vec![
                ("K1".to_string(), Point::new(7.5, -30.0)),
                ("L1".to_string(), Point::new(7.5, 0.0)),
            ]
        );
    }

    /// When the selection has no symbol pins at all, the base point falls back to the bottom-left corner of the bounding box.
    /// 選択範囲にシンボルのピンが1つも無いときは、基準点はバウンディングボックスの左下角になる。
    #[test]
    fn the_base_point_falls_back_to_the_bounding_box_corner_without_pins() {
        let (mut engine, sheet_id) = new_engine();
        let w = wire(&mut engine, sheet_id, &[(30.0, 10.0), (30.0, 50.0)], None);
        let t = add(
            &mut engine,
            sheet_id,
            Entity::Text(TextEntity {
                id: Uuid::new_v4(),
                at: Point::new(10.0, 20.0),
                text: "note".into(),
                height: 3.5,
                rotation: 0,
                anchor: crate::model::TextAnchor::Start,
                color: None,
                bold: false,
            leader_to: None,
            spacing: None,
            stretch: None,
            }),
        );

        let m = save_macro(engine.project(), sheet_id, &[w, t], &meta("no_pins")).expect("保存");
        assert_eq!(m.base_point, Point::new(10.0, 50.0));
    }

    /// Wire numbers are dropped when a macro is saved (they are renumbered per drawing), while net labels are kept as part of the circuit.
    /// マクロの保存では線番は捨てられ(図面ごとに振り直すため)、ネットラベルは回路の一部としてそのまま残る。
    #[test]
    fn saving_a_macro_drops_wire_numbers_but_keeps_net_labels() {
        let (mut engine, sheet_id) = new_engine();
        let w = wire(
            &mut engine,
            sheet_id,
            &[(50.0, 50.0), (80.0, 50.0)],
            Some("101"),
        );
        let l = add(
            &mut engine,
            sheet_id,
            Entity::NetLabel(NetLabel {
                id: Uuid::new_v4(),
                at: Point::new(80.0, 50.0),
                name: "24V".into(),
                rotation: 0,
                attrs: Default::default(),
            }),
        );

        let m = save_macro(engine.project(), sheet_id, &[w, l], &meta("no_wire_no")).expect("保存");
        let cmds = as_commands(&m.commands);
        let mut saw_label = false;
        for cmd in &cmds {
            let Command::AddEntity { entity, .. } = cmd else {
                panic!()
            };
            match entity {
                Entity::Wire(w) => assert_eq!(w.net, None, "線番は保存されない"),
                Entity::NetLabel(l) => {
                    saw_label = true;
                    assert_eq!(l.name, "24V", "ネットラベルはそのまま残る");
                }
                _ => {}
            }
        }
        assert!(saw_label);
    }

    /// Saving refuses an empty selection, and an entity id that is not on the sheet is reported instead of silently skipped.
    /// 選択が空のマクロ保存は拒否され、そのシートに無いエンティティidは黙って飛ばさずエラーになる。
    #[test]
    fn saving_a_macro_refuses_an_empty_or_unknown_selection() {
        let (mut engine, sheet_id) = new_engine();
        let err = save_macro(engine.project(), sheet_id, &[], &meta("empty")).expect_err("空選択");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err}");

        let ghost = Uuid::new_v4();
        let err = save_macro(engine.project(), sheet_id, &[ghost], &meta("ghost"))
            .expect_err("知らないid");
        assert!(err.to_string().contains(&ghost.to_string()), "{err}");
        let _ = &mut engine;
    }

    /// A macro saved without an id gets a stable one derived from its name, so the save dialog only has to ask for a name.
    /// idを指定せずに保存したマクロは名前から安定したidが作られる(保存ダイアログは名前だけ聞けばよい)。
    #[test]
    fn a_macro_without_an_id_derives_one_from_its_name() {
        let (mut engine, sheet_id) = new_engine();
        let s = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[s],
            &MacroMeta {
                name: "Motor starter DOL".into(),
                ..Default::default()
            },
        )
        .expect("保存");
        assert_eq!(m.id, "motor_starter_dol");
    }

    /// Macros whose names differ only in Japanese text get different ids and different files, so saving one does not overwrite the other.
    /// 日本語の部分だけが違う名前のマクロは、別のidと別のファイルになる(片方の保存でもう片方が上書きされない)。
    #[test]
    fn macros_with_different_japanese_names_do_not_share_a_file() {
        let (mut engine, sheet_id) = new_engine();
        let s = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let save = |name: &str| {
            save_macro(engine.project(), sheet_id, &[s], &MacroMeta { name: name.into(), ..Default::default() }).expect("保存")
        };
        let motor = save("モータ1");
        let pump = save("ポンプ1");
        assert_eq!(motor.id, "モータ1");
        assert_ne!(motor.id, pump.id);
        let dir = std::env::temp_dir().join(format!("madake-macro-names-{}", Uuid::new_v4().simple()));
        let a = write_macro_to(&dir, &motor).expect("書き出し");
        let b = write_macro_to(&dir, &pump).expect("書き出し");
        assert_ne!(a, b);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Characters that cannot be part of a file name are replaced in the macro's file name, so a name like "A/B: 1" cannot leave the macros folder.
    /// ファイル名に使えない文字はマクロのファイル名で置き換えられる(「A/B: 1」のような名前でもマクロのフォルダの外へ出ない)。
    #[test]
    fn a_macro_file_name_never_leaves_the_folder() {
        let (mut engine, sheet_id) = new_engine();
        let s = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let mut m = save_macro(engine.project(), sheet_id, &[s], &MacroMeta { name: "x".into(), ..Default::default() }).expect("保存");
        m.id = "../A/B: 1".into();
        let dir = std::env::temp_dir().join(format!("madake-macro-safe-{}", Uuid::new_v4().simple()));
        let path = write_macro_to(&dir, &m).expect("書き出し");
        assert_eq!(path.parent(), Some(dir.as_path()));
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("___A_B__1.json"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Inserting a macro puts its base point exactly under the cursor position.
    /// マクロを挿入すると、基準点がちょうど指定した位置(カーソル位置)へ来る。
    #[test]
    fn inserting_a_macro_lands_the_base_point_on_the_cursor() {
        let (mut engine, sheet_id) = new_engine();
        let coil = symbol(&mut engine, sheet_id, "relay_coil", "K1", 100.0, 100.0);
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 100.0, 130.0);
        let m = save_macro(engine.project(), sheet_id, &[coil, lamp], &meta("place")).expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            None,
            target_sheet,
            Point::new(200.0, 200.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");

        let placed = symbols(&target, target_sheet);
        assert_eq!(
            placed,
            vec![
                ("K1".into(), "relay_coil".into(), Point::new(207.5, 170.0), 0),
                ("L1".into(), "lamp".into(), Point::new(207.5, 200.0), 0),
            ]
        );
    }

    /// Inserting a macro rotated turns the whole circuit around the insertion point and turns each symbol with it.
    /// 回転を指定して挿入すると、回路全体が挿入点を中心に回り、各シンボルの向きも一緒に回る。
    #[test]
    fn inserting_a_macro_rotated_turns_the_whole_circuit() {
        let (mut engine, sheet_id) = new_engine();
        let coil = symbol(&mut engine, sheet_id, "relay_coil", "K1", 100.0, 100.0);
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 100.0, 130.0);
        let m = save_macro(engine.project(), sheet_id, &[coil, lamp], &meta("rot")).expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            None,
            target_sheet,
            Point::new(200.0, 200.0),
            90,
            EditOrigin::User,
        )
        .expect("挿入");

        // 相対 (7.5, -30) は時計回り90度で (30, 7.5) になる
        let placed = symbols(&target, target_sheet);
        assert_eq!(
            placed,
            vec![
                ("L1".into(), "lamp".into(), Point::new(200.0, 207.5), 90),
                ("K1".into(), "relay_coil".into(), Point::new(230.0, 207.5), 90),
            ]
        );
    }

    /// Inserting a macro renumbers its reference designators from the highest one already used in the project, keeping the macro's own relations (K1/K2 stay two different relays, and a coil and its contact keep sharing one designator).
    /// マクロの挿入では参照記号が図面で使用済みの最大値の次から振り直され、マクロ内の関係は保たれる(K1/K2は別のリレーのまま、コイルとその接点は同じ記号を共有し続ける)。
    #[test]
    fn inserting_a_macro_renumbers_references_after_the_existing_ones() {
        let (mut engine, sheet_id) = new_engine();
        symbol(&mut engine, sheet_id, "relay_coil", "K4", 50.0, 50.0);
        let k1 = symbol(&mut engine, sheet_id, "relay_coil", "K1", 100.0, 100.0);
        let k1c = symbol(&mut engine, sheet_id, "relay_contact_no", "K1", 100.0, 120.0);
        let k2 = symbol(&mut engine, sheet_id, "relay_coil", "K2", 100.0, 140.0);
        let l1 = symbol(&mut engine, sheet_id, "lamp", "L1", 140.0, 100.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[k1, k1c, k2, l1],
            &meta("renumber"),
        )
        .expect("保存");

        let before = sheet_ids(&engine, sheet_id);
        insert_macro(
            &mut engine,
            &m,
            None,
            None,
            sheet_id,
            Point::new(250.0, 100.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");

        let sheet = engine.project().sheet(sheet_id).unwrap();
        let mut inserted: Vec<(String, String)> = sheet
            .entities
            .iter()
            .filter(|(id, _)| !before.contains(id))
            .filter_map(|(_, e)| match e {
                Entity::Symbol(s) => Some((s.symbol_id.clone(), s.reference.clone())),
                _ => None,
            })
            .collect();
        inserted.sort();
        assert_eq!(
            inserted,
            vec![
                ("lamp".to_string(), "L2".to_string()),
                ("relay_coil".to_string(), "K5".to_string()),
                ("relay_coil".to_string(), "K6".to_string()),
                ("relay_contact_no".to_string(), "K5".to_string()),
            ],
            "K1→K5・K2→K6(既存はK4まで)、K1のコイルと接点は同じK5、L1→L2"
        );
    }

    /// Any wire number left in a hand-written macro file is cleared on insert, so numbering always belongs to the drawing it lands in.
    /// 手書きのマクロファイルに線番が残っていても挿入時に消される(線番は挿入先の図面のものだから)。
    #[test]
    fn wire_numbers_in_a_macro_file_are_cleared_on_insert() {
        let m: Macro = serde_json::from_str(
            r#"{
                "id": "with_wire_no",
                "name": "with wire no",
                "base_point": { "x": 0.0, "y": 0.0 },
                "commands": [
                    {
                        "type": "add_entity",
                        "sheet_id": "00000000-0000-0000-0000-000000000000",
                        "entity": {
                            "kind": "wire",
                            "id": "00000000-0000-0000-0000-000000000001",
                            "points": [ { "x": 0.0, "y": 0.0 }, { "x": 10.0, "y": 0.0 } ],
                            "color": "red", "sq": 0.75, "net": "7"
                        }
                    }
                ]
            }"#,
        )
        .expect("マクロJSON");

        let (mut engine, sheet_id) = new_engine();
        insert_macro(
            &mut engine,
            &m,
            None,
            None,
            sheet_id,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let Entity::Wire(w) = sheet.entities.values().next().unwrap() else {
            panic!("ワイヤ")
        };
        assert_eq!(w.net, None, "線番は挿入時にクリアされる");
        assert_eq!(w.points[0], Point::new(50.0, 50.0));
    }

    /// A macro can be inserted mirrored left-right or up-down, mirroring before rotating, and its parts stay wired.
    /// マクロは左右や上下に反転して挿入でき (回転の前に反転)、部品と配線はつながったままになる。
    #[test]
    fn inserting_a_macro_mirrored_keeps_the_circuit_wired() {
        let (mut source, from) = new_engine();
        let part = symbol(&mut source, from, "resistor", "R1", 100.0, 100.0);
        let line = wire(&mut source, from, &[(107.5, 100.0), (120.0, 100.0), (120.0, 110.0)], None);
        let m = save_macro(source.project(), from, &[part, line], &meta("mirrored")).expect("save");
        let cases = [
            (Mirror::default(), 0),
            (Mirror { x: true, y: false }, 0),
            (Mirror { x: false, y: true }, 0),
            (Mirror { x: true, y: true }, 90),
        ];
        let mut shapes = Vec::new();
        for (mirror, rotation) in cases {
            let (mut engine, to) = new_engine();
            insert_macro_mirrored(&mut engine, &m, None, None, to, Point::new(200.0, 100.0), rotation, mirror, EditOrigin::User)
                .expect("insert");
            let sheet = &engine.project().sheets[0];
            let points = sheet
                .entities
                .values()
                .find_map(|e| match e {
                    Entity::Wire(w) => Some(w.points.clone()),
                    _ => None,
                })
                .expect("wire");
            let nets = crate::netlist::extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet));
            let part = sheet
                .entities
                .values()
                .find_map(|e| match e {
                    Entity::Symbol(s) => Some(s.clone()),
                    _ => None,
                })
                .expect("part");
            let pin = crate::netlist::transform_local(Point::new(7.5, 0.0), &part);
            assert!(points[0].distance_to(&pin) < 1e-9, "{mirror:?}: {points:?} {pin:?}");
            assert!(!nets.is_empty());
            shapes.push((points[2].x - points[0].x, points[2].y - points[0].y));
        }
        assert_eq!(shapes, vec![(12.5, 10.0), (-12.5, 10.0), (12.5, -10.0), (10.0, -12.5)]);
    }

    /// A macro can hold alternative variants: the default commands are variant "A" and any other key picks its own circuit.
    /// マクロは代替バリアントを持てる。既定のcommandsがバリアント「A」で、他のキーを指定するとそのバリアントの回路が入る。
    #[test]
    fn a_variant_can_be_chosen_when_inserting() {
        let m: Macro = serde_json::from_str(
            r#"{
                "id": "variants",
                "name": "variants",
                "name_ja": "バリアント",
                "base_point": { "x": 0.0, "y": 0.0 },
                "commands": [
                    { "type": "add_entity", "sheet_id": "00000000-0000-0000-0000-000000000000",
                      "entity": { "kind": "symbol", "id": "00000000-0000-0000-0000-000000000001",
                                  "symbol_id": "lamp", "at": { "x": 0.0, "y": 0.0 }, "reference": "L1" } }
                ],
                "variants": [
                    { "key": "B", "name": "Motor", "name_ja": "モータ",
                      "commands": [
                        { "type": "add_entity", "sheet_id": "00000000-0000-0000-0000-000000000000",
                          "entity": { "kind": "symbol", "id": "00000000-0000-0000-0000-000000000002",
                                      "symbol_id": "motor", "at": { "x": 0.0, "y": 0.0 }, "reference": "M1" } }
                      ] }
                ]
            }"#,
        )
        .expect("マクロJSON");
        assert_eq!(m.variant_keys(), vec!["A".to_string(), "B".to_string()]);

        for (key, expected) in [
            (None, "lamp"),
            (Some("A"), "lamp"),
            (Some("B"), "motor"),
        ] {
            let (mut engine, sheet_id) = new_engine();
            insert_macro(
                &mut engine,
                &m,
                key,
                None,
                sheet_id,
                Point::new(100.0, 100.0),
                0,
                EditOrigin::User,
            )
            .expect("挿入");
            assert_eq!(symbols(&engine, sheet_id)[0].1, expected, "variant={key:?}");
        }
    }

    /// An unknown variant key is refused with an error naming the key, and the drawing is left untouched.
    /// 知らないバリアントキーはキーを添えたエラーで拒否され、図面は変わらない。
    #[test]
    fn an_unknown_variant_key_is_refused() {
        let (mut engine, sheet_id) = new_engine();
        let s = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let m = save_macro(engine.project(), sheet_id, &[s], &meta("v")).expect("保存");
        let depth = engine.undo_depth();

        let err = insert_macro(
            &mut engine,
            &m,
            Some("Z"),
            None,
            sheet_id,
            Point::new(100.0, 100.0),
            0,
            EditOrigin::User,
        )
        .expect_err("知らないバリアント");
        assert!(err.to_string().contains('Z'), "{err}");
        assert_eq!(engine.project().sheet(sheet_id).unwrap().entities.len(), 1);
        assert_eq!(engine.undo_depth(), depth, "履歴も積まれない");
    }

    /// Inserting a macro is one edit: a single undo takes the whole circuit back out, and a single redo brings it back.
    /// マクロの挿入は1回の編集なので、undo一発で回路全体が消え、redo一発で戻ってくる。
    #[test]
    fn inserting_a_macro_is_undone_in_one_step() {
        let (mut engine, sheet_id) = new_engine();
        crate::templates::apply(&mut engine, "motor_starter", sheet_id, EditOrigin::User)
            .expect("テンプレート");
        let ids = sheet_ids(&engine, sheet_id);
        let m = save_macro(engine.project(), sheet_id, &ids, &meta("motor")).expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            None,
            target_sheet,
            Point::new(100.0, 100.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");
        let placed = target.project().sheet(target_sheet).unwrap().entities.len();
        assert_eq!(placed, ids.len(), "選択した全エンティティが入る");
        assert_eq!(target.undo_depth(), 1, "履歴は1件");

        target.undo().expect("undo").expect("戻せる");
        assert!(target
            .project()
            .sheet(target_sheet)
            .unwrap()
            .entities
            .is_empty());
        target.redo().expect("redo").expect("やり直せる");
        assert_eq!(
            target.project().sheet(target_sheet).unwrap().entities.len(),
            placed
        );
    }

    /// Saving a circuit as a macro and inserting it back at its base point reproduces the drawing exactly: same pins, wires, junctions and labels at the same coordinates.
    /// 回路をマクロとして保存し基準点の位置へ挿入し直すと、図面がそのまま再現される(ピン・配線・接続点・ラベルが同じ座標に来る)。
    #[test]
    fn a_saved_macro_reproduces_the_drawing_when_inserted_back() {
        let (mut engine, sheet_id) = new_engine();
        crate::templates::apply(&mut engine, "motor_starter", sheet_id, EditOrigin::User)
            .expect("テンプレート");
        let ids = sheet_ids(&engine, sheet_id);
        let m = save_macro(engine.project(), sheet_id, &ids, &meta("roundtrip")).expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            None,
            target_sheet,
            m.base_point,
            0,
            EditOrigin::User,
        )
        .expect("挿入");

        assert_eq!(
            geometry(&target, target_sheet),
            geometry(&engine, sheet_id),
            "往復しても図面は幾何学的に等価"
        );
        let nets = crate::netlist::extract_netlist(
            target.project().sheet(target_sheet).unwrap(),
            &crate::symbol::sheet_symbol_defs(target.project().sheet(target_sheet).unwrap()),
        );
        let original = crate::netlist::extract_netlist(
            engine.project().sheet(sheet_id).unwrap(),
            &crate::symbol::sheet_symbol_defs(engine.project().sheet(sheet_id).unwrap()),
        );
        assert_eq!(nets.len(), original.len(), "ネットの数も同じ");
    }

    /// A motor circuit saved as a macro can be inserted twice into another sheet: the two copies never share a reference designator and the drawing still passes verification with no errors or ERC warnings.
    /// モータ回路のマクロは別シートへ2回挿入でき、2つのコピーが参照記号を取り合うことはなく、図面は検証でエラー0・ERC警告0のまま通る。
    #[test]
    fn a_macro_inserted_twice_keeps_references_unique_and_passes_verification() {
        let (mut engine, sheet_id) = new_engine();
        crate::templates::apply(&mut engine, "motor_starter", sheet_id, EditOrigin::User)
            .expect("テンプレート");
        let ids = sheet_ids(&engine, sheet_id);
        let m = save_macro(engine.project(), sheet_id, &ids, &meta("motor")).expect("保存");

        engine
            .execute(Command::AddSheet {
                id: None,
                // A0: 2つ分のマクロを並べても用紙の外に出ない広さ (このテストの主題は参照記号の
                // 重複回避であって用紙の収まりではない)
                name: "Sheet2".into(),
                size: PaperSize::A0,
                orientation: Orientation::Landscape,
                kind: crate::model::SheetKind::Schematic,
            })
            .unwrap();
        let second = engine.project().sheets[1].id;

        let refs = |engine: &Engine, sheet: SheetId| -> BTreeSet<String> {
            engine
                .project()
                .sheet(sheet)
                .unwrap()
                .entities
                .values()
                .filter_map(|e| match e {
                    Entity::Symbol(s) if !s.reference.is_empty() => Some(s.reference.clone()),
                    _ => None,
                })
                .collect()
        };
        let sheet1_refs = refs(&engine, sheet_id);

        insert_macro(
            &mut engine,
            &m,
            None,
            None,
            second,
            Point::new(300.0, 300.0),
            0,
            EditOrigin::User,
        )
        .expect("1回目");
        let first_copy = refs(&engine, second);
        insert_macro(
            &mut engine,
            &m,
            None,
            None,
            second,
            Point::new(300.0, 500.0),
            0,
            EditOrigin::User,
        )
        .expect("2回目");
        let second_copy: BTreeSet<String> = refs(&engine, second)
            .difference(&first_copy)
            .cloned()
            .collect();

        assert!(!first_copy.is_empty() && !second_copy.is_empty());
        assert!(
            first_copy.is_disjoint(&second_copy),
            "2つのコピーで参照記号が重複しない {first_copy:?} / {second_copy:?}"
        );
        assert!(
            sheet1_refs.is_disjoint(&first_copy) && sheet1_refs.is_disjoint(&second_copy),
            "元の回路の参照記号とも重複しない"
        );

        let diags = verify_project(engine.project());
        let bad: Vec<&str> = diags
            .iter()
            .filter(|d| d.severity != Severity::Info)
            .map(|d| d.message.as_str())
            .collect();
        assert!(bad.is_empty(), "エラー・警告が残っている {bad:?}");
    }

    /// Macros are written to and listed from the user's macros folder, and a file that is not a valid macro is reported with its path and reason while the others stay usable.
    /// マクロはユーザーのマクロフォルダへ書き出され、そこから一覧される。マクロとして読めないファイルはパスと理由を添えて報告され、他のマクロはそのまま使える。
    #[test]
    fn macros_round_trip_through_the_user_folder_and_broken_files_are_reported() {
        let dir = temp_dir("list");
        let (mut engine, sheet_id) = new_engine();
        let s = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let m = save_macro(engine.project(), sheet_id, &[s], &meta("my_lamp")).expect("保存");
        let path = write_macro_to(&dir, &m).expect("書き出し");
        assert!(path.exists(), "{}", path.display());

        std::fs::write(dir.join("broken.json"), "{ this is not json").unwrap();
        std::fs::write(
            dir.join("unknown-command.json"),
            r#"{ "id": "x", "name": "x", "commands": [ { "type": "fly_away" } ] }"#,
        )
        .unwrap();

        let list = list_from(Some(&dir));
        assert_eq!(list.macros.len(), 1, "読めたマクロは残る");
        assert_eq!(list.macros[0].id, "my_lamp");
        assert_eq!(list.macros[0].name_ja, "テストマクロ");
        assert_eq!(list.macros[0].base_point, m.base_point);
        assert_eq!(
            list.user_dir.as_deref(),
            Some(dir.display().to_string().as_str()),
            "UIが案内できるよう置き場も返す"
        );
        assert_eq!(list.issues.len(), 2, "壊れた2ファイルを報告する");
        let paths: Vec<&str> = list.issues.iter().map(|i| i.path.as_str()).collect();
        assert!(paths.iter().any(|p| p.ends_with("broken.json")), "{paths:?}");
        assert!(
            paths.iter().any(|p| p.ends_with("unknown-command.json")),
            "{paths:?}"
        );
        assert!(list.issues.iter().all(|i| !i.message.is_empty()));

        // 読み戻したマクロもそのまま挿入できる
        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &list.macros[0],
            None,
            None,
            target_sheet,
            Point::new(10.0, 10.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");
        assert_eq!(symbols(&target, target_sheet).len(), 1);

        std::fs::remove_dir_all(&dir).ok();
    }

    // ------------------------------------------------------------------
    // プレースホルダと値セット (M4仕様 §2)
    // ------------------------------------------------------------------

    /// A macro file written before value sets existed still loads and inserts: it simply has no placeholders and no value sets.
    /// 値セットが無かった頃のマクロファイルもそのまま読めて挿入できる(プレースホルダも値セットも無いマクロとして扱われる)。
    #[test]
    fn a_macro_file_without_placeholders_still_loads_and_inserts() {
        let m: Macro = serde_json::from_str(
            r#"{
                "id": "old_format",
                "name": "old format",
                "base_point": { "x": 0.0, "y": 0.0 },
                "commands": [
                    { "type": "add_entity", "sheet_id": "00000000-0000-0000-0000-000000000000",
                      "entity": { "kind": "symbol", "id": "00000000-0000-0000-0000-000000000001",
                                  "symbol_id": "lamp", "at": { "x": 0.0, "y": 0.0 }, "reference": "L1" } }
                ]
            }"#,
        )
        .expect("旧形式のマクロJSON");
        assert!(m.placeholders.is_empty(), "プレースホルダは無い");
        assert!(m.value_sets.is_empty(), "値セットも無い");

        let (mut engine, sheet_id) = new_engine();
        insert_macro(
            &mut engine,
            &m,
            None,
            None,
            sheet_id,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");
        assert_eq!(symbols(&engine, sheet_id).len(), 1);
    }

    /// Choosing a value set on insert writes its values into the value field of the symbols the placeholder points at.
    /// 挿入時に値セットを選ぶと、プレースホルダが指すシンボルの型番・値の欄へその値が書き込まれる。
    #[test]
    fn a_chosen_value_set_fills_in_the_value_field_of_its_targets() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("motor_rating", &[(motor, "value")])],
                value_sets: vec![
                    value_set("0.75kw", &[("motor_rating", "0.75kW")]),
                    value_set("1.5kw", &[("motor_rating", "1.5kW")]),
                ],
                ..meta("motor_rated")
            },
        )
        .expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            Some("1.5kw"),
            target_sheet,
            Point::new(200.0, 200.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");

        assert_eq!(values(&target, target_sheet)["motor"].0, "1.5kW");
    }

    /// A placeholder can point at a named attribute (attrs.<name>) instead of the value field, so ratings and part numbers land in their own slots.
    /// プレースホルダは型番欄の代わりに属性 (attrs.<名前>) も指せるので、定格や部品番号をそれぞれの欄へ入れられる。
    #[test]
    fn a_placeholder_can_write_into_a_named_attribute() {
        let (mut engine, sheet_id) = new_engine();
        let breaker = symbol(&mut engine, sheet_id, "breaker_3p", "CB1", 100.0, 100.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[breaker],
            &MacroMeta {
                placeholders: vec![placeholder("trip", &[(breaker, "attrs.rating")])],
                value_sets: vec![value_set("1.5kw", &[("trip", "2.5-4A")])],
                ..meta("breaker_rated")
            },
        )
        .expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            Some("1.5kw"),
            target_sheet,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");

        let (value, attrs) = values(&target, target_sheet)["breaker_3p"].clone();
        assert_eq!(attrs.get("rating").map(String::as_str), Some("2.5-4A"));
        assert_eq!(value, "", "型番欄は触らない");
    }

    /// One value of a value set reaches every target of its placeholder at once, across several symbols and fields, and a value set can carry several keys.
    /// 値セットの1つの値はプレースホルダの全対象へ一度に届き(複数のシンボル・複数の欄)、値セットは複数のキーを持てる。
    #[test]
    fn one_value_set_updates_every_target_of_every_key_at_once() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let breaker = symbol(&mut engine, sheet_id, "breaker_3p", "CB1", 100.0, 140.0);
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 140.0, 100.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[motor, breaker, lamp],
            &MacroMeta {
                placeholders: vec![
                    placeholder(
                        "rating",
                        &[
                            (motor, "value"),
                            (breaker, "attrs.rating"),
                            (lamp, "attrs.rating"),
                        ],
                    ),
                    placeholder("wire_sq", &[(motor, "attrs.wire_sq")]),
                ],
                value_sets: vec![value_set(
                    "1.5kw",
                    &[("rating", "1.5kW"), ("wire_sq", "0.75sq")],
                )],
                ..meta("motor_full")
            },
        )
        .expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            Some("1.5kw"),
            target_sheet,
            Point::new(60.0, 60.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");

        let placed = values(&target, target_sheet);
        assert_eq!(placed["motor"].0, "1.5kW");
        assert_eq!(placed["motor"].1["wire_sq"], "0.75sq");
        assert_eq!(placed["breaker_3p"].1["rating"], "1.5kW");
        assert_eq!(placed["lamp"].1["rating"], "1.5kW");
    }

    /// Inserting without choosing a value set leaves every field exactly as it was saved.
    /// 値セットを選ばずに挿入すると、各欄は保存したときのままになる。
    #[test]
    fn inserting_without_a_value_set_keeps_the_saved_values() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        set_value(&mut engine, sheet_id, motor, "0.4kW");
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("motor_rating", &[(motor, "value")])],
                value_sets: vec![value_set("1.5kw", &[("motor_rating", "1.5kW")])],
                ..meta("motor_default")
            },
        )
        .expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            None,
            target_sheet,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");

        assert_eq!(values(&target, target_sheet)["motor"].0, "0.4kW");
    }

    /// An unknown value set id is refused with the id in the message, and nothing is placed.
    /// 知らない値セットidはidを添えたエラーで拒否され、図面には何も置かれない。
    #[test]
    fn an_unknown_value_set_id_is_refused_and_places_nothing() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("motor_rating", &[(motor, "value")])],
                value_sets: vec![value_set("1.5kw", &[("motor_rating", "1.5kW")])],
                ..meta("motor_unknown_set")
            },
        )
        .expect("保存");

        let (mut target, target_sheet) = new_engine();
        let err = insert_macro(
            &mut target,
            &m,
            None,
            Some("2.2kw"),
            target_sheet,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect_err("知らない値セット");
        assert!(err.to_string().contains("2.2kw"), "{err}");
        assert!(target
            .project()
            .sheet(target_sheet)
            .unwrap()
            .entities
            .is_empty());
        assert_eq!(target.undo_depth(), 0, "履歴も積まれない");
    }

    /// A value set that points at an entity the macro does not contain is refused, and none of its other values are applied either (no half-filled circuit).
    /// マクロに無いエンティティを指す値セットは拒否され、他の値も一切適用されない(中途半端に埋まった回路は作らない)。
    #[test]
    fn a_target_that_is_not_in_the_macro_is_refused_without_applying_anything() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let ghost = Uuid::new_v4();
        let mut m = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("motor_rating", &[(motor, "value")])],
                value_sets: vec![value_set("1.5kw", &[("motor_rating", "1.5kW")])],
                ..meta("motor_ghost")
            },
        )
        .expect("保存");
        // 手で書き足された(あるいは編集で消えた)対象を模す
        m.placeholders
            .push(placeholder("gone", &[(ghost, "value")]));
        m.value_sets[0]
            .values
            .insert("gone".into(), "x".into());

        let (mut target, target_sheet) = new_engine();
        let err = insert_macro(
            &mut target,
            &m,
            None,
            Some("1.5kw"),
            target_sheet,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect_err("知らない対象");
        assert!(err.to_string().contains(&ghost.to_string()), "{err}");
        assert!(
            target
                .project()
                .sheet(target_sheet)
                .unwrap()
                .entities
                .is_empty(),
            "1つ目のkeyだけ適用された回路は残さない"
        );
    }

    /// A value set naming a placeholder key the macro does not declare is refused with the key in the message.
    /// マクロが宣言していないキーを持つ値セットは、そのキーを添えたエラーで拒否される。
    #[test]
    fn a_value_set_key_without_a_placeholder_is_refused() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("motor_rating", &[(motor, "value")])],
                value_sets: vec![value_set("1.5kw", &[("motor_rating", "1.5kW")])],
                ..meta("motor_bad_key")
            },
        )
        .expect("保存");
        let mut broken = m.clone();
        broken.value_sets[0]
            .values
            .insert("no_such_key".into(), "x".into());

        let (mut target, target_sheet) = new_engine();
        let err = insert_macro(
            &mut target,
            &broken,
            None,
            Some("1.5kw"),
            target_sheet,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect_err("知らないキー");
        assert!(err.to_string().contains("no_such_key"), "{err}");
    }

    /// Saving refuses a placeholder that points outside the selection or writes into a field that does not exist, so a macro can never be saved with a target it cannot reach.
    /// 選択範囲の外を指すプレースホルダや、存在しない欄へ書こうとするプレースホルダは保存時に拒否される(届かない対象を持つマクロは作れない)。
    #[test]
    fn saving_refuses_a_placeholder_target_outside_the_selection_or_an_unknown_field() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let outside = symbol(&mut engine, sheet_id, "lamp", "L1", 200.0, 100.0);

        let err = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("rating", &[(outside, "value")])],
                ..meta("outside")
            },
        )
        .expect_err("選択範囲の外");
        assert!(err.to_string().contains(&outside.to_string()), "{err}");

        let err = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("rating", &[(motor, "colour")])],
                ..meta("bad_field")
            },
        )
        .expect_err("知らない欄");
        assert!(err.to_string().contains("colour"), "{err}");

        let err = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![
                    placeholder("rating", &[(motor, "value")]),
                    placeholder("rating", &[(motor, "attrs.x")]),
                ],
                ..meta("dup_key")
            },
        )
        .expect_err("キーの重複");
        assert!(err.to_string().contains("rating"), "{err}");
    }

    /// Inserting with a value set is still one edit: a single undo takes the whole circuit, values and all, back out.
    /// 値セットを選んで挿入しても編集は1回のままなので、undo一発で値ごと回路全体が戻る。
    #[test]
    fn inserting_with_a_value_set_is_still_undone_in_one_step() {
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let breaker = symbol(&mut engine, sheet_id, "breaker_3p", "CB1", 100.0, 140.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[motor, breaker],
            &MacroMeta {
                placeholders: vec![placeholder(
                    "rating",
                    &[(motor, "value"), (breaker, "attrs.rating")],
                )],
                value_sets: vec![value_set("1.5kw", &[("rating", "1.5kW")])],
                ..meta("motor_undo")
            },
        )
        .expect("保存");

        let (mut target, target_sheet) = new_engine();
        insert_macro(
            &mut target,
            &m,
            None,
            Some("1.5kw"),
            target_sheet,
            Point::new(50.0, 50.0),
            0,
            EditOrigin::User,
        )
        .expect("挿入");
        assert_eq!(target.undo_depth(), 1, "履歴は1件");

        target.undo().expect("undo").expect("戻せる");
        assert!(target
            .project()
            .sheet(target_sheet)
            .unwrap()
            .entities
            .is_empty());
        target.redo().expect("redo").expect("やり直せる");
        assert_eq!(values(&target, target_sheet)["motor"].0, "1.5kW");
    }

    /// Placeholders and value sets survive the round trip through the macros folder, so a macro saved with them can be inserted later with any of its value sets.
    /// プレースホルダと値セットはマクロフォルダへの往復でも残るので、保存したマクロは後からどの値セットでも挿入できる。
    #[test]
    fn placeholders_and_value_sets_round_trip_through_the_user_folder() {
        let dir = temp_dir("valuesets");
        let (mut engine, sheet_id) = new_engine();
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 100.0, 100.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[motor],
            &MacroMeta {
                placeholders: vec![placeholder("motor_rating", &[(motor, "value")])],
                value_sets: vec![
                    value_set("0.75kw", &[("motor_rating", "0.75kW")]),
                    value_set("1.5kw", &[("motor_rating", "1.5kW")]),
                ],
                ..meta("motor_roundtrip")
            },
        )
        .expect("保存");
        write_macro_to(&dir, &m).expect("書き出し");

        let list = list_from(Some(&dir));
        let loaded = &list.macros[0];
        assert_eq!(loaded.placeholders.len(), 1);
        assert_eq!(loaded.placeholders[0].key, "motor_rating");
        assert_eq!(loaded.placeholders[0].label_ja, "motor_rating(日本語)");
        assert_eq!(
            loaded.value_set_ids(),
            vec!["0.75kw".to_string(), "1.5kw".to_string()],
            "値セットは並び順のまま(挿入UIのドロップダウン)"
        );

        for (id, expected) in [("0.75kw", "0.75kW"), ("1.5kw", "1.5kW")] {
            let (mut target, target_sheet) = new_engine();
            insert_macro(
                &mut target,
                loaded,
                None,
                Some(id),
                target_sheet,
                Point::new(50.0, 50.0),
                0,
                EditOrigin::User,
            )
            .expect("挿入");
            assert_eq!(values(&target, target_sheet)["motor"].0, expected);
        }

        std::fs::remove_dir_all(&dir).ok();
    }

    /// Inserting into a sheet that is not in the project is refused, and an unknown macro id is refused by name.
    /// プロジェクトに無いシートへの挿入は拒否され、知らないマクロidは名前を添えて拒否される。
    #[test]
    fn inserting_into_an_unknown_sheet_or_by_an_unknown_id_is_refused() {
        let (mut engine, sheet_id) = new_engine();
        let s = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let m = save_macro(engine.project(), sheet_id, &[s], &meta("x")).expect("保存");

        let err = insert_macro(
            &mut engine,
            &m,
            None,
            None,
            Uuid::new_v4(),
            Point::new(0.0, 0.0),
            0,
            EditOrigin::User,
        )
        .expect_err("知らないシート");
        assert!(matches!(err, CoreError::SheetNotFound(_)), "{err}");

        let err = apply(
            &mut engine,
            "no_such_macro",
            None,
            None,
            sheet_id,
            Point::new(0.0, 0.0),
            0,
            EditOrigin::User,
        )
        .expect_err("知らないid");
        assert!(err.to_string().contains("no_such_macro"), "{err}");
    }

    /// 挿入したバリアントのシンボルの symbol_id 一覧 (並び順は symbols() と同じ)。
    fn inserted_symbol_ids(m: &Macro, key: Option<&str>, value_set: Option<&str>) -> Vec<String> {
        let (mut target, target_sheet) = new_engine();
        insert_macro(&mut target, m, key, value_set, target_sheet, Point::new(100.0, 100.0), 0, EditOrigin::User)
            .expect("挿入");
        symbols(&target, target_sheet).into_iter().map(|s| s.1).collect()
    }

    /// Saving a selection under an existing macro with a new variant key adds that variant and keeps the default and the other variants as they were.
    /// 既存のマクロへ新しいバリアントキーで保存すると、そのバリアントが足され、既定と他のバリアントはそのまま残る。
    #[test]
    fn saving_with_a_new_variant_key_adds_a_variant_to_the_existing_macro() {
        let (mut engine, sheet_id) = new_engine();
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 150.0, 50.0);
        let m = save_macro(engine.project(), sheet_id, &[lamp], &meta("v")).expect("A");
        let m = save_macro_into(Some(&m), engine.project(), sheet_id, &[motor], &MacroMeta { variant: Some("b".into()), ..meta("v") })
            .expect("B");
        assert_eq!(m.variant_keys(), ["A", "B"]);
        assert_eq!(m.name, "Test macro", "名前・分類は既存マクロのまま");
        assert_eq!(inserted_symbol_ids(&m, None, None), ["lamp"]);
        assert_eq!(inserted_symbol_ids(&m, Some("B"), None), ["motor"]);
    }

    /// Saving under a variant key that is already registered replaces only that variant; key A replaces the default circuit.
    /// 登録済みのバリアントキーで保存すると、そのバリアントだけが置き換わる。キーAは既定の回路を置き換える。
    #[test]
    fn saving_over_a_registered_variant_replaces_only_that_variant() {
        let (mut engine, sheet_id) = new_engine();
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 150.0, 50.0);
        let fuse = symbol(&mut engine, sheet_id, "fuse", "F1", 250.0, 50.0);
        let m = save_macro(engine.project(), sheet_id, &[lamp], &meta("v")).expect("A");
        let m = add_macro_variant(&m, engine.project(), sheet_id, &[motor], "B").expect("B");
        let m = add_macro_variant(&m, engine.project(), sheet_id, &[fuse], "B").expect("B上書き");
        assert_eq!(m.variant_keys(), ["A", "B"], "Bは1つのまま");
        assert_eq!(inserted_symbol_ids(&m, Some("B"), None), ["fuse"]);
        assert_eq!(inserted_symbol_ids(&m, None, None), ["lamp"], "Aは変わらない");
        let m = add_macro_variant(&m, engine.project(), sheet_id, &[motor], "A").expect("A上書き");
        assert_eq!(inserted_symbol_ids(&m, None, None), ["motor"]);
        assert_eq!(inserted_symbol_ids(&m, Some("B"), None), ["fuse"], "Bは変わらない");
    }

    /// A variant key must be a single letter from A to Z; an empty key, two letters or a digit is refused.
    /// バリアントキーはAからZの1文字でなければならず、空・2文字・数字は拒否される。
    #[test]
    fn a_variant_key_must_be_one_letter() {
        let (mut engine, sheet_id) = new_engine();
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let m = save_macro(engine.project(), sheet_id, &[lamp], &meta("v")).expect("A");
        for bad in ["", "AB", "1", "あ"] {
            assert!(add_macro_variant(&m, engine.project(), sheet_id, &[lamp], bad).is_err(), "{bad:?}");
        }
    }

    /// A placeholder follows a new variant to the symbol with the same designator, so inserting that variant with a value set fills it in too.
    /// プレースホルダは新しいバリアントでも参照記号が同じシンボルへ結び付くので、そのバリアントを値セット付きで挿入しても値が入る。
    #[test]
    fn placeholders_follow_a_new_variant_by_designator() {
        let (mut engine, sheet_id) = new_engine();
        let small = symbol(&mut engine, sheet_id, "motor", "M1", 50.0, 50.0);
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 150.0, 50.0);
        let m = save_macro(
            engine.project(),
            sheet_id,
            &[small],
            &MacroMeta {
                placeholders: vec![placeholder("rating", &[(small, "value")])],
                value_sets: vec![value_set("1.5kw", &[("rating", "1.5kW")])],
                ..meta("v")
            },
        )
        .expect("A");
        // 同じ参照記号のモータは2台置けないので、Aのモータを消してからBのモータを置く
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![small] }).expect("削除");
        let big = symbol(&mut engine, sheet_id, "motor", "M1", 250.0, 50.0);
        let m = add_macro_variant(&m, engine.project(), sheet_id, &[lamp, big], "B").expect("B");
        assert_eq!(m.placeholders[0].targets.len(), 2, "Aの行き先+BのM1");
        let (mut target, target_sheet) = new_engine();
        insert_macro(&mut target, &m, Some("B"), Some("1.5kw"), target_sheet, Point::new(100.0, 100.0), 0, EditOrigin::User)
            .expect("Bを値セット付きで挿入");
        assert_eq!(values(&target, target_sheet)["motor"].0, "1.5kW");
        // Aも従来どおり
        let (mut a, a_sheet) = new_engine();
        insert_macro(&mut a, &m, None, Some("1.5kw"), a_sheet, Point::new(100.0, 100.0), 0, EditOrigin::User).expect("A");
        assert_eq!(values(&a, a_sheet)["motor"].0, "1.5kW");
    }

    /// Without a variant key, or when no existing macro is given, saving makes a new macro exactly as before.
    /// バリアントキーが無いとき、または既存マクロが無いときは、従来どおり新しいマクロとして保存される。
    #[test]
    fn saving_without_a_variant_or_existing_macro_makes_a_new_macro() {
        let (mut engine, sheet_id) = new_engine();
        let lamp = symbol(&mut engine, sheet_id, "lamp", "L1", 50.0, 50.0);
        let motor = symbol(&mut engine, sheet_id, "motor", "M1", 150.0, 50.0);
        let old = save_macro(engine.project(), sheet_id, &[lamp], &meta("v")).expect("A");
        let fresh = save_macro_into(Some(&old), engine.project(), sheet_id, &[motor], &meta("v")).expect("新規");
        assert_eq!(fresh.variant_keys(), ["A"]);
        assert_eq!(inserted_symbol_ids(&fresh, None, None), ["motor"]);
        let fresh = save_macro_into(None, engine.project(), sheet_id, &[motor], &MacroMeta { variant: Some("C".into()), ..meta("w") })
            .expect("既存なし");
        assert_eq!(fresh.variant_keys(), ["A"]);
    }

    /// A harness copied with the cable selected before its wires and part is saved with the cable last, pastes in one edit, and the pasted cable's cores point at the pasted wires and part.
    /// ケーブルを配線や部品より先に選んで写したハーネスは、ケーブルを最後にして保存され、1回の編集で貼り付けられ、貼ったケーブルの芯は貼った配線と部品を指す。
    #[test]
    fn a_cable_selected_first_pastes_after_its_wires() {
        let lte = crate::cable::test_support::lte_sheet();
        let (mut engine, sheet_id) = crate::cable::test_support::engine_with(lte.sheet);
        let mut ids = vec![lte.cable];
        ids.extend(lte.wires.iter().copied());
        ids.push(lte.usb);
        let m = save_macro(engine.project(), sheet_id, &ids, &meta("harness")).expect("保存");
        let last: Command = serde_json::from_value(m.commands.last().unwrap().clone()).unwrap();
        assert!(matches!(last, Command::AddEntity { entity: Entity::Cable(_), .. }), "ケーブルは最後");
        let before = engine.project().sheet(sheet_id).unwrap().entities.len();
        insert_macro(&mut engine, &m, None, None, sheet_id, Point::new(100.0, 200.0), 0, EditOrigin::User)
            .expect("貼り付け");
        let sheet = engine.project().sheet(sheet_id).unwrap();
        assert_eq!(sheet.entities.len(), before + 6);
        let pasted = sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Cable(c) if c.id != lte.cable => Some(c),
                _ => None,
            })
            .expect("貼ったケーブル");
        let refs = Entity::Cable(pasted.clone()).refs();
        assert_eq!(refs.len(), 8);
        for r in refs {
            assert!(sheet.entities.contains_key(&r) && !ids.contains(&r), "貼った相手を指す: {r}");
        }
    }

    // ------------------------------------------------------------------
    // 挿入時の名前の付け替え (参照記号・ケーブル・ネットラベル)
    // ------------------------------------------------------------------

    fn label(engine: &mut Engine, sheet_id: SheetId, name: &str, x: f64, y: f64) -> EntityId {
        add(
            engine,
            sheet_id,
            Entity::NetLabel(NetLabel {
                id: Uuid::new_v4(),
                at: Point::new(x, y),
                name: name.into(),
                rotation: 0,
                attrs: Default::default(),
            }),
        )
    }

    fn cable(engine: &mut Engine, sheet_id: SheetId, reference: &str) -> EntityId {
        add(
            engine,
            sheet_id,
            Entity::Cable(crate::model::Cable {
                id: Uuid::new_v4(),
                reference: reference.into(),
                part_no: String::new(),
                core_count: 2,
                sq: 0.0,
                points: vec![Point::new(30.0, 30.0), Point::new(40.0, 40.0)],
                cores: Vec::new(),
                shield: None,
                length_m: None,
                run: Vec::new(),
                device: None,
            }),
        )
    }

    /// シート全体をマクロにする。
    fn whole_sheet_macro(engine: &Engine, sheet_id: SheetId) -> Macro {
        save_macro(engine.project(), sheet_id, &sheet_ids(engine, sheet_id), &meta("rename")).expect("保存")
    }

    fn insert_at(engine: &mut Engine, m: &Macro, sheet_id: SheetId, x: f64) {
        insert_macro(engine, m, None, None, sheet_id, Point::new(x, 100.0), 0, EditOrigin::User).expect("挿入");
    }

    /// シート上のシンボルとケーブルの参照記号を並べ替えて返す (重複も残す)。
    fn tags(engine: &Engine, sheet_id: SheetId) -> Vec<String> {
        let mut out: Vec<String> = engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some(s.reference.clone()),
                Entity::Cable(c) => Some(c.reference.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out
    }

    fn label_names(engine: &Engine, sheet_id: SheetId) -> Vec<String> {
        let mut out: Vec<String> = engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::NetLabel(l) => Some(l.name.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out
    }

    /// Tags with leading zeros such as K01 are renumbered too and keep their zero padding, so inserting a macro twice never repeats a tag.
    /// K01のような先頭がゼロの参照記号もゼロ埋めを保って振り直されるので、マクロを2回挿入しても同じ記号は重なりません。
    #[test]
    fn zero_padded_tags_are_renumbered_with_their_padding() {
        let (mut source, s) = new_engine();
        symbol(&mut source, s, "relay_coil", "K01", 50.0, 50.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        insert_at(&mut engine, &m, sheet, 100.0);
        insert_at(&mut engine, &m, sheet, 200.0);
        assert_eq!(tags(&engine, sheet), ["K01", "K02"]);
    }

    /// When the next number needs more digits than the padding, the tag simply grows (K009 becomes K010).
    /// 次の番号がゼロ埋めの桁より大きくなるときは、桁がそのまま増えます(K009の次はK010)。
    #[test]
    fn a_padded_tag_grows_past_its_padding() {
        let (mut engine, sheet) = new_engine();
        symbol(&mut engine, sheet, "relay_coil", "K009", 50.0, 50.0);
        let m = whole_sheet_macro(&engine, sheet);
        insert_at(&mut engine, &m, sheet, 200.0);
        assert_eq!(tags(&engine, sheet), ["K009", "K010"]);
    }

    /// K1 and K01 written in one macro are two different devices and get two different new tags.
    /// 1つのマクロにあるK1とK01は別の機器として扱い、それぞれ別の新しい記号になります。
    #[test]
    fn tags_that_differ_only_in_padding_stay_two_devices() {
        let (mut source, s) = new_engine();
        symbol(&mut source, s, "relay_coil", "K1", 50.0, 50.0);
        symbol(&mut source, s, "relay_coil", "K01", 80.0, 50.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        symbol(&mut engine, sheet, "relay_coil", "K4", 250.0, 50.0);
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(tags(&engine, sheet), ["K05", "K4", "K6"]);
    }

    /// A coil and its contact that share one zero-padded tag still share the new tag after insertion.
    /// ゼロ埋めの記号を共有するコイルと接点は、挿入した後も同じ新しい記号を共有します。
    #[test]
    fn a_coil_and_contact_keep_sharing_a_padded_tag() {
        let (mut source, s) = new_engine();
        symbol(&mut source, s, "relay_coil", "K01", 50.0, 50.0);
        symbol(&mut source, s, "relay_contact_no", "K01", 80.0, 50.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        symbol(&mut engine, sheet, "relay_coil", "K3", 250.0, 50.0);
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(tags(&engine, sheet), ["K04", "K04", "K3"]);
    }

    /// Cable tags are renumbered on insert, so inserting a macro twice does not create two cables with the same tag.
    /// ケーブルの参照記号も挿入時に振り直されるので、マクロを2回挿入しても同じ記号のケーブルはできません。
    #[test]
    fn cable_tags_are_renumbered_on_insert() {
        let (mut source, s) = new_engine();
        cable(&mut source, s, "W1");
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        insert_at(&mut engine, &m, sheet, 100.0);
        insert_at(&mut engine, &m, sheet, 200.0);
        assert_eq!(tags(&engine, sheet), ["W1", "W2"]);
    }

    /// A cable already in the drawing raises the starting number of the inserted cable.
    /// 図面にすでにあるケーブルの番号の次から、挿入するケーブルの番号が始まります。
    #[test]
    fn an_existing_cable_raises_the_starting_number() {
        let (mut source, s) = new_engine();
        cable(&mut source, s, "W1");
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        cable(&mut engine, sheet, "W7");
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(tags(&engine, sheet), ["W7", "W8"]);
    }

    /// A connector that names its mating connector (mates_with) still points at its partner after both are renumbered.
    /// 嵌合相手(mates_with)を指定したコネクタは、両方の記号が振り直された後も同じ相手を指します。
    #[test]
    fn a_mating_connector_reference_follows_the_new_tags() {
        let (mut source, s) = new_engine();
        for (reference, mate, x) in [("J1", "J2", 50.0), ("J2", "J1", 80.0)] {
            let mut attrs = BTreeMap::new();
            attrs.insert(crate::mate::MATES_WITH_ATTR.to_string(), mate.to_string());
            add(
                &mut source,
                s,
                Entity::Symbol(SymbolInstance {
                    device: None,
                    function: None,
                    id: Uuid::new_v4(),
                    symbol_id: "connector_2p".into(),
                    at: Point::new(x, 50.0),
                    rotation: 0,
                    mirror: false,
                    reference: reference.into(),
                    value: String::new(),
                    attrs,
                }),
            );
        }
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        symbol(&mut engine, sheet, "connector_2p", "J5", 250.0, 50.0);
        insert_at(&mut engine, &m, sheet, 100.0);
        let mut pairs: Vec<(String, String)> = engine
            .project()
            .sheet(sheet)
            .unwrap()
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => s
                    .attrs
                    .get(crate::mate::MATES_WITH_ATTR)
                    .map(|m| (s.reference.clone(), m.clone())),
                _ => None,
            })
            .collect();
        pairs.sort();
        assert_eq!(pairs, [("J6".into(), "J7".into()), ("J7".into(), "J6".into())]);
    }

    /// Net labels used only inside a macro get their own name per copy, so two inserted copies are never wired together, while each copy stays connected inside.
    /// マクロの中だけで使うネットラベルはコピーごとに別の名前になるので、2回挿入した回路どうしはつながらず、各コピーの中の接続は保たれます。
    #[test]
    fn internal_labels_get_a_different_name_in_each_copy() {
        let (mut source, s) = new_engine();
        wire(&mut source, s, &[(50.0, 50.0), (60.0, 50.0)], None);
        wire(&mut source, s, &[(50.0, 70.0), (60.0, 70.0)], None);
        label(&mut source, s, "X", 60.0, 50.0);
        label(&mut source, s, "X", 60.0, 70.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        insert_at(&mut engine, &m, sheet, 100.0);
        insert_at(&mut engine, &m, sheet, 200.0);
        assert_eq!(label_names(&engine, sheet), ["X_1", "X_1", "X_2", "X_2"]);
        let target = engine.project().sheet(sheet).unwrap();
        let nets = crate::netlist::extract_netlist(target, &crate::symbol::sheet_symbol_defs(target));
        let mut names: Vec<String> = nets.iter().map(|n| n.name.clone()).collect();
        names.sort();
        assert_eq!(names, ["X_1", "X_2"]);
    }

    /// A label whose name already names a net in the drawing keeps that name and joins it.
    /// 図面にすでにある名前のネットラベルは、名前を変えずにそのネットへつながります。
    #[test]
    fn a_label_that_exists_in_the_drawing_keeps_its_name() {
        let (mut source, s) = new_engine();
        label(&mut source, s, "P24", 60.0, 50.0);
        label(&mut source, s, "P24", 60.0, 70.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        label(&mut engine, sheet, "P24", 250.0, 50.0);
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(label_names(&engine, sheet), ["P24", "P24", "P24"]);
    }

    /// A wire number in the drawing also counts as an existing net name, so a label with that name keeps it.
    /// 図面の線番も既存のネット名として扱うので、同じ名前のネットラベルは名前を変えません。
    #[test]
    fn a_label_matching_a_wire_number_keeps_its_name() {
        let (mut source, s) = new_engine();
        label(&mut source, s, "101", 60.0, 50.0);
        label(&mut source, s, "101", 60.0, 70.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        wire(&mut engine, sheet, &[(250.0, 50.0), (260.0, 50.0)], Some("101"));
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(label_names(&engine, sheet), ["101", "101"]);
    }

    /// 名前`value`の電源の印を置く。
    fn power_rail(engine: &mut Engine, sheet_id: SheetId, value: &str, x: f64, y: f64) {
        let id = symbol(engine, sheet_id, "power_rail", "", x, y);
        set_value(engine, sheet_id, id, value);
    }

    /// A power mark in the drawing also counts as an existing net name, so inserted labels with that name keep it and join the power net.
    /// 図面の電源の印も既存のネット名として扱うので、同じ名前のネットラベルは名前を変えずにその電源へつながります。
    #[test]
    fn a_label_matching_a_power_mark_in_the_drawing_keeps_its_name() {
        let (mut source, s) = new_engine();
        label(&mut source, s, "P24", 60.0, 50.0);
        label(&mut source, s, "P24", 60.0, 70.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        power_rail(&mut engine, sheet, "P24", 250.0, 50.0);
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(label_names(&engine, sheet), ["P24", "P24"]);
    }

    /// When the macro itself holds a power mark, its labels with the same name are not renamed, so they stay on that power net.
    /// マクロの中に電源の印があれば、同じ名前のネットラベルは名前を変えず、その電源につながったままになります。
    #[test]
    fn a_label_matching_a_power_mark_in_the_macro_keeps_its_name() {
        let (mut source, s) = new_engine();
        power_rail(&mut source, s, "P24", 60.0, 30.0);
        label(&mut source, s, "P24", 60.0, 50.0);
        label(&mut source, s, "P24", 60.0, 70.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(label_names(&engine, sheet), ["P24", "P24"]);
    }

    /// When the drawing already has the port name or one of its contact names, the inserted port label and contact labels all keep their names and join it.
    /// 図面にポートの名前か、その接点の名前がすでにあれば、挿入したポートのラベルと接点のラベルはどれも名前を変えずにつながります。
    #[test]
    fn port_and_contact_labels_keep_their_names_when_the_drawing_has_one_of_them() {
        let (mut source, s) = new_engine();
        label(&mut source, s, "BUS", 60.0, 50.0);
        label(&mut source, s, "BUS", 60.0, 70.0);
        label(&mut source, s, "BUS.VBUS", 60.0, 90.0);
        let m = whole_sheet_macro(&source, s);
        for existing in ["BUS", "BUS.VBUS"] {
            let (mut engine, sheet) = new_engine();
            let other = label(&mut engine, sheet, existing, 250.0, 50.0);
            insert_at(&mut engine, &m, sheet, 100.0);
            engine.execute(Command::DeleteEntities { sheet_id: sheet, ids: vec![other] }).unwrap();
            assert_eq!(label_names(&engine, sheet), ["BUS", "BUS", "BUS.VBUS"], "{existing}");
        }
    }

    /// A new port name skips numbers whose contact names are already in the drawing.
    /// ポートの新しい名前は、図面がその接点の名前に使っている番号を飛ばして決まります。
    #[test]
    fn a_new_port_name_skips_numbers_used_by_contact_labels() {
        let (mut source, s) = new_engine();
        label(&mut source, s, "BUS", 60.0, 50.0);
        label(&mut source, s, "BUS.VBUS", 60.0, 70.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        label(&mut engine, sheet, "BUS_1.GND", 250.0, 50.0);
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(label_names(&engine, sheet), ["BUS_1.GND", "BUS_2", "BUS_2.VBUS"]);
    }

    /// A label used only once in the macro is a connection to the outside, so its name is kept.
    /// マクロの中に1つしかないネットラベルは外への接続口なので、名前はそのままです。
    #[test]
    fn a_label_used_once_keeps_its_name() {
        let (mut source, s) = new_engine();
        label(&mut source, s, "OUT", 60.0, 50.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        insert_at(&mut engine, &m, sheet, 100.0);
        insert_at(&mut engine, &m, sheet, 200.0);
        assert_eq!(label_names(&engine, sheet), ["OUT", "OUT"]);
    }

    /// A new internal label name skips numbers already taken by the drawing or by another label of the macro.
    /// ネットラベルの新しい名前は、図面やマクロ内の別のラベルが使っている番号を飛ばして決まります。
    #[test]
    fn a_new_label_name_skips_names_already_taken() {
        let (mut source, s) = new_engine();
        label(&mut source, s, "X", 60.0, 50.0);
        label(&mut source, s, "X", 60.0, 70.0);
        label(&mut source, s, "X_2", 60.0, 90.0);
        let m = whole_sheet_macro(&source, s);
        let (mut engine, sheet) = new_engine();
        label(&mut engine, sheet, "X_1", 250.0, 50.0);
        insert_at(&mut engine, &m, sheet, 100.0);
        assert_eq!(label_names(&engine, sheet), ["X_1", "X_2", "X_3", "X_3"]);
    }

    /// When a sheet is left out of the comparison, its label names do not count as existing nets (they are still avoided as new names), while its tags still count as used.
    /// 比較から外すシートがあるとき、そのシートのラベル名は既存のネットと見なさず(新しい名前には使いません)、参照記号は使用済みとして数えます。
    #[test]
    fn renaming_can_leave_one_sheet_out_of_the_label_comparison() {
        let (mut engine, sheet) = new_engine();
        symbol(&mut engine, sheet, "relay_coil", "K3", 30.0, 30.0);
        label(&mut engine, sheet, "X", 60.0, 50.0);
        label(&mut engine, sheet, "X", 60.0, 70.0);
        label(&mut engine, sheet, "X_1", 60.0, 90.0);
        let mut group: Vec<Entity> = engine.project().sheet(sheet).unwrap().entities.values().cloned().collect();
        group.retain(|e| !matches!(e, Entity::NetLabel(l) if l.name != "X"));
        let mut refs: Vec<&mut Entity> = group.iter_mut().collect();
        rename_inserted(engine.project(), Some(sheet), &mut refs);
        let mut names: Vec<String> = group
            .iter()
            .map(|e| match e {
                Entity::Symbol(s) => s.reference.clone(),
                Entity::NetLabel(l) => l.name.clone(),
                _ => String::new(),
            })
            .collect();
        names.sort();
        assert_eq!(names, ["K4", "X_2", "X_2"]);
    }
}
