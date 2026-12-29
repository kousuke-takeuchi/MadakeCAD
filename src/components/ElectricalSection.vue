<script setup lang="ts">
// プロパティの「電気特性」(画面34)。表示内容は組み込みの計算 (electricalView) から読み、
// 書き込みは set_device_electrical だけで行う。
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ChevronDown, ChevronRight } from "lucide-vue-next";
import { ipc, type Command, type ElectricalField, type ElectricalView } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import {
  badgeOf,
  changedValues,
  deviceCommands,
  fieldHints,
  fieldLabel,
  placeholderKey,
  sectionHints,
  shownText,
  type Drafts,
} from "./electrical";
import { onEnter } from "../composables/composingKey";

const props = defineProps<{ sheetId: string; entityIds: string[] }>();
const store = useDocumentStore();
const ui = useUiStore();
const { t } = useI18n();

const view = ref<ElectricalView | null>(null);
const drafts = ref<Drafts>({});
const open = ref(false);
const selectionKey = computed(() => `${props.sheetId}:${props.entityIds.join(",")}`);
let request = 0;
/** 反映し終えた入力。続けて2回押したとき、2回目に同じ値を送り直さない。 */
const sent = new WeakSet<object>();

async function load(): Promise<ElectricalView | null> {
  const current = ++request;
  const next = await ipc.electricalView(props.sheetId, props.entityIds, { ...drafts.value }).catch(() => null);
  if (current === request) view.value = next;
  return next;
}

watch(selectionKey, () => {
  drafts.value = {};
  view.value = null;
  void load();
}, { immediate: true });

// 図面が変わったら読み直す。適用していない入力は、同じ選択の間は残す
watch(() => store.revision, () => void load());

function edit(field: ElectricalField, event: Event) {
  const { [field.field]: _, ...rest } = drafts.value;
  const typed = (event.target as HTMLInputElement).value;
  // 図面の値に戻した欄は、入力していない欄として扱う (後から変わった図面の値を上書きしない)
  drafts.value = typed === field.text ? rest : { ...rest, [field.field]: typed };
  void load();
}

/**
 * 入力中の値を控える。`commands`は順番が来たときの図面に反映するコマンドを作る (パネルの「適用」が、
 * ほかの変更と1回の操作にまとめる)。反映できたら`applied`で、控えた入力を消す。
 */
function pending() {
  const source = drafts.value;
  const typed = { ...source };
  const sheetId = props.sheetId;
  const ids = [...props.entityIds];
  const key = selectionKey.value;
  let unreadable = new Set<string>();
  let read = false;
  return {
    async commands(): Promise<Command[]> {
      if (Object.keys(typed).length === 0 || sent.has(source)) return [];
      const fresh = await ipc.electricalView(sheetId, ids, typed).catch(() => null);
      if (!fresh) {
        // 図面の値を読めず何も送れないので、入力は残す
        unreadable = new Set(Object.keys(typed));
        return [];
      }
      read = true;
      unreadable = new Set(fresh.fields.filter((f) => f.error).map((f) => f.field));
      return deviceCommands(fresh.devices, changedValues(fresh, typed));
    },
    applied() {
      if (read) sent.add(source);
      if (selectionKey.value !== key) return;
      // 読めなかった欄と、反映を待つ間に入力し直した欄は残す
      drafts.value = Object.fromEntries(
        Object.entries(drafts.value).filter(([k, v]) => unreadable.has(k) || typed[k] !== v),
      );
      void load();
    },
  };
}

async function run(list: Command[]): Promise<boolean> {
  try {
    await store.executeBatch(list);
    return true;
  } catch (e) {
    ui.log(t("electrical.applyFailedLog", { message: String(e) }), "error");
    return false;
  }
}

async function apply() {
  const typed = pending();
  await store.inOrder(async () => {
    if (await run(await typed.commands())) typed.applied();
  });
}

async function revert(field: ElectricalField) {
  if (!view.value) return;
  const list = deviceCommands(view.value.devices, { [field.field]: null });
  await store.inOrder(async () => {
    if (!(await run(list))) return;
    const { [field.field]: _, ...rest } = drafts.value;
    drafts.value = rest;
    void load();
  });
}

const main = computed(() => view.value?.fields.filter((f) => !f.detail) ?? []);
const detail = computed(() => view.value?.fields.filter((f) => f.detail) ?? []);
const rows = computed(() => (open.value ? [...main.value, ...detail.value] : main.value));

/** 適用していない入力があるか。 */
const dirty = computed(() => Object.keys(drafts.value).length > 0);

defineExpose({ pending, dirty });
</script>

<template>
  <template v-if="view">
    <div class="sec"><ChevronDown :size="10" /> {{ t("electrical.title") }}</div>
    <template v-for="(field, index) in rows" :key="field.field">
      <button v-if="index === main.length" type="button" class="sec more" @click="open = false">
        <ChevronDown :size="10" /> {{ t("electrical.detail", { count: detail.length }) }}
      </button>
      <div class="prow">
        <span class="plabel">{{ fieldLabel(field.field, t) }}</span>
        <span class="pvalue">
          <select
            v-if="field.control === 'choice'"
            class="bare"
            :value="shownText(field, drafts)"
            :aria-label="fieldLabel(field.field, t)"
            @change="edit(field, $event)"
          >
            <option v-if="!field.text" value="">{{ t(placeholderKey(field)) }}</option>
            <option v-for="option in field.options" :key="option" :value="option">
              {{ t(`electrical.option.${option}`) }}
            </option>
          </select>
          <input
            v-else
            class="bare mono"
            spellcheck="false"
            :value="shownText(field, drafts)"
            :placeholder="t(placeholderKey(field))"
            :aria-label="fieldLabel(field.field, t)"
            @input="edit(field, $event)"
            @keydown.enter="onEnter($event, apply)"
          />
          <span
            v-if="badgeOf(field, view.devices.length)"
            class="source"
            :data-tone="badgeOf(field, view.devices.length)!.tone"
          >{{ t(badgeOf(field, view.devices.length)!.key) }}</span>
        </span>
      </div>
      <div v-for="hint in fieldHints(view, field, t)" :key="hint.text" class="phint" :data-tone="hint.tone">
        {{ hint.text }}
        <button v-if="hint.revert" type="button" class="link" @click="revert(field)">{{ t("electrical.revert") }}</button>
      </div>
    </template>
    <div v-for="hint in sectionHints(view, open, t)" :key="hint.text" class="phint" :data-tone="hint.tone">{{ hint.text }}</div>
    <button v-if="detail.length && !open" type="button" class="sec more" @click="open = true">
      <ChevronRight :size="10" /> {{ t("electrical.detail", { count: detail.length }) }}
    </button>
    <div v-if="view.devices.length > 1" class="apply-row">
      <button type="button" class="apply" @click="apply">{{ t("properties.apply") }}</button>
    </div>
  </template>
</template>

<style scoped>
.sec {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 9px;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-text);
  background: var(--hover-bg);
}
.more { border: none; cursor: pointer; text-align: left; }
.prow { display: flex; border-bottom: 1px solid var(--ribbon-line); font-size: 10px; }
.plabel { width: 88px; flex: none; padding: 5px 9px; color: var(--ui-muted); }
.pvalue {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  background: var(--card-bg);
  color: var(--ui-text);
}
.bare {
  width: 100%;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  font-size: 10px;
  color: var(--ui-text);
  padding: 2px 0;
}
.bare::placeholder { color: var(--ui-placeholder); }
.mono { font-family: var(--mono-font); }
.source { flex: none; font-size: 10px; font-weight: 600; border-radius: 999px; padding: 1px 8px; white-space: nowrap; }
.source[data-tone="info"] { color: var(--info-fg); background: var(--info-bg); }
.source[data-tone="off"] { color: var(--ui-muted); background: var(--off-bg); }
.source[data-tone="warn"] { color: var(--warn-fg); background: var(--warn-bg); }
.source[data-tone="muted"] { color: var(--ui-muted); font-weight: 400; padding: 1px 0; }
.phint { font-size: 10px; line-height: 1.45; padding: 5px 9px; color: var(--ui-muted); }
.phint[data-tone="warn"] { color: var(--warn-fg); }
.phint[data-tone="err"] { color: var(--err-fg); }
.link {
  display: block;
  border: none;
  background: transparent;
  padding: 0;
  color: var(--acad-blue);
  font-size: 10px;
  font-weight: 600;
  cursor: pointer;
}
.apply-row { display: flex; justify-content: flex-end; padding: 10px; }
.apply {
  background: var(--acad-blue);
  color: var(--card-bg);
  border: none;
  border-radius: 4px;
  padding: 5px 16px;
  font-size: 12px;
  cursor: pointer;
}
</style>
