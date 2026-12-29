"""Tests for the pure functions of manual_shots.py (no browser needed)."""

import json
from pathlib import Path

import pytest

import manual_shots as ms

SHOTS = Path(__file__).resolve().parents[3] / "manual" / "shots.yaml"
VIEWPORT = {"width": 1000, "height": 800}


def test_project_shot_list_loads_and_points_at_existing_pages(capsys):
    assert ms.main(["--shots", str(SHOTS), "--check"]) == 0
    settings, shots = ms.load_shots(SHOTS)
    assert settings.app_settings == {"language": "ja"}
    assert all(not settings.needs_login(shot.role) for shot in shots)


def test_check_reports_a_missing_page_and_upload_file(tmp_path, capsys):
    path = tmp_path / "shots.yaml"
    path.write_text(
        "shots:\n  - {id: a, url: /, page: gone, steps: [{upload: {text: x}, value: no.png}]}\n", encoding="utf-8"
    )
    assert ms.main(["--shots", str(path), "--check"]) == 1
    err = capsys.readouterr().err
    assert "page 'gone' does not exist" in err and "upload file 'no.png' does not exist" in err


def test_marks_may_be_omitted_and_new_steps_are_checked():
    assert ms.validate_marks(None, "s") == [] and ms.validate_marks([], "s") == []
    steps = ms.validate_steps([{"press": "Control+f"}, {"prompt": "/x"}, {"upload": {"text": "a"}, "value": "f"}], "s")
    assert [s.action for s in steps] == ["press", "prompt", "upload"]
    for bad in ([{"press": ""}], [{"prompt": "x", "value": 1}], [{"upload": {"text": "a"}}]):
        with pytest.raises(ms.ShotFormatError):
            ms.validate_steps(bad, "s")


def test_settings_route_overrides_get_and_never_forwards_put():
    calls = {}

    class Response:
        def json(self):
            return {"language": "en", "provider": "claude_cli"}

    class Request:
        def __init__(self, method):
            self.method = method
            self.headers = {"origin": "http://localhost:1420"}
            self.post_data_json = {"language": "ja", "provider": "gemini"}

    class Route:
        def __init__(self, method):
            self.request = Request(method)

        def fetch(self, url=None):
            calls["url"] = url
            calls["fetched"] = calls.get("fetched", 0) + 1
            return Response()

        def fulfill(self, **kwargs):
            calls[self.request.method] = kwargs

    handle = ms.settings_route({"language": "ja"})
    handle(Route("GET"))
    handle(Route("PUT"))
    assert calls["GET"]["json"] == {"language": "ja", "provider": "claude_cli"}
    assert calls["PUT"]["json"]["provider"] == "gemini" and calls["fetched"] == 1


def test_role_that_logs_in_needs_login_settings(tmp_path):
    path = tmp_path / "shots.yaml"
    path.write_text("shots:\n  - {id: a, role: owner, url: /, marks: [{text: x, n: 1}]}\n", encoding="utf-8")
    with pytest.raises(ms.ShotFormatError, match="settings.login is missing"):
        ms.load_shots(path)


@pytest.mark.parametrize(
    "raw, message",
    [
        ({"role": "button"}, "role without a name"),
        ({"name": "x"}, "needs exactly one"),
        ({"text": "x", "label": "y"}, "needs exactly one"),
        ({"text": "x", "nth": "1"}, "non-integer nth"),
        ({"text": "x", "bogus": 1}, "unknown key"),
    ],
)
def test_bad_locators_are_refused(raw, message):
    with pytest.raises(ms.ShotFormatError, match=message):
        ms.validate_locator(raw, "s", "a mark")


def test_marks_are_sorted_and_numbers_used_once():
    marks = ms.validate_marks([{"text": "b", "n": 2}, {"text": "a", "n": 1}], "s")
    assert [m.n for m in marks] == [1, 2]
    with pytest.raises(ms.ShotFormatError):
        ms.validate_marks([{"text": "a", "n": 1}, {"text": "b", "n": 1}], "s")
    with pytest.raises(ms.ShotFormatError):
        ms.validate_marks([{"text": "a", "n": 0}], "s")


def test_steps_check_values_and_goto_paths():
    steps = ms.validate_steps([{"fill": {"label": "x"}, "value": 5}, {"goto": "/next"}], "s")
    assert steps[0].value == "5" and steps[1].value == "/next"
    for bad in ([{"fill": {"label": "x"}}], [{"goto": "next"}], [{"click": {"text": "x"}, "value": 1}]):
        with pytest.raises(ms.ShotFormatError):
            ms.validate_steps(bad, "s")


def test_badge_sits_outside_top_left_when_there_is_room():
    rect = {"left": 100, "top": 100, "width": 50, "height": 20}
    assert ms.badge_position(rect, VIEWPORT) == {"left": 100 - 6 - 26, "top": 100 - 6 - 26}


def test_badge_falls_back_and_stays_inside_the_viewport():
    rect = {"left": 0, "top": 0, "width": 50, "height": 20}
    pos = ms.badge_position(rect, VIEWPORT)
    assert pos == {"left": 0, "top": 26}
    corner = {"left": 990, "top": 790, "width": 50, "height": 50}
    pos = ms.badge_position(corner, VIEWPORT)
    assert 0 <= pos["left"] <= 1000 - 26 and 0 <= pos["top"] <= 800 - 26


def test_badge_place_right_is_centred_on_the_height():
    rect = {"left": 100, "top": 100, "width": 50, "height": 40}
    assert ms.badge_position(rect, VIEWPORT, "right") == {"left": 156, "top": 107}


def test_intersects_viewport():
    assert ms.intersects_viewport({"left": 10, "top": 10, "width": 5, "height": 5}, VIEWPORT)
    assert not ms.intersects_viewport({"left": 1000, "top": 10, "width": 5, "height": 5}, VIEWPORT)
    assert not ms.intersects_viewport({"left": 10, "top": 10, "width": 0, "height": 5}, VIEWPORT)


def test_clock_needs_an_offset():
    assert ms.parse_clock("2026-01-15T10:00:00+09:00").utcoffset().total_seconds() == 9 * 3600
    with pytest.raises(ValueError):
        ms.parse_clock("2026-01-15T10:00:00")


def test_login_failed_never_names_the_account():
    assert "secret" not in str(ms.LoginFailed("owner"))


def test_run_all_keeps_going_after_a_failure(capsys):
    shots = [ms.Shot("a", "none", "/", VIEWPORT), ms.Shot("b", "none", "/", VIEWPORT)]
    taken = []

    def take(shot):
        if shot.id == "a":
            raise ms.MarkNotFound("a", 1)
        taken.append(shot.id)

    assert ms.run_all(shots, take) == 1
    assert taken == ["b"]
    assert "a: mark 1 not found" in capsys.readouterr().err


def drawing():
    wire = {"kind": "wire", "id": "w", "number": "n1"}
    return {"wire_numbers": {"n1": {"text": "1"}}, "sheets": [{"name": "制御回路", "entities": {"w": wire}}]}


def test_wire_numbers_are_removed_from_a_copy():
    source = drawing()
    copy = ms.without_wire_numbers(source)
    assert copy["wire_numbers"] == {} and copy["sheets"][0]["entities"]["w"] == {"kind": "wire", "id": "w"}
    assert source == drawing()


def test_project_keys_are_checked():
    settings = ms.load_settings(None, Path("."))
    base = {"id": "a", "url": "/", "project": "a.mdkproj"}
    shot = ms.build_shot({**base, "wire_numbers": False, "clip": ".x"}, settings)
    assert (shot.project, shot.wire_numbers, shot.clip) == ("a.mdkproj", False, ".x")
    for bad in ({**base, "clip": 1}, {**base, "wire_numbers": "no"}, {"id": "a", "url": "/", "wire_numbers": False}):
        with pytest.raises(ms.ShotFormatError):
            ms.build_shot(bad, settings)


def test_check_reports_a_missing_project(tmp_path, capsys):
    (tmp_path / "p.md").write_text("", encoding="utf-8")
    path = tmp_path / "shots.yaml"
    path.write_text("shots:\n  - {id: a, url: /, page: p, project: gone.mdkproj}\n", encoding="utf-8")
    assert ms.main(["--shots", str(path), "--check"]) == 1
    assert "project 'gone.mdkproj' does not exist" in capsys.readouterr().err


def test_open_project_sends_a_copy_and_reports_refusals(tmp_path, monkeypatch):
    (tmp_path / "a.mdkproj").write_text(json.dumps(drawing()), encoding="utf-8")
    settings = ms.load_settings(None, tmp_path)
    shot = ms.build_shot({"id": "a", "url": "/", "project": "a.mdkproj", "wire_numbers": False}, settings)
    sent = []

    class Reply:
        def __enter__(self):
            return self

        def __exit__(self, *_):
            return False

    def urlopen(request, timeout):
        path = Path(json.loads(request.data)["path"])
        sent.append((request.full_url, path.parent != tmp_path, json.loads(path.read_text(encoding="utf-8"))))
        return Reply()

    monkeypatch.setattr(ms.urllib.request, "urlopen", urlopen)
    assert ms.open_project(settings, shot) == "制御回路"
    assert sent == [("http://127.0.0.1:9310/api/v1/load", True, ms.without_wire_numbers(drawing()))]

    def refused(request, timeout):
        raise ms.urllib.error.URLError("refused")

    monkeypatch.setattr(ms.urllib.request, "urlopen", refused)
    with pytest.raises(ms.ProjectNotOpened, match="a: a.mdkproj"):
        ms.open_project(settings, shot)


def test_drawing_targets_are_validated():
    assert ms.validate_target({"device": "K1", "symbol": "relay_coil", "n": 1}, "s", "m", ("n",)) == {
        "device": "K1", "symbol": "relay_coil"
    }
    assert ms.is_drawing(ms.validate_target({"paper": [1, 2.5]}, "s", "m"))
    assert not ms.is_drawing(ms.validate_target({"text": "a"}, "s", "m"))
    for bad in ({"paper": [1]}, {"paper": [1, "2"]}, {"device": ""}, {"entity": "a", "nth": 1}, {"device": "K1", "text": "x"}):
        with pytest.raises(ms.ShotFormatError):
            ms.validate_target(bad, "s", "m")


def test_pointer_view_and_script_steps_are_validated():
    steps = ms.validate_steps(
        [
            {"right_click": {"device": "PB1"}},
            {"drag": {"paper": [1, 2]}, "to": {"paper": [3, 4]}, "modifiers": ["Shift"]},
            {"view": {"paper": [0, 0, 10, 10]}},
            {"script": "store.selection = new Set()"},
        ],
        "s",
    )
    assert [s.action for s in steps] == ["right_click", "drag", "view", "script"]
    assert steps[1].to == {"paper": [3, 4]} and steps[1].modifiers == ("Shift",)
    for bad in (
        [{"drag": {"paper": [1, 2]}}],
        [{"click": {"text": "a"}, "to": {"text": "b"}}],
        [{"view": {"text": "a"}}],
        [{"fill": {"device": "K1"}, "value": "x"}],
        [{"script": ""}],
    ):
        with pytest.raises(ms.ShotFormatError):
            ms.validate_steps(bad, "s")


def test_include_adds_the_shots_of_other_files(tmp_path):
    (tmp_path / "part").mkdir()
    (tmp_path / "part" / "b.yaml").write_text("- {id: b, url: /}\n", encoding="utf-8")
    path = tmp_path / "shots.yaml"
    path.write_text('include: ["part/*.yaml"]\nshots:\n  - {id: a, url: /}\n', encoding="utf-8")
    assert [shot.id for shot in ms.load_shots(path)[1]] == ["a", "b"]
    path.write_text('include: ["none/*.yaml"]\nshots: []\n', encoding="utf-8")
    with pytest.raises(ms.ShotFormatError):
        ms.load_shots(path)


def test_api_route_sends_requests_to_the_chosen_app():
    seen = []

    class Route:
        class request:  # noqa: N801
            url = "http://localhost:9310/api/v1/parts?q=a"

        def continue_(self, url):
            seen.append(url)

    ms.api_route("http://127.0.0.1:9312/api/v1")(Route())
    assert seen == ["http://127.0.0.1:9312/api/v1/parts?q=a"]


def test_a_mark_can_reach_to_a_second_element():
    mark = ms.validate_marks([{"css": ".a", "n": 1, "to": {"css": ".b", "nth": 2}}], "a")[0]
    assert mark.to == {"css": ".b", "nth": 2}
    with pytest.raises(ms.ShotFormatError):
        ms.validate_marks([{"css": ".a", "n": 1, "to": {"n": 2}}], "a")


def test_the_app_in_daily_use_is_refused_unless_allowed(tmp_path, capsys):
    path = tmp_path / "shots.yaml"
    path.write_text("settings: {base_url: http://localhost:1}\nshots: [{id: a, url: /}]\n", encoding="utf-8")
    assert ms.main(["--shots", str(path)]) == 2
    assert "daily use" in capsys.readouterr().err
    for allowed in (["--allow-daily-app"], ["--api", "http://127.0.0.1:9311/api/v1"]):
        assert ms.main(["--shots", str(path), *allowed, "--only", "missing"]) == 2
        assert "unknown shot id" in capsys.readouterr().err


def test_padded_clip_grows_and_stays_inside_the_viewport():
    assert ms.padded_clip({"x": 100, "y": 10, "width": 50, "height": 60}, 40, VIEWPORT) == {
        "x": 60, "y": 0, "width": 130, "height": 110
    }
    assert ms.padded_clip({"x": 900, "y": 700, "width": 90, "height": 90}, 40, VIEWPORT)["width"] == 140
    settings = ms.Settings()
    assert ms.build_shot({"id": "a", "url": "/", "clip": ".x", "clip_pad": 4}, settings).clip_pad == 4
    for bad in ({"clip_pad": 4}, {"clip": ".x", "clip_pad": -1}):
        with pytest.raises(ms.ShotFormatError):
            ms.build_shot({"id": "a", "url": "/", **bad}, settings)


def test_clip_marks_covers_every_mark_and_needs_one():
    rects = [{"left": 10, "top": 20, "width": 30, "height": 10}, {"left": 100, "top": 5, "width": 20, "height": 10}]
    assert ms.around(rects) == {"x": 10, "y": 5, "width": 110, "height": 25}
    with pytest.raises(ms.ShotFormatError):
        ms.build_shot({"id": "a", "url": "/", "clip": "marks"}, ms.Settings())
