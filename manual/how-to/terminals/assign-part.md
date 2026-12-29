# 端子台に部品の型番を割り当てる

部品DBに登録した端子台の型番を、端子台に割り当てます。

:::{admonition} 前提
:class: prereq
1. 端子台を配置したシートを表示していること。
2. 端子台エディタの開き方は{doc}`/how-to/terminals/open-editor`を参照してください。
3. 端子台の部品を部品DBに登録していること。登録は{doc}`/how-to/parts/index`を参照してください。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- 端子台エディタ
- ［部品割当］
- 型番を選択
- ［割当］
:::

## 手順

```{image} /_images/terminals-part-popover.png
:alt: ［部品割当］の画面。検索欄、部品の行、［割当］の位置。
```

:::{div} steps
1. 端子台エディタを開きます。
2. ［部品割当］をクリックします。
3. 検索欄に型番または品名を入力します。
4. 一覧から部品を選択します。
5. ［割当］をクリックします。
:::

:::{admonition} 結果
:class: result
端子台に型番と端子台の種別が設定されます。部品表には、この型番で出力されます。`Ctrl+Z`（macOSは `Cmd+Z`）で元に戻せます。
:::

種別は、部品DBの登録内容に従い、［貫通］、［多段］、［ヒューズ］、［断路］のいずれかです。

## テストケース

```{testcase-links} TC-TERM-014
```
