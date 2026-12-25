---
id: TC-FILE-002
title: プロジェクトを開ける
objective: 保存済みのプロジェクトが開き、最近使ったファイルに追加されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/file/open-project
---
# Setup
- MadakeCADを起動し、何も編集していない
- madakecad-demo フォルダに demo-conveyor.mdkproj がある

# Test
## Step
［ホーム］タブの［開く...］をクリックし、demo-conveyor.mdkproj を指定する
## Expect
「制御回路」シートが表示され、タイトルが「MadakeCAD - [demo-conveyor.mdkproj]」になり、［保存済み］と表示される

## Step
［ホーム］タブを確認する
## Expect
［最近使ったファイル］に demo-conveyor.mdkproj が表示される
