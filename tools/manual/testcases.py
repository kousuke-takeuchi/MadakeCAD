"""Sphinx extension: render manual test cases as an interactive test-run page."""

from __future__ import annotations

from html import escape
from pathlib import Path

from docutils import nodes
from sphinx.addnodes import pending_xref
from sphinx.locale import get_translation
from sphinx.util.docutils import SphinxDirective
from sphinx.util.osutil import relative_uri

from testcases_core import Case, CaseFormatError, load_cases

MESSAGE_CATALOG = "testkit"
_ = get_translation(MESSAGE_CATALOG)

STATIC_DIR = Path(__file__).resolve().with_name("testkit_static")
DEFAULT_PLATFORMS = ["windows", "macos", "android", "web"]
DEFAULT_LABELS = {"windows": "Windows", "macos": "macOS", "android": "Android", "web": "Web"}
PRIORITY_KEYS = {"high": "高", "medium": "中", "low": "低"}


def _raw(html: str) -> nodes.raw:
    return nodes.raw("", html, format="html")


def _text(value: str) -> str:
    return f'<div class="tc-text">{escape(value)}</div>'


class TestcasesDirective(SphinxDirective):
    has_content = False
    required_arguments = 0

    def run(self) -> list[nodes.Node]:
        cfg = self.config
        directory = (Path(self.env.srcdir) / cfg.testcases_dir).resolve()
        try:
            cases = load_cases(directory, cfg.testcases_platforms)
        except CaseFormatError as exc:
            raise self.error(str(exc)) from exc
        for case in cases:
            self.env.note_dependency(str(case.source))
            if case.howto and case.howto not in self.env.found_docs:
                raise self.error(f"{case.source}: howto のページ {case.howto} が見つかりません")

        result: list[nodes.Node] = [_raw('<div class="tc-page">'), _raw(self._header(cfg))]
        if not cases:
            result.append(_raw(f"<p>{escape(_('テストケースがありません。'))}</p>"))
        for case in cases:
            result.extend(self._case(case, cfg))
        result.append(_raw("</div>"))
        return result

    def _header(self, cfg) -> str:
        labels = cfg.testcases_platform_labels
        options = [f'<option value="">{escape(_("すべて"))}</option>']
        for key in cfg.testcases_platforms:
            options.append(f'<option value="{escape(key)}">{escape(labels.get(key, key))}</option>')
        release = escape(cfg.release or "")
        return (
            '<div class="tc-meta">'
            f'<label for="tc-tester">{escape(_("実施者"))}</label><input id="tc-tester" type="text">'
            f'<label for="tc-date">{escape(_("実施日"))}</label><input id="tc-date" type="date">'
            f'<label for="tc-version">{escape(_("対象の版"))}</label>'
            f'<input id="tc-version" type="text" value="{release}">'
            f'<label for="tc-platform">{escape(_("プラットフォーム"))}</label>'
            f'<select id="tc-platform">{"".join(options)}</select>'
            "</div>"
            '<p class="tc-summary">'
            f'{escape(_("OK"))}: <span id="tc-count-ok">0</span> / '
            f'{escape(_("NG"))}: <span id="tc-count-ng">0</span> / '
            f'{escape(_("未実施"))}: <span id="tc-count-na">0</span>'
            "</p>"
        )

    def _case(self, case: Case, cfg) -> list[nodes.Node]:
        labels = cfg.testcases_platform_labels
        cid = escape(case.id)
        platforms = " ".join(case.platforms)
        platform_names = "、".join(labels.get(p, p) for p in case.platforms)
        head = (
            f'<div class="tc-case" id="{cid}" data-platforms="{escape(platforms)}">'
            f'<h2 class="tc-title" id="tc-title-{cid}">{cid} {escape(case.title)}</h2>'
            '<dl class="tc-fields">'
            f'<dt>{escape(_("目的"))}</dt><dd>{escape(case.objective)}</dd>'
            f'<dt>{escape(_("優先度"))}</dt><dd>{escape(_(PRIORITY_KEYS[case.priority]))}</dd>'
            f'<dt>{escape(_("プラットフォーム"))}</dt><dd>{escape(platform_names)}</dd>'
        )
        if case.setup:
            head += f'<dt>{escape(_("前提条件"))}</dt><dd>{_text(case.setup)}</dd>'
        head += "</dl>"
        out: list[nodes.Node] = [_raw(head)]

        if case.howto:
            para = nodes.paragraph(classes=["tc-howto"])
            para += nodes.Text(_("手順の詳細: "))
            ref = pending_xref(
                "",
                refdomain="std",
                reftype="doc",
                reftarget="/" + case.howto,
                refexplicit=False,
                refwarn=True,
                refdoc=self.env.docname,
            )
            ref += nodes.inline(case.howto, case.howto)
            para.source = ref.source = str(case.source)
            ref.line = 1
            para += ref
            out.append(para)

        rows = "".join(
            f"<tr><td>{i}</td><td>{_text(s.action)}</td><td>{_text(s.expect)}</td></tr>"
            for i, s in enumerate(case.steps, start=1)
        )
        name = f"result-{cid}"
        radios = "".join(
            f'<label><input type="radio" name="{name}" value="{value}"'
            f'{" checked" if value == "na" else ""}> {escape(_(label))}</label>'
            for value, label in (("ok", "OK"), ("ng", "NG"), ("na", "未実施"))
        )
        tail = (
            '<table class="tc-steps"><thead><tr>'
            f'<th>#</th><th>{escape(_("操作"))}</th><th>{escape(_("期待結果"))}</th>'
            f"</tr></thead><tbody>{rows}</tbody></table>"
            # Accessible names start with the visible label (WCAG 2.5.3), then the case title.
            f'<fieldset class="tc-result" aria-labelledby="tc-result-label-{cid} tc-title-{cid}">'
            f'<legend id="tc-result-label-{cid}">{escape(_("結果"))}</legend>{radios}</fieldset>'
            f'<label class="tc-memo-label"><span id="tc-memo-label-{cid}">{escape(_("メモ"))}</span>'
            f'<textarea class="tc-memo" rows="3" aria-labelledby="tc-memo-label-{cid} tc-title-{cid}"></textarea>'
            '<div class="tc-memo-print"></div></label>'
            "</div>"
        )
        out.append(_raw(tail))
        return out


class TestcaseLinksDirective(SphinxDirective):
    """List the test cases that check the page: ``{testcase-links} TC-A-001 TC-A-002``.

    The titles come from the case files. An unknown id, or a case whose ``howto`` names another
    page, fails the build. When ``testcases_links`` is true (conf.py sets it for the testkit build)
    each entry links to the test-run page.
    """

    has_content = False
    required_arguments = 1
    final_argument_whitespace = True

    def run(self) -> list[nodes.Node]:
        cfg = self.config
        directory = (Path(self.env.srcdir) / cfg.testcases_dir).resolve()
        try:
            cases = {case.id: case for case in load_cases(directory, cfg.testcases_platforms)}
        except CaseFormatError as exc:
            raise self.error(str(exc)) from exc
        linked = bool(cfg.testcases_links)
        items = nodes.bullet_list(classes=["tc-links"])
        for case_id in self.arguments[0].split():
            case = cases.get(case_id)
            if case is None:
                raise self.error(f"テストケース {case_id} が {directory} にありません")
            if case.howto and case.howto != self.env.docname:
                raise self.error(
                    f"{case.source}: howto は {case.howto} ですが、{self.env.docname} のページから参照しています"
                )
            self.env.note_dependency(str(case.source))
            label = f"{case.id} {case.title}"
            para = nodes.paragraph()
            if linked:
                # build.py only builds HTML, so the page names end in .html.
                uri = relative_uri(f"{self.env.docname}.html", f"{cfg.testcases_page}.html")
                para += nodes.reference("", label, refuri=f"{uri}#{case.id}", internal=True)
            else:
                para += nodes.Text(label)
            items += nodes.list_item("", para)
        return [items]


def _register_static(app, config) -> None:
    config.html_static_path.append(str(STATIC_DIR))
    if (config.language or "").startswith("ja"):
        app.add_js_file("ja-search.js")


def setup(app):
    app.add_config_value("testcases_dir", "../tests/manual_cases", "env")
    app.add_config_value("testcases_page", "testkit", "env")
    app.add_config_value("testcases_links", False, "env")
    app.add_config_value("testcases_platforms", list(DEFAULT_PLATFORMS), "env")
    app.add_config_value("testcases_platform_labels", dict(DEFAULT_LABELS), "env")
    app.add_directive("testcases", TestcasesDirective)
    app.add_directive("testcase-links", TestcaseLinksDirective)
    app.add_message_catalog(MESSAGE_CATALOG, str(Path(__file__).resolve().with_name("locales")))
    app.connect("config-inited", _register_static)
    app.add_js_file("testkit.js")
    app.add_css_file("testkit.css")
    return {"version": "0.1", "parallel_read_safe": True, "parallel_write_safe": True}
