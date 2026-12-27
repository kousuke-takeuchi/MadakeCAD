---
id: TC-EDIT-028
title: 参照記号の形式を変更する
objective: 形式の変更が図面に反映され、区別できない場合は戻せないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/editing/reference
---
# Setup
- TC-EDIT-027 の手順を2つ目のステップまで実施した図面を開いている

# Test
## Step
［プロジェクト］タブの［参照記号の形式］をクリックし、［機能と位置を付ける］を選んで［保存］をクリックする
## Expect
2つのコイルが +MP1-K1 と +MP2-K1 と表示される

## Step
もう一度ダイアログを開き、［参照記号だけ］を選ぶ
## Expect
「参照記号だけでは区別できない部品が 1 組あります (+MP1-K1 と +MP2-K1)。参照記号を変更してから、形式を変更してください。」と表示され、［保存］が押せない

## Step
［キャンセル］をクリックし、［元に戻す］を1回クリックする
## Expect
2つのコイルが K1 の表示に戻る
