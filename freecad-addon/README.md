# MadakeCAD Link (FreeCAD add-on)

[日本語](README.ja.md)

A FreeCAD 1.0+ workbench that talks to a **running MadakeCAD** over its Link API
(`http://127.0.0.1:9310/api/v1`). Milestone M5-1 (skeleton): connection settings, project
overview and a netlist view that follows drawing edits live. Part linking and wire-length
write-back come with M5-2 (see `docs/internal/specs/m5-freecad.md`).

## Install

Copy or symlink this folder into FreeCAD's `Mod` directory, then restart FreeCAD:

| OS | `Mod` directory |
|---|---|
| Linux | `~/.local/share/FreeCAD/Mod/` (or `~/.FreeCAD/Mod/`) |
| macOS | `~/Library/Application Support/FreeCAD/Mod/` |
| Windows | `%APPDATA%\FreeCAD\Mod\` |

```bash
ln -s /path/to/MadakeCAD/freecad-addon ~/.local/share/FreeCAD/Mod/MadakeCADLink
```

Registration with the FreeCAD Addon Manager is planned for the open-source release (M6).

## Use

1. Start MadakeCAD (the Link API is live while the app runs).
2. In FreeCAD pick the **MadakeCAD Link** workbench. The panel docks on the right.
3. Set the port (default 9310) and press **Connect**. The status line shows the project name,
   revision and entity counts; the table lists the nets of the selected sheet
   (net name, wire number, label, pins as `K1:A1, TB1:3`, wire count).
   The result of an action appears under that overview and stays until the next action,
   **Refresh** or **Connect**.
4. **Follow live** (on by default) subscribes to MadakeCAD's event stream and reloads the view
   when the shown sheet changes. **Refresh** reloads on demand.
5. **Parts** tab (M5-2): select a part and press **Insert 3D model** (STEP/IGES/BREP or FCStd from
   the parts database's `model_3d`, registered in MadakeCAD from the *3D model* row of the properties panel); the object gets a `madake_id` property and the link is stored
   in MadakeCAD. **Link selected object** ties an object you placed yourself; **Unlink** removes a link and takes the `madake_id` property off the object, so the next length write-back does not link it again.
6. **Wires** tab (M5-2): **Link selected route** ties a Draft Wire (any shape) to a wire, then
   **Measure routes → write back lengths** measures every linked route and writes the lengths to
   MadakeCAD (source `freecad`, **one undo step** — the whole write-back is posted as one batch)
   after a confirmation.
7. **Create route stubs** (Wires tab, M5-3) draws a straight line for every connection (one
   conductor between two terminals) between two linked parts, as a starting point for the real route.
   The route carries the connection key (`madake_connection`), and **Measure routes** writes its length
   to that connection (`set_connection_lengths`). With a MadakeCAD older than the connection list, the
   stubs are made per wire and tagged with `madake_id` as before; routes made that way keep working. Parts that still sit at the same position cannot be joined by a line, so
   those wires are named in the status line instead. Selecting a net in the **Netlist** tab highlights
   its parts and routes in the 3D view; **Sync placements** (Parts tab) writes each linked object's
   placement to MadakeCAD for the panel layout (one undo step; only rotations about Z are stored,
   objects tilted about another axis are stored with 0° and reported).

## Layout

- `InitGui.py` — workbench registration (toolbar/menu with *MadakeCAD Link panel* and *Refresh*)
- `madakecad_link/client.py` — Link API client (REST + SSE, standard library only)
- `madakecad_link/model.py`, `events.py`, `settings.py`, `linking.py`, `routes.py` — pure helpers (netlist rows, live follow, port, part/wire rows and the link / write-back commands), unit-tested without FreeCAD
- `madakecad_link/panel.py`, `commands.py` — Qt panel and commands (FreeCAD only)
- `tests/` — `python3 -m unittest discover -s freecad-addon/tests` (also run in CI; every test doubles as a specification clause in `docs/13-specification.md`)

Writes from FreeCAD always go through `POST /api/v1/commands`, i.e. MadakeCAD's Command
engine — the add-on never touches the drawing model directly.
