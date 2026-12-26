---
id: TC-VERIFY-010
title: 同じ名前のネットラベルを置いたピンは配線がなくても接続される
objective: どのシートにも配線がないとき、同じ名前のネットラベルを置いたピンが接続済みになり、相手のないピンだけが未接続になることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/verify/run
---
# Setup
- madake コマンドをインストールしている
- 新規プロジェクトを作成し、シートを1枚追加して2枚にしている
- pins.json を次の内容の配列で作成している。<シート1> と <シート2> は madake project で確認したシートID、各要素の id は重複しないUUIDにする
- 1件目: add_entity、sheet_id は <シート1>、entity は kind symbol、symbol_id resistor、reference R1、at x 50 y 50
- 2件目: add_entity、sheet_id は <シート1>、entity は kind net_label、name X、at x 57.5 y 50
- 3件目: add_entity、sheet_id は <シート2>、entity は kind symbol、symbol_id resistor、reference R2、at x 50 y 50
- 4件目: add_entity、sheet_id は <シート2>、entity は kind net_label、name X、at x 42.5 y 50
- madake exec で pins.json を実行している

# Test
## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
［検証結果］に「R1: 未接続のピン: 1」と「R2: 未接続のピン: 2」が表示される。R1のピン2とR2のピン1は未接続のピンに含まれない

## Step
［レポート］タブの［クロスリファレンス表］をクリックし、［出力形式:］で［CSV］を選択して xref.csv を生成し、開く
## Expect
ネット X の行の接続先に R1:2 と R2:1 が出力され、シートに 1 と 2 が出力される
