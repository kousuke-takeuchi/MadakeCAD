---
id: TC-CLI-024
title: renumberは2種類の線番があるネットでも番号を変更しない
objective: appendで、同じネットになった線番5と6がそのまま残ることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli-renumber
---
# Setup
- 新しいプロジェクトで回路図のシートを表示している
- madake コマンドをインストールしている

# Test
## Step
離れた位置に配線を2本引き、［プロパティ］の［線番］でそれぞれ「5」と「6」を設定する
## Expect
2本の配線に5と6が表示される

## Step
2本の配線の端点どうしを3本目の配線で接続し、madake renumber を実行する
## Expect
5と6の線番は変わらない。3本目の配線は線番が空欄のままになる
