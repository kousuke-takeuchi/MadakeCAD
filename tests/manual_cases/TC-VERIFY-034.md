---
id: TC-VERIFY-034
title: 1つのネットの直流と交流の混在を指摘する
objective: 電圧の種類の確認を確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/verify/protection
---
# Setup
- 新しいプロジェクトを開いている
- ランプを2つ配置し、「電源の種類」を一方は直流、もう一方は単相交流にして、片側のピン同士を配線している

# Test
## Step
［検証］をクリックする
## Expect
「ネット「…」に、交流と直流が混在しています」の警告が1件表示される
