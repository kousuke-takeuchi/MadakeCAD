---
id: TC-VERIFY-033
title: PEのピンが保護接地につながらない部品を指摘する
objective: 保護接地の確認を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/verify/protection
---
# Setup
- 新しいプロジェクトを開いている
- ピン番号 PE を持つブロックを参照記号 U1 で配置し、PEのピンは配線していない

# Test
## Step
［検証］をクリックする
## Expect
「U1: PEのピンが保護接地につながっていません」の警告が表示される
