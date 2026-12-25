---
id: TC-CLI-029
title: 固定の設定を付けた線番は振り直しで変わらない
objective: 固定の設定が保存され、画面の振り直しでも線番が残ることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- 手順書の「線番を固定する」に従い、数字の線番を持つネット1件の配線を固定する fix-wire-number.json を作成している

# Test
## Step
madake exec fix-wire-number.json を実行する
## Expect
実行した件数と変更した件数が表示される

## Step
プロジェクトを保存し、開き直す。［回路図］タブの［線番採番］で［すべて振り直す］を選択し、［開始番号］に「101」を入力して［採番実行］をクリックする
## Expect
固定したネットの線番は変わらず、ほかの数字の線番は101以降になる

## Step
fix-wire-number.json の fixed を false に変更して実行し、もう一度同じ条件で［採番実行］をクリックする
## Expect
固定していたネットの線番も101以降の番号に変わる
