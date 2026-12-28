<script setup lang="ts">
// 機能シートの下書き (画面05)。元の図から選んだ機器を列に並べて、新しいシートを作る。
import { ArrowDown, ArrowUp, ChevronLeft, ChevronRight, CircleAlert, Info, Plus, Search, X } from "lucide-vue-next";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { nativeDialogs } from "../composables/nativeDialogs";
import { useDraftSheetStore } from "../stores/draftSheet";
import { keepImeEscape } from "./autoTools";
import { useModal } from "./modalRegistry";

const draft = useDraftSheetStore();
const { t } = useI18n();
useModal(() => draft.open, () => draft.close());

/** 名前は入力する前に知らせない (空の欄は作成ボタンを無効にするだけ)。 */
const shown = computed(() =>
  draft.problems.filter((p) => ["openFile", "nameTaken", "nets"].includes(p.key)),
);

async function browse() {
  const path = await nativeDialogs.open([{ name: "MadakeCAD", extensions: ["mdkproj"] }], t("autoTools.sourcePrompt"));
  if (path) void draft.load(path);
}

const pathChanged = (event: Event) => void draft.load((event.target as HTMLInputElement).value);
</script>

<template>
  <div v-if="draft.open" class="overlay" @keydown="keepImeEscape" @click.self="draft.close()">
    <div class="dialog draft" role="dialog" aria-modal="true" aria-labelledby="draft-title">
      <div class="dhead">
        <span id="draft-title">{{ t("autoTools.draft") }}</span>
        <button class="close" :aria-label="t('sheetOps.close')" :title="t('sheetOps.close')" :disabled="draft.running" @click="draft.close()"><X :size="13" /></button>
      </div>
      <div class="dbody columns2">
        <div class="side">
          <fieldset class="gbox">
            <legend>{{ t("autoTools.source") }}</legend>
            <div class="frow">
              <span class="flabel narrow">{{ t("autoTools.sourceFile") }}</span>
              <input class="input mono" :aria-label="t('autoTools.sourceFile')" :value="draft.sourcePath" @change="pathChanged" />
              <button class="btn small" @click="browse">{{ t("autoTools.browse") }}</button>
            </div>
            <p class="fhint">{{ t("autoTools.sourceHint") }}</p>
            <div v-if="draft.sourceError" class="msgbox err" :title="draft.sourceDetail">
              <CircleAlert :size="12" />{{ t(`autoTools.sourceError.${draft.sourceError}`) }}
            </div>
          </fieldset>
          <fieldset class="gbox">
            <legend>{{ t("autoTools.newSheet") }}</legend>
            <label class="frow">
              <span class="flabel narrow">{{ t("autoTools.sheetName") }}</span>
              <input v-model="draft.name" class="input" />
            </label>
            <div class="frow">
              <span class="flabel narrow">{{ t("autoTools.paper") }}</span>
              <select v-model="draft.paper" class="input short" :aria-label="t('autoTools.paper')">
                <option value="A3">A3</option>
                <option value="A4">A4</option>
              </select>
              <span class="flabel second">{{ t("autoTools.pitch") }}</span>
              <select v-model="draft.pitch" class="input short pitch mono" :aria-label="t('autoTools.pitch')">
                <option value="2.5">2.5</option>
                <option value="5.0">5.0</option>
              </select>mm
            </div>
          </fieldset>
          <fieldset class="gbox">
            <legend>{{ t("autoTools.supply") }}</legend>
            <label class="frow">
              <span class="flabel narrow">{{ t("autoTools.powerNets") }}</span>
              <input v-model="draft.powerText" class="input mono" />
            </label>
            <label class="frow">
              <span class="flabel narrow">{{ t("autoTools.groundNets") }}</span>
              <input
                v-model="draft.groundText"
                class="input mono"
                :placeholder="t('autoTools.auto', { nets: draft.autoGround.join(', ') || t('autoTools.none') })"
              />
            </label>
          </fieldset>
        </div>
        <div class="side">
          <fieldset class="gbox">
            <legend>{{ t("autoTools.layout") }}</legend>
            <div class="picker">
              <div class="list">
                <label class="frow search">
                  <Search :size="12" />
                  <input v-model="draft.search" class="input" :placeholder="t('autoTools.search')" :aria-label="t('autoTools.search')" />
                </label>
                <table class="tbl">
                  <thead>
                    <tr><th>{{ t("autoTools.device") }}</th><th class="num">{{ t("autoTools.pins") }}</th></tr>
                  </thead>
                  <tbody>
                    <tr
                      v-for="d in draft.available"
                      :key="d.reference"
                      :class="{ sel: d.reference === draft.picked, muted: !d.placeable }"
                      @click="draft.choose(d.reference)"
                      @dblclick="draft.choose(d.reference); draft.add()"
                    >
                      <td><button class="cell mono" :aria-pressed="d.reference === draft.picked">{{ d.reference }}</button></td>
                      <td class="num">{{ d.pins }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
              <div class="arrows">
                <button class="btn small" :title="t('autoTools.add')" :aria-label="t('autoTools.add')" :disabled="!draft.picked" @click="draft.add()"><ChevronRight :size="12" /></button>
                <button class="btn small" :title="t('autoTools.remove')" :aria-label="t('autoTools.remove')" @click="draft.remove()"><ChevronLeft :size="12" /></button>
              </div>
              <div class="list wide">
                <table class="tbl">
                  <thead>
                    <tr><th class="num">{{ t("autoTools.column") }}</th><th>{{ t("autoTools.columnDevices") }}</th></tr>
                  </thead>
                  <tbody>
                    <tr v-for="(column, i) in draft.columns" :key="i" :class="{ sel: i === draft.pick.column }">
                      <td class="num">
                        <button class="cell" :aria-label="t('autoTools.selectColumn', { n: i + 1 })" @click="draft.pick = { column: i, reference: null }">{{ i + 1 }}</button>
                      </td>
                      <td class="refs" @click="draft.pick = { column: i, reference: null }">
                        <button
                          v-for="reference in column"
                          :key="reference"
                          class="cell mono"
                          :class="{ picked: draft.pick.reference === reference && i === draft.pick.column }"
                          @click.stop="draft.pick = { column: i, reference }"
                        >{{ reference }}</button>
                      </td>
                    </tr>
                  </tbody>
                </table>
                <div class="tools">
                  <button class="btn small" :disabled="!draft.canAddColumn" @click="draft.addColumn()"><Plus :size="12" />{{ t("autoTools.addColumn") }}</button>
                  <button class="btn small" :title="t('sheetOps.moveUp')" :aria-label="t('sheetOps.moveUp')" @click="draft.move(-1)"><ArrowUp :size="12" /></button>
                  <button class="btn small" :title="t('sheetOps.moveDown')" :aria-label="t('sheetOps.moveDown')" @click="draft.move(1)"><ArrowDown :size="12" /></button>
                </div>
              </div>
            </div>
            <p class="fhint">{{ t("autoTools.layoutHint") }}</p>
            <div v-if="draft.refused" class="msgbox info"><Info :size="12" />{{ t(`autoTools.${draft.refusedKey}`, { reference: draft.refused }) }}</div>
          </fieldset>
          <div v-for="p in shown" :key="p.key" class="msgbox err">
            <CircleAlert :size="12" />{{ t(`autoTools.draftError.${p.key}`, { nets: p.nets }) }}
          </div>
        </div>
      </div>
      <div class="dfoot">
        <label class="frow check"><input v-model="draft.check" type="checkbox" />{{ t("autoTools.checkAfter") }}</label>
        <button class="btn primary" :disabled="!draft.canCreate" @click="draft.create()">
          {{ t(draft.running ? "autoTools.running" : "autoTools.draftRun") }}
        </button>
        <button class="btn" :disabled="draft.running" @click="draft.close()">{{ t("sheetOps.cancel") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="./autoDialog.css"></style>
<style scoped>
.draft { width: min(820px, 96vw); }
.columns2 { flex-direction: row; gap: 16px; }
.side { display: flex; flex: 1; flex-direction: column; gap: 12px; min-width: 0; }
.flabel.narrow { width: 110px; }
.dialog .input.pitch { width: 64px; }
.picker { display: flex; gap: 8px; }
.list { flex: 1; min-width: 0; max-height: 240px; overflow-y: auto; }
.list.wide { flex: 1.2; }
.arrows { display: flex; flex-direction: column; justify-content: center; gap: 4px; }
.search { margin-bottom: 4px; }
.tbl { width: 100%; border-collapse: collapse; font-size: 11px; }
.tbl th, .tbl td { padding: 2px 6px; border: 1px solid var(--ribbon-line); text-align: left; }
.tbl .num { width: 36px; text-align: right; }
.tbl tr.sel { background: var(--info-bg); }
.cell { border: none; background: transparent; padding: 1px 3px; color: inherit; font-size: inherit; cursor: pointer; }
.cell.picked { background: var(--acad-blue); color: var(--card-bg); border-radius: 3px; }
.refs { overflow-wrap: anywhere; }
.tools { display: flex; gap: 4px; margin-top: 4px; }
.check { margin-right: auto; }
</style>
