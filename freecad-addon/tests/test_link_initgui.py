"""Workbench registration specification tests: InitGui.py is run the way FreeCAD runs it."""

import sys
import types
import unittest
from pathlib import Path

ADDON_DIR = Path(__file__).resolve().parents[1]

# FreeCAD 1.0 runs an add-on's InitGui.py with `exec(compile(source, path, "exec"))` inside a
# function of its own start-up script (src/Gui/FreeCADGuiInit.py, RunInitGuiPy): no globals are
# passed and `__file__` is not set. The runner below does the same from a namespace that holds
# nothing but the builtins, so a name InitGui.py does not define itself is an error here too.
_RUNNER_SOURCE = """
def run_init_gui(Dir, InstallFile):
    with open(InstallFile, 'rt', encoding='utf-8') as f:
        exec(compile(f.read(), InstallFile, 'exec'))
"""


class _FakeWorkbench:
    def __init__(self):
        self.toolbars = []
        self.menus = []

    def appendToolbar(self, name, commands):
        self.toolbars.append((name, list(commands)))

    def appendMenu(self, name, commands):
        self.menus.append((name, list(commands)))


def _fake_freecadgui():
    module = types.ModuleType("FreeCADGui")
    module.Workbench = _FakeWorkbench
    module.workbenches = []
    module.commands = {}
    module.addWorkbench = module.workbenches.append
    module.listCommands = lambda: list(module.commands)
    module.addCommand = module.commands.__setitem__
    return module


class InitGuiTest(unittest.TestCase):
    def setUp(self):
        self.gui = _fake_freecadgui()
        self._saved_modules = {name: sys.modules.get(name) for name in ("FreeCADGui", "madakecad_link.commands")}
        sys.modules["FreeCADGui"] = self.gui
        sys.modules.pop("madakecad_link.commands", None)
        # The package keeps the submodule as an attribute too; without this a second
        # `from madakecad_link import commands` would return the one bound to an earlier fake.
        package = sys.modules.get("madakecad_link")
        if package is not None and hasattr(package, "commands"):
            delattr(package, "commands")
        # FreeCAD puts the add-on folder on sys.path before it runs Init.py and InitGui.py
        # (src/App/FreeCADInit.py: `sys.path.insert(0,Dir)`).
        self._saved_path = list(sys.path)
        sys.path.insert(0, str(ADDON_DIR))

    def tearDown(self):
        sys.path[:] = self._saved_path
        for name, module in self._saved_modules.items():
            if module is None:
                sys.modules.pop(name, None)
            else:
                sys.modules[name] = module

    def _run_init_gui(self):
        namespace = {"__builtins__": __builtins__}
        exec(_RUNNER_SOURCE, namespace)
        namespace["run_init_gui"](str(ADDON_DIR), str(ADDON_DIR / "InitGui.py"))
        return self.gui.workbenches

    def test_the_workbench_registers_when_freecad_runs_initgui_without_a_file_name(self):
        """FreeCAD runs InitGui.py without telling it its own file name; the workbench still registers, and its icon is the file shipped in the add-on's resources folder.
        FreeCADはInitGui.pyに自身のファイル名を渡さずに実行する。その場合もワークベンチは登録され、アイコンはアドオンのresourcesフォルダにあるファイルを指す。"""
        workbenches = self._run_init_gui()
        self.assertEqual(len(workbenches), 1)
        icon = Path(workbenches[0].Icon)
        self.assertEqual(icon, ADDON_DIR / "resources" / "madakecad_link.svg")
        self.assertTrue(icon.is_file())

    def test_opening_the_workbench_puts_its_commands_on_a_toolbar_and_a_menu(self):
        """When the workbench is first opened, its commands are registered once and placed on the "MadakeCAD Link" toolbar and menu.
        ワークベンチを最初に開くと、コマンドが1回だけ登録され、「MadakeCAD Link」のツールバーとメニューに並ぶ。"""
        workbench = self._run_init_gui()[0]
        workbench.Initialize()
        names = ["MadakeCAD_ShowPanel", "MadakeCAD_Refresh"]
        self.assertEqual(sorted(self.gui.commands), sorted(names))
        self.assertEqual(workbench.toolbars, [("MadakeCAD Link", names)])
        self.assertEqual(workbench.menus, [("MadakeCAD Link", names)])


if __name__ == "__main__":
    unittest.main()
