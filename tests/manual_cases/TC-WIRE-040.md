---
id: TC-WIRE-040
title: 端末処理のルールを登録する
objective: ルールの登録、並べ替え、警告、元に戻す操作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/wiring/termination-rules
---
# Setup
- demo-empty.mdkproj を開いている

# Test
## Step
［回路図］タブの［端末処理のルール...］をクリックする
## Expect
ルールがないことを示す文が表示され、［保存］は操作できない

## Step
［行を追加］を2回クリックし、2行目の［線径の下限］に 3.5 を入力する
## Expect
2行目は使用されないという警告が表示され、［保存］は操作できる

## Step
2行目の［上へ移動］をクリックする
## Expect
行の順が入れ替わり、警告が消える

## Step
1行目の［線径の上限］に 2 を入力する
## Expect
下限が上限を超えているという文が表示され、［保存］は操作できない

## Step
［線径の上限］を空欄にし、［保存］をクリックしてから、同じ画面を開き直す
## Expect
2行のルールが保存されている

## Step
画面を閉じ、［元に戻す］を1回操作してから、同じ画面を開き直す
## Expect
ルールがない状態に戻る
