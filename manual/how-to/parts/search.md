# コマンドラインで部品を検索する

部品DBの部品を、ターミナルで一覧表示します。

:::{admonition} 前提
:class: prereq
1. アプリを起動していること。
2. `madake` コマンドを使えること（{doc}`/how-to/automation/cli`）。
:::

:::{div} flow
- ターミナルを開く
- `madake parts` を実行
- 一覧を確認
:::

`--lang en` を指定すると、結果は英語で表示されます。

## 手順

:::{div} steps
1. ターミナルで `madake parts DEMO` を実行します。
:::

:::{admonition} 結果
:class: result
「部品: 3件」のような件数と、型番、メーカー、名称、シンボル、定格の一覧が表示されます。
:::

| 指定 | 例 | 内容 |
|---|---|---|
| 検索語 | `madake parts DEMO` | 型番、名称、メーカーの部分一致です。省略すると全件です。 |
| `--category` | `madake parts --category relay` | 分類が完全に一致する部品だけを表示します。 |

該当する部品がないときは、「該当する部品がありません。」と表示されます。

`madake parts` は検索だけを行います。登録は{doc}`/how-to/parts/register`を参照してください。

## テストケース

```{testcase-links} TC-PARTS-006 TC-PARTS-007
```
