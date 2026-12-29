"""Panel specification tests: the panel's own methods, run with stand-ins for FreeCAD and Qt."""

import importlib
import sys
import types
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from madakecad_link.client import LinkError  # noqa: E402
from madakecad_link.linking import key_tag  # noqa: E402

FAKES = ("FreeCAD", "FreeCADGui", "Part", "PySide", "PySide.QtCore", "PySide.QtWidgets", "madakecad_link.panel")


def key(a: str, b: str) -> dict:
    return {"a": {"entity": a, "pin": "1"}, "b": {"entity": b, "pin": "1"}}


def connection(a: str, b: str, wire: str) -> dict:
    return {"key": key(a, b), "numbers": [a], "conductor": "wire", "wires": [["s1", wire]]}


class _Object:
    def __init__(self, document, name, length=1000.0, at=None, **tags):
        self.Document, self.Name, self.Label = document, name, name
        self.Shape = mock.Mock(Length=length, **{"isNull.return_value": False})
        self.PropertiesList = list(tags)
        if at is not None:
            self.Placement = mock.Mock(Base=mock.Mock(x=at, y=0.0, z=0.0))
        for name, value in tags.items():
            setattr(self, name, value)

    def addProperty(self, _type, name, *_rest):
        self.PropertiesList.append(name)

    def removeProperty(self, name):
        delattr(self, name)


class _Document:
    def __init__(self, path):
        self.FileName, self.Objects = path, []

    def add(self, name, **options):
        self.Objects.append(_Object(self, name, **options))
        return self.Objects[-1]

    def addObject(self, _type, name):
        return self.add(name)

    def recompute(self):
        pass


class PanelTest(unittest.TestCase):
    def setUp(self):
        saved = {name: sys.modules.get(name) for name in FAKES}

        def restore():
            for name, module in saved.items():
                sys.modules.pop(name, None)
                if module is not None:
                    sys.modules[name] = module

        self.addCleanup(restore)
        core, widgets, pyside = types.ModuleType("QtCore"), types.ModuleType("QtWidgets"), types.ModuleType("PySide")
        core.QThread, core.Signal = object, lambda *_a: None
        widgets.QDockWidget, widgets.QTableWidget = object, object
        widgets.QMessageBox = mock.Mock(Yes=1, **{"question.return_value": 1})
        pyside.QtCore, pyside.QtWidgets = core, widgets
        self.freecad = types.ModuleType("FreeCAD")
        self.freecad.Vector = lambda *xyz: xyz
        self.part = types.ModuleType("Part")
        self.part.makePolygon = lambda points: mock.Mock(Length=1.0)
        for name, module in (("FreeCAD", self.freecad), ("FreeCADGui", types.ModuleType("FreeCADGui")), ("Part", self.part),
                             ("PySide", pyside), ("PySide.QtCore", core), ("PySide.QtWidgets", widgets)):
            sys.modules[name] = module
        sys.modules.pop("madakecad_link.panel", None)
        panel = importlib.import_module("madakecad_link.panel")
        self.widget = panel.LinkDockWidget.__new__(panel.LinkDockWidget)
        self.widget._client = mock.Mock()
        self.widget._status = mock.Mock()
        self.widget.refresh = lambda: None
        self.question = widgets.QMessageBox.question
        self.document("/a.FCStd")

    def document(self, *paths):
        documents = [_Document(p) for p in paths]
        self.freecad.ActiveDocument = documents[0]
        self.freecad.listDocuments = lambda: {str(i): d for i, d in enumerate(documents)}
        return documents

    def links(self, *links, wires=()):
        self.widget._snapshot = {"project": {
            "mech_links": [{"entity_id": e, "fcstd_path": p, "object_name": n} for e, p, n in links],
            "sheets": [{"id": "s1", "entities": {w: {"kind": "wire", "id": w} for w in wires}}],
        }}

    def sent(self):
        return [c for call in self.widget._client.post_commands.call_args_list for c in call.args[0]]

    def message(self):
        return self.widget._status.setText.call_args.args[0]

    def test_unlinking_a_route_leaves_a_route_of_the_same_name_in_another_document_alone(self):
        """Unlinking a route takes the connection off that route only; a route with the same name in another open document keeps its connection.
        経路の対応付けを解除すると、その経路の接続だけが外れ、開いている別のドキュメントの同じ名前の経路は変わらない。"""
        first, second = self.document("/a.FCStd", "/b.FCStd")
        mine = first.add("Route_1", madake_connection="x")
        other = second.add("Route_1", madake_connection="y")
        self.links(("w1", "/a.FCStd", "Route_1"))
        row = types.SimpleNamespace(entity_id="w1", linked_object="Route_1")
        self.widget._selected_row = lambda _table, _rows: row
        self.widget.unlink_selected(None, None)
        self.assertFalse(getattr(mine, "madake_connection", ""))
        self.assertEqual(getattr(other, "madake_connection", ""), "y")

    def test_new_stubs_do_not_take_a_wire_that_another_route_is_linked_to(self):
        """A new stub is not registered on a wire that already has a route, so the link of the older route stays.
        新しいスタブは、既に経路がある配線には登録しない。前の経路の対応付けは残る。"""
        doc, = self.document("/a.FCStd")
        doc.add("K1", at=0.0)
        doc.add("K2", at=10.0)
        doc.add("K3", at=20.0)
        doc.add("Route_old", madake_connection=key_tag(key("k1", "k2")))
        self.links(("k1", "/a.FCStd", "K1"), ("k2", "/a.FCStd", "K2"), ("k3", "/a.FCStd", "K3"), ("w1", "/a.FCStd", "Route_old"))
        self.widget._client.connections.return_value = [connection("k1", "k2", "w1"), connection("k2", "k3", "w1")]
        self.widget.create_route_stubs()
        self.assertEqual(doc.Objects[-1].madake_connection, key_tag(key("k2", "k3")))
        self.assertEqual(self.sent(), [])

    def test_a_new_stub_replaces_the_link_of_a_route_that_was_deleted(self):
        """When the linked route was deleted from the document, the new stub becomes the route of the wire.
        対応付けた経路がドキュメントから削除されていれば、新しいスタブがその配線の経路になる。"""
        doc, = self.document("/a.FCStd")
        doc.add("K1", at=0.0)
        doc.add("K2", at=10.0)
        self.links(("k1", "/a.FCStd", "K1"), ("k2", "/a.FCStd", "K2"), ("w1", "/a.FCStd", "Route_gone"))
        self.widget._client.connections.return_value = [connection("k1", "k2", "w1")]
        self.widget.create_route_stubs()
        self.assertEqual([(c["type"], c["link"]["entity_id"], c["link"]["object_name"]) for c in self.sent()],
                         [("set_mech_link", "w1", "Route_k1")])

    def test_lengths_are_not_written_when_the_connections_cannot_be_read(self):
        """When MadakeCAD does not answer with its connections, no length is written and the reason is shown.
        MadakeCADから接続の一覧を読めないときは、長さを1つも書き込まず、理由を表示する。"""
        doc, = self.document("/a.FCStd")
        doc.add("Route_1", madake_connection=key_tag(key("k1", "k2")))
        doc.add("Route_2", madake_id="w2")
        self.links(wires=["w2"])
        self.widget._client.connections.side_effect = LinkError("no answer")
        self.widget.write_back_lengths()
        self.assertEqual(self.sent(), [])
        self.question.assert_not_called()
        self.assertIn("no answer", self.message())

    def test_routes_without_a_connection_are_named_after_the_write_back(self):
        """The other lengths are written, and the status names every route whose connection is not in MadakeCAD.
        ほかの長さは書き込み、MadakeCADに接続がない経路の名前を表示する。"""
        doc, = self.document("/a.FCStd")
        doc.add("Route_1", length=420.0, madake_connection=key_tag(key("k1", "k2")))
        doc.add("Route_9", madake_connection=key_tag(key("k8", "k9")))
        self.links()
        self.widget._client.connections.return_value = [connection("k1", "k2", "w1")]
        self.widget.write_back_lengths()
        self.assertEqual([c["lengths"] for c in self.sent()], [[{"key": key("k1", "k2"), "length_m": 0.42, "source": "freecad"}]])
        self.assertIn("Route_9", self.message())

    def test_an_older_madakecad_still_gets_the_lengths_of_wire_routes(self):
        """With a MadakeCAD that has no connection list, routes tagged with a wire are written and the others are named.
        接続の一覧がない以前のMadakeCADには、配線の経路の長さを書き込み、接続の経路の名前を表示する。"""
        doc, = self.document("/a.FCStd")
        doc.add("Route_1", madake_connection=key_tag(key("k1", "k2")))
        doc.add("Route_2", madake_id="w2")
        self.links(wires=["w2"])
        self.widget._client.connections.return_value = None
        self.widget.write_back_lengths()
        self.assertIn("set_wire_lengths", [c["type"] for c in self.sent()])
        self.assertNotIn("set_connection_lengths", [c["type"] for c in self.sent()])
        self.assertIn("Route_1", self.message())


class StatusLineTest(PanelTest):
    """The status line keeps the result of the last action."""

    def test_result_survives_the_live_refresh(self):
        """The result of an action stays in the status line when the panel reloads the overview, until the next action or Refresh.
        操作の結果は、パネルが概要を読み直してもステータス行に残り、次の操作か［Refresh］で消える。"""
        del self.widget.refresh
        self.widget._client.project.return_value = {"revision": 1, "project": {"sheets": []}}
        self.widget._follower = mock.Mock()
        self.widget._sheets = mock.Mock(**{"currentData.return_value": None, "findData.return_value": -1})
        self.widget._table = mock.Mock()
        self.widget.load_links = lambda: None
        self.widget._report("Synced 2 placement(s)")
        self.widget.refresh()
        self.assertIn("Synced 2 placement(s)", self.message())
        self.assertIn("\n", self.message())
        self.widget._report("Select a part first")
        self.widget.refresh()
        self.assertNotIn("Synced", self.message())
        self.widget.refresh_clicked()
        self.assertNotIn("Select a part first", self.message())



if __name__ == "__main__":
    unittest.main()
