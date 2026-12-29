//! ngspiceランナー (OS非依存)。サブプロセスで`ngspice -b`を実行しDC動作点を得る。
//!
//! 実行ファイル探索の優先順位: 環境変数 `MADAKE_NGSPICE` → PATH → OS別の既定パス。
//! 見つからない環境では呼び出し側(verify)がグラフ近似へフォールバックする。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, thiserror::Error)]
pub enum NgspiceError {
    #[error("ngspiceの実行に失敗しました: {0}")]
    Spawn(String),
    #[error("ngspiceがエラー終了しました: {0}")]
    Failed(String),
    #[error("ngspiceの計算結果に、値のない節点があります ({}個)", .missing.len())]
    Incomplete { missing: Vec<String> },
    #[error("一時ファイルの作成に失敗しました: {0}")]
    Io(#[from] std::io::Error),
}

impl NgspiceError {
    /// 失敗した理由の文章 (日本語は [`std::fmt::Display`] と同じ)。
    pub fn text(&self) -> crate::lang::Text {
        let en = match self {
            NgspiceError::Spawn(e) => format!("ngspice could not be run: {e}"),
            NgspiceError::Failed(e) => format!("ngspice exited with an error: {e}"),
            NgspiceError::Incomplete { missing } => format!("Number of nodes with no value in the ngspice result: {}", missing.len()),
            NgspiceError::Io(e) => format!("Could not create a temporary file: {e}"),
        };
        crate::lang::Text::new(self.to_string(), en)
    }
}

#[cfg(windows)]
const EXE_NAMES: &[&str] = &["ngspice.exe", "ngspice_con.exe"];
#[cfg(not(windows))]
const EXE_NAMES: &[&str] = &["ngspice"];

/// OS別の既定インストール先。
fn default_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "macos")]
    {
        out.push(PathBuf::from("/opt/homebrew/bin/ngspice"));
        out.push(PathBuf::from("/usr/local/bin/ngspice"));
    }
    #[cfg(target_os = "linux")]
    {
        out.push(PathBuf::from("/usr/bin/ngspice"));
        out.push(PathBuf::from("/usr/local/bin/ngspice"));
    }
    #[cfg(windows)]
    {
        out.push(PathBuf::from(r"C:\Program Files\Spice64\bin\ngspice.exe"));
        out.push(PathBuf::from(r"C:\Spice64\bin\ngspice.exe"));
    }
    out
}

/// 探索ロジック本体 (テスト可能な純関数)。
fn find_in(
    env_override: Option<PathBuf>,
    path_dirs: &[PathBuf],
    candidates: &[PathBuf],
) -> Option<PathBuf> {
    if let Some(p) = env_override {
        if p.is_file() {
            return Some(p);
        }
    }
    for dir in path_dirs {
        for name in EXE_NAMES {
            let p = dir.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    candidates.iter().find(|p| p.is_file()).cloned()
}

/// ngspice実行ファイルを探す。
pub fn find_ngspice() -> Option<PathBuf> {
    let env_override = std::env::var_os("MADAKE_NGSPICE").map(PathBuf::from);
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    find_in(env_override, &path_dirs, &default_candidates())
}

/// `print all` 出力をパースする。ノード電圧は "v(n1) = 2.4e+01" → キー "n1"、
/// 枝電流は "v1#branch = -2.0e0" → キー "v1#branch"。
pub fn parse_print_all(output: &str) -> BTreeMap<String, f64> {
    let mut map = BTreeMap::new();
    for line in output.lines() {
        let Some((name, value)) = line.split_once('=') else { continue };
        let name = name.trim().to_ascii_lowercase();
        let Ok(value) = value.trim().parse::<f64>() else { continue };
        let key = name
            .strip_prefix("v(")
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(&name)
            .to_string();
        if key.is_empty() || key.contains(' ') {
            continue;
        }
        map.insert(key, value);
    }
    map
}

/// 解が揃っているかを確かめる。`expected`の節点がすべてあり、値がすべて有限でなければエラー。
/// ngspiceは解けなくても終了コード0で一部の値だけを出すことがあり、欠けた値を0Vと読むと誤って合格になる。
pub fn check_solution(map: &BTreeMap<String, f64>, expected: &[String]) -> Result<(), NgspiceError> {
    let mut missing: Vec<String> = expected.iter().filter(|n| !map.contains_key(*n)).cloned().collect();
    missing.extend(map.iter().filter(|(_, v)| !v.is_finite()).map(|(k, _)| k.clone()));
    if missing.is_empty() {
        Ok(())
    } else {
        Err(NgspiceError::Incomplete { missing })
    }
}

/// デッキを`.op`で実行し、ノード電圧(+枝電流)マップを返す。`expected_nodes`の値が揃わなければエラー。
pub fn run_op(exe: &Path, deck: &str, expected_nodes: &[String]) -> Result<BTreeMap<String, f64>, NgspiceError> {
    // 並列実行(テスト含む)で衝突しないよう、PID+連番で一意にする
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir();
    let file = dir.join(format!(
        "madake-verify-{}-{}.cir",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    // 既定の7桁では、高い電圧の回路で短い電線の電圧差が丸めで消える (電流は電圧差 / 抵抗で求める)
    let full = format!("{deck}.control\nset numdgt=15\nop\nprint all\n.endc\n.end\n");
    std::fs::write(&file, full)?;
    let result = std::process::Command::new(exe)
        .arg("-b")
        .arg(&file)
        .output();
    std::fs::remove_file(&file).ok();
    let output = result.map_err(|e| NgspiceError::Spawn(e.to_string()))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        return Err(NgspiceError::Failed(format!(
            "{}\n{}",
            stdout,
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let map = parse_print_all(&stdout);
    check_solution(&map, expected_nodes)?;
    Ok(map)
}

/// テスト用の偽のngspice (シェルスクリプト)。
#[cfg(all(test, unix))]
pub(crate) mod fake {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    pub(crate) struct FakeExe {
        dir: PathBuf,
        pub(crate) path: PathBuf,
    }

    impl Drop for FakeExe {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.dir).ok();
        }
    }

    pub(crate) fn exe(body: &str) -> FakeExe {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "madake-fake-ng-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ngspice");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        // 並列のテストが子プロセスを作る瞬間は実行できないことがある (ETXTBSY) ので、実行できるまで待つ
        for _ in 0..100 {
            if std::process::Command::new(&path).output().is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        FakeExe { dir, path }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ngspice 'print all' output parses into node voltages (v(n1) -> n1) and branch currents (v1#branch), ignoring noise lines.
    /// ngspiceの'print all'出力はノード電圧(v(n1)→n1)と枝電流(v1#branch)に解釈され、無関係な行は無視される。
    #[test]
    fn parse_print_all_reads_nodes_and_branches() {
        let out = "\
No. of Data Rows : 1
v(n1) = 2.400000e+01
v(n2) = 2.399533e+01
v1#branch = -2.00000e+00
some noise line
";
        let map = parse_print_all(out);
        assert!((map["n1"] - 24.0).abs() < 1e-9);
        assert!((map["n2"] - 23.99533).abs() < 1e-5);
        assert!((map["v1#branch"] + 2.0).abs() < 1e-9);
        assert_eq!(map.len(), 3, "{map:?}");
    }

    /// Values printed with many digits are read without losing them.
    /// 桁数の多い計算結果も、桁を落とさずに読み取ります。
    #[test]
    fn parse_print_all_keeps_all_digits() {
        let map = parse_print_all("n1 = 1.999998999999600e+02\nv1#branch = -1.00000060032471e+00\n");
        assert_eq!((map["n1"], map["v1#branch"]), (199.99989999996, -1.00000060032471));
    }

    /// The ngspice executable is located by priority: MADAKE_NGSPICE env var, then PATH, then OS default install paths; a missing env path falls through.
    /// ngspiceの実行ファイルは MADAKE_NGSPICE環境変数→PATH→OS既定パス の優先順で探索され、存在しないenv指定は次へフォールバックする。
    #[test]
    fn find_in_prefers_env_then_path_then_candidates() {
        let dir = std::env::temp_dir().join(format!("madake-ng-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe_name = EXE_NAMES[0];
        let env_exe = dir.join("custom-ngspice");
        let path_exe = dir.join(exe_name);
        std::fs::write(&env_exe, "").unwrap();
        std::fs::write(&path_exe, "").unwrap();

        // env優先
        assert_eq!(
            find_in(Some(env_exe.clone()), &[dir.clone()], &[]),
            Some(env_exe.clone())
        );
        // envが無ければPATH
        assert_eq!(find_in(None, &[dir.clone()], &[]), Some(path_exe.clone()));
        // 存在しないenvは無視してPATHへ
        assert_eq!(
            find_in(Some(dir.join("missing")), &[dir.clone()], &[]),
            Some(path_exe.clone())
        );
        // どちらも無ければ既定パス
        assert_eq!(find_in(None, &[], &[path_exe.clone()]), Some(path_exe.clone()));
        assert_eq!(find_in(None, &[], &[dir.join("missing")]), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Running a DC operating point on a 24 V / 6+6 ohm divider yields 12 V at the midpoint and 2 A of source current (requires ngspice; skipped otherwise).
    /// 24V・6+6Ωの分圧回路のDC動作点は中点12V・電源電流2Aになる(ngspice必須。未導入時はスキップ)。
    #[test]
    fn run_op_solves_a_divider_when_ngspice_is_installed() {
        let Some(exe) = find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        // 24V - 6Ω - 6Ω 分圧: 中点12V、電流2A
        let deck = "* divider\nV1 n1 0 DC 24\nR1 n1 n2 6\nR2 n2 0 6\n";
        let map = run_op(&exe, deck, &["n1".to_string(), "n2".to_string()]).expect("run_op");
        assert!((map["n1"] - 24.0).abs() < 1e-6, "{map:?}");
        assert!((map["n2"] - 12.0).abs() < 1e-6, "{map:?}");
        assert!((map["v1#branch"] + 2.0).abs() < 1e-6, "{map:?}");
    }

    /// A drop of a few millionths of a volt on a 200 V circuit survives in the result, so the current of a very short wire can be calculated.
    /// 200V の回路でも100万分の数V の電圧差が計算結果に残り、ごく短い電線の電流を計算できます。
    #[test]
    fn small_drops_on_a_high_voltage_are_kept() {
        let Some(exe) = find_ngspice() else {
            eprintln!("ngspice未検出のためスキップ");
            return;
        };
        let deck = "* small drop\nV1 n1 0 DC 200\nR1 n1 n2 0.00001\nR2 n2 0 199.99999\n";
        let map = run_op(&exe, deck, &["n1".to_string(), "n2".to_string()]).expect("run_op");
        let amps = (map["n1"] - map["n2"]) / 0.00001;
        assert!((amps - 1.0).abs() < 1e-3, "{map:?}");
    }

    fn solution(entries: &[(&str, f64)]) -> BTreeMap<String, f64> {
        entries.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// A result that has a value for every node of the circuit is accepted.
    /// 回路のすべての節点に値がある計算結果は、そのまま使われる。
    #[test]
    fn a_complete_solution_is_accepted() {
        let map = solution(&[("n1", 24.0), ("n2", 0.0), ("v1#branch", -2.0)]);
        assert!(check_solution(&map, &names(&["n1", "n2"])).is_ok());
    }

    /// A result that lacks the value of a node is an error that names the node.
    /// 値のない節点がある計算結果はエラーになり、どの節点かが分かる。
    #[test]
    fn a_solution_missing_a_node_is_an_error() {
        let err = check_solution(&solution(&[("n1", 24.0)]), &names(&["n1", "n2"])).unwrap_err();
        assert!(matches!(&err, NgspiceError::Incomplete { missing } if missing == &names(&["n2"])), "{err:?}");
        assert!(err.to_string().contains("1個"), "{err}");
        assert_eq!(err.text().get(crate::lang::Lang::En), "Number of nodes with no value in the ngspice result: 1");
    }

    /// An empty result for a circuit that has nodes is an error.
    /// 節点のある回路で計算結果が空のときはエラーになる。
    #[test]
    fn an_empty_solution_is_an_error() {
        let err = check_solution(&BTreeMap::new(), &names(&["n1"])).unwrap_err();
        assert!(matches!(err, NgspiceError::Incomplete { .. }), "{err:?}");
    }

    /// A value that is not a finite number is an error.
    /// 数値として成り立たない値 (非数や無限大) がある計算結果はエラーになる。
    #[test]
    fn a_value_that_is_not_finite_is_an_error() {
        for bad in [f64::NAN, f64::INFINITY] {
            let err = check_solution(&solution(&[("n1", bad)]), &names(&["n1"])).unwrap_err();
            assert!(matches!(err, NgspiceError::Incomplete { .. }), "{err:?}");
        }
    }

    /// A solver that ends normally but prints only some of the nodes is an error, not a result.
    /// ngspiceが正常終了しても、一部の節点の値しか出力しないときはエラーになる。
    #[test]
    #[cfg(unix)]
    fn a_partial_output_with_a_normal_exit_is_an_error() {
        let ng = fake::exe("echo 'v(n1) = 2.400000e+01'\nexit 0");
        let deck = "* divider\nV1 n1 0 DC 24\nR1 n1 n2 6\nR2 n2 0 6\n";
        let err = run_op(&ng.path, deck, &names(&["n1", "n2"])).unwrap_err();
        assert!(matches!(err, NgspiceError::Incomplete { .. }), "{err:?}");
    }
}
