<script setup lang="ts">
// 部品の3Dモデルの設定ダイアログ (画面29)。保存先は部品DBの型番で、図面は変わらない。
import { CircleX, TriangleAlert, X } from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { nativeDialogs } from "../composables/nativeDialogs";
import { usePartModelStore } from "../stores/partModel";
import { useUiStore } from "../stores/ui";
import { useModal } from "./modalRegistry";
import { MODEL_EXTENSIONS } from "./partModel";

const model = usePartModelStore();
const ui = useUiStore();
const { t } = useI18n();

async function browse() {
  // Linuxのファイル選択は大文字と小文字を区別するので、小文字の表記も渡す
  const extensions = [...MODEL_EXTENSIONS, "fcstd"];
  const picked = await nativeDialogs.open(
    [{ name: t("partModel.filterName"), extensions }],
    t("partModel.browsePrompt"),
  );
  if (picked) await model.setPath(picked);
}

async function save() {
  const partNo = model.partNo;
  if (await model.save()) ui.log(t("partModel.savedLog", { partNo }));
}

useModal(() => model.open, () => model.cancel());
</script>

<template>
  <div v-if="model.open" class="overlay" @click.self="model.cancel()">
    <div class="dialog">
      <div class="titlebar">
        <span class="title">{{ t("partModel.title") }}</span>
        <button class="close" :title="t('partModel.close')" @click="model.cancel()"><X :size="14" /></button>
      </div>

      <div class="body">
        <div class="row">
          <label for="part-model-no">{{ t("partModel.partNo") }}</label>
          <input id="part-model-no" class="field ro" :value="model.partNo" readonly />
        </div>
        <div class="row">
          <label for="part-model-path">{{ t("partModel.file") }}</label>
          <input
            id="part-model-path"
            class="field"
            :class="{ bad: model.pathError }"
            :value="model.path"
            :title="model.path"
            :placeholder="t('partModel.placeholder')"
            spellcheck="false"
            @input="model.setPath(($event.target as HTMLInputElement).value)"
          />
          <button class="btn secondary" @click="browse">{{ t("partModel.browse") }}</button>
          <button v-if="model.path" class="btn secondary" @click="model.setPath('')">{{ t("partModel.clear") }}</button>
        </div>
        <p class="hint">{{ t("partModel.formats") }}</p>
        <p v-if="model.pathError" class="msg err">
          <CircleX :size="13" />
          <span>{{ t(model.pathError === "format" ? "partModel.badFormat" : "partModel.relativePath") }}</span>
        </p>
        <p v-else-if="model.missing" class="msg warn">
          <TriangleAlert :size="13" />
          <span>{{ t("partModel.missing") }}</span>
        </p>
        <p v-if="model.error" class="msg err">
          <CircleX :size="13" />
          <span>{{ t("partModel.saveFailed", { error: model.error }) }}</span>
        </p>
        <p class="caption">{{ t("partModel.note") }}</p>
      </div>

      <div class="footer">
        <button class="btn primary" :disabled="!model.canSave" @click="save">{{ t("partModel.save") }}</button>
        <button class="btn secondary" @click="model.cancel()">{{ t("partModel.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: var(--scrim);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}
.dialog {
  width: min(520px, 94vw);
  max-height: 90vh;
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

/* --- タイトルバー --- */
.titlebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  background: var(--palette-head);
  flex: none;
}
.title { font-size: 12px; font-weight: 600; color: var(--ui-text); }
.close {
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  cursor: pointer;
  padding: 0;
}

/* --- 本体 --- */
.body {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 10px;
  padding: 16px;
  overflow-y: auto;
}
.row { display: flex; align-items: center; gap: 8px; font-size: 11px; color: var(--ui-text); }
.row > label { width: 130px; flex: none; }
.field {
  flex: 1;
  min-width: 0;
  height: 26px;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  padding: 0 8px;
  font-family: var(--mono-font);
  font-size: 11px;
  color: var(--ui-text);
  outline: none;
}
.field:focus { border-color: var(--acad-blue); }
.field.ro { background: var(--input-bg); color: var(--ui-muted); }
.field.bad { border-color: var(--err-fg); }
.hint { margin: 0; padding-left: 138px; font-size: 10px; line-height: 15px; color: var(--ui-muted); }
.caption { margin: 0; font-size: 10px; line-height: 15px; color: var(--ui-muted); }
.msg { display: flex; gap: 8px; align-items: flex-start; margin: 0; padding: 7px 9px; border-radius: 4px; font-size: 10px; line-height: 15px; }
.msg svg { flex: none; margin-top: 1px; }
.msg.err { background: var(--err-bg); color: var(--err-fg); }
.msg.warn { background: var(--warn-bg); color: var(--warn-fg); }

/* --- ボタン --- */
.btn {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: center;
  min-width: 72px;
  border-radius: 4px;
  padding: 5px 14px;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.btn:disabled { opacity: 0.5; cursor: default; }
.btn.primary { background: var(--acad-blue); border: 1px solid var(--acad-blue); color: var(--card-bg); }
.btn.secondary { background: var(--card-bg); border: 1px solid var(--ribbon-line); color: var(--ui-text); }
.btn.secondary:hover:not(:disabled) { background: var(--hover-bg); }

/* --- フッタ --- */
.footer {
  flex: none;
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--ribbon-line);
}
</style>
