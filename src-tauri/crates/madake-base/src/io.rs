use std::collections::BTreeMap;
use std::path::Path;

use crate::conversion::{Note, NoteKind};

use crate::model::Project;
use crate::Result;

/// 他形式への書き出し結果の内訳 (DXF・KiCad共通)。
///
/// 「何を何件出して、何を出さなかったか」を呼び出し元 (CLI・MCP・UIのコマンドログ) へ
/// 返すための報告。**対応の無い種別を黙って落とさない**ための仕組みで、
/// [`crate::dxf::sheet_to_dxf`] と [`crate::kicad::export_kicad_sch`] が同じ型で返す。
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
pub struct ExportReport {
    /// 書き出した種別 ([`crate::model::Entity`]のJSON種別タグ) → 件数。0件の種別は入らない。
    pub counts: BTreeMap<String, usize>,
    /// 出さなかった種別と理由 (例 `"shape x3: KiCadの回路図に対応する図形が無い"`)。
    pub skipped: Vec<String>,
}

impl ExportReport {
    /// 書き出した1件を数える。
    pub fn count(&mut self, kind: &str) {
        *self.counts.entry(kind.to_string()).or_default() += 1;
    }

    /// ある種別を出さなかったことを件数と理由付きで記録する (0件なら何も記録しない)。
    pub fn skip(&mut self, kind: &str, count: usize, reason: &str) {
        if count > 0 {
            self.skipped.push(format!("{kind} x{count}: {reason}"));
        }
    }
}

/// プロジェクトを整形JSONで保存する(git差分が読める形式)。接点かコネクタのあるブロックは種類`port_block`で書く
/// ([`crate::model::FileWriteGuard`])。
///
/// 書きかけで止まっても元のファイルを壊さない: 同じフォルダの一時ファイルへ全部書いてディスクへ
/// 流してから、名前の付け替えで置き換える。置き換える前のファイルは隣に`<ファイル名>.bak`として
/// 1世代だけ残す ([`backup_path`])。
pub fn save_project(path: &Path, project: &Project) -> Result<()> {
    save_project_text(path, &project_text(project)?)
}

/// 保存するファイルの文字列を作る ([`save_project`]の前半)。ディスクには触れない。
///
/// 図面を他の処理と共有しているとき (エンジンのロックの中) は、ここまでをロックの中で済ませ、
/// 書き込み ([`save_project_text`]) はロックを放してから行う。ディスクへ流す間や
/// バックアップを写す間、編集や画面の読み取りを待たせないため。
pub fn project_text(project: &Project) -> Result<String> {
    let _file = crate::model::FileWriteGuard::new();
    Ok(serde_json::to_string_pretty(&*crate::strip::for_file(project))?)
}

/// 保存される内容のハッシュ。[`project_text`]の文字列の[`text_hash`]と同じ値で、文字列は作らない。
/// 開いている図面が保存した内容と同じかを比べるのに使う (このプロセスの中だけで比べる)。
pub fn content_hash(project: &Project) -> Result<u64> {
    let _file = crate::model::FileWriteGuard::new();
    let mut hasher = std::io::BufWriter::new(Fnv(FNV_OFFSET));
    serde_json::to_writer_pretty(&mut hasher, &*crate::strip::for_file(project))?;
    Ok(hasher.into_inner().map_err(std::io::IntoInnerError::into_error)?.0)
}

/// 保存する文字列のハッシュ ([`content_hash`])。
pub fn text_hash(text: &str) -> u64 {
    let mut hasher = Fnv(FNV_OFFSET);
    hasher.update(text.as_bytes());
    hasher.0
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a。分けて書いても同じ値になる。
struct Fnv(u64);

impl Fnv {
    fn update(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

impl std::io::Write for Fnv {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// [`project_text`]で作った文字列を保存する ([`save_project`]の後半)。書き込み方は[`save_project`]と
/// 同じで、一時ファイルからの入れ替えと`.bak`を残す動きも変わらない。
pub fn save_project_text(path: &Path, text: &str) -> Result<()> {
    save_text_with(path, text, MIGRATION_STEPS)
}

fn save_text_with(path: &Path, text: &str, steps: &[MigrationStep]) -> Result<()> {
    keep_old_version(path, steps)?;
    write_replacing(path, text.as_bytes())
}

/// 版番号付きで残すファイル。
struct VersionCopy {
    /// 置き換える相手の実体。
    target: std::path::PathBuf,
    backup: std::path::PathBuf,
    /// 同じ内容の写しが既にある。
    kept: bool,
}

/// `path`を次に保存するときに残す写し。残さないときはNone。
fn version_copy(path: &Path, steps: &[MigrationStep]) -> Result<Option<VersionCopy>> {
    if !steps.iter().any(|s| s.changes_meaning) {
        return Ok(None);
    }
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let Some(old) = file_version_on_disk(&target)? else { return Ok(None) };
    if !steps.iter().any(|s| s.to > old && s.changes_meaning) {
        return Ok(None);
    }
    // 読み取り専用のファイルへの保存は書き込み側が断るので、写しも作らない
    if std::fs::metadata(&target)?.permissions().readonly() {
        return Ok(None);
    }
    let contents = std::fs::read(&target)?;
    let mut copy = 1;
    loop {
        let backup = versioned_backup_path(&target, old, copy);
        let kept = backup.is_file();
        if !kept || std::fs::read(&backup)? == contents {
            return Ok(Some(VersionCopy { target, backup, kept }));
        }
        copy += 1;
    }
}

/// 開いた直後の画面に出す、古いファイルを残す場所。最初の保存 ([`save_project`]) と同じ名前になる。
pub fn planned_version_copy(path: &Path) -> Result<Option<std::path::PathBuf>> {
    planned_version_copy_with(path, MIGRATION_STEPS)
}

fn planned_version_copy_with(path: &Path, steps: &[MigrationStep]) -> Result<Option<std::path::PathBuf>> {
    Ok(version_copy(path, steps)?.map(|c| c.backup))
}

/// 意味の変わる変換 ([`MigrationStep::changes_meaning`]) より前の版のファイルを置き換える前に、
/// `<名前>.v<版>.mdkproj.bak`として残す。`.bak`は次の保存で上書きされるが、この写しは残り続ける。
///
/// 版は置き換える相手のファイルから読むので、復元した図面や別名で上書きする保存でも残る。
/// 同じ内容の写しが既にあれば何もしない。同じ名前で内容の違う写し (前に同じ名前だった別の図面) が
/// あれば触らずに、番号を足した名前 (`a.v32-2.mdkproj.bak`) で残す。写せなければ保存をやめる。
fn keep_old_version(path: &Path, steps: &[MigrationStep]) -> Result<()> {
    let Some(VersionCopy { target, backup, kept }) = version_copy(path, steps)? else { return Ok(()) };
    if kept {
        return Ok(());
    }
    let mut temp = backup.clone().into_os_string();
    temp.push(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let copied = std::fs::copy(&target, &temp).and_then(|_| std::fs::rename(&temp, &backup));
    copied.map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        std::io::Error::new(
            e.kind(),
            format!(
                "バックアップ {} を作れないため保存をやめました ({e})。別の名前で保存してください",
                backup.display()
            ),
        )
        .into()
    })
}

/// 置き換える相手のファイルの版。ファイルが無いか、プロジェクトとして読めない内容ならNone。
/// ファイルがあるのに読めないときはエラー (古い内容を残せるか分からないまま置き換えない)。
///
/// 保存のたびに呼ぶので、このアプリの書いたファイルなら先頭だけを読む ([`leading_version`])。
fn file_version_on_disk(path: &Path) -> Result<Option<u32>> {
    use std::io::Read;
    let mut file = match std::fs::File::open(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let mut head = Vec::new();
    (&mut file).take(256).read_to_end(&mut head)?;
    if let Some(version) = leading_version(&head) {
        return Ok(Some(version));
    }
    file.read_to_end(&mut head)?;
    Ok(std::str::from_utf8(&head).ok().and_then(|json| file_version(json).ok()))
}

/// 先頭の項目が`format_version`のときの、その値 (このアプリはいつも先頭に書く)。ほかの形ならNone。
fn leading_version(head: &[u8]) -> Option<u32> {
    let rest = head.trim_ascii_start().strip_prefix(b"{")?;
    let rest = rest.trim_ascii_start().strip_prefix(b"\"format_version\"")?;
    let rest = rest.trim_ascii_start().strip_prefix(b":")?.trim_ascii_start();
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    // 数字の直後に区切りがあるときだけ (`3.5`や、読んだ範囲で切れた数を版と読まない)
    if !matches!(rest[digits..].trim_ascii_start().first(), Some(b',' | b'}')) {
        return None;
    }
    std::str::from_utf8(&rest[..digits]).ok()?.parse().ok()
}

/// [`keep_old_version`]の写しの場所 (`a.mdkproj` → `a.v32.mdkproj.bak`、2つ目からは`a.v32-2.mdkproj.bak`)。
fn versioned_backup_path(path: &Path, version: u32, copy: u32) -> std::path::PathBuf {
    let mut name = path.file_stem().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(format!(".v{version}"));
    if copy > 1 {
        name.push(format!("-{copy}"));
    }
    if let Some(ext) = path.extension() {
        name.push(".");
        name.push(ext);
    }
    name.push(".bak");
    path.with_file_name(name)
}

/// 名前の付け替えを、停電などでも残るようにフォルダごとディスクへ流す (Unixのみ)。流せない保存先でも
/// ファイルは書けているので、失敗は無視する。
pub(crate) fn sync_parent(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        if let Ok(dir) = std::fs::File::open(dir) {
            let _ = dir.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// 保存のたびに1つ前の内容を残すファイルの場所 (`a.mdkproj` → `a.mdkproj.bak`)。
pub fn backup_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".bak");
    path.with_file_name(name)
}

/// `path`を`contents`で置き換える。途中で失敗したら`path`は元のまま残り、一時ファイルは消す。
///
/// - 一時ファイルは保存先と同じフォルダに置く (名前の付け替えを同じファイルシステムの中で済ませるため)。
/// - 保存先がシンボリックリンクなら、リンクの先のファイルを置き換える (リンクは残す)。
/// - 読み取り専用のファイルは置き換えずに断る (名前の付け替えはファイルの属性を見ないため、ここで調べる)。
/// - 既にファイルがあれば、置き換える前に`.bak`へ写す。写しも一時ファイル経由なので、写しに失敗しても
///   前の`.bak`は残る。写せなければ保存そのものをやめる (1つ前の内容を残せないまま上書きしない)。
/// - 置き換えたあとのファイルは、元のファイルの権限を引き継ぐ。
fn write_replacing(path: &Path, contents: &[u8]) -> Result<()> {
    use std::io::Write;
    // 既にあるファイルは実体の場所へ直す (リンクをたどる)。無ければ渡された場所のまま
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let existing = std::fs::metadata(&target).ok().filter(|m| m.is_file());
    if existing.as_ref().is_some_and(|m| m.permissions().readonly()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("{} は読み取り専用です。別の名前で保存してください", target.display()),
        )
        .into());
    }
    let dir = target
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // 残ってしまったときにどの図面のものか分かる名前にする
    let unique = uuid::Uuid::new_v4();
    let temp = dir.join(format!(".{name}.{unique}.tmp"));
    let backup_temp = dir.join(format!(".{name}.{unique}.bak.tmp"));
    let backup = backup_path(&target);

    let written = (|| -> std::io::Result<()> {
        {
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(contents)?;
            sync_to_disk(&file)?;
        }
        if let Some(meta) = &existing {
            std::fs::set_permissions(&temp, meta.permissions())?;
            std::fs::copy(&target, &backup_temp)
                .and_then(|_| std::fs::rename(&backup_temp, &backup))
                .map_err(|e| {
                    std::io::Error::new(
                        e.kind(),
                        format!(
                            "バックアップ {} を作れないため保存をやめました ({e})。別の名前で保存してください",
                            backup.display()
                        ),
                    )
                })?;
        }
        std::fs::rename(&temp, &target)?;
        sync_parent(&target);
        Ok(())
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&temp);
        let _ = std::fs::remove_file(&backup_temp);
        return Err(e.into());
    }
    Ok(())
}

/// 書いた内容をディスクへ流す。流す操作そのものに対応していない保存先 (一部のネットワークドライブ)
/// では流さずに続ける。空き容量の不足や読み書きの失敗はそのままエラーにする。
fn sync_to_disk(file: &std::fs::File) -> std::io::Result<()> {
    match file.sync_all() {
        Err(e) if sync_is_unsupported(&e) => Ok(()),
        other => other,
    }
}

/// ディスクへ流す操作に保存先が対応していないことを表すエラーか (ENOTTY=25, EINVAL=22, ENOTSUP=45/95)。
fn sync_is_unsupported(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::Unsupported || matches!(e.raw_os_error(), Some(22 | 25 | 45 | 95))
}

/// ファイル形式の版を1つ上げる変換。表 ([`MIGRATION_STEPS`]) に版の順で1つずつ載せる
/// (書き方は`docs/internal/architecture.md`)。
#[derive(Clone, Copy)]
pub struct MigrationStep {
    /// 変換後の版。
    pub to: u32,
    /// 何が変わったか (1行)。
    pub about: &'static str,
    /// 既にある内容の意味か置き場が変わるか。変わるなら、変換した図面の最初の保存で古いファイルを
    /// 版番号付きの名前でも残す。
    pub changes_meaning: bool,
    /// 読み込んだJSONの形を直す部分 (項目の名前・場所・型の変更)。
    pub raw: Option<RawPart>,
    /// 型へ読んだあとの図面を直す部分 (ネットやシンボルの種類など、導き出す情報が要る変更)。
    /// 図面と同梱のシンボルライブラリだけを使う (利用者のフォルダ・部品DB・ネットワークは使わない。
    /// どの端末でも同じ結果になるように)。
    pub typed: Option<TypedPart>,
}

/// [`MigrationStep::raw`]の型。置き場の無い値は消さずに2番目の引数へ書き出す。
pub type RawPart = fn(&mut serde_json::Value, &mut Vec<Note>) -> Result<()>;
/// [`MigrationStep::typed`]の型。
pub type TypedPart = fn(&mut Project, &mut Vec<Note>) -> Result<()>;

/// 項目を足しただけの版 (足りない項目は読み込みの既定値で埋まる)。
const fn added(to: u32, about: &'static str) -> MigrationStep {
    MigrationStep { to, about, changes_meaning: false, raw: None, typed: None }
}

/// 形式2から[`crate::model::FORMAT_VERSION`]までの変換の表。詳しい互換性の説明は
/// [`crate::model::FORMAT_VERSION`]の説明にある。
pub const MIGRATION_STEPS: &[MigrationStep] = &[
    added(2, "PLC I/O assignment table"),
    added(3, "frame templates"),
    added(4, "sheet kinds and panel layout entities"),
    added(5, "note anchor, colour and bold"),
    added(6, "panel item numbers and legend"),
    added(7, "annotation text height per sheet"),
    added(8, "shape entity"),
    added(9, "note leader lines"),
    added(10, "project number"),
    added(11, "wire part legend block"),
    added(12, "FreeCAD links, placements and wire length source"),
    added(13, "mark on tidy variant sheets"),
    added(14, "saved PLC drawing options"),
    added(15, "multi-core cables"),
    added(16, "nameplates and dimensions"),
    added(17, "cable run sections and core ends"),
    added(18, "pin port contacts"),
    added(19, "block pin connectors"),
    added(20, "revision and title block fields"),
    added(21, "project text font"),
    added(22, "block pin pitch and number position"),
    added(23, "through pins on blocks"),
    added(24, "wire line weight, hidden wire notes, block caption position"),
    added(25, "line weights, vivid colours, dashed wires and arrows"),
    added(26, "hidden wire numbers per sheet"),
    added(27, "simulation study cases"),
    added(28, "tag destination style"),
    added(29, "block pin table rows and pin text height"),
    added(30, "sheets without cross references"),
    added(31, "frame template per sheet"),
    added(32, "operated devices in study cases"),
    added(33, "fixed wire number mark"),
    added(34, "panel sheet scale"),
    MigrationStep {
        to: 35,
        about: "wire number table",
        changes_meaning: true,
        raw: None,
        typed: Some(wire_number_table),
    },
    MigrationStep {
        to: crate::device::DEVICE_TABLE_FORMAT,
        about: "device table built from reference designators",
        changes_meaning: false,
        raw: None,
        typed: Some(crate::device_table::migrate),
    },
    MigrationStep {
        to: crate::device::DEVICE_FUNCTION_FORMAT,
        about: "terminal numbers of relay contacts",
        // 帳票と書き出しに印字する番号が変わる
        changes_meaning: true,
        raw: None,
        typed: Some(crate::device_table::migrate_functions),
    },
    MigrationStep {
        to: crate::electrical::ELECTRICAL_DATA_FORMAT,
        about: "typed electrical data of devices",
        // 属性が機器の電気特性へ移る
        changes_meaning: true,
        raw: None,
        typed: Some(crate::electrical::migrate),
    },
    added(crate::numbering_rule::NUMBERING_RULE_FORMAT, "wire numbering format"),
    MigrationStep {
        to: crate::strip::STRIP_FORMAT,
        about: "terminal strip content on the strip device",
        // 端子番号・ジャンパ・付属品の置き場が機器へ移り、内外の向きが固定になる
        changes_meaning: true,
        raw: None,
        typed: Some(crate::strip::migrate),
    },
    added(crate::connection_data::CONNECTION_DATA_FORMAT, "lengths and end treatments per connection, termination rules"),
    added(crate::connection_content::NET_SEQUENCE_FORMAT, "connection order of nets"),
    MigrationStep {
        to: crate::cable_content::CABLE_DEVICE_FORMAT,
        about: "cables as devices with their cores",
        // 同じ参照記号の図をまとめると、ケーブル一覧と部品表の行が変わる
        changes_meaning: true,
        raw: None,
        typed: Some(crate::cable_device::migrate),
    },
    MigrationStep {
        to: crate::device::DEVICE_ASPECTS_FORMAT,
        about: "FreeCAD links of parts keyed by device, part letter setting",
        // 部品の対応付けの鍵が変わり、同じ部品の2つ目からは外れる
        changes_meaning: true,
        raw: None,
        typed: Some(crate::mech::migrate),
    },
    added(crate::numbering_rule::NUMBER_POTENTIAL_FORMAT, "numbering per connection and potential name in wire numbers"),
    // 内容は変えないが、前の版のビルドで開けるファイルを残す
    MigrationStep {
        to: crate::timer::TIMER_DELAY_FORMAT,
        about: "delay of a device function (timer contacts)",
        changes_meaning: true,
        raw: None,
        typed: None,
    },
];

/// v35: 配線に書いた線番を線番の表へ移す (文字は変えない)。線番の無い配線に、ラベルでつながるほかのシートの
/// 線番を印字するようになったシートは知らせる。
fn wire_number_table(project: &mut Project, notes: &mut Vec<Note>) -> Result<()> {
    crate::number_table::adopt(project, true);
    notes.extend(crate::number_table::borrowing_note(project).map(Note::changed));
    Ok(())
}

/// 変換で置き場の無かった内容の知らせ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationNote {
    /// 知らせを出した変換の版 ([`MigrationStep::to`])。
    pub step: u32,
    pub kind: NoteKind,
    pub message: crate::lang::Text,
}

/// [`load_project_with_notes`]の結果。
#[derive(Debug, Clone)]
pub struct Loaded {
    /// 現行の形式へ移行した図面。
    pub project: Project,
    /// ファイルに書かれていた版。
    pub opened_version: u32,
    /// 変換で置き場の無かった内容。図面には保存しない。
    pub migration_notes: Vec<MigrationNote>,
}

/// プロジェクトを読み込む。アプリより新しい形式のファイルは断り、古い形式のファイルは
/// 現行形式へ移行してから返す ([`load_project_with_notes`])。
pub fn load_project(path: &Path) -> Result<Project> {
    Ok(load_project_with_notes(path)?.project)
}

/// [`load_project`]と同じ読み込みで、開いたファイルの版と移行の知らせも返す。
pub fn load_project_with_notes(path: &Path) -> Result<Loaded> {
    load_text(&std::fs::read_to_string(path)?, MIGRATION_STEPS)
}

/// ファイルの`format_version` (無ければ0)。
fn file_version(json: &str) -> Result<u32> {
    #[derive(serde::Deserialize)]
    struct Head {
        #[serde(default)]
        format_version: u32,
    }
    Ok(serde_json::from_str::<Head>(json)?.format_version)
}

/// 型へ読み込み済みの古い図面を現行形式へ移行する (型の変換だけ。ファイルからの読み込みは
/// [`load_project`])。
pub fn migrate(project: &mut Project) -> Result<()> {
    let from = project.format_version;
    finish_migration(project, from, MIGRATION_STEPS, &mut Vec::new())
}

/// 版の確認 → JSONの形の変換 → 型への読み込み → 図面の変換 の順に読み込む。
///
/// JSONの形の変換が要らないファイルは`Value`を作らず、文字列からそのまま型へ読む。大きい図面の
/// 時間とメモリーを増やさず、同じ項目が2回書かれたファイルを断る動きとエラーの行番号も残る
/// (`Value`では後の値が黙って残る)。
///
/// 版は中身全体を読む前に確かめるので、新しい版で増えたエンティティの種類 (例: v17の
/// `run_cable`) に当たって分かりにくいJSONのエラーになる前に、理由を伝えられる。
fn load_text(json: &str, steps: &[MigrationStep]) -> Result<Loaded> {
    let opened_version = file_version(json)?;
    let supported = current_version(steps);
    if opened_version > supported {
        return Err(crate::CoreError::NewerFormat { found: opened_version, supported });
    }
    let mut migration_notes = Vec::new();
    let mut project: Project = if steps.iter().any(|s| s.to > opened_version && s.raw.is_some()) {
        let mut file: serde_json::Value = serde_json::from_str(json)?;
        run_parts(steps, opened_version, &mut migration_notes, |step, notes| {
            step.raw.map_or(Ok(()), |raw| raw(&mut file, notes))
        })?;
        serde_json::from_value(file)?
    } else {
        serde_json::from_str(json)?
    };
    if let Some(message) = crate::number_table::missing_numbers(&project) {
        return Err(crate::CoreError::InvalidCommand(message));
    }
    finish_migration(&mut project, opened_version, steps, &mut migration_notes)?;
    Ok(Loaded { project, opened_version, migration_notes })
}

fn current_version(steps: &[MigrationStep]) -> u32 {
    steps.last().map_or(crate::model::FORMAT_VERSION, |s| s.to)
}

/// `from`より後の版の変換を版の順に`part`で行い、出た知らせに版を付けて`notes`へ足す。
fn run_parts(
    steps: &[MigrationStep],
    from: u32,
    notes: &mut Vec<MigrationNote>,
    mut part: impl FnMut(&MigrationStep, &mut Vec<Note>) -> Result<()>,
) -> Result<()> {
    for step in steps.iter().filter(|s| s.to > from) {
        let mut messages = Vec::new();
        part(step, &mut messages)?;
        notes.extend(messages.into_iter().map(|n| MigrationNote { step: step.to, kind: n.kind, message: n.message }));
    }
    Ok(())
}

/// 型へ読んだ図面の変換を行い、版番号を現行へ上げて、線番の無い配線に付いた固定の印を外す
/// (印は版によらず外す)。
fn finish_migration(
    project: &mut Project,
    from: u32,
    steps: &[MigrationStep],
    notes: &mut Vec<MigrationNote>,
) -> Result<()> {
    run_parts(steps, from, notes, |step, notes| step.typed.map_or(Ok(()), |typed| typed(project, notes)))?;
    project.format_version = project.format_version.max(current_version(steps));
    crate::device_table::normalize(project);
    for entity in project.sheets.iter_mut().flat_map(|s| s.entities.values_mut()) {
        crate::command::clear_stray_mark(entity);
    }
    // 手で書き換えた使えない書式のままでは採番が終わらないので、既定の書式に戻して知らせる
    if let Err(reason) = project.wire_numbering.validate() {
        project.wire_numbering = Default::default();
        let reason_en = reason.get(crate::lang::Lang::En);
        notes.push(MigrationNote {
            kind: crate::conversion::NoteKind::NeedsCheck,
            step: crate::numbering_rule::NUMBERING_RULE_FORMAT,
            message: crate::t!("線番の書式が正しくないため、「連番」に戻しました ({reason})。付いている線番は変わりません", "The wire number format is not valid, so it was reset to \"Sequential\" ({reason_en}). Assigned wire numbers do not change"),
        });
    }
    // 表の値を配線へ写す。表を指さない線番 (手で書き換えたファイル) も表へ移す
    crate::number_table::adopt(project, false);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, Engine};
    use crate::geometry::Point;
    use crate::model::*;
    use uuid::Uuid;

    /// The hash of a drawing matches the hash of the text that saving it writes, so a saved drawing is recognised as unchanged.
    /// 図面のハッシュは保存で書く文字列のハッシュと同じになり、保存した直後の図面は変更なしと分かる。
    #[test]
    fn the_hash_of_a_drawing_matches_the_saved_text() {
        let mut project = Project::new("ハッシュ");
        let hash = content_hash(&project).unwrap();
        assert_eq!(hash, text_hash(&project_text(&project).unwrap()));
        project.name.push('2');
        assert_ne!(content_hash(&project).unwrap(), hash);
    }

    /// テスト用の版上げ表: 本番の表の後ろに、次の版への段を1つ足す。
    fn steps_with(step: MigrationStep) -> Vec<MigrationStep> {
        let mut steps = MIGRATION_STEPS.to_vec();
        steps.push(step);
        steps
    }

    /// テスト用の段: 図面名を「新形式」の名前へ移し、置き場の無い値を知らせる。
    fn test_step(changes_meaning: bool) -> MigrationStep {
        MigrationStep {
            to: FORMAT_VERSION + 1,
            about: "test only",
            changes_meaning,
            raw: Some(|file, notes| {
                if let Some(old) = file.as_object_mut().and_then(|o| o.remove("legacy_name")) {
                    file["name"] = old;
                }
                notes.push(Note::check("raw part"));
                Ok(())
            }),
            typed: Some(|project, notes| {
                project.name.push_str(" (migrated)");
                notes.push(Note::changed("typed part"));
                Ok(())
            }),
        }
    }

    fn old_file_text() -> String {
        format!(r#"{{"format_version":{FORMAT_VERSION},"legacy_name":"旧図面","sheets":[]}}"#)
    }

    /// Every file format version from 2 to the current one has exactly one entry in the table of format changes, in order, with a description.
    /// 形式2から現行までのすべての版が、形式の変更の表に順に1つずつ説明付きで載っている。
    #[test]
    fn every_format_version_has_one_migration_step() {
        let versions: Vec<u32> = MIGRATION_STEPS.iter().map(|s| s.to).collect();
        assert_eq!(versions, (2..=FORMAT_VERSION).collect::<Vec<_>>());
        assert!(MIGRATION_STEPS.iter().all(|s| !s.about.is_empty()));
    }

    /// Opening an older file runs the steps after its version, first on the file's raw contents and then on the loaded drawing, and reports what could not be placed and which version was opened.
    /// 古いファイルを開くと、その版より後の変換が、まずファイルの中身に、次に読み込んだ図面に順に行われる。置き場の無かった値と、開いたファイルの版も分かる。
    #[test]
    fn an_older_file_runs_the_raw_part_and_then_the_typed_part() {
        let loaded = load_text(&old_file_text(), &steps_with(test_step(true))).unwrap();
        assert_eq!(loaded.project.name, "旧図面 (migrated)");
        assert_eq!(loaded.project.format_version, FORMAT_VERSION + 1);
        assert_eq!(loaded.opened_version, FORMAT_VERSION);
        let notes: Vec<(u32, &str)> = loaded.migration_notes.iter().map(|n| (n.step, n.message.as_str())).collect();
        assert_eq!(notes, [(FORMAT_VERSION + 1, "raw part"), (FORMAT_VERSION + 1, "typed part")]);
        let kinds: Vec<NoteKind> = loaded.migration_notes.iter().map(|n| n.kind).collect();
        assert_eq!(kinds, [NoteKind::NeedsCheck, NoteKind::Changed]);
    }

    /// A file edited by hand to a wire number format that cannot work (step 0) opens with the default format and a message, its numbers stay, and numbering then finishes.
    /// 増分0など使えない線番の書式が書かれたファイルは、書式を既定に戻して知らせます。付いている線番はそのままで、採番も終わります。
    #[test]
    fn a_file_with_an_unusable_wire_number_format_opens_with_the_default() {
        let mut project = Project::new("now");
        project.wire_numbering.start = 5;
        let mut file: serde_json::Value = serde_json::from_str(&project_text(&project).unwrap()).unwrap();
        for (key, value) in [("step", serde_json::json!(0)), ("format", serde_json::json!([]))] {
            file["wire_numbering"][key] = value;
            let loaded = load_text(&file.to_string(), MIGRATION_STEPS).unwrap();
            assert_eq!(loaded.project.wire_numbering, Default::default());
            assert_eq!(loaded.migration_notes.len(), 1);
            assert!(loaded.migration_notes[0].message.contains("線番の書式"));
        }
    }

    /// The message about an unusable wire number format is entirely in English when English is asked for, whatever is wrong with the format.
    /// 使えない線番の書式の知らせは、英語で求めると、どの理由でも全文が英語になります。
    #[test]
    fn the_reason_for_resetting_the_number_format_is_in_english() {
        use crate::lang::{Lang, Localize};
        let with = |key: &str, value: serde_json::Value| {
            let mut project = Project::new("now");
            project.wire_numbering.start = 5;
            let mut file: serde_json::Value = serde_json::from_str(&project_text(&project).unwrap()).unwrap();
            file["wire_numbering"][key] = value;
            let mut loaded = load_text(&file.to_string(), MIGRATION_STEPS).unwrap();
            loaded.migration_notes[0].message.localize(Lang::En);
            loaded.migration_notes[0].message.to_string()
        };
        let token = |digits: u8| serde_json::to_value(vec![crate::numbering_rule::Token::Counter { digits }]).unwrap();
        let text = serde_json::to_value(vec![crate::numbering_rule::Token::Text { text: " ".into() }]).unwrap();
        for (key, value, reason) in [
            ("step", serde_json::json!(0), "the start number and the step must be 1 or more"),
            ("format", serde_json::json!([]), "the wire number format needs exactly one counter"),
            ("format", token(0), "enter 1 to 10 digits"),
            ("format", text, "enter fixed text without spaces before or after it"),
            ("exclude", serde_json::json!([{ "from": 5, "to": 2 }]), "the range of excluded numbers is not valid"),
        ] {
            assert_eq!(with(key, value), format!("The wire number format is not valid, so it was reset to \"Sequential\" ({reason}). Assigned wire numbers do not change"));
        }
    }

    /// A file already at the current version runs no conversion and has nothing to report.
    /// すでに現行の版のファイルには変換を行わず、知らせる内容も無い。
    #[test]
    fn a_current_file_runs_no_step() {
        let text = project_text(&Project::new("now")).unwrap();
        let loaded = load_text(&text, MIGRATION_STEPS).unwrap();
        assert_eq!(loaded.project.name, "now");
        assert_eq!(loaded.opened_version, FORMAT_VERSION);
        assert!(loaded.migration_notes.is_empty());
    }

    /// A conversion that fails stops the opening with its error instead of giving a half converted drawing.
    /// 変換に失敗したら、途中まで変換した図面を返さず、エラーにして開かない。
    #[test]
    fn a_failing_step_refuses_to_open_the_file() {
        let step = MigrationStep {
            raw: Some(|_, _| Err(crate::CoreError::InvalidCommand("broken step".into()))),
            ..test_step(true)
        };
        let err = load_text(&old_file_text(), &steps_with(step)).unwrap_err();
        assert!(err.to_string().contains("broken step"), "{err}");
    }

    /// A file saved in a newer format is refused and the message names both versions.
    /// アプリより新しい形式のファイルは、両方の版番号を示して断る。
    #[test]
    fn a_newer_file_is_refused_before_its_contents_are_read() {
        let newer = FORMAT_VERSION + 1;
        let text = format!(r#"{{"format_version":{newer},"sheets":"unknown shape"}}"#);
        let err = load_text(&text, MIGRATION_STEPS).unwrap_err();
        assert!(
            matches!(err, crate::CoreError::NewerFormat { found, supported } if found == newer && supported == FORMAT_VERSION),
            "{err}"
        );
    }

    /// The first save after a conversion that changes meaning keeps the old file under a name with its version, and later saves leave that copy alone.
    /// 意味の変わる変換をしたあと最初の保存では、古いファイルを版番号の付いた名前で残し、その後の保存はその写しに触れない。
    #[test]
    fn the_first_save_after_a_meaning_changing_step_keeps_the_old_version() {
        let dir = save_dir("versioned-backup");
        let path = dir.join("drawing.mdkproj");
        std::fs::write(&path, old_file_text()).unwrap();
        let steps = steps_with(test_step(true));
        let mut project = load_text(&old_file_text(), &steps).unwrap().project;
        save_text_with(&path, &project_text(&project).unwrap(), &steps).unwrap();
        let kept = dir.join(format!("drawing.v{FORMAT_VERSION}.mdkproj.bak"));
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), old_file_text());

        project.name = "second".into();
        save_text_with(&path, &project_text(&project).unwrap(), &steps).unwrap();
        save_text_with(&path, &project_text(&project).unwrap(), &steps).unwrap();
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), old_file_text());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3, "本体・.bak・版番号付きの写し");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Saving after a conversion that keeps the meaning makes no extra copy of the old file.
    /// 意味の変わらない変換のあとの保存では、版番号の付いた写しを作らない。
    #[test]
    fn a_step_that_keeps_the_meaning_makes_no_versioned_backup() {
        let dir = save_dir("no-versioned-backup");
        let path = dir.join("drawing.mdkproj");
        std::fs::write(&path, old_file_text()).unwrap();
        let steps = steps_with(test_step(false));
        let project = load_text(&old_file_text(), &steps).unwrap().project;
        save_text_with(&path, &project_text(&project).unwrap(), &steps).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "本体と.bakだけ");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// When the copy of the old version cannot be written, the save is refused and the old file stays as it was.
    /// 古い版の写しを作れないときは保存を断り、古いファイルはそのまま残る。
    #[test]
    fn a_versioned_backup_that_cannot_be_written_refuses_the_save() {
        let dir = save_dir("versioned-backup-error");
        let path = dir.join("drawing.mdkproj");
        std::fs::write(&path, old_file_text()).unwrap();
        // 写しの名前をフォルダでふさぐ
        std::fs::create_dir(dir.join(format!("drawing.v{FORMAT_VERSION}.mdkproj.bak"))).unwrap();
        let steps = steps_with(test_step(true));
        let project = load_text(&old_file_text(), &steps).unwrap().project;

        let error = save_text_with(&path, &project_text(&project).unwrap(), &steps).unwrap_err().to_string();

        assert!(error.contains("mdkproj.bak"), "{error}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old_file_text());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 本体を`text`にして、意味の変わる段のある表で新しい図面を保存する。
    fn save_over(path: &Path, text: &[u8]) -> Result<()> {
        std::fs::write(path, text).unwrap();
        let new = project_text(&Project::new("new")).unwrap();
        save_text_with(path, &new, &steps_with(test_step(true)))
    }

    /// Reading a file through the step that changes its raw contents gives exactly the same drawing as reading it directly, down to the last digit of every coordinate.
    /// ファイルの中身を変換する段を通して読んでも、そのまま読んだときと同じ図面になる。座標は最後の桁まで変わらない。
    #[test]
    fn reading_through_the_raw_part_keeps_every_digit() {
        let mut project = Project::new("digits");
        for i in 0..500 {
            let x = i as f64 * 0.1 + 1.0 / 3.0;
            let id = Uuid::new_v4();
            let wire = serde_json::json!({
                "kind": "wire", "id": id, "color": "red", "sq": 0.1 + x / 7.0, "length_m": x / 9.0,
                "points": [{"x": x, "y": -0.0}, {"x": 1e17 + x, "y": x * 1e-9}],
            });
            project.sheets[0].entities.insert(id, serde_json::from_value(wire).unwrap());
        }
        let same = MigrationStep { raw: Some(|_, _| Ok(())), typed: None, ..test_step(false) };
        let fixture = include_str!("../tests/fixtures/format27-drawing.mdkproj");
        for text in [project_text(&project).unwrap().as_str(), fixture] {
            let direct = load_text(text, MIGRATION_STEPS).unwrap().project;
            let mut raw = load_text(text, &steps_with(same)).unwrap().project;
            raw.format_version = direct.format_version;
            assert_eq!(project_text(&raw).unwrap(), project_text(&direct).unwrap());
        }
    }

    /// A file in which the same item is written twice (for example after a bad merge) is refused instead of silently keeping only one of them.
    /// 同じ項目が2回書かれたファイル (統合に失敗したものなど) は、片方だけを黙って残さず、開かずにエラーにする。
    #[test]
    fn a_file_with_an_item_written_twice_is_refused() {
        let text = format!(r#"{{"format_version":{FORMAT_VERSION},"name":"x","sheets":[],"sheets":[]}}"#);
        assert!(load_text(&text, MIGRATION_STEPS).unwrap_err().to_string().contains("duplicate"));
    }

    /// A file whose format version is missing or is not a whole number is refused.
    /// 形式の版が無いファイルと、版が整数でないファイルは、開かずにエラーにする。
    #[test]
    fn a_file_without_a_usable_version_is_refused() {
        for version in ["", r#""format_version":"33","#, r#""format_version":-1,"#, r#""format_version":3.5,"#, r#""format_version":null,"#] {
            let text = format!(r#"{{{version}"name":"x","sheets":[]}}"#);
            assert!(load_text(&text, MIGRATION_STEPS).is_err(), "{text}");
        }
    }

    /// The version of the file about to be replaced is read from its first lines, and a file written in another order is still understood.
    /// 置き換えるファイルの版は先頭だけを読んで分かり、項目の順が違うファイルでも正しく分かる。
    #[test]
    fn the_version_of_the_file_on_disk_is_read_from_its_head() {
        let text = project_text(&Project::new("x")).unwrap();
        assert_eq!(leading_version(&text.as_bytes()[..64]), Some(FORMAT_VERSION));
        for other in [r#"{"name":"x","format_version":7}"#, r#"{"format_version":3.5}"#, r#"{"format_version":3"#, "[]", ""] {
            assert_eq!(leading_version(other.as_bytes()), None, "{other}");
        }
        let dir = save_dir("version-on-disk");
        let path = dir.join("a.mdkproj");
        assert_eq!(file_version_on_disk(&path).unwrap(), None, "無いファイル");
        for (text, version) in [(text.as_str(), Some(FORMAT_VERSION)), (r#"{"name":"x","format_version":7}"#, Some(7)), ("not json", None)] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(file_version_on_disk(&path).unwrap(), version, "{text}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// When a copy with the same name was left by another drawing, the old file is kept under a numbered name and the other copy is not touched.
    /// 同じ名前の写しが別の図面のものなら、その写しには触れず、番号を足した名前で古いファイルを残す。
    #[test]
    fn a_versioned_backup_of_another_drawing_is_not_mistaken_for_this_one() {
        let dir = save_dir("versioned-backup-other");
        let path = dir.join("drawing.mdkproj");
        let first = old_file_text();
        let second = first.replace("旧図面", "別の図面");
        save_over(&path, first.as_bytes()).unwrap();
        save_over(&path, second.as_bytes()).unwrap();
        save_over(&path, second.as_bytes()).unwrap();
        let read = |name: String| std::fs::read_to_string(dir.join(name)).unwrap();
        assert_eq!(read(format!("drawing.v{FORMAT_VERSION}.mdkproj.bak")), first);
        assert_eq!(read(format!("drawing.v{FORMAT_VERSION}-2.mdkproj.bak")), second);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4, "同じ内容は2回残さない");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Saving over a file that is not a project, or that is in a newer format, makes no copy with a version, and its contents stay in the usual .bak file.
    /// プロジェクトでないファイルや新しい形式のファイルへの上書きでは、版番号付きの写しは作らず、元の内容は通常の.bakに残る。
    #[test]
    fn overwriting_a_file_without_an_older_version_keeps_only_the_usual_backup() {
        let newer = format!(r#"{{"format_version":{},"name":"n"}}"#, FORMAT_VERSION + 5);
        for contents in [b"plain text".as_slice(), b"{\"format_version\": 3", b"\xff\xfe\x00", newer.as_bytes()] {
            let dir = save_dir("overwrite-other");
            let path = dir.join("drawing.mdkproj");
            save_over(&path, contents).unwrap();
            assert_eq!(std::fs::read(backup_path(&path)).unwrap(), contents);
            assert_eq!(load_text(&std::fs::read_to_string(&path).unwrap(), MIGRATION_STEPS).unwrap().project.name, "new");
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
            std::fs::remove_dir_all(&dir).ok();
        }
    }

    /// A refused save over a read-only file of an older version leaves the folder as it was.
    /// 読み取り専用の古いファイルへの保存は断られ、フォルダに写しも残らない。
    #[test]
    fn a_refused_save_over_a_read_only_old_file_leaves_no_copy() {
        let dir = save_dir("versioned-backup-readonly");
        let path = dir.join("drawing.mdkproj");
        std::fs::write(&path, old_file_text()).unwrap();
        let writable = std::fs::metadata(&path).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&path, read_only).unwrap();
        let new = project_text(&Project::new("new")).unwrap();
        assert!(save_text_with(&path, &new, &steps_with(test_step(true))).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old_file_text());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::set_permissions(&path, writable).unwrap();
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    /// Saving through a link keeps the copy of the old version next to the real file, and the link stays a link.
    /// リンクを通して保存すると、古い版の写しは実体のファイルの隣に残り、リンクはリンクのまま残る。
    #[test]
    fn a_versioned_backup_through_a_link_is_kept_next_to_the_real_file() {
        let dir = save_dir("versioned-backup-link");
        let real = dir.join("real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("a.mdkproj"), old_file_text()).unwrap();
        let link = dir.join("link.mdkproj");
        std::os::unix::fs::symlink(real.join("a.mdkproj"), &link).unwrap();
        let new = project_text(&Project::new("new")).unwrap();
        save_text_with(&link, &new, &steps_with(test_step(true))).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        let kept = real.join(format!("a.v{FORMAT_VERSION}.mdkproj.bak"));
        assert_eq!(std::fs::read_to_string(kept).unwrap(), old_file_text());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version 19 project file opens in this build and becomes the current version, with no revision or title block data lost.
    /// 形式19のプロジェクトファイルはこのビルドで開け、現行の形式になる。改訂や表題欄のデータは失われない。
    #[test]
    fn a_version_19_project_migrates_to_the_current_version() {
        let mut project = Project::new("old");
        project.format_version = 19;
        project.sheets[0].revisions.push(Revision { mark: "A".into(), date: "26-08-01".into(), description: "初版".into(), by: "K.T".into(), ..Default::default() });
        project.sheets[0].title_block.title = "主回路".into();
        // 形式19のファイルの文字列そのもの (新しい項目のキーを1つも含まない) から読む
        let old = serde_json::to_string(&project).unwrap();
        for key in ["\"rev_no\"", "\"count\"", "\"fields\""] {
            assert!(!old.contains(key), "{key}");
        }
        let mut loaded: Project = serde_json::from_str(&old).unwrap();
        migrate(&mut loaded).unwrap();
        assert_eq!(loaded.format_version, crate::model::FORMAT_VERSION);
        let rev = &loaded.sheets[0].revisions[0];
        assert_eq!((rev.mark.as_str(), rev.date.as_str(), rev.description.as_str(), rev.by.as_str()), ("A", "26-08-01", "初版", "K.T"));
        assert_eq!((rev.rev_no.as_str(), rev.approved.as_str(), rev.count.as_str()), ("", "", ""));
        assert_eq!(loaded.sheets[0].title_block.title, "主回路");
        assert!(loaded.sheets[0].title_block.fields.is_empty());
        // 新しい項目を入れて保存し直すと、読み直しても残る
        loaded.sheets[0].revisions[0].rev_no = "E-204".into();
        loaded.sheets[0].title_block.fields.insert("title_en".into(), "MAIN".into());
        let again: Project = serde_json::from_str(&serde_json::to_string(&loaded).unwrap()).unwrap();
        assert_eq!(again.sheets[0].revisions[0].rev_no, "E-204");
        assert_eq!(again.sheets[0].title_block.fields.get("title_en").map(String::as_str), Some("MAIN"));
    }

    /// A project saved to .mdkproj and loaded back is identical, including all entities.
    /// .mdkprojへ保存して読み直したプロジェクトは、全エンティティを含めて同一である。
    #[test]
    fn project_file_roundtrip() {
        let mut engine = Engine::new(Project::new("roundtrip"));
        let sheet_id = engine.project().sheets[0].id;
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: Entity::Symbol(SymbolInstance {
                    device: None,
                    function: None,
                    id: Uuid::new_v4(),
                    symbol_id: "relay_coil".into(),
                    at: Point::new(100.0, 50.0),
                    rotation: 90,
                    mirror: false,
                    reference: "K1".into(),
                    value: "RLY-24V".into(),
                    attrs: Default::default(),
                }),
            })
            .unwrap();

        let dir = std::env::temp_dir().join("madake_core_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.mdkproj");
        save_project(&path, engine.project()).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.name, "roundtrip");
        assert_eq!(loaded.sheets.len(), 1);
        assert_eq!(loaded.sheets[0].entities.len(), 1);
        std::fs::remove_file(&path).ok();
    }

    /// 保存のテスト用の空フォルダ (テストごとに別の名前)。
    fn save_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("madake-save-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The name shown for the copy of the old file is the name the first save really creates, also when an older copy already has the usual name.
    /// 画面に表示する古いファイルの写しの名前は、最初の保存で実際に作る名前と同じになる。同じ名前の写しがある場合も同じ。
    #[test]
    fn the_planned_copy_name_is_the_one_the_first_save_creates() {
        let dir = save_dir("planned-copy");
        let path = dir.join("drawing.mdkproj");
        std::fs::write(&path, old_file_text()).unwrap();
        std::fs::write(dir.join(format!("drawing.v{FORMAT_VERSION}.mdkproj.bak")), "another drawing").unwrap();
        let steps = steps_with(test_step(true));
        let planned = planned_version_copy_with(&path, &steps).unwrap().unwrap();
        assert_eq!(planned.file_name().unwrap().to_str().unwrap(), format!("drawing.v{FORMAT_VERSION}-2.mdkproj.bak"));
        save_text_with(&path, "{}", &steps).unwrap();
        assert_eq!(std::fs::read_to_string(&planned).unwrap(), old_file_text());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// No copy of the old file is announced when the conversion keeps the meaning, so no copy will be made.
    /// 意味の変わらない変換では写しを作らないので、写しの名前も表示しない。
    #[test]
    fn no_copy_is_planned_for_a_conversion_that_keeps_the_meaning() {
        let dir = save_dir("no-planned-copy");
        let path = dir.join("drawing.mdkproj");
        std::fs::write(&path, old_file_text()).unwrap();
        assert_eq!(planned_version_copy_with(&path, &steps_with(test_step(false))).unwrap(), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Wire numbers that start printing on unnumbered wires of other sheets are reported as a change, with nothing for the user to enter.
    /// ほかのシートの線番を線番の無い配線にも印字するようになったことは、「変更」の知らせになる。
    #[test]
    fn borrowed_wire_numbers_are_reported_as_a_change() {
        let mut project = Project::new("p");
        for (name, number) in [("a", Some("101")), ("b", None)] {
            let mut sheet = Sheet::new(name, PaperSize::A3, Orientation::Landscape);
            let points = vec![Point::new(10.0, 10.0), Point::new(30.0, 10.0)];
            let mut wire: Wire = serde_json::from_value(serde_json::json!({ "id": Uuid::new_v4(), "points": points })).unwrap();
            wire.net = number.map(str::to_string);
            let label: NetLabel =
                serde_json::from_value(serde_json::json!({ "id": Uuid::new_v4(), "at": points[1], "name": "SIG" })).unwrap();
            for entity in [Entity::Wire(wire), Entity::NetLabel(label)] {
                sheet.entities.insert(entity.id(), entity);
            }
            project.sheets.push(sheet);
        }
        let mut notes = Vec::new();
        wire_number_table(&mut project, &mut notes).unwrap();
        assert_eq!(notes.iter().map(|n| n.kind).collect::<Vec<_>>(), [NoteKind::Changed], "{notes:?}");
    }

    /// Saving over an existing file keeps the previous content next to it as a .bak file.
    /// 既にあるファイルへ保存すると、1つ前の内容が隣に .bak ファイルとして残る。
    #[test]
    fn saving_over_a_file_keeps_the_previous_content_as_a_backup() {
        let dir = save_dir("backup");
        let path = dir.join("drawing.mdkproj");
        save_project(&path, &Project::new("first")).unwrap();
        save_project(&path, &Project::new("second")).unwrap();

        assert_eq!(load_project(&path).unwrap().name, "second");
        let backup = dir.join("drawing.mdkproj.bak");
        assert_eq!(load_project(&backup).unwrap().name, "first");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Saving in two steps (make the file text first, write it later) writes the same file as a normal save and keeps the previous content as a .bak file.
    /// 2段階の保存 (先にファイルの文字列を作り、後で書き込む) は通常の保存と同じファイルを書き、1つ前の内容を .bak ファイルとして残す。
    #[test]
    fn saving_prepared_text_writes_the_same_file_as_a_normal_save() {
        let dir = save_dir("prepared-text");
        let normal = dir.join("normal.mdkproj");
        let staged = dir.join("staged.mdkproj");
        let project = Project::new("second");
        save_project(&normal, &Project::new("first")).unwrap();
        save_project(&normal, &project).unwrap();
        save_project(&staged, &Project::new("first")).unwrap();
        let text = project_text(&project).unwrap();
        save_project_text(&staged, &text).unwrap();

        assert_eq!(std::fs::read(&staged).unwrap(), std::fs::read(&normal).unwrap());
        assert_eq!(load_project(&backup_path(&staged)).unwrap().name, "first");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The text made for a two-step save is a snapshot: edits made after it was taken are not in the saved file.
    /// 2段階の保存で作った文字列はその時点の写しで、作った後の編集は保存したファイルに入らない。
    #[test]
    fn prepared_text_does_not_follow_later_edits() {
        let dir = save_dir("prepared-snapshot");
        let path = dir.join("drawing.mdkproj");
        let mut project = Project::new("before");
        let text = project_text(&project).unwrap();
        project.name = "after".into();
        save_project_text(&path, &text).unwrap();

        assert_eq!(load_project(&path).unwrap().name, "before");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Only one backup is kept: the third save replaces the backup with the second content.
    /// 残すバックアップは1つだけで、3回目の保存では2回目の内容に入れ替わる。
    #[test]
    fn only_the_latest_previous_content_is_kept_as_a_backup() {
        let dir = save_dir("one-backup");
        let path = dir.join("drawing.mdkproj");
        for name in ["first", "second", "third"] {
            save_project(&path, &Project::new(name)).unwrap();
        }

        assert_eq!(load_project(&dir.join("drawing.mdkproj.bak")).unwrap().name, "second");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["drawing.mdkproj", "drawing.mdkproj.bak"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The first save of a new file makes no backup and leaves no other file in the folder.
    /// 新しいファイルへの最初の保存ではバックアップを作らず、フォルダにほかのファイルも残さない。
    #[test]
    fn the_first_save_makes_no_backup_and_leaves_no_temporary_file() {
        let dir = save_dir("first");
        let path = dir.join("new.mdkproj");
        save_project(&path, &Project::new("new")).unwrap();

        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["new.mdkproj"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A save that cannot finish leaves the existing file exactly as it was and no half-written file beside it.
    /// 最後まで終えられなかった保存は、元のファイルをそのまま残し、書きかけのファイルも隣に残さない。
    #[test]
    fn a_save_that_fails_leaves_the_existing_file_untouched() {
        let dir = save_dir("fails");
        let path = dir.join("drawing.mdkproj");
        save_project(&path, &Project::new("kept")).unwrap();
        let before = std::fs::read(&path).unwrap();
        // バックアップの名前をフォルダでふさぐ: 1つ前の内容を写せないので、保存は置き換えの前に止まる
        std::fs::create_dir(dir.join("drawing.mdkproj.bak")).unwrap();

        let result = save_project(&path, &Project::new("lost"));

        assert!(result.is_err(), "写せないのに保存が成功した");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["drawing.mdkproj", "drawing.mdkproj.bak"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A read-only drawing is not replaced: the save is refused and the file and its folder stay as they were.
    /// 読み取り専用の図面は置き換えない。保存は断られ、ファイルもフォルダの中身も元のまま残る。
    #[test]
    fn a_read_only_file_is_not_replaced() {
        let dir = save_dir("read-only");
        let path = dir.join("drawing.mdkproj");
        save_project(&path, &Project::new("kept")).unwrap();
        let before = std::fs::read(&path).unwrap();
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&path, perms).unwrap();

        let error = save_project(&path, &Project::new("lost")).unwrap_err().to_string();

        assert!(error.contains("読み取り専用"), "理由が伝わらない: {error}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(&path, perms).unwrap();
        std::fs::remove_dir_all(&dir).ok();
    }

    /// When the backup cannot be written, the error names the backup file and suggests saving under another name.
    /// バックアップを書けないとき、エラーはバックアップのファイル名を挙げ、別の名前での保存を案内する。
    #[test]
    fn a_backup_that_cannot_be_written_is_named_in_the_error() {
        let dir = save_dir("backup-error");
        let path = dir.join("drawing.mdkproj");
        save_project(&path, &Project::new("kept")).unwrap();
        std::fs::create_dir(dir.join("drawing.mdkproj.bak")).unwrap();

        let error = save_project(&path, &Project::new("lost")).unwrap_err().to_string();

        assert!(error.contains("drawing.mdkproj.bak"), "{error}");
        assert!(error.contains("別の名前で保存"), "{error}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    /// Saving through a symbolic link replaces the file the link points to and keeps the link.
    /// シンボリックリンクを通して保存すると、リンクの先のファイルが置き換わり、リンクは残る。
    #[test]
    fn saving_through_a_link_replaces_the_file_it_points_to() {
        let dir = save_dir("link");
        let real_dir = dir.join("real");
        std::fs::create_dir(&real_dir).unwrap();
        let real = real_dir.join("drawing.mdkproj");
        save_project(&real, &Project::new("first")).unwrap();
        let link = dir.join("link.mdkproj");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        save_project(&link, &Project::new("second")).unwrap();

        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(load_project(&real).unwrap().name, "second");
        assert_eq!(load_project(&real_dir.join("drawing.mdkproj.bak")).unwrap().name, "first");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    /// A saved file keeps the access rights the file had before the save.
    /// 保存したファイルは、保存する前のファイルのアクセス権を引き継ぐ。
    #[test]
    fn a_saved_file_keeps_its_access_rights() {
        use std::os::unix::fs::PermissionsExt;
        let dir = save_dir("rights");
        let path = dir.join("drawing.mdkproj");
        save_project(&path, &Project::new("first")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();

        save_project(&path, &Project::new("second")).unwrap();

        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A storage that cannot flush to disk is not a reason to refuse a save, but a full disk is.
    /// ディスクへ流す操作に対応していない保存先でも保存は断らない。空き容量の不足は断る理由になる。
    #[test]
    fn only_an_unsupported_flush_is_ignored() {
        assert!(sync_is_unsupported(&std::io::Error::from(std::io::ErrorKind::Unsupported)));
        assert!(sync_is_unsupported(&std::io::Error::from_raw_os_error(25)));
        assert!(!sync_is_unsupported(&std::io::Error::from(std::io::ErrorKind::StorageFull)));
        assert!(!sync_is_unsupported(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
    }

    /// Saving into a folder that does not exist is refused with an error instead of creating anything.
    /// 存在しないフォルダへの保存は、何も作らずにエラーで断る。
    #[test]
    fn saving_into_a_missing_folder_is_refused() {
        let dir = save_dir("missing");
        let path = dir.join("no-such-folder").join("drawing.mdkproj");

        assert!(save_project(&path, &Project::new("x")).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The saved .mdkproj file is pretty-printed JSON with a format_version field, so it diffs well in git.
    /// 保存された.mdkprojはformat_version付きの整形JSONで、gitの差分が読みやすい。
    #[test]
    fn saved_file_is_pretty_json_with_format_version() {
        let engine = Engine::new(Project::new("pretty"));
        let dir = std::env::temp_dir().join(format!("madake-io-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        save_project(&path, engine.project()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains(&format!("\n  \"format_version\": {FORMAT_VERSION}")),
            "{text}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Loading a missing file returns an error instead of panicking.
    /// 存在しないファイルの読み込みはパニックせずエラーを返す。
    #[test]
    fn loading_missing_file_is_an_error() {
        assert!(load_project(std::path::Path::new("/nonexistent/x.mdkproj")).is_err());
    }

    /// A project file saved before the PLC assignment table existed still opens: it gets an empty table and is brought up to the current format version.
    /// PLC割付表が無かった頃の古いプロジェクトファイルもそのまま開ける (割付表は空になり、現行のファイル形式へ更新される)。
    #[test]
    fn an_old_project_file_opens_with_an_empty_plc_assignment_table() {
        let dir = std::env::temp_dir().join(format!("madake-io-old-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 1の頃のファイル (plc_assignmentsが無い)
        std::fs::write(
            &path,
            r#"{"format_version":1,"name":"旧図面","sheets":[],"wire_parts":[]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.name, "旧図面");
        assert!(loaded.plc_assignments.is_empty());
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before frame templates existed opens with no frame template set, which means it is drawn with the default JIS A3 frame exactly as before.
    /// 図枠テンプレートが無かった頃のプロジェクトファイルは図枠未指定で開き、従来どおり既定のJIS A3図枠で描かれる。
    #[test]
    fn an_old_project_file_opens_with_the_default_frame_template() {
        let dir = std::env::temp_dir().join(format!("madake-io-frame-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 2の頃のファイル (frame_templateが無い)
        std::fs::write(
            &path,
            r#"{"format_version":2,"name":"旧図面","sheets":[],"wire_parts":[],"plc_assignments":[]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.frame_template, None);
        assert_eq!(
            crate::frame_template::for_project(&loaded).id,
            crate::frame_template::DEFAULT_FRAME_TEMPLATE_ID
        );
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before panel layouts existed opens with every sheet as a schematic sheet and is brought up to the current format version.
    /// 盤レイアウトが無かった頃のプロジェクトファイルは全シートが回路図シートとして開き、現行のファイル形式へ更新される。
    #[test]
    fn an_old_project_file_opens_with_schematic_sheets() {
        let dir = std::env::temp_dir().join(format!("madake-io-panel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 3の頃のファイル (シートに種別が無い)
        std::fs::write(
            &path,
            r#"{"format_version":3,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"22222222-2222-4222-8222-222222222222","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.sheets[0].kind, SheetKind::Schematic);
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before shapes existed opens exactly as it was, with no shapes on its sheets, and is brought up to the current format version.
    /// 図形が無かった頃のプロジェクトファイルはそのままの姿で開き (シートに図形は無い)、現行のファイル形式へ更新される。
    #[test]
    fn an_old_project_file_opens_without_any_shapes() {
        let dir = std::env::temp_dir().join(format!("madake-io-shape-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 7の頃のファイル (図形エンティティがまだ無い)
        std::fs::write(
            &path,
            r#"{"format_version":7,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"55555555-5555-4555-8555-555555555555","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.sheets.len(), 1);
        assert_eq!(crate::shape::shapes(&loaded.sheets[0]).count(), 0);
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file from the version that introduced shapes still opens with its shapes intact, so a drawing made back then looks the same today.
    /// 図形が導入された版のプロジェクトファイルは、図形を保ったまま今でも開く (当時描いた図面の見た目が変わらない)。
    #[test]
    fn a_project_file_from_the_version_that_introduced_shapes_keeps_them() {
        let dir = std::env::temp_dir().join(format!("madake-io-shape-v8-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("v8.mdkproj");
        // 図形エンティティが入った当時 (format_version 8) のファイル
        std::fs::write(
            &path,
            r#"{"format_version":8,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"66666666-6666-4666-8666-666666666666","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb":{"kind":"shape",
                "id":"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb","shape":"rect",
                "points":[{"x":0.0,"y":0.0},{"x":10.0,"y":10.0}],"stroke":"default",
                "stroke_width_mm":0.3,"dashed":false}}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(crate::shape::shapes(&loaded.sheets[0]).count(), 1, "図形はv8から入っている");
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before the note leader line existed opens with every note's leader target unset, so no note draws a leader line, and is brought up to the current format version.
    /// 注記の引き出し線が無かった頃のプロジェクトファイルは、全ての注記の引き出し先が未設定として開く (どの注記も引き出し線を描かない)。現行のファイル形式へ更新される。
    #[test]
    fn an_old_project_file_opens_with_no_leader_targets() {
        let dir = std::env::temp_dir().join(format!("madake-io-leader-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 8の頃のファイル (注記にleader_toが無い)
        std::fs::write(
            &path,
            r#"{"format_version":8,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"99999999-9999-4999-8999-999999999999","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa":{"kind":"text",
                "id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","at":{"x":10.0,"y":20.0},
                "text":"注意","height":2.5,"rotation":0}}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        let Some(Entity::Text(t)) = loaded.sheets[0].entities.values().next() else {
            panic!("注記が残っていること")
        };
        assert_eq!(t.leader_to, None);
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A shape drawn on a sheet survives a save and reload with its kind, points and look unchanged.
    /// シートに描いた図形は、種類・頂点・見た目を保ったまま保存して読み直せる。
    #[test]
    fn a_shape_survives_a_save_and_reload() {
        let mut project = Project::new("shape");
        let mut shape = crate::shape::new_shape(
            ShapeKind::Rect,
            vec![Point::new(50.0, 50.0), Point::new(150.0, 100.0)],
        );
        shape.stroke = "accent".into();
        shape.stroke_width_mm = 0.5;
        shape.dashed = true;
        shape.fill = Some("muted".into());
        let id = shape.id;
        let entity = Entity::Shape(shape);
        project.sheets[0].entities.insert(entity.id(), entity);

        let dir = std::env::temp_dir().join(format!("madake-io-shape-rt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shape.mdkproj");
        save_project(&path, &project).unwrap();
        let loaded = load_project(&path).unwrap();
        let Entity::Shape(back) = &loaded.sheets[0].entities[&id] else {
            panic!("図形であること")
        };
        assert_eq!(back.shape, ShapeKind::Rect);
        assert_eq!(back.points.len(), 2);
        assert_eq!(back.stroke, "accent");
        assert_eq!(back.stroke_width_mm, 0.5);
        assert!(back.dashed);
        assert_eq!(back.fill.as_deref(), Some("muted"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A panel sheet and the panel entities on it survive a save and reload unchanged.
    /// 盤レイアウトシートと、その上の盤エンティティは保存して読み直しても変わらない。
    #[test]
    fn a_panel_sheet_survives_a_save_and_reload() {
        let mut project = Project::new("panel");
        let mut panel = Sheet::new_kind("盤", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        let footprint = Entity::Footprint(Footprint {
            device: None,
            id: Uuid::new_v4(),
            at: Point::new(80.0, 80.0),
            w: 25.0,
            h: 65.0,
            rotation: 90,
            reference: "K1".into(),
            part_no: "MDK-RLY-24V".into(),
            item_no: None,
        });
        panel.entities.insert(footprint.id(), footprint);
        project.sheets.push(panel);

        let dir = std::env::temp_dir().join(format!("madake-io-panel2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        save_project(&path, &project).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.sheets[1].kind, SheetKind::Panel);
        let Some(Entity::Footprint(f)) = loaded.sheets[1].entities.values().next() else {
            panic!("フットプリントが残っていること")
        };
        assert_eq!((f.reference.as_str(), f.rotation), ("K1", 90));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before text styling existed opens with every note unstyled (left-aligned, default colour, not bold) and is brought up to the current format version.
    /// テキスト装飾が無かった頃のプロジェクトファイルは、全ての注記が装飾なし (左揃え・既定色・太字でない) で開き、現行のファイル形式へ更新される。
    #[test]
    fn an_old_project_file_opens_with_unstyled_notes() {
        let dir = std::env::temp_dir().join(format!("madake-io-text-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 4の頃のファイル (注記に anchor / color / bold が無い)
        std::fs::write(
            &path,
            r#"{"format_version":4,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"44444444-4444-4444-8444-444444444444","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{"55555555-5555-4555-8555-555555555555":{"kind":"text",
                "id":"55555555-5555-4555-8555-555555555555","at":{"x":10.0,"y":20.0},
                "text":"注意","height":2.5,"rotation":0}}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        let Some(Entity::Text(t)) = loaded.sheets[0].entities.values().next() else {
            panic!("注記が残っていること")
        };
        assert_eq!(t.anchor, TextAnchor::Start);
        assert_eq!(t.color, None);
        assert!(!t.bold);
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Unnumbered block pins, spacer and caption rows and the block text size arrived in file format version 29, so a version 28 file is brought up to the current version.
    /// ブロックの番号なしのピン・すき間と見出しの行・文字の大きさはファイル形式29で加わったので、形式28のファイルは現行の形式へ上がる。
    #[test]
    fn block_pin_rows_arrived_in_version_twenty_nine() {
        assert!(FORMAT_VERSION >= 29);
        let mut old = Project::new("x");
        old.format_version = 29;
        migrate(&mut old).unwrap();
        assert_eq!(old.format_version, FORMAT_VERSION);
    }

    /// The fixed mark on wire numbers arrived in file format version 33: an older file opens with no wire number fixed, and a fixed mark survives save and load while unmarked wires are written as before.
    /// 線番の固定の印はファイル形式33で加わった。古い形式のファイルは固定の印がない状態で開く。固定の印は保存して開き直しても残り、印の無い配線は前と同じ内容で保存される。
    #[test]
    fn the_fixed_wire_number_mark_survives_save_and_load() {
        let old: Entity = serde_json::from_str(r#"{"kind":"wire","id":"00000000-0000-4000-8000-000000000001","points":[{"x":0,"y":0},{"x":10,"y":0}],"net":"5"}"#).unwrap();
        assert!(matches!(&old, Entity::Wire(w) if !w.net_fixed));
        assert!(!serde_json::to_string(&old).unwrap().contains("net_fixed"));
        assert!(FORMAT_VERSION >= 33);
        let mut project = Project::new("fixed");
        project.format_version = 31;
        let Entity::Wire(mut w) = old else { unreachable!() };
        w.net_fixed = true;
        let id = w.id;
        project.sheets[0].entities.insert(id, Entity::Wire(w));
        let dir = std::env::temp_dir().join(format!("madake-io-v29-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        std::fs::write(&path, serde_json::to_string_pretty(&project).unwrap()).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        save_project(&path, &loaded).unwrap();
        let again = load_project(&path).unwrap();
        assert!(matches!(&again.sheets[0].entities[&id], Entity::Wire(w) if w.net_fixed));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Opening a file clears a fixed mark that sits on a wire without a wire number, and keeps the mark of a numbered wire.
    /// ファイルを開くと、線番の無い配線に付いた固定の印は外れる。線番のある配線の印は残る。
    #[test]
    fn loading_clears_a_fixed_mark_without_a_number() {
        let mut project = serde_json::to_value(Project::new("stray")).unwrap();
        let ids = ["00000000-0000-4000-8000-000000000001", "00000000-0000-4000-8000-000000000002", "00000000-0000-4000-8000-000000000003"];
        project["sheets"][0]["entities"] = serde_json::from_str(
            r#"{
              "00000000-0000-4000-8000-000000000001":{"kind":"wire","id":"00000000-0000-4000-8000-000000000001","points":[{"x":0,"y":0},{"x":10,"y":0}],"net":null,"net_fixed":true},
              "00000000-0000-4000-8000-000000000002":{"kind":"wire","id":"00000000-0000-4000-8000-000000000002","points":[{"x":0,"y":10},{"x":10,"y":10}],"net":"  ","net_fixed":true},
              "00000000-0000-4000-8000-000000000003":{"kind":"wire","id":"00000000-0000-4000-8000-000000000003","points":[{"x":0,"y":20},{"x":10,"y":20}],"net":"5","net_fixed":true}
            }"#,
        )
        .unwrap();
        let dir = save_dir("stray-mark");
        let path = dir.join("p.mdkproj");
        std::fs::write(&path, project.to_string()).unwrap();
        let loaded = load_project(&path).unwrap();
        let marks = ids.map(|id| matches!(&loaded.sheets[0].entities[&id.parse::<Uuid>().unwrap()], Entity::Wire(w) if w.net_fixed));
        assert_eq!(marks, [false, false, true]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version 28 file opens as the current version with its blocks drawn exactly as before, and a block with unnumbered pins, spacer and caption rows and a text size survives save and load with the same drawing.
    /// 形式28のファイルは現行の形式として開き、ブロックは前と同じに描かれる。番号なしのピン・すき間と見出しの行・文字の大きさを持つブロックは、保存して開き直しても同じ絵になる。
    #[test]
    fn block_rows_and_text_size_survive_save_and_load() {
        let mut project = Project::new("blocks");
        let old = crate::block::test_block("U1", "", 50.0, 50.0, r#"{"left":[{"no":"1","name":"A"},{"no":"2"}],"right":[{"no":"3"}]}"#);
        let new = crate::block::test_block(
            "U2", "", 120.0, 50.0,
            r#"{"left":[{"caption":"POWER"},{"name":"VIN"},{"gap":2},{"no":"7","name":"GND"}],"right":[{"name":"OUT"}]}"#,
        );
        let (old_id, new_id) = (old.id(), new.id());
        let Entity::Symbol(mut new_inst) = new else { panic!("ブロックはシンボル") };
        new_inst.attrs.insert(crate::block::BLOCK_PIN_TEXT_ATTR.into(), "3".into());
        let new = Entity::Symbol(new_inst);
        let drawn = |e: &Entity| {
            let Entity::Symbol(s) = e else { panic!("ブロックはシンボル") };
            let def = crate::block::block_symbol(&s.attrs).unwrap();
            (s.attrs.clone(), serde_json::to_value(&def.primitives).unwrap(), serde_json::to_value(&def.pins).unwrap())
        };
        let (before_old, before_new) = (drawn(&old), drawn(&new));
        project.sheets[0].entities.insert(old_id, old);
        project.sheets[0].entities.insert(new_id, new);
        project.format_version = 28;
        let dir = std::env::temp_dir().join(format!("madake-io-v28-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        std::fs::write(&path, serde_json::to_string_pretty(&project).unwrap()).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        assert_eq!(drawn(&loaded.sheets[0].entities[&old_id]), before_old);
        assert_eq!(drawn(&loaded.sheets[0].entities[&new_id]), before_new);
        // 保存し直しても同じ
        let again = dir.join("q.mdkproj");
        save_project(&again, &loaded).unwrap();
        let reloaded = load_project(&again).unwrap();
        assert_eq!(drawn(&reloaded.sheets[0].entities[&new_id]), before_new);
        let keys: Vec<&str> = before_new.2.as_array().unwrap().iter().map(|p| p["number"].as_str().unwrap()).collect();
        assert_eq!(keys, ["VIN", "7", "OUT"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project that uses the power rail and the connector contact is saved and loaded back unchanged, and these symbols need no new file format because symbol definitions live in the library, not in the project.
    /// 電源の印とコネクタ接点を使うプロジェクトは、保存して読み直しても変わらない。この記号のためにファイル形式は変わらない (シンボルの定義はプロジェクトではなくライブラリにあるため)。
    #[test]
    fn drawing_aid_symbols_need_no_new_file_format() {
        let mut p = Project::new("aids");
        for (id, reference, value) in [("power_rail", "", "P24X"), ("connector_contact", "J7", "2"), ("opamp", "U3", "TL072")] {
            let e = Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: id.into(),
                at: Point::new(100.0, 50.0),
                rotation: 0,
                mirror: false,
                reference: reference.into(),
                value: value.into(),
                attrs: Default::default(),
            });
            p.sheets[0].entities.insert(e.id(), e);
        }
        // アプリで保存する図面は機器表を持つ
        crate::device_table::normalize(&mut p);
        let text = serde_json::to_string_pretty(&p).unwrap();
        let mut back: Project = serde_json::from_str(&text).unwrap();
        migrate(&mut back).unwrap();
        assert_eq!(serde_json::to_string_pretty(&back).unwrap(), text);
        assert_eq!(back.format_version, FORMAT_VERSION);
    }

    /// A version 27 file opens as version 28 with sheets in the zone style, the style survives save and load, and the default style is not written to the file.
    /// 版 27 のファイルは版 28 として開き、シートはゾーン住所の書き方になる。書き方は保存して開き直しても残り、既定の書き方はファイルに書かれない。
    #[test]
    fn xref_style_loads_from_old_files_and_round_trips() {
        let mut p = Project::new("t");
        p.format_version = 27;
        let mut value = serde_json::to_value(&p).unwrap();
        assert!(value["sheets"][0].get("xref_style").is_none());
        let mut old: Project = serde_json::from_value(value.take()).unwrap();
        migrate(&mut old).unwrap();
        assert_eq!(old.format_version, FORMAT_VERSION);
        assert_eq!(old.sheets[0].xref_style, XrefStyle::Zone);
        let mut p = Project::new("t");
        p.sheets[0].xref_style = XrefStyle::SheetName;
        let text = serde_json::to_string(&p).unwrap();
        assert!(text.contains("\"xref_style\":\"sheet_name\""), "{text}");
        let back: Project = serde_json::from_str(&text).unwrap();
        assert_eq!(back.sheets[0].xref_style, XrefStyle::SheetName);
    }

    /// A version 29 file opens in this build with its cross-reference style unchanged, and a sheet set to show no cross-references keeps that setting through save and load.
    /// 版 29 のファイルはこのビルドで開け、相互参照の書き方は変わらない。相互参照を出さない設定のシートは、保存して開き直しても設定が残る。
    #[test]
    fn hidden_cross_references_round_trip() {
        let mut old = Project::new("t");
        old.format_version = 29;
        old.sheets[0].xref_style = XrefStyle::SheetName;
        migrate(&mut old).unwrap();
        assert_eq!(old.format_version, FORMAT_VERSION);
        assert!(FORMAT_VERSION >= 30);
        assert_eq!(old.sheets[0].xref_style, XrefStyle::SheetName);
        let mut p = Project::new("t");
        p.sheets[0].xref_style = XrefStyle::None;
        let text = serde_json::to_string(&p).unwrap();
        assert!(text.contains("\"xref_style\":\"none\""), "{text}");
        let back: Project = serde_json::from_str(&text).unwrap();
        assert_eq!(back.sheets[0].xref_style, XrefStyle::None);
    }

    /// A version 30 file opens in the current version with every sheet following the project frame, and a sheet's own frame template survives save and load; a sheet without one writes nothing.
    /// 版 30 のファイルは現行の版として開き、どのシートもプロジェクトの図枠に従う。シート自身の図枠テンプレートは保存して開き直しても残り、持たないシートは何も書かない。
    #[test]
    fn a_sheet_frame_template_round_trips() {
        let mut old = Project::new("t");
        old.format_version = 30;
        let mut value = serde_json::to_value(&old).unwrap();
        assert!(value["sheets"][0].get("frame_template").is_none());
        let mut old: Project = serde_json::from_value(value.take()).unwrap();
        migrate(&mut old).unwrap();
        assert_eq!(old.format_version, FORMAT_VERSION);
        assert!(FORMAT_VERSION >= 31);
        assert_eq!(old.sheets[0].frame_template, None);
        let mut p = Project::new("t");
        p.sheets[0].frame_template = Some("jis-a4-portrait".into());
        let text = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&text).unwrap();
        assert_eq!(back.sheets[0].frame_template.as_deref(), Some("jis-a4-portrait"));
    }

    /// A version 23 project file opens in this build and becomes the current version; its sheets get the default wire weight and still show their wire notes.
    /// 形式23のプロジェクトファイルはこのビルドで開け、現行の形式になる。シートの配線は既定の太さで、配線注記も出たままになる。
    #[test]
    fn a_version_23_file_opens_as_the_current_version() {
        let mut project = Project::new("old");
        project.format_version = 23;
        let dir = std::env::temp_dir().join(format!("madake-io-v23-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        let text = serde_json::to_string_pretty(&project).unwrap();
        assert!(!text.contains("wire_weight_mm") && !text.contains("hide_wire_notes"), "{text}");
        std::fs::write(&path, text).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        let sheet = &loaded.sheets[0];
        assert_eq!((sheet.wire_weight_mm, sheet.hide_wire_notes), (None, false));
        assert!((sheet.wire_weight_mm() - 0.35).abs() < 1e-9);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version 22 project file opens in this build and becomes the current version; its blocks keep their attributes and pins unchanged.
    /// 形式22のプロジェクトファイルはこのビルドで開け、現行の形式になる。ブロックの属性とピンはそのまま残る。
    #[test]
    fn a_version_22_file_opens_as_the_current_version() {
        let mut project = Project::new("old");
        let block = crate::block::test_block("U1", "", 50.0, 50.0, r#"{"left":[{"no":"1"},{"no":"2"}],"top":[{"no":"3"}]}"#);
        let id = block.id();
        let Entity::Symbol(original) = &block else { panic!("ブロックはシンボル") };
        let attrs = original.attrs.clone();
        let before = crate::block::block_symbol(&attrs).unwrap();
        project.sheets[0].entities.insert(id, block);
        project.format_version = 22;
        let dir = std::env::temp_dir().join(format!("madake-io-v22-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        std::fs::write(&path, serde_json::to_string_pretty(&project).unwrap()).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        let Entity::Symbol(s) = &loaded.sheets[0].entities[&id] else { panic!("ブロックが残ること") };
        assert_eq!(s.attrs, attrs);
        let after = crate::block::block_symbol(&s.attrs).unwrap();
        assert_eq!(serde_json::to_value(&after.pins).unwrap(), serde_json::to_value(&before.pins).unwrap());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version 21 project file opens in this build and becomes the current version; its blocks keep their attributes and their 5 mm pins.
    /// 形式21のプロジェクトファイルはこのビルドで開け、現行の形式になる。ブロックの属性と5mm間隔のピンはそのまま残る。
    #[test]
    fn a_version_21_file_opens_as_the_current_version() {
        let mut project = Project::new("old");
        let block = crate::block::test_block("U1", "", 50.0, 50.0, r#"{"left":[{"no":"1"},{"no":"2"}]}"#);
        let id = block.id();
        let Entity::Symbol(original) = &block else { panic!("ブロックはシンボル") };
        let attrs = original.attrs.clone();
        project.sheets[0].entities.insert(id, block);
        project.format_version = 21;
        let dir = std::env::temp_dir().join(format!("madake-io-v21-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        std::fs::write(&path, serde_json::to_string_pretty(&project).unwrap()).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        let Entity::Symbol(s) = &loaded.sheets[0].entities[&id] else { panic!("ブロックが残ること") };
        assert_eq!(s.attrs, attrs);
        assert!(!s.attrs.contains_key("block_pitch"));
        let def = crate::block::block_symbol(&s.attrs).unwrap();
        let ys: Vec<f64> = def.pins.iter().map(|p| p.at.y).collect();
        assert_eq!(ys.len(), 2);
        assert!((ys[1] - ys[0] - 5.0).abs() < 1e-9, "2本のピンは5mm離れたまま: {ys:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project with a stroke font round-trips through the file; a project without one writes no text_font key.
    /// ストロークフォントを持つプロジェクトはファイルを往復でき、持たないプロジェクトはtext_fontのキーを書かない。
    #[test]
    fn text_font_round_trips_and_is_omitted_when_unset() {
        let mut p = Project::new("p");
        assert!(!serde_json::to_string(&p).unwrap().contains("text_font"));
        p.text_font = Some(TextFont { id: "kst32b".into(), latin: Latin::Full, pen_mm: None, spacing: None, stretch: None, });
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.text_font, p.text_font);
        let half = TextFont { id: "kst32b".into(), latin: Latin::Half, pen_mm: None, spacing: None, stretch: None, };
        assert_eq!(serde_json::to_string(&half).unwrap(), "{\"id\":\"kst32b\"}");
    }

    /// A version 17 file without ports loads unchanged apart from being moved up to the current version.
    /// ポートの無い形式17のファイルは、現行版へ上がる以外そのまま開ける。
    #[test]
    fn a_version_17_file_loads_unchanged() {
        let mut project = Project::new("old");
        let block = crate::block::test_block("U1", "", 50.0, 50.0, r#"{"left":[{"no":"1","name":"A"}]}"#);
        let id = block.id();
        project.sheets[0].entities.insert(id, block);
        project.format_version = 17;
        let dir = std::env::temp_dir().join(format!("madake-io-v17-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        std::fs::write(&path, serde_json::to_string_pretty(&project).unwrap()).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        assert!(matches!(&loaded.sheets[0].entities[&id], Entity::Symbol(s) if s.symbol_id == "block"));
        assert_eq!(loaded.sheets[0].entities.len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A cable with a single-line run is saved under the entity kind "run_cable" and comes back with its run and core ends; such a file has no entity of kind "cable".
    /// 1本線の区間を持つケーブルは種類「run_cable」で保存され、読み直すと区間と芯の端が戻る。そのファイルに種類「cable」のエンティティは無い。
    #[test]
    fn a_run_cable_is_saved_as_run_cable_and_round_trips() {
        let lte = crate::cable::test_support::lte_sheet();
        let project = crate::cable::test_support::project_with(lte.sheet);
        let dir = std::env::temp_dir().join(format!("madake-io-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("r.mdkproj");
        save_project(&path, &project).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"kind\": \"run_cable\""), "{text}");
        assert!(!text.contains("\"kind\": \"cable\""), "区間のあるケーブルは cable では書かない");
        let loaded = load_project(&path).unwrap();
        let c = crate::cable::test_support::cable_of(&loaded.sheets[0], lte.cable);
        assert_eq!(c.run, vec![Point::new(80.0, 100.0), Point::new(192.5, 100.0)]);
        assert_eq!(c.cores[1].core, "D-");
        assert_eq!(c.cores[1].end_a, Some(CoreEnd::Wire { wire: lte.wires[1] }));
        assert_eq!(
            c.cores[1].end_b,
            Some(CoreEnd::Pin { part: lte.usb, pin: "2".into(), index: None, contact: None })
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A "run_cable" entry whose run is empty (for example after hand-editing the file) opens as a plain definition-line cable and is written back with the kind "cable".
    /// 区間が空の「run_cable」(ファイルを手で直したときなど) は普通の定義線ケーブルとして開き、書き戻すと種類「cable」になる。
    #[test]
    fn a_run_cable_without_a_run_opens_as_a_plain_cable() {
        let id = Uuid::new_v4();
        let json = format!(
            r#"{{"kind":"run_cable","id":"{id}","reference":"W1","core_count":2,"points":[{{"x":0.0,"y":0.0}},{{"x":10.0,"y":10.0}}]}}"#
        );
        let e: Entity = serde_json::from_str(&json).unwrap();
        let Entity::Cable(c) = &e else { panic!("ケーブル") };
        assert!(!c.is_run());
        assert_eq!(serde_json::to_value(&e).unwrap()["kind"], "cable");
    }

    /// A file saved by a newer MadakeCAD (a higher format version) is refused with a message naming both versions, instead of being opened with parts missing.
    /// 新しいMadakeCADで保存されたファイル (形式の版が大きい) は、一部が欠けたまま開くのではなく、両方の版を示す理由付きで断られる。
    #[test]
    fn a_file_from_a_newer_app_is_refused() {
        let dir = std::env::temp_dir().join(format!("madake-io-newer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("newer.mdkproj");
        std::fs::write(
            &path,
            format!(r#"{{"format_version":{},"name":"未来","sheets":[]}}"#, FORMAT_VERSION + 1),
        )
        .unwrap();
        let err = load_project(&path).unwrap_err();
        assert!(
            matches!(err, crate::CoreError::NewerFormat { found, supported }
                if found == FORMAT_VERSION + 1 && supported == FORMAT_VERSION),
            "{err}"
        );
        assert!(err.to_string().contains("update MadakeCAD"), "{err}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A cable with its definition line, core assignments, shield and length survives a save and reload unchanged.
    /// 定義線・芯線割当・シールド・長さを持つケーブルは、保存して読み直しても変わらない。
    #[test]
    fn a_cable_round_trips_through_a_saved_file() {
        let mut project = Project::new("ケーブル");
        let wire = Uuid::new_v4();
        let cable = Entity::Cable(crate::model::Cable {
            id: Uuid::new_v4(),
            reference: "W1".into(),
            part_no: "SAMPLE-CBL".into(),
            core_count: 4,
            sq: 1.25,
            points: vec![Point::new(10.0, 10.0), Point::new(20.0, 40.0)],
            cores: vec![crate::model::CableCore { core: "1".into(), color: "black".into(), wire: Some(wire), ..Default::default() }],
            shield: Some(crate::model::CableShield { grounded: true, ..Default::default() }),
            device: None,
            length_m: Some(12.5),
            run: Vec::new(),
        });
        let id = cable.id();
        project.sheets[0].entities.insert(id, cable);
        let dir = std::env::temp_dir().join(format!("madake-io-cable-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("c.mdkproj");
        save_project(&path, &project).unwrap();
        let loaded = load_project(&path).unwrap();
        let Entity::Cable(c) = &loaded.sheets[0].entities[&id] else { panic!("ケーブル") };
        assert_eq!((c.reference.as_str(), c.core_count, c.sq, c.length_m), ("W1", 4, 1.25, Some(12.5)));
        assert_eq!(c.cores[0].wire, Some(wire));
        assert_eq!(c.shield, Some(crate::model::CableShield { grounded: true, ..Default::default() }));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version-13 file, written before PLC drawing settings could be saved, opens with no saved settings.
    /// PLC図面の生成設定を保存できなかった頃 (format_version 13) のファイルは、保存なしの状態で開く。
    #[test]
    fn a_version_13_file_opens_without_saved_plc_settings() {
        let dir = std::env::temp_dir().join(format!("madake-io-v13-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("v13.mdkproj");
        std::fs::write(
            &path,
            r#"{"format_version":13,"name":"旧図面","sheets":[],"wire_parts":[],"plc_assignments":[]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).expect("読める");
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        assert!(loaded.plc_generate.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before tidy variants existed opens with every sheet an ordinary sheet (no variant mark), and is brought up to the current format version.
    /// 整えバリアントが無かった頃のプロジェクトファイルは、全シートが印のない普通のシートとして開き、現行のファイル形式へ更新される。
    #[test]
    fn an_old_project_file_opens_with_no_variant_marks() {
        let dir = std::env::temp_dir().join(format!("madake-io-variantof-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 12の頃のファイル (シートに variant_of が無い)
        std::fs::write(
            &path,
            r#"{"format_version":12,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.sheets.len(), 1);
        assert_eq!(loaded.sheets[0].variant_of, None, "印の無いシートは普通のシート");
        assert!(!loaded.sheets[0].is_variant(), "複製として扱われない");
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before the wire part-number legend block existed opens with no legend blocks at all, and is brought up to the current format version.
    /// 電線品番凡例ブロックが無かった頃のプロジェクトファイルは凡例ブロックの無い状態で開き、現行のファイル形式へ更新される。
    #[test]
    fn an_old_project_file_opens_without_any_wire_legends() {
        let dir = std::env::temp_dir().join(format!("madake-io-wirelegend-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 10の頃のファイル (電線品番凡例ブロックがまだ無い)
        std::fs::write(
            &path,
            r#"{"format_version":10,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.sheets.len(), 1);
        assert_eq!(crate::wire_legend::legends(&loaded.sheets[0]).count(), 0);
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A wire part-number legend block placed on a sheet survives a save and reload with its place unchanged.
    /// シートに置いた電線品番凡例ブロックは、置き場所を保ったまま保存して読み直せる。
    #[test]
    fn a_wire_legend_survives_a_save_and_reload() {
        let mut project = Project::new("wire-legend");
        let legend = Entity::WireLegend(WireLegend { id: Uuid::new_v4(), at: Point::new(300.0, 200.0) });
        let id = legend.id();
        project.sheets[0].entities.insert(id, legend);

        let dir = std::env::temp_dir().join(format!("madake-io-wirelegend-rt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("wire-legend.mdkproj");
        save_project(&path, &project).unwrap();
        let loaded = load_project(&path).unwrap();
        let Entity::WireLegend(back) = &loaded.sheets[0].entities[&id] else {
            panic!("電線品番凡例ブロックであること")
        };
        assert_eq!(back.at, Point::new(300.0, 200.0));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A project file saved before the project number existed opens with no project number set, so the `{project.no}` title-block bind stays blank exactly as before, and is brought up to the current format version.
    /// プロジェクト番号が無かった頃のプロジェクトファイルはプロジェクト番号が未設定として開き、表題欄バインド`{project.no}`はこれまでどおり空欄のままになる。現行のファイル形式へ更新される。
    #[test]
    fn an_old_project_file_opens_with_no_project_number() {
        let dir = std::env::temp_dir().join(format!("madake-io-projectno-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("v9.mdkproj");
        // format_version 9の頃のファイル (プロジェクトに`no`が無い)
        std::fs::write(
            &path,
            r#"{"format_version":9,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"77777777-7777-4777-8777-777777777777","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.no, None);
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A drawing saved before the annotation text height existed opens at the default 2.0mm, so its notes look exactly as before.
    /// 注記文字高が無かった頃の図面は既定の2.0mmで開くので、注記の見た目はこれまでと変わらない。
    #[test]
    fn an_old_project_file_opens_with_the_default_annotation_text_height() {
        let dir = std::env::temp_dir().join(format!("madake-io-annot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 6の頃のファイル (シートに annotation_text_mm が無い)
        std::fs::write(
            &path,
            r#"{"format_version":6,"name":"旧図面","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"88888888-8888-4888-8888-888888888888","name":"S1","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.sheets[0].annotation_text_mm, None, "設定なしとして開く");
        assert!((loaded.sheets[0].annotation_text_mm() - 2.0).abs() < 1e-9);
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The annotation text height set on a sheet is saved to the file and comes back on reload.
    /// シートに設定した注記文字高はファイルへ保存され、読み直しても残っている。
    #[test]
    fn the_annotation_text_height_survives_a_save_and_reload() {
        let mut engine = Engine::new(Project::new("annot"));
        let sheet_id = engine.project().sheets[0].id;
        engine
            .execute(crate::command::Command::SetSheetAnnotationText {
                sheet_id,
                height_mm: Some(1.4),
            })
            .unwrap();
        let dir = std::env::temp_dir().join(format!("madake-io-annot2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.mdkproj");
        save_project(&path, engine.project()).unwrap();
        assert_eq!(load_project(&path).unwrap().sheets[0].annotation_text_mm, Some(1.4));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A panel drawn before item numbers existed opens with no balloons at all: the footprints keep their place and can be numbered whenever the drawing is next tidied up.
    /// アイテム番号が無かった頃の盤図面はバルーンの無い状態で開く。フットプリントの位置はそのままで、番号はいつでも振り直せる。
    #[test]
    fn an_old_panel_file_opens_without_item_numbers() {
        let dir = std::env::temp_dir().join(format!("madake-io-item-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        // format_version 5の頃のファイル (フットプリントに item_no が無い)
        std::fs::write(
            &path,
            r#"{"format_version":5,"name":"旧盤図","wire_parts":[],"plc_assignments":[],
                "sheets":[{"id":"66666666-6666-4666-8666-666666666666","name":"P1","size":"A3",
                "orientation":"Landscape","kind":"panel","zone_cols":4,"zone_rows":6,"title_block":{},
                "entities":{"77777777-7777-4777-8777-777777777777":{"kind":"footprint",
                "id":"77777777-7777-4777-8777-777777777777","at":{"x":100.0,"y":100.0},
                "w":20.0,"h":40.0,"rotation":0,"reference":"K1","part_no":"MDK-RLY-24V"}}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        let Some(Entity::Footprint(fp)) = loaded.sheets[0].entities.values().next() else {
            panic!("フットプリントが残っていること")
        };
        assert_eq!(fp.item_no, None, "採番前として開く");
        assert_eq!(fp.reference, "K1");
        assert_eq!(loaded.format_version, FORMAT_VERSION, "現行形式へ更新される");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The frame template chosen for a project is saved to the file and comes back on reload.
    /// プロジェクトに選んだ図枠テンプレートはファイルへ保存され、読み直しても残っている。
    #[test]
    fn the_frame_template_survives_a_save_and_reload() {
        let mut engine = Engine::new(Project::new("frame"));
        engine
            .execute(crate::command::Command::SetFrameTemplate {
                frame_template: Some("jis-a4-portrait".into()),
            })
            .unwrap();
        let dir = std::env::temp_dir().join(format!("madake-io-frame2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        save_project(&path, engine.project()).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.frame_template.as_deref(), Some("jis-a4-portrait"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A format 2 file (no FreeCAD links, wires without a length source) opens with an empty link list and every wire length marked as manual.
    /// 形式2のファイル(FreeCAD対応付けが無く、配線に長さの出所が無い)は、対応付けが空で全ての配線の長さが手入力扱いとして開ける。
    #[test]
    fn a_format_2_file_opens_with_empty_mech_links_and_manual_lengths() {
        let dir = std::env::temp_dir().join(format!("madake-io-v2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("v2.mdkproj");
        std::fs::write(
            &path,
            r#"{"format_version":2,"name":"v2","wire_parts":[],"plc_assignments":[],"sheets":[{"id":"00000000-0000-0000-0000-000000000001","name":"S","size":"A3","orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},"revisions":[],"entities":{"00000000-0000-0000-0000-000000000002":{"kind":"wire","id":"00000000-0000-0000-0000-000000000002","points":[{"x":0,"y":0},{"x":10,"y":0}],"color":"red","sq":0.75,"length_m":0.5}}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert!(loaded.mech_links.is_empty());
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        let Entity::Wire(w) = loaded.sheets[0].entities.values().next().unwrap() else { panic!() };
        assert_eq!((w.length_m, w.length_source), (Some(0.5), LengthSource::Manual));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A format 3 file whose FreeCAD links have no placement opens with those links unplaced, and a link with a placement round-trips through save and load.
    /// 形式3のファイル(FreeCAD対応付けに配置が無い)は配置なしの対応付けとして開け、配置付きの対応付けは保存→読み込みで保たれる。
    #[test]
    fn a_format_3_file_opens_with_unplaced_links_and_placements_round_trip() {
        let dir = std::env::temp_dir().join(format!("madake-io-v3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("v3.mdkproj");
        std::fs::write(
            &path,
            r#"{"format_version":3,"name":"v3","sheets":[],"mech_links":[{"entity_id":"00000000-0000-0000-0000-000000000002","fcstd_path":"/p.FCStd","object_name":"Relay001","synced_at":""}]}"#,
        )
        .unwrap();
        let mut loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        assert_eq!(loaded.mech_links[0].placement, None);
        loaded.mech_links[0].placement = Some(MechPlacement { x_mm: 120.0, y_mm: 45.5, z_mm: 0.0, rotation_deg: 90.0 });
        save_project(&path, &loaded).unwrap();
        let again = load_project(&path).unwrap();
        assert_eq!(again.mech_links[0].placement, Some(MechPlacement { x_mm: 120.0, y_mm: 45.5, z_mm: 0.0, rotation_deg: 90.0 }));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A file written by the cloud build (its own format 4, with FreeCAD links and a wire length measured in FreeCAD) opens with those fields intact and is rewritten as the current merged format version.
    /// クラウド側のビルドが書いたファイル(独自の形式4。FreeCAD対応付けとFreeCAD計測の電線長を含む)は、それらの内容を保ったまま開き、統合後の現行形式で書き直される。
    #[test]
    fn a_cloud_format_4_file_keeps_its_mech_links_and_length_source() {
        let dir = std::env::temp_dir().join(format!("madake-io-cloud-v4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cloud-v4.mdkproj");
        // クラウド側が「format_version 4」として書いたファイル (ローカル側のv4とは別系統)
        std::fs::write(
            &path,
            r#"{"format_version":4,"name":"cloud","wire_parts":[],"plc_assignments":[],
                "mech_links":[{"entity_id":"00000000-0000-0000-0000-000000000002",
                "fcstd_path":"/p.FCStd","object_name":"Relay001","synced_at":"2026-09-27T00:00:00Z",
                "placement":{"x_mm":120.0,"y_mm":45.5,"z_mm":0.0,"rotation_deg":90.0}}],
                "sheets":[{"id":"00000000-0000-0000-0000-000000000001","name":"S","size":"A3",
                "orientation":"Landscape","zone_cols":4,"zone_rows":6,"title_block":{},"revisions":[],
                "entities":{"00000000-0000-0000-0000-000000000002":{"kind":"wire",
                "id":"00000000-0000-0000-0000-000000000002","points":[{"x":0.0,"y":0.0},{"x":10.0,"y":0.0}],
                "color":"red","sq":0.75,"length_m":1.25,"length_source":"freecad"}}}]}"#,
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.mech_links.len(), 1, "FreeCAD対応付けが残っていること");
        assert_eq!(loaded.mech_links[0].object_name, "Relay001");
        assert_eq!(
            loaded.mech_links[0].placement,
            Some(MechPlacement { x_mm: 120.0, y_mm: 45.5, z_mm: 0.0, rotation_deg: 90.0 })
        );
        let Some(Entity::Wire(w)) = loaded.sheets[0].entities.values().next() else {
            panic!("配線が残っていること")
        };
        assert_eq!((w.length_m, w.length_source), (Some(1.25), LengthSource::Freecad));
        assert_eq!(loaded.format_version, FORMAT_VERSION, "統合後の現行形式へ更新される");

        // 書き直したファイルも現行形式で、読み直しても中身は変わらない
        save_project(&path, &loaded).unwrap();
        let again = load_project(&path).unwrap();
        assert_eq!(again.format_version, FORMAT_VERSION);
        assert_eq!(again.mech_links, loaded.mech_links);
        std::fs::remove_dir_all(&dir).ok();
    }

    fn port_project() -> (Project, EntityId) {
        use crate::block::port_fixtures::{port_block, USB};
        let mut project = Project::new("p");
        let hub = port_block("39", 100.0, 100.0, "right", "U3", &USB);
        let id = hub.id;
        project.sheets[0].entities.insert(id, Entity::Symbol(hub));
        (project, id)
    }

    fn save_text(project: &Project, tag: &str) -> (String, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("madake-io-port-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        save_project(&path, project).unwrap();
        (std::fs::read_to_string(&path).unwrap(), path)
    }

    /// A block with port contacts is saved under the kind "port_block" and comes back as a symbol with its contacts, while the same project sent over IPC/MCP still says "symbol".
    /// ポートの接点を持つブロックは種類「port_block」で保存され、読み直すと接点付きのシンボルに戻る。同じプロジェクトを IPC・MCP で送るときは「symbol」のまま。
    #[test]
    fn a_port_block_is_saved_as_port_block() {
        let (project, id) = port_project();
        let (text, path) = save_text(&project, "kind");
        assert!(text.contains("\"kind\": \"port_block\""), "{text}");
        assert!(!text.contains("\"kind\": \"symbol\""));
        let loaded = load_project(&path).unwrap();
        let Entity::Symbol(s) = &loaded.sheets[0].entities[&id] else { panic!("シンボルに戻る") };
        assert!(crate::block::parse_block_spec(&s.attrs).unwrap().has_contacts());
        assert_eq!(serde_json::to_value(&project.sheets[0].entities[&id]).unwrap()["kind"], "symbol");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    /// A project without port contacts is written byte for byte as serde writes it (no key reordering), with plain blocks still "symbol".
    /// ポートの接点の無いプロジェクトは、serde がそのまま書いたものと1バイトも違わない (キーの並びも変わらない)。普通のブロックは「symbol」のまま。
    #[test]
    fn a_project_without_ports_is_written_unchanged() {
        let mut project = Project::new("plain");
        let block = crate::block::test_block("U1", "", 50.0, 50.0, r#"{"left":[{"no":"1","name":"A"}]}"#);
        project.sheets[0].entities.insert(block.id(), block);
        let (text, path) = save_text(&project, "plain");
        assert_eq!(text, serde_json::to_string_pretty(&project).unwrap());
        assert!(!text.contains("port_block"));
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    /// A "port_block" entry without contacts (hand-edited) opens as a plain symbol.
    /// 接点の無い「port_block」(手で直したファイル) は普通のシンボルとして開く。
    #[test]
    fn a_port_block_without_contacts_opens_as_a_symbol() {
        let id = Uuid::new_v4();
        let json = format!(r#"{{"kind":"port_block","id":"{id}","symbol_id":"block","at":{{"x":0.0,"y":0.0}},"attrs":{{"block_pins":"{{\"left\":[{{\"no\":\"1\"}}]}}"}}}}"#);
        let e: Entity = serde_json::from_str(&json).unwrap();
        assert!(matches!(&e, Entity::Symbol(s) if s.symbol_id == "block"));
        assert_eq!(serde_json::to_value(&e).unwrap()["kind"], "symbol");
    }

    /// A block whose contacts were all removed again is saved with the kind "symbol", so older builds can open the file again.
    /// 接点をすべて消したブロックは種類「symbol」で保存されるので、古いビルドでもまたそのファイルを開ける。
    #[test]
    fn a_block_whose_contacts_were_removed_is_saved_as_symbol_again() {
        let (mut project, id) = port_project();
        let Entity::Symbol(s) = project.sheets[0].entities.get_mut(&id).unwrap() else { panic!() };
        s.attrs.insert("block_pins".into(), r#"{"right":[{"no":"U3"}]}"#.into());
        let (text, path) = save_text(&project, "removed");
        assert!(text.contains("\"kind\": \"symbol\"") && !text.contains("port_block"), "{text}");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    /// Regression test (already passes): a version 18 file with a port block opens unchanged apart from being moved up to the current version.
    /// 回帰テスト (最初から通る): ポートのブロックを含む形式18のファイルは、現行版へ上がる以外そのまま開ける。
    #[test]
    fn a_version_18_file_loads_unchanged() {
        let (mut project, id) = port_project();
        project.format_version = 18;
        let (_, path) = save_text(&project, "v18");
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        let Entity::Symbol(s) = &loaded.sheets[0].entities[&id] else { panic!("シンボルに戻る") };
        assert!(crate::block::parse_block_spec(&s.attrs).unwrap().has_contacts());
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    /// A block whose pins have only connectors (no contacts) is also saved under the kind "port_block" and comes back with its connectors, IPC/MCP JSON still says "symbol", and once its connectors are removed it is saved as "symbol" again.
    /// 接点が無くコネクタだけを持つブロックも種類「port_block」で保存され、読み直すとコネクタ付きで戻り、IPC・MCP の JSON は「symbol」のまま。コネクタを消せばまた「symbol」で保存される。
    #[test]
    fn a_block_with_connectors_is_saved_as_port_block() {
        let mut project = Project::new("connector");
        let block = crate::block::test_block("39", "", 100.0, 100.0, r#"{"top":[{"no":"U1","connector":"usb_a_f"}]}"#);
        let id = block.id();
        project.sheets[0].entities.insert(id, block);
        let (text, path) = save_text(&project, "connector");
        assert!(text.contains("\"kind\": \"port_block\""), "{text}");
        let loaded = load_project(&path).unwrap();
        let Entity::Symbol(s) = &loaded.sheets[0].entities[&id] else { panic!("シンボルに戻る") };
        let spec = crate::block::parse_block_spec(&s.attrs).unwrap();
        assert!(spec.has_connectors() && !spec.has_contacts());
        assert_eq!(serde_json::to_value(&project.sheets[0].entities[&id]).unwrap()["kind"], "symbol");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();

        let Entity::Symbol(s) = project.sheets[0].entities.get_mut(&id).unwrap() else { panic!() };
        s.attrs.insert("block_pins".into(), r#"{"top":[{"no":"U1"}]}"#.into());
        let (text, path) = save_text(&project, "connector-removed");
        assert!(text.contains("\"kind\": \"symbol\"") && !text.contains("port_block"), "{text}");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    /// A version 24 project file opens in this build and becomes the current version; wires stay solid at the sheet's weight, outlines keep their weight and the text font has no fixed pen.
    /// 形式24のプロジェクトファイルはこのビルドで開け、現行の形式になる。配線は実線・シートの太さのまま、外形の太さも変わらず、書体のペンの太さは未設定になる。
    #[test]
    fn a_version_24_file_opens_as_the_current_version() {
        let mut project = Project::new("old");
        project.format_version = 24;
        let wire = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(10.0, 10.0), Point::new(30.0, 10.0)],
            color: "red".into(),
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
        let id = wire.id();
        project.sheets[0].entities.insert(id, wire);
        let dir = std::env::temp_dir().join(format!("madake-io-v24-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.mdkproj");
        let text = serde_json::to_string_pretty(&project).unwrap();
        for key in ["dashed", "weight_mm", "symbol_weight_mm", "vivid_wire_colors", "pen_mm", "arrow_end"] {
            assert!(!text.contains(key), "未設定の {key} が書き出されている");
        }
        std::fs::write(&path, text).unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        let sheet = &loaded.sheets[0];
        let Entity::Wire(w) = &sheet.entities[&id] else { panic!("配線が残ること") };
        assert_eq!((w.dashed, w.weight_mm), (false, None));
        assert!((sheet.weight_of(w) - 0.35).abs() < 1e-9 && (sheet.symbol_weight_mm() - 0.3).abs() < 1e-9);
        assert!(!sheet.vivid_wire_colors);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A version 26 project file opens as version 27 with no study cases, and study cases survive save and load.
    /// 版 26 のプロジェクトは計算ケースなしの版 27 として開き、計算ケースは保存して開き直しても残る。
    #[test]
    fn sim_cases_load_from_old_files_and_round_trip() {
        let mut p = Project::new("t");
        p.format_version = 26;
        let mut text = serde_json::to_value(&p).unwrap();
        text.as_object_mut().unwrap().remove("sim_cases");
        let mut old: Project = serde_json::from_value(text).unwrap();
        migrate(&mut old).unwrap();
        assert_eq!(old.format_version, FORMAT_VERSION);
        assert!(old.sim_cases.is_empty());
        let mut p = Project::new("t");
        p.sim_cases.push(SimCase {
            id: Uuid::new_v4(),
            name: "Short".into(),
            open_switches: vec![],
            overrides: Default::default(),
            faults: vec![
                SimFault::Short { target: FaultTarget::Pin { entity_id: Uuid::new_v4(), pin: "2".into() } },
                SimFault::Open { wire_id: Uuid::new_v4() },
            ],
            operated: vec![],
        });
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.sim_cases, p.sim_cases);
        assert!(!serde_json::to_string(&Project::new("t")).unwrap().contains("sim_cases"));
    }

    /// A version 31 project file, whose study cases have no operated devices, opens as the current version with an empty list; the operated devices arrived in version 32.
    /// 形式31のプロジェクトファイルは、計算ケースに操作する機器がなく、空の一覧を持つ現行の形式として開きます。操作する機器は形式32で加わりました。
    #[test]
    fn a_version_31_study_case_loads_without_operated_devices() {
        let dir = std::env::temp_dir().join(format!("madake-io-v31-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.mdkproj");
        std::fs::write(
            &path,
            format!(r#"{{"format_version":31,"name":"旧","sheets":[],"wire_parts":[],"sim_cases":[{{"id":"{}","name":"A"}}]}}"#, Uuid::new_v4()),
        )
        .unwrap();
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.format_version, FORMAT_VERSION);
        assert!(FORMAT_VERSION >= 32);
        assert!(loaded.sim_cases[0].operated.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The devices a study case operates survive save and load.
    /// 計算ケースの操作する機器は、保存して開き直しても残ります。
    #[test]
    fn operated_devices_of_a_study_case_round_trip() {
        let dir = std::env::temp_dir().join(format!("madake-io-operated-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("case.mdkproj");
        let mut project = Project::new("t");
        project.sim_cases.push(SimCase {
            id: Uuid::new_v4(),
            name: "A".into(),
            open_switches: vec![],
            overrides: Default::default(),
            faults: vec![],
            operated: vec!["K1".into()],
        });
        save_project(&path, &project).unwrap();
        assert_eq!(load_project(&path).unwrap().sim_cases, project.sim_cases);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A file from before panel sheets had a scale opens with every sheet at 1:1.
    /// 盤レイアウトの尺度が無かった頃のファイルは、全てのシートが1:1で開く。
    #[test]
    fn a_project_without_a_scale_opens_at_one_to_one() {
        let mut old = crate::model::Project::new("old");
        old.format_version = 33;
        old.sheets[0].kind = crate::model::SheetKind::Panel;
        let json = serde_json::to_string(&old).unwrap();
        assert!(!json.contains("\"scale\":1"));
        let mut loaded: crate::model::Project = serde_json::from_str(&json).unwrap();
        migrate(&mut loaded).unwrap();
        assert_eq!(loaded.format_version, crate::model::FORMAT_VERSION);
        assert_eq!(loaded.sheets[0].scale_factor(), 1.0);
    }
}
