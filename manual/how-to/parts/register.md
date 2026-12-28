# 部品と電線品番表を登録する

部品DBの部品と、プロジェクトの電線品番表を登録します。部品を登録する画面はありません。自動化の機能を使います。電線品番表は、画面でも編集できます（{doc}`/how-to/parts/wire-parts`）。

:::{admonition} 前提
:class: prereq
1. アプリを起動していること。
2. 自動化の機能を使えること（{doc}`/how-to/automation/index`）。
:::

:::{div} flow
- 登録方法を選択
- 内容を送信
- 検索して確認
:::

## 部品を登録する

| 方法 | 指定 |
|---|---|
| MCP | `upsert_part`（削除は `delete_part`）。{doc}`/how-to/automation/mcp`を参照してください。 |
| Link API | `POST /api/v1/parts`（削除は `DELETE /api/v1/parts/{型番}`）。{doc}`/how-to/automation/link-api`を参照してください。 |

型番（`part_no`）が同じ部品があると、内容が上書きされます。

| 項目 | 内容 |
|---|---|
| `part_no` | 型番 |
| `maker`、`name`、`category` | メーカー、名称、分類 |
| `symbol_id` | 配置するシンボル。空だと画面から配置できません。 |
| `rated_voltage`、`rated_current_a` | 定格電圧、定格電流 (A) |
| `ratings` | 「電気特性」の項目ごとの定格。例: `{"coil_v":24,"coil_a":0.04}`。指定しない場合は、定格電圧と定格電流から設定します。値は数値か「500 mA」の形式です。読み取れない値がある部品は登録できません。エラーに型番と項目名を表示します。 |
| `contact_config` | 接点構成（`2NO+2NC` の形式） |
| `functions` | 端子の定義（JSONの文字列。{ref}`端子の定義 <parts-functions>`） |

:::{warning}
上書きでは、指定しなかった項目は空になります。変更するときは、すべての項目を指定してください。
:::

(parts-functions)=
### 端子の定義

リレー、電磁接触器、タイマの実際の端子番号を登録します。種類（`kind`）と端子番号（`terminals`）の一覧です。

```text
[{"kind":"coil","terminals":["A1","A2"]},
 {"kind":"main_pole","terminals":["1/L1","2/T1","3/L2","4/T2","5/L3","6/T3"]},
 {"kind":"contact_no","terminals":["13","14"]},
 {"kind":"contact_nc","terminals":["21","22"]}]
```

| `kind` | 対象のシンボル | `terminals` の順 |
|---|---|---|
| `coil` | リレーコイル、タイマのコイル | 2つ |
| `contact_no`、`contact_nc` | a接点、b接点 | 2つ |
| `contact_co` | c接点 | 共通、a側、b側の3つ |
| `main_pole` | 電磁接触器の主接点(3極) | 1極目の1次、2次から順に6つ |

タイマの限時接点には、遅延の区分（`delay`）も登録します。`on` が限時動作、`off` が限時復帰です。遅延のない接点には登録しません。

```text
[{"kind":"coil","terminals":["A1","A2"],"delay":"on"},
 {"kind":"contact_no","terminals":["13","14"]},
 {"kind":"contact_co","terminals":["15","18","16"],"delay":"on"}]
```

`delay` のない接点は、限時接点のシンボルには割り当てられません。

端子番号は、部品の仕様書の表記で入力します。形式に誤りがある内容と、同じ端子番号が2回ある内容は、登録できません。

3Dモデルのファイルは、画面で登録できます（{doc}`/how-to/parts/model-3d`）。

## 電線品番表を登録する

電線品番表は、線色、線径sq、電線品番、備考（省略できます）のCSVで登録します。

```text
線色,線径sq,電線品番,備考
赤,0.75,SAMPLE0001,
水色,0.3,SAMPLE0002,
```

| 方法 | 指定 |
|---|---|
| Link API | `POST /api/v1/project/wire-parts/csv` の `csv` に、CSVの内容を指定します。 |
| MCP、`madake exec` | `set_wire_parts` で表を指定します。 |

CSVに誤りが1行でもあると、表は変更されません。

:::{warning}
登録すると、表全体が置き換わります。誤って置き換えたときは、［元に戻す］を実行してください。
:::

Link APIの `/api/v1/wire-parts` は、部品DB側の別の表です。［品番 (自動)］には使われません。

## テストケース

```{testcase-links} TC-PARTS-008
```
