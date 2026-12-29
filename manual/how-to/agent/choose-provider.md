# プロバイダとモデルを選択する

エージェントが使うAIサービス（プロバイダ）とモデルを選択します。

:::{admonition} 前提
:class: prereq
1. 使うプロバイダの契約、CLI、またはローカルのOllamaを用意していること。
:::

画面の例は、{download}`見本ファイル 02-self-holding-relay.mdkproj </samples/02-self-holding-relay.mdkproj>`を開いた状態です（{doc}`/tutorials/self-holding`）。

:::{div} flow
- ［設定］
- ［エージェント］
- ［プロバイダ:］を選択
- モデルを入力
- ［接続テスト］
:::

## 手順

```{image} /_images/agent-provider-settings.png
:alt: 設定の画面の［エージェント］。［プロバイダ:］で［Anthropic Claude (APIキー)］を選択しています。
```

:::{div} steps
1. 画面右上の歯車の形のボタン（［設定］）をクリックします。
2. 左の一覧で［エージェント］をクリックします。
3. ［プロバイダ:］の一覧から、使うプロバイダを選択します。
4. 表示されたグループで、モデル名などの項目を入力します。
5. ［適用］をクリックします。
6. APIキーを使うプロバイダでは、{doc}`set-credentials` の手順でキーを登録します。
:::

:::{admonition} 結果
:class: result
選択したプロバイダの状態が、［プロバイダ:］の右に表示されます。
次の送信から、選択したプロバイダが使われます。
:::

## プロバイダの一覧

| ［プロバイダ:］の項目 | 使うもの | 状態の表示 | 必要な設定 |
|---|---|---|---|
| ［Anthropic Claude (Claude Code CLI)］（初期値） | このパソコンの`claude` | ［検出済み］／［未検出］ | Claude Code CLIでのサインイン |
| ［Anthropic Claude (APIキー)］ | Anthropic API | ［キー保存済み］／［キー未設定］ | APIキー。［モデル:］の初期値は`claude-sonnet-5` |
| ［GitHub Copilot (Copilot CLI)］ | このパソコンの`copilot` | ［検出済み］／［未検出］ | CopilotでのGitHubサインイン。［モデル:］の初期値は`auto` |
| ［OpenAI互換API (Ollama含む)］ | OpenAI互換のサービス、またはOllama | ［使えます］／［設定が必要］ | ［接続先URL:］、［モデル:］。社外のサービスはAPIキーも必要 |
| ［Google Gemini (APIキー)］ | Google Gemini API | ［使えます］／［設定が必要］ | APIキー。［モデル:］の初期値は`gemini-2.5-flash` |

## CLIの検出

Claude Code CLIとCopilot CLIは、`PATH`と一般的なインストール先から自動で検出します。
Claude Code CLIは、［検出］グループの［再検出］をクリックすると、もう一度検出します。
検出できない場合は、［詳細設定］の［Claude実行ファイル:］に実行ファイルのパスを入力して［適用］をクリックします。
Copilot CLIのパスは、［Copilot実行ファイル:］に入力します。
Windowsでは、`PATH` の各フォルダと `%USERPROFILE%\.local\bin` にある `.exe` を確認します。

:::{warning}
Windowsでは、npmでインストールしたコマンド（`.cmd` 形式）に対応していません。自動検出の対象外です。実行ファイルのパスに `.cmd` を入力しても、指示の送信に失敗します。
インストーラーで `.exe` をインストールしてください。
Windowsでの検出と指示の送信は、実機では未確認です。
:::

## Ollamaを使う

:::{div} steps
1. Ollamaを起動します。
2. ［プロバイダ:］で［OpenAI互換API (Ollama含む)］を選択します。
3. ［Ollama (ローカル)］をクリックします。
4. ［モデル:］に、`ollama list`に表示されるモデル名を入力します。
5. ［適用］をクリックします。
6. ［接続テスト］をクリックします。
:::

ツール呼び出しに対応したモデルを選択してください。対応していないモデルは図面を編集できません。

## Claude Code CLIのモデル

Claude Code CLIを使う場合は、エージェントの入力欄の下にあるモデル名のボタンからモデルを選択できます。
選択肢は［既定モデル］、［Claude Fable 5］、［Claude Opus 5］、［Claude Sonnet 5］、［Claude Haiku 4.5］です。
［既定モデル］は、CLI側の設定に従います。
ほかのプロバイダでは、このボタンの選択は使われません。設定の画面の［モデル:］に入力したモデルが使われます。

## ［エージェント設定］の項目

| 項目 | 内容 |
|---|---|
| ［図面の自動読み取り］ | オンの場合、指示を送るたびに図面の概要をエージェントへ渡します |
| ［知識ファイル:］ | 社内の作図ルールを書いたMarkdownファイルのパスを指定します |

:::{warning}
プロバイダの選択とチェック項目は、操作した時点で保存されます。
［キャンセル］をクリックしても元に戻りません。
:::

## テストケース

```{testcase-links} TC-AGENT-001 TC-AGENT-002 TC-AGENT-003 TC-AGENT-019
```
