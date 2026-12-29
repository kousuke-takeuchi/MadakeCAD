# 盤の外形、DINレール、ダクトを描く

盤レイアウトシートに、盤の外形、部品を取り付けるレール、配線ダクトを作図します。

:::{admonition} 前提
:class: prereq
1. 盤レイアウトシートを表示していること。
:::

画面の例は、{download}`見本ファイル 10-conveyor-panel.mdkproj </samples/10-conveyor-panel.mdkproj>`を開いた状態です（{doc}`/tutorials/conveyor-panel`）。

:::{div} flow
- ［盤筐体］
- ［DINレール］
- ［ダクト］
- 寸法をプロパティで調整
:::

## 盤の外形を描く

```{image} /_images/panel-draw-tools.png
:alt: ［パネル］タブを開いたリボンと、［盤］グループの［盤筐体］。
```

:::{div} steps
1. ［パネル］タブをクリックします。
2. ［盤筐体］をクリックします。［盤作成］でも同じ操作になります。
3. 対角の2点をドラッグします。
4. `Esc` キーで作図を終了します。
:::

:::{admonition} 結果
:class: result
盤の外形と、10 mm内側の取付板が描かれます。名前は「CP-1」の順に付きます。
:::

## DINレールを描く

:::{div} steps
1. ［DINレール］をクリックします。
2. 取付線の高さで、左端から右端まで水平にドラッグします。
3. `Esc` キーで作図を終了します。
:::

:::{admonition} 結果
:class: result
幅35 mmのレールが描かれます。高さはドラッグを始めた位置になります。
:::

## 配線ダクトを描く

:::{div} steps
1. ［ダクト］をクリックします。
2. 対角の2点をドラッグします。
3. `Esc` キーで作図を終了します。
:::

:::{admonition} 結果
:class: result
斜線の入ったダクトが描かれます。
:::

```{image} /_images/panel-enclosure-drawn.png
:alt: 盤の外形、DINレール、配線ダクトを描き、部品を配置した盤レイアウトシート。
```

## 大きさを数値で指定する

図形を選択し、右側のプロパティで値を入力して［適用］をクリックします。

```{image} /_images/panel-rail-properties.png
:alt: DINレールを選択したときのプロパティ。［取付線 y］、［左端 x］、［右端 x］と［適用］が表示されています。
```

| 図形 | 指定できる項目 |
|---|---|
| 盤の外形 | ［名前］、［幅 mm］、［高さ mm］ |
| DINレール | ［取付線 y］、［左端 x］、［右端 x］ |
| 配線ダクト | ［幅 mm］、［高さ mm］ |

座標と大きさは実寸のmmです。大きな盤は、{doc}`尺度を変更 </how-to/panel/scale>`して用紙に収めます。

## テストケース

```{testcase-links} TC-PANEL-002 TC-PANEL-003
```
