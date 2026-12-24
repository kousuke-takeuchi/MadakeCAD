// Query splitter matching tools/ja_bigram.py: NFKC, then CJK runs become
// character bigrams. Any run shorter than 2 characters is dropped: Sphinx's
// SearchJapanese.word_filter drops them from the index, so keeping them would
// add terms that can never match (searchtools ANDs terms).
// Must be declared with `var` at top level: searchtools.js declares
// `var splitQuery` only when it is undefined, and a top-level `const`/`let`
// would clash with that declaration.
var splitQuery = (query) => {
  const CJK = "\u3005-\u3007\u3040-\u309f\u30a1-\u30fa\u30fc-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff";
  const tokenPattern = new RegExp(`[${CJK}]+|(?:(?![${CJK}])[\\p{L}\\p{N}_])+`, "gu");
  const cjkChar = new RegExp(`^[${CJK}]`, "u");
  const tokens = [];
  for (const run of query.normalize("NFKC").match(tokenPattern) || []) {
    if (run.length < 2) continue;
    if (!cjkChar.test(run)) {
      tokens.push(run);
    } else {
      for (let i = 0; i < run.length - 1; i += 1) tokens.push(run.slice(i, i + 2));
    }
  }
  return tokens;
};
