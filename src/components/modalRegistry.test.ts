// 開いているモーダルの台帳と、ダイアログの登録漏れの検査。
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { effectScope, ref } from "vue";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { fileShortcutOf } from "./editorShortcuts";
import { anyModalOpen, closeTopModal, resetModals, topModalAllowsHistory, useModal } from "./modalRegistry";

const COMPONENTS = join(__dirname);

/** `src/components`以下の.vueファイル (相対パス)。 */
function vueFiles(dir = COMPONENTS, prefix = ""): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    if (entry.isDirectory()) return vueFiles(join(dir, entry.name), `${prefix}${entry.name}/`);
    return entry.name.endsWith(".vue") ? [`${prefix}${entry.name}`] : [];
  });
}

/** テンプレートの最上位が、画面全体を覆う`overlay`の要素か (= モーダルのダイアログ)。 */
function isModalComponent(source: string): boolean {
  const template = /<template>\s*([\s\S]*)<\/template>/.exec(source)?.[1] ?? "";
  const root = /^(?:<!--[\s\S]*?-->\s*)*<[a-zA-Z][^>]*>/.exec(template)?.[0] ?? "";
  return /class="(?:[^"]*\s)?overlay(?:\s[^"]*)?"/.test(root);
}

describe("the registry of open dialogs", () => {
  beforeEach(() => resetModals());

  // ja: ダイアログが1つも開いていなければ、図面のキー操作は止まらない
  it("reports no open dialog at first", () => {
    expect(anyModalOpen()).toBe(false);
    expect(closeTopModal()).toBe(false);
  });

  // ja: 登録したダイアログが開くと、開いている間だけ「ダイアログが開いている」と判定する
  it("counts a registered dialog as open only while it is open", () => {
    const open = ref(false);
    useModal(() => open.value, () => {});
    expect(anyModalOpen()).toBe(false);
    open.value = true;
    expect(anyModalOpen()).toBe(true);
    open.value = false;
    expect(anyModalOpen()).toBe(false);
  });

  // ja: 登録した時点ですでに開いているダイアログも、開いていると判定する
  it("counts a dialog that is already open when it registers", () => {
    useModal(() => true, () => {});
    expect(anyModalOpen()).toBe(true);
  });

  // ja: Esc は最後に開いたダイアログだけを閉じる (下のダイアログは開いたまま)
  it("closes only the dialog opened last", () => {
    const first = ref(false);
    const second = ref(false);
    useModal(() => first.value, () => (first.value = false));
    useModal(() => second.value, () => (second.value = false));
    first.value = true;
    second.value = true;
    expect(closeTopModal()).toBe(true);
    expect(second.value).toBe(false);
    expect(first.value).toBe(true);
    expect(closeTopModal()).toBe(true);
    expect(first.value).toBe(false);
    expect(anyModalOpen()).toBe(false);
  });

  // ja: 登録の順ではなく、開いた順で最前面を決める
  it("orders dialogs by when they opened, not by when they registered", () => {
    const early = ref(false);
    const late = ref(false);
    const closed: string[] = [];
    useModal(() => early.value, () => closed.push("early"));
    useModal(() => late.value, () => closed.push("late"));
    late.value = true;
    early.value = true;
    closeTopModal();
    expect(closed).toEqual(["early"]);
  });

  // ja: 閉じる処理が確認を出して開いたままにするダイアログは、開いていると判定し続ける
  it("keeps counting a dialog that stays open after its close handler runs", () => {
    const close = vi.fn();
    useModal(() => true, close);
    expect(closeTopModal()).toBe(true);
    expect(close).toHaveBeenCalledOnce();
    expect(anyModalOpen()).toBe(true);
  });

  // ja: ダイアログが開いている間は、新規・開く・保存のショートカットが効かない
  it("blocks the new, open and save shortcuts while any registered dialog is open", () => {
    const key = (code: string) => ({ metaKey: true, ctrlKey: false, shiftKey: false, altKey: false, code });
    const open = ref(false);
    useModal(() => open.value, () => {});
    expect(fileShortcutOf(key("KeyS"), anyModalOpen())).toBe("save");
    open.value = true;
    for (const code of ["KeyN", "KeyO", "KeyS"]) expect(fileShortcutOf(key(code), anyModalOpen())).toBeNull();
  });

  // ja: 開いたままの「元に戻す」は、それを受け付けるダイアログ (端子台エディタ) が最前面のときだけ効く
  it("allows undo behind a dialog only when the top dialog asks for it", () => {
    const editor = ref(false);
    const popup = ref(false);
    useModal(() => editor.value, () => {}, { allowsHistory: true });
    useModal(() => popup.value, () => {});
    expect(topModalAllowsHistory()).toBe(false);
    editor.value = true;
    expect(topModalAllowsHistory()).toBe(true);
    popup.value = true;
    expect(topModalAllowsHistory()).toBe(false);
  });

  // ja: 開いたまま画面から外されたダイアログは、台帳から消える
  it("forgets a dialog whose component is removed while it is open", () => {
    const scope = effectScope();
    scope.run(() => useModal(() => true, () => {}));
    expect(anyModalOpen()).toBe(true);
    scope.stop();
    expect(anyModalOpen()).toBe(false);
  });
});

describe("every dialog registers itself", () => {
  const files = vueFiles();
  const modals = files.filter((file) => isModalComponent(readFileSync(join(COMPONENTS, file), "utf8")));

  // ja: 画面全体を覆うダイアログは、すべて台帳へ登録する (登録が無いと、開いている間も Delete や ⌘Z が下の図面に効く)
  it("each full-screen dialog component calls useModal", () => {
    const missing = modals.filter((file) => !/\buseModal\(/.test(readFileSync(join(COMPONENTS, file), "utf8")));
    expect(missing).toEqual([]);
  });

  // ja: テンプレートのダイアログと図枠テンプレートのダイアログも、登録の検査の対象に入っている
  it("the scan finds the template and frame template dialogs", () => {
    expect(modals).toEqual(expect.arrayContaining(["TemplateDialog.vue", "FrameTemplateDialog.vue"]));
    expect(modals.length).toBeGreaterThanOrEqual(19);
  });

  // ja: 図面側のキー処理は、ダイアログの一覧を持たず、台帳だけを見る
  it("the editor's key handling keeps no list of dialogs of its own", () => {
    const layout = readFileSync(join(COMPONENTS, "EditorLayout.vue"), "utf8");
    const script = /<script setup lang="ts">([\s\S]*?)<\/script>/.exec(layout)?.[1] ?? "";
    expect(script).toContain("anyModalOpen()");
    expect(script).not.toMatch(/function anyModalOpen/);
    expect(script).not.toMatch(/\.(open|saveOpen|settingsOpen|symbolPickerOpen)\s*\|\|/);
  });
});
