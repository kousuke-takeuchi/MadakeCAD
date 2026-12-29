"""Build the manual (Japanese and English) and the testkit (manual + test-run page) into dist/.

Usage: python tools/manual/build.py [--only manual|testkit|manual-en]
"""

from __future__ import annotations

import argparse
import re
import runpy
import shutil
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from sphinx.util.tags import Tags

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "manual"
# The repository root keeps dist/ for the frontend build, so the manual output stays under manual/.
DIST = SOURCE / "dist"
DOCTREES = SOURCE / "build" / "doctrees"
VARIANTS = ("manual", "testkit", "manual-en")
TAGS = {"testkit": "testkit", "manual-en": "en"}
# Worker processes of one Sphinx run. The variants are built at the same time, so two runs share the CPU.
SPHINX_JOBS = 4

_SAFE_NAME = re.compile(r"[A-Za-z0-9._-]+")
_HTML_EXTERNAL = re.compile(
    r"""<(?:script|link)\b[^>]*\b(?:src|href)\s*=\s*["']?(?:https?:)?//[^"'\s>]*""", re.I
)
_CSS_EXTERNAL = re.compile(r"""url\(\s*["']?(?:https?:)?//[^)]*\)""", re.I)


def read_project_info(conf_path: Path) -> tuple[str, str]:
    namespace = runpy.run_path(str(conf_path), init_globals={"tags": Tags()})
    project = str(namespace.get("project", ""))
    release = str(namespace.get("release", ""))
    if not _SAFE_NAME.fullmatch(project):
        raise ValueError(
            f"conf.py の project は英数字と . _ - だけにしてください（現在: {project!r}）。"
            "画面に出す名前は html_title に書きます。"
        )
    if not _SAFE_NAME.fullmatch(release):
        raise ValueError(f"conf.py の release は英数字と . _ - だけにしてください（現在: {release!r}）")
    return project, release


def find_external_refs(out_dir: Path) -> list[str]:
    found: list[str] = []
    for path in sorted(out_dir.rglob("*")):
        if path.suffix == ".html":
            pattern = _HTML_EXTERNAL
        elif path.suffix == ".css":
            pattern = _CSS_EXTERNAL
        else:
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        for match in pattern.finditer(text):
            found.append(f"{path.relative_to(out_dir).as_posix()}: {match.group(0)}")
    return found


def make_zip(folder: Path) -> Path:
    archive = folder.with_name(folder.name + ".zip")
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as z:
        for path in sorted(folder.rglob("*")):
            if path.is_file():
                z.write(path, (Path(folder.name) / path.relative_to(folder)).as_posix())
    return archive


def build_variant(variant: str, project: str, release: str, dist: Path) -> Path:
    out = dist / f"{project}-{variant}-{release}"
    if out.exists():
        shutil.rmtree(out)
    archive = out.with_name(out.name + ".zip")
    if archive.exists():
        archive.unlink()
    command = [
        sys.executable, "-m", "sphinx", "-E", "-W", "--keep-going", "-j", str(SPHINX_JOBS),
        "-b", "html", "-d", str(DOCTREES / variant),
    ]
    if variant in TAGS:
        command += ["-t", TAGS[variant]]
    command += [str(SOURCE), str(out)]
    done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    print(done.stdout, end="", flush=True)  # in one piece: the other variant prints too
    done.check_returncode()
    (out / ".buildinfo").unlink(missing_ok=True)
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=VARIANTS)
    args = parser.parse_args(argv)
    try:
        project, release = read_project_info(SOURCE / "conf.py")
    except ValueError as exc:
        print(f"エラー: {exc}", file=sys.stderr)
        return 2
    variants = [args.only] if args.only else list(VARIANTS)
    with ThreadPoolExecutor(len(variants)) as pool:
        builds = {v: pool.submit(build_variant, v, project, release, DIST) for v in variants}
    for variant, build in builds.items():
        try:
            out = build.result()
        except subprocess.CalledProcessError:
            print(f"エラー: {variant} のビルドに失敗しました（上の警告を確認してください）", file=sys.stderr)
            return 1
        external = find_external_refs(out)
        if external:
            print("エラー: 外部 URL を参照しています。オフラインで開けません:", file=sys.stderr)
            for line in external:
                print(f"  {line}", file=sys.stderr)
            return 1
        archive = make_zip(out)
        print(f"{variant}: {out.relative_to(ROOT)}  {archive.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
