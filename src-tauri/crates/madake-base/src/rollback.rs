//! まとめて適用する編集が途中で失敗したときに、図面の写しを取らずに逆コマンドで戻せるコマンド。
//!
//! 写し ([`crate::command::Engine`]) は図面全体の複製になり、配線が4万本の図面では1回の編集の
//! 約3割を占める。ここに挙げたコマンドは、次の2つを確かめてある。挙げていないコマンドが1つでも
//! 混ざる列は、これまでどおり写しで戻す。
//!
//! 1. 失敗するときは、図面を何も書き換えない (調べ終えてから書き換える)
//! 2. 逆コマンドを順に適用すると、適用前と同じ図面になる (逆コマンドを持たない書き直しをしない)
//!
//! コマンドを足すときは、この2つを確かめる。試験では [`crate::command`] が写しと突き合わせる。

use crate::command::Command;

pub(crate) fn rolls_back_by_inverse(command: &Command) -> bool {
    matches!(
        command,
        Command::AddEntity { .. }
            | Command::UpdateEntity { .. }
            | Command::DeleteEntities { .. }
            | Command::MoveEntities { .. }
            | Command::RestoreMoved { .. }
            | Command::RenameSheet { .. }
            | Command::RestoreDevices { .. }
            | Command::RestoreWireNumbers { .. }
            | Command::RestoreTags { .. }
            | Command::RestoreNetSequences { .. }
            | Command::RestoreMechLink { .. }
    )
}

#[cfg(test)]
mod tests {
    use crate::command::{Command, EditOrigin, Engine};
    use crate::model::{Entity, Project, SheetId};
    use serde_json::{json, Value};
    use uuid::Uuid;

    fn entity(value: Value) -> Entity {
        serde_json::from_value(value).unwrap()
    }

    fn resistor(reference: &str, x: f64) -> Entity {
        entity(json!({"kind": "symbol", "id": Uuid::new_v4(), "symbol_id": "resistor",
            "at": {"x": x, "y": 50.0}, "rotation": 0, "mirror": false, "reference": reference, "value": "1k"}))
    }

    fn wire(y: f64, net: &str) -> Entity {
        entity(json!({"kind": "wire", "id": Uuid::new_v4(), "color": "red", "sq": 0.75, "net": net,
            "points": [{"x": 10.0, "y": y}, {"x": 40.0, "y": y}]}))
    }

    /// 抵抗1個と線番付きの配線1本の図面と、それぞれを書き換える・消す・足すコマンド。
    fn drawing() -> (Engine, SheetId, Vec<Command>) {
        let (part, line) = (resistor("R1", 100.0), wire(20.0, "1"));
        let mut engine = Engine::new(Project::new("t"));
        let sheet_id = engine.project().sheets[0].id;
        for e in [part.clone(), line.clone()] {
            engine.execute(Command::AddEntity { sheet_id, entity: e }).unwrap();
        }
        let mut changed = part.clone();
        if let Entity::Symbol(s) = &mut changed {
            s.value = "2k".into();
        }
        let commands = vec![
            Command::AddEntity { sheet_id, entity: resistor("R2", 130.0) },
            Command::MoveEntities { sheet_id, ids: vec![part.id(), line.id()], dx: 2.5, dy: 5.0 },
            Command::UpdateEntity { sheet_id, entity: changed },
            Command::DeleteEntities { sheet_id, ids: vec![line.id()] },
            Command::RenameSheet { sheet_id, name: "renamed".into() },
        ];
        (engine, sheet_id, commands)
    }

    fn json_of(engine: &Engine) -> Value {
        serde_json::to_value(engine.project()).unwrap()
    }

    /// When any command of a batch fails, the commands before it are taken back and the drawing is exactly as before.
    /// まとめた編集のどの位置で失敗しても、それより前のコマンドは取り消され、図面は編集の前と同じになる。
    #[test]
    fn a_failure_at_any_position_leaves_the_drawing_as_before() {
        let count = drawing().2.len();
        for position in 0..=count {
            let (mut engine, sheet_id, mut commands) = drawing();
            let missing = wire(90.0, "9");
            commands.insert(position, Command::UpdateEntity { sheet_id, entity: missing });
            let (before, depth, revision) = (json_of(&engine), engine.undo_depth(), engine.revision());

            assert!(engine.execute_batch(commands, EditOrigin::User).is_err(), "{position}");

            assert_eq!(json_of(&engine), before, "{position}");
            assert_eq!((engine.undo_depth(), engine.revision()), (depth, revision), "{position}");
        }
    }

    /// Editing, undoing and redoing parts and wires changes the drawing where it is, without copying the whole drawing first.
    /// 部品と配線の編集、元に戻す、やり直しは、図面全体を複製せずに、その場で書き換える。
    #[test]
    fn common_edits_do_not_copy_the_drawing() {
        let (mut engine, _, commands) = drawing();
        let place = std::ptr::from_ref(engine.project());

        engine.execute_batch(commands, EditOrigin::User).unwrap();
        assert!(std::ptr::eq(engine.project(), place), "batch");
        engine.undo().unwrap().unwrap();
        assert!(std::ptr::eq(engine.project(), place), "undo");
        engine.redo().unwrap().unwrap();
        assert!(std::ptr::eq(engine.project(), place), "redo");
    }
}
