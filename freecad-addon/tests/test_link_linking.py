"""Part linking and wire-length write-back specification tests."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from madakecad_link.routes import key_tag  # noqa: E402
from madakecad_link.linking import (  # noqa: E402
    connection_length_commands,
    connection_measurements,
    length_m_from_mm,
    links_by_entity,
    link_commands_for_routes,
    measurements_from_objects,
    model_kind,
    part_rows,
    placement_of,
    remove_mech_link_command,
    set_mech_link_command,
    untag_objects,
    wire_length_commands,
    wire_rows,
)

SNAPSHOT = {
    "revision": 3,
    "project": {
        "name": "demo",
        "mech_links": [
            {"entity_id": "k1", "fcstd_path": "/work/panel.FCStd", "object_name": "Relay001", "synced_at": "2026-09-27T00:00:00Z"}
        ],
        "sheets": [
            {
                "id": "s1",
                "name": "Sheet1",
                "entities": {
                    "k1": {"kind": "symbol", "id": "k1", "reference": "K1", "value": "MY2N"},
                    "tb1": {"kind": "symbol", "id": "tb1", "reference": "TB1", "value": ""},
                    "w1": {"kind": "wire", "id": "w1", "net": "101", "length_m": 0.4, "length_source": "manual"},
                    "w2": {"kind": "wire", "id": "w2", "net": None, "length_m": None},
                },
            }
        ],
    },
}
PARTS = [{"part_no": "MY2N", "model_3d": "/models/MY2N.step"}, {"part_no": "OTHER", "model_3d": ""}]


def device_snapshot(links):
    """A relay with a coil on sheet 1 and a contact on sheet 2 (device d1)."""
    def symbol(entity_id, symbol_id, value):
        return {"kind": "symbol", "id": entity_id, "symbol_id": symbol_id, "reference": "K1", "value": value, "device": "d1"}

    return {
        "project": {
            "mech_links": links,
            "sheets": [
                {"id": "s1", "name": "Sheet1", "entities": {"c2": symbol("c2", "relay_contact_no", "")}},
                {"id": "s2", "name": "Sheet2", "entities": {"c1": symbol("c1", "relay_coil", "MY2N")}},
            ],
        }
    }


class DeviceRowsTest(unittest.TestCase):
    def test_part_rows_have_one_row_per_device(self):
        """A device drawn with several symbols has one row, keyed by the device and showing the coil's sheet and part.
        複数のシンボルで描いたデバイスは1行になり、デバイスを鍵にして、コイルのシートと型番を表示する。"""
        rows = part_rows(device_snapshot([{"entity_id": "d1", "object_name": "Relay001"}]), PARTS)
        self.assertEqual(
            [(r.entity_id, r.sheet_name, r.part_no, r.linked_object) for r in rows],
            [("d1", "Sheet2", "MY2N", "Relay001")],
        )
        self.assertEqual(rows[0].aliases, ("c1", "c2"))

    def test_the_row_of_a_timer_shows_its_coil(self):
        """A timer whose contact is on an earlier sheet is listed with the sheet of its coil, as a relay is.
        接点が前のシートにあるタイマも、リレーと同じく、コイルのシートで表示する。"""
        for coil in ("timer_on_coil", "timer_off_coil"):
            snapshot = device_snapshot([])
            snapshot["project"]["sheets"][1]["entities"]["c1"]["symbol_id"] = coil
            self.assertEqual([r.sheet_name for r in part_rows(snapshot, PARTS)], ["Sheet2"], coil)

    def test_parts_with_one_reference_are_told_apart_by_location(self):
        """Two parts that share a reference are listed with their function and location; other parts keep the reference of the drawing.
        参照記号が同じ2つの部品は、機能と位置を付けた名前で表示する。ほかの部品は図面の参照記号のまま表示する。"""
        def symbol(entity_id, reference, device):
            return {"kind": "symbol", "id": entity_id, "symbol_id": "relay_coil", "reference": reference, "value": "", "device": device}

        snapshot = {
            "project": {
                "devices": {
                    "d1": {"id": "d1", "kind": "relay", "tag": {"function": "A1", "location": "MP1", "product": "K1"}},
                    "d2": {"id": "d2", "kind": "relay", "tag": {"location": "MP2", "product": "K1"}},
                    "d3": {"id": "d3", "kind": "relay", "tag": {"location": "MP2", "product": "K2"}},
                },
                "sheets": [{"id": "s1", "name": "1", "entities": {
                    "a": symbol("a", "K1", "d1"), "b": symbol("b", "K1", "d2"), "c": symbol("c", "K2", "d3"),
                }}],
            }
        }
        self.assertEqual([r.reference for r in part_rows(snapshot, [])], ["+MP2-K1", "=A1+MP1-K1", "K2"])
        snapshot["project"]["tag_style"] = "aspects"
        self.assertEqual([r.reference for r in part_rows(snapshot, [])], ["K1", "K1", "K2"])

    def test_an_old_link_by_symbol_id_resolves(self):
        """A link stored with the id of one symbol is shown on the row of its device.
        シンボルのidで保存した対応付けも、そのデバイスの行に表示する。"""
        rows = part_rows(device_snapshot([{"entity_id": "c2", "object_name": "Relay001"}]), PARTS)
        self.assertEqual(rows[0].linked_object, "Relay001")

    def test_every_symbol_of_a_linked_device_finds_the_link(self):
        """The link of a device is found from any of its symbols, so nets reach the linked object.
        デバイスの対応付けはどのシンボルからも引けるので、ネットから対応付けたオブジェクトにたどれる。"""
        links = links_by_entity(device_snapshot([{"entity_id": "d1", "object_name": "Relay001"}]))
        self.assertEqual({k: v["object_name"] for k, v in links.items()}, {"d1": "Relay001", "c1": "Relay001", "c2": "Relay001"})

    def test_untag_removes_old_symbol_ids_too(self):
        """Unlinking a device also removes the id of its symbols that an older version wrote on FreeCAD objects.
        デバイスの対応付けを外すと、以前の版がFreeCADのオブジェクトに書いたシンボルのidも削除する。"""

        class Obj:
            def __init__(self, name, madake_id):
                self.Name, self.madake_id = name, madake_id

        objects = [Obj("a", "d1"), Obj("b", "c2"), Obj("c", "other")]
        changed, failed = untag_objects(objects, "d1", aliases=("c1", "c2"))
        self.assertEqual((changed, failed), (["a", "b"], []))


class PartRowsTest(unittest.TestCase):
    def test_part_rows_list_symbols_with_their_3d_model_and_linked_object(self):
        """The parts list has one row per symbol, sorted by sheet and designator, with the 3D model of its part number and the FreeCAD object it is linked to.
        部品リストはシンボルごとに1行(シート・参照記号順)で、型番の3Dモデルと対応付け済みのFreeCADオブジェクト名を持つ。"""
        rows = part_rows(SNAPSHOT, PARTS)
        self.assertEqual([r.reference for r in rows], ["K1", "TB1"])
        k1 = rows[0]
        self.assertEqual((k1.entity_id, k1.part_no, k1.model_3d, k1.linked_object), ("k1", "MY2N", "/models/MY2N.step", "Relay001"))
        self.assertEqual((rows[1].model_3d, rows[1].linked_object), ("", ""))

    def test_wire_rows_show_net_length_source_and_linked_route(self):
        """The wire list has one row per wire with its net or wire number, current length, where the length came from, and the linked route object.
        配線リストは配線ごとに1行で、ネット/線番・現在の長さ・長さの出所・対応付け済みの経路オブジェクトを持つ。"""
        rows = wire_rows(SNAPSHOT)
        self.assertEqual([(r.entity_id, r.net, r.length_m, r.length_source) for r in rows], [("w1", "101", 0.4, "manual"), ("w2", "", None, "manual")])
        self.assertEqual(rows[0].linked_object, "")

    def test_model_kind_recognises_shape_files_and_freecad_documents(self):
        """STEP/IGES/BREP files are inserted as shapes, .FCStd files are merged as documents, and anything else cannot be inserted.
        STEP/IGES/BREPはシェイプとして挿入、.FCStdはドキュメントとして取り込み、それ以外は挿入できない。"""
        self.assertEqual(model_kind("/m/a.STEP"), "shape")
        self.assertEqual(model_kind("/m/a.igs"), "shape")
        self.assertEqual(model_kind("/m/a.FCStd"), "fcstd")
        self.assertEqual(model_kind("/m/a.stl"), "")
        self.assertEqual(model_kind(""), "")


class LinkCommandsTest(unittest.TestCase):
    def test_link_commands_carry_the_entity_id_document_path_object_name_and_time(self):
        """Linking sends a set_mech_link command with the entity id, the FreeCAD document path, the object name and the sync time; unlinking sends remove_mech_link.
        対応付けはentity id・FreeCADドキュメントのパス・オブジェクト名・同期時刻を持つset_mech_linkコマンドを送り、解除はremove_mech_linkを送る。"""
        cmd = set_mech_link_command("k1", "/work/panel.FCStd", "Relay001", "2026-09-27T10:00:00Z")
        self.assertEqual(cmd, {"type": "set_mech_link", "link": {"entity_id": "k1", "fcstd_path": "/work/panel.FCStd", "object_name": "Relay001", "synced_at": "2026-09-27T10:00:00Z"}})
        self.assertTrue(set_mech_link_command("k1", "", "X")["link"]["synced_at"].endswith("Z"))
        self.assertEqual(remove_mech_link_command("k1"), {"type": "remove_mech_link", "entity_id": "k1"})

    def test_relinking_keeps_the_placement_freecad_already_synced(self):
        """Linking an entity again keeps the placement FreeCAD has already synced for it, so inserting or re-linking a model never throws the panel layout's position away.
        対応付けをやり直しても、すでにFreeCADから同期済みの配置は保たれるので、モデルの挿入や再リンクで盤レイアウトの位置が捨てられない。"""
        placement = {"x_mm": 10.0, "y_mm": 20.0, "z_mm": 0.0, "rotation_deg": 90.0}
        snapshot = {"project": {"mech_links": [{"entity_id": "k1", "object_name": "Relay001", "placement": placement}], "sheets": []}}
        self.assertEqual(placement_of(snapshot, "k1"), placement)
        self.assertIsNone(placement_of(snapshot, "tb1"))
        kept = set_mech_link_command("k1", "/p.FCStd", "Relay002", "2026-09-27T10:00:00Z", placement=placement_of(snapshot, "k1"))
        self.assertEqual(kept["link"]["placement"], placement)
        self.assertNotIn("placement", set_mech_link_command("tb1", "/p.FCStd", "Terminal001")["link"])


class WriteBackTest(unittest.TestCase):
    def test_measured_route_lengths_are_converted_to_metres_and_matched_to_wires(self):
        """Route objects are matched to wires by their madake_id; lengths are converted from millimetres to metres (1 mm resolution) and objects that are not wires are ignored.
        経路オブジェクトはmadake_idで配線と突き合わせ、長さはmmからm(1mm単位)へ換算し、配線でないオブジェクトは無視する。"""
        objects = [("Route001", "w1", 1234.56), ("Relay001", "k1", 50.0), ("Loose", "nope", 10.0), ("NoShape", "w2", None)]
        measurements = measurements_from_objects(objects, SNAPSHOT)
        self.assertEqual(measurements, [("s1", "w1", 1.235, "Route001")])
        self.assertEqual(length_m_from_mm(400), 0.4)

    def test_write_back_is_one_command_per_sheet_with_the_freecad_source(self):
        """The write-back is one set_wire_lengths command per sheet whose entries carry the metre length and the source "freecad", so MadakeCAD can warn before a manual overwrite.
        書き戻しはシートごとに1つのset_wire_lengthsコマンドで、各項目はm単位の長さと出所"freecad"を持つ(MadakeCADが手入力の上書きを警告できる)。"""
        commands = wire_length_commands([("s1", "w1", 1.235, "Route001"), ("s1", "w2", 0.5, "Route002"), ("s2", "w9", 2.0, "R")])
        self.assertEqual(len(commands), 2)
        self.assertEqual(commands[0]["type"], "set_wire_lengths")
        self.assertEqual(commands[0]["sheet_id"], "s1")
        self.assertEqual(commands[0]["lengths"], [{"wire_id": "w1", "length_m": 1.235, "source": "freecad"}, {"wire_id": "w2", "length_m": 0.5, "source": "freecad"}])
        self.assertEqual(wire_length_commands([]), [])

    def test_routes_are_linked_only_when_not_already_linked_to_that_object(self):
        """Measuring also registers the route object as the wire's link, but only when the wire is not already linked to that same object.
        計測時に経路オブジェクトを配線の対応付けとして登録するが、すでに同じオブジェクトに対応付いている配線は登録し直さない。"""
        snapshot = {"project": {"mech_links": [{"entity_id": "w1", "object_name": "Route001"}], "sheets": []}}
        measurements = [("s1", "w1", 1.0, "Route001"), ("s1", "w2", 2.0, "Route002")]
        commands = link_commands_for_routes(measurements, "/work/panel.FCStd", snapshot)
        self.assertEqual([c["link"]["entity_id"] for c in commands], ["w2"])
        self.assertEqual(commands[0]["link"]["object_name"], "Route002")

    def test_relinking_a_route_to_another_object_keeps_its_synced_placement(self):
        """Pointing a wire at a different route object keeps the placement already synced for that wire, so measuring never erases geometry FreeCAD masters.
        配線の経路オブジェクトを別のものに付け替えても、その配線に同期済みの配置は保たれるので、計測でFreeCADがマスタのジオメトリが消えない。"""
        placement = {"x_mm": 1.0, "y_mm": 2.0, "z_mm": 3.0, "rotation_deg": 0.0}
        snapshot = {"project": {"mech_links": [{"entity_id": "w1", "object_name": "Route001", "placement": placement}], "sheets": []}}
        commands = link_commands_for_routes([("s1", "w1", 1.0, "Route999")], "/work/panel.FCStd", snapshot)
        self.assertEqual(commands[0]["link"]["placement"], placement)


class _Tagged:
    """A stand-in for a FreeCAD object that carries a ``madake_id`` property."""

    def __init__(self, name, madake_id, removable=True):
        self.Name = name
        self.madake_id = madake_id
        self.PropertiesList = ["Label", "madake_id"]
        if removable:
            self.removeProperty = self._remove

    def _remove(self, name):
        self.PropertiesList.remove(name)
        delattr(self, name)
        return True


class UnlinkTest(unittest.TestCase):
    def test_unlinking_removes_the_id_from_the_freecad_objects_of_that_entity_only(self):
        """Unlinking takes the MadakeCAD id off every FreeCAD object that carried it, and leaves objects of other parts and wires as they are.
        対応付けを解除すると、そのIDを持つFreeCADオブジェクトすべてからMadakeCADのIDが外れる。ほかの部品や配線のオブジェクトは変わらない。"""
        route = _Tagged("Route001", "w1")
        copy = _Tagged("Route001_copy", "w1")
        other = _Tagged("Route002", "w2")
        plain = object()
        self.assertEqual(untag_objects([route, copy, other, plain], "w1"), (["Route001", "Route001_copy"], []))
        self.assertFalse(hasattr(route, "madake_id"))
        self.assertNotIn("madake_id", copy.PropertiesList)
        self.assertEqual(other.madake_id, "w2")

    def test_an_unlinked_route_is_not_measured_or_linked_again(self):
        """After a route is unlinked, the next measurement skips it: its length is not written and it is not linked to the wire again.
        経路の対応付けを解除したあとの計測では、その経路は対象外になる。長さは書き戻されず、配線に再び対応付けられることもない。"""
        route = _Tagged("Route001", "w1")
        kept = _Tagged("Route002", "w2")
        untag_objects([route, kept], "w1")
        objects = [(o.Name, getattr(o, "madake_id", None), 400.0) for o in (route, kept)]
        measurements = measurements_from_objects(objects, SNAPSHOT)
        self.assertEqual(measurements, [("s1", "w2", 0.4, "Route002")])
        commands = link_commands_for_routes(measurements, "/work/panel.FCStd", SNAPSHOT)
        self.assertEqual([c["link"]["entity_id"] for c in commands], ["w2"])

    def test_an_object_whose_property_cannot_be_removed_gets_an_empty_id(self):
        """If FreeCAD cannot remove the property from an object, the id is emptied instead, which also takes the object out of the next measurement.
        FreeCADがオブジェクトからプロパティを削除できない場合は、IDを空にする。この場合も次の計測の対象から外れる。"""
        fixed = _Tagged("Route001", "w1", removable=False)
        self.assertEqual(untag_objects([fixed], "w1"), (["Route001"], []))
        self.assertEqual(fixed.madake_id, "")

    def test_an_object_that_refuses_the_change_is_reported_and_the_others_are_still_cleared(self):
        """If one object refuses to give up its id, the remaining objects are still cleared, and the one that kept its id is named so the user can clear it by hand.
        IDを外せないオブジェクトが1つあっても、残りのオブジェクトのIDは外れる。外せなかったオブジェクトは名前で報告され、利用者が手作業で外せる。"""

        class _Locked:
            Name = "Locked001"

            def __init__(self):
                object.__setattr__(self, "_id", "w1")

            @property
            def madake_id(self):
                return self._id

            def __setattr__(self, name, value):
                raise RuntimeError("property is read-only")

        locked = _Locked()
        route = _Tagged("Route001", "w1")
        self.assertEqual(untag_objects([locked, route], "w1"), (["Route001"], ["Locked001"]))
        self.assertEqual(locked.madake_id, "w1")
        self.assertFalse(hasattr(route, "madake_id"))

    def test_unlinking_without_an_id_touches_nothing(self):
        """An empty id never matches: objects with an empty or missing id are left alone.
        空のIDはどのオブジェクトにも一致しない。IDが空または無いオブジェクトは変更されない。"""
        blank = _Tagged("Body", "")
        self.assertEqual(untag_objects([blank], ""), ([], []))
        self.assertEqual(blank.madake_id, "")


class ConnectionLengthsTest(unittest.TestCase):
    KEY = {"a": {"entity": "k1", "pin": "1"}, "b": {"entity": "tb1", "pin": "2"}}

    def test_routes_tagged_with_a_connection_key_write_lengths_by_key(self):
        """Routes tagged with a connection key become one command that writes each length by its key, with source freecad.
        接続の鍵を持つ経路は、鍵ごとに長さを出所freecadで書き込む1つのコマンドになる。"""
        connections = [{"key": self.KEY}]
        objects = [("Route_101", key_tag(self.KEY), 420.4)]
        measured = connection_measurements(objects, connections)
        self.assertEqual(measured, [(self.KEY, 0.42, "Route_101")])
        self.assertEqual(connection_length_commands(measured), [
            {"type": "set_connection_lengths", "lengths": [{"key": self.KEY, "length_m": 0.42, "source": "freecad"}]}])

    def test_a_route_of_a_connection_that_no_longer_exists_is_left_out(self):
        """A route whose connection is gone, or whose tag cannot be read, writes nothing.
        接続がなくなった経路や、読み取れないタグの経路は、何も書き込まない。"""
        objects = [("Route_1", key_tag(self.KEY), 100.0), ("Route_2", "broken", 100.0)]
        self.assertEqual(connection_measurements(objects, []), [])
        self.assertEqual(connection_length_commands([]), [])


if __name__ == "__main__":
    unittest.main()
