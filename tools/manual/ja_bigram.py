"""Japanese search splitter: character bigrams for CJK runs.

Sphinx's Japanese search does not split the query in the browser, so a
continuous query such as "設定画面" never matches words split at index time.
Bigrams on both sides (see testkit_static/ja-search.js) make the AND search
behave like a substring search. Keep both sides' rules identical.
"""

from __future__ import annotations

import re
import unicodedata

from sphinx.search.ja import BaseSplitter

# Shared with testkit_static/ja-search.js: after NFKC, CJK runs are
# U+3005-3007, U+3040-309F, U+30A1-30FA, U+30FC-30FF, U+3400-4DBF,
# U+4E00-9FFF, U+F900-FAFF. Other word chars are letters, numbers and "_".
_CJK = "\u3005-\u3007\u3040-\u309f\u30a1-\u30fa\u30fc-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff"
_TOKEN = re.compile(rf"[{_CJK}]+|[^\W{_CJK}]+")
_CJK_CHAR = re.compile(rf"[{_CJK}]")


class BigramSplitter(BaseSplitter):
    def split(self, input: str) -> list[str]:
        tokens: list[str] = []
        for match in _TOKEN.finditer(unicodedata.normalize("NFKC", input)):
            run = match.group()
            if _CJK_CHAR.match(run) and len(run) > 1:
                tokens.extend(run[i : i + 2] for i in range(len(run) - 1))
            else:
                tokens.append(run)
        return tokens
