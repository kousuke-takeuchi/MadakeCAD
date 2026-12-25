---
id: TC-VERIFY-006
title: 重ねた端子どうしは接続される
objective: 配線がなくても、同じ位置に重ねた端子が未接続にならないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/draw-wire
---
# Setup
- 新しいプロジェクトで回路図のシートを表示している

# Test
## Step
抵抗を2つ配置し、1つ目の右の端子と2つ目の左の端子が同じ位置になるように移動する。配線は引かない
## Expect
2つの抵抗が端子で接して表示される

## Step
［回路図］タブをクリックし、［検証］をクリックする
## Expect
［検証結果］の未接続のピンに、重ねた端子は含まれない。外側の端子だけが表示される
