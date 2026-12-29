#!/usr/bin/env python3
"""Take the manual's pictures of the FreeCAD add-on (``manual/_images/freecad-*.png``).

``manual_shots.py`` drives a browser and cannot see FreeCAD. This script starts its own FreeCAD with
an empty user folder, loads the add-on from ``freecad-addon/``, clicks the real buttons of the panel
and saves ``widget.grab()`` with the numbered callouts of ``marks.js``. The numbers match the steps
of the pages under ``manual/how-to/freecad/``. No window appears on screen.

Start MadakeCAD with an empty user folder first: the script replaces the open drawing with a copy of
``manual/samples/10-conveyor-panel.mdkproj`` and writes invented parts to the parts database::

    python3 tools/manual/freecad_shots.py --port 9316

The same file runs twice: once as the launcher, and once inside FreeCAD (``MADAKE_SHOTS`` is set).
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import traceback
import urllib.request
from pathlib import Path

#: Paths that are shown in the pictures, so they must not contain a user name.
DEMO = Path("/tmp/madakecad-demo")
SAMPLE = "10-conveyor-panel.mdkproj"
#: Japanese sheet names, as the English copy of the sample has them.
ENGLISH = {"主回路": "Main Circuit", "制御回路": "Control Circuit"}
FREECAD = "/Applications/FreeCAD.app/Contents/Resources/bin/freecad"

#: part number -> (model file, box size in mm)
MODELS = {
    "SAMPLE-CB3P": ("cb3p.step", (75, 70, 130)),
    "SAMPLE-MC-24": ("mc.step", (65, 85, 90)),
    "SAMPLE-THR": ("thr.step", (65, 75, 60)),
    "SAMPLE-TB-4P": ("tb4p.step", (50, 40, 45)),
    "SAMPLE-MT075": ("motor.step", (200, 130, 130)),
}
OTHER_PARTS = ("SAMPLE-CB2P", "SAMPLE-TB-2P", "SAMPLE-PS24", "SAMPLE-FU2A", "SAMPLE-ES-B",
               "SAMPLE-PB-A", "SAMPLE-PB-B", "SAMPLE-RY-24", "SAMPLE-PL-24", "SAMPLE-PX-PNP", "SAMPLE-SV-24")


def launch(argv):
    """Prepare the demo data, then start FreeCAD with this file as its startup script."""
    import argparse

    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, required=True, help="port of the MadakeCAD started for the pictures")
    parser.add_argument("--freecad", default=FREECAD, help="FreeCAD executable")
    parser.add_argument("--lang", choices=("ja", "en"), default="ja", help="the manual the pictures are for")
    args = parser.parse_args(argv)
    folder = "en" if args.lang == "en" else "."
    if args.port == 9310:
        parser.error("9310 is the port of the app in daily use; start another one for the pictures")

    root = Path(__file__).resolve().parents[2]
    api = f"http://127.0.0.1:{args.port}/api/v1"

    def post(path, body):
        request = urllib.request.Request(api + path, json.dumps(body).encode(), {"Content-Type": "application/json"})
        urllib.request.urlopen(request, timeout=20).read()

    DEMO.mkdir(parents=True, exist_ok=True)
    for part_no, model in [(p, m[0]) for p, m in MODELS.items()] + [(p, "") for p in OTHER_PARTS]:
        post("/parts", {"part_no": part_no, "maker": "Sample" if args.lang == "en" else "サンプル",
                        "name": "Sample part" if args.lang == "en" else "見本の部品",
                        "model_3d": str(DEMO / "models" / model) if model else ""})
    shutil.copy(root / "manual" / "samples" / folder / SAMPLE, DEMO / "conveyor-panel.mdkproj")
    post("/load", {"path": str(DEMO / "conveyor-panel.mdkproj")})

    with tempfile.TemporaryDirectory(prefix="freecad-shots-") as home:
        mod = Path(home, "Mod")
        mod.mkdir()
        (mod / "MadakeCADLink").symlink_to(root / "freecad-addon")
        env = dict(os.environ, HOME=home, FREECAD_USER_HOME=home, PYTHONDONTWRITEBYTECODE="1",
                   MADAKE_SHOTS=str(root / "manual" / "_images" / folder), MADAKE_SHOTS_LANG=args.lang,
                   MADAKE_SHOTS_PORT=str(args.port))
        log = Path(home, "freecad.log")
        report = DEMO / "shots-report.txt"
        report.unlink(missing_ok=True)
        with log.open("w") as out:
            language = "English" if args.lang == "en" else "Japanese"
            Path(home, "user.cfg").write_text(
                '<?xml version="1.0" encoding="UTF-8" standalone="no" ?>\n<FCParameters><FCParamGroup Name="Root">'
                '<FCParamGroup Name="BaseApp"><FCParamGroup Name="Preferences"><FCParamGroup Name="General">'
                f'<FCText Name="Language">{language}</FCText>'
                "</FCParamGroup></FCParamGroup></FCParamGroup></FCParamGroup></FCParameters>\n", encoding="utf-8")
            subprocess.run([args.freecad, "--user-cfg", f"{home}/user.cfg", "--system-cfg", f"{home}/system.cfg",
                            str(Path(__file__).resolve())], env=env, cwd=home, stdin=subprocess.DEVNULL,
                           stdout=out, stderr=subprocess.STDOUT, timeout=240, check=False)
        print(report.read_text() if report.exists() else log.read_text()[-4000:])
        return 0 if report.exists() and report.read_text().rstrip().endswith("DONE") else 1


def take_shots():
    """Runs inside FreeCAD: drive the panel and save one picture per page step."""
    import FreeCAD
    import FreeCADGui
    import Part
    from PySide import QtCore, QtGui, QtWidgets

    images = Path(os.environ["MADAKE_SHOTS"])
    sheet = ENGLISH if os.environ["MADAKE_SHOTS_LANG"] == "en" else {name: name for name in ENGLISH}
    port = int(os.environ["MADAKE_SHOTS_PORT"])
    report = DEMO / "shots-report.txt"
    report.write_text("")
    app = QtWidgets.QApplication.instance()
    mw = FreeCADGui.getMainWindow()

    def note(text):
        with report.open("a") as out:
            out.write(f"{text}\n")

    class Offscreen(QtCore.QObject):
        """Keeps every window (popup, message box) off the screen while it can still be grabbed."""

        def eventFilter(self, obj, event):
            if event.type() == QtCore.QEvent.Polish and isinstance(obj, QtWidgets.QWidget) and obj.isWindow():
                obj.setAttribute(QtCore.Qt.WA_DontShowOnScreen, True)
            return False

    def wait(ms=700):
        loop = QtCore.QEventLoop()
        QtCore.QTimer.singleShot(ms, loop.quit)
        loop.exec_()

    def grab(widget):
        """The widget at one pixel per point, also on a Retina display."""
        picture = widget.grab()
        picture = picture.scaled(widget.width(), widget.height(), QtCore.Qt.IgnoreAspectRatio,
                                 QtCore.Qt.SmoothTransformation)
        picture.setDevicePixelRatio(1.0)
        return picture

    def rect_of(widget, inside, local=None):
        local = local or widget.rect()
        return QtCore.QRect(widget.mapTo(inside, local.topLeft()), local.size())

    def save(name, picture, marks):
        """Draw the callouts of marks.js (frame, round badge) and write the picture."""
        painter = QtGui.QPainter(picture)
        painter.setRenderHint(QtGui.QPainter.Antialiasing)
        color = QtGui.QColor("#d9480f")
        for number, rect, place in marks:
            painter.setBrush(QtCore.Qt.NoBrush)
            painter.setPen(QtGui.QPen(color, 3))
            painter.drawRoundedRect(rect.adjusted(-4, -4, 4, 4), 3, 3)
            left, top = rect.left() - 3, rect.top() - 3
            x, y = {
                "corner": (left - 26, top - 26),
                "top": (left, top - 28),
                "top_right": (rect.right() - 22, top - 28),
                "bottom": (left, rect.bottom() + 7),
                "left": (left - 30, rect.center().y() - 13),
                "right": (rect.right() + 9, rect.center().y() - 13),
            }[place]
            x = max(3, min(x, picture.width() - 29))
            y = max(3, min(y, picture.height() - 29))
            painter.setPen(QtCore.Qt.NoPen)
            painter.setBrush(QtGui.QColor("white"))
            painter.drawEllipse(QtCore.QRect(x - 3, y - 3, 32, 32))
            painter.setBrush(color)
            painter.drawEllipse(QtCore.QRect(x, y, 26, 26))
            font = QtGui.QFont(app.font())
            font.setPixelSize(14)
            font.setBold(True)
            painter.setFont(font)
            painter.setPen(QtGui.QColor("white"))
            painter.drawText(QtCore.QRect(x, y, 26, 26), QtCore.Qt.AlignCenter, str(number))
        painter.end()
        target = images / f"{name}.png"
        if not picture.save(str(target)):
            raise OSError(f"cannot write {target}")
        if target.stat().st_size > 150_000:  # a whole window: 256 colours are enough and much smaller
            picture.toImage().convertToFormat(QtGui.QImage.Format_Indexed8,
                                              QtCore.Qt.ThresholdDither).save(str(target))
        note(f"{name}.png {picture.width()}x{picture.height()}")

    offscreen = Offscreen()
    app.installEventFilter(offscreen)
    mw.hide()
    mw.setAttribute(QtCore.Qt.WA_DontShowOnScreen, True)
    mw.resize(1440, 900)
    mw.show()

    models = DEMO / "models"
    models.mkdir(parents=True, exist_ok=True)
    for file_name, size in MODELS.values():
        Part.makeBox(*size).exportStep(str(models / file_name))

    FreeCADGui.activateWorkbench("MadakeCADLinkWorkbench")
    wait(1500)
    dock = mw.findChild(QtWidgets.QDockWidget, "MadakeCADLinkPanel")
    mw.resizeDocks([dock], [760], QtCore.Qt.Horizontal)
    wait()

    button = {b.text(): b for b in dock.findChildren(QtWidgets.QPushButton) if b.text() != "Unlink"}
    port_box = dock.findChild(QtWidgets.QSpinBox)
    sheets = dock.findChild(QtWidgets.QComboBox)
    tabs = dock.findChild(QtWidgets.QTabWidget)
    netlist = tabs.widget(0)
    parts = tabs.widget(1).findChild(QtWidgets.QTableWidget)
    wires = tabs.widget(2).findChild(QtWidgets.QTableWidget)

    def status():
        return next(t for t in (w.text() for w in dock.findChildren(QtWidgets.QLabel)) if t not in ("Port", "Sheet"))

    def tab_rect(index, inside):
        bar = tabs.tabBar()
        return rect_of(bar, inside, bar.tabRect(index))

    def row_of(table, sheet, reference=None):
        for r in range(table.rowCount()):
            if table.item(r, 0).text() == sheet and (reference is None or table.item(r, 1).text() == reference):
                return r
        raise LookupError(f"no row {sheet} {reference}")

    def row_rect(table, row, inside):
        width = sum(table.columnWidth(c) for c in range(table.columnCount()))
        local = QtCore.QRect(0, table.rowViewportPosition(row), min(width, table.viewport().width()), table.rowHeight(row))
        return rect_of(table.viewport(), inside, local)

    def fit(table, stretch):
        """Widen the columns to their text, as a user would by dragging the borders."""
        for c in range(table.columnCount()):
            if c != stretch:
                table.resizeColumnToContents(c)

    def select(table, row):
        table.selectRow(row)
        table.scrollToItem(table.item(row, 0))
        wait()

    def zoom(view):
        """Show the whole model, then closer: fitAll leaves it small in the narrow view next to the panel."""
        view.fitAll()
        wait(1200)
        for _step in range(2):
            view.zoomIn()
            wait(400)

    # ---- install-addon: the workbench list -------------------------------
    combo = next(c for c in mw.findChildren(QtWidgets.QComboBox) if c.findText("MadakeCAD Link") >= 0 and c.isVisible())
    combo.setMaxVisibleItems(combo.count())
    combo.showPopup()
    wait()
    view = combo.view()
    popup = view.window()
    picture = grab(mw)
    origin = rect_of(combo, mw).bottomLeft() + QtCore.QPoint(0, 2)
    painter = QtGui.QPainter(picture)
    painter.drawPixmap(origin, grab(popup))
    painter.setPen(QtGui.QColor("#8a8a8a"))
    painter.drawRect(QtCore.QRect(origin, popup.size()))
    painter.end()
    item = view.visualRect(view.model().index(combo.findText("MadakeCAD Link"), combo.modelColumn()))
    item = rect_of(view.viewport(), popup, item).translated(origin)
    combo.hidePopup()
    save("freecad-install-workbench", picture, [(5, item, "right")])

    # ---- a document with a saved path, then connect ----------------------
    doc = FreeCAD.newDocument("panel")
    doc.saveAs(str(DEMO / "panel.FCStd"))
    port_box.setValue(port)
    button["Connect"].click()
    wait(1500)
    note(f"status: {status()}")
    sheets.setCurrentIndex(sheets.findText(sheet["主回路"], QtCore.Qt.MatchStartsWith))
    wait()
    # The pictures show the default port of the app; the connection stays on the port used here.
    port_box.setValue(9310)
    fit(netlist, 3)
    save("freecad-connect-panel", grab(dock), [
        (2, rect_of(port_box, dock), "top"),
        (3, rect_of(button["Connect"], dock), "top"),
        (4, rect_of(sheets, dock), "bottom"),
    ])

    # ---- link-parts: insert a 3D model -----------------------------------
    tabs.setCurrentIndex(1)
    wait()
    select(parts, row_of(parts, sheet["主回路"], "CB1"))
    button["Insert 3D model"].click()
    wait(1500)
    note(f"status: {status()}")
    row = row_of(parts, sheet["主回路"], "CB1")
    select(parts, row)
    fit(parts, 3)
    wait()
    save("freecad-parts-insert", grab(dock), [
        (1, tab_rect(1, dock), "bottom"),
        (2, row_rect(parts, row, dock), "left"),
        (3, rect_of(button["Insert 3D model"], dock), "top"),
    ])

    # ---- link-parts: link an object that is already placed ----------------
    doc.getObject("CB1").Placement.Base = FreeCAD.Vector(0, 0, 250)
    box = doc.addObject("Part::Box", "Contactor")
    box.Length, box.Width, box.Height = MODELS["SAMPLE-MC-24"][1]
    box.Placement.Base = FreeCAD.Vector(150, 0, 100)
    doc.recompute()
    view3d = FreeCADGui.ActiveDocument.ActiveView
    view3d.viewFront()
    view3d.viewAxonometric()
    zoom(view3d)
    row = row_of(parts, sheet["制御回路"], "K1")
    select(parts, row)
    FreeCADGui.Selection.clearSelection()
    FreeCADGui.Selection.addSelection(box)
    wait()
    button["Link selected object"].click()
    wait(1500)
    note(f"status: {status()}")
    row = row_of(parts, sheet["制御回路"], "K1")
    select(parts, row)
    fit(parts, 3)
    wait()

    def highlighted(picture):
        """Where the selected object is drawn: the box around the highlight colour inside the 3D view."""
        area = rect_of(view3d.graphicsView().viewport(), mw)
        image = picture.toImage()
        xs, ys = [], []
        for x in range(area.left(), area.right()):
            for y in range(area.top(), area.bottom()):
                c = image.pixelColor(x, y)
                if c.red() < 90 and c.green() > 180 and c.blue() > 180:
                    xs.append(x)
                    ys.append(y)
        return QtCore.QRect(min(xs), min(ys), max(xs) - min(xs) + 1, max(ys) - min(ys) + 1)

    picture = grab(mw)
    save("freecad-parts-link", picture, [
        (1, row_rect(parts, row, mw), "left"),
        (2, highlighted(picture), "corner"),
        (3, rect_of(button["Link selected object"], mw), "top_right"),
    ])

    # ---- the other parts of the main circuit ------------------------------
    for reference, position in (("F1", (150, 0, -60)), ("X1", (0, 0, -60)), ("M1", (300, 0, -100))):
        select(parts, row_of(parts, sheet["主回路"], reference))
        button["Insert 3D model"].click()
        wait(1500)
        note(f"status: {status()}")
        doc.getObject(reference).Placement.Base = FreeCAD.Vector(*position)
    doc.recompute()
    FreeCADGui.Selection.clearSelection()

    # ---- route-wires -----------------------------------------------------
    tabs.setCurrentIndex(2)
    wait()
    button["Create route stubs"].click()
    wait(2000)
    note(f"status: {status()}")
    FreeCADGui.Selection.clearSelection()
    view3d.viewFront()
    zoom(view3d)
    for obj in doc.Objects:
        if obj.Name.startswith("Route_"):
            obj.ViewObject.LineWidth = 3
    wait()
    wires.scrollToTop()
    fit(wires, 4)
    wait()
    save("freecad-wires-stubs", grab(mw), [
        (1, tab_rect(2, mw), "right"),
        (2, rect_of(button["Create route stubs"], mw), "top_right"),
    ])

    # ---- write-back-lengths: the confirmation -----------------------------
    measure = button["Measure routes → write back lengths"]
    shot = {}

    def confirm():
        box_ = app.activeModalWidget()
        if not isinstance(box_, QtWidgets.QMessageBox):
            QtCore.QTimer.singleShot(200, confirm)
            return
        try:
            box_.setAttribute(QtCore.Qt.WA_DontShowOnScreen, True)
            yes = box_.button(QtWidgets.QMessageBox.Yes)
            note(f"dialog: title={box_.windowTitle()!r} yes={yes.text()!r} text={box_.text()!r}")
            picture = grab(dock)
            corner = QtCore.QPoint((dock.width() - box_.width()) // 2, (dock.height() - box_.height()) // 2)
            painter = QtGui.QPainter(picture)
            painter.drawPixmap(corner, grab(box_))
            painter.setPen(QtGui.QPen(QtGui.QColor("#555555"), 1))
            painter.drawRect(QtCore.QRect(corner, box_.size()))
            painter.end()
            shot["args"] = (picture, [
                (2, rect_of(measure, dock), "top"),
                (3, rect_of(yes, box_).translated(corner), "bottom"),
            ])
        finally:
            yes.click()

    QtCore.QTimer.singleShot(700, confirm)
    measure.click()
    save("freecad-writeback-confirm", *shot["args"])
    wait(1500)
    note(f"status: {status()}")

    # ---- sync-placements --------------------------------------------------
    tabs.setCurrentIndex(1)
    box.Placement = FreeCAD.Placement(FreeCAD.Vector(150, 0, 100), FreeCAD.Rotation(FreeCAD.Vector(0, 0, 1), 90))
    doc.recompute()
    wait()
    button["Sync placements"].click()
    wait(1500)
    note(f"status: {status()}")
    parts.clearSelection()
    parts.scrollToItem(parts.item(row_of(parts, sheet["主回路"], "CB1"), 0), QtWidgets.QAbstractItemView.PositionAtTop)
    fit(parts, 3)
    wait()
    save("freecad-placement-sync", grab(dock), [
        (1, tab_rect(1, dock), "bottom"),
        (2, rect_of(button["Sync placements"], dock), "top"),
    ])
    note("DONE")


def run_in_freecad():
    try:
        take_shots()
    except Exception:
        with (DEMO / "shots-report.txt").open("a") as out:
            out.write(traceback.format_exc())
    os._exit(0)  # no "save changes?" dialog, nothing written outside the temporary user folder


if os.environ.get("MADAKE_SHOTS"):
    from PySide import QtCore

    QtCore.QTimer.singleShot(3000, run_in_freecad)
elif __name__ == "__main__":
    sys.exit(launch(sys.argv[1:]))
