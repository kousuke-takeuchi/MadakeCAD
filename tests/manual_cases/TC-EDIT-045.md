---
id: TC-EDIT-045
title: 文字とネットラベルを含む選択の向きをまとめて変更する
objective: 種類の異なる要素の回転と、入力中の表示の操作を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/editing/properties
---
# Setup
- demo-conveyor.mdkproj を開いている
- 「制御回路」シートを表示している

# Test
## Step
［文字］をクリックして何もない所をクリックし、入力欄に「TEST」と入力してから、ホイールで拡大する
## Expect
入力欄が、クリックした位置に合わせて移動する

## Step
`Enter` キーを使い、続けて `Esc` キーを使う
## Expect
「TEST」が配置され、［選択］の状態に戻る

## Step
「TEST」、ネットラベル、シンボルを1つずつ選択し、［プロパティ］の［回転］で［90°］を選択する
## Expect
3つの要素が、それぞれの位置で90度の向きになる

## Step
元に戻す操作を1回行う
## Expect
3つの要素が変更の前の向きに戻る

## Step
「TEST」だけを選択して右クリックする
## Expect
［回転］［左右反転］［上下反転］が薄い色で表示される
