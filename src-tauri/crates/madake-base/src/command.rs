use serde::{Deserialize, Serialize};

use std::sync::Arc;
use crate::model::*;
use crate::wire_no::RenumberMode;
use crate::{CoreError, Result};

fn default_follow_wires() -> bool {
    true
}

/// シリアライズ可能な編集コマンド。UI(Tauri IPC)とAI(MCP)の両方がこれを発行する。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    AddSheet {
        /// 追加するシートのid。省くとエンジンが決め、決めた値を履歴に残す。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<SheetId>,
        name: String,
        size: PaperSize,
        orientation: Orientation,
        /// シート種別 (省略時は回路図)。盤レイアウトシートは`"panel"`。
        #[serde(default)]
        kind: SheetKind,
    },
    RemoveSheet {
        sheet_id: SheetId,
    },
    /// 位置(index)を指定して**組み立て済みのシートを丸ごと挿入する**。
    /// 削除の逆操作(復元)であると同時に、生成した図面ページ(PLC I/O図面など)を
    /// 1コマンドで入れる口でもある(エンティティ込みで入るのでundo一発で消える)。
    RestoreSheet {
        index: usize,
        sheet: Box<Sheet>,
    },
    RenameSheet {
        sheet_id: SheetId,
        name: String,
    },
    /// シートの並べ替え。`index`は移動後の位置 (末尾を超える値は末尾)。
    MoveSheet {
        sheet_id: SheetId,
        index: usize,
    },
    /// シートを複製して元のすぐ後ろへ入れる。参照記号・内部のネットラベルはマクロ挿入と同じ規則で
    /// 付け替え、線番は消す。`name`を省くと「元の名前 (2)」(使用中なら次の番号)。
    DuplicateSheet {
        sheet_id: SheetId,
        #[serde(default)]
        name: Option<String>,
    },
    SetTitleBlock {
        sheet_id: SheetId,
        title_block: TitleBlock,
    },
    SetRevisions {
        sheet_id: SheetId,
        revisions: Vec<Revision>,
    },
    /// シートの注記文字高 (mm) の設定 (G20)。配線注記・線番・ネットタグの大きさが変わる。
    /// `height_mm`がnullなら既定 ([`crate::model::DEFAULT_ANNOTATION_TEXT_MM`]) に戻す。
    /// 範囲は [`crate::model::MIN_ANNOTATION_TEXT_MM`]〜[`crate::model::MAX_ANNOTATION_TEXT_MM`]。
    SetSheetAnnotationText {
        sheet_id: SheetId,
        #[serde(default)]
        height_mm: Option<f64>,
    },
    /// シートの配線の描き方の設定。`weight_mm` は配線の線の太さ (nullなら既定の
    /// [`crate::model::DEFAULT_WIRE_WEIGHT_MM`]、範囲は [`crate::model::MIN_WIRE_WEIGHT_MM`]〜
    /// [`crate::model::MAX_WIRE_WEIGHT_MM`])。`hide_notes` が true なら配線注記 (線径・色名・長さ) を描かない。
    /// `symbol_weight_mm` はシンボル・ブロックの外形の線の太さ (nullなら既定の
    /// [`crate::model::DEFAULT_SYMBOL_WEIGHT_MM`]、範囲は配線と同じ)。`vivid_colors` が true なら配線を鮮やかな色で描く。
    /// 4つの値は必ず一緒に設定する (省いた値は既定へ戻る)。
    SetSheetWireStyle {
        sheet_id: SheetId,
        #[serde(default)]
        weight_mm: Option<f64>,
        #[serde(default)]
        hide_notes: bool,
        #[serde(default)]
        symbol_weight_mm: Option<f64>,
        #[serde(default)]
        vivid_colors: bool,
        /// true なら線番 (配線のネット名・番号の文字) を描かない。
        #[serde(default)]
        hide_numbers: bool,
    },
    /// シートのタグの行き先の書き方 ([`crate::model::XrefStyle`])。`zone` はゾーン住所を旗の外へ、
    /// `sheet_name` は行き先のシート名を旗の中へ書く。`none` はこのシートに自動の相互参照を描かない。
    SetSheetXrefStyle {
        sheet_id: SheetId,
        style: crate::model::XrefStyle,
    },
    /// 1枚のシートだけの図枠テンプレート ([`crate::model::Sheet::frame_template`])。`null` でプロジェクトの
    /// 図枠に従う状態へ戻す。逆コマンドは前の指定。
    SetSheetFrameTemplate {
        sheet_id: SheetId,
        #[serde(default)]
        frame_template: Option<String>,
    },
    /// シートの用紙サイズ・向き (盤レイアウトシートは尺度も) の変更 (G15)。`scale`は尺度 1:S の S
    /// ([`crate::model::SHEET_SCALES`])。省略すれば変えない。回路図シートに指定するとエラー。既存エンティティの座標はそのまま
    /// (動かない・消えない)。ゾーン分割 (`zone_cols`/`zone_rows`) も**変えない**
    /// (シートが正。図枠テンプレートの差し替えと同じで、クロスリファレンスの
    /// ゾーン住所を用紙変更で書き換えないため)。逆コマンドはサイズと向きだけを元へ戻す。
    /// 新しい用紙の外に出たエンティティはERC警告 (`erc.outside_paper`) で報告する
    /// (このコマンドでは検出しない。検証は読み取り専用で行う)。
    SetSheetPaper {
        sheet_id: SheetId,
        size: PaperSize,
        orientation: Orientation,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scale: Option<u32>,
    },
    AddEntity {
        sheet_id: SheetId,
        entity: Entity,
    },
    /// 盤のフットプリントを揃える (M4 §8。基準=`ids`の先頭)。上下方向の揃えでは、DINレールに
    /// 乗っている部品は動かさない (レールから外さない)。逆コマンドは動かす前の位置へ戻す。
    AlignFootprints {
        sheet_id: SheetId,
        ids: Vec<EntityId>,
        mode: crate::panel::AlignMode,
    },
    /// 盤のフットプリントを等間隔に並べる (M4 §8)。`pitch`を指定すれば先頭からその中心間隔で、
    /// 省略すれば両端の部品はそのままに間を等分する。上下方向ではレールに乗った部品は動かさない。
    DistributeFootprints {
        sheet_id: SheetId,
        ids: Vec<EntityId>,
        axis: crate::model::DimAxis,
        #[serde(default)]
        pitch: Option<f64>,
    },
    /// 多芯ケーブルを置く (M4 §5)。定義線 (`cable.points`) が横切った配線を、始点に近い順に
    /// 芯 "1", "2", … として割り当てる (芯の色=配線の線色)。`cable.cores`は無視して作り直す。
    /// `core_count`が0なら横切った本数 (最低1) にする。逆コマンドは削除。
    AddCable {
        sheet_id: SheetId,
        cable: crate::model::Cable,
    },
    /// idで既存エンティティを完全置換。
    UpdateEntity {
        sheet_id: SheetId,
        entity: Entity,
    },
    DeleteEntities {
        sheet_id: SheetId,
        ids: Vec<EntityId>,
    },
    /// 指定した要素だけを平行移動する (接続している配線は付いてこない)。
    /// 部品の配線を追従させるのは [`Command::TransformEntities`]。
    MoveEntities {
        sheet_id: SheetId,
        ids: Vec<EntityId>,
        dx: f64,
        dy: f64,
    },
    /// 平行移動 (`MoveEntities`) の逆コマンド (元に戻す・巻き戻しの内部用。編集には使わない)。
    ///
    /// undo/redoでは`old`をそのまま戻す (足して引くと座標の端数が残ることがあるため)。巻き戻しでは、
    /// 後から行った編集を消さないように、いまの要素を`(dx, dy)`だけ動かす。無い要素は飛ばす。
    RestoreMoved {
        sheet_id: SheetId,
        dx: f64,
        dy: f64,
        old: Vec<Entity>,
    },
    /// 要素の移動・90度回転・反転。部品を動かすと、ピンにつながった配線が追従する
    /// ([`crate::transform`])。無いidは拒否する。元に戻す1回で全体が戻る。
    TransformEntities {
        sheet_id: SheetId,
        ids: Vec<EntityId>,
        transform: crate::transform::Transform,
        /// 配線を追従させるか (省略時はtrue)。
        #[serde(default = "default_follow_wires")]
        follow_wires: bool,
    },
    SetWireParts {
        wire_parts: Vec<WirePart>,
    },
    /// PLC I/O割付表の置換 (プロジェクト単位)。逆コマンドは置換前のリスト。
    SetPlcAssignments {
        assignments: Vec<PlcAssignment>,
    },
    /// PLC I/O図面の生成設定をプロジェクトに保存する (`None`で保存を消す)。生成ダイアログの
    /// 「この設定をプロジェクトに保存」。逆コマンドは保存前の設定。
    SetPlcSheetOptions {
        #[serde(default)]
        options: Option<crate::plc::PlcSheetOptions>,
    },
    /// シミュレーションの計算ケースを足す・置き換える (同じ id があれば置き換え)。名前は空・重複不可。
    /// 逆コマンドは置き換え前のケース、新規なら RemoveSimCase。`at` は削除を戻すときの挿入位置。
    SetSimCase {
        case: crate::model::SimCase,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<usize>,
    },
    /// 機器の電気特性を書き換える。値は数か、単位つきの文字 ("500mA")。null はその項目の入力値を消し、
    /// 部品DBの値に戻す。同じ項目を指す属性はシンボルから取り除く。逆コマンドは元の値と属性。
    SetDeviceElectrical {
        id: crate::device::DeviceId,
        values: std::collections::BTreeMap<crate::electrical::Field, Option<crate::electrical::RatingValue>>,
    },
    /// プロジェクトの電気の設定を差し替える。逆コマンドは元の設定。
    SetElectricalSettings { settings: crate::electrical::ElectricalSettings },
    /// ネットラベルかネット名の印に、電位を指定する ([`crate::potential`])。null は指定を消す。逆コマンドは元の内容。
    SetPotential {
        sheet_id: SheetId,
        id: EntityId,
        #[serde(default)]
        potential: Option<crate::potential::PotentialDef>,
    },
    /// 計算ケースを消す。逆コマンドは消したケースを同じ位置へ戻す SetSimCase。
    RemoveSimCase { id: uuid::Uuid },
    /// 図枠テンプレートの差し替え (プロジェクト単位。M4仕様 §9)。全シートの図枠・
    /// 表題欄・改訂欄が一括で変わる。nullで既定 (`jis-a3`) へ戻す。
    /// 逆コマンドは差し替え前のid。
    SetFrameTemplate {
        #[serde(default)]
        frame_template: Option<String>,
    },
    /// 図面の文字の書体を選ぶ (プロジェクト単位)。nullでシステムの書体へ戻す。同梱していない
    /// フォントのidは拒否する。逆コマンドは変更前の設定。
    SetTextFont {
        #[serde(default)]
        text_font: Option<crate::model::TextFont>,
    },
    /// 線番のネット単位自動採番。sheet_id省略時はプロジェクトの全シートが対象。
    RenumberWires {
        #[serde(default)]
        sheet_id: Option<SheetId>,
        mode: RenumberMode,
        /// 開始番号。省略 (0) は線番の書式の開始番号。
        #[serde(default)]
        start: u32,
        /// このコマンドに限って確定する線番 (配線の確定の印に加えて扱う)。
        #[serde(default)]
        fixed: Vec<String>,
        /// 指定すると、この配線があるネットだけを採番する (空は対象のシート全体)。
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        wires: Vec<EntityId>,
    },
    /// 線番を付ける。`anchors` の配線があるネット (ラベルでつながるシートと端子台の渡りを含む) の
    /// 配線すべてが、1つの線番を指す。`text` が空なら線番を消す。`state` を省くと手動。
    /// ほかのネットで使っている文字は、`allow_duplicate` が無ければ断る。
    /// 確定した線番の変更と削除は、`change_issued` が無ければ断る。
    SetWireNumber {
        anchors: Vec<EntityId>,
        text: String,
        #[serde(default)]
        state: Option<crate::wire_number::WireNumberState>,
        #[serde(default)]
        allow_duplicate: bool,
        #[serde(default)]
        change_issued: bool,
    },
    /// 選んだ線番 (線番の表のid) の状態を変える。`issued` は確定で、どの採番でも変わらない。
    SetWireNumberState {
        ids: Vec<crate::wire_number::WireNumberId>,
        state: crate::wire_number::WireNumberState,
    },
    /// 線番の書式を入れ替える。付いている線番は変えない。
    SetWireNumbering { rule: crate::numbering_rule::NumberingRule },
    /// 線番の表と配線の番号の項目を、控えた値に書き戻す (元に戻す・やり直しの内部用)。
    RestoreWireNumbers {
        numbers: Vec<crate::wire_number::WireNumberSlot>,
        wires: Vec<crate::wire_number::WireNumberFields>,
    },
    /// 線番の直接指定 (個別編集・自動採番の逆コマンド)。numberがnullなら線番を消す。
    SetWireNumbers {
        sheet_id: SheetId,
        numbers: Vec<WireNumber>,
    },
    /// 盤レイアウトシートのアイテム番号 (バルーン) の自動採番 (M4仕様 §8)。
    /// そのシートのフットプリントへ読み順 ([`crate::panel::item_order`]) で 1..N を振る。
    /// 逆コマンドは採番前の番号 (`SetPanelItemNumbers`)。
    RenumberPanelItems {
        sheet_id: SheetId,
    },
    /// アイテム番号の直接指定 (自動採番の逆コマンド・個別編集)。
    /// item_noがnullなら番号を消す (バルーンも消える)。
    SetPanelItemNumbers {
        sheet_id: SheetId,
        numbers: Vec<PanelItemNumber>,
    },
    /// 端子台1台の端子番号の自動採番 (spec §1.1)。ピン順に開始番号・増分・接頭辞で
    /// 振り直す (`attrs["terminal_numbers"]`)。多段端子台は段記号を保って極だけ採番する
    /// (`11a`,`11b`,…)。同じコマンドでジャンパ・ピングループ・
    /// 付属品の位置・内外の入れ替えの端子番号も新しい番号へ書き換える。逆コマンドは`RestoreTerminalAttrs`。
    RenumberTerminals {
        sheet_id: SheetId,
        entity_id: EntityId,
        #[serde(default = "crate::terminal_chart::default_terminal_start")]
        start: u32,
        #[serde(default = "crate::terminal_chart::default_terminal_step")]
        step: u32,
        #[serde(default)]
        prefix: String,
    },
    /// 端子台1台の端子番号の直接指定 (個別編集)。逆コマンドは`RestoreTerminalAttrs`。
    /// `numbers`はピン順 ([`crate::terminal_chart::terminal_numbers_of`]と同じ並び) のラベル。
    /// 個数がピン数と合わない・重複がある・空要素があれば図面を変えずにエラーにする。
    /// `None`ならシンボル定義の既定 (`1`,`2`,…) へ戻す。`RenumberTerminals`と同様、
    /// `attrs["jumpers"]`・`attrs["pin_groups"]`の端子番号も同じコマンドで書き換える。
    SetTerminalNumbers {
        sheet_id: SheetId,
        entity_id: EntityId,
        #[serde(default)]
        numbers: Option<Vec<String>>,
    },
    /// 端子台1台の段数を変える (spec §1.1「多段端子の生成・解除」、Task 3)。
    /// `symbol_id`を`terminal_block_{n}p` <-> `terminal_block_{n}p_{levels}l`へ書き換える
    /// ([`crate::terminal_chart::multilevel_id`]。極数は今のidから読み取る)。同じコマンドで
    /// `attrs["terminal_numbers"]`・`attrs["jumpers"]`・`attrs["pin_groups"]`の段記号も
    /// 新しい段数へ追従させる (段を増やすときは極ごとに段a相当のラベルを土台に段記号を
    /// 付け足す。段を減らすときは残る段のラベルだけにする)。
    ///
    /// `levels`が1〜3の範囲外、`entity_id`が端子台でない、または段を減らして**消える段に
    /// 結線・ジャンパ・ピングループ・付属品・内外の入れ替えの指定が残っている**場合は、図面を
    /// 一切変えずにエラーを返す。逆コマンドは`RestoreTerminalAttrs`。
    SetTerminalLevels {
        sheet_id: SheetId,
        entity_id: EntityId,
        levels: usize,
    },
    /// 端子番号の変更 (`RenumberTerminals`/`SetTerminalNumbers`) と段数の変更 (`SetTerminalLevels`) の
    /// 逆コマンド (元に戻す・巻き戻しの内部用。編集には使わない)。`left`は変更の直後、`old`は変更前の状態。
    ///
    /// 端子番号と、`left`から変わっていない指定は`old`の値へ1文字も変えずに戻す (無かったものは消す)。
    /// 変更の後に編集された指定は消さず、同じ端子を指すように端子番号だけを書き換える。配置座標などほかの欄には
    /// 触れない (段数を戻すときだけ、段aの端子がその場に留まるように`at`をずらす)。変更の後に種類や極数が
    /// 変わっていれば、図面を変えずにエラーを返す。
    RestoreTerminalAttrs {
        sheet_id: SheetId,
        entity_id: EntityId,
        left: TerminalBlockState,
        old: TerminalBlockState,
    },
    /// 端子台1台に予備端子を挿入する (spec §1.1「予備端子の挿入」、Task 4)。物理的には
    /// シンボルの**末尾**に`count`極を足す (多段なら1極につき段数ぶんの端子。
    /// [`crate::terminal_chart::insert_spare_terminals`])。**番号だけ**が`after`
    /// (表示ラベル。`None`なら末尾) の直後に挿入されたように振られる。既存の極は`at`の
    /// 平行移動でシート上の座標に留まるので ([`crate::symbol::pole_origin_shift`])、
    /// 極数が増えても結線は外れない。位置は**チャートに出る順**で数えるので、挿入済みの
    /// 端子台へもう1つ挿入しても見た目どおりの位置に入る。
    ///
    /// `count`が0、極数の上限[`crate::symbol::DYNAMIC_PIN_MAX`]を超える、`entity_id`が
    /// 端子台でない、`after`が今の端子番号のどれとも一致しない、番号を決められない、または
    /// 出来上がる番号が重複する場合は図面を一切変えずにエラーを返す。逆コマンドは挿入前の
    /// インスタンスへ戻す`UpdateEntity` (symbol_id・terminal_numbers・atが1回のundoで
    /// そろって戻る)。
    InsertSpareTerminals {
        sheet_id: SheetId,
        entity_id: EntityId,
        #[serde(default)]
        after: Option<String>,
        count: usize,
        /// 番号の扱い (デザイン`eTFE5`の「番号の扱い」ラジオ)。`true`=詰める
        /// (`after`より後ろの端子の番号を繰り下げて番号を連続させる)、`false`=空ける
        /// (既存の番号は変えず、予備が空き番号を取る。空きが無ければ拒否)。
        /// 省略時は`true` (繰り下げ。このコマンドが最初から持っていた挙動)。
        #[serde(default = "crate::terminal_chart::default_renumber_following")]
        renumber_following: bool,
    },
    /// プロジェクト名・番号と、全シート共通の表題欄の供給元となる項目の一括設定 (G16)。
    /// 各欄は省略 (キーごと書かない) すれば変更しない。`name`/`no`はプロジェクト単位、
    /// `company`/`title`は**全シートの表題欄**へ同じ値を書く。`drawing_no`は、図番が空のシートと
    /// 共通の図番 (最も多くのシートが使う図番) のシートにだけ書き、独自の図番のシートは残す
    /// (1コマンドでundo一発)。表題欄はシートごとに異なる値を持てるので、逆コマンドは
    /// シートごとの元の値を個別に復元する。
    SetProjectMeta {
        #[serde(default)]
        name: Option<String>,
        /// プロジェクト番号 ([`crate::model::Project::no`]) は**3状態**:
        /// キーを書かなければ変更しない / `null`なら未設定へ戻す (番号を消す) /
        /// 文字列ならその値にする。逆コマンドも同じ3状態で元の状態を正確に復元する。
        #[serde(
            default,
            deserialize_with = "double_option",
            skip_serializing_if = "Option::is_none"
        )]
        #[schemars(with = "Option<String>")]
        no: Option<Option<String>>,
        #[serde(default)]
        company: Option<String>,
        #[serde(default)]
        drawing_no: Option<String>,
        #[serde(default)]
        title: Option<String>,
    },
    /// 参照記号の形式 (参照記号だけ / 機能と位置を付ける) と、新しい部品の接頭文字を設定する。形式を変えると、
    /// すべてのシンボルの参照記号と、盤の部品、PLC割付、嵌合相手、計算ケースの指定が変わる。参照記号だけでは
    /// 区別できないデバイスがある間は「参照記号だけ」に変更できない。`prefix_set`を省くと変えない。
    SetTagStyle {
        style: crate::device::TagStyle,
        #[serde(default)]
        prefix_set: Option<crate::device::PrefixSet>,
    },
    /// FreeCADオブジェクトとの対応付けを登録・更新する (entity_idがキー。M5-2)。
    SetMechLink {
        link: MechLink,
    },
    /// FreeCADオブジェクトとの対応付けを外す。
    RemoveMechLink {
        entity_id: EntityId,
    },
    /// 外した対応付けを一覧の元の位置へ戻す (対応付けを外す操作の逆コマンド)。`index`は戻す位置で、
    /// 末尾を超える値は末尾。同じ要素の対応付けがすでにあれば断る (更新は`SetMechLink`)。
    /// 逆コマンドは`RemoveMechLink`。
    RestoreMechLink {
        link: MechLink,
        index: usize,
    },
    /// 機器の機能の一覧 (端子番号) を手で指定する。`functions`が空なら部品・接点構成から作る一覧に戻す。
    /// 鍵の重なる一覧と、使っている機能を取り除く一覧は断る。
    SetDeviceFunctions {
        id: crate::device::DeviceId,
        functions: Vec<crate::device::Function>,
    },
    /// シンボルを機器の機能 (接点の極など) へ置く。`function`がnullなら外す (編集の終わりに空いた機能が入る)。
    /// ほかのシンボルが使っている機能と、種類の合わない機能は断る。
    PlaceFunction {
        sheet_id: SheetId,
        entity_id: EntityId,
        function: Option<String>,
    },
    /// 端子台の端子番号を置き換える ([`crate::strip`])。`id`は端子台の機器。
    SetStripTerminals {
        id: crate::device::DeviceId,
        terminals: Vec<crate::strip::StripTerminal>,
    },
    /// 端子台のジャンパを置き換える。端子は鍵 (極の番号と段記号) で指す。
    SetStripJumpers {
        id: crate::device::DeviceId,
        jumpers: Vec<crate::strip::StripJumper>,
    },
    /// 端子台の付属品を置き換える。
    SetStripAccessories {
        id: crate::device::DeviceId,
        accessories: Vec<crate::strip::StripAccessory>,
    },
    /// ケーブルの芯の表を置き換える ([`crate::cable_device`])。`cable`はケーブルのデバイスか、ケーブルの図の
    /// id。`cores`が空なら、図の芯を集めた表に戻す。
    SetCableCores {
        cable: uuid::Uuid,
        cores: Vec<crate::cable_device::CoreDef>,
    },
    /// 1本線のケーブルの芯の行き先を設定する。両端を省くと芯を空きにする。端は、ほかのシートの部品の
    /// ピンでもよい。
    AssignCore {
        cable: crate::device::DeviceId,
        core: String,
        #[serde(default)]
        end_a: Option<crate::model::CoreEnd>,
        #[serde(default)]
        end_b: Option<crate::model::CoreEnd>,
    },
    /// 端子台のシンボル1つを2つに分ける ([`crate::strip_split`])。`poles`は新しいシンボルに描く端子の
    /// 極の番号 (例 "5-8"、"1-4,9")。番号・ジャンパ・付属品は変わらない。配線は図面に残る。
    SplitStripSymbol {
        sheet_id: SheetId,
        entity_id: EntityId,
        poles: String,
        to_sheet_id: SheetId,
        at: crate::geometry::Point,
    },
    /// 端子台の内部側の向きと、内外を入れ替える端子を置き換える。
    SetStripSides {
        id: crate::device::DeviceId,
        sides: crate::strip::StripSides,
    },
    /// 機器の参照記号・部品・説明・属性・番号の確定を変える。指定しない項目は変えない。参照記号を変えると、
    /// 機器のすべてのシンボル、盤の部品、PLC割付、嵌合相手、計算ケースも合わせる。ほかの機器が使う
    /// 参照記号は断る。
    UpdateDevice {
        id: crate::device::DeviceId,
        #[serde(default)]
        tag: Option<crate::device::DeviceTag>,
        #[serde(default)]
        parts: Option<Vec<crate::device::DevicePart>>,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        attrs: Option<std::collections::BTreeMap<String, String>>,
        #[serde(default)]
        tag_fixed: Option<bool>,
    },
    /// 参照記号を接頭文字ごとに振り直す (確定した参照記号は変えない)。`overrides`は個別に指定する参照記号。
    RenumberDevices {
        #[serde(default)]
        scope: crate::device_edit::RenumberScope,
        #[serde(default = "default_start")]
        start: u32,
        #[serde(default)]
        overrides: std::collections::BTreeMap<crate::device::DeviceId, String>,
    },
    /// このシンボルだけを`reference`の機器へ移す (無ければ新しい機器)。空いた接点の無い機器は断る。
    /// `aspects`は移る先の機能と位置。省くと同じ機能と位置の機器を優先し、1台に決まらなければ断る。
    MoveToDevice {
        sheet_id: SheetId,
        entity_id: EntityId,
        reference: String,
        #[serde(default)]
        aspects: Option<crate::device::TagAspects>,
    },
    /// 参照記号の変更で書き換えた内容を戻す (元に戻す・巻き戻しの内部用。編集には使えない)。
    RestoreTags {
        #[serde(default)]
        devices: Vec<crate::device::Device>,
        #[serde(default)]
        texts: Vec<crate::device_edit::TagText>,
    },
    /// 機器表を元の内容へ戻す (元に戻す・巻き戻しの内部用。編集には使えない)。`devices`は書き戻す機器、
    /// `remove`は取り除く機器。巻き戻しでは、後の編集を残すために、無い機器を足すことだけをする
    /// (使われなくなった機器は戻し終えてから片づける)。`links`はこの編集で触らなかったシンボルの、
    /// 機器のまとめ直しで変わった指し先。
    RestoreDevices {
        #[serde(default)]
        devices: Vec<crate::device::Device>,
        #[serde(default)]
        remove: Vec<crate::device::DeviceId>,
        #[serde(default)]
        links: Vec<crate::device::DeviceLink>,
    },
    /// 配線の長さをまとめて書き換える (FreeCADの経路計測の書き戻し。出所も一緒に記録)。
    /// 逆コマンドは書き換え前の長さと出所。
    SetWireLengths {
        sheet_id: SheetId,
        lengths: Vec<WireLength>,
    },
    /// 接続ごとの長さと端末処理を記録する・消す ([`crate::connection_data`])。接続の無い端子の組は断る
    /// (`skip_missing`ならその件だけ飛ばす)。配線1本まるごとの接続の長さは、配線にも書く。
    SetConnectionData {
        entries: Vec<crate::connection_data::ConnectionDataChange>,
        #[serde(default)]
        skip_missing: bool,
    },
    /// 接続の長さだけを書き込む (FreeCADの経路計測の書き戻し)。端末処理は残す。
    SetConnectionLengths {
        lengths: Vec<crate::connection_data::ConnectionLength>,
    },
    /// 接続がないデータを削除する。
    PruneConnectionData {},
    /// ネットの接続順を指定する ([`crate::net_sequence`])。`ends`は同じネットの端子を1回ずつ並べる。端子は
    /// `get_connections`の鍵と同じ形。図面に描いた事実と食い違う順は断る。
    SetNetSequence {
        ends: Vec<crate::connection_data::EndRef>,
        /// 指定できない順は何もしない (貼り付け)。
        #[serde(default)]
        skip_unfit: bool,
    },
    /// `ends`のどれかの端子を指す接続順を削除し、図面の順に戻す。
    RemoveNetSequence { ends: Vec<crate::connection_data::EndRef> },
    /// 接続順の指定をまるごと書き戻す (元に戻すためのコマンド)。
    RestoreNetSequences { sequences: Vec<crate::net_sequence::NetSequence> },
    /// 端末処理のルールを置き換える。
    SetTerminationRules {
        rules: Vec<crate::connection_data::TerminationRule>,
    },
}

/// 端子台1台の種類と、端子番号・端子番号を指す指定の値 (`restore_terminal_attrs` コマンドの要素)。
/// `attrs`に無いキーは、端子台にもその属性が無いことを表す。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TerminalBlockState {
    pub symbol_id: String,
    #[serde(default)]
    pub attrs: std::collections::BTreeMap<String, String>,
    /// 配置座標。undo/redoで段数を戻すときに、計算し直さずにこの値へ戻す。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<crate::geometry::Point>,
}

impl TerminalBlockState {
    fn of(inst: &SymbolInstance) -> Self {
        let keys = std::iter::once(crate::terminal_chart::TERMINAL_NUMBERS_ATTR).chain(TERMINAL_LABEL_ATTRS);
        Self {
            symbol_id: inst.symbol_id.clone(),
            at: Some(inst.at),
            attrs: keys.filter_map(|k| inst.attrs.get(k).map(|v| (k.to_string(), v.clone()))).collect(),
        }
    }
}

/// 端子番号を指している指定の属性 ([`follow_terminal_labels`] が書き換えるもの)。
const TERMINAL_LABEL_ATTRS: [&str; 4] = [
    "jumpers",
    crate::pin_groups::PIN_GROUPS_ATTR,
    crate::terminal_chart::ACCESSORIES_ATTR,
    crate::terminal_chart::SWAPPED_ATTR,
];

/// 1本の配線の長さと出所 (`set_wire_lengths` コマンドの要素)。length_mがnullなら長さを消す。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireLength {
    pub wire_id: EntityId,
    #[serde(default)]
    pub length_m: Option<f64>,
    #[serde(default)]
    pub source: LengthSource,
}

/// 「キーが無い」と「`null`」を区別して読む (`Option<Option<T>>`)。serdeの既定では
/// どちらも`None`になってしまうので、**変更しない**と**未設定へ戻す**を区別する欄に使う。
fn double_option<'de, T, D>(de: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(de).map(Some)
}

/// エンジンからフロントエンドへ通知する差分。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Patch {
    /// 単調増加のドキュメント世代番号。
    pub revision: u64,
    pub ops: Vec<PatchOp>,
    /// 古い形式のファイルを開いたときの、変換の知らせ (印字する番号が変わったなど)。開いた操作の結果だけに
    /// 添え、画面への配信には入れない。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<crate::lang::Text>,
    /// 古い形式のファイルを新しい形式に変換して開いたときの内訳。`notes`と同じく開いた操作の結果だけに添える。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversion: Option<crate::conversion::Conversion>,
    /// 線番の採番が、付いていた番号を変えたか、選んだシートのほかにも書いたときの内訳。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renumbered: Option<RenumberReport>,
}

/// 採番 ([`Command::RenumberWires`]) が利用者に知らせること。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RenumberReport {
    /// 付いていた番号のうち変わったもの (前の番号と新しい番号の組。前の番号の順、重複なし)。
    pub changed: Vec<NumberChange>,
    /// 1枚のシートを採番したときに、同じネットの続きとして番号を書いたほかのシートの名前。
    pub other_sheets: Vec<String>,
}

/// 変わった線番1件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NumberChange {
    pub old: String,
    pub new: String,
}

impl RenumberReport {
    /// 接続ごとの採番で変わった番号の組を足す。
    fn changes(&mut self, changed: Vec<(String, String)>) {
        for (old, new) in changed {
            let change = NumberChange { old, new };
            if !self.changed.contains(&change) {
                self.changed.push(change);
            }
        }
        self.sort();
    }

    fn sort(&mut self) {
        self.changed.sort_by(|a, b| {
            let order = crate::netlist::wire_no_order;
            order(&a.old, &b.old).then_with(|| order(&a.new, &b.new))
        });
    }

    /// `plan` をまだ書いていない図面から作る。
    fn add(&mut self, project: &Project, target: Option<SheetId>, plan: &[(SheetId, Vec<WireNumber>)]) {
        for (id, numbers) in plan {
            let Some(sheet) = project.sheet(*id) else { continue };
            let mut wrote = false;
            for WireNumber { wire_id, number, .. } in numbers {
                let (Some(Entity::Wire(w)), Some(new)) = (sheet.entities.get(wire_id), number) else { continue };
                let old = w.net.as_deref().map(str::trim).unwrap_or_default();
                if old == new {
                    continue;
                }
                wrote = true;
                let change = NumberChange { old: old.to_string(), new: new.clone() };
                if !old.is_empty() && !self.changed.contains(&change) {
                    self.changed.push(change);
                }
            }
            if wrote && target.is_some_and(|t| t != *id) && !self.other_sheets.contains(&sheet.name) {
                self.other_sheets.push(sheet.name.clone());
            }
        }
        self.sort();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PatchOp {
    /// プロジェクト全体の置換(新規作成・ファイル読込時)。
    ProjectReplaced { project: Project },
    SheetAdded { index: usize, sheet: Sheet },
    SheetRemoved { sheet_id: SheetId },
    /// シートの並び順が変わった。`index`は移動後の位置。
    SheetMoved { sheet_id: SheetId, index: usize },
    /// シートのメタ情報(名前・表題欄・改訂欄)更新。entitiesは含まない。
    SheetMetaUpdated { sheet: Sheet },
    EntityUpserted { sheet_id: SheetId, entity: Entity },
    EntityRemoved { sheet_id: SheetId, id: EntityId },
    WirePartsReplaced { wire_parts: Vec<WirePart> },
    /// PLC I/O割付表が置き換わった。
    PlcAssignmentsReplaced { assignments: Vec<PlcAssignment> },
    /// 図枠テンプレートが差し替わった (全シートの図枠を描き直す)。
    FrameTemplateChanged { frame_template: Option<String> },
    /// 図面の文字の書体が変わった (全シートの文字を描き直す)。
    TextFontChanged { text_font: Option<crate::model::TextFont> },
    /// PLC I/O図面の生成設定 (プロジェクトに保存したもの) が変わった。
    PlcSheetOptionsChanged { options: Option<crate::plc::PlcSheetOptions> },
    /// 計算ケースの一覧が変わった (全体を送る)。
    SimCasesReplaced { cases: Vec<crate::model::SimCase> },
    /// プロジェクト名・番号が変わった (G16)。表題欄側の変更は各シートの
    /// [`PatchOp::SheetMetaUpdated`]で別に届く。
    ProjectMetaChanged { name: String, no: Option<String> },
    /// 線番の表の1件が追加・変更された。
    WireNumberUpserted { number: crate::wire_number::WireNumberEntry },
    /// 線番の表の1件が消えた。
    WireNumberRemoved { id: crate::wire_number::WireNumberId },
    WireNumberingChanged { rule: crate::numbering_rule::NumberingRule },
    /// FreeCAD対応付けの一覧が置き換わった (1件の登録・解除でも全体を送る)。
    MechLinksReplaced { mech_links: Vec<MechLink> },
    /// 接続のデータが置き換わった。
    ConnectionDataReplaced { entries: Vec<crate::connection_data::ConnectionDataEntry> },
    /// 端末処理のルールが置き換わった。
    TerminationRulesReplaced { rules: Vec<crate::connection_data::TerminationRule> },
    NetSequencesReplaced { sequences: Vec<crate::net_sequence::NetSequence> },
    /// 電気の設定が変わった。
    ElectricalSettingsChanged { settings: crate::electrical::ElectricalSettings },
    /// 機器が足された・変わった。
    DeviceUpserted { device: crate::device::Device },
    /// 機器が取り除かれた。
    DeviceRemoved { id: crate::device::DeviceId },
    /// 参照記号の形式と接頭文字の設定が変わった。
    TagSettingsChanged { tag_style: crate::device::TagStyle, prefix_set: crate::device::PrefixSet },
}

/// 編集の由来(誰の操作か)。undo履歴の各エントリに記録する。
///
/// ターン巻き戻し([`Engine::revert_range`])が「エージェントの編集だけ」を戻し、
/// 間に挟まったユーザーの手編集を保持するために使う。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum EditOrigin {
    /// UI操作(Tauri IPC)。既定
    #[default]
    User,
    /// 内蔵AIエージェントがターン実行中に行った編集
    Agent,
    /// 外部MCPクライアント・Link API・madake CLIからの編集
    Mcp,
}

/// [`Engine::revert_range`]の結果。
#[derive(Debug, Clone)]
pub struct Reverted {
    /// 逆適用した履歴エントリ数(= 巻き戻した編集コマンド数)
    pub commands: usize,
    /// 巻き戻しで生じた差分
    pub patch: Patch,
}

struct HistoryEntry {
    /// この編集を行ったときのrevision。元に戻してやり直しても変わらない ([`Engine::revert_turn`])。
    revision: u64,
    /// 適用したコマンド列(通常は1件。巻き戻しのように1操作=複数コマンドの場合もある)
    forward: Vec<Command>,
    inverse: Vec<Command>,
    origin: EditOrigin,
    /// 編集の前にあった参照記号の重複 (旧形式の図面だけ)。巻き戻しで元の重複へ戻すのは断らない。
    shared: crate::device_edit::SharedTags,
    /// この段が取り消した編集のrevision (巻き戻しだけ)。この段が履歴にある間、その編集は取り消し済みになる。
    reverts: Vec<u64>,
}

impl crate::history::Step for HistoryEntry {
    fn origin(&self) -> EditOrigin {
        self.origin
    }

    fn revision(&self) -> u64 {
        self.revision
    }

    fn reverts(&self) -> &[u64] {
        &self.reverts
    }
}

/// 写し ([`Engine::snapshot`]) と中身を分け合う図面。写しを持つものがある間の最初の書き換えで複製し、
/// なければその場で書き換える (copy on write)。
#[derive(Clone)]
struct SharedProject(Arc<Project>);

impl From<Project> for SharedProject {
    fn from(project: Project) -> Self {
        Self(Arc::new(project))
    }
}

impl std::ops::Deref for SharedProject {
    type Target = Project;
    fn deref(&self) -> &Project {
        &self.0
    }
}

impl std::ops::DerefMut for SharedProject {
    fn deref_mut(&mut self) -> &mut Project {
        Arc::make_mut(&mut self.0)
    }
}

/// ドキュメントの単一の真実。全編集はexecute()を通る。
pub struct Engine {
    project: SharedProject,
    revision: u64,
    /// 図面を最後に丸ごと置き換えたときのrevision ([`Engine::drawing_revision`])。
    drawing_revision: u64,
    /// 新しいものから[`crate::history::HISTORY_LIMIT`]件。
    undo_stack: crate::history::UndoStack<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    /// undo/redoと巻き戻し ([`Engine::revert_range`]) の適用中だけtrue。以前図面にあったものを
    /// そのまま戻すので、`AddEntity`/`UpdateEntity`の検証 ([`validate_entity`]) と、表題欄・文字高・
    /// 線の太さ・書体・計算ケースの値の検査をしない (手で書き換えたファイルには範囲外の値もあり、
    /// 検査するとその編集より前の履歴が全部戻せなくなる)。シートや要素があるかどうかは調べる。
    restoring: bool,
    /// 巻き戻し ([`Engine::revert_range`]) の適用中だけtrue。後から行った編集が残っているので、
    /// 図面のほかの内容と突き合わせる検査は省かない。
    reverting: bool,
    /// 線番を付けるために調べた配線のネット。つながりを変える編集で捨てる。
    nets: crate::number_table::NetCache,
    /// 実行中の編集にある採番の知らせ。
    renumber_report: RenumberReport,
}

impl Engine {
    pub fn new(mut project: Project) -> Self {
        crate::number_table::adopt(&mut project, false);
        crate::device_table::normalize(&mut project);
        crate::connection_data::normalize(&mut project);
        Self {
            project: project.into(),
            revision: 0,
            drawing_revision: 0,
            undo_stack: crate::history::UndoStack::new(),
            redo_stack: Vec::new(),
            restoring: false,
            reverting: false,
            nets: Default::default(),
            renumber_report: Default::default(),
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// いまの図面の写し。中身は複製せず分け合う (写しを持つ間の最初の編集で、エンジン側が複製する)。
    /// 重い計算や書き出しは、これを取ってロックを放してから行う。
    pub fn snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.project.0)
    }

    /// いまの図面の写しを持っているものの数 (試験用。終わった処理が写しを残していないことを確かめる)。
    pub fn snapshot_holders(&self) -> usize {
        Arc::strong_count(&self.project.0) - 1
    }

    /// いまの図面になった (最後に[`Self::replace_project`]した) ときのrevision。編集では変わらず、
    /// 入れ替えのたびに違う値になるので、どの図面のものかの区別に使える。
    pub fn drawing_revision(&self) -> u64 {
        self.drawing_revision
    }

    /// プロジェクトを丸ごと置換(新規作成・読込)。履歴はクリアされる。
    pub fn replace_project(&mut self, mut project: Project) -> Patch {
        crate::number_table::adopt(&mut project, false);
        self.nets = Default::default();
        crate::device_table::normalize(&mut project);
        crate::connection_data::normalize(&mut project);
        self.project = project.into();
        self.undo_stack = crate::history::UndoStack::new();
        self.redo_stack.clear();
        self.revision += 1;
        self.drawing_revision = self.revision;
        Patch {
            revision: self.revision,
            notes: Vec::new(),
            conversion: None,
            renumbered: None,
            ops: vec![PatchOp::ProjectReplaced {
                project: Project::clone(&self.project),
            }],
        }
    }

    /// コマンドを実行し、undo履歴に積む(ユーザー操作として記録する)。
    pub fn execute(&mut self, cmd: Command) -> Result<Patch> {
        self.execute_as(cmd, EditOrigin::User)
    }

    /// 由来を明示してコマンドを実行する。
    ///
    /// 由来は履歴エントリに残り、[`Self::revert_range`]が対象を絞るのに使う。
    /// 呼び出し経路ごとに: UI(Tauri IPC)=[`EditOrigin::User`]、エージェントの
    /// ターン実行中=[`EditOrigin::Agent`]、外部MCP/Link API/CLI=[`EditOrigin::Mcp`]。
    ///
    /// **何も変わらなかった編集は履歴に積まない**(同じ値の書き戻し・同じ番号の再採番
    /// など。patchもrevisionも動かない)。空の段を積むとundoが1回空振りし、redo履歴まで
    /// 消えてしまうため。
    pub fn execute_as(&mut self, mut cmd: Command, origin: EditOrigin) -> Result<Patch> {
        resolve(&mut cmd);
        crate::device_edit::number_new_symbols(&self.project, std::slice::from_mut(&mut cmd));
        self.renumber_report = Default::default();
        let shared = crate::device_edit::shared_tags(&self.project);
        let heirs = self.number_heirs(std::slice::from_ref(&cmd));
        let linked = crate::mech::linked(&self.project);
        let (mut ops, mut inverse) = self.apply(&cmd)?;
        self.settle_wire_numbers(&heirs, &mut ops, &mut inverse);
        let repeated = self.update_devices(&mut ops, &mut inverse);
        crate::mech::settle(&mut self.project, &linked, &mut ops, &mut inverse);
        self.refuse_conflicts(&shared, repeated, &inverse)?;
        if ops.is_empty() && inverse.is_empty() {
            return Ok(Patch {
                revision: self.revision,
                notes: Vec::new(),
                conversion: None,
                renumbered: None,
                ops,
            });
        }
        self.undo_stack.push(HistoryEntry {
            revision: self.revision + 1,
            forward: vec![cmd],
            inverse,
            origin,
            shared,
            reverts: Vec::new(),
        });
        self.redo_stack.clear();
        self.revision += 1;
        Ok(Patch {
            revision: self.revision,
            notes: Vec::new(),
            conversion: None,
            renumbered: self.take_renumber_report(),
            ops,
        })
    }

    /// コマンド列を**まとめて1回の編集**として実行する(履歴エントリは1件)。
    ///
    /// テンプレートの適用のように「1操作で図面へ一式を入れる」編集に使う。
    /// [`Self::execute`]をN回呼ぶとundoもN回必要になるが、これなら**undo一発**で
    /// 全体が元へ戻る。
    ///
    /// 途中のコマンドが失敗したら適用前の図面へ戻して`Err`(部分適用しない・
    /// 履歴も積まない)。空のコマンド列は何もしない(revisionも進めない)。
    pub fn execute_batch(&mut self, mut cmds: Vec<Command>, origin: EditOrigin) -> Result<Patch> {
        cmds.iter_mut().for_each(resolve);
        crate::device_edit::number_new_symbols(&self.project, &mut cmds);
        self.renumber_report = Default::default();
        if cmds.is_empty() {
            return Ok(Patch {
                revision: self.revision,
                notes: Vec::new(),
                conversion: None,
                renumbered: None,
                ops: Vec::new(),
            });
        }
        let heirs = self.number_heirs(&cmds);
        let shared = crate::device_edit::shared_tags(&self.project);
        let linked = crate::mech::linked(&self.project);
        let (mut ops, mut inverse) = self.apply_all(&cmds)?;
        self.settle_wire_numbers(&heirs, &mut ops, &mut inverse);
        let repeated = self.update_devices(&mut ops, &mut inverse);
        crate::mech::settle(&mut self.project, &linked, &mut ops, &mut inverse);
        self.refuse_conflicts(&shared, repeated, &inverse)?;
        self.undo_stack.push(HistoryEntry {
            revision: self.revision + 1,
            forward: cmds,
            inverse,
            origin,
            shared,
            reverts: Vec::new(),
        });
        self.redo_stack.clear();
        self.revision += 1;
        Ok(Patch {
            revision: self.revision,
            notes: Vec::new(),
            conversion: None,
            renumbered: self.take_renumber_report(),
            ops,
        })
    }

    /// undo履歴に積まれている編集の由来を古い順に返す(検査・テスト用)。
    pub fn history_origins(&self) -> Vec<EditOrigin> {
        self.undo_stack.iter().map(|e| e.origin).collect()
    }

    /// undo深さの区間`[start_depth, end_depth)`にある`origin`由来の編集だけを
    /// 逆Commandとして適用し、巻き戻す。
    ///
    /// 履歴末尾からn回undoする方式と違い、**区間に挟まった他の由来の編集(ユーザーの
    /// 手編集)は保持する**。AIエージェントのターン単位の巻き戻しが使う。
    ///
    /// 規則:
    /// - 逆適用は新しい編集として通常の履歴に積まれる(由来は[`EditOrigin::User`]。
    ///   「元に戻す」はユーザー操作のため)。したがって**巻き戻し自体をundoで取り消せる**
    ///   一方、redo履歴は通常の編集と同じく破棄される
    /// - 逆適用が現在の図面と衝突した場合(対象が手で削除されている等)は
    ///   [`CoreError::RevertConflict`]を返し、**何も変更しない**(部分適用しない)
    /// - 後から行った編集が残るので、図面のほかの内容と突き合わせる検査は通常の編集と同じに行う
    ///   (消える段への結線、戻した要素が指す相手の有無)。戻す順の途中ではなく、戻し終えた図面で調べる
    /// - 戻す内容がすでにすべて無くなっていれば、図面もrevisionも履歴も変えない
    /// - 区間に対象の編集が1件も無ければ`Ok(None)`(図面もrevisionも変わらない)
    /// - 区間の対象の編集が、件数の上限か失敗したundoで1件でも捨てられていれば[`CoreError::RevertConflict`]
    pub fn revert_range(
        &mut self,
        start_depth: usize,
        end_depth: usize,
        origin: EditOrigin,
    ) -> Result<Option<Reverted>> {
        self.revert_marked(start_depth, end_depth, |mark| mark.origin == origin)
    }

    /// [`Self::revert_range`]と同じ巻き戻しを、revisionが`(start, end]`の間に行い、図面に残っている編集
    /// ([`Self::live_edits`]が数えるもの) に対して行う。AIのターンの巻き戻しに使う。
    ///
    /// 深さの区間では、ターンの編集が決まらない。深さは、元に戻したあとの新しい編集にも同じ値が付き、
    /// ターンの途中で図面を読み込んだり元に戻したりすると、ターンの始めより浅くなる。
    pub fn revert_turn(&mut self, revisions: (u64, u64), origin: EditOrigin) -> Result<Option<Reverted>> {
        let (start, end) = revisions;
        self.revert_marked(0, self.undo_depth(), |mark| {
            mark.origin == origin && !mark.reverted && start < mark.revision && mark.revision <= end
        })
    }

    /// revisionが`(start, end]`の間に行った`origin`の編集のうち、図面に残っているものを、区間ごとに数える。
    ///
    /// 元に戻した編集と、巻き戻しで取り消した編集は数えない。やり直した編集と、巻き戻しを元に戻して復活した
    /// 編集は数える。履歴から捨てた編集は、戻せないが図面に残っているので数える。
    pub fn live_edits(&self, revisions: &[(u64, u64)], origin: EditOrigin) -> Vec<usize> {
        self.undo_stack.count_live(revisions, origin)
    }

    fn revert_marked(
        &mut self,
        start_depth: usize,
        end_depth: usize,
        wanted: impl Fn(crate::history::Mark) -> bool,
    ) -> Result<Option<Reverted>> {
        // 区間の編集が一部でも履歴から捨てられていたら、残りだけを戻さない
        let Some(targets) = self.undo_stack.matching(start_depth, end_depth, wanted) else {
            return Err(CoreError::RevertConflict("元に戻す履歴に残っていない古い編集が含まれています".into()));
        };
        // 新しい編集から順に戻す(逆コマンドはLIFOで適用しないと前提が崩れる)
        let commands = targets.len();
        let reverts: Vec<u64> = targets.iter().map(|entry| entry.revision).collect();
        let mut inverses: Vec<Command> = Vec::new();
        let shared = crate::device_edit::shared_tags(&self.project);
        let mut allowed = shared.clone();
        for entry in targets {
            for (tag, n) in &entry.shared {
                let most = allowed.entry(tag.clone()).or_insert(*n);
                *most = (*most).max(*n);
            }
            inverses.extend(entry.inverse.iter().cloned());
        }
        if inverses.is_empty() {
            return Ok(None);
        }
        let snapshot = self.project.clone();
        self.reverting = true;
        let applied = self.apply_restoring(&inverses);
        self.reverting = false;
        let (mut ops, mut inverse) = match applied {
            Ok(applied) => applied,
            Err(e) => return Err(self.refuse_revert(snapshot, e)),
        };
        // シートの並びを変えない編集なので、ここで書き直した文字は履歴に残し、undoで元のとおりに戻す
        let notes = self.restored_note_updates(&ops);
        if !notes.is_empty() {
            let (note_ops, note_inverse) = match self.apply_restoring(&notes) {
                Ok(applied) => applied,
                Err(e) => return Err(self.refuse_revert(snapshot, e)),
            };
            ops.extend(note_ops);
            inverse.splice(0..0, note_inverse);
            inverses.extend(notes);
        }
        self.settle_after_revert(&mut ops, &mut inverse);
        // 戻した内容に合わせて機器表を直す。取り除くと決まっていた機器もここで片づける
        let removals = inverses
            .iter()
            .filter_map(|c| match c {
                Command::RestoreDevices { remove, .. } => Some(remove.iter().copied()),
                _ => None,
            })
            .flatten()
            .collect();
        if !ops.is_empty() || !inverse.is_empty() {
            crate::device_table::reconcile(&mut self.project, &mut ops, &mut inverse, &removals);
            crate::strip::refresh(&mut self.project, &mut ops);
            crate::cable_device::settle(&mut self.project, &mut ops, &mut inverse);
            crate::device_view::settle_names(&mut self.project, &mut ops, &mut inverse);
            self.update_links(&mut ops);
            crate::mech::settle(&mut self.project, &crate::mech::linked(&snapshot), &mut ops, &mut inverse);
        }
        // 戻す参照記号を、後の編集がほかの機器に使っていれば戻さない
        let checked = validate_reverted(&snapshot, &self.project, &ops)
            .and_then(|()| crate::device_edit::check_tags(&allowed, &self.project));
        if let Err(e) = checked {
            return Err(self.refuse_revert(snapshot, e));
        }
        if ops.is_empty() && inverse.is_empty() {
            // 後の編集で、戻す内容がもう無くなっている。その最後の編集を元に戻すと復活するので、そこに覚えておく
            if let Some(last) = self.undo_stack.last_mut() {
                last.reverts.extend(reverts);
            }
            return Ok(Some(Reverted {
                commands,
                patch: Patch {
                    revision: self.revision,
                    notes: Vec::new(),
                    conversion: None,
                    renumbered: None,
                    ops,
                },
            }));
        }
        self.undo_stack.push(HistoryEntry {
            revision: self.revision + 1,
            forward: inverses,
            inverse,
            origin: EditOrigin::User,
            shared,
            reverts,
        });
        self.redo_stack.clear();
        self.revision += 1;
        Ok(Some(Reverted {
            commands,
            patch: Patch {
                revision: self.revision,
                notes: Vec::new(),
                conversion: None,
                renumbered: None,
                ops,
            },
        }))
    }

    /// 巻き戻しを断る: 図面を巻き戻しの前の写しに戻す。
    fn refuse_revert(&mut self, before: SharedProject, reason: CoreError) -> CoreError {
        self.nets = Default::default();
        self.project = before;
        CoreError::RevertConflict(reason.to_string())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// undo履歴の深さ: 積んでまだ戻していない編集の数。履歴から捨てた編集 (件数の上限、
    /// 失敗したundo) も、図面に残っているので数える。
    ///
    /// `revision`はundo/redoでも進むため「ある区間で何コマンド積まれたか」を測るのに
    /// 使えない。区間の前後でこの深さを比べれば、増分がそのまま巻き戻しに必要な
    /// undo回数になる(AIエージェントのターン単位undoが利用する)。
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.depth()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// 直前の編集を元に戻す。戻すものが無ければ`Ok(None)`。戻せなければ
    /// [`CoreError::HistoryCorrupt`]を返して undo 履歴を空にする (redo 履歴と深さは残る)。
    ///
    /// redo履歴には**逆コマンドの逆**を積む (元のコマンドは再実行しない)。元のコマンドを
    /// 再実行すると`AddSheet`のように新しいidを作るものがあり、後に続くredoが失敗するため。
    pub fn undo(&mut self) -> Result<Option<Patch>> {
        let Some(entry) = self.undo_stack.pop() else {
            return Ok(None);
        };
        // 復元モードでも戻せないのは不具合。図面は適用前のまま (apply_all が戻す)。下の段はこの編集が
        // 戻った状態を前提にするので、残さず捨てる (残すと同じ失敗を繰り返すだけになる)
        let (mut ops, forward) = match self.apply_restoring(&entry.inverse) {
            Ok(applied) => applied,
            Err(e) => {
                self.undo_stack.push(entry);
                self.undo_stack.discard_all();
                return Err(CoreError::HistoryCorrupt(e.to_string()));
            }
        };
        crate::strip::refresh(&mut self.project, &mut ops);
        self.update_links(&mut ops);
        self.redo_stack.push(HistoryEntry {
            revision: entry.revision,
            forward,
            inverse: entry.inverse,
            origin: entry.origin,
            shared: entry.shared,
            reverts: entry.reverts,
        });
        self.revision += 1;
        Ok(Some(Patch {
            revision: self.revision,
            notes: Vec::new(),
            conversion: None,
            renumbered: None,
            ops,
        }))
    }

    /// 元に戻した編集をやり直す。同じシート・同じ要素がそのまま戻る。
    pub fn redo(&mut self) -> Result<Option<Patch>> {
        let Some(entry) = self.redo_stack.pop() else {
            return Ok(None);
        };
        // undo と同じく、やり直せなかった編集は redo 履歴へ戻す
        let (mut ops, inverse) = match self.apply_restoring(&entry.forward) {
            Ok(applied) => applied,
            Err(e) => {
                self.redo_stack.push(entry);
                return Err(e);
            }
        };
        crate::strip::refresh(&mut self.project, &mut ops);
        self.update_links(&mut ops);
        self.undo_stack.push(HistoryEntry {
            revision: entry.revision,
            forward: entry.forward,
            inverse,
            origin: entry.origin,
            shared: entry.shared,
            reverts: entry.reverts,
        });
        self.revision += 1;
        Ok(Some(Patch {
            revision: self.revision,
            notes: Vec::new(),
            conversion: None,
            renumbered: None,
            ops,
        }))
    }

    /// 編集で同じ参照記号の機器が増えたか、端子台の端子番号が重複したら、図面を編集の前に戻して断る。
    fn refuse_conflicts(
        &mut self,
        before: &crate::device_edit::SharedTags,
        repeated: Option<String>,
        inverse: &[Command],
    ) -> Result<()> {
        let numbers = match repeated {
            Some(n) => Err(CoreError::InvalidCommand(format!("端子台の端子番号が重複します: {n}"))),
            None => Ok(()),
        };
        let checked = crate::device_edit::check_tags(before, &self.project).and(numbers);
        let Err(e) = checked else { return Ok(()) };
        // 戻せないのは不具合。ここでパニックすると、図面のロックが壊れて保存もできなくなる。図面は編集の後の
        // まま (apply_all が戻す) なので、断らずに編集を認め、差分を画面へ届ける
        let Ok((mut ops, _)) = self.apply_restoring(inverse) else { return Ok(()) };
        crate::strip::refresh(&mut self.project, &mut ops);
        self.update_links(&mut ops);
        self.renumber_report = Default::default();
        Err(e)
    }

    /// 編集のあとで機器表を合わせる ([`crate::device_table`])。元に戻す・やり直すでは使わない。
    /// 端子台の中で重複する端子番号ができたら、その番号を返す。
    fn update_devices(&mut self, ops: &mut Vec<PatchOp>, inverse: &mut Vec<Command>) -> Option<String> {
        if ops.is_empty() && inverse.is_empty() {
            return None;
        }
        crate::device_table::reconcile(&mut self.project, ops, inverse, &Default::default());
        let repeated = crate::strip::settle(&mut self.project, ops, inverse);
        crate::cable_device::settle(&mut self.project, ops, inverse);
        crate::device_view::settle_names(&mut self.project, ops, inverse);
        self.update_links(ops);
        repeated
    }

    fn update_links(&mut self, ops: &mut Vec<PatchOp>) {
        if crate::device_table::links_may_change(ops) {
            crate::device_table::sync_links(&mut self.project, ops);
        }
    }

    /// 履歴を1段ずつ順に戻す・やり直す適用中か (巻き戻しは含まない)。図面は必ず以前あった状態へ戻るので、
    /// ほかの内容と突き合わせる検査をせず、覚えた値をそのまま書く。
    fn stepping_history(&self) -> bool {
        self.restoring && !self.reverting
    }

    /// undo/redo・巻き戻し用の[`Self::apply_all`]。成否にかかわらず`restoring`は元へ戻す。
    fn apply_restoring(&mut self, cmds: &[Command]) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        self.restoring = true;
        let applied = self.apply_all(cmds);
        self.restoring = false;
        // 逆コマンドが覚えている配線の優先順は古いことがある
        crate::number_table::refresh_ranks(&mut self.project);
        applied
    }

    fn take_renumber_report(&mut self) -> Option<RenumberReport> {
        let report = std::mem::take(&mut self.renumber_report);
        (report != RenumberReport::default()).then_some(report)
    }

    /// この編集が消す配線だけに書いてある線番と、それを表示している残りの配線 ([`crate::number_table::heirs`])。
    fn number_heirs(&self, cmds: &[Command]) -> crate::number_table::Heirs {
        let mut removed = std::collections::HashSet::new();
        let mut sheet_removed = false;
        for cmd in cmds {
            match cmd {
                Command::DeleteEntities { sheet_id, ids } => removed.extend(ids.iter().map(|id| (*sheet_id, *id))),
                Command::RemoveSheet { sheet_id } => {
                    let sheet = self.project.sheet(*sheet_id);
                    sheet_removed = true;
                    removed.extend(sheet.into_iter().flat_map(|s| s.entities.keys().map(|id| (*sheet_id, *id))));
                }
                _ => {}
            }
        }
        crate::number_table::heirs(&self.project, &removed, sheet_removed)
    }

    /// 編集が書き換えた配線の番号を線番の表へ反映し、指されなくなった番号を消す
    /// ([`crate::number_table::reconcile`])。戻す分は、逆コマンドの先頭 (最後にした変更から戻す)。
    /// 番号の書いてある配線がなくなっても、表示していた配線が残っていれば、`heirs` がその番号を引き継ぐ。
    fn settle_wire_numbers(&mut self, heirs: &crate::number_table::Heirs, ops: &mut Vec<PatchOp>, inverse: &mut Vec<Command>) {
        let mut journal = crate::number_table::Journal::default();
        crate::number_table::inherit(&mut self.project, &mut journal, heirs);
        self.finish_wire_numbers(journal, ops, inverse);
        let mut touched = Vec::new();
        for op in ops.iter() {
            match op {
                PatchOp::EntityUpserted { sheet_id, entity: Entity::Wire(w) } => touched.push((*sheet_id, w.id)),
                PatchOp::SheetAdded { sheet, .. } => touched.extend(
                    sheet.entities.values().filter_map(|e| match e {
                        Entity::Wire(w) => Some((sheet.id, w.id)),
                        _ => None,
                    }),
                ),
                _ => {}
            }
        }
        let left = crate::number_table::numbers_left(&self.project, inverse);
        if touched.is_empty() && left.is_empty() {
            return;
        }
        self.reconcile_wire_numbers(&touched, crate::wire_number::WireNumberState::Manual, left, ops, inverse);
    }

    /// 巻き戻しのあと: 後の編集が指している番号を表から戻し忘れないように、全部の配線を調べる。
    fn settle_after_revert(&mut self, ops: &mut Vec<PatchOp>, inverse: &mut Vec<Command>) {
        if ops.is_empty() {
            return;
        }
        let touched: Vec<_> = self
            .project
            .sheets
            .iter()
            .flat_map(|s| s.entities.values().filter_map(move |e| match e {
                Entity::Wire(w) => Some((s.id, w.id)),
                _ => None,
            }))
            .collect();
        let all = crate::number_table::all_numbers(&self.project);
        self.reconcile_wire_numbers(&touched, crate::wire_number::WireNumberState::Manual, all, ops, inverse);
    }

    fn reconcile_wire_numbers(
        &mut self,
        touched: &[(SheetId, EntityId)],
        state: crate::wire_number::WireNumberState,
        left: std::collections::HashSet<crate::wire_number::WireNumberId>,
        ops: &mut Vec<PatchOp>,
        inverse: &mut Vec<Command>,
    ) {
        let mut journal = crate::number_table::Journal::default();
        crate::number_table::reconcile(&mut self.project, &mut self.nets, &mut journal, touched, state, left);
        self.finish_wire_numbers(journal, ops, inverse);
    }

    /// ネットごとに番号を付ける編集 `edit` を行う。前に接続ごとに付けた番号が `wanted` の配線のネットに残っていれば、
    /// 先に配線へ移す ([`crate::connection_number::push_down`])。`edit` が失敗したら図面は変えない。
    fn on_nets(
        &mut self,
        wanted: impl Fn(&(SheetId, EntityId)) -> bool,
        edit: impl FnOnce(&mut Project, &mut crate::number_table::NetCache) -> Result<(Vec<PatchOp>, Vec<Command>)>,
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        if self.restoring || !crate::connection_number::has_numbers(&self.project) {
            return edit(&mut self.project, &mut self.nets);
        }
        let before = self.project.clone();
        let (mut ops, mut inverse) = crate::connection_number::push_down(&mut self.project, Some(&wanted));
        self.nets.forget_numbers();
        let done = edit(&mut self.project, &mut self.nets);
        self.nets.forget_numbers();
        let (o, inv) = done.inspect_err(|_| self.project = before)?;
        let (more, back) = crate::connection_number::drop_unused(&mut self.project);
        ops.extend(o.into_iter().chain(more));
        inverse.splice(0..0, back.into_iter().chain(inv));
        Ok((ops, inverse))
    }

    /// 線番の変更の控えを、差分と逆コマンドに加える。
    fn finish_wire_numbers(
        &mut self,
        journal: crate::number_table::Journal,
        ops: &mut Vec<PatchOp>,
        inverse: &mut Vec<Command>,
    ) {
        let (changes, undo) = journal.finish(&self.project);
        if changes.is_empty() {
            return;
        }
        self.nets.forget_numbers();
        // 同じ配線の差分があれば、最後のものを置き換える
        let last: std::collections::HashMap<EntityId, usize> = ops
            .iter()
            .enumerate()
            .filter_map(|(at, op)| match op {
                PatchOp::EntityUpserted { entity, .. } => Some((entity.id(), at)),
                _ => None,
            })
            .collect();
        for op in changes {
            let at = match &op {
                PatchOp::EntityUpserted { entity, .. } => last.get(&entity.id()),
                _ => None,
            };
            match at {
                Some(at) => ops[*at] = op,
                None => ops.push(op),
            }
        }
        inverse.splice(0..0, undo);
    }

    /// コマンド列を順に適用する。**途中で失敗したら適用前の状態へ戻して`Err`**
    /// (中途半端に適用された図面を残さない)。
    ///
    /// 戻り値は (生成patch, 逆コマンド列)。逆コマンドは適用と逆順に並べてあるので、
    /// そのまま順に適用すれば元へ戻る。
    ///
    /// 全部が[`crate::rollback::rolls_back_by_inverse`]のコマンドなら、図面の写しを取らず、失敗したときは
    /// それまでの逆コマンドで戻す (手間が図面の大きさでなく編集の大きさで決まる)。
    fn apply_all(&mut self, cmds: &[Command]) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        let by_inverse = cmds.iter().all(crate::rollback::rolls_back_by_inverse);
        let snapshot = (!by_inverse).then(|| self.project.clone());
        // 試験では、逆コマンドで戻した図面が適用前と同じことを、毎回確かめる
        #[cfg(test)]
        let expected = serde_json::to_value(&*self.project).expect("図面は書き出せる");
        let mut ops = Vec::new();
        let mut groups: Vec<Vec<Command>> = Vec::new();
        for cmd in cmds {
            match self.apply(cmd) {
                Ok((mut o, inv)) => {
                    ops.append(&mut o);
                    groups.push(inv);
                }
                Err(e) => {
                    let taken_back = match snapshot {
                        Some(snapshot) => {
                            self.project = snapshot;
                            Ok(())
                        }
                        None => self.roll_back(&groups),
                    };
                    self.nets = Default::default();
                    taken_back?;
                    #[cfg(test)]
                    assert_eq!(serde_json::to_value(&*self.project).expect("図面は書き出せる"), expected);
                    return Err(e);
                }
            }
        }
        groups.reverse();
        Ok((ops, groups.into_iter().flatten().collect()))
    }

    /// 適用し終えたコマンドの逆コマンドを、新しい順に適用して戻す。以前の図面へ戻すので、undoと同じく
    /// 検査をせず、覚えた値をそのまま書く。
    ///
    /// 戻せないコマンドがあるのは不具合。パニックすると図面のロックが壊れて保存もできなくなるので、残りを
    /// 戻せるだけ戻して[`CoreError::HistoryCorrupt`]を返す。図面が差分なしに変わったことになるため、履歴を
    /// 捨て、revisionを進める (画面は次の差分で番号が飛んだことに気付いて読み直し、未保存の印も付く)。
    fn roll_back(&mut self, groups: &[Vec<Command>]) -> Result<()> {
        let flags = (self.restoring, self.reverting);
        (self.restoring, self.reverting) = (true, false);
        let mut failed = None;
        for cmd in groups.iter().rev().flatten() {
            if let Err(e) = self.apply(cmd) {
                failed.get_or_insert(e);
            }
        }
        (self.restoring, self.reverting) = flags;
        let Some(e) = failed else { return Ok(()) };
        self.undo_stack.discard_all();
        self.redo_stack.clear();
        self.revision += 1;
        Err(CoreError::HistoryCorrupt(e.to_string()))
    }

    /// コマンドを適用し、(生成patch, 逆コマンド列) を返す。履歴には触れない。
    /// フットプリントを新しい左上角へ動かす (揃え・等間隔の共通部分)。逆コマンドは元の位置への
    /// `UpdateEntity`。動かないもの (移動量0) は触らない。
    fn apply_footprint_moves(
        &mut self,
        sheet_id: SheetId,
        moves: Vec<(EntityId, crate::geometry::Point)>,
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        let sheet = self.project.sheet_mut(sheet_id).ok_or(CoreError::SheetNotFound(sheet_id))?;
        let mut ops = Vec::new();
        let mut inverse = Vec::new();
        for (id, at) in moves {
            let Some(Entity::Footprint(fp)) = sheet.entities.get_mut(&id) else { continue };
            if (fp.at.x - at.x).abs() < 1e-9 && (fp.at.y - at.y).abs() < 1e-9 {
                continue;
            }
            inverse.push(Command::UpdateEntity { sheet_id, entity: Entity::Footprint(fp.clone()) });
            fp.at = at;
            ops.push(PatchOp::EntityUpserted { sheet_id, entity: Entity::Footprint(fp.clone()) });
        }
        // 同じ部品が2回あっても最初の位置へ戻るよう、動かしたのと逆の順に戻す
        inverse.reverse();
        Ok((ops, inverse))
    }

    fn apply(&mut self, cmd: &Command) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        // 線番だけの編集は、配線のつながりを変えない
        let numbers_only = matches!(
            cmd,
            Command::SetWireNumber { .. }
                | Command::SetWireNumbers { .. }
                | Command::SetWireNumberState { .. }
                | Command::RestoreWireNumbers { .. }
        );
        if !numbers_only {
            self.nets = Default::default();
        } else if matches!(cmd, Command::RestoreWireNumbers { .. } | Command::SetWireNumberState { .. }) {
            self.nets.forget_numbers();
        }
        // 配線の長さを直接変える編集は、接続に記録した長さも変える (戻す・やり直すは記録した値を書き戻す)
        let lengths = match self.restoring {
            true => Default::default(),
            false => crate::connection_data::Plan::before(&self.project, cmd),
        };
        let (mut ops, mut inverse) = self.apply_command(cmd)?;
        lengths.after(&mut self.project, &mut ops, &mut inverse);
        // シートの番号が変わる編集では、PLC I/O図面の続き参照 (/シート番号) も書き直す。
        // 番号は並びから決まり、逆コマンドの適用でもここを通るので、書き直しは履歴に残さない
        // (残すと、取り除いたシートの文字を戻そうとしてundoが失敗する)
        let renumbers = matches!(
            cmd,
            Command::RemoveSheet { .. }
                | Command::RestoreSheet { .. }
                | Command::MoveSheet { .. }
                | Command::DuplicateSheet { .. }
        );
        if renumbers && !ops.is_empty() {
            for (sheet_id, entity) in crate::plc::continuation_note_updates(&self.project) {
                if let Some(sheet) = self.project.sheet_mut(sheet_id) {
                    sheet.entities.insert(entity.id(), entity.clone());
                    ops.push(PatchOp::EntityUpserted { sheet_id, entity });
                }
            }
        }
        Ok((ops, inverse))
    }

    /// 巻き戻しで戻した続き参照の文字のうち、番号がいまのシートの並びと合わないものを書き直すコマンド。
    /// 巻き戻す編集のあとにシートの番号が変わっていると、戻した文字は当時の番号のままになる。対象は
    /// `ops`で戻した文字と、戻したモジュールが指す文字だけ。
    fn restored_note_updates(&self, ops: &[PatchOp]) -> Vec<Command> {
        let mut restored = std::collections::BTreeSet::new();
        for op in ops {
            let PatchOp::EntityUpserted { entity, .. } = op else { continue };
            restored.insert(entity.id());
            if let Entity::Symbol(s) = entity {
                for attr in [crate::plc::PLC_PREV_NOTE_ATTR, crate::plc::PLC_NEXT_NOTE_ATTR] {
                    let note = s.attrs.get(attr).and_then(|link| link.split_once('/'));
                    restored.extend(note.and_then(|(_, id)| id.parse::<EntityId>().ok()));
                }
            }
        }
        crate::plc::continuation_note_updates(&self.project)
            .into_iter()
            .filter(|(_, entity)| restored.contains(&entity.id()))
            .map(|(sheet_id, entity)| Command::UpdateEntity { sheet_id, entity })
            .collect()
    }

    fn apply_command(&mut self, cmd: &Command) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        match cmd {
            Command::AddSheet {
                id,
                name,
                size,
                orientation,
                kind,
            } => {
                let mut sheet = Sheet::new_kind(name, *size, *orientation, *kind);
                sheet.id = id.unwrap_or(sheet.id);
                if sheet.id.is_nil() {
                    return Err(CoreError::InvalidCommand("the sheet id must not be all zeros".into()));
                }
                if self.project.sheet(sheet.id).is_some() {
                    return Err(CoreError::InvalidCommand(format!("sheet already exists: {}", sheet.id)));
                }
                sheet.name = crate::sheet_names::checked(&self.project, None, name)?;
                sheet.title_block = shared_title_block(&self.project.sheets);
                let inverse = vec![Command::RemoveSheet { sheet_id: sheet.id }];
                let index = self.project.sheets.len();
                self.project.sheets.push(sheet.clone());
                Ok((vec![PatchOp::SheetAdded { index, sheet }], inverse))
            }
            Command::RemoveSheet { sheet_id } => {
                let index = self
                    .project
                    .sheets
                    .iter()
                    .position(|s| s.id == *sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                // 戻す操作は、シートのない図面 (古いファイル) にも戻せる
                if self.project.sheets.len() == 1 && !self.restoring {
                    return Err(crate::sheet_names::last_sheet());
                }
                let sheet = self.project.sheets.remove(index);
                let (link_ops, link_inverse) =
                    self.remove_mech_links(&sheet.entities.keys().copied().collect());
                let mut ops = vec![PatchOp::SheetRemoved { sheet_id: *sheet_id }];
                ops.extend(link_ops);
                let mut inverse = vec![Command::RestoreSheet {
                    index,
                    sheet: Box::new(sheet),
                }];
                inverse.extend(link_inverse);
                Ok((ops, inverse))
            }
            Command::RestoreSheet { index, sheet } => {
                if self.project.sheet(sheet.id).is_some() {
                    return Err(CoreError::InvalidCommand(format!(
                        "sheet already exists: {}",
                        sheet.id
                    )));
                }
                let idx = (*index).min(self.project.sheets.len());
                self.project.sheets.insert(idx, (**sheet).clone());
                let inverse = vec![Command::RemoveSheet { sheet_id: sheet.id }];
                Ok((
                    vec![PatchOp::SheetAdded {
                        index: idx,
                        sheet: (**sheet).clone(),
                    }],
                    inverse,
                ))
            }
            Command::RenameSheet { sheet_id, name } => {
                if self.project.sheet(*sheet_id).is_none() {
                    return Err(CoreError::SheetNotFound(*sheet_id));
                }
                // undo/redoは以前の名前 (古いファイルの空や重複を含む) をそのまま戻す
                let name = match self.restoring {
                    true => name.clone(),
                    false => crate::sheet_names::checked(&self.project, Some(*sheet_id), name)?,
                };
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                if sheet.name == name {
                    return Ok((Vec::new(), Vec::new()));
                }
                let old = std::mem::replace(&mut sheet.name, name);
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::RenameSheet {
                        sheet_id: *sheet_id,
                        name: old,
                    }],
                ))
            }
            Command::MoveSheet { sheet_id, index } => {
                let old = self
                    .project
                    .sheets
                    .iter()
                    .position(|s| s.id == *sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let new = (*index).min(self.project.sheets.len() - 1);
                if new == old {
                    return Ok((Vec::new(), Vec::new()));
                }
                let sheet = self.project.sheets.remove(old);
                self.project.sheets.insert(new, sheet);
                Ok((
                    vec![PatchOp::SheetMoved { sheet_id: *sheet_id, index: new }],
                    vec![Command::MoveSheet { sheet_id: *sheet_id, index: old }],
                ))
            }
            Command::DuplicateSheet { sheet_id, name } => {
                let position = self
                    .project
                    .sheets
                    .iter()
                    .position(|s| s.id == *sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let source = &self.project.sheets[position];
                let (mut sheet, id_map) = crate::variants::duplicate_sheet(source, "");
                sheet.variant_of = None;
                crate::variants::detach_leaving_cores(&mut sheet);
                sheet.name = match name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                    Some(name) => crate::sheet_names::checked(&self.project, None, name)?,
                    None => crate::sheet_names::numbered(&self.project, &source.name),
                };
                let mut entities: Vec<&mut Entity> = sheet.entities.values_mut().collect();
                crate::macros::rename_inserted(&self.project, Some(*sheet_id), &mut entities);
                let index = position + 1;
                self.project.sheets.insert(index, sheet.clone());
                let ids = id_map;
                let mut inverse = vec![Command::RemoveSheet { sheet_id: sheet.id }];
                let mut ops = vec![PatchOp::SheetAdded { index, sheet }];
                let (order_ops, order_inverse) = crate::net_sequence::duplicate(&mut self.project, &ids);
                ops.extend(order_ops);
                inverse.splice(0..0, order_inverse);
                let (data_ops, data_inverse) = crate::connection_data::duplicate(&mut self.project, &ids);
                ops.extend(data_ops);
                inverse.splice(0..0, data_inverse);
                Ok((ops, inverse))
            }
            Command::SetConnectionData { entries, skip_missing } => {
                crate::connection_data::set(&mut self.project, entries, *skip_missing, self.restoring)
            }
            Command::SetConnectionLengths { lengths } => {
                crate::connection_data::set_lengths(&mut self.project, lengths, self.restoring)
            }
            Command::PruneConnectionData {} => {
                let (mut ops, mut inverse) = crate::connection_data::prune(&mut self.project);
                let (more, back) = crate::net_sequence::prune(&mut self.project);
                ops.extend(more);
                inverse.extend(back);
                Ok((ops, inverse))
            }
            Command::SetNetSequence { ends, skip_unfit } => crate::net_sequence::set(&mut self.project, ends, *skip_unfit),
            Command::RemoveNetSequence { ends } => Ok(crate::net_sequence::remove(&mut self.project, ends)),
            Command::RestoreNetSequences { sequences } => Ok(crate::net_sequence::restore(&mut self.project, sequences)),
            Command::SetTerminationRules { rules } => {
                crate::connection_data::set_rules(&mut self.project, rules, self.restoring)
            }
            Command::SetTitleBlock {
                sheet_id,
                title_block,
            } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let bad = title_block.fields.keys().find(|k| !crate::model::valid_field_name(k));
                if let Some(bad) = bad.filter(|_| !self.restoring) {
                    return Err(CoreError::InvalidCommand(format!("表題欄の欄の名前「{bad}」は a-z・0-9・_ の1〜32文字で書いてください")));
                }
                let old = sheet.title_block.clone();
                sheet.title_block = title_block.clone();
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::SetTitleBlock {
                        sheet_id: *sheet_id,
                        title_block: old,
                    }],
                ))
            }
            Command::SetRevisions {
                sheet_id,
                revisions,
            } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let old = sheet.revisions.clone();
                sheet.revisions = revisions.clone();
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::SetRevisions {
                        sheet_id: *sheet_id,
                        revisions: old,
                    }],
                ))
            }
            Command::SetSheetAnnotationText { sheet_id, height_mm } => {
                if let Some(h) = height_mm.as_ref().filter(|_| !self.restoring) {
                    if !h.is_finite()
                        || *h < MIN_ANNOTATION_TEXT_MM
                        || *h > MAX_ANNOTATION_TEXT_MM
                    {
                        return Err(CoreError::InvalidCommand(format!(
                            "annotation text height out of range: {h} (expected {MIN_ANNOTATION_TEXT_MM}..{MAX_ANNOTATION_TEXT_MM} mm)"
                        )));
                    }
                }
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let old = sheet.annotation_text_mm;
                sheet.annotation_text_mm = *height_mm;
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::SetSheetAnnotationText {
                        sheet_id: *sheet_id,
                        height_mm: old,
                    }],
                ))
            }
            Command::SetSheetWireStyle { sheet_id, weight_mm, hide_notes, symbol_weight_mm, vivid_colors, hide_numbers } => {
                for (what, value) in [("wire weight", weight_mm), ("symbol weight", symbol_weight_mm)] {
                    if let Some(w) = value.as_ref().filter(|_| !self.restoring) {
                        if !w.is_finite()
                            || *w < crate::model::MIN_WIRE_WEIGHT_MM
                            || *w > crate::model::MAX_WIRE_WEIGHT_MM
                        {
                            return Err(CoreError::InvalidCommand(format!(
                                "{what} out of range: {w} (expected {}..{} mm)",
                                crate::model::MIN_WIRE_WEIGHT_MM,
                                crate::model::MAX_WIRE_WEIGHT_MM
                            )));
                        }
                    }
                }
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let (old_weight, old_hide) = (sheet.wire_weight_mm, sheet.hide_wire_notes);
                let (old_symbol, old_vivid) = (sheet.symbol_weight_mm, sheet.vivid_wire_colors);
                sheet.wire_weight_mm = *weight_mm;
                sheet.hide_wire_notes = *hide_notes;
                sheet.symbol_weight_mm = *symbol_weight_mm;
                sheet.vivid_wire_colors = *vivid_colors;
                let old_numbers = std::mem::replace(&mut sheet.hide_wire_numbers, *hide_numbers);
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::SetSheetWireStyle {
                        sheet_id: *sheet_id,
                        weight_mm: old_weight,
                        hide_notes: old_hide,
                        symbol_weight_mm: old_symbol,
                        vivid_colors: old_vivid,
                        hide_numbers: old_numbers,
                    }],
                ))
            }
            Command::SetSheetFrameTemplate { sheet_id, frame_template } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                // 空の名前は「シート自身の図枠なし」(描く側ごとに読み方が分かれないように)。
                // 元に戻すときは、ファイルにあった値をそのまま戻す
                let new = frame_template.clone().filter(|id| self.restoring || !id.trim().is_empty());
                let old = std::mem::replace(&mut sheet.frame_template, new);
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::SetSheetFrameTemplate { sheet_id: *sheet_id, frame_template: old }],
                ))
            }
            Command::SetSheetXrefStyle { sheet_id, style } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let old = std::mem::replace(&mut sheet.xref_style, *style);
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::SetSheetXrefStyle { sheet_id: *sheet_id, style: old }],
                ))
            }
            Command::SetSheetPaper {
                sheet_id,
                size,
                orientation,
                scale,
            } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                if let Some(s) = scale {
                    if !sheet.is_panel() {
                        return Err(CoreError::InvalidCommand(
                            "a scale can only be set on a panel layout sheet".into(),
                        ));
                    }
                    if !crate::model::SHEET_SCALES.contains(s) {
                        return Err(CoreError::InvalidCommand(format!(
                            "sheet scale not supported: 1:{s} (expected 1:1, 1:2, 1:5, 1:10 or 1:20)"
                        )));
                    }
                }
                let old_scale = scale.map(|s| std::mem::replace(&mut sheet.scale, s));
                let old_size = sheet.size;
                let old_orientation = sheet.orientation;
                sheet.size = *size;
                sheet.orientation = *orientation;
                // ゾーン分割はシートが正のまま触らない (図枠テンプレートの差し替えと同じ扱い。
                // クロスリファレンスの指すゾーン住所が用紙変更で書き換わらないように。docs/04)
                let meta = sheet_meta(sheet);
                Ok((
                    vec![PatchOp::SheetMetaUpdated { sheet: meta }],
                    vec![Command::SetSheetPaper {
                        sheet_id: *sheet_id,
                        size: old_size,
                        orientation: old_orientation,
                        scale: old_scale,
                    }],
                ))
            }
            Command::AddEntity { sheet_id, entity } => {
                if !self.restoring {
                    validate_entity(
                        entity,
                        self.project
                            .sheet(*sheet_id)
                            .ok_or(CoreError::SheetNotFound(*sheet_id))?,
                    )?;
                }
                let entity = self.checked_mark(entity);
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let id = entity.id();
                if sheet.entities.contains_key(&id) {
                    return Err(CoreError::InvalidCommand(format!(
                        "entity already exists: {id}"
                    )));
                }
                sheet.entities.insert(id, entity.clone());
                Ok((
                    vec![PatchOp::EntityUpserted { sheet_id: *sheet_id, entity }],
                    vec![Command::DeleteEntities {
                        sheet_id: *sheet_id,
                        ids: vec![id],
                    }],
                ))
            }
            Command::AlignFootprints { sheet_id, ids, mode } => {
                let sheet = self.project.sheet(*sheet_id).ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let moves = crate::panel::align_moves(sheet, ids, *mode)?;
                self.apply_footprint_moves(*sheet_id, moves)
            }
            Command::DistributeFootprints { sheet_id, ids, axis, pitch } => {
                let sheet = self.project.sheet(*sheet_id).ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let moves = crate::panel::distribute_moves(sheet, ids, *axis, *pitch)?;
                self.apply_footprint_moves(*sheet_id, moves)
            }
            Command::AddCable { sheet_id, cable } => {
                let sheet = self
                    .project
                    .sheet(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let mut cable = cable.clone();
                let [a, b] = cable.points.as_slice() else {
                    return Err(CoreError::InvalidCommand(
                        "a cable definition line needs exactly two points".into(),
                    ));
                };
                let crossed = crate::cable::crossed_wires(sheet, *a, *b);
                cable.cores = crossed
                    .into_iter()
                    .enumerate()
                    .map(|(i, (wire, color))| crate::model::CableCore {
                        core: (i + 1).to_string(),
                        color,
                        wire: Some(wire),
                        ..Default::default()
                    })
                    .collect();
                cable.device = None;
                if let Some(device) = crate::cable_device::existing(&self.project, &cable.reference, &cable.part_no) {
                    crate::cable_device::continue_cable(&self.project, device, &mut cable);
                }
                if cable.core_count == 0 {
                    cable.core_count = cable.cores.len().max(1);
                }
                self.apply(&Command::AddEntity {
                    sheet_id: *sheet_id,
                    entity: Entity::Cable(cable),
                })
            }
            Command::UpdateEntity { sheet_id, entity } => {
                if !self.restoring {
                    validate_entity(
                        entity,
                        self.project
                            .sheet(*sheet_id)
                            .ok_or(CoreError::SheetNotFound(*sheet_id))?,
                    )?;
                }
                let mut entity = self.checked_mark(entity);
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let id = entity.id();
                // 先に存在確認する: insertしてからエラーにすると、失敗したはずの
                // 更新でエンティティがシートへ紛れ込む
                if !sheet.entities.contains_key(&id) {
                    return Err(CoreError::EntityNotFound(id));
                }
                // 線番の表を知らないクライアントは`number`と`net_name`を落として送る。前の指し先を引き継ぐ
                if let (false, Entity::Wire(new), Some(Entity::Wire(old))) =
                    (self.restoring, &mut entity, sheet.entities.get(&id))
                {
                    if new.number.is_none() && new.net.as_deref().is_some_and(|n| !n.trim().is_empty()) {
                        new.number = old.number;
                        new.net_name = new.net_name.take().or_else(|| old.net_name.clone());
                    }
                }
                let old = sheet
                    .entities
                    .insert(id, entity.clone())
                    .expect("直前に存在確認済み");
                Ok((
                    vec![PatchOp::EntityUpserted { sheet_id: *sheet_id, entity }],
                    vec![Command::UpdateEntity {
                        sheet_id: *sheet_id,
                        entity: old,
                    }],
                ))
            }
            Command::DeleteEntities { sheet_id, ids } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let mut ops = Vec::new();
                let mut inverse = Vec::new();
                let mut removed = std::collections::BTreeSet::new();
                for id in ids {
                    if let Some(old) = sheet.entities.remove(id) {
                        removed.insert(*id);
                        ops.push(PatchOp::EntityRemoved {
                            sheet_id: *sheet_id,
                            id: *id,
                        });
                        inverse.push(Command::AddEntity {
                            sheet_id: *sheet_id,
                            entity: old,
                        });
                    }
                }
                // 復元順は削除の逆順にする。ただし参照を持つもの (ケーブル・引き出し線付きの注記・
                // 銘板・寸法線) は指す相手より後に戻す: 先に戻すと AddEntity の検証が「相手がシートに
                // 無い」で断り、undo が失敗する
                inverse.reverse();
                inverse.sort_by_key(|c| {
                    matches!(c, Command::AddEntity { entity, .. } if !entity.refs().is_empty())
                });
                // 消した要素のFreeCAD対応付けも解除する。戻すのは要素を戻したあと
                let (link_ops, link_inverse) = self.remove_mech_links(&removed);
                ops.extend(link_ops);
                inverse.extend(link_inverse);
                Ok((ops, inverse))
            }
            Command::MoveEntities {
                sheet_id,
                ids,
                dx,
                dy,
            } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let mut ops = Vec::new();
                let mut old = Vec::new();
                for id in ids {
                    if let Some(e) = sheet.entities.get_mut(id) {
                        old.push(e.clone());
                        e.translate(*dx, *dy);
                        ops.push(PatchOp::EntityUpserted {
                            sheet_id: *sheet_id,
                            entity: e.clone(),
                        });
                    }
                }
                Ok((ops, restore_moved(*sheet_id, -dx, -dy, old)))
            }
            Command::RestoreMoved { sheet_id, dx, dy, old } => {
                let exact = self.stepping_history();
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let mut ops = Vec::new();
                let mut replaced = Vec::new();
                for entity in old {
                    let Some(e) = sheet.entities.get_mut(&entity.id()) else { continue };
                    replaced.push(e.clone());
                    if exact {
                        *e = entity.clone();
                    } else {
                        e.translate(*dx, *dy);
                    }
                    ops.push(PatchOp::EntityUpserted { sheet_id: *sheet_id, entity: e.clone() });
                }
                Ok((ops, restore_moved(*sheet_id, -dx, -dy, replaced)))
            }
            Command::TransformEntities {
                sheet_id,
                ids,
                transform,
                follow_wires,
            } => {
                let sheet = self.project.sheet(*sheet_id).ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let commands = crate::transform::transform_commands(
                    sheet,
                    &self.project.wire_parts,
                    ids,
                    transform,
                    *follow_wires,
                )?;
                self.apply_all(&commands)
            }
            Command::SplitStripSymbol { sheet_id, entity_id, poles, to_sheet_id, at } => {
                let split = crate::strip_split::plan(&self.project, *sheet_id, *entity_id, poles, *to_sheet_id, *at)?;
                let (mut ops, mut inverse) = self.apply_all(&split.commands)?;
                for (more, back) in [
                    crate::net_sequence::move_pins(&mut self.project, *entity_id, &split.pins),
                    crate::connection_data::move_pins(&mut self.project, *entity_id, &split.pins),
                ] {
                    ops.extend(more);
                    inverse.extend(back);
                }
                Ok((ops, inverse))
            }
            Command::SetWireParts { wire_parts } => {
                let old = self.project.wire_parts.clone();
                self.project.wire_parts = wire_parts.clone();
                Ok((
                    vec![PatchOp::WirePartsReplaced {
                        wire_parts: wire_parts.clone(),
                    }],
                    vec![Command::SetWireParts { wire_parts: old }],
                ))
            }
            Command::SetPlcAssignments { assignments } => {
                let old = self.project.plc_assignments.clone();
                self.project.plc_assignments = assignments.clone();
                Ok((
                    vec![PatchOp::PlcAssignmentsReplaced {
                        assignments: assignments.clone(),
                    }],
                    vec![Command::SetPlcAssignments { assignments: old }],
                ))
            }
            Command::SetPlcSheetOptions { options } => {
                let old = self.project.plc_generate.clone();
                self.project.plc_generate = options.clone();
                Ok((
                    vec![PatchOp::PlcSheetOptionsChanged { options: options.clone() }],
                    vec![Command::SetPlcSheetOptions { options: old }],
                ))
            }
            Command::SetSimCase { case, at } => {
                let mut stored = case.clone();
                if !self.restoring {
                    let name = case.name.trim();
                    if name.is_empty() {
                        return Err(CoreError::InvalidCommand("計算ケースの名前が空です".into()));
                    }
                    if self.project.sim_cases.iter().any(|c| c.id != case.id && c.name.trim() == name) {
                        return Err(CoreError::InvalidCommand(format!("計算ケース「{name}」は既にあります")));
                    }
                    stored.name = name.to_string();
                }
                let inverse = match self.project.sim_cases.iter().position(|c| c.id == case.id) {
                    Some(i) => {
                        let old = std::mem::replace(&mut self.project.sim_cases[i], stored);
                        Command::SetSimCase { case: old, at: None }
                    }
                    None => {
                        let len = self.project.sim_cases.len();
                        self.project.sim_cases.insert(at.unwrap_or(len).min(len), stored);
                        Command::RemoveSimCase { id: case.id }
                    }
                };
                Ok((vec![PatchOp::SimCasesReplaced { cases: self.project.sim_cases.clone() }], vec![inverse]))
            }
            Command::SetDeviceElectrical { id, values } => {
                let mut parsed = std::collections::BTreeMap::new();
                for (field, value) in values {
                    let value = match value {
                        Some(v) if !self.restoring => Some(crate::electrical::parse_input(*field, v).map_err(|e| {
                            CoreError::InvalidCommand(format!("電気特性 {}: {e}", field.name()))
                        })?),
                        other => other.clone(),
                    };
                    parsed.insert(*field, value);
                }
                let device = self
                    .project
                    .devices
                    .get(id)
                    .ok_or_else(|| CoreError::InvalidCommand(format!("機器 {id} がありません")))?;
                let old: std::collections::BTreeMap<_, _> =
                    parsed.keys().map(|f| (*f, device.electrical.get(f).cloned())).collect();
                let changed: std::collections::BTreeSet<_> = parsed.keys().copied().collect();
                let symbols = if self.restoring {
                    Vec::new()
                } else {
                    crate::electrical::without_shadowing_attrs(&self.project, *id, &changed)
                };
                let mut ops = Vec::new();
                let mut inverse = Vec::new();
                if old != parsed {
                    let device = self.project.devices.get_mut(id).expect("直前に確かめた機器");
                    for (field, value) in parsed {
                        match value {
                            Some(v) => device.electrical.insert(field, v),
                            None => device.electrical.remove(&field),
                        };
                    }
                    ops.push(PatchOp::DeviceUpserted { device: device.clone() });
                    inverse.push(Command::SetDeviceElectrical { id: *id, values: old });
                }
                for (sheet_id, symbol) in symbols {
                    let sheet = self.project.sheet_mut(sheet_id).ok_or(CoreError::SheetNotFound(sheet_id))?;
                    let entity = Entity::Symbol(symbol);
                    let Some(was) = sheet.entities.insert(entity.id(), entity.clone()) else { continue };
                    ops.push(PatchOp::EntityUpserted { sheet_id, entity });
                    inverse.push(Command::UpdateEntity { sheet_id, entity: was });
                }
                Ok((ops, inverse))
            }
            Command::SetElectricalSettings { settings } => {
                if !self.restoring {
                    settings.validate().map_err(CoreError::InvalidCommand)?;
                }
                if *settings == self.project.electrical {
                    return Ok((Vec::new(), Vec::new()));
                }
                let old = std::mem::replace(&mut self.project.electrical, settings.clone());
                Ok((
                    vec![PatchOp::ElectricalSettingsChanged { settings: settings.clone() }],
                    vec![Command::SetElectricalSettings { settings: old }],
                ))
            }
            Command::SetPotential { sheet_id, id, potential } => {
                let entity = crate::potential::with_potential(&self.project, *sheet_id, *id, potential.as_ref())?;
                let sheet = self.project.sheet_mut(*sheet_id).ok_or(CoreError::SheetNotFound(*sheet_id))?;
                if serde_json::to_value(&entity)? == serde_json::to_value(sheet.entities.get(id))? {
                    return Ok((Vec::new(), Vec::new()));
                }
                let was = sheet.entities.insert(*id, entity.clone()).expect("直前に確かめた対象");
                Ok((
                    vec![PatchOp::EntityUpserted { sheet_id: *sheet_id, entity }],
                    vec![Command::UpdateEntity { sheet_id: *sheet_id, entity: was }],
                ))
            }
            Command::RemoveSimCase { id } => {
                let Some(i) = self.project.sim_cases.iter().position(|c| c.id == *id) else {
                    return Err(CoreError::InvalidCommand(format!("計算ケース {id} がありません")));
                };
                let old = self.project.sim_cases.remove(i);
                Ok((
                    vec![PatchOp::SimCasesReplaced { cases: self.project.sim_cases.clone() }],
                    vec![Command::SetSimCase { case: old, at: Some(i) }],
                ))
            }
            Command::SetFrameTemplate { frame_template } => {
                let old = self.project.frame_template.clone();
                self.project.frame_template = frame_template.clone();
                Ok((
                    vec![PatchOp::FrameTemplateChanged {
                        frame_template: frame_template.clone(),
                    }],
                    vec![Command::SetFrameTemplate {
                        frame_template: old,
                    }],
                ))
            }
            Command::SetTextFont { text_font } => {
                if let Some(tf) = text_font.as_ref().filter(|_| !self.restoring) {
                    if crate::stroke_font::font(&tf.id).is_none() {
                        return Err(CoreError::InvalidCommand(format!("同梱していない書体です: {}", tf.id)));
                    }
                    if let Some(k) = tf.stretch {
                        if !crate::model::is_text_spacing(k) {
                            return Err(CoreError::InvalidCommand(format!(
                                "text stretch out of range: {k} (expected {}..{})",
                                crate::model::MIN_TEXT_SPACING,
                                crate::model::MAX_TEXT_SPACING
                            )));
                        }
                    }
                    if let Some(k) = tf.spacing {
                        if !crate::model::is_text_spacing(k) {
                            return Err(CoreError::InvalidCommand(format!(
                                "text spacing out of range: {k} (expected {}..{})",
                                crate::model::MIN_TEXT_SPACING,
                                crate::model::MAX_TEXT_SPACING
                            )));
                        }
                    }
                    if let Some(pen) = tf.pen_mm {
                        if !pen.is_finite() || pen < crate::model::MIN_TEXT_PEN_MM || pen > crate::model::MAX_TEXT_PEN_MM {
                            return Err(CoreError::InvalidCommand(format!(
                                "text pen out of range: {pen} (expected {}..{} mm)",
                                crate::model::MIN_TEXT_PEN_MM,
                                crate::model::MAX_TEXT_PEN_MM
                            )));
                        }
                    }
                }
                let old = std::mem::replace(&mut self.project.text_font, text_font.clone());
                Ok((
                    vec![PatchOp::TextFontChanged { text_font: text_font.clone() }],
                    vec![Command::SetTextFont { text_font: old }],
                ))
            }
            Command::RenumberWires { sheet_id, mode, start, fixed, wires } => {
                if let Some(id) = sheet_id {
                    if self.project.sheet(*id).is_none() {
                        return Err(CoreError::SheetNotFound(*id));
                    }
                }
                let fixed: std::collections::BTreeSet<String> = fixed.iter().cloned().collect();
                let mut ops = Vec::new();
                let mut inverse = Vec::new();
                // 同じまとまりの前の編集で書いた線番は、採番の前に手動として表へ入れる
                let written = crate::number_table::unsettled(&self.project);
                if !written.is_empty() {
                    let state = crate::wire_number::WireNumberState::Manual;
                    self.reconcile_wire_numbers(&written, state, Default::default(), &mut ops, &mut inverse);
                }
                if crate::connection_number::per_connection(&self.project, *sheet_id) {
                    let (o, inv, changed) =
                        crate::connection_number::renumber(&mut self.project, *sheet_id, wires, *mode, *start, &fixed);
                    self.renumber_report.changes(changed);
                    ops.extend(o);
                    inverse.splice(0..0, inv);
                    return Ok((ops, inverse));
                }
                // 前に接続ごとに付けた番号が残っていれば、先にネットの配線へ移す
                let moved = !self.project.sheet(sheet_id.unwrap_or_default()).is_some_and(|s| s.is_variant())
                    && crate::connection_number::has_numbers(&self.project);
                if moved {
                    let wanted =
                        |w: &(SheetId, EntityId)| sheet_id.is_none_or(|s| w.0 == s) && (wires.is_empty() || wires.contains(&w.1));
                    let part = sheet_id.is_some() || !wires.is_empty();
                    let (o, inv) = crate::connection_number::push_down(&mut self.project, part.then_some(&wanted));
                    self.nets.forget_numbers();
                    ops.extend(o);
                    inverse.splice(0..0, inv);
                }
                // プレビュー (`wire_no::preview_renumber`) と同じ計画を書き込む
                let plan = crate::wire_no::plan_renumber(&self.project, *sheet_id, wires, *mode, *start, &fixed);
                self.renumber_report.add(&self.project, *sheet_id, &plan);
                let mut touched = Vec::new();
                for (id, numbers) in plan {
                    let (mut o, inv) = self.apply_wire_numbers(id, &numbers)?;
                    touched.extend(numbers.iter().map(|n| (id, n.wire_id)));
                    ops.append(&mut o);
                    inverse.splice(0..0, inv);
                }
                let state = crate::wire_number::WireNumberState::Auto;
                self.reconcile_wire_numbers(&touched, state, Default::default(), &mut ops, &mut inverse);
                if *mode == crate::wire_no::RenumberMode::Renumber {
                    let journal = crate::number_table::mark_renumbered(&mut self.project, &touched, &fixed);
                    self.finish_wire_numbers(journal, &mut ops, &mut inverse);
                }
                if moved {
                    let (o, inv) = crate::connection_number::drop_unused(&mut self.project);
                    self.nets.forget_numbers();
                    ops.extend(o);
                    inverse.splice(0..0, inv);
                }
                Ok((ops, inverse))
            }
            Command::SetWireNumbering { rule } => {
                rule.validate().map_err(|m| CoreError::InvalidCommand(m.to_string()))?;
                if self.project.wire_numbering == *rule {
                    return Ok((Vec::new(), Vec::new()));
                }
                let old = std::mem::replace(&mut self.project.wire_numbering, rule.clone());
                // ネットの分け方が書式で変わる
                self.nets = Default::default();
                Ok((
                    vec![PatchOp::WireNumberingChanged { rule: rule.clone() }],
                    vec![Command::SetWireNumbering { rule: old }],
                ))
            }
            Command::SetWireNumbers { sheet_id, numbers } => {
                // 元に戻すときは配線1本ずつ、編集では配線のネット全体に付ける
                if self.restoring {
                    return self.apply_wire_numbers(*sheet_id, numbers);
                }
                if self.project.sheet(*sheet_id).is_none() {
                    return Err(CoreError::SheetNotFound(*sheet_id));
                }
                let blank = |number: &Option<String>| number.as_deref().is_none_or(|n| n.trim().is_empty());
                if numbers.iter().any(|n| n.fixed == Some(true) && blank(&n.number)) {
                    return Err(CoreError::InvalidCommand("線番の無い配線は確定できません".to_string()));
                }
                let set = crate::number_table::set_numbers_of_nets;
                if crate::connection_number::per_connection(&self.project, Some(*sheet_id)) {
                    let (mut ops, mut inverse) = (Vec::new(), Vec::new());
                    // 途中の配線に付けられなければ、先に付けた分も戻す
                    let before = (numbers.len() > 1).then(|| self.project.clone());
                    for edit in numbers {
                        self.nets.forget_numbers();
                        let legacy = crate::connection_number::set_legacy(&mut self.project, edit).inspect_err(|_| {
                            if let Some(before) = &before {
                                self.project = before.clone();
                                self.nets = Default::default();
                            }
                        })?;
                        let (o, inv) = match legacy {
                            Some(done) => done,
                            None => set(&mut self.project, &mut self.nets, *sheet_id, std::slice::from_ref(edit)),
                        };
                        ops.extend(o);
                        inverse.splice(0..0, inv);
                    }
                    self.nets.forget_numbers();
                    return Ok((ops, inverse));
                }
                let edited = |w: &(SheetId, EntityId)| w.0 == *sheet_id && numbers.iter().any(|n| n.wire_id == w.1);
                self.on_nets(edited, |project, nets| Ok(set(project, nets, *sheet_id, numbers)))
            }
            Command::SetWireNumber { anchors, text, state, allow_duplicate, change_issued } => {
                if !self.restoring && crate::connection_number::per_connection(&self.project, None) {
                    let done = crate::connection_number::set_number(
                        &mut self.project, anchors, text, *state, *allow_duplicate, *change_issued,
                    )?;
                    if let Some(done) = done {
                        self.nets.forget_numbers();
                        return Ok(done);
                    }
                }
                let allowed = crate::number_table::Allowed { duplicate: *allow_duplicate, issued: *change_issued };
                if !*allow_duplicate && !self.restoring && crate::connection_number::used_elsewhere(&self.project, anchors, text.trim()) {
                    return Err(CoreError::InvalidCommand(format!("線番 {} は別の接続で使われています", text.trim())));
                }
                self.on_nets(|w| anchors.contains(&w.1), |project, nets| {
                    crate::number_table::set_number(project, nets, anchors, text, *state, allowed)
                })
            }
            Command::SetWireNumberState { ids, state } => {
                crate::number_table::set_state(&mut self.project, ids, *state)
            }
            Command::RestoreWireNumbers { .. } if !self.restoring => {
                Err(CoreError::InvalidCommand("restore_wire_numbers は元に戻す操作だけが使います".to_string()))
            }
            Command::RestoreWireNumbers { numbers, wires } => {
                Ok(crate::number_table::restore(&mut self.project, numbers, wires))
            }
            Command::RenumberPanelItems { sheet_id } => {
                let sheet = self
                    .project
                    .sheet(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let numbers: Vec<PanelItemNumber> = crate::panel::renumber_plan(sheet)
                    .into_iter()
                    .map(|(footprint_id, item_no)| PanelItemNumber {
                        footprint_id,
                        item_no,
                    })
                    .collect();
                self.apply_panel_item_numbers(*sheet_id, &numbers)
            }
            Command::SetPanelItemNumbers { sheet_id, numbers } => {
                self.apply_panel_item_numbers(*sheet_id, numbers)
            }
            Command::RenumberTerminals { sheet_id, entity_id, start, step, prefix } => {
                let sheet = self.project.sheet(*sheet_id).ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let Some(Entity::Symbol(inst)) = sheet.entities.get(entity_id) else {
                    return Err(CoreError::EntityNotFound(*entity_id));
                };
                require_terminal_block(&inst.symbol_id)?;
                let keys: Vec<String> = crate::strip::group(&self.project, *sheet_id, *entity_id)
                    .into_iter()
                    .flat_map(|(_, _, keys)| keys)
                    .collect();
                let plan = crate::terminal_chart::terminal_renumber_plan(&keys, *start, *step, prefix);
                self.apply_terminal_numbers(*sheet_id, *entity_id, Some(plan))
            }
            Command::SetTerminalNumbers { sheet_id, entity_id, numbers } => {
                self.apply_terminal_numbers(*sheet_id, *entity_id, numbers.clone())
            }
            Command::SetTerminalLevels { sheet_id, entity_id, levels } => {
                self.apply_strip_levels(*sheet_id, *entity_id, *levels)
            }
            Command::RestoreTerminalAttrs { sheet_id, entity_id, left, old } => {
                self.apply_restore_terminal_attrs(*sheet_id, *entity_id, left, old)
            }
            Command::InsertSpareTerminals { sheet_id, entity_id, after, count, renumber_following } => self
                .apply_insert_spare_terminals(
                    *sheet_id,
                    *entity_id,
                    after.as_deref(),
                    *count,
                    *renumber_following,
                ),
            Command::SetProjectMeta {
                name,
                no,
                company,
                drawing_no,
                title,
            } => self.apply_project_meta(name, no, company, drawing_no, title),
            Command::SetMechLink { link } => {
                let mut link = link.clone();
                if !self.restoring {
                    link.entity_id = crate::mech::mech_key(&self.project, link.entity_id);
                }
                let links = &mut self.project.mech_links;
                let mut inverse = vec![Command::RemoveMechLink { entity_id: link.entity_id }];
                if let Some(index) = links.iter().position(|l| l.entity_id == link.entity_id) {
                    // 更新したものは末尾へ移るので、元に戻すときは元の位置へ入れ直す
                    inverse.push(Command::RestoreMechLink { link: links.remove(index), index });
                }
                links.push(link.clone());
                Ok((
                    vec![PatchOp::MechLinksReplaced {
                        mech_links: self.project.mech_links.clone(),
                    }],
                    inverse,
                ))
            }
            Command::RemoveMechLink { entity_id } => {
                let found = |key: EntityId| self.project.mech_links.iter().position(|l| l.entity_id == key);
                let mapped = || (!self.restoring).then(|| found(crate::mech::mech_key(&self.project, *entity_id))).flatten();
                let Some(index) = found(*entity_id).or_else(mapped) else {
                    // 巻き戻しでは、要素の削除と一緒に対応付けがすでに解除されていることがある
                    if self.restoring {
                        return Ok((Vec::new(), Vec::new()));
                    }
                    return Err(CoreError::EntityNotFound(*entity_id));
                };
                let old = self.project.mech_links.remove(index);
                Ok((
                    vec![PatchOp::MechLinksReplaced {
                        mech_links: self.project.mech_links.clone(),
                    }],
                    vec![Command::RestoreMechLink { link: old, index }],
                ))
            }
            Command::RestoreMechLink { link, index } => {
                let links = &mut self.project.mech_links;
                if links.iter().any(|l| l.entity_id == link.entity_id) {
                    return Err(CoreError::InvalidCommand(format!(
                        "mech link already exists: {}",
                        link.entity_id
                    )));
                }
                links.insert((*index).min(links.len()), link.clone());
                Ok((
                    vec![PatchOp::MechLinksReplaced {
                        mech_links: links.clone(),
                    }],
                    vec![Command::RemoveMechLink { entity_id: link.entity_id }],
                ))
            }
            Command::SetTagStyle { style, prefix_set } => {
                crate::device_edit::set_tag_style(&mut self.project, *style, *prefix_set, self.restoring)
            }
            Command::UpdateDevice { id, tag, parts, description, attrs, tag_fixed } => {
                let change = crate::device_edit::DeviceChange {
                    tag: tag.as_ref(),
                    parts: parts.as_deref(),
                    description: description.as_deref(),
                    attrs: attrs.as_ref(),
                    tag_fixed: *tag_fixed,
                };
                crate::device_edit::update(&mut self.project, *id, change, self.restoring)
            }
            Command::SetCableCores { cable, cores } => {
                crate::cable_device::set_cores(&mut self.project, *cable, cores, self.restoring)
            }
            Command::AssignCore { cable, core, end_a, end_b } => {
                let Some((sheet_id, mut drawing)) = crate::cable_device::run_drawing(&self.project, *cable, core.trim())
                else {
                    return Err(CoreError::InvalidCommand("1本線で描いたケーブルがありません".into()));
                };
                let at = drawing.cores.iter().position(|k| k.core.trim() == core.trim());
                match (at, end_a.is_none() && end_b.is_none()) {
                    (Some(i), true) => {
                        drawing.cores.remove(i);
                    }
                    (None, true) => {}
                    (Some(i), false) => {
                        drawing.cores[i].end_a.clone_from(end_a);
                        drawing.cores[i].end_b.clone_from(end_b);
                    }
                    (None, false) => {
                        let def = self
                            .project
                            .devices
                            .get(cable)
                            .and_then(|d| d.content.cable())
                            .and_then(|c| c.cores.iter().find(|c| c.key == core.trim()));
                        drawing.cores.push(crate::model::CableCore {
                            core: core.trim().to_string(),
                            color: def.map(|d| d.color.clone()).unwrap_or_default(),
                            sq: def.and_then(|d| d.sq),
                            end_a: end_a.clone(),
                            end_b: end_b.clone(),
                            ..Default::default()
                        });
                    }
                }
                self.apply(&Command::UpdateEntity { sheet_id, entity: Entity::Cable(drawing) })
            }
            Command::SetStripTerminals { id, terminals } => {
                crate::strip::set(&mut self.project, *id, self.restoring, |c| c.terminals.clone_from(terminals))
            }
            Command::SetStripJumpers { id, jumpers } => {
                crate::strip::set(&mut self.project, *id, self.restoring, |c| c.jumpers.clone_from(jumpers))
            }
            Command::SetStripAccessories { id, accessories } => {
                crate::strip::set(&mut self.project, *id, self.restoring, |c| c.accessories.clone_from(accessories))
            }
            Command::SetStripSides { id, sides } => {
                crate::strip::set(&mut self.project, *id, self.restoring, |c| c.sides.clone_from(sides))
            }
            Command::RenumberDevices { scope, start, overrides } => {
                crate::device_edit::renumber(&mut self.project, scope, *start, overrides)
            }
            Command::MoveToDevice { sheet_id, entity_id, reference, aspects } => {
                use crate::device_edit::Move;
                let moved =
                    crate::device_edit::moved_symbol(&self.project, *sheet_id, *entity_id, reference, aspects.as_ref())?;
                match moved {
                    Move::Stay => Ok((Vec::new(), Vec::new())),
                    Move::Rename { id, tag } => self.apply(&Command::UpdateDevice {
                        id,
                        tag: Some(tag),
                        parts: None,
                        description: None,
                        attrs: None,
                        tag_fixed: None,
                    }),
                    Move::To { symbol, made } => {
                        let entity = Entity::Symbol(symbol);
                        let (mut ops, mut inverse) =
                            self.apply(&Command::UpdateEntity { sheet_id: *sheet_id, entity })?;
                        if let Some(device) = made {
                            let id = device.id;
                            self.project.devices.insert(id, device.clone());
                            ops.insert(0, PatchOp::DeviceUpserted { device });
                            inverse.push(Command::RestoreDevices { devices: Vec::new(), remove: vec![id], links: Vec::new() });
                        }
                        Ok((ops, inverse))
                    }
                }
            }
            Command::RestoreTags { devices, texts } => {
                if !self.restoring {
                    return Err(CoreError::InvalidCommand("restore_tags is used by undo only".into()));
                }
                Ok(crate::device_edit::restore(&mut self.project, devices, texts))
            }
            Command::SetDeviceFunctions { id, functions } => {
                let restoring = self.restoring;
                let device = self.project.devices.get(id).ok_or_else(|| {
                    CoreError::InvalidCommand(format!("機器がありません: {id}"))
                })?;
                let mut functions = functions.clone();
                if !restoring {
                    crate::device_table::check_functions(&self.project, *id, &mut functions)?;
                }
                let mut device = device.clone();
                let old = std::mem::replace(&mut device.functions, functions);
                self.project.devices.insert(*id, device.clone());
                Ok((
                    vec![PatchOp::DeviceUpserted { device }],
                    vec![Command::SetDeviceFunctions { id: *id, functions: old }],
                ))
            }
            Command::PlaceFunction { sheet_id, entity_id, function } => {
                if !self.restoring {
                    crate::device_table::check_place(&self.project, *sheet_id, *entity_id, function.as_deref())?;
                }
                let sheet = self.project.sheet_mut(*sheet_id).ok_or(CoreError::SheetNotFound(*sheet_id))?;
                let Some(Entity::Symbol(s)) = sheet.entities.get_mut(entity_id) else {
                    return Err(CoreError::InvalidCommand(format!("シンボルがありません: {entity_id}")));
                };
                let old = Entity::Symbol(s.clone());
                s.function = function.clone();
                let entity = Entity::Symbol(s.clone());
                Ok((
                    vec![PatchOp::EntityUpserted { sheet_id: *sheet_id, entity }],
                    vec![Command::UpdateEntity { sheet_id: *sheet_id, entity: old }],
                ))
            }
            Command::RestoreDevices { devices, remove, links } => {
                if !self.restoring {
                    return Err(CoreError::InvalidCommand(
                        "restore_devices is used by undo only".into(),
                    ));
                }
                let exact = !self.reverting;
                let mut ops = Vec::new();
                let mut old = Vec::new();
                let mut added = Vec::new();
                for device in devices {
                    if !exact && self.project.devices.contains_key(&device.id) {
                        continue;
                    }
                    match self.project.devices.insert(device.id, device.clone()) {
                        Some(before) => old.push(before),
                        None => added.push(device.id),
                    }
                    ops.push(PatchOp::DeviceUpserted { device: device.clone() });
                }
                for id in remove.iter().filter(|_| exact) {
                    if let Some(before) = self.project.devices.remove(id) {
                        old.push(before);
                        ops.push(PatchOp::DeviceRemoved { id: *id });
                    }
                }
                let mut old_links = Vec::new();
                for link in links.iter().filter(|_| exact) {
                    let sheet = self.project.sheet_mut(link.sheet_id);
                    let entity = sheet.and_then(|s| s.entities.get_mut(&link.entity_id));
                    let Some(Entity::Symbol(s)) = entity else { continue };
                    old_links.push(crate::device::DeviceLink {
                        device: std::mem::replace(&mut s.device, link.device),
                        function: std::mem::replace(&mut s.function, link.function.clone()),
                        ..link.clone()
                    });
                    ops.push(PatchOp::EntityUpserted { sheet_id: link.sheet_id, entity: Entity::Symbol(s.clone()) });
                }
                let inverse = if ops.is_empty() {
                    Vec::new()
                } else {
                    vec![Command::RestoreDevices { devices: old, remove: added, links: old_links }]
                };
                Ok((ops, inverse))
            }
            Command::SetWireLengths { sheet_id, lengths } => {
                let sheet = self
                    .project
                    .sheet_mut(*sheet_id)
                    .ok_or(CoreError::SheetNotFound(*sheet_id))?;
                // 先に**全ての**wire_idを検査する。1件でも配線として見つからなければ、
                // 何も書き換えずに`Err`を返す(全か無か)。書き換えたあとで失敗すると、
                // その編集は履歴に積まれないのでundoで戻せない図面が残ってしまう。
                for WireLength { wire_id, .. } in lengths {
                    if !matches!(sheet.entities.get(wire_id), Some(Entity::Wire(_))) {
                        return Err(CoreError::EntityNotFound(*wire_id));
                    }
                }
                let mut ops = Vec::new();
                let mut old = Vec::new();
                for WireLength { wire_id, length_m, source } in lengths {
                    // 上の検査で配線であることを確認済み。
                    let Some(Entity::Wire(w)) = sheet.entities.get_mut(wire_id) else {
                        continue;
                    };
                    if w.length_m == *length_m && w.length_source == *source {
                        continue;
                    }
                    old.push(WireLength {
                        wire_id: *wire_id,
                        length_m: w.length_m,
                        source: w.length_source,
                    });
                    w.length_m = *length_m;
                    w.length_source = *source;
                    ops.push(PatchOp::EntityUpserted {
                        sheet_id: *sheet_id,
                        entity: Entity::Wire(w.clone()),
                    });
                }
                // 同じ配線が2回あっても最初の値へ戻るよう、変えたのと逆の順に戻す
                old.reverse();
                // 1本も変わらなかったら逆コマンドも空にする(無駄なundoの段を作らない)。
                let inverse = if old.is_empty() {
                    Vec::new()
                } else {
                    vec![Command::SetWireLengths {
                        sheet_id: *sheet_id,
                        lengths: old,
                    }]
                };
                Ok((ops, inverse))
            }
        }
    }

    /// 図面へ書く要素の写し。線番の無い配線の確定の印は外す。履歴を戻す適用では、覚えた内容のまま書く。
    fn checked_mark(&self, entity: &Entity) -> Entity {
        let mut entity = entity.clone();
        if !self.stepping_history() {
            clear_stray_mark(&mut entity);
        }
        entity
    }

    /// `entity_ids`を指すFreeCAD対応付けを解除する (要素・シートの削除で使う)。履歴を1段ずつ戻す適用では
    /// 何もしない: 編集が変えた対応付けは専用の逆コマンドが戻すので、残っているのは編集の前からあったもの。
    /// 逆コマンドは解除した対応付けを元の位置へ戻すもの。元の位置の小さい順に並べてあるので、
    /// 順に適用すると一覧の並びが元どおりになる。
    fn remove_mech_links(
        &mut self,
        entity_ids: &std::collections::BTreeSet<EntityId>,
    ) -> (Vec<PatchOp>, Vec<Command>) {
        if self.stepping_history() {
            return (Vec::new(), Vec::new());
        }
        let mut inverse = Vec::new();
        let mut index = 0;
        self.project.mech_links.retain(|link| {
            let remove = entity_ids.contains(&link.entity_id);
            if remove {
                inverse.push(Command::RestoreMechLink { link: link.clone(), index });
            }
            index += 1;
            !remove
        });
        if inverse.is_empty() {
            return (Vec::new(), inverse);
        }
        let ops = vec![PatchOp::MechLinksReplaced {
            mech_links: self.project.mech_links.clone(),
        }];
        (ops, inverse)
    }

    /// [`Command::SetProjectMeta`]の適用: プロジェクト単位の欄(名前・番号)は1つの
    /// [`PatchOp::ProjectMetaChanged`]で、表題欄の欄は**シートごとに**
    /// [`PatchOp::SheetMetaUpdated`]で届く。逆コマンドも同じ形に分かれるので、
    /// undoはプロジェクト単位の値とシートごとの表題欄をそれぞれ正しい元の値へ戻す。
    fn apply_project_meta(
        &mut self,
        name: &Option<String>,
        no: &Option<Option<String>>,
        company: &Option<String>,
        drawing_no: &Option<String>,
        title: &Option<String>,
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        let mut ops = Vec::new();
        let mut inverse = Vec::new();

        let mut inv_name = None;
        let mut inv_no = None;
        if let Some(n) = name {
            inv_name = Some(self.project.name.clone());
            self.project.name = n.clone();
        }
        if let Some(next) = no {
            // 「未設定」も1つの状態なので、そのまま逆コマンドへ持たせる
            // (undoで空文字にすり替わらない・nullで番号を消せる)
            inv_no = Some(self.project.no.clone());
            self.project.no = next.clone();
        }
        if inv_name.is_some() || inv_no.is_some() {
            ops.push(PatchOp::ProjectMetaChanged {
                name: self.project.name.clone(),
                no: self.project.no.clone(),
            });
            inverse.push(Command::SetProjectMeta {
                name: inv_name,
                no: inv_no,
                company: None,
                drawing_no: None,
                title: None,
            });
        }

        if company.is_some() || drawing_no.is_some() || title.is_some() {
            // 図番はシートごとに変えられる (SetTitleBlock) ので、書き換えるのは
            // 空のシートと共通の図番のシートだけ
            let common = common_drawing_no(&self.project.sheets);
            for sheet in &mut self.project.sheets {
                let old_tb = sheet.title_block.clone();
                if let Some(c) = company {
                    sheet.title_block.company = c.clone();
                }
                if let Some(d) = drawing_no {
                    let current = &sheet.title_block.drawing_no;
                    if current.is_empty() || common.as_ref() == Some(current) {
                        sheet.title_block.drawing_no = d.clone();
                    }
                }
                if let Some(t) = title {
                    sheet.title_block.title = t.clone();
                }
                let tb = &sheet.title_block;
                // この3欄しか書き換えないので、同じならこのシートは何も変わっていない
                if (&tb.company, &tb.drawing_no, &tb.title)
                    != (&old_tb.company, &old_tb.drawing_no, &old_tb.title)
                {
                    ops.push(PatchOp::SheetMetaUpdated { sheet: sheet_meta(sheet) });
                    inverse.push(Command::SetTitleBlock {
                        sheet_id: sheet.id,
                        title_block: old_tb,
                    });
                }
            }
        }

        Ok((ops, inverse))
    }

    /// 指定フットプリントのアイテム番号を書き換える。値が変わるものだけをpatch・
    /// 逆コマンドに含める (同じ番号を振り直しても無駄なundoの段を作らない)。
    fn apply_panel_item_numbers(
        &mut self,
        sheet_id: SheetId,
        numbers: &[PanelItemNumber],
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        let sheet = self
            .project
            .sheet_mut(sheet_id)
            .ok_or(CoreError::SheetNotFound(sheet_id))?;
        let mut ops = Vec::new();
        let mut old = Vec::new();
        for PanelItemNumber {
            footprint_id,
            item_no,
        } in numbers
        {
            let Some(Entity::Footprint(fp)) = sheet.entities.get_mut(footprint_id) else {
                continue;
            };
            if fp.item_no == *item_no {
                continue;
            }
            old.push(PanelItemNumber {
                footprint_id: *footprint_id,
                item_no: fp.item_no,
            });
            fp.item_no = *item_no;
            ops.push(PatchOp::EntityUpserted {
                sheet_id,
                entity: Entity::Footprint(fp.clone()),
            });
        }
        // 同じ部品が2回あっても最初の値へ戻るよう、変えたのと逆の順に戻す
        old.reverse();
        let inverse = if old.is_empty() {
            Vec::new()
        } else {
            vec![Command::SetPanelItemNumbers {
                sheet_id,
                numbers: old,
            }]
        };
        Ok((ops, inverse))
    }

    /// 端子台1台の端子番号 (`attrs["terminal_numbers"]`) を書き換える。同時に
    /// `attrs["jumpers"]`・`attrs["pin_groups"]`の端子番号も新しい表示ラベルへ追従させる
    /// (`RenumberTerminals`/`SetTerminalNumbers`の共通実装)。
    ///
    /// `numbers`がSomeなら個数・重複・空要素を検証し、1つでも満たさなければ図面を変えずに
    /// エラーを返す (部分適用しない)。検証・計算をすべて終えてから書き込むので、
    /// エラー時は`self.project`に一切触れない。
    fn apply_terminal_numbers(
        &mut self,
        sheet_id: SheetId,
        entity_id: EntityId,
        numbers: Option<Vec<String>>,
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        self.terminal_symbol(sheet_id, entity_id)?;
        // 複数のシンボルで描く端子台は、全部のシンボルの端子をまとめて扱う
        let group = crate::strip::group(&self.project, sheet_id, entity_id);
        let mut old_display = Vec::new();
        let mut keys = Vec::new();
        for (sheet_id, id, k) in &group {
            let (inst, def) = self.terminal_symbol(*sheet_id, *id)?;
            old_display.extend(crate::terminal_chart::terminal_numbers_of_instance(&def, &inst.attrs));
            keys.extend(k.iter().cloned());
        }
        let new_display = match &numbers {
            Some(v) => {
                if !crate::terminal_chart::valid_terminal_numbers(v, keys.len()) {
                    return Err(CoreError::InvalidCommand(format!(
                        "端子番号は{}個・重複なし・空欄なしで指定してください (要素に「,」は使えません)",
                        keys.len()
                    )));
                }
                crate::terminal_chart::trimmed_terminal_numbers(v)
            }
            None => keys.clone(),
        };

        if new_display == old_display {
            return Ok((Vec::new(), Vec::new()));
        }

        let rename: std::collections::BTreeMap<String, String> =
            old_display.iter().cloned().zip(new_display.iter().cloned()).collect();
        // ここまでは読み取りだけ。検証・計算が済んだので、ここから先だけ書き込む
        let (mut ops, mut inverse) = (Vec::new(), Vec::new());
        let mut rest = new_display.as_slice();
        for (sheet_id, id, keys) in group {
            let (mine, tail) = rest.split_at(keys.len());
            rest = tail;
            let (inst, def) = self.terminal_symbol(sheet_id, id)?;
            let old = TerminalBlockState::of(inst);
            let default = numbers.is_none() && mine == crate::terminal_chart::terminal_numbers_of(&def);
            let sheet = self.project.sheet_mut(sheet_id).expect("直前に存在を確認済み");
            let Some(Entity::Symbol(inst)) = sheet.entities.get_mut(&id) else {
                unreachable!("直前に存在を確認済み");
            };
            let attr = crate::terminal_chart::TERMINAL_NUMBERS_ATTR;
            if default {
                inst.attrs.remove(attr);
            } else {
                inst.attrs.insert(attr.to_string(), mine.join(","));
            }
            follow_terminal_labels(&mut inst.attrs, &rename);

            ops.push(PatchOp::EntityUpserted { sheet_id, entity: Entity::Symbol(inst.clone()) });
            // 逆コマンドは変えた属性だけを変更前の値へ戻す (後から動かした位置などには触れない)
            let left = TerminalBlockState::of(inst);
            inverse.push(Command::RestoreTerminalAttrs { sheet_id, entity_id: id, left, old });
        }
        inverse.reverse();
        Ok((ops, inverse))
    }

    /// [`Command::SetTerminalLevels`]: 端子台を描く全部のシンボルの段数を変える。
    /// どれか1つで変えられなければ何も変えない。
    fn apply_strip_levels(&mut self, sheet_id: SheetId, entity_id: EntityId, levels: usize) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        self.terminal_symbol(sheet_id, entity_id)?;
        let group = crate::strip::group(&self.project, sheet_id, entity_id);
        if group.len() < 2 {
            return self.apply_terminal_levels(sheet_id, entity_id, levels);
        }
        let snapshot = self.project.clone();
        let (mut ops, mut inverse) = (Vec::new(), Vec::new());
        for (sheet_id, id, _) in group {
            match self.apply_terminal_levels(sheet_id, id, levels) {
                Ok((o, i)) => {
                    ops.extend(o);
                    inverse.splice(0..0, i);
                }
                Err(e) => {
                    self.nets = Default::default();
                    self.project = snapshot;
                    return Err(e);
                }
            }
        }
        Ok((ops, inverse))
    }

    /// 端子台のシンボルとその定義。
    fn terminal_symbol(&self, sheet_id: SheetId, entity_id: EntityId) -> Result<(&SymbolInstance, crate::symbol::SymbolDef)> {
        let sheet = self.project.sheet(sheet_id).ok_or(CoreError::SheetNotFound(sheet_id))?;
        let Some(Entity::Symbol(inst)) = sheet.entities.get(&entity_id) else {
            return Err(CoreError::EntityNotFound(entity_id));
        };
        let def = crate::symbol::resolve_symbol(&inst.symbol_id)
            .ok_or_else(|| CoreError::SymbolNotFound(inst.symbol_id.clone()))?;
        require_terminal_block(&inst.symbol_id)?;
        Ok((inst, def))
    }

    /// 端子台1台の段数 (`symbol_id`の`terminal_block_{n}p` <-> `terminal_block_{n}p_{levels}l`)
    /// を変える (Task 3 多段端子の生成・解除)。`RenumberTerminals`/`SetTerminalNumbers`と同様、
    /// 検証・計算をすべて終えてから書き込むので、エラー時は`self.project`に一切触れない。
    ///
    /// **段aのピンは用紙上の同じ座標に留まる**: 段の列は原点を中心に左右対称に並ぶので
    /// (フェーズ6のジオメトリ。[`crate::symbol::TERMINAL_LEVEL_PITCH`])、段数が変わると
    /// 段aの列の中心が動いてしまう。そのぶんだけインスタンスの`at`を逆向きに平行移動して
    /// ([`crate::symbol::level_origin_shift`] を回転・反転を通した向きで足す)、段aの端子に
    /// 繋がっていた配線が黙って別の段の端子へ繋ぎ変わったり宙に浮いたりしないようにする。
    /// 逆コマンド ([`Command::RestoreTerminalAttrs`]) は同じ計算を逆向きに行うので、`symbol_id`と`at`が
    /// 1回のundoでそろって戻る。
    ///
    /// 段を増やすときは常に成功する (極ごとに段aのラベルを土台に段記号を付け足すだけ)。
    /// 段を減らして**消える段に参照が残っていれば**図面を一切変えずにエラーを返す:
    /// 消えるピンの座標に何か載っていれば (配線・ネットラベル・ジャンクション・他シンボルの
    /// ピン。[`crate::netlist::point_is_attached`]) 結線ありと見なし、その段の端子番号を指す
    /// ジャンパ・ピングループ・付属品指定・内外の入れ替えも拒否する。`mates_with`はコネクタ一族
    /// だけが対象で端子台は最初から対象外 ([`crate::mate::is_connector_instance`]) なので、
    /// ここでは確認しない。
    fn apply_terminal_levels(
        &mut self,
        sheet_id: SheetId,
        entity_id: EntityId,
        levels: usize,
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        let sheet = self.project.sheet(sheet_id).ok_or(CoreError::SheetNotFound(sheet_id))?;
        let Some(Entity::Symbol(inst)) = sheet.entities.get(&entity_id) else {
            return Err(CoreError::EntityNotFound(entity_id));
        };
        let new_id = crate::terminal_chart::multilevel_id(&inst.symbol_id, levels)
            .map_err(CoreError::InvalidCommand)?;
        if new_id == inst.symbol_id {
            // 今と同じ段数を指定したら何もしない (無駄なundoの段を作らない)
            return Ok((Vec::new(), Vec::new()));
        }
        let old_def = crate::symbol::resolve_symbol(&inst.symbol_id)
            .ok_or_else(|| CoreError::SymbolNotFound(inst.symbol_id.clone()))?;
        let new_def =
            crate::symbol::resolve_symbol(&new_id).ok_or_else(|| CoreError::SymbolNotFound(new_id.clone()))?;

        let (poles, old_levels) = crate::terminal_chart::poles_and_levels_of(&inst.symbol_id);
        let old_display = crate::terminal_chart::terminal_numbers_of_instance(&old_def, &inst.attrs);
        let had_override = crate::terminal_chart::terminal_numbers_override(&old_def, &inst.attrs).is_some();
        let new_display =
            crate::terminal_chart::relabel_for_levels(&old_display, poles, old_levels, levels);
        // 書き込む前に必ず検証する (Task 3再レビューの持ち越し): relabel_for_levelsが土台を
        // 取り違えて2つの極が同じラベルに潰れるような壊れた入力でも、無効な番号列を黙って
        // 書き込まず図面を変えずに拒否する (SetTerminalNumbers/InsertSpareTerminalsと同じ門)
        // undo/redoは以前あった状態へ戻すだけなので、番号と結線の検査をしない
        let checked = !self.stepping_history();
        if checked && !crate::terminal_chart::valid_terminal_numbers(&new_display, poles * levels) {
            return Err(CoreError::InvalidCommand(
                "段数を変えると端子番号が重複します (先に端子番号の上書きを直してください)".to_string(),
            ));
        }

        // 極→段の同じ位置 (段a・段bなど、両方に残る段) だけの旧ラベル→新ラベル対応。
        // ジャンパ・ピングループの書き換えに使う (rewrite_jumper_labels/rewrite_pin_group_ranges
        // は知らないラベルの項目をそのまま残す規則なので、消える段のラベルは含めない=
        // 下の検証を通っていれば触れないし、通っていなければそもそもここへ来ない)
        let kept = old_levels.min(levels);
        let mut rename: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        for p in 0..poles {
            for j in 0..kept {
                let old_label = old_display[p * old_levels + j].clone();
                let new_label = new_display[p * levels + j].clone();
                if old_label != new_label {
                    rename.insert(old_label, new_label);
                }
            }
        }

        if checked && levels < old_levels {
            // 消える段の端子番号 (旧表示ラベル) の集合
            let vanishing: std::collections::BTreeSet<String> = (0..poles)
                .flat_map(|p| (levels..old_levels).map(move |j| p * old_levels + j))
                .map(|idx| old_display[idx].clone())
                .collect();

            // 結線の判定は**図面から消えるピンの座標**を見る。チャートの`spare`は配線だけを
            // 数えるので、ネットラベル・ジャンクション・他シンボルのピンだけが載っている端子を
            // 予備と見てしまう。チャートは取れないほうが異常なので、黙って素通りさせず落とす
            // (この guard が段を減らすときの唯一の結線の門なので、抜けを作らない)
            let chart = crate::terminal_chart::terminal_chart(sheet, entity_id).ok_or_else(|| {
                CoreError::InvalidCommand(
                    "端子台チャートを組み立てられないため段数を変更できません".to_string(),
                )
            })?;
            let defs = crate::symbol::sheet_symbol_defs(sheet);
            let labels = crate::terminal_chart::TerminalLabels::of(&old_def, &inst.attrs);
            let pin_at = crate::netlist::pin_positions(inst, &old_def);
            for label in &vanishing {
                let row = chart.rows.iter().find(|r| &r.terminal == label);
                let attached = pin_at.iter().any(|(no, pos)| {
                    labels.display_of(no) == *label
                        && crate::netlist::point_is_attached(sheet, &defs, pos, Some(entity_id))
                });
                if !attached && !row.is_some_and(|r| !r.spare) {
                    continue;
                }
                let target = row
                    .map(|r| {
                        [r.internal.as_str(), r.external.as_str()]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" / ")
                    })
                    .unwrap_or_default();
                let where_ = if target.is_empty() {
                    String::new()
                } else {
                    format!(" ({target})")
                };
                return Err(CoreError::InvalidCommand(format!(
                    "端子{label}{where_}に結線が残っているため段を減らせません (先にその結線を外してください)"
                )));
            }

            if let Some((pin, _)) =
                crate::strip::ties_of(inst).find(|(pin, _)| vanishing.contains(&labels.display_of(pin)))
            {
                return Err(CoreError::InvalidCommand(format!(
                    "端子{}のジャンパが別のシンボルの端子に接続しているため段を減らせません (先にそのジャンパを外してください)",
                    labels.display_of(pin)
                )));
            }

            if let Some(spec) = inst.attrs.get("jumpers") {
                let raw_terminals = crate::terminal_chart::terminal_numbers_of(&old_def);
                let jumpers = crate::terminal_chart::parse_jumpers(spec, &old_display, &raw_terminals);
                if let Some((a, b)) =
                    jumpers.pairs.iter().find(|(a, b)| vanishing.contains(a) || vanishing.contains(b))
                {
                    return Err(CoreError::InvalidCommand(format!(
                        "ジャンパ{a}-{b}が消える段を指しているため段を減らせません (先にそのジャンパを外してください)"
                    )));
                }
            }

            if let Some(spec) = inst.attrs.get(crate::pin_groups::PIN_GROUPS_ATTR) {
                let pg_order = crate::pin_groups::chart_order_pin_numbers(&old_def);
                let labels = crate::terminal_chart::TerminalLabels::of(&old_def, &inst.attrs);
                let display_order: Vec<String> = pg_order.iter().map(|n| labels.display_of(n)).collect();
                let parsed = crate::pin_groups::parse_pin_groups(spec, &display_order);
                let index_of = |label: &str| display_order.iter().position(|p| p == label);
                if let Some(group) = parsed.groups.iter().find(|g| match (index_of(&g.first), index_of(&g.last)) {
                    (Some(a), Some(b)) => {
                        let (lo, hi) = (a.min(b), a.max(b));
                        display_order[lo..=hi].iter().any(|label| vanishing.contains(label))
                    }
                    _ => vanishing.contains(&g.first) || vanishing.contains(&g.last),
                }) {
                    return Err(CoreError::InvalidCommand(format!(
                        "ピングループ{}が消える段の端子を含むため段を減らせません (先にそのピングループを外してください)",
                        group.range_text
                    )));
                }
            }

            // 付属品 (spec §1.1・Task 5で実装予定)。属性キーはまだ書き込み口が無いが、
            // 直接attrsへ入れられた指定 (MCP/Link API経由) が消える段を指していないかは
            // 先に確認しておく (Task 5が実装したときに同じ検証を素通りできるように)
            if let Some(spec) = inst.attrs.get("accessories") {
                let refers_vanishing = spec.split(',').any(|item| {
                    let label = item.split(':').next().unwrap_or("").trim();
                    label != "end" && vanishing.contains(label)
                });
                if refers_vanishing {
                    return Err(CoreError::InvalidCommand(
                        "付属品指定が消える段の端子を指しているため段を減らせません (先にその指定を外してください)"
                            .to_string(),
                    ));
                }
            }

            if let Some(spec) = inst.attrs.get(crate::terminal_chart::SWAPPED_ATTR) {
                if let Some(label) = spec.split(',').map(str::trim).find(|label| vanishing.contains(*label)) {
                    return Err(CoreError::InvalidCommand(format!(
                        "端子{label}の内外の入れ替えが消える段を指しているため段を減らせません (先にその入れ替えを外してください)"
                    )));
                }
            }
        }

        // ここまでは読み取りだけ。検証が済んだので、ここから先だけ書き込む
        let old = TerminalBlockState::of(inst);
        // 段aのピンを用紙上の同じ座標に留めるための平行移動 (回転・反転を通した向きで)
        let shift = crate::netlist::rotate_local(
            crate::geometry::Point::new(crate::symbol::level_origin_shift(old_levels, levels), 0.0),
            inst.rotation,
            inst.mirror,
        );

        let sheet = self.project.sheet_mut(sheet_id).expect("直前に存在を確認済み");
        let Some(Entity::Symbol(inst)) = sheet.entities.get_mut(&entity_id) else {
            unreachable!("直前に存在を確認済み");
        };
        inst.symbol_id = new_id;
        inst.at = crate::geometry::Point::new(inst.at.x + shift.x, inst.at.y + shift.y);
        // 値が無効な`terminal_numbers`キー (個数不一致など) はそのまま残す: `had_override`は
        // 「キーがあり、かつ値が妥当」なので、ここで消してしまうと逆コマンドが復元できない
        // (undoで元のバイト列へ戻らない)。キーが無ければ書かないだけで足りる
        if had_override {
            inst.attrs.insert(
                crate::terminal_chart::TERMINAL_NUMBERS_ATTR.to_string(),
                new_display.join(","),
            );
        }
        follow_terminal_labels(&mut inst.attrs, &rename);

        let mut ops = vec![PatchOp::EntityUpserted { sheet_id, entity: Entity::Symbol(inst.clone()) }];
        let left = TerminalBlockState::of(inst);
        let mut inverse = vec![Command::RestoreTerminalAttrs { sheet_id, entity_id, left, old }];
        // 残る段の端子を指す接続のデータも、新しいピン番号 (段記号の有無) に付け替える
        let old_pins = crate::terminal_chart::terminal_numbers_of(&old_def);
        let new_pins = crate::terminal_chart::terminal_numbers_of(&new_def);
        let pins = (0..poles)
            .flat_map(|p| (0..kept).map(move |j| (p * old_levels + j, p * levels + j)))
            .map(|(from, to)| (old_pins[from].clone(), new_pins[to].clone()))
            .collect();
        let (more_ops, more_back) = crate::net_sequence::rename_pins(&mut self.project, entity_id, &pins);
        let (more, back) = crate::connection_data::rename_pins(&mut self.project, entity_id, &pins);
        ops.extend(more_ops);
        ops.extend(more);
        inverse.splice(0..0, back.into_iter().chain(more_back));
        Ok((ops, inverse))
    }

    /// [`Command::RestoreTerminalAttrs`]の実装。エラー時は図面を変えない。
    fn apply_restore_terminal_attrs(
        &mut self,
        sheet_id: SheetId,
        entity_id: EntityId,
        left: &TerminalBlockState,
        old: &TerminalBlockState,
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        use crate::terminal_chart::{poles_and_levels_of, terminal_numbers_of_instance, TERMINAL_NUMBERS_ATTR};
        let sheet = self.project.sheet(sheet_id).ok_or(CoreError::SheetNotFound(sheet_id))?;
        let Some(Entity::Symbol(before)) = sheet.entities.get(&entity_id).cloned() else {
            return Err(CoreError::EntityNotFound(entity_id));
        };
        require_terminal_block(&before.symbol_id)?;
        let (poles, levels) = poles_and_levels_of(&old.symbol_id);
        if before.symbol_id != left.symbol_id || poles_and_levels_of(&left.symbol_id).0 != poles {
            return Err(CoreError::InvalidCommand(format!(
                "端子台の種類か極数が変わっているため、端子番号を元に戻せません ({})",
                before.symbol_id
            )));
        }
        let def = crate::symbol::resolve_symbol(&before.symbol_id)
            .ok_or_else(|| CoreError::SymbolNotFound(before.symbol_id.clone()))?;

        let put_back = |inst: &mut SymbolInstance, key: &str| match old.attrs.get(key) {
            Some(value) => {
                inst.attrs.insert(key.to_string(), value.clone());
            }
            None => {
                inst.attrs.remove(key);
            }
        };
        let untouched = |key: &str| before.attrs.get(key) == left.attrs.get(key);
        // 変更の後に編集されていない指定は、最後にそのまま書き戻す。書き換えと検査の対象から外しておく
        let mut inst = before.clone();
        inst.attrs.retain(|key, _| !TERMINAL_LABEL_ATTRS.contains(&key.as_str()) || !untouched(key));
        if old.symbol_id != left.symbol_id {
            let sheet = self.project.sheet_mut(sheet_id).expect("直前に存在を確認済み");
            sheet.entities.insert(entity_id, Entity::Symbol(inst));
            let applied = self.apply_terminal_levels(sheet_id, entity_id, levels);
            let sheet = self.project.sheet_mut(sheet_id).expect("直前に存在を確認済み");
            if let Err(e) = applied {
                sheet.entities.insert(entity_id, Entity::Symbol(before));
                return Err(e);
            }
            let Some(Entity::Symbol(changed)) = sheet.entities.get(&entity_id) else {
                unreachable!("直前に書き込み済み");
            };
            inst = changed.clone();
            if untouched(TERMINAL_NUMBERS_ATTR) {
                put_back(&mut inst, TERMINAL_NUMBERS_ATTR);
            }
            if let Some(at) = old.at.filter(|_| self.stepping_history()) {
                inst.at = at;
            }
        } else {
            let now = terminal_numbers_of_instance(&def, &before.attrs);
            put_back(&mut inst, TERMINAL_NUMBERS_ATTR);
            let rename = now.into_iter().zip(terminal_numbers_of_instance(&def, &inst.attrs)).collect();
            follow_terminal_labels(&mut inst.attrs, &rename);
        }
        for key in TERMINAL_LABEL_ATTRS.into_iter().filter(|key| untouched(key)) {
            put_back(&mut inst, key);
        }

        let (was, now) = (TerminalBlockState::of(&before), TerminalBlockState::of(&inst));
        if was == now {
            return Ok((Vec::new(), Vec::new()));
        }
        let entity = Entity::Symbol(inst);
        let sheet = self.project.sheet_mut(sheet_id).expect("直前に存在を確認済み");
        sheet.entities.insert(entity_id, entity.clone());
        Ok((
            vec![PatchOp::EntityUpserted { sheet_id, entity }],
            vec![Command::RestoreTerminalAttrs { sheet_id, entity_id, left: now, old: was }],
        ))
    }

    /// [`Command::InsertSpareTerminals`]の実装 (Task 4)。検証・計算
    /// ([`crate::terminal_chart::insert_spare_terminals`]) をすべて終えてから書き込むので、
    /// エラー時は`self.project`に一切触れない。
    ///
    /// 「詰める」指定では`after`より後ろの極の番号が繰り下がる (表示ラベルが変わる) ので、
    /// `RenumberTerminals`/`SetTerminalLevels`と同じく`attrs["jumpers"]`・ピングループ・
    /// 付属品指定もその変わったラベルへ追従させる (古いラベルのまま残すと、テキストは同じなのに
    /// 指す端子が変わってしまう)。「空ける」指定では既存のラベルが1つも変わらないので、
    /// 追従の対応表は空になり指定はそのまま残る。新しく増える予備極は追従の対象にならない
    /// (旧ラベルが無いため)。
    ///
    /// 逆コマンドは挿入前のインスタンスへ丸ごと戻す`UpdateEntity`にする
    /// (`SetTerminalLevels`のような対称なコマンドを新たに作らなくても、symbol_id・
    /// terminal_numbers・jumpers・atが1回のundoでそろって戻る。`UpdateEntity`自身がその
    /// 逆コマンドを「置換前のエンティティへのUpdateEntity」にする既存の仕組みと同じ形)。
    fn apply_insert_spare_terminals(
        &mut self,
        sheet_id: SheetId,
        entity_id: EntityId,
        after: Option<&str>,
        count: usize,
        renumber_following: bool,
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        self.terminal_symbol(sheet_id, entity_id)?;
        let group = crate::strip::group(&self.project, sheet_id, entity_id);
        // 挿入するシンボル: `after`の番号を持つもの (指定が無ければ端子台の最後)
        let mut displays = Vec::new();
        for (sheet_id, id, _) in &group {
            let (inst, def) = self.terminal_symbol(*sheet_id, *id)?;
            displays.push(crate::terminal_chart::terminal_numbers_of_instance(&def, &inst.attrs));
        }
        let target = match after {
            Some(label) if group.len() > 1 => displays
                .iter()
                .position(|d| d.iter().any(|l| l == label))
                .ok_or_else(|| CoreError::InvalidCommand(format!("端子番号 {label} が見つかりません")))?,
            _ => group.len() - 1,
        };
        let (sheet_id, entity_id, _) = group[target].clone();
        let (inst, old_def) = self.terminal_symbol(sheet_id, entity_id)?;
        let (new_id, new_display) =
            crate::terminal_chart::insert_spare_terminals(inst, after, count, renumber_following)
                .map_err(CoreError::InvalidCommand)?;
        let new_def = crate::symbol::resolve_symbol(&new_id)
            .ok_or_else(|| CoreError::SymbolNotFound(new_id.clone()))?;
        let new_raw = crate::terminal_chart::terminal_numbers_of(&new_def);
        let old_display = displays[target].clone();
        let (poles, _) = crate::terminal_chart::poles_and_levels_of(&inst.symbol_id);
        let new_poles = poles + count;
        let shift = crate::netlist::rotate_local(
            crate::geometry::Point::new(0.0, crate::symbol::pole_origin_shift(poles, new_poles)),
            inst.rotation,
            inst.mirror,
        );
        // 増える端子の極は、端子台で使っていない番号 (最大の次から)
        let mut pole_list = crate::strip::symbol_poles(inst, &old_def);
        let top = group
            .iter()
            .flat_map(|(_, _, keys)| keys.iter().map(|k| crate::symbol::parse_terminal_no(k).0))
            .max()
            .unwrap_or(0)
            // 削除したシンボルの端子を指したまま残る指定の番号も使わない
            .max(crate::strip::top_pole(&self.project, inst.device));
        pole_list.extend((1..=count as u32).map(|i| top + i));

        // 後ろのシンボルの番号も繰り下げる
        let mut followers = Vec::new();
        if renumber_following {
            for (i, (s, id, _)) in group.iter().enumerate().skip(target + 1) {
                let labels = displays[i]
                    .iter()
                    .map(|l| crate::terminal_chart::bump_label_number(l, count as u32))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| {
                        CoreError::InvalidCommand(
                            "数字を含まない端子番号があるので繰り下げ後の番号を決められません".to_string(),
                        )
                    })?;
                followers.push((*s, *id, displays[i].clone(), labels));
            }
        }
        let mut all = std::collections::BTreeSet::new();
        let others = displays.iter().enumerate().filter(|(i, _)| *i != target && (!renumber_following || *i < target));
        let duplicated = others
            .flat_map(|(_, d)| d.iter())
            .chain(new_display.iter())
            .chain(followers.iter().flat_map(|f| f.3.iter()))
            .any(|l| !all.insert(l.as_str()));
        if duplicated {
            return Err(CoreError::InvalidCommand("端子番号が重複します".to_string()));
        }

        // 既存の極 (先頭poles*levels個) だけの旧ラベル→新ラベル対応。新しく増える予備極には
        // 旧ラベルが無いので含めない (rewrite_*_labels は知らないラベルの項目をそのまま
        // 残す規則なので、対応が無くても素通しされるだけで壊れない)
        let mut rename: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        let followed = followers.iter().flat_map(|f| f.2.iter().zip(f.3.iter()));
        for (old_label, new_label) in old_display.iter().zip(new_display.iter()).chain(followed) {
            if old_label != new_label {
                rename.insert(old_label.clone(), new_label.clone());
            }
        }
        let old = inst.clone();

        let sheet = self.project.sheet_mut(sheet_id).expect("直前に存在を確認済み");
        let Some(Entity::Symbol(inst)) = sheet.entities.get_mut(&entity_id) else {
            unreachable!("直前に存在を確認済み");
        };
        inst.symbol_id = new_id;
        inst.at = crate::geometry::Point::new(inst.at.x + shift.x, inst.at.y + shift.y);
        let default_poles = pole_list.iter().copied().eq(1..=new_poles as u32);
        if !default_poles {
            inst.attrs.insert(crate::strip::POLES_ATTR.to_string(), crate::strip::poles_to_string(&pole_list));
        }
        if new_display == new_raw && default_poles {
            inst.attrs.remove(crate::terminal_chart::TERMINAL_NUMBERS_ATTR);
        } else {
            inst.attrs.insert(
                crate::terminal_chart::TERMINAL_NUMBERS_ATTR.to_string(),
                new_display.join(","),
            );
        }
        follow_terminal_labels(&mut inst.attrs, &rename);

        let mut ops = vec![PatchOp::EntityUpserted { sheet_id, entity: Entity::Symbol(inst.clone()) }];
        let mut inverse = vec![Command::UpdateEntity { sheet_id, entity: Entity::Symbol(old) }];
        for (sheet_id, id, _, labels) in followers {
            let sheet = self.project.sheet_mut(sheet_id).expect("直前に存在を確認済み");
            let Some(Entity::Symbol(inst)) = sheet.entities.get_mut(&id) else {
                unreachable!("直前に存在を確認済み");
            };
            let old = TerminalBlockState::of(inst);
            inst.attrs.insert(crate::terminal_chart::TERMINAL_NUMBERS_ATTR.to_string(), labels.join(","));
            follow_terminal_labels(&mut inst.attrs, &rename);
            ops.push(PatchOp::EntityUpserted { sheet_id, entity: Entity::Symbol(inst.clone()) });
            let left = TerminalBlockState::of(inst);
            inverse.push(Command::RestoreTerminalAttrs { sheet_id, entity_id: id, left, old });
        }
        Ok((ops, inverse))
    }

    /// 指定Wireの線番を書き換える。値が変わるものだけをpatch・逆コマンドに含める。
    fn apply_wire_numbers(
        &mut self,
        sheet_id: SheetId,
        numbers: &[WireNumber],
    ) -> Result<(Vec<PatchOp>, Vec<Command>)> {
        let sheet = self
            .project
            .sheet_mut(sheet_id)
            .ok_or(CoreError::SheetNotFound(sheet_id))?;
        let blank = |number: &Option<String>| number.as_deref().is_none_or(|n| n.trim().is_empty());
        // 元に戻すときは、以前図面にあった状態をそのまま戻す
        let restoring = self.restoring;
        if !restoring && numbers.iter().any(|n| n.fixed == Some(true) && blank(&n.number)) {
            return Err(CoreError::InvalidCommand("線番の無い配線は確定できません".to_string()));
        }
        let mut ops = Vec::new();
        let mut old = Vec::new();
        for WireNumber { wire_id, number, fixed } in numbers {
            let Some(Entity::Wire(w)) = sheet.entities.get_mut(wire_id) else {
                continue;
            };
            let fixed = (restoring || !blank(number)) && fixed.unwrap_or(w.net_fixed);
            if w.net == *number && w.net_fixed == fixed {
                continue;
            }
            old.push(WireNumber { wire_id: *wire_id, number: w.net.clone(), fixed: Some(w.net_fixed) });
            w.net = number.clone();
            w.net_fixed = fixed;
            ops.push(PatchOp::EntityUpserted {
                sheet_id,
                entity: Entity::Wire(w.clone()),
            });
        }
        // 同じ配線が2回あっても最初の値へ戻るよう、変えたのと逆の順に戻す
        old.reverse();
        let inverse = if old.is_empty() {
            Vec::new()
        } else {
            vec![Command::SetWireNumbers {
                sheet_id,
                numbers: old,
            }]
        };
        Ok((ops, inverse))
    }
}

/// プロジェクトの共通の図番: 空でない図番のうち、使っているシートが最も多いもの
/// (同数なら前のシートの図番)。2枚以上で使われているか、シートが1枚だけのときに限る。
fn common_drawing_no(sheets: &[Sheet]) -> Option<String> {
    most_used(sheets, |s| s.title_block.drawing_no.as_str())
        .filter(|&(_, n)| n >= 2 || sheets.iter().filter(|s| !s.is_variant()).count() == 1)
        .map(|(no, _)| no.to_string())
}

/// 新しいシートの表題欄の初めの値: プロジェクトのほかのシートの会社名と共通の図番。
/// シートごとに違う欄 (品名、日付、担当者など) は空にする。
pub fn shared_title_block(sheets: &[Sheet]) -> crate::model::TitleBlock {
    crate::model::TitleBlock {
        company: most_used(sheets, |s| s.title_block.company.as_str()).map(|(name, _)| name.to_string()).unwrap_or_default(),
        drawing_no: common_drawing_no(sheets).unwrap_or_default(),
        ..Default::default()
    }
}

/// 空でない値のうち、使っているシートが最も多いものと、その枚数 (同数なら前のシートの値)。整えの案は数えない。
fn most_used<'a>(sheets: &'a [Sheet], value: impl Fn(&'a Sheet) -> &'a str) -> Option<(&'a str, usize)> {
    let mut best: Option<(&str, usize)> = None;
    for sheet in sheets {
        let no = value(sheet);
        if no.is_empty() || sheet.is_variant() {
            continue;
        }
        let count = sheets.iter().filter(|s| !s.is_variant() && value(s) == no).count();
        if best.map_or(true, |(_, n)| count > n) {
            best = Some((no, count));
        }
    }
    best
}

/// `attrs["pin_groups"]` (`"範囲:名前,…"`) の範囲の両端 (端子番号) を`rename`
/// (旧表示ラベル→新表示ラベル) で書き換える。名前(キャプション)には触れない。
///
/// **書き換えるのは認識できた端子番号のトークンだけ**で、区切り記号・空白・キャプションは
/// 1文字も変えない ([`crate::terminal_chart::rename_terminal_tokens`])。`rename`に無い
/// 端子番号が入った項・`:`が無い読めない項は**丸ごとそのまま残す**ので、ERCが指摘している
/// 指定が採番で消えることはなく、逆コマンドで`attrs`は元のバイト列へ戻る。
fn rewrite_pin_group_ranges(spec: &str, rename: &std::collections::BTreeMap<String, String>) -> String {
    spec.split(',')
        .map(|item| {
            let Some(colon) = item.find(':') else {
                return item.to_string();
            };
            let (range, rest) = item.split_at(colon);
            match crate::terminal_chart::rename_terminal_tokens(range, rename) {
                Some(renamed) => format!("{renamed}{rest}"),
                None => item.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// 線番の無い配線に付いた確定の印を外す。
pub(crate) fn clear_stray_mark(entity: &mut Entity) {
    if let Entity::Wire(w) = entity {
        w.net_fixed &= w.net.as_deref().is_some_and(|n| !n.trim().is_empty());
    }
}

/// 端子番号が `rename` (旧表示ラベル→新表示ラベル) で変わるとき、端子番号を指している指定
/// (ジャンパ・ピングループ・付属品の位置・内外の入れ替え) を、同じ端子を指すように書き換える。
fn follow_terminal_labels(
    attrs: &mut std::collections::BTreeMap<String, String>,
    rename: &std::collections::BTreeMap<String, String>,
) {
    use crate::terminal_chart::{rewrite_accessory_labels, rewrite_jumper_labels, ACCESSORIES_ATTR, SWAPPED_ATTR};
    let swapped = |spec: &str| {
        spec.split(',')
            .map(|item| match rename.get(item.trim()) {
                Some(new) => item.replacen(item.trim(), new, 1),
                None => item.to_string(),
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    for key in TERMINAL_LABEL_ATTRS {
        let Some(spec) = attrs.get(key) else { continue };
        let new = match key {
            "jumpers" => rewrite_jumper_labels(spec, rename),
            ACCESSORIES_ATTR => rewrite_accessory_labels(spec, rename),
            SWAPPED_ATTR => swapped(spec),
            _ => rewrite_pin_group_ranges(spec, rename),
        };
        if new.is_empty() {
            attrs.remove(key);
        } else {
            attrs.insert(key.to_string(), new);
        }
    }
}

/// 端子番号を振れるのは端子台シンボルだけ (`RenumberTerminals`/`SetTerminalNumbers`)。
///
/// `attrs["terminal_numbers"]` はチャート・接続図・図面のピン番号テキストを差し替えるので、
/// リレーやランプへ書けてしまうと、そのシンボルのピン番号が図面上で別の文字に化ける。
/// 端子台チャート・ジャンパ・端子台チェックが揃って`is_terminal_block`で門を作っているので、
/// 書き込み口も同じ門を通す (MCP/Link API経由の指定も同じ)。
fn require_terminal_block(symbol_id: &str) -> Result<()> {
    if crate::terminal_chart::is_terminal_block(symbol_id) {
        return Ok(());
    }
    Err(CoreError::InvalidCommand(format!(
        "端子番号を振れるのは端子台シンボルだけです ({symbol_id})"
    )))
}

/// 図面へ入れる前のエンティティ検証。
///
/// 描けないもの・意味が壊れているものは**黙って受け取らず**、
/// [`CoreError::InvalidCommand`]で断る(サイレント失敗の禁止)。今のところ対象は
/// ブロックシンボル ([`crate::block`]) のピン表・外形寸法と、注記の色トークン。
/// 図面へ入れられない`symbol_id`を拒む (G17)。
///
/// **描けないシンボルを黙って受け取らない**: 知らないidや極数が範囲外のidを200 OKで
/// 受け取ると、エンティティは保存されるのに図面には何も描かれず、原因も分からない。
/// 解決先は配置と同じ [`crate::symbol::resolve_symbol`] (同梱→極数可変→ユーザーライブラリ)。
fn validate_symbol_id(id: &str) -> Result<()> {
    if crate::symbol::resolve_symbol(id).is_some() {
        return Ok(());
    }
    let reason = match crate::symbol::dynamic_family(id) {
        Some((prefix, max)) => format!(
            "極数が範囲外です (`{prefix}{{1〜{max}}}p` の形で指定してください)"
        ),
        None => "そのようなシンボルはライブラリにありません".to_string(),
    };
    Err(CoreError::InvalidCommand(format!(
        "unknown symbol_id: {id:?} ({reason})"
    )))
}

fn validate_entity(entity: &Entity, sheet: &Sheet) -> Result<()> {
    let is_footprint = |id: &EntityId| matches!(sheet.entities.get(id), Some(Entity::Footprint(_)));
    match entity {
        Entity::Symbol(s) => {
            crate::caption::parse_layout(&s.attrs).map_err(CoreError::InvalidCommand)?;
        }
        Entity::Text(t) => {
            if let Some(k) = t.stretch {
                if !crate::model::is_text_spacing(k) {
                    return Err(CoreError::InvalidCommand(format!(
                        "text stretch out of range: {k} (expected {}..{})",
                        crate::model::MIN_TEXT_SPACING,
                        crate::model::MAX_TEXT_SPACING
                    )));
                }
            }
            if let Some(k) = t.spacing {
                if !crate::model::is_text_spacing(k) {
                    return Err(CoreError::InvalidCommand(format!(
                        "text spacing out of range: {k} (expected {}..{})",
                        crate::model::MIN_TEXT_SPACING,
                        crate::model::MAX_TEXT_SPACING
                    )));
                }
            }
        }
        Entity::Wire(w) => {
            if let Some(weight) = w.weight_mm {
                if !weight.is_finite()
                    || weight < crate::model::MIN_WIRE_WEIGHT_MM
                    || weight > crate::model::MAX_WIRE_OWN_WEIGHT_MM
                {
                    return Err(CoreError::InvalidCommand(format!(
                        "wire weight out of range: {weight} (expected {}..{} mm)",
                        crate::model::MIN_WIRE_WEIGHT_MM,
                        crate::model::MAX_WIRE_OWN_WEIGHT_MM
                    )));
                }
            }
        }
        _ => {}
    }
    match entity {
        Entity::Nameplate(n) => {
            if !(n.w > 0.0 && n.h > 0.0 && n.text_mm > 0.0) {
                return Err(CoreError::InvalidCommand(
                    "a nameplate needs a positive width, height and text height".into(),
                ));
            }
            if let Some(fp) = n.footprint {
                if !is_footprint(&fp) {
                    return Err(CoreError::InvalidCommand(format!(
                        "nameplate footprint is not on this sheet: {fp}"
                    )));
                }
            }
        }
        Entity::Dimension(d) => {
            for anchor in [&d.a, &d.b] {
                if let Some(id) = anchor.entity() {
                    if !is_footprint(&id) {
                        return Err(CoreError::InvalidCommand(format!(
                            "dimension end points at a footprint that is not on this sheet: {id}"
                        )));
                    }
                }
            }
        }
        Entity::Cable(c) => {
            if c.core_count == 0 {
                return Err(CoreError::InvalidCommand("a cable needs at least one core".into()));
            }
            if c.is_run() {
                crate::cable::validate_run_cable(sheet, c).map_err(CoreError::InvalidCommand)?;
            } else {
                if c.points.len() != 2 {
                    return Err(CoreError::InvalidCommand(
                        "a cable definition line needs exactly two points".into(),
                    ));
                }
                for core in &c.cores {
                    if core.end_a.is_some() || core.end_b.is_some() {
                        return Err(CoreError::InvalidCommand(format!(
                            "cable core {} has end_a/end_b but the cable has no run",
                            core.core
                        )));
                    }
                    // 芯の配線が今シートにあるかは調べない (配線を先に消してからケーブルを消し、両方を
                    // 元に戻すとケーブルが先に戻るため。消えた配線の芯はケーブル一覧で数えないだけ)
                    if let Some(w) = core.wire {
                        if matches!(sheet.entities.get(&w), Some(other) if !matches!(other, Entity::Wire(_))) {
                            return Err(CoreError::InvalidCommand(format!(
                                "cable core {} points at {w}, which is not a wire",
                                core.core
                            )));
                        }
                    }
                }
            }
        }
        Entity::Symbol(s) if s.symbol_id == crate::block::BLOCK_SYMBOL_ID => {
            crate::block::parse_block_spec(&s.attrs).map_err(CoreError::InvalidCommand)?;
        }
        Entity::Symbol(s) => validate_symbol_id(&s.symbol_id)?,
        Entity::Text(t) => {
            // 注記色は決められたトークン名だけ。生の色コードを黙って受け取ると、
            // 紙では読めない色の注記が図面に残ってしまう
            if let Some(color) = &t.color {
                if !crate::text_style::is_text_color_token(color) {
                    let known: Vec<&str> = crate::text_style::text_color_tokens().collect();
                    return Err(CoreError::InvalidCommand(format!(
                        "unknown text color token: {color:?} (expected one of {})",
                        known.join(", ")
                    )));
                }
            }
            // 引き出し線の対象 (G20): 同じシート上に実在するエンティティだけを指せる。
            // 存在しないIDを黙って受け取ると、注記は保存されるのに引き出し線が
            // 永遠に描かれず、原因も分からない (シンボルidの検証と同じ理由)
            if let Some(target) = t.leader_to {
                if target == t.id {
                    return Err(CoreError::InvalidCommand(
                        "leader_to cannot point to the note itself".to_string(),
                    ));
                }
                if !sheet.entities.contains_key(&target) {
                    return Err(CoreError::InvalidCommand(format!(
                        "unknown leader_to target: {target} (no such entity on this sheet)"
                    )));
                }
            }
        }
        // 図形 (G10): 頂点の数・色トークン・線幅を確かめる。生の色コードや
        // 印刷できない線幅を黙って受け取ると、紙に出せない図形が図面に残ってしまう
        Entity::Shape(s) => crate::shape::validate(s).map_err(CoreError::InvalidCommand)?,
        _ => {}
    }
    Ok(())
}

/// 動かす前の要素`old` (動かした順) へ戻すコマンド。1つも動かなければ編集ではないので空
/// (undoの段を作らない)。同じ要素が2回あっても最初の値へ戻るよう、動かしたのと逆の順に並べる。
fn restore_moved(sheet_id: SheetId, dx: f64, dy: f64, mut old: Vec<Entity>) -> Vec<Command> {
    if old.is_empty() {
        return Vec::new();
    }
    old.reverse();
    vec![Command::RestoreMoved { sheet_id, dx, dy, old }]
}

fn default_start() -> u32 {
    1
}

/// 適用で生成する値を先に埋める (履歴には値の入ったコマンドを残し、同じものを作り直せるようにする)。
/// 他のコマンドは、呼び出し側がidを持たせるか、逆コマンドに作ったものが丸ごと入る。
fn resolve(cmd: &mut Command) {
    if let Command::AddSheet { id, .. } = cmd {
        id.get_or_insert_with(uuid::Uuid::new_v4);
    }
}

/// 巻き戻しで書き戻した要素と計算ケースの名前の重複を、戻し終えた図面に対して通常の編集と同じく検査する。
/// 巻き戻しの前から検査に通らなかった要素 (引き出し先を消された注記など) は、そのまま認める。
fn validate_reverted(before: &Project, after: &Project, ops: &[PatchOp]) -> Result<()> {
    crate::sheet_names::validate_reverted(before, after)?;
    for op in ops {
        let PatchOp::EntityUpserted { sheet_id, entity } = op else { continue };
        let id = entity.id();
        let Some(sheet) = after.sheet(*sheet_id) else { continue };
        let Some(now) = sheet.entities.get(&id) else { continue };
        let Err(e) = validate_entity(now, sheet) else { continue };
        let was_invalid = before
            .sheet(*sheet_id)
            .and_then(|s| s.entities.get(&id).map(|old| validate_entity(old, s).is_err()));
        if was_invalid != Some(true) {
            return Err(e);
        }
    }
    let repeated = |project: &Project| {
        let mut seen = std::collections::BTreeSet::new();
        project.sim_cases.iter().map(|c| c.name.trim().to_string()).find(|name| !seen.insert(name.clone()))
    };
    match repeated(after).filter(|_| repeated(before).is_none()) {
        Some(name) => Err(CoreError::InvalidCommand(format!("計算ケース「{name}」は既にあります"))),
        None => Ok(()),
    }
}

/// entitiesを除いたシートのコピー(メタ更新patch用)。
fn sheet_meta(sheet: &Sheet) -> Sheet {
    let mut meta = sheet.clone();
    meta.entities = Default::default();
    meta
}

#[cfg(test)]
mod snapshot_tests {
    use super::*;
    use std::sync::Arc;

    fn rename(engine: &mut Engine, name: &str) {
        let sheet_id = engine.project().sheets[0].id;
        engine.execute(Command::RenameSheet { sheet_id, name: name.into() }).unwrap();
    }

    /// Taking a picture of the drawing copies nothing; asking again without an edit gives the very same data.
    /// 図面の写しを取っても中身は複製されず、編集がなければ何度取っても同じデータです。
    #[test]
    fn a_snapshot_shares_the_drawing() {
        let engine = Engine::new(Project::new("a"));
        let first = engine.snapshot();
        assert!(Arc::ptr_eq(&first, &engine.snapshot()));
        assert!(std::ptr::eq(Arc::as_ptr(&first), engine.project()));
    }

    /// A picture keeps the content it was taken with while the drawing is edited, undone, redone and replaced.
    /// 写しの内容は、その後の編集・元に戻す・やり直し・図面の入れ替えで変わりません。
    #[test]
    fn a_snapshot_keeps_its_content() {
        let mut engine = Engine::new(Project::new("a"));
        rename(&mut engine, "one");
        let snapshot = engine.snapshot();
        rename(&mut engine, "two");
        engine.undo().unwrap();
        engine.undo().unwrap();
        engine.redo().unwrap();
        engine.redo().unwrap();
        assert_eq!(snapshot.sheets[0].name, "one");
        engine.replace_project(Project::new("b"));
        assert_eq!((snapshot.name.as_str(), snapshot.sheets[0].name.as_str()), ("a", "one"));
    }

    /// Once no picture is held, an edit changes the drawing in place instead of copying it.
    /// 写しを持つものがなくなると、編集は図面を複製せずその場で書き換えます。
    #[test]
    fn an_edit_without_a_snapshot_copies_nothing() {
        let mut engine = Engine::new(Project::new("a"));
        drop(engine.snapshot());
        let before = engine.project() as *const Project;
        rename(&mut engine, "one");
        rename(&mut engine, "two");
        assert!(std::ptr::eq(before, engine.project()));
        assert_eq!(engine.snapshot_holders(), 0);
        let held = engine.snapshot();
        assert_eq!(engine.snapshot_holders(), 1);
        drop(held);
    }

    /// A batch that fails leaves both the drawing and an earlier picture as they were.
    /// まとめた編集が失敗しても、図面と前に取った写しはそのままです。
    #[test]
    fn a_failed_batch_keeps_the_drawing_and_the_snapshot() {
        let mut engine = Engine::new(Project::new("a"));
        let sheet_id = engine.project().sheets[0].id;
        let snapshot = engine.snapshot();
        let result = engine.execute_batch(
            vec![
                Command::RenameSheet { sheet_id, name: "half".into() },
                Command::RenameSheet { sheet_id: uuid::Uuid::new_v4(), name: "none".into() },
            ],
            EditOrigin::User,
        );
        assert!(result.is_err());
        assert_eq!(engine.project().sheets[0].name, snapshot.sheets[0].name);
        assert_eq!(engine.revision(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire_number::WireNumberState;
    use crate::geometry::Point;
    use uuid::Uuid;

    fn test_engine() -> (Engine, SheetId) {
        let project = Project::new("test");
        let sheet_id = project.sheets[0].id;
        (Engine::new(project), sheet_id)
    }

    fn add_sheet(name: &str, kind: crate::model::SheetKind) -> Command {
        Command::AddSheet { id: None, name: name.into(), size: PaperSize::A3, orientation: Orientation::Landscape, kind }
    }

    /// A new sheet of either kind starts with the company name and the common drawing number of the project, the sheet-specific fields stay empty, and one undo removes it.
    /// 追加したシートの表題欄は、回路図でも盤レイアウトでも、プロジェクトの会社名と共通の図番で始まる。シートごとの欄は空のままで、元に戻す1回でシートごと消える。
    #[test]
    fn a_new_sheet_starts_with_the_project_wide_title_block_values() {
        let json = |tb: &crate::model::TitleBlock| serde_json::to_value(tb).unwrap();
        for kind in [crate::model::SheetKind::Schematic, crate::model::SheetKind::Panel] {
            let (mut engine, sheet_id) = test_engine();
            let first = crate::model::TitleBlock {
                company: "サンプル電機".into(),
                drawing_no: "SMP-900".into(),
                title: "主回路".into(),
                drawn: "試験".into(),
                date: "2026-01-02".into(),
                ..Default::default()
            };
            engine.execute(Command::SetTitleBlock { sheet_id, title_block: first }).unwrap();
            engine.execute(add_sheet("追加", kind)).unwrap();
            let expected = crate::model::TitleBlock {
                company: "サンプル電機".into(),
                drawing_no: "SMP-900".into(),
                ..Default::default()
            };
            assert_eq!(json(&engine.project().sheets[1].title_block), json(&expected));
            engine.undo().unwrap();
            assert_eq!(engine.project().sheets.len(), 1);
            engine.redo().unwrap();
            assert_eq!(json(&engine.project().sheets[1].title_block), json(&expected));
        }
    }

    /// When every sheet has its own drawing number, a new sheet leaves the number empty, even while variants of one sheet repeat its number.
    /// シートごとに図番が違うときは、追加したシートの図番は空になる。整えの案が同じ図番を持っていても、共通の図番とは数えない。
    #[test]
    fn a_new_sheet_does_not_repeat_a_sheet_specific_drawing_number() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        for (sheet, no) in project.sheets.iter_mut().zip(["SMP-901", "SMP-902"]) {
            sheet.title_block.drawing_no = no.into();
        }
        let (commands, _) = crate::variants::start_commands(&project.sheets[0], 2, 2).unwrap();
        let mut engine = Engine::new(project);
        engine.execute_batch(commands, EditOrigin::User).unwrap();
        engine.execute(add_sheet("追加", crate::model::SheetKind::Schematic)).unwrap();
        assert_eq!(engine.project().sheets.last().unwrap().title_block.drawing_no, "");
    }

    fn sample_wire() -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(10.0, 10.0), Point::new(50.0, 10.0)],
            color: "red".into(),
            sq: 0.75,
            length_m: Some(0.4),
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    }

    /// 色トークンだけを変えた注記 (他の欄は同じ)。
    fn styled_note(color: Option<&str>) -> Entity {
        Entity::Text(TextEntity {
            id: Uuid::new_v4(),
            at: Point::new(20.0, 20.0),
            text: "注意".into(),
            height: 2.5,
            rotation: 0,
            anchor: TextAnchor::Start,
            color: color.map(|c| c.to_string()),
            bold: false,
            leader_to: None,
            spacing: None,
            stretch: None,
        })
    }

    /// 同じ参照記号の機器は2台置けないので、置くシンボルごとに分ける。
    fn named(mut entity: Entity, reference: &str) -> Entity {
        if let Entity::Symbol(s) = &mut entity {
            s.reference = reference.into();
        }
        entity
    }

    /// シンボルを1個置くコマンド (idと属性だけを変える)。
    fn place(symbol_id: &str) -> Entity {
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "X1".into(),
            value: String::new(),
            attrs: Default::default(),
        })
    }

    /// A symbol whose id is not in the library is refused instead of being stored as an invisible entity, and the sheet is left untouched.
    /// ライブラリに無いシンボルidは、描かれない幽霊エンティティとして保存されるのではなく拒否され、図面は何も変わらない。
    #[test]
    fn an_unknown_symbol_id_is_refused_and_changes_nothing() {
        let (mut engine, sheet_id) = test_engine();
        let err = engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: place("no_such_symbol"),
            })
            .expect_err("知らないシンボルidは拒否される");
        assert!(
            matches!(&err, CoreError::InvalidCommand(m)
                if m.contains("no_such_symbol") && m.contains("ライブラリ")),
            "{err:?}"
        );
        assert!(engine.project().sheet(sheet_id).unwrap().entities.is_empty());
        assert_eq!(engine.undo_depth(), 0, "履歴も積まれない");
    }

    /// A parametric symbol asked for outside its pole range (0 poles, or more than the limit) is refused with a message that says the range.
    /// 極数可変シンボルを範囲外の極数 (0極や上限超え) で頼むと、使える範囲を書いたメッセージで拒否される。
    #[test]
    fn a_pole_count_outside_the_range_is_refused() {
        for id in [
            "connector_0p",
            "connector_51p",
            "terminal_block_0p",
            "plc_di_65p",
            "plc_do_0p",
        ] {
            let (mut engine, sheet_id) = test_engine();
            let err = engine
                .execute(Command::AddEntity {
                    sheet_id,
                    entity: place(id),
                })
                .expect_err("範囲外の極数は拒否される");
            assert!(
                matches!(&err, CoreError::InvalidCommand(m) if m.contains("極数が範囲外")),
                "{id}: {err:?}"
            );
            assert!(engine.project().sheet(sheet_id).unwrap().entities.is_empty());
        }
    }

    /// Every ordinary placement still goes through: bundled symbols, parametric symbols inside their range, and a block defined by its attributes.
    /// ふつうの配置はこれまでどおり通る: 同梱シンボル・範囲内の極数可変シンボル・属性で形が決まるブロック。
    #[test]
    fn valid_symbol_ids_are_still_accepted() {
        let (mut engine, sheet_id) = test_engine();
        for id in [
            "resistor",
            "relay_coil",
            "connector_3p",
            "terminal_block_8p",
            "plc_di_16p",
            "plc_do_64p",
        ] {
            engine
                .execute(Command::AddEntity {
                    sheet_id,
                    entity: named(place(id), id),
                })
                .unwrap_or_else(|e| panic!("{id} が置けない: {e:?}"));
        }
        let block = crate::block::test_block(
            "CTRL1",
            "MainController",
            100.0,
            50.0,
            r#"{"left":[{"no":"IN1","name":"入力1"}]}"#,
        );
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: block,
            })
            .expect("ブロックも置ける");
        assert_eq!(engine.project().sheet(sheet_id).unwrap().entities.len(), 7);
    }

    /// Changing an existing symbol to an unknown id is refused too, so a symbol on the sheet can always be drawn.
    /// 既にある部品を知らないシンボルidへ変更するのも拒否されるので、図面の部品は常に描ける。
    #[test]
    fn changing_a_symbol_to_an_unknown_id_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let entity = place("resistor");
        let id = entity.id();
        engine
            .execute(Command::AddEntity { sheet_id, entity })
            .expect("抵抗は置ける");
        let Entity::Symbol(mut s) =
            engine.project().sheet(sheet_id).unwrap().entities[&id].clone()
        else {
            unreachable!()
        };
        s.symbol_id = "resistor_typo".into();
        let err = engine
            .execute(Command::UpdateEntity {
                sheet_id,
                entity: Entity::Symbol(s),
            })
            .expect_err("知らないidへの変更は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        let Entity::Symbol(kept) = &engine.project().sheet(sheet_id).unwrap().entities[&id] else {
            unreachable!()
        };
        assert_eq!(kept.symbol_id, "resistor", "元の部品のまま");
    }

    /// A block whose pin table is broken (a duplicate number on one side) is refused when added, and the sheet is left untouched.
    /// ピン表が壊れている(同じ辺で番号が重複した)ブロックは追加時に拒否され、図面は何も変わらない。
    #[test]
    fn a_block_with_a_broken_pin_table_is_refused_and_changes_nothing() {
        let (mut engine, sheet_id) = test_engine();
        let bad = crate::block::test_block(
            "CTRL1",
            "MainController",
            100.0,
            50.0,
            r#"{"left":[{"no":"IN1"},{"no":"IN1"}]}"#,
        );
        let err = engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: bad,
            })
            .expect_err("重複ピン番号は拒否される");
        assert!(
            matches!(&err, CoreError::InvalidCommand(m) if m.contains("duplicate")),
            "{err:?}"
        );
        assert!(
            engine.project().sheet(sheet_id).unwrap().entities.is_empty(),
            "拒否されたのに図面へ入っている"
        );
        assert_eq!(engine.undo_depth(), 0, "undo履歴に積まれている");
    }

    /// Editing a good block into a broken one is refused too, so a block on the sheet always has a drawable pin table.
    /// 正しいブロックを壊れた内容へ編集するのも拒否されるので、図面上のブロックは常に描けるピン表を持つ。
    #[test]
    fn editing_a_block_into_a_broken_one_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let good = crate::block::test_block(
            "CTRL1",
            "MainController",
            100.0,
            50.0,
            r#"{"left":[{"no":"IN1"}]}"#,
        );
        let id = good.id();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: good,
            })
            .expect("正しいブロックは追加できる");
        let mut broken = match engine.project().sheet(sheet_id).unwrap().entities[&id].clone() {
            Entity::Symbol(s) => s,
            _ => unreachable!(),
        };
        broken
            .attrs
            .insert("block_pins".into(), "not json".into());
        let err = engine
            .execute(Command::UpdateEntity {
                sheet_id,
                entity: Entity::Symbol(broken),
            })
            .expect_err("壊れた属性への更新は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        let Entity::Symbol(kept) = &engine.project().sheet(sheet_id).unwrap().entities[&id] else {
            unreachable!()
        };
        assert_eq!(
            kept.attrs.get("block_pins").map(String::as_str),
            Some(r#"{"left":[{"no":"IN1"}]}"#),
            "拒否されたのに書き換わっている"
        );
    }

    /// A block whose connector table is wrong (a connector name on a USB socket, or a blank name) is refused when added or edited, with the reason.
    /// コネクタの表が誤っているブロック (USB の口にコネクタの名前、または空の名前) は、追加でも編集でも理由付きで拒否される。
    #[test]
    fn a_block_with_a_bad_connector_table_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let bad = crate::block::test_block("U1", "", 100.0, 50.0, r#"{"left":[{"no":"1","connector":"usb_a_f","connector_ref":"J3"}]}"#);
        let err = engine.execute(Command::AddEntity { sheet_id, entity: bad }).expect_err("断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("connector_ref is only for")), "{err:?}");
        let good = crate::block::test_block("U1", "", 100.0, 50.0, r#"{"left":[{"no":"1","connector":"usb_a_f"}]}"#);
        let id = good.id();
        engine.execute(Command::AddEntity { sheet_id, entity: good }).expect("正しいコネクタは置ける");
        let Entity::Symbol(mut s) = engine.project().sheet(sheet_id).unwrap().entities[&id].clone() else {
            unreachable!()
        };
        s.attrs.insert("block_pins".into(), r#"{"left":[{"no":"1","connector":"screw","connector_ref":""}]}"#.into());
        let err = engine
            .execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s) })
            .expect_err("空の名前は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("connector_ref must not be empty")), "{err:?}");
    }

    /// A block with an unknown pin pitch ("3") is refused when added and when an existing block is edited to it, and the document is left exactly as it was.
    /// 知らないピン間隔 ("3") のブロックは、追加でも、既にあるブロックをその値へ編集しても断られ、図面はまったく変わらない。
    #[test]
    fn a_block_with_an_unknown_pitch_is_refused_and_changes_nothing() {
        let (mut engine, sheet_id) = test_engine();
        let pins = r#"{"left":[{"no":"1"}]}"#;
        let Entity::Symbol(mut bad) = crate::block::test_block("U1", "", 100.0, 50.0, pins) else { unreachable!() };
        bad.attrs.insert(crate::block::BLOCK_PITCH_ATTR.into(), "3".into());
        let before = serde_json::to_string(engine.project()).unwrap();
        let err = engine
            .execute(Command::AddEntity { sheet_id, entity: Entity::Symbol(bad) })
            .expect_err("知らない間隔は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("block_pitch")), "{err:?}");
        assert_eq!(serde_json::to_string(engine.project()).unwrap(), before, "追加を断ったのに図面が変わった");

        let good = crate::block::test_block("U2", "", 150.0, 50.0, pins);
        let id = good.id();
        engine.execute(Command::AddEntity { sheet_id, entity: good }).expect("正しいブロックは置ける");
        let before = serde_json::to_string(engine.project()).unwrap();
        let Entity::Symbol(mut edited) = engine.project().sheet(sheet_id).unwrap().entities[&id].clone() else { unreachable!() };
        edited.attrs.insert(crate::block::BLOCK_PITCH_ATTR.into(), "3".into());
        let err = engine
            .execute(Command::UpdateEntity { sheet_id, entity: Entity::Symbol(edited) })
            .expect_err("知らない間隔への編集は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("block_pitch")), "{err:?}");
        assert_eq!(serde_json::to_string(engine.project()).unwrap(), before, "編集を断ったのに図面が変わった");
    }

    /// A 2.5 mm block placed through the engine at 0, 90, 180 and 270 degrees, plain and mirrored, reports its pins on the 2.5 mm grid, and wires drawn from those reported points to labels connect each pin to the same pin of an unturned twin: one two-pin net per pin and no unconnected pin.
    /// エンジンで0・90・180・270度、そのままとミラーで置いた2.5mm間隔のブロックは、ピンを2.5mmグリッド上に報告し、その点から引いてラベルを付けた配線は、各ピンを回していない同じブロックの同じピンへつなぐ: ピンごとに2ピンのネットが1つでき、未接続のピンは無い。
    #[test]
    fn a_turned_fine_block_reports_grid_pins_that_wires_connect_to() {
        use crate::symbol::PinDir;
        let (mut engine, sheet_id) = test_engine();
        // 左2本・右1本・上1本 (左右の偶奇が違う)、大きさ自動 = 7.5 x 7.5 で外形は両軸ともずれる
        let pins = r#"{"left":[{"no":"1"},{"no":"2"}],"right":[{"no":"3"}],"top":[{"no":"4"}]}"#;
        let on_grid = |v: f64| ((v / 2.5) - (v / 2.5).round()).abs() < 1e-9;
        let placements = [(0, false), (90, false), (180, false), (270, false), (0, true), (90, true), (180, true), (270, true)];
        for (i, &(rotation, mirror)) in placements.iter().enumerate() {
            let x = 50.0 + 40.0 * i as f64;
            for (row, (turn, flip)) in [(rotation, mirror), (0, false)].into_iter().enumerate() {
                let Entity::Symbol(mut s) = crate::block::test_block(&format!("{}{i}", ["A", "B"][row]), "", x, 50.0 + 70.0 * row as f64, pins) else { unreachable!() };
                s.attrs.insert(crate::block::BLOCK_PITCH_ATTR.into(), "2.5".into());
                s.rotation = turn;
                s.mirror = flip;
                let id = s.id;
                engine.execute(Command::AddEntity { sheet_id, entity: Entity::Symbol(s) }).expect("置ける");
                let reported = crate::pin_wiring::sheet_part_pins(engine.project().sheet(sheet_id).unwrap(), id).expect("ピン");
                assert_eq!(reported.pins.len(), 4);
                for pin in &reported.pins {
                    assert!(on_grid(pin.x) && on_grid(pin.y), "回転{turn}・ミラー{flip}: ピン{} ({}, {})", pin.number, pin.x, pin.y);
                    // 報告された点から電線の出る向きへ5mm引き、その先に同じピン番号どうしの名前のラベル
                    let (dx, dy) = match pin.dir {
                        PinDir::Left => (-5.0, 0.0),
                        PinDir::Right => (5.0, 0.0),
                        PinDir::Up => (0.0, -5.0),
                        PinDir::Down => (0.0, 5.0),
                    };
                    let end = Point::new(pin.x + dx, pin.y + dy);
                    let mut wire = sample_wire();
                    if let Entity::Wire(w) = &mut wire {
                        w.points = vec![Point::new(pin.x, pin.y), end];
                    }
                    engine.execute(Command::AddEntity { sheet_id, entity: wire }).expect("配線");
                    let label = Entity::NetLabel(NetLabel {
                        id: Uuid::new_v4(),
                        at: end,
                        name: format!("N{i}-{}", pin.number),
                        rotation: 0,
                        attrs: Default::default(),
                    });
                    engine.execute(Command::AddEntity { sheet_id, entity: label }).expect("ラベル");
                }
            }
        }
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let defs = crate::symbol::sheet_symbol_defs(sheet);
        let nets = crate::netlist::extract_netlist(sheet, &defs);
        assert_eq!(nets.len(), placements.len() * 4, "{nets:?}");
        for net in &nets {
            let mut got: Vec<String> = net.pins.iter().map(|p| format!("{}:{}", p.reference, p.pin)).collect();
            got.sort();
            let (i, no) = net.name.trim_start_matches('N').split_once('-').expect("ラベル名");
            assert_eq!(got, vec![format!("A{i}:{no}"), format!("B{i}:{no}")], "{}", net.name);
        }
        let diags = crate::verify::verify_sheet(sheet, &defs);
        assert!(diags.iter().all(|d| d.code != "erc.unconnected_pin"), "{diags:?}");
    }

    /// A note whose colour is a name the drawing does not know (a typo, or a raw colour code) is refused instead of being stored and silently drawn in black.
    /// 図面が知らない色名 (打ち間違いや生の色コード) を付けた注記は、黙って黒で描かれるのではなく拒否される。
    #[test]
    fn a_note_with_an_unknown_colour_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        for bad in ["#ff0000", "red", "赤", "", "Accent"] {
            let err = engine
                .execute(Command::AddEntity {
                    sheet_id,
                    entity: styled_note(Some(bad)),
                })
                .expect_err("知らない色は拒否される");
            assert!(matches!(err, CoreError::InvalidCommand(_)), "{bad}: {err:?}");
        }
        assert!(
            engine.project().sheet(sheet_id).unwrap().entities.is_empty(),
            "拒否された注記はシートに残らない"
        );
    }

    /// A note that uses one of the drawing's colour tokens (or no colour at all) is accepted.
    /// 図面の色トークンを使った注記 (色を指定しない注記も) は受け付けられる。
    #[test]
    fn a_note_with_a_known_colour_token_is_accepted() {
        let (mut engine, sheet_id) = test_engine();
        for good in [None, Some("default"), Some("accent"), Some("warning")] {
            engine
                .execute(Command::AddEntity {
                    sheet_id,
                    entity: styled_note(good),
                })
                .unwrap_or_else(|e| panic!("{good:?} は受け付ける: {e:?}"));
        }
        assert_eq!(engine.project().sheet(sheet_id).unwrap().entities.len(), 4);
    }

    /// Changing an existing note to an unknown colour is refused too, and the note keeps the colour it had.
    /// 既にある注記を知らない色へ変える更新も拒否され、注記は元の色のままになる。
    #[test]
    fn recolouring_a_note_to_an_unknown_colour_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let good = styled_note(Some("accent"));
        let id = good.id();
        engine.execute(Command::AddEntity { sheet_id, entity: good }).unwrap();
        let Entity::Text(mut broken) =
            engine.project().sheet(sheet_id).unwrap().entities[&id].clone()
        else {
            unreachable!()
        };
        broken.color = Some("#ff0000".into());
        let err = engine
            .execute(Command::UpdateEntity {
                sheet_id,
                entity: Entity::Text(broken),
            })
            .expect_err("生の色コードへの更新は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        let Entity::Text(kept) = &engine.project().sheet(sheet_id).unwrap().entities[&id] else {
            unreachable!()
        };
        assert_eq!(kept.color.as_deref(), Some("accent"), "拒否されたのに書き換わっている");
    }

    /// A note whose leader points at an entity id that does not exist on the sheet is refused instead of being stored with a leader line that never draws.
    /// シート上に存在しないIDへ引き出し線を向けた注記は、いつまでも描かれない引き出し線を持ったまま保存されるのではなく拒否される。
    #[test]
    fn a_note_with_an_unknown_leader_target_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let mut note = TextEntity {
            id: Uuid::new_v4(),
            at: Point::new(20.0, 20.0),
            text: "対象なし".into(),
            height: 2.5,
            rotation: 0,
            anchor: TextAnchor::Start,
            color: None,
            bold: false,
            leader_to: Some(Uuid::new_v4()),
            spacing: None,
            stretch: None,
        };
        let err = engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: Entity::Text(note.clone()),
            })
            .expect_err("存在しない対象は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert!(engine.project().sheet(sheet_id).unwrap().entities.is_empty());

        // 自分自身を指すのも拒否される (長さ0の引き出し線に意味は無い)
        note.leader_to = Some(note.id);
        let err = engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: Entity::Text(note),
            })
            .expect_err("自分自身を指す引き出し線は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
    }

    /// A note can set its leader to another entity already on the sheet, and clearing the leader (setting it back to None) is undoable like any other update.
    /// 注記はシート上の他のエンティティへ引き出し先を設定でき、引き出し先を外す更新 (Noneへ戻す) も他の更新と同じくundoできる。
    #[test]
    fn a_note_can_target_an_existing_entity_and_the_leader_can_be_cleared() {
        let (mut engine, sheet_id) = test_engine();
        let target = sample_wire();
        let target_id = target.id();
        engine.execute(Command::AddEntity { sheet_id, entity: target }).unwrap();

        let note = Entity::Text(TextEntity {
            id: Uuid::new_v4(),
            at: Point::new(20.0, 20.0),
            text: "対象あり".into(),
            height: 2.5,
            rotation: 0,
            anchor: TextAnchor::Start,
            color: None,
            bold: false,
            leader_to: Some(target_id),
            spacing: None,
            stretch: None,
        });
        let note_id = note.id();
        engine.execute(Command::AddEntity { sheet_id, entity: note }).unwrap();
        let Entity::Text(t) = &engine.project().sheet(sheet_id).unwrap().entities[&note_id] else {
            unreachable!()
        };
        assert_eq!(t.leader_to, Some(target_id));

        let mut cleared = t.clone();
        cleared.leader_to = None;
        engine
            .execute(Command::UpdateEntity { sheet_id, entity: Entity::Text(cleared) })
            .unwrap();
        assert_eq!(
            engine.undo().unwrap().unwrap().ops.len(),
            1,
            "更新のundoも1回で戻る"
        );
        let Entity::Text(restored) = &engine.project().sheet(sheet_id).unwrap().entities[&note_id]
        else {
            unreachable!()
        };
        assert_eq!(restored.leader_to, Some(target_id), "undoで引き出し先が復元される");
    }

    /// Adding an entity can be undone (the entity disappears) and redone (it comes back).
    /// エンティティの追加はundoで消え、redoで復活する。
    #[test]
    fn add_undo_redo_entity() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let id = wire.id();

        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: wire,
            })
            .unwrap();
        assert!(engine.project().sheets[0].entities.contains_key(&id));

        let patch = engine.undo().unwrap().unwrap();
        assert!(!engine.project().sheets[0].entities.contains_key(&id));
        assert!(matches!(patch.ops[0], PatchOp::EntityRemoved { .. }));

        engine.redo().unwrap().unwrap();
        assert!(engine.project().sheets[0].entities.contains_key(&id));
    }

    /// Moving entities shifts their coordinates; undo restores the original position exactly.
    /// 移動でエンティティの座標が動き、undoで元の位置に正確に戻る。
    #[test]
    fn move_and_undo_restores_position() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let id = wire.id();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: wire,
            })
            .unwrap();
        engine
            .execute(Command::MoveEntities {
                sheet_id,
                ids: vec![id],
                dx: 5.0,
                dy: 2.5,
            })
            .unwrap();
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&id] else {
            panic!()
        };
        assert_eq!(w.points[0].x, 15.0);
        engine.undo().unwrap().unwrap();
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&id] else {
            panic!()
        };
        assert_eq!(w.points[0].x, 10.0);
    }

    /// Deleting several entities at once is a single undo step that restores all of them.
    /// 複数エンティティの一括削除は1回のundoで全て復元される。
    #[test]
    fn delete_multiple_and_undo() {
        let (mut engine, sheet_id) = test_engine();
        let a = sample_wire();
        let b = sample_wire();
        let (ida, idb) = (a.id(), b.id());
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: a,
            })
            .unwrap();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: b,
            })
            .unwrap();
        engine
            .execute(Command::DeleteEntities {
                sheet_id,
                ids: vec![ida, idb],
            })
            .unwrap();
        assert!(engine.project().sheets[0].entities.is_empty());
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].entities.len(), 2);
        assert!(engine.project().sheets[0].entities.contains_key(&ida));
        assert!(engine.project().sheets[0].entities.contains_key(&idb));
    }

    /// Sheets can be added and removed; undoing a removal restores the sheet with its original id and position.
    /// シートは追加・削除でき、削除のundoは元のid・位置のままシートを復元する。
    #[test]
    fn sheet_add_remove_undo() {
        let (mut engine, _) = test_engine();
        engine
            .execute(Command::AddSheet {
                id: None,
                name: "TB2".into(),
                size: PaperSize::A4,
                orientation: Orientation::Portrait,
                kind: SheetKind::Schematic,
            })
            .unwrap();
        assert_eq!(engine.project().sheets.len(), 2);
        let new_id = engine.project().sheets[1].id;
        engine
            .execute(Command::RemoveSheet { sheet_id: new_id })
            .unwrap();
        assert_eq!(engine.project().sheets.len(), 1);
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets.len(), 2);
        assert_eq!(engine.project().sheets[1].id, new_id);
    }

    /// 3枚のシート (Sheet1, B, C) を持つエンジンと、並び順のシートid。
    fn three_sheets() -> (Engine, Vec<SheetId>) {
        let mut project = Project::new("test");
        for name in ["B", "C"] {
            project.sheets.push(Sheet::new(name, PaperSize::A3, Orientation::Landscape));
        }
        let ids = project.sheets.iter().map(|s| s.id).collect();
        (Engine::new(project), ids)
    }

    fn sheet_order(engine: &Engine) -> Vec<SheetId> {
        engine.project().sheets.iter().map(|s| s.id).collect()
    }

    /// Moving the first sheet to the last position shifts the sheets in between one place forward.
    /// 先頭のシートを末尾へ移すと、間のシートが1つずつ前に詰まる。
    #[test]
    fn move_sheet_forward() {
        let (mut engine, ids) = three_sheets();
        let patch = engine.execute(Command::MoveSheet { sheet_id: ids[0], index: 2 }).unwrap();
        assert_eq!(sheet_order(&engine), vec![ids[1], ids[2], ids[0]]);
        assert!(matches!(patch.ops[..], [PatchOp::SheetMoved { sheet_id, index: 2 }] if sheet_id == ids[0]));
    }

    /// Moving the last sheet to the front shifts the other sheets one place back.
    /// 末尾のシートを先頭へ移すと、ほかのシートが1つずつ後ろへずれる。
    #[test]
    fn move_sheet_backward() {
        let (mut engine, ids) = three_sheets();
        engine.execute(Command::MoveSheet { sheet_id: ids[2], index: 0 }).unwrap();
        assert_eq!(sheet_order(&engine), vec![ids[2], ids[0], ids[1]]);
    }

    /// A position past the end puts the sheet last.
    /// シート数を超える位置を指定すると末尾に移る。
    #[test]
    fn move_sheet_past_the_end_goes_last() {
        let (mut engine, ids) = three_sheets();
        let patch = engine.execute(Command::MoveSheet { sheet_id: ids[0], index: 99 }).unwrap();
        assert_eq!(sheet_order(&engine), vec![ids[1], ids[2], ids[0]]);
        assert!(matches!(patch.ops[..], [PatchOp::SheetMoved { index: 2, .. }]));
    }

    /// Moving a sheet to where it already is changes nothing and adds no undo step.
    /// 今と同じ位置への移動は何も変えず、元に戻す履歴も増えない。
    #[test]
    fn move_sheet_to_the_same_place_adds_no_history() {
        let (mut engine, ids) = three_sheets();
        for (sheet_id, index) in [(ids[1], 1), (ids[2], 99)] {
            let patch = engine.execute(Command::MoveSheet { sheet_id, index }).unwrap();
            assert!(patch.ops.is_empty());
        }
        assert_eq!(engine.undo_depth(), 0);
        assert_eq!(engine.revision(), 0);
    }

    /// Moving a sheet that does not exist is refused.
    /// 存在しないシートの移動は拒否される。
    #[test]
    fn move_an_unknown_sheet_is_refused() {
        let (mut engine, ids) = three_sheets();
        let err = engine
            .execute(Command::MoveSheet { sheet_id: Uuid::new_v4(), index: 0 })
            .unwrap_err();
        assert!(matches!(err, CoreError::SheetNotFound(_)), "{err:?}");
        assert_eq!(sheet_order(&engine), ids);
    }

    /// Undoing a sheet move puts the sheets back in their previous order.
    /// シートの移動を元に戻すと、移動前の並び順になる。
    #[test]
    fn undo_restores_the_sheet_order() {
        let (mut engine, ids) = three_sheets();
        engine.execute(Command::MoveSheet { sheet_id: ids[0], index: 2 }).unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(sheet_order(&engine), ids);
    }

    /// Redoing an undone sheet move applies the same order again.
    /// 元に戻した移動をやり直すと、移動後の並び順にもう一度なる。
    #[test]
    fn redo_repeats_the_sheet_move() {
        let (mut engine, ids) = three_sheets();
        engine.execute(Command::MoveSheet { sheet_id: ids[0], index: 2 }).unwrap();
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();
        assert_eq!(sheet_order(&engine), vec![ids[1], ids[2], ids[0]]);
    }

    /// Moving a sheet leaves its contents and every sheet id exactly as they were.
    /// シートを移動しても、中の要素とどのシートのidも変わらない。
    #[test]
    fn move_sheet_leaves_contents_and_ids_untouched() {
        let (mut engine, ids) = three_sheets();
        engine.execute(Command::AddEntity { sheet_id: ids[0], entity: sample_wire() }).unwrap();
        let before = serde_json::to_value(engine.project().sheet(ids[0]).unwrap()).unwrap();
        engine.execute(Command::MoveSheet { sheet_id: ids[0], index: 1 }).unwrap();
        let after = serde_json::to_value(engine.project().sheet(ids[0]).unwrap()).unwrap();
        assert_eq!(before, after);
        assert_eq!(sheet_order(&engine), vec![ids[1], ids[0], ids[2]]);
    }

    /// The sheet move command is plain JSON ("move_sheet" with a sheet id and a position).
    /// シート移動のコマンドは、シートidと位置を持つ素のJSON (move_sheet) で送れる。
    #[test]
    fn move_sheet_is_plain_json() {
        let id = Uuid::new_v4();
        let json = serde_json::json!({"type": "move_sheet", "sheet_id": id, "index": 1});
        let cmd: Command = serde_json::from_value(json.clone()).unwrap();
        assert!(matches!(cmd, Command::MoveSheet { index: 1, .. }));
        assert_eq!(serde_json::to_value(&cmd).unwrap(), json);
    }

    fn put(engine: &mut Engine, sheet_id: SheetId, entity: Entity) -> EntityId {
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        id
    }

    /// シートを複製し、追加されたシート (元のすぐ後ろ) のコピーを返す。
    fn duplicate(engine: &mut Engine, source: SheetId, name: Option<&str>) -> Sheet {
        let patch = engine
            .execute(Command::DuplicateSheet { sheet_id: source, name: name.map(str::to_string) })
            .unwrap();
        let [PatchOp::SheetAdded { index, sheet }, devices @ ..] = &patch.ops[..] else {
            panic!("シート追加のパッチであること: {:?}", patch.ops)
        };
        // シートのほかに届くのは、写しのシンボルが指す新しい機器だけ (1台につき1つ)
        let added: Vec<_> = devices
            .iter()
            .map(|op| match op {
                PatchOp::DeviceUpserted { device } => device.id,
                other => panic!("{other:?}"),
            })
            .collect();
        let used: std::collections::BTreeSet<_> = sheet
            .entities
            .values()
            .filter_map(|e| if let Entity::Symbol(s) = e { s.device } else { None })
            .collect();
        assert_eq!(added, used.into_iter().collect::<Vec<_>>());
        assert_eq!(engine.project().sheets[*index].id, sheet.id);
        sheet.clone()
    }

    fn part(symbol_id: &str, reference: &str) -> Entity {
        let mut entity = place(symbol_id);
        if let Entity::Symbol(s) = &mut entity {
            s.reference = reference.into();
        }
        entity
    }

    fn net_label(name: &str) -> Entity {
        Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(30.0, 30.0),
            name: name.into(),
            rotation: 0,
            attrs: Default::default(),
        })
    }

    fn references(sheet: &Sheet) -> Vec<String> {
        let mut found: Vec<String> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some(s.reference.clone()),
                _ => None,
            })
            .collect();
        found.sort();
        found
    }

    fn label_names(sheet: &Sheet) -> Vec<String> {
        sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::NetLabel(l) => Some(l.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// Duplicating a sheet puts the copy right after the original, as a new sheet of its own.
    /// シートを複製すると、コピーは元のすぐ後ろに、別の新しいシートとして入る。
    #[test]
    fn duplicate_sheet_is_inserted_after_the_source() {
        let (mut engine, ids) = three_sheets();
        let copy = duplicate(&mut engine, ids[1], None);
        assert!(!ids.contains(&copy.id));
        assert_eq!(sheet_order(&engine), vec![ids[0], ids[1], copy.id, ids[2]]);
        assert_eq!(copy.variant_of, None);
    }

    /// The copy holds as many elements as the original, and none of them shares an id with the original.
    /// コピーには元と同じ数の要素が入り、どの要素も元とは別のidになる。
    #[test]
    fn duplicated_entities_get_new_ids() {
        let (mut engine, sheet_id) = test_engine();
        put(&mut engine, sheet_id, sample_wire());
        put(&mut engine, sheet_id, part("relay_coil", "K1"));
        let copy = duplicate(&mut engine, sheet_id, None);
        let source = engine.project().sheet(sheet_id).unwrap();
        assert_eq!(copy.entities.len(), source.entities.len());
        assert!(copy.entities.keys().all(|id| !source.entities.contains_key(id)));
        assert!(copy.entities.iter().all(|(id, e)| *id == e.id()));
    }

    /// A note with a leader line in the copy points at the copied element, not at the original one.
    /// コピーの引き出し線つき注記は、元ではなくコピーされた要素を指す。
    #[test]
    fn duplicated_note_leader_points_at_the_copy() {
        let (mut engine, sheet_id) = test_engine();
        let target = put(&mut engine, sheet_id, part("relay_coil", "K1"));
        let mut note = styled_note(None);
        if let Entity::Text(t) = &mut note {
            t.leader_to = Some(target);
        }
        put(&mut engine, sheet_id, note);
        let copy = duplicate(&mut engine, sheet_id, None);
        let leader = copy
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Text(t) => t.leader_to,
                _ => None,
            })
            .expect("引き出し先がある");
        assert!(matches!(copy.entities.get(&leader), Some(Entity::Symbol(_))));
    }

    /// Without a name the copy is called "name (2)", and the next copy takes the next free number.
    /// 名前を指定しないとコピーは「元の名前 (2)」になり、次の複製は空いている次の番号になる。
    #[test]
    fn duplicate_sheet_default_names_count_up() {
        let (mut engine, sheet_id) = test_engine();
        let source = engine.project().sheets[0].name.clone();
        assert_eq!(duplicate(&mut engine, sheet_id, None).name, format!("{source} (2)"));
        assert_eq!(duplicate(&mut engine, sheet_id, None).name, format!("{source} (3)"));
        assert_eq!(duplicate(&mut engine, sheet_id, Some("  ")).name, format!("{source} (4)"));
    }

    /// A name given with the command is used for the copy.
    /// 名前を指定して複製すると、コピーはその名前になる。
    #[test]
    fn duplicate_sheet_uses_the_given_name() {
        let (mut engine, sheet_id) = test_engine();
        assert_eq!(duplicate(&mut engine, sheet_id, Some("予備回路")).name, "予備回路");
    }

    /// Device tags in the copy continue after the highest number in the project, while a coil and its contact still share one tag.
    /// コピーの機器の参照記号はプロジェクトの最大番号の続きになり、同じ記号のコイルと接点はコピーでも同じ記号のままになる。
    #[test]
    fn duplicated_reference_designators_do_not_repeat() {
        let (mut engine, sheet_id) = test_engine();
        put(&mut engine, sheet_id, part("relay_coil", "K01"));
        put(&mut engine, sheet_id, part("relay_contact_no", "K01"));
        let copy = duplicate(&mut engine, sheet_id, None);
        assert_eq!(references(&copy), vec!["K02", "K02"]);
    }

    /// Wire numbers are left empty in the copy, so it can be numbered again.
    /// コピーの線番は空になる (改めて採番できる)。
    #[test]
    fn duplicated_wire_numbers_are_cleared() {
        let (mut engine, sheet_id) = test_engine();
        let mut wire = sample_wire();
        if let Entity::Wire(w) = &mut wire {
            w.net = Some("101".into());
        }
        put(&mut engine, sheet_id, wire);
        let copy = duplicate(&mut engine, sheet_id, None);
        assert!(copy.entities.values().all(|e| matches!(e, Entity::Wire(w) if w.net.is_none())));
    }

    /// A net label used twice on the original and on no other sheet gets a new name in the copy, so the two circuits are not joined.
    /// 元のシートにだけ2か所あるネットラベルは、コピーでは別の名前になり、2つの回路がつながらない。
    #[test]
    fn duplicated_internal_net_labels_are_renamed() {
        let (mut engine, sheet_id) = test_engine();
        put(&mut engine, sheet_id, net_label("SIG"));
        put(&mut engine, sheet_id, net_label("SIG"));
        let copy = duplicate(&mut engine, sheet_id, None);
        assert_eq!(label_names(&copy), vec!["SIG_1", "SIG_1"]);
    }

    /// A net label that also exists on a third sheet keeps its name in the copy, staying on that net.
    /// ほかのシートにもあるネットラベルは、コピーでも名前が変わらず、同じネットのままになる。
    #[test]
    fn duplicated_shared_net_labels_keep_their_name() {
        let (mut engine, ids) = three_sheets();
        put(&mut engine, ids[0], net_label("P24"));
        put(&mut engine, ids[0], net_label("P24"));
        put(&mut engine, ids[2], net_label("P24"));
        let copy = duplicate(&mut engine, ids[0], None);
        assert_eq!(label_names(&copy), vec!["P24", "P24"]);
    }

    /// 名前のラベルを、配線の右端 (130, `y`) に付けた抵抗を1つ置く。
    fn put_labelled_resistor(engine: &mut Engine, sheet_id: SheetId, reference: &str, y: f64, name: &str) {
        put_resistor_wire(engine, sheet_id, reference, y);
        put_label_at(engine, sheet_id, name, Point::new(130.0, y));
    }

    /// 2番ピンから (130, `y`) まで配線を引いた抵抗を1つ置く。
    fn put_resistor_wire(engine: &mut Engine, sheet_id: SheetId, reference: &str, y: f64) {
        let mut resistor = part("resistor", reference);
        if let Entity::Symbol(s) = &mut resistor {
            s.at = Point::new(100.0, y);
        }
        put(engine, sheet_id, resistor);
        put_wire(engine, sheet_id, Point::new(107.5, y), Point::new(130.0, y));
    }

    fn put_wire(engine: &mut Engine, sheet_id: SheetId, from: Point, to: Point) {
        let mut wire = sample_wire();
        if let Entity::Wire(w) = &mut wire {
            w.points = vec![from, to];
        }
        put(engine, sheet_id, wire);
    }

    fn put_label_at(engine: &mut Engine, sheet_id: SheetId, name: &str, at: Point) {
        let mut label = net_label(name);
        if let Entity::NetLabel(l) = &mut label {
            l.at = at;
        }
        put(engine, sheet_id, label);
    }

    /// シートのネット (名前, ピンの参照記号の並び)。
    fn nets_with_parts(sheet: &Sheet) -> Vec<(String, Vec<String>)> {
        crate::netlist::extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet))
            .into_iter()
            .map(|n| (n.name, n.pins.into_iter().map(|p| p.reference).collect()))
            .collect()
    }

    /// Labels that carry the name of a power mark on the same sheet keep their name in the copy, so the copied parts stay on the copied power rail.
    /// 同じシートの電源の印と同じ名前のネットラベルは、コピーでも名前が変わらず、コピーした部品はコピーした電源につながったままになる。
    #[test]
    fn duplicated_labels_stay_on_the_copied_power_rail() {
        let (mut engine, sheet_id) = test_engine();
        put_resistor_wire(&mut engine, sheet_id, "R1", 50.0);
        put_labelled_resistor(&mut engine, sheet_id, "R2", 100.0, "P24");
        put_labelled_resistor(&mut engine, sheet_id, "R3", 150.0, "P24");
        let mut rail = part("power_rail", "");
        if let Entity::Symbol(s) = &mut rail {
            s.at = Point::new(130.0, 50.0);
            s.value = "P24".into();
        }
        put(&mut engine, sheet_id, rail);
        let copy = duplicate(&mut engine, sheet_id, None);
        assert_eq!(label_names(&copy), ["P24", "P24"]);
        let nets = nets_with_parts(&copy);
        let (_, parts) = nets.iter().find(|(name, _)| name == "P24").expect("P24のネット");
        assert_eq!(parts, &["", "R4", "R5", "R6"], "{nets:?}");
    }

    /// USB のポート (ピン `no`) を1つ置き、ピンから横へ `dx` だけ配線を引いて、その先にラベルを付ける。
    fn put_labelled_port(engine: &mut Engine, sheet_id: SheetId, reference: &str, x: f64, no: &str, dx: f64, name: &str) {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let side = if dx > 0.0 { "right" } else { "left" };
        let id = put(engine, sheet_id, Entity::Symbol(port_block(reference, x, 100.0, side, no, &USB)));
        let from = pin_at(engine.project().sheet(sheet_id).unwrap(), id, no);
        let to = Point::new(from.x + dx, from.y);
        put_wire(engine, sheet_id, from, to);
        put_label_at(engine, sheet_id, name, to);
    }

    /// When two ports are joined by labels and a part taps one contact with a "name.contact" label, all of them get the same new name in the copy, so the tap stays on the copied port.
    /// ラベルでつないだ2つのポートの1つの接点に「名前.接点」のラベルで部品をつないでいるとき、コピーではどのラベルも同じ新しい名前になり、部品はコピーしたポートにつながったままになる。
    #[test]
    fn duplicated_port_labels_and_their_contact_label_are_renamed_together() {
        let (mut engine, sheet_id) = test_engine();
        put_labelled_port(&mut engine, sheet_id, "CN1", 100.0, "U3", 10.0, "USB_MIC");
        put_labelled_port(&mut engine, sheet_id, "CN2", 200.0, "P1", -10.0, "USB_MIC");
        put_labelled_resistor(&mut engine, sheet_id, "R1", 150.0, "USB_MIC.VBUS");
        let copy = duplicate(&mut engine, sheet_id, None);
        let mut names = label_names(&copy);
        names.sort();
        assert_eq!(names, ["USB_MIC_1", "USB_MIC_1", "USB_MIC_1.VBUS"]);
        let nets = nets_with_parts(&copy);
        let (_, parts) = nets.iter().find(|(name, _)| name == "USB_MIC_1.VBUS").expect("VBUSのネット");
        assert_eq!(parts, &["CN3", "CN4", "R2"], "{nets:?}");
    }

    /// When two parts tap one contact of a port that has a single label, the label of the port and both contact labels change together in the copy.
    /// ラベルが1つだけのポートの同じ接点に2つの部品をつないでいるとき、コピーではポートのラベルと2つの接点のラベルが一緒に変わる。
    #[test]
    fn duplicated_contact_labels_follow_the_label_of_their_port() {
        let (mut engine, sheet_id) = test_engine();
        put_labelled_port(&mut engine, sheet_id, "CN1", 100.0, "U3", 10.0, "USB_MIC");
        put_labelled_resistor(&mut engine, sheet_id, "R1", 150.0, "USB_MIC.VBUS");
        put_labelled_resistor(&mut engine, sheet_id, "R2", 180.0, "USB_MIC.VBUS");
        let copy = duplicate(&mut engine, sheet_id, None);
        let mut names = label_names(&copy);
        names.sort();
        assert_eq!(names, ["USB_MIC_1", "USB_MIC_1.VBUS", "USB_MIC_1.VBUS"]);
        let nets = nets_with_parts(&copy);
        let (_, parts) = nets.iter().find(|(name, _)| name == "USB_MIC_1.VBUS").expect("VBUSのネット");
        assert_eq!(parts, &["CN2", "R3", "R4"], "{nets:?}");
    }

    /// Duplicating a sheet does not change the original sheet.
    /// シートを複製しても、元のシートは何も変わらない。
    #[test]
    fn duplicate_sheet_leaves_the_source_unchanged() {
        let (mut engine, sheet_id) = test_engine();
        put(&mut engine, sheet_id, part("relay_coil", "K1"));
        put(&mut engine, sheet_id, net_label("SIG"));
        put(&mut engine, sheet_id, net_label("SIG"));
        let before = serde_json::to_value(engine.project().sheet(sheet_id).unwrap()).unwrap();
        duplicate(&mut engine, sheet_id, None);
        let after = serde_json::to_value(engine.project().sheet(sheet_id).unwrap()).unwrap();
        assert_eq!(before, after);
    }

    /// Undoing a sheet duplication removes the copy.
    /// シートの複製を元に戻すと、コピーが消える。
    #[test]
    fn undo_removes_the_duplicated_sheet() {
        let (mut engine, ids) = three_sheets();
        duplicate(&mut engine, ids[0], None);
        engine.undo().unwrap().unwrap();
        assert_eq!(sheet_order(&engine), ids);
    }

    /// Redoing a duplication brings back the very same copy, with the same sheet and element ids.
    /// 複製をやり直すと、シートも要素も同じidのまま、同じコピーが戻る。
    #[test]
    fn redo_brings_back_the_same_duplicated_sheet() {
        let (mut engine, sheet_id) = test_engine();
        put(&mut engine, sheet_id, part("relay_coil", "K1"));
        let copy = duplicate(&mut engine, sheet_id, None);
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();
        let back = engine.project().sheet(copy.id).expect("同じidのシート");
        assert_eq!(serde_json::to_value(back).unwrap(), serde_json::to_value(&copy).unwrap());
    }

    /// A panel-layout sheet can be duplicated, and its parts keep pointing at the same device tags.
    /// 盤レイアウトシートも複製でき、盤の部品は同じ参照記号を指したままになる。
    #[test]
    fn duplicated_panel_sheet_keeps_footprint_references() {
        let (mut engine, _) = test_engine();
        engine
            .execute(Command::AddSheet {
                id: None,
                name: "盤".into(),
                size: PaperSize::A3,
                orientation: Orientation::Landscape,
                kind: SheetKind::Panel,
            })
            .unwrap();
        let panel = engine.project().sheets[1].id;
        for entity in sample_panel_entities() {
            put(&mut engine, panel, entity);
        }
        let copy = duplicate(&mut engine, panel, None);
        assert_eq!(copy.kind, SheetKind::Panel);
        assert!(copy
            .entities
            .values()
            .any(|e| matches!(e, Entity::Footprint(f) if f.reference == "K1")));
    }

    /// FreeCAD links stay with the original parts and are not copied.
    /// FreeCADとの対応付けは元の部品だけに残り、コピーには付かない。
    #[test]
    fn duplicate_sheet_does_not_copy_mech_links() {
        let (mut engine, sheet_id) = test_engine();
        let target = put(&mut engine, sheet_id, part("relay_coil", "K1"));
        let link: MechLink = serde_json::from_value(serde_json::json!({"entity_id": target})).unwrap();
        engine.execute(Command::SetMechLink { link }).unwrap();
        duplicate(&mut engine, sheet_id, None);
        let linked: Vec<EntityId> = engine.project().mech_links.iter().map(|l| l.entity_id).collect();
        assert_eq!(linked, vec![crate::mech::mech_key(engine.project(), target)]);
    }

    /// Duplicating a sheet that does not exist is refused.
    /// 存在しないシートの複製は拒否される。
    #[test]
    fn duplicate_an_unknown_sheet_is_refused() {
        let (mut engine, ids) = three_sheets();
        let err = engine
            .execute(Command::DuplicateSheet { sheet_id: Uuid::new_v4(), name: None })
            .unwrap_err();
        assert!(matches!(err, CoreError::SheetNotFound(_)), "{err:?}");
        assert_eq!(sheet_order(&engine), ids);
    }

    /// The duplicate command is plain JSON ("duplicate_sheet" with a sheet id), and the name may be left out.
    /// シート複製のコマンドは、シートidを持つ素のJSON (duplicate_sheet) で送れ、名前は省略できる。
    #[test]
    fn duplicate_sheet_is_plain_json() {
        let id = Uuid::new_v4();
        let json = serde_json::json!({"type": "duplicate_sheet", "sheet_id": id});
        let cmd: Command = serde_json::from_value(json).unwrap();
        assert!(matches!(&cmd, Command::DuplicateSheet { name: None, .. }));
        let back: Command = serde_json::from_str(&serde_json::to_string(&cmd).unwrap()).unwrap();
        assert!(matches!(back, Command::DuplicateSheet { sheet_id, name: None } if sheet_id == id));
    }

    /// Adding a sheet without naming a kind gives an ordinary schematic sheet, and a panel-layout sheet is added by asking for the panel kind (undo removes it either way).
    /// 種別を指定しないシート追加は通常の回路図シートになり、盤レイアウトシートは種別を指定して追加する(どちらもundoで消える)。
    #[test]
    fn add_sheet_defaults_to_schematic_and_can_add_a_panel_sheet() {
        let (mut engine, _) = test_engine();
        engine
            .execute(Command::AddSheet {
                id: None,
                name: "回路".into(),
                size: PaperSize::A3,
                orientation: Orientation::Landscape,
                kind: SheetKind::default(),
            })
            .unwrap();
        assert_eq!(engine.project().sheets[1].kind, SheetKind::Schematic);
        engine
            .execute(Command::AddSheet {
                id: None,
                name: "盤レイアウト".into(),
                size: PaperSize::A3,
                orientation: Orientation::Landscape,
                kind: SheetKind::Panel,
            })
            .unwrap();
        assert_eq!(engine.project().sheets[2].kind, SheetKind::Panel);
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets.len(), 2);
    }

    /// A sheet-add command written before panel sheets existed (no kind field) still works and adds a schematic sheet.
    /// 盤シートが無かった頃に書かれたシート追加コマンド(種別の欄が無い)もそのまま動き、回路図シートを追加する。
    #[test]
    fn a_sheet_add_command_without_a_kind_still_adds_a_schematic_sheet() {
        let cmd: Command = serde_json::from_str(
            r#"{"type":"add_sheet","name":"S2","size":"A3","orientation":"Landscape"}"#,
        )
        .expect("旧いコマンドJSONが読める");
        let Command::AddSheet { kind, .. } = cmd else {
            panic!("シート追加コマンドであること")
        };
        assert_eq!(kind, SheetKind::Schematic);
    }

    fn sample_panel_entities() -> Vec<Entity> {
        vec![
            Entity::PanelOutline(PanelOutline {
                id: Uuid::new_v4(),
                at: Point::new(40.0, 40.0),
                w: 200.0,
                h: 150.0,
                name: "制御盤".into(),
            }),
            Entity::DinRail(DinRail {
                id: Uuid::new_v4(),
                y: 100.0,
                x1: 60.0,
                x2: 220.0,
            }),
            Entity::Duct(Duct {
                id: Uuid::new_v4(),
                at: Point::new(60.0, 60.0),
                w: 160.0,
                h: 20.0,
            }),
            Entity::Footprint(Footprint {
                device: None,
                id: Uuid::new_v4(),
                at: Point::new(80.0, 82.5),
                w: 25.0,
                h: 65.0,
                rotation: 0,
                reference: "K1".into(),
                part_no: "MDK-RLY-24V".into(),
                item_no: None,
            }),
        ]
    }

    /// The four panel entities (panel outline, DIN rail, duct, footprint) are added, moved and deleted with the ordinary entity commands, and every step can be undone.
    /// 盤エンティティ4種(盤外形・DINレール・ダクト・フットプリント)は通常のエンティティ用コマンドで追加・移動・削除でき、どの操作もundoで戻せる。
    #[test]
    fn panel_entities_are_added_moved_and_deleted_with_undo() {
        let (mut engine, sheet_id) = test_engine();
        let entities = sample_panel_entities();
        let ids: Vec<EntityId> = entities.iter().map(|e| e.id()).collect();
        for entity in entities {
            engine
                .execute(Command::AddEntity { sheet_id, entity })
                .unwrap();
        }
        assert_eq!(engine.project().sheets[0].entities.len(), 4);

        engine
            .execute(Command::MoveEntities {
                sheet_id,
                ids: ids.clone(),
                dx: 10.0,
                dy: 5.0,
            })
            .unwrap();
        let Entity::DinRail(rail) = &engine.project().sheets[0].entities[&ids[1]] else {
            panic!("DINレールであること")
        };
        assert_eq!((rail.x1, rail.y), (70.0, 105.0));

        engine
            .execute(Command::DeleteEntities {
                sheet_id,
                ids: ids.clone(),
            })
            .unwrap();
        assert!(engine.project().sheets[0].entities.is_empty());
        engine.undo().unwrap().unwrap(); // 削除を戻す
        engine.undo().unwrap().unwrap(); // 移動を戻す
        let Entity::DinRail(rail) = &engine.project().sheets[0].entities[&ids[1]] else {
            panic!("DINレールであること")
        };
        assert_eq!((rail.x1, rail.y), (60.0, 100.0));
    }

    /// Editing a footprint (its reference, part number or rotation) replaces it wholesale, and undo brings back the previous version.
    /// フットプリントの編集(参照記号・型番・回転)は丸ごと置換で、undoで編集前に戻る。
    #[test]
    fn a_footprint_can_be_edited_and_undone() {
        let (mut engine, sheet_id) = test_engine();
        let entity = Entity::Footprint(Footprint {
            device: None,
            id: Uuid::new_v4(),
            at: Point::new(80.0, 80.0),
            w: 25.0,
            h: 65.0,
            rotation: 0,
            reference: "K1".into(),
            part_no: "MDK-RLY-24V".into(),
            item_no: None,
        });
        let id = entity.id();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: entity.clone(),
            })
            .unwrap();
        let mut edited = entity.clone();
        if let Entity::Footprint(f) = &mut edited {
            f.reference = "K2".into();
            f.rotation = 90;
        }
        engine
            .execute(Command::UpdateEntity {
                sheet_id,
                entity: edited,
            })
            .unwrap();
        let Entity::Footprint(f) = &engine.project().sheets[0].entities[&id] else {
            panic!()
        };
        assert_eq!((f.reference.as_str(), f.rotation), ("K2", 90));
        engine.undo().unwrap().unwrap();
        let Entity::Footprint(f) = &engine.project().sheets[0].entities[&id] else {
            panic!()
        };
        assert_eq!((f.reference.as_str(), f.rotation), ("K1", 0));
    }

    /// Commands serialize to JSON and back without loss, so any client can send them over the wire.
    /// CommandはJSONに往復変換でき、どのクライアントからも送信できる。
    #[test]
    fn command_json_roundtrip() {
        let (_, sheet_id) = test_engine();
        let cmd = Command::AddEntity {
            sheet_id,
            entity: sample_wire(),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        let back: Command = serde_json::from_str(&json).unwrap();
        assert!(matches!(back, Command::AddEntity { .. }));
    }

    /// UpdateEntity replaces an entity wholesale; undo brings back the previous version.
    /// UpdateEntityはエンティティを丸ごと置換し、undoで置換前の状態に戻る。
    #[test]
    fn update_entity_undo_restores_previous_version() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let id = wire.id();
        engine.execute(Command::AddEntity { sheet_id, entity: wire.clone() }).unwrap();
        let mut updated = wire.clone();
        if let Entity::Wire(w) = &mut updated { w.color = "blue".into(); }
        engine.execute(Command::UpdateEntity { sheet_id, entity: updated }).unwrap();
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&id] else { panic!() };
        assert_eq!(w.color, "blue");
        engine.undo().unwrap().unwrap();
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&id] else { panic!() };
        assert_eq!(w.color, "red");
    }

    /// SetTitleBlock updates the sheet's title block; undo restores the previous fields.
    /// SetTitleBlockはシートの表題欄を更新し、undoで以前の内容に戻る。
    #[test]
    fn set_title_block_is_undoable() {
        let (mut engine, sheet_id) = test_engine();
        let mut tb = TitleBlock::default();
        tb.title = "動力系統図".into();
        engine.execute(Command::SetTitleBlock { sheet_id, title_block: tb }).unwrap();
        assert_eq!(engine.project().sheets[0].title_block.title, "動力系統図");
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].title_block.title, "");
    }

    /// Setting a title block with a free field whose name has an upper-case letter is refused and nothing changes.
    /// 名前に大文字を含む自由な欄を持つ表題欄の設定は拒否され、何も変わらない。
    #[test]
    fn set_title_block_refuses_a_bad_field_name() {
        let (mut engine, sheet_id) = test_engine();
        let mut tb = TitleBlock::default();
        tb.fields.insert("Title".into(), "x".into());
        assert!(engine.execute(Command::SetTitleBlock { sheet_id, title_block: tb }).is_err());
        assert!(engine.project().sheets[0].title_block.fields.is_empty());
    }

    /// SetRevisions replaces the revision-table rows; undo restores the previous list.
    /// SetRevisionsは改訂欄の行を置き換え、undoで以前のリストに戻る。
    #[test]
    fn set_revisions_is_undoable() {
        let (mut engine, sheet_id) = test_engine();
        let rev = Revision { mark: "A".into(), date: "2026-08-21".into(), description: "初版".into(), by: "K.T".into(), ..Default::default() };
        engine.execute(Command::SetRevisions { sheet_id, revisions: vec![rev] }).unwrap();
        assert_eq!(engine.project().sheets[0].revisions.len(), 1);
        engine.undo().unwrap().unwrap();
        assert!(engine.project().sheets[0].revisions.is_empty());
    }

    /// The annotation text height of a sheet is set through a command, and undo puts the previous height back.
    /// シートの注記文字高はコマンドで設定し、undoで以前の高さに戻る。
    #[test]
    fn set_sheet_annotation_text_is_undoable() {
        let (mut engine, sheet_id) = test_engine();
        engine
            .execute(Command::SetSheetAnnotationText {
                sheet_id,
                height_mm: Some(1.4),
            })
            .unwrap();
        assert_eq!(engine.project().sheets[0].annotation_text_mm, Some(1.4));
        assert!((engine.project().sheets[0].annotation_text_mm() - 1.4).abs() < 1e-9);
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].annotation_text_mm, None, "設定前へ戻る");
    }

    /// Clearing the annotation text height with null puts the sheet back to the default 2.0mm.
    /// 注記文字高をnullで消すと、シートは既定の2.0mmに戻る。
    #[test]
    fn clearing_the_annotation_text_height_restores_the_default() {
        let (mut engine, sheet_id) = test_engine();
        for height in [Some(3.0), None] {
            engine
                .execute(Command::SetSheetAnnotationText {
                    sheet_id,
                    height_mm: height,
                })
                .unwrap();
        }
        assert_eq!(engine.project().sheets[0].annotation_text_mm, None);
        assert!((engine.project().sheets[0].annotation_text_mm() - 2.0).abs() < 1e-9);
    }

    /// An annotation text height outside 1.0-3.5mm is rejected with a reason, and the sheet is left untouched.
    /// 1.0〜3.5mmの範囲を外れた注記文字高は理由付きで拒否され、シートは書き換わらない。
    #[test]
    fn an_out_of_range_annotation_text_height_is_rejected() {
        let (mut engine, sheet_id) = test_engine();
        for bad in [0.5, 5.0, f64::NAN] {
            let err = engine
                .execute(Command::SetSheetAnnotationText {
                    sheet_id,
                    height_mm: Some(bad),
                })
                .unwrap_err();
            assert!(err.to_string().contains("annotation text height"), "{err}");
        }
        assert_eq!(engine.project().sheets[0].annotation_text_mm, None, "書き換わらない");
    }

    /// The annotation text height command is plain JSON, so AI agents and the CLI can send it.
    /// 注記文字高のコマンドは素のJSONで表現でき、AIやCLIから送れる。
    #[test]
    fn set_sheet_annotation_text_is_plain_json() {
        let (mut engine, sheet_id) = test_engine();
        let json = format!(
            r#"{{"type":"set_sheet_annotation_text","sheet_id":"{sheet_id}","height_mm":1.4}}"#
        );
        let cmd: Command = serde_json::from_str(&json).unwrap();
        engine.execute(cmd).unwrap();
        assert_eq!(engine.project().sheets[0].annotation_text_mm, Some(1.4));
    }

    /// SetPlcSheetOptions saves the PLC I/O drawing settings with the project, and undo puts back what was saved before.
    /// SetPlcSheetOptionsはPLC I/O図面の生成設定をプロジェクトに保存し、undoで保存前の状態に戻る。
    #[test]
    fn set_plc_sheet_options_saves_the_settings_and_undo_restores_them() {
        let mut engine = Engine::new(Project::new("t"));
        let options = crate::plc::PlcSheetOptions {
            ladder_style: crate::plc::LadderStyle::HorizontalBus,
            ..Default::default()
        };
        let patch = engine
            .execute(Command::SetPlcSheetOptions { options: Some(options.clone()) })
            .unwrap();
        assert!(matches!(patch.ops[0], PatchOp::PlcSheetOptionsChanged { .. }));
        assert_eq!(engine.project().plc_generate, Some(options));
        engine.undo().unwrap();
        assert_eq!(engine.project().plc_generate, None);
    }

    /// SetPlcAssignments replaces the whole PLC I/O assignment table of the project; undo restores the previous table.
    /// SetPlcAssignmentsはプロジェクトのPLC I/O割付表を丸ごと置き換え、undoで以前の表に戻る。
    #[test]
    fn set_plc_assignments_is_undoable() {
        let (mut engine, _) = test_engine();
        let row = PlcAssignment {
            device: None,
            id: Uuid::new_v4(),
            module_ref: "PLC1".into(),
            address: "X0".into(),
            signal_name: "起動押釦".into(),
            comment: "PB1".into(),
        };
        let patch = engine
            .execute(Command::SetPlcAssignments {
                assignments: vec![row],
            })
            .unwrap();
        assert!(matches!(
            patch.ops[0],
            PatchOp::PlcAssignmentsReplaced { .. }
        ));
        assert_eq!(engine.project().plc_assignments.len(), 1);
        assert_eq!(engine.project().plc_assignments[0].signal_name, "起動押釦");
        engine.undo().unwrap().unwrap();
        assert!(engine.project().plc_assignments.is_empty());
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().plc_assignments.len(), 1);
    }

    /// SetFrameTemplate switches the frame template of the whole project in one edit, and undo puts the previous one back (undoing the very first switch returns to the default frame).
    /// SetFrameTemplateはプロジェクト全体の図枠テンプレートを1回の編集で差し替え、undoで元の図枠へ戻る(最初の差し替えをundoすると未指定=既定の図枠へ戻る)。
    #[test]
    fn set_frame_template_is_undoable() {
        let (mut engine, _) = test_engine();
        assert_eq!(engine.project().frame_template, None);
        let patch = engine
            .execute(Command::SetFrameTemplate {
                frame_template: Some("jis-a4-portrait".into()),
            })
            .unwrap();
        assert!(matches!(patch.ops[0], PatchOp::FrameTemplateChanged { .. }));
        assert_eq!(
            engine.project().frame_template.as_deref(),
            Some("jis-a4-portrait")
        );
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().frame_template, None, "未指定 (既定の図枠) へ戻る");
        engine.redo().unwrap().unwrap();
        assert_eq!(
            engine.project().frame_template.as_deref(),
            Some("jis-a4-portrait")
        );
    }

    /// Selecting the bundled stroke font sets it on the project and reports it in the patch; undo restores the system font.
    /// 同梱のストロークフォントを選ぶとプロジェクトに設定され、パッチで知らされる。undoでシステムの書体へ戻る。
    #[test]
    fn set_text_font_and_undo() {
        let (mut engine, _) = test_engine();
        let tf = crate::model::TextFont { id: "kst32b".into(), latin: crate::model::Latin::Full, pen_mm: None, spacing: None, stretch: None, };
        let patch = engine.execute(Command::SetTextFont { text_font: Some(tf.clone()) }).unwrap();
        assert!(matches!(&patch.ops[0], PatchOp::TextFontChanged { text_font: Some(t) } if *t == tf));
        assert_eq!(engine.project().text_font.as_ref(), Some(&tf));
        engine.undo().unwrap().unwrap();
        assert!(engine.project().text_font.is_none());
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().text_font.as_ref(), Some(&tf));
    }

    /// A font id that is not bundled is refused and nothing changes.
    /// 同梱していないフォントのidは拒否され、何も変わらない。
    #[test]
    fn set_text_font_refuses_an_unknown_id() {
        let (mut engine, _) = test_engine();
        let bad = crate::model::TextFont { id: "nope".into(), latin: crate::model::Latin::Half, pen_mm: None, spacing: None, stretch: None, };
        assert!(engine.execute(Command::SetTextFont { text_font: Some(bad) }).is_err());
        assert!(engine.project().text_font.is_none());
    }

    /// SetFrameTemplate accepts an id nobody knows: the drawing keeps printing with the default frame, so a project made elsewhere still opens.
    /// SetFrameTemplateは知らないidも受け付ける(図面は既定の図枠で描かれ続けるので、他所で作ったプロジェクトも開ける)。
    #[test]
    fn set_frame_template_accepts_an_unknown_id() {
        let (mut engine, _) = test_engine();
        engine
            .execute(Command::SetFrameTemplate {
                frame_template: Some("our-own-frame".into()),
            })
            .expect("未知のidでも失敗しない");
        assert_eq!(
            crate::frame_template::for_project(engine.project()).id,
            crate::frame_template::DEFAULT_FRAME_TEMPLATE_ID
        );
    }

    fn sample_harness(name: &str) -> Entity {
        Entity::Harness(Harness {
            id: Uuid::new_v4(),
            points: crate::harness::rect_points(Point::new(50.0, 50.0), Point::new(150.0, 100.0)),
            name: name.into(),
            note: String::new(),
        })
    }

    /// A harness boundary is added, renamed and deleted with the ordinary entity commands, and every step can be undone.
    /// ハーネス境界は通常のエンティティ用コマンドで追加・改名・削除でき、どの操作もundoで戻せる。
    #[test]
    fn harness_add_rename_delete_are_undoable() {
        let (mut engine, sheet_id) = test_engine();
        let harness = sample_harness("W1");
        let id = harness.id();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: harness.clone(),
            })
            .unwrap();
        assert!(engine.project().sheets[0].entities.contains_key(&id));

        let mut renamed = harness.clone();
        if let Entity::Harness(h) = &mut renamed {
            h.name = "W2".into();
        }
        engine
            .execute(Command::UpdateEntity {
                sheet_id,
                entity: renamed,
            })
            .unwrap();
        let Entity::Harness(h) = &engine.project().sheets[0].entities[&id] else {
            panic!("ハーネスであること")
        };
        assert_eq!(h.name, "W2");

        engine
            .execute(Command::DeleteEntities {
                sheet_id,
                ids: vec![id],
            })
            .unwrap();
        assert!(!engine.project().sheets[0].entities.contains_key(&id));

        engine.undo().unwrap().unwrap(); // 削除を戻す
        engine.undo().unwrap().unwrap(); // 改名を戻す
        let Entity::Harness(h) = &engine.project().sheets[0].entities[&id] else {
            panic!("ハーネスであること")
        };
        assert_eq!(h.name, "W1");
        engine.undo().unwrap().unwrap(); // 追加を戻す
        assert!(engine.project().sheets[0].entities.is_empty());
    }

    /// Moving a harness boundary shifts all of its corners, and undo puts them back exactly.
    /// ハーネス境界を移動すると4隅すべてが動き、undoで元の位置に正確に戻る。
    #[test]
    fn harness_move_and_undo_restores_every_corner() {
        let (mut engine, sheet_id) = test_engine();
        let harness = sample_harness("W1");
        let id = harness.id();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: harness,
            })
            .unwrap();
        engine
            .execute(Command::MoveEntities {
                sheet_id,
                ids: vec![id],
                dx: 10.0,
                dy: -5.0,
            })
            .unwrap();
        let Entity::Harness(h) = &engine.project().sheets[0].entities[&id] else {
            panic!()
        };
        assert_eq!(h.points[0], Point::new(60.0, 45.0));
        assert_eq!(h.points[2], Point::new(160.0, 95.0));
        engine.undo().unwrap().unwrap();
        let Entity::Harness(h) = &engine.project().sheets[0].entities[&id] else {
            panic!()
        };
        assert_eq!(h.points[0], Point::new(50.0, 50.0));
    }

    /// A harness boundary survives a JSON round trip with the kind tag "harness", so any client can send it.
    /// ハーネス境界は kind="harness" としてJSONに往復変換でき、どのクライアントからも送れる。
    #[test]
    fn harness_command_json_roundtrip_uses_the_harness_kind() {
        let (_, sheet_id) = test_engine();
        let cmd = Command::AddEntity {
            sheet_id,
            entity: sample_harness("W1"),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"kind\":\"harness\""), "{json}");
        let back: Command = serde_json::from_str(&json).unwrap();
        let Command::AddEntity {
            entity: Entity::Harness(h),
            ..
        } = back
        else {
            panic!("ハーネスの追加コマンドに戻ること")
        };
        assert_eq!(h.name, "W1");
        assert_eq!(h.points.len(), 4);
    }

    /// 図形1つ (G10)。既定の見た目 (既定色・細線・塗りなし・実線) で作る。
    fn sample_shape(kind: ShapeKind, points: &[(f64, f64)]) -> Entity {
        Entity::Shape(crate::shape::new_shape(
            kind,
            points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        ))
    }

    /// All four kinds of shape are added, edited and deleted with the ordinary entity commands, and every step can be undone.
    /// 4種類すべての図形が通常のエンティティ用コマンドで追加・編集・削除でき、どの操作もundoで戻せる。
    #[test]
    fn shape_add_edit_delete_are_undoable_for_every_kind() {
        for (kind, points) in [
            (ShapeKind::Rect, &[(50.0, 50.0), (150.0, 100.0)][..]),
            (ShapeKind::Line, &[(50.0, 50.0), (150.0, 50.0)][..]),
            (ShapeKind::Circle, &[(100.0, 50.0), (110.0, 50.0)][..]),
            (
                ShapeKind::Polyline,
                &[(50.0, 50.0), (100.0, 50.0), (100.0, 90.0)][..],
            ),
        ] {
            let (mut engine, sheet_id) = test_engine();
            let entity = sample_shape(kind, points);
            let id = entity.id();
            engine
                .execute(Command::AddEntity {
                    sheet_id,
                    entity: entity.clone(),
                })
                .unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert!(engine.project().sheets[0].entities.contains_key(&id), "{kind:?}");

            let mut styled = entity.clone();
            if let Entity::Shape(s) = &mut styled {
                s.stroke = "accent".into();
                s.stroke_width_mm = 0.5;
                s.dashed = true;
                s.fill = Some("muted".into());
            }
            engine
                .execute(Command::UpdateEntity {
                    sheet_id,
                    entity: styled,
                })
                .unwrap();
            let Entity::Shape(s) = &engine.project().sheets[0].entities[&id] else {
                panic!("図形であること")
            };
            assert_eq!(s.stroke, "accent");
            assert!(s.dashed);

            engine
                .execute(Command::DeleteEntities {
                    sheet_id,
                    ids: vec![id],
                })
                .unwrap();
            assert!(!engine.project().sheets[0].entities.contains_key(&id));

            engine.undo().unwrap().unwrap(); // 削除を戻す
            engine.undo().unwrap().unwrap(); // 見た目の変更を戻す
            let Entity::Shape(s) = &engine.project().sheets[0].entities[&id] else {
                panic!("図形であること")
            };
            assert_eq!(s.stroke, crate::shape::DEFAULT_SHAPE_COLOR, "{kind:?}");
            assert!(!s.dashed);
            engine.undo().unwrap().unwrap(); // 追加を戻す
            assert!(engine.project().sheets[0].entities.is_empty(), "{kind:?}");
        }
    }

    /// Moving a shape shifts every one of its points, and undo puts them back exactly.
    /// 図形を移動すると全ての頂点が動き、undoで元の位置に正確に戻る。
    #[test]
    fn shape_move_and_undo_restores_every_point() {
        let (mut engine, sheet_id) = test_engine();
        let entity = sample_shape(ShapeKind::Polyline, &[(50.0, 50.0), (100.0, 50.0), (100.0, 90.0)]);
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        engine
            .execute(Command::MoveEntities {
                sheet_id,
                ids: vec![id],
                dx: 10.0,
                dy: -5.0,
            })
            .unwrap();
        let Entity::Shape(s) = &engine.project().sheets[0].entities[&id] else { panic!() };
        assert_eq!(s.points[0], Point::new(60.0, 45.0));
        assert_eq!(s.points[2], Point::new(110.0, 85.0));
        engine.undo().unwrap().unwrap();
        let Entity::Shape(s) = &engine.project().sheets[0].entities[&id] else { panic!() };
        assert_eq!(s.points[0], Point::new(50.0, 50.0));
        assert_eq!(s.points[2], Point::new(100.0, 90.0));
    }

    /// A shape with a raw colour code instead of a colour token is refused, and the drawing is left untouched.
    /// 色トークンではなく生の色コードを入れた図形は拒否され、図面は何も変わらない。
    #[test]
    fn a_shape_with_a_raw_colour_code_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let mut entity = sample_shape(ShapeKind::Rect, &[(0.0, 0.0), (10.0, 10.0)]);
        if let Entity::Shape(s) = &mut entity {
            s.stroke = "#ff0000".into();
        }
        let err = engine
            .execute(Command::AddEntity { sheet_id, entity })
            .expect_err("生の色コードは拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err}");
        assert!(engine.project().sheets[0].entities.is_empty(), "図面は変わらない");
    }

    /// A shape whose stroke is too thin to print or thick enough to swamp the grid is refused.
    /// 印刷できないほど細い線幅・グリッドを潰すほど太い線幅の図形は拒否される。
    #[test]
    fn a_shape_with_an_unprintable_stroke_width_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        for width in [0.0, 0.05, 2.5] {
            let mut entity = sample_shape(ShapeKind::Line, &[(0.0, 0.0), (10.0, 0.0)]);
            if let Entity::Shape(s) = &mut entity {
                s.stroke_width_mm = width;
            }
            let err = engine
                .execute(Command::AddEntity { sheet_id, entity })
                .expect_err("範囲外の線幅は拒否される");
            assert!(matches!(err, CoreError::InvalidCommand(_)), "{width}: {err}");
        }
        assert!(engine.project().sheets[0].entities.is_empty());
    }

    /// A rectangle sent with the wrong number of points is refused, so a half-drawn shape never reaches the drawing.
    /// 頂点の数が合っていない矩形は拒否されるので、描きかけの図形が図面へ入ることはない。
    #[test]
    fn a_shape_with_the_wrong_number_of_points_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let entity = sample_shape(ShapeKind::Rect, &[(0.0, 0.0)]);
        assert!(engine.execute(Command::AddEntity { sheet_id, entity }).is_err());
        assert!(engine.project().sheets[0].entities.is_empty());
    }

    /// A shape survives a JSON round trip with the kind tag "shape", so any client can send it.
    /// 図形は kind="shape" としてJSONに往復変換でき、どのクライアントからも送れる。
    #[test]
    fn shape_command_json_roundtrip_uses_the_shape_kind() {
        let (_, sheet_id) = test_engine();
        let cmd = Command::AddEntity {
            sheet_id,
            entity: sample_shape(ShapeKind::Rect, &[(0.0, 0.0), (10.0, 10.0)]),
        };
        let json = serde_json::to_string(&cmd).unwrap();
        assert!(json.contains("\"kind\":\"shape\""), "{json}");
        let back: Command = serde_json::from_str(&json).unwrap();
        let Command::AddEntity {
            entity: Entity::Shape(s),
            ..
        } = back
        else {
            panic!("図形の追加コマンドに戻ること")
        };
        assert_eq!(s.shape, ShapeKind::Rect);
        assert_eq!(s.points.len(), 2);
    }

    /// Every execute/undo/redo increases the document revision, so clients can discard stale patches.
    /// execute/undo/redoのたびにドキュメントrevisionが増加し、クライアントは古いpatchを破棄できる。
    #[test]
    fn revision_increases_monotonically() {
        let (mut engine, sheet_id) = test_engine();
        let r0 = engine.revision();
        let p1 = engine.execute(Command::AddEntity { sheet_id, entity: sample_wire() }).unwrap();
        let p2 = engine.undo().unwrap().unwrap();
        let p3 = engine.redo().unwrap().unwrap();
        assert!(r0 < p1.revision && p1.revision < p2.revision && p2.revision < p3.revision);
    }

    /// Commands targeting a non-existent sheet fail with an error and change nothing.
    /// 存在しないシートへのCommandはエラーになり、何も変更されない。
    #[test]
    fn unknown_sheet_is_rejected() {
        let (mut engine, _) = test_engine();
        let missing = Uuid::new_v4();
        let err = engine.execute(Command::AddEntity { sheet_id: missing, entity: sample_wire() });
        assert!(err.is_err());
        assert_eq!(engine.project().sheets[0].entities.len(), 0);
    }

    /// Undo with an empty history returns None instead of an error.
    /// 履歴が空のときのundoはエラーではなくNoneを返す。
    #[test]
    fn undo_on_empty_history_returns_none() {
        let (mut engine, _) = test_engine();
        assert!(engine.undo().unwrap().is_none());
        assert!(engine.redo().unwrap().is_none());
    }

    /// 別の要素 (`target_id`) へ引き出し線を引いた注記。
    fn leader_note(target_id: EntityId) -> Entity {
        let mut note = styled_note(None);
        if let Entity::Text(t) = &mut note {
            t.leader_to = Some(target_id);
        }
        note
    }

    /// 引き出し先の配線を先に消し、あとから注記を消した状態を作る (戻り値は engine と注記のid、配線のid)。
    fn engine_with_dangling_leader() -> (Engine, SheetId, EntityId, EntityId) {
        let (mut engine, sheet_id) = test_engine();
        let target = sample_wire();
        let target_id = target.id();
        engine.execute(Command::AddEntity { sheet_id, entity: target }).unwrap();
        let note = leader_note(target_id);
        let note_id = note.id();
        engine.execute(Command::AddEntity { sheet_id, entity: note }).unwrap();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![target_id] }).unwrap();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![note_id] }).unwrap();
        (engine, sheet_id, note_id, target_id)
    }

    /// Undo brings back a deleted note exactly as it was, even when the object its leader line pointed at is no longer on the drawing.
    /// 引き出し先がもう図面に無くても、消した注記はundoで元の内容のまま戻る。
    #[test]
    fn undo_restores_a_note_whose_leader_target_is_gone() {
        let (mut engine, sheet_id, note_id, target_id) = engine_with_dangling_leader();
        engine.undo().unwrap().unwrap();
        let entities = &engine.project().sheet(sheet_id).unwrap().entities;
        let Some(Entity::Text(t)) = entities.get(&note_id) else { panic!("注記が戻っていない") };
        assert_eq!(t.leader_to, Some(target_id), "引き出し先の指定も元のまま");
        assert!(!entities.contains_key(&target_id));
    }

    /// Every earlier edit can still be undone down to an empty history, and redoing them all gives back the same drawing.
    /// どの編集も履歴が空になるまで元に戻せて、すべてやり直すと同じ図面になる。
    #[test]
    fn the_whole_history_can_be_undone_and_redone() {
        let (mut engine, _, _, _) = engine_with_dangling_leader();
        let before = serde_json::to_value(engine.project()).unwrap();
        while engine.undo().unwrap().is_some() {}
        assert_eq!(engine.undo_depth(), 0);
        assert!(engine.project().sheets[0].entities.is_empty());
        while engine.redo().unwrap().is_some() {}
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    }

    /// Redo brings back the very same sheet that was undone, so later redo steps that draw on it still work.
    /// 取り消したシートの追加をやり直すと同じシートが戻り、そのシートに描いた内容も続けてやり直せる。
    #[test]
    fn redoing_an_added_sheet_brings_back_the_same_sheet() {
        let (mut engine, _) = test_engine();
        engine
            .execute(Command::AddSheet {
                id: None,
                name: "S2".into(),
                size: PaperSize::A3,
                orientation: Orientation::Landscape,
                kind: SheetKind::Schematic,
            })
            .unwrap();
        let sheet_id = engine.project().sheets[1].id;
        engine.execute(Command::AddEntity { sheet_id, entity: sample_wire() }).unwrap();
        engine.undo().unwrap().unwrap();
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[1].id, sheet_id);
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[1].entities.len(), 1);
    }

    /// Redo after undoing a delete removes the same objects again.
    /// 削除を元に戻してからやり直すと、同じ要素がもう一度削除される。
    #[test]
    fn redo_removes_the_same_entities_again() {
        let (mut engine, sheet_id) = test_engine();
        let (a, b, keep) = (sample_wire(), sample_wire(), sample_wire());
        let ids = vec![a.id(), b.id()];
        let keep_id = keep.id();
        for entity in [a, b, keep] {
            engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        }
        engine.execute(Command::DeleteEntities { sheet_id, ids }).unwrap();
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();
        let entities = &engine.project().sheets[0].entities;
        assert_eq!(entities.len(), 1);
        assert!(entities.contains_key(&keep_id));
    }

    /// A new edit made after undo and redo is still checked, so a note pointing at a missing object is refused.
    /// undoやredoをしたあとの新しい編集も検査され、存在しない要素を指す注記は拒否される。
    #[test]
    fn edits_after_undo_and_redo_are_still_checked() {
        let (mut engine, sheet_id, _, _) = engine_with_dangling_leader();
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();
        let note = leader_note(Uuid::new_v4());
        assert!(engine.execute(Command::AddEntity { sheet_id, entity: note }).is_err());
    }

    /// An undo that cannot be applied changes nothing, says so, and drops that edit and every older one, while what was undone before can still be redone.
    /// 適用できないundoは図面を何も変えずに専用のエラーを返し、その編集とそれより古い編集を履歴から外す。先に元に戻した内容はやり直せる。
    #[test]
    fn a_failed_undo_drops_the_history_and_keeps_the_redo_history() {
        let (mut engine, sheet_id) = test_engine();
        let (a, b) = (sample_wire(), sample_wire());
        let a_id = a.id();
        let mut recolored = [a.clone(), b.clone()];
        for e in &mut recolored {
            if let Entity::Wire(w) = e {
                w.color = "blue".into();
            }
        }
        put(&mut engine, sheet_id, a);
        put(&mut engine, sheet_id, b);
        let updates = recolored.map(|entity| Command::UpdateEntity { sheet_id, entity }).to_vec();
        engine.execute_batch(updates, EditOrigin::User).unwrap();
        engine.execute(Command::RenameSheet { sheet_id, name: "renamed".into() }).unwrap();
        engine.undo().unwrap().unwrap();
        // 通常の操作では起きない壊れ方を直接作る (戻す相手の1本が消えている)
        engine.project.sheets[0].entities.remove(&a_id);
        let before = serde_json::to_value(engine.project()).unwrap();
        let revision = engine.revision();

        let err = engine.undo().unwrap_err();

        assert!(matches!(err, CoreError::HistoryCorrupt(_)), "{err}");
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before, "半分だけ戻さない");
        assert_eq!(engine.revision(), revision);
        assert_eq!(engine.undo_depth(), 3, "図面に残っている編集なので、深さは減らない");
        assert!(!engine.can_undo());
        assert!(engine.undo().unwrap().is_none(), "同じ失敗を繰り返さない");
        let note = leader_note(Uuid::new_v4());
        assert!(
            engine.execute(Command::AddEntity { sheet_id, entity: note }).is_err(),
            "失敗したundoのあとも新しい編集は検査される"
        );
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].name, "renamed");
    }

    /// After an undo failed and the history was dropped, reverting an older agent turn is refused instead of touching newer agent edits.
    /// 元に戻す操作が失敗して履歴が外れたあと、それより前のAIのターンを戻そうとすると断られ、後のAIの編集には触れない。
    #[test]
    fn a_failed_undo_does_not_let_an_older_turn_reach_newer_edits() {
        let (mut engine, sheet_id) = test_engine();
        let rename = |engine: &mut Engine, name: &str| {
            engine.execute_as(Command::RenameSheet { sheet_id, name: name.into() }, EditOrigin::Agent).unwrap();
        };
        rename(&mut engine, "old turn");
        let turn = (0, engine.undo_depth());
        // 通常の操作では起きない、戻せない編集を直接作る
        engine.undo_stack.push(HistoryEntry {
            revision: 2,
            forward: Vec::new(),
            inverse: vec![Command::UpdateEntity { sheet_id, entity: sample_wire() }],
            origin: EditOrigin::User,
            shared: Default::default(),
            reverts: Vec::new(),
        });
        assert!(matches!(engine.undo(), Err(CoreError::HistoryCorrupt(_))));
        assert_eq!(engine.undo_depth(), 2, "戻せなかった編集も図面に残っているので数える");
        assert!(!engine.can_undo());

        rename(&mut engine, "new turn");
        let err = engine.revert_range(turn.0, turn.1, EditOrigin::Agent).unwrap_err();

        assert!(matches!(err, CoreError::RevertConflict(_)), "{err}");
        assert_eq!(engine.project().sheets[0].name, "new turn");
    }

    /// After an undo failed and the history was dropped, the older agent turn still counts its edits but its revert is refused, a turn reverted before stays reverted, and a newer turn can be reverted.
    /// 元に戻す操作が失敗して履歴が外れたあと、前のAIのターンの編集は残っていると数えるが、取り消しは断られる。先に取り消したターンは取り消し済みのまま、後のターンは取り消せる。
    #[test]
    fn a_failed_undo_keeps_track_of_which_turns_are_left() {
        let (mut engine, sheet_id) = test_engine();
        let rename = |engine: &mut Engine, name: &str| {
            engine.execute_as(Command::RenameSheet { sheet_id, name: name.into() }, EditOrigin::Agent).unwrap();
            (engine.revision() - 1, engine.revision())
        };
        let left = rename(&mut engine, "left");
        let reverted = rename(&mut engine, "reverted");
        engine.revert_turn(reverted, EditOrigin::Agent).unwrap().unwrap();
        engine.execute(Command::RenameSheet { sheet_id, name: "by hand".into() }).unwrap();
        // 通常の操作では起きない、戻せない編集にする
        engine.undo_stack.last_mut().unwrap().inverse =
            vec![Command::UpdateEntity { sheet_id, entity: sample_wire() }];
        assert!(matches!(engine.undo(), Err(CoreError::HistoryCorrupt(_))));

        assert_eq!(engine.live_edits(&[left, reverted], EditOrigin::Agent), [1, 0]);
        let err = engine.revert_turn(left, EditOrigin::Agent).unwrap_err();
        assert!(matches!(err, CoreError::RevertConflict(_)), "{err}");
        assert!(engine.revert_turn(reverted, EditOrigin::Agent).unwrap().is_none());

        let newer = rename(&mut engine, "newer");
        engine.revert_turn(newer, EditOrigin::Agent).unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].name, "by hand");
    }

    /// When commands of a failed batch cannot be taken back, the program keeps running, takes back the rest, drops the history and advances the revision so that the screen reads the drawing again.
    /// 失敗した編集の一部を取り消せない場合も、プログラムは止まらない。残りを取り消し、履歴を外し、画面が図面を読み直せるように版の番号を進める。
    #[test]
    fn a_rollback_that_fails_does_not_stop_the_program() {
        let (mut engine, sheet_id) = test_engine();
        engine.execute(Command::RenameSheet { sheet_id, name: "before".into() }).unwrap();
        engine.execute(Command::RenameSheet { sheet_id, name: "half".into() }).unwrap();
        let (depth, revision) = (engine.undo_depth(), engine.revision());
        // 通常の操作では起きない、戻せない逆コマンドを直接渡す
        let groups = [
            vec![Command::RenameSheet { sheet_id, name: "before".into() }],
            vec![Command::UpdateEntity { sheet_id, entity: sample_wire() }],
        ];

        let err = engine.roll_back(&groups).unwrap_err();

        assert!(matches!(err, CoreError::HistoryCorrupt(_)), "{err}");
        assert_eq!(engine.project().sheets[0].name, "before");
        assert_eq!((engine.undo_depth(), engine.revision()), (depth, revision + 1));
        assert!(!engine.can_undo() && !engine.can_redo());
        engine.execute(Command::RenameSheet { sheet_id, name: "next".into() }).unwrap();
        assert!(engine.execute(Command::AddEntity { sheet_id, entity: leader_note(Uuid::new_v4()) }).is_err(), "検査は続く");
    }

    /// When a refused edit cannot be taken back, the edit is kept and recorded instead of stopping the program.
    /// 断る編集を取り消せない場合は、プログラムを止めずに、その編集を認めて履歴に残す。
    #[test]
    fn a_refused_edit_that_cannot_be_taken_back_is_kept() {
        let (mut engine, sheet_id) = test_engine();
        let before = serde_json::to_value(engine.project()).unwrap();
        let lost = [Command::UpdateEntity { sheet_id, entity: sample_wire() }];

        assert!(engine.refuse_conflicts(&Default::default(), Some("1".into()), &lost).is_ok());

        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        assert!(engine.refuse_conflicts(&Default::default(), Some("1".into()), &[]).is_err(), "取り消せる編集は断る");
    }

    /// 読み込んだプロジェクトに`change`を1回実行し、元に戻すと読み込んだときの内容に戻ることを確かめる。
    /// やり直しと、もう一度の取り消しもできること。
    fn assert_undo_restores_the_loaded_project(project: Project, change: Command) {
        let loaded = serde_json::to_value(&project).unwrap();
        let mut engine = Engine::new(project);
        engine.execute(change).unwrap();
        let changed = serde_json::to_value(engine.project()).unwrap();
        assert_ne!(changed, loaded);
        engine.undo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), loaded);
        engine.redo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), changed);
        engine.undo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), loaded);
    }

    /// A title block edit can be undone even when the opened file held a field name that is not allowed for new edits, and that field comes back.
    /// 開いたファイルの表題欄に、新しい編集では使えない名前の欄があっても、表題欄の変更は元に戻せて、その欄も戻る。
    #[test]
    fn undo_restores_a_title_block_field_with_a_name_that_is_not_allowed() {
        let mut project = Project::new("t");
        project.sheets[0].title_block.fields.insert("Bad Name".into(), "x".into());
        let sheet_id = project.sheets[0].id;
        assert_undo_restores_the_loaded_project(
            project,
            Command::SetTitleBlock { sheet_id, title_block: TitleBlock::default() },
        );
    }

    /// Changes to the annotation text height and the line weights of a sheet can be undone even when the opened file held values outside the allowed range.
    /// 開いたファイルの注記の文字高や線の太さが範囲の外でも、それらの変更は元に戻せて、元の値に戻る。
    #[test]
    fn undo_restores_out_of_range_sheet_sizes() {
        let mut project = Project::new("t");
        let sheet = &mut project.sheets[0];
        sheet.annotation_text_mm = Some(99.0);
        sheet.wire_weight_mm = Some(99.0);
        sheet.symbol_weight_mm = Some(0.0);
        let sheet_id = sheet.id;
        assert_undo_restores_the_loaded_project(
            project.clone(),
            Command::SetSheetAnnotationText { sheet_id, height_mm: None },
        );
        assert_undo_restores_the_loaded_project(
            project,
            Command::SetSheetWireStyle {
                sheet_id,
                weight_mm: None,
                hide_notes: false,
                symbol_weight_mm: None,
                vivid_colors: false,
                hide_numbers: false,
            },
        );
    }

    /// A change of the text font can be undone even when the opened file named a font that is not included in the app.
    /// 開いたファイルの書体がアプリに入っていないものでも、書体の変更は元に戻せて、元の指定に戻る。
    #[test]
    fn undo_restores_a_text_font_that_is_not_included() {
        let mut project = Project::new("t");
        project.text_font =
            Some(serde_json::from_value(serde_json::json!({"id": "no_such_font", "stretch": 99.0, "pen_mm": 99.0})).unwrap());
        assert_undo_restores_the_loaded_project(project, Command::SetTextFont { text_font: None });
    }

    /// Changing or removing a simulation case can be undone even when the opened file held blank or repeated case names, and the names come back exactly as they were.
    /// 開いたファイルの計算ケースの名前が空だったり重なっていたりしても、ケースの変更と削除は元に戻せて、名前は元のとおりに戻る。
    #[test]
    fn undo_restores_simulation_cases_with_blank_or_repeated_names() {
        let case = |name: &str| SimCase {
            id: Uuid::new_v4(),
            name: name.into(),
            open_switches: Vec::new(),
            overrides: Default::default(),
            faults: Vec::new(),
            operated: Vec::new(),
        };
        let mut project = Project::new("t");
        project.sim_cases = vec![case(" "), case("A"), case(" A ")];
        for i in 0..3 {
            let mut renamed = project.sim_cases[i].clone();
            renamed.name = "B".into();
            assert_undo_restores_the_loaded_project(project.clone(), Command::SetSimCase { case: renamed, at: None });
            let id = project.sim_cases[i].id;
            assert_undo_restores_the_loaded_project(project.clone(), Command::RemoveSimCase { id });
        }
    }

    /// A sheet that is already in the project cannot be inserted a second time.
    /// すでにプロジェクトにあるシートは、もう一度差し込むことはできない。
    #[test]
    fn restoring_a_sheet_that_already_exists_is_refused() {
        let (mut engine, _) = test_engine();
        let sheet = Box::new(engine.project().sheets[0].clone());
        let err = engine.execute(Command::RestoreSheet { index: 1, sheet }).unwrap_err();
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err}");
        assert_eq!(engine.project().sheets.len(), 1);
        assert_eq!(engine.undo_depth(), 0);
    }

    /// Moving only objects that are not on the sheet is not counted as an edit, and what was undone can still be redone.
    /// シートに無い要素だけを移動する操作は編集に数えず、元に戻した内容はそのままやり直せる。
    #[test]
    fn moving_nothing_adds_no_history() {
        let (mut engine, sheet_id) = test_engine();
        engine.execute(Command::AddEntity { sheet_id, entity: sample_wire() }).unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity: sample_wire() }).unwrap();
        engine.undo().unwrap().unwrap();
        let (depth, revision) = (engine.undo_depth(), engine.revision());
        let patch = engine
            .execute(Command::MoveEntities { sheet_id, ids: vec![Uuid::new_v4()], dx: 5.0, dy: 0.0 })
            .unwrap();
        assert!(patch.ops.is_empty());
        assert_eq!((engine.undo_depth(), engine.revision()), (depth, revision));
        assert!(engine.can_redo());
    }

    /// 1枚目に線番1・2の配線、2枚目に線番が`second`の独立した配線2本を持つプロジェクト。
    fn two_sheet_wires(second: [Option<&str>; 2]) -> (Engine, SheetId, SheetId) {
        let mut project = Project::new("t");
        let mut sheet2 = Sheet::new("S2", PaperSize::A3, Orientation::Landscape);
        let numbered = |y: f64, net: Option<&str>| {
            let mut wire = sample_wire();
            if let Entity::Wire(w) = &mut wire {
                w.points = vec![Point::new(10.0, y), Point::new(50.0, y)];
                w.net = net.map(str::to_string);
            }
            wire
        };
        for (y, net) in [(10.0, "1"), (20.0, "2")] {
            let wire = numbered(y, Some(net));
            project.sheets[0].entities.insert(wire.id(), wire);
        }
        for (y, net) in [10.0, 20.0].into_iter().zip(second) {
            let wire = numbered(y, net);
            sheet2.entities.insert(wire.id(), wire);
        }
        let (s1, s2) = (project.sheets[0].id, sheet2.id);
        project.sheets.push(sheet2);
        (Engine::new(project), s1, s2)
    }

    /// シートの線番を上の配線から順に並べる。
    fn wire_numbers(engine: &Engine, sheet_id: SheetId) -> Vec<String> {
        let mut wires: Vec<(f64, String)> = engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Wire(w) => Some((w.points[0].y, w.net.clone().unwrap_or_default())),
                _ => None,
            })
            .collect();
        wires.sort_by(|a, b| a.0.total_cmp(&b.0));
        wires.into_iter().map(|(_, n)| n).collect()
    }

    /// Numbering one sheet does not reuse wire numbers that are already on another sheet.
    /// 1枚のシートだけに線番を振るときも、ほかのシートで使っている番号は使わない。
    #[test]
    fn numbering_one_sheet_skips_numbers_used_on_other_sheets() {
        let (mut engine, s1, s2) = two_sheet_wires([None, None]);
        engine
            .execute(Command::RenumberWires { sheet_id: Some(s2), mode: RenumberMode::Append, start: 1, fixed: Vec::new(), wires: Vec::new() })
            .unwrap();
        assert_eq!(wire_numbers(&engine, s2), ["3", "4"]);
        assert_eq!(wire_numbers(&engine, s1), ["1", "2"]);
    }

    /// Redoing the numbers of one sheet from scratch still skips the numbers on other sheets.
    /// 1枚のシートの番号を振り直すときも、ほかのシートの番号は飛ばす。
    #[test]
    fn renumbering_one_sheet_from_scratch_skips_numbers_on_other_sheets() {
        let (mut engine, s1, s2) = two_sheet_wires([Some("8"), Some("9")]);
        engine
            .execute(Command::RenumberWires { sheet_id: Some(s2), mode: RenumberMode::Renumber, start: 1, fixed: Vec::new(), wires: Vec::new() })
            .unwrap();
        assert_eq!(wire_numbers(&engine, s2), ["3", "4"]);
        assert_eq!(wire_numbers(&engine, s1), ["1", "2"]);
    }

    /// Copies made for comparing tidy layouts hold the same circuit as their original, so renumbering the original or one copy does not skip the numbers of the others, while numbers on unrelated sheets are still skipped.
    /// 整えバリアントの複製は元のシートと同じ回路なので、元のシートや複製の1枚の番号を振り直すとき、互いの番号は飛ばさない。関係の無いシートの番号は飛ばす。
    #[test]
    fn renumbering_one_sheet_ignores_its_tidy_variant_copies() {
        let (engine, s1, _) = two_sheet_wires([Some("4"), None]);
        let mut project = engine.project().clone();
        let copies: Vec<Sheet> = (0..2)
            .map(|_| crate::variants::duplicate_sheet(project.sheet(s1).unwrap(), "整え").0)
            .collect();
        let copy = copies[0].id;
        project.sheets.extend(copies);
        for target in [s1, copy] {
            let mut engine = Engine::new(project.clone());
            for (start, expected) in [(1, ["1", "2"]), (3, ["3", "5"])] {
                engine
                    .execute(Command::RenumberWires { sheet_id: Some(target), mode: RenumberMode::Renumber, start, fixed: Vec::new(), wires: Vec::new() })
                    .unwrap();
                assert_eq!(wire_numbers(&engine, target), expected);
            }
        }
    }

    /// Redoing the numbers of the whole project starts again from the first number.
    /// プロジェクト全体の番号を振り直すと、最初の番号から振り直す。
    #[test]
    fn renumbering_the_whole_project_starts_from_the_first_number() {
        let (mut engine, s1, s2) = two_sheet_wires([Some("8"), Some("9")]);
        engine
            .execute(Command::RenumberWires { sheet_id: None, mode: RenumberMode::Renumber, start: 1, fixed: Vec::new(), wires: Vec::new() })
            .unwrap();
        assert_eq!(wire_numbers(&engine, s1), ["1", "2"]);
        assert_eq!(wire_numbers(&engine, s2), ["3", "4"]);
    }

    /// Measures how long one edit, undo, redo and batch take on a large drawing (run by hand, it only prints times).
    /// 大きな図面で編集・undo・redo・バッチ1回にかかる時間を測る (手動で実行し、時間を表示する)。
    #[test]
    #[ignore]
    fn timing_of_history_operations_on_a_large_drawing() {
        let mut project = Project::new("t");
        let sheet_id = project.sheets[0].id;
        let entities = &mut project.sheets[0].entities;
        let mut first = None;
        for i in 0..1000 {
            let mut symbol = place("resistor");
            if let Entity::Symbol(s) = &mut symbol {
                s.at = Point::new(f64::from(i % 40) * 10.0, f64::from(i / 40) * 10.0);
                s.reference = format!("R{}", i + 1);
            }
            first.get_or_insert(symbol.id());
            entities.insert(symbol.id(), symbol);
        }
        for i in 0..3000 {
            let mut wire = sample_wire();
            if let Entity::Wire(w) = &mut wire {
                let (x, y) = (f64::from(i % 60) * 7.5, f64::from(i / 60) * 5.0);
                w.points = vec![Point::new(x, y), Point::new(x + 5.0, y)];
            }
            entities.insert(wire.id(), wire);
        }
        let mut engine = Engine::new(project);
        let id = first.unwrap();
        let step = || Command::MoveEntities { sheet_id, ids: vec![id], dx: 2.5, dy: 0.0 };
        const RUNS: usize = 20;
        let mut samples: [Vec<std::time::Duration>; 5] = Default::default();
        for _ in 0..RUNS {
            let t = std::time::Instant::now();
            engine.execute(step()).unwrap();
            samples[0].push(t.elapsed());
            let t = std::time::Instant::now();
            engine.undo().unwrap().unwrap();
            samples[1].push(t.elapsed());
            let t = std::time::Instant::now();
            engine.redo().unwrap().unwrap();
            samples[2].push(t.elapsed());
            let t = std::time::Instant::now();
            engine.execute_batch(vec![step()], EditOrigin::User).unwrap();
            samples[3].push(t.elapsed());
            let t = std::time::Instant::now();
            let copy = std::hint::black_box(engine.project().clone());
            samples[4].push(t.elapsed());
            drop(copy);
        }
        for (name, mut s) in ["execute", "undo", "redo", "batch", "clone"].into_iter().zip(samples) {
            s.sort();
            println!("{name}: median {:?} (min {:?})", s[RUNS / 2], s[0]);
        }
    }

    /// A new edit after undo clears the redo history (standard editor behavior).
    /// undo後に新しい編集をするとredo履歴は消える(一般的なエディタと同じ挙動)。
    #[test]
    fn new_edit_after_undo_clears_redo() {
        let (mut engine, sheet_id) = test_engine();
        engine.execute(Command::AddEntity { sheet_id, entity: sample_wire() }).unwrap();
        engine.undo().unwrap().unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity: sample_wire() }).unwrap();
        assert!(engine.redo().unwrap().is_none());
    }

    /// Updating an entity that does not exist fails and does not sneak the new entity into the sheet.
    /// 存在しないエンティティの更新は失敗し、その要素がシートへ紛れ込むこともない。
    #[test]
    fn updating_a_missing_entity_fails_without_inserting_it() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let id = wire.id();
        assert!(engine
            .execute(Command::UpdateEntity {
                sheet_id,
                entity: wire
            })
            .is_err());
        assert!(!engine.project().sheets[0].entities.contains_key(&id));
    }

    /// Every history entry records who made the edit; plain execute() counts as a user edit.
    /// 履歴の各エントリは編集の由来(誰の編集か)を記録し、通常のexecute()はユーザー編集として扱う。
    #[test]
    fn execute_as_records_the_edit_origin() {
        let (mut engine, sheet_id) = test_engine();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: sample_wire(),
            })
            .unwrap();
        engine
            .execute_as(
                Command::AddEntity {
                    sheet_id,
                    entity: sample_wire(),
                },
                EditOrigin::Agent,
            )
            .unwrap();
        engine
            .execute_as(
                Command::AddEntity {
                    sheet_id,
                    entity: sample_wire(),
                },
                EditOrigin::Mcp,
            )
            .unwrap();
        assert_eq!(
            engine.history_origins(),
            vec![EditOrigin::User, EditOrigin::Agent, EditOrigin::Mcp]
        );
        // redoで積み直しても由来は変わらない
        engine.undo().unwrap().unwrap();
        engine.redo().unwrap().unwrap();
        assert_eq!(
            engine.history_origins(),
            vec![EditOrigin::User, EditOrigin::Agent, EditOrigin::Mcp]
        );
    }

    /// Reverting a range rolls back only the agent's edits in it and keeps the user's own edits, even when they were interleaved.
    /// 区間の巻き戻しはその中のエージェント編集だけを戻し、間に挟まったユーザー編集はそのまま残す。
    #[test]
    fn revert_range_rolls_back_agent_edits_and_keeps_user_edits() {
        let (mut engine, sheet_id) = test_engine();
        let agent_a = sample_wire();
        let user = sample_wire();
        let agent_b = sample_wire();
        let (agent_a_id, user_id, agent_b_id) = (agent_a.id(), user.id(), agent_b.id());

        let start = engine.undo_depth();
        engine
            .execute_as(
                Command::AddEntity {
                    sheet_id,
                    entity: agent_a,
                },
                EditOrigin::Agent,
            )
            .unwrap();
        // ターンの途中でユーザーが手で1本引いた
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: user,
            })
            .unwrap();
        engine
            .execute_as(
                Command::AddEntity {
                    sheet_id,
                    entity: agent_b,
                },
                EditOrigin::Agent,
            )
            .unwrap();
        let end = engine.undo_depth();

        let reverted = engine
            .revert_range(start, end, EditOrigin::Agent)
            .unwrap()
            .expect("エージェント編集が2件戻る");
        assert_eq!(reverted.commands, 2);
        let entities = &engine.project().sheets[0].entities;
        assert!(!entities.contains_key(&agent_a_id), "エージェントの編集は戻る");
        assert!(!entities.contains_key(&agent_b_id));
        assert!(entities.contains_key(&user_id), "ユーザーの手編集は残る");
    }

    /// A revert is a normal edit in the history, so undoing it brings the agent's work back.
    /// 巻き戻しも通常の編集として履歴に乗るため、undoすればエージェントの編集が戻ってくる。
    #[test]
    fn revert_range_is_itself_undoable() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let id = wire.id();
        let start = engine.undo_depth();
        engine
            .execute_as(
                Command::AddEntity {
                    sheet_id,
                    entity: wire,
                },
                EditOrigin::Agent,
            )
            .unwrap();
        let end = engine.undo_depth();

        engine.revert_range(start, end, EditOrigin::Agent).unwrap();
        assert!(!engine.project().sheets[0].entities.contains_key(&id));
        assert_eq!(engine.undo_depth(), end + 1, "巻き戻しも1件の履歴になる");
        assert_eq!(
            engine.history_origins().last(),
            Some(&EditOrigin::User),
            "巻き戻しはユーザー操作として積まれる"
        );

        engine.undo().unwrap().unwrap();
        assert!(
            engine.project().sheets[0].entities.contains_key(&id),
            "巻き戻しの取り消しでエージェントの編集が戻る"
        );
        engine.redo().unwrap().unwrap();
        assert!(!engine.project().sheets[0].entities.contains_key(&id));
    }

    /// If the agent's edit cannot be undone against the current drawing (the user deleted the target), the whole revert is refused and nothing changes.
    /// エージェントの編集を現在の図面へ逆適用できない場合(対象をユーザーが消した等)、巻き戻し全体を拒否し何も変更しない。
    #[test]
    fn revert_range_refuses_conflicting_reverts_without_partial_changes() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let id = wire.id();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: wire.clone(),
            })
            .unwrap();

        let start = engine.undo_depth();
        // エージェントが色を変え、さらに別の配線を追加した
        let mut updated = wire.clone();
        if let Entity::Wire(w) = &mut updated {
            w.color = "blue".into();
        }
        engine
            .execute_as(
                Command::UpdateEntity {
                    sheet_id,
                    entity: updated,
                },
                EditOrigin::Agent,
            )
            .unwrap();
        let other = sample_wire();
        let other_id = other.id();
        engine
            .execute_as(
                Command::AddEntity {
                    sheet_id,
                    entity: other,
                },
                EditOrigin::Agent,
            )
            .unwrap();
        let end = engine.undo_depth();

        // ユーザーが更新対象を手で削除 → 色の巻き戻し先が存在しない
        engine
            .execute(Command::DeleteEntities {
                sheet_id,
                ids: vec![id],
            })
            .unwrap();
        let depth_before = engine.undo_depth();

        let err = engine
            .revert_range(start, end, EditOrigin::Agent)
            .unwrap_err();
        assert!(
            matches!(err, CoreError::RevertConflict(_)),
            "衝突は専用エラー: {err}"
        );
        assert!(
            engine.project().sheets[0].entities.contains_key(&other_id),
            "部分適用しない(戻せた分も戻さない)"
        );
        assert_eq!(engine.undo_depth(), depth_before, "履歴も増えない");
    }

    /// A turn in which the agent deleted an object and then a note pointing at it can be reverted, and both come back as they were.
    /// エージェントが要素を消し、続けてその要素を指す注記を消したターンも巻き戻せて、両方が元のとおりに戻る。
    #[test]
    fn revert_range_restores_a_note_deleted_after_its_leader_target() {
        let (mut engine, sheet_id) = test_engine();
        let target = put(&mut engine, sheet_id, sample_wire());
        let note = put(&mut engine, sheet_id, leader_note(target));
        let before = serde_json::to_value(engine.project()).unwrap();
        let start = engine.undo_depth();
        for id in [target, note] {
            engine
                .execute_as(Command::DeleteEntities { sheet_id, ids: vec![id] }, EditOrigin::Agent)
                .unwrap();
        }
        let reverted = engine.revert_range(start, engine.undo_depth(), EditOrigin::Agent).unwrap().unwrap();
        assert_eq!(reverted.commands, 2);
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    }

    /// Reverting the agent's cable keeps the cable's device while a cable the user drew afterwards still uses it.
    /// エージェントが置いたケーブルを巻き戻しても、利用者があとから同じ参照記号で置いたケーブルが使っている機器は残る。
    #[test]
    fn reverting_a_cable_keeps_a_device_another_cable_uses() {
        let mut engine = Engine::new(Project::new("t"));
        let sheet_id = engine.project().sheets[0].id;
        let cable = |x: f64| -> crate::model::Cable {
            serde_json::from_value(serde_json::json!({"id": Uuid::new_v4(), "reference": "W1", "core_count": 2,
                "points": [{"x": x, "y": 10.0}, {"x": x + 10.0, "y": 20.0}]}))
            .unwrap()
        };
        let depth = engine.undo_depth();
        engine.execute_as(Command::AddCable { sheet_id, cable: cable(10.0) }, EditOrigin::Agent).unwrap();
        let mine = cable(50.0);
        let id = mine.id;
        engine.execute(Command::AddCable { sheet_id, cable: mine }).unwrap();
        engine.revert_range(depth, engine.undo_depth(), EditOrigin::Agent).unwrap().unwrap();
        let Entity::Cable(c) = &engine.project().sheets[0].entities[&id] else { panic!() };
        let device = c.device.expect("device");
        assert!(engine.project().devices.contains_key(&device), "機器が残る");
    }

    /// When the user already deleted an object the agent had linked to FreeCAD, the agent's turn can still be reverted: the link is already gone and the rest of the turn is rolled back.
    /// エージェントがFreeCADに対応付けた要素をユーザーが先に消していても、そのターンは巻き戻せる。対応付けはすでに無く、残りの編集が元に戻る。
    #[test]
    fn revert_range_accepts_a_mech_link_that_is_already_gone() {
        let (mut engine, sheet_id) = test_engine();
        let wire = put(&mut engine, sheet_id, sample_wire());
        let start = engine.undo_depth();
        let added = sample_wire();
        let added_id = added.id();
        for cmd in [
            Command::SetMechLink { link: mech_link(wire, "Cable") },
            Command::AddEntity { sheet_id, entity: added },
        ] {
            engine.execute_as(cmd, EditOrigin::Agent).unwrap();
        }
        let end = engine.undo_depth();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![wire] }).unwrap();
        engine.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();
        assert!(engine.project().mech_links.is_empty());
        assert!(!engine.project().sheets[0].entities.contains_key(&added_id));
    }

    /// Reverting a turn whose changes are all gone already changes nothing and adds no undo step.
    /// 戻す内容がすでにすべて無くなっているターンの巻き戻しは、図面を変えず、undoの段も増やさない。
    #[test]
    fn revert_range_with_nothing_left_to_revert_adds_no_history() {
        let (mut engine, sheet_id) = test_engine();
        let wire = put(&mut engine, sheet_id, sample_wire());
        let start = engine.undo_depth();
        engine
            .execute_as(Command::SetMechLink { link: mech_link(wire, "Cable") }, EditOrigin::Agent)
            .unwrap();
        let end = engine.undo_depth();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![wire] }).unwrap();
        let (depth, revision) = (engine.undo_depth(), engine.revision());
        let reverted = engine.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();
        assert!(reverted.patch.ops.is_empty());
        assert_eq!((engine.undo_depth(), engine.revision()), (depth, revision));
    }

    /// 分割したモジュールの「続き → /N」を持つページ (3枚目) と、その次のページ (4枚目) がある図面。
    /// (エンジン, ページのid, モジュールのid, 文字のid) を返す。
    fn continued_module() -> (Engine, SheetId, EntityId, EntityId) {
        let mut project = Project::new("t");
        for name in ["2", "3", "4"] {
            project.sheets.push(Sheet::new(name, PaperSize::A3, Orientation::Landscape));
        }
        let (page, next) = (project.sheets[2].id, project.sheets[3].id);
        let Entity::Text(mut note) = styled_note(None) else { panic!("文字ではない") };
        note.text = "続き → /4".into();
        let mut module = part("resistor", "PLC1");
        if let Entity::Symbol(s) = &mut module {
            s.attrs.insert(crate::plc::PLC_NEXT_NOTE_ATTR.into(), format!("{next}/{}", note.id));
        }
        let (module_id, note_id) = (module.id(), note.id);
        let sheet = project.sheet_mut(page).unwrap();
        sheet.entities.insert(module_id, module);
        sheet.entities.insert(note_id, Entity::Text(note));
        (Engine::new(project), page, module_id, note_id)
    }

    /// 「続き」の文字と位置。
    fn note_at(engine: &Engine, page: SheetId, note: EntityId) -> (String, f64) {
        let Entity::Text(t) = &engine.project().sheet(page).unwrap().entities[&note] else { panic!("文字ではない") };
        (t.text.clone(), t.at.x)
    }

    /// When an agent moved, deleted or edited a PLC continuation note or its module and the user then removed a sheet, reverting the agent's turn writes the current sheet number in the note, sends it to the screen, and can be undone and redone.
    /// エージェントがPLCの「続き」の文字やモジュールを変更・削除し、そのあと利用者がシートを削除した場合でも、ターンを巻き戻すと「続き」はいまのシート番号になり、画面にも届く。巻き戻しは元に戻すことも、やり直すこともできる。
    #[test]
    fn reverting_an_edit_of_a_continuation_note_writes_the_current_sheet_number() {
        for case in ["update", "delete_note", "delete_module"] {
            let (mut engine, page, module, note) = continued_module();
            let x = note_at(&engine, page, note).1;
            let cmd = match case {
                "update" => {
                    let mut moved = engine.project().sheet(page).unwrap().entities[&note].clone();
                    moved.translate(10.0, 0.0);
                    Command::UpdateEntity { sheet_id: page, entity: moved }
                }
                "delete_note" => Command::DeleteEntities { sheet_id: page, ids: vec![note] },
                _ => Command::DeleteEntities { sheet_id: page, ids: vec![module] },
            };
            let start = engine.undo_depth();
            engine.execute_as(cmd, EditOrigin::Agent).unwrap();
            let end = engine.undo_depth();
            let blank = engine.project().sheets[1].id;
            engine.execute(Command::RemoveSheet { sheet_id: blank }).unwrap();
            let before = serde_json::to_value(engine.project()).unwrap();

            let reverted = engine.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();
            assert_eq!(note_at(&engine, page, note), ("続き → /3".to_string(), x), "{case}");
            let last = reverted.patch.ops.iter().rev().find_map(|op| match op {
                PatchOp::EntityUpserted { entity: Entity::Text(t), .. } => Some(t.text.clone()),
                _ => None,
            });
            assert_eq!(last.as_deref(), Some("続き → /3"), "{case}");

            engine.undo().unwrap().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), before, "{case}");
            engine.redo().unwrap().unwrap();
            assert_eq!(note_at(&engine, page, note), ("続き → /3".to_string(), x), "{case}");
        }
    }

    /// When a batch that removes a sheet fails halfway, the PLC continuation note goes back to its number together with the sheet.
    /// シートの削除を含む一括編集が途中で失敗すると、シートと一緒にPLCの「続き」の番号も元に戻る。
    #[test]
    fn a_failed_batch_puts_the_continuation_number_back() {
        let (mut engine, page, _, _) = continued_module();
        let before = serde_json::to_value(engine.project()).unwrap();
        let blank = engine.project().sheets[1].id;
        let commands = vec![
            Command::RemoveSheet { sheet_id: blank },
            Command::MoveSheet { sheet_id: page, index: 0 },
            Command::RemoveSheet { sheet_id: Uuid::new_v4() },
        ];
        assert!(engine.execute_batch(commands, EditOrigin::User).is_err());
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        assert!(!engine.can_undo());
    }

    /// Commands run as one batch become a single history entry, so one undo removes all of them at once (and one redo brings them all back).
    /// バッチとしてまとめて実行したコマンド列は履歴1件になり、undo一発で全部消え、redo一発で全部戻る。
    #[test]
    fn execute_batch_is_undone_in_one_step() {
        let (mut engine, sheet_id) = test_engine();
        let cmds = vec![
            Command::AddEntity {
                sheet_id,
                entity: sample_wire(),
            },
            Command::AddEntity {
                sheet_id,
                entity: sample_wire(),
            },
            Command::AddEntity {
                sheet_id,
                entity: sample_wire(),
            },
        ];
        engine.execute_batch(cmds, EditOrigin::User).unwrap();
        assert_eq!(engine.project().sheets[0].entities.len(), 3);
        assert_eq!(engine.undo_depth(), 1, "3コマンドでも履歴は1件");

        engine.undo().unwrap().unwrap();
        assert!(
            engine.project().sheets[0].entities.is_empty(),
            "undo一発で全部戻る"
        );
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].entities.len(), 3);
    }

    /// If any command in a batch fails, the whole batch is refused: the drawing is unchanged and nothing lands in the history.
    /// バッチ内の1つでも失敗したらバッチ全体を拒否し、図面は変わらず履歴にも残らない。
    #[test]
    fn execute_batch_refuses_everything_when_one_command_fails() {
        let (mut engine, sheet_id) = test_engine();
        let missing = Uuid::new_v4();
        let err = engine.execute_batch(
            vec![
                Command::AddEntity {
                    sheet_id,
                    entity: sample_wire(),
                },
                Command::AddEntity {
                    sheet_id: missing,
                    entity: sample_wire(),
                },
            ],
            EditOrigin::User,
        );
        assert!(err.is_err());
        assert!(engine.project().sheets[0].entities.is_empty(), "部分適用しない");
        assert_eq!(engine.undo_depth(), 0, "履歴も増えない");
    }

    /// An empty batch changes nothing at all: no history entry and no new document revision.
    /// 空のバッチは何も変えない(履歴も増えず、ドキュメントrevisionも進まない)。
    #[test]
    fn empty_batch_changes_nothing() {
        let (mut engine, _) = test_engine();
        let revision = engine.revision();
        let patch = engine.execute_batch(Vec::new(), EditOrigin::User).unwrap();
        assert!(patch.ops.is_empty());
        assert_eq!(engine.revision(), revision);
        assert_eq!(engine.undo_depth(), 0);
    }

    /// Reverting a range with no edits of that origin reports "nothing to do" instead of touching the drawing.
    /// その由来の編集が1件も無い区間の巻き戻しは、図面に触れず「戻すものが無い」と報告する。
    #[test]
    fn revert_range_without_matching_edits_changes_nothing() {
        let (mut engine, sheet_id) = test_engine();
        let start = engine.undo_depth();
        engine
            .execute(Command::AddEntity {
                sheet_id,
                entity: sample_wire(),
            })
            .unwrap();
        let end = engine.undo_depth();
        let revision = engine.revision();
        assert!(engine
            .revert_range(start, end, EditOrigin::Agent)
            .unwrap()
            .is_none());
        assert_eq!(engine.project().sheets[0].entities.len(), 1);
        assert_eq!(engine.revision(), revision, "revisionも進まない");
    }

    // --- 盤レイアウトのアイテム番号 (バルーン) ---------------------------------

    /// 盤シート1枚を足し、そこへフットプリントを置いたエンジンを作る。
    fn panel_engine(places: &[(&str, f64, f64)]) -> (Engine, SheetId, Vec<EntityId>) {
        let mut engine = Engine::new(Project::new("panel"));
        engine
            .execute(Command::AddSheet {
                id: None,
                name: "盤".into(),
                size: PaperSize::A3,
                orientation: Orientation::Landscape,
                kind: SheetKind::Panel,
            })
            .unwrap();
        let sheet_id = engine.project().sheets.last().unwrap().id;
        let mut ids = Vec::new();
        for (reference, x, y) in places {
            let id = Uuid::new_v4();
            ids.push(id);
            engine
                .execute(Command::AddEntity {
                    sheet_id,
                    entity: Entity::Footprint(Footprint {
                        device: None,
                        id,
                        at: Point::new(*x, *y),
                        w: 20.0,
                        h: 40.0,
                        rotation: 0,
                        reference: (*reference).into(),
                        part_no: String::new(),
                        item_no: None,
                    }),
                })
                .unwrap();
        }
        (engine, sheet_id, ids)
    }

    fn item_no_of(engine: &Engine, sheet_id: SheetId, id: EntityId) -> Option<u32> {
        match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Footprint(fp)) => fp.item_no,
            other => panic!("フットプリントではない: {other:?}"),
        }
    }

    /// Numbering the panel gives every footprint on that sheet an item number in reading order.
    /// 盤の採番は、そのシートのフットプリント全てに読み順のアイテム番号を振る。
    #[test]
    fn renumbering_a_panel_numbers_every_footprint() {
        let (mut engine, sheet_id, ids) =
            panel_engine(&[("K2", 200.0, 80.0), ("K1", 100.0, 80.0)]);
        engine
            .execute(Command::RenumberPanelItems { sheet_id })
            .unwrap();
        assert_eq!(item_no_of(&engine, sheet_id, ids[1]), Some(1), "左のK1が1番");
        assert_eq!(item_no_of(&engine, sheet_id, ids[0]), Some(2));
    }

    /// Undoing the numbering puts the previous item numbers back, including parts that had no number at all.
    /// 採番のundoは元のアイテム番号を戻す(番号が無かった部品は番号の無い状態へ戻る)。
    #[test]
    fn undoing_the_numbering_restores_the_previous_numbers() {
        let (mut engine, sheet_id, ids) =
            panel_engine(&[("K2", 200.0, 80.0), ("K1", 100.0, 80.0)]);
        engine
            .execute(Command::SetPanelItemNumbers {
                sheet_id,
                numbers: vec![PanelItemNumber {
                    footprint_id: ids[0],
                    item_no: Some(9),
                }],
            })
            .unwrap();
        engine
            .execute(Command::RenumberPanelItems { sheet_id })
            .unwrap();
        assert_eq!(item_no_of(&engine, sheet_id, ids[0]), Some(2));
        engine.undo().unwrap();
        assert_eq!(item_no_of(&engine, sheet_id, ids[0]), Some(9), "元の番号へ戻る");
        assert_eq!(item_no_of(&engine, sheet_id, ids[1]), None, "無かった番号は無いまま");
    }

    /// Numbering the same panel a second time changes nothing on the drawing: the numbers are already the ones the reading order asks for.
    /// 同じ盤をもう一度採番しても図面は何も変わらない(すでに読み順どおりの番号が入っているため)。
    #[test]
    fn numbering_an_already_numbered_panel_changes_nothing() {
        let (mut engine, sheet_id, ids) = panel_engine(&[("K1", 100.0, 80.0)]);
        engine
            .execute(Command::RenumberPanelItems { sheet_id })
            .unwrap();
        let patch = engine
            .execute(Command::RenumberPanelItems { sheet_id })
            .unwrap();
        assert!(patch.ops.is_empty(), "図面は1つも変わらない: {:?}", patch.ops);
        assert_eq!(item_no_of(&engine, sheet_id, ids[0]), Some(1));
    }

    /// The numbering command is plain JSON, so agents and the CLI can send it.
    /// 採番コマンドは素のJSONで表現できるので、AIやCLIから送れる。
    #[test]
    fn the_panel_numbering_command_is_plain_json() {
        let (mut engine, sheet_id, _) = panel_engine(&[("K1", 100.0, 80.0)]);
        let json = format!(r#"{{"type":"renumber_panel_items","sheet_id":"{sheet_id}"}}"#);
        let command: Command = serde_json::from_str(&json).unwrap();
        engine.execute(command).unwrap();
    }

    /// Numbering a sheet that does not exist is refused instead of silently doing nothing.
    /// 存在しないシートの採番は、黙って何もせずに断られる。
    #[test]
    fn numbering_an_unknown_sheet_is_refused() {
        let (mut engine, _, _) = panel_engine(&[("K1", 100.0, 80.0)]);
        let missing = Uuid::new_v4();
        assert!(engine
            .execute(Command::RenumberPanelItems { sheet_id: missing })
            .is_err());
    }

    /// 端子台を1台置いたエンジン (attrsは呼び出し側で足す)。戻り値は (engine, sheet_id, entity_id)。
    fn terminal_engine(symbol_id: &str) -> (Engine, SheetId, EntityId) {
        let (mut engine, sheet_id) = test_engine();
        let entity = place(symbol_id);
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        (engine, sheet_id, id)
    }

    fn terminal_numbers_attr(engine: &Engine, sheet_id: SheetId, id: EntityId) -> Option<String> {
        match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Symbol(s)) => s.attrs.get("terminal_numbers").cloned(),
            other => panic!("シンボルではない: {other:?}"),
        }
    }

    fn jumpers_attr(engine: &Engine, sheet_id: SheetId, id: EntityId) -> Option<String> {
        match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Symbol(s)) => s.attrs.get("jumpers").cloned(),
            other => panic!("シンボルではない: {other:?}"),
        }
    }

    fn pin_groups_attr(engine: &Engine, sheet_id: SheetId, id: EntityId) -> Option<String> {
        match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Symbol(s)) => s.attrs.get("pin_groups").cloned(),
            other => panic!("シンボルではない: {other:?}"),
        }
    }

    /// Renumbering an 8-pole terminal block from a given start writes every pin's new label in pin order.
    /// 8極の端子台を開始番号から採番すると、全ピンの新しい番号がピン順に書き込まれる。
    #[test]
    fn renumbering_writes_every_terminal_number_from_the_start_value() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("11,12,13,14,15,16,17,18")
        );
    }

    /// On a multi-level block, renumbering keeps each pole's level letters and only changes the pole number, so every level of one pole shares the same new number.
    /// 多段端子台の採番は各極の段記号を保ったまま極番号だけを変えるので、同じ極の全段が同じ新番号を共有する。
    #[test]
    fn renumbering_a_multilevel_block_keeps_the_level_letters() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("11a,11b,12a,12b,13a,13b,14a,14b")
        );
    }

    /// A prefix and a step greater than one both apply: the step advances the pole number and the prefix is written before every label.
    /// 接頭辞と1より大きい増分はどちらも効く: 増分が極番号を進め、接頭辞は全ラベルの前に付く。
    #[test]
    fn renumbering_applies_the_step_and_prefix() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 1, step: 2, prefix: "P".into() })
            .unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id).as_deref(), Some("P1,P3,P5,P7"));
    }

    /// Renumbering rewrites the block's jumper spec to the new labels in the same command, so a jumper between two poles still names the terminals it actually connects.
    /// 採番は同じコマンド内でジャンパの指定も新しい番号へ書き換えるので、ジャンパは実際に繋ぐ端子を指したままになる。
    #[test]
    fn renumbering_rewrites_the_jumpers_to_the_new_labels() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "1-2")).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("11-12"));
    }

    /// Renumbering also rewrites a pin-group range's endpoints to the new labels, since the range names terminals by number.
    /// 採番はピングループの範囲の両端も新しい番号へ書き換える。範囲は端子番号で指しているため。
    #[test]
    fn renumbering_rewrites_pin_group_ranges_too() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        engine.execute(set_attr_command(&engine, sheet_id, id, "pin_groups", "1-4:電源")).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(pin_groups_attr(&engine, sheet_id, id).as_deref(), Some("11-14:電源"));
    }

    /// その端子台の表示ラベル対応表 ([`crate::terminal_chart::TerminalLabels`]) を作る。
    fn labels_of(engine: &Engine, sheet_id: SheetId, id: EntityId) -> crate::terminal_chart::TerminalLabels {
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!("シンボルではない");
        };
        let def = crate::symbol::resolve_symbol(&s.symbol_id).unwrap();
        crate::terminal_chart::TerminalLabels::of(&def, &s.attrs)
    }

    /// その端子台のシンボル定義。
    fn def_of(engine: &Engine, sheet_id: SheetId, id: EntityId) -> crate::symbol::SymbolDef {
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!("シンボルではない");
        };
        crate::symbol::resolve_symbol(&s.symbol_id).unwrap()
    }

    /// After a renumbering, the pin-group bracket is still drawn on the drawing and the design check stays clean: the stored range is matched against the block's displayed terminal numbers.
    /// 採番したあとでもピングループの括弧は図面に描かれ続け、図面検証も無指摘のままになる: 保存された範囲はその端子台の表示番号と突き合わせられるため。
    #[test]
    fn a_pin_group_bracket_still_draws_after_renumbering_the_terminals() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        engine.execute(set_attr_command(&engine, sheet_id, id, "pin_groups", "1-4:電源")).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        let (def, labels) = (def_of(&engine, sheet_id, id), labels_of(&engine, sheet_id, id));
        let spec = pin_groups_attr(&engine, sheet_id, id).unwrap();
        assert_eq!(
            crate::pin_groups::pin_group_brackets(&def, &spec, labels.display_map()).len(),
            1,
            "採番後も括弧が1本描かれる (spec={spec})"
        );
        assert!(
            crate::pin_groups::pin_group_issues(&def, &spec, labels.display_map()).is_empty(),
            "採番後に「存在しないピン」を誤報しない"
        );
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let diags = crate::verify::verify_sheet(sheet, &crate::symbol::sheet_symbol_defs(sheet));
        assert!(
            !diags.iter().any(|d| d.code == crate::pin_groups::PIN_GROUP_UNKNOWN_PIN),
            "採番だけでERCが増えない: {diags:?}"
        );
    }

    /// On a multi-level block, a pin-group range that names one level's terminals still draws its bracket after a renumbering, because the level letters are kept.
    /// 多段端子台で1段ぶんの端子を指すピングループの範囲も、段記号が保たれるので採番後に括弧を描き続ける。
    #[test]
    fn a_multilevel_pin_group_bracket_survives_a_renumbering() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine.execute(set_attr_command(&engine, sheet_id, id, "pin_groups", "1a-4a:電源")).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        let spec = pin_groups_attr(&engine, sheet_id, id).unwrap();
        assert_eq!(spec, "11a-14a:電源");
        let (def, labels) = (def_of(&engine, sheet_id, id), labels_of(&engine, sheet_id, id));
        assert_eq!(
            crate::pin_groups::pin_group_brackets(&def, &spec, labels.display_map()).len(),
            1,
            "多段でも採番後に括弧が描かれる"
        );
    }

    /// A jumper item the editor cannot read (or that names a terminal the block does not have) is carried through a renumbering unchanged, so the design check keeps pointing at it and undo brings the attribute back byte for byte here.
    /// 読めないジャンパの項目 (や端子台に無い端子を指す項目) は採番をそのまま通り抜けるので、図面検証はそれを指し続け、undoで属性は1バイトも変わらず戻る。
    #[test]
    fn a_broken_jumper_item_survives_a_renumbering_and_comes_back_unchanged_on_undo() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        let original = "1-2, abc ,1-99";
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", original)).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(
            jumpers_attr(&engine, sheet_id, id).as_deref(),
            Some("11-12, abc ,1-99"),
            "読める項目だけが追従し、読めない項目はそのまま残る"
        );
        let diags = crate::terminal_chart::check_terminal_block(engine.project().sheet(sheet_id).unwrap(), id);
        assert!(
            diags.iter().any(|d| d.message.contains("abc")),
            "採番後も読めない項目を指摘し続ける: {diags:?}"
        );
        assert!(
            diags.iter().any(|d| d.code == crate::terminal_chart::JUMPER_UNKNOWN_TERMINAL),
            "存在しない端子の指摘も残る: {diags:?}"
        );
        engine.undo().unwrap();
        assert_eq!(
            jumpers_attr(&engine, sheet_id, id).as_deref(),
            Some(original),
            "undoで元のバイト列へ戻る"
        );
    }

    /// Undo restores an unreadable jumper item exactly even when the old and new terminal numbers overlap.
    /// 旧番号と新番号が重なる場合でも、undoは読めないジャンパの項目を1バイトも変えずに元へ戻す。
    #[test]
    fn undoing_a_renumbering_restores_an_unreadable_item_when_old_and_new_labels_overlap() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        // 「5」は旧番号(1..4)には存在しないが、開始番号2の採番後の新番号(2..5)には存在するようになる
        // (旧集合{1,2,3,4}と新集合{2,3,4,5}が重なる)
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "5-2")).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 2, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(
            jumpers_attr(&engine, sheet_id, id).as_deref(),
            Some("5-2"),
            "採番時点では「5」を旧番号として解決できないので、項目はそのまま残る"
        );
        engine.undo().unwrap();
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("5-2"));
    }

    /// Undoing a renumbering restores a pin-group spec byte for byte, spacing included: the rewrite only replaces the terminal-number tokens it recognises.
    /// 採番のundoはピングループの指定を空白ごと1バイトも変えずに戻す: 書き換えは認識できた端子番号のトークンだけを置き換えるため。
    #[test]
    fn undoing_a_renumbering_restores_the_pin_group_spec_byte_for_byte() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        let original = "1 - 4 : 電源 ,こわれた項目,5-8:信号";
        engine.execute(set_attr_command(&engine, sheet_id, id, "pin_groups", original)).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(
            pin_groups_attr(&engine, sheet_id, id).as_deref(),
            Some("11 - 14 : 電源 ,こわれた項目,15-18:信号")
        );
        engine.undo().unwrap();
        assert_eq!(pin_groups_attr(&engine, sheet_id, id).as_deref(), Some(original));
    }

    /// A chain of jumpers over three terminals follows a renumbering with a step of two: both endpoints of every link get the new label and the links stay a chain.
    /// 3端子にまたがるジャンパの連鎖は増分2の採番にも追従する: 各リンクの両端が新しい番号になり、連鎖のままになる。
    #[test]
    fn a_jumper_chain_follows_a_renumbering_with_a_step() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "1-2,2-3")).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 2, prefix: String::new() })
            .unwrap();
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("11-13,13-15"));
        let chart = crate::terminal_chart::terminal_chart(engine.project().sheet(sheet_id).unwrap(), id).unwrap();
        assert_eq!(
            chart.jumpers,
            vec![("11".to_string(), "13".to_string()), ("13".to_string(), "15".to_string())],
            "採番後もチャートが連鎖として読む"
        );
        assert!(chart.jumper_issues.is_empty(), "{:?}", chart.jumper_issues);
    }

    /// Renumbering a symbol that is not a terminal block is refused: the terminal-number override would rewrite that symbol's pin-number texts on the drawing.
    /// 端子台ではないシンボルの採番は拒否される: 端子番号の上書きはそのシンボルのピン番号テキストを図面上で書き換えてしまうため。
    #[test]
    fn renumbering_a_symbol_that_is_not_a_terminal_block_is_refused() {
        let (mut engine, sheet_id, id) = terminal_engine("relay_coil");
        let err = engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .expect_err("端子台以外は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
        assert!(engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["X".into(), "Y".into()]),
            })
            .is_err());
    }

    /// Terminal numbers are stored with the surrounding spaces removed, so what the command validated is exactly what the chart reads back.
    /// 端子番号は前後の空白を落として保存されるので、コマンドが検証した値とチャートが読み戻す値が必ず一致する。
    #[test]
    fn terminal_numbers_are_stored_without_their_surrounding_spaces() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec![" 11".into(), "12 ".into(), " 13 ".into(), "14".into()]),
            })
            .unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id).as_deref(), Some("11,12,13,14"));
        let chart = crate::terminal_chart::terminal_chart(engine.project().sheet(sheet_id).unwrap(), id).unwrap();
        assert_eq!(
            chart.rows.iter().map(|r| r.terminal.as_str()).collect::<Vec<_>>(),
            vec!["11", "12", "13", "14"]
        );
    }

    /// Two labels that differ only in their surrounding spaces count as a duplicate and are refused: they would collapse to the same terminal number in storage.
    /// 前後の空白しか違わない2つのラベルは重複として拒否される: 保存されると同じ端子番号になってしまうため。
    #[test]
    fn terminal_numbers_that_are_duplicates_once_trimmed_are_refused() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let err = engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["1 ".into(), "1".into(), "2".into(), "3".into()]),
            })
            .expect_err("trim後の重複は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    /// A terminal number containing a comma is refused: the comma is the separator of the stored list, so the value would read back as a different number of terminals.
    /// カンマを含む端子番号は拒否される: カンマは保存形の区切り記号なので、読み戻すと端子の個数そのものが変わってしまうため。
    #[test]
    fn a_terminal_number_containing_a_comma_is_refused() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let err = engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["1,2".into(), "3".into(), "4".into(), "5".into()]),
            })
            .expect_err("カンマ入りは拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    /// `key`属性を`value`へ書き換える`update_entity`コマンドを作る (シンボルでなければpanic)。
    fn set_attr_command(engine: &Engine, sheet_id: SheetId, id: EntityId, key: &str, value: &str) -> Command {
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!("シンボルではない");
        };
        let mut attrs = s.attrs.clone();
        attrs.insert(key.to_string(), value.to_string());
        Command::UpdateEntity {
            sheet_id,
            entity: Entity::Symbol(SymbolInstance { attrs, ..s.clone() }),
        }
    }

    /// Undoing a renumbering restores the previous terminal numbers exactly: a prior direct override comes back, and renumbering from the symbol's defaults undoes to no override at all.
    /// 採番のundoは直前の端子番号を正確に戻す: 直前に直接指定していればそれが戻り、既定値から採番していれば上書き無しの状態へ戻る。
    #[test]
    fn undoing_a_renumbering_restores_the_previous_numbers() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["A".into(), "B".into(), "C".into(), "D".into()]),
            })
            .unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id).as_deref(), Some("11,12,13,14"));
        engine.undo().unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("A,B,C,D"),
            "直前の直接指定へ戻る"
        );
        engine.undo().unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None, "上書き無し (既定) へ戻る");
    }

    /// Undoing a renumbering restores an explicit override even when that override's value happened to equal the symbol's own default labels: the key was present, so it comes back, instead of being treated as "no override" and dropped (Task 3 ルーリング3a: had_overrideの判定はキーの有無と妥当性で決め、展開結果が既定と同じかどうかでは決めない).
    /// 明示的な上書きの値がたまたま既定のラベルと同じでも、採番のundoはそのキーを復元する: キーがあった事実は「上書き無し」として消されない (Task 3 ルーリング3a)。
    #[test]
    fn undoing_a_renumbering_restores_an_override_that_matches_the_default_value() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        // SetTerminalNumbersは「今の表示と同じ値」を渡すと無変更として無視する (このキーを持つ
        // 状態そのものは作れない) ので、直接update_entityでキーを書く (MCP/Link API経由の
        // 直接編集と同じ経路。ルーリング3aが問題にしているのはまさにこの経路で作られる状態)
        engine.execute(set_attr_command(&engine, sheet_id, id, "terminal_numbers", "1,2,3,4")).unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id).as_deref(), Some("1,2,3,4"));
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        engine.undo().unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("1,2,3,4"),
            "既定と同じ値の明示的な上書きでも、キーごと復元される"
        );
    }

    /// Setting a number list whose length does not match the pin count is refused and leaves the drawing untouched.
    /// ピン数と個数が合わない番号列の指定は拒否され、図面は変わらない。
    #[test]
    fn a_terminal_number_count_mismatch_is_refused_without_changing_the_drawing() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let err = engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["1".into(), "2".into(), "3".into()]),
            })
            .expect_err("4個のピンに3個は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
        assert_eq!(engine.undo_depth(), 1, "配置コマンドだけが履歴に残る (採番の失敗は積まれない)");
    }

    /// A duplicate label in the number list is refused without changing the drawing.
    /// 番号列に重複したラベルがあると、図面を変えずに拒否される。
    #[test]
    fn duplicate_terminal_numbers_are_refused() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let err = engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["1".into(), "1".into(), "2".into(), "3".into()]),
            })
            .expect_err("重複は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    /// An empty label in the number list is refused without changing the drawing.
    /// 番号列に空要素があると、図面を変えずに拒否される。
    #[test]
    fn an_empty_terminal_number_is_refused() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let err = engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["1".into(), "".into(), "3".into(), "4".into()]),
            })
            .expect_err("空要素は拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    /// Setting the numbers to `None` after a direct override returns the block to the symbol's default numbers (the `terminal_numbers` attribute itself disappears).
    /// 直接指定のあとに番号を`None`にすると、シンボルの既定番号へ戻る (`terminal_numbers`属性自体が消える)。
    #[test]
    fn setting_numbers_to_none_returns_to_the_defaults() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["A".into(), "B".into(), "C".into(), "D".into()]),
            })
            .unwrap();
        engine
            .execute(Command::SetTerminalNumbers { sheet_id, entity_id: id, numbers: None })
            .unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    /// Renumbering an entity id that does not exist on the sheet is refused instead of silently doing nothing.
    /// シートに無いentity idの採番は、黙って何もせずに断られる。
    #[test]
    fn renumbering_an_unknown_entity_is_refused() {
        let (mut engine, sheet_id, _) = terminal_engine("terminal_block_4p");
        let missing = Uuid::new_v4();
        assert!(engine
            .execute(Command::RenumberTerminals {
                sheet_id,
                entity_id: missing,
                start: 1,
                step: 1,
                prefix: String::new(),
            })
            .is_err());
    }

    /// The renumbering command is plain JSON with sensible defaults for the start and step, so agents and the CLI can send it with just an entity id.
    /// 採番コマンドは既定の開始番号・増分を持つ素のJSONで表現できるので、AIやCLIからentity idだけでも送れる。
    #[test]
    fn the_terminal_renumbering_command_is_plain_json() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let json = format!(r#"{{"type":"renumber_terminals","sheet_id":"{sheet_id}","entity_id":"{id}"}}"#);
        let command: Command = serde_json::from_str(&json).unwrap();
        engine.execute(command).unwrap();
        // 開始番号1・増分1は4極の端子台の既定 ("1,2,3,4") と同じ結果になるので、
        // 図面は変わらない (属性は書き込まれない。採番済みの盤を再採番しても変わらないのと同じ)
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    // --- SetTerminalLevels (Task 3: 多段端子の生成・解除) ---

    /// a-b間にワイヤを1本引く (entity idを返す)。
    fn add_wire(sheet_id: SheetId, engine: &mut Engine, a: (f64, f64), b: (f64, f64)) -> EntityId {
        let w = Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(a.0, a.1), Point::new(b.0, b.1)],
            color: String::new(),
            sq: 0.0,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        };
        let id = w.id;
        engine.execute(Command::AddEntity { sheet_id, entity: Entity::Wire(w) }).unwrap();
        id
    }

    /// 端子台を回転・反転を指定して1台置く (段数変更で座標がどう動くかを見るテスト用)。
    fn terminal_engine_turned(
        symbol_id: &str,
        rotation: u16,
        mirror: bool,
    ) -> (Engine, SheetId, EntityId) {
        let (mut engine, sheet_id) = test_engine();
        let mut entity = place(symbol_id);
        if let Entity::Symbol(s) = &mut entity {
            s.rotation = rotation;
            s.mirror = mirror;
        }
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        (engine, sheet_id, id)
    }

    /// 端子番号`label`の接続点 (貫通端子なので左右2つ) の**用紙上絶対座標**を並べて返す。
    fn terminal_pin_points(
        engine: &Engine,
        sheet_id: SheetId,
        id: EntityId,
        label: &str,
    ) -> Vec<Point> {
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id)
        else {
            panic!("シンボルではない");
        };
        let def = crate::symbol::resolve_symbol(&s.symbol_id).expect("シンボル定義");
        let labels = crate::terminal_chart::TerminalLabels::of(&def, &s.attrs);
        let mut points: Vec<Point> = crate::netlist::pin_positions(s, &def)
            .into_iter()
            .filter(|(no, _)| labels.display_of(no) == label)
            .map(|(_, p)| p)
            .collect();
        points.sort_by(|a, b| (a.x, a.y).partial_cmp(&(b.x, b.y)).expect("NaNは無い"));
        points
    }

    /// エンティティ`wire`が属するネットに載っているピン (`(entity_id, ピン番号)`)。
    fn net_pins_of_wire(engine: &Engine, sheet_id: SheetId, wire: EntityId) -> Vec<(EntityId, String)> {
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let nets = crate::netlist::extract_netlist(sheet, &crate::symbol::sheet_symbol_defs(sheet));
        nets.iter()
            .find(|n| n.wire_ids.contains(&wire))
            .map(|n| n.pins.iter().map(|p| (p.entity_id, p.pin.clone())).collect())
            .unwrap_or_default()
    }

    /// Turning a single-level 4-pole terminal block into 2 levels rewrites its symbol_id and leaves the terminal_numbers attribute unset (no explicit override existed).
    /// 4極の単段端子台を2段化すると、symbol_idが書き換わり、terminal_numbers属性は未設定のまま (明示的な上書きが無かったため)。
    #[test]
    fn setting_levels_turns_a_single_level_block_into_two_levels() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_4p_2l");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    /// Undoing a level increase (or setting levels back to 1 directly) restores the plain single-level symbol_id, never a "_1l" alias.
    /// 段数を増やしたあとの解除 (直接levels=1を指定しても) は、単段のsymbol_idそのものに戻る (`_1l`という別名にはならない)。
    #[test]
    fn setting_levels_back_to_one_restores_the_plain_single_level_id() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 }).unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_4p");
    }

    /// Increasing levels expands an explicit terminal_numbers override into one lettered label per level, pole-major, exactly as the plan's example describes ("11,12,…" -> "11a,11b,12a,12b,…").
    /// 段を増やすと、明示的なterminal_numbers上書きが極→段の順で段記号付きのラベルへ展開される (計画の例と同じ "11,12,…" → "11a,11b,12a,12b,…")。
    #[test]
    fn increasing_levels_expands_an_explicit_terminal_numbers_override() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("11a,11b,12a,12b,13a,13b,14a,14b")
        );
    }

    /// A jumper written without a level letter on a single-level block moves to level a when the block gains a second level, so the existing connection is not silently dropped.
    /// 段記号の無い単段のジャンパ指定は、2段化すると段aへ移る (既存の結線指定が黙って消えない)。
    #[test]
    fn increasing_levels_moves_a_levelless_jumper_to_level_a() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "1-2")).unwrap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("1a-2a"));
    }

    /// Decreasing levels is refused, and the drawing is left completely untouched, when a wire is still connected to a pin of the level that would vanish.
    /// 消える段のピンに配線が繋がったままだと、段を減らす操作は拒否され、図面は一切変わらない。
    #[test]
    fn decreasing_levels_is_refused_when_a_wire_is_connected_to_a_vanishing_level() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        // 極1・段bの外部側接続点 (107.5, 42.5) から配線を1本引く
        add_wire(sheet_id, &mut engine, (107.5, 42.5), (120.0, 42.5));
        let before = format!("{:?}", engine.project().sheet(sheet_id).unwrap().entities.get(&id));
        let err = engine
            .execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 })
            .expect_err("段bに結線が残っているので拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        let after = format!("{:?}", engine.project().sheet(sheet_id).unwrap().entities.get(&id));
        assert_eq!(after, before, "図面は一切変わらない");
    }

    /// Decreasing levels is refused when a jumper still names a terminal of the level that would vanish.
    /// 消える段の端子を指すジャンパが残っていると、段を減らす操作は拒否される。
    #[test]
    fn decreasing_levels_is_refused_when_a_jumper_names_a_vanishing_level() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "1a-1b")).unwrap();
        let err = engine
            .execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 })
            .expect_err("段bを指すジャンパが残っているので拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("1a-1b"), "図面は一切変わらない");
    }

    /// Decreasing levels is refused when a pin-group range spans terminals of the level that would vanish.
    /// 消える段の端子を範囲に含むピングループが残っていると、段を減らす操作は拒否される。
    #[test]
    fn decreasing_levels_is_refused_when_a_pin_group_spans_a_vanishing_level() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine.execute(set_attr_command(&engine, sheet_id, id, "pin_groups", "1b-4b:信号")).unwrap();
        let err = engine
            .execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 })
            .expect_err("段bを範囲に含むピングループが残っているので拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(pin_groups_attr(&engine, sheet_id, id).as_deref(), Some("1b-4b:信号"), "図面は一切変わらない");
    }

    /// Decreasing levels is refused when an accessory spec names a terminal of the level that would vanish (spec §1.1 accessories format, checked ahead of its own command landing in a later task).
    /// 消える段の端子を指す付属品指定が残っていると、段を減らす操作は拒否される (spec §1.1 付属品の書式。専用コマンドが入る前から検証する)。
    #[test]
    fn decreasing_levels_is_refused_when_an_accessory_names_a_vanishing_level() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine.execute(set_attr_command(&engine, sheet_id, id, "accessories", "1b:end_bracket:TB-EB")).unwrap();
        let err = engine
            .execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 })
            .expect_err("段bを指す付属品指定が残っているので拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
    }

    /// When nothing references the vanishing level, decreasing levels succeeds and both the symbol_id and the terminal-number override drop that level's labels.
    /// 消える段に何も参照が残っていなければ、段を減らす操作は成功し、symbol_idと端子番号の上書きの両方から消える段のラベルが落ちる。
    #[test]
    fn decreasing_levels_succeeds_and_drops_the_vanishing_levels_labels() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("11a,11b,12a,12b,13a,13b,14a,14b")
        );
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 }).unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_4p");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id).as_deref(), Some("11,12,13,14"));
    }

    /// Changing the level count keeps level a's terminals at exactly the same coordinates on the sheet, whatever the block's rotation or mirroring, so nothing that was drawn onto those terminals has to move.
    /// 段数を変えても段aの端子の用紙上の座標は1mmも動かない (端子台の回転・反転にかかわらず) ので、その端子に描かれていたものは動かさずに済む。
    #[test]
    fn a_level_change_keeps_level_a_terminals_at_the_same_sheet_coordinates() {
        for (rotation, mirror) in [(0u16, false), (90, false), (0, true), (90, true)] {
            // 単段 (端子番号 "1") → 2段 (段aは "1a") → 単段
            let (mut engine, sheet_id, id) = terminal_engine_turned("terminal_block_4p", rotation, mirror);
            let before = terminal_pin_points(&engine, sheet_id, id, "1");
            engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
            assert_eq!(
                terminal_pin_points(&engine, sheet_id, id, "1a"),
                before,
                "rot={rotation} mirror={mirror}: 1→2段で段aの端子が動いた"
            );
            engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 }).unwrap();
            assert_eq!(
                terminal_pin_points(&engine, sheet_id, id, "1"),
                before,
                "rot={rotation} mirror={mirror}: 2→1段で端子が元の座標に戻らない"
            );
            // 3段への一足飛びでも同じ (段aは常に元の位置)
            engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 3 }).unwrap();
            assert_eq!(
                terminal_pin_points(&engine, sheet_id, id, "1a"),
                before,
                "rot={rotation} mirror={mirror}: 1→3段で段aの端子が動いた"
            );
        }
    }

    /// A wire drawn to terminal 1 of a single-level block is still electrically on the same terminal (now called 1a) after a second level is added, and it is not re-mapped to the new level's terminal.
    /// 単段の端子台の端子1に引いてあった配線は、2段化したあとも電気的に同じ端子 (名前は`1a`になる) に繋がったままで、新しくできた段の端子へ繋ぎ変わったりしない。
    #[test]
    fn a_wire_on_terminal_one_stays_on_level_a_after_adding_a_level() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        // 端子1の内部側 (左) 接続点 (97.5, 42.5) へ1本引く
        let wire = add_wire(sheet_id, &mut engine, (85.0, 42.5), (97.5, 42.5));
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        let pins = net_pins_of_wire(&engine, sheet_id, wire);
        assert!(
            pins.contains(&(id, "1a".to_string())),
            "2段化後も配線は段aの端子に繋がったまま: {pins:?}"
        );
        assert!(
            !pins.iter().any(|(_, p)| p == "1b"),
            "配線が新しくできた段bの端子へ繋ぎ変わっていない: {pins:?}"
        );
        let sheet = engine.project().sheet(sheet_id).unwrap();
        let chart = crate::terminal_chart::terminal_chart(sheet, id).expect("chart");
        let row = chart.rows.iter().find(|r| r.terminal == "1a").expect("row 1a");
        assert!(!row.spare, "端子1aは予備にならない");
    }

    /// Decreasing levels is refused when the only thing sitting on a vanishing level's pin is a net label (no wire at all), the same coordinate-coincidence rule the netlist uses.
    /// 消える段のピンに載っているのがネットラベルだけ (配線は1本も無い) のときも、ネットリストと同じ座標一致の規則で段を減らす操作は拒否される。
    #[test]
    fn decreasing_levels_is_refused_when_a_net_label_sits_on_a_vanishing_pin() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(107.5, 42.5),
            name: "N-P1".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        engine.execute(Command::AddEntity { sheet_id, entity: label }).unwrap();
        let before = format!("{:?}", engine.project().sheet(sheet_id).unwrap().entities.get(&id));
        let err = engine
            .execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 })
            .expect_err("段bのピンにネットラベルが載っているので拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        let after = format!("{:?}", engine.project().sheet(sheet_id).unwrap().entities.get(&id));
        assert_eq!(after, before, "図面は一切変わらない");
    }

    /// Going from 3 levels to 2 is refused while a jumper still names a level-c terminal, and allowed once it is gone - then only level c's labels are dropped and the remaining jumper is kept.
    /// 3段から2段へ減らす操作は、段cの端子を指すジャンパが残っている間は拒否され、外せば通る (そのとき落ちるのは段cのラベルだけで、残ったジャンパはそのまま)。
    #[test]
    fn decreasing_three_levels_to_two_is_refused_only_while_level_c_is_referenced() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_3l");
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "1a-2a,1b-1c")).unwrap();
        let err = engine
            .execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 })
            .expect_err("段cを指すジャンパが残っているので拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("1a-2a,1b-1c"));

        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "1a-2a")).unwrap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_4p_2l");
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("11a,11b,12a,12b,13a,13b,14a,14b"),
            "段cのラベルだけが落ちる"
        );
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("11a-12a"), "残ったジャンパは採番に追従したまま");
    }

    /// Increasing levels rewrites the terminal label of an accessory spec the same way it rewrites jumpers, so an accessory pinned to terminal 1 follows to 1a; the kind and part number are left byte for byte.
    /// 段を増やすと、付属品指定の端子番号もジャンパと同じように書き換わる (端子1に付けた付属品は`1a`へ追従する)。種別と型番は1バイトも変わらない。
    #[test]
    fn increasing_levels_rewrites_accessory_terminal_labels() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine
            .execute(set_attr_command(
                &engine,
                sheet_id,
                id,
                "accessories",
                "1:end_bracket:TB-EB,end:end_bracket:TB-EB",
            ))
            .unwrap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(
            s.attrs.get("accessories").map(String::as_str),
            Some("1a:end_bracket:TB-EB,end:end_bracket:TB-EB"),
            "末尾指定の`end`は書き換えない"
        );
    }

    /// A terminal_numbers value that is present but invalid (its item count does not match the pin count) survives a level change untouched and comes back byte for byte after undo; the command never deletes a key it cannot restore.
    /// `terminal_numbers`キーがあるのに値が無効 (個数がピン数と合わない) なとき、その値は段数変更でも書き換わらず、undoで1バイトも変わらず戻る (コマンドは自分で戻せないキーを消さない)。
    #[test]
    fn a_present_but_invalid_terminal_numbers_value_survives_a_level_change() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine.execute(set_attr_command(&engine, sheet_id, id, "terminal_numbers", "1,2")).unwrap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("1,2"),
            "無効な値でも消さず・書き換えず残す"
        );
        engine.undo().unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id).as_deref(), Some("1,2"));
    }

    /// A level change whose relabelled bases would collide (one pole's level-a label ends in level a's own letter and strips to the same base as another pole's level-a label that never had a letter to strip) is refused before anything is written, instead of silently storing a `terminal_numbers` value with duplicate labels.
    /// 段数変更で土台の取り違えにより重複が起きる指定 (一方の極の段aラベルは段aの記号で終わって剥がされ、もう一方の極の段aラベルはもともと記号を持たず剥がされない、その結果同じ土台になる指定) は、何も書き込む前に拒否される (重複したラベルを持つterminal_numbersを黙って保存しない)。
    #[test]
    fn a_level_change_that_would_produce_duplicate_labels_is_refused_without_writing_anything() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_2p_2l");
        // 極1の段aは"11a"(段aの記号で終わるので土台"11"に剥がれる)、極2の段aはもともと"11"
        // (記号を持たないので剥がれない、土台はやはり"11") -> 土台が衝突する
        engine
            .execute(set_attr_command(&engine, sheet_id, id, "terminal_numbers", "11a,11b,11,XX"))
            .unwrap();
        let before = terminal_numbers_attr(&engine, sheet_id, id);
        assert!(engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 3 }).is_err());
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), before, "図面は一切変わらない");
    }

    /// Undoing a level change restores the previous symbol_id and the instance position together, in one undo step, so the terminals land back on their original coordinates.
    /// 段数変更のundoは、変更前のsymbol_idと配置座標を**1回のundoでそろって**戻すので、端子は元の座標へ帰る。
    #[test]
    fn undoing_a_level_change_restores_the_symbol_id_and_the_position_together() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let before_at = match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Symbol(s)) => s.at,
            other => panic!("シンボルではない: {other:?}"),
        };
        let before_pins = terminal_pin_points(&engine, sheet_id, id, "1");
        let depth = engine.undo_depth();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        assert_eq!(engine.undo_depth(), depth + 1, "段数変更はundo1段だけ積む");
        engine.undo().unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_4p");
        assert_eq!(s.at, before_at, "配置座標も一緒に戻る");
        assert_eq!(terminal_pin_points(&engine, sheet_id, id, "1"), before_pins);
    }

    /// Asking for a level count outside 1-3 is refused without touching the drawing.
    /// 1〜3の範囲外の段数指定は、図面を変えずに拒否される。
    #[test]
    fn setting_levels_outside_one_to_three_is_refused() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        assert!(engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 0 }).is_err());
        assert!(engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 4 }).is_err());
    }

    /// Changing the level count of a symbol that is not a terminal block is refused, the same gate RenumberTerminals/SetTerminalNumbers already use.
    /// 端子台以外のシンボルの段数変更は拒否される (RenumberTerminals/SetTerminalNumbersと同じ門)。
    #[test]
    fn setting_levels_on_a_symbol_that_is_not_a_terminal_block_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let entity = place("resistor");
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        assert!(engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).is_err());
    }

    /// A symbol_id spelled with the "_1l" one-level alias is refused when placed on the drawing: a single-level terminal block has exactly one valid spelling of its symbol_id.
    /// `_1l`という段数1の別名で綴ったsymbol_idは配置時に拒否される: 単段端子台のsymbol_idの綴りは1通りだけが有効。
    #[test]
    fn a_one_level_alias_symbol_id_is_refused_when_placed() {
        let (mut engine, sheet_id) = test_engine();
        let err = engine
            .execute(Command::AddEntity { sheet_id, entity: place("terminal_block_8p_1l") })
            .expect_err("`_1l`別名は未知のシンボルとして拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
    }

    // --- InsertSpareTerminals (Task 4: 予備端子の挿入) ---

    /// Growing a terminal block's pole count (as inserting a spare does) never moves an existing pin's sheet coordinates — the instance is shifted the opposite way to compensate — so no wire that was attached to it comes loose.
    /// 端子台の極数を増やしても (予備の挿入がそうする)、既存ピンの用紙上の座標は動かない — インスタンスが逆向きにずれて打ち消すため — ので、繋がっていた配線は外れない。
    #[test]
    fn inserting_a_spare_terminal_keeps_every_existing_pins_coordinates() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        let before: Vec<Vec<Point>> =
            (1..=8).map(|n| terminal_pin_points(&engine, sheet_id, id, &n.to_string())).collect();
        engine
            .execute(Command::InsertSpareTerminals { sheet_id, entity_id: id, after: None, count: 1, renumber_following: true })
            .unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_9p");
        for (n, points) in (1..=8).zip(before) {
            assert_eq!(
                terminal_pin_points(&engine, sheet_id, id, &n.to_string()),
                points,
                "端子{n}の座標が動いた"
            );
        }
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None, "末尾挿入は既定の番号列と同じ");
    }

    /// Inserting a spare after a chosen terminal writes the renumbered label sequence and rewrites the jumper spec that used the labels which moved, so the jumper still names the same physical pair of terminals.
    /// 指定した端子の後ろに予備を挿入すると、繰り下がった番号列が書き込まれ、動いたラベルを使っていたジャンパ指定も書き換わるので、ジャンパは同じ物理的な端子の組を指したままになる。
    #[test]
    fn inserting_a_spare_after_a_terminal_renumbers_labels_and_follows_the_jumper() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "4-5")).unwrap();
        engine
            .execute(Command::InsertSpareTerminals {
                sheet_id,
                entity_id: id,
                after: Some("3".to_string()),
                count: 1,
                renumber_following: true,
            })
            .unwrap();
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("1,2,3,5,6,7,8,9,4")
        );
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("5-6"), "4→5・5→6に追従");
    }

    /// 端子台1台の属性 (`attrs`) の写し。
    fn terminal_attrs(engine: &Engine, sheet_id: SheetId, id: EntityId) -> std::collections::BTreeMap<String, String> {
        match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Symbol(s)) => s.attrs.clone(),
            other => panic!("シンボルではない: {other:?}"),
        }
    }

    /// 4極の端子台に、端子2の前の付属品・末尾の付属品・端子3の内外スワップを指定したエンジン。
    fn terminal_engine_with_accessory_and_swap() -> (Engine, SheetId, EntityId) {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        for (key, value) in [("accessories", "2:partition:SAMPLE-PT,end:end_bracket:SAMPLE-EB"), ("swapped", "3")] {
            let cmd = set_attr_command(&engine, sheet_id, id, key, value);
            engine.execute(cmd).unwrap();
        }
        (engine, sheet_id, id)
    }

    /// After renumbering a terminal block, each accessory stays in front of the same terminal and each swapped terminal stays swapped.
    /// 端子番号を振り直した後も、付属品は同じ端子の前に残り、内外を入れ替えた端子は入れ替わったままになる。
    #[test]
    fn renumbering_terminals_keeps_accessories_and_swaps_on_the_same_terminals() {
        let (mut engine, sheet_id, id) = terminal_engine_with_accessory_and_swap();
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        let attrs = terminal_attrs(&engine, sheet_id, id);
        assert_eq!(attrs["accessories"], "12:partition:SAMPLE-PT,end:end_bracket:SAMPLE-EB");
        assert_eq!(attrs["swapped"], "13");
    }

    /// Typing new terminal numbers in a different order moves each accessory and swap with its terminal.
    /// 端子番号を並べ替えて直接指定すると、付属品と内外スワップは元の端子について移る。
    #[test]
    fn setting_terminal_numbers_moves_accessories_and_swaps_with_their_terminals() {
        let (mut engine, sheet_id, id) = terminal_engine_with_accessory_and_swap();
        let numbers = Some(["4", "3", "2", "1"].map(String::from).to_vec());
        engine.execute(Command::SetTerminalNumbers { sheet_id, entity_id: id, numbers }).unwrap();
        let attrs = terminal_attrs(&engine, sheet_id, id);
        assert_eq!(attrs["accessories"], "3:partition:SAMPLE-PT,end:end_bracket:SAMPLE-EB");
        assert_eq!(attrs["swapped"], "2");
    }

    /// One undo after renumbering terminals restores the numbers, accessories and swaps exactly, even entries that named a terminal the block did not have.
    /// 端子番号の振り直しは1回のundoで、番号・付属品・内外スワップがそのまま元に戻る (端子台に無い番号を指していた項目も含む)。
    #[test]
    fn undo_of_a_terminal_renumbering_restores_accessories_and_swaps_exactly() {
        let (mut engine, sheet_id, id) = terminal_engine_with_accessory_and_swap();
        let cmd = set_attr_command(&engine, sheet_id, id, "swapped", "3,11");
        engine.execute(cmd).unwrap();
        let before = terminal_attrs(&engine, sheet_id, id);
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        let after = terminal_attrs(&engine, sheet_id, id);
        engine.undo().unwrap();
        assert_eq!(terminal_attrs(&engine, sheet_id, id), before);
        engine.redo().unwrap();
        assert_eq!(terminal_attrs(&engine, sheet_id, id), after);
    }

    /// Inserting spare terminals keeps a swapped terminal swapped under its new number, and accessories stay on the same terminals; one undo restores both.
    /// 予備端子を挿入して番号が繰り下がっても、内外を入れ替えた端子は新しい番号で入れ替わったままになり、付属品も同じ端子に残る。1回のundoで元に戻る。
    #[test]
    fn inserting_spares_keeps_swaps_and_accessories_on_the_same_terminals() {
        let (mut engine, sheet_id, id) = terminal_engine_with_accessory_and_swap();
        let before = terminal_attrs(&engine, sheet_id, id);
        engine
            .execute(Command::InsertSpareTerminals {
                sheet_id,
                entity_id: id,
                after: Some("1".to_string()),
                count: 2,
                renumber_following: true,
            })
            .unwrap();
        let attrs = terminal_attrs(&engine, sheet_id, id);
        assert_eq!(attrs["swapped"], "5");
        assert_eq!(attrs["accessories"], "4:partition:SAMPLE-PT,end:end_bracket:SAMPLE-EB");
        engine.undo().unwrap();
        assert_eq!(terminal_attrs(&engine, sheet_id, id), before);
    }

    /// Adding a level to a terminal block keeps a swapped terminal swapped on its first level, and one undo restores it.
    /// 段を増やしても、内外を入れ替えた端子は1段目で入れ替わったままになり、1回のundoで元に戻る。
    #[test]
    fn adding_a_level_keeps_a_swapped_terminal_swapped() {
        let (mut engine, sheet_id, id) = terminal_engine_with_accessory_and_swap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        assert_eq!(terminal_attrs(&engine, sheet_id, id)["swapped"], "3a");
        engine.undo().unwrap();
        assert_eq!(terminal_attrs(&engine, sheet_id, id)["swapped"], "3");
    }

    /// 端子台1台の配置座標。
    fn block_at(engine: &Engine, sheet_id: SheetId, id: EntityId) -> crate::geometry::Point {
        match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Symbol(s)) => s.at,
            other => panic!("シンボルではない: {other:?}"),
        }
    }

    /// Taking back an agent's terminal renumbering restores the numbers but leaves the block where the user moved it afterwards.
    /// エージェントが振り直した端子番号を巻き戻しても、その後に利用者が動かした端子台の位置はそのまま残る。
    #[test]
    fn reverting_a_terminal_renumbering_keeps_a_later_move() {
        let (mut engine, sheet_id, id) = terminal_engine_with_accessory_and_swap();
        let cmd = set_attr_command(&engine, sheet_id, id, "jumpers", "1-2, abc");
        engine.execute(cmd).unwrap();
        let before = terminal_attrs(&engine, sheet_id, id);
        let start = engine.undo_depth();
        engine
            .execute_as(
                Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() },
                EditOrigin::Agent,
            )
            .unwrap();
        engine.execute(Command::MoveEntities { sheet_id, ids: vec![id], dx: 25.0, dy: 10.0 }).unwrap();
        let moved = block_at(&engine, sheet_id, id);
        engine.revert_range(start, engine.undo_depth(), EditOrigin::Agent).unwrap().unwrap();
        assert_eq!(block_at(&engine, sheet_id, id), moved);
        assert_eq!(terminal_attrs(&engine, sheet_id, id), before);
    }

    /// A jumper the user adds after an agent's renumbering stays on the same terminals when the renumbering is taken back.
    /// エージェントの振り直しの後に利用者が付けたジャンパは、振り直しを巻き戻しても同じ端子に残る。
    #[test]
    fn reverting_a_terminal_renumbering_keeps_a_later_jumper_on_its_terminals() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let start = engine.undo_depth();
        engine
            .execute_as(
                Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() },
                EditOrigin::Agent,
            )
            .unwrap();
        let cmd = set_attr_command(&engine, sheet_id, id, "jumpers", "11-12");
        engine.execute(cmd).unwrap();
        engine.revert_range(start, engine.undo_depth(), EditOrigin::Agent).unwrap().unwrap();
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("1-2"));
    }

    /// Taking back an agent's renumbering is refused, and changes nothing, once the user has added terminals to the block.
    /// エージェントの振り直しの後に利用者が端子を増やしていると、振り直しの巻き戻しは拒否され、図面は変わらない。
    #[test]
    fn reverting_a_renumbering_is_refused_after_terminals_were_added() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let start = engine.undo_depth();
        engine
            .execute_as(
                Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() },
                EditOrigin::Agent,
            )
            .unwrap();
        engine
            .execute(Command::InsertSpareTerminals { sheet_id, entity_id: id, after: None, count: 1, renumber_following: true })
            .unwrap();
        let before = serde_json::to_value(engine.project()).unwrap();
        let end = engine.undo_depth();
        assert!(matches!(engine.revert_range(start, end, EditOrigin::Agent), Err(CoreError::RevertConflict(_))));
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    }

    /// The command that takes a renumbering back can be written as JSON and read again, and an attribute that was not there stays absent.
    /// 端子番号の変更を元に戻すコマンドはJSONで書いて読み直せる。元の端子台に無かった属性は、戻した後も無いままになる。
    #[test]
    fn the_terminal_restore_command_is_plain_json() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let state = |engine: &Engine| match &engine.project().sheet(sheet_id).unwrap().entities[&id] {
            Entity::Symbol(s) => TerminalBlockState::of(s),
            other => panic!("シンボルではない: {other:?}"),
        };
        let old = state(&engine);
        engine
            .execute(Command::RenumberTerminals { sheet_id, entity_id: id, start: 11, step: 1, prefix: String::new() })
            .unwrap();
        let cmd = Command::RestoreTerminalAttrs { sheet_id, entity_id: id, left: state(&engine), old: old.clone() };
        let json = serde_json::to_value(&cmd).unwrap();
        assert_eq!(json["type"], "restore_terminal_attrs");
        engine.execute(serde_json::from_value(json).unwrap()).unwrap();
        assert_eq!(state(&engine), old);
        assert!(terminal_attrs(&engine, sheet_id, id).is_empty());
    }

    /// Decreasing levels is refused while a terminal of the level that would vanish has its inside and outside swapped.
    /// 消える段の端子に内外の入れ替えが残っていると、段を減らす操作は拒否される。
    #[test]
    fn decreasing_levels_is_refused_when_a_swap_names_a_vanishing_level() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine.execute(set_attr_command(&engine, sheet_id, id, "swapped", "3b,1a")).unwrap();
        let err = engine
            .execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 1 })
            .expect_err("段bの内外の入れ替えが残っているので拒否される");
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err:?}");
        assert_eq!(terminal_attrs(&engine, sheet_id, id)["swapped"], "3b,1a", "図面は一切変わらない");
    }

    /// Undoing a level change restores swaps, jumpers and accessories exactly, even entries that named a terminal the block did not have.
    /// 段数の変更を元に戻すと、内外の入れ替え・ジャンパ・付属品が、端子台に無い番号を指していた項目も含めてそのまま戻る。
    #[test]
    fn undoing_a_level_change_restores_unknown_labels_exactly() {
        for (swapped, jumpers, accessories) in [
            ("3,1a", "1-2, 1a-9", "1a:partition:SAMPLE-PT"),
            ("3,1b", "1b-2b", "2b:partition:SAMPLE-PT"),
        ] {
            let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
            for (key, value) in [("swapped", swapped), ("jumpers", jumpers), ("accessories", accessories)] {
                let cmd = set_attr_command(&engine, sheet_id, id, key, value);
                engine.execute(cmd).unwrap();
            }
            let before = terminal_attrs(&engine, sheet_id, id);
            engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
            let after = terminal_attrs(&engine, sheet_id, id);
            engine.undo().unwrap();
            assert_eq!(terminal_attrs(&engine, sheet_id, id), before);
            engine.redo().unwrap();
            assert_eq!(terminal_attrs(&engine, sheet_id, id), after);
        }
    }

    /// Taking back an agent's level change leaves the block where the user moved it afterwards, and is refused while a wire the user added sits on the level that would vanish.
    /// エージェントの段数変更を巻き戻しても、後から動かした端子台の位置は残る。消える段に利用者が配線をつないでいる間は、巻き戻しは拒否される。
    #[test]
    fn reverting_a_level_change_keeps_later_edits() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        let pin = terminal_pin_points(&engine, sheet_id, id, "1");
        let start = engine.undo_depth();
        engine
            .execute_as(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }, EditOrigin::Agent)
            .unwrap();
        engine.execute(Command::MoveEntities { sheet_id, ids: vec![id], dx: 25.0, dy: 10.0 }).unwrap();
        let end = engine.undo_depth();
        let b = terminal_pin_points(&engine, sheet_id, id, "1b")[0];
        let wire = add_wire(sheet_id, &mut engine, (b.x, b.y), (b.x, b.y - 60.0));
        assert!(matches!(engine.revert_range(start, end, EditOrigin::Agent), Err(CoreError::RevertConflict(_))));
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![wire] }).unwrap();
        engine.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();
        let moved: Vec<_> = pin.iter().map(|p| p.translated(25.0, 10.0)).collect();
        assert_eq!(terminal_pin_points(&engine, sheet_id, id, "1"), moved);
    }

    /// 線番の無い配線に確定の印が付いた図面 (手で書き換えたファイルなど) と、その配線のid。
    fn engine_with_stray_mark() -> (Engine, SheetId, EntityId) {
        let mut project = Project::new("t");
        let sheet_id = project.sheets[0].id;
        let Entity::Wire(mut w) = sample_wire() else { unreachable!() };
        (w.net, w.net_fixed) = (None, true);
        let id = w.id;
        project.sheets[0].entities.insert(id, Entity::Wire(w));
        (Engine::new(project), sheet_id, id)
    }

    /// A number edit can be undone even when the wire had a fixed mark without a number before.
    /// 線番の無い配線に確定の印だけが付いていた図面でも、線番の変更は元に戻せる。
    #[test]
    fn a_number_edit_on_a_wire_with_a_stray_mark_can_be_undone() {
        let (mut engine, sheet_id, id) = engine_with_stray_mark();
        let numbers = vec![WireNumber { wire_id: id, number: Some("7".into()), fixed: None }];
        engine.execute(Command::SetWireNumbers { sheet_id, numbers }).unwrap();
        engine.undo().unwrap().unwrap();
        assert!(matches!(&engine.project().sheet(sheet_id).unwrap().entities[&id], Entity::Wire(w) if w.net.is_none()));
    }

    /// When one command changes the same wire's number twice, one undo brings back the number from before the command.
    /// 1つのコマンドで同じ配線の線番を2回変えても、1回のundoでコマンドの前の線番に戻る。
    #[test]
    fn undo_restores_the_first_number_when_a_wire_is_listed_twice() {
        let (mut engine, sheet_id) = test_engine();
        let entity = sample_wire();
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        let number = |n: &str, fixed| WireNumber { wire_id: id, number: Some(n.into()), fixed };
        engine.execute(Command::SetWireNumbers { sheet_id, numbers: vec![number("1", Some(true))] }).unwrap();
        let state = |engine: &Engine| match &engine.project().sheet(sheet_id).unwrap().entities[&id] {
            Entity::Wire(w) => (w.net.clone(), w.net_fixed),
            other => panic!("配線ではない: {other:?}"),
        };
        let numbers = vec![number("2", Some(false)), number("3", None)];
        engine.execute(Command::SetWireNumbers { sheet_id, numbers }).unwrap();
        assert_eq!(state(&engine), (Some("3".to_string()), false));
        engine.undo().unwrap();
        assert_eq!(state(&engine), (Some("1".to_string()), true));
        engine.redo().unwrap();
        assert_eq!(state(&engine), (Some("3".to_string()), false));
    }

    /// Duplicating a sheet drops the fixed marks together with the wire numbers.
    /// シートを複製すると、線番と一緒に確定の印も外れる。
    #[test]
    fn duplicated_wires_lose_their_fixed_marks() {
        let (mut engine, sheet_id) = test_engine();
        let entity: Entity = serde_json::from_value(serde_json::json!({
            "kind": "wire", "id": Uuid::new_v4(), "points": [{"x": 0.0, "y": 10.0}, {"x": 20.0, "y": 10.0}],
            "net": "101", "net_fixed": true
        }))
        .unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        let copy = duplicate(&mut engine, sheet_id, None);
        assert!(copy.entities.values().all(|e| matches!(e, Entity::Wire(w) if w.net.is_none() && !w.net_fixed)));
    }

    /// A wire without a wire number never keeps a fixed mark, whether it is added or changed that way.
    /// 線番の無い配線は、追加や変更で確定の印を指定しても印が付かない。
    #[test]
    fn a_wire_without_a_number_never_keeps_a_fixed_mark() {
        let (mut engine, sheet_id) = test_engine();
        let id = Uuid::new_v4();
        let wire = |net: Option<&str>| -> Entity {
            serde_json::from_value(serde_json::json!({
                "kind": "wire", "id": id, "points": [{"x": 0.0, "y": 10.0}, {"x": 20.0, "y": 10.0}],
                "net": net, "net_fixed": true
            }))
            .unwrap()
        };
        let marked = |engine: &Engine| {
            matches!(&engine.project().sheet(sheet_id).unwrap().entities[&id], Entity::Wire(w) if w.net_fixed)
        };
        engine.execute(Command::AddEntity { sheet_id, entity: wire(None) }).unwrap();
        assert!(!marked(&engine));
        engine.execute(Command::UpdateEntity { sheet_id, entity: wire(Some("7")) }).unwrap();
        assert!(marked(&engine));
        engine.execute(Command::UpdateEntity { sheet_id, entity: wire(Some("  ")) }).unwrap();
        assert!(!marked(&engine));
    }

    /// A count of zero is refused without touching the drawing.
    /// 0個の指定は、図面を変えずに拒否される。
    #[test]
    fn inserting_zero_spares_is_refused_without_touching_the_drawing() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        assert!(engine
            .execute(Command::InsertSpareTerminals { sheet_id, entity_id: id, after: None, count: 0, renumber_following: true })
            .is_err());
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_8p");
    }

    /// Naming a terminal the block does not have as the insertion point is refused.
    /// 端子台に無い端子番号を挿入位置に指定すると拒否される。
    #[test]
    fn inserting_after_an_unknown_terminal_is_refused() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        assert!(engine
            .execute(Command::InsertSpareTerminals {
                sheet_id,
                entity_id: id,
                after: Some("99".to_string()),
                count: 1,
                renumber_following: true,
            })
            .is_err());
    }

    /// Inserting past the dynamic symbol family's pole cap is refused.
    /// 動的シンボルの極数上限を超える挿入は拒否される。
    #[test]
    fn inserting_past_the_pole_cap_is_refused() {
        let (mut engine, sheet_id, id) =
            terminal_engine(&format!("terminal_block_{}p", crate::symbol::DYNAMIC_PIN_MAX));
        assert!(engine
            .execute(Command::InsertSpareTerminals { sheet_id, entity_id: id, after: None, count: 1, renumber_following: true })
            .is_err());
    }

    /// Inserting a spare into a symbol that is not a terminal block is refused, the same gate the other terminal commands already use.
    /// 端子台以外のシンボルへの予備挿入は拒否される (他の端子台系コマンドと同じ門)。
    #[test]
    fn inserting_a_spare_on_a_symbol_that_is_not_a_terminal_block_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let entity = place("resistor");
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        assert!(engine
            .execute(Command::InsertSpareTerminals { sheet_id, entity_id: id, after: None, count: 1, renumber_following: true })
            .is_err());
    }

    /// Undoing an inserted spare restores the symbol_id, the terminal numbers and the position together in one step.
    /// 挿入した予備をundoすると、symbol_id・端子番号・位置がまとめて1回で元に戻る。
    #[test]
    fn undoing_an_inserted_spare_restores_symbol_id_numbers_and_position_together() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        let before_at = match engine.project().sheet(sheet_id).unwrap().entities.get(&id) {
            Some(Entity::Symbol(s)) => s.at,
            other => panic!("シンボルではない: {other:?}"),
        };
        let before_pins = terminal_pin_points(&engine, sheet_id, id, "1");
        let depth = engine.undo_depth();
        engine
            .execute(Command::InsertSpareTerminals {
                sheet_id,
                entity_id: id,
                after: Some("3".to_string()),
                count: 1,
                renumber_following: true,
            })
            .unwrap();
        assert_eq!(engine.undo_depth(), depth + 1, "予備挿入はundo1段だけ積む");
        engine.undo().unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_8p");
        assert_eq!(s.at, before_at, "配置座標も一緒に戻る");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
        assert_eq!(terminal_pin_points(&engine, sheet_id, id, "1"), before_pins);
    }

    /// A multi-level block's inserted spare pole adds one terminal per level ("9a","9b" for a 2-level block).
    /// 多段端子台への予備挿入は、1極につき段数ぶんの端子が増える (2段なら"9a","9b")。
    #[test]
    fn inserting_a_spare_on_a_multilevel_block_adds_one_terminal_per_level() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p_2l");
        engine
            .execute(Command::InsertSpareTerminals { sheet_id, entity_id: id, after: None, count: 1, renumber_following: true })
            .unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_5p_2l");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None, "末尾挿入は既定と同じ並び");
    }

    /// The insertion command's JSON with `after` omitted (the minimal form MCP/the Link API/the CLI can send) is accepted as an append at the end.
    /// `after`を省略した挿入コマンドのJSON (MCP/Link API/CLIが送れる最小形) は、末尾挿入として通る。
    #[test]
    fn the_insert_spare_terminals_command_accepts_after_omitted() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        let json = format!(r#"{{"type":"insert_spare_terminals","sheet_id":"{sheet_id}","entity_id":"{id}","count":1}}"#);
        let command: Command = serde_json::from_str(&json).unwrap();
        engine.execute(command).unwrap();
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id) else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_9p", "afterを省略すると末尾挿入");
    }

    /// Inserting a second spare into a block that already has one works, both at the end and after any terminal, because the command counts the insertion point in the order the chart shows rather than the physical pin order.
    /// 予備を入れた端子台へもう1つ予備を挿入する操作は、末尾でもどの端子の後ろでも通る。挿入位置を物理的なピン順ではなくチャートに出る順で数えるため。
    #[test]
    fn inserting_a_second_spare_into_the_same_block_succeeds() {
        for after in [None, Some("4".to_string()), Some("5".to_string()), Some("9".to_string())] {
            let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
            engine
                .execute(Command::InsertSpareTerminals {
                    sheet_id,
                    entity_id: id,
                    after: Some("3".to_string()),
                    count: 1,
                    renumber_following: true,
                })
                .expect("1回目");
            engine
                .execute(Command::InsertSpareTerminals {
                    sheet_id,
                    entity_id: id,
                    after: after.clone(),
                    count: 1,
                    renumber_following: true,
                })
                .unwrap_or_else(|e| panic!("after={after:?} の2回目が拒否された: {e}"));
            let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id)
            else {
                panic!()
            };
            assert_eq!(s.symbol_id, "terminal_block_10p", "after={after:?}");
            let chart = crate::terminal_chart::terminal_chart(
                engine.project().sheet(sheet_id).unwrap(),
                id,
            )
            .expect("chart");
            let shown: Vec<&str> = chart.rows.iter().map(|r| r.terminal.as_str()).collect();
            assert_eq!(
                shown,
                ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"],
                "after={after:?}: チャートは1〜10の連番で出る"
            );
        }
    }

    /// Inserting a spare into a block renumbered with a prefix keeps the prefix on every label and does not panic (the prefixed labels are not readable as plain pole numbers, which used to overflow the numbering arithmetic).
    /// 接頭辞を付けて採番した端子台への予備挿入は、どのラベルも接頭辞を保ったまま通り、パニックしない (接頭辞付きのラベルは素の極番号として読めず、以前は番号の計算が桁溢れしていた)。
    #[test]
    fn inserting_a_spare_into_a_prefixed_block_keeps_the_prefix() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_8p");
        engine
            .execute(Command::RenumberTerminals {
                sheet_id,
                entity_id: id,
                start: 1,
                step: 1,
                prefix: "A".to_string(),
            })
            .unwrap();
        engine
            .execute(Command::InsertSpareTerminals {
                sheet_id,
                entity_id: id,
                after: Some("A3".to_string()),
                count: 1,
                renumber_following: true,
            })
            .expect("接頭辞付きでも挿入できる");
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("A1,A2,A3,A5,A6,A7,A8,A9,A4")
        );
    }

    /// The "leave the spare with a vacant number" mode writes the spare into the vacant number and leaves every following terminal's number (and so every jumper naming them) untouched.
    /// 「予備を空き番号のまま残す」扱いは、予備を空き番号に入れ、後ろの端子の番号 (とそれを指すジャンパ) を一切変えない。
    #[test]
    fn inserting_a_spare_without_renumbering_leaves_the_following_numbers_alone() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        engine
            .execute(Command::SetTerminalNumbers {
                sheet_id,
                entity_id: id,
                numbers: Some(vec!["1".into(), "2".into(), "3".into(), "5".into()]),
            })
            .unwrap();
        engine.execute(set_attr_command(&engine, sheet_id, id, "jumpers", "3-5")).unwrap();
        engine
            .execute(Command::InsertSpareTerminals {
                sheet_id,
                entity_id: id,
                after: Some("3".to_string()),
                count: 1,
                renumber_following: false,
            })
            .expect("空き番号4へ挿入できる");
        assert_eq!(
            terminal_numbers_attr(&engine, sheet_id, id).as_deref(),
            Some("1,2,3,5,4"),
            "5は繰り下がらず、空いていた4が予備になる"
        );
        assert_eq!(jumpers_attr(&engine, sheet_id, id).as_deref(), Some("3-5"), "ジャンパも変わらない");
    }

    /// In the "leave the numbers alone" mode an insertion whose spare number is already taken is refused without touching the drawing.
    /// 「空き番号のまま残す」扱いで予備の番号が既に使われている挿入は、図面を変えずに拒否される。
    #[test]
    fn inserting_a_spare_without_renumbering_is_refused_when_the_number_is_taken() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        assert!(engine
            .execute(Command::InsertSpareTerminals {
                sheet_id,
                entity_id: id,
                after: Some("1".to_string()),
                count: 1,
                renumber_following: false,
            })
            .is_err());
        let Some(Entity::Symbol(s)) = engine.project().sheet(sheet_id).unwrap().entities.get(&id)
        else {
            panic!()
        };
        assert_eq!(s.symbol_id, "terminal_block_4p", "図面は変わらない");
        assert_eq!(terminal_numbers_attr(&engine, sheet_id, id), None);
    }

    /// Inserting a spare keeps every existing terminal at exactly the same coordinates on the sheet whatever the block's rotation or mirroring, so nothing drawn onto those terminals has to move.
    /// 予備を挿入しても既存の端子の用紙上の座標は1mmも動かない (端子台の回転・反転にかかわらず) ので、その端子に描かれていたものは動かさずに済む。
    #[test]
    fn inserting_a_spare_keeps_pin_coordinates_at_every_rotation_and_mirroring() {
        for (rotation, mirror) in [(0u16, false), (90, false), (0, true), (90, true)] {
            let (mut engine, sheet_id, id) =
                terminal_engine_turned("terminal_block_8p", rotation, mirror);
            let before: Vec<Vec<Point>> =
                (1..=8).map(|n| terminal_pin_points(&engine, sheet_id, id, &n.to_string())).collect();
            engine
                .execute(Command::InsertSpareTerminals {
                    sheet_id,
                    entity_id: id,
                    after: Some("3".to_string()),
                    count: 1,
                    renumber_following: true,
                })
                .unwrap();
            // 3の後ろに挿入したので4以降の番号は繰り下がっている (端子nは挿入後 n<=3 ならn、そうでなければn+1)
            for (n, points) in (1..=8).zip(before) {
                let label = if n <= 3 { n } else { n + 1 };
                assert_eq!(
                    terminal_pin_points(&engine, sheet_id, id, &label.to_string()),
                    points,
                    "rot={rotation} mirror={mirror}: 端子{n} (挿入後{label}) の座標が動いた"
                );
            }
        }
    }

    /// Changing a sheet's paper size and orientation (G15) keeps every existing entity at its original coordinates; nothing is moved or deleted.
    /// シートの用紙サイズ・向きを変えても (G15)、既存のエンティティは元の座標のまま動かず、消えもしない。
    #[test]
    fn changing_sheet_paper_keeps_entity_coordinates() {
        let (mut engine, sheet_id) = test_engine();
        let entity = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "R1".into(),
            value: "10k".into(),
            attrs: Default::default(),
        });
        let id = entity.id();
        engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        engine
            .execute(Command::SetSheetPaper {
                sheet_id,
                size: PaperSize::A4,
                orientation: Orientation::Portrait,
                scale: None,
            })
            .unwrap();
        let sheet = &engine.project().sheets[0];
        assert_eq!(sheet.size, PaperSize::A4);
        assert_eq!(sheet.orientation, Orientation::Portrait);
        let Entity::Symbol(s) = &sheet.entities[&id] else {
            panic!("シンボルであること")
        };
        assert_eq!(s.at, Point::new(100.0, 50.0), "座標は変わらない");
    }

    /// Undoing a paper size change restores both the previous size and orientation.
    /// 用紙サイズの変更をundoすると、サイズと向きの両方が元へ戻る。
    #[test]
    fn undoing_a_paper_change_restores_size_and_orientation() {
        let (mut engine, sheet_id) = test_engine();
        assert_eq!(engine.project().sheets[0].size, PaperSize::A3);
        assert_eq!(engine.project().sheets[0].orientation, Orientation::Landscape);
        engine
            .execute(Command::SetSheetPaper {
                sheet_id,
                size: PaperSize::A4,
                orientation: Orientation::Portrait,
                scale: None,
            })
            .unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].size, PaperSize::A3);
        assert_eq!(engine.project().sheets[0].orientation, Orientation::Landscape);
    }

    /// Changing the paper leaves the sheet's own zone division alone: a sheet divided into its own number of zones keeps that division.
    /// 用紙を変えてもシート独自のゾーン分割はそのまま: 独自の分割数を持つシートはその分割を保つ。
    #[test]
    fn changing_paper_keeps_the_sheets_own_zone_division() {
        let mut project = Project::new("t");
        project.sheets[0].zone_cols = 8;
        project.sheets[0].zone_rows = 5;
        let sheet_id = project.sheets[0].id;
        let mut engine = Engine::new(project);
        engine
            .execute(Command::SetSheetPaper {
                sheet_id,
                size: PaperSize::A4,
                orientation: Orientation::Portrait,
                scale: None,
            })
            .unwrap();
        assert_eq!(engine.project().sheets[0].zone_cols, 8);
        assert_eq!(engine.project().sheets[0].zone_rows, 5);
    }

    /// Undoing a paper change puts the sheet back exactly as it was, so a cross-reference zone address computed on it points at the same zone as before.
    /// 用紙変更をundoするとシートは元どおりになるので、そこで求めたクロスリファレンスのゾーン住所も変更前と同じゾーンを指す。
    #[test]
    fn undoing_a_paper_change_restores_the_zone_addresses() {
        let mut project = Project::new("t");
        project.sheets[0].zone_cols = 8;
        project.sheets[0].zone_rows = 5;
        let sheet_id = project.sheets[0].id;
        let mut engine = Engine::new(project);
        let at = Point::new(200.0, 120.0);
        let before = crate::xref::zone_at(&engine.project().sheets[0], at);
        engine
            .execute(Command::SetSheetPaper {
                sheet_id,
                size: PaperSize::A4,
                orientation: Orientation::Portrait,
                scale: None,
            })
            .unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(crate::xref::zone_at(&engine.project().sheets[0], at), before);
    }

    /// A paper size change on a sheet that does not exist is refused.
    /// 存在しないシートの用紙変更は断られる。
    #[test]
    fn changing_paper_on_an_unknown_sheet_is_refused() {
        let (mut engine, _sheet_id) = test_engine();
        let missing = Uuid::new_v4();
        assert!(engine
            .execute(Command::SetSheetPaper {
                sheet_id: missing,
                size: PaperSize::A4,
                orientation: Orientation::Portrait,
                scale: None,
            })
            .is_err());
    }

    /// `set_project_meta` sets the project name and number in one command, leaving every sheet's title block untouched when those fields are omitted.
    /// `set_project_meta`はプロジェクト名と番号を1コマンドで設定し、その欄を省略すれば全シートの表題欄には触れない。
    #[test]
    fn set_project_meta_sets_name_and_number() {
        let (mut engine, sheet_id) = test_engine();
        let before_company = engine.project().sheets[0].title_block.company.clone();
        engine
            .execute(Command::SetProjectMeta {
                name: Some("まだけ制御盤".into()),
                no: Some(Some("MDK-2026-001".into())),
                company: None,
                drawing_no: None,
                title: None,
            })
            .unwrap();
        assert_eq!(engine.project().name, "まだけ制御盤");
        assert_eq!(engine.project().no.as_deref(), Some("MDK-2026-001"));
        assert_eq!(
            engine.project().sheets[0].title_block.company,
            before_company,
            "表題欄は変わらない"
        );
        let _ = sheet_id;
    }

    /// `set_project_meta` writes the title-block fields (company, drawing number, title) to every sheet in the project with one undoable command.
    /// `set_project_meta`は表題欄の欄(会社名・図番・表題)をプロジェクトの全シートへ1つのundo可能なコマンドで書き込む。
    #[test]
    fn set_project_meta_writes_title_block_to_every_sheet() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let mut engine = Engine::new(project);
        engine
            .execute(Command::SetProjectMeta {
                name: None,
                no: None,
                company: Some("まだけ電機".into()),
                drawing_no: Some("MDK-100".into()),
                title: Some("主回路".into()),
            })
            .unwrap();
        for sheet in &engine.project().sheets {
            assert_eq!(sheet.title_block.company, "まだけ電機");
            assert_eq!(sheet.title_block.drawing_no, "MDK-100");
            assert_eq!(sheet.title_block.title, "主回路");
        }
    }

    /// Undoing `set_project_meta` restores each sheet's own previous title block, even when the sheets had different values beforehand (not a single shared value).
    /// `set_project_meta`のundoは、各シートがそれぞれ異なる元の値を持っていた場合でも、シートごとの元の表題欄を正しく復元する(共通の1値には戻さない)。
    #[test]
    fn undoing_set_project_meta_restores_each_sheets_own_title_block() {
        let mut project = Project::new("t");
        project.sheets[0].title_block.company = "OLD-1".into();
        project.sheets.push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        project.sheets[1].title_block.company = "OLD-2".into();
        let mut engine = Engine::new(project);
        engine
            .execute(Command::SetProjectMeta {
                name: None,
                no: None,
                company: Some("NEW".into()),
                drawing_no: None,
                title: None,
            })
            .unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].title_block.company, "OLD-1");
        assert_eq!(engine.project().sheets[1].title_block.company, "OLD-2");
    }

    /// 図番の並びでシートを作ったプロジェクトに`set_project_meta`で図番`NEW`を書き、書いたあとの図番を返す。
    fn drawing_nos_after_setting_new(before: &[&str]) -> (Engine, Vec<String>) {
        let mut project = Project::new("t");
        for i in 1..before.len() {
            project.sheets.push(Sheet::new(&format!("S{i}"), PaperSize::A3, Orientation::Landscape));
        }
        for (sheet, no) in project.sheets.iter_mut().zip(before) {
            sheet.title_block.drawing_no = no.to_string();
        }
        let mut engine = Engine::new(project);
        engine
            .execute(serde_json::from_str(r#"{"type":"set_project_meta","drawing_no":"NEW"}"#).unwrap())
            .unwrap();
        let after = drawing_nos(&engine);
        (engine, after)
    }

    fn drawing_nos(engine: &Engine) -> Vec<String> {
        engine.project().sheets.iter().map(|s| s.title_block.drawing_no.clone()).collect()
    }

    /// Changing the drawing number changes every sheet that shared the old number.
    /// 図番を変えると、同じ図番を使っていたシートはすべて新しい図番になる。
    #[test]
    fn a_shared_drawing_number_changes_on_every_sheet() {
        let (_, after) = drawing_nos_after_setting_new(&["A-1", "A-1", "A-1"]);
        assert_eq!(after, ["NEW", "NEW", "NEW"]);
    }

    /// A project with a single sheet always takes the new drawing number.
    /// シートが1枚だけのプロジェクトは、必ず新しい図番になる。
    #[test]
    fn a_single_sheet_takes_the_new_drawing_number() {
        let (_, after) = drawing_nos_after_setting_new(&["A-1"]);
        assert_eq!(after, ["NEW"]);
    }

    /// A sheet that was given its own drawing number keeps it when the shared number changes.
    /// 独自の図番を付けたシートは、共通の図番を変えてもそのまま残る。
    #[test]
    fn a_sheet_with_its_own_drawing_number_keeps_it() {
        let (_, after) = drawing_nos_after_setting_new(&["A-1", "B-9", "A-1"]);
        assert_eq!(after, ["NEW", "B-9", "NEW"]);
    }

    /// Sheets without a drawing number receive the new one.
    /// 図番が空のシートには新しい図番が入る。
    #[test]
    fn sheets_without_a_drawing_number_receive_it() {
        let (_, after) = drawing_nos_after_setting_new(&["", "A-1", "A-1", ""]);
        assert_eq!(after, ["NEW", "NEW", "NEW", "NEW"]);
    }

    /// When every numbered sheet has a different number, only the sheets without one change.
    /// 図番がシートごとにすべて違うときは、図番が空のシートだけが変わる。
    #[test]
    fn with_all_different_drawing_numbers_only_empty_sheets_change() {
        let (_, after) = drawing_nos_after_setting_new(&["A-1", "", "B-2"]);
        assert_eq!(after, ["A-1", "NEW", "B-2"]);
    }

    /// When two numbers are used equally often, the one on the earlier sheet counts as the shared number.
    /// 2種類の図番が同じ枚数のときは、前のシートの図番を共通の図番とみなす。
    #[test]
    fn a_tie_between_drawing_numbers_follows_the_earlier_sheet() {
        let (_, after) = drawing_nos_after_setting_new(&["B-2", "A-1", "A-1", "B-2"]);
        assert_eq!(after, ["NEW", "A-1", "A-1", "NEW"]);
    }

    /// Undoing a drawing number change restores every sheet, including the empty ones.
    /// 図番の変更を元に戻すと、空だったシートも含めてすべて元の図番に戻る。
    #[test]
    fn undo_restores_the_drawing_numbers() {
        let (mut engine, _) = drawing_nos_after_setting_new(&["A-1", "", "A-1", "B-9"]);
        engine.undo().unwrap().unwrap();
        assert_eq!(drawing_nos(&engine), ["A-1", "", "A-1", "B-9"]);
    }

    /// Setting title block values that every sheet already has is not counted as an edit.
    /// どのシートもすでに同じ値の場合、表題欄の設定は編集に数えない。
    #[test]
    fn setting_the_same_title_block_values_adds_no_history() {
        let (mut engine, _) = drawing_nos_after_setting_new(&["", ""]);
        let (depth, revision) = (engine.undo_depth(), engine.revision());
        let patch = engine
            .execute(serde_json::from_str(r#"{"type":"set_project_meta","drawing_no":"NEW"}"#).unwrap())
            .unwrap();
        assert!(patch.ops.is_empty());
        assert_eq!((engine.undo_depth(), engine.revision()), (depth, revision));
    }

    /// The project number command is plain JSON, so agents, the CLI and the Link API can all send it.
    /// プロジェクト番号のコマンドは素のJSONで表現できるので、AI・CLI・Link APIのどこからでも送れる。
    #[test]
    fn set_project_meta_command_is_plain_json() {
        let (mut engine, _sheet_id) = test_engine();
        let json = r#"{"type":"set_project_meta","no":"MDK-2026-001"}"#;
        let command: Command = serde_json::from_str(json).unwrap();
        engine.execute(command).unwrap();
        assert_eq!(engine.project().no.as_deref(), Some("MDK-2026-001"));
    }

    /// Undoing the very first project number puts the project back to having no number at all, not to an empty one.
    /// 番号が無かったプロジェクトに初めて番号を付けてundoすると、空の番号ではなく「番号なし」に戻る。
    #[test]
    fn undoing_the_first_project_number_restores_the_unset_state() {
        let (mut engine, _sheet_id) = test_engine();
        assert_eq!(engine.project().no, None, "はじめは番号なし");
        engine
            .execute(Command::SetProjectMeta {
                name: None,
                no: Some(Some("MDK-2026-001".into())),
                company: None,
                drawing_no: None,
                title: None,
            })
            .unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().no, None, "空文字ではなく未設定へ戻る");
    }

    /// Sending the project number as null clears it back to unset, which is how a number set by mistake is removed.
    /// プロジェクト番号にnullを送ると未設定へ戻る(間違って付けた番号を消す手段)。
    #[test]
    fn a_null_project_number_clears_it() {
        let (mut engine, _sheet_id) = test_engine();
        engine
            .execute(serde_json::from_str(r#"{"type":"set_project_meta","no":"MDK-2026-001"}"#).unwrap())
            .unwrap();
        engine
            .execute(serde_json::from_str(r#"{"type":"set_project_meta","no":null}"#).unwrap())
            .unwrap();
        assert_eq!(engine.project().no, None);
    }

    /// Undoing a cleared project number brings the previous number back exactly as it was.
    /// 消したプロジェクト番号をundoすると、元の番号がそのまま戻る。
    #[test]
    fn undoing_a_cleared_project_number_brings_it_back() {
        let (mut engine, _sheet_id) = test_engine();
        engine
            .execute(Command::SetProjectMeta {
                name: None,
                no: Some(Some("MDK-2026-001".into())),
                company: None,
                drawing_no: None,
                title: None,
            })
            .unwrap();
        engine
            .execute(Command::SetProjectMeta {
                name: None,
                no: Some(None),
                company: None,
                drawing_no: None,
                title: None,
            })
            .unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().no.as_deref(), Some("MDK-2026-001"));
    }

    /// Leaving the project number out of the command leaves an existing number untouched, even while other fields change.
    /// コマンドからプロジェクト番号の欄を省くと、ほかの欄を変えても既にある番号はそのまま残る。
    #[test]
    fn omitting_the_project_number_leaves_it_untouched() {
        let (mut engine, _sheet_id) = test_engine();
        engine
            .execute(serde_json::from_str(r#"{"type":"set_project_meta","no":"MDK-2026-001"}"#).unwrap())
            .unwrap();
        engine
            .execute(serde_json::from_str(r#"{"type":"set_project_meta","name":"まだけ制御盤"}"#).unwrap())
            .unwrap();
        assert_eq!(engine.project().name, "まだけ制御盤");
        assert_eq!(engine.project().no.as_deref(), Some("MDK-2026-001"));
    }

    // --- FreeCAD連携 (対応付け・電線長の書き戻し) -------------------------------

    fn mech_link(entity_id: Uuid, object_name: &str) -> MechLink {
        MechLink {
            entity_id,
            fcstd_path: "/work/panel.FCStd".into(),
            object_name: object_name.into(),
            synced_at: "2026-09-27T10:00:00Z".into(),
            placement: None,
        }
    }

    /// Registering a FreeCAD link stores it under the wire id (a part: its device id), registering again replaces it, removing it takes it away, and each step undoes back to the previous list.
    /// FreeCAD対応付けを登録すると配線のid (部品はデバイスのid) をキーに保存され、再登録で置き換わり、解除で消える。各操作はundoで直前の一覧に戻る。
    #[test]
    fn mech_links_are_upserted_removed_and_undone() {
        let (mut engine, _) = test_engine();
        let id = Uuid::new_v4();
        let patch = engine.execute(Command::SetMechLink { link: mech_link(id, "Relay001") }).unwrap();
        assert!(matches!(&patch.ops[0], PatchOp::MechLinksReplaced { mech_links } if mech_links.len() == 1));
        engine.execute(Command::SetMechLink { link: mech_link(id, "Relay002") }).unwrap();
        assert_eq!(engine.project().mech_links.len(), 1);
        assert_eq!(engine.project().mech_links[0].object_name, "Relay002");
        engine.execute(Command::RemoveMechLink { entity_id: id }).unwrap();
        assert!(engine.project().mech_links.is_empty());
        engine.undo().unwrap();
        assert_eq!(engine.project().mech_links[0].object_name, "Relay002");
        engine.undo().unwrap();
        assert_eq!(engine.project().mech_links[0].object_name, "Relay001");
        engine.undo().unwrap();
        assert!(engine.project().mech_links.is_empty());
        assert!(matches!(
            engine.execute(Command::RemoveMechLink { entity_id: id }),
            Err(CoreError::EntityNotFound(_))
        ));
    }

    /// 配線2本にそれぞれFreeCADの対応付けを付けた状態 (戻り値はengineとシート、2本のid)。
    fn engine_with_linked_wires() -> (Engine, SheetId, EntityId, EntityId) {
        let (mut engine, sheet_id) = test_engine();
        let (a, b) = (sample_wire(), sample_wire());
        let (a_id, b_id) = (a.id(), b.id());
        for entity in [a, b] {
            let link = mech_link(entity.id(), "Cable");
            engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
            engine.execute(Command::SetMechLink { link }).unwrap();
        }
        (engine, sheet_id, a_id, b_id)
    }

    fn linked_ids(engine: &Engine) -> Vec<EntityId> {
        engine.project().mech_links.iter().map(|l| l.entity_id).collect()
    }

    /// Deleting an object also removes its FreeCAD link, and links of other objects stay.
    /// 要素を削除するとそのFreeCAD対応付けも解除され、ほかの要素の対応付けは残る。
    #[test]
    fn deleting_an_entity_removes_its_mech_link() {
        let (mut engine, sheet_id, a, b) = engine_with_linked_wires();
        let patch = engine.execute(Command::DeleteEntities { sheet_id, ids: vec![a] }).unwrap();
        assert_eq!(linked_ids(&engine), vec![b]);
        assert!(patch
            .ops
            .iter()
            .any(|op| matches!(op, PatchOp::MechLinksReplaced { mech_links } if mech_links.len() == 1)));
    }

    /// Undoing a delete brings back both the object and its FreeCAD link, and redo removes both again.
    /// 削除を元に戻すと要素とFreeCAD対応付けの両方が戻り、やり直すと両方がまた消える。
    #[test]
    fn undo_and_redo_of_a_delete_carry_the_mech_link() {
        let (mut engine, sheet_id, a, b) = engine_with_linked_wires();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![a] }).unwrap();
        engine.undo().unwrap().unwrap();
        assert!(engine.project().sheets[0].entities.contains_key(&a));
        assert_eq!(linked_ids(&engine), vec![a, b]);
        engine.redo().unwrap().unwrap();
        assert!(!engine.project().sheets[0].entities.contains_key(&a));
        assert_eq!(linked_ids(&engine), vec![b]);
        engine.undo().unwrap().unwrap();
        assert_eq!(linked_ids(&engine), vec![a, b]);
    }

    /// `change`を実行して元に戻すと、プロジェクト全体が (対応付けの並び順も) 変更前と同じになることを確かめる。
    /// やり直しと、もう一度の取り消しも同じ。
    fn assert_undo_is_exact(engine: &mut Engine, change: Command) {
        let before = serde_json::to_value(engine.project()).unwrap();
        engine.execute(change).unwrap();
        let after = serde_json::to_value(engine.project()).unwrap();
        for _ in 0..2 {
            engine.undo().unwrap().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
            engine.redo().unwrap().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), after);
        }
        engine.undo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    }

    /// Undoing a delete, a link removal or a link update puts the FreeCAD links back in their original order, wherever in the list they were.
    /// 要素の削除、対応付けの解除、対応付けの更新を元に戻すと、FreeCAD対応付けは一覧のどこにあったものでも元の並び順に戻る。
    #[test]
    fn undo_keeps_the_order_of_mech_links() {
        let (mut engine, sheet_id, a, b) = engine_with_linked_wires();
        let c = put(&mut engine, sheet_id, sample_wire());
        engine.execute(Command::SetMechLink { link: mech_link(c, "Cable") }).unwrap();
        for ids in [vec![a], vec![b], vec![c, a], vec![a, b, c]] {
            assert_undo_is_exact(&mut engine, Command::DeleteEntities { sheet_id, ids });
        }
        for id in [a, b, c] {
            assert_undo_is_exact(&mut engine, Command::RemoveMechLink { entity_id: id });
            assert_undo_is_exact(&mut engine, Command::SetMechLink { link: mech_link(id, "Other") });
        }
    }

    /// A FreeCAD link can be put back at a given place in the list with plain JSON (restore_mech_link): a place past the end means last, and undo takes the link out again.
    /// FreeCAD対応付けは、素のJSON (restore_mech_link) で一覧の指定した位置へ戻せる。末尾を超える位置は末尾になり、undoで取り除かれる。
    #[test]
    fn restore_mech_link_inserts_at_the_given_place() {
        let (mut engine, _, a, b) = engine_with_linked_wires();
        let (first, last) = (Uuid::new_v4(), Uuid::new_v4());
        for (id, index) in [(first, 0), (last, 99)] {
            let json = serde_json::json!({"type": "restore_mech_link", "link": mech_link(id, "Box"), "index": index});
            engine.execute(serde_json::from_value(json).unwrap()).unwrap();
        }
        assert_eq!(linked_ids(&engine), vec![first, a, b, last]);
        engine.undo().unwrap().unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(linked_ids(&engine), vec![a, b]);
    }

    /// Putting back a FreeCAD link for an object that already has one is refused, and the existing link stays.
    /// すでに対応付けのある要素へFreeCAD対応付けを戻す操作は拒否され、今の対応付けが残る。
    #[test]
    fn restore_mech_link_refuses_an_object_that_is_already_linked() {
        let (mut engine, _, a, b) = engine_with_linked_wires();
        let err = engine
            .execute(Command::RestoreMechLink { link: mech_link(a, "Other"), index: 0 })
            .unwrap_err();
        assert!(matches!(err, CoreError::InvalidCommand(_)), "{err}");
        assert_eq!(linked_ids(&engine), vec![a, b]);
        assert_eq!(engine.project().mech_links[0].object_name, "Cable");
    }

    /// Removing a sheet also removes the FreeCAD links of the objects on it, and undo brings the sheet and the links back.
    /// シートを削除するとその上の要素のFreeCAD対応付けも解除され、元に戻すとシートと対応付けが戻る。
    #[test]
    fn removing_a_sheet_removes_its_mech_links_and_undo_restores_them() {
        let (mut engine, sheet_id) = test_engine();
        engine.execute(add_sheet_command(None)).unwrap();
        // シートの2本の対応付けを、ほかの対応付けの間に置く
        let (a, b) = (put(&mut engine, sheet_id, sample_wire()), put(&mut engine, sheet_id, sample_wire()));
        let others = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
        let order = vec![others[0], a, others[1], b, others[2]];
        for id in &order {
            engine.execute(Command::SetMechLink { link: mech_link(*id, "Box") }).unwrap();
        }
        let before = serde_json::to_value(engine.project()).unwrap();
        let patch = engine.execute(Command::RemoveSheet { sheet_id }).unwrap();
        assert_eq!(linked_ids(&engine), others);
        assert!(patch.ops.iter().any(|op| matches!(op, PatchOp::MechLinksReplaced { .. })));
        engine.undo().unwrap().unwrap();
        assert_eq!(linked_ids(&engine), order);
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        engine.redo().unwrap().unwrap();
        assert_eq!(linked_ids(&engine), others);
    }

    /// Writing measured wire lengths back sets each wire's length and marks it as measured by FreeCAD in one undo step; a write-back that changes nothing costs no undo step at all.
    /// 計測した電線長の書き戻しは、各配線の長さを設定して出所を「FreeCAD計測」にする1回の編集になる。何も変わらない書き戻しはundoの段を作らない。
    #[test]
    fn wire_lengths_write_back_with_their_source() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let wire_id = wire.id();
        engine.execute(Command::AddEntity { sheet_id, entity: wire }).unwrap();
        let patch = engine
            .execute(Command::SetWireLengths {
                sheet_id,
                lengths: vec![WireLength { wire_id, length_m: Some(1.25), source: LengthSource::Freecad }],
            })
            .unwrap();
        assert_eq!(patch.ops.len(), 1);
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&wire_id] else { panic!() };
        assert_eq!((w.length_m, w.length_source), (Some(1.25), LengthSource::Freecad));
        // 同じ値をもう一度: 変更なし (patchは空・revisionもundo履歴も動かない)
        let before = engine.revision();
        let history = engine.history_origins().len();
        let patch = engine
            .execute(Command::SetWireLengths {
                sheet_id,
                lengths: vec![WireLength { wire_id, length_m: Some(1.25), source: LengthSource::Freecad }],
            })
            .unwrap();
        assert!(patch.ops.is_empty());
        assert_eq!((engine.revision(), engine.history_origins().len()), (before, history));
        // 空振りの段が無いので、undo1回で手入力の値へ戻る
        engine.undo().unwrap();
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&wire_id] else { panic!() };
        assert_eq!((w.length_m, w.length_source), (Some(0.4), LengthSource::Manual));
    }

    /// A write-back naming a wire that is not on the sheet changes nothing: the other wires of the same batch keep their lengths and no undo step is created.
    /// シートに無い配線が混ざった書き戻しは何も変えない。同じ一括分の他の配線も元のままで、undoの段もできない。
    #[test]
    fn wire_lengths_write_back_is_all_or_nothing() {
        let (mut engine, sheet_id) = test_engine();
        let wire = sample_wire();
        let wire_id = wire.id();
        engine.execute(Command::AddEntity { sheet_id, entity: wire }).unwrap();
        let revision = engine.revision();
        let history = engine.history_origins().len();
        assert!(matches!(
            engine.execute(Command::SetWireLengths {
                sheet_id,
                lengths: vec![
                    WireLength { wire_id, length_m: Some(9.9), source: LengthSource::Freecad },
                    WireLength { wire_id: Uuid::new_v4(), length_m: Some(1.0), source: LengthSource::Freecad },
                ],
            }),
            Err(CoreError::EntityNotFound(_))
        ));
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&wire_id] else { panic!() };
        assert_eq!((w.length_m, w.length_source), (Some(0.4), LengthSource::Manual));
        assert_eq!((engine.revision(), engine.history_origins().len()), (revision, history));
    }

    /// Setting a sheet's wire style stores the line weight and the "hide wire notes" switch, and undo puts both back.
    /// シートの配線の描き方を設定すると、線の太さと「配線注記を描かない」が保存され、元に戻すと両方とも前の値に戻る。
    #[test]
    fn set_sheet_wire_style_stores_weight_and_hidden_notes_and_undoes() {
        let (mut engine, sheet_id) = test_engine();
        assert_eq!(engine.project().sheets[0].wire_weight_mm, None);
        assert!((engine.project().sheets[0].wire_weight_mm() - 0.35).abs() < 1e-9, "既定は0.35mm");
        engine
            .execute(Command::SetSheetWireStyle { sheet_id, weight_mm: Some(0.7), hide_notes: true, symbol_weight_mm: None, vivid_colors: false, hide_numbers: false })
            .unwrap();
        let sheet = &engine.project().sheets[0];
        assert_eq!((sheet.wire_weight_mm, sheet.hide_wire_notes), (Some(0.7), true));
        assert!((sheet.wire_weight_mm() - 0.7).abs() < 1e-9);
        engine.undo().unwrap();
        let sheet = &engine.project().sheets[0];
        assert_eq!((sheet.wire_weight_mm, sheet.hide_wire_notes), (None, false), "設定前へ戻る");
    }

    /// A wire weight outside 0.18 to 1.0 mm, or one that is not a number, is refused and the sheet is not changed.
    /// 0.18〜1.0mm の外の太さや数でない太さは断り、シートは変わらない。
    #[test]
    fn set_sheet_wire_style_refuses_a_weight_out_of_range() {
        let (mut engine, sheet_id) = test_engine();
        for bad in [0.0, 0.1, 1.5, -0.35, f64::NAN, f64::INFINITY] {
            let err = engine
                .execute(Command::SetSheetWireStyle { sheet_id, weight_mm: Some(bad), hide_notes: false, symbol_weight_mm: None, vivid_colors: false, hide_numbers: false })
                .expect_err("範囲外は断る");
            assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("wire weight")), "{bad}: {err:?}");
        }
        assert_eq!(engine.project().sheets[0].wire_weight_mm, None, "書き換わらない");
        for ok in [0.18, 1.0] {
            engine.execute(Command::SetSheetWireStyle { sheet_id, weight_mm: Some(ok), hide_notes: false, symbol_weight_mm: None, vivid_colors: false, hide_numbers: false }).unwrap();
        }
    }

    /// A sheet that never set a wire style is saved without the two settings, so its file looks as it did before they existed.
    /// 配線の描き方を設定していないシートは、2つの設定を書き出さない。ファイルはこの設定ができる前と同じ形になる。
    #[test]
    fn an_unset_wire_style_is_not_written_to_the_file() {
        let (mut engine, sheet_id) = test_engine();
        let json = serde_json::to_string(engine.project()).unwrap();
        assert!(!json.contains("wire_weight_mm") && !json.contains("hide_wire_notes"), "{json}");
        engine.execute(Command::SetSheetWireStyle { sheet_id, weight_mm: Some(0.5), hide_notes: true, symbol_weight_mm: None, vivid_colors: false, hide_numbers: false }).unwrap();
        let json = serde_json::to_string(engine.project()).unwrap();
        assert!(json.contains("\"wire_weight_mm\":0.5") && json.contains("\"hide_wire_notes\":true"), "{json}");
    }

    /// A block whose block_caption is neither "above" nor "inside" is refused and the document is not changed.
    /// block_caption が "above" でも "inside" でもないブロックは断り、図面は変わらない。
    #[test]
    fn a_block_with_an_unknown_caption_place_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let Entity::Symbol(mut bad) = crate::block::test_block("U1", "", 100.0, 50.0, r#"{"left":[{"no":"1"}]}"#) else { unreachable!() };
        bad.attrs.insert(crate::block::BLOCK_CAPTION_ATTR.into(), "below".into());
        let before = serde_json::to_string(engine.project()).unwrap();
        let err = engine
            .execute(Command::AddEntity { sheet_id, entity: Entity::Symbol(bad) })
            .expect_err("知らない置き場所は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("block_caption")), "{err:?}");
        assert_eq!(serde_json::to_string(engine.project()).unwrap(), before);
    }

    /// The sheet wire style also stores the outline weight of symbols and the vivid wire colours, and undo puts all four values back.
    /// シートの配線の描き方は、シンボルの外形の太さと鮮やかな配線の色も保存し、元に戻すと4つの値がすべて前に戻る。
    #[test]
    fn set_sheet_wire_style_stores_outline_weight_and_vivid_colours() {
        let (mut engine, sheet_id) = test_engine();
        engine
            .execute(Command::SetSheetWireStyle { sheet_id, weight_mm: Some(1.0), hide_notes: true, symbol_weight_mm: Some(0.9), vivid_colors: true, hide_numbers: false })
            .unwrap();
        let sheet = &engine.project().sheets[0];
        assert_eq!((sheet.symbol_weight_mm, sheet.vivid_wire_colors), (Some(0.9), true));
        assert!((sheet.symbol_weight_mm() - 0.9).abs() < 1e-9);
        engine.undo().unwrap();
        let sheet = &engine.project().sheets[0];
        assert_eq!((sheet.wire_weight_mm, sheet.hide_wire_notes, sheet.symbol_weight_mm, sheet.vivid_wire_colors), (None, false, None, false));
        assert!((sheet.symbol_weight_mm() - 0.3).abs() < 1e-9, "既定は0.3mm");
        let err = engine
            .execute(Command::SetSheetWireStyle { sheet_id, weight_mm: None, hide_notes: false, symbol_weight_mm: Some(3.0), vivid_colors: false, hide_numbers: false })
            .expect_err("範囲外の外形の太さは断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("symbol weight")), "{err:?}");
    }

    /// A wire whose own weight is outside 0.18 to 2.0 mm is refused; a dashed wire 2.0 mm wide is accepted and keeps both settings.
    /// 線ごとの太さが0.18〜2.0mmの外の配線は断る。破線で太さ2.0mmの配線は受け付け、2つの設定を保つ。
    #[test]
    fn a_wire_keeps_its_dash_and_weight_and_refuses_a_bad_weight() {
        let (mut engine, sheet_id) = test_engine();
        let wire = |weight: Option<f64>| Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(10.0, 10.0), Point::new(10.0, 50.0)],
            color: String::new(),
            sq: 0.0,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: true,
            weight_mm: weight,
            net_fixed: false,
            number: None,
            net_name: None,
        };
        for bad in [0.1, 2.5, f64::NAN] {
            let err = engine
                .execute(Command::AddEntity { sheet_id, entity: Entity::Wire(wire(Some(bad))) })
                .expect_err("範囲外は断る");
            assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("wire weight")), "{bad}: {err:?}");
        }
        let ok = wire(Some(2.0));
        let id = ok.id;
        engine.execute(Command::AddEntity { sheet_id, entity: Entity::Wire(ok) }).unwrap();
        let Entity::Wire(w) = &engine.project().sheets[0].entities[&id] else { panic!() };
        assert_eq!((w.dashed, w.weight_mm), (true, Some(2.0)));
        let json = serde_json::to_string(engine.project()).unwrap();
        assert!(json.contains("\"dashed\":true") && json.contains("\"weight_mm\":2.0"), "{json}");
    }

    /// A text font with a pen width is accepted between 0.1 and 1.0 mm and refused outside; the pen is saved with the project and removed again by undo.
    /// ペンの太さ付きの書体は0.1〜1.0mmなら受け付け、範囲の外は断る。ペンの太さはプロジェクトに保存され、元に戻すと消える。
    #[test]
    fn set_text_font_takes_a_pen_width_in_range() {
        let (mut engine, _) = test_engine();
        let font = |pen| crate::model::TextFont { id: "kst32b".into(), latin: crate::model::Latin::Half, pen_mm: pen, spacing: None, stretch: None, };
        for bad in [0.05, 1.5, f64::NAN] {
            let err = engine.execute(Command::SetTextFont { text_font: Some(font(Some(bad))) }).expect_err("範囲外は断る");
            assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("text pen")), "{bad}: {err:?}");
        }
        engine.execute(Command::SetTextFont { text_font: Some(font(Some(0.35))) }).unwrap();
        assert_eq!(engine.project().text_font.as_ref().and_then(|f| f.pen_mm), Some(0.35));
        assert!(serde_json::to_string(engine.project()).unwrap().contains("\"pen_mm\":0.35"));
        engine.undo().unwrap();
        assert!(engine.project().text_font.is_none());
        engine.execute(Command::SetTextFont { text_font: Some(font(None)) }).unwrap();
        assert!(!serde_json::to_string(engine.project()).unwrap().contains("pen_mm"), "未設定のペンは書き出さない");
    }

    /// A symbol whose caption_layout cannot be read is refused and the document is not changed; a readable one is accepted on any symbol, not only on blocks.
    /// caption_layout を読めないシンボルは断り、図面は変わらない。読めるものは、ブロックに限らずどのシンボルでも受け付ける。
    #[test]
    fn a_symbol_with_a_bad_caption_layout_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let symbol = |layout: &str| {
            let mut attrs = std::collections::BTreeMap::new();
            attrs.insert(crate::caption::CAPTION_LAYOUT_ATTR.to_string(), layout.to_string());
            Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: "fuse".into(),
                at: Point::new(50.0, 50.0),
                rotation: 0,
                mirror: false,
                reference: "F1".into(),
                value: "1A".into(),
                attrs,
            })
        };
        let before = serde_json::to_string(engine.project()).unwrap();
        let err = engine
            .execute(Command::AddEntity { sheet_id, entity: symbol(r#"{"ref":{"h":99}}"#) })
            .expect_err("読めない置き場所は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("caption_layout")), "{err:?}");
        assert_eq!(serde_json::to_string(engine.project()).unwrap(), before);
        engine.execute(Command::AddEntity { sheet_id, entity: symbol(r#"{"ref":{"x":0,"y":-4,"h":2}}"#) }).unwrap();
    }

    /// A letter spacing outside 0.3 to 3 is refused on the text font and on a note; a value inside is kept and saved.
    /// 0.3〜3 の外の字間は、書体でも注記でも断る。範囲内の値は保存される。
    #[test]
    fn letter_spacing_is_checked_on_the_font_and_on_notes() {
        let (mut engine, sheet_id) = test_engine();
        let font = |spacing| crate::model::TextFont { id: "kst32b".into(), latin: crate::model::Latin::Full, pen_mm: None, spacing, stretch: None };
        let err = engine.execute(Command::SetTextFont { text_font: Some(font(Some(0.1))) }).expect_err("範囲外は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("text spacing")), "{err:?}");
        engine.execute(Command::SetTextFont { text_font: Some(font(Some(0.65))) }).unwrap();
        assert!(serde_json::to_string(engine.project()).unwrap().contains("\"spacing\":0.65"));
        let note = |spacing| Entity::Text(TextEntity {
            id: Uuid::new_v4(),
            at: Point::new(10.0, 10.0),
            text: "AB".into(),
            height: 2.5,
            rotation: 0,
            anchor: TextAnchor::Start,
            color: None,
            bold: false,
            leader_to: None,
            spacing,
            stretch: None,
        });
        let err = engine.execute(Command::AddEntity { sheet_id, entity: note(Some(5.0)) }).expect_err("範囲外は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("text spacing")), "{err:?}");
        engine.execute(Command::AddEntity { sheet_id, entity: note(Some(1.2)) }).unwrap();
        engine.execute(Command::AddEntity { sheet_id, entity: note(None) }).unwrap();
    }

    /// The sheet wire style also stores the "hide wire numbers" switch, and undo puts it back.
    /// シートの配線の描き方は「線番を描かない」も保存し、元に戻すと前の値に戻る。
    #[test]
    fn set_sheet_wire_style_stores_hidden_wire_numbers() {
        let (mut engine, sheet_id) = test_engine();
        engine
            .execute(Command::SetSheetWireStyle { sheet_id, weight_mm: None, hide_notes: false, symbol_weight_mm: None, vivid_colors: false, hide_numbers: true })
            .unwrap();
        assert!(engine.project().sheets[0].hide_wire_numbers);
        assert!(serde_json::to_string(engine.project()).unwrap().contains("\"hide_wire_numbers\":true"));
        engine.undo().unwrap();
        assert!(!engine.project().sheets[0].hide_wire_numbers);
        assert!(!serde_json::to_string(engine.project()).unwrap().contains("hide_wire_numbers"));
    }

    /// A horizontal stretch outside 0.3 to 3 is refused on the text font and on a note; a value inside is kept and saved.
    /// 0.3〜3 の外の横の伸縮率は、書体でも注記でも断る。範囲内の値は保存される。
    #[test]
    fn text_stretch_is_checked_on_the_font_and_on_notes() {
        let (mut engine, sheet_id) = test_engine();
        let font = |stretch| crate::model::TextFont { id: "kst32b".into(), latin: crate::model::Latin::Full, pen_mm: None, spacing: None, stretch };
        let err = engine.execute(Command::SetTextFont { text_font: Some(font(Some(4.0))) }).expect_err("範囲外は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("text stretch")), "{err:?}");
        engine.execute(Command::SetTextFont { text_font: Some(font(Some(0.65))) }).unwrap();
        assert!(serde_json::to_string(engine.project()).unwrap().contains("\"stretch\":0.65"));
        let note = |stretch| Entity::Text(TextEntity {
            id: Uuid::new_v4(),
            at: Point::new(10.0, 10.0),
            text: "AB".into(),
            height: 2.5,
            rotation: 0,
            anchor: TextAnchor::Start,
            color: None,
            bold: false,
            leader_to: None,
            spacing: None,
            stretch,
        });
        let err = engine.execute(Command::AddEntity { sheet_id, entity: note(Some(0.1)) }).expect_err("範囲外は断る");
        assert!(matches!(&err, CoreError::InvalidCommand(m) if m.contains("text stretch")), "{err:?}");
        engine.execute(Command::AddEntity { sheet_id, entity: note(Some(1.18)) }).unwrap();
    }

    fn sim_case(name: &str) -> crate::model::SimCase {
        crate::model::SimCase {
            id: Uuid::new_v4(),
            name: name.into(),
            open_switches: vec![],
            operated: vec![],
            overrides: [("M1".to_string(), [("current_a".to_string(), "40".to_string())].into_iter().collect())]
                .into_iter()
                .collect(),
            faults: vec![],
        }
    }

    /// SetSimCase saves a new study case with the project, and undo removes it again.
    /// SetSimCase は新しい計算ケースをプロジェクトに保存し、undo で消える。
    #[test]
    fn set_sim_case_adds_a_case_and_undo_removes_it() {
        let mut engine = Engine::new(Project::new("t"));
        let case = sim_case("Motor max");
        let patch = engine.execute(Command::SetSimCase { at: None, case: case.clone() }).unwrap();
        assert!(matches!(&patch.ops[0], PatchOp::SimCasesReplaced { cases } if cases == &vec![case.clone()]));
        assert_eq!(engine.project().sim_cases, vec![case]);
        engine.undo().unwrap();
        assert!(engine.project().sim_cases.is_empty());
    }

    /// SetSimCase with the id of an existing case replaces it in place, and undo brings the old case back.
    /// 既にあるケースの id で SetSimCase すると、その場で置き換わり、undo で元のケースに戻る。
    #[test]
    fn set_sim_case_replaces_a_case_and_undo_restores_it() {
        let mut engine = Engine::new(Project::new("t"));
        let a = sim_case("A");
        let b = sim_case("B");
        engine.execute(Command::SetSimCase { at: None, case: a.clone() }).unwrap();
        engine.execute(Command::SetSimCase { at: None, case: b.clone() }).unwrap();
        let mut renamed = a.clone();
        renamed.name = "A2".into();
        engine.execute(Command::SetSimCase { at: None, case: renamed.clone() }).unwrap();
        assert_eq!(engine.project().sim_cases, vec![renamed, b.clone()]);
        engine.undo().unwrap();
        assert_eq!(engine.project().sim_cases, vec![a, b]);
    }

    /// A case with an empty name, or with the name of another case, is refused and nothing changes.
    /// 名前が空のケースと、ほかのケースと同じ名前のケースは断られ、何も変わらない。
    #[test]
    fn set_sim_case_refuses_empty_and_duplicate_names() {
        let mut engine = Engine::new(Project::new("t"));
        engine.execute(Command::SetSimCase { at: None, case: sim_case("A") }).unwrap();
        for bad in ["", "  ", " A "] {
            let err = engine.execute(Command::SetSimCase { at: None, case: sim_case(bad) }).unwrap_err();
            assert!(matches!(err, CoreError::InvalidCommand(_)), "{bad:?}: {err:?}");
        }
        assert_eq!(engine.project().sim_cases.len(), 1);
    }

    /// RemoveSimCase deletes a case, and undo puts it back at the same position.
    /// RemoveSimCase はケースを消し、undo で同じ位置に戻す。
    #[test]
    fn remove_sim_case_and_undo_restores_the_position() {
        let mut engine = Engine::new(Project::new("t"));
        let (a, b, c) = (sim_case("A"), sim_case("B"), sim_case("C"));
        for x in [&a, &b, &c] {
            engine.execute(Command::SetSimCase { at: None, case: x.clone() }).unwrap();
        }
        engine.execute(Command::RemoveSimCase { id: b.id }).unwrap();
        assert_eq!(engine.project().sim_cases, vec![a.clone(), c.clone()]);
        engine.undo().unwrap();
        assert_eq!(engine.project().sim_cases, vec![a, b, c]);
        let err = engine.execute(Command::RemoveSimCase { id: Uuid::new_v4() }).unwrap_err();
        assert!(matches!(err, CoreError::InvalidCommand(_)));
    }

    /// Setting a sheet's tag destination style stores it, reports the sheet meta, and undo restores the previous style.
    /// シートのタグの行き先の書き方を設定すると保存され、シートの情報が配信され、元に戻すと前の書き方に戻る。
    #[test]
    fn set_sheet_xref_style_stores_the_style_and_undoes() {
        let (mut engine, sheet_id) = test_engine();
        let patch = engine
            .execute(Command::SetSheetXrefStyle { sheet_id, style: crate::model::XrefStyle::SheetName })
            .unwrap();
        assert!(matches!(patch.ops.as_slice(), [PatchOp::SheetMetaUpdated { sheet }] if sheet.xref_style == crate::model::XrefStyle::SheetName));
        assert_eq!(engine.project().sheet(sheet_id).unwrap().xref_style, crate::model::XrefStyle::SheetName);
        engine.undo().unwrap();
        assert_eq!(engine.project().sheet(sheet_id).unwrap().xref_style, crate::model::XrefStyle::Zone);
        engine.redo().unwrap();
        assert_eq!(engine.project().sheet(sheet_id).unwrap().xref_style, crate::model::XrefStyle::SheetName);
    }

    /// Setting the style on a sheet that does not exist is refused.
    /// 存在しないシートにタグの行き先の書き方を設定すると断られる。
    #[test]
    fn set_sheet_xref_style_refuses_an_unknown_sheet() {
        let (mut engine, _) = test_engine();
        let err = engine
            .execute(Command::SetSheetXrefStyle { sheet_id: Uuid::new_v4(), style: crate::model::XrefStyle::SheetName })
            .unwrap_err();
        assert!(matches!(err, CoreError::SheetNotFound(_)), "{err:?}");
    }

    /// SetSheetFrameTemplate gives one sheet its own frame template, leaves the project frame and the other sheets alone, and undo returns the sheet to the project's frame.
    /// SetSheetFrameTemplateは1枚のシートに自分の図枠テンプレートを持たせる。プロジェクトの図枠と他のシートは変わらず、undoでシートはプロジェクトの図枠へ戻る。
    #[test]
    fn set_sheet_frame_template_is_undoable() {
        let (mut engine, sheet_id) = test_engine();
        let patch = engine
            .execute(Command::SetSheetFrameTemplate { sheet_id, frame_template: Some("jis-a4-portrait".into()) })
            .unwrap();
        assert!(matches!(patch.ops.as_slice(), [PatchOp::SheetMetaUpdated { sheet }] if sheet.frame_template.as_deref() == Some("jis-a4-portrait")));
        assert_eq!(engine.project().frame_template, None);
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheet(sheet_id).unwrap().frame_template, None);
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().sheet(sheet_id).unwrap().frame_template.as_deref(), Some("jis-a4-portrait"));
        let json: Command = serde_json::from_value(serde_json::json!({"type": "set_sheet_frame_template", "sheet_id": sheet_id, "frame_template": null})).unwrap();
        assert!(matches!(json, Command::SetSheetFrameTemplate { frame_template: None, .. }));
        let err = engine.execute(Command::SetSheetFrameTemplate { sheet_id: Uuid::new_v4(), frame_template: None });
        assert!(err.is_err(), "知らないシートは断る");
    }

    /// An empty or blank frame name means no frame of its own, so the sheet is drawn with the project's frame.
    /// 空または空白だけの図枠名は「シート自身の図枠なし」として扱い、シートはプロジェクトの図枠で描かれる。
    #[test]
    fn a_blank_sheet_frame_template_means_the_project_frame() {
        for blank in ["", "  "] {
            let (mut engine, sheet_id) = test_engine();
            engine
                .execute(Command::SetSheetFrameTemplate { sheet_id, frame_template: Some("jis-a4-portrait".into()) })
                .unwrap();
            engine
                .execute(Command::SetSheetFrameTemplate { sheet_id, frame_template: Some(blank.into()) })
                .unwrap();
            assert_eq!(engine.project().sheet(sheet_id).unwrap().frame_template, None);
        }
    }

    /// The command takes the snake_case style names from JSON and refuses an unknown one.
    /// コマンドはJSONの snake_case の書き方名を受け取り、知らない名前は断る。
    #[test]
    fn set_sheet_xref_style_reads_json_style_names() {
        let id = Uuid::new_v4();
        let ok: Command = serde_json::from_value(serde_json::json!({"type": "set_sheet_xref_style", "sheet_id": id, "style": "sheet_name"})).unwrap();
        assert!(matches!(ok, Command::SetSheetXrefStyle { style: crate::model::XrefStyle::SheetName, .. }));
        let none: Command = serde_json::from_value(serde_json::json!({"type": "set_sheet_xref_style", "sheet_id": id, "style": "none"})).unwrap();
        assert!(matches!(none, Command::SetSheetXrefStyle { style: crate::model::XrefStyle::None, .. }));
        let bad = serde_json::from_value::<Command>(serde_json::json!({"type": "set_sheet_xref_style", "sheet_id": id, "style": "arrow"}));
        assert!(bad.is_err());
    }

    fn scaled_panel_engine() -> (Engine, SheetId) {
        let mut project = Project::new("t");
        project.sheets[0] = crate::model::Sheet::new_kind(
            "P",
            PaperSize::A3,
            Orientation::Landscape,
            crate::model::SheetKind::Panel,
        );
        let id = project.sheets[0].id;
        (Engine::new(project), id)
    }

    fn paper(sheet_id: SheetId, size: PaperSize, scale: Option<u32>) -> Command {
        Command::SetSheetPaper { sheet_id, size, orientation: Orientation::Landscape, scale }
    }

    /// Size and scale change in one command, the patch carries the new sheet and one undo brings both back.
    /// サイズと尺度は1つのコマンドで変わり、patchに新しいシートが載り、undo1回で両方戻る。
    #[test]
    fn size_and_scale_change_as_one_step() {
        let (mut engine, id) = scaled_panel_engine();
        let patch = engine.execute(paper(id, PaperSize::A2, Some(5))).unwrap();
        assert!(matches!(patch.ops.as_slice(), [PatchOp::SheetMetaUpdated { sheet }] if sheet.scale == 5 && sheet.size == PaperSize::A2));
        engine.undo().unwrap().unwrap();
        let sheet = &engine.project().sheets[0];
        assert_eq!((sheet.size, sheet.scale), (PaperSize::A3, 1));
        engine.redo().unwrap().unwrap();
        assert_eq!(engine.project().sheets[0].scale, 5);
    }

    /// A paper change without a scale keeps the sheet's scale.
    /// 尺度を指定しない用紙変更は、シートの尺度を保つ。
    #[test]
    fn a_paper_change_without_a_scale_keeps_it() {
        let (mut engine, id) = scaled_panel_engine();
        engine.execute(paper(id, PaperSize::A3, Some(10))).unwrap();
        engine.execute(paper(id, PaperSize::A2, None)).unwrap();
        assert_eq!(engine.project().sheets[0].scale, 10);
        let json = r#"{"type":"set_sheet_paper","sheet_id":"00000000-0000-0000-0000-000000000000","size":"A3","orientation":"Landscape"}"#;
        assert!(matches!(serde_json::from_str::<Command>(json).unwrap(), Command::SetSheetPaper { scale: None, .. }));
    }

    /// A scale that is not 1, 2, 5, 10 or 20 is refused and nothing changes.
    /// 1・2・5・10・20以外の尺度は断られ、何も変わらない。
    #[test]
    fn an_unlisted_scale_is_refused() {
        let (mut engine, id) = scaled_panel_engine();
        for bad in [0, 3, 4, 50] {
            assert!(engine.execute(paper(id, PaperSize::A2, Some(bad))).is_err(), "{bad}");
        }
        assert_eq!(engine.project().sheets[0].size, PaperSize::A3);
    }

    /// A schematic sheet cannot be given a scale.
    /// 回路図シートには尺度を設定できない。
    #[test]
    fn a_schematic_sheet_takes_no_scale() {
        let (mut engine, id) = test_engine();
        assert!(engine.execute(paper(id, PaperSize::A4, Some(1))).is_err());
        assert_eq!(engine.project().sheets[0].size, PaperSize::A3);
    }

    /// Duplicating a panel sheet keeps its scale.
    /// 盤レイアウトシートを複製すると尺度も引き継ぐ。
    #[test]
    fn duplicating_a_sheet_keeps_its_scale() {
        let (mut engine, id) = scaled_panel_engine();
        engine.execute(paper(id, PaperSize::A3, Some(20))).unwrap();
        engine.execute(Command::DuplicateSheet { sheet_id: id, name: None }).unwrap();
        assert_eq!(engine.project().sheets.len(), 2);
        assert!(engine.project().sheets.iter().all(|s| s.scale == 20));
    }

    fn add_sheet_command(id: Option<SheetId>) -> Command {
        Command::AddSheet {
            id,
            name: format!("S {}", Uuid::new_v4()),
            size: PaperSize::A3,
            orientation: Orientation::Landscape,
            kind: SheetKind::Schematic,
        }
    }

    /// Adding a sheet without an id records the id the engine chose, so the edit history holds the exact sheet that was made.
    /// idを指定せずにシートを追加すると、エンジンが決めたidが編集の履歴に残る。
    #[test]
    fn an_added_sheet_is_recorded_with_its_id() {
        let (mut engine, _) = test_engine();
        engine.execute(add_sheet_command(None)).unwrap();
        engine.execute_batch(vec![add_sheet_command(None)], EditOrigin::User).unwrap();
        for (entry, sheet) in engine.undo_stack.iter().zip(&engine.project.sheets[1..]) {
            let [Command::AddSheet { id, .. }] = entry.forward.as_slice() else { panic!("AddSheetではない") };
            assert_eq!(*id, Some(sheet.id));
        }
    }

    /// A sheet can be added with a chosen id, so later commands in the same batch can draw on it; an id that is already used is refused.
    /// idを指定してシートを追加でき、同じ一括編集の続きのコマンドでそのシートに描ける。使われているidは断る。
    #[test]
    fn a_sheet_can_be_added_with_a_chosen_id() {
        let (mut engine, first) = test_engine();
        let id = Uuid::new_v4();
        engine
            .execute_batch(
                vec![add_sheet_command(Some(id)), Command::AddEntity { sheet_id: id, entity: sample_wire() }],
                EditOrigin::User,
            )
            .unwrap();
        assert_eq!(engine.project().sheet(id).unwrap().entities.len(), 1);
        for used in [first, id] {
            assert!(matches!(engine.execute(add_sheet_command(Some(used))), Err(CoreError::InvalidCommand(_))));
        }
        assert_eq!(engine.project().sheets.len(), 2);
    }

    /// Adding a level to a terminal block can be undone even when a wire already lay where the new terminals appear.
    /// 新しい端子が現れる位置に先に配線があっても、端子台の段を増やした操作は元に戻せて、やり直せる。
    #[test]
    fn adding_a_level_next_to_a_wire_can_be_undone() {
        let (mut probe, sheet_id, id) = terminal_engine("terminal_block_4p");
        probe.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        let b = terminal_pin_points(&probe, sheet_id, id, "1b")[0];
        let project = {
            let mut project = probe.project().clone();
            let (mut engine, s, i) = (probe, sheet_id, id);
            engine.undo().unwrap().unwrap();
            project.sheets[0] = engine.project().sheet(s).unwrap().clone();
            assert!(project.sheets[0].entities.contains_key(&i));
            project
        };
        let mut engine = Engine::new(project);
        add_wire(sheet_id, &mut engine, (b.x, b.y), (b.x, b.y - 60.0));
        let before = serde_json::to_value(engine.project()).unwrap();
        engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
        let after = serde_json::to_value(engine.project()).unwrap();
        engine.undo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        engine.redo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), after);
    }

    /// A change of the sheet's own frame can be undone even when the opened file held a blank frame name, which comes back as it was.
    /// 開いたファイルのシートの図枠名が空文字でも、図枠の変更は元に戻せて、空文字のまま戻る。
    #[test]
    fn undo_restores_a_blank_sheet_frame_name() {
        let mut project = Project::new("t");
        project.sheets[0].frame_template = Some(String::new());
        let sheet_id = project.sheets[0].id;
        assert_undo_restores_the_loaded_project(
            project,
            Command::SetSheetFrameTemplate { sheet_id, frame_template: Some("jis-a3".into()) },
        );
    }

    /// Taking back an agent's turn is refused when it would bring back a note whose leader points at an object the user has since deleted.
    /// エージェントのターンを戻すと、利用者がそのあと消した要素を指す注記が戻ってしまう場合は、巻き戻しを断り何も変えない。
    #[test]
    fn a_revert_that_would_leave_a_leader_without_its_target_is_refused() {
        let (mut engine, sheet_id) = test_engine();
        let target = put(&mut engine, sheet_id, sample_wire());
        let note = put(&mut engine, sheet_id, leader_note(target));
        let start = engine.undo_depth();
        engine
            .execute_as(Command::DeleteEntities { sheet_id, ids: vec![note] }, EditOrigin::Agent)
            .unwrap();
        let end = engine.undo_depth();
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![target] }).unwrap();
        let before = serde_json::to_value(engine.project()).unwrap();
        let depth = engine.undo_depth();

        let err = engine.revert_range(start, end, EditOrigin::Agent).unwrap_err();

        assert!(matches!(err, CoreError::RevertConflict(_)), "{err}");
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        assert_eq!(engine.undo_depth(), depth);
    }

    /// A revert is not refused for a leader that had already lost its target before the revert.
    /// 巻き戻しの前から引き出し先が無かった注記は、巻き戻しを断る理由にしない。
    #[test]
    fn a_revert_accepts_a_leader_that_had_already_lost_its_target() {
        let (mut engine, sheet_id) = test_engine();
        let target = put(&mut engine, sheet_id, sample_wire());
        let note = put(&mut engine, sheet_id, leader_note(target));
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![target] }).unwrap();
        let start = engine.undo_depth();
        engine
            .execute_as(Command::MoveEntities { sheet_id, ids: vec![note], dx: 5.0, dy: 0.0 }, EditOrigin::Agent)
            .unwrap();
        let end = engine.undo_depth();
        let mut edited = engine.project().sheets[0].entities[&note].clone();
        edited.translate(0.0, 5.0);
        // 利用者は引き出し先の指定を残したまま注記を直せないので、読み込んだ図面と同じ状態を直接作る
        engine.project.sheets[0].entities.insert(note, edited);
        engine.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();
    }

    /// Moving parts that lie off the grid and undoing the move puts every coordinate back exactly, however far they were moved.
    /// グリッドから外れた要素を動かして元に戻すと、どれだけ遠くへ動かしても、座標は元の値にぴったり戻る。
    #[test]
    fn undoing_a_move_restores_the_exact_coordinates() {
        let (mut engine, sheet_id) = test_engine();
        let mut wire = sample_wire();
        wire.translate(0.1, 1.0 / 3.0);
        let id = put(&mut engine, sheet_id, wire);
        let before = serde_json::to_value(engine.project()).unwrap();
        for (dx, dy) in [(0.7, 0.2), (1e17, -1e17)] {
            // 同じ要素を2回指定しても同じ
            engine.execute(Command::MoveEntities { sheet_id, ids: vec![id, id], dx, dy }).unwrap();
            let after = serde_json::to_value(engine.project()).unwrap();
            engine.undo().unwrap().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
            engine.redo().unwrap().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), after);
            engine.undo().unwrap().unwrap();
        }
    }

    /// The internal command that takes a move back, when sent from outside as an ordinary edit, only moves the part and cannot replace its contents.
    /// 移動を戻す内部用のコマンドを外部から通常の編集として送っても、要素が動くだけで、中身は書き換わらない。
    #[test]
    fn the_move_restoring_command_cannot_replace_contents_from_outside() {
        let (mut engine, sheet_id) = test_engine();
        let mut forged = sample_wire();
        let id = put(&mut engine, sheet_id, forged.clone());
        if let Entity::Wire(w) = &mut forged {
            w.weight_mm = Some(-1.0);
            w.points.clear();
        }
        engine
            .execute(Command::RestoreMoved { sheet_id, dx: 2.5, dy: 0.0, old: vec![forged, sample_wire()] })
            .unwrap();
        let sheet = &engine.project().sheets[0];
        assert_eq!(sheet.entities.len(), 1);
        let Entity::Wire(w) = &sheet.entities[&id] else { panic!("配線ではない") };
        assert_eq!((w.weight_mm, w.points[0]), (None, Point::new(12.5, 10.0)));
    }

    /// Changing the number of levels of a terminal block that lies off the grid and undoing it puts the block back exactly where it was.
    /// グリッドから外れた端子台の段数を変えて元に戻すと、端子台は元の位置にぴったり戻る。
    #[test]
    fn undoing_a_level_change_restores_the_exact_position() {
        let (mut engine, sheet_id, id) = terminal_engine("terminal_block_4p");
        for i in 0..20 {
            engine.execute(Command::MoveEntities { sheet_id, ids: vec![id], dx: 0.1 + i as f64 / 7.0, dy: 0.0 }).unwrap();
            let before = serde_json::to_value(engine.project()).unwrap();
            engine.execute(Command::SetTerminalLevels { sheet_id, entity_id: id, levels: 2 }).unwrap();
            engine.undo().unwrap().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        }
    }

    /// Taking back an agent's move only moves the part back by the same distance: a colour the user changed and a move the user made afterwards both stay.
    /// エージェントの移動を巻き戻すと、同じ距離だけ戻る。利用者がそのあと変えた色や、そのあとの移動は残る。
    #[test]
    fn reverting_a_move_keeps_later_edits_of_the_same_part() {
        let (mut engine, sheet_id) = test_engine();
        let id = put(&mut engine, sheet_id, sample_wire());
        let start = engine.undo_depth();
        let ids = vec![id];
        engine
            .execute_as(Command::MoveEntities { sheet_id, ids: ids.clone(), dx: 10.0, dy: 0.0 }, EditOrigin::Agent)
            .unwrap();
        let end = engine.undo_depth();
        let mut edited = engine.project().sheets[0].entities[&id].clone();
        if let Entity::Wire(w) = &mut edited {
            w.color = "blue".into();
        }
        engine.execute(Command::UpdateEntity { sheet_id, entity: edited }).unwrap();
        engine.execute(Command::MoveEntities { sheet_id, ids, dx: 0.0, dy: 5.0 }).unwrap();
        let user = serde_json::to_value(engine.project()).unwrap();

        engine.revert_range(start, end, EditOrigin::Agent).unwrap().unwrap();

        let Entity::Wire(w) = &engine.project().sheets[0].entities[&id] else { panic!("配線ではない") };
        assert_eq!((w.color.as_str(), w.points[0]), ("blue", Point::new(10.0, 15.0)));
        engine.undo().unwrap().unwrap();
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), user);
    }

    /// When one edit names the same wire or panel part twice, undoing it brings back the value from before the edit.
    /// 1回の編集で同じ配線や盤の部品を2回指定しても、元に戻すと編集前の値に戻る。
    #[test]
    fn an_edit_that_names_one_object_twice_undoes_to_the_first_value() {
        let (mut engine, sheet_id) = test_engine();
        let wire_id = put(&mut engine, sheet_id, sample_wire());
        let footprint_id = put(
            &mut engine,
            sheet_id,
            serde_json::from_value(serde_json::json!({
                "kind": "footprint", "id": Uuid::new_v4(), "at": {"x": 1.0, "y": 1.0}, "w": 5.0, "h": 5.0, "item_no": 7
            }))
            .unwrap(),
        );
        let before = serde_json::to_value(engine.project()).unwrap();
        let lengths = [1.0, 2.0]
            .map(|m| WireLength { wire_id, length_m: Some(m), source: Default::default() })
            .to_vec();
        let numbers = [1, 2].map(|n| PanelItemNumber { footprint_id, item_no: Some(n) }).to_vec();
        for command in [Command::SetWireLengths { sheet_id, lengths }, Command::SetPanelItemNumbers { sheet_id, numbers }] {
            engine.execute(command).unwrap();
            engine.undo().unwrap().unwrap();
            assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
        }
    }

    /// Taking back an agent's removal of a study case is refused when the user has since made another case with the same name.
    /// エージェントが削除した計算ケースと同じ名前のケースを利用者がそのあと作っていたら、削除の巻き戻しは断り、何も変えない。
    #[test]
    fn a_revert_that_would_repeat_a_study_case_name_is_refused() {
        let (mut engine, _) = test_engine();
        let case = |name: &str| -> SimCase {
            serde_json::from_value(serde_json::json!({"id": Uuid::new_v4(), "name": name})).unwrap()
        };
        let old = case("起動時");
        engine.execute(Command::SetSimCase { case: old.clone(), at: None }).unwrap();
        let start = engine.undo_depth();
        engine.execute_as(Command::RemoveSimCase { id: old.id }, EditOrigin::Agent).unwrap();
        let end = engine.undo_depth();
        engine.execute(Command::SetSimCase { case: case("起動時"), at: None }).unwrap();
        let before = serde_json::to_value(engine.project()).unwrap();

        let err = engine.revert_range(start, end, EditOrigin::Agent).unwrap_err();

        assert!(matches!(err, CoreError::RevertConflict(_)), "{err}");
        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before);
    }

    /// A sheet id sent from outside that is not a UUID, or is the all-zero UUID, is refused and no sheet is added.
    /// 外部から送られたシートのidがUUIDでないときと、すべて0のUUIDのときは断り、シートを追加しない。
    #[test]
    fn a_malformed_sheet_id_is_refused() {
        let json = |id: &str| {
            serde_json::json!({"type": "add_sheet", "id": id, "name": "S2", "size": "A3", "orientation": "Landscape"})
        };
        for bad in ["", "sheet-2", "1111-2222"] {
            assert!(serde_json::from_value::<Command>(json(bad)).is_err(), "{bad}");
        }
        let (mut engine, _) = test_engine();
        let nil = serde_json::from_value(json("00000000-0000-0000-0000-000000000000")).unwrap();
        assert!(matches!(engine.execute(nil), Err(CoreError::InvalidCommand(_))));
        assert_eq!(engine.project().sheets.len(), 1);
    }

    /// 固定の種から同じ並びを作る乱数 (xorshift64)。
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n.max(1) as u64) as usize
        }
        fn id(&mut self) -> Uuid {
            Uuid::from_u128(((self.below(usize::MAX) as u128) << 64) | self.below(usize::MAX) as u128)
        }
        fn step(&mut self) -> f64 {
            (self.below(9) as f64 - 4.0) * 2.5
        }
        fn pick<T: Clone>(&mut self, items: &[T]) -> Option<T> {
            (!items.is_empty()).then(|| items[self.below(items.len())].clone())
        }
    }

    /// いまの図面に使える編集を1つ作る (断られる指定も混ざる)。`made`は自分で置いた要素のid。
    fn random_command(rng: &mut Rng, project: &Project, made: &mut Vec<EntityId>) -> Command {
        let sheets: Vec<SheetId> = project.sheets.iter().map(|s| s.id).collect();
        let sheet_id = rng.pick(&sheets).expect("シートは1枚以上");
        let sheet = project.sheet(sheet_id).unwrap();
        let here: Vec<EntityId> = made.iter().copied().filter(|id| sheet.entities.contains_key(id)).collect();
        let target = rng.pick(&here).unwrap_or_else(Uuid::nil);
        let of_kind = |test: fn(&Entity) -> bool| -> Vec<EntityId> {
            here.iter().copied().filter(|id| test(&sheet.entities[id])).collect()
        };
        let wires = of_kind(|e| matches!(e, Entity::Wire(_)));
        let terminals = of_kind(
            |e| matches!(e, Entity::Symbol(s) if crate::terminal_chart::is_terminal_block(&s.symbol_id)),
        );
        let wire = rng.pick(&wires).unwrap_or_else(Uuid::nil);
        let terminal = rng.pick(&terminals).unwrap_or_else(Uuid::nil);
        let name = |rng: &mut Rng| format!("n{}", rng.below(5));
        let footprints = of_kind(|e| matches!(e, Entity::Footprint(_)));
        // 半分はグリッド外の位置と移動量 (足して引くと端数が残る値) にする
        let off = if rng.below(2) == 0 { 0.1 } else { 0.0 };
        match rng.below(68) {
            0..=8 => {
                let at = Point::new(100.0 + off + rng.step() * 4.0, 100.0 + rng.step() * 4.0);
                let mut entity = match rng.below(10) {
                    0 => part("resistor", &format!("R{}", rng.below(9))),
                    1 => part("terminal_block_4p", &format!("TB{}", rng.below(9))),
                    2 => leader_note(rng.pick(&here).unwrap_or_else(Uuid::nil)),
                    3 => Entity::Footprint(Footprint {
                        device: None,
                        id: Uuid::nil(),
                        at,
                        w: 25.0,
                        h: 65.0,
                        rotation: 0,
                        reference: format!("K{}", rng.below(4)),
                        part_no: String::new(),
                        item_no: None,
                    }),
                    4 => part("relay_coil", &format!("K{}", rng.below(4))),
                    5 => part("relay_contact_no", &format!("K{}", rng.below(4))),
                    6 => part("connector_plug", &format!("CN{}", rng.below(2))),
                    7 => part("lamp", ["", "K1", "R1"][rng.below(3)]),
                    _ => sample_wire(),
                };
                let id = rng.id();
                match &mut entity {
                    Entity::Symbol(e) => (e.id, e.at) = (id, at),
                    Entity::Text(e) => (e.id, e.at) = (id, at),
                    Entity::Footprint(e) => e.id = id,
                    Entity::Wire(e) => (e.id, e.points) = (id, vec![at, at.translated(20.0, 0.0)]),
                    _ => unreachable!(),
                }
                made.push(id);
                Command::AddEntity { sheet_id, entity }
            }
            9 => {
                let id = (rng.below(2) == 0).then(|| rng.id());
                add_sheet_command(id)
            }
            10 => Command::RemoveSheet { sheet_id },
            11 => Command::DuplicateSheet { sheet_id, name: None },
            12 => Command::MoveSheet { sheet_id, index: rng.below(4) },
            13 => Command::RenameSheet { sheet_id, name: name(rng) },
            14 => {
                let title_block = TitleBlock { title: name(rng), ..sheet.title_block.clone() };
                Command::SetTitleBlock { sheet_id, title_block }
            }
            15 => Command::SetSheetAnnotationText { sheet_id, height_mm: (rng.below(2) == 0).then_some(2.5) },
            16 => Command::SetSheetWireStyle {
                sheet_id,
                weight_mm: (rng.below(2) == 0).then_some(0.5),
                hide_notes: rng.below(2) == 0,
                symbol_weight_mm: None,
                vivid_colors: rng.below(2) == 0,
                hide_numbers: rng.below(2) == 0,
            },
            17 => Command::SetSheetPaper { sheet_id, size: PaperSize::A4, orientation: Orientation::Portrait, scale: (rng.below(2) == 0).then_some(5) },
            18 => Command::SetSheetFrameTemplate { sheet_id, frame_template: (rng.below(2) == 0).then(|| name(rng)) },
            19..=20 => Command::DeleteEntities { sheet_id, ids: vec![target] },
            21..=22 => Command::MoveEntities { sheet_id, ids: vec![target, wire], dx: rng.step() + off * 3.0, dy: rng.step() },
            23 => match sheet.entities.get(&target) {
                Some(entity) => {
                    let mut entity = entity.clone();
                    entity.translate(rng.step(), 0.0);
                    Command::UpdateEntity { sheet_id, entity }
                }
                None => Command::SetWireParts { wire_parts: Vec::new() },
            },
            24 => Command::SetMechLink { link: mech_link(target, &name(rng)) },
            25 => Command::RemoveMechLink {
                entity_id: rng.pick(&project.mech_links).map_or_else(Uuid::nil, |l| l.entity_id),
            },
            26 => Command::SetWireLengths {
                sheet_id,
                // 同じ配線を2回指定することもある
                lengths: (0..2)
                    .map(|_| WireLength { wire_id: wire, length_m: Some(rng.below(5) as f64), source: Default::default() })
                    .collect(),
            },
            27 => Command::SetWireNumbers {
                sheet_id,
                numbers: vec![WireNumber { wire_id: wire, number: Some(name(rng)), fixed: Some(rng.below(2) == 0) }],
            },
            28 => Command::RenumberWires { sheet_id: None, mode: RenumberMode::Renumber, start: 1, fixed: Vec::new(), wires: Vec::new() },
            29 => Command::SetSimCase {
                case: SimCase {
                    id: rng.pick(&project.sim_cases).map_or_else(|| rng.id(), |c| c.id),
                    name: name(rng),
                    open_switches: Vec::new(),
                    overrides: Default::default(),
                    faults: Vec::new(),
                    operated: Vec::new(),
                },
                at: None,
            },
            30 => Command::RemoveSimCase { id: rng.pick(&project.sim_cases).map_or_else(Uuid::nil, |c| c.id) },
            31 => Command::SetProjectMeta {
                name: Some(name(rng)),
                no: Some((rng.below(2) == 0).then(|| name(rng))),
                company: Some(name(rng)),
                drawing_no: Some(name(rng)),
                title: None,
            },
            32 => Command::SetFrameTemplate { frame_template: Some(name(rng)) },
            33..=34 => Command::SetTerminalLevels { sheet_id, entity_id: terminal, levels: 1 + rng.below(3) },
            35 => Command::RenumberTerminals {
                sheet_id,
                entity_id: terminal,
                start: rng.below(20) as u32,
                step: 1 + rng.below(2) as u32,
                prefix: String::new(),
            },
            36 => Command::InsertSpareTerminals {
                sheet_id,
                entity_id: terminal,
                after: None,
                count: 1,
                renumber_following: true,
            },
            37 => {
                let first = rng.below(30);
                let numbers = (rng.below(3) > 0).then(|| (first..first + 4).map(|n| n.to_string()).collect());
                Command::SetTerminalNumbers { sheet_id, entity_id: terminal, numbers }
            }
            38 => Command::TransformEntities {
                sheet_id,
                ids: vec![target],
                transform: match rng.below(4) {
                    0 => crate::transform::Transform::Rotate { pivot: None },
                    1 => crate::transform::Transform::MirrorX { pivot: None },
                    2 => crate::transform::Transform::MirrorY { pivot: None },
                    _ => crate::transform::Transform::Translate { dx: rng.step() + off, dy: rng.step() },
                },
                follow_wires: rng.below(2) == 0,
            },
            39 => {
                let (x, y) = (100.0 + rng.step() * 4.0, 100.0 + rng.step() * 4.0);
                let id = rng.id();
                made.push(id);
                Command::AddCable {
                    sheet_id,
                    cable: Cable {
                        id,
                        reference: name(rng),
                        part_no: String::new(),
                        core_count: 0,
                        sq: 0.75,
                        points: vec![Point::new(x + 10.0, y - 20.0), Point::new(x + 10.0, y + 20.0)],
                        cores: Vec::new(),
                        shield: None,
                        length_m: None,
                        run: Vec::new(),
                        device: None,
                    },
                }
            }
            40 => Command::SetSheetXrefStyle { sheet_id, style: XrefStyle::SheetName },
            41 => Command::SetPlcAssignments { assignments: Vec::new() },
            42 => Command::SetPlcSheetOptions { options: (rng.below(2) == 0).then(Default::default) },
            43 => Command::SetTextFont {
                text_font: (rng.below(2) == 0).then(|| TextFont {
                    id: "shared".into(),
                    latin: Default::default(),
                    pen_mm: None,
                    spacing: Some(0.9),
                    stretch: None,
                }),
            },
            44 => Command::SetWireParts {
                wire_parts: vec![WirePart { part_no: name(rng), color: "red".into(), sq: 0.75, note: String::new() }],
            },
            45 => Command::RenumberPanelItems { sheet_id },
            46 => {
                let footprint_id = rng.pick(&footprints).unwrap_or_else(Uuid::nil);
                let numbers =
                    (0..2).map(|_| PanelItemNumber { footprint_id, item_no: Some(rng.below(9) as u32) }).collect();
                Command::SetPanelItemNumbers { sheet_id, numbers }
            }
            47..=48 => Command::AlignFootprints { sheet_id, ids: footprints, mode: crate::panel::AlignMode::Left },
            49..=50 => Command::DistributeFootprints {
                sheet_id,
                ids: footprints,
                axis: DimAxis::Horizontal,
                pitch: (rng.below(2) == 0).then_some(33.3),
            },
            // 参照記号の付け替え (空にする・前後に空白のある値も混ぜる)
            52..=56 => match sheet.entities.get(&target) {
                Some(Entity::Symbol(symbol)) => {
                    let mut symbol = symbol.clone();
                    symbol.reference = ["", "K1", "K2 ", "R1", "R2", "CN1", "TB1"][rng.below(7)].to_string();
                    symbol.value = ["", "v1", "v2"][rng.below(3)].to_string();
                    if rng.below(3) == 0 {
                        symbol.device = None;
                    }
                    Command::UpdateEntity { sheet_id, entity: Entity::Symbol(symbol) }
                }
                _ => Command::SetPlcAssignments {
                    assignments: vec![PlcAssignment {
                        device: None,
                        id: rng.id(),
                        module_ref: format!("K{}", rng.below(4)),
                        address: String::new(),
                        signal_name: String::new(),
                        comment: String::new(),
                    }],
                },
            },
            // 貼り付け (機器idを持ったままの写し)
            57..=59 => match sheet.entities.get(&target) {
                Some(Entity::Symbol(symbol)) => {
                    let mut symbol = symbol.clone();
                    symbol.id = rng.id();
                    if rng.below(2) == 0 {
                        symbol.reference = format!("K{}", rng.below(4));
                    }
                    made.push(symbol.id);
                    Command::AddEntity { sheet_id, entity: Entity::Symbol(symbol) }
                }
                _ => Command::DuplicateSheet { sheet_id, name: None },
            },
            // 整え案のシート
            60 => {
                let (mut commands, _) = crate::variants::start_commands(sheet, 1, project.sheets.len()).unwrap();
                commands.remove(0)
            }
            64..=65 => Command::SetWireNumber {
                anchors: vec![wire],
                text: if rng.below(4) == 0 { String::new() } else { name(rng) },
                state: rng.pick(&[WireNumberState::Auto, WireNumberState::Manual, WireNumberState::Issued]),
                allow_duplicate: rng.below(2) == 0,
                change_issued: rng.below(4) != 0,
            },
            // 番号を持つ配線の貼り付け (番号の文字と表のidも写る)
            66 => match sheet.entities.get(&wire) {
                Some(Entity::Wire(source)) => {
                    let mut copy = source.clone();
                    copy.id = rng.id();
                    let (dx, dy) = (rng.step(), rng.step());
                    copy.points = copy.points.iter().map(|p| p.translated(dx, dy)).collect();
                    made.push(copy.id);
                    Command::AddEntity { sheet_id, entity: Entity::Wire(copy) }
                }
                _ => Command::SetWireParts { wire_parts: Vec::new() },
            },
            _ => Command::SetRevisions {
                sheet_id,
                revisions: vec![Revision { mark: name(rng), ..Default::default() }],
            },
        }
    }

    /// 線番の表と配線が合っていること: 番号のある配線は表の1件を指し、文字と確定の印が表と同じで、
    /// どの配線も指さない番号は表に無い。
    fn assert_number_table(project: &Project, described: &str) {
        let mut used = std::collections::BTreeSet::new();
        for sheet in &project.sheets {
            for e in sheet.entities.values() {
                let Entity::Wire(w) = e else { continue };
                let text = w.net.as_deref().map(str::trim).filter(|n| !n.is_empty());
                match w.number {
                    Some(r) => {
                        let entry = project.wire_numbers.get(&r.id).unwrap_or_else(|| panic!("表に無い番号: {described}"));
                        assert_eq!(Some(entry.text.as_str()), text, "文字: {described}");
                        assert_eq!(entry.state == WireNumberState::Issued, w.net_fixed, "確定の印: {described}");
                        used.insert(r.id);
                    }
                    None => assert_eq!(text, None, "表を指さない番号: {described}"),
                }
            }
        }
        assert_eq!(project.wire_numbers.keys().copied().collect::<std::collections::BTreeSet<_>>(), used, "{described}");
    }

    /// 機器表の約束: 参照記号のあるシンボルは参照記号と同じタグの機器を指し、無ければ指さない。
    /// 部品の無い機器はどれかのシンボルが指す。フットプリントとPLC割付は同じタグの機器が1台なら指す。
    /// 読み込みの直しで何も変わらない。
    fn assert_device_invariants(project: &Project, context: &str) {
        let mut used = std::collections::BTreeSet::new();
        let tagged = |tag: &str| {
            let found: Vec<_> = project.devices.values().filter(|d| d.tag.product == tag.trim()).map(|d| d.id).collect();
            (found.len() == 1).then(|| found[0])
        };
        for entity in project.sheets.iter().flat_map(|s| s.entities.values()) {
            match entity {
                Entity::Symbol(s) if s.reference.trim().is_empty() => assert_eq!(s.device, None, "{context}"),
                Entity::Symbol(s) => {
                    let device = s.device.and_then(|d| project.devices.get(&d));
                    assert_eq!(device.map(|d| d.tag.product.as_str()), Some(s.reference.trim()), "{context}");
                    used.extend(s.device);
                }
                Entity::Footprint(f) => assert_eq!(f.device, tagged(&f.reference), "{context}"),
                Entity::Cable(c) if c.reference.trim().is_empty() => assert_eq!(c.device, None, "{context}"),
                Entity::Cable(c) => {
                    let device = c.device.and_then(|d| project.devices.get(&d));
                    assert_eq!(device.map(|d| d.tag.product.as_str()), Some(c.reference.trim()), "{context}");
                    used.extend(c.device);
                }
                _ => {}
            }
        }
        for a in &project.plc_assignments {
            assert_eq!(a.device, tagged(&a.module_ref), "{context}");
        }
        for device in project.devices.values() {
            assert!(used.contains(&device.id) || !device.parts.is_empty(), "orphan {device:?} {context}");
        }
        for (id, placements) in crate::device_table::device_index(project).placements {
            let coil = |p: &&crate::device_table::Placement| {
                let Entity::Symbol(s) = &project.sheet(p.sheet_id).unwrap().entities[&p.entity_id] else { return false };
                !p.variant && s.symbol_id == "relay_coil"
            };
            assert!(placements.iter().filter(coil).count() <= 1, "two coils on {id} {context}");
        }
        let mut repaired = project.clone();
        crate::device_table::normalize(&mut repaired);
        assert_eq!(serde_json::to_value(&repaired).unwrap(), serde_json::to_value(project).unwrap(), "{context}");
    }

    /// 画面の写しへpatchを当てる (要素・シート・機器・PLC割付だけ)。
    fn apply_to_mirror(mirror: &mut Project, ops: &[PatchOp]) {
        for op in ops {
            match op {
                PatchOp::EntityUpserted { sheet_id, entity } => {
                    if let Some(sheet) = mirror.sheet_mut(*sheet_id) {
                        sheet.entities.insert(entity.id(), entity.clone());
                    }
                }
                PatchOp::EntityRemoved { sheet_id, id } => {
                    if let Some(sheet) = mirror.sheet_mut(*sheet_id) {
                        sheet.entities.remove(id);
                    }
                }
                PatchOp::SheetAdded { index, sheet } => mirror.sheets.insert(*index, sheet.clone()),
                PatchOp::SheetRemoved { sheet_id } => mirror.sheets.retain(|s| s.id != *sheet_id),
                PatchOp::SheetMoved { sheet_id, index } => {
                    let from = mirror.sheets.iter().position(|s| s.id == *sheet_id).unwrap();
                    let sheet = mirror.sheets.remove(from);
                    mirror.sheets.insert(*index, sheet);
                }
                PatchOp::DeviceUpserted { device } => {
                    mirror.devices.insert(device.id, device.clone());
                }
                PatchOp::DeviceRemoved { id } => {
                    mirror.devices.remove(id);
                }
                PatchOp::PlcAssignmentsReplaced { assignments } => mirror.plc_assignments = assignments.clone(),
                _ => {}
            }
        }
    }

    /// 写しの要素・機器・PLC割付がエンジンの図面と同じこと。
    fn assert_mirror(mirror: &Project, project: &Project, context: &str) {
        let parts = |p: &Project| {
            let sheets: Vec<_> = p.sheets.iter().map(|s| (s.id, &s.entities)).collect();
            serde_json::to_value((sheets, &p.devices, &p.plc_assignments)).unwrap()
        };
        assert_eq!(parts(mirror), parts(project), "{context}");
    }

    /// Over many generated edits, made one at a time or several in one batch, undone, redone and reverted, applying only the patches keeps a copy of the drawing and its device table equal to the original.
    /// 自動で作った多数の編集 (1つずつ・まとめて・元に戻す・やり直す・巻き戻す) のあいだ、patchだけを当てた写しは、図面も機器表も元と同じになる。
    #[test]
    fn patches_alone_keep_a_copy_of_the_drawing_and_its_devices_in_step() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for series in 0..60 {
            let mut project = Project::new("generated");
            project.sheets[0].id = rng.id();
            let mut engine = Engine::new(project);
            let mut mirror = engine.project().clone();
            let mut made = Vec::new();
            for step in 0..50 {
                let context = format!("series {series} step {step}");
                let commands: Vec<Command> = (0..1 + rng.below(4))
                    .map(|_| random_command(&mut rng, engine.project(), &mut made))
                    .filter(|c| !matches!(c, Command::RemoveSheet { .. }) || engine.project().sheets.len() > 2)
                    .collect();
                let before = serde_json::to_value(engine.project()).unwrap();
                let origin = if rng.below(2) == 0 { EditOrigin::Agent } else { EditOrigin::User };
                let depth = engine.undo_depth();
                match engine.execute_batch(commands.clone(), origin) {
                    Ok(patch) => apply_to_mirror(&mut mirror, &patch.ops),
                    Err(_) => {
                        assert_eq!(serde_json::to_value(engine.project()).unwrap(), before, "{context}");
                        continue;
                    }
                }
                if engine.project().sheets.is_empty() {
                    break;
                }
                assert_mirror(&mirror, engine.project(), &format!("{context} {commands:?}"));
                assert_device_invariants(engine.project(), &format!("{context} {commands:?}"));
                if engine.undo_depth() > depth && rng.below(3) == 0 {
                    let after = serde_json::to_value(engine.project()).unwrap();
                    apply_to_mirror(&mut mirror, &engine.undo().unwrap().unwrap().ops);
                    assert_mirror(&mirror, engine.project(), &format!("undo {context}"));
                    assert_eq!(serde_json::to_value(engine.project()).unwrap(), before, "undo {context}");
                    apply_to_mirror(&mut mirror, &engine.redo().unwrap().unwrap().ops);
                    assert_mirror(&mirror, engine.project(), &format!("redo {context}"));
                    assert_eq!(serde_json::to_value(engine.project()).unwrap(), after, "redo {context} {commands:?}");
                }
                if rng.below(10) == 0 {
                    let end = engine.undo_depth();
                    if let Ok(Some(reverted)) = engine.revert_range(end.saturating_sub(4), end, EditOrigin::Agent) {
                        apply_to_mirror(&mut mirror, &reverted.patch.ops);
                        assert_mirror(&mirror, engine.project(), &format!("revert {context}"));
                        if engine.project().sheets.is_empty() {
                            break;
                        }
                        assert_device_invariants(engine.project(), &format!("revert {context}"));
                    }
                }
            }
        }
    }

    /// Over many generated series of edits, some of which are reverted as agent turns, every symbol with a reference stays on a device with that tag and no empty device without a part is left.
    /// 自動で作った多数の編集の並び (一部はエージェントの編集として巻き戻す) のあいだ、参照記号のあるシンボルは同じタグの機器を指し続け、部品の無い空の機器は残らない。
    #[test]
    fn generated_edit_series_with_reverts_keep_the_device_table_consistent() {
        let mut rng = Rng(0x2545_F491_4F6C_DD1D);
        for series in 0..60 {
            let mut project = Project::new("generated");
            project.sheets[0].id = rng.id();
            let mut engine = Engine::new(project);
            let mut made = Vec::new();
            let mut start = 0;
            for step in 0..60 {
                // 巻き戻しでシートが1枚も無くなったら、その並びはそこまで
                if engine.project.sheets.is_empty() {
                    break;
                }
                let command = random_command(&mut rng, engine.project(), &mut made);
                let context = format!("series {series} step {step}: {command:?}");
                if engine.project.sheets.len() == 1 && matches!(command, Command::RemoveSheet { .. }) {
                    continue;
                }
                let origin = if rng.below(2) == 0 { EditOrigin::Agent } else { EditOrigin::User };
                if engine.execute_as(command, origin).is_ok() {
                    assert_device_invariants(engine.project(), &context);
                }
                if rng.below(15) == 0 {
                    let end = engine.undo_depth();
                    if engine.revert_range(start, end, EditOrigin::Agent).is_ok_and(|r| r.is_some()) {
                        assert_device_invariants(engine.project(), &format!("revert after {context}"));
                        if rng.below(2) == 0 {
                            engine.undo().unwrap();
                            assert_device_invariants(engine.project(), &format!("undo of revert {context}"));
                        }
                    }
                    start = engine.undo_depth();
                }
            }
        }
    }

    /// Over many generated series of edits, each undo gives back the drawing exactly as it was before that edit and each redo exactly as it was after, ids included, down to the start and back to the end.
    /// 自動で作った多数の編集の並びで、undoは毎回その編集の前の図面を、redoは後の図面を、idまで同じに戻す。最初まで戻して最後まで進められる。
    #[test]
    fn generated_edit_series_undo_to_the_start_and_redo_to_the_end() {
        let json = |engine: &Engine| serde_json::to_value(engine.project()).unwrap();
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for series in 0..40 {
            let mut project = Project::new("generated");
            project.sheets[0].id = rng.id();
            let mut engine = Engine::new(project);
            let mut made = Vec::new();
            // states[n] = 履歴がn段のときの図面
            let mut states = vec![json(&engine)];
            for step in 0..60 {
                let count = if rng.below(8) == 0 { 2 + rng.below(3) } else { 1 };
                let commands: Vec<Command> =
                    (0..count).map(|_| random_command(&mut rng, engine.project(), &mut made)).collect();
                let kept = engine.project.sheets.len();
                if kept == 1 && commands.iter().any(|c| matches!(c, Command::RemoveSheet { .. })) {
                    continue;
                }
                let described = format!("series {series} step {step}: {commands:?}");
                let before = json(&engine);
                let depth = engine.undo_depth();
                if engine.execute_batch(commands, EditOrigin::User).is_err() {
                    assert_eq!(json(&engine), before, "断った編集は何も変えない: {described}");
                    continue;
                }
                assert_number_table(engine.project(), &described);
                if engine.undo_depth() == depth {
                    continue;
                }
                assert_device_invariants(engine.project(), &described);
                states.truncate(depth + 1);
                states.push(json(&engine));
                // ときどき戻して進め、そのまま次の編集を重ねる
                if rng.below(6) == 0 {
                    engine.undo().unwrap_or_else(|e| panic!("{e}: {described}"));
                    assert_eq!(json(&engine), states[depth], "undo: {described}");
                    assert_number_table(engine.project(), &described);
                    if rng.below(2) == 0 {
                        engine.redo().unwrap_or_else(|e| panic!("{e}: {described}"));
                        assert_eq!(json(&engine), states[depth + 1], "redo: {described}");
                    }
                }
            }
            // 上のundoで残ったredoは、次の確認の範囲に含めない
            let end = engine.undo_depth();
            for depth in (0..end).rev() {
                engine.undo().unwrap_or_else(|e| panic!("{e}: series {series} depth {depth}"));
                assert_eq!(json(&engine), states[depth], "series {series} undo to {depth}");
            }
            for depth in 1..=end {
                engine.redo().unwrap_or_else(|e| panic!("{e}: series {series} depth {depth}"));
                assert_eq!(json(&engine), states[depth], "series {series} redo to {depth}");
            }
        }
    }

    /// Over many generated batches that fail at their last command, the drawing stays exactly as it was, whether it is restored from a copy or by taking the commands back.
    /// 自動で作った多数のまとめた編集を最後のコマンドで失敗させても、図面は編集の前と同じになる (写しから戻す場合も、コマンドを取り消して戻す場合も)。
    #[test]
    fn generated_batches_that_fail_leave_the_drawing_as_before() {
        let mut rng = Rng(0xD1B5_4A32_D192_ED03);
        let mut taken_back = 0;
        for series in 0..40 {
            let mut project = Project::new("generated");
            project.sheets[0].id = rng.id();
            let mut engine = Engine::new(project);
            let mut made = Vec::new();
            for step in 0..60 {
                if engine.project.sheets.is_empty() {
                    break;
                }
                let mut commands: Vec<Command> =
                    (0..1 + rng.below(3)).map(|_| random_command(&mut rng, engine.project(), &mut made)).collect();
                if engine.project.sheets.len() == 1 && commands.iter().any(|c| matches!(c, Command::RemoveSheet { .. })) {
                    continue;
                }
                let before = serde_json::to_value(engine.project()).unwrap();
                let mut failing = commands.clone();
                failing.push(Command::RenameSheet { sheet_id: Uuid::new_v4(), name: "missing".into() });
                if failing.iter().all(crate::rollback::rolls_back_by_inverse) {
                    taken_back += 1;
                }
                assert!(engine.execute_batch(failing, EditOrigin::User).is_err());
                assert_eq!(serde_json::to_value(engine.project()).unwrap(), before, "series {series} step {step}: {commands:?}");
                commands.truncate(1);
                let _ = engine.execute(commands.remove(0));
            }
        }
        assert!(taken_back > 100, "コマンドを取り消して戻す場合が足りない: {taken_back}");
    }

    /// 必ず断られるコマンド。
    fn refused_command(rng: &mut Rng, project: &Project) -> Command {
        let sheet_id = project.sheets[0].id;
        match rng.below(5) {
            0 => Command::RenameSheet { sheet_id: Uuid::new_v4(), name: "missing".into() },
            1 => Command::UpdateEntity { sheet_id, entity: sample_wire() },
            2 => Command::AddEntity { sheet_id, entity: leader_note(Uuid::new_v4()) },
            3 => Command::MoveEntities { sheet_id: Uuid::new_v4(), ids: Vec::new(), dx: 2.5, dy: 0.0 },
            _ => Command::SetTerminalNumbers { sheet_id, entity_id: Uuid::new_v4(), numbers: None },
        }
    }

    /// 前の内容が残りやすい図面: 図面に無い要素を指す対応付けと、線番の無い配線の確定の印がある。`by_connection`なら
    /// 線番を接続ごとに付ける。戻り値の要素は、対応付けが指すidを持つ、まだ置いていない部品。
    fn drawing_with_leftovers(rng: &mut Rng, by_connection: bool) -> (Engine, Vec<Entity>) {
        let mut project = Project::new("generated");
        project.sheets[0].id = rng.id();
        if by_connection {
            let mut rule = serde_json::to_value(&project.wire_numbering).unwrap();
            rule["scope"] = "connection".into();
            project.wire_numbering = serde_json::from_value(rule).unwrap();
        }
        let mut line = sample_wire();
        if let Entity::Wire(w) = &mut line {
            (w.id, w.net, w.net_fixed) = (rng.id(), None, true);
        }
        project.sheets[0].entities.insert(line.id(), line);
        let mut absent = Vec::new();
        for n in 0..3 {
            let mut entity = sample_wire();
            entity.set_id(rng.id());
            project.mech_links.push(mech_link(entity.id(), &format!("L{n}")));
            absent.push(entity);
        }
        (Engine::new(project), absent)
    }

    /// Over many generated drawings, a batch that fails at any position and for any reason, an undo that fails part way and a single edit that is refused all leave the drawing exactly as it was.
    /// 自動で作った多数の図面で、まとめた編集がどの位置でどの理由で失敗しても、元に戻す操作が途中で失敗しても、1つの編集が断られても、図面は前とまったく同じになる。
    #[test]
    fn any_failure_leaves_a_generated_drawing_as_before() {
        // 保存しない値 (配線の優先順) も比べる
        let state = |engine: &Engine| (serde_json::to_value(engine.project()).unwrap(), format!("{:?}", engine.project()));
        let mut rng = Rng(0xA076_1D64_78BD_642F);
        let (mut taken_back, mut steps_back, mut refused) = (0, 0, 0);
        for series in 0..40 {
            let (mut engine, absent) = drawing_with_leftovers(&mut rng, series % 2 == 0);
            let mut made: Vec<EntityId> = engine.project().sheets[0].entities.keys().copied().collect();
            for step in 0..40 {
                if engine.project.sheets.is_empty() {
                    break;
                }
                let sheet_id = engine.project().sheets[0].id;
                let mut commands: Vec<Command> = (0..1 + rng.below(4))
                    .map(|_| match rng.below(6) {
                        0 => Command::AddEntity { sheet_id, entity: rng.pick(&absent).unwrap() },
                        1 => {
                            let ids: Vec<EntityId> = made.iter().copied().chain([Uuid::nil()]).collect();
                            let numbers = (0..3)
                                .map(|n| WireNumber {
                                    wire_id: rng.pick(&ids).unwrap(),
                                    number: Some(format!("w{n}")),
                                    fixed: None,
                                })
                                .collect();
                            Command::SetWireNumbers { sheet_id, numbers }
                        }
                        _ => random_command(&mut rng, engine.project(), &mut made),
                    })
                    .collect();
                if engine.project.sheets.len() == 1 && commands.iter().any(|c| matches!(c, Command::RemoveSheet { .. })) {
                    continue;
                }
                let context = format!("series {series} step {step}: {commands:?}");
                let (before, revision, depth) = (state(&engine), engine.revision(), engine.undo_depth());

                let mut failing = commands.clone();
                failing.insert(rng.below(failing.len() + 1), refused_command(&mut rng, engine.project()));
                taken_back += usize::from(failing.iter().all(crate::rollback::rolls_back_by_inverse));
                assert!(engine.execute_batch(failing, EditOrigin::User).is_err(), "{context}");
                assert_eq!(state(&engine), before, "batch {context}");

                let single = commands.remove(0);
                match engine.execute(single) {
                    Err(_) => {
                        refused += 1;
                        assert_eq!(state(&engine), before, "single {context}");
                        assert_eq!((engine.revision(), engine.undo_depth()), (revision, depth), "single {context}");
                    }
                    Ok(_) if engine.undo_depth() > depth => {
                        let after = state(&engine);
                        let mut back = engine.undo_stack.iter().last().unwrap().inverse.clone();
                        let missing = Command::RenameSheet { sheet_id: Uuid::new_v4(), name: "missing".into() };
                        back.insert(rng.below(back.len() + 1), missing);
                        steps_back += usize::from(back.iter().all(crate::rollback::rolls_back_by_inverse));
                        assert!(engine.apply_restoring(&back).is_err(), "{context}");
                        assert_eq!(state(&engine), after, "failed undo {context}");
                        engine.undo().unwrap().unwrap();
                        assert_eq!(state(&engine), before, "undo {context}");
                        engine.redo().unwrap().unwrap();
                        assert_eq!(state(&engine), after, "redo {context}");
                    }
                    Ok(_) => {}
                }
            }
        }
        assert!(taken_back > 100 && steps_back > 100 && refused > 100, "{taken_back} {steps_back} {refused}");
    }
}
