---
id: TC-REPORT-029
title: 型番が違うプラグとソケットが部品表の別の行になる
objective: 参照記号が同じプラグとソケットの数え方を確認する
priority: low
platforms: [macos, windows, linux]
howto: how-to/reports/bom
---
# Setup
- demo-empty.mdkproj を開いている
- 差込接続器 プラグ(雄)と差込接続器 ソケット(雌)を1個ずつ配置し、どちらも参照記号を J1 にしている
- プラグの［型番/値］に「DEMO-PLUG」、ソケットの［型番/値］に「DEMO-SOCKET」を入力している

# Test
## Step
［レポート］タブの［部品表 (BOM)］をクリックし、［出力形式:］で［CSV］を選択して bom-mate.csv を生成し、開く
## Expect
DEMO-PLUG と DEMO-SOCKET の行が別々に出力され、それぞれ参照記号が J1、数量が 1 である
