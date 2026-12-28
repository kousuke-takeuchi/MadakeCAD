//! 説明書の見本図面 (manual/samples/) の仕様テスト。
//! 生成の本体は examples/tutorial_samples/samples/。

#[path = "../examples/tutorial_samples/samples/mod.rs"]
mod samples;

use std::collections::BTreeMap;

use madake_core::model::*;
use madake_core::potential::{project_potentials, PotentialKind};
use madake_core::project_sim::{options_for_project_case, simulate_project};

fn build(name: &str) -> Project {
    let sample = samples::SAMPLES.iter().find(|s| s.name == name).unwrap();
    (sample.build)().unwrap()
}

/// エラーも警告もない (情報の指摘は許容する)。
fn assert_no_problem(p: &Project) {
    let problems: Vec<String> = madake_core::verify::verify_project(p)
        .into_iter()
        .filter(|d| d.severity != madake_core::verify::Severity::Info)
        .map(|d| format!("{:?} {} {}", d.severity, d.code, d.message))
        .collect();
    assert_eq!(problems, Vec::<String>::new());
}

/// ネットを「ネット名 シート番号:参照記号.ピン …」の形にする (ネット名順)。
fn nets(p: &Project) -> Vec<String> {
    let mut lines: Vec<String> = madake_core::netlist::extract_netlist_project(p)
        .nets
        .iter()
        .map(|n| {
            let mut pins: Vec<String> = n
                .members
                .iter()
                .flat_map(|m| m.net.pins.iter().map(move |q| (m.sheet_no, q)))
                // 電源の印は参照記号を持たない
                .filter(|(_, q)| !q.reference.is_empty())
                .map(|(sheet, q)| format!("{sheet}:{}.{}", q.reference, q.pin))
                .collect();
            pins.sort();
            format!("{} {}", n.name, pins.join(" "))
        })
        .collect();
    lines.sort();
    lines
}

/// 電線一覧を「接続元 接続先 線番 線色 線径」の形にする。
fn wires(p: &Project) -> Vec<String> {
    madake_core::reports::wire_list_rows(p)
        .iter()
        .map(|r| format!("{} {} {} {} {}", r[1], r[2], r[5], r[6], r[7]))
        .collect()
}

/// 部品表を「参照記号 / 型番 / 名称 / 数量」の形にする。
fn bom(p: &Project) -> Vec<String> {
    madake_core::reports::bom_rows(p).iter().map(|r| format!("{} / {} / {} / {}", r[1], r[2], r[3], r[4])).collect()
}

/// 名前の付いた母線の電位 (名前と直流電圧)。
fn rail_volts(p: &Project) -> Vec<(String, PotentialKind, Option<f64>)> {
    let mut rails: Vec<_> = project_potentials(p)
        .nets
        .into_iter()
        .filter(|n| n.name == "P24" || n.name == "N24")
        .map(|n| (n.name, n.kind, n.nominal_v))
        .collect();
    rails.sort_by(|a, b| a.0.cmp(&b.0));
    rails
}

fn dc24() -> Vec<(String, PotentialKind, Option<f64>)> {
    vec![("N24".into(), PotentialKind::Dc, Some(0.0)), ("P24".into(), PotentialKind::Dc, Some(24.0))]
}

/// 計算ケース (None は図面の状態) で、表示灯とコイルが通電しているかを調べる。
fn energized(p: &Project, case: Option<&str>) -> BTreeMap<String, bool> {
    let case = case.map(|name| p.sim_cases.iter().find(|c| c.name == name).unwrap().id);
    let opts = options_for_project_case(p, case, Default::default()).unwrap();
    let result = simulate_project(p, None, &opts).unwrap();
    let load = |id| {
        p.sheets.iter().any(|s| {
            matches!(s.entities.get(&id), Some(Entity::Symbol(s)) if s.symbol_id == "lamp" || s.symbol_id == "relay_coil")
        })
    };
    result
        .components
        .iter()
        .filter(|c| load(c.entity_id))
        .map(|c| {
            let amps = c.amps.unwrap_or(0.0).abs();
            // 通電していれば定格の電流 (表示灯20mA、コイル40mA)、していなければ0
            let rated = if c.reference.starts_with('K') { 0.04 } else { 0.02 };
            assert!(amps < 1e-6 || (amps - rated).abs() < 1e-4, "{}: {amps} A", c.reference);
            (c.reference.clone(), amps > 1e-6)
        })
        .collect()
}

/// 保存していない操作指定で調べる。
fn energized_with(p: &Project, operated: &[&str]) -> BTreeMap<String, bool> {
    let mut p = p.clone();
    let mut case = p.sim_cases[0].clone();
    case.operated = operated.iter().map(|r| r.to_string()).collect();
    case.name = "test".into();
    p.sim_cases = vec![case];
    energized(&p, Some("test"))
}

fn state(on: &[(&str, bool)]) -> BTreeMap<String, bool> {
    on.iter().map(|(r, v)| (r.to_string(), *v)).collect()
}

/// The stored sample files equal the generator output.
/// 保存してある見本のファイルは、生成した内容と一致する。
#[test]
fn stored_files_match_generator() {
    for sample in samples::SAMPLES {
        let path = samples::default_dir().join(format!("{}.mdkproj", sample.name));
        let stored = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            stored == samples::text_of(sample).unwrap(),
            "{} is out of date. Regenerate with: {}",
            path.display(),
            samples::REGENERATE
        );
    }
}

/// Building a sample twice gives the same bytes.
/// 見本は何度作っても同じ内容になる。
#[test]
fn generation_is_deterministic() {
    for sample in samples::SAMPLES {
        assert_eq!(samples::text_of(sample).unwrap(), samples::text_of(sample).unwrap(), "{}", sample.name);
    }
}

/// Every sample can be opened again and keeps the project information for the title block.
/// どの見本も読み込み直すことができ、表題欄に使うプロジェクト情報を持つ。
#[test]
fn samples_reopen_with_title_block() {
    let expected = [
        ("01-push-button-lamp", "SAMPLE-01", "SMP-001", "押しボタンと表示灯 (AND・OR)"),
        ("02-self-holding-relay", "SAMPLE-02", "SMP-002", "リレーの自己保持回路"),
        ("03-control-power-supply", "SAMPLE-03", "SMP-003", "制御電源 (AC200V / DC24V)"),
        ("08-emergency-stop-reset", "SAMPLE-08", "SMP-008", "非常停止とリセットの回路"),
    ];
    assert_eq!(samples::SAMPLES.len(), expected.len());
    for (name, no, drawing_no, title) in expected {
        let path = samples::default_dir().join(format!("{name}.mdkproj"));
        let p = madake_core::io::load_project(&path).unwrap();
        assert_eq!(p.no.as_deref(), Some(no));
        for sheet in &p.sheets {
            let t = &sheet.title_block;
            assert_eq!((t.company.as_str(), t.drawing_no.as_str(), t.title.as_str()), ("サンプル電機", drawing_no, title));
        }
    }
}

/// Circuit 1: the AND lamp needs both buttons and the OR lamp needs either button.
/// 回路1は、ANDの表示灯は両方のボタン、ORの表示灯はどちらかのボタンで点灯する。
#[test]
fn push_button_and_lamp() {
    let p = build("01-push-button-lamp");
    assert_no_problem(&p);
    assert_eq!(
        nets(&p),
        [
            "1 1:PB1.2 1:PB2.1",
            "2 1:L1.1 1:PB2.2",
            "3 1:L2.1 1:PB3.2 1:PB4.2",
            "N24 1:L1.2 1:L2.2 1:PS1.2",
            "P24 1:PB1.1 1:PB3.1 1:PB4.1 1:PS1.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "L1:1 PB2:2 2 赤 0.75",
            "L1:2 L2:2 N24 青 0.75",
            "L2:1 PB3:2 3 赤 0.75",
            "L2:1 PB4:2 3 赤 0.75",
            "L2:2 PS1:2 N24 青 0.75",
            "PB1:1 PB4:1 P24 赤 0.75",
            "PB1:2 PB2:1 1 赤 0.75",
            "PB3:1 PB4:1 P24 赤 0.75",
            "PB3:1 PS1:1 P24 赤 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "L1, L2 / SAMPLE-PL-24 / ランプ / 2",
            "PB1, PB2, PB3, PB4 / SAMPLE-PB-A / 押しボタン(a接点) / 4",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    assert_eq!(energized(&p, None), state(&[("L1", false), ("L2", false)]));
    assert_eq!(energized(&p, Some("PB1とPB2を押す")), state(&[("L1", true), ("L2", false)]));
    assert_eq!(energized(&p, Some("PB3を押す")), state(&[("L1", false), ("L2", true)]));
    // 片方のボタンだけでは AND は点灯せず、もう一方のボタンでも OR は点灯する
    assert_eq!(energized_with(&p, &["PB1"]), state(&[("L1", false), ("L2", false)]));
    assert_eq!(energized_with(&p, &["PB4"]), state(&[("L1", false), ("L2", true)]));
}

/// Circuit 2: the relay is energized by the start button and released by the stop button.
/// 回路2は、起動ボタンでリレーが動作し、停止ボタンを押すと起動ボタンを押しても動作しない。
#[test]
fn self_holding_relay() {
    let p = build("02-self-holding-relay");
    assert_no_problem(&p);
    assert_eq!(
        nets(&p),
        [
            "1 1:K1.1 1:PB1.2 1:PB2.1",
            "2 1:K1.2 1:K1.A1 1:PB2.2",
            "3 1:K1.2 1:L1.1",
            "N24 1:K1.A2 1:L1.2 1:PS1.2",
            "P24 1:K1.1 1:PB1.1 1:PS1.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "K1:13 PB2:1 1 赤 0.75",
            "K1:14 K1:A1 2 赤 0.75",
            "K1:23 PB1:1 P24 赤 0.75",
            "K1:23 PS1:1 P24 赤 0.75",
            "K1:24 L1:1 3 赤 0.75",
            "K1:A1 PB2:2 2 赤 0.75",
            "K1:A2 L1:2 N24 青 0.75",
            "L1:2 PS1:2 N24 青 0.75",
            "PB1:2 PB2:1 1 赤 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "K1 / SAMPLE-RY-24 / リレーコイル / 1",
            "L1 / SAMPLE-PL-24 / ランプ / 1",
            "PB1 / SAMPLE-PB-B / 押しボタン(b接点) / 1",
            "PB2 / SAMPLE-PB-A / 押しボタン(a接点) / 1",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    assert_eq!(energized(&p, None), state(&[("K1", false), ("L1", false)]));
    assert_eq!(energized(&p, Some("PB2を押す")), state(&[("K1", true), ("L1", true)]));
    assert_eq!(energized(&p, Some("保持中")), state(&[("K1", true), ("L1", true)]));
    assert_eq!(energized(&p, Some("PB1とPB2を同時に押す")), state(&[("K1", false), ("L1", false)]));
}

/// Circuit 3: the two sheets share the DC nets, and the DC side after the rectifier is reported as not judged.
/// 回路3は、2枚のシートが直流のネットを共有し、整流器より後の直流側は判定していないと示される。
#[test]
fn control_power_supply() {
    let p = build("03-control-power-supply");
    assert_no_problem(&p);
    assert_eq!(
        nets(&p),
        [
            "1 1:C1.1 1:D1.3 1:F1.1",
            "2 1:CB1.3 1:G1.1",
            "3 1:CB1.4 1:T1.1",
            "4 1:D1.1 1:T1.3",
            "5 1:D1.2 1:T1.4",
            "6 1:CB1.1 1:G1.2",
            "7 1:CB1.2 1:T1.2",
            "8 2:F2.2 2:L1.1",
            "9 2:F3.2 2:X1.1",
            "N24 1:C1.2 1:D1.4 1:PE1.1 2:L1.2 2:X1.2",
            "P24 1:F1.2 2:F2.1 2:F3.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "C1:1 D1:3 1 赤 0.75",
            "C1:2 D1:4 N24 青 0.75",
            "C1:2 X1:2 N24 青 0.75",
            "CB1:1 G1:2 6 水色 2",
            "CB1:2 T1:2 7 水色 2",
            "CB1:3 G1:1 2 黒 2",
            "CB1:4 T1:1 3 黒 2",
            "D1:1 T1:3 4 赤 1.25",
            "D1:2 T1:4 5 赤 1.25",
            "D1:3 F1:1 1 赤 0.75",
            "D1:4 PE1:1 N24 緑 2",
            "F1:2 F3:1 P24 赤 0.75",
            "F2:1 F3:1 P24 赤 0.75",
            "F2:2 L1:1 8 赤 0.75",
            "F3:2 X1:1 9 赤 0.75",
            "L1:2 X1:2 N24 青 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "C1 / SAMPLE-C1000 / 有極性コンデンサ / 1",
            "CB1 / SAMPLE-CB2P / 配線用遮断器(2極) / 1",
            "D1 / SAMPLE-BR / 整流器(ブリッジ) / 1",
            "F1 / SAMPLE-FU2A / ヒューズ / 1",
            "F2, F3 / SAMPLE-FU1A / ヒューズ / 2",
            "G1 / SAMPLE-AC / 交流電源 / 1",
            "L1 / SAMPLE-PL-24 / ランプ / 1",
            "PE1 /  / 保護接地 / 1",
            "T1 / SAMPLE-TR50 / 変圧器(2巻線) / 1",
            "X1 / SAMPLE-TB-2P / 端子台(2極) / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    assert_eq!(p.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["電源回路", "直流分配"]);
    // 整流器と電源装置は回路計算の対象外なので、直流側の電流は求まらない
    let opts = options_for_project_case(&p, None, Default::default()).unwrap();
    let result = simulate_project(&p, None, &opts).unwrap();
    assert!(result.components.is_empty());
    assert!(result.findings.iter().all(|f| f.code == "sim.not_judged"));
}

/// Circuit 8: the emergency stop and a broken wire drop the relay, and reset energizes it again.
/// 回路8は、非常停止と断線でリレーが復帰し、リセットで再び動作する。
#[test]
fn emergency_stop_and_reset() {
    let p = build("08-emergency-stop-reset");
    assert_no_problem(&p);
    assert_eq!(
        nets(&p),
        [
            "1 1:ES1.2 1:K1.1 1:PB1.1",
            "2 1:K1.2 1:K1.A1 1:PB1.2",
            "3 1:K1.2 1:L1.1",
            "4 1:K1.2 1:L2.1",
            "N24 1:K1.A2 1:L1.2 1:L2.2 1:PS1.2",
            "P24 1:ES1.1 1:K1.1 1:K1.1 1:PS1.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "ES1:1 K1:23 P24 赤 0.75",
            "ES1:2 PB1:1 1 赤 0.75",
            "K1:13 PB1:1 1 赤 0.75",
            "K1:14 K1:A1 2 赤 0.75",
            "K1:23 K1:31 P24 赤 0.75",
            "K1:24 L1:1 3 赤 0.75",
            "K1:31 PS1:1 P24 赤 0.75",
            "K1:32 L2:1 4 赤 0.75",
            "K1:A1 PB1:2 2 赤 0.75",
            "K1:A2 L1:2 N24 青 0.75",
            "L1:2 L2:2 N24 青 0.75",
            "L2:2 PS1:2 N24 青 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "ES1 / SAMPLE-ES-B / 非常停止(きのこ形) / 1",
            "K1 / SAMPLE-RY-24 / リレーコイル / 1",
            "L1, L2 / SAMPLE-PL-24 / ランプ / 2",
            "PB1 / SAMPLE-PB-A / 押しボタン(a接点) / 1",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    assert_eq!(energized(&p, None), state(&[("K1", false), ("L1", false), ("L2", true)]));
    assert_eq!(energized(&p, Some("PB1を押す")), state(&[("K1", true), ("L1", true), ("L2", false)]));
    assert_eq!(energized(&p, Some("運転準備中")), state(&[("K1", true), ("L1", true), ("L2", false)]));
    assert_eq!(energized(&p, Some("非常停止を押してPB1を押す")), state(&[("K1", false), ("L1", false), ("L2", true)]));
    assert_eq!(energized(&p, Some("配線の断線")), state(&[("K1", false), ("L1", false), ("L2", true)]));
    let revision: Vec<_> = p.sheets[0].revisions.iter().map(|r| r.mark.as_str()).collect();
    assert_eq!(revision, ["A"]);
}
