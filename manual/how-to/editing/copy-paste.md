# 回路をコピーして貼り付ける

選択した要素を、同じシートまたは別のシートに複製します。

:::{admonition} 前提
:class: prereq
1. プロジェクトを開いていること。
2. 回路図のシートを表示していること。
:::

画面の例は、{download}`見本ファイル 02-self-holding-relay.mdkproj </samples/02-self-holding-relay.mdkproj>`を開いた状態です（{doc}`/tutorials/self-holding`）。

:::{div} flow
- 要素を選択
- コピー
- 貼り付け位置をクリック
:::

## 手順

```{image} /_images/editing-copy-paste.png
:alt: K1の接点と表示灯L1の行をコピーして、貼り付け位置を指定している画面。手順1と4の位置に番号があります。
```

:::{div} steps
1. コピーする要素を選択します。
2. `Ctrl+C`（macOSは `Cmd+C`）でコピーします。
3. `Ctrl+V`（macOSは `Cmd+V`）で貼り付けを開始します。
4. 貼り付ける位置をクリックします。
5. `Esc` キーで貼り付けを終了します。
:::

:::{admonition} 結果
:class: result
クリックした位置に回路が配置されます。参照記号は自動で振り直されます。終了するまで、続けて何度でも配置できます。
:::

## 貼り付ける向きを変更する

クリックする前に、次のキーで回路全体の向きを変更できます。

| キー | 内容 |
|---|---|
| `R` | 90度回転 |
| `X` | 左右に反転 |
| `Y` | 上下に反転 |

## テストケース

```{testcase-links} TC-EDIT-020 TC-EDIT-021 TC-EDIT-022
```
