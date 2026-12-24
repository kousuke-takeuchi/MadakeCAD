---
id: TC-SET-007
title: macOSで配布版をインストールして起動できる
objective: dmgからインストールしたアプリが警告の解除後に起動することを確認する
priority: high
platforms: [macos]
howto: how-to/settings/install
---
# Setup
- MadakeCADをインストールしていないMacを用意している
- CPUに合う dmg をダウンロードしている

# Test
## Step
dmg を開き、MadakeCADをアプリケーションフォルダにコピーして起動する
## Expect
開発元を確認できないという警告が表示される

## Step
システム設定のプライバシーとセキュリティで「このまま開く」をクリックする
## Expect
MadakeCADが起動し、画面が表示される
