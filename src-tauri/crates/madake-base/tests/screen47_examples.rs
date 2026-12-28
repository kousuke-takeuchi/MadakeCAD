//! 画面47の使用例5件。承認した図面の座標どおりに置き、直流の回路計算の結果を画面の表と照合する。
//! ngspiceが無い環境では、計算の確認を省く。
//! 環境変数 `SCREEN47_SVG_DIR` を指定すると、5件の図面をSVGで書き出す (目で確認するため)。

use madake_base::model::{Entity, Project, Sheet};
use madake_base::sim::{SimOpResult, SimOptions};
use madake_base::{Command, Engine};
use serde_json::{json, Value};
use uuid::Uuid;

struct Drawing {
    engine: Engine,
}

impl Drawing {
    fn new(name: &str) -> Self {
        Self { engine: Engine::new(Project::new(name)) }
    }

    fn add(&mut self, entity: Value) {
        let sheet_id = self.engine.project().sheets[0].id;
        let entity: Entity = serde_json::from_value(entity).unwrap();
        self.engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
    }

    fn symbol(&mut self, symbol_id: &str, reference: &str, x: f64, y: f64) {
        self.symbol_with(symbol_id, reference, x, y, 0, json!({}), "");
    }

    #[allow(clippy::too_many_arguments)]
    fn symbol_with(&mut self, symbol_id: &str, reference: &str, x: f64, y: f64, rotation: u16, attrs: Value, value: &str) {
        self.add(json!({"kind": "symbol", "id": Uuid::new_v4(), "symbol_id": symbol_id, "at": {"x": x, "y": y},
            "rotation": rotation, "reference": reference, "value": value, "attrs": attrs}));
    }

    /// 配線。`paths`は画面の図と同じ「x,y x,y;x,y x,y」の書き方。
    fn wires(&mut self, paths: &str) {
        self.wires_sized(paths, 0.75);
    }

    fn wires_sized(&mut self, paths: &str, sq: f64) {
        for path in paths.split(';') {
            let points: Vec<Value> = path
                .split_whitespace()
                .map(|p| {
                    let (x, y) = p.split_once(',').unwrap();
                    json!({"x": x.parse::<f64>().unwrap(), "y": y.parse::<f64>().unwrap()})
                })
                .collect();
            self.add(json!({"kind": "wire", "id": Uuid::new_v4(), "points": points, "sq": sq}));
        }
    }

    /// 主回路の配線。5mm間隔で並ぶので、太さの注記が重ならないように太さを書かない。
    fn main_wires(&mut self, paths: &str) {
        self.wires_sized(paths, 0.0);
    }

    /// 主回路の縦向きの機器。参照記号を配線の左に置く。
    fn main_symbol(&mut self, symbol_id: &str, reference: &str, x: f64, y: f64) {
        let layout = json!({"ref": {"x": -10.0, "y": 1.0, "anchor": "end"}}).to_string();
        self.symbol_with(symbol_id, reference, x, y, 0, json!({"caption_layout": layout}), "");
    }

    fn label(&mut self, name: &str, x: f64, y: f64) {
        self.add(json!({"kind": "net_label", "id": Uuid::new_v4(), "name": name, "at": {"x": x, "y": y}}));
    }

    fn lamp(&mut self, reference: &str, x: f64, y: f64) {
        self.symbol_with("lamp", reference, x, y, 0, json!({"current_a": "0.02"}), "");
    }

    /// P24を左、N24を右の母線にした直流24Vの電源。上の端 (y=5) に置く。
    fn source(&mut self, left: f64, right: f64) {
        self.symbol_with("battery", "BT1", 57.5, 5.0, 0, json!({}), "DC24V");
        self.wires(&format!("{left},5 50,5;65,5 {right},5"));
    }

    /// 画面の図の丸印と同じく、配線の途中で終わる配線に接続点を置く。
    fn junctions(&mut self) {
        let wires: Vec<Vec<(f64, f64)>> = self
            .sheet()
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Wire(w) => Some(w.points.iter().map(|p| (p.x, p.y)).collect()),
                _ => None,
            })
            .collect();
        let inside = |p: (f64, f64), a: (f64, f64), b: (f64, f64)| {
            let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
            let within = |v: f64, x: f64, y: f64| v >= x.min(y) && v <= x.max(y);
            cross.abs() < 1e-9 && within(p.0, a.0, b.0) && within(p.1, a.1, b.1) && p != a && p != b
        };
        let mut at: Vec<(f64, f64)> = Vec::new();
        for wire in &wires {
            for &end in [wire.first(), wire.last()].into_iter().flatten() {
                if wires.iter().any(|w| w.windows(2).any(|s| inside(end, s[0], s[1]))) && !at.contains(&end) {
                    at.push(end);
                }
            }
        }
        for (x, y) in at {
            self.add(json!({"kind": "junction", "id": Uuid::new_v4(), "at": {"x": x, "y": y}}));
        }
    }

    fn sheet(&self) -> &Sheet {
        &self.engine.project().sheets[0]
    }

    /// 目で確認するためのSVG。画面の座標は図枠にかかるので、30mmずらして書き出す (接点表を含む)。
    fn export(&self, name: &str) {
        let Ok(dir) = std::env::var("SCREEN47_SVG_DIR") else { return };
        let mut project = self.engine.project().clone();
        let shift = |p: &mut madake_base::geometry::Point| (p.x, p.y) = (p.x + 30.0, p.y + 30.0);
        for entity in project.sheets[0].entities.values_mut() {
            match entity {
                Entity::Symbol(s) => shift(&mut s.at),
                Entity::Wire(w) => w.points.iter_mut().for_each(shift),
                Entity::NetLabel(l) => shift(&mut l.at),
                Entity::Junction(j) => shift(&mut j.at),
                _ => {}
            }
        }
        let symbols = madake_base::symbol::sheet_symbol_defs(&project.sheets[0]);
        let svg = madake_base::svg::project_sheet_to_svg(&project, project.sheets[0].id, &symbols).unwrap();
        std::fs::write(format!("{dir}/{name}.svg"), svg).unwrap();
    }

    /// 参照記号`operated`を操作して解く。ngspiceが無ければNone。
    fn solve(&self, operated: &[&str]) -> Option<SimOpResult> {
        madake_base::ngspice::find_ngspice()?;
        let symbols = madake_base::symbol::sheet_symbol_defs(self.sheet());
        let opts = SimOptions { operated: operated.iter().map(|r| r.to_string()).collect(), ..Default::default() };
        Some(madake_base::sim::simulate_op_opts(self.sheet(), &symbols, &opts).unwrap())
    }
}

/// 参照記号の負荷 (ランプ、電磁弁、コイル) に電流が流れているか。同じ参照記号の接点の電流は数えない。
fn on(d: &Drawing, result: &SimOpResult, reference: &str) -> bool {
    result.components.iter().any(|c| {
        let load = d.sheet().entities.get(&c.entity_id).is_some_and(|e| {
            matches!(e, Entity::Symbol(s) if s.symbol_id == "lamp" || s.symbol_id == "solenoid_valve" || s.symbol_id.ends_with("_coil"))
        });
        load && c.reference == reference && c.amps.is_some_and(|a| a > 0.005)
    })
}

fn lamp_circuit() -> Drawing {
    let mut d = Drawing::new("timer lamp");
    d.source(10.0, 105.0);
    d.wires("10,5 10,77.5;105,5 105,77.5;10,17.5 30,17.5;45,17.5 72.5,17.5;87.5,17.5 105,17.5");
    d.wires("10,45 30,45;45,45 72.5,45;87.5,45 105,45;10,65 30,65;45,65 72.5,65;87.5,65 105,65");
    d.symbol("switch_spst", "SW1", 37.5, 17.5);
    d.symbol_with("timer_on_coil", "K1", 80.0, 17.5, 0, json!({}), "DC24V 1W");
    d.symbol("timer_on_contact_no", "K1", 37.5, 45.0);
    d.lamp("L1", 80.0, 45.0);
    d.symbol("timer_on_contact_nc", "K1", 37.5, 65.0);
    d.lamp("L2", 80.0, 65.0);
    d.label("P24", 12.5, 5.0);
    d.label("N24", 102.5, 5.0);
    d.junctions();
    d
}

/// The timer lamp circuit of screen 47 gives the table of the screen: the timed contacts switch only when the timer itself is operated, not when its coil gets voltage.
/// 画面47のタイマとランプの回路は、画面の表のとおりになります。限時接点は、コイルに電圧がかかっただけでは切り替わらず、タイマを操作すると切り替わります。
#[test]
fn the_timer_lamp_circuit() {
    let d = lamp_circuit();
    d.export("1-timer-lamp");
    let Some(r) = d.solve(&[]) else { return };
    assert_eq!((on(&d, &r, "K1"), on(&d, &r, "L1"), on(&d, &r, "L2")), (false, false, true), "{:?}", r.warnings);
    let r = d.solve(&["SW1"]).unwrap();
    assert_eq!((on(&d, &r, "K1"), on(&d, &r, "L1"), on(&d, &r, "L2")), (true, false, true), "{:?}", r.warnings);
    assert!(r.warnings.contains(&"K1: 限時接点は、設定時間の経過前の状態で計算しています".to_string()), "{:?}", r.warnings);
    assert!(!r.auto_operated.contains(&"K1".to_string()));
    let r = d.solve(&["SW1", "K1"]).unwrap();
    assert_eq!((on(&d, &r, "K1"), on(&d, &r, "L1"), on(&d, &r, "L2")), (true, true, false), "{:?}", r.warnings);
    assert!(r.warnings.iter().all(|w| !w.contains("経過前") && !w.contains("コイルに電圧")), "{:?}", r.warnings);
    // 電圧がない状態で操作すると、経過後として計算することを知らせる
    let r = d.solve(&["K1"]).unwrap();
    assert_eq!((on(&d, &r, "L1"), on(&d, &r, "L2")), (true, false));
    assert!(r.warnings.contains(&"K1: コイルに電圧がない状態で、設定時間の経過後として計算しています".to_string()), "{:?}", r.warnings);
}

/// The off-delay contacts follow the coil and stay switched when the timer is operated without voltage.
/// 限時復帰の接点はコイルに従います。電圧がない状態で操作すると、切り替わったままになります。
#[test]
fn an_off_delay_timer() {
    let mut d = Drawing::new("off delay");
    d.source(10.0, 105.0);
    d.wires("10,5 10,72.5;105,5 105,72.5;10,17.5 30,17.5;45,17.5 72.5,17.5;87.5,17.5 105,17.5");
    d.wires("10,40 30,40;45,40 72.5,40;87.5,40 105,40;10,60 30,60;45,60 72.5,60;87.5,60 105,60");
    d.symbol("switch_spst", "SW1", 37.5, 17.5);
    d.symbol_with("timer_off_coil", "K1", 80.0, 17.5, 0, json!({}), "DC24V 1W");
    d.symbol("timer_off_contact_no", "K1", 37.5, 40.0);
    d.lamp("L1", 80.0, 40.0);
    d.symbol("relay_contact_no", "K1", 37.5, 60.0);
    d.lamp("L2", 80.0, 60.0);
    d.junctions();
    let Some(r) = d.solve(&["SW1"]) else { return };
    assert_eq!((on(&d, &r, "L1"), on(&d, &r, "L2")), (true, true), "{:?}", r.warnings);
    let r = d.solve(&["K1"]).unwrap();
    // 限時接点だけが切り替わったままで、遅延のない接点はコイルに従う
    assert_eq!((on(&d, &r, "L1"), on(&d, &r, "L2")), (true, false), "{:?}", r.warnings);
    assert!(r.warnings.contains(&"K1: コイルに電圧がない状態で、設定時間の経過前として計算しています".to_string()), "{:?}", r.warnings);
}

/// A flicker circuit of two on-delay timers settles for every combination of operated timers.
/// 2つの限時動作タイマのフリッカ回路は、どの操作の組み合わせでも状態が定まります。
#[test]
fn a_flicker_circuit_settles() {
    let mut d = Drawing::new("flicker");
    d.source(10.0, 105.0);
    // K1はK2の限時b接点を通して入り、K2はK1の限時a接点を通して入る
    d.wires("10,5 10,72.5;105,5 105,72.5;10,17.5 30,17.5;45,17.5 72.5,17.5;87.5,17.5 105,17.5");
    d.wires("10,40 30,40;45,40 72.5,40;87.5,40 105,40;10,60 30,60;45,60 72.5,60;87.5,60 105,60");
    d.symbol("timer_on_contact_nc", "K2", 37.5, 17.5);
    d.symbol_with("timer_on_coil", "K1", 80.0, 17.5, 0, json!({}), "DC24V 1W");
    d.symbol("timer_on_contact_no", "K1", 37.5, 40.0);
    d.symbol_with("timer_on_coil", "K2", 80.0, 40.0, 0, json!({}), "DC24V 1W");
    d.symbol("timer_on_contact_no", "K1", 37.5, 60.0);
    d.lamp("L1", 80.0, 60.0);
    d.junctions();
    for operated in [&[][..], &["K1"], &["K2"], &["K1", "K2"]] {
        let Some(r) = d.solve(operated) else { return };
        assert!(r.findings.iter().all(|f| f.code != "sim.contacts_unstable"), "{operated:?}: {:?}", r.warnings);
        assert_eq!(on(&d, &r, "K1"), !operated.contains(&"K2"), "{operated:?}");
        assert_eq!(on(&d, &r, "K2"), operated.contains(&"K1"), "{operated:?}");
    }
}

fn starter() -> Drawing {
    let mut d = Drawing::new("starter");
    d.symbol_with("battery", "BT1", 62.5, 5.0, 0, json!({}), "DC24V");
    d.wires("10,5 55,5;70,5 115,5;10,5 10,80;115,5 115,80");
    d.wires("10,22.5 15,22.5;30,22.5 35,22.5;50,22.5 57.5,22.5;72.5,22.5 90,22.5;105,22.5 115,22.5");
    d.wires("52.5,22.5 52.5,40 57.5,40;72.5,40 77.5,40 77.5,22.5;10,65 15,65;30,65 90,65;105,65 115,65");
    d.symbol("thermal_overload_contact_nc", "F1", 22.5, 22.5);
    d.symbol("pushbutton_nc", "PB1", 42.5, 22.5);
    d.symbol("pushbutton_no", "PB2", 65.0, 22.5);
    d.symbol_with("relay_coil", "K1", 97.5, 22.5, 0, json!({}), "DC24V 1W");
    d.symbol("relay_contact_no", "K1", 65.0, 40.0);
    d.symbol("thermal_overload_contact_no", "F1", 22.5, 65.0);
    d.lamp("L1", 97.5, 65.0);
    d.label("P24", 12.5, 5.0);
    d.label("N24", 112.5, 5.0);
    // 主回路 (交流。直流の計算の対象外)
    let x = 150.0;
    for (name, dx) in [("R", 20.0), ("S", 25.0), ("T", 30.0)] {
        d.label(name, x + dx, 7.5);
    }
    d.main_wires("170,7.5 170,12.5;170,27.5 170,32.5;170,47.5 170,52.5;175,7.5 175,12.5;175,27.5 175,32.5;175,47.5 175,52.5");
    d.main_wires("180,7.5 180,12.5;180,27.5 180,32.5;180,47.5 180,52.5;170,67.5 170,72.5 172.5,72.5 172.5,77.5");
    d.main_wires("175,67.5 175,77.5;180,67.5 180,72.5 177.5,72.5 177.5,77.5");
    d.main_symbol("breaker_3p", "CB1", x + 25.0, 20.0);
    d.main_symbol("contactor_3p", "K1", x + 25.0, 40.0);
    d.main_symbol("thermal_overload_3p", "F1", x + 25.0, 60.0);
    d.main_symbol("motor_3ph", "M1", x + 25.0, 87.5);
    d.junctions();
    d
}

/// In the starter of screen 47, operating the thermal relay opens 95-96 so the contactor drops out, and closes 97-98 so the fault lamp lights.
/// 画面47の始動回路は、サーマルリレーを操作すると95-96が開いてコイルが切れ、97-98が閉じて故障表示灯が点灯します。
#[test]
fn the_motor_starter_with_overload() {
    let d = starter();
    d.export("2-motor-starter");
    assert_eq!(d.engine.project().devices.values().filter(|dev| dev.tag.product == "F1").count(), 1);
    let Some(r) = d.solve(&["PB2"]) else { return };
    assert_eq!((on(&d, &r, "K1"), on(&d, &r, "L1")), (true, false), "{:?}", r.warnings);
    let r = d.solve(&["PB2", "F1"]).unwrap();
    assert_eq!((on(&d, &r, "K1"), on(&d, &r, "L1")), (false, true), "{:?}", r.warnings);
}

fn star_delta() -> Drawing {
    let mut d = Drawing::new("star delta");
    d.symbol_with("battery", "BT1", 90.0, 5.0, 0, json!({}), "DC24V");
    d.wires("10,5 82.5,5;97.5,5 170,5");
    d.wires("10,5 10,122.5;170,5 170,122.5;10,22.5 15,22.5;30,22.5 35,22.5;50,22.5 57.5,22.5;72.5,22.5 145,22.5;160,22.5 170,22.5");
    d.wires("52.5,22.5 52.5,40 57.5,40;72.5,40 80,40;80,22.5 80,107.5 87.5,107.5;80,55 145,55;160,55 170,55;80,82.5 87.5,82.5");
    d.wires("102.5,82.5 112.5,82.5;127.5,82.5 145,82.5;160,82.5 170,82.5;102.5,107.5 112.5,107.5;127.5,107.5 145,107.5;160,107.5 170,107.5");
    d.symbol("thermal_overload_contact_nc", "F1", 22.5, 22.5);
    d.symbol("pushbutton_nc", "PB1", 42.5, 22.5);
    d.symbol("pushbutton_no", "PB2", 65.0, 22.5);
    let coil = |d: &mut Drawing, id: &str, r: &str, x: f64, y: f64| d.symbol_with(id, r, x, y, 0, json!({}), "DC24V 1W");
    coil(&mut d, "relay_coil", "K1", 152.5, 22.5);
    d.symbol("relay_contact_no", "K1", 65.0, 40.0);
    coil(&mut d, "timer_on_coil", "K4", 152.5, 55.0);
    d.symbol("timer_on_contact_nc", "K4", 95.0, 82.5);
    d.symbol("relay_contact_nc", "K2", 120.0, 82.5);
    coil(&mut d, "relay_coil", "K3", 152.5, 82.5);
    d.symbol("timer_on_contact_no", "K4", 95.0, 107.5);
    d.symbol("relay_contact_nc", "K3", 120.0, 107.5);
    coil(&mut d, "relay_coil", "K2", 152.5, 107.5);
    d.label("P24", 12.5, 5.0);
    d.label("N24", 167.5, 5.0);
    // 主回路 (交流。直流の計算の対象外)。左上の原点を (200, 0) にずらす
    let x = 200.0;
    for (name, dx) in [("R", 20.0), ("S", 25.0), ("T", 30.0)] {
        d.label(name, x + dx, 7.5);
    }
    d.main_wires("220,7.5 220,12.5;220,27.5 220,42.5;220,57.5 220,62.5;220,77.5 220,82.5;220,30 255,30 255,42.5");
    d.main_wires("225,7.5 225,12.5;225,27.5 225,42.5;225,57.5 225,62.5;225,77.5 225,82.5;225,32.5 260,32.5 260,42.5");
    d.main_wires("230,7.5 230,12.5;230,27.5 230,42.5;230,57.5 230,62.5;230,77.5 230,82.5;230,35 265,35 265,42.5");
    d.main_wires("230,102.5 230,107.5 255,107.5 255,57.5;225,102.5 225,110 265,110 265,57.5;220,102.5 220,112.5 260,112.5 260,57.5");
    d.main_wires("290,42.5 290,37.5 300,37.5 300,42.5;295,37.5 295,42.5;255,65 290,65 290,57.5;260,67.5 295,67.5 295,57.5;265,70 300,70 300,57.5");
    d.main_symbol("breaker_3p", "CB1", x + 25.0, 20.0);
    d.main_symbol("contactor_3p", "K1", x + 25.0, 50.0);
    d.main_symbol("thermal_overload_3p", "F1", x + 25.0, 70.0);
    d.main_symbol("motor_3ph_6t", "M1", x + 25.0, 92.5);
    d.main_symbol("contactor_3p", "K2", x + 60.0, 50.0);
    d.main_symbol("contactor_3p", "K3", x + 95.0, 50.0);
    d.junctions();
    d
}

/// The star-delta circuit of screen 47 gives the table of the screen before and after the set time.
/// 画面47のスターデルタ始動の回路は、設定時間の経過前と経過後で、画面の表のとおりになります。
#[test]
fn the_star_delta_circuit() {
    let d = star_delta();
    d.export("3-star-delta");
    let Some(r) = d.solve(&["PB2"]) else { return };
    assert_eq!(
        (on(&d, &r, "K1"), on(&d, &r, "K3"), on(&d, &r, "K2"), on(&d, &r, "K4")),
        (true, true, false, true),
        "{:?}",
        r.warnings
    );
    let r = d.solve(&["PB2", "K4"]).unwrap();
    assert_eq!((on(&d, &r, "K1"), on(&d, &r, "K3"), on(&d, &r, "K2")), (true, false, true), "{:?}", r.warnings);
}

fn proximity_inputs() -> Drawing {
    let mut d = Drawing::new("proximity inputs");
    d.symbol_with("battery", "BT1", 10.0, 42.5, 90, json!({}), "DC24V");
    d.wires("10,35 10,7.5 105,7.5;10,50 10,77.5 105,77.5");
    d.wires("40,20 47.5,20;40,47.5 47.5,47.5 47.5,7.5;40,30 52.5,30 52.5,77.5;40,57.5 52.5,57.5");
    d.wires("40,25 65,25 65,32.5 85,32.5;40,52.5 65,52.5 65,37.5 85,37.5");
    d.symbol("proximity_pnp", "PX1", 30.0, 25.0);
    d.symbol("proximity_npn", "PX2", 30.0, 52.5);
    d.symbol("plc_di_4p", "PLC1", 92.5, 40.0);
    d.label("P24", 12.5, 7.5);
    d.label("N24", 12.5, 77.5);
    d.junctions();
    d
}

/// A detected PNP proximity switch connects its output to the plus rail and a detected NPN one to the minus rail.
/// 検出したPNPの近接スイッチは出力を+側の母線に、NPNは−側の母線につなぎます。
#[test]
fn the_proximity_inputs() {
    let d = proximity_inputs();
    d.export("4-proximity-inputs");
    let Some(r) = d.solve(&["PX1", "PX2"]) else { return };
    let volts = |x: f64, y: f64| {
        let wire = d.sheet().entities.values().find_map(|e| match e {
            Entity::Wire(w) if w.points.iter().any(|p| (p.x, p.y) == (x, y)) => Some(w.id),
            _ => None,
        });
        let net = r.nets.iter().find(|n| n.wire_ids.contains(&wire.unwrap()));
        net.and_then(|n| n.volts_max).unwrap()
    };
    assert!((volts(40.0, 25.0) - 24.0).abs() < 0.1, "PNP: {}", volts(40.0, 25.0));
    assert!(volts(40.0, 52.5).abs() < 0.1, "NPN: {}", volts(40.0, 52.5));
    assert!((volts(40.0, 47.5) - 24.0).abs() < 0.1, "PX2 supply: {}", volts(40.0, 47.5));
}

fn valve_outputs() -> Drawing {
    let mut d = Drawing::new("valve outputs");
    d.source(10.0, 105.0);
    d.wires("10,5 10,77.5;105,5 105,77.5;10,25 22.5,25;37.5,25 67.5,25;10,62.5 22.5,62.5;37.5,62.5 67.5,62.5;82.5,62.5 105,62.5");
    d.symbol_with("solenoid_valve", "SV1", 30.0, 25.0, 0, json!({"current_a": "0.1"}), "");
    d.symbol("plc_do_4p", "PLC2", 75.0, 32.5);
    d.symbol("relay_contact_no", "K1", 30.0, 62.5);
    d.symbol_with("solenoid_valve", "SV2", 75.0, 62.5, 0, json!({"current_a": "0.1"}), "");
    d.label("P24", 12.5, 5.0);
    d.label("N24", 102.5, 5.0);
    d.junctions();
    d
}

/// The valve on the relay contact draws the entered current when the relay is operated, and the one on the PLC output is not calculated.
/// リレー接点の電磁弁は、リレーを操作すると入力した電流が流れます。PLC出力の電磁弁の電流は計算しません。
#[test]
fn the_valve_outputs() {
    let d = valve_outputs();
    d.export("5-valve-outputs");
    let Some(r) = d.solve(&[]) else { return };
    assert!(!on(&d, &r, "SV2") && !on(&d, &r, "SV1"));
    let r = d.solve(&["K1"]).unwrap();
    assert!(on(&d, &r, "SV2") && !on(&d, &r, "SV1"), "{:?}", r.components);
}

/// The six-terminal motor of the star-delta circuit is not calculated in direct current, and the result says why.
/// スターデルタ始動の回路の6端子の電動機は直流の計算の対象外で、その理由を結果に示します。
#[test]
fn the_six_terminal_motor_is_left_out_of_the_direct_current() {
    let d = star_delta();
    let symbols = madake_base::symbol::sheet_symbol_defs(d.sheet());
    let found = madake_base::verify::verify_sheet(d.sheet(), &symbols);
    let named: Vec<&str> = found.iter().filter(|f| f.message.starts_with("M1: ")).map(|f| f.code.as_str()).collect();
    assert_eq!(named, ["elec.not_judged"], "{found:?}");
    let Some(r) = d.solve(&["PB2"]) else { return };
    assert!(r.components.iter().all(|c| c.reference != "M1"), "{:?}", r.components);
    assert!(r.findings.iter().any(|f| f.code == "sim.not_judged" && f.reference == "M1"), "{:?}", r.findings);
}

/// The six-terminal motor is in the list of parts that are not calculated, with the reason, also in direct current.
/// 6端子の電動機は、直流の計算でも、理由と一緒に「計算していない部品」の一覧に入ります。
#[test]
fn the_six_terminal_motor_is_listed_as_not_calculated() {
    let d = star_delta();
    if madake_base::ngspice::find_ngspice().is_none() {
        return;
    }
    let r = madake_base::project_sim::simulate_project(d.engine.project(), None, &SimOptions::default()).unwrap();
    let motor: Vec<_> = r.not_calculated.iter().filter(|n| n.reference == "M1").collect();
    assert_eq!(motor.len(), 1, "{:?}", r.not_calculated);
    assert!(motor[0].message.as_deref().is_some_and(|m| m.starts_with("6端子の電動機")), "{motor:?}");
}

/// A timer held operated whose immediate break contact cuts its own coil never settles, and the finding names the timer.
/// 操作したタイマの遅延のないb接点が自分のコイルを切る回路は状態が定まらず、指摘がそのタイマを示します。
#[test]
fn an_operated_timer_that_cuts_its_own_coil_is_named() {
    let mut d = Drawing::new("self cutting timer");
    d.source(10.0, 105.0);
    d.wires("10,5 10,17.5 30,17.5;45,17.5 72.5,17.5;87.5,17.5 105,17.5 105,5");
    d.symbol("relay_contact_nc", "K1", 37.5, 17.5);
    d.symbol_with("timer_on_coil", "K1", 80.0, 17.5, 0, json!({}), "DC24V 1W");
    let Some(r) = d.solve(&["K1"]) else { return };
    let found = r.findings.iter().find(|f| f.code == "sim.contacts_unstable").expect("unstable");
    assert!(!found.entity_ids.is_empty(), "{found:?}");
}

/// The notice about the set time follows the contacts: a contactor with an on-delay timer block gets it, and an on-delay coil with only immediate contacts does not.
/// 設定時間の経過前という知らせは、接点に応じて出ます。限時動作の接点を付けた電磁接触器には出て、遅延のない接点だけのタイマには出ません。
#[test]
fn the_notice_before_the_set_time_follows_the_contacts() {
    let notice = |coil: &str, contact: &str| {
        let mut d = Drawing::new("notice");
        d.source(10.0, 105.0);
        d.wires("10,5 10,45;105,5 105,45;10,17.5 72.5,17.5;87.5,17.5 105,17.5;10,40 30,40;45,40 72.5,40;87.5,40 105,40");
        d.symbol_with(coil, "K1", 80.0, 17.5, 0, json!({}), "DC24V 1W");
        d.symbol(contact, "K1", 37.5, 40.0);
        d.lamp("L1", 80.0, 40.0);
        d.junctions();
        d.solve(&[]).map(|r| (r.warnings.iter().any(|w| w.contains("経過前の状態")), on(&d, &r, "L1")))
    };
    if notice("relay_coil", "relay_contact_no").is_none() {
        return;
    }
    assert_eq!(notice("relay_coil", "timer_on_contact_no"), Some((true, false)));
    assert_eq!(notice("timer_on_coil", "timer_on_contact_no"), Some((true, false)));
    assert_eq!(notice("timer_on_coil", "relay_contact_no"), Some((false, true)));
    assert_eq!(notice("timer_off_coil", "timer_off_contact_no"), Some((false, true)));
}

/// In the star-delta circuit, the star and the delta contactor are never on together in any combination of start, stop, set time and overload, and each combination gives the expected coils.
/// スターデルタ始動の回路は、始動、停止、設定時間の経過、過負荷のどの組み合わせでも、スター用とデルタ用が同時に入らず、コイルの状態が期待どおりになります。
#[test]
fn the_star_delta_interlock_in_every_combination() {
    let d = star_delta();
    for bits in 0..16u8 {
        let operated: Vec<&str> = ["PB2", "PB1", "K4", "F1"].into_iter().enumerate().filter(|(i, _)| bits & (1 << i) != 0).map(|(_, r)| r).collect();
        let Some(r) = d.solve(&operated) else { return };
        let has = |r: &str| operated.contains(&r);
        let running = has("PB2") && !has("PB1") && !has("F1");
        let state = ["K1", "K4", "K3", "K2"].map(|k| on(&d, &r, k));
        assert_eq!(state, [running, running, running && !has("K4"), running && has("K4")], "{operated:?}");
        assert!(r.findings.iter().all(|f| f.code != "sim.contacts_unstable"), "{operated:?}");
    }
}
