---
id: TC-VERIFY-015
title: 電源が交流だけの図面を検証する
objective: 電源が交流だけのとき、計算していないことと理由が表示され、「問題はありません」と表示されないことを確認する
priority: high
platforms: [macos, windows, linux]
howto: how-to/verify/read-results
---
# Setup
- 新しいプロジェクトに1枚のシートがある
- 直流電源 G1（値「AC100V」）を配置し、両側に「U」と「V」のネットラベルを付けている
- ランプ L1（値「100V 10W」）を配置し、両側に「U」と「V」のネットラベルを付けている

# Test
## Step
検証を実行する
## Expect
帯に「電気検証: 評価していません」と、「交流の電源は計算しません: G1」を含む理由が表示される。「問題はありません」は表示されない

## Step
一覧を確認する
## Expect
G1 と L1 が「未評価」と表示される
