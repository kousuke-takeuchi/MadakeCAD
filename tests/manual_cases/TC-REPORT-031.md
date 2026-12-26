---
id: TC-REPORT-031
title: ラベルを置いただけのピンが帳票の接続先になる
objective: 別のシートで配線がなくネットラベルを置いただけのピンが、電線リストとクロスリファレンス表の接続先になることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/reports/xref-table
---
# Setup
- madake コマンドをインストールしている
- 新規プロジェクトを作成し、シートを1枚追加して2枚にしている
- labels.json を次の内容の配列で作成している。<シート1> と <シート2> は madake project で確認したシートID、各要素の id は重複しないUUIDにする
- 1件目: add_entity、sheet_id は <シート1>、entity は kind symbol、symbol_id resistor、reference R1、at x 50 y 50
- 2件目: add_entity、sheet_id は <シート1>、entity は kind wire、points は x 57.5 y 50 と x 80 y 50
- 3件目: add_entity、sheet_id は <シート1>、entity は kind net_label、name X、at x 80 y 50
- 4件目: add_entity、sheet_id は <シート2>、entity は kind symbol、symbol_id resistor、reference R2、at x 50 y 50
- 5件目: add_entity、sheet_id は <シート2>、entity は kind net_label、name X、at x 42.5 y 50
- madake exec で labels.json を実行している

# Test
## Step
［レポート］タブの［From-To電線リスト］をクリックし、［出力形式:］で［CSV］を選択して wire-list.csv を生成し、開く
## Expect
データは1行で、From が R1:2、To が R2:1、備考が空欄になる

## Step
［レポート］タブの［クロスリファレンス表］をクリックし、［出力形式:］で［CSV］を選択して xref.csv を生成し、開く
## Expect
ネット X の行の接続先に R1:2 と R2:1 が出力され、シートに 1 と 2 が出力される
