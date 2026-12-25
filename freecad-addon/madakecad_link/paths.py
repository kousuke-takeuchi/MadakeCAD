"""Where the add-on's own files are.

FreeCAD runs ``InitGui.py`` with ``exec`` and does not define ``__file__`` there
(src/Gui/FreeCADGuiInit.py), so the workbench cannot find its folder from its own file.
This module is imported normally, which gives it a ``__file__`` to start from.
"""

from __future__ import annotations

import os

#: The add-on folder (the one that holds InitGui.py, package.xml and resources/).
ADDON_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

#: The workbench and command icon.
ICON_PATH = os.path.join(ADDON_DIR, "resources", "madakecad_link.svg")
