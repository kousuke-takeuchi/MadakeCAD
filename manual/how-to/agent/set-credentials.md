# APIキーを登録する

APIキーを使うプロバイダのキーを登録します。CLIを使う場合は、CLI側でサインインします。

:::{admonition} 前提
:class: prereq
1. {doc}`choose-provider` の手順で、使うプロバイダを選択していること。
2. プロバイダが発行したAPIキーを用意していること。
:::

画面の例は、{download}`見本ファイル 02-self-holding-relay.mdkproj </samples/02-self-holding-relay.mdkproj>`を開いた状態です（{doc}`/tutorials/self-holding`）。

:::{div} flow
- ［設定］＞［エージェント］
- ［APIキー:］に入力
- ［保存］
- ［接続テスト］
:::

## APIキーを登録する手順

対象は［Anthropic Claude (APIキー)］、［OpenAI互換API (Ollama含む)］、［Google Gemini (APIキー)］です。

```{image} /_images/agent-credentials-apikey.png
:alt: 設定の画面の［APIキー:］の入力欄と［保存］。
```

:::{div} steps
1. 画面右上の［設定］をクリックし、［エージェント］を選択します。
2. ［APIキー:］に、プロバイダが発行したAPIキーを入力します。
3. ［APIキー:］の右の［保存］をクリックします。
4. ［接続テスト］をクリックします。
:::

:::{admonition} 結果
:class: result
［APIキー:］が伏せ字の表示に変わります。
接続に成功すると「接続できました」とモデル名が表示されます。
:::

登録したキーは画面に再表示できません。
キーを入れ替える場合は、［削除］をクリックしてから、新しいキーを保存します。

## キーの保存場所

キーはOSの資格情報の保管場所に、サービス名`MadakeCAD`で保存されます。
設定ファイル（`.madakecad/settings.json`）とプロジェクトファイルには書き込まれません。

::::{tab-set}
:sync-group: platform

:::{tab-item} macOS
:sync: macos
キーチェーンに保存されます。
:::

:::{tab-item} Windows
:sync: windows
資格情報マネージャーに保存されます。
:::

:::{tab-item} Linux
:sync: linux
Secret Serviceに保存されます。
:::
::::

キーを保存していない場合は、環境変数`ANTHROPIC_API_KEY`、`OPENAI_API_KEY`、`GEMINI_API_KEY`の値が使われます。
環境変数を設定していると、［削除］をクリックしても状態の表示が登録済みのままになります。

## CLIでサインインする

| プロバイダ | サインインの方法 |
|---|---|
| Claude Code CLI | Claude Code CLI（`claude`）でサインインしておきます。MadakeCADへのAPIキーの入力は不要です |
| GitHub Copilot | ターミナルで`copilot`を起動し、`/login`コマンドでサインインします。CLIがない場合は`npm install -g @github/copilot`でインストールします |

Windowsでは、npmでインストールしたコマンドは使用できません。詳しくは{doc}`choose-provider`の「CLIの検出」を参照してください。

どちらの場合も、MadakeCADは資格情報を保存しません。
Copilotの［接続テスト］は短い指示を1回送るため、AIクレジットをわずかに消費します。

## テストケース

```{testcase-links} TC-AGENT-004 TC-AGENT-005
```
