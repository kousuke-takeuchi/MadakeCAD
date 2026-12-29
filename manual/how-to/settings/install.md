# MadakeCADをインストールする

配布ファイルを使って、MadakeCADをインストールします。

:::{admonition} 前提
:class: prereq
1. 対応するOS（macOS、Windows 10または11、Linux）であること。
2. インターネットに接続していること。
:::

:::{div} flow
- 配布ページを開く
- OSに合うファイルをダウンロード
- インストール
- 起動
:::

## 配布ファイル

配布ページは https://github.com/kousuke-takeuchi/MadakeCAD/releases/latest です。

| OS | ファイル |
|---|---|
| macOS | `.dmg`（Appleシリコン用とIntel用） |
| Windows | `.msi` または `.exe` |
| Linux | `.AppImage`、`.deb`、`.rpm` |

## OSごとの手順

::::{tab-set}
:sync-group: platform

:::{tab-item} macOS
:sync: macos

1. お使いのCPUに合う `.dmg` をダウンロードします。
2. `.dmg` を開き、MadakeCADを「アプリケーション」フォルダにコピーします。
3. MadakeCADを起動します。
4. 「開発元を確認できません」と表示されたら、「システム設定」の「プライバシーとセキュリティ」を開きます。
5. 「このまま開く」をクリックします。

配布版にはAppleによる署名と公証がありません。このため、初回起動時に警告が表示されます。
:::

:::{tab-item} Windows
:sync: windows

1. `.exe` または `.msi` をダウンロードします。
2. ダウンロードしたファイルを実行し、画面の指示に従います。
3. MadakeCADを起動します。

配布版にはコード署名がありません。このため、SmartScreenの警告が表示されます。警告を解除する画面の操作は未確認です。インストーラーの画面の内容と、WebView2ランタイムが自動でインストールされるかどうかも未確認です。
:::

:::{tab-item} Linux
:sync: linux

1. 使用する形式のファイルをダウンロードします。
2. `.deb` または `.rpm` は、OSのパッケージ管理の機能でインストールします。
3. `.AppImage` は、ファイルに実行権限を付けて実行します。

Linuxでの具体的なインストール操作は未確認です。PDF出力で日本語を表示するには、日本語フォント（`fonts-noto-cjk`）が必要です。
:::
::::

:::{admonition} 結果
:class: result
MadakeCADが起動し、空のプロジェクトが表示されます。初回は、OSの言語で画面を表示します。対応していない言語の場合は、英語で表示します。
:::

## 次に行うこと

| 目的 | ページ |
|---|---|
| 表示言語を変更する | {doc}`/how-to/settings/language` |
| 新しいバージョンに更新する | {doc}`/how-to/settings/update` |

## 任意で追加するソフトウェア

| ソフトウェア | 用途 |
|---|---|
| ngspice | シミュレーションと電気検証の解析に使用します。 |
| Claude Code CLIなど | AIエージェントに使用します。{doc}`/how-to/agent/index` |

## テストケース

```{testcase-links} TC-SET-007
```
