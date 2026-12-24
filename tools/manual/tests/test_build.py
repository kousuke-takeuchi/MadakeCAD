import zipfile
from pathlib import Path

import pytest

from build import find_external_refs, make_zip, read_project_info


def write_conf(tmp_path: Path, project: str) -> Path:
    conf = tmp_path / "conf.py"
    conf.write_text(
        f"project = {project!r}\nrelease = '2.0.1'\n"
        "if not tags.has('testkit'):\n    pass\n",
        encoding="utf-8",
    )
    return conf


def test_read_project_info(tmp_path):
    assert read_project_info(write_conf(tmp_path, "sample-app")) == ("sample-app", "2.0.1")


@pytest.mark.parametrize("bad", ["sample app", "a/b", "サンプル", ""])
def test_rejects_unsafe_project_name(tmp_path, bad):
    with pytest.raises(ValueError) as exc:
        read_project_info(write_conf(tmp_path, bad))
    assert "project" in str(exc.value)


def test_find_external_refs(tmp_path):
    (tmp_path / "ok.html").write_text(
        '<script src="_static/a.js"></script><a href="https://example.com">x</a>', encoding="utf-8"
    )
    (tmp_path / "bad.html").write_text(
        '<link rel="stylesheet" href="https://cdn.example.com/x.css">', encoding="utf-8"
    )
    (tmp_path / "proto.html").write_text('<script src="//cdn.example.com/x.js"></script>', encoding="utf-8")
    static = tmp_path / "_static"
    static.mkdir()
    (static / "s.css").write_text("@import url('https://fonts.example.com/f.css');", encoding="utf-8")
    found = find_external_refs(tmp_path)
    joined = "\n".join(found)
    assert "bad.html" in joined
    assert "proto.html" in joined
    assert "s.css" in joined
    assert "ok.html" not in joined


def test_make_zip(tmp_path):
    folder = tmp_path / "sample-app-manual-1.0.0"
    (folder / "sub").mkdir(parents=True)
    (folder / "index.html").write_text("x", encoding="utf-8")
    (folder / "sub" / "a.html").write_text("y", encoding="utf-8")
    archive = make_zip(folder)
    assert archive == tmp_path / "sample-app-manual-1.0.0.zip"
    with zipfile.ZipFile(archive) as z:
        assert sorted(z.namelist()) == [
            "sample-app-manual-1.0.0/index.html",
            "sample-app-manual-1.0.0/sub/a.html",
        ]
