//! ClaudeCodeCliBackendのテスト。本物のclaudeは呼ばず、fixtureを吐くフェイクCLIを使う。

use madake_agent::backend::{cli_candidates, ClaudeCodeCliBackend};
use madake_agent::{AgentEvent, Attachment};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn backend(script: &str) -> ClaudeCodeCliBackend {
    ClaudeCodeCliBackend::new(fixtures_dir().join(script), 9310)
}

fn kinds(events: &[AgentEvent]) -> Vec<&str> {
    events
        .iter()
        .map(|e| match e {
            AgentEvent::SessionStarted { .. } => "session",
            AgentEvent::TextDelta { .. } => "text",
            AgentEvent::ThinkingDelta { .. } => "thinking",
            AgentEvent::ToolUseStarted { .. } => "tool_start",
            AgentEvent::ToolUseFinished { .. } => "tool_end",
            AgentEvent::TurnCompleted { .. } => "completed",
            AgentEvent::TurnApplied { .. } => "applied",
            AgentEvent::Error { .. } => "error",
        })
        .collect()
}

/// The Claude CLI is launched headless with the required flags (-p, stream-json output, partial messages, strict MCP config).
/// Claude CLIは必須フラグ(-p・stream-json出力・部分メッセージ・strict MCP設定)付きでヘッドレス起動される。
#[test]
fn args_contain_required_flags() {
    let backend = backend("fake_claude.sh");
    let args = backend.build_args(None, Path::new("/tmp/mcp.json"), None);

    assert_eq!(args[0], "-p");
    for pair in [
        ("--output-format", Some("stream-json")),
        ("--mcp-config", Some("/tmp/mcp.json")),
        ("--allowedTools", Some("mcp__madakecad__*,Read,Glob,Grep")),
        ("--verbose", None),
        ("--include-partial-messages", None),
        ("--strict-mcp-config", None),
    ] {
        let idx = args
            .iter()
            .position(|a| a == pair.0)
            .unwrap_or_else(|| panic!("{} が無い: {args:?}", pair.0));
        if let Some(value) = pair.1 {
            assert_eq!(args[idx + 1], value, "{} の値", pair.0);
        }
    }
    assert!(!args.iter().any(|a| a == "--resume"), "{args:?}");
    assert!(!args.iter().any(|a| a == "--model"), "{args:?}");
    assert!(
        !args.iter().any(|a| a == "--append-system-prompt"),
        "{args:?}"
    );
}

/// The bundled documentation folder is opened to the agent as a readable directory, so it can quote the manual.
/// 同梱ドキュメントのフォルダは読み取り可能なディレクトリとしてエージェントへ開かれ、マニュアルを引用できる。
#[test]
fn args_open_the_bundled_documentation_for_reading() {
    let backend = backend("fake_claude.sh");
    let args = backend.build_args(None, Path::new("/tmp/mcp.json"), None);

    let docs = madake_agent::knowledge::docs_dir().expect("リポジトリのdocs/が見つからない");
    let idx = args
        .iter()
        .position(|a| a == "--add-dir")
        .unwrap_or_else(|| panic!("--add-dir が無い: {args:?}"));
    assert_eq!(args[idx + 1], docs.display().to_string());
    // 読み取り専用のツールだけを許可する(編集はMCPのCommand経由のまま)
    let allowed = &args[args.iter().position(|a| a == "--allowedTools").unwrap() + 1];
    for tool in ["Read", "Glob", "Grep"] {
        assert!(allowed.contains(tool), "{allowed}");
    }
    assert!(!allowed.contains("Write"), "{allowed}");
    assert!(!allowed.contains("Bash"), "{allowed}");
}

/// Resume session id, model choice and an appended system prompt are passed through when provided.
/// セッション再開ID・モデル指定・追加システムプロンプトは、指定時にCLIへ引き渡される。
#[test]
fn args_include_resume_model_and_system_prompt_when_given() {
    let mut backend = backend("fake_claude.sh");
    backend.model = Some("claude-opus-4-6".to_string());
    let args = backend.build_args(
        Some("39628e1e-925e-42e5-9619-7cda7c2671f1"),
        Path::new("/tmp/mcp.json"),
        Some("アクティブシート: S1"),
    );

    let value_of = |flag: &str| -> String {
        let idx = args
            .iter()
            .position(|a| a == flag)
            .unwrap_or_else(|| panic!("{flag} が無い: {args:?}"));
        args[idx + 1].clone()
    };
    assert_eq!(value_of("--resume"), "39628e1e-925e-42e5-9619-7cda7c2671f1");
    assert_eq!(value_of("--model"), "claude-opus-4-6");
    assert_eq!(value_of("--append-system-prompt"), "アクティブシート: S1");
}

/// The agent's MCP config points at MadakeCAD's own local MCP server, so it uses the same tools as any client.
/// エージェントのMCP設定はMadakeCAD自身のローカルMCPサーバーを指し、他クライアントと同じツールを使う。
#[test]
fn mcp_config_points_at_local_mcp_server() {
    let backend = backend("fake_claude.sh");
    let cfg: serde_json::Value = serde_json::from_str(&backend.mcp_config_json()).unwrap();
    assert_eq!(cfg["mcpServers"]["madakecad"]["type"], "http");
    assert_eq!(
        cfg["mcpServers"]["madakecad"]["url"],
        "http://127.0.0.1:9310/mcp"
    );
}

/// The agent's MCP config carries this app run's instance id as a header, so a CLI left over from an earlier run is refused by the server; without an id no header is sent.
/// エージェントのMCP設定にはこの起動のインスタンスidがヘッダで入るので、前の起動から残ったCLIはサーバーに断られる。idが無ければヘッダは送らない。
#[test]
fn mcp_config_carries_the_instance_header() {
    let mut backend = backend("fake_claude.sh");
    let cfg: serde_json::Value = serde_json::from_str(&backend.mcp_config_json()).unwrap();
    assert!(cfg["mcpServers"]["madakecad"].get("headers").is_none());
    backend.instance_id = Some("run-1".into());
    let cfg: serde_json::Value = serde_json::from_str(&backend.mcp_config_json()).unwrap();
    assert_eq!(
        cfg["mcpServers"]["madakecad"]["headers"][madake_agent::INSTANCE_HEADER],
        "run-1"
    );
}

/// A turn streams events (thinking and text deltas, tool use, completion) parsed from the CLI's stream-json output.
/// ターンはCLIのstream-json出力から解釈したイベント(思考・テキスト差分・ツール実行・完了)を流す。
#[tokio::test]
async fn send_streams_events_from_fake_cli() {
    let backend = backend("fake_claude.sh");
    let (tx, mut rx) = mpsc::channel(1024);
    backend.send("hi", None, tx).await.expect("send成功");

    let mut events = Vec::new();
    while let Some(ev) = rx.recv().await {
        events.push(ev);
    }
    assert_eq!(
        kinds(&events),
        vec![
            "session", "thinking", "thinking", "thinking", "tool_start", "tool_end", "thinking", "thinking", "text",
            "completed"
        ]
    );
    match &events[5] {
        AgentEvent::ToolUseFinished { tool, is_error, .. } => {
            assert_eq!(tool, "Bash", "tool_use_idからツール名が補完されること");
            assert!(!is_error);
        }
        other => panic!("tool_endのはず: {other:?}"),
    }
}

/// A CLI exiting non-zero is reported as an error event instead of hanging.
/// CLIが非ゼロ終了した場合はハングせずエラーイベントとして報告される。
#[tokio::test]
async fn send_reports_nonzero_exit_as_error_event() {
    let backend = backend("fake_claude_fail.sh");
    let (tx, mut rx) = mpsc::channel(1024);
    backend.send("hi", None, tx).await.expect("send自体は成功");

    let mut events = Vec::new();
    while let Some(ev) = rx.recv().await {
        events.push(ev);
    }
    match events.last() {
        Some(AgentEvent::Error { message }) => {
            assert!(
                message.contains("not logged in"),
                "stderrが含まれる: {message}"
            );
        }
        other => panic!("最後はErrorのはず: {other:?}"),
    }
}

/// When the CLI dies with the reason printed as plain text on stdout (e.g. a usage limit), that reason reaches the chat error.
/// CLIが理由(利用上限など)をstdoutの素のテキストで出して異常終了したとき、その理由がチャットのエラーに載る。
#[tokio::test]
async fn a_plain_stdout_reason_reaches_the_error_message() {
    let backend = backend("fake_claude_fail_stdout.sh");
    let (tx, mut rx) = mpsc::channel(1024);
    backend.send("hi", None, tx).await.expect("send自体は成功");

    let mut events = Vec::new();
    while let Some(ev) = rx.recv().await {
        events.push(ev);
    }
    match events.last() {
        Some(AgentEvent::Error { message }) => {
            assert!(
                message.contains("weekly limit"),
                "stdoutの理由が含まれる: {message}"
            );
        }
        other => panic!("最後はErrorのはず: {other:?}"),
    }
}

/// The prompt is passed via stdin, never via argv (avoids OS argument-length and quoting issues).
/// プロンプトはargvではなくstdin経由で渡される(OSの引数長・クォート問題を避ける)。
#[tokio::test]
async fn prompt_is_passed_through_stdin_not_argv() {
    let backend = backend("fake_claude_echo_prompt.sh");
    let prompt = "--dangerously-skip-permissions について説明して";
    let (tx, mut rx) = mpsc::channel(1024);
    backend.send(prompt, None, tx).await.expect("send成功");

    let mut events = Vec::new();
    while let Some(ev) = rx.recv().await {
        events.push(ev);
    }
    match events.last() {
        Some(AgentEvent::TurnCompleted { result, .. }) => assert_eq!(result, prompt),
        other => panic!("最後はTurnCompletedのはず(引数解釈エラーの可能性): {other:?}"),
    }
}

/// If the event receiver goes away, the turn finishes promptly instead of blocking forever.
/// イベント受信側が消えてもターンは永久にブロックせず速やかに終了する。
#[tokio::test]
async fn send_returns_promptly_when_receiver_is_dropped() {
    let backend = backend("fake_claude_flood.sh");
    let (tx, rx) = mpsc::channel(1);
    drop(rx);

    let result = tokio::time::timeout(Duration::from_secs(10), backend.send("hi", None, tx)).await;
    assert!(result.is_ok(), "キャンセル後にsendが返らない(パイプ詰まり)");
    result.unwrap().expect("send自体は成功");
}

/// Output consisting only of unknown lines still terminates the turn promptly.
/// 未知の行しか流れない出力でもターンは速やかに終了する。
#[tokio::test]
async fn send_returns_promptly_when_only_non_event_lines_flow() {
    let backend = backend("fake_claude_flood_noise.sh");
    let (tx, rx) = mpsc::channel(1024);
    drop(rx);

    let result = tokio::time::timeout(Duration::from_secs(10), backend.send("hi", None, tx)).await;
    assert!(
        result.is_ok(),
        "イベントにならない行が続くとキャンセルを検知できていない"
    );
    result.unwrap().expect("send自体は成功");
}

/// An I/O error while reading CLI output becomes an error event.
/// CLI出力読み取り中のI/Oエラーはエラーイベントになる。
#[tokio::test]
async fn io_error_while_reading_is_reported_as_error_event() {
    let backend = backend("fake_claude_badutf8.sh");
    let (tx, mut rx) = mpsc::channel(1024);
    let result = backend.send("hi", None, tx).await;
    assert!(result.is_err(), "IOエラーはErrで返る");

    let mut events = Vec::new();
    while let Some(ev) = rx.recv().await {
        events.push(ev);
    }
    assert!(
        matches!(events.last(), Some(AgentEvent::Error { .. })),
        "Errorイベントが流れること: {events:?}"
    );
}

/// Claude CLI detection reads the version from the configured executable.
/// Claude CLI検出は設定された実行ファイルからバージョンを読む。
#[tokio::test]
async fn detect_reads_version_from_configured_executable() {
    let path = fixtures_dir().join("fake_claude.sh");
    let found = ClaudeCodeCliBackend::detect(Some(path.clone()))
        .await
        .expect("検出成功");
    assert_eq!(found.path, path);
    assert!(found.version.contains("2.1.237"), "{}", found.version);
}

/// Detection fails cleanly when the executable does not exist.
/// 実行ファイルが存在しない場合、検出は明確に失敗する。
#[tokio::test]
async fn detect_fails_for_missing_executable() {
    let path = fixtures_dir().join("no_such_claude");
    assert!(ClaudeCodeCliBackend::detect(Some(path)).await.is_err());
}

/// Detection falls back through the candidate path list until one works.
/// 検出は候補パスを順に試し、動くものが見つかるまでフォールバックする。
#[tokio::test]
async fn detect_falls_back_to_later_candidates() {
    let candidates = vec![
        PathBuf::from("madake-no-such-command-xyz"),
        fixtures_dir().join("no_such_claude"),
        fixtures_dir().join("fake_claude.sh"),
    ];
    let found = ClaudeCodeCliBackend::detect_from(&candidates)
        .await
        .expect("後ろの候補で検出できる");
    assert_eq!(found.path, candidates[2]);
}

/// When no candidate works, detection reports an error listing what was tried.
/// どの候補も動かない場合、試した内容が分かるエラーを報告する。
#[tokio::test]
async fn detect_from_reports_error_when_no_candidate_works() {
    let candidates = vec![PathBuf::from("madake-no-such-command-xyz")];
    assert!(ClaudeCodeCliBackend::detect_from(&candidates)
        .await
        .is_err());
}

/// Default candidates include the well-known Claude CLI install locations.
/// 既定の候補にはClaude CLIの既知のインストール先が含まれる。
#[test]
fn default_candidates_include_known_install_paths() {
    let candidates = ClaudeCodeCliBackend::default_candidates();
    assert_eq!(candidates[0], PathBuf::from("claude"));
    for expected in ["/usr/local/bin/claude", "/opt/homebrew/bin/claude"] {
        assert!(
            candidates.iter().any(|c| c == Path::new(expected)),
            "{expected} が候補に無い: {candidates:?}"
        );
    }
    if std::env::var_os("HOME").is_some() {
        assert!(
            candidates.iter().any(|c| c.ends_with(".local/bin/claude")),
            "{candidates:?}"
        );
    }
}

/// With attachments the CLI is started with stream-json input and receives one user message whose image and PDF blocks come before the text.
/// 添付があるとCLIをstream-json入力で起動し、画像・PDFのブロックを本文より前に並べたユーザーメッセージを1行で渡す。
#[tokio::test]
async fn attachments_reach_the_cli_as_stream_json_content_blocks() {
    let backend = backend("fake_claude_stdin_json.sh");
    let attachments = [
        Attachment { name: "a.png".into(), mime: "image/png".into(), data: vec![1, 2, 3] },
        Attachment { name: "b.pdf".into(), mime: "application/pdf".into(), data: b"%PDF".to_vec() },
    ];
    let (tx, mut rx) = mpsc::channel(1024);
    backend
        .send_with_attachments("照合して", &attachments, None, None, tx)
        .await
        .expect("send成功");
    let mut last = None;
    while let Some(ev) = rx.recv().await {
        last = Some(ev);
    }
    match last {
        Some(AgentEvent::TurnCompleted { result, .. }) => assert_eq!(result, "image,document|照合して"),
        other => panic!("最後はTurnCompletedのはず: {other:?}"),
    }
}

/// Without attachments the arguments stay as before (no stream-json input), so plain turns are unchanged.
/// 添付が無ければ引数は従来どおり (stream-json入力にしない) で、ふつうのターンは何も変わらない。
#[test]
fn plain_turns_keep_the_text_input() {
    let args = backend("fake_claude.sh").build_args(None, Path::new("/tmp/mcp.json"), None);
    assert!(!args.iter().any(|a| a == "--input-format"));
}

fn env_of(vars: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> {
    let vars = vars.to_vec();
    move |key| {
        vars.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| std::ffi::OsString::from(v))
    }
}

/// On Windows the CLI is also looked for where the installer and npm put it, including the .cmd files npm creates.
/// Windowsでは、公式インストーラとnpmの置き場所も探す。npmが作る.cmdファイルも対象になる。
#[test]
fn windows_candidates_cover_the_installer_and_npm_locations() {
    let env = env_of(&[
        ("USERPROFILE", r"C:\Users\demo"),
        ("APPDATA", r"C:\Users\demo\AppData\Roaming"),
        ("PATH", r#"C:\Windows;"C:\Program Files\nodejs\";.;tools"#),
    ]);
    let candidates = cli_candidates("claude", &[".local/bin"], true, env);
    let expected: Vec<PathBuf> = [
        "claude",
        r"C:\Users\demo\.local\bin\claude.exe",
        r"C:\Windows\claude.cmd",
        r"C:\Program Files\nodejs\claude.cmd",
        r"C:\Users\demo\AppData\Roaming\npm\claude.cmd",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(candidates, expected);
}

/// Without the Windows folders in the environment, only the bare name is tried.
/// Windowsのフォルダを示す環境変数が無いときは、名前だけを試す。
#[test]
fn windows_candidates_without_any_variable_are_just_the_name() {
    assert_eq!(
        cli_candidates("copilot", &[".local/bin"], true, env_of(&[])),
        vec![PathBuf::from("copilot")]
    );
}

/// On macOS and Linux the candidates are the name, the folders under HOME and the two common install folders.
/// macOSとLinuxの候補は、名前、HOMEの下のフォルダ、よくあるインストール先2か所の順になる。
#[test]
fn unix_candidates_are_unchanged() {
    let candidates = cli_candidates(
        "copilot",
        &[".local/bin", ".npm-global/bin"],
        false,
        env_of(&[("HOME", "/home/demo")]),
    );
    let expected: Vec<PathBuf> = [
        "copilot",
        "/home/demo/.local/bin/copilot",
        "/home/demo/.npm-global/bin/copilot",
        "/usr/local/bin/copilot",
        "/opt/homebrew/bin/copilot",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(candidates, expected);
}
