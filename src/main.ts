import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { i18n, setLocale } from "./i18n";
import { useSettingsStore } from "./stores/settings";
import { useUpdatesStore } from "./stores/updates";
import { installRelocalize } from "./composables/relocalize";
import { installNativeChatDrop } from "./composables/chatDrop";

const pinia = createPinia();
const app = createApp(App).use(pinia).use(i18n);

// UI言語は設定の`language`に従う(読込前と、言語をまだ選んでいない間はシステムの言語で描画する)。
// プロバイダの状態(APIキーが保存済みか)も一緒に読む: Anthropic APIを選んでいる
// ときの接続バッジは、claude CLIの検出ではなくこれを見る
const settings = useSettingsStore(pinia);
settings.load().then(() => {
  setLocale(settings.settings.language);
  // アプリ内アップデート: 起動して数秒後に1回だけ確認する (設定`check_updates`。失敗は黙る)
  const updates = useUpdatesStore(pinia);
  void updates.init();
  setTimeout(() => void updates.startupCheck(settings.settings.check_updates), 5000);
  return settings.loadProviderStatus();
});

// 表示言語を変えたら、Rust が作った文章を受け取り直す
installRelocalize(pinia);

app.mount("#app");
// エージェントへの添付: OSからチャット欄へのファイルドロップを受ける (アプリのときだけ)
void installNativeChatDrop();
