# AIエージェント

AIエージェントに日本語で指示して、図面の作成と変更を任せられます。
エージェントの変更はすぐに図面へ反映され、あとから元に戻せます。

```{toctree}
:maxdepth: 1

choose-provider
set-credentials
ask
attach
tidy
variants
history
usage
stop
undo
```

:::{warning}
エージェントが作成した図面には誤りが含まれることがあります。
使う前に［回路図］タブ＞［検証］で検証し、内容を目で確認してください。
検証の手順は {doc}`/how-to/verify/index` にあります。
:::

:::{warning}
指示の文、図面の情報、添付ファイルは、選択したプロバイダのサービスへ送信されます。
社外へ送れない情報がある場合は、利用前に社内の規定を確認してください。
このパソコン内のOllamaを接続先にした場合は、接続先はこのパソコンです。
:::
