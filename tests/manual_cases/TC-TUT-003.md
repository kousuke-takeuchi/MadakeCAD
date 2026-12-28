---
id: TC-TUT-003
title: 制御電源の回路を2枚のシートに作成できる
objective: 制御電源のチュートリアルの手順と見本を確認する
priority: medium
platforms: [macos, windows, linux]
howto: tutorials/control-power
---
# Setup
- MadakeCADを起動し、何も編集していない

# Test
## Step
ページの手順1から6を操作する
## Expect
電源回路と直流分配の2枚のシートに、完成図と同じ接続ができる。2枚のシートの表題欄に、会社名、図番、表題が表示される

## Step
線番を付けて、検証する
## Expect
2枚のシートのP24とN24が同じ線番になり、エラーと警告が表示されない

## Step
ページのリンクから見本ファイルをダウンロードする
## Expect
03-control-power-supply.mdkproj が保存される

## Step
［ホーム］タブの［開く...］から、ダウンロードしたファイルを開く
## Expect
完成した図面が表示される
