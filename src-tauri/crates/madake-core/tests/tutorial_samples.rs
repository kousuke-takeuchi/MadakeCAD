//! 説明書の見本図面 (manual/samples/) の仕様テスト。
//! 生成の本体は examples/tutorial_samples/samples/。

#[path = "../examples/tutorial_samples/samples/mod.rs"]
mod samples;

use std::collections::{BTreeMap, BTreeSet};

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

/// エラーはなく、警告は `expected` だけである。
fn assert_only_warnings(p: &Project, expected: &[&str]) {
    let found: Vec<String> = madake_core::verify::verify_project(p)
        .into_iter()
        .filter(|d| d.severity != madake_core::verify::Severity::Info)
        .map(|d| format!("{:?} {}", d.severity, d.message))
        .collect();
    let expected: Vec<String> = expected.iter().map(|m| format!("Warning {m}")).collect();
    assert_eq!(found, expected);
}

/// 見本ごとの、意図して残す警告。
fn intended_warnings(name: &str) -> &'static [&'static str] {
    match name {
        "04-motor-starter" | "05-forward-reverse" | "07-star-delta" => &["G1: 未接続のピン: N"],
        // 予備の点は配線しない。出力の負荷は、PLCの内部を計算しないので電源から到達できない扱いになる
        "09-plc-io" => &[
            "PLC1: 未接続のピン: 2, 4, 6, 8, 10, 11, 13, 14, 15, 16",
            "PLC2: 未接続のピン: 2, 4, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16",
            "SV1: 電源から到達できません (断線または開路)",
            "SV2: 電源から到達できません (断線または開路)",
            "L1: 電源から到達できません (断線または開路)",
            "L2: 電源から到達できません (断線または開路)",
        ],
        // 回路4と9の警告と同じ理由
        "10-conveyor-panel" => &[
            "G1: 未接続のピン: N",
            "PLC1: 未接続のピン: 2, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16",
            "PLC2: 未接続のピン: 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16",
            "SV1: 電源から到達できません (断線または開路)",
            "L4: 電源から到達できません (断線または開路)",
        ],
        _ => &[],
    }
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
            matches!(s.entities.get(&id), Some(Entity::Symbol(s)) if ["lamp", "relay_coil", "timer_on_coil"].contains(&s.symbol_id.as_str()))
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
        ("04-motor-starter", "SAMPLE-04", "SMP-004", "三相電動機の直入れ始動回路"),
        ("05-forward-reverse", "SAMPLE-05", "SMP-005", "三相電動機の正逆転回路"),
        ("06-timer-flicker", "SAMPLE-06", "SMP-006", "限時動作タイマとフリッカの回路"),
        ("07-star-delta", "SAMPLE-07", "SMP-007", "三相電動機のスターデルタ始動回路"),
        ("08-emergency-stop-reset", "SAMPLE-08", "SMP-008", "非常停止とリセットの回路"),
        ("09-plc-io", "SAMPLE-09", "SMP-009", "PLCの入出力回路"),
        ("10-conveyor-panel", "SAMPLE-10", "SMP-010", "コンベヤ制御盤"),
    ];
    assert_eq!(samples::SAMPLES.len(), expected.len());
    for (name, no, drawing_no, title) in expected {
        let path = samples::default_dir().join(format!("{name}.mdkproj"));
        let p = madake_core::io::load_project(&path).unwrap();
        assert_eq!(p.no.as_deref(), Some(no));
        for sheet in &p.sheets {
            let t = &sheet.title_block;
            // 生成したI/O図面のシートは、品名がモジュールの参照記号になる
            let title = sheet.name.strip_prefix("PLC ").map_or_else(|| title.to_string(), |m| format!("PLC I/O {m}"));
            assert_eq!((t.company.as_str(), t.drawing_no.as_str(), t.title.clone()), ("サンプル電機", drawing_no, title));
        }
    }
}

/// The sample folder holds only the generated files.
/// 見本のフォルダには、生成したファイルだけがある (保存の控えなどを含めない)。
#[test]
fn sample_folder_holds_only_the_samples() {
    let mut found: Vec<String> = std::fs::read_dir(samples::default_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains(".mdkproj"))
        .collect();
    found.sort();
    let expected: Vec<String> = samples::SAMPLES.iter().map(|s| format!("{}.mdkproj", s.name)).collect();
    assert_eq!(found, expected);
}

/// The drawings are tidy: on the grid, nothing overlaps, no wire runs over a reference or a part number, and the only
/// crossings are the ones circuit 3 and the phase swap of circuit 5 need.
/// 図面は整っている。グリッドに乗り、部品と文字は重ならず、配線は参照記号と型番の上を通らない。
/// 配線の交差は、回路3の2か所 (シートごとに1か所) と、回路5の逆転の接触器への分岐と相の入れ替えだけである。
#[test]
fn drawings_are_tidy() {
    use madake_core::tidy::{text_boxes, tidy_metrics, TextKind};
    for sample in samples::SAMPLES {
        let p = (sample.build)().unwrap();
        for sheet in &p.sheets {
            let place = format!("{} {}", sample.name, sheet.name);
            let m = tidy_metrics(sheet, &[]);
            // 回路3は直流の母線、回路5は逆転の接触器への分岐と相の入れ替えで、配線が交差する
            let crossings = match sample.name {
                "03-control-power-supply" => 1,
                "05-forward-reverse" => 9,
                // 回路7は、デルタの接触器への分岐と、電動機の下側の端子からの配線が交差する
                "07-star-delta" => 9,
                _ => 0,
            };
            assert_eq!((m.crossings, m.label_overlaps, m.symbol_overlaps, m.off_grid), (crossings, 0, 0, 0), "{place}");
            let wires = madake_core::relay_xref::wire_rects(sheet);
            for t in text_boxes(sheet, &[]).iter().filter(|t| matches!(t.kind, TextKind::Reference | TextKind::Value)) {
                assert!(!wires.iter().any(|w| w.overlaps(&t.rect)), "{place}: a wire runs over {}", t.text);
            }
        }
    }
}

/// What the page cannot set (potentials of the marks and relay terminal numbers) does not change the circuit: without it
/// there is still no error or warning, and the nets and the simulation are the same.
/// 画面で指定できない内容 (電源の印の電位とリレーの端子番号) が無くても、エラーと警告は無く、接続と計算の結果は変わらない。
#[test]
fn drawings_made_by_hand_give_the_same_results() {
    for sample in samples::SAMPLES {
        let full = (sample.build)().unwrap();
        let mut p = full.clone();
        for device in p.devices.values_mut() {
            device.functions.clear();
        }
        for e in p.sheets.iter_mut().flat_map(|s| s.entities.values_mut()) {
            if let Entity::Symbol(s) = e {
                s.function = None;
                s.attrs.remove(madake_core::potential::POTENTIAL_ATTR);
            }
        }
        assert_only_warnings(&p, intended_warnings(sample.name));
        let pins = |p: &Project| nets(p).join("\n").replace("K1.A1", "K1.1").replace("K1.A2", "K1.2");
        assert_eq!(pins(&p), pins(&full), "{}", sample.name);
        for case in &full.sim_cases {
            assert_eq!(energized(&p, Some(&case.name)), energized(&full, Some(&case.name)), "{} {}", sample.name, case.name);
        }
    }
}

/// Every note is on the 2.5 mm grid, because the pointer snaps to it when a reader places the note from the page.
/// 図面の文字は2.5mmのグリッドに乗る。画面ではカーソルがグリッドに吸着するので、ページの位置のとおりに配置できる。
#[test]
fn notes_are_on_the_grid() {
    for sample in samples::SAMPLES {
        for sheet in (sample.build)().unwrap().sheets {
            for e in sheet.entities.values() {
                let Entity::Text(t) = e else { continue };
                // I/O図面の生成が作る見出し (アドレスと信号名) は、利用者が配置する文字ではない
                if t.text.starts_with(['X', 'Y']) {
                    continue;
                }
                for v in [t.at.x, t.at.y] {
                    assert!((v / 2.5).fract().abs() < 1e-9, "{} {}: {} is at {v}", sample.name, sheet.name, t.text);
                }
            }
        }
    }
}

/// The control power supply PS1 is entered as a DC source of 24 V, as the pages tell the reader.
/// 制御電源PS1には、ページの説明のとおりに直流24Vを入力してある。
#[test]
fn control_supplies_are_entered_as_direct_current() {
    use madake_core::electrical_data::{Field, RatingValue};
    for sample in samples::SAMPLES {
        let p = (sample.build)().unwrap();
        // 回路3の制御電源は、変圧器と整流器で作る
        let Some(ps) = p.devices.values().find(|d| d.tag.product == "PS1") else {
            assert_eq!(sample.name, "03-control-power-supply");
            continue;
        };
        assert_eq!(ps.electrical.get(&Field::System), Some(&RatingValue::Text("dc".into())), "{}", sample.name);
    }
}

/// Every lamp of circuit 10 has its rated current, so none of them is left out of the current calculation.
/// 回路10のランプにはすべて定格電流を入力してあり、電流の計算から除外されない。
#[test]
fn every_lamp_of_the_conveyor_panel_has_a_rated_current() {
    use madake_core::electrical_data::Field;
    let p = build("10-conveyor-panel");
    for name in ["L1", "L2", "L3", "L4"] {
        let lamp = p.devices.values().find(|d| d.tag.product == name).unwrap();
        assert!(lamp.electrical.contains_key(&Field::RatedA), "{name}");
    }
}

/// Circuit 5: the numbers of the two contactors are fixed, so renumbering the references does not swap them.
/// 回路5は、2台の電磁接触器の番号を確定してあるので、参照記号を振り直しても入れ替わらない。
#[test]
fn forward_and_reverse_contactors_keep_their_numbers() {
    let p = build("05-forward-reverse");
    let fixed: Vec<_> = p.devices.values().filter(|d| d.tag_fixed).map(|d| d.tag.product.as_str()).collect();
    assert_eq!(BTreeSet::from_iter(fixed), BTreeSet::from(["K1", "K2"]));
}

/// Circuit 7: the straight control wires are at least 10 mm long, and at least 12.5 mm beside an interlock contact, so
/// the size and colour of a wire do not run into its neighbours.
/// 回路7のまっすぐな制御配線は10mm以上、インターロックの接点の隣では12.5mm以上あり、線径と線色の文字が隣の文字に重ならない。
#[test]
fn star_delta_control_wires_have_room_for_their_notes() {
    let p = build("07-star-delta");
    let sheet = &p.sheets[0];
    let interlocks: Vec<_> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) if s.attrs.get("function_label").is_some_and(|l| l == "インターロック") => Some(s.at),
            _ => None,
        })
        .collect();
    assert_eq!(interlocks.len(), 2);
    for e in sheet.entities.values() {
        let Entity::Wire(w) = e else { continue };
        let [a, b] = w.points[..] else { continue };
        if w.sq != 0.75 || a.y != b.y {
            continue;
        }
        let beside = interlocks.iter().any(|at| at.y == a.y && [a.x, b.x].iter().any(|x| (x - at.x).abs() == 7.5));
        let needed = if beside { 12.5 } else { 10.0 };
        assert!((a.x - b.x).abs() >= needed, "{a:?} {b:?}");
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
            "1 1:CB1.3 1:G1.1",
            "2 1:CB1.4 1:T1.1",
            "3 1:D1.1 1:T1.3",
            "4 1:CB1.1 1:G1.2",
            "5 1:CB1.2 1:T1.2",
            "6 1:C1.1 1:D1.3 1:F1.1",
            "7 1:D1.2 1:T1.4",
            "8 2:F2.2 2:L1.1",
            "9 2:F3.2 2:X1.1",
            "N24 1:C1.2 1:D1.4 1:PE1.1 2:L1.2 2:X1.2",
            "P24 1:F1.2 2:F2.1 2:F3.1",
        ]
    );
    // 接続は左上の端子から配線をたどり、分かれ道では直進を先に進む。D1からF1へ直進した後にC1へ戻り、
    // 2枚目のシートでは印から下へ直進してF3とX1へ先に着く
    assert_eq!(
        wires(&p),
        [
            "C1:1 F1:1 6 赤 0.75",
            "C1:2 D1:4 N24 青 0.75",
            "C1:2 PE1:1 N24 緑 2",
            "C1:2 X1:2 N24 青 0.75",
            "CB1:1 G1:2 4 黒 2",
            "CB1:2 T1:2 5 黒 2",
            "CB1:3 G1:1 1 黒 2",
            "CB1:4 T1:1 2 黒 2",
            "D1:1 T1:3 3 黄 1.25",
            "D1:2 T1:4 7 黄 1.25",
            "D1:3 F1:1 6 赤 0.75",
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
            "C1 / SAMPLE-C10000 / 有極性コンデンサ / 1",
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
    assert!(!result.findings.is_empty());
    assert!(result.findings.iter().all(|f| f.code == "sim.not_judged"));
}

/// シート `sheet` で、両端が2つの端子にある配線の点。
fn wire_between(p: &Project, sheet: usize, from: (&str, &str), to: (&str, &str)) -> Vec<madake_core::Point> {
    let sheet = &p.sheets[sheet];
    let at = |(reference, number): (&str, &str)| {
        sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == reference => {
                    let def = madake_core::resolve_symbol(&s.symbol_id)?;
                    madake_core::netlist::pin_positions(s, &def).into_iter().find(|(n, _)| n == number).map(|(_, p)| p)
                }
                _ => None,
            })
            .unwrap()
    };
    let (a, b) = (at(from), at(to));
    let same = |p: &madake_core::Point, q: &madake_core::Point| (p.x - q.x).abs() < 0.01 && (p.y - q.y).abs() < 0.01;
    sheet
        .entities
        .values()
        .find_map(|e| match e {
            Entity::Wire(w) => {
                let (first, last) = (w.points.first()?, w.points.last()?);
                ((same(first, &a) && same(last, &b)) || (same(first, &b) && same(last, &a))).then(|| w.points.clone())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no wire {from:?} {to:?}"))
}

/// Circuit 3: the parts in the main line are joined by straight wires, and the DC rails run level and parallel.
/// 回路3は、主な部品どうしがまっすぐな配線でつながり、直流の+と−の母線は水平で平行に通る。
#[test]
fn control_power_supply_wires_run_straight() {
    let p = build("03-control-power-supply");
    let straight: [(usize, (&str, &str), (&str, &str)); 7] = [
        (0, ("G1", "1"), ("CB1", "3")),
        (0, ("CB1", "4"), ("T1", "1")),
        (0, ("T1", "3"), ("D1", "1")),
        (0, ("T1", "4"), ("D1", "2")),
        (0, ("D1", "3"), ("F1", "1")),
        (1, ("F2", "2"), ("L1", "1")),
        (1, ("F3", "2"), ("X1", "1")),
    ];
    for (sheet, from, to) in straight {
        assert_eq!(wire_between(&p, sheet, from, to).len(), 2, "{from:?} {to:?}");
    }
    // 遮断器の極の間隔は電源と変圧器の端子の間隔より狭いので、下の線は段が1つだけ付く
    for (from, to) in [(("G1", "2"), ("CB1", "1")), (("CB1", "2"), ("T1", "2"))] {
        assert_eq!(wire_between(&p, 0, from, to).len(), 4, "{from:?} {to:?}");
    }
    // P24 と N24 の印は縦にそろい、それぞれの母線は印まで水平に届く
    let marks: Vec<_> = p.sheets[0]
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) if s.symbol_id == "power_rail" => Some(s.at),
            _ => None,
        })
        .collect();
    assert_eq!(marks.len(), 2);
    assert_eq!(marks[0].x, marks[1].x);
    for at in marks {
        let level = p.sheets[0].entities.values().any(|e| {
            matches!(e, Entity::Wire(w) if w.points.contains(&at) && w.points.len() == 2 && w.points.iter().all(|q| q.y == at.y))
        });
        assert!(level, "{at:?}");
    }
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

/// Circuit 4: the start button energizes the contactor, which holds itself, and the stop button or the thermal relay
/// releases it. The overload lamp lights only when the thermal relay has tripped.
/// 回路4は、起動ボタンで電磁接触器が動作して自己保持し、停止ボタンかサーマルリレーで復帰する。
/// 過負荷の表示灯は、サーマルリレーが動作したときだけ点灯する。
#[test]
fn direct_on_line_motor_starter() {
    let p = build("04-motor-starter");
    assert_only_warnings(&p, intended_warnings("04-motor-starter"));
    assert_eq!(
        nets(&p),
        [
            "1 1:CB1.1 1:G1.L1",
            "10 1:K1.1 1:PB1.2 1:PB2.1",
            "11 1:K1.2 1:K1.A1 1:PB2.2",
            "12 1:F1.1 1:K1.2",
            "13 1:F1.3 1:K1.4",
            "14 1:F1.5 1:K1.6",
            "15 1:F1.2 1:M1.U 1:X1.1",
            "16 1:F1.4 1:M1.V 1:X1.2",
            "17 1:F1.6 1:M1.W 1:X1.3",
            "18 1:K1.2 1:L1.1",
            "19 1:F1.98 1:L2.1",
            "2 1:CB1.3 1:G1.L2",
            "3 1:CB1.5 1:G1.L3",
            "4 1:G1.PE 1:PE1.1 1:PE2.1 1:X1.4",
            "5 1:F2.2 1:PS1.1",
            "6 1:CB1.2 1:K1.1",
            "7 1:CB1.4 1:K1.3",
            "8 1:CB1.6 1:K1.5",
            "9 1:F1.96 1:PB1.1",
            "N24 1:K1.A2 1:L1.2 1:L2.2 1:PS1.2",
            "P24 1:F1.95 1:F1.97 1:F2.1 1:K1.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "CB1:1 G1:L1 1 黒 2",
            "CB1:2 K1:1 6 黒 2",
            "CB1:3 G1:L2 2 黒 2",
            "CB1:4 K1:3 7 黒 2",
            "CB1:5 G1:L3 3 黒 2",
            "CB1:6 K1:5 8 黒 2",
            "F1:1 K1:2 12 黒 2",
            "F1:2 X1:1 15 黒 2",
            "F1:3 K1:4 13 黒 2",
            "F1:4 X1:2 16 黒 2",
            "F1:5 K1:6 14 黒 2",
            "F1:6 X1:3 17 黒 2",
            "F1:95 K1:23 P24 赤 0.75",
            "F1:96 PB1:1 9 赤 0.75",
            "F1:97 F2:1 P24 赤 0.75",
            "F1:97 K1:23 P24 赤 0.75",
            "F1:98 L2:1 19 赤 0.75",
            "F2:2 PS1:1 5 赤 0.75",
            "G1:PE X1:4 4 緑 2",
            "K1:13 PB2:1 10 赤 0.75",
            "K1:14 K1:A1 11 赤 0.75",
            "K1:24 L1:1 18 赤 0.75",
            "K1:A1 PB2:2 11 赤 0.75",
            "K1:A2 L1:2 N24 青 0.75",
            "L1:2 L2:2 N24 青 0.75",
            "L2:2 PS1:2 N24 青 0.75",
            "M1:U X1:1 15 黒 2",
            "M1:V X1:2 16 黒 2",
            "M1:W X1:3 17 黒 2",
            "PB1:2 PB2:1 10 赤 0.75",
            "PE1:1 X1:4 4 緑 2",
            "PE2:1 X1:4 4 緑 2",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "CB1 / SAMPLE-CB3P / 配線用遮断器(3極) / 1",
            "F1 / SAMPLE-THR / サーマルリレー ヒータ(3極) / 1",
            "F2 / SAMPLE-FU1A / ヒューズ / 1",
            "G1 / SAMPLE-AC200 / 三相交流電源 / 1",
            "K1 / SAMPLE-MC-24 / 電磁接触器 主接点(3極) / 1",
            "L1, L2 / SAMPLE-PL-24 / ランプ / 2",
            "M1 / SAMPLE-MT075 / 三相電動機 / 1",
            "PB1 / SAMPLE-PB-B / 押しボタン(b接点) / 1",
            "PB2 / SAMPLE-PB-A / 押しボタン(a接点) / 1",
            "PE1, PE2 /  / 保護接地 / 2",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
            "X1 / SAMPLE-TB-4P / 端子台(4極) / 1",
            "W1 / SAMPLE-CV4C / ケーブル / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    let off = state(&[("K1", false), ("L1", false), ("L2", false)]);
    let on = state(&[("K1", true), ("L1", true), ("L2", false)]);
    assert_eq!(energized(&p, None), off);
    assert_eq!(energized(&p, Some("PB2を押す")), on);
    assert_eq!(energized(&p, Some("運転中")), on);
    assert_eq!(energized(&p, Some("PB1とPB2を同時に押す")), off);
    assert_eq!(energized(&p, Some("過負荷で停止")), state(&[("K1", false), ("L1", false), ("L2", true)]));
    // 運転中 (K1を操作) に停止や過負荷が起きると、コイルは通電しなくなる。操作した接点は閉じたままなので、
    // 運転中の表示灯は点灯したままになる
    assert_eq!(energized_with(&p, &["K1", "PB1"]), state(&[("K1", false), ("L1", true), ("L2", false)]));
    assert_eq!(energized_with(&p, &["K1", "F1"]), state(&[("K1", false), ("L1", true), ("L2", true)]));
}

/// Circuit 5: either start button runs its direction and the other one cannot energize its contactor while that runs.
/// The stop button and the thermal relay release both.
/// 回路5は、押した起動ボタンの向きに運転し、運転中はもう一方の電磁接触器が動作しない。
/// 停止ボタンとサーマルリレーは、どちらの向きの運転も停止する。
#[test]
fn forward_and_reverse_with_interlock() {
    let p = build("05-forward-reverse");
    assert_only_warnings(&p, intended_warnings("05-forward-reverse"));
    assert_eq!(
        nets(&p),
        [
            "1 1:CB1.1 1:G1.L1",
            "10 1:K1.1 1:K2.1 1:PB1.2 1:PB2.1 1:PB3.1",
            "11 1:K1.2 1:K2.1 1:PB2.2",
            "12 1:K1.A1 1:K2.2",
            "13 1:F2.1 1:K1.2 1:K2.6",
            "14 1:F2.3 1:K1.4 1:K2.4",
            "15 1:F2.5 1:K1.6 1:K2.2",
            "16 1:K1.1 1:K2.2 1:PB3.2",
            "17 1:K1.2 1:K2.A1",
            "18 1:F2.2 1:M1.U 1:X1.1",
            "19 1:F2.4 1:M1.V 1:X1.2",
            "2 1:CB1.3 1:G1.L2",
            "20 1:F2.6 1:M1.W 1:X1.3",
            "21 1:K1.2 1:L1.1",
            "22 1:K2.2 1:L2.1",
            "23 1:F2.98 1:L3.1",
            "3 1:CB1.5 1:G1.L3",
            "4 1:G1.PE 1:PE1.1 1:PE2.1 1:X1.4",
            "5 1:F1.2 1:PS1.1",
            "6 1:CB1.2 1:K1.1 1:K2.1",
            "7 1:CB1.4 1:K1.3 1:K2.3",
            "8 1:CB1.6 1:K1.5 1:K2.5",
            "9 1:F2.96 1:PB1.1",
            "N24 1:K1.A2 1:K2.A2 1:L1.2 1:L2.2 1:L3.2 1:PS1.2",
            "P24 1:F1.1 1:F2.95 1:F2.97 1:K1.1 1:K2.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "CB1:1 G1:L1 1 黒 2",
            "CB1:2 K1:1 6 黒 2",
            "CB1:3 G1:L2 2 黒 2",
            "CB1:4 K1:3 7 黒 2",
            "CB1:5 G1:L3 3 黒 2",
            "CB1:6 K1:5 8 黒 2",
            "F1:1 F2:97 P24 赤 0.75",
            "F1:2 PS1:1 5 赤 0.75",
            "F2:1 K1:2 13 黒 2",
            "F2:1 K2:6 13 黒 2",
            "F2:2 X1:1 18 黒 2",
            "F2:3 K1:4 14 黒 2",
            "F2:3 K2:4 14 黒 2",
            "F2:4 X1:2 19 黒 2",
            "F2:5 K1:6 15 黒 2",
            "F2:5 K2:2 15 黒 2",
            "F2:6 X1:3 20 黒 2",
            "F2:95 K1:23 P24 赤 0.75",
            "F2:96 PB1:1 9 赤 0.75",
            "F2:97 K2:23 P24 赤 0.75",
            "F2:98 L3:1 23 赤 0.75",
            "G1:PE X1:4 4 緑 2",
            "K1:1 K2:1 6 黒 2",
            "K1:13 PB3:1 10 赤 0.75",
            "K1:14 K2:31 11 赤 0.75",
            "K1:23 K2:23 P24 赤 0.75",
            "K1:24 L1:1 21 赤 0.75",
            "K1:3 K2:3 7 黒 2",
            "K1:31 K2:14 16 赤 0.75",
            "K1:31 PB3:2 16 赤 0.75",
            "K1:32 K2:A1 17 赤 0.75",
            "K1:5 K2:5 8 黒 2",
            "K1:A1 K2:32 12 赤 0.75",
            "K1:A2 K2:A2 N24 青 0.75",
            "K2:13 PB2:1 10 赤 0.75",
            "K2:13 PB3:1 10 赤 0.75",
            "K2:24 L2:1 22 赤 0.75",
            "K2:31 PB2:2 11 赤 0.75",
            "K2:A2 L1:2 N24 青 0.75",
            "L1:2 L2:2 N24 青 0.75",
            "L2:2 L3:2 N24 青 0.75",
            "L3:2 PS1:2 N24 青 0.75",
            "M1:U X1:1 18 黒 2",
            "M1:V X1:2 19 黒 2",
            "M1:W X1:3 20 黒 2",
            "PB1:2 PB2:1 10 赤 0.75",
            "PE1:1 X1:4 4 緑 2",
            "PE2:1 X1:4 4 緑 2",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "CB1 / SAMPLE-CB3P / 配線用遮断器(3極) / 1",
            "F1 / SAMPLE-FU1A / ヒューズ / 1",
            "F2 / SAMPLE-THR / サーマルリレー ヒータ(3極) / 1",
            "G1 / SAMPLE-AC200 / 三相交流電源 / 1",
            "K1, K2 / SAMPLE-MC-24 / 電磁接触器 主接点(3極) / 2",
            "L1, L2, L3 / SAMPLE-PL-24 / ランプ / 3",
            "M1 / SAMPLE-MT075 / 三相電動機 / 1",
            "PB1 / SAMPLE-PB-B / 押しボタン(b接点) / 1",
            "PB2, PB3 / SAMPLE-PB-A / 押しボタン(a接点) / 2",
            "PE1, PE2 /  / 保護接地 / 2",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
            "X1 / SAMPLE-TB-4P / 端子台(4極) / 1",
            "W1 / SAMPLE-CV4C / ケーブル / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    let st = |k1: bool, k2: bool, l3: bool| state(&[("K1", k1), ("K2", k2), ("L1", k1), ("L2", k2), ("L3", l3)]);
    assert_eq!(energized(&p, None), st(false, false, false));
    assert_eq!(energized(&p, Some("正転 (PB2を押す)")), st(true, false, false));
    assert_eq!(energized(&p, Some("逆転 (PB3を押す)")), st(false, true, false));
    assert_eq!(energized(&p, Some("正転中にPB3を押す")), st(true, false, false));
    assert_eq!(energized(&p, Some("逆転中にPB2を押す")), st(false, true, false));
    assert_eq!(energized(&p, Some("過負荷で停止")), st(false, false, true));
    assert_eq!(energized_with(&p, &["PB2", "PB1"]), st(false, false, false));
    assert_eq!(energized_with(&p, &["PB3", "PB1"]), st(false, false, false));
    assert_eq!(energized_with(&p, &["PB3", "F2"]), st(false, false, true));
}

/// Circuit 5: whatever is operated, the two main contactors never short two phases together, because each coil goes
/// through the break contact of the other.
/// 回路5は、何を操作しても、片方のコイルがもう一方のb接点を通るので、正転と逆転の電磁接触器が同時には動作しない。
/// 2つの起動ボタンを同時に押すと、状態が定まらないことを指摘する。
#[test]
fn forward_and_reverse_never_close_together() {
    let p = build("05-forward-reverse");
    let buttons = ["PB1", "PB2", "PB3", "F2"];
    for bits in 0..16u8 {
        let operated: Vec<&str> = (0..4).filter(|i| bits & (1 << i) != 0).map(|i| buttons[i]).collect();
        let mut q = p.clone();
        let mut case = q.sim_cases[0].clone();
        case.operated = operated.iter().map(|r| r.to_string()).collect();
        q.sim_cases = vec![case.clone()];
        let opts = options_for_project_case(&q, Some(case.id), Default::default()).unwrap();
        let result = simulate_project(&q, None, &opts).unwrap();
        let racing = operated == ["PB2", "PB3"];
        assert_eq!(result.findings.iter().any(|f| f.code == "sim.contacts_unstable"), racing, "{operated:?}");
        if !racing {
            let on = energized_with(&p, &operated);
            assert!(!(on["K1"] && on["K2"]), "{operated:?}");
        }
    }
}

/// Circuit 5: the page places the overload lamp before the reverse lamp. With the two contactors fixed, renumbering the
/// references puts the lamps in the order of the drawing and changes nothing else.
/// 回路5は、過負荷の表示灯を先に置いた図面で、2台の電磁接触器の番号を確定して参照記号を振り直すと、表示灯が
/// 図面の順になり、ほかの参照記号は変わらない。
#[test]
fn renumbering_puts_the_lamps_in_drawing_order() {
    let p = build("05-forward-reverse");
    let devices = |p: &Project| {
        let mut list: Vec<(String, String)> = p
            .sheets
            .iter()
            .flat_map(|s| s.entities.values())
            .filter_map(|e| match e {
                Entity::Symbol(s) if !s.reference.is_empty() => Some((s.id.to_string(), s.reference.clone())),
                _ => None,
            })
            .collect();
        list.sort();
        list
    };
    let id_of = |p: &Project, reference: &str| {
        p.devices.values().find(|d| d.tag.product == reference).unwrap().id
    };
    let mut engine = madake_core::Engine::new(p.clone());
    let (second, third) = (id_of(&p, "L2"), id_of(&p, "L3"));
    let tag = |id: madake_core::device::DeviceId, reference: &str| {
        let mut tag = p.devices[&id].tag.clone();
        tag.product = reference.into();
        madake_core::Command::UpdateDevice { id, tag: Some(tag), parts: None, description: None, attrs: None, tag_fixed: None }
    };
    for command in [tag(second, "L4"), tag(third, "L2"), tag(second, "L3")] {
        engine.execute(command).unwrap();
    }
    for reference in ["K1", "K2"] {
        let id = id_of(&p, reference);
        engine
            .execute(madake_core::Command::UpdateDevice { id, tag: None, parts: None, description: None, attrs: None, tag_fixed: Some(true) })
            .unwrap();
    }
    engine
        .execute(madake_core::Command::RenumberDevices { scope: Default::default(), start: 1, overrides: Default::default() })
        .unwrap();
    assert_eq!(devices(engine.project()), devices(&p));
}

/// Circuit 6: the instantaneous contact follows the switch at once; the changeover contact moves only when the time has
/// elapsed (simulated by operating the timer), and both lamps of the contact are off while the switch is open.
/// 回路6は、瞬時接点がすぐに閉じ、限時接点のc接点は時間が経過したとき (タイマの操作で表す) に切り替わる。
/// スイッチが開いている間は、c接点の2つの表示灯は両方とも消灯する。
#[test]
fn on_delay_timer_changes_over_after_the_time() {
    let p = build("06-timer-flicker");
    assert_only_warnings(&p, intended_warnings("06-timer-flicker"));
    assert_eq!(
        nets(&p),
        [
            "1 1:F1.2 1:PS1.1",
            "2 1:K1.15 1:K1.A1 1:SW1.2",
            "3 1:K1.18 1:L2.1",
            "4 1:K1.16 1:L3.1",
            "5 1:K1.2 1:L1.1",
            "6 1:K2.1 1:K2.1 1:K3.1 1:SW2.2",
            "7 1:K2.A1 1:K3.2",
            "8 1:K2.2 1:K3.A1",
            "9 1:K2.2 1:L4.1",
            "N24 1:K1.A2 1:K2.A2 1:K3.A2 1:L1.2 1:L2.2 1:L3.2 1:L4.2 1:PS1.2",
            "P24 1:F1.1 1:K1.1 1:SW1.1 1:SW2.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "F1:1 SW2:1 P24 赤 0.75",
            "F1:2 PS1:1 1 赤 0.75",
            "K1:13 SW1:1 P24 赤 0.75",
            "K1:13 SW2:1 P24 赤 0.75",
            "K1:14 L1:1 5 赤 0.75",
            "K1:15 K1:A1 2 赤 0.75",
            "K1:16 L3:1 4 赤 0.75",
            "K1:18 L2:1 3 赤 0.75",
            "K1:A1 SW1:2 2 赤 0.75",
            "K1:A2 L2:2 N24 青 0.75",
            "K2:17 K2:27 6 赤 0.75",
            "K2:18 K3:A1 8 赤 0.75",
            "K2:27 K3:15 6 赤 0.75",
            "K2:28 L4:1 9 赤 0.75",
            "K2:A1 K3:16 7 赤 0.75",
            "K2:A2 K3:A2 N24 青 0.75",
            "K2:A2 L1:2 N24 青 0.75",
            "K3:15 SW2:2 6 赤 0.75",
            "K3:A2 L4:2 N24 青 0.75",
            "L1:2 L3:2 N24 青 0.75",
            "L2:2 L3:2 N24 青 0.75",
            "L4:2 PS1:2 N24 青 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "F1 / SAMPLE-FU1A / ヒューズ / 1",
            "K1, K2, K3 / SAMPLE-TM-24 / タイマコイル(限時動作) / 3",
            "L1, L2, L3, L4 / SAMPLE-PL-24 / ランプ / 4",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
            "SW1, SW2 / SAMPLE-SW / スイッチ / 2",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    let st = |k1: bool, l1: bool, l2: bool, l3: bool| {
        state(&[("K1", k1), ("K2", false), ("K3", false), ("L1", l1), ("L2", l2), ("L3", l3), ("L4", false)])
    };
    assert_eq!(energized(&p, None), st(false, false, false, false));
    assert_eq!(energized(&p, Some("SW1を閉じる (経過前)")), st(true, true, false, true));
    assert_eq!(energized(&p, Some("SW1を閉じて時間が経過")), st(true, true, true, false));
}

/// Circuit 6: the flicker is shown step by step. K2 times while K3 is released; its contacts energize K3 and the lamp;
/// K3 then releases K2.
/// 回路6のフリッカは、段階ごとに確認する。K3が復帰している間はK2が時間を計り、K2の接点がK3と表示灯を動作させ、
/// K3が動作するとK2が復帰する。
#[test]
fn flicker_runs_through_its_three_steps() {
    let p = build("06-timer-flicker");
    let on = |case| {
        let all = energized(&p, Some(case));
        (all["K2"], all["K3"], all["L4"])
    };
    assert_eq!(on("フリッカ1 (開始直後)"), (true, false, false));
    assert_eq!(on("フリッカ2 (K2が動作)"), (true, true, true));
    assert_eq!(on("フリッカ3 (K3が動作)"), (false, true, true));
}

/// Circuit 7: the start runs the motor in star, the elapsed time (simulated by operating the timer) changes it to delta,
/// and the stop button or the thermal relay releases every contactor.
/// 回路7は、始動するとスターで運転し、時間の経過 (タイマの操作で表す) でデルタに切り替わる。
/// 停止ボタンかサーマルリレーは、全ての電磁接触器を復帰させる。
#[test]
fn star_delta_start() {
    let p = build("07-star-delta");
    assert_only_warnings(&p, intended_warnings("07-star-delta"));
    assert_eq!(
        nets(&p),
        [
            "1 1:CB1.1 1:G1.L1",
            "10 1:K1.1 1:PB1.2 1:PB2.1",
            "11 1:K1.2 1:K1.A1 1:K4.1 1:K4.1 1:K4.A1 1:PB2.2",
            "12 1:F1.1 1:K1.2",
            "13 1:F1.3 1:K1.4",
            "14 1:F1.5 1:K1.6",
            "15 1:F1.2 1:K2.1 1:M1.U1",
            "16 1:F1.4 1:K2.3 1:M1.V1",
            "17 1:F1.6 1:K2.5 1:M1.W1",
            "18 1:K2.1 1:K4.2",
            "19 1:K2.2 1:K3.A1",
            "2 1:CB1.3 1:G1.L2",
            "20 1:K2.2 1:K3.1 1:M1.W2",
            "21 1:K2.4 1:K3.3 1:M1.U2",
            "22 1:K2.6 1:K3.5 1:M1.V2",
            "23 1:K3.1 1:K4.2",
            "24 1:K2.A1 1:K3.2",
            "25 1:F1.98 1:L1.1",
            "26 1:K3.2 1:K3.4 1:K3.6",
            "3 1:CB1.5 1:G1.L3",
            "4 1:G1.PE 1:PE1.1",
            "5 1:F2.2 1:PS1.1",
            "6 1:CB1.2 1:K1.1",
            "7 1:CB1.4 1:K1.3",
            "8 1:CB1.6 1:K1.5",
            "9 1:F1.96 1:PB1.1",
            "N24 1:K1.A2 1:K2.A2 1:K3.A2 1:K4.A2 1:L1.2 1:PS1.2",
            "P24 1:F1.95 1:F1.97 1:F2.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "CB1:1 G1:L1 1 黒 5.5",
            "CB1:2 K1:1 6 黒 5.5",
            "CB1:3 G1:L2 2 黒 5.5",
            "CB1:4 K1:3 7 黒 5.5",
            "CB1:5 G1:L3 3 黒 5.5",
            "CB1:6 K1:5 8 黒 5.5",
            "F1:1 K1:2 12 黒 5.5",
            "F1:2 M1:U1 15 黒 5.5",
            "F1:3 K1:4 13 黒 5.5",
            "F1:4 M1:V1 16 黒 5.5",
            "F1:5 K1:6 14 黒 5.5",
            "F1:6 M1:W1 17 黒 5.5",
            "F1:95 F1:97 P24 赤 0.75",
            "F1:96 PB1:1 9 赤 0.75",
            "F1:97 F2:1 P24 赤 0.75",
            "F1:98 L1:1 25 赤 0.75",
            "F2:2 PS1:1 5 赤 0.75",
            "G1:PE PE1:1 4 緑 5.5",
            "K1:13 PB2:1 10 赤 0.75",
            "K1:14 K4:A1 11 赤 0.75",
            "K1:A1 K4:17 11 赤 0.75",
            "K1:A1 PB2:2 11 赤 0.75",
            "K1:A2 K4:A2 N24 青 0.75",
            "K2:1 F1:2 15 黒 5.5",
            "K2:2 K3:1 20 黒 5.5",
            "K2:21 K4:16 18 赤 0.75",
            "K2:22 K3:A1 19 赤 0.75",
            "K2:3 F1:4 16 黒 5.5",
            "K2:4 K3:3 21 黒 5.5",
            "K2:5 F1:6 17 黒 5.5",
            "K2:6 K3:5 22 黒 5.5",
            "K2:A1 K3:22 24 赤 0.75",
            "K2:A2 K3:A2 N24 青 0.75",
            "K2:A2 L1:2 N24 青 0.75",
            "K3:1 M1:W2 20 黒 5.5",
            "K3:2 K3:6 26 黒 5.5",
            "K3:21 K4:18 23 赤 0.75",
            "K3:3 M1:U2 21 黒 5.5",
            "K3:4 K3:6 26 黒 5.5",
            "K3:5 M1:V2 22 黒 5.5",
            "K3:A2 K4:A2 N24 青 0.75",
            "K4:15 K4:17 11 赤 0.75",
            "K4:15 K4:A1 11 赤 0.75",
            "L1:2 PS1:2 N24 青 0.75",
            "PB1:2 PB2:1 10 赤 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "CB1 / SAMPLE-CB3P / 配線用遮断器(3極) / 1",
            "F1 / SAMPLE-THR / サーマルリレー ヒータ(3極) / 1",
            "F2 / SAMPLE-FU1A / ヒューズ / 1",
            "G1 / SAMPLE-AC200 / 三相交流電源 / 1",
            "K1, K2, K3 / SAMPLE-MC-24 / 電磁接触器 主接点(3極) / 3",
            "K4 / SAMPLE-TM-24 / タイマコイル(限時動作) / 1",
            "L1 / SAMPLE-PL-24 / ランプ / 1",
            "M1 / SAMPLE-MT550 / 三相電動機(6端子) / 1",
            "PB1 / SAMPLE-PB-B / 押しボタン(b接点) / 1",
            "PB2 / SAMPLE-PB-A / 押しボタン(a接点) / 1",
            "PE1 /  / 保護接地 / 1",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
    let st = |k1: bool, k2: bool, k3: bool, k4: bool, l1: bool| state(&[("K1", k1), ("K2", k2), ("K3", k3), ("K4", k4), ("L1", l1)]);
    let off = st(false, false, false, false, false);
    assert_eq!(energized(&p, None), off);
    assert_eq!(energized(&p, Some("始動直後 (PB2を押す)")), st(true, false, true, true, false));
    assert_eq!(energized(&p, Some("スター運転中")), st(true, false, true, true, false));
    assert_eq!(energized(&p, Some("時間が経過 (デルタ運転)")), st(true, true, false, true, false));
    assert_eq!(energized(&p, Some("デルタ運転中にPB1を押す")), off);
    assert_eq!(energized(&p, Some("過負荷で停止")), st(false, false, false, false, true));
}

/// Circuit 7: whatever is operated, the star and the delta contactor are never energized together.
/// 回路7は、何を操作しても、スターとデルタの電磁接触器が同時には動作しない。
#[test]
fn star_and_delta_never_close_together() {
    let p = build("07-star-delta");
    let operable = ["PB1", "PB2", "F1", "K1", "K2", "K3", "K4"];
    for bits in 0..128u8 {
        let operated: Vec<&str> = (0..7).filter(|i| bits & (1 << i) != 0).map(|i| operable[i]).collect();
        let on = energized_with(&p, &operated);
        assert!(!(on["K2"] && on["K3"]), "{operated:?}");
    }
}

/// Circuit 7: the motor is connected U1-W2, V1-U2 and W1-V2 in delta, the star contactor joins U2, V2 and W2, and the
/// thermal relay is ahead of both the motor and the delta contactor.
/// 回路7の電動機は、デルタではU1-W2、V1-U2、W1-V2を接続し、スターの接触器はU2、V2、W2を1点に短絡する。
/// サーマルリレーは、電動機とデルタの接触器の両方より電源側にある。
#[test]
fn star_delta_main_circuit_connections() {
    let p = build("07-star-delta");
    let all = nets(&p);
    let same = |a: &str, b: &str| all.iter().any(|n| n.split_whitespace().any(|t| t == a) && n.split_whitespace().any(|t| t == b));
    // デルタの接触器の極は、入力側 (U1の相など) と出力側 (W2など) が対になる
    for (supply, pole_in, pole_out, winding_end) in
        [("1:M1.U1", "1:K2.1", "1:K2.2", "1:M1.W2"), ("1:M1.V1", "1:K2.3", "1:K2.4", "1:M1.U2"), ("1:M1.W1", "1:K2.5", "1:K2.6", "1:M1.V2")]
    {
        assert!(same(supply, pole_in), "{supply}");
        assert!(same(pole_out, winding_end), "{winding_end}");
    }
    for (pole, end) in [("1:K3.1", "1:M1.W2"), ("1:K3.3", "1:M1.U2"), ("1:K3.5", "1:M1.V2")] {
        assert!(same(pole, end), "{end}");
    }
    assert!(all.iter().any(|n| n.ends_with("1:K3.2 1:K3.4 1:K3.6")), "{all:?}");
    for (heater, motor) in [("1:F1.2", "1:M1.U1"), ("1:F1.4", "1:M1.V1"), ("1:F1.6", "1:M1.W1")] {
        assert!(same(heater, motor), "{motor}");
    }
}

/// Circuit 7: the wire list follows the connection order of the nets after the thermal relay. Without the order, the
/// drawing puts the motor in the middle; returning to the drawing order brings that list back.
/// 回路7のFrom-To電線リストは、サーマルリレーの後のネットに指定した接続順に従う。指定を解除すると、図面の順
/// (電動機が中央) の一覧になる。
#[test]
fn star_delta_wire_list_follows_the_connection_order() {
    let p = build("07-star-delta");
    let has = |p: &Project, row: &str| wires(p).iter().any(|w| w.starts_with(row));
    assert!(has(&p, "K2:1 F1:2 15 "));
    assert!(has(&p, "F1:2 M1:U1 15 "));
    let mut engine = madake_core::Engine::new(p.clone());
    for sequence in p.net_sequences.clone() {
        engine.execute(madake_core::Command::RemoveNetSequence { ends: sequence.ends.clone() }).unwrap();
    }
    assert!(has(engine.project(), "K2:1 M1:U1 15 "));
    assert!(!has(engine.project(), "K2:1 F1:2 15 "));
    for _ in 0..p.net_sequences.len() {
        engine.undo().unwrap();
    }
    assert!(has(engine.project(), "K2:1 F1:2 15 "));
}

/// Circuit 9: each input goes from the plus bus through its device to the PLC point, each output goes from the plus bus
/// through its load to the PLC point, and no spare point is wired to a bus.
/// 回路9は、入力が母線P24から機器を通ってPLCの点へ、出力が母線P24から負荷を通ってPLCの点へ接続する。
/// 予備の点は母線に接続しない。
#[test]
fn plc_inputs_and_outputs() {
    let p = build("09-plc-io");
    assert_only_warnings(&p, intended_warnings("09-plc-io"));
    assert_eq!(
        nets(&p),
        [
            "1 1:F1.2 1:PS1.1",
            "10 3:L1.2 3:PLC2.5",
            "11 3:L2.2 3:PLC2.7",
            "2 2:PB1.2 2:PLC1.1",
            "3 2:PB2.2 2:PLC1.3",
            "4 2:ES1.2 2:PLC1.5",
            "5 2:PLC1.7 2:SW1.2",
            "6 2:PLC1.9 2:PX1.4",
            "7 2:PLC1.12 2:PX2.4",
            "8 3:PLC2.1 3:SV1.2",
            "9 3:PLC2.3 3:SV2.2",
            "N24 1:PS1.2 2:PX1.3 2:PX2.3",
            "P24 1:F1.1 2:ES1.1 2:PB1.1 2:PB2.1 2:PX1.1 2:PX2.1 2:SW1.1 3:L1.1 3:L2.1 3:SV1.1 3:SV2.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "F1:1 SW1:1 P24 赤 0.75",
            "F1:2 PS1:1 1 赤 0.75",
            "PS1:2 PX1:3 N24 青 0.75",
            "ES1:1 PB2:1 P24 赤 0.75",
            "ES1:1 SW1:1 P24 赤 0.75",
            "ES1:2 PLC1:5 4 赤 0.75",
            "L2:1 PX2:1 P24 赤 0.75",
            "PB1:1 PB2:1 P24 赤 0.75",
            "PB1:1 PX1:1 P24 赤 0.75",
            "PB1:2 PLC1:1 2 赤 0.75",
            "PB2:2 PLC1:3 3 赤 0.75",
            "PLC1:12 PX2:4 7 赤 0.75",
            "PLC1:7 SW1:2 5 赤 0.75",
            "PLC1:9 PX1:4 6 赤 0.75",
            "PX1:1 PX2:1 P24 赤 0.75",
            "PX1:3 PX2:3 N24 青 0.75",
            "L1:1 L2:1 P24 赤 0.75",
            "L1:1 SV2:1 P24 赤 0.75",
            "L1:2 PLC2:5 10 赤 0.75",
            "L2:2 PLC2:7 11 赤 0.75",
            "PLC2:1 SV1:2 8 赤 0.75",
            "PLC2:3 SV2:2 9 赤 0.75",
            "SV1:1 SV2:1 P24 赤 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "ES1 / SAMPLE-ES-B / 非常停止(きのこ形) / 1",
            "F1 / SAMPLE-FU2A / ヒューズ / 1",
            "L1, L2 / SAMPLE-PL-24 / ランプ / 2",
            "PB1 / SAMPLE-PB-A / 押しボタン(a接点) / 1",
            "PB2 / SAMPLE-PB-B / 押しボタン(b接点) / 1",
            "PLC1 / MDK-PLC-DI16-MITSUBISHI / PLC入力モジュール(16点) / 1",
            "PLC2 / MDK-PLC-DO16-MITSUBISHI / PLC出力モジュール(16点) / 1",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
            "PX1, PX2 / SAMPLE-PX-PNP / 近接スイッチ(直流3線式 PNP) / 2",
            "SV1, SV2 / SAMPLE-SV-24 / 電磁弁(ソレノイドコイル) / 2",
            "SW1 / SAMPLE-SW / スイッチ / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
}

/// Circuit 9: the assignment table of the drawing is the table of the two CSV files next to it, and it shows the device
/// connected to each used point.
/// 回路9の割付表は、図面の隣の2つのCSVの内容と同じで、使っている点には接続した機器が表示される。
#[test]
fn plc_assignment_table_matches_the_csv_files() {
    let p = build("09-plc-io");
    for module in ["PLC1", "PLC2"] {
        let path = samples::default_dir().join(format!("09-plc-io-{module}.csv"));
        let csv = std::fs::read_to_string(&path).unwrap();
        assert_eq!(madake_core::plc::assignments_csv(&p, module), csv, "{module}");
    }
    let used = |module: &str| -> Vec<String> {
        madake_core::plc::plc_points(&p, module)
            .into_iter()
            .filter(|point| !point.target.is_empty())
            .map(|point| format!("{} {} {}", point.address, point.signal_name, point.target))
            .collect()
    };
    assert_eq!(
        used("PLC1"),
        [
            "X0 起動押しボタン PB1:2",
            "X2 停止押しボタン PB2:2",
            "X4 非常停止 ES1:2",
            "X6 自動運転 SW1:2",
            "X10 ワーク検出 PX1:4",
            "X13 シリンダ前進端 PX2:4",
        ]
    );
    assert_eq!(
        used("PLC2"),
        ["Y0 シリンダ前進 SV1:2", "Y2 シリンダ後退 SV2:2", "Y4 運転表示 L1:2", "Y6 異常表示 L2:2"]
    );
}

/// Circuit 10: the netlist, the wire list and the parts list of the conveyor panel, with a 24V control supply.
/// 回路10は、コンベヤ制御盤の接続、電線一覧、部品表が想定のとおりで、制御電源はDC24Vである。
#[test]
fn conveyor_panel_connections() {
    let p = build("10-conveyor-panel");
    assert_only_warnings(&p, intended_warnings("10-conveyor-panel"));
    assert_eq!(
        nets(&p),
        [
            "1 1:CB1.1 1:G1.L1",
            "10 1:F1.5 1:K1.6",
            "11 1:F1.2 1:M1.U 1:X1.1",
            "12 1:F1.4 1:M1.V 1:X1.2",
            "13 1:F1.6 1:M1.W 1:X1.3",
            "14 2:CB2.4 2:X2.1",
            "15 2:CB2.2 2:X2.2",
            "16 2:F2.2 2:PS1.1",
            "17 3:ES1.2 3:K2.1 3:PB1.1",
            "18 3:K2.2 3:K2.A1 3:PB1.2",
            "19 3:F1.95 3:K2.2",
            "1L1 1:CB1.2 1:K1.1 2:CB2.3",
            "1L3 1:CB1.6 1:K1.5 2:CB2.1",
            "2 1:CB1.3 1:G1.L2",
            "20 3:F1.96 3:PB2.1",
            "21 3:K1.1 3:PB2.2 3:PB3.1",
            "22 3:K1.2 3:K1.A1 3:PB3.2",
            "23 3:K2.2 3:L1.1",
            "24 3:K1.2 3:L2.1",
            "25 3:F1.98 3:L3.1",
            "26 4:K2.2 4:PLC1.1",
            "27 4:K1.2 4:PLC1.3",
            "28 4:PLC1.5 4:PX1.4",
            "29 5:PLC2.1 5:SV1.2",
            "3 1:CB1.5 1:G1.L3",
            "30 5:L4.2 5:PLC2.3",
            "4 1:G1.PE 1:PE1.1 1:PE2.1 1:X1.4",
            "6 1:CB1.4 1:K1.3",
            "8 1:F1.1 1:K1.2",
            "9 1:F1.3 1:K1.4",
            "N24 2:PS1.2 3:K1.A2 3:K2.A2 3:L1.2 3:L2.2 3:L3.2 4:PX1.3",
            "P24 2:F2.1 3:ES1.1 3:F1.97 3:K1.1 3:K2.1 3:K2.1 4:K1.1 4:K2.1 4:PX1.1 5:L4.1 5:SV1.1",
        ]
    );
    assert_eq!(
        wires(&p),
        [
            "CB1:1 G1:L1 1 黒 2",
            "CB1:2 K1:1 5 黒 2",
            "CB1:3 G1:L2 2 黒 2",
            "CB1:4 K1:3 6 黒 2",
            "CB1:5 G1:L3 3 黒 2",
            "CB1:6 K1:5 7 黒 2",
            "CB2:1 K1:5 7 黒 2",
            "CB2:3 K1:1 5 黒 2",
            "F1:1 K1:2 8 黒 2",
            "F1:2 X1:1 11 黒 2",
            "F1:3 K1:4 9 黒 2",
            "F1:4 X1:2 12 黒 2",
            "F1:5 K1:6 10 黒 2",
            "F1:6 X1:3 13 黒 2",
            "G1:PE X1:4 4 緑 2",
            "M1:U X1:1 11 黒 2",
            "M1:V X1:2 12 黒 2",
            "M1:W X1:3 13 黒 2",
            "PE1:1 X1:4 4 緑 2",
            "PE2:1 X1:4 4 緑 2",
            "CB2:2 X2:2 15 黒 2",
            "CB2:4 X2:1 14 黒 2",
            "F1:97 F2:1 P24 赤 0.75",
            "F2:2 PS1:1 16 赤 0.75",
            "L3:2 PS1:2 N24 青 0.75",
            "ES1:1 K1:33 P24 赤 0.75",
            "ES1:1 K2:23 P24 赤 0.75",
            "ES1:2 PB1:1 17 赤 0.75",
            "F1:95 K2:24 19 赤 0.75",
            "F1:96 PB2:1 20 赤 0.75",
            "F1:97 K1:23 P24 赤 0.75",
            "F1:98 L3:1 25 赤 0.75",
            "K1:13 PB3:1 21 赤 0.75",
            "K1:14 K1:A1 22 赤 0.75",
            "K1:23 K2:33 P24 赤 0.75",
            "K1:24 L2:1 24 赤 0.75",
            "K1:A1 PB3:2 22 赤 0.75",
            "K1:A2 K2:A2 N24 青 0.75",
            "K1:A2 L1:2 N24 青 0.75",
            "K2:13 PB1:1 17 赤 0.75",
            "K2:14 K2:A1 18 赤 0.75",
            "K2:23 K2:33 P24 赤 0.75",
            "K2:34 L1:1 23 赤 0.75",
            "K2:A1 PB1:2 18 赤 0.75",
            "K2:A2 PX1:3 N24 青 0.75",
            "L1:2 L2:2 N24 青 0.75",
            "L2:2 L3:2 N24 青 0.75",
            "PB2:2 PB3:1 21 赤 0.75",
            "K1:33 K2:43 P24 赤 0.75",
            "K1:34 PLC1:3 27 赤 0.75",
            "K2:43 PX1:1 P24 赤 0.75",
            "K2:44 PLC1:1 26 赤 0.75",
            "L4:1 PX1:1 P24 赤 0.75",
            "PLC1:5 PX1:4 28 赤 0.75",
            "L4:1 SV1:1 P24 赤 0.75",
            "L4:2 PLC2:3 30 赤 0.75",
            "PLC2:1 SV1:2 29 赤 0.75",
        ]
    );
    assert_eq!(
        bom(&p),
        [
            "CB1 / SAMPLE-CB3P / 配線用遮断器(3極) / 1",
            "CB2 / SAMPLE-CB2P / 配線用遮断器(2極) / 1",
            "ES1 / SAMPLE-ES-B / 非常停止(きのこ形) / 1",
            "F1 / SAMPLE-THR / サーマルリレー ヒータ(3極) / 1",
            "F2 / SAMPLE-FU2A / ヒューズ / 1",
            "G1 / SAMPLE-AC200 / 三相交流電源 / 1",
            "K1 / SAMPLE-MC-24 / 電磁接触器 主接点(3極) / 1",
            "K2 / SAMPLE-RY-24 / リレーコイル / 1",
            "L1, L2, L3, L4 / SAMPLE-PL-24 / ランプ / 4",
            "M1 / SAMPLE-MT075 / 三相電動機 / 1",
            "PB1, PB3 / SAMPLE-PB-A / 押しボタン(a接点) / 2",
            "PB2 / SAMPLE-PB-B / 押しボタン(b接点) / 1",
            "PE1, PE2 /  / 保護接地 / 2",
            "PLC1 / MDK-PLC-DI16-MITSUBISHI / PLC入力モジュール(16点) / 1",
            "PLC2 / MDK-PLC-DO16-MITSUBISHI / PLC出力モジュール(16点) / 1",
            "PS1 / SAMPLE-PS24 / 直流電源 / 1",
            "PX1 / SAMPLE-PX-PNP / 近接スイッチ(直流3線式 PNP) / 1",
            "SV1 / SAMPLE-SV-24 / 電磁弁(ソレノイドコイル) / 1",
            "X1 / SAMPLE-TB-4P / 端子台(4極) / 1",
            "X2 / SAMPLE-TB-2P / 端子台(2極) / 1",
            "W1 / SAMPLE-CV4C / ケーブル / 1",
        ]
    );
    assert_eq!(rail_volts(&p), dc24());
}

/// Circuit 10: the control supply is taken after the main breaker. The only way from the power source to the input of
/// the DC power supply goes through a pole of CB1 and then a pole of CB2, so switching CB1 off removes the supply.
/// 回路10の制御電源は、主回路の遮断器CB1の2次側から取り出す。電源から直流電源装置の入力までの経路は、CB1の極と
/// CB2の極を必ず通るので、CB1を切ると制御電源の入力も切れる。
#[test]
fn conveyor_control_supply_is_taken_after_the_main_breaker() {
    let p = build("10-conveyor-panel");
    let all = nets(&p);
    let net_of = |pin: &str| all.iter().find(|n| n.split_whitespace().any(|t| t == pin)).unwrap_or_else(|| panic!("{pin}"));
    for (source, cb1_in, cb1_out, cb2_in, cb2_out, input) in [
        ("1:G1.L1", "1:CB1.1", "1:CB1.2", "2:CB2.3", "2:CB2.4", "2:X2.1"),
        ("1:G1.L3", "1:CB1.5", "1:CB1.6", "2:CB2.1", "2:CB2.2", "2:X2.2"),
    ] {
        assert_eq!(net_of(source), net_of(cb1_in));
        assert_eq!(net_of(cb1_out), net_of(cb2_in));
        assert_eq!(net_of(cb2_out), net_of(input));
        assert_ne!(net_of(source), net_of(cb1_out));
        assert_ne!(net_of(cb1_out), net_of(input));
    }
    // 交流の電源はG1だけ
    let sources: Vec<&str> = p
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| match e {
            Entity::Symbol(s) if ["ac_source", "ac3_source"].contains(&s.symbol_id.as_str()) => Some(s.reference.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(sources, ["G1"]);
}

/// Circuit 10: start works only after reset, the conveyor holds itself, and stop, emergency stop and overload stop it.
/// 回路10は、リセットの後だけ起動でき、運転を自己保持して、停止、非常停止、過負荷で停止する。
#[test]
fn conveyor_starts_only_after_reset_and_stops() {
    let p = build("10-conveyor-panel");
    let lamps = |k2: bool, k1: bool, run: bool, ready: bool, trip: bool| {
        state(&[("K1", k1), ("K2", k2), ("L1", ready), ("L2", run), ("L3", trip), ("L4", false)])
    };
    assert_eq!(energized(&p, None), lamps(false, false, false, false, false));
    // リセットの前は起動できない
    assert_eq!(energized_with(&p, &["PB3"]), lamps(false, false, false, false, false));
    assert_eq!(energized(&p, Some("リセットを押す")), lamps(true, false, false, true, false));
    assert_eq!(energized(&p, Some("運転準備中に起動を押す")), lamps(true, true, true, true, false));
    assert_eq!(energized(&p, Some("運転中")), lamps(true, true, true, true, false));
    // 停止ボタンを押すと、K1の接点を操作した状態でもコイルは通電しない
    assert_eq!(energized(&p, Some("停止を押す")), lamps(true, false, true, true, false));
    assert_eq!(energized(&p, Some("非常停止")), lamps(false, false, false, false, false));
    assert_eq!(energized(&p, Some("過負荷")), lamps(true, false, true, true, true));
}

/// Circuit 10: the assignment table equals the two CSV files and shows what is connected to each used point.
/// 回路10の割付表は、2つのCSVの内容と同じで、使っている点には接続した機器が表示される。
#[test]
fn conveyor_assignment_table_matches_the_csv_files() {
    let p = build("10-conveyor-panel");
    let mut used = Vec::new();
    for module in ["PLC1", "PLC2"] {
        let path = samples::default_dir().join(format!("10-conveyor-panel-{module}.csv"));
        let csv = std::fs::read_to_string(&path).unwrap();
        assert_eq!(madake_core::plc::assignments_csv(&p, module), csv, "{module}");
        used.extend(
            madake_core::plc::plc_points(&p, module)
                .into_iter()
                .filter(|point| !point.target.is_empty())
                .map(|point| format!("{} {} {}", point.address, point.signal_name, point.target)),
        );
    }
    assert_eq!(
        used,
        [
            "X0 運転準備 K2:44",
            "X2 コンベヤ運転中 K1:34",
            "X4 ワーク検出 PX1:4",
            "Y0 ストッパ下降 SV1:2",
            "Y2 ワーク到着表示 L4:2",
        ]
    );
}

/// Circuit 10: every part of the panel and the door is on the layout sheet, no footprints overlap, and only the field
/// devices are left unplaced.
/// 回路10は、盤と扉の部品がすべて盤レイアウトにあり、外形は重ならず、未配置は現場の機器だけである。
#[test]
fn conveyor_panel_layout_holds_every_panel_part() {
    let p = build("10-conveyor-panel");
    let unplaced: Vec<String> = madake_core::panel::unplaced_components(&p, &Default::default())
        .into_iter()
        .map(|c| c.reference)
        .collect();
    assert_eq!(unplaced, ["G1", "M1", "PE1", "PE2", "PX1", "SV1"]);
    let panel: Vec<String> = madake_core::panel::panel_diagnostics(&p)
        .into_iter()
        .filter(|d| d.severity != madake_core::verify::Severity::Info)
        .map(|d| d.message.to_string())
        .collect();
    assert_eq!(panel, [""; 0]);
}

/// Circuit 10: on the layout sheet every part number fits inside its outline, and every balloon stays clear of the
/// ducts, of the other parts and of the other balloons, inside the mounting plate.
/// 回路10の盤レイアウトは、型番が部品の外形に収まる。バルーンは、ダクト、ほかの部品、ほかのバルーンに重ならず、
/// 取付板の中にある。
#[test]
fn conveyor_panel_layout_texts_and_balloons_do_not_overlap() {
    use madake_core::panel;
    let p = build("10-conveyor-panel");
    let sheet = p.sheets.iter().find(|s| s.is_panel()).unwrap();
    let k = sheet.scale_factor();
    let r = panel::BALLOON_R * k;
    let parts: Vec<_> = panel::footprints(sheet).collect();
    assert_eq!(parts.len(), 19);
    let plates: Vec<_> = sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::PanelOutline(o) => panel::plate_rect(o),
            _ => None,
        })
        .collect();
    let centers: Vec<_> = parts.iter().map(|f| panel::balloon_scaled(f, k).unwrap().center).collect();
    for (i, (part, c)) in parts.iter().zip(&centers).enumerate() {
        let name = &part.reference;
        // 型番の文字は用紙上で高さ2mm。英数字の幅は、広く見て高さの0.65倍とする
        let text = part.part_no.chars().count() as f64 * 2.0 * 0.65 * k;
        assert!(text <= panel::footprint_size(part).0, "{name}: {text}");
        let clear = |min: madake_core::Point, max: madake_core::Point| {
            c.x + r <= min.x || c.x - r >= max.x || c.y + r <= min.y || c.y - r >= max.y
        };
        for d in panel::ducts(sheet) {
            assert!(clear(d.at, madake_core::Point::new(d.at.x + d.w, d.at.y + d.h)), "{name}: duct");
        }
        for (j, other) in parts.iter().enumerate().filter(|&(j, _)| j != i) {
            let (min, max) = panel::footprint_rect(other);
            assert!(clear(min, max), "{name}: {}", other.reference);
            assert!(c.distance_to(&centers[j]) >= 2.0 * r, "{name}: {}", other.reference);
        }
        let inside = |(min, max): &(madake_core::Point, madake_core::Point)| {
            c.x - r >= min.x && c.x + r <= max.x && c.y - r >= min.y && c.y + r <= max.y
        };
        assert!(plates.iter().any(inside), "{name}: outside the plate");
    }
}
