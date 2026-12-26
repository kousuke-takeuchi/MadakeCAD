---
id: TC-CLI-033
title: シートのidを指定して追加し、そのシートに要素を追加できる
objective: add_sheet の id を後のコマンドから指定できることと、使用中の id が拒否されることを確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/automation/cli-exec
---
# Setup
- MadakeCADを起動し、demo-conveyor.mdkproj を開いている
- madake コマンドをインストールしている
- sheet-commands.json を次の内容で作成している
  `[{"type":"add_sheet","id":"11111111-1111-4111-8111-111111111111","name":"予備","size":"A3","orientation":"Landscape"},{"type":"add_entity","sheet_id":"11111111-1111-4111-8111-111111111111","entity":{"kind":"text","id":"22222222-2222-4222-8222-222222222222","at":{"x":100,"y":100},"text":"予備","height":2.5,"rotation":0}}]`

# Test
## Step
madake exec sheet-commands.json を実行する
## Expect
シート「予備」が追加され、そのシートに注記「予備」が表示される

## Step
madake exec sheet-commands.json をもう一度実行する
## Expect
シートがすでに存在するというエラーが表示され、シートは増えない
