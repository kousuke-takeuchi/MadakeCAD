---
id: TC-WIRE-019
title: 離れたネットに同じ線番を付けると検証でエラーになる
objective: 同じ文字の線番が2つある状態が検証に表示されることを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/wiring/wire-numbers
---
# Setup
- demo-empty.mdkproj を開いている
- つながっていない2本の配線を引いている

# Test
## Step
2本の配線の線番を、［プロパティ］でそれぞれ 20 にする
## Expect
2本の配線の両方に、線番 20 が表示される

## Step
［回路図］タブの［検証］をクリックする
## Expect
「線番 20 が、別々の2つのネットに使われています」のエラーが表示される
