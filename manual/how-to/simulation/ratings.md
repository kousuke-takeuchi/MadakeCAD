# 定格超過を確認する

計算した電流や電圧が、部品と電線の限度を超えていないかを確認します。

:::{admonition} 前提
:class: prereq
1. {doc}`/how-to/simulation/run`の手順で［シミュレーション (DC動作点)］を表示していること。
2. 負荷に属性 `current_a` があること。
:::

:::{div} flow
- ［定格超過］を確認
- 行をクリック
- 図面の箇所を確認
:::

## 手順

:::{admonition} 画面写真（準備中）
:class: shot-todo
`simulation-ratings-findings`: 定格超過がある状態の［定格超過］。手順1、2の位置に番号を付ける。
:::

:::{div} steps
1. ［定格超過］の一覧を確認します。
2. 行をクリックします。
:::

:::{admonition} 結果
:class: result
対象が選択され、図面の中央に表示されます。表示倍率は変わりません。超過がないときは、［定格を超えた所はありません］と表示されます。
:::

［定格超過］の見出しの ✗、⚠、ℹ のボタンをクリックすると、その重大度の行の表示を切り替えられます。

## 確認する項目

| コード | 重大度 | 条件 | 限度の指定 |
|---|---|---|---|
| `sim.fuse_rating` | 警告 | ヒューズの電流が定格を超える | 属性 `rating_a`。なければ値の先頭の数字 |
| `sim.pin_rating` | 警告 | ピンや接点の電流が定格を超える | 属性 `pin_rating_a` |
| `sim.wire_ampacity` | エラー | 電線の電流が許容電流を超える | 線径の表 |
| `sim.wire_unchecked` | 情報 | 3.5 sqより太い電線の電流が33 Aを超える | 表の範囲外のため判定しません |
| `sim.source_overload` | 警告 | 電源の電流が許容値を超える | 属性 `i_max_a` |
| `sim.converter_overload` | 警告 | 変換器の出力電流が定格を超える | 属性 `i_out_a` |
| `sim.load_voltage` | 警告 | 負荷の端子電圧が下限を下回る | 属性 `v_min` |

`sim.source_overload`、`sim.converter_overload`、`sim.load_voltage` は、シミュレーションの役割を設定した独自のシンボルが対象です。標準のシンボルでは表示されません。役割は画面では設定できません。

許容電流の表は{doc}`/reference/verification-messages`にあります。

:::{warning}
次の場合は、超過があっても表示されません。

- 負荷に `current_a` がない。
- 3.5 sqより太い電線の電流が33 A以下である。実際の許容電流は別途確認してください。
- 定格の値が「100mA」のような形式である。100 Aとして扱います。
:::

## テストケース

```{testcase-links} TC-SIM-009 TC-SIM-010
```
