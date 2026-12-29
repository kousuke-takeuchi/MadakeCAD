---
id: TC-IMPORT-001
title: KiCad回路図を読み込める
objective: KiCad回路図が新しいプロジェクトとして読み込まれることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/import/kicad
---
# Setup
- demo-empty.mdkproj を開いている
- madakecad-demo フォルダに demo-import.kicad_sch がある

# Test
## Step
［読み込み/書き出し］タブの［読み込み］にある［KiCad回路図...］をクリックし、demo-import.kicad_sch を指定する
## Expect
R1、R2 と配線が表示され、タイトルが「MadakeCAD - [demo-import.mdkproj*]」になる。図面の右下に通知「ファイルを読み込みました」が表示され、「シンボル 2 個」を含む

## Step
［ホーム］タブの［保存］をクリックする
## Expect
保存先を指定する画面が表示される

## Step
接点構成を持つリレーコイルとa接点を配置した図面を KiCad 回路図に書き出し、書き出したファイルを読み込む
## Expect
a接点の端子番号が、書き出す前と同じ（13、14など）で表示される
