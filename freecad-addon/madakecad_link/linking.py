"""Part linking and wire-length write-back (M5-2), pure helpers.

Keys: MadakeCAD UUIDs (device id for a part, entity id for a wire). FreeCAD objects carry the same UUID in a ``madake_id``
property; MadakeCAD keeps ``Project.mech_links``. Every write is a Command sent through
``POST /api/v1/commands`` — ``set_mech_link`` / ``remove_mech_link`` / ``set_wire_lengths``.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from datetime import datetime, timezone

#: 3D model files the add-on can insert directly (STEP / IGES / BREP via Part.read).
MODEL_EXTENSIONS = (".step", ".stp", ".iges", ".igs", ".brep", ".brp")
#: FreeCAD documents are merged rather than read as a shape.
FCSTD_EXTENSIONS = (".fcstd",)
#: Symbols that stand for the device itself when its contacts are drawn separately.
COIL_SYMBOLS = ("relay_coil", "timer_on_coil", "timer_off_coil")


def model_kind(path: str) -> str:
    """``"shape"`` for STEP/IGES/BREP, ``"fcstd"`` for FreeCAD documents, ``""`` otherwise."""
    lower = (path or "").lower()
    if lower.endswith(MODEL_EXTENSIONS):
        return "shape"
    if lower.endswith(FCSTD_EXTENSIONS):
        return "fcstd"
    return ""


@dataclass
class PartRow:
    entity_id: str
    sheet_id: str
    sheet_name: str
    reference: str
    part_no: str
    model_3d: str
    linked_object: str
    #: ids of the symbols that draw this part (an older MadakeCAD or add-on stored these instead of the device id)
    aliases: tuple = ()


@dataclass
class WireRow:
    entity_id: str
    sheet_id: str
    sheet_name: str
    net: str
    length_m: float | None
    length_source: str
    linked_object: str


def _symbols(snapshot: dict):
    """``(sheet, symbol)`` for every symbol of every sheet."""
    for sheet in (snapshot.get("project") or {}).get("sheets") or []:
        for entity in (sheet.get("entities") or {}).values():
            if entity.get("kind") == "symbol":
                yield sheet, entity


def links_by_entity(snapshot: dict) -> dict:
    """``id → mech_link`` from a ``GET /project`` snapshot.

    Parts are linked by device id; the link is also listed under every symbol id of the
    device, because nets name symbols. A link stored with a symbol id (older versions)
    is listed under its device in the same way.
    """
    project = snapshot.get("project") or {}
    links = {link.get("entity_id"): link for link in project.get("mech_links") or []}
    members: dict = {}
    for _sheet, symbol in _symbols(snapshot):
        if symbol.get("device"):
            members.setdefault(symbol["device"], []).append(symbol.get("id"))
    for device, ids in members.items():
        found = links.get(device) or next((links[i] for i in ids if i in links), None)
        if found:
            for key in (device, *ids):
                links.setdefault(key, found)
    return links


def _designations(snapshot: dict, placed_ids) -> dict:
    """``device id → =function+location-reference`` for the placed devices that the reference alone cannot tell apart.

    Empty when the drawing already shows function and location, or when no reference is shared.
    """
    project = snapshot.get("project") or {}
    if project.get("tag_style") == "aspects":
        return {}
    by_product: dict = {}
    for key in placed_ids:
        tag = ((project.get("devices") or {}).get(key) or {}).get("tag") or {}
        if tag.get("product"):
            function, location = tag.get("function") or "", tag.get("location") or ""
            name = (f"={function}" if function else "") + (f"+{location}" if location else "") + f"-{tag['product']}"
            by_product.setdefault(tag["product"], {})[key] = name
    return {key: name for names in by_product.values() if len(set(names.values())) > 1 for key, name in names.items()}


def part_rows(snapshot: dict, parts: list) -> list:
    """One row per device (per symbol with an older MadakeCAD), with the 3D model path of its part (matched by part number = symbol value) and the linked FreeCAD object, if any.

    The row shows the coil of the relay or timer if the device has one, else its first symbol in sheet order.
    """
    models = {p.get("part_no"): p.get("model_3d") or "" for p in parts or []}
    links = links_by_entity(snapshot)
    groups: dict = {}
    for sheet, symbol in _symbols(snapshot):
        groups.setdefault(symbol.get("device") or symbol.get("id", ""), []).append((sheet, symbol))
    designations = _designations(snapshot, groups)
    rows = []
    for key, placed in groups.items():
        placed.sort(key=lambda p: p[1].get("symbol_id") not in COIL_SYMBOLS)  # stable: sheet order otherwise
        sheet, main = placed[0]
        part_no = next((s.get("value") for _sheet, s in placed if s.get("value")), "")
        rows.append(
            PartRow(
                entity_id=key,
                sheet_id=sheet.get("id", ""),
                sheet_name=sheet.get("name", ""),
                reference=designations.get(key) or main.get("reference") or "",
                part_no=part_no,
                model_3d=models.get(part_no, ""),
                linked_object=(links.get(key) or {}).get("object_name", ""),
                aliases=tuple(sorted(s.get("id", "") for _sheet, s in placed if s.get("id") != key)),
            )
        )
    rows.sort(key=lambda r: (r.sheet_name, r.reference))
    return rows


def wire_rows(snapshot: dict) -> list:
    """One row per wire on every sheet: net/wire number, current length and its source, linked route object."""
    links = links_by_entity(snapshot)
    rows = []
    for sheet in (snapshot.get("project") or {}).get("sheets") or []:
        for entity in (sheet.get("entities") or {}).values():
            if entity.get("kind") != "wire":
                continue
            rows.append(
                WireRow(
                    entity_id=entity.get("id", ""),
                    sheet_id=sheet.get("id", ""),
                    sheet_name=sheet.get("name", ""),
                    net=entity.get("net") or "",
                    length_m=entity.get("length_m"),
                    length_source=entity.get("length_source") or "manual",
                    linked_object=(links.get(entity.get("id")) or {}).get("object_name", ""),
                )
            )
    # 採番済み (線番/ネット名あり) を先に、その中は名前順。未採番は後ろにid順
    rows.sort(key=lambda r: (r.sheet_name, r.net == "", r.net, r.entity_id))
    return rows


def now_iso() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def placement_of(snapshot: dict, entity_id: str) -> dict | None:
    """The placement stored on an entity's link, if it has one (``None`` when unplaced)."""
    return (links_by_entity(snapshot).get(entity_id) or {}).get("placement") or None


def set_mech_link_command(
    entity_id: str,
    fcstd_path: str,
    object_name: str,
    synced_at: str | None = None,
    placement: dict | None = None,
) -> dict:
    """The ``set_mech_link`` command registering (or replacing) the link of one entity.

    ``set_mech_link`` replaces the whole link record, so the placement synced from
    FreeCAD (M5-3) has to be carried along or re-linking would erase it. Callers pass
    the placement the link already has (:func:`placement_of`) unless they are
    replacing it with a freshly measured one.
    """
    link = {
        "entity_id": entity_id,
        "fcstd_path": fcstd_path or "",
        "object_name": object_name,
        "synced_at": synced_at or now_iso(),
    }
    if placement:
        link["placement"] = placement
    return {"type": "set_mech_link", "link": link}


def remove_mech_link_command(entity_id: str) -> dict:
    return {"type": "remove_mech_link", "entity_id": entity_id}


def untag_objects(objects, entity_id: str, property_name: str = "madake_id", aliases: tuple = ()) -> list:
    """Take the MadakeCAD id off every FreeCAD object that carries ``entity_id`` or one of ``aliases``.

    Unlinking only removes the link stored in MadakeCAD. An object that kept its
    ``madake_id`` would be measured, and so linked again, by the next write-back.
    The property is removed where FreeCAD allows it (``removeProperty``, for properties
    added at run time) and emptied otherwise. One object that refuses both does not
    stop the others. Returns ``(changed, failed)``: the names of the objects whose id
    came off, and of those that still carry it.
    """
    changed = []
    failed = []
    if not entity_id:
        return changed, failed
    ids = {entity_id, *aliases}
    for obj in objects:
        current = getattr(obj, property_name, None)
        if current not in ids:
            continue
        removed = False
        remove = getattr(obj, "removeProperty", None)
        if remove is not None:
            try:
                remove(property_name)
                removed = getattr(obj, property_name, None) != current
            except Exception:  # FreeCAD refuses for locked or non-dynamic properties
                removed = False
        if not removed:
            try:
                setattr(obj, property_name, "")
            except Exception:  # read-only property: report it, go on with the rest
                failed.append(getattr(obj, "Name", ""))
                continue
        changed.append(getattr(obj, "Name", ""))
    return changed, failed


def linked_routes(objects, object_name: str, fcstd_path: str, property_name: str) -> list:
    """The route objects a wire's link points to, among the objects of every open document.

    Objects of different documents may share a name, so the document's file has to match
    too. A link made before the document was first saved has no path; it is followed only
    when a single tagged object has that name.
    """
    named = [o for o in objects if getattr(o, "Name", None) == object_name and getattr(o, property_name, "")]
    exact = [o for o in named if (o.Document.FileName or "") == (fcstd_path or "")]
    return exact or (named if not fcstd_path and len(named) == 1 else [])


def length_m_from_mm(length_mm: float) -> float:
    """FreeCAD shape lengths are millimetres; MadakeCAD stores metres rounded to 1 mm."""
    return round(float(length_mm) / 1000.0, 3)


def measurements_from_objects(objects: list, snapshot: dict) -> list:
    """Match FreeCAD objects to MadakeCAD wires.

    ``objects`` are ``(object_name, madake_id, length_mm)`` triples (what the panel reads
    from ``obj.madake_id`` and ``obj.Shape.Length``). Only ids that are wires in the
    project are kept; the result is ``[(sheet_id, wire_id, length_m, object_name)]``.
    """
    wires = {}
    for sheet in (snapshot.get("project") or {}).get("sheets") or []:
        for entity in (sheet.get("entities") or {}).values():
            if entity.get("kind") == "wire":
                wires[entity.get("id")] = sheet.get("id")
    out = []
    for object_name, madake_id, length_mm in objects:
        sheet_id = wires.get(madake_id)
        if sheet_id is None or length_mm is None:
            continue
        out.append((sheet_id, madake_id, length_m_from_mm(length_mm), object_name))
    return out


def key_tag(key: dict) -> str:
    """The connection key as the text stored on a route object (same key, same text)."""
    return json.dumps(key, sort_keys=True, separators=(",", ":"))


def connection_measurements(objects: list, connections: list) -> list:
    """Match route objects tagged with a connection key to connections that still exist.

    ``objects`` are ``(object_name, key_text, length_mm)`` triples; the result is
    ``[(key, length_m, object_name)]``.
    """
    keys = {key_tag(c.get("key")): c.get("key") for c in connections}
    return [
        (keys[tag], length_m_from_mm(length_mm), name)
        for name, tag, length_mm in objects
        if tag in keys and length_mm is not None
    ]


def connection_length_commands(measurements: list) -> list:
    """One ``set_connection_lengths`` command (source ``freecad``) for ``connection_measurements``."""
    lengths = [{"key": key, "length_m": length_m, "source": "freecad"} for key, length_m, _name in measurements]
    return [{"type": "set_connection_lengths", "lengths": lengths}] if lengths else []


def wire_length_commands(measurements: list) -> list:
    """One ``set_wire_lengths`` command per sheet (source ``freecad``), from
    ``[(sheet_id, wire_id, length_m, object_name)]``. Empty input → no commands."""
    per_sheet: dict = {}
    for sheet_id, wire_id, length_m, _name in measurements:
        per_sheet.setdefault(sheet_id, []).append({"wire_id": wire_id, "length_m": length_m, "source": "freecad"})
    return [{"type": "set_wire_lengths", "sheet_id": sheet_id, "lengths": lengths} for sheet_id, lengths in per_sheet.items()]


def link_commands_for_routes(measurements: list, fcstd_path: str, snapshot: dict) -> list:
    """``set_mech_link`` commands for route objects that are not linked yet (or linked to another object).

    A placement already stored on the wire's link is carried through, so measuring
    never erases it.
    """
    links = links_by_entity(snapshot)
    out = []
    for _sheet_id, wire_id, _length_m, object_name in measurements:
        current = links.get(wire_id) or {}
        if current.get("object_name") != object_name:
            out.append(
                set_mech_link_command(
                    wire_id,
                    fcstd_path,
                    object_name,
                    placement=current.get("placement") or None,
                )
            )
    return out
