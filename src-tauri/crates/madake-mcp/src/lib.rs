//! madake-mcp: MadakeCADに内蔵されるMCPサーバー。
//!
//! Streamable HTTP (127.0.0.1:port/mcp) で公開し、Claude Code / Claude Desktop等の
//! MCPクライアントが起動中のMadakeCADドキュメントを直接読み書きできる。
//! 全ての編集はmadake-coreのCommandエンジンを通るため、UI操作と同じundo/redo履歴に乗り、
//! patchブロードキャスト経由でUIにリアルタイム反映される。

pub mod agent;
mod auto_draw;
pub mod derived;
mod kept_records;
mod operations;
pub mod link_api;
mod session;
pub mod tool_bridge;
pub use auto_draw::DraftSourceInfo;

pub use operations::sheet_of;
use madake_core::{localized, Lang, Localize};
use derived::Snapshot;
pub use session::{DocumentSource, FileState};

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use madake_core::macros::Mirror;
use madake_core::number_table::printed_plan;
use madake_core::{resolve_symbol, sheet_symbol_defs, Command, EditOrigin, Engine, Entity, Patch, Point, SymbolInstance, Wire};
use axum::response::IntoResponse;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{ErrorData, ServerCapabilities, ServerInfo};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use rmcp::{tool, tool_handler, tool_router, ServerHandler};
use tokio::sync::broadcast;
use uuid::Uuid;

/// UI(Tauri)とMCPが共有するドキュメント状態。
/// 部品DB (グローバル共有マスタ)。UI/MCP/Link API共通。
pub type SharedParts = Arc<Mutex<madake_core::parts::PartsDb>>;

/// 部品DBを開いて共有ハンドルにする。
pub fn open_parts(path: &std::path::Path) -> Result<SharedParts, madake_core::parts::PartsError> {
    Ok(Arc::new(Mutex::new(madake_core::parts::PartsDb::open(path)?)))
}

/// 部品表 (BOM拡張) の引き当て表を部品DBから作る。UI・MCP・Link APIの帳票出力が共通で使う。
/// 部品DBが読めなければ空の表 (部品表のカタログ欄が空欄になるだけで、出力は止めない)。
pub fn bom_catalog(
    project: &madake_core::model::Project,
    parts: &SharedParts,
) -> madake_core::reports::BomCatalog {
    let numbers = madake_core::reports::bom_part_numbers(project);
    let db = parts.lock().unwrap();
    db.bom_catalog(numbers.iter().map(String::as_str)).unwrap_or_else(|e| {
        eprintln!("部品表の引き当てに部品DBを使えませんでした: {e}");
        Default::default()
    })
}

#[derive(Clone)]
pub struct SharedDoc {
    pub engine: Arc<Mutex<Engine>>,
    /// 全patchの配信チャネル。Tauri側が購読しwebviewへ転送する。
    pub patches: broadcast::Sender<Patch>,
    /// 実行中のエージェントターン数。`>0`の間にMCP経由で届いた編集は
    /// [`EditOrigin::Agent`]として記録する(入口はUI・外部クライアントと共通なので
    /// 時間で見分ける)。
    agent_turns: Arc<AtomicUsize>,
    /// 応答を中断した回数 ([`SharedDoc::cancel_agent_calls`])。
    agent_cancels: Arc<AtomicUsize>,
    /// エージェントのツール呼び出しのための写しなら、呼び出した時点の`agent_cancels`。
    agent_call: Option<usize>,
    /// 保存先・保存した内容・図面のid ([`session`])。ロックはエンジンより後に取る。
    session: Arc<Mutex<session::Session>>,
    /// 保存・図面の置き換えの知らせ。
    file_changes: broadcast::Sender<()>,
    /// ファイルの読み書きと図面の置き換えを1つずつにするロック ([`SharedDoc::lock_files`])。
    files: Arc<Mutex<()>>,
    /// 版ごとの計算結果 ([`derived`])。
    derived_cache: Arc<derived::DerivedCache>,
    /// 同時に動かす重い処理の数の上限 ([`SharedDoc::calculate`])。
    gate: Arc<derived::Gate>,
    /// ファイルへの書き出しを1つずつにするロック ([`SharedDoc::lock_exports`])。
    exports: Arc<Mutex<()>>,
}

impl SharedDoc {
    pub fn new(engine: Engine) -> Self {
        let (patches, _) = broadcast::channel(256);
        let session = Arc::new(Mutex::new(session::Session::new(&engine)));
        Self {
            engine: Arc::new(Mutex::new(engine)),
            patches,
            agent_turns: Arc::new(AtomicUsize::new(0)),
            agent_cancels: Arc::default(),
            agent_call: None,
            session,
            file_changes: broadcast::channel(16).0,
            files: Arc::default(),
            derived_cache: Arc::default(),
            gate: Arc::default(),
            exports: Arc::default(),
        }
    }

    /// MCPツール経由の編集の入口。
    ///
    /// 由来はエージェントのターン実行中なら[`EditOrigin::Agent`]、そうでなければ
    /// 外部MCPクライアントとみなして[`EditOrigin::Mcp`]。
    pub fn execute(&self, cmd: Command) -> madake_core::Result<Patch> {
        self.execute_as(cmd, self.mcp_origin())
    }

    /// UI(Tauri IPC)からの編集の入口。由来は[`EditOrigin::User`]。
    pub fn execute_user(&self, cmd: Command) -> madake_core::Result<Patch> {
        self.execute_as(cmd, EditOrigin::User)
    }

    /// 外部クライアント(Link API・madake CLI・FreeCADアドオン)からの編集の入口。
    /// 由来は[`EditOrigin::Mcp`]。
    pub fn execute_external(&self, cmd: Command) -> madake_core::Result<Patch> {
        self.execute_as(cmd, EditOrigin::Mcp)
    }

    /// 図面の編集の共通の入口。`run`をエンジンのロックの中で行い、patchを知らせて、前の版の計算結果を捨てる。
    /// 知らせはロックの中で送る。ロックを放してから送ると、続く編集の知らせに追い越されて、画面が編集を取りこぼす。
    /// `run`のpatchが空 (何も変わらなかった) でも知らせる。
    pub(crate) fn edit<E>(&self, run: impl FnOnce(&mut Engine) -> Result<Patch, E>) -> Result<Patch, E> {
        self.edit_with(|engine| run(engine).map(|patch| (Some(patch), ()))).map(|(patch, ())| patch.expect("patchは必ずある"))
    }

    /// [`Self::edit`]と同じで、`run`の結果も返す。patchがNoneなら図面は変わっていない (知らせない)。
    pub(crate) fn edit_with<T, E>(
        &self,
        run: impl FnOnce(&mut Engine) -> Result<(Option<Patch>, T), E>,
    ) -> Result<(Option<Patch>, T), E> {
        let mut engine = self.engine.lock().unwrap();
        let (patch, value) = run(&mut engine)?;
        if let Some(patch) = &patch {
            let _ = self.patches.send(patch.clone());
            self.derived_cache.retire(engine.revision());
        }
        Ok((patch, value))
    }

    /// `snapshot`から作った計画を1回の編集として適用する。計画の間に図面が変わっていればNone (計画し直す)。
    /// 図面そのものが置き換わっていれば、頼まれた図面ではないのでエラー。
    fn apply_plan(
        &self,
        (revision, drawing): (u64, u64),
        commands: Vec<Command>,
        origin: EditOrigin,
    ) -> Result<Option<Patch>, String> {
        let applied = self.edit_with(|engine| {
            if engine.drawing_revision() != drawing {
                return Err("計算中に別の図面へ置き換わったため、何も変更しませんでした。開いている図面を確認して、もう一度実行してください".to_string());
            }
            // エンジンのロックの中で見るので、中断の時点の履歴に入るか、適用しないかのどちらかになる
            if self.agent_call.is_some_and(|at| at != self.agent_cancels.load(Ordering::SeqCst)) {
                return Err("AIの応答が中断されたため、何も変更しませんでした。必要な場合は、もう一度実行してください".to_string());
            }
            if engine.revision() != revision {
                return Ok((None, ()));
            }
            engine.execute_batch(commands, origin).map(|patch| (Some(patch), ())).map_err(|e| e.to_string())
        })?;
        Ok(applied.0)
    }

    /// 由来を明示してコマンドを実行し、patchをブロードキャストする。
    pub fn execute_as(&self, cmd: Command, origin: EditOrigin) -> madake_core::Result<Patch> {
        self.edit(|engine| engine.execute_as(cmd, origin))
    }

    /// いまMCP経由で届いた編集に付ける由来。
    pub fn mcp_origin(&self) -> EditOrigin {
        if self.agent_turns.load(Ordering::SeqCst) > 0 {
            EditOrigin::Agent
        } else {
            EditOrigin::Mcp
        }
    }

    /// エージェントのターン実行が始まった([`madake_agent::DocBridge`]から呼ばれる)。
    pub fn begin_agent_turn(&self) {
        self.agent_turns.fetch_add(1, Ordering::SeqCst);
    }

    /// エージェントのターン実行が終わった(中断時も必ず呼ばれる)。
    pub fn end_agent_turn(&self) {
        let _ = self
            .agent_turns
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
    }

    /// 応答を中断した。計算中のツールの計画は、これ以降は適用しない。
    pub fn cancel_agent_calls(&self) {
        self.agent_cancels.fetch_add(1, Ordering::SeqCst);
    }

    /// これから始めるツールの呼び出しに使う写し。応答中に呼ばれたものなら、中断のあとに計画を適用しない
    /// (適用すると、中断した応答の範囲の外に編集が入り、応答ごと元に戻せない)。
    pub fn for_tool_call(&self) -> SharedDoc {
        let agent_call =
            (self.mcp_origin() == EditOrigin::Agent).then(|| self.agent_cancels.load(Ordering::SeqCst));
        SharedDoc { agent_call, ..self.clone() }
    }

    /// 開始テンプレートをシートへ適用する(**1回の編集** = undo一発で戻る)。
    ///
    /// 由来は呼び出し経路で決まる: UI=[`EditOrigin::User`]、エージェント/外部=
    /// [`Self::mcp_origin`]。
    pub fn apply_template(
        &self,
        template_id: &str,
        sheet_id: Uuid,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.edit(|engine| madake_core::templates::apply(engine, template_id, sheet_id, origin))
    }

    /// 複数コマンドを**1回の編集**として実行し、patchをブロードキャストする (undo一発)。
    pub fn execute_batch_as(
        &self,
        cmds: Vec<Command>,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.edit(|engine| engine.execute_batch(cmds, origin))
    }

    /// 配線の引き直し。設定を確かめてから、シートの写しと版番号 ([`Engine::revision`]) を取ってロックを放し、
    /// ロックの外で計画を作る (大きな図面でも他の操作を待たせない)。適用はもう一度ロックを取り、版番号が
    /// 変わっていなければ消す配線と新しい配線を **1回の編集** (undo一発) として実行する。変わっていれば
    /// (計画中に部品が動くと端がピンから外れるので) 計画を作り直す。3回続けて変わったらエラー。
    /// FreeCADと対応付けた配線 ([`madake_core::Project::mech_links`]) を含むかたまりは動かさない。
    /// 返すJSONは `{ rerouted, unchanged: [{net, reason}], wires: {target, changed}, no_route_wires, kept_wires,
    /// before, after, wire_length_mm: {before, after} }` (図面を変えたときは適用後の`revision`も)。
    /// `after`の整えメトリクスは計画を当てた写しのシートで測る (本物の変更はコマンドだけが行う)。
    /// 変えるものが無い (消す配線も足す配線も無い) ときは空のバッチを実行せず、`rerouted`は空で返す。
    pub fn reroute_wires(
        &self,
        sheet_id: Uuid,
        options: &madake_core::route::RerouteOptions,
        origin: EditOrigin,
    ) -> Result<serde_json::Value, String> {
        options.route.validate()?;
        // 利用者の操作では、欠陥・交差・曲がりの順に比べて、今より悪い形には置き換えない
        let options = &madake_core::route::RerouteOptions { keep_simpler: true, ..options.clone() };
        // 最初に計画した図面。途中で置き換わったら、別の図面へは適用しない
        let mut drawing = None;
        for _ in 0..3 {
            let (planned_on, project, sheet, mut protected) = {
                let Snapshot { project, revision, drawing: now } = self.snapshot();
                let planned_on = (revision, *drawing.get_or_insert(now));
                let sheet = project
                    .sheet(sheet_id)
                    .ok_or_else(|| format!("sheet not found: {sheet_id}"))?
                    .clone();
                let protected = kept_records::pointed_from_outside(&project);
                (planned_on, project, sheet, protected)
            };
            let defs = sheet_symbol_defs(&sheet);
            let records = kept_records::Records::of(&project);
            // 接続に記録した内容が当たらなくなるかたまりは残し、計画を作り直す (残すかたまりは毎回増えるので終わる)
            let (plan, after_sheet) = loop {
                let plan = madake_core::route::plan_reroute(&sheet, &defs, options, &protected)?;
                let mut after_sheet = sheet.clone();
                for id in &plan.remove {
                    after_sheet.entities.remove(id);
                }
                for e in &plan.add {
                    after_sheet.entities.insert(e.id(), e.clone());
                }
                let lost = records.lost(&project, &after_sheet);
                let wires = lost.iter().flat_map(|r| &r.wires).map(|(_, wire)| *wire);
                let more: Vec<Uuid> = wires.filter(|id| plan.remove.contains(id)).collect();
                if more.is_empty() {
                    break (plan, after_sheet);
                }
                protected.extend(more);
            };
            let before = madake_core::tidy::tidy_metrics(&printed_plan(&project, &sheet), &defs);
            let length_before = total_wire_length_mm(&sheet);
            let nothing = plan.remove.is_empty() && plan.add.is_empty();
            let after = madake_core::tidy::tidy_metrics(&printed_plan(&project, &after_sheet), &defs);
            // 写しを持ったまま適用すると、図面全体の複製が要る
            drop(project);
            let length_after = total_wire_length_mm(&after_sheet);
            // 同じネットが何度も出る (配線のかたまりごとに調べる) ので、(ネット, 理由) の重複を省く。
            // 「選ばれなかった」ネットは頼まれていないので返さない
            let mut unchanged: Vec<serde_json::Value> = Vec::new();
            let mut seen = std::collections::BTreeSet::new();
            for (net, reason) in &plan.unchanged {
                if reason == "not selected" || !seen.insert((net.clone(), reason.clone())) {
                    continue;
                }
                unchanged.push(serde_json::json!({ "net": net, "reason": reason }));
            }
            let mut reply = serde_json::json!({
                "wires": { "target": plan.target_wires, "changed": plan.changed_wires },
                "no_route_wires": plan.no_route_wires,
                "kept_wires": plan.kept_wires,
                "rerouted": if nothing { Vec::new() } else { plan.rerouted.clone() },
                "unchanged": unchanged,
                "before": before,
                "after": after,
                "wire_length_mm": { "before": length_before, "after": length_after },
            });
            let mut commands = Vec::new();
            if !nothing {
                if !plan.remove.is_empty() {
                    commands.push(Command::DeleteEntities { sheet_id, ids: plan.remove.clone() });
                }
                for entity in plan.add {
                    commands.push(Command::AddEntity { sheet_id, entity });
                }
            }
            if commands.is_empty() {
                return Ok(reply);
            }
            if let Some(patch) = self.apply_plan(planned_on, commands, origin)? {
                reply["revision"] = serde_json::json!(patch.revision);
                return Ok(reply);
            }
        }
        Err("引き直しの計算中に図面が何度も変わったため、引き直しをやめました。もう一度実行してください".to_string())
    }

    /// 部品の並べ直し。設定を確かめてから、シートの写し・版番号・図枠・名前の使用状況を取ってロックを放し、
    /// ロックの外で計画 ([`madake_core::arrange::plan_arrange`]) を作る。適用はもう一度ロックを取り、版番号が
    /// 変わっていなければ **1回の編集** (undo一発) として実行する。変わっていれば計画を作り直し、3回続けて
    /// 変わったらエラー。コマンドの順は 消す配線 → 移動 → 形の置き換え → 足す配線。
    /// 変えるものが無いときは空のバッチを実行しない。
    /// 返すJSONは `{ moved, columns, rows, routed, labelled: [{net, label}], kept_shape: [ネット名], before, after,
    /// wire_length_mm: {before, after}, size_mm: {before: [w, h], after: [w, h]} }`。
    /// `before`は元のシート、`after`は計画を当てた写しのシートで測る。
    pub fn arrange_sheet(
        &self,
        sheet_id: Uuid,
        options: &madake_core::arrange::ArrangeOptions,
        origin: EditOrigin,
    ) -> Result<serde_json::Value, String> {
        self.arrange_sheet_with(sheet_id, options, origin, || {})
    }

    /// シートの整え指標。ほかのシートから借りて印字する線番の文字も数える。
    pub fn tidy_report(&self, sheet_id: Uuid) -> Result<madake_core::tidy::TidyReport, String> {
        let project = self.snapshot().project;
        let sheet = project.sheet(sheet_id).ok_or_else(|| format!("sheet not found: {sheet_id}"))?;
        let printed = madake_core::number_table::printed_sheet(&project, sheet);
        Ok(madake_core::tidy::tidy_report(&printed, &sheet_symbol_defs(sheet)))
    }

    /// [`Self::arrange_sheet`] の本体。`between` は計画を作った後、適用のロックを取る前に呼ばれる
    /// (試験で、その間に図面が変わった場合を作るため。普段は [`Self::arrange_sheet`] を使う)。
    #[doc(hidden)]
    pub fn arrange_sheet_with(
        &self,
        sheet_id: Uuid,
        options: &madake_core::arrange::ArrangeOptions,
        origin: EditOrigin,
        mut between: impl FnMut(),
    ) -> Result<serde_json::Value, String> {
        options.validate()?;
        let mut drawing = None;
        for _ in 0..3 {
            let (planned_on, project, sheet, ctx) = {
                let Snapshot { project, revision, drawing: now } = self.snapshot();
                let planned_on = (revision, *drawing.get_or_insert(now));
                let sheet = project
                    .sheet(sheet_id)
                    .ok_or_else(|| format!("sheet not found: {sheet_id}"))?
                    .clone();
                let protected: Vec<Uuid> = project.mech_links.iter().map(|l| l.entity_id).collect();
                let template = madake_core::frame_template::for_sheet(&project, &sheet);
                // 表題欄はテンプレートの隅に置かれ、改訂欄の行を上に積む
                let (frame, title_block) = madake_core::arrange::frame_areas(&template, &sheet);
                // 使用中の名前: 全シートのネットラベルと、置かれたシンボルのネット名
                let mut taken_names: Vec<String> = Vec::new();
                for sh in &project.sheets {
                    let defs = sheet_symbol_defs(sh);
                    let idx = madake_core::symbol::DefIndex::new(&defs);
                    for e in sh.entities.values() {
                        match e {
                            Entity::NetLabel(l) => taken_names.push(l.name.clone()),
                            Entity::Symbol(sym) => {
                                if let Some(net) = idx.get(sym).and_then(|d| d.net_name().map(str::to_string)) {
                                    taken_names.push(net);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                taken_names.sort();
                taken_names.dedup();
                let tag_dests = madake_core::xref::sheet_tag_dests(&project, sheet_id);
                let ctx = madake_core::arrange::ArrangeContext { protected, frame, title_block, taken_names, tag_dests };
                (planned_on, project, sheet, ctx)
            };
            let defs = sheet_symbol_defs(&sheet);
            let plan = madake_core::arrange::plan_arrange(&sheet, &defs, options, &ctx)?;
            let before = madake_core::tidy::tidy_metrics(&printed_plan(&project, &sheet), &defs);
            let length_before = total_wire_length_mm(&sheet);
            let after_sheet = plan.after.clone().unwrap_or_else(|| sheet.clone());
            let records = kept_records::Records::of(&project);
            let lost: Vec<String> = records.lost(&project, &after_sheet).iter().map(|r| format!("{} - {}", r.from, r.to)).collect();
            if !lost.is_empty() {
                return Err(format!(
                    "長さや端末処理を記録した接続の両端の組み合わせが変わるため、並べ直せません: {}",
                    lost.join(", ")
                ));
            }
            let after = madake_core::tidy::tidy_metrics(&printed_plan(&project, &after_sheet), &defs);
            let faults = kept_records::carry_faults(&project, &sheet, &after_sheet)?;
            // 写しを持ったまま適用すると、図面全体の複製が要る
            drop(project);
            let length_after = total_wire_length_mm(&after_sheet);
            let labelled: Vec<serde_json::Value> = plan
                .labelled
                .iter()
                .map(|(net, label)| serde_json::json!({ "net": net, "label": label }))
                .collect();
            let mut reply = serde_json::json!({
                "moved": plan.moved,
                "columns": plan.columns,
                "rows": plan.rows,
                "routed": plan.routed,
                "labelled": labelled,
                "kept_shape": plan.kept_shape,
                "before": before,
                "after": after,
                "wire_length_mm": { "before": length_before, "after": length_after },
                "size_mm": {
                    "before": [plan.size_before.0, plan.size_before.1],
                    "after": [plan.size_after.0, plan.size_after.1],
                },
            });
            let mut commands = Vec::new();
            if !plan.remove.is_empty() {
                commands.push(Command::DeleteEntities { sheet_id, ids: plan.remove.clone() });
            }
            for (ids, dx, dy) in &plan.moves {
                commands.push(Command::MoveEntities { sheet_id, ids: ids.clone(), dx: *dx, dy: *dy });
            }
            for entity in &plan.updates {
                commands.push(Command::UpdateEntity { sheet_id, entity: entity.clone() });
            }
            for entity in &plan.add {
                commands.push(Command::AddEntity { sheet_id, entity: entity.clone() });
            }
            commands.extend(faults);
            if commands.is_empty() {
                return Ok(reply);
            }
            between();
            if let Some(patch) = self.apply_plan(planned_on, commands, origin)? {
                reply["revision"] = serde_json::json!(patch.revision);
                return Ok(reply);
            }
        }
        Err("並べ直しの計算中に図面が何度も変わったため、並べ直しをやめました。もう一度実行してください".to_string())
    }

    /// 元の図のファイルを読む。ファイルは読むだけで書き換えない。読めないときは場所を入れた文で断る。
    fn load_draft_source(source_path: &str) -> Result<madake_core::model::Project, String> {
        let path = auto_draw::expand_home(source_path);
        madake_core::io::load_project(&path).map_err(|e| format!("cannot read the source file {}: {e}", path.display()))
    }

    /// 機能シートの下書き。元の図 (`source_path`) を読み、開いているプロジェクトの写しと版番号を取ってロックを放し、
    /// ロックの外で計画 ([`madake_core::draft::plan_function_sheet`]) を作る。適用はもう一度ロックを取り、版番号が
    /// 変わっていなければ組み立て済みのシートを **1回の編集** (`RestoreSheet` 1つ。undo一発でシートごと消える) として
    /// 末尾へ加える。変わっていれば計画を作り直し、3回続けて変わったらエラー。元のファイルは書き換えない。
    /// 返すJSONは計画 ([`madake_core::draft::DraftPlan`]) の項目 + `sheet_id` + `metrics` (新しいシートの
    /// [`madake_core::tidy::tidy_metrics`])。
    pub fn draft_function_sheet(
        &self,
        source_path: &str,
        request: &madake_core::draft::DraftRequest,
        origin: EditOrigin,
    ) -> Result<serde_json::Value, String> {
        self.draft_function_sheet_with(source_path, request, origin, || {})
    }

    /// [`Self::draft_function_sheet`] の本体。`between` は計画を作った後、適用のロックを取る前に呼ばれる
    /// (試験で、その間に図面が変わった場合を作るため)。
    #[doc(hidden)]
    pub fn draft_function_sheet_with(
        &self,
        source_path: &str,
        request: &madake_core::draft::DraftRequest,
        origin: EditOrigin,
        mut between: impl FnMut(),
    ) -> Result<serde_json::Value, String> {
        // 頼まれたときの図面。元の図を読む間も含めて、置き換わったら別の図面へは適用しない
        let mut drawing = Some(self.snapshot().drawing);
        let source = Self::load_draft_source(source_path)?;
        for _ in 0..3 {
            let Snapshot { project: open, revision, drawing: now } = self.snapshot();
            let planned_on = (revision, *drawing.get_or_insert(now));
            let index = open.sheets.len();
            let plan = madake_core::draft::plan_function_sheet(&source, &open, request)?;
            let defs = sheet_symbol_defs(&plan.sheet);
            let metrics = madake_core::tidy::tidy_metrics(&printed_plan(&open, &plan.sheet), &defs);
            drop(open);
            let mut reply = serde_json::to_value(&plan).map_err(|e| e.to_string())?;
            if let Some(obj) = reply.as_object_mut() {
                obj.insert("sheet_id".into(), serde_json::json!(plan.sheet.id));
                obj.insert("metrics".into(), serde_json::json!(metrics));
            }
            between();
            let command = Command::RestoreSheet { index, sheet: Box::new(plan.sheet) };
            if let Some(patch) = self.apply_plan(planned_on, vec![command], origin)? {
                reply["revision"] = serde_json::json!(patch.revision);
                return Ok(reply);
            }
        }
        Err("下書きの計算中に図面が何度も変わったため、下書きをやめました。もう一度実行してください".to_string())
    }

    /// 下書きの検算。元の図 (`source_path`) と開いているプロジェクトのつながりを比べる。何も変えない。
    pub fn check_function_sheets(
        &self,
        source_path: &str,
        ignore_references: &[String],
    ) -> Result<madake_core::draft_check::DraftCheck, String> {
        let source = Self::load_draft_source(source_path)?;
        let open = self.snapshot().project;
        Ok(madake_core::draft_check::check_function_sheets(&source, &open, ignore_references))
    }

    /// 整えバリアントの開始: 元シートを`count`枚複製して入れる (1回の編集)。
    /// 戻り値は適用したpatchと、案ごとの情報 (複製シートid・ラベル・id対応表)。
    ///
    /// コマンドの組み立てと適用は**同じロックの中**で行う: 間でロックを放すと、その隙の
    /// 編集が複製に入らないまま複製が古い姿で入ってしまう。
    pub fn start_variants(
        &self,
        sheet_id: Uuid,
        count: usize,
        origin: EditOrigin,
        lang: Lang,
    ) -> Result<(Patch, madake_core::variants::VariantRun), String> {
        let (patch, run) = self.edit_with(|engine| {
            let (commands, run) = {
                let project = engine.project();
                let sheet = project
                    .sheet(sheet_id)
                    .ok_or_else(|| format!("sheet not found: {sheet_id}"))?;
                let (mut commands, run) = madake_core::variants::start_commands_in(sheet, count, project.sheets.len(), lang)?;
                // 同じシートの案がすでにあるときは、案の名前に番号を付ける
                for command in &mut commands {
                    if let Command::RestoreSheet { sheet, .. } = command {
                        sheet.name = madake_core::sheet_names::free(project, &sheet.name);
                    }
                }
                (commands, run)
            };
            let patch = engine
                .execute_batch(commands, origin)
                .map_err(|e| e.to_string())?;
            Ok::<_, String>((Some(patch), run))
        })?;
        Ok((patch.expect("patchは必ずある"), run))
    }

    /// 整えバリアントの終了: `chosen`があればその案を元シートへ写し戻して全複製を消す (採用)、
    /// 無ければ全複製を消すだけ (破棄)。どちらも1回の編集=undo一発。
    ///
    /// 実行情報 (`run`) はクライアントが往復させるので、写し戻す前に
    /// [`madake_core::variants::validate_run`]で今の図面と噛み合うか確かめる。組み立てと
    /// 適用は`start_variants`と同じ理由で同じロックの中で行う。
    pub fn finish_variants(
        &self,
        run: &madake_core::variants::VariantRun,
        chosen: Option<Uuid>,
        origin: EditOrigin,
    ) -> Result<Patch, String> {
        let sheet_ids: Vec<Uuid> = run.variants.iter().map(|v| v.sheet_id).collect();
        self.edit(|engine| {
            let commands = {
                let project = engine.project();
                madake_core::variants::validate_run(project, run, chosen)?;
                match chosen {
                    Some(chosen_id) => {
                        let info = run
                            .variants
                            .iter()
                            .find(|v| v.sheet_id == chosen_id)
                            .ok_or_else(|| format!("variant not found: {chosen_id}"))?;
                        let original = project
                            .sheet(run.original_sheet_id)
                            .ok_or_else(|| format!("sheet not found: {}", run.original_sheet_id))?;
                        let chosen_sheet = project
                            .sheet(chosen_id)
                            .ok_or_else(|| format!("sheet not found: {chosen_id}"))?;
                        madake_core::variants::adopt_commands(
                            original,
                            chosen_sheet,
                            &info.id_map,
                            &sheet_ids,
                        )
                    }
                    None => madake_core::variants::discard_commands(&sheet_ids),
                }
            };
            engine.execute_batch(commands, origin).map_err(|e| e.to_string())
        })
    }

    /// 選択したエンティティから回路マクロを**組み立てるだけ**(ファイルには書かない)。
    ///
    /// 保存ダイアログのプレビューと、⌘Cの無名マクロ(メモリ上のクリップボード)が使う。
    pub fn build_macro(
        &self,
        sheet_id: Uuid,
        entity_ids: &[Uuid],
        meta: &madake_core::macros::MacroMeta,
    ) -> madake_core::Result<madake_core::macros::Macro> {
        let engine = self.engine.lock().unwrap();
        madake_core::macros::save_macro(engine.project(), sheet_id, entity_ids, meta)
    }

    /// 選択したエンティティを回路マクロとして保存する(ユーザー領域へJSONを書き出す)。
    ///
    /// 図面は変更しない(読み取りのみ)ので履歴には乗らない。保存したマクロと
    /// 書き出し先パスを返す。`meta.variant`と`meta.id`が既存マクロを指すときは、
    /// そのマクロへバリアントを足す (登録済みのキーなら置き換える)。
    pub fn save_macro(
        &self,
        sheet_id: Uuid,
        entity_ids: &[Uuid],
        meta: &madake_core::macros::MacroMeta,
    ) -> madake_core::Result<(madake_core::macros::Macro, String)> {
        let existing = match (&meta.variant, meta.id.trim()) {
            (Some(_), id) if !id.is_empty() => madake_core::macros::find(id),
            _ => None,
        };
        let m = {
            let engine = self.engine.lock().unwrap();
            madake_core::macros::save_macro_into(
                existing.as_ref(),
                engine.project(),
                sheet_id,
                entity_ids,
                meta,
            )?
        };
        let path = madake_core::macros::write_macro(&m)?;
        Ok((m, path.display().to_string()))
    }

    /// ユーザーシンボルを削除する(ファイルを消す)。
    ///
    /// ライブラリはファイルのドメインなので**undoでは戻らない**。まだ図面で使われて
    /// いるシンボルは`force`なしでは消さず、使用数を添えて拒否する(消すと、置いてある
    /// 部品が定義を失って描けなくなるため)。戻り値は(消したパス, 削除時点の使用数)。
    pub fn delete_user_symbol(
        &self,
        id: &str,
        force: bool,
    ) -> madake_core::Result<(String, usize)> {
        let in_use = {
            let engine = self.engine.lock().unwrap();
            madake_core::symbol_library::usage_count(engine.project(), id)
        };
        if in_use > 0 && !force {
            return Err(madake_core::CoreError::InvalidCommand(format!(
                "シンボル「{id}」は図面で{in_use}個使われています(force=trueで削除できます)"
            )));
        }
        let path = madake_core::symbol_library::delete(id)?;
        Ok((path.display().to_string(), in_use))
    }

    /// 回路マクロをシートへ挿入する(**1回の編集** = undo一発で戻る)。
    ///
    /// 由来は呼び出し経路で決まる: UI=[`EditOrigin::User`]、エージェント/外部=
    /// [`Self::mcp_origin`]。
    #[allow(clippy::too_many_arguments)]
    pub fn apply_macro(
        &self,
        macro_id: &str,
        variant: Option<&str>,
        value_set: Option<&str>,
        sheet_id: Uuid,
        at: Point,
        rotation: u16,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.apply_macro_mirrored(macro_id, variant, value_set, sheet_id, at, rotation, Mirror::default(), origin)
    }

    /// [`Self::apply_macro`]の反転つき (反転してから回す)。
    #[allow(clippy::too_many_arguments)]
    pub fn apply_macro_mirrored(
        &self,
        macro_id: &str,
        variant: Option<&str>,
        value_set: Option<&str>,
        sheet_id: Uuid,
        at: Point,
        rotation: u16,
        mirror: Mirror,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.edit(|engine| madake_core::macros::apply_mirrored(engine, macro_id, variant, value_set, sheet_id, at, rotation, mirror, origin))
    }

    /// マクロ**そのもの**をシートへ挿入する(ライブラリのidを引かない)。
    ///
    /// ⌘C/Vの無名マクロのように、ファイルに無いマクロを置くための入口。挿入の中身は
    /// [`Self::apply_macro`]と同じで、**1回の編集** = undo一発で戻る。
    #[allow(clippy::too_many_arguments)]
    pub fn insert_macro(
        &self,
        m: &madake_core::macros::Macro,
        variant: Option<&str>,
        value_set: Option<&str>,
        sheet_id: Uuid,
        at: Point,
        rotation: u16,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.insert_macro_mirrored(m, variant, value_set, sheet_id, at, rotation, Mirror::default(), origin)
    }

    /// [`Self::insert_macro`]の反転つき (反転してから回す)。
    #[allow(clippy::too_many_arguments)]
    pub fn insert_macro_mirrored(
        &self,
        m: &madake_core::macros::Macro,
        variant: Option<&str>,
        value_set: Option<&str>,
        sheet_id: Uuid,
        at: Point,
        rotation: u16,
        mirror: Mirror,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.edit(|engine| madake_core::macros::insert_macro_mirrored(engine, m, variant, value_set, sheet_id, at, rotation, mirror, origin))
    }

    /// PLC I/O割付表を丸ごと置き換える(1回の編集 = undo一発で元の表に戻る)。
    pub fn set_plc_assignments(
        &self,
        assignments: Vec<madake_core::PlcAssignment>,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.execute_as(Command::SetPlcAssignments { assignments }, origin)
    }

    /// CSVからPLC I/O割付表を取り込む(対象モジュールの行だけ置き換え、undo一発で戻る)。
    pub fn import_plc_assignments_csv(
        &self,
        module_ref: &str,
        csv: &str,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.edit(|engine| madake_core::plc::import_assignments_csv(engine, module_ref, csv, origin))
    }

    /// 電線品番表 (線色+線径→品番) のCSVを取り込む。**Commandを通す**のでundoで戻る。
    pub fn import_wire_parts_csv(
        &self,
        csv: &str,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.edit(|engine| madake_core::wire_parts::import_wire_parts_csv(engine, csv, origin))
    }

    /// PLC I/O図面 (ラダーページ) を生成する(**1回の編集** = undo一発でページごと消える)。
    pub fn generate_plc_sheet(
        &self,
        module_ref: &str,
        spec: &madake_core::plc::PlcModuleSpec,
        options: &madake_core::plc::PlcSheetOptions,
        origin: EditOrigin,
    ) -> madake_core::Result<Patch> {
        self.edit(|engine| madake_core::plc::generate_plc_sheet(engine, module_ref, spec, options, origin))
    }

    /// revisionが`(start, end]`の間に行い、図面に残っているエージェント編集だけを巻き戻す。
    ///
    /// 逆Commandの適用として実行されるためpatchも配信され、UIへそのまま反映される。
    pub fn revert_agent_edits(
        &self,
        revisions: (u64, u64),
    ) -> madake_core::Result<Option<madake_core::Reverted>> {
        let (_, reverted) = self.edit_with(|engine| {
            let reverted = engine.revert_turn(revisions, EditOrigin::Agent)?;
            Ok::<_, madake_core::CoreError>((reverted.as_ref().map(|r| r.patch.clone()), reverted))
        })?;
        Ok(reverted)
    }

    pub fn undo(&self) -> madake_core::Result<Option<Patch>> {
        Ok(self.edit_with(|engine| engine.undo().map(|patch| (patch, ())))?.0)
    }

    pub fn redo(&self) -> madake_core::Result<Option<Patch>> {
        Ok(self.edit_with(|engine| engine.redo().map(|patch| (patch, ())))?.0)
    }
}

fn internal(e: impl std::fmt::Display) -> ErrorData {
    ErrorData::internal_error(e.to_string(), None)
}

/// シート上の全配線の長さの合計 (mm、折れ線の長さ)。引き直しの前後を比べる。
fn total_wire_length_mm(sheet: &madake_core::Sheet) -> f64 {
    let total: f64 = sheet
        .entities
        .values()
        .filter_map(|e| if let Entity::Wire(w) = e { Some(w) } else { None })
        .flat_map(|w| w.points.windows(2).map(|s| (s[1].x - s[0].x).hypot(s[1].y - s[0].y)))
        .sum();
    (total * 10.0).round() / 10.0
}

fn json_ok<T: serde::Serialize>(value: &T) -> Result<String, ErrorData> {
    serde_json::to_string(value).map_err(internal)
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExecuteCommandsParams {
    /// 実行するコマンド列。スキーマはmadake-coreのCommand型に準拠。
    pub commands: Vec<Command>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PlaceSymbolParams {
    /// 配置先シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// シンボルライブラリのキー(list_symbolsで取得)。
    pub symbol_id: String,
    /// 配置位置(mm、用紙左上原点)。
    pub x: f64,
    pub y: f64,
    /// 回転角: 0/90/180/270。
    pub rotation: Option<u16>,
    /// 参照記号(例: "K1")。
    pub reference: Option<String>,
    /// 型番・値(例: "RLY-24V")。
    pub value: Option<String>,
    /// 追加属性。ブロック(`symbol_id="block"`)は
    /// `block_pins` = `{"left":[{"no":"IN1","name":"入力1"}],"right":[…]}`(任意で`top`/`bottom`)、
    /// 任意で `block_size` = `{"w":40,"h":30}` を渡して名前付きピンの機器を1回で作る。
    /// `block_pitch` = `"2.5"` でピン間隔を2.5mmにでき(既定は `"5"`)、`block_numbers` = `"inside"` でピン番号を外形の内側に描ける(既定は `"outside"`)。どちらを使うブロックにも `connector` の絵は付けられない。
    /// 同じピン番号は向かい合う辺 (左と右、または上と下) に1回ずつ置ける (貫通ピン。両側は同じ名前で、接点・`connector` は付けない。2つの接続点は1つのノード)。
    /// ピンの `no` を省く (空にする) と番号なしのピンになり、`name` (ブロックの中で一意) がピンの鍵になる (`get_pins`・`connect_pins`・ネットリスト・書き出しはその名前を使い、番号は箱の外に書かない。貫通ピンにはできない)。
    /// 辺の配列には `{"gap":n}` (n=1〜20。ピンの位置を n 行空ける) と `{"caption":"文字"}` (1行を使い、箱の中にピン名と同じ大きさの太字で書く。左辺は左寄せ、右辺は右寄せ) も並べられる (どちらもピンではなく `get_pins` に出ない)。
    /// `block_pin_text` (1.5〜5.0mm、既定2) でピン名・見出し・番号の文字の高さを変えられ、箱の最小幅もそれに合わせて広がる。
    /// 貫通ピンは `U1.1` だけだと曖昧なので `U1.1#1` / `U1.1#2` で選ぶ。#1・#2 はピン表の定義順 (左・右・上・下の順。回転・反転の前なので、反転したブロックでは #1 が画面の右に描かれる)。
    /// ピンに `contacts` (例 `["VBUS","D-","D+","GND"]`) を書くと、1本のピンで複数の導体を運ぶポートになる
    /// (ネットリストは接点ごとに分かれる)。接点は1ピンに2〜32個、前後の空白は除き、ピンの中で重ならない。
    /// ピンに `connector` (`usb_a_f` `usb_a_m` `usb_c_f` `usb_c_m` `micro_b_f` `micro_b_m` `jack35_f` `jack35_m`
    /// `dc_f` `dc_m` `screw` `jst_ph_f` `jst_xh_f`。`_f` = メス、`_m` = オス) を書くと外形の辺にそのコネクタの絵を描く
    /// (絵だけで、導体は `contacts` に書く)。続けて並ぶ同じ種類の `screw` / `jst_*` のピンに同じ `connector_ref` (例 `"J3"`) を
    /// 書くと1つの本体になる。コネクタのあるピンの接続点は外形から5mm (位置は `get_pins` で読む)。
    /// `hide_reference` = `"true"` で参照記号を印字しない (データには残る)。嵌合するプラグ/ソケットの
    /// 組のように同じ記号を2つの部品に付けるとき、片方に付けて二重表示を避ける。
    pub attrs: Option<std::collections::BTreeMap<String, String>>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DrawWireParams {
    /// 配線先シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 折れ線の頂点列(mm)。直交配線を推奨。
    pub points: Vec<Point>,
    /// 線色(例: "red", "black", "light_blue")。
    pub color: Option<String>,
    /// 線径 sq (mm2)。例: 0.3, 0.75, 3.5。
    pub sq: Option<f64>,
    /// 電線長(m)。
    pub length_m: Option<f64>,
    /// 電線品番。
    pub part_no: Option<String>,
}

/// シート画像で切り抜く範囲 (mm、用紙左上原点)。
#[derive(Debug, Clone, Copy, serde::Deserialize, schemars::JsonSchema)]
pub struct ImageRegion {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SheetImageParams {
    /// 対象シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 1mmあたりのピクセル数 (既定4。A3全体で1680×1188px)。長辺2400pxを超えると自動で縮める。
    pub px_per_mm: Option<f32>,
    /// 切り抜く範囲 (mm)。省略時はシート全体。文字の重なりなどは範囲を絞り倍率を上げて見る。
    pub region: Option<ImageRegion>,
    /// 表示の言語。`en` なら図枠の見出しと線色の名前を英語で描く。省略時は日本語。
    #[serde(default)]
    pub lang: Option<String>,
}

/// シート画像の既定の倍率 (px/mm)。
pub const DEFAULT_IMAGE_PX_PER_MM: f32 = 4.0;

/// シートをPNGにする (get_sheet_image の中身)。出力はSVG出力と同じ見た目。
pub fn sheet_image(
    doc: &SharedDoc,
    sheet_id: Option<Uuid>,
    px_per_mm: Option<f32>,
    region: Option<ImageRegion>,
    lang: Lang,
) -> Result<madake_core::raster::SheetImage, String> {
    let svg = doc.sheet_svg(sheet_id, lang)?;
    let region = region.map(|r| {
        madake_core::tidy::Rect::from_corners(Point::new(r.min_x, r.min_y), Point::new(r.max_x, r.max_y))
    });
    madake_core::raster::svg_to_png(&svg, px_per_mm.unwrap_or(DEFAULT_IMAGE_PX_PER_MM), region)
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GetPinsParams {
    /// 対象シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 参照記号 (例: "U1")。同じ参照記号の部品が複数あれば全部返す。
    pub reference: Option<String>,
    /// 部品のentity id。referenceの代わりに使う。
    pub entity_id: Option<Uuid>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ConnectPinsParams {
    /// 配線先シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 始点のピン指定 "参照記号.ピン" (例: "U1.SDA")。ピンは番号でも名前でもよい。参照記号の代わりにentity idも書ける。
    /// 1本だけ引くときに使う (複数はconnections)。
    pub from: Option<String>,
    /// 終点のピン指定 (fromと同じ書き方)。
    pub to: Option<String>,
    /// 経由点(mm)。順に通る。省略時は両端のピンの向きでZ字・L字・直線を選ぶ。
    pub via: Option<Vec<Point>>,
    /// 線色(例: "red", "black", "light_blue")。connectionsでは各配線の既定値。
    pub color: Option<String>,
    /// 線径 sq (mm2)。例: 0.3, 0.75, 3.5。connectionsでは各配線の既定値。
    pub sq: Option<f64>,
    /// 電線長(m)。
    pub length_m: Option<f64>,
    /// 電線品番。connectionsでは各配線の既定値。
    pub part_no: Option<String>,
    /// 複数の配線を1回で引く (from/toの代わり)。全部引けるときだけ引き、undo一発で全部消える。
    pub connections: Option<Vec<PinConnection>>,
}

/// connect_pins の connections の1本。
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PinConnection {
    /// 始点のピン指定 "参照記号.ピン"。
    pub from: String,
    /// 終点のピン指定。
    pub to: String,
    /// 経由点(mm)。
    pub via: Option<Vec<Point>>,
    /// 線色 (省略時は上位のcolor)。
    pub color: Option<String>,
    /// 線径 sq (省略時は上位のsq)。
    pub sq: Option<f64>,
    /// 電線長(m)。
    pub length_m: Option<f64>,
    /// 電線品番 (省略時は上位のpart_no)。
    pub part_no: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PlaceMateParams {
    /// 配置先シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 左(縦向きなら上)の部品の位置(mm)。1組だけ置くときに使う (複数はmates)。
    pub x: Option<f64>,
    pub y: Option<f64>,
    /// horizontal(左右に並べる、既定) / vertical(上下に並べる)。
    pub orientation: Option<madake_core::pin_wiring::MateOrientation>,
    /// first(左/上がオス、既定) / second(右/下がオス)。
    pub male_side: Option<madake_core::pin_wiring::MaleSide>,
    /// 参照記号(プラグとソケットの両方に付く)。
    pub reference: Option<String>,
    /// 型番・値(ソケット側に付く)。
    pub value: Option<String>,
    /// 極番号 (電線リストに `参照記号:極番号` と出る)。1組だけ置くときに使う (複数はmatesの各組)。
    pub pole: Option<String>,
    /// 複数の組を1回で置く (x/yの代わり)。undo一発で全部消える。
    pub mates: Option<Vec<MateSpec>>,
}

/// place_mate の mates の1組。
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct MateSpec {
    pub x: f64,
    pub y: f64,
    /// horizontal(既定) / vertical。
    pub orientation: Option<madake_core::pin_wiring::MateOrientation>,
    /// first(既定) / second。
    pub male_side: Option<madake_core::pin_wiring::MaleSide>,
    /// 参照記号(プラグとソケットの両方に付く)。
    pub reference: Option<String>,
    /// 型番・値(ソケット側に付く)。
    pub value: Option<String>,
    /// 極番号 (文字列。プラグとソケットの両方の属性poleに入り、電線リストが `参照記号:極番号` と書く)。
    /// 省略時、同じ参照記号が極番号なしで複数回並ぶと、その並び順に 1, 2, 3 … と振る。
    pub pole: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ConnectCableParams {
    /// 配線先シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 参照記号 (省略時は次のW番号。既にあるケーブルの参照記号なら、そのケーブルの続きの図)。1本だけ引くときに使う (複数はcables)。
    pub reference: Option<String>,
    /// 型番 (部品表に載る)。
    pub part_no: Option<String>,
    /// 線径 sq。
    pub sq: Option<f64>,
    /// ケーブル全長 m (分岐の先も含む)。
    pub length_m: Option<f64>,
    /// シールド。
    pub shield: Option<madake_core::CableShield>,
    /// 芯の線色の既定。
    pub color: Option<String>,
    /// 芯 (名前の並び、または {core, color})。両端のピンへピン順に対応する。
    pub cores: Option<Vec<madake_core::cable_run::CoreSpec>>,
    /// 区間の始点側 (pins か part と style)。
    pub a: Option<madake_core::cable_run::CableSide>,
    /// 区間の終点側。
    pub b: Option<madake_core::cable_run::CableSide>,
    /// 1本線の経由点 (mm)。
    pub via: Option<Vec<Point>>,
    /// 複数のケーブルを1回で引く (上の欄の代わり)。全部引けるときだけ引き、undo一発で全部消える。
    pub cables: Option<Vec<madake_core::cable_run::CableRunSpec>>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SetConnectionDataParams {
    /// 記録する接続。
    pub entries: Vec<madake_core::connection_data::ConnectionDataChange>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SheetRefParams {
    /// 対象シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ArrangeSheetParams {
    /// 対象シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 並べ直しの設定 (channel_mm・max_gap_mm・align_mm・route。省略可)。
    pub options: Option<madake_core::arrange::ArrangeOptions>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct RerouteWiresParams {
    /// 対象シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 引き直すネットの名前 (ネットリストのネット名)。省略または空なら全てのネット。
    #[serde(default)]
    pub nets: Vec<String>,
    /// 経路探索の設定 (grid_mm・bend_cost・cross_cost・near_cost・clearance_mm など。省略可)。
    pub options: Option<madake_core::route::RouteOptions>,
}

#[derive(Debug, schemars::JsonSchema)]
pub struct DraftFunctionSheetParams {
    /// 元の図 (全ての配線を持つ `.mdkproj`) の絶対パス。読むだけで書き換えない。
    pub source_path: String,
    /// 下書きの依頼 (name・columns・pins・power_nets・ground_nets・destinations・paper・pitch_mm・planned_sheets・title_block)。
    /// planned_sheets: pass the names of all sheets you will draft so that tags keep room for them.
    #[serde(flatten)]
    pub request: madake_core::draft::DraftRequest,
}

/// `source_path` を取り出し、残りを下書きの依頼として読む。serde の `flatten` は
/// `deny_unknown_fields` と一緒に使えないので手で分け、知らない項目は依頼の側で断る。
impl<'de> serde::Deserialize<'de> for DraftFunctionSheetParams {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let mut value = serde_json::Value::deserialize(deserializer)?;
        let object = value.as_object_mut().ok_or_else(|| D::Error::custom("the draft request must be an object"))?;
        let source_path = match object.remove("source_path") {
            Some(serde_json::Value::String(path)) => path,
            _ => return Err(D::Error::custom("source_path is required and must be a string")),
        };
        let request = serde_json::from_value(value).map_err(D::Error::custom)?;
        Ok(Self { source_path, request })
    }
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct CheckFunctionSheetsParams {
    /// 元の図 (全ての配線を持つ `.mdkproj`) の絶対パス。読むだけで書き換えない。
    pub source_path: String,
    /// 比べるときに両側から外す参照記号 (描かない通過点など。省略可)。
    #[serde(default)]
    pub ignore_references: Vec<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ApplyTemplateParams {
    /// 適用するテンプレートのid (`list_templates`で得る)。
    pub template_id: String,
    /// 適用先シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SaveUserSymbolParams {
    /// 保存するシンボル定義 (`duplicate_symbol`の戻り値を直して渡すのが近道)。
    pub symbol: madake_core::SymbolDef,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DuplicateSymbolParams {
    /// 複製元のシンボルid (同梱・ピン数可変・ユーザーのどれでもよい)。
    pub source_id: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DeleteUserSymbolParams {
    /// 削除するユーザーシンボルのid。
    pub id: String,
    /// 図面で使われていても消す。省略時false (使用中なら使用数を添えて拒否)。
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SaveMacroParams {
    /// マクロにするエンティティid(選択範囲)。
    pub entity_ids: Vec<Uuid>,
    /// 英語名(必須)。
    pub name: String,
    /// 安定id。省略時は名前から作る。
    pub sheet_id: Option<Uuid>,
    pub id: Option<String>,
    pub name_ja: Option<String>,
    pub description: Option<String>,
    pub description_ja: Option<String>,
    /// 挿入ダイアログでの分類 (例: "motor")。
    pub category: Option<String>,
    /// 可変値のスロット。keyと行き先 (どのエンティティのvalue/attrs.<名前>か) を並べる。省略可。
    #[serde(default)]
    pub placeholders: Vec<madake_core::macros::MacroPlaceholder>,
    /// 値セット (例: 0.75kW / 1.5kW)。プレースホルダのkey→値。省略可。
    #[serde(default)]
    pub value_sets: Vec<madake_core::macros::MacroValueSet>,
    /// 既存のマクロ (`id`) へ足すバリアントのキー (A〜Z)。登録済みのキーなら置き換える。
    /// 省略すると新しいマクロとして保存する。
    #[serde(default)]
    pub variant: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ApplyMacroParams {
    /// 挿入するマクロのid (`list_macros`で得る)。
    pub macro_id: String,
    /// バリアントキー ("A"=既定)。省略時は既定。
    pub variant: Option<String>,
    /// 値セットid (`list_macros`のvalue_setsで得る)。指定すると定格・型番が一括設定される。省略時はマクロ保存時の値のまま。
    pub value_set: Option<String>,
    /// 挿入先シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 基準点が来る位置 (mm)。
    pub at: Point,
    /// 回転角。0/90/180/270。省略時は0。
    pub rotation: Option<u16>,
    /// 左右反転して挿入する (基準点を中心に、回転の前に反転する)。省略時はfalse。
    pub mirror_x: Option<bool>,
    /// 上下反転して挿入する。省略時はfalse。
    pub mirror_y: Option<bool>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct TransformEntitiesParams {
    /// 対象のシートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 対象のエンティティid。
    pub ids: Vec<Uuid>,
    /// 操作。{"kind":"translate","dx":mm,"dy":mm} / {"kind":"rotate"} (+90度) / {"kind":"mirror_x"} (左右反転) / {"kind":"mirror_y"} (上下反転)。
    /// 回転・反転の基準点 pivot={"x","y"} は省略できる (部品1つならその配置点、それ以外は選んだものの中心をグリッドに合わせた点)。
    pub transform: madake_core::transform::Transform,
    /// 部品のピンにつながった配線を追従させる。省略時はtrue。
    pub follow_wires: Option<bool>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PlcModuleParams {
    /// PLCモジュールの参照記号 (例 "PLC1")。省略時は割付のある全モジュール。
    pub module_ref: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SetPlcAssignmentsParams {
    /// 置き換え後の割付表 (プロジェクト全体)。
    pub assignments: Vec<madake_core::PlcAssignment>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct GeneratePlcSheetParams {
    /// モジュールの参照記号 (例 "PLC1")。割付表の`module_ref`と揃える。
    pub module_ref: String,
    /// I/O点数 (1〜64)。
    pub points: usize,
    /// 入出力の種別 ("DI"=入力 / "DO"=出力)。
    pub kind: madake_core::plc::PlcIoKind,
    /// アドレスの接頭辞 ("X" / "Y" / "%I" / "%Q" / "I:" / "O:")。
    pub address_prefix: Option<String>,
    /// アドレス体系 ("mitsubishi" / "siemens" / "ab")。
    pub address_style: madake_core::plc::PlcAddressStyle,
    /// ラング間隔 (mm。2.5mmグリッドの正の倍数)。省略時は10mm。
    pub rung_spacing_mm: Option<f64>,
    /// 先頭で空けるラング位置の数。省略時は0。
    pub start_skip: Option<usize>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct VerifyParams {
    /// 対象シートのID。省略時は全シート。
    pub sheet_id: Option<Uuid>,
    /// 返す文章の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    pub lang: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct TerminalLangParams {
    /// 端子台シンボルのentity id (list_terminal_blocksで得る)。
    pub entity_id: Uuid,
    /// 返す文章の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    pub lang: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SimulateOpParams {
    /// 返す文章の言語。`ja` は日本語、ほかの値は英語。省略は日本語。
    #[serde(default)]
    pub lang: Option<String>,
    /// 結果を返すシートのID。省略時はプロジェクト全体。回路の計算はどちらも全シートをまとめて行う。
    pub sheet_id: Option<Uuid>,
    /// 開路として扱うスイッチ/接点の参照記号 (what-if)。
    #[serde(default)]
    pub open_switches: Vec<String>,
    /// 操作した状態にする機器の参照記号 (a接点は閉、b接点は開、c接点はa接点側になる)。省略時は図面の状態。
    #[serde(default)]
    pub operated: Vec<String>,
    /// 部品の属性の置き換え (参照記号 → {属性: 値})。例: {"M1": {"current_a": "40"}} でモーターの拘束電流。
    #[serde(default)]
    pub overrides: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// 接地へ短絡させるネットの名前 (地絡・出力短絡の事故電流を見る)。
    #[serde(default)]
    pub shorts: Vec<String>,
    /// 計算ケースの id (プロジェクトの sim_cases)。そのケースの開路・置き換え・故障を足して計算する。
    #[serde(default)]
    pub case_id: Option<Uuid>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SearchPartsParams {
    /// 型番・名称・メーカの部分一致。空で全件。
    pub query: Option<String>,
    /// カテゴリ完全一致 (例: "relay", "connector")。
    pub category: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct PartNoParams {
    pub part_no: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExportPathParams {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    pub lang: Option<String>,
    /// 出力先ファイルパス(絶対パス)。
    pub path: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ImportDxfParams {
    /// 読み込むDXFファイルのパス(絶対パス)。
    pub path: String,
    /// 配線とみなすレイヤ名。省略時は名前に WIRE を含むレイヤ(WIRENOは除く)。
    #[serde(default)]
    pub wire_layers: Vec<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExportPdfBookParams {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    pub lang: Option<String>,
    /// 出力先ファイルパス(絶対パス)。
    pub path: String,
    /// 回路図の後ろに付ける帳票。`wire-list` / `terminal-chart` / `terminal-diagram` / `bom` / `cable-list` / `xref` / `plc-io` / `panel-placement` / `panel-wiring` / `load-table` / `protection-table` / `harness` / `mark-tubes` / `wire-cut`。省略時は load-table / protection-table / harness / mark-tubes / wire-cut を除く9種 (この順)、空の配列は帳票なし。
    #[serde(default)]
    pub include_reports: Option<Vec<madake_core::report_sheet::ReportKind>>,
    /// 表紙を付けるか。省略時は付ける。
    #[serde(default)]
    pub cover: Option<bool>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct TerminalListParams {
    /// 対象シートID。省略時はプロジェクト全体の端子台。
    pub sheet_id: Option<Uuid>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct TerminalRefParams {
    /// 端子台シンボルのentity id (list_terminal_blocksで取得)。
    pub entity_id: Uuid,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExportReportParams {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    pub lang: Option<String>,
    /// 出力先ファイルパス(絶対パス)。
    pub path: String,
    /// 帳票の種類。`wire-list` / `terminal-chart` / `terminal-diagram` / `bom` / `xref` / `plc-io` / `panel-placement` / `cable-list` / `panel-wiring` / `load-table` / `protection-table` / `plc-assignments` / `harness` / `mark-tubes` / `wire-cut`。
    pub kind: madake_core::report_sheet::ReportKind,
    /// 出力形式。`csv`(表計算用) / `pdf`(図枠+表題欄付きのA4横ページ)。
    pub format: madake_core::report_sheet::ReportFormat,
    /// 端子台チャート・端子接続図の対象を1つの端子台に絞る場合のentity id。省略時は全端子台。
    /// `plc-assignments`ではPLCモジュールのシンボルのentity id。モジュールが1つなら省略できる。
    #[serde(default)]
    pub entity_id: Option<Uuid>,
}

/// シート1枚を書き出す共通パラメータ (SVG / PDF / DXF / KiCad)。
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ExportSheetParams {
    /// 表示の言語。`en` なら帳票と図面の見出し・線色の名前を英語で出力する。省略時は日本語。
    #[serde(default)]
    pub lang: Option<String>,
    /// 対象シートID。省略時は先頭シート。
    pub sheet_id: Option<Uuid>,
    /// 出力先ファイルパス(絶対パス)。
    pub path: String,
}

#[derive(Clone)]
pub struct MadakeMcp {
    doc: SharedDoc,
    parts: SharedParts,
    /// 外部の MCP クライアント向けの窓口だけが持つ (open_project / save_project がチャット履歴も扱う)。
    /// アプリ内エージェントのツール窓口 ([`crate::tool_bridge`]) では `None`。
    agent: Option<Arc<madake_agent::AgentManager>>,
    /// アプリ内エージェントのツール窓口が持つ、自分を動かしている管理。管理が窓口を持つので弱い参照。
    in_app: Weak<madake_agent::AgentManager>,
}

/// アプリ内エージェントからの呼び出しか。CLIのエージェントも`/mcp`へつなぐが、この起動の
/// インスタンスidのヘッダを付ける ([`router`])。
fn is_in_app(mcp: &MadakeMcp, context: &RequestContext<RoleServer>) -> bool {
    let from_cli = context
        .extensions
        .get::<axum::http::request::Parts>()
        .is_some_and(|parts| parts.headers.contains_key(madake_agent::INSTANCE_HEADER));
    mcp.agent.is_none() || from_cli
}

/// ディスクを使う処理を、非同期ランタイムを止めないスレッドで行う。
pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(work).await.map_err(|e| e.to_string())
}

impl MadakeMcp {
    /// 重いツールの本体を、非同期ランタイムを止めないスレッドで実行する。
    async fn off_runtime<T: Send + 'static>(
        &self,
        work: impl FnOnce(SharedDoc, SharedParts) -> Result<T, ErrorData> + Send + 'static,
    ) -> Result<T, ErrorData> {
        let parts = self.parts.clone();
        self.doc.for_tool_call().calculate(derived::Caller::Api, move |doc| work(doc, parts)).await.map_err(internal)?
    }

    pub fn new(doc: SharedDoc, parts: SharedParts) -> Self {
        Self { doc, parts, agent: None, in_app: Weak::new() }
    }

    /// 外部の MCP クライアント向け (エージェント管理つき)。
    pub fn with_agent(doc: SharedDoc, parts: SharedParts, agent: Arc<madake_agent::AgentManager>) -> Self {
        Self { doc, parts, agent: Some(agent), in_app: Weak::new() }
    }

    /// アプリ内エージェントのツール窓口向け。
    pub(crate) fn in_app(doc: SharedDoc, parts: SharedParts, agent: Weak<madake_agent::AgentManager>) -> Self {
        Self { doc, parts, agent: None, in_app: agent }
    }

    /// 読み込みのツールの本体 ([`agent::import_with_tool`])。
    async fn import(
        &self,
        path: String,
        dxf: Option<madake_core::dxf::DxfImportOptions>,
        in_app: bool,
    ) -> Result<String, ErrorData> {
        let doc = self.doc.clone();
        let manager = self.agent.clone().or_else(|| self.in_app.upgrade());
        let (patch, report) = blocking(move || {
            let format = dxf.as_ref().map_or(agent::ImportFormat::Kicad, agent::ImportFormat::Dxf);
            agent::import_with_tool(&doc, manager.as_deref(), in_app, std::path::Path::new(&path), format)
        })
        .await
        .and_then(|imported| imported)
        .map_err(internal)?;
        json_ok(&serde_json::json!({ "patch": patch, "report": report }))
    }

    fn resolve_sheet(&self, sheet_id: Option<Uuid>) -> Result<Uuid, ErrorData> {
        let engine = self.doc.engine.lock().unwrap();
        match sheet_id {
            Some(id) => {
                if engine.project().sheet(id).is_some() {
                    Ok(id)
                } else {
                    Err(ErrorData::invalid_params(
                        format!("sheet not found: {id}"),
                        None,
                    ))
                }
            }
            None => engine
                .project()
                .sheets
                .first()
                .map(|s| s.id)
                .ok_or_else(|| ErrorData::internal_error("project has no sheets", None)),
        }
    }
}

/// 公開しているMCPツールの一覧(ツール名 → 説明文)。
///
/// 説明文はエージェントがツールを選ぶ唯一の手がかりなので、用途を書き漏らしていないか
/// テストから確かめられるようにここで公開する。
pub fn tool_descriptions() -> Vec<(String, String)> {
    MadakeMcp::tool_router()
        .list_all()
        .into_iter()
        .map(|tool| {
            (
                tool.name.to_string(),
                tool.description.map(|d| d.to_string()).unwrap_or_default(),
            )
        })
        .collect()
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ProjectPathParams {
    /// プロジェクトファイルのパス (絶対パス、拡張子 .mdkproj)。
    pub path: String,
}

#[tool_router]
impl MadakeMcp {
    #[tool(
        description = "MadakeCAD のプロジェクトファイル (.mdkproj) を開き、いま開いている図面と置き換える (隣の <名前>.chat.json があればチャット履歴も読む)。置き換えは undo で戻らないので、必要なら先に save_project で保存すること。エージェントの応答中は断る。KiCad 回路図は import_kicad、DXF は import_dxf を使う"
    )]
    async fn open_project(&self, Parameters(p): Parameters<ProjectPathParams>) -> Result<String, ErrorData> {
        let (doc, manager, path) = (self.doc.clone(), self.agent.clone(), p.path.clone());
        blocking(move || agent::open_project_tool(&doc, manager.as_deref(), std::path::Path::new(&path)))
            .await
            .and_then(|opened| opened)
            .map_err(|e| ErrorData::invalid_params(e, None))?;
        let engine = self.doc.engine.lock().unwrap();
        let project = engine.project();
        json_ok(&serde_json::json!({
            "opened": p.path,
            "name": project.name,
            "sheets": project.sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
            "revision": engine.revision(),
        }))
    }

    #[tool(
        description = "いま開いている図面をプロジェクトファイル (.mdkproj) として保存する (画面の「保存」と同じ。チャット履歴があれば隣に <名前>.chat.json も書く)。同じパスがあれば上書きする。拡張子 .kicad_sch と .dxf には保存できない"
    )]
    async fn save_project(&self, Parameters(p): Parameters<ProjectPathParams>) -> Result<String, ErrorData> {
        let (doc, manager, path) = (self.doc.clone(), self.agent.clone(), p.path.clone());
        blocking(move || agent::save_project_tool(&doc, manager.as_deref(), std::path::Path::new(&path)))
            .await
            .and_then(|saved| saved)
            .map_err(|e| ErrorData::invalid_params(e, None))?;
        json_ok(&serde_json::json!({ "written": p.path }))
    }

    #[tool(
        description = "いま開いている図面のファイルの状態 (保存先のパス path、未保存の変更があるか unsaved、版番号、シート名) を返す。図面の中身は返さないので軽い。パスは外部の MCP クライアントにだけ返し、アプリ内エージェントのツールでは保存先の有無 has_path だけを返す"
    )]
    async fn get_status(&self, context: RequestContext<RoleServer>) -> Result<String, ErrorData> {
        let (doc, include_path) = (self.doc.clone(), !is_in_app(self, &context));
        json_ok(&blocking(move || agent::status_report(&doc, include_path)).await.map_err(internal)?)
    }

    #[tool(
        description = "現在開いているMadakeCADプロジェクト全体(全シート・全エンティティ)をJSONで返す"
    )]
    async fn get_project(&self) -> Result<String, ErrorData> {
        self.off_runtime(|doc, _| {
            let Snapshot { project, revision, .. } = doc.snapshot();
            json_ok(&serde_json::json!({ "revision": revision, "project": &*project }))
        })
        .await
    }

    #[tool(description = "シンボルライブラリの一覧(id・名称・カテゴリ・ピン定義)を返す。同梱シンボルに続けて、ユーザーが作ったシンボル(~/MadakeCAD/symbols/。category=\"user\")も並ぶ。これに加え、動的ID `connector_{n}p` / `terminal_block_{n}p`(n=1..50、例: terminal_block_8p)でピン数可変のコネクタ・端子台を配置できる。欲しい記号が無いときはduplicate_symbolで似た記号を複製し、直してsave_user_symbolで保存すれば以後は同梱シンボルと同じように配置できる")]
    fn list_symbols(&self) -> Result<String, ErrorData> {
        json_ok(&madake_core::symbol_library::all())
    }

    #[tool(
        description = "既存シンボル(同梱・ピン数可変・ユーザーのどれでも)を複製した下書きを返す。ファイルにはまだ書かない。新しいシンボルは白紙からではなくこれで始めるのが既定の作り方(idは空きへ自動採番、名前は「〜のコピー」、分類はuser)。直したらsave_user_symbolで保存する"
    )]
    fn duplicate_symbol(
        &self,
        Parameters(p): Parameters<DuplicateSymbolParams>,
    ) -> Result<String, ErrorData> {
        let def = madake_core::symbol_library::duplicate_from(&p.source_id).map_err(internal)?;
        json_ok(&def)
    }

    #[tool(
        description = "ユーザーシンボルを~/MadakeCAD/symbols/へ保存する(部品挿入の「ユーザー」分類に並び、以後は同梱シンボルと同じように配置・配線・BOM・SVG出力できる)。保存前に検証し、落ちたら理由を全部返して**何も書かない**: 接続点は2.5mmグリッド上 (定義に free_pins=true を書いたシンボルだけはグリッド外に置ける。グリッドで描かれていない図面のピン間隔を写すとき用)・番号必須・同じ点に2つ置けない(同じ番号を離れた2点に置くのは貫通端子として正しい)、参照記号スロット(TAG)必須、図形と接続点は最低1つずつ、idは同梱シンボル/ピン数可変シンボルと重複禁止。定義に net (例 \"GND\") を書くと、置いたシンボルの全ピンがその名前のネットラベルと同じ働きをする (接地の印どうしが1つのネットになる。図面には何も描かない)。net_from_value=true を書くと、ネット名は確定ではなく置いた部品の値になる (電源の印。net とは同時に書けない)。through=true を書くと、同じ番号の接続点どうしが1つの節点で参照記号を共有でき、部品表は同じ参照記号を1つの部品と数える (同じ番号の接続点が2つ以上要る。配線の途中に置くコネクタ接点用)。**シンボルライブラリはファイルのドメインでundo履歴に乗らない**(保存はundoで戻らない)。同じidで保存し直すと、すでに図面に置いてある部品もその定義で描き直される"
    )]
    fn save_user_symbol(
        &self,
        Parameters(p): Parameters<SaveUserSymbolParams>,
    ) -> Result<String, ErrorData> {
        match madake_core::symbol_library::save(&p.symbol) {
            Ok((symbol, path)) => json_ok(&serde_json::json!({
                "symbol": symbol,
                "path": path.display().to_string(),
            })),
            Err(errors) => Err(ErrorData::invalid_params(
                errors
                    .iter()
                    .map(|e| format!("[{}] {}", e.code, e.message))
                    .collect::<Vec<_>>()
                    .join(" / "),
                None,
            )),
        }
    }

    #[tool(
        description = "ユーザーシンボルを削除する(ファイルを消す。undoでは戻らない)。まだ図面で使われているシンボルは使用数を添えて拒否するので、force=trueで押し切るか、先に配置を消すこと"
    )]
    fn delete_user_symbol(
        &self,
        Parameters(p): Parameters<DeleteUserSymbolParams>,
    ) -> Result<String, ErrorData> {
        let (path, in_use) = self
            .doc
            .delete_user_symbol(&p.id, p.force)
            .map_err(internal)?;
        json_ok(&serde_json::json!({ "path": path, "in_use": in_use }))
    }

    #[tool(
        description = "任意の編集コマンド列を実行する。シート追加(add_sheet: name/size/orientation。kind=\"panel\"で2D盤レイアウトシート、省略時は回路図)/削除(remove_sheet。最後の1枚は断る)/改名(rename_sheet。前後の空白は除き、空の名前とほかのシートと同じ名前は断る。add_sheetとduplicate_sheetのnameも同じ)、エンティティ追加(add_entity)/更新/削除/移動、表題欄設定(set_title_block)のほか、改訂欄の書き換え(set_revisions: 記号/日付/内容/承認の行リスト。表題欄のRevは最新行に連動)、シートの注記文字高の設定(set_sheet_annotation_text: height_mm=1.0〜3.5mm。配線注記・線番・ネットタグの大きさが一緒に変わる。nullで既定2.0mmへ戻す)、シートの配線の描き方の設定(set_sheet_wire_style: weight_mm=0.18〜1.0mm で配線の線の太さ、nullで既定0.35mm。hide_notes=true で配線注記=線径・色名・長さを描かない。symbol_weight_mm=0.18〜1.0mm でシンボル・ブロックの外形の線の太さ、nullで既定0.3mm。vivid_colors=true で配線を純色で描く。hide_numbers=true で線番 (配線のネット名・番号の文字) を描かない。5つは必ず一緒に設定され、省略した値は既定へ戻る。シートのタグの行き先の書き方はset_sheet_xref_style(sheet_id/style=zone|sheet_name|none。zoneはゾーン住所を旗の外へ、sheet_nameは他のシートの名前を旗の中へ書く。noneはそのシートに自動の相互参照 (ラベル・デバイスの住所) を描かない。ネットラベルのattrs.tag_destは行き先の自由な文字、attrs.tag_flow=\"out\"は旗の先端を本体の遠い端へ置く)。配線エンティティは dashed=true と weight_mm=0.18〜2.0mm を、図形の線は arrow_end=true を持てる。set_text_font の text_font.pen_mm=0.1〜1.0mm で文字を一定の太さで描き、text_font.spacing=0.3〜3 で全ての文字の字間を、text_font.stretch=0.3〜3 で字の横の伸縮率 (字形と送り) を変える。注記 (text) も spacing と stretch を持てる)、線番のネット単位自動採番(renumber_wires: mode=append で未採番のネットだけ追い番、mode=renumber で全振り直し、sheet_id省略で図面全体、start=開始番号(省略すると線番の書式の開始番号)、fixed=この実行で変えない線番の一覧。確定の印がある線番は指定しなくても変わらず、ほかのネットにも配らない。mode=except_manual は自動の線番だけを振り直し、手動の線番を保持する。mode=new は append、mode=all は renumber と同じ。同じ名前のネットラベルでシートをまたぐネットはプロジェクト全体で1つの線番になり (sheet_idを指定してもそのネットの配線すべてに付く)、信号の名前のラベルが付いたネットは1枚に閉じていても番号を付ける。電源・接地の名前 (P24・N24・PE・GND・0V・接地や電源レールの印の名前など) を持つネットには、どのmodeでも番号を付けず、図面とnetlistは番号の代わりに名前を出す。mode=renumber (all) は手動の番号も置き換える)、線番の書式(set_wire_numbering: rule={scope:net|connection, through_terminal:keep|change, format:[{type:text,text}|{type:sheet,digits}|{type:zone_row}|{type:zone_col}|{type:counter,digits}|{type:potential_name}], reset:project|sheet|potential, start, step, exclude:[{from,to}], unique_in:project|sheet, show:once_per_sheet|every_wire}。省略した項目は既定値。scope=connectionは接続 (電線1本) ごとに番号を付け、番号は接続のデータ (project.connection_data) が持ち、ネットの接続の番号が揃わない配線は番号を持たない (図面と帳票は接続の番号を出す)。through_terminal=changeはscope=netで端子台の端子の両側を別の番号にする。potential_nameは電位を指定したラベルや印の名前 (無いネットは要素と直前直後の固定の文字を省く)、reset=potentialは電位名ごとに連番を戻す。連番(counter)はちょうど1つ。プロジェクトに保存し、以後の採番すべてで使う。付いている線番は変えない)、線番の個別指定(set_wire_numbers: numbers=[{wire_id,number,fixed?}]。fixed=trueで線番を確定し採番で変わらなくする・falseで解除・省略で変更なし。number=nullは線番と確定の両方を消す。確定や解除はネットの配線すべて(get_netlistのwire_ids)を指定する。確定した配線はエンティティのnet_fixed=true。線番はネット単位で、set_wire_numbersも配線のネット全体に付く。set_wire_number(anchors=[配線id]/text/state=manual|auto|issued/allow_duplicate/change_issued)はネットに1つの線番を付け、ほかのネットと同じ文字はallow_duplicate=trueでなければ断る。確定の線番の変更と削除はchange_issued=trueでなければ断るので、ユーザーが認めたときだけ付ける。線番の状態の変更は set_wire_number_state(ids=[線番の表のid]/state=manual|auto|issued。issued=確定はどの採番でも変わらない)、電位の指定(set_potential: sheet_id/id=ネットラベルか電源・接地の印/potential={kind:dc|ac|pe|signal|unknown, nominal_v?, pole?:plus|minus|l|l1|l2|l3|n}。nullで解除。一覧はget_potentials)。線番の一覧はプロジェクトのwire_numbers、配線のnetはその写し。netが無い配線でも、ラベルでつながる別のシートの線番は図面とget_netlistのwire_noに出る)、PLC I/O割付表の置換(set_plc_assignments)、シートの用紙サイズ・向きの変更(set_sheet_paper: sheet_id/size/orientation、盤レイアウトシートはscale=1|2|5|10|20で尺度1:Sも指定でき、省略すれば変えない。回路図シートにscaleを指定するとエラー。盤の座標と寸法は実寸mmのままで、用紙がS倍の範囲を映す。既存エンティティの座標もゾーン分割もそのまま。新しい用紙の外に出たエンティティはERC警告erc.outside_paperで報告するだけで動かさない)、プロジェクト名・番号・表題欄の一括設定(set_project_meta: name?/no?/company?/drawing_no?/title?。省略した欄は変更しない。noだけは3状態で、null を送るとプロジェクト番号を未設定へ戻す。company/drawing_no/titleは全シートの表題欄へ同じ値を書き込む)が使える。ハーネス境界は専用コマンドではなくadd_entityでkind=\"harness\"のエンティティ(points=矩形4点・name・note)を追加する(内包した配線が電線リストのハーネス列に載る)。**ハーネスは電線をまとめる境界専用**で、筐体・強調枠・注記の枠はadd_entityでkind=\"shape\"の図形(shape=\"rect\"は対角2点・\"line\"は両端2点・\"circle\"は中心と円周上の1点・\"polyline\"はN点。points・stroke=色トークン(default/accent/warning/success/muted)・stroke_width_mm=0.1〜2.0・fill=色トークンかnull・dashed=true/false)を使う。図形は電気的な意味を持たず、ネットリスト・ERC・部品表・電線リストのどれにも出てこないので、筐体をハーネスで囲んだときのように電線リストのハーネス列が汚れない。端子台の内容 (端子番号・ジャンパ・付属品・内部側の向き) は端子台の機器が持ち、set_strip_terminals・set_strip_jumpers・set_strip_accessories・set_strip_sides (idは端子台の機器。端子は鍵=極の番号+段記号。各コマンドは一覧を丸ごと置き換える) で指定する。update_entityで端子台シンボルのattrs[\"jumpers\"] (\"1-2,3-4\" のように端子番号の対をカンマ区切りにした値。全て外すときは属性ごと削除)・terminal_numbers・accessories・swappedを書き換える方法も使え、内容は機器へ取り込まれる。ジャンパはどの2端子にも指定できる (隣り合う端子は太線、離れた端子は内部側の線、別のシンボルの端子は短い線と相手先の文字で描く)。端子台のシンボル1つは split_strip_symbol (sheet_id/entity_id/poles=新しいシンボルに描く極の番号 \"5-8\" や \"1-4,9\"/to_sheet_id/at) で2つに分けられる。番号・ジャンパ・付属品・接続に記録したデータは端子と一緒に移るが、配線は図面に残るので移した端子は配線し直す。**多段端子台 (terminal_block_{n}p_{levels}l) では段記号まで書く**: \"1a-1b\"。段記号なしの数字だけの指定と存在しない端子を指す指定は接続せず、端子台チェックが指摘する。参照記号が同じでattrs[\"strip_poles\"] (例 \"5-8\") が重ならない端子台シンボルは、複数のシートに分けても1台の端子台になる。盤レイアウトシートの盤外形・DINレール・ダクト・フットプリントも専用コマンドではなくadd_entityでkind=\"panel_outline\"(at/w/h/name)・\"din_rail\"(y=取付線・x1・x2)・\"duct\"(at/w/h)・\"footprint\"(at/w/h/rotation=0か90/reference=回路図の参照記号/part_no/item_no=バルーンのアイテム番号)・\"panel_legend\"(at=凡例表の左上。中身はそのシートのフットプリントから自動で導出する)を追加する。盤のアイテム番号(バルーン)は renumber_panel_items(sheet_id) で読み順に1..Nを自動採番し、set_panel_item_numbers(sheet_id/numbers=[{footprint_id,item_no}]) で個別に指定できる(item_no=nullで消す)。番号は部品表(BOM)のアイテム番号列と盤内部品配置表(帳票 panel-placement)に連動する。回路図シートには電線品番凡例ブロックもadd_entityでkind=\"wire_legend\"(at=表の左上)として置ける。中身(線色・sq・電線品番・使用長合計)はそのシートの配線から自動で導出し、ネットリスト・ERC・部品表・電線リストのどれにも出てこない。部品表(BOM)には部品行の後ろへ電線品番ごとの集約行(数量欄にプロジェクト全体の使用長合計をm単位・小数第2位まで、品番が引けない配線は\"(未割当)\"の1行にまとめる)が自動で付く。ネットの接続順は set_net_sequence (ends=同じネットの端子を順に1回ずつ) と remove_net_sequence (ends) で指定と解除をする (get_net_order で調べる)。各コマンドの完全なスキーマは入力スキーマを参照。実行結果のpatchを返す"
    )]
    fn execute_commands(
        &self,
        Parameters(p): Parameters<ExecuteCommandsParams>,
    ) -> Result<String, ErrorData> {
        let mut patches = Vec::new();
        for (i, cmd) in p.commands.into_iter().enumerate() {
            // 失敗したコマンドは黙って捨てない (G17): 何番目がなぜ落ちたかまで返す
            let patch = self.doc.execute(cmd).map_err(|e| {
                ErrorData::invalid_params(
                    format!(
                        "commands[{i}] が拒否されました: {e} (ここまでの{}件は適用済み。取り消すにはundoを{}回)",
                        patches.len(),
                        patches.len()
                    ),
                    None,
                )
            })?;
            patches.push(patch);
        }
        json_ok(&patches)
    }

    #[tool(
        description = "図面の要素を移動・90度回転・左右反転・上下反転する (transform_entities コマンド)。部品のピンにつながった配線は追従し、必要な接続点も足される。ピンが配線の途中や角に載っていた場合は、その配線は動かさず、元の位置からピンまでの配線を足してつながりを保つ (follow_wires=false で部品だけを動かす)。undo一発で戻る。無いid、DINレールを含む回転、部品を含めない寸法線の回転は、何も変えずに拒否する。文字・表・単独の銘板は位置だけが移り、向きは変わらない"
    )]
    fn transform_entities(
        &self,
        Parameters(p): Parameters<TransformEntitiesParams>,
    ) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let patch = self
            .doc
            .execute(Command::TransformEntities {
                sheet_id,
                ids: p.ids,
                transform: p.transform,
                follow_wires: p.follow_wires.unwrap_or(true),
            })
            .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;
        json_ok(&patch)
    }

    #[tool(
        description = "開始テンプレート(白紙から作図を始めるための回路の雛形)の一覧を返す。各テンプレートはid・名称(英/日)・説明・入っているコマンド数を持つ。同梱は24V制御基本・モータ起動回路・非常停止回路で、ユーザーが~/MadakeCAD/templates/へ置いたテンプレートも含む。適用はapply_template"
    )]
    fn list_templates(&self) -> Result<String, ErrorData> {
        let list = madake_core::templates::list();
        let templates: Vec<serde_json::Value> = list
            .templates
            .iter()
            .map(|t| {
                serde_json::json!({
                    "id": t.id,
                    "name": t.name,
                    "name_ja": t.name_ja,
                    "description": t.description,
                    "description_ja": t.description_ja,
                    "builtin": t.builtin,
                    "command_count": t.commands.len(),
                })
            })
            .collect();
        json_ok(&serde_json::json!({ "templates": templates, "issues": list.issues }))
    }

    #[tool(
        description = "開始テンプレートをシートへ適用する(部品・配線・ネットラベル一式が入る)。テンプレートはERC指摘ゼロの状態で入るので、そこから編集を足していく。適用は1回の編集として履歴に乗るためundo一発で全体が戻る。適用後は必ずrun_verificationで確認する"
    )]
    fn apply_template(
        &self,
        Parameters(p): Parameters<ApplyTemplateParams>,
    ) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let patch = self
            .doc
            .apply_template(&p.template_id, sheet_id, self.doc.mcp_origin())
            .map_err(internal)?;
        json_ok(&serde_json::json!({
            "template_id": p.template_id,
            "sheet_id": sheet_id,
            "revision": patch.revision,
            "entities_added": patch.ops.len(),
        }))
    }

    #[tool(
        description = "使える回路マクロ(現場で作った回路をそのまま再利用する部品)の一覧を返す。各マクロはid・名称(英/日)・分類・基準点・バリアントキー(A〜。Aが既定)・値セット(定格や型番を一括設定する値の組)を持つ。置き場は~/MadakeCAD/macros/。挿入はapply_macro、新しく作るのはsave_macro"
    )]
    fn list_macros(&self) -> Result<String, ErrorData> {
        let list = madake_core::macros::list();
        let macros: Vec<serde_json::Value> = list
            .macros
            .iter()
            .map(|m| {
                serde_json::json!({
                    "id": m.id,
                    "name": m.name,
                    "name_ja": m.name_ja,
                    "description": m.description,
                    "description_ja": m.description_ja,
                    "category": m.category,
                    "base_point": m.base_point,
                    "variants": m.variant_keys(),
                    "placeholders": m.placeholders,
                    "value_sets": m.value_sets,
                    "command_count": m.commands.len(),
                })
            })
            .collect();
        json_ok(&serde_json::json!({
            "macros": macros,
            "issues": list.issues,
            "user_dir": list.user_dir,
        }))
    }

    #[tool(
        description = "図面の一部(選択したエンティティ)を回路マクロとして保存する。座標は基準点(選択範囲の左下のピン)からの相対で保存され、線番は捨てられる(挿入先で振り直すため)。idとvariant(A〜Z)を渡すと既存マクロのバリアントとして足す(登録済みなら置き換え、プレースホルダは参照記号が同じシンボルへ結び付く)。図面は変更しない"
    )]
    fn save_macro(&self, Parameters(p): Parameters<SaveMacroParams>) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let meta = madake_core::macros::MacroMeta {
            id: p.id.unwrap_or_default(),
            name: p.name,
            name_ja: p.name_ja.unwrap_or_default(),
            description: p.description.unwrap_or_default(),
            description_ja: p.description_ja.unwrap_or_default(),
            category: p.category.unwrap_or_default(),
            placeholders: p.placeholders,
            value_sets: p.value_sets,
            variant: p.variant,
        };
        let (m, path) = self
            .doc
            .save_macro(sheet_id, &p.entity_ids, &meta)
            .map_err(internal)?;
        json_ok(&serde_json::json!({
            "id": m.id,
            "base_point": m.base_point,
            "command_count": m.commands.len(),
            "path": path,
        }))
    }

    #[tool(
        description = "回路マクロをシートへ挿入する。基準点が指定位置(at)へ来るように置かれ、参照記号は図面で使用済みの次の番号へ自動で振り直される(2回挿入しても重複しない)。バリアントを指定すると代替回路が入り、値セット(value_set)を指定すると定格・型番などが一括設定される。挿入は1回の編集として履歴に乗るためundo一発で全体が戻る。挿入後は必ずrun_verificationで確認する"
    )]
    fn apply_macro(&self, Parameters(p): Parameters<ApplyMacroParams>) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let patch = self
            .doc
            .apply_macro_mirrored(
                &p.macro_id,
                p.variant.as_deref(),
                p.value_set.as_deref(),
                sheet_id,
                p.at,
                p.rotation.unwrap_or(0),
                Mirror { x: p.mirror_x.unwrap_or(false), y: p.mirror_y.unwrap_or(false) },
                self.doc.mcp_origin(),
            )
            .map_err(internal)?;
        json_ok(&serde_json::json!({
            "macro_id": p.macro_id,
            "value_set": p.value_set,
            "sheet_id": sheet_id,
            "revision": patch.revision,
            "entities_added": patch.ops.len(),
        }))
    }

    #[tool(
        description = "PLC I/O割付表を読む。図面に置かれているPLCモジュール(参照記号・点数・DI/DO)と、各点のアドレス・信号名・コメント・接続先・線番を返す。信号名とコメントは割付表が正で、接続先と線番は図面の結線から読み取った値(図面を直せば変わる)。編集はset_plc_assignments、I/O図面の生成はgenerate_plc_sheet"
    )]
    async fn get_plc_assignments(
        &self,
        Parameters(p): Parameters<PlcModuleParams>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            doc.compute(&doc.snapshot(), |project| {
                let refs = match p.module_ref {
                    Some(r) => vec![r],
                    None => madake_core::plc::assigned_module_refs(project),
                };
                let modules: Vec<serde_json::Value> = refs
                    .iter()
                    .zip(madake_core::plc::plc_points_of(project, &refs))
                    .map(|(module_ref, points)| {
                        serde_json::json!({
                            "module_ref": module_ref,
                            "points": points,
                        })
                    })
                    .collect();
                json_ok(&serde_json::json!({
                    "placed_modules": madake_core::plc::plc_modules(project),
                    "modules": modules,
                }))
            })
        })
        .await
    }

    #[tool(
        description = "PLC I/O割付表を丸ごと置き換える(プロジェクト全体のリストを渡す)。各行は module_ref(モジュールの参照記号 例 PLC1)・address(例 X0 / %I0.0 / I:0/0)・signal_name・comment と id(UUID)。行の並びがそのままモジュールの点番号(1行目=点1)になる。接続先と線番は図面から導くのでここには書かない。1回の編集として履歴に乗るためundo一発で元の表に戻る"
    )]
    fn set_plc_assignments(
        &self,
        Parameters(p): Parameters<SetPlcAssignmentsParams>,
    ) -> Result<String, ErrorData> {
        let count = p.assignments.len();
        let patch = self
            .doc
            .set_plc_assignments(p.assignments, self.doc.mcp_origin())
            .map_err(internal)?;
        json_ok(&serde_json::json!({ "rows": count, "revision": patch.revision }))
    }

    #[tool(
        description = "PLC I/O図面(ラダーページ)を新しいシートとして生成する。縦バスから各点へ1点=1ラングで横ラングを引き、モジュールのシンボルと、各点のアドレス+信号名のテキストを置く。割付表に行が足りなければアドレスを自動採番して表にも入れる(三菱=8進のX0,X1..X7,X10、Siemens=%I0.0のバイト.ビット、Allen-Bradley=I:0/0のワード/ビット)。生成は1回の編集として履歴に乗るためundo一発でページごと消える。このツールが作るのは縦バス+横ラングの新しいシート (A3横、名前は「PLC <参照記号>」) だけで、1ページに収まらない点数でも分割しない。横バス+縦ラングと、前のI/Oページへの同居・分割は指定できない (アプリのPLC I/Oの生成設定か、Link APIの POST /api/v1/plc/generate の options で指定する)"
    )]
    fn generate_plc_sheet(
        &self,
        Parameters(p): Parameters<GeneratePlcSheetParams>,
    ) -> Result<String, ErrorData> {
        let spec = madake_core::plc::PlcModuleSpec {
            points: p.points,
            kind: p.kind,
            address_prefix: p.address_prefix.unwrap_or_default(),
            address_style: p.address_style,
        };
        let options = madake_core::plc::PlcSheetOptions {
            rung_spacing_mm: p
                .rung_spacing_mm
                .unwrap_or(madake_core::plc::DEFAULT_RUNG_SPACING_MM),
            start_skip: p.start_skip.unwrap_or(0),
            ..Default::default()
        };
        let patch = self
            .doc
            .generate_plc_sheet(&p.module_ref, &spec, &options, self.doc.mcp_origin())
            .map_err(internal)?;
        json_ok(&serde_json::json!({
            "module_ref": p.module_ref,
            "points": p.points,
            "symbol_id": spec.symbol_id(),
            "revision": patch.revision,
        }))
    }

    #[tool(
        description = "シンボルをシートに配置する。作成されたエンティティidと、参照記号 (reference。省くとプロジェクト全体で次の番号が付く) と、置いた部品のピン(pins: 番号・名前・用紙座標x/y・向きdir)を返す。配線はこの座標を使うかconnect_pinsでピン名を指定する。多ピンの機器は symbol_id=\"block\" + attrs.block_pins で名前付きピンのブロックとして作る。USB・3.5mmオーディオ・DCジャックのように複数の導体を運ぶコネクタは、導体ごとのピンにせず block_pins のピンに contacts (例 {\"no\":\"U3\",\"name\":\"USB-A メス\",\"contacts\":[\"VBUS\",\"D-\",\"D+\",\"GND\"]}) を付けたポートのピン1本で描く (接点は1ピンに2〜32個、前後の空白は除き、ピンの中で重ならない)。ピンに connector (usb_a_f usb_a_m usb_c_f usb_c_m micro_b_f micro_b_m jack35_f jack35_m dc_f dc_m screw jst_ph_f jst_xh_f。_f=メス、_m=オス) を付けると外形の辺にそのコネクタの絵を描く (絵だけで、導体は contacts に書く)。続けて並ぶ同じ種類の screw / jst_ph_f / jst_xh_f のピンに同じ connector_ref (例 J3) を付けると1つの本体になる。コネクタのあるピンの接続点は外形から5mmなので、位置は get_pins で読む。狭い間隔の機器・小さいコネクタは attrs.block_pitch=\"2.5\" で2.5mm間隔にできる (外形は2.5mm刻み、最小5×5mm、ピンn本の辺は(n+1)×2.5mm以上、connector の絵は使えない)。attrs.block_caption=\"inside\" で参照記号と型番を外形の上ではなく中央に書く。attrs.block_leads=\"none\" (block_numbers=\"inside\" のときだけ) でリード線を描かずピンを外形の辺の上に置く。どのシンボルも attrs.caption_layout (JSON {\"ref\":{\"x\",\"y\",\"h\",\"anchor\",\"hide\"},\"value\":{…}}。配置点からのずれmm・文字サイズ・寄せ start/middle/end・非表示) で参照記号と型番を行ごとに置ける。attrs.block_numbers=\"inside\" でピン番号を外形の内側に描く (同じ高さ・同じ列で向かい合う貫通ピンの番号は、交わる辺 (左右の組なら上下、上下の組なら左右) にピンが無いときだけ外形の中央に1つ描く。ピン名は描かないので、信号名は配線のネットラベルで出す。connector の絵は使えない)。同じピン番号は向かい合う辺 (左と右、または上と下) に1回ずつ置ける貫通ピンになる (両側は同じ名前で、contacts・connector は付けない。2つの接続点は1つのノード。U1.1 だけでは曖昧なので U1.1#1 / U1.1#2 で選ぶ。#1・#2 はピン表の定義順 (左・右・上・下の順。回転・反転の前なので、反転したブロックでは #1 が画面の右に描かれる)。同じ辺・隣り合う辺・3回目は断る)。ピンの no を省く (空にする) と番号なしのピンになり、名前 (name。ブロックの中で一意。同じ名前の番号なしのピンは断る) がピンの鍵になる (get_pins・connect_pins・ネットリスト・KiCad/DXF の書き出しはその名前を使い、番号は箱の外に書かない。貫通ピンにはできない)。block_pins の辺の配列には {\"gap\":n} (n=1〜20。その辺のピンの位置を n 行空ける) と {\"caption\":\"文字\"} (1行を使い、箱の中にピン名と同じ大きさの太字で書く。左辺は左寄せ、右辺は右寄せ) も並べられる (どちらもピンではなく、get_pins に出ない。行は全辺で400まで)。attrs.block_pin_text (1.5〜5.0mm、既定2) でピン名・見出し・番号の文字の高さを変えられ、箱の最小幅もそれに合わせて広がる。attrs.block_view=\"1\" で、1つの機器 (同じ参照記号) を複数のシートに分けて描く部分表示になる (同じ参照記号の部分表示は1つの部品: 重複・部品表・場所の文字で1つと数える。同じピンを2つの部分表示が出すと erc.view_pin_repeated、型番の食い違いは erc.view_part_mismatch)。同梱の補助記号: power_rail (電源の印。**値 (value) がネット名**で、同じ値の印どうし・同名のネットラベル・確定のネット名の印とシートを跨いでも1つのネットになる。値は棒の上に印字され、空だと検証が erc.empty_net_name の警告を出す。参照記号は付けず、部品表・参照記号の検査の対象外)・connector_contact (配線の途中のコネクタ接点。半径1mmの円で、左右のピン (定義の番号は同じ1) は1つの節点、参照記号=コネクタ名 (J7)・値=極の番号。ピンの鍵は極の番号 (値5なら J7:5 / get_pins・connect_pins の J7.5#1 が左・#2 が右。値が空なら1)で、同じコネクタの同じ極が別々のネットにあると erc.contact_pole_repeated のエラー。同じ参照記号を何個置いてもよく、空だと erc.empty_reference。部品表は同じ参照記号を1つのコネクタと数え、SPICEでは0Ωの素通し)・transistor_npn / transistor_pnp (B C E)・photocoupler (A K C E)・opamp (- + OUT V+ V-)・tvs_diode (双方向、2ピン。transistor・photocoupler・opamp・tvs はシミュレーションに模型が無く、役割の無い部品として扱う)"
    )]
    fn place_symbol(
        &self,
        Parameters(p): Parameters<PlaceSymbolParams>,
    ) -> Result<String, ErrorData> {
        if resolve_symbol(&p.symbol_id).is_none() {
            return Err(ErrorData::invalid_params(
                format!("unknown symbol_id: {}", p.symbol_id),
                None,
            ));
        }
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let id = Uuid::new_v4();
        let entity = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id,
            symbol_id: p.symbol_id,
            at: Point::new(p.x, p.y),
            rotation: p.rotation.unwrap_or(0) % 360,
            mirror: false,
            reference: p.reference.unwrap_or_default(),
            value: p.value.unwrap_or_default(),
            attrs: p.attrs.unwrap_or_default(),
        });
        let patch = self
            .doc
            .execute(Command::AddEntity { sheet_id, entity })
            .map_err(internal)?;
        // 参照記号を省くとエンジンが番号を付けるので、付いた参照記号を返す
        let mut reference = String::new();
        let pins = {
            let engine = self.doc.engine.lock().unwrap();
            madake_core::device_view::distinct_view(engine.project())
                .sheet(sheet_id)
                .and_then(|sheet| {
                    let mut part = madake_core::pin_wiring::sheet_part_pins(sheet, id)?;
                    if let Some(madake_core::model::Entity::Symbol(s)) = sheet.entities.get(&id) {
                        reference.clone_from(&s.reference);
                        madake_core::pin_wiring::name_part_terminals(&engine.project().devices, s, &mut part);
                    }
                    Some(part)
                })
                .map(|p| p.pins)
                .unwrap_or_default()
        };
        json_ok(&serde_json::json!({ "entity_id": id, "reference": reference, "revision": patch.revision, "pins": pins }))
    }

    #[tool(description = "配線(ポリライン)をシートに描く。作成されたエンティティidを返す")]
    fn draw_wire(&self, Parameters(p): Parameters<DrawWireParams>) -> Result<String, ErrorData> {
        if p.points.len() < 2 {
            return Err(ErrorData::invalid_params(
                "wire needs at least 2 points",
                None,
            ));
        }
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let id = Uuid::new_v4();
        let entity = Entity::Wire(Wire {
            id,
            points: p.points,
            color: p.color.unwrap_or_else(|| "black".into()),
            sq: p.sq.unwrap_or(0.3),
            length_m: p.length_m,
            length_source: Default::default(),
            part_no: p.part_no,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        });
        let patch = self
            .doc
            .execute(Command::AddEntity { sheet_id, entity })
            .map_err(internal)?;
        json_ok(&serde_json::json!({ "entity_id": id, "revision": patch.revision }))
    }

    #[tool(
        description = "配置済み部品のピンを返す。reference(参照記号)かentity_idで指定する。部品ごとにentity_id・参照記号・symbol_id・外形bbox(ブロックはピン間隔の刻み (5mm間隔は5mm、2.5mm間隔は2.5mm) で丸めた後)と、各ピンの番号・名前・用紙座標x/y・向きdir(回転と反転の後。電線が出ていく向き)を返す。ピン座標は自分で計算せずこのツールで読む。ポートのピンは contacts (接点の並び) も返す。ブロックのすき間と見出しの行はピンではないので返さない。番号なしのピンは number に名前を返す (それがピンの鍵)"
    )]
    async fn get_pins(&self, Parameters(p): Parameters<GetPinsParams>) -> Result<String, ErrorData> {
        let key = match (p.reference, p.entity_id) {
            (Some(r), _) => r,
            (None, Some(id)) => id.to_string(),
            (None, None) => {
                return Err(ErrorData::invalid_params(
                    "reference か entity_id のどちらかを指定する",
                    None,
                ))
            }
        };
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        self.off_runtime(move |doc, _| {
            let project = doc.snapshot().view();
            let sheet = project.sheet(sheet_id).ok_or_else(|| ErrorData::invalid_params("sheet not found", None))?;
            let parts = madake_core::pin_wiring::find_parts(&project.devices, sheet, &sheet_symbol_defs(sheet), &key);
            json_ok(&serde_json::json!({ "parts": parts }))
        })
        .await
    }

    #[tool(
        description = "2本のピンをピン名で指定して配線する(座標は計算しなくてよい)。from/toは\"参照記号.ピン\"(例: \"U1.SDA\"、\"J1.2\"。ピンは番号でも名前でも、参照記号の代わりにentity idでもよい)。同じ番号のピンが2つある部品(貫通端子の左右など)は\"TB1.1#2\"のように#で何番目かを選ぶ(番号はピン表の定義順で、回転・反転の前。反転した部品では#1が画面の右に描かれることがある)。経由点viaが無ければ両端の向きでZ字・L字・直線の直角配線を引き、折れ点は2.5mmグリッドにそろえる。部品は避けない。経路が別のピンの上を通ると(そのピンまで接続されてしまうので)何も作らずに断り、そのピンを知らせるので、viaで経由点を足して引き直す。color/sq/length_m/part_noはdraw_wireと同じ。作成した配線idと頂点列pointsを返す。**複数の配線はconnectionsに並べて1回で引く**(配線1本ごとに呼ばない。全部引けるときだけ引き、undo一発で全部消える。誤りがあれば何番目かを知らせて1本も引かない。上位のcolor/sq/part_noは各配線の既定値)"
    )]
    fn connect_pins(
        &self,
        Parameters(p): Parameters<ConnectPinsParams>,
    ) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let single = p.connections.is_none();
        let connections = match (p.connections, p.from, p.to) {
            (Some(list), None, None) if !list.is_empty() => list,
            (None, Some(from), Some(to)) => vec![PinConnection {
                from,
                to,
                via: p.via,
                color: None,
                sq: None,
                length_m: p.length_m,
                part_no: None,
            }],
            _ => {
                return Err(ErrorData::invalid_params(
                    "from と to (1本) か connections (複数) のどちらか一方を指定する",
                    None,
                ))
            }
        };
        // ピンの解決から追加までを同じロックの中で行う (間で部品が動くと端点がピンから外れる)
        let origin = self.doc.mcp_origin();
        let (patch, wires) = self.doc.edit_with(|engine| {
            let mut wires = Vec::with_capacity(connections.len());
            {
                let view = madake_core::device_view::distinct_view(engine.project());
                let sheet =
                    view.sheet(sheet_id).ok_or_else(|| ErrorData::invalid_params("sheet not found", None))?;
                let defs = sheet_symbol_defs(sheet);
                for (i, c) in connections.into_iter().enumerate() {
                    let points = madake_core::pin_wiring::plan_connection(
                        &engine.project().devices,
                        sheet,
                        &defs,
                        &c.from,
                        &c.to,
                        c.via.as_deref().unwrap_or_default(),
                    )
                    .map_err(|e| {
                        let e = if single { e } else { format!("connections[{i}] ({} → {}): {e}。1本も引いていません", c.from, c.to) };
                        ErrorData::invalid_params(e, None)
                    })?;
                    wires.push(Wire {
                        dashed: false,
                        weight_mm: None,
                        id: Uuid::new_v4(),
                        points,
                        color: c.color.or_else(|| p.color.clone()).unwrap_or_else(|| "black".into()),
                        sq: c.sq.or(p.sq).unwrap_or(0.3),
                        length_m: c.length_m,
                        length_source: Default::default(),
                        part_no: c.part_no.or_else(|| p.part_no.clone()),
                        net: None,
                        net_fixed: false,
                        number: None,
                        net_name: None,
                    });
                }
            }
            let commands = wires
                .iter()
                .map(|w| Command::AddEntity { sheet_id, entity: Entity::Wire(w.clone()) })
                .collect();
            let patch = engine.execute_batch(commands, origin).map_err(internal)?;
            Ok::<_, ErrorData>((Some(patch), wires))
        })?;
        let patch = patch.expect("patchは必ずある");
        if single {
            let w = &wires[0];
            return json_ok(&serde_json::json!({ "entity_id": w.id, "points": w.points, "revision": patch.revision }));
        }
        let wires: Vec<_> = wires
            .iter()
            .map(|w| serde_json::json!({ "entity_id": w.id, "points": w.points }))
            .collect();
        json_ok(&serde_json::json!({ "wires": wires, "revision": patch.revision }))
    }

    #[tool(
        description = "差し込み1極のかみ合わせ(connector_plug=オスとconnector_socket=メス)を5mm離して(2.5mmグリッド上・外形は接するだけ)向かい合わせに1回で置く(undo一発で組ごと消える)。orientation=horizontal(左右、既定)/vertical(上下)、male_side=first(左/上がオス、既定)/second。参照記号はプラグとソケットの両方に付くが、印字はソケット側だけ(プラグはhide_reference。同じ記号の組は重複エラーにならない)、値はソケット側に付く。外側の2つの接続点first/second(用紙座標)と2つのentity idを返す。**複数の組(多極コネクタの各極など)はmatesに並べて1回で置く**(undo一発で全部消える)。極番号poleを付けると(プラグ・ソケット両方のpole属性)電線リストが「参照記号:1」の代わりに「参照記号:極番号」と書く。matesで極番号なしに同じ参照記号を並べると並び順に1,2,3…と振る。配線はconnect_pins(\"<entity_id>.1\")か返した座標で行う"
    )]
    fn place_mate(&self, Parameters(p): Parameters<PlaceMateParams>) -> Result<String, ErrorData> {
        use madake_core::pin_wiring::{mate_pair, MaleSide, MateOrientation};
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let single = p.mates.is_none();
        let specs = match (p.mates, p.x, p.y) {
            (Some(list), None, None) if !list.is_empty() => list,
            (None, Some(x), Some(y)) => vec![MateSpec {
                x,
                y,
                orientation: p.orientation,
                male_side: p.male_side,
                reference: p.reference,
                value: p.value,
                pole: p.pole,
            }],
            _ => {
                return Err(ErrorData::invalid_params(
                    "x と y (1組) か mates (複数) のどちらか一方を指定する",
                    None,
                ))
            }
        };
        // 極番号なしで同じ参照記号が複数回並ぶ組は、並び順に 1, 2, 3 … と振る (1回だけの参照記号には付けない)
        // 規則: 空白だけの極番号は無指定。無指定が同じ参照記号に2組以上あれば、明示された極番号を飛ばして
        // 1から順に振る
        let explicit_pole = |m: &MateSpec| m.pole.as_deref().map(str::trim).filter(|p| !p.is_empty()).map(str::to_string);
        let mut unnumbered: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let mut taken: std::collections::BTreeSet<(&str, String)> = std::collections::BTreeSet::new();
        for m in &specs {
            let Some(r) = m.reference.as_deref().filter(|r| !r.is_empty()) else { continue };
            match explicit_pole(m) {
                Some(p) => {
                    taken.insert((r, p));
                }
                None => *unnumbered.entry(r).or_default() += 1,
            }
        }
        let mut next_pole: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        let poles: Vec<Option<String>> = specs
            .iter()
            .map(|m| {
                if let Some(p) = explicit_pole(m) {
                    return Some(p);
                }
                let r = m.reference.as_deref().filter(|r| !r.is_empty())?;
                if unnumbered.get(r).copied().unwrap_or(0) < 2 {
                    return None;
                }
                let n = next_pole.entry(r).or_default();
                loop {
                    *n += 1;
                    if !taken.contains(&(r, n.to_string())) {
                        return Some(n.to_string());
                    }
                }
            })
            .collect();
        let pairs: Vec<_> = specs
            .iter()
            .zip(&poles)
            .map(|(m, pole)| {
                let mut pair = mate_pair(
                    Point::new(m.x, m.y),
                    m.orientation.unwrap_or(MateOrientation::Horizontal),
                    m.male_side.unwrap_or(MaleSide::First),
                    m.reference.as_deref().unwrap_or_default(),
                    m.value.as_deref().unwrap_or_default(),
                );
                if let Some(p) = pole {
                    for half in [&mut pair.first, &mut pair.second] {
                        half.attrs.insert(madake_core::mate::POLE_ATTR.to_string(), p.clone());
                    }
                }
                pair
            })
            .collect();
        let commands = pairs
            .iter()
            .flat_map(|pair| [pair.first.clone(), pair.second.clone()])
            .map(|inst| Command::AddEntity { sheet_id, entity: Entity::Symbol(inst) })
            .collect();
        let patch = self
            .doc
            .execute_batch_as(commands, self.doc.mcp_origin())
            .map_err(internal)?;
        let placed: Vec<_> = pairs
            .iter()
            .map(|pair| {
                serde_json::json!({
                    "first_entity_id": pair.first.id,
                    "second_entity_id": pair.second.id,
                    "first": pair.first_point,
                    "second": pair.second_point,
                })
            })
            .collect();
        if single {
            let mut out = placed.into_iter().next().unwrap_or_default();
            out["revision"] = serde_json::json!(patch.revision);
            return json_ok(&out);
        }
        json_ok(&serde_json::json!({ "mates": placed, "revision": patch.revision }))
    }

    #[tool(
        description = "多芯ケーブルを、片側(または両側)を1本線で描いて1回で引く(例: USBプラグ側は1本線、基板側は芯ごとの配線4本)。cores=芯の名前の並び(または{core,color})。a/b=端ごとに pins(\"J45.1\"の並び。partを書けばピン番号か名前だけでもよい。同じ番号の2つ目は\"TB1.1#2\")か part(参照記号かentity id。pins省略でその部品のピンを順に使う)と style: multi=ピンから分岐点まで芯ごとに配線を引く(breakout_atで分岐点、省略でピンの先10mm。分岐の配線は線径・線色を持たず、線色は芯が持つ) / single=1本線をその部品に着ける。pins/partの代わりにlabels(芯と同じ数のネットラベル名の並び)を書くと、芯ごとの分岐の配線を区間と反対向きに10mm引いてその名前のネットラベルで終える(styleはmultiのみ、breakout_at必須。別シートの同名ラベルへ繋ぐ配線に使う)。**芯はピン順に対応する**(芯の数=ピンの数)。ネットリスト・電線リスト・ERCは芯ごとに端から端まで繋がり、1本線は位置では何にも繋がらない。偽の「分岐」ブロックや、1本の配線を複数のピンに触れさせる描き方(全ピンが短絡する)の代わりに使う。reference/part_no/sq/length_m(ケーブル全長)/shield/color/via(1本線の経由点)は任意。**複数のケーブルはcablesに並べて1回で引く**(全部引けるときだけ引き、undo一発で全部消える。誤りがあれば何番目かを知らせて1本も引かない)。ケーブルid・参照記号・1本線の点列runと、芯ごとの両端(a/b)と分岐の配線id(wire_ids)を返す。**ポートのピン1本に着けるとき**は pins にそのピンだけを書き (\"39.U3\"、style=single)、芯は同じ名前の接点に対応する (名前がどれも接点でなく数が同じなら並び順。並び順の対応は芯と接点の数が同じときだけ)。名前の一部の芯だけが接点と一致する場合と、ポートへの style=multi は断る"
    )]
    fn connect_cable(&self, Parameters(p): Parameters<ConnectCableParams>) -> Result<String, ErrorData> {
        use madake_core::cable_run::{plan_cable_run, CableRunSpec};
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let single = p.cables.is_none();
        let specs = match (p.cables, p.cores, p.a, p.b) {
            (Some(list), None, None, None) if !list.is_empty() => list,
            (None, Some(cores), Some(a), Some(b)) => vec![CableRunSpec {
                reference: p.reference,
                part_no: p.part_no,
                sq: p.sq,
                length_m: p.length_m,
                shield: p.shield,
                color: p.color,
                cores,
                a,
                b,
                via: p.via,
            }],
            _ => {
                return Err(ErrorData::invalid_params(
                    "cores と a と b (1本) か cables (複数) のどちらか一方を指定する",
                    None,
                ))
            }
        };
        // 型番に芯の表が登録されていれば、その表をケーブルの芯の表にする
        let tables: Vec<_> = {
            let db = self.parts.lock().unwrap();
            specs
                .iter()
                .map(|s| s.part_no.as_deref().and_then(|p| db.get_part(p.trim()).ok().flatten()).and_then(|p| p.cable_cores))
                .collect()
        };
        // 計画から追加までを同じロックの中で行う (間で部品が動くと端がピンから外れる)
        let origin = self.doc.mcp_origin();
        let (patch, planned) = self.doc.edit_with(|engine| {
            let view = madake_core::device_view::distinct_view(engine.project());
            let sheet = view.sheet(sheet_id).ok_or_else(|| ErrorData::invalid_params("sheet not found", None))?;
            let defs = sheet_symbol_defs(sheet);
            // 前のケーブルで引いた配線・付けた参照記号を次の計画が見るよう、写しのシートへ順に足す
            let mut working = sheet.clone();
            let mut planned = Vec::with_capacity(specs.len());
            for (i, spec) in specs.iter().enumerate() {
                // 省いた参照記号は、図面全体のハーネスとケーブルで使っていない番号にする
                let mut spec = spec.clone();
                spec.reference.get_or_insert_with(|| madake_core::harness::next_free_name(engine.project(), Some(&working)));
                let plan = plan_cable_run(&engine.project().devices, &working, &defs, &spec).map_err(|e| {
                    let e = if single { e } else { format!("cables[{i}]: {e}。1本も引いていません") };
                    ErrorData::invalid_params(e, None)
                })?;
                for e in plan.entities() {
                    working.entities.insert(e.id(), e);
                }
                planned.push(plan);
            }
            let mut commands: Vec<Command> = planned
                .iter()
                .flat_map(|plan| plan.entities())
                .map(|entity| Command::AddEntity { sheet_id, entity })
                .collect();
            for (plan, table) in planned.iter().zip(&tables) {
                if let Some(cores) = table {
                    commands.push(Command::SetCableCores { cable: plan.cable.id, cores: cores.clone() });
                }
            }
            let patch = engine
                .execute_batch(commands, origin)
                .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;
            Ok::<_, ErrorData>((Some(patch), planned))
        })?;
        let patch = patch.expect("patchは必ずある");
        let out: Vec<serde_json::Value> = planned
            .iter()
            .map(|plan| {
                let cores: Vec<serde_json::Value> = plan
                    .cable
                    .cores
                    .iter()
                    .zip(&plan.ends)
                    .map(|(core, ends)| {
                        let wire_ids: Vec<Uuid> = [&core.end_a, &core.end_b]
                            .into_iter()
                            .flatten()
                            .filter_map(|e| match e {
                                madake_core::CoreEnd::Wire { wire } => Some(*wire),
                                madake_core::CoreEnd::Pin { .. } => None,
                            })
                            .collect();
                        serde_json::json!({ "core": core.core, "a": ends[0], "b": ends[1], "wire_ids": wire_ids })
                    })
                    .collect();
                serde_json::json!({
                    "cable_id": plan.cable.id,
                    "reference": plan.cable.reference,
                    "run": plan.cable.run,
                    "cores": cores,
                })
            })
            .collect();
        if single {
            let mut one = out.into_iter().next().unwrap_or_default();
            one["revision"] = serde_json::json!(patch.revision);
            return json_ok(&one);
        }
        json_ok(&serde_json::json!({ "cables": out, "revision": patch.revision }))
    }

    #[tool(
        description = "シートのネットリスト(電気的接続グラフ)を返す。各ネットは名前・所属ピン(参照記号+ピン番号)・配線idを持つ。ポート (接点を持つピン) を含むネットは接点ごとに「<名前>.<接点>」のネットに分かれ、ピンに contact が付く"
    )]
    async fn get_netlist(&self, Parameters(p): Parameters<SheetRefParams>) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        self.off_runtime(move |doc, _| {
            json_ok(&*doc.netlist(Some(sheet_id)).map_err(|e| ErrorData::invalid_params(e, None))?)
        })
        .await
    }

    #[tool(
        description = "接続 (端子から端子への電線1本) の一覧と、接続がなくなった保存データ (orphans) を返す。各接続は key (データを書くときの鍵)・from・to・線色・sq・長さ (length_m と出所 length_source)・端末処理 (from_end/to_end。source=stored は記録した値、rule はルールの初期値) を持つ。device/strip/cable/net で絞り込める"
    )]
    async fn get_connections(
        &self,
        Parameters(filter): Parameters<madake_core::connection_data::ConnectionFilter>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            let snapshot = doc.snapshot();
            json_ok(&doc.compute(&snapshot, |p| madake_core::connection_data::filtered(p, &filter)))
        })
        .await
    }

    #[tool(
        description = "配線1本 (sheet_id, wire_id) のネットの接続順を返す。検証の conn.sequence_stale の指摘は、wire_id の代わりに terminals=指摘の entity_ids で開ける。terminals は使っている順の端子 (end は接続順の指定に使う形)、connections はその順の接続、custom は指定した順を使っているか、stale は指定を使っていない理由。order (端子の end の並び) か reset=true を指定すると、図面を変えずに、その順の接続と、変わる本数 (changed)、指定できない理由 (error) を返す。指定と解除は execute_commands の set_net_sequence (ends) / remove_net_sequence (ends)"
    )]
    async fn get_net_order(
        &self,
        Parameters(request): Parameters<madake_core::net_sequence::NetOrderRequest>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            let snapshot = doc.snapshot();
            json_ok(&doc.compute(&snapshot, |p| madake_core::net_sequence::view(p, &request)))
        })
        .await
    }

    #[tool(
        description = "接続ごとの長さと端末処理を記録する (set_connection_data コマンド)。entries=[{key, data}]。key は get_connections の key をそのまま渡す。data={length_m?, a_end?, b_end?, note?} (a_end/b_end は {kind, part_no?, strip_mm?}。kind は none|ferrule|twin_ferrule|ring|fork|pin|other)。a_end は key.a の端、b_end は key.b の端。data はその接続の記録を丸ごと置き換え、null で削除する。undo一発で戻る"
    )]
    fn set_connection_data(&self, Parameters(p): Parameters<SetConnectionDataParams>) -> Result<String, ErrorData> {
        let command = madake_core::Command::SetConnectionData { entries: p.entries, skip_missing: false };
        let patch = self.doc.execute(command).map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;
        json_ok(&patch)
    }

    #[tool(
        description = "ネットの電位を返す。nets の各要素は name・sheets・kind(dc|ac|pe|signal|unknown)・pole(plus|minus|l|l1|l2|l3|n|null)・nominal_v(公称電圧V。直流は電源の−側が0、三相は線間電圧)・system(dc|ac1|ac3|null)・supplies(電源の参照記号)・origin(entered=指定|supply=電源の端子|followed=接点や保護機器の先|unknown)・labels(指定できるネットラベルと印の sheet_id と entity_id)。potential_name は電位を指定したラベルや印の名前 (接点や保護機器の先は元の名前。線番の書式の要素 potential_name と get_netlist の potential にも出る)。conflicts は電位の食い違い (potential.conflict)。ネット名からは推定しない。指定は execute_command の set_potential (sheet_id, id=ラベルか印のid, potential={kind, nominal_v?, pole?} か null で解除)。交流の計算はまだしない"
    )]
    async fn get_potentials(&self) -> Result<String, ErrorData> {
        self.off_runtime(|doc, _| json_ok(&madake_core::potential::project_potentials(&doc.snapshot().view()))).await
    }

    #[tool(
        description = "図面を検証しDiagnostic配列を返す。ERC(未接続ピン・参照記号重複・宙ぶらりん配線・ネットラベル競合)と電気検証(電源到達性・線径許容電流・電圧降下・ヒューズ定格)。負荷電流はシンボル属性current_a、なければvalueの電流か電力と電圧 (例: 0.5A、24V 5W。リレーコイルは電力と電圧だけ)。電源電圧はbatteryのvalue(既定24V)。接点は閉じた状態で計算する。sheet_id省略時は全シート"
    )]
    async fn run_verification(
        &self,
        Parameters(p): Parameters<VerifyParams>,
    ) -> Result<String, ErrorData> {
        // シート指定なし=プロジェクト全体。ネットラベル関連はシートを跨いだ統合ネットで評価する
        self.off_runtime(move |doc, _| {
            let (_, report) = doc.verify_report(p.sheet_id).map_err(|_| ErrorData::invalid_params("sheet not found", None))?;
            let report = localized(report, Lang::from_opt(p.lang.as_deref()));
            json_ok(&report.diagnostics)
        })
        .await
    }

    #[tool(
        description = "シートの配線を自動で引き直す。接続は変えず、配線を直角の線にして、シンボル・文字・他のネットを避け、曲がりと交差を少なくする(遠回りした配線や分割前の経路を整える)。部品を突き抜ける・別のネットの配線に重なる・別のネットに触れて見えるかたまりは、交差や曲がりが増えても引き直す。それ以外は、交差が増えるか、交差が減らずに曲がりが増えるなら今の形を残す。経路の格子は2.5mmの倍数へ切り上げ、それで引けないときだけ細かい格子を使う。sheet_id省略で先頭シート。nets=引き直すネット名の並び(省略で全ネット)。options=経路探索の調整(任意。grid_mmは0.5〜10mm、費用・すき間・余白は0以上の有限の数。範囲外はエラーで何も変えない)。配線だけの単純なネットが対象で、ケーブルの芯が使う配線・色や線径などが混在する配線・長さの出所(length_source)がまちまちな配線・他のエンティティ(ケーブルの芯・注記の引き出し線・寸法)やFreeCADとの対応付けが指している配線・ピンの引き出し線が他のネットに触れてしまう配線・経路が見つからないネットは元のまま残し、unchangedに理由を付けて返す。引き直しは、配線で物理的につながったかたまりごとに行う。元の配線の線色・線径・品番・線番などは新しい配線へ引き継ぎ、元の長さ(length_m)の合計は新しい配線のうち一番長い1本だけが持つ。名前の無いネットの自動の名前(N001など)は、新しい配線のidが変わるため、引き直しの後に入れ替わることがある。消す配線と新しい配線は1回の編集で適用し、undo一発で元のid付きの配線に戻る。返り値は rerouted(引き直したネット名)・unchanged([{net,reason}])・before/after(get_tidy_metricsと同じ数値)・wire_length_mm(前後の配線長の合計)。変える配線が無いときは何も変更しない"
    )]
    async fn reroute_wires(&self, Parameters(p): Parameters<RerouteWiresParams>) -> Result<String, ErrorData> {
        // 設定はロックを取る前に確かめる (使えない値でエンジンを待たせない)
        let mut options = madake_core::route::RerouteOptions::default();
        options.nets = p.nets;
        if let Some(route) = p.options {
            options.route = route;
        }
        options.route.validate().map_err(|e| ErrorData::invalid_params(e, None))?;
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let origin = self.doc.mcp_origin();
        self.off_runtime(move |doc, _| {
            let reply = doc.reroute_wires(sheet_id, &options, origin).map_err(|e| ErrorData::invalid_params(e, None))?;
            json_ok(&reply)
        })
        .await
    }

    #[tool(
        description = "シートの部品を列と行にそろえて並べ直し、全ての配線を引き直す。部品の並び順は保ったまま、列と列・行と行の間に幅 channel_mm(既定8mm、2.5〜50)の配線の通り道をあけ、max_gap_mm(既定20mm)より広い空きはその幅まで詰める。align_mm(既定4mm)未満のずれはそろえる。部品と一緒に動くもの(部品の近くの文字・部品に付いた図形や注記・部品につながった配線の端・その部品だけにつながる接地や電源の印とラベル・部品のピンの上に直接置いたラベルや印)は一緒に動かす。端が動いたかたまりの配線は新しく引き直し、経路が見つからないかたまりはネットラベルでつなぐ。端が動かないかたまりの配線は元のまま残す。経路が見つからないかたまりは、まず元の配線の形のまま列・行の移動に合わせて伸び縮みさせ(他の線・ピン・ラベルや他の部品の外形に触れないときだけ。kept_shapeにネット名で返す)、触れるときにネットラベルでつなぐ。ラベルの名前は、そのかたまりが元から持つラベル名・同じネットの別のかたまりのラベル名・ネット名シンボルの名前・どれも無ければ ARR_<n> とし、labelledに{net,label}で返す(電源の印は消さない)。断るもの(エラーで何も変えない): ケーブルの芯が使う配線・盤面配置(パネルレイアウト)・ポートの接点・他のエンティティやFreeCADとの対応付けが指している配線・長さの出所(length_source)がまちまちな配線・同じかたまりに名前の違うラベル(ネット名シンボルを含む)がある配線・寸法・図枠や表題欄(改訂欄を含む)に収まらない並べ直し(図枠の外にすでにある内容を含む)。sheet_id省略で先頭シート。options=設定(任意。範囲外はエラーで何も変えない)。全ての変更は1回の編集で適用し、undo一発で元の図面に戻る。返り値は moved(動かした単位の数)・columns・rows・routed(引き直したネット名)・labelled([{net,label}])・kept_shape(元の形のまま伸び縮みさせたネット名)・before/after(get_tidy_metricsと同じ数値)・wire_length_mm(前後の配線長の合計)・size_mm(前後の内容の大きさ [幅,高さ])。変えるものが無いときは何も変更しない"
    )]
    async fn arrange_sheet(&self, Parameters(p): Parameters<ArrangeSheetParams>) -> Result<String, ErrorData> {
        // 設定はロックを取る前に確かめる (使えない値でエンジンを待たせない)
        let options = p.options.unwrap_or_default();
        options.validate().map_err(|e| ErrorData::invalid_params(e, None))?;
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        let origin = self.doc.mcp_origin();
        self.off_runtime(move |doc, _| {
            let reply = doc.arrange_sheet(sheet_id, &options, origin).map_err(|e| ErrorData::invalid_params(e, None))?;
            json_ok(&reply)
        })
        .await
    }

    #[tool(
        description = "元の図 (全ての配線を持つ別の .mdkproj) から、開いているプロジェクトに機能シート (1機能=1枚のA3/A4図) を1枚作る。何を載せるかは呼び出し側が決め (columns=左から右の列、各列は上から下の機器の参照記号)、箱の中身・ピンの辺と順・配線・札(タグ)・電源と接地の印・間隔は MadakeCAD が決める。入力: source_path=元の図の絶対パス (必須。読むだけで書き換えない。古い形式は読み込み時にメモリ上で移行する)。name=新しいシート名 (必須。空白だけ・既存のシート名は不可)。columns=1〜8列 (必須。各列は参照記号の並び。参照記号は1回だけ。参照記号のあいだや先頭には、次の機器を普通の間隔にさらに下げる隙間 {\"gap_mm\": n} (nは2.5mmの倍数で2.5〜200) を書ける。列の末尾の隙間・格子に乗らない値・範囲外・形の違う項目は columns[c][i] (column c+1, entry i+1) を挙げて断る。箱がバスの枝をふさぐときに、その箱を下げて枝を通すために使う)。pins=機器ごとにピンの鍵を限る {参照記号:[ピン…]} (1つの機器を何枚かに分けるとき。省略した機器は使用中の全ピン=元のネットが2ピン以上のもの)。power_nets=電源のネット名 (元の図のネット。配線せず、箱の1辺の同じネットのピンを隣の行に並べて縦の棒でつなぎ、棒の上の端からピン間隔ぶん上へ伸ばして箱から離れる向きへ曲げた先に印を1つ付ける。印の文字は棒・短い線・番号にかからない)。ground_nets=接地のネット名 (省略時はネットの印を持つ全てのネット。印は棒の下の端からピン間隔ぶん下へ伸ばして曲げた先に1つ)。destinations={ネット名:行き先の文字} (図の外へ続くネット。札の行き先になる)。paper=A3 (既定) か A4 (横)。pitch_mm=箱のピン間隔 2.5 か 5.0 (既定5.0)。ブロックの機器は、ピン名が箱の内側・ピン番号が外側 (番号は外形の辺の外で終わる block_number_align=edge) の block_view=1 のブロック (1つの機器を何枚かのシートに分けて見せる「ビュー」) になる。ブロックでない機器 (抵抗・コイルなど) は同じシンボルを置き、1枚のシートにしか載せられない。同じ機器の同じ辺にある同じネットのピンは1つの組 (隣の行・鍵の自然順・短い線の先を縦の棒1本でつなぎ、3本が会う所に接点の丸) で、内部・出ていくネットでは組が配線の端1つ (相手に近い棒の端、相手が上下にあれば真ん中) になり、機器の中だけのジャンパは棒だけでつなぐ (配線もラベルも無い)。短い線の長さは辺ごとに、max(5mm, 印字される番号のいちばん広い幅+2.5mm) を2.5mmへ切り上げた値。ネットは3種類: 電源・接地 (配線せず組ごとに印1つ) / 内部 (全ピンがこのシートにあれば配線でつなぐ) / 出ていくもの (一部のピンが別のシートにあれば、載せたピンを配線し、列の順で先頭のピンに札を1つ付ける。載せたピンが1本なら札はそのピンの短い線(棒)の先、2本以上なら足の先からさらに5mm先に下げ、配線は旗の手前で相手へ分かれる (旗の上や脇を通る配線は無い。札と印は配線の障害物で、札は後から中に書かれる他のシートの名前の幅を空けておく)。札の名前は元のネットのラベル名、無ければ元のネットの最初のピンの「参照記号.ピン」)。札は xref_style=sheet_name のシートで、同じ名前を持つ他のシートの名前を出す。シートの上の相手が全て同じ列にあるピンは右の辺 (最後の列では左の辺) に置き、相手が混ざるときは同じ列の相手を右 (最後の列では左) に数える。札の旗 (確保した幅を含む) を横切る配線も触れる配線も無い。旗に触れずに引けないネットは、各組の棒の上の端 (短い線の先) に同名の札 (行き先なし・旗は箱から離れる向き。他のネットの障害物にもなる) を付けてつなぎ labelled に載せる。列は左端から詰めて並べ、列のあいだは max(20mm, 10mm+2.5mm×そこを通るネット数。横切るネットと、その列の機器どうしをつなぐネット) を2.5mmへ切り上げた幅。札は、開いているプロジェクトで同じ名前をすでに持つシートの名前 (2枚+「他」) の幅まで空け、描画範囲の縁を越える依頼は断る。planned_sheets=これから下書きする全ての機能シートの並び (任意・順不同。各項目は名前の文字列か、載せる機器を書いた {name, units, pins?} (pins は依頼の pins と同じ意味)。2つの形は混ぜてよく、この依頼自身の名前やすでにある名前を含んでよい。空白・重複した名前、元の図に無い機器、その機器に無いピンの鍵、units に無い機器を挙げた pins は断り、形の違う項目は planned_sheets[i] (entry i+1) と位置を挙げて断る。pass the names of all sheets you will draft so that tags keep room for them): 渡すと、札は札ごとに、同じネット名のラベルを持つ他のシート (すでにあるシートと、そのネットのピンを載せる機器つきの項目) と名前だけの項目 (中身不明なので全ての札に数える) の分だけ旗の幅を空ける (1つならその名前、2つ以上なら広い2つ、3つ以上なら+「他」、無ければ場所なし)。渡さないと従来の幅で、後から下書きしたシートが旗を伸ばして図枠の左端を越えることがある (check_function_sheets の tags_outside が挙げる)。title_block=新しいシートの表題欄の上書き (任意。欄の名前は set_title_block と同じ company/title/drawing_no/scale/date/designed/drawn/checked/approved/rev/fields で、書いた欄だけが既定を置き換え、知らない欄は title_block を挙げて断る。fields の名前は a-z・0-9・_ の1〜32文字)。既定は、品名 (title) にシート名、planned_sheets があって drawing_no を書かないときは図番 (drawing_no) に計画の中でこのシートが何番目かを表す「k/n」(名前は前後の空白を無視して比べ、計画に無ければ空)、他の欄は空。同梱の図枠では欄に収まらない長い品名は小さく印字して表題欄に収める。marked は印の数 (ピンの数ではない)。断るもの (エラーで何も変えない): 元のファイルが読めない・空白の参照記号・columns の参照記号が元の図に無い・元の図で複数のシンボルで描かれたライブラリの機器 (リレーのコイルと接点など)・開いているプロジェクトのシートに既にあるライブラリの機器・同じ参照記号が2回・pins のピンがその機器に無い・power_nets / ground_nets / destinations のネットが元の図に無い・電源と接地の両方に同じネット・シート名が使用中・他のシートのビューが既に出しているピン・載せるピンが1つも無い・ケーブル/接点付きポートを通るネット・札・印を含めて列が描画範囲に収まらない (列名と超過量mmを返すので機器を別のシートへ移す)・計画と適用の間に開いた図面が変わり続けた (3回まで計画し直す)。シート追加とエンティティ追加は1回の編集で、undo一発でシートごと消え、元のファイルは読むだけ。返り値は sheet_id・units・pins・wired (配線したネット名)・tagged ([{net,pins}])・marked ({power,ground})・labelled・skipped_pins ([{reference,pin,reason}])・metrics (新しいシートの get_tidy_metrics と同じ数値)"
    )]
    async fn draft_function_sheet(&self, Parameters(p): Parameters<DraftFunctionSheetParams>) -> Result<String, ErrorData> {
        let origin = self.doc.mcp_origin();
        self.off_runtime(move |doc, _| {
            let reply = doc
                .draft_function_sheet(&p.source_path, &p.request, origin)
                .map_err(|e| ErrorData::invalid_params(e, None))?;
            json_ok(&reply)
        })
        .await
    }

    #[tool(
        description = "下書きした機能シート全部と元の図 (別の .mdkproj) が同じつながりを持つかを検算する。何も変えない。入力: source_path=元の図の絶対パス (必須。読むだけ)。ignore_references=両側から外す参照記号 (描かない通過点など。省略可)。両側とも、ネットの印・貫通のシンボルのピンと ignore_references の機器のピンを除き、ネットごとの (参照記号, ピン) の集まりを比べる。2ピン未満のネットは数えず、ネット名は比べない (集まり方を比べる)。返り値は ok (全部合っていれば true)・source_nets (数えた元のネット数)・matched (一致したネット数)・missing_pins (元の図にあってどのシートにも無いピン [{reference,pin,source_net}])・extra_pins (シートにあって元の図に無いピン)・split (元の1つのネットが開いたプロジェクトで1つにならない [{source_net,parts}]。シートごとに札の名前が違うとここに出る)・merged (元の別々のネットが開いたプロジェクトで1つになっている [{source_nets,pins}])・tags_outside (書き出しと同じ行き先の文字で描いた札の旗が、図枠の内側の外か表題欄の中へはみ出しているもの [{sheet,net,excess_mm}]。シート順・ネット名の自然順。後から下書きしたシートが旗を伸ばしたときに出る。draft_function_sheet の planned_sheets で防ぐ)・layout_ok (tags_outside が空なら true。ok は「つながりが同じ」だけを表し、layout_ok の影響を受けない)"
    )]
    async fn check_function_sheets(&self, Parameters(p): Parameters<CheckFunctionSheetsParams>) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            let reply = doc
                .check_function_sheets(&p.source_path, &p.ignore_references)
                .map_err(|e| ErrorData::invalid_params(e, None))?;
            json_ok(&reply)
        })
        .await
    }

    #[tool(
        description = "図面の「整い具合」を数値で返す。crossings=配線の交差数(線分どうしが面で交わっている箇所。端点で出会う接続・T分岐は交差に含まない)、label_overlaps=文字の重なり数(文字が他の文字やシンボル外形に重なっている組の数。辺で接しているだけは数えない)、symbol_overlaps=シンボル外形どうしの重なり数、off_grid=2.5mmグリッドから外れているシンボル原点・配線頂点の数 (free_pins のシンボルと、その接続点で終わる配線は数えない。グリッドへ寄せると接続が切れるため動かさないこと)。全て0が理想。整えループの目標値として使う: 整える前に測り、編集したらもう一度測って数値が減ったか確かめ、改善が止まるか3回で終える。**測るシートのsheet_idは必ず指定する** (省略すると先頭シートを測るので、整えバリアントの比較のようにシートが複数あると別のシートの数値を見てしまう)。details=数えた問題の一覧(1件ずつ kind=crossing/label_overlap/symbol_overlap/off_grid・entity_ids・texts=重なっている文字・at=場所。最大50件、省いた件数はdetails_omitted)。直す場所はdetailsで探す"
    )]
    async fn get_tidy_metrics(
        &self,
        Parameters(p): Parameters<SheetRefParams>,
    ) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        self.off_runtime(move |doc, _| {
            json_ok(&doc.tidy_report(sheet_id).map_err(|e| ErrorData::invalid_params(e, None))?)
        })
        .await
    }

    #[tool(
        description = "プロジェクト内の端子台の一覧(entity id・所在シート・参照記号・型番・極数・ジャンパ指定)を返す。sheet_id省略で全シート。get_terminal_chart / check_terminal_block / export_reportのentity_idはここで得る"
    )]
    async fn list_terminal_blocks(
        &self,
        Parameters(p): Parameters<TerminalListParams>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            doc.compute(&doc.snapshot(), |project| {
                json_ok(&madake_core::terminal_chart::terminal_block_infos(project, p.sheet_id))
            })
        })
        .await
    }

    #[tool(
        description = "端子台1台のチャート(端子番号順の行: 内部側=盤内・外部側=盤外の接続先、線番、電線の色/sq/品番、ハーネス、未結線=予備端子、ジャンパ)を返す。内部/外部は端子台の左ピン接続=内部側・右ピン接続=外部側(回転後の左右)"
    )]
    async fn get_terminal_chart(
        &self,
        Parameters(p): Parameters<TerminalLangParams>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            doc.compute(&doc.snapshot(), |project| {
                let mut chart = madake_core::terminal_chart::terminal_chart_in_project(project, p.entity_id)
                    .ok_or_else(|| ErrorData::invalid_params("terminal block not found", None))?;
                chart.localize(Lang::from_opt(p.lang.as_deref()));
                json_ok(&chart)
            })
        })
        .await
    }

    #[tool(
        description = "端子台チェックを実行しDiagnostic配列を返す(未結線の端子=予備端子の情報、存在しない端子番号を指すジャンパなどの不整合)"
    )]
    async fn check_terminal_block(
        &self,
        Parameters(p): Parameters<TerminalLangParams>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            doc.compute(&doc.snapshot(), |project| {
                let mut diagnostics = madake_core::terminal_chart::check_terminal_block_in_project(project, p.entity_id);
                diagnostics.iter_mut().for_each(|d| d.localize(Lang::from_opt(p.lang.as_deref())));
                json_ok(&diagnostics)
            })
        })
        .await
    }

    #[tool(
        description = "帳票1種を1ファイルへ書き出す。kind= wire-list(From-To電線リスト: From/To/嵌合相手/備考/線番/色/sq/長さ/品番/ハーネス/ケーブル芯。嵌合相手はG14の`mates_with`宣言、1行は端子から端子までの接続1件で、n端子のつながりはn-1行 (配線を何本に分けて描いても、ラベルでシートをまたいでも1行。端子台の左右は別の端子、ジャンパは行にしない)。長さは配線1本だけの接続と芯にだけ書く。どの接続にも使わない配線と芯も1行ずつ出す。備考は確認が必要な行に付く印: `multi`=端の端子に別の端子が重なっている、`none`=相手の端子が無くラベル名だけ、`loop`=つながっている端子の間の2本目の配線) / terminal-chart(端子台チャート) / terminal-diagram(端子接続図。外部側=左・内部側=右のグラフィカル図) / bom(部品表。型番を部品DBで引き当てたメーカ・品名・単価・通貨・金額・購入先の列と通貨ごとの合計行付き) / xref(クロスリファレンス表) / plc-io(PLC I/Oレポート) / panel-placement(盤内部品配置表) / cable-list(ケーブル一覧) / panel-wiring(盤内配線図) / harness(ハーネス表: ハーネスの囲みに入る接続のハーネス/シート/From/To/線番/色/sq/長さ/品番/ケーブル芯/両端の端末処理) / mark-tubes(マークチューブデータ: 接続の端ごとに1行の線番/端子/行き先/個数。ジャンパは含まない) / wire-cut(電線切断リスト: 配線の接続ごとの線番/From/To/品番/色/sq/長さ/両端の端末処理。ケーブルの芯とジャンパは含まない)。harness・mark-tubes・wire-cutは同じ2端子間の2本目の配線も1行にし、長さの無い値を空欄にし、不足と対象外の件数をCSVの末尾の行とPDFの右上に書く (countは注記を除く行数) / plc-assignments(PLCモジュール1つのI/O割付表: アドレス/信号名/コメント。entity_id=PLCモジュールのシンボルのid、モジュールが1つなら省略可。CSVは数式対策の`'`を付けないので、そのまま読み込み直せる)。format= csv または pdf(図枠+表題欄付きA4横。行が多ければ自動でページ分割)。端子接続図は図面のためCSV不可。端子台の帳票はentity_idで端子台1台に絞れる。戻り値のcountはCSVなら行数、PDFならページ数"
    )]
    async fn export_report(
        &self,
        Parameters(p): Parameters<ExportReportParams>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, parts| {
            let _order = doc.lock_exports();
            let (bytes, count) = doc
                .report_bytes(&parts, p.kind, p.format, p.entity_id, Lang::from_opt(p.lang.as_deref()))
                .map_err(|e| ErrorData::invalid_params(e, None))?;
            std::fs::write(&p.path, bytes).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path, "count": count }))
        })
        .await
    }

    #[tool(description = "部品表(BOM)CSVを指定パスに書き出す。型番を部品DBで引き当て、メーカ・品名・単価・通貨・金額・購入先の列と通貨ごとの合計行を付ける")]
    async fn export_bom(&self, Parameters(p): Parameters<ExportPathParams>) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, parts| {
            let _order = doc.lock_exports();
            std::fs::write(&p.path, doc.bom_file(&parts, Lang::from_opt(p.lang.as_deref()))).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path }))
        })
        .await
    }

    #[tool(description = "From-To電線リストCSVを指定パスに書き出す(列: シート/From/To/嵌合相手/備考/線番/線色/線径sq/長さm/電線品番/ハーネス/ケーブル芯。1行は端子から端子までの接続1件で、配線1本ではない。1本線のケーブルは芯ごとに端から端まで1行)。export_report(kind=wire-list, format=csv)と同じ中身")]
    async fn export_wire_list(
        &self,
        Parameters(p): Parameters<ExportPathParams>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            let _order = doc.lock_exports();
            std::fs::write(&p.path, &*doc.wire_list_file(Lang::from_opt(p.lang.as_deref())).map_err(internal)?).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path }))
        })
        .await
    }

    #[tool(
        description = "シートをPNG画像で返す(SVG出力と同じ見た目)。描いた・整えた後は必ずこれで図面を目で見て、文字の重なり・線のはみ出し・読みにくさを確かめる(整頓指標の数値だけで判断しない)。px_per_mm=1mmあたりのピクセル数(既定4、長辺2400pxまで)、region={min_x,min_y,max_x,max_y}(mm)で一部を切り抜いて拡大できる。画像と、幅・高さ・実際の倍率を返す"
    )]
    async fn get_sheet_image(
        &self,
        Parameters(p): Parameters<SheetImageParams>,
    ) -> Result<rmcp::model::CallToolResult, ErrorData> {
        use base64::Engine as _;
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        self.off_runtime(move |doc, _| {
        let image = sheet_image(&doc, Some(sheet_id), p.px_per_mm, p.region, Lang::from_opt(p.lang.as_deref()))
            .map_err(|e| ErrorData::invalid_params(e, None))?;
        let info = serde_json::json!({
            "width": image.width,
            "height": image.height,
            "px_per_mm": image.px_per_mm,
            "region": p.region.map(|r| serde_json::json!([r.min_x, r.min_y, r.max_x, r.max_y])),
        });
        Ok(rmcp::model::CallToolResult::success(vec![
            rmcp::model::ContentBlock::image(
                base64::engine::general_purpose::STANDARD.encode(&image.png),
                "image/png",
            ),
            rmcp::model::ContentBlock::text(info.to_string()),
        ]))
        })
        .await
    }

    #[tool(description = "シートをJIS図枠つきSVGとして指定パスに書き出す(改訂欄・線番・ハーネス破線囲み・ネットラベルのシート間クロスリファレンス「/2.B3」を含む)")]
    async fn export_svg(&self, Parameters(p): Parameters<ExportSheetParams>) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        self.off_runtime(move |doc, _| {
            let _order = doc.lock_exports();
            let svg = doc.sheet_svg(Some(sheet_id), Lang::from_opt(p.lang.as_deref())).map_err(|e| ErrorData::invalid_params(e, None))?;
            std::fs::write(&p.path, svg).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path }))
        })
        .await
    }

    #[tool(description = "シートをJIS図枠つきPDF(印刷品質、フォント埋め込み)として指定パスに書き出す。内容はSVG出力と同一(改訂欄・線番・ハーネス・シート間クロスリファレンス込み)")]
    async fn export_pdf(&self, Parameters(p): Parameters<ExportSheetParams>) -> Result<String, ErrorData> {
        let sheet_id = self.resolve_sheet(p.sheet_id)?;
        self.off_runtime(move |doc, _| {
            let _order = doc.lock_exports();
            let pdf = doc.sheet_pdf(Some(sheet_id), Lang::from_opt(p.lang.as_deref())).map_err(internal)?;
            std::fs::write(&p.path, pdf).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path }))
        })
        .await
    }

    #[tool(
        description = "図面一式を1つのPDFにまとめて指定パスに書き出す。ページ順は 表紙(プロジェクト名・図面一覧・最新改訂) → 回路図の全シート → 選択した帳票。include_reportsに wire-list(From-To電線リスト) / terminal-chart(端子台チャート) / terminal-diagram(端子接続図。端子台1つにつき1ページのグラフィカル図) / bom(部品表) / cable-list(ケーブル一覧) / xref(クロスリファレンス表) / plc-io(PLC I/Oレポート) / panel-placement(盤内部品配置表) / panel-wiring(盤内配線図) / load-table(負荷・電圧降下一覧) / protection-table(保護機器一覧) / harness(ハーネス表) / mark-tubes(マークチューブデータ) / wire-cut(電線切断リスト) を並べた順に帳票ページが付く。include_reportsを省くとload-table以降の5種を除く9種がこの順で付き(アプリの「PDF一括出力」の初期状態と同じ)、空の配列なら帳票は付かない。帳票はA4横の図枠付きページで、行が多ければ自動でページ分割される"
    )]
    async fn export_pdf_book(
        &self,
        Parameters(p): Parameters<ExportPdfBookParams>,
    ) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, parts| {
            let _order = doc.lock_exports();
            let options = madake_core::pdf::PdfBookOptions {
                include_reports: p
                    .include_reports
                    .unwrap_or_else(|| madake_core::report_sheet::ReportKind::ALL.to_vec()),
                cover: p.cover.unwrap_or(true),
            };
            let (pdf, pages) = doc.pdf_book(&parts, &options, Lang::from_opt(p.lang.as_deref())).map_err(internal)?;
            std::fs::write(&p.path, pdf).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path, "pages": pages }))
        })
        .await
    }

    #[tool(
        description = "DC動作点シミュレーション(ngspice)を実行し、各ネットの電圧(min/max)・各部品の電流/電力を返す。電源につながらず計算していない値はnull (0は計算した0V)。回路は全シートをまとめて1回計算し (ネットラベル・端子台の渡り・ケーブルの芯でつながる)、sheet_idは返すシートの絞り込みだけに使う (省略は全体)。スイッチと接点は図面の状態 (a接点は開、b接点は閉、c接点はb接点側) で計算し、コイル電圧の85% (属性pickup_ratio) 以上がかかったコイルと同じ参照記号の接点は別のシートでも切り替わり、10% (属性dropout_ratio) 以下で復帰する。タイマの限時接点はoperatedに参照記号を渡すと設定時間の経過後として計算する (限時動作は、コイルに電圧がかかるだけでは切り替わらない)。状態が定まらないときは findings の sim.contacts_unstable。operatedに参照記号を渡すとその機器を操作した状態にし、open_switchesでスイッチ/接点を開路にしたwhat-if解析ができる。overridesで部品の属性をその1回だけ置き換え (例: 拘束電流)、shortsでネットを接地へ短絡させる。電源は同梱のbatteryか、シンボル定義のsim.roleがsourceの部品 (属性voltage/r_int_ohm/i_max_a)。負荷の電流は属性current_a、なければvalueの電流か電力と電圧 (下限の電圧はv_min)、ヒューズはrating_a、変換器はv_out/eta/i_out_a/i_limit_a(電流制限)/v_in_min(入力の低電圧停止)、コネクタのピン定格はpin_rating_a。findingsに定格超過 (sim.fuse_rating/pin_rating/source_overload/converter_overload/load_voltage/wire_ampacity) を重い順に返す。交流の電源がある図面では、単相と平衡三相の電流・許容電流・定格・電圧降下を式で計算し、findings (sim.wire_ampacity/fuse_rating/contact_rating/transformer_rating/voltage_drop/not_judged) とac (部品ごとの電流・回路の電圧・電圧降下%) で返す。判定できないものはsim.not_judgedで理由を示し、計算できた負荷が1つもなければstatusがnot_run。判定できない負荷がある電源では、超過だけを示す (電流と電圧降下は足りない合計なのでnull)。交流の接点は図面の状態と操作の指定"
    )]
    async fn simulate_op(
        &self,
        Parameters(p): Parameters<SimulateOpParams>,
    ) -> Result<String, ErrorData> {
        let sheet_id = p.sheet_id;
        let lang = Lang::from_opt(p.lang.as_deref());
        self.off_runtime(move |doc, _| {
            let options = madake_core::sim::SimOptions {
                open_switches: p.open_switches,
                overrides: p.overrides,
                shorts: p.shorts,
                faults: Vec::new(),
                operated: p.operated,
                ..Default::default()
            };
            let (_, result) = doc
                .simulate(sheet_id, p.case_id, options)
                .map_err(|mut reason| {
                    reason.localize(lang);
                    ErrorData::invalid_params(String::from(reason), None)
                })?;
            json_ok(&*localized(result, lang))
        })
        .await
    }

    #[tool(
        description = "部品DB(グローバル共有マスタ)を検索する。部品の選定・比較・代替品の提案はこのツールで実在する部品を調べてから行う(型番を記憶で書かない)。queryは型番・名称・メーカの部分一致、categoryは完全一致。各部品は型番・メーカ・カテゴリ・定格電圧/定格電流・参考価格・購入先URL・データシートURL・既定シンボルidを持ち、比較表(定格・価格・購入先の差分)にそのまま使える。symbol_id/rated_current_aはplace_symbolやexecute_commandsでの配置に使える"
    )]
    fn search_parts(
        &self,
        Parameters(p): Parameters<SearchPartsParams>,
    ) -> Result<String, ErrorData> {
        let db = self.parts.lock().unwrap();
        json_ok(
            &db.search_parts(p.query.as_deref().unwrap_or(""), p.category.as_deref())
                .map_err(internal)?,
        )
    }

    #[tool(description = "部品DBへ部品を登録・更新する(part_noが一意キー)")]
    fn upsert_part(
        &self,
        Parameters(p): Parameters<madake_core::parts::Part>,
    ) -> Result<String, ErrorData> {
        let db = self.parts.lock().unwrap();
        db.upsert_part(&p).map_err(internal)?;
        json_ok(&serde_json::json!({ "ok": true, "part_no": p.part_no }))
    }

    #[tool(description = "部品DBから部品を削除する")]
    fn delete_part(&self, Parameters(p): Parameters<PartNoParams>) -> Result<String, ErrorData> {
        let db = self.parts.lock().unwrap();
        let deleted = db.delete_part(&p.part_no).map_err(internal)?;
        json_ok(&serde_json::json!({ "deleted": deleted }))
    }

    #[tool(
        description = "KiCad回路図(.kicad_sch)を読み込み、現在のプロジェクトを置き換える。変換結果の要約(スキップしたシンボル等)を返す。保存先は未定になる。外部のMCPクライアントからは、エージェントの応答中は断る"
    )]
    async fn import_kicad(
        &self,
        Parameters(p): Parameters<ExportPathParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, ErrorData> {
        self.import(p.path, None, is_in_app(self, &context)).await
    }

    #[tool(
        description = "DXF(AutoCAD Electrical / EPLANが書き出した図面、またはMadakeCADのDXF)を読み込み、現在のプロジェクトを置き換える。配線レイヤの線分→配線、MDK_<symbol_id>ブロック→シンボル、WIRENOレイヤの文字→線番。未対応ブロックはスキップ報告。保存先は未定になる。外部のMCPクライアントからは、エージェントの応答中は断る"
    )]
    async fn import_dxf(
        &self,
        Parameters(p): Parameters<ImportDxfParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<String, ErrorData> {
        let options = madake_core::dxf::DxfImportOptions { wire_layers: p.wire_layers };
        self.import(p.path, Some(options), is_in_app(self, &context)).await
    }

    #[tool(description = "シートをDXF(AutoCAD 2000形式。AutoCAD Electrical / EPLANで開ける。配線=WIRESレイヤのLINE、シンボル=MDK_<id>ブロック+TAG1/CAT属性、線番=WIRENOレイヤ)として指定パスに書き出す")]
    async fn export_dxf(&self, Parameters(p): Parameters<ExportSheetParams>) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            let _order = doc.lock_exports();
            let (dxf, report) = doc.sheet_dxf(p.sheet_id, Lang::from_opt(p.lang.as_deref())).map_err(|_| internal("sheet not found"))?;
            std::fs::write(&p.path, dxf).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path, "report": report }))
        })
        .await
    }

    #[tool(description = "シートをKiCad回路図(.kicad_sch、KiCad 9形式。シンボル図形はファイルに埋め込むのでKiCad側にライブラリ不要)として指定パスに書き出す。線番はネットのラベルになる")]
    async fn export_kicad(&self, Parameters(p): Parameters<ExportSheetParams>) -> Result<String, ErrorData> {
        self.off_runtime(move |doc, _| {
            let _order = doc.lock_exports();
            let (sch, report) = doc.sheet_kicad(p.sheet_id, Lang::from_opt(p.lang.as_deref())).map_err(|_| internal("sheet not found"))?;
            std::fs::write(&p.path, sch).map_err(internal)?;
            json_ok(&serde_json::json!({ "written": p.path, "report": report }))
        })
        .await
    }

    #[tool(description = "直前の編集を取り消す")]
    fn undo(&self) -> Result<String, ErrorData> {
        let patch = self.doc.undo().map_err(internal)?;
        json_ok(&serde_json::json!({ "undone": patch.is_some() }))
    }

    #[tool(description = "取り消した編集をやり直す")]
    fn redo(&self) -> Result<String, ErrorData> {
        let patch = self.doc.redo().map_err(internal)?;
        json_ok(&serde_json::json!({ "redone": patch.is_some() }))
    }
}

#[tool_handler]
impl ServerHandler for MadakeMcp {
    fn get_info(&self) -> ServerInfo {
        let mut info = ServerInfo::default();
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.instructions = Some(
            "MadakeCAD - 産業用電気図面CAD。開いているプロジェクトの図面(シンボル配置・配線)を \
             読み取り・編集できる。座標系は用紙mm単位・左上原点。編集はundo/redo履歴に乗り、\
             UIへリアルタイム反映される。帳票はFrom-To電線リスト・端子台チャート・端子接続図・\
             部品表・クロスリファレンス表・PLC I/Oレポート・盤内部品配置表・ケーブル一覧・盤内配線図・負荷・電圧降下一覧・保護機器一覧・\
             ハーネス表・マークチューブデータ・電線切断リストの14種で、export_report(CSV/図枠付きPDF)または\
             export_pdf_book(表紙+回路図全シート+帳票を1PDFへ)で出力する。"
                .into(),
        );
        info
    }
}

/// 内蔵サーバーを起動する(127.0.0.1:port)。/mcp = AI用MCP、/api/v1 = Link API。
/// Tauriのasyncランタイム上でspawnして使う。
///
/// `agent`はUI(Tauri IPC)と共有するエージェントマネージャ。Link APIの
/// `/api/v1/agent/*`は同じマネージャを叩くので、ブラウザ検証でもUIと同じ会話を見る。
/// MCP (`/mcp`) と Link API (`/api/v1`) をまとめたルーター。
///
/// `/mcp` は、この起動とは別のインスタンスid ([`madake_agent::INSTANCE_HEADER`]) を名乗る
/// 接続を断る。アプリが強制終了・再起動しても子プロセスのエージェントCLIは残ることがあり、
/// 同じポートの新しいアプリへつなぎ直して別の会話の図面へ書き込んでしまうため。
/// ヘッダの無い接続は外部のMCPクライアント (Claude Codeなど) として今までどおり通す。
pub fn router(
    doc: SharedDoc,
    agent: std::sync::Arc<madake_agent::AgentManager>,
    parts: SharedParts,
) -> axum::Router {
    let mcp_doc = doc.clone();
    let mcp_parts = parts.clone();
    let mcp_agent = Arc::clone(&agent);
    let service = StreamableHttpService::new(
        move || Ok(MadakeMcp::with_agent(mcp_doc.clone(), mcp_parts.clone(), Arc::clone(&mcp_agent))),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );
    let instance = agent.instance_id().to_string();
    let guard = axum::middleware::from_fn(
        move |req: axum::extract::Request, next: axum::middleware::Next| {
            let instance = instance.clone();
            async move {
                let claimed = req
                    .headers()
                    .get(madake_agent::INSTANCE_HEADER)
                    .map(|v| v.to_str().unwrap_or_default().to_string());
                match claimed {
                    Some(id) if id != instance => (
                        axum::http::StatusCode::FORBIDDEN,
                        "このエージェントは前のMadakeCADの起動で始まったものです。今の図面は編集できません",
                    )
                        .into_response(),
                    _ => next.run(req).await,
                }
            }
        },
    );
    // rmcpはOriginを素通しするので、Link APIと同じ規則 (OriginとHost) を掛ける
    axum::Router::new()
        .nest_service("/mcp", service)
        .layer(guard)
        .layer(axum::middleware::from_fn(link_api::guard_local))
        .merge(link_api::router(doc, agent, parts))
}

pub async fn serve(
    doc: SharedDoc,
    agent: std::sync::Arc<madake_agent::AgentManager>,
    parts: SharedParts,
    port: u16,
) -> std::io::Result<()> {
    let router = router(doc, agent, parts);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router).await
}
