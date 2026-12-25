---
id: TC-CLI-030
title: インストーラーで入れたmadakeコマンドを実行できる
objective: 配布版のインストーラーが madake コマンドをアプリと一緒にインストールすることを確認する
priority: medium
platforms: [macos, windows, linux]
howto: how-to/automation/cli
---
# Setup
- 配布版のインストーラーでMadakeCADをインストールしている
- ソースコードからの madake コマンドのインストールはしていない

# Test
## Step
ターミナルで、インストール先の madake コマンドに --version を付けて実行する（macOSは /Applications/MadakeCAD.app/Contents/MacOS/madake --version）
## Expect
madake 0.1.0 のように、コマンド名とバージョンが表示される

## Step
MadakeCADを起動し、同じ madake コマンドに status を付けて実行する
## Expect
接続に http://127.0.0.1:9310/api/v1 と、開いているプロジェクトの名前が表示される
