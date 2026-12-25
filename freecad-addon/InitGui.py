# MadakeCAD Link add-on: workbench registration (FreeCAD 1.0+).
#
# The workbench is a thin shell: it registers the commands from
# madakecad_link/commands.py and puts them on a toolbar and a menu. All logic that can
# run without FreeCAD lives in madakecad_link/ and is unit-tested outside FreeCAD.
#
# How FreeCAD runs this file (src/Gui/FreeCADGuiInit.py) decides how it is written:
# - It is run with `exec(compile(source, path, "exec"))` inside a function, so `__file__`
#   is not defined. The add-on folder is found through the `madakecad_link` package,
#   which is importable because FreeCAD puts the add-on folder on `sys.path` first
#   (src/App/FreeCADInit.py).
# - Names bound at the top of this file are locals of that function. Code inside the
#   class and its methods cannot see them, so each of those imports what it needs.
# tests/test_link_initgui.py runs this file the same way.

import FreeCADGui  # type: ignore


class MadakeCADLinkWorkbench(FreeCADGui.Workbench):
    from madakecad_link.paths import ICON_PATH as Icon

    MenuText = "MadakeCAD Link"
    ToolTip = "Electrical–mechanical link to a running MadakeCAD (netlist view, live follow)"

    def Initialize(self):
        from madakecad_link import commands

        names = commands.register()
        self.appendToolbar("MadakeCAD Link", names)
        self.appendMenu("MadakeCAD Link", names)

    def Activated(self):
        from madakecad_link import commands

        commands.show_panel()

    def Deactivated(self):
        pass

    def GetClassName(self):
        return "Gui::PythonWorkbench"


FreeCADGui.addWorkbench(MadakeCADLinkWorkbench())
