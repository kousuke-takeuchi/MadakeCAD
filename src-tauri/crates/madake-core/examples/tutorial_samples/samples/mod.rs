//! 説明書の見本図面の生成。回路ごとのモジュールが [`Builder`] で組み立て、[`SAMPLES`] に登録する。
//!
//! 全ての編集は [`Engine::execute`] を通し、id は固定値にする。時刻を使わないので、何度実行しても
//! 同じ内容になる。出力先は `manual/samples/` (説明書のページからダウンロードでき、テストも使う)。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use madake_core::connection_data::EndRef;
use madake_core::device::{DeviceId, Function, FunctionKind, FunctionOrigin};
use madake_core::electrical::{Field, RatingValue};
use madake_core::model::*;
use madake_core::netlist::pin_positions;
use madake_core::potential::{Pole, PotentialDef, PotentialKind};
use madake_core::{resolve_symbol, Command, Engine, Point, RenumberMode};
use uuid::Uuid;

mod c01_push_button_lamp;
mod c02_self_holding;
mod c03_control_power;
mod c04_motor_starter;
mod c05_forward_reverse;
mod c06_timer_flicker;
mod c07_star_delta;
mod c08_emergency_stop;
mod c09_plc_io;
mod c10_conveyor;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// 見本1つ。ファイル名は `<name>.mdkproj`。
pub struct Sample {
    pub name: &'static str,
    pub build: fn() -> Result<Project>,
}

pub const SAMPLES: &[Sample] = &[
    Sample { name: "01-push-button-lamp", build: c01_push_button_lamp::project },
    Sample { name: "02-self-holding-relay", build: c02_self_holding::project },
    Sample { name: "03-control-power-supply", build: c03_control_power::project },
    Sample { name: "04-motor-starter", build: c04_motor_starter::project },
    Sample { name: "05-forward-reverse", build: c05_forward_reverse::project },
    Sample { name: "06-timer-flicker", build: c06_timer_flicker::project },
    Sample { name: "07-star-delta", build: c07_star_delta::project },
    Sample { name: "08-emergency-stop-reset", build: c08_emergency_stop::project },
    Sample { name: "09-plc-io", build: c09_plc_io::project },
    Sample { name: "10-conveyor-panel", build: c10_conveyor::project },
];

/// 見本のファイルを置くフォルダ (リポジトリの `manual/samples/`)。
pub fn default_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../manual/samples")
}

/// 見本をすべて作り直すときのコマンド。
#[allow(dead_code)] // テストの失敗メッセージで使う
pub const REGENERATE: &str =
    "cargo run --manifest-path src-tauri/Cargo.toml -p madake-core --example tutorial_samples";

/// 見本のファイルに書く文字列。
pub fn text_of(sample: &Sample) -> Result<String> {
    Ok(madake_core::io::project_text(&(sample.build)()?)?)
}

/// 全ての見本を `dir` に書く。
#[allow(dead_code)] // 生成のコマンドだけが使う
pub fn write_all(dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for sample in SAMPLES {
        let path = dir.join(format!("{}.mdkproj", sample.name));
        // 利用者の保存と違い、前の版 (.bak) は残さない
        std::fs::write(&path, text_of(sample)?)?;
        written.push(path);
    }
    Ok(written)
}

pub fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// 固定のid。回路番号と連番から作る。
fn fixed(circuit: u32, n: u32) -> Uuid {
    Uuid::from_u128(0x5a3c_0000_0000_4000_8000_0000_0000_0000_u128 + u128::from(circuit) * 1_000_000 + u128::from(n))
}

/// 配線の色と太さ。
#[derive(Clone, Copy)]
pub struct Line(pub &'static str, pub f64);

/// 見本で使う色の例。直流の制御回路の+側と信号 (赤 0.75sq)、0V側 (青 0.75sq)。
pub const DC_P: Line = Line("red", 0.75);
pub const DC_N: Line = Line("blue", 0.75);

/// 三相200Vの主回路 (黒 2sq)、保護接地 (緑 2sq)。
pub const MAIN: Line = Line("black", 2.0);
pub const PE: Line = Line("green", 2.0);

/// 見本1つを組み立てる。
pub struct Builder {
    pub engine: Engine,
    circuit: u32,
    next: u32,
    sheets: Vec<Uuid>,
    sheet: Uuid,
}

impl Builder {
    /// `sheets` の名前を持つA3横の回路図だけのプロジェクト。表題欄は同じ値にする。
    pub fn new(circuit: u32, name: &str, drawing_no: &str, title: &str, sheets: &[&str]) -> Result<Self> {
        let project = Project::new(name);
        let initial = project.sheets[0].id;
        let mut engine = Engine::new(project);
        let ids: Vec<Uuid> = (0..sheets.len()).map(|i| fixed(circuit, i as u32 + 1)).collect();
        for (index, (sheet_name, id)) in sheets.iter().zip(&ids).enumerate() {
            let mut sheet = Sheet::new_kind(sheet_name, PaperSize::A3, Orientation::Landscape, SheetKind::Schematic);
            sheet.id = *id;
            engine.execute(Command::RestoreSheet { index, sheet: Box::new(sheet) })?;
        }
        engine.execute(Command::RemoveSheet { sheet_id: initial })?;
        engine.execute(Command::SetProjectMeta {
            name: None,
            no: Some(Some(format!("SAMPLE-{circuit:02}"))),
            company: Some("サンプル電機".into()),
            drawing_no: Some(drawing_no.into()),
            title: Some(title.into()),
        })?;
        let sheet = ids[0];
        Ok(Builder { engine, circuit, next: 100, sheets: ids, sheet })
    }

    /// 以降の部品と配線を置くシート (0始まり)。
    pub fn on_sheet(&mut self, index: usize) {
        self.sheet = self.sheets[index];
    }

    pub fn sheet_id(&self) -> Uuid {
        self.sheet
    }

    fn id(&mut self) -> Uuid {
        self.next += 1;
        fixed(self.circuit, self.next)
    }

    fn add(&mut self, entity: Entity) -> Result<()> {
        self.engine.execute(Command::AddEntity { sheet_id: self.sheet, entity })?;
        Ok(())
    }

    /// 部品を置く。`label` は機能ラベル (空なら付けない)。
    pub fn symbol(
        &mut self,
        symbol_id: &str,
        reference: &str,
        value: &str,
        at: (f64, f64),
        rotation: u16,
        label: &str,
    ) -> Result<SymbolInstance> {
        let mut attrs = BTreeMap::new();
        if !label.is_empty() {
            attrs.insert("function_label".to_string(), label.to_string());
        }
        let symbol = SymbolInstance {
            device: None,
            function: None,
            id: self.id(),
            symbol_id: symbol_id.into(),
            at: pt(at.0, at.1),
            rotation,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs,
        };
        self.add(Entity::Symbol(symbol.clone()))?;
        Ok(symbol)
    }

    /// 電気特性を入力する (画面の［電気特性］と同じ操作)。
    pub fn electrical(&mut self, symbol: &SymbolInstance, values: &[(Field, RatingValue)]) -> Result<()> {
        let id = self.device_of(symbol.id)?;
        let values = values.iter().map(|(f, v)| (*f, Some(v.clone()))).collect();
        self.engine.execute(Command::SetDeviceElectrical { id, values })?;
        Ok(())
    }

    /// 参照記号を確定する (振り直しで変わらない)。
    pub fn fix_number(&mut self, symbol: &SymbolInstance) -> Result<()> {
        let id = self.device_of(symbol.id)?;
        self.engine.execute(Command::UpdateDevice {
            id,
            tag: None,
            parts: None,
            description: None,
            attrs: None,
            tag_fixed: Some(true),
        })?;
        Ok(())
    }

    /// リレーの端子番号を登録する (コイルは A1、A2。接点は `contacts` の順)。
    /// 画面からは部品DBの部品を使う場合だけ指定できる。
    pub fn relay_terminals(
        &mut self,
        coil: &SymbolInstance,
        contacts: &[(&SymbolInstance, FunctionKind, &[&str])],
    ) -> Result<()> {
        let id = self.device_of(coil.id)?;
        let function = |key: String, kind, delay, t: &[&str]| Function {
            key,
            kind,
            terminals: t.iter().map(|t| t.to_string()).collect(),
            origin: FunctionOrigin::default(),
            delay,
        };
        let placed = std::iter::once((coil, FunctionKind::Coil, &["A1", "A2"][..])).chain(contacts.iter().copied());
        let list: Vec<_> = placed.map(|(s, kind, t)| (s.id, function(format!("t{}", t[0]), kind, madake_core::timer::delay_of(&s.symbol_id), t))).collect();
        self.engine.execute(Command::SetDeviceFunctions { id, functions: list.iter().map(|(_, f)| f.clone()).collect() })?;
        for (entity_id, f) in list {
            let sheets = &self.engine.project().sheets;
            let sheet_id = sheets.iter().find(|s| s.entities.contains_key(&entity_id)).ok_or("no sheet")?.id;
            self.engine.execute(Command::PlaceFunction { sheet_id, entity_id, function: Some(f.key) })?;
        }
        Ok(())
    }

    fn device_of(&self, entity: Uuid) -> Result<DeviceId> {
        let found = self.engine.project().sheets.iter().find_map(|s| match s.entities.get(&entity) {
            Some(Entity::Symbol(s)) => s.device,
            _ => None,
        });
        found.ok_or_else(|| "symbol without device".into())
    }

    /// ネット名を付ける「電源の印」。`dc` は指定する直流の電位 (V, 極)。
    pub fn rail(&mut self, name: &str, at: (f64, f64), dc: Option<(f64, Pole)>) -> Result<()> {
        let symbol = self.symbol("power_rail", "", name, at, 0, "")?;
        if let Some((volts, pole)) = dc {
            self.engine.execute(Command::SetPotential {
                sheet_id: self.sheet,
                id: symbol.id,
                potential: Some(PotentialDef { kind: PotentialKind::Dc, nominal_v: Some(volts), pole: Some(pole) }),
            })?;
        }
        Ok(())
    }

    /// 置いた部品を左右反転する (画面の `X` キーと同じ)。
    pub fn mirrored(&mut self, mut symbol: SymbolInstance) -> Result<SymbolInstance> {
        symbol.mirror = true;
        let device = self.device_of(symbol.id)?;
        symbol.device = Some(device);
        self.engine.execute(Command::UpdateEntity { sheet_id: self.sheet, entity: Entity::Symbol(symbol.clone()) })?;
        Ok(symbol)
    }

    /// 電磁接触器の主接点の端子番号 (1〜6)。
    pub const MAIN_TERMINALS: &[&str] = &["1", "2", "3", "4", "5", "6"];

    /// 配線を引く。まっすぐな区間の途中の点は、画面で作図した配線と同じように取り除く。
    pub fn wire(&mut self, line: Line, points: &[(f64, f64)]) -> Result<Uuid> {
        let id = self.id();
        let mut corners: Vec<Point> = Vec::new();
        for p in points.iter().map(|&(x, y)| pt(x, y)) {
            if let [.., a, b] = corners[..] {
                if (a.x == b.x && b.x == p.x) || (a.y == b.y && b.y == p.y) {
                    corners.pop();
                }
            }
            if corners.last() != Some(&p) {
                corners.push(p);
            }
        }
        self.add(Entity::Wire(Wire {
            id,
            points: corners,
            net_fixed: false,
            number: None,
            net_name: None,
            color: line.0.into(),
            sq: line.1,
            length_m: None,
            length_source: LengthSource::Manual,
            part_no: None,
            net: None,
            dashed: false,
            weight_mm: None,
        }))?;
        Ok(id)
    }

    pub fn junctions(&mut self, at: &[(f64, f64)]) -> Result<()> {
        for &(x, y) in at {
            let id = self.id();
            self.add(Entity::Junction(Junction { id, at: pt(x, y) }))?;
        }
        Ok(())
    }

    /// 定義線を引いてケーブルを指定する (画面の［ケーブル］と同じ。芯は横切った順に割り当たる)。
    pub fn cable(&mut self, reference: &str, part_no: &str, sq: f64, from: (f64, f64), to: (f64, f64)) -> Result<()> {
        let id = self.id();
        self.engine.execute(Command::AddCable {
            sheet_id: self.sheet,
            cable: Cable {
                id,
                reference: reference.into(),
                part_no: part_no.into(),
                core_count: 0,
                sq,
                points: vec![pt(from.0, from.1), pt(to.0, to.1)],
                cores: Vec::new(),
                shield: None,
                length_m: None,
                run: Vec::new(),
                device: None,
            },
        })?;
        Ok(())
    }

    /// ネットの接続順を指定する (画面の［接続順の編集］と同じ)。`ends`は端子 (シンボルとピン番号) を順に並べる。
    pub fn connection_order(&mut self, ends: &[(&SymbolInstance, &str)]) -> Result<()> {
        let ends = ends
            .iter()
            .map(|(symbol, pin)| EndRef { entity: symbol.id, pin: (*pin).into(), side: None, contact: None })
            .collect();
        self.engine.execute(Command::SetNetSequence { ends, skip_unfit: false })?;
        Ok(())
    }

    /// 配線にネット名を付ける (画面の［ネットラベル］と同じ)。同じ名前の配線は、シートが違っても1つのネットになる。
    pub fn net_label(&mut self, name: &str, at: (f64, f64)) -> Result<()> {
        let id = self.id();
        self.add(Entity::NetLabel(NetLabel { id, at: pt(at.0, at.1), name: name.into(), rotation: 0, attrs: BTreeMap::new() }))
    }

    /// 図面の注記 (左揃え、高さ3.5mm)。
    pub fn note(&mut self, at: (f64, f64), words: &str) -> Result<()> {
        let id = self.id();
        self.add(Entity::Text(TextEntity {
            id,
            at: pt(at.0, at.1),
            text: words.into(),
            height: 3.5,
            rotation: 0,
            anchor: Default::default(),
            color: None,
            bold: false,
            leader_to: None,
            spacing: None,
            stretch: None,
        }))
    }

    /// 計算ケースを追加する。
    pub fn case(&mut self, name: &str, operated: &[&str], faults: Vec<SimFault>) -> Result<()> {
        let n = 900 + self.engine.project().sim_cases.len() as u32;
        self.engine.execute(Command::SetSimCase {
            case: SimCase {
                id: fixed(self.circuit, n),
                name: name.into(),
                open_switches: Vec::new(),
                overrides: BTreeMap::new(),
                faults,
                operated: operated.iter().map(|s| s.to_string()).collect(),
            },
            at: None,
        })?;
        Ok(())
    }

    /// 線番を全シートに振って、できあがりを返す。
    pub fn finish(mut self) -> Result<Project> {
        self.engine.execute(Command::RenumberWires {
            sheet_id: None,
            mode: RenumberMode::Renumber,
            start: 1,
            fixed: Vec::new(),
            wires: Vec::new(),
        })?;
        Ok(self.engine.project().clone())
    }
}

/// 部品の端子の位置。`side` は同じ番号の端子が2つある端子台で、0が左、1が右。
pub fn pin_at(symbol: &SymbolInstance, number: &str, side: usize) -> Result<(f64, f64)> {
    let def = resolve_symbol(&symbol.symbol_id).ok_or("unknown symbol")?;
    pin_positions(symbol, &def)
        .into_iter()
        .filter(|(no, _)| no == number)
        .map(|(_, p)| (p.x, p.y))
        .nth(side)
        .ok_or_else(|| format!("{}: no pin {number}", symbol.reference).into())
}

pub fn pin(symbol: &SymbolInstance, number: &str) -> Result<(f64, f64)> {
    pin_at(symbol, number, 0)
}

pub fn number(v: f64) -> RatingValue {
    RatingValue::Number(v)
}

pub fn text(v: &str) -> RatingValue {
    RatingValue::Text(v.into())
}

/// 直流24Vの表示灯 (20mA)。
pub fn lamp_ratings() -> Vec<(Field, RatingValue)> {
    vec![(Field::System, text("dc")), (Field::RatedV, number(24.0)), (Field::RatedA, number(0.02))]
}

/// 直流24Vのリレーのコイル (40mA)。
pub fn coil_ratings() -> Vec<(Field, RatingValue)> {
    vec![(Field::CoilV, number(24.0)), (Field::CoilSystem, text("dc")), (Field::CoilA, number(0.04))]
}
