#!/usr/bin/env python3
"""Take user-manual screenshots with numbered rectangle callouts.

Reads a shot list (``shots.yaml``), logs in as the role of each shot, opens its page, runs its
preparation steps, draws a numbered rectangle around each mark and writes ``<images_dir>/<id>.png``.
The numbers match the numbered steps of the manual page, so a reader sees which part of the screen
each step means. The callouts are drawn from the elements' positions at capture time, so they stay
right when the layout changes and the screenshots are retaken.

shots.yaml::

    settings:
      base_url: https://dev.example.com      # --base overrides it
      images_dir: manual/_images             # relative to the shots file
      viewport: {width: 1280, height: 800}   # default for every shot
      locale: ja-JP
      accounts_file: ~/.myapp-demo-accounts.json   # MANUAL_SHOTS_ACCOUNTS overrides it
      login:                                 # how a role logs in (omit when no shot logs in)
        url: /login
        username: {label: "メールアドレス"}    # any locator: label, role+name, test_id, placeholder
        password: {label: "パスワード"}
        submit: {role: button, name: "ログイン"}
      app_settings: {language: ja}           # values laid over GET <api>/settings; PUT never reaches the app
      local_storage: {some.key: "value"}     # set before the page's scripts run
      ready:                                 # locators that must be visible after the page opens
        - {role: button, name: "保存"}
      roles:                                 # optional per-role defaults
        guest: {viewport: {width: 390, height: 844}, login: false}
    shots:
      - id: orders-list                      # image name: orders-list.png
        role: owner                          # an account in the accounts file, or a role with login: false, or none
        url: /orders
        viewport: {width: 1280, height: 800} # optional
        page: how-to/orders/list             # manual page (docname) that shows the image; --check verifies it
        project: samples/a.mdkproj           # optional: drawing the app opens first; path from the shots file
        wire_numbers: false                  # optional: open a copy of the project without wire numbers
        clip: ".canvas-wrap"                 # optional: CSS selector; the image shows only this element
                                             # clip: marks shows only the area around the marks
        clip_pad: 40                         # optional: pixels kept around the clip, so outside badges stay visible
        manual: "why"                        # optional: skipped unless named by --only or run with --interactive
        steps:                               # optional; each has exactly one action
          - {click: {role: button, name: "新規"}}   # may add modifiers: [Shift]
          - {fill: {label: "名前"}, value: "山田"}
          - {select: {label: "種類"}, value: "一般"}   # the option's label
          - {wait: {text: "保存しました"}}
          - {goto: /orders/1}
          - {press: "Control+f"}             # keyboard shortcut
          - {upload: {role: button, name: "添付"}, value: "files/a.png"}   # path from the shots file
          - {prompt: "/tmp/in.dxf"}          # answer for the next window.prompt
          - {right_click: {device: "PB1"}}   # also double_click and hover; places on the drawing: see below
          - {drag: {paper: [40, 50]}, to: {paper: [90, 80]}}   # may add modifiers
          - {view: {paper: [20, 20, 120, 90]}}   # zoom the drawing to a rectangle (or a device)
          - {script: "store.selection = new Set()"}   # last resort: JavaScript with controller, store, load(path)
        marks:                               # optional; n: positive, used once per shot
          - {role: button, name: "新規", n: 1}
          - {test_id: "order-total", n: 2, badge: right}   # badge: top|left|bottom|right

The accounts file is JSON, one entry per role: ``{"owner": {"username": "...", "password": "..."}}``.
Keep it outside the repository (mode 600). Passwords are read inside the login step only. They are
never printed, put in a URL or shown in a screenshot: a failed login reports only the role.

Locators: ``{role, name}`` (name matched exactly; a role needs a name), ``{label}``, ``{placeholder}``,
``{test_id}``, ``{css}`` or ``{text}`` (substring; ``exact: true`` for the whole string). Each may add ``within``
(a CSS selector that scopes the search), ``has_text`` (keep elements containing it) and ``nth`` (0-based,
-1 is the last).

Places on the drawing (the canvas has no DOM elements): ``{device: "K1"}`` is a symbol by its reference, with
``symbol`` (a symbol id) or ``nth`` when several have it; ``{entity: "3d096d"}`` is an element by the end of its id;
``{paper: [x, y]}`` or ``{paper: [x1, y1, x2, y2]}`` is a point or a rectangle in sheet millimetres. They work in click,
right_click, double_click, hover, drag, view and marks. Text fields and menus need the other locators.

``include`` (a list of files or glob patterns next to the shot list) adds the shots of other files, each a plain list.

Every browser context has a fixed clock (``--clock``, default: the start of the run, to the minute),
so times on screen do not change between the shots of one run.

Usage:
  python3 manual_shots.py [--shots manual/shots.yaml] [--base URL] [--only ID ...] [--clock ISO] [--interactive]
  python3 manual_shots.py --channel chrome   # use the installed Google Chrome instead of Playwright's Chromium
  python3 manual_shots.py --api http://127.0.0.1:9311/api/v1   # drive another running app; pages follow it
  python3 manual_shots.py --check    # validate the shot list and its pages, without a browser
  python3 manual_shots.py --list     # print id, page and the manual reason of every shot

Needs ``pyyaml`` and ``playwright`` (``playwright install chromium``). Playwright is imported only when a
browser is needed, so the pure functions can be tested without it.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import tempfile
import urllib.error
import urllib.request
from collections.abc import Callable
from dataclasses import dataclass, field, replace
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import yaml

MARKS_JS = Path(__file__).resolve().parent / "marks.js"
DRAWING_JS = Path(__file__).resolve().parent / "drawing.js"
DEFAULT_VIEWPORT = {"width": 1280, "height": 800}
DEFAULT_LOCALE = "ja-JP"
DEFAULT_API_URL = "http://127.0.0.1:9310/api/v1"
JAPANESE = re.compile("[ぁ-んァ-ヶ一-龠々]")
BADGE_SIZE = 26
FRAME_OUTSET = 6  # outline 3 px + outline offset 3 px
FIND_TIMEOUT_MS = 5000
LOGIN_TIMEOUT_MS = 15000
LOCATOR_KEYS = ("role", "name", "label", "placeholder", "test_id", "text", "css", "exact", "within", "has_text", "nth")
FINDER_KEYS = ("role", "label", "placeholder", "test_id", "text", "css")
CLIP_MARKS = "marks"  # the clip value that shows only the area around the marks
BADGE_PLACES = ("top", "left", "bottom", "right")
DRAWING_KEYS = ("device", "entity", "paper")
STEP_ACTIONS = (
    "click", "fill", "select", "wait", "goto", "press", "upload", "prompt",
    "right_click", "double_click", "hover", "drag", "view", "script",
)
POINTER_ACTIONS = ("click", "right_click", "double_click", "hover", "drag")
MODIFIERS = ("Alt", "Control", "Meta", "Shift")
NO_LOGIN_ROLE = "none"


class ShotFormatError(ValueError):
    """The shot list is malformed. The message names the shot."""


class MarkNotFound(Exception):
    """A mark's element did not appear, or stayed outside the viewport."""

    def __init__(self, shot_id: str, n: int, reason: str = "not found") -> None:
        """Keep the shot and mark number for the message.

        Args:
            shot_id: The shot's id.
            n: The mark's number.
            reason: Why the mark failed.
        """
        super().__init__(f"{shot_id}: mark {n} {reason}")


class PlaceNotFound(Exception):
    """A place on the drawing that a step names does not exist on the open sheet."""


class ProjectNotOpened(Exception):
    """The app did not open the shot's project."""


class LoginFailed(Exception):
    """A login failed. The message names only the role, never the account or password."""

    def __init__(self, role: str) -> None:
        """Keep only the role.

        Args:
            role: The role that could not log in.
        """
        super().__init__(f"login failed for role {role!r} (check the accounts file and settings.login)")


@dataclass(frozen=True)
class Mark:
    """One numbered callout: its number, its element's locator, where its badge goes, and the last element it covers."""

    n: int
    locator: dict[str, Any]
    badge: str | None = None
    to: dict[str, Any] | None = None


@dataclass(frozen=True)
class Step:
    """One preparation step: an action, its locator, and a value (text, path or key)."""

    action: str
    locator: dict[str, Any]
    value: str | None = None
    modifiers: tuple[str, ...] = ()
    to: dict[str, Any] | None = None


@dataclass(frozen=True)
class Shot:
    """One screenshot: where to take it, how to prepare the page and what to mark."""

    id: str
    role: str
    url: str
    viewport: dict[str, int]
    steps: list[Step] = field(default_factory=list)
    marks: list[Mark] = field(default_factory=list)
    page: str | None = None
    manual: str | None = None
    project: str | None = None
    wire_numbers: bool = True
    clip: str | None = None
    clip_pad: int = 0


@dataclass(frozen=True)
class Settings:
    """The ``settings`` block of the shot list."""

    base_url: str = ""
    images_dir: Path = Path("_images")
    viewport: dict[str, int] = field(default_factory=lambda: dict(DEFAULT_VIEWPORT))
    locale: str = DEFAULT_LOCALE
    api_url: str = DEFAULT_API_URL
    accounts_file: Path | None = None
    login: dict[str, Any] | None = None
    roles: dict[str, dict[str, Any]] = field(default_factory=dict)
    app_settings: dict[str, Any] = field(default_factory=dict)
    local_storage: dict[str, str] = field(default_factory=dict)
    ready: list[dict[str, Any]] = field(default_factory=list)
    base_dir: Path = Path(".")

    def needs_login(self, role: str) -> bool:
        """Tell whether a role logs in before its shots.

        Args:
            role: The shot's role.

        Returns:
            False for ``none`` and for roles with ``login: false``, True otherwise.
        """
        if role == NO_LOGIN_ROLE:
            return False
        return self.roles.get(role, {}).get("login", True) is not False


def validate_locator(raw: Any, shot_id: str, where: str, extra: tuple[str, ...] = ()) -> dict[str, Any]:
    """Validate a locator mapping.

    Args:
        raw: The parsed mapping.
        shot_id: The shot's id, for messages.
        where: A short description of the place, for messages.
        extra: Further allowed keys that are not part of the locator.

    Returns:
        The locator keys only.

    Raises:
        ShotFormatError: If it is not a mapping, has an unknown key, has no finder, or has a role without a name.
    """
    if not isinstance(raw, dict):
        raise ShotFormatError(f"{shot_id}: {where} must be a mapping")
    unknown = [key for key in raw if key not in LOCATOR_KEYS and key not in extra]
    if unknown:
        raise ShotFormatError(f"{shot_id}: {where} has an unknown key {unknown[0]!r} (allowed: {', '.join(LOCATOR_KEYS)})")
    locator = {key: raw[key] for key in LOCATOR_KEYS if key in raw}
    if "nth" in locator and (not isinstance(locator["nth"], int) or isinstance(locator["nth"], bool)):
        raise ShotFormatError(f"{shot_id}: {where} has a non-integer nth")
    finders = [key for key in FINDER_KEYS if key in locator]
    if len(finders) != 1:
        raise ShotFormatError(f"{shot_id}: {where} needs exactly one of {', '.join(FINDER_KEYS)}")
    if "role" in locator and "name" not in locator:
        raise ShotFormatError(f"{shot_id}: {where} has a role without a name (it would match too broadly)")
    if "name" in locator and "role" not in locator:
        raise ShotFormatError(f"{shot_id}: {where} has a name without a role")
    return locator


def is_drawing(locator: dict[str, Any]) -> bool:
    """Tell whether a validated target is a place on the drawing instead of a page element.

    Args:
        locator: A validated locator or drawing target.

    Returns:
        True for a target made by :func:`validate_target` from ``device``, ``entity`` or ``paper``.
    """
    return any(key in locator for key in DRAWING_KEYS)


def validate_target(raw: Any, shot_id: str, where: str, extra: tuple[str, ...] = ()) -> dict[str, Any]:
    """Validate a page element's locator or a place on the drawing.

    Args:
        raw: The parsed mapping.
        shot_id: The shot's id, for messages.
        where: A short description of the place, for messages.
        extra: Further allowed keys that are not part of the target.

    Returns:
        The target's keys only.

    Raises:
        ShotFormatError: If the mapping is malformed.
    """
    if not isinstance(raw, dict) or not is_drawing(raw):
        return validate_locator(raw, shot_id, where, extra)
    target = {key: value for key, value in raw.items() if key not in extra}
    kinds = [key for key in DRAWING_KEYS if key in target]
    allowed = {"device": {"device", "symbol", "nth"}, "entity": {"entity"}, "paper": {"paper"}}[kinds[0]]
    if len(kinds) != 1 or set(target) - allowed:
        raise ShotFormatError(f"{shot_id}: {where} needs one of {', '.join(DRAWING_KEYS)} (device may add symbol and nth)")
    if "paper" in target:
        numbers = target["paper"]
        if not isinstance(numbers, list) or len(numbers) not in (2, 4) or not all(
            isinstance(number, (int, float)) and not isinstance(number, bool) for number in numbers
        ):
            raise ShotFormatError(f"{shot_id}: {where}: paper must be [x, y] or [x1, y1, x2, y2]")
    elif not isinstance(target[kinds[0]], str) or not target[kinds[0]]:
        raise ShotFormatError(f"{shot_id}: {where}: {kinds[0]} must be a text")
    if not isinstance(target.get("nth", 0), int):
        raise ShotFormatError(f"{shot_id}: {where} has a non-integer nth")
    return target


def validate_viewport(raw: Any, default: dict[str, int], shot_id: str) -> dict[str, int]:
    """Validate a viewport, or give the default.

    Args:
        raw: The parsed viewport, or None.
        default: The viewport used when ``raw`` is None.
        shot_id: The shot's id, for messages.

    Returns:
        ``{"width": int, "height": int}``.

    Raises:
        ShotFormatError: If it is not a mapping of two positive integers.
    """
    if raw is None:
        return dict(default)
    ok = isinstance(raw, dict) and set(raw) == {"width", "height"} and all(
        isinstance(raw[key], int) and not isinstance(raw[key], bool) and raw[key] > 0 for key in raw
    )
    if not ok:
        raise ShotFormatError(f"{shot_id}: viewport must be {{width, height}} with positive integers")
    return {"width": raw["width"], "height": raw["height"]}


def validate_marks(raw_marks: Any, shot_id: str) -> list[Mark]:
    """Validate and sort a shot's marks.

    Args:
        raw_marks: The parsed ``marks`` value.
        shot_id: The shot's id, for messages.

    Returns:
        The marks sorted by number.

    Raises:
        ShotFormatError: If marks are missing or malformed, or a number repeats or is not positive.
    """
    if raw_marks is None:
        return []
    if not isinstance(raw_marks, list):
        raise ShotFormatError(f"{shot_id}: marks must be a list")
    marks = []
    for item in raw_marks:
        locator = validate_target(item, shot_id, "a mark", extra=("n", "badge", "to"))
        n = item.get("n")
        if not isinstance(n, int) or isinstance(n, bool):
            raise ShotFormatError(f"{shot_id}: every mark needs an integer n")
        badge = item.get("badge")
        if badge is not None and badge not in BADGE_PLACES:
            raise ShotFormatError(f"{shot_id}: mark {n} has an unknown badge {badge!r} (allowed: {', '.join(BADGE_PLACES)})")
        to = validate_target(item["to"], shot_id, f"the end of mark {n}") if "to" in item else None
        marks.append(Mark(n=n, locator=locator, badge=badge, to=to))
    numbers = [mark.n for mark in marks]
    if any(n < 1 for n in numbers) or len(set(numbers)) != len(numbers):
        raise ShotFormatError(f"{shot_id}: mark numbers must be positive and used once")
    return sorted(marks, key=lambda mark: mark.n)


def validate_steps(raw_steps: Any, shot_id: str) -> list[Step]:
    """Validate a shot's preparation steps.

    Args:
        raw_steps: The parsed ``steps`` value, or None.
        shot_id: The shot's id, for messages.

    Returns:
        The steps in order.

    Raises:
        ShotFormatError: If a step is malformed, or a goto path does not start with a slash.
    """
    if raw_steps is not None and not isinstance(raw_steps, list):
        raise ShotFormatError(f"{shot_id}: steps must be a list")
    steps = []
    for item in raw_steps or []:
        actions = [key for key in item if key in STEP_ACTIONS] if isinstance(item, dict) else []
        if len(actions) != 1:
            raise ShotFormatError(f"{shot_id}: a step needs exactly one of {', '.join(STEP_ACTIONS)}")
        action = actions[0]
        extra = {key for key in item if key not in STEP_ACTIONS and key not in ("value", "modifiers", "to")}
        if extra:
            raise ShotFormatError(f"{shot_id}: a step has an unknown key {min(extra)!r}")
        if action == "goto":
            path = item["goto"]
            if not isinstance(path, str) or not path.startswith("/") or "value" in item:
                raise ShotFormatError(f"{shot_id}: a goto step needs a path that starts with /")
            steps.append(Step(action="goto", locator={}, value=path))
            continue
        if ("to" in item) != (action == "drag"):
            raise ShotFormatError(f"{shot_id}: a drag step, and only a drag step, needs a to")
        if action in ("press", "prompt", "script"):
            if not isinstance(item[action], str) or not item[action] or "value" in item:
                raise ShotFormatError(f"{shot_id}: a {action} step needs a text and takes no value")
            steps.append(Step(action=action, locator={}, value=item[action]))
            continue
        if action in ("fill", "select", "upload") and "value" not in item:
            raise ShotFormatError(f"{shot_id}: a {action} step needs a value")
        if action not in ("fill", "select", "upload") and "value" in item:
            raise ShotFormatError(f"{shot_id}: a {action} step takes no value")
        validate = validate_target if action in (*POINTER_ACTIONS, "view") else validate_locator
        locator = validate(item[action], shot_id, f"the {action} step")
        if action == "view" and not is_drawing(locator):
            raise ShotFormatError(f"{shot_id}: a view step needs a place on the drawing")
        value = item.get("value")
        modifiers = item.get("modifiers", [])
        if not isinstance(modifiers, list) or (modifiers and action not in POINTER_ACTIONS) or set(modifiers) - set(MODIFIERS):
            raise ShotFormatError(f"{shot_id}: modifiers must be a list of {', '.join(MODIFIERS)} on a pointer step")
        steps.append(
            Step(
                action=action,
                locator=locator,
                value=None if value is None else str(value),
                modifiers=tuple(modifiers),
                to=validate_target(item["to"], shot_id, "the end of a drag") if "to" in item else None,
            )
        )
    return steps


def load_settings(raw: Any, base_dir: Path) -> Settings:
    """Read the ``settings`` block.

    Args:
        raw: The parsed block, or None.
        base_dir: The directory of the shot list; relative paths start there.

    Returns:
        The settings.

    Raises:
        ShotFormatError: If the block is malformed.
    """
    raw = raw or {}
    if not isinstance(raw, dict):
        raise ShotFormatError("settings must be a mapping")
    login = raw.get("login")
    if login is not None:
        if not isinstance(login, dict) or not {"url", "username", "password", "submit"} <= set(login):
            raise ShotFormatError("settings.login needs url, username, password and submit")
        for key in ("username", "password", "submit"):
            validate_locator(login[key], "settings", f"login.{key}")
    roles = raw.get("roles") or {}
    if not isinstance(roles, dict) or not all(isinstance(value, dict) for value in roles.values()):
        raise ShotFormatError("settings.roles must map role names to mappings")
    accounts = os.environ.get("MANUAL_SHOTS_ACCOUNTS") or raw.get("accounts_file")
    app_settings = raw.get("app_settings") or {}
    local_storage = raw.get("local_storage") or {}
    ready = raw.get("ready") or []
    if not isinstance(app_settings, dict) or not isinstance(local_storage, dict) or not isinstance(ready, list):
        raise ShotFormatError("settings.app_settings and local_storage must be mappings, ready a list")
    ready = [validate_locator(item, "settings", "ready") for item in ready]
    return Settings(
        base_url=str(raw.get("base_url", "")).rstrip("/"),
        images_dir=base_dir / raw.get("images_dir", "_images"),
        viewport=validate_viewport(raw.get("viewport"), DEFAULT_VIEWPORT, "settings"),
        locale=str(raw.get("locale", DEFAULT_LOCALE)),
        api_url=str(raw.get("api_url", DEFAULT_API_URL)).rstrip("/"),
        accounts_file=Path(accounts).expanduser() if accounts else None,
        login=login,
        roles=roles,
        app_settings=app_settings,
        local_storage={str(key): str(value) for key, value in local_storage.items()},
        ready=ready,
        base_dir=base_dir,
    )


def build_shot(raw: Any, settings: Settings) -> Shot:
    """Build one validated Shot from its parsed mapping.

    Args:
        raw: The parsed mapping of one entry.
        settings: The settings, for defaults and login checks.

    Returns:
        The shot.

    Raises:
        ShotFormatError: If the entry is malformed.
    """
    if not isinstance(raw, dict) or not raw.get("id"):
        raise ShotFormatError("every shot needs an id")
    shot_id = str(raw["id"])
    allowed = {"id", "role", "url", "viewport", "steps", "marks", "page", "manual", "project", "wire_numbers", "clip", "clip_pad"}
    unknown = sorted(set(raw) - allowed)
    if unknown:
        raise ShotFormatError(f"{shot_id}: unknown key {unknown[0]!r}")
    role = str(raw.get("role", NO_LOGIN_ROLE))
    if settings.needs_login(role) and settings.login is None:
        raise ShotFormatError(f"{shot_id}: role {role!r} logs in, but settings.login is missing")
    url = raw.get("url")
    if not isinstance(url, str) or not url:
        raise ShotFormatError(f"{shot_id}: url is missing")
    for key in ("project", "clip"):
        if raw.get(key) is not None and (not isinstance(raw[key], str) or not raw[key]):
            raise ShotFormatError(f"{shot_id}: {key} must be a text")
    wire_numbers = raw.get("wire_numbers", True)
    if not isinstance(wire_numbers, bool) or (not wire_numbers and not raw.get("project")):
        raise ShotFormatError(f"{shot_id}: wire_numbers must be true or false, with a project")
    if raw.get("clip") == CLIP_MARKS and not raw.get("marks"):
        raise ShotFormatError(f"{shot_id}: clip marks needs marks")
    clip_pad = raw.get("clip_pad", 0)
    if not isinstance(clip_pad, int) or isinstance(clip_pad, bool) or clip_pad < 0 or (clip_pad and not raw.get("clip")):
        raise ShotFormatError(f"{shot_id}: clip_pad must be a number of pixels, with a clip")
    role_viewport = settings.roles.get(role, {}).get("viewport")
    default = validate_viewport(role_viewport, settings.viewport, shot_id)
    return Shot(
        id=shot_id,
        role=role,
        url=url,
        viewport=validate_viewport(raw.get("viewport"), default, shot_id),
        steps=validate_steps(raw.get("steps"), shot_id),
        marks=validate_marks(raw.get("marks"), shot_id),
        page=None if raw.get("page") is None else str(raw["page"]),
        manual=None if raw.get("manual") is None else str(raw["manual"]),
        project=raw.get("project"),
        wire_numbers=wire_numbers,
        clip=raw.get("clip"),
        clip_pad=clip_pad,
    )


def load_shots(path: Path) -> tuple[Settings, list[Shot]]:
    """Read and validate the shot list.

    Args:
        path: The YAML file: a mapping with ``settings`` and ``shots``, or a plain list of shots.

    Returns:
        The settings and the shots in file order.

    Raises:
        ShotFormatError: If the file or an entry is malformed, or an id is used twice.
    """
    data = yaml.safe_load(Path(path).read_text(encoding="utf-8"))
    if isinstance(data, list):
        data = {"shots": data}
    if not isinstance(data, dict) or not isinstance(data.get("shots"), list):
        raise ShotFormatError("the shot list must be a mapping with a shots list, or a list of shots")
    base_dir = Path(path).resolve().parent
    settings = load_settings(data.get("settings"), base_dir)
    entries = list(data["shots"])
    for pattern in data.get("include") or []:
        files = sorted(base_dir.glob(str(pattern)))
        if not files:
            raise ShotFormatError(f"include: no file matches {pattern!r}")
        for file in files:
            part = yaml.safe_load(file.read_text(encoding="utf-8")) or []
            if not isinstance(part, list):
                raise ShotFormatError(f"include: {file.name} must be a list of shots")
            entries.extend(part)
    shots, seen = [], set()
    for raw in entries:
        shot = build_shot(raw, settings)
        if shot.id in seen:
            raise ShotFormatError(f"{shot.id}: duplicate id")
        seen.add(shot.id)
        shots.append(shot)
    return settings, shots


def badge_position(rect: dict, viewport: dict, place: str | None = None) -> dict:
    """Place a badge outside the frame drawn around a rectangle, inside the viewport.

    The frame is the element grown by FRAME_OUTSET on each side. Without ``place``, the badge is tried
    at the frame's top-left outside corner, above the frame, left of it and below it; the first place
    where the whole badge fits in the viewport wins, else the last place is clamped into the viewport.
    With ``place``, the badge goes only there (``top``/``bottom`` at the frame's left edge,
    ``left``/``right`` centred on its height), clamped into the viewport.

    Args:
        rect: The element's box with ``left``, ``top``, ``width`` and ``height``.
        viewport: The viewport with ``width`` and ``height``.
        place: None for the default rule, or one of ``BADGE_PLACES``.

    Returns:
        ``{"left": ..., "top": ...}`` with the whole badge inside the viewport.
    """
    left, top, width, height = rect["left"], rect["top"], rect["width"], rect["height"]
    max_left, max_top = viewport["width"] - BADGE_SIZE, viewport["height"] - BADGE_SIZE

    def clamp(x: float, y: float) -> dict:
        """Clamp a badge corner into the viewport.

        Args:
            x: The wanted left.
            y: The wanted top.

        Returns:
            The clamped position, rounded.
        """
        return {"left": round(max(0, min(x, max_left))), "top": round(max(0, min(y, max_top)))}

    if place is not None:
        middle = top + height / 2 - BADGE_SIZE / 2
        return clamp(*{
            "top": (left - FRAME_OUTSET, top - FRAME_OUTSET - BADGE_SIZE),
            "bottom": (left - FRAME_OUTSET, top + height + FRAME_OUTSET),
            "left": (left - FRAME_OUTSET - BADGE_SIZE, middle),
            "right": (left + width + FRAME_OUTSET, middle),
        }[place])
    candidates = [
        (left - FRAME_OUTSET - BADGE_SIZE, top - FRAME_OUTSET - BADGE_SIZE),
        (left - FRAME_OUTSET, top - FRAME_OUTSET - BADGE_SIZE),
        (left - FRAME_OUTSET - BADGE_SIZE, top - FRAME_OUTSET),
        (left - FRAME_OUTSET, top + height + FRAME_OUTSET),
    ]
    for x, y in candidates:
        if 0 <= x <= max_left and 0 <= y <= max_top:
            return {"left": round(x), "top": round(y)}
    return clamp(*candidates[-1])


def intersects_viewport(rect: dict, viewport: dict) -> bool:
    """Tell whether a box overlaps the viewport by a non-empty area.

    Args:
        rect: The element's box with ``left``, ``top``, ``width`` and ``height``.
        viewport: The viewport with ``width`` and ``height``.

    Returns:
        True when part of the box is inside the viewport; False when it is wholly outside or has no area.
    """
    if rect["width"] <= 0 or rect["height"] <= 0:
        return False
    return (
        rect["left"] < viewport["width"]
        and rect["left"] + rect["width"] > 0
        and rect["top"] < viewport["height"]
        and rect["top"] + rect["height"] > 0
    )


def around(rects: list[dict]) -> dict:
    """Give the smallest rectangle that holds all rectangles.

    Args:
        rects: At least one mapping with ``left``, ``top``, ``width`` and ``height``.

    Returns:
        The rectangle as ``x``, ``y``, ``width`` and ``height``.
    """
    left, top = min(rect["left"] for rect in rects), min(rect["top"] for rect in rects)
    right = max(rect["left"] + rect["width"] for rect in rects)
    bottom = max(rect["top"] + rect["height"] for rect in rects)
    return {"x": left, "y": top, "width": right - left, "height": bottom - top}


def padded_clip(rect: dict, pad: int, viewport: dict) -> dict:
    """Grow a clip rectangle and keep it inside the viewport.

    Args:
        rect: The element's ``x``, ``y``, ``width`` and ``height``.
        pad: The pixels to add on each side.
        viewport: The viewport with ``width`` and ``height``.

    Returns:
        The rectangle to show, as ``x``, ``y``, ``width`` and ``height``.
    """
    left, top = max(0, rect["x"] - pad), max(0, rect["y"] - pad)
    right = min(viewport["width"], rect["x"] + rect["width"] + pad)
    bottom = min(viewport["height"], rect["y"] + rect["height"] + pad)
    return {"x": left, "y": top, "width": right - left, "height": bottom - top}


def parse_clock(text: str) -> datetime:
    """Parse ``--clock``: an ISO 8601 time with a UTC offset.

    Args:
        text: The text, such as ``2026-01-15T10:00:00+09:00``.

    Returns:
        The aware datetime.

    Raises:
        ValueError: If the text is not ISO 8601 or has no offset.
    """
    value = datetime.fromisoformat(text)
    if value.tzinfo is None:
        raise ValueError("give a UTC offset, such as +09:00 or Z")
    return value


def run_all(shots: list[Shot], take: Callable[[Shot], None]) -> int:
    """Take every shot, carrying on after a failure.

    Args:
        shots: The shots to take.
        take: Takes one shot; may raise any error.

    Returns:
        0 when every shot was taken, 1 when any failed. Progress goes to stdout, failures to stderr.
    """
    failed = 0
    for shot in shots:
        try:
            take(shot)
            print(f"{shot.id}: taken")
        except (MarkNotFound, LoginFailed) as error:
            failed = 1
            print(str(error), file=sys.stderr)
        except Exception as error:  # noqa: BLE001 - one broken shot must not stop the others
            failed = 1
            print(f"{shot.id}: {type(error).__name__}: {error}", file=sys.stderr)
    return failed


def check_pages(settings: Settings, shots: list[Shot]) -> list[str]:
    """Check that each shot's page, project and upload files exist.

    Args:
        settings: The settings (the shot list's directory, which is the manual's source directory).
        shots: The shots.

    Returns:
        One message per problem, empty when all is well.
    """
    problems = []
    for shot in shots:
        if shot.page is None:
            problems.append(f"{shot.id}: page is missing")
        elif not (settings.base_dir / f"{shot.page}.md").is_file():
            problems.append(f"{shot.id}: page {shot.page!r} does not exist")
        if shot.project and not (settings.base_dir / shot.project).is_file():
            problems.append(f"{shot.id}: project {shot.project!r} does not exist")
        for step in shot.steps:
            if step.action == "upload" and not (settings.base_dir / step.value).is_file():
                problems.append(f"{shot.id}: upload file {step.value!r} does not exist")
    return problems


def find(page: Any, locator: dict[str, Any]) -> Any:
    """Turn a locator mapping into a Playwright locator for one element.

    Args:
        page: The Playwright page.
        locator: A validated locator mapping.

    Returns:
        The Playwright locator.
    """
    scope = page.locator(locator["within"]) if "within" in locator else page
    if "test_id" in locator:
        found = scope.get_by_test_id(locator["test_id"])
    elif "role" in locator:
        found = scope.get_by_role(locator["role"], name=locator["name"], exact=True)
    elif "label" in locator:
        found = scope.get_by_label(locator["label"], exact=True)
    elif "placeholder" in locator:
        found = scope.get_by_placeholder(locator["placeholder"], exact=True)
    elif "css" in locator:
        found = scope.locator(locator["css"])
    else:
        found = scope.get_by_text(locator["text"], exact=bool(locator.get("exact")))
    if "has_text" in locator:
        found = found.filter(has_text=locator["has_text"])
    return found.nth(int(locator.get("nth", 0)))


def api_route(api_url: str) -> Callable[[Any], None]:
    """Make a route handler that sends the page's API requests to the app at ``api_url``.

    The page always asks port 9310. With several apps running, each run of this tool follows its own app.

    Args:
        api_url: The API address of the app to use.

    Returns:
        The handler for ``context.route``.
    """
    return lambda route: route.continue_(url=api_url + route.request.url.split("/api/v1", 1)[1])


def settings_route(overrides: dict[str, Any], api_url: str = DEFAULT_API_URL) -> Callable[[Any], None]:
    """Make a route handler for the app's settings endpoint that never writes to the app.

    GET answers with the app's settings plus ``overrides``. PUT is answered with the sent body and is
    not forwarded, so a shot that changes a setting on screen leaves the user's settings file alone.

    Args:
        overrides: The values laid over the real settings.
        api_url: The API address of the app to use.

    Returns:
        The handler for ``context.route``.
    """

    def handle(route: Any) -> None:
        """Answer one request.

        Args:
            route: The Playwright route.
        """
        request = route.request
        if request.method == "GET":
            response = route.fetch(url=f"{api_url}/settings")
            route.fulfill(response=response, json={**response.json(), **overrides})
        elif request.method == "PUT":
            origin = request.headers.get("origin", "*")
            route.fulfill(json=request.post_data_json, headers={"Access-Control-Allow-Origin": origin})
        else:
            route.continue_()

    return handle


def _new_context(browser: Any, settings: Settings, viewport: dict[str, int], clock: datetime) -> Any:
    """Open a browser context with the locale and a fixed clock.

    Args:
        browser: The Playwright browser.
        settings: The settings (locale).
        viewport: The viewport size.
        clock: The time every page of the context sees.

    Returns:
        The context. The caller closes it.
    """
    context = browser.new_context(viewport=viewport, locale=settings.locale)
    context.clock.set_fixed_time(clock)
    if settings.api_url != DEFAULT_API_URL:
        context.route(re.compile(r"/api/v1(/|\?|$)"), api_route(settings.api_url))
    if settings.app_settings:
        context.route("**/api/v1/settings", settings_route(settings.app_settings, settings.api_url))
    if settings.local_storage:
        items = json.dumps(settings.local_storage)
        context.add_init_script(f"for (const [k, v] of Object.entries({items})) localStorage.setItem(k, v);")
    return context


def _close_quietly(thing: Any) -> None:
    """Close a page or context, ignoring errors.

    Args:
        thing: The page or context, or None.
    """
    if thing is None:
        return
    try:
        thing.close()
    except Exception:  # noqa: BLE001,S110 - closing is best effort
        pass


def _login(browser: Any, settings: Settings, base: str, role: str, clock: datetime) -> Any:
    """Log in as a role and return the context that holds its session.

    Args:
        browser: The Playwright browser.
        settings: The settings (login form and accounts file).
        base: The base URL.
        role: The role, a key of the accounts file.
        clock: The fixed time of the context.

    Returns:
        A logged-in browser context.

    Raises:
        LoginFailed: If any part of the login fails. The original error is dropped because
            Playwright's call log can repeat the filled password.
    """
    context = None
    try:
        if settings.accounts_file is None:
            raise LookupError
        account = json.loads(settings.accounts_file.read_text(encoding="utf-8"))[role]
        login = settings.login or {}
        context = _new_context(browser, settings, settings.viewport, clock)
        page = context.new_page()
        page.goto(base + login["url"])
        find(page, login["username"]).fill(account["username"])
        find(page, login["password"]).fill(account["password"])
        find(page, login["submit"]).click()
        page.wait_for_url(lambda url: not url.rstrip("/").endswith(login["url"].rstrip("/")), timeout=LOGIN_TIMEOUT_MS)
        page.close()
    except Exception:  # noqa: BLE001 - replaced by an error that cannot carry the password
        _close_quietly(context)
        raise LoginFailed(role) from None
    return context


def english_texts(root: Path) -> dict[str, list[str]]:
    """Read the English text of every Japanese text that a shot can name.

    The app's message files come first, then the sample drawings, then ``manual/locales/en/shots.yaml``,
    whose entry is the only one used when a text has it.

    Args:
        root: The repository.

    Returns:
        Japanese text to its English texts.
    """
    texts: dict[str, list[str]] = {}

    def collect(japanese: dict[str, Any], english: dict[str, Any]) -> None:
        """Add the pairs of two message trees of the same shape."""
        for key, value in japanese.items():
            if isinstance(value, dict):
                collect(value, english[key])
            elif english[key] not in texts.setdefault(value, []):
                texts[value].append(english[key])

    messages = root / "src" / "locales"
    collect(*(json.loads((messages / name).read_text(encoding="utf-8")) for name in ("ja.json", "en.json")))
    words = json.loads((root / "manual" / "samples" / "en" / "strings.json").read_text(encoding="utf-8"))
    for japanese, english in words.items():
        if english not in texts.setdefault(japanese, []):
            texts[japanese].append(english)
    own = yaml.safe_load((root / "manual" / "locales" / "en" / "shots.yaml").read_text(encoding="utf-8"))
    return texts | {japanese: [english] for japanese, english in own.items()}


def in_english(settings: Settings, shots: list[Shot], texts: dict[str, list[str]]) -> tuple[Settings, list[Shot]]:
    """Turn the shot list into the one for the English manual.

    The app is shown in English, the English copy of a sample drawing is opened, and the pictures go to
    ``en/`` below the images folder. A text with several English forms matches any of them.

    Args:
        settings: The settings of the Japanese list.
        shots: The Japanese shots.
        texts: The result of ``english_texts``.

    Returns:
        The settings and shots.

    Raises:
        ShotFormatError: If a text has no English form.
    """
    parts = sorted((text for text in texts if len(texts[text]) == 1), key=len, reverse=True)

    def replaced(value: str, where: str) -> str:
        """Replace every known text inside a selector or script."""
        for part in parts:
            if JAPANESE.search(value) is None:
                break
            if part and part in value:
                value = value.replace(part, texts[part][0])
        if JAPANESE.search(value):
            raise ShotFormatError(f"{where}: no English text for part of {value[:80]!r}")
        return value

    def whole(value: str, where: str) -> Any:
        """Look a text up; a pattern when it has several English forms."""
        if not JAPANESE.search(value):
            return value
        found = texts.get(value)
        if not found:
            raise ShotFormatError(f"{where}: no English text for {value!r}")
        return found[0] if len(found) == 1 else re.compile(
            r"^\s*(?:" + "|".join(re.escape(text).replace("/", r"\/") for text in found) + r")\s*$"
        )

    def locator(raw: dict[str, Any] | None, where: str) -> dict[str, Any] | None:
        """Translate the texts of a locator or drawing target."""
        if not raw:
            return raw
        out = dict(raw)
        for key, value in raw.items():
            if not isinstance(value, str):
                continue
            if key in ("css", "within"):
                out[key] = replaced(value, where)
            elif key in LOCATOR_KEYS and key != "role":
                found = whole(value, where)
                # has_text looks for a part of the text, so its pattern must not be anchored.
                out[key] = re.compile(found.pattern[4:-4]) if key == "has_text" and isinstance(found, re.Pattern) else found
        return out

    def step(one: Step, where: str) -> Step:
        """Translate a step."""
        value = one.value
        if value and one.action == "script":
            value = replaced(value.replace("/manual/samples/", "/manual/samples/en/"), where)
        elif value and JAPANESE.search(value):
            found = texts.get(value)
            if not found or len(found) != 1:
                raise ShotFormatError(f"{where}: {len(found or [])} English texts for the value {value!r}")
            value = found[0]
        elif value and one.action == "upload":
            value = value.replace("samples/", "samples/en/")
        return replace(one, locator=locator(one.locator, where) or {}, value=value, to=locator(one.to, where))

    english = [
        replace(
            shot,
            steps=[step(one, shot.id) for one in shot.steps],
            marks=[replace(m, locator=locator(m.locator, shot.id) or {}, to=locator(m.to, shot.id)) for m in shot.marks],
            project=shot.project and shot.project.replace("samples/", "samples/en/"),
            clip=shot.clip and replaced(shot.clip, shot.id),
        )
        for shot in shots
    ]
    return replace(
        settings, images_dir=settings.images_dir / "en", locale="en-US",
        app_settings={**settings.app_settings, "language": "en"},
        ready=[locator(one, "settings.ready") or {} for one in settings.ready],
    ), english


def _drawing_box(page: Any, target: dict[str, Any]) -> dict[str, float] | None:
    """Measure a place on the drawing.

    Args:
        page: The Playwright page.
        target: A validated drawing target.

    Returns:
        ``x``, ``y``, ``width`` and ``height`` in page pixels, or None when the open sheet has no such place.
    """
    return page.evaluate(DRAWING_JS.read_text(encoding="utf-8"), {"op": "box", "target": target})


def _pointer(page: Any, step: Step) -> None:
    """Do a pointer step on a page element or on the drawing.

    Args:
        page: The Playwright page.
        step: A step whose action is one of ``POINTER_ACTIONS``.

    Raises:
        PlaceNotFound: If the open sheet has no such place.
    """

    def point(target: dict[str, Any]) -> tuple[float, float]:
        """Find the centre of a target.

        Args:
            target: A validated locator or drawing target.

        Returns:
            The x and y in page pixels.
        """
        if is_drawing(target):
            box = _drawing_box(page, target)
        else:
            element = find(page, target)
            element.wait_for(state="visible", timeout=FIND_TIMEOUT_MS)
            box = element.bounding_box()
        if box is None:
            raise PlaceNotFound(f"{step.action}: {target} is not on the open sheet")
        return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2

    if step.action != "drag" and not is_drawing(step.locator):
        element, options = find(page, step.locator), {"timeout": FIND_TIMEOUT_MS, "modifiers": list(step.modifiers)}
        if step.action == "hover":
            element.hover(**options)
        elif step.action == "double_click":
            element.dblclick(**options)
        else:
            element.click(button="right" if step.action == "right_click" else "left", **options)
        return
    x, y = point(step.locator)
    for key in step.modifiers:
        page.keyboard.down(key)
    page.mouse.move(x, y)
    if step.action == "drag":
        end = point(step.to or {})
        page.mouse.down()
        page.mouse.move(*end, steps=8)
        page.mouse.up()
    elif step.action == "double_click":
        page.mouse.dblclick(x, y)
    elif step.action != "hover":
        page.mouse.click(x, y, button="right" if step.action == "right_click" else "left")
    for key in step.modifiers:
        page.keyboard.up(key)


def _overlay(page: Any, shot: Shot) -> list[dict]:
    """Resolve each mark and draw its rectangle and badge on the page.

    Every mark is waited for and scrolled into view first; the boxes are measured after all scrolling.

    Args:
        page: The Playwright page.
        shot: The shot whose marks are drawn.

    Returns:
        The marks' rectangles in page pixels.

    Raises:
        MarkNotFound: If a mark's element does not appear, or stays outside the viewport.
    """
    from playwright.sync_api import TimeoutError as PlaywrightTimeout

    targets = []
    for mark in shot.marks:
        if is_drawing(mark.locator):
            targets.append((mark, None))
            continue
        target = find(page, mark.locator)
        try:
            target.wait_for(state="visible", timeout=FIND_TIMEOUT_MS)
            target.scroll_into_view_if_needed(timeout=FIND_TIMEOUT_MS)
        except PlaywrightTimeout:
            raise MarkNotFound(shot.id, mark.n) from None
        targets.append((mark, target))
    drawn = []
    for mark, target in targets:
        box = target.bounding_box() if target else _drawing_box(page, mark.locator)
        if box is None:
            raise MarkNotFound(shot.id, mark.n)
        rect = {"left": box["x"], "top": box["y"], "width": box["width"], "height": box["height"]}
        if mark.to:
            end = _drawing_box(page, mark.to) if is_drawing(mark.to) else find(page, mark.to).bounding_box(
                timeout=FIND_TIMEOUT_MS)
            if end is None:
                raise MarkNotFound(shot.id, mark.n)
            both = around([rect, {"left": end["x"], "top": end["y"], "width": end["width"], "height": end["height"]}])
            rect = {"left": both["x"], "top": both["y"], "width": both["width"], "height": both["height"]}
        if not intersects_viewport(rect, shot.viewport):
            raise MarkNotFound(shot.id, mark.n, "is outside the viewport")
        drawn.append({"n": mark.n, "rect": rect, "badge": badge_position(rect, shot.viewport, mark.badge)})
    page.evaluate(MARKS_JS.read_text(encoding="utf-8"), {"marks": drawn})
    return [mark["rect"] for mark in drawn]


def without_wire_numbers(project: dict[str, Any]) -> dict[str, Any]:
    """Return a copy of a drawing as it is before the wires are numbered.

    Args:
        project: The parsed project file.

    Returns:
        The copy, with an empty wire number table and no wire that refers to it.
    """
    copy = json.loads(json.dumps(project))
    copy["wire_numbers"] = {}
    for sheet in copy["sheets"]:
        for entity in sheet["entities"].values():
            entity.pop("number", None)
    return copy


def open_project(settings: Settings, shot: Shot) -> str:
    """Open the shot's project in the app through its Link API.

    The app loads a copy in a temporary folder, so the file in the repository is never written.

    Args:
        settings: The settings (API address, base directory).
        shot: The shot; it has a project.

    Returns:
        The name of the first sheet, which the app shows after opening.

    Raises:
        ProjectNotOpened: If the file cannot be read, or the app refuses it or does not answer.
    """
    source = settings.base_dir / str(shot.project)
    try:
        project = json.loads(source.read_text(encoding="utf-8"))
        if not shot.wire_numbers:
            project = without_wire_numbers(project)
        with tempfile.TemporaryDirectory() as folder:
            copy = Path(folder) / source.name
            copy.write_text(json.dumps(project, ensure_ascii=False), encoding="utf-8")
            request = urllib.request.Request(
                f"{settings.api_url}/load",
                data=json.dumps({"path": str(copy)}).encode(),
                headers={"Content-Type": "application/json"},
            )
            with urllib.request.urlopen(request, timeout=LOGIN_TIMEOUT_MS / 1000):
                pass
    except urllib.error.HTTPError as error:
        raise ProjectNotOpened(f"{shot.id}: {shot.project}: {error.read().decode(errors='replace')[:300]}") from None
    except (OSError, ValueError) as error:
        raise ProjectNotOpened(f"{shot.id}: {shot.project}: {error}") from None
    return str(project["sheets"][0]["name"])


def take_shot(
    browser: Any, settings: Settings, base: str, contexts: dict, shot: Shot, clock: datetime, interactive: bool = False
) -> None:
    """Take one screenshot.

    Args:
        browser: The Playwright browser.
        settings: The settings.
        base: The base URL.
        contexts: Logged-in contexts by role, filled on first use and shared by later shots.
        shot: The shot.
        clock: The fixed time of every context.
        interactive: Wait for Enter before marking a shot that has a ``manual`` reason.
    """
    ready = settings.ready
    if shot.project:
        ready = [{"css": "button.tab", "within": ".file-tabs", "has_text": open_project(settings, shot)}]
    own = not settings.needs_login(shot.role)
    if own:
        context = _new_context(browser, settings, shot.viewport, clock)
    else:
        if shot.role not in contexts:
            contexts[shot.role] = _login(browser, settings, base, shot.role, clock)
        context = contexts[shot.role]
    page = None
    try:
        page = context.new_page()
        page.set_viewport_size(shot.viewport)
        page.goto(base + shot.url if shot.url.startswith("/") else shot.url)
        for locator in ready:
            find(page, locator).wait_for(state="visible", timeout=LOGIN_TIMEOUT_MS)
        for step in shot.steps:
            if step.action == "goto":
                page.goto(base + step.value)
                continue
            if step.action == "press":
                page.keyboard.press(step.value)
                continue
            if step.action == "prompt":
                page.once("dialog", lambda dialog, text=step.value: dialog.accept(os.path.expanduser(text)))
                continue
            if step.action in POINTER_ACTIONS:
                _pointer(page, step)
                continue
            if step.action in ("view", "script"):
                job = {"op": step.action, "target": step.locator, "code": step.value}
                if page.evaluate(DRAWING_JS.read_text(encoding="utf-8"), job) is None:
                    raise PlaceNotFound(f"{step.action}: {step.locator} is not on the open sheet")
                continue
            target = find(page, step.locator)
            if step.action == "fill":
                target.fill(step.value, timeout=FIND_TIMEOUT_MS)
            elif step.action == "select":
                target.select_option(label=step.value, timeout=FIND_TIMEOUT_MS)
            elif step.action == "upload":
                with page.expect_file_chooser(timeout=FIND_TIMEOUT_MS) as chooser:
                    target.click(timeout=FIND_TIMEOUT_MS)
                chooser.value.set_files(str(settings.base_dir / step.value))
            else:
                target.wait_for(state="visible", timeout=FIND_TIMEOUT_MS)
        if interactive and shot.manual:
            input(f"{shot.id}: {shot.manual} (operate the browser, then press Enter) ")
        rects = _overlay(page, shot)
        settings.images_dir.mkdir(parents=True, exist_ok=True)
        image = str(settings.images_dir / f"{shot.id}.png")
        if shot.clip == CLIP_MARKS:
            page.screenshot(path=image, clip=padded_clip(around(rects), shot.clip_pad, shot.viewport))
        elif shot.clip and shot.clip_pad:
            box = page.locator(shot.clip).first.bounding_box(timeout=FIND_TIMEOUT_MS)
            page.screenshot(path=image, clip=padded_clip(box, shot.clip_pad, shot.viewport))
        elif shot.clip:
            page.locator(shot.clip).screenshot(path=image)
        else:
            page.screenshot(path=image)
    finally:
        _close_quietly(page)
        if own:
            _close_quietly(context)


def main(argv: list[str] | None = None) -> int:
    """Run the command line.

    Args:
        argv: The arguments; ``sys.argv[1:]`` when omitted.

    Returns:
        0 when every selected shot was taken, 1 when any failed, 2 on bad arguments.
    """
    parser = argparse.ArgumentParser(description="Take user-manual screenshots with numbered callouts.")
    parser.add_argument("--shots", type=Path, default=Path("manual/shots.yaml"), help="the shot list")
    parser.add_argument("--base", help="base URL (default: settings.base_url)")
    parser.add_argument("--api", metavar="URL", help="the app's API address (default: settings.api_url)")
    parser.add_argument(
        "--allow-daily-app", action="store_true",
        help="allow the default address: its open drawing is replaced and macros and parts are saved to its folders",
    )
    parser.add_argument("--only", nargs="+", metavar="ID", help="take only these shot ids")
    parser.add_argument("--clock", metavar="ISO", help="the time every page sees, with a UTC offset (default: now, UTC)")
    parser.add_argument("--interactive", action="store_true", help="show the browser and wait on manual shots")
    parser.add_argument("--channel", default="chromium", help="the browser: chromium (default) or chrome")
    parser.add_argument("--lang", choices=("ja", "en"), default="ja", help="the language of the pictures")
    parser.add_argument("--check", action="store_true", help="validate the shot list and its pages, then exit")
    parser.add_argument("--list", action="store_true", help="list the shots, then exit")
    args = parser.parse_args(argv)
    try:
        clock = parse_clock(args.clock) if args.clock else datetime.now(timezone.utc).replace(second=0, microsecond=0)
    except ValueError as error:
        print(f"--clock: {error}", file=sys.stderr)
        return 2
    try:
        settings, shots = load_shots(args.shots)
        if args.lang == "en":
            settings, shots = in_english(settings, shots, english_texts(args.shots.resolve().parents[1]))
    except ShotFormatError as error:
        print(f"{args.shots}: {error}", file=sys.stderr)
        return 2
    if args.check:
        problems = check_pages(settings, shots)
        for problem in problems:
            print(problem, file=sys.stderr)
        if not problems:
            print(f"{len(shots)} shots ok")
        return 1 if problems else 0
    if args.list:
        for shot in shots:
            print(f"{shot.id}\t{shot.page or '-'}\t{shot.manual or ''}")
        return 0
    if args.api:
        settings = replace(settings, api_url=args.api.rstrip("/"))
    if settings.api_url == DEFAULT_API_URL and not args.allow_daily_app:
        print(
            f"{DEFAULT_API_URL} is the app in daily use, and the shots replace its open drawing. "
            "Start another app (tools/manual/README.md) and give --api, or add --allow-daily-app.",
            file=sys.stderr,
        )
        return 2
    base = (args.base or settings.base_url).rstrip("/")
    if not base:
        print("give --base or settings.base_url", file=sys.stderr)
        return 2
    if args.only:
        unknown = sorted(set(args.only) - {shot.id for shot in shots})
        if unknown:
            print(f"unknown shot id: {', '.join(unknown)}", file=sys.stderr)
            return 2
        shots = [shot for shot in shots if shot.id in args.only]
    elif not args.interactive:
        for shot in shots:
            if shot.manual:
                print(f"{shot.id}: skipped ({shot.manual})")
        shots = [shot for shot in shots if not shot.manual]
    from playwright.sync_api import sync_playwright

    with sync_playwright() as playwright:
        # The full Chromium build renders date and time inputs in the context locale; the headless shell does not.
        browser = playwright.chromium.launch(channel=args.channel, headless=not args.interactive)
        contexts: dict = {}
        try:
            return run_all(
                shots, lambda shot: take_shot(browser, settings, base, contexts, shot, clock, args.interactive)
            )
        finally:
            for context in contexts.values():
                _close_quietly(context)
            browser.close()


if __name__ == "__main__":
    sys.exit(main())
