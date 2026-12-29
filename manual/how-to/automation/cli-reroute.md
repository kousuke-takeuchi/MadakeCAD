# 配線を自動で引き直す

つながりを変えずに、シートの配線を直角の線に引き直します。ここでは `madake` コマンドの手順を説明します。画面の手順は {doc}`/how-to/wiring/reroute` を参照してください。

:::{admonition} 前提
:class: prereq
1. {doc}`/how-to/automation/cli` の手順で `madake` コマンドをインストールしていること。
2. MadakeCADを起動し、プロジェクトを開いていること。
:::

画面の例は、{download}`見本ファイル 02-self-holding-relay.mdkproj </samples/02-self-holding-relay.mdkproj>`を開いた状態です（{doc}`/tutorials/self-holding`）。

:::{div} flow
- 引き直しを実行
- 結果と画面を確認
- 必要なら元に戻す
:::

`--lang en` を指定すると、結果は英語で表示されます。

## 手順

```{image} /_images/automation-reroute-before.png
:alt: PB2を上へ移動した後の制御回路。PB2の前後の配線に段差があります。
```

:::{div} steps
1. 先頭のシートの全配線を引き直します。

   ```bash
   madake reroute
   ```

2. 画面で配線を確認します。
3. 結果を取り消す場合は、次のコマンドを実行します。

   ```bash
   madake undo
   ```
:::

```{image} /_images/automation-reroute-after.png
:alt: `madake reroute --net 1 --net 2` の実行後。PB2とK1の接点の前後の配線が、曲がりの少ない経路に引き直されています。
```

:::{admonition} 結果
:class: result
引き直したネット名が表示されます。あわせて、交差と重なりの件数、配線長の合計が、実行前と実行後の値で表示されます。
シンボル、文字、ほかのネットを避け、曲がりと交差が少ない経路になります。
:::

部品を突き抜ける配線、別のネットの配線に重なる配線、別のネットのピンや接続点に触れて見える配線は、交差や曲がりが増えても引き直します。

## オプション

| オプション | 内容 |
|---|---|
| `--sheet <シートID>` | 対象のシートを指定します。省略すると先頭のシートです。 |
| `--net <ネット名>` | 引き直すネットを指定します。繰り返し指定できます。省略すると全ネットです。 |

```bash
madake reroute --net P24 --net N24
```

## そのままになるネット

引き直せないネットは、元の配線を残し、「そのままのネット:」の下に理由を英語で表示します。

| 表示される理由 | 意味 |
|---|---|
| `no such net` | 指定した名前のネットがありません。 |
| `wires differ in colour, cross-section, part number, wire number, net name, dash or weight` | 配線の色、線径、品番、線番、ネット名、線の種類が混在しています。 |
| `wires carry lengths from different sources (length_source)` | 電線長の出どころが混在しています。 |
| `a wire has a free end that touches nothing` | どこにもつながらない配線の端があります。 |
| `a cable run uses these wires (cable)` | ケーブルが使う配線です。 |
| `wires are shared by several nets (port contacts)` | 複数のネットが配線を共有しています。 |
| `another entity points at a wire or junction here (cable core, note leader, dimension, FreeCAD link, simulation fault or recorded connection data)` | ケーブルの芯、引き出し線、寸法、FreeCADの対応付け、シミュレーションのケースの故障が参照しています。または、引き直すと、接続に記録した長さや端末処理が使用されなくなります。 |
| `no route found; the old wires are kept` | 経路が見つかりません。 |
| `the new route would cross more wires; the old wires are kept` | 引き直すと、配線の交差が増えます。 |
| `the new route would have more bends; the old wires are kept` | 引き直しても配線の交差は減らず、曲がりが増えます。 |
| `the current route is already as good` | 今の経路より良い経路がありません。 |

すべての変更は1回の編集です。元に戻す操作1回で、実行前の図面に戻ります。

## テストケース

```{testcase-links} TC-CLI-014
```
