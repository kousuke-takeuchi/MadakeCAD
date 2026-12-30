#!/usr/bin/env python3
"""Build the public site (GitHub Pages) into site/dist/.

    python3 tools/site/build.py                       preview, with placeholder download links
    python3 tools/site/build.py --release FILE        published site; FILE is the output of
        gh release view --json tagName,publishedAt,assets
    ... --manual-ja DIR --manual-en DIR               add the built manuals
    ... --samples DIR                                 sample projects (default: manual/samples)

English is the default language: / is the English page and /ja/ the Japanese one, with their manuals
in /manual/ and /ja/manual/. Without --manual-en the English page links to the Japanese manual.
Texts are in site/ja.html and site/en.html. The look (site.css, site.js, assets/) and the
colours (tokens.css) come from design/opendesign/, so the design and the site cannot differ.
Only the standard library is used.

The published site takes the manuals and the samples from the release tag, not from master: the
released app cannot open samples in a newer file format.
"""
from __future__ import annotations

import argparse
import html
import json
import re
import shutil
import sys
from datetime import datetime, timedelta, timezone
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import quote, unquote

ROOT = Path(__file__).resolve().parents[2]
BASE_URL = "https://kousuke-takeuchi.github.io/MadakeCAD/"
# v0.5.0 cannot open the sample circuits and lacks functions the page describes.
TOO_OLD = (0, 5, 0)
JST = timezone(timedelta(hours=9))

OS_FILES = [
    (("macOS（Appleシリコン）", "macOS (Apple silicon)"), ["_aarch64.dmg"]),
    (("macOS（Intel）", "macOS (Intel)"), ["_x64.dmg"]),
    (("Windows 10、11（64ビット）", "Windows 10, 11 (64-bit)"), ["_x64-setup.exe", "_x64_en-US.msi"]),
    (("Linux（x86-64）", "Linux (x86-64)"), ["_amd64.AppImage", "_amd64.deb", ".x86_64.rpm"]),
]
SHEET_LABEL = (
    "三相電動機の正逆転回路の図面。左に主回路、右に24Vの制御回路、右下に表題欄がある",
    "Drawing of a forward-reverse motor starter: power circuit on the left, 24 V control circuit on the right, title block at the bottom right",
)


class SiteError(Exception):
    """The site cannot be built or must not be published."""


def version_of(release: dict) -> str:
    """Return "1.2.3" for the tag v1.2.3."""
    match = re.fullmatch(r"v(\d+\.\d+\.\d+)", release["tagName"])
    if not match:
        raise SiteError(f"release tag {release['tagName']!r} is not vX.Y.Z")
    return match[1]


def check_publishable(release: dict) -> None:
    """Refuse a release that is older than what the page describes."""
    version = version_of(release)
    if tuple(map(int, version.split("."))) <= TOO_OLD:
        raise SiteError(f"release {version} is too old for this page; publish a newer release first")


def downloads(release: dict, lang: int) -> str:
    """Return the table rows of the installers. Every installer must be attached to the release."""
    rows = []
    for names, suffixes in OS_FILES:
        links = []
        for suffix in suffixes:
            asset = next((a for a in release["assets"] if a["name"].endswith(suffix)), None)
            if asset is None:
                raise SiteError(f"release {release['tagName']} has no *{suffix} yet")
            label = "." + suffix.rsplit(".", 1)[1]
            links.append(
                f'<a href="{html.escape(asset["url"])}">{label} <span>{asset["size"] / 1e6:.1f} MB</span></a>'
            )
        rows.append(f'<tr role="row"><th role="rowheader" scope="row">{names[lang]}</th><td role="cell">{"".join(links)}</td></tr>')
    return "".join(rows)


def date_text(release: dict, lang: int) -> str:
    """Return the release date in Japan time."""
    day = datetime.fromisoformat(release["publishedAt"].replace("Z", "+00:00")).astimezone(JST)
    return f"{day.year}年{day.month}月{day.day}日" if lang == 0 else f"{day.day} {day:%B %Y}"


def json_ld(data: dict) -> str:
    """Return a structured data element that search engines read."""
    text = json.dumps({"@context": "https://schema.org", **data}, ensure_ascii=False).replace("<", "\\u003c")
    return f'<script type="application/ld+json">{text}</script>'


def head_tags(page: str, lang: int, release: dict) -> str:
    """Return the canonical, language, social preview and software tags, from the page's title and description."""
    title = re.search(r"<title>(.*?)</title>", page)[1]
    text = re.search(r'<meta name="description" content="(.*?)">', page)[1]
    url = BASE_URL + ("" if lang else "ja/")
    software = {
        "@type": "SoftwareApplication", "name": "MadakeCAD", "description": html.unescape(text), "url": url,
        "image": BASE_URL + f"assets/social-{'en' if lang else 'ja'}.png",
        "applicationCategory": "DesignApplication", "operatingSystem": "macOS, Windows 10, Windows 11, Linux",
        "softwareVersion": version_of(release), "datePublished": release["publishedAt"][:10],
        "downloadUrl": url + "#download", "inLanguage": "en" if lang else "ja",
        "license": ["https://spdx.org/licenses/MIT.html", "https://spdx.org/licenses/Apache-2.0.html"],
        "offers": {"@type": "Offer", "price": "0", "priceCurrency": "USD" if lang else "JPY"},
        "sameAs": "https://github.com/kousuke-takeuchi/MadakeCAD",
    }
    og = {
        "og:type": "website", "og:site_name": "MadakeCAD", "og:title": title, "og:description": text,
        "og:url": url, "og:image": BASE_URL + f"assets/social-{'en' if lang else 'ja'}.png", "og:image:width": "1200",
        "og:image:height": "630", "og:locale": "en_US" if lang else "ja_JP",
    }
    lines = [
        f'<link rel="canonical" href="{url}">',
        f'<link rel="alternate" hreflang="ja" href="{BASE_URL}ja/">',
        f'<link rel="alternate" hreflang="en" href="{BASE_URL}">',
        f'<link rel="alternate" hreflang="x-default" href="{BASE_URL}">',
        *(f'<meta property="{key}" content="{value}">' for key, value in og.items()),
        '<meta name="twitter:card" content="summary_large_image">',
        json_ld(software),
    ]
    return "\n".join(lines)


def render(template: str, release: dict, sheet: str, page_count: int, lang: int, manual_en: bool) -> str:
    """Fill in one page. An unknown placeholder is an error."""
    root = "" if lang else "../"
    values = {
        "root": root,
        "manual": "manual/" if lang == 0 or manual_en else "ja/manual/",
        "manual_lang": ' hreflang="ja"' if lang == 0 or not manual_en else "",
        "manual_note": "" if lang == 0 or manual_en else " (Japanese)",
        "head": head_tags(template, lang, release),
        "sheet": sheet.strip().replace("{{sheet_label}}", SHEET_LABEL[lang]),
        "pages": "".join(
            f'<img src="{root}assets/pages/{n:02}.webp" width="480" height="340" alt="" loading="lazy">'
            for n in range(1, page_count + 1)
        ),
        "version": version_of(release),
        "date": date_text(release, lang),
        "downloads": downloads(release, lang),
    }

    def value(match: re.Match) -> str:
        if match[1] not in values:
            raise SiteError(f"unknown placeholder {match[0]}")
        return values[match[1]]

    return re.sub(r"\{\{(\w+)\}\}", value, template)


class Refs(HTMLParser):
    """Collect the ids, links and loaded files of a page."""

    def __init__(self) -> None:
        super().__init__()
        self.ids: set[str] = set()
        self.links: list[str] = []
        self.loads: list[str] = []
        self.image = ""

    def handle_starttag(self, tag: str, attrs: list) -> None:
        attributes = dict(attrs)
        if tag == "meta" and attributes.get("property") == "og:image":
            self.image = attributes["content"]
        if attributes.get("id"):
            self.ids.add(attributes["id"])
        if attributes.get("data-still"):
            self.loads.append(attributes["data-still"])
        if tag == "a" and attributes.get("href"):
            self.links.append(attributes["href"])
        elif attributes.get("src"):
            self.loads.append(attributes["src"])
        elif tag == "link" and attributes.get("rel") in ("stylesheet", "icon"):
            self.loads.append(attributes["href"])


def read_refs(path: Path) -> Refs:
    refs = Refs()
    refs.feed(path.read_text(encoding="utf-8"))
    return refs


def check_page(path: Path, with_manual: bool) -> list[str]:
    """Return the problems of a page: missing files, missing anchors, files loaded from elsewhere."""
    refs = read_refs(path)
    problems = [f"loads {url}" for url in refs.loads if re.match(r"(\w+:)?//", url)]
    for url in refs.loads + refs.links:
        if re.match(r"(\w+:)?//", url) or (not with_manual and "manual/" in url):
            continue
        name, _, anchor = url.partition("#")
        target = path.parent / unquote(name) if name else path
        if not target.is_file():
            problems.append(f"missing file {url}")
        elif anchor and unquote(anchor) not in read_refs(target).ids:
            problems.append(f"missing anchor {url}")
    return [f"{path.parent.name}/{path.name}: {problem}" for problem in problems]


def sitemap(out: Path) -> str:
    """Return the sitemap of every page in out, except the index and search pages of the manuals."""
    urls = []
    for page in out.rglob("*.html"):
        name = page.relative_to(out).as_posix()
        if page.name in ("genindex.html", "search.html") or (ROOT / "site/public" / name).is_file():
            continue
        urls.append(page_url(name))
    entries = "\n".join(f"  <url><loc>{html.escape(url)}</loc></url>" for url in sorted(urls))
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{entries}\n</urlset>\n'
    )


def plain_text(markup: str) -> str:
    """Return the text of a piece of HTML on one line, without the heading's link mark."""
    markup = re.sub(r'<a class="headerlink".*?</a>', "", markup, flags=re.S)
    return " ".join(html.unescape(re.sub(r"<[^>]+>", "", markup)).split())


def shorten(text: str, limit: int) -> str:
    """Cut a description that search results cannot show in full."""
    return text if len(text) <= limit else text[: limit - 1].rstrip() + "…"


def heading(text: str) -> str:
    """Return the heading of a manual page."""
    match = re.search(r"<h1[^>]*>(.*?)</h1>", text, re.S)
    if not match:
        raise SiteError("a manual page has no heading")
    return plain_text(match[1])


def page_url(name: str) -> str:
    """Return the address of a page; an index page has the address of its folder."""
    return BASE_URL + quote(re.sub(r"(^|/)index\.html$", r"\1", name))


def add_manual_tags(out: Path) -> None:
    """Add what search engines read to the manual pages: address, languages, description and position.

    The manual is also distributed for use without a network, so its own build does not know the address.
    The index and search pages of the manual are kept out of search results.
    """
    folders = {"ja": out / "ja/manual", "en": out / "manual"}
    written = json.loads((ROOT / "site/descriptions.json").read_text(encoding="utf-8"))
    for lang, folder in folders.items():
        for page in sorted(folder.rglob("*.html")):
            text = page.read_text(encoding="utf-8")
            inside = page.relative_to(folder)
            if page.name in ("genindex.html", "search.html"):
                tags = [] if 'name="robots"' in text else ['<meta name="robots" content="noindex">']
            else:
                url = page_url(page.relative_to(out).as_posix())
                title = html.escape(plain_text(re.search(r"<title>(.*?)</title>", text, re.S)[1]))
                tags = [f'<link rel="canonical" href="{url}">']
                pair = {key: other / inside for key, other in folders.items() if (other / inside).is_file()}
                if len(pair) == 2:
                    urls = {key: page_url(file.relative_to(out).as_posix()) for key, file in pair.items()}
                    urls["x-default"] = urls["en"]
                    tags += [f'<link rel="alternate" hreflang="{key}" href="{value}">' for key, value in urls.items()]
                tags += [
                    '<meta property="og:type" content="article">', '<meta property="og:site_name" content="MadakeCAD">',
                    f'<meta property="og:title" content="{title}">', f'<meta property="og:url" content="{url}">',
                    f'<meta property="og:image" content="{BASE_URL}assets/social-{lang}.png">',
                ]
                first = re.search(r"</h1>\s*<p>(.*?)</p>", text, re.S)
                description = written.get(inside.as_posix(), {}).get(lang) or (plain_text(first[1]) if first else "")
                if description:
                    description = html.escape(shorten(description, 160 if lang == "en" else 120))
                    tags += [f'<meta name="description" content="{description}">', f'<meta property="og:description" content="{description}">']
                trail = [folder / parent / "index.html" for parent in reversed(inside.parents)]
                trail = [file for file in trail if file.is_file() and file != page] + [page]
                if len(trail) > 1:
                    tags.append(json_ld({"@type": "BreadcrumbList", "itemListElement": [
                        {"@type": "ListItem", "position": n, "name": heading(file.read_text(encoding="utf-8")),
                         "item": page_url(file.relative_to(out).as_posix())}
                        for n, file in enumerate(trail, 1)
                    ]}))
            page.write_text(text.replace("</head>", "\n".join(tags) + "\n</head>", 1), encoding="utf-8")


def add_analytics(out: Path) -> None:
    """Add the Google tag of site/analytics.html to the head of every page in out."""
    tag = (ROOT / "site/analytics.html").read_text(encoding="utf-8")
    for page in out.rglob("*.html"):
        name = page.relative_to(out).as_posix()
        if (ROOT / "site/public" / name).is_file():
            continue
        text = page.read_text(encoding="utf-8")
        text, count = re.subn(r"<meta charset=[^>]*>", lambda match: match[0] + "\n" + tag, text, count=1)
        if not count:
            raise SiteError(f"{name}: no <meta charset> to put the Google tag after")
        page.write_text(text, encoding="utf-8")


def build(
    out: Path, release: dict, manual_ja: Path | None, manual_en: Path | None,
    samples: Path = ROOT / "manual/samples", analytics: bool = False,
) -> None:
    """Write the site into out, replacing an earlier build, and check it.

    analytics adds the Google tag. Only the published site has it, so previews are not counted.
    """
    design = ROOT / "design/opendesign"
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(design / "site/assets", out / "assets")
    shutil.copytree(ROOT / "site/public", out, dirs_exist_ok=True)
    for source in (design / "tokens.css", design / "site/site.css", design / "site/site.js"):
        shutil.copy(source, out)
    shutil.copytree(samples, out / "samples", ignore=lambda _, names: [n for n in names if not n.endswith(".mdkproj")])
    for manual, target in ((manual_ja, out / "ja/manual"), (manual_en, out / "manual")):
        if manual is None:
            continue
        if not (manual / "index.html").is_file():
            raise SiteError(f"no built manual in {manual}")
        shutil.copytree(manual, target)

    sheet = (ROOT / "site/sheet.svg").read_text(encoding="utf-8")
    page_count = len(list((out / "assets/pages").glob("*.webp")))
    pages = []
    for lang, name in enumerate(("ja", "en")):
        template = (ROOT / f"site/{name}.html").read_text(encoding="utf-8")
        page = out / ("index.html" if lang else "ja/index.html")  # English is the default
        page.parent.mkdir(exist_ok=True)
        page.write_text(render(template, release, sheet, page_count, lang, manual_en is not None), encoding="utf-8")
        pages.append(page)
    problems = []
    for page in pages:
        problems += check_page(page, (manual_ja or manual_en) is not None)
        image = read_refs(page).image
        if not image.startswith(BASE_URL) or not (out / image[len(BASE_URL):]).is_file():
            problems.append(f"{page.parent.name}/{page.name}: missing preview picture {image}")
    if problems:
        raise SiteError("\n".join(problems))
    add_manual_tags(out)
    (out / "sitemap.xml").write_text(sitemap(out), encoding="utf-8")
    if analytics:
        add_analytics(out)


def main() -> int:
    parser = argparse.ArgumentParser(description="Build the public site into site/dist/.")
    parser.add_argument("--release", type=Path, help="release data from gh; without it the links are placeholders")
    parser.add_argument("--manual-ja", type=Path, help="folder of the built Japanese manual")
    parser.add_argument("--manual-en", type=Path, help="folder of the built English manual")
    parser.add_argument("--samples", type=Path, default=ROOT / "manual/samples", help="folder of the sample projects")
    args = parser.parse_args()
    out = ROOT / "site/dist"
    try:
        source = args.release or ROOT / "site/release.preview.json"
        release = json.loads(source.read_text(encoding="utf-8"))
        if args.release:
            check_publishable(release)
        build(out, release, args.manual_ja, args.manual_en, args.samples, analytics=args.release is not None)
    except SiteError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(f"built {out.relative_to(ROOT)}" + ("" if args.release else " (preview: placeholder download links)"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
