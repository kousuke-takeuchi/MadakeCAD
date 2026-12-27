//! Link APIのエージェントエンドポイント(/api/v1/agent/*)のテスト。
//!
//! サーバーは立てず、axumのRouterへ直接リクエストを流す(ポート競合を避けるため)。
//! claudeは呼ばず、madake-agentのフェイクCLIフィクスチャを使う。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use madake_agent::AgentManager;
use madake_core::{Engine, Project};
use madake_mcp::SharedDoc;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

fn fake_claude(script: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../madake-agent/tests/fixtures")
        .join(script)
}

fn setup(script: &str) -> (SharedDoc, Arc<AgentManager>, Router) {
    let doc = SharedDoc::new(Engine::new(Project::new("テストプロジェクト")));
    let agent = madake_mcp::agent::manager(&doc, 9310);
    agent.set_executable(Some(fake_claude(script)));
    // 並列実行するテストがDBファイルを共有すると、スキーマ初期化(版チェック→INSERT)が
    // 非アトミックなため UNIQUE constraint で落ちる。テストごとに一意のファイルを使う
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let parts = madake_mcp::open_parts(&std::env::temp_dir().join(format!(
        "madake-parts-agent-{}-{}.sqlite",
        std::process::id(),
        seq
    )))
    .expect("parts db");
    let router = madake_mcp::link_api::router(doc.clone(), Arc::clone(&agent), parts);
    (doc, agent, router)
}

async fn call(
    router: &Router,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    call_with_origin(router, method, path, body, None).await
}

async fn call_with_origin(
    router: &Router,
    method: &str,
    path: &str,
    body: Option<Value>,
    origin: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if let Some(origin) = origin {
        builder = builder.header("origin", origin);
    }
    let request = builder
        .body(match &body {
            Some(v) => Body::from(v.to_string()),
            None => Body::empty(),
        })
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("madake_link_api_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// ターンが終わる(送信中フラグが下りる)まで待つ。
async fn wait_idle(agent: &AgentManager, id: Uuid) {
    for _ in 0..200 {
        if !agent.is_sending(id) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("ターンが終わらない");
}

/// POST /agent/send runs an assistant turn and the conversation list reflects the new messages.
/// POST /agent/send はアシスタントのターンを実行し、会話一覧に新しいメッセージが反映される。
#[tokio::test]
async fn send_runs_a_turn_and_conversations_reflects_it() {
    let (_doc, agent, router) = setup("fake_claude.sh");

    let (status, body) = call(
        &router,
        "POST",
        "/api/v1/agent/send",
        Some(json!({ "prompt": "ヒューズを追加して" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let id: Uuid = serde_json::from_value(body["conversation_id"].clone()).expect("会話IDが返る");
    wait_idle(&agent, id).await;

    let (status, body) = call(&router, "GET", "/api/v1/agent/conversations", None).await;
    assert_eq!(status, StatusCode::OK);
    let conversations = body.as_array().expect("配列");
    assert_eq!(conversations.len(), 1);
    assert_eq!(conversations[0]["id"], json!(id));
    let messages = conversations[0]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2, "user + assistant: {body}");
    assert_eq!(messages[0]["role"], "user");
    assert_eq!(messages[0]["text"], "ヒューズを追加して");
    assert_eq!(messages[1]["role"], "assistant");
    assert!(!messages[1]["tool_calls"].as_array().unwrap().is_empty());
}

/// Sending to a non-existent conversation id returns 400 instead of creating garbage.
/// 存在しない会話IDへの送信は400を返し、不正なデータを作らない。
#[tokio::test]
async fn send_to_unknown_conversation_is_400() {
    let (_doc, _agent, router) = setup("fake_claude.sh");
    let (status, _) = call(
        &router,
        "POST",
        "/api/v1/agent/send",
        Some(json!({ "conversation_id": Uuid::new_v4(), "prompt": "hi" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Cancel and undo-turn endpoints take a stable turn id and reject turns with nothing to roll back.
/// キャンセルとターン巻き戻しのエンドポイントはターン安定IDを受け取り、戻せる編集が無いターンは拒否する。
#[tokio::test]
async fn cancel_and_undo_turn_respond() {
    let (_doc, agent, router) = setup("fake_claude.sh");

    let (_, body) = call(
        &router,
        "POST",
        "/api/v1/agent/send",
        Some(json!({ "prompt": "hi" })),
    )
    .await;
    let id: Uuid = serde_json::from_value(body["conversation_id"].clone()).unwrap();
    wait_idle(&agent, id).await;

    // 実行中でない会話のcancelは何もしない
    let (status, body) = call(
        &router,
        "POST",
        "/api/v1/agent/cancel",
        Some(json!({ "conversation_id": id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["cancelled"], json!(false));

    // ターンの指定はメッセージ添字ではなくターン安定ID
    let turn_id = agent.conversations()[0].last_turn().unwrap().turn_id;
    let (status, body) = call(
        &router,
        "POST",
        "/api/v1/agent/undo-turn",
        Some(json!({ "conversation_id": id, "turn_id": turn_id })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "編集の無いターンは戻すものが無い: {body}"
    );

    let (status, _) = call(
        &router,
        "POST",
        "/api/v1/agent/undo-turn",
        Some(json!({ "conversation_id": id, "turn_id": Uuid::new_v4() })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "未知のターンIDは拒否");
}

/// ドキュメント状態(revision + undo深さ)のスナップショット。
fn doc_state(doc: &SharedDoc) -> madake_agent::DocState {
    let engine = doc.engine.lock().unwrap();
    madake_agent::DocState::new(engine.revision(), engine.undo_depth() as u64)
}

/// テキスト要素を1つ追加するコマンド。
fn add_text(doc: &SharedDoc, id: Uuid, label: &str) -> madake_core::Command {
    let sheet_id = doc.engine.lock().unwrap().project().sheets[0].id;
    madake_core::Command::AddEntity {
        sheet_id,
        entity: madake_core::Entity::Text(madake_core::TextEntity {
            id,
            at: madake_core::Point::new(10.0, 10.0),
            text: label.into(),
            height: 3.5,
            rotation: 0,
            anchor: madake_core::TextAnchor::Start,
            color: None,
            bold: false,
            leader_to: None,
            spacing: None,
            stretch: None,
        }),
    }
}

/// 会話を1本用意し、ターンを開始する(戻り値は会話ID)。
fn begin_turn(agent: &AgentManager, doc: &SharedDoc, prompt: &str) -> Uuid {
    let mut conversation = madake_agent::Conversation::new();
    conversation.begin_turn(prompt, doc_state(doc));
    let id = conversation.id;
    agent.set_conversations(vec![conversation]);
    id
}

/// 進行中のターンを終了状態にする(マネージャが記録する処理と同じ)。
fn finish_turn(agent: &AgentManager, doc: &SharedDoc) {
    let mut conversations = agent.conversations();
    conversations[0]
        .current_turn_mut()
        .unwrap()
        .finish_turn(doc_state(doc));
    agent.set_conversations(conversations);
}

/// 会話を1本足し、`work`の間をエージェントのターンとして終わらせる。(会話ID, ターンID) を返す。
fn turn_with(agent: &AgentManager, doc: &SharedDoc, work: impl FnOnce()) -> (Uuid, Uuid) {
    let mut conversation = madake_agent::Conversation::new();
    let turn = conversation.begin_turn("お願い", doc_state(doc));
    doc.begin_agent_turn();
    work();
    doc.end_agent_turn();
    conversation.current_turn_mut().unwrap().finish_turn(doc_state(doc));
    let id = conversation.id;
    let mut all = agent.conversations();
    all.push(conversation);
    agent.set_conversations(all);
    (id, turn)
}

/// エージェントとして文字を1つ置く (ターンの間に呼ぶ)。
fn place(doc: &SharedDoc, text: &str) {
    doc.execute(add_text(doc, Uuid::new_v4(), text)).unwrap();
}

/// エージェントが文字を1つ置いたターン。
fn turn_placing(agent: &AgentManager, doc: &SharedDoc, text: &str) -> (Uuid, Uuid) {
    turn_with(agent, doc, || place(doc, text))
}

/// 画面に渡す会話で、そのターンに戻せる編集があるか。
fn has_edits(agent: &AgentManager, (conversation, turn): (Uuid, Uuid)) -> bool {
    let conversations = agent.conversations();
    conversations.iter().find(|c| c.id == conversation).unwrap().turn(turn).unwrap().has_edits()
}

fn sorted_texts(doc: &SharedDoc) -> Vec<String> {
    let mut found = texts(doc);
    found.sort();
    found
}

/// 図面にある文字。
fn texts(doc: &SharedDoc) -> Vec<String> {
    let engine = doc.engine.lock().unwrap();
    let entities = engine.project().sheets[0].entities.values();
    entities.filter_map(|e| if let madake_core::Entity::Text(t) = e { Some(t.text.clone()) } else { None }).collect()
}

/// After the user took a turn back with the normal undo, undoing it from the chat leaves a newer turn alone.
/// ターンの編集を通常の［元に戻す］で戻したあと、チャットからそのターンを取り消しても、新しいターンの編集は残る。
#[tokio::test]
async fn undoing_an_old_turn_does_not_touch_a_newer_turn() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let old = turn_placing(&agent, &doc, "古い");
    doc.undo().unwrap();
    let new = turn_placing(&agent, &doc, "新しい");

    let err = agent.undo_turn(old.0, old.1).unwrap_err();
    assert!(matches!(err, madake_agent::AgentError::TurnNotApplied(_)), "{err}");
    assert_eq!(texts(&doc), ["新しい"]);

    agent.undo_turn(new.0, new.1).unwrap();
    assert!(texts(&doc).is_empty());
}

/// Undoing a longer old turn does not mark a newer turn as undone when that turn's edits stay in the drawing.
/// 一部を戻してあった古いターンを取り消しても、図面に編集が残る新しいターンは、取り消し済みにならない。
#[tokio::test]
async fn undoing_an_old_turn_keeps_a_newer_turn_undoable() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let mut conversation = madake_agent::Conversation::new();
    let turn = conversation.begin_turn("2つ", doc_state(&doc));
    doc.begin_agent_turn();
    for text in ["古い1", "古い2"] {
        doc.execute(add_text(&doc, Uuid::new_v4(), text)).unwrap();
    }
    doc.end_agent_turn();
    conversation.current_turn_mut().unwrap().finish_turn(doc_state(&doc));
    let old = conversation.id;
    agent.set_conversations(vec![conversation]);
    doc.undo().unwrap();
    let new = turn_placing(&agent, &doc, "新しい");

    agent.undo_turn(old, turn).unwrap();
    assert_eq!(texts(&doc), ["新しい"]);

    agent.undo_turn(new.0, new.1).unwrap();
    assert!(texts(&doc).is_empty());
}

/// After the application is restarted and the drawing is opened again, its older chat turns no longer offer undo, so they cannot take back edits made since.
/// アプリを再起動して図面を開き直すと、以前の会話のターンは取り消せなくなる。開いたあとの編集が、代わりに戻ることはない。
#[tokio::test]
async fn turns_of_an_earlier_session_cannot_be_undone_after_reopening() {
    let dir = std::env::temp_dir().join(format!("madake-agent-reopen-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.mdkproj");
    let old = {
        let (doc, agent, _router) = setup("fake_claude.sh");
        let old = turn_with(&agent, &doc, || {
            for text in ["前回1", "前回2", "前回3"] {
                place(&doc, text);
            }
        });
        madake_mcp::agent::save_project_with_chat(&doc, &agent, &path).unwrap();
        old
    };
    // 再起動すると、深さもrevisionも数え直しになり、前回のターンの範囲が今回の編集と重なる
    let (doc, agent, _router) = setup("fake_claude.sh");
    madake_mcp::agent::load_project_with_chat(&doc, &agent, &path).unwrap();
    turn_with(&agent, &doc, || {
        place(&doc, "今回1");
        place(&doc, "今回2");
    });

    assert!(!has_edits(&agent, old), "前回のターンには、戻せる編集が無い");
    let err = agent.undo_turn(old.0, old.1).unwrap_err();

    assert!(matches!(err, madake_agent::AgentError::TurnNotApplied(_)), "{err}");
    assert_eq!(sorted_texts(&doc), ["今回1", "今回2", "前回1", "前回2", "前回3"]);
    std::fs::remove_dir_all(&dir).ok();
}

/// When the agent imports another drawing during a turn, undoing the turn takes back every edit it made after the import.
/// 応答の途中でAIが別の図面を読み込んだ場合、そのターンを取り消すと、読み込んだあとのAIの編集がすべて戻る。
#[tokio::test]
async fn a_turn_that_imported_a_drawing_is_undone_completely() {
    for count in [1, 3] {
        let (doc, agent, _router) = setup("fake_claude.sh");
        for text in ["前1", "前2"] {
            doc.execute_user(add_text(&doc, Uuid::new_v4(), text)).unwrap();
        }
        let turn = turn_with(&agent, &doc, || {
            place(&doc, "読み込む前");
            doc.replace_document(Project::new("読み込んだ図面"), madake_mcp::DocumentSource::Imported);
            for i in 0..count {
                place(&doc, &format!("後{i}"));
            }
        });

        assert!(has_edits(&agent, turn), "{count}件");
        agent.undo_turn(turn.0, turn.1).unwrap();

        assert!(texts(&doc).is_empty(), "{count}件: {:?}", texts(&doc));
    }
}

/// When older edits are taken back with the normal undo while a turn runs, undoing the turn still takes back all of its own edits.
/// 応答の途中で、それより前の編集を［元に戻す］で戻しても、そのターンを取り消すと、そのターンの編集がすべて戻る。
#[tokio::test]
async fn a_turn_during_which_older_edits_were_undone_is_undone_completely() {
    for count in [1, 2, 3] {
        let (doc, agent, _router) = setup("fake_claude.sh");
        for text in ["残る", "戻す1", "戻す2"] {
            doc.execute_user(add_text(&doc, Uuid::new_v4(), text)).unwrap();
        }
        let turn = turn_with(&agent, &doc, || {
            doc.undo().unwrap().unwrap();
            doc.undo().unwrap().unwrap();
            for i in 0..count {
                place(&doc, &format!("AI{i}"));
            }
        });

        assert!(has_edits(&agent, turn), "{count}件");
        agent.undo_turn(turn.0, turn.1).unwrap();

        assert_eq!(texts(&doc), ["残る"], "{count}件");
    }
}

/// A turn that only redid older edits has nothing of its own to undo; the turn that made those edits can be undone instead.
/// 以前の編集をやり直しただけのターンには、取り消す編集が無い。取り消せるのは、その編集を行ったターンになる。
#[tokio::test]
async fn a_turn_that_only_redid_older_edits_has_nothing_to_undo() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let first = turn_with(&agent, &doc, || place(&doc, "1回目"));
    doc.undo().unwrap().unwrap();
    let redid = turn_with(&agent, &doc, || {
        doc.redo().unwrap().unwrap();
    });

    assert!(!has_edits(&agent, redid));
    assert!(has_edits(&agent, first));

    agent.undo_turn(first.0, first.1).unwrap();
    assert!(texts(&doc).is_empty());
}

/// A turn taken back with the normal undo no longer counts as applied, the turn before it still does, and a redo makes the turn undoable again.
/// 通常の［元に戻す］で戻したターンは適用済みではなくなり、その前のターンは適用済みのまま残る。やり直すと、そのターンをまた取り消せる。
#[tokio::test]
async fn the_normal_undo_and_redo_change_which_turns_are_applied() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let first = turn_with(&agent, &doc, || place(&doc, "1回目"));
    let second = turn_with(&agent, &doc, || {
        place(&doc, "2回目a");
        place(&doc, "2回目b");
    });
    let applied = || (has_edits(&agent, first), has_edits(&agent, second));
    assert_eq!(applied(), (true, true));

    doc.undo().unwrap().unwrap();
    assert_eq!(applied(), (true, true), "1件残っている間は適用済み");
    doc.undo().unwrap().unwrap();
    assert_eq!(applied(), (true, false));

    doc.redo().unwrap().unwrap();
    doc.redo().unwrap().unwrap();
    assert_eq!(applied(), (true, true));
    agent.undo_turn(second.0, second.1).unwrap();
    assert_eq!(texts(&doc), ["1回目"]);
}

/// When the user takes back the undo of a turn, the turn counts as applied again and can be undone again; a redo takes that away.
/// ターンの取り消しを［元に戻す］で取り消すと、そのターンはまた適用済みになり、もう一度取り消せる。やり直すと、取り消し済みに戻る。
#[tokio::test]
async fn undoing_the_undo_of_a_turn_makes_it_undoable_again() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let turn = turn_with(&agent, &doc, || place(&doc, "AI"));
    agent.undo_turn(turn.0, turn.1).unwrap();
    assert!(!has_edits(&agent, turn));

    doc.undo().unwrap().unwrap();
    assert!(has_edits(&agent, turn));
    doc.redo().unwrap().unwrap();
    assert!(!has_edits(&agent, turn));
    doc.undo().unwrap().unwrap();

    agent.undo_turn(turn.0, turn.1).unwrap();
    assert!(texts(&doc).is_empty());
}

/// When two conversations overlapped, an edit taken back through one turn is not taken back again through the other, so a later manual edit stays.
/// 2つの会話の期間が重なったとき、一方のターンで取り消した編集を、もう一方のターンの取り消しで重ねて戻すことはない。後の手作業の編集は残る。
#[tokio::test]
async fn an_edit_shared_by_two_turns_is_taken_back_only_once() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let shared = Uuid::new_v4();
    doc.execute_user(add_text(&doc, shared, "元")).unwrap();
    let write = |text: &str| {
        let madake_core::Command::AddEntity { sheet_id, entity } = add_text(&doc, shared, text) else { unreachable!() };
        madake_core::Command::UpdateEntity { sheet_id, entity }
    };
    let (mut a, mut b) = (madake_agent::Conversation::new(), madake_agent::Conversation::new());
    let a_turn = (a.id, a.begin_turn("A", doc_state(&doc)));
    doc.begin_agent_turn();
    place(&doc, "Aだけ");
    let b_turn = (b.id, b.begin_turn("B", doc_state(&doc)));
    doc.execute(write("AI")).unwrap();
    a.current_turn_mut().unwrap().finish_turn(doc_state(&doc));
    place(&doc, "Bだけ");
    b.current_turn_mut().unwrap().finish_turn(doc_state(&doc));
    doc.end_agent_turn();
    agent.set_conversations(vec![a, b]);

    agent.undo_turn(a_turn.0, a_turn.1).unwrap();
    assert_eq!(sorted_texts(&doc), ["Bだけ", "元"], "同じ期間のBの編集も一緒に戻る");
    assert!(has_edits(&agent, b_turn), "Bには、まだ戻していない編集がある");
    doc.execute_user(write("手作業")).unwrap();

    agent.undo_turn(b_turn.0, b_turn.1).unwrap();
    assert_eq!(texts(&doc), ["手作業"]);
    assert!(!has_edits(&agent, b_turn));
}

/// GET /agent/live-turns lists only the turns whose edits are in the drawing, with their number, and follows undo and redo.
/// GET /agent/live-turns は、図面に編集が残っているターンだけを、残っている数とともに返す。元に戻す・やり直すと変わる。
#[tokio::test]
async fn live_turns_follow_the_drawing() {
    let (doc, agent, router) = setup("fake_claude.sh");
    let live = || async {
        let (status, body) = call(&router, "GET", "/api/v1/agent/live-turns", None).await;
        assert_eq!(status, StatusCode::OK);
        body
    };
    assert_eq!(live().await, json!({}));
    turn_with(&agent, &doc, || ());
    let first = turn_with(&agent, &doc, || place(&doc, "1")).1;
    let second = turn_with(&agent, &doc, || {
        place(&doc, "2a");
        place(&doc, "2b");
    });
    assert_eq!(live().await, json!({ first.to_string(): 1, second.1.to_string(): 2 }));

    doc.undo().unwrap().unwrap();
    assert_eq!(live().await, json!({ first.to_string(): 1, second.1.to_string(): 1 }));
    doc.redo().unwrap().unwrap();
    assert_eq!(live().await, json!({ first.to_string(): 1, second.1.to_string(): 2 }));
    agent.undo_turn(second.0, second.1).unwrap();
    assert_eq!(live().await, json!({ first.to_string(): 1 }));

    let (_, body) = call(&router, "GET", "/api/v1/agent/conversations", None).await;
    let left: Vec<_> = body.as_array().unwrap().iter().map(|c| c["messages"][1]["live_edits"].clone()).collect();
    assert_eq!(left, [json!(0), json!(1), json!(0)], "会話の一覧にも同じ数が入る");
}

/// Once an edit of a turn is older than the 200 edits that can be undone, the turn stays marked as applied and its undo is refused without changing the drawing.
/// ターンの編集が、元に戻せる200回分より古くなると、そのターンは適用済みのまま残り、取り消しは図面を変えずに断られる。
#[tokio::test]
async fn a_turn_older_than_the_undo_limit_is_refused() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let turn = turn_with(&agent, &doc, || {
        place(&doc, "AI1");
        place(&doc, "AI2");
    });
    for i in 0..madake_core::history::HISTORY_LIMIT - 1 {
        doc.execute_user(add_text(&doc, Uuid::new_v4(), &format!("手{i}"))).unwrap();
    }
    let before = doc_state(&doc);

    assert!(has_edits(&agent, turn));
    let err = agent.undo_turn(turn.0, turn.1).unwrap_err();

    assert!(matches!(err, madake_agent::AgentError::TurnConflict { .. }), "{err}");
    assert_eq!(doc_state(&doc), before);
}

/// Undoing a turn rolls back exactly the agent's edits through the command engine, keeping a manual edit the user made during the turn.
/// ターンの巻き戻しはCommandエンジン経由でエージェントの編集だけを戻し、ターン中にユーザーが手で入れた編集は残す。
#[tokio::test]
async fn undo_turn_rolls_back_agent_edits_and_keeps_the_manual_edit() {
    let (doc, agent, _router) = setup("fake_claude.sh");
    let mut patches = doc.patches.subscribe();

    // ターン中にエージェントがMCP経由で2コマンド実行し、間にユーザーが手で1つ描いた状況
    let id = begin_turn(&agent, &doc, "2つ置いて");
    doc.begin_agent_turn();
    doc.execute(add_text(&doc, Uuid::new_v4(), "AI-1")).unwrap();
    let manual = Uuid::new_v4();
    doc.execute_user(add_text(&doc, manual, "手編集")).unwrap();
    doc.execute(add_text(&doc, Uuid::new_v4(), "AI-2")).unwrap();
    doc.end_agent_turn();
    finish_turn(&agent, &doc);
    let end = doc_state(&doc);
    assert_eq!(
        doc.engine.lock().unwrap().project().sheets[0]
            .entities
            .len(),
        3
    );

    let turn_id = agent.conversations()[0].last_turn().unwrap().turn_id;
    let revision = agent.undo_turn(id, turn_id).expect("巻き戻し成功");
    {
        let engine = doc.engine.lock().unwrap();
        let entities = &engine.project().sheets[0].entities;
        assert_eq!(entities.len(), 1, "エージェントの編集だけが戻る");
        assert!(entities.contains_key(&manual), "ユーザーの手編集は残る");
    }
    assert_eq!(revision, end.revision + 1, "巻き戻しもrevisionを進める");

    // patchが配信されている(3件の追加 + 巻き戻し1件)
    let mut count = 0;
    while patches.try_recv().is_ok() {
        count += 1;
    }
    assert_eq!(count, 4);

    // 巻き戻しは通常の編集として履歴に乗るので、undoで取り消せる
    doc.undo().unwrap().unwrap();
    assert_eq!(
        doc.engine.lock().unwrap().project().sheets[0]
            .entities
            .len(),
        3,
        "巻き戻しの取り消しでエージェントの編集が戻る"
    );
}

/// If a manual edit removed what the turn touched, the rollback is refused with a conflict error and the drawing is left untouched.
/// ターンが触った要素を手編集で消していた場合、巻き戻しは衝突エラーで拒否され、図面は一切変更されない。
#[tokio::test]
async fn undo_turn_refuses_a_conflicting_rollback() {
    let (doc, agent, _router) = setup("fake_claude.sh");

    // エージェントが置いた要素を編集し、そのあとユーザーが手で削除した
    let target = Uuid::new_v4();
    doc.execute_user(add_text(&doc, target, "元の文字")).unwrap();
    let id = begin_turn(&agent, &doc, "文字を直して");
    doc.begin_agent_turn();
    let sheet_id = doc.engine.lock().unwrap().project().sheets[0].id;
    doc.execute(madake_core::Command::UpdateEntity {
        sheet_id,
        entity: madake_core::Entity::Text(madake_core::TextEntity {
            id: target,
            at: madake_core::Point::new(10.0, 10.0),
            text: "AIが直した文字".into(),
            height: 3.5,
            rotation: 0,
            anchor: madake_core::TextAnchor::Start,
            color: None,
            bold: false,
            leader_to: None,
            spacing: None,
            stretch: None,
        }),
    })
    .unwrap();
    doc.execute(add_text(&doc, Uuid::new_v4(), "AI-2")).unwrap();
    doc.end_agent_turn();
    finish_turn(&agent, &doc);
    doc.execute_user(madake_core::Command::DeleteEntities {
        sheet_id,
        ids: vec![target],
    })
    .unwrap();
    let before = doc_state(&doc);

    let turn_id = agent.conversations()[0].last_turn().unwrap().turn_id;
    let err = agent.undo_turn(id, turn_id).unwrap_err();
    assert!(
        matches!(err, madake_agent::AgentError::TurnConflict { .. }),
        "{err}"
    );
    assert_eq!(doc_state(&doc), before, "図面も履歴も変わらない");
    assert_eq!(
        doc.engine.lock().unwrap().project().sheets[0]
            .entities
            .len(),
        1,
        "戻せた分も戻さない(部分適用しない)"
    );
    assert!(
        agent.conversations()[0]
            .turn(turn_id)
            .unwrap()
            .has_edits(),
        "適用済みのまま残るので、衝突を解消してから再試行できる"
    );
}

/// GET /agent/events streams conversation events over SSE, in the same shape as the Tauri agent:event.
/// GET /agent/events は会話イベントをTauriのagent:eventと同じ形でSSE配信する。
#[tokio::test]
async fn events_endpoint_streams_agent_events() {
    let (_doc, _agent, router) = setup("fake_claude.sh");
    let request = Request::builder()
        .uri("/api/v1/agent/events")
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("text/event-stream")
    );

    let (_, body) = call(
        &router,
        "POST",
        "/api/v1/agent/send",
        Some(json!({ "prompt": "hi" })),
    )
    .await;
    let id: Uuid = serde_json::from_value(body["conversation_id"].clone()).unwrap();

    // 最初のイベント(SessionStarted)がSSEフレームとして届く
    let mut stream = response.into_body().into_data_stream();
    let frame = tokio::time::timeout(Duration::from_secs(10), stream.frame())
        .await
        .expect("SSEが届かない")
        .expect("ストリームが閉じた")
        .expect("フレーム取得失敗");
    let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
    assert!(text.starts_with("event: agent\n"), "{text}");
    let data = text
        .lines()
        .find_map(|l| l.strip_prefix("data: "))
        .expect("dataが無い");
    let payload: Value = serde_json::from_str(data).unwrap();
    assert_eq!(payload["conversation_id"], json!(id));
    assert_eq!(payload["event"]["type"], "session_started");
}

/// Saving and loading a project carries the chat history alongside (.chat.json).
/// プロジェクトの保存・読込はチャット履歴(.chat.json)を一緒に運ぶ。
#[tokio::test]
async fn save_and_load_carry_the_chat_history() {
    let dir = temp_dir();
    let project_path = dir.join("plant.mdkproj");
    let (_doc, agent, router) = setup("fake_claude.sh");

    // 会話を1本作ってから保存 → 図面とチャット履歴の両方が書かれる
    let (_, body) = call(
        &router,
        "POST",
        "/api/v1/agent/send",
        Some(json!({ "prompt": "ヒューズを追加して" })),
    )
    .await;
    let id: Uuid = serde_json::from_value(body["conversation_id"].clone()).unwrap();
    wait_idle(&agent, id).await;

    let (status, body) = call(
        &router,
        "POST",
        "/api/v1/save",
        Some(json!({ "path": project_path.to_str().unwrap() })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let chat_path = madake_agent::chat_path_for(&project_path);
    assert!(chat_path.exists(), "チャット履歴も保存される");

    // 別の会話に差し替えてから読み込むと、保存時の会話へ戻る
    agent.set_conversations(vec![madake_agent::Conversation::new()]);
    assert_ne!(agent.conversations()[0].id, id);

    let (status, body) = call(
        &router,
        "POST",
        "/api/v1/load",
        Some(json!({ "path": project_path.to_str().unwrap() })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let conversations = agent.conversations();
    assert_eq!(conversations.len(), 1);
    assert_eq!(conversations[0].id, id, "chat.jsonの会話が復元される");
    assert_eq!(conversations[0].messages[0].text, "ヒューズを追加して");

    std::fs::remove_dir_all(&dir).ok();
}

/// Loading a project cancels any running turn first, so the agent never edits the wrong document.
/// プロジェクト読込は実行中のターンを先に中断し、エージェントが古い図面を編集し続けないようにする。
#[tokio::test]
async fn load_cancels_a_running_turn() {
    let dir = temp_dir();
    let project_path = dir.join("plant.mdkproj");
    {
        let (_doc, _agent, router) = setup("fake_claude.sh");
        let (status, _) = call(
            &router,
            "POST",
            "/api/v1/save",
            Some(json!({ "path": project_path.to_str().unwrap() })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    let (_doc, agent, router) = setup("fake_claude_flood.sh");
    let (_, body) = call(
        &router,
        "POST",
        "/api/v1/agent/send",
        Some(json!({ "prompt": "延々と出力するやつ" })),
    )
    .await;
    let id: Uuid = serde_json::from_value(body["conversation_id"].clone()).unwrap();
    for _ in 0..200 {
        if agent.is_sending(id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(agent.is_sending(id), "ターンが走っている");

    let (status, body) = call(
        &router,
        "POST",
        "/api/v1/load",
        Some(json!({ "path": project_path.to_str().unwrap() })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!agent.is_sending(id), "読込で実行中ターンが中断される");

    std::fs::remove_dir_all(&dir).ok();
}

/// Requests from external web origins are rejected; local origins and non-browser clients (no Origin header) pass.
/// 外部Webオリジンからのリクエストは拒否され、ローカルオリジンとブラウザ以外(Originヘッダなし)は通る。
#[tokio::test]
async fn external_origins_are_rejected_but_local_and_originless_pass() {
    let (_doc, _agent, router) = setup("fake_claude.sh");

    for origin in [
        "https://evil.example",
        "http://evil.example:1420",
        "http://localhost.evil.example",
        "http://127.0.0.1.evil.example",
    ] {
        let (status, _) = call_with_origin(
            &router,
            "POST",
            "/api/v1/agent/send",
            Some(json!({ "prompt": "全部消して" })),
            Some(origin),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{origin} は拒否されること");
    }

    // Origin無し(curl・madake CLI・FreeCADアドオン)は従来どおり通る
    let (status, _) = call(&router, "GET", "/api/v1/project", None).await;
    assert_eq!(status, StatusCode::OK);

    // ローカルオリジン(vite開発サーバー・Tauri webview)は通る
    for origin in [
        "http://localhost:1420",
        "http://127.0.0.1:9310",
        "http://[::1]:1420",
        "tauri://localhost",
        "http://tauri.localhost",
    ] {
        let (status, _) =
            call_with_origin(&router, "GET", "/api/v1/project", None, Some(origin)).await;
        assert_eq!(status, StatusCode::OK, "{origin} は許可されること");
    }
}

/// The origin guard treats only loopback hosts (localhost/127.0.0.1) as local.
/// オリジンガードはループバックホスト(localhost/127.0.0.1)のみをローカル扱いする。
#[test]
fn local_origin_predicate_matches_only_loopback_hosts() {
    use madake_mcp::link_api::is_local_origin;

    for origin in [
        "http://localhost",
        "http://localhost:1420",
        "https://localhost:8443",
        "http://127.0.0.1:9310",
        "http://[::1]",
        "http://[::1]:1420",
        "tauri://localhost",
        "http://tauri.localhost",
    ] {
        assert!(is_local_origin(origin), "{origin}");
    }
    for origin in [
        "https://evil.example",
        "http://localhost.evil.example",
        "http://127.0.0.1.evil.example",
        "http://127.0.0.2:9310",
        "http://user@localhost",
        "http://localhost:1420/path",
        "null",
        "",
    ] {
        assert!(!is_local_origin(origin), "{origin}");
    }
}

/// The drawing context given to the agent summarizes the active sheet (name, nets, entity count).
/// エージェントへ渡す図面コンテキストはアクティブシートの要約(名前・ネット数・要素数)を含む。
#[test]
fn drawing_context_summarizes_the_active_sheet() {
    let doc = SharedDoc::new(Engine::new(Project::new("盤A")));
    let sheet = doc.engine.lock().unwrap().project().sheets[0].clone();
    let context = madake_mcp::agent::drawing_context(&doc);

    assert!(context.contains("盤A"), "{context}");
    assert!(
        context.contains(&format!("アクティブシート: {}", sheet.id)),
        "{context}"
    );
    assert!(context.contains("Sheet1"), "{context}");
    assert!(context.contains("ネット数"), "{context}");
    assert!(context.contains("2.5mm"), "{context}");
    assert!(context.contains("mcp__madakecad__*"), "{context}");
}

/// The agent is told to work on the sheet shown on screen; without one, or when it no longer exists, the first sheet is used.
/// エージェントは画面に表示しているシートを対象にする。指定が無いときや、もう無いシートのときは先頭のシートになる。
#[test]
fn drawing_context_uses_the_sheet_on_screen() {
    let doc = SharedDoc::new(Engine::new(Project::new("盤A")));
    let first = doc.engine.lock().unwrap().project().sheets[0].id;
    doc.execute_user(madake_core::Command::AddSheet {
        id: None,
        name: "Sheet2".into(),
        size: madake_core::PaperSize::A3,
        orientation: madake_core::Orientation::Landscape,
        kind: Default::default(),
    })
    .unwrap();
    let second = doc.engine.lock().unwrap().project().sheets[1].id;
    for (shown, expected) in [
        (Some(second), second),
        (None, first),
        (Some(Uuid::new_v4()), first),
    ] {
        let context = madake_mcp::agent::drawing_context_for(&doc, shown);
        assert!(
            context.contains(&format!("アクティブシート: {expected}")),
            "{shown:?}: {context}"
        );
        assert!(context.contains("sheet_idを渡す"), "{context}");
    }
}

/// The drawing context states the scale of a panel layout sheet and none for a schematic sheet.
/// 図面コンテキストは盤レイアウトシートの尺度を伝え、回路図シートには尺度を書かない。
#[test]
fn drawing_context_states_the_scale_of_a_panel_sheet() {
    let mut project = Project::new("盤A");
    let mut panel = madake_core::model::Sheet::new_kind(
        "盤",
        madake_core::model::PaperSize::A3,
        madake_core::model::Orientation::Landscape,
        madake_core::model::SheetKind::Panel,
    );
    panel.scale = 5;
    project.sheets.push(panel);
    let context = madake_mcp::agent::drawing_context(&SharedDoc::new(Engine::new(project)));
    assert!(context.contains("尺度1:5"), "{context}");
    assert_eq!(context.matches("尺度").count(), 1, "{context}");
}

/// A clean drawing reports zero errors and zero warnings in the drawing context.
/// 指摘の無い図面では、図面コンテキストの検証サマリがエラー0・警告0になる。
#[test]
fn drawing_context_reports_a_clean_drawing_as_no_diagnostics() {
    let doc = SharedDoc::new(Engine::new(Project::new("盤A")));
    let context = madake_mcp::agent::drawing_context(&doc);
    assert!(context.contains("エラー 0件"), "{context}");
    assert!(context.contains("警告 0件"), "{context}");
}

/// The drawing context summarizes verification: severity counts plus the first few findings.
/// 図面コンテキストは検証サマリ(重要度ごとの件数と先頭数件のcode・メッセージ)を含む。
#[test]
fn drawing_context_summarizes_the_verification_result() {
    // 同じ参照記号R1の抵抗2本 (編集では作れないので、アプリの外で作ったファイルを開いた状態)
    // → device.tag_duplicate (エラー) + 未接続ピン (警告)
    let mut project = Project::new("盤A");
    for x in [100.0, 150.0] {
        let id = Uuid::new_v4();
        let entity = madake_core::Entity::Symbol(madake_core::model::SymbolInstance {
            device: None,
            function: None,
            id,
            symbol_id: "resistor".into(),
            at: madake_core::geometry::Point::new(x, 50.0),
            rotation: 0,
            mirror: false,
            reference: "R1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        project.sheets[0].entities.insert(id, entity);
    }
    let doc = SharedDoc::new(Engine::new(project));

    let context = madake_mcp::agent::drawing_context(&doc);
    assert!(context.contains("エラー 1件"), "{context}");
    assert!(context.contains("device.tag_duplicate"), "{context}");
    // 先頭数件だけを載せ、全件はrun_verificationで取りに行かせる
    assert!(context.contains("run_verification"), "{context}");
}

/// AI settings endpoints persist changes and apply them to the agent manager.
/// AI設定のエンドポイントは変更を永続化し、エージェントマネージャへ適用する。
#[test]
fn settings_endpoints_persist_and_apply() {
    let dir = temp_dir();
    let path = dir.join("settings.json");
    std::env::set_var(madake_agent::settings::SETTINGS_PATH_ENV, &path);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (_doc, agent, router) = setup("fake_claude.sh");

        let (status, body) = call(&router, "GET", "/api/v1/settings", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["auto_apply"], json!(true));
        assert_eq!(body["auto_read_drawing"], json!(true));
        assert_eq!(body["claude_path"], Value::Null);

        let (status, body) = call(
            &router,
            "PUT",
            "/api/v1/settings",
            Some(json!({
                // 空白は落として保存される(UIのテキスト欄対策)
                "claude_path": "  /opt/homebrew/bin/claude  ",
                "auto_apply": false,
                "auto_read_drawing": false,
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["claude_path"], json!("/opt/homebrew/bin/claude"));

        // マネージャへ反映済み(次の送信から有効)
        assert_eq!(
            agent.executable(),
            Some(std::path::PathBuf::from("/opt/homebrew/bin/claude"))
        );
        assert!(!agent.settings().auto_read_drawing);

        // ファイルにも書かれている
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["claude_path"], json!("/opt/homebrew/bin/claude"));
        assert_eq!(saved["auto_read_drawing"], json!(false));

        // GETは保存後の値を返す
        let (_, body) = call(&router, "GET", "/api/v1/settings", None).await;
        assert_eq!(body["auto_apply"], json!(false));
    });

    std::env::remove_var(madake_agent::settings::SETTINGS_PATH_ENV);
    std::fs::remove_dir_all(&dir).ok();
}

/// Sends one prompt, waits for the turn to end and returns the conversation id.
async fn one_turn(router: &Router, agent: &AgentManager, prompt: &str) -> Uuid {
    let (status, body) = call(router, "POST", "/api/v1/agent/send", Some(json!({ "prompt": prompt }))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let id: Uuid = serde_json::from_value(body["conversation_id"].clone()).unwrap();
    wait_idle(agent, id).await;
    id
}

fn saved_ids(path: &Path) -> Vec<Uuid> {
    madake_agent::load_chat(&madake_agent::chat_path_for(path))
        .unwrap()
        .iter()
        .map(|c| c.id)
        .collect()
}

/// DELETE /agent/conversations/{id} deletes one conversation of a saved project from the list and from its history file, without saving the project.
/// DELETE /agent/conversations/{id} は、保存したプロジェクトの会話1件を一覧と履歴ファイルから削除する。プロジェクトの保存は不要。
#[tokio::test]
async fn delete_one_conversation_updates_the_history_file() {
    let (_doc, agent, router) = setup("fake_claude.sh");
    let (a, b) = (one_turn(&router, &agent, "a").await, one_turn(&router, &agent, "b").await);
    let path = temp_dir().join("p.mdkproj");
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": path }))).await;

    let (status, body) = call(&router, "DELETE", &format!("/api/v1/agent/conversations/{a}"), None).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["deleted"], json!([a]));
    assert_eq!(saved_ids(&path), vec![b]);
    let (_, list) = call(&router, "GET", "/api/v1/agent/conversations", None).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
}

/// After deleting all conversations of an opened project, saving and reopening it does not bring them back.
/// 開いたプロジェクトの会話をすべて削除すると、保存して開き直しても会話は戻らない。
#[tokio::test]
async fn deleted_conversations_stay_deleted_after_save_and_reopen() {
    let (_doc, agent, router) = setup("fake_claude.sh");
    one_turn(&router, &agent, "a").await;
    let path = temp_dir().join("p.mdkproj");
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": path }))).await;
    call(&router, "POST", "/api/v1/load", Some(json!({ "path": path }))).await;

    let (status, _) = call(&router, "DELETE", "/api/v1/agent/conversations", None).await;
    assert_eq!(status, StatusCode::OK);
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": path }))).await;
    call(&router, "POST", "/api/v1/load", Some(json!({ "path": path }))).await;

    assert!(saved_ids(&path).is_empty());
    assert!(agent.conversations().is_empty());
}

/// After a drawing is restored for its original file, deleting a conversation also removes it from the history beside that file.
/// 自動保存やバックアップから図面を復元したあとに会話を削除すると、元のファイルの隣の履歴ファイルからも消える。
#[tokio::test]
async fn deleting_after_a_restore_reaches_the_history_file_of_the_original() {
    let (doc, agent, router) = setup("fake_claude.sh");
    let (a, b) = (one_turn(&router, &agent, "a").await, one_turn(&router, &agent, "b").await);
    let path = temp_dir().join("p.mdkproj");
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": path }))).await;
    agent.set_conversations(Vec::new());

    let project = madake_core::Project::new("restored");
    let patch = madake_mcp::agent::restore_project_with_chat(&doc, &agent, project, Some(&path));

    assert_eq!(patch.revision, doc.engine.lock().unwrap().revision());
    assert_eq!(doc.engine.lock().unwrap().project().name, "restored");
    assert_eq!(agent.conversations().len(), 2);
    let (status, body) = call(&router, "DELETE", &format!("/api/v1/agent/conversations/{a}"), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(saved_ids(&path), vec![b]);
}

/// Restoring a drawing that was never saved starts without conversations, and a history file of the previous project is left alone.
/// 一度も保存していない図面を復元すると会話は空で始まり、前のプロジェクトの履歴ファイルは変わらない。
#[tokio::test]
async fn restoring_an_unsaved_drawing_starts_without_conversations() {
    let (doc, agent, router) = setup("fake_claude.sh");
    let a = one_turn(&router, &agent, "a").await;
    let path = temp_dir().join("p.mdkproj");
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": path }))).await;

    madake_mcp::agent::restore_project_with_chat(&doc, &agent, madake_core::Project::new("restored"), None);

    assert!(agent.conversations().is_empty());
    call(&router, "DELETE", "/api/v1/agent/conversations", None).await;
    assert_eq!(saved_ids(&path), vec![a]);
}

/// Saving over a copy made before a delete, with no conversation left, does not keep the deleted conversation in that copy.
/// 削除より前に作ったコピーへ会話が0件の状態で保存しても、削除した会話はコピーに残らない。
#[tokio::test]
async fn saving_with_no_conversation_drops_deleted_ones_from_an_existing_history() {
    let (_doc, agent, router) = setup("fake_claude.sh");
    let a = one_turn(&router, &agent, "a").await;
    let dir = temp_dir();
    let (first, copy) = (dir.join("first.mdkproj"), dir.join("copy.mdkproj"));
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": copy }))).await;
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": first }))).await;

    call(&router, "DELETE", &format!("/api/v1/agent/conversations/{a}"), None).await;
    call(&router, "POST", "/api/v1/save", Some(json!({ "path": copy }))).await;

    assert!(saved_ids(&copy).is_empty());
}

/// A web page of another origin cannot delete conversations.
/// ほかのオリジンのWebページからは会話を削除できない。
#[tokio::test]
async fn delete_from_a_foreign_origin_is_403() {
    let (_doc, agent, router) = setup("fake_claude.sh");
    let a = one_turn(&router, &agent, "a").await;
    for path in ["/api/v1/agent/conversations".to_string(), format!("/api/v1/agent/conversations/{a}")] {
        let (status, _) =
            call_with_origin(&router, "DELETE", &path, None, Some("https://example.com")).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    assert_eq!(agent.conversations().len(), 1);
}
