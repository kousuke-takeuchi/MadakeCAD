---
id: TC-CLI-014
title: rerouteで配線を引き直して元に戻せる
objective: 引き直しても接続が変わらず、1回で元に戻ることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/automation/cli-reroute
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている

# Test
## Step
madake netlist を実行して結果を控える
## Expect
ネットの一覧が表示される

## Step
madake reroute を実行する
## Expect
引き直したネット、または「引き直したネットはありません」が表示される

## Step
図面の配線を確認する
## Expect
引き直した配線が、部品を突き抜けず、別のネットの配線に重なっていない。引き直した配線は2.5 mmのグリッドから外れていない

## Step
madake netlist を実行する
## Expect
各ネットの接続の欄が控えた内容と同じである

## Step
madake undo を実行する
## Expect
配線が引き直し前の形に戻る（引き直したネットがない場合は確認を省略する）
