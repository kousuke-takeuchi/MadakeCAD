// 参照記号の形式のダイアログ (画面36)。下書きだけを持ち、保存でset_tag_styleを1回実行する。
import { defineStore } from "pinia";
import { plainCollisions, type PrefixSet, type TagStyle } from "../canvas/deviceTag";
import { useDocumentStore } from "./document";

export const useTagStyleStore = defineStore("tagStyle", {
  state: () => ({
    open: false,
    style: "plain" as TagStyle,
    prefixSet: "standard" as PrefixSet,
    saving: false,
    error: null as string | null,
  }),

  getters: {
    dirty(state): boolean {
      const project = useDocumentStore().project;
      return state.style !== (project?.tag_style ?? "plain") || state.prefixSet !== (project?.prefix_set ?? "standard");
    },
    /** 「参照記号だけ」に変えるときに区別できなくなる組。 */
    conflicts(state): string[][] {
      const project = useDocumentStore().project;
      return project && state.style === "plain" && project.tag_style === "aspects" ? plainCollisions(project) : [];
    },
    canSave(): boolean {
      return this.dirty && !this.conflicts.length && !this.saving;
    },
  },

  actions: {
    openDialog() {
      const project = useDocumentStore().project;
      this.style = project?.tag_style ?? "plain";
      this.prefixSet = project?.prefix_set ?? "standard";
      this.error = null;
      this.open = true;
    },

    cancel() {
      this.open = false;
      this.error = null;
    },

    async save(): Promise<boolean> {
      if (!this.canSave) return false;
      this.saving = true;
      this.error = null;
      try {
        await useDocumentStore().execute({ type: "set_tag_style", style: this.style, prefix_set: this.prefixSet });
      } catch (e) {
        this.error = String(e);
        return false;
      } finally {
        this.saving = false;
      }
      this.cancel();
      return true;
    },
  },
});
