"""Tests of the site build. Run: python3 -m unittest discover -s tools/site/tests"""

import json
import re
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build  # noqa: E402

PREVIEW = json.loads((build.ROOT / "site/release.preview.json").read_text(encoding="utf-8"))

PAGE = """<html><head><meta charset="utf-8"><title>Start &amp; stop - Manual</title></head><body>
<h1>Start &amp; stop<a class="headerlink" href="#x">¶</a></h1>
<p>Draw a <code>start</code>
circuit.</p></body></html>"""


def release(tag="v0.6.0", **changes):
    return {**PREVIEW, "tagName": tag, **changes}


class ReleaseTest(unittest.TestCase):
    def test_old_release_is_refused(self):
        """A page for version 0.5.0 or older is not built for publishing.
        バージョン0.5.0以前のリリースでは、公開用のページを作成しない。"""
        for tag in ("v0.5.0", "v0.4.9"):
            with self.assertRaises(build.SiteError):
                build.check_publishable(release(tag))
        build.check_publishable(release("v0.5.1"))
        build.check_publishable(release("v0.10.0"))

    def test_bad_tag_is_refused(self):
        """A tag that is not vX.Y.Z is an error.
        vX.Y.Zの形ではないタグは、エラーにする。"""
        with self.assertRaises(build.SiteError):
            build.version_of(release("v0.6.0-beta"))

    def test_missing_installer_is_refused(self):
        """While an installer is not attached to the release yet, the page is not built.
        インストーラーがそろっていないリリースでは、ページを作成しない。"""
        with self.assertRaises(build.SiteError):
            build.downloads(release(assets=PREVIEW["assets"][:-1]), 0)

    def test_signature_files_are_not_offered(self):
        """Signature files next to the installers never become download links.
        インストーラーと並ぶ署名ファイルは、ダウンロードのリンクにしない。"""
        signature = {"name": "MadakeCAD_0.0.0_x64-setup.exe.sig", "size": 1, "url": "https://example.com/sig"}
        self.assertNotIn("sig", build.downloads(release(assets=[signature, *PREVIEW["assets"]]), 0))

    def test_date_is_japan_time(self):
        """The release date is shown in Japan time.
        公開日は日本時間で表示する。"""
        late = release(publishedAt="2026-12-31T20:00:00Z")
        self.assertEqual(build.date_text(late, 0), "2027年1月1日")
        self.assertEqual(build.date_text(late, 1), "1 January 2027")


class SiteTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.out = Path(folder.name) / "dist"

    def test_english_is_the_default_page(self):
        """The top page is English and the Japanese page is in ja/. Each links to the other.
        トップページは英語、日本語のページはja/に置き、互いにリンクする。"""
        build.build(self.out, release(), None, None)
        english = (self.out / "index.html").read_text(encoding="utf-8")
        japanese = (self.out / "ja/index.html").read_text(encoding="utf-8")
        self.assertIn('<html lang="en">', english)
        self.assertIn('href="ja/index.html"', english)
        self.assertIn('<html lang="ja">', japanese)
        self.assertIn('href="../index.html"', japanese)
        self.assertNotIn("{{", english + japanese)

    def copy_of_manual(self):
        """Make a folder with every manual page the site links to."""
        manual = self.out.parent / "manual"
        for name in ("ja", "en"):
            text = (build.ROOT / f"site/{name}.html").read_text(encoding="utf-8")
            for link in re.findall(r'\{\{manual\}\}([^"#]+)', text):
                (manual / link).parent.mkdir(parents=True, exist_ok=True)
                (manual / link).write_text(PAGE, encoding="utf-8")
        return manual

    def test_japanese_manual_only(self):
        """Without an English manual, the English page links to the Japanese one and says so.
        英語の取扱説明書がないとき、英語のページは日本語の取扱説明書へリンクし、日本語であることを示す。"""
        build.build(self.out, release(), self.copy_of_manual(), None)
        english = (self.out / "index.html").read_text(encoding="utf-8")
        self.assertIn('href="ja/manual/index.html" hreflang="ja">User manual (Japanese)<', english)

    def test_both_manuals(self):
        """With an English manual, each page links to the manual in its own language.
        英語の取扱説明書があるとき、それぞれのページは同じ言語の取扱説明書へリンクする。"""
        manual = self.copy_of_manual()
        build.build(self.out, release(), manual, manual)
        english = (self.out / "index.html").read_text(encoding="utf-8")
        self.assertIn('href="manual/index.html">User manual<', english)
        self.assertNotIn("(Japanese)", english)

    def test_sitemap_lists_the_pages(self):
        """The sitemap lists the pages of the site and the manuals, without search and index pages.
        サイトマップにはサイトと取扱説明書のページを載せ、検索と索引のページは載せない。"""
        manual = self.copy_of_manual()
        for name in ("search.html", "genindex.html"):
            (manual / name).write_text(PAGE, encoding="utf-8")
        build.build(self.out, release(), manual, manual)
        text = (self.out / "sitemap.xml").read_text(encoding="utf-8")
        urls = re.findall(r"<loc>(.*?)</loc>", text)
        for path in ("", "ja/", "manual/", "ja/manual/", "manual/tutorials/self-holding.html"):
            self.assertIn(build.BASE_URL + path, urls)
        self.assertFalse([url for url in urls if re.search("search|genindex|google", url)])
        self.assertEqual(len(urls), len(set(urls)))

    def test_public_files_are_published_unchanged(self):
        """Files in site/public, such as the Search Console file, are published at the top unchanged.
        site/publicのファイル（Search Consoleの確認用ファイルなど）は、内容を変えずに最上位で公開する。"""
        build.build(self.out, release(), None, None)
        files = list((build.ROOT / "site/public").iterdir())
        self.assertTrue(files)
        for file in files:
            self.assertEqual((self.out / file.name).read_bytes(), file.read_bytes())

    def test_manual_pages_have_search_tags(self):
        """A manual page names its address, its other language, its first paragraph and its place in the manual.
        取扱説明書のページに、正規のURL、もう一方の言語のページ、最初の段落、階層を入れる。"""
        manual = self.copy_of_manual()
        (manual / "search.html").write_text(PAGE, encoding="utf-8")
        build.build(self.out, release(), manual, manual)
        text = (self.out / "ja/manual/tutorials/self-holding.html").read_text(encoding="utf-8")
        path = "manual/tutorials/self-holding.html"
        self.assertIn(f'<link rel="canonical" href="{build.BASE_URL}ja/{path}">', text)
        self.assertIn(f'<link rel="alternate" hreflang="en" href="{build.BASE_URL}{path}">', text)
        self.assertIn('<meta name="description" content="Draw a start circuit.">', text)
        self.assertIn('<meta property="og:title" content="Start &amp; stop - Manual">', text)
        trail = json.loads(re.search(r'ld\+json">(.*?)</script>', text)[1])["itemListElement"]
        self.assertEqual(trail[0]["item"], build.BASE_URL + "ja/manual/")
        self.assertEqual((trail[-1]["name"], trail[-1]["item"]), ("Start & stop", build.BASE_URL + "ja/" + path))
        self.assertIn("noindex", (self.out / "manual/search.html").read_text(encoding="utf-8"))

    def test_written_description_is_used(self):
        """A manual page listed in site/descriptions.json has the description written there.
        site/descriptions.jsonにあるページには、そこに書いた説明文を使用する。"""
        manual = self.copy_of_manual()
        (manual / "tutorials/index.html").write_text(PAGE, encoding="utf-8")
        build.build(self.out, release(), manual, manual)
        self.assertIn("ten sample circuits", (self.out / "manual/tutorials/index.html").read_text(encoding="utf-8"))
        self.assertIn("10件のサンプル回路", (self.out / "ja/manual/tutorials/index.html").read_text(encoding="utf-8"))

    def test_top_pages_describe_the_software(self):
        """Each top page has structured data with the version, the price and the systems.
        トップページに、バージョン、価格、対応OSの構造化データを入れる。"""
        build.build(self.out, release(), None, None)
        for name, currency in (("index.html", "USD"), ("ja/index.html", "JPY")):
            text = (self.out / name).read_text(encoding="utf-8")
            data = json.loads(re.search(r'ld\+json">(.*?)</script>', text)[1])
            self.assertEqual((data["@type"], data["softwareVersion"]), ("SoftwareApplication", "0.6.0"))
            self.assertEqual(data["offers"], {"@type": "Offer", "price": "0", "priceCurrency": currency})

    def test_google_tag_is_on_every_published_page(self):
        """Every published page has the Google tag once, but not the Search Console file.
        公開するすべてのページにGoogleのタグを1つ入れ、Search Consoleの確認用ファイルには入れない。"""
        manual = self.copy_of_manual()
        build.build(self.out, release(), manual, manual, analytics=True)
        for page in self.out.rglob("*.html"):
            count = page.read_text(encoding="utf-8").count("googletagmanager.com/gtm.js")
            self.assertEqual(count, 0 if page.name.startswith("google") else 1, page)

    def test_preview_has_no_google_tag(self):
        """A preview has no Google tag, so looking at it is not counted as a visit.
        確認用のビルドにはGoogleのタグを入れず、アクセスとして数えない。"""
        build.build(self.out, release(), None, None)
        self.assertNotIn("googletagmanager", (self.out / "index.html").read_text(encoding="utf-8"))

    def test_missing_sample_is_found(self):
        """A link to a sample project that does not exist stops the build.
        ないサンプルのファイルへのリンクがあると、ビルドを停止する。"""
        samples = self.out.parent / "samples"
        samples.mkdir()
        with self.assertRaisesRegex(build.SiteError, "missing file samples/"):
            build.build(self.out, release(), None, None, samples)

    def test_missing_manual_page_is_found(self):
        """A link to a page that the manual does not have stops the build.
        取扱説明書にないページへのリンクがあると、ビルドを停止する。"""
        manual = self.out.parent / "manual"
        manual.mkdir()
        (manual / "index.html").write_text(PAGE, encoding="utf-8")
        with self.assertRaisesRegex(build.SiteError, "missing file manual/tutorials/"):
            build.build(self.out, release(), manual, None)

    def test_file_from_another_site_is_found(self):
        """A page that loads a file from another site is reported.
        ほかのサイトのファイルを読み込むページは、問題として報告する。"""
        page = self.out.parent / "page.html"
        page.write_text('<script src="https://example.com/a.js"></script><a href="#no">x</a>', encoding="utf-8")
        self.assertEqual(len(build.check_page(page, True)), 2)


if __name__ == "__main__":
    unittest.main()
