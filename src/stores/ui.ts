// エディタUIの共有状態: ステータスバーの文、モーダル表示など。

import { defineStore } from "pinia";
import { i18n } from "../i18n";
import type { ViewClass } from "../canvas/viewClasses";
import type { SheetKind } from "../ipc";
import { useChatStore } from "./chat";
import { useMessagesStore } from "./messages";
import type { Severity } from "./severity";
import { stripCommandPrefix } from "../composables/logText";

/**
 * 左ドックのタブ。"chat" は chat store の panelOpen="expanded" と対で同期する。
 * "devices" = デバイスナビゲータ (spec §10)。
 * "panel" = 未配置部品 (盤レイアウトシートを開いているあいだだけ出る、M4 §8)。
 */
export type LeftPanelTab = "project" | "devices" | "panel" | "chat";

/** リボンのタブ (表示名はi18nカタログの`ribbon.tab.*`)。 */
export type RibbonTab =
  | "home"
  | "project"
  | "schematic"
  | "panel"
  | "report"
  | "io"
  | "view"
  | "admin";

const PROPERTIES_KEY = "madake.propertiesPanel.open";

/** 保存が無い・使えないときは表示する。 */
export function loadPropertiesOpen(): boolean {
  try {
    return globalThis.localStorage?.getItem(PROPERTIES_KEY) !== "false";
  } catch {
    return true;
  }
}

export function savePropertiesOpen(open: boolean) {
  try {
    globalThis.localStorage?.setItem(PROPERTIES_KEY, String(open));
  } catch {
    // 保存できなくても、この起動中の状態はそのまま使える
  }
}

export const useUiStore = defineStore("ui", {
  state: () => ({
    /**
     * ステータスバーの文。nullは基本の操作の案内 (表示するときにその時点の言語で作る)、
     * 空文字は「クリア」のあと。操作の結果の記録はmessages storeが持つ。
     */
    status: null as string | null,
    symbolPickerOpen: false,
    settingsOpen: false,
    leftPanelTab: "project" as LeftPanelTab,
    /**
     * 利用者が左ドックの表示を求めた回数。増えるたびに、折りたたんだ左ドックを開く。
     * シートの切り替えなど、自動のタブ変更では増やさない。
     */
    leftPanelRevealRequest: 0,
    /** 左ドックを折りたたんでいるか (LeftPanelが知らせる)。 */
    leftPanelCollapsed: false,
    /** 利用者が左ドックを閉じるように求めた回数。増えるたびに折りたたむ。 */
    leftPanelCollapseRequest: 0,
    /** 右のプロパティパネルを表示しているか。次の起動でも保つ。 */
    propertiesOpen: loadPropertiesOpen(),
    /** 表示中のリボンタブ。盤レイアウトシートを開くと「パネル」へ自動で移る。 */
    ribbonTab: "schematic" as RibbonTab,
    /**
     * チャットの入力途中テキスト。左ドックの入力欄とキャンバスの浮き入力カードは
     * 別コンポーネントなので、下書きはここに置いて双方から共有する。
     */
    chatDraft: "",
    /** 非表示中の表示クラス (レイヤ、spec §4)。画面表示のみで出力へは非反映。 */
    hiddenViewClasses: new Set<ViewClass>(),
  }),
  getters: {
    /** 左ドックに、プロジェクト (デバイス、未配置部品を含む) を表示しているか。 */
    projectPanelShown: (state): boolean => !state.leftPanelCollapsed && state.leftPanelTab !== "chat",
    /** 左ドックに、エージェントを表示しているか。 */
    agentPanelShown: (state): boolean => !state.leftPanelCollapsed && state.leftPanelTab === "chat",
    isClassVisible(state): (c: ViewClass) => boolean {
      return (c) => !state.hiddenViewClasses.has(c);
    },
    /**
     * ステータスバーに出す文。何も記録していないとき、ツールを抜けたあとは、
     * 基本の操作の案内を表示中の言語で出す (言語を切り替えると案内も切り替わる)。
     */
    lastMessage(state): string {
      return state.status ?? i18n.global.t("ui.welcome");
    },
  },
  actions: {
    /** 利用者の操作で左ドックのタブを開く (折りたたんでいれば、左ドックも開く)。 */
    setLeftPanelTab(tab: LeftPanelTab) {
      this.leftPanelTab = tab;
      this.leftPanelRevealRequest += 1;
    },
    /** 表示タブの「プロジェクト」。表示中なら左ドックを閉じ、そうでなければプロジェクトを開く。 */
    toggleProjectPanel() {
      if (this.projectPanelShown) {
        this.leftPanelCollapseRequest += 1;
        return;
      }
      if (this.leftPanelTab === "chat") this.closeAgentTab();
      this.setLeftPanelTab("project");
    },
    /** 表示タブの「エージェント」。表示中ならプロジェクトへ戻し、そうでなければエージェントを開く。 */
    toggleAgentPanel() {
      if (this.agentPanelShown) {
        this.closeAgentTab();
        this.setLeftPanelTab("project");
      } else this.openAgentTab();
    },
    setRibbonTab(tab: RibbonTab) {
      this.ribbonTab = tab;
    },
    /**
     * 表示中のシートの種別に合わせてリボンと左ドックを切り替える
     * (.pen「M4デザイン - リボン パネル/レポート/管理タブ」:
     * 「パネルタブは盤レイアウトシート選択時に自動アクティブ化」)。
     *
     * 戻すときは**パネル系を開いていたときだけ**回路図・プロジェクトへ戻すので、
     * 自分で開いた「表示」タブなどは取り上げない。エージェントと会話中の左ドックも
     * そのままにする (会話を見失わないため)。折りたたんだ左ドックは開かない。
     */
    syncSheetKind(kind: SheetKind) {
      if (kind === "panel") {
        this.ribbonTab = "panel";
        if (this.leftPanelTab === "project" || this.leftPanelTab === "devices") {
          this.leftPanelTab = "panel";
        }
        return;
      }
      if (this.ribbonTab === "panel") this.ribbonTab = "schematic";
      if (this.leftPanelTab === "panel") this.leftPanelTab = "project";
    },
    setChatDraft(text: string) {
      this.chatDraft = text;
    },
    /**
     * 左ドックのエージェントタブを開く。「panelOpen="expanded" ⇔ leftPanelTab="chat"」の
     * 不変条件はこの2アクションだけが両状態を書いて維持する(呼び出し側での両建て禁止)。
     */
    openAgentTab() {
      this.leftPanelTab = "chat";
      this.leftPanelRevealRequest += 1;
      useChatStore().setPanel("expanded");
    },
    /** エージェントタブを閉じ、浮き入力カードへ戻す。 */
    closeAgentTab() {
      if (this.leftPanelTab === "chat") this.leftPanelTab = "project";
      useChatStore().setPanel("collapsed");
    },
    /** 表示クラスを表示へ戻す (すでに表示中なら何もしない)。 */
    showViewClass(c: ViewClass) {
      this.hiddenViewClasses.delete(c);
    },
    toggleViewClass(c: ViewClass) {
      if (this.hiddenViewClasses.has(c)) this.hiddenViewClasses.delete(c);
      else this.hiddenViewClasses.add(c);
    },
    /**
     * 操作の結果を記録する。ステータスバーに表示し、メッセージの一覧にも残す。
     * 失敗は"error"、注意と操作できない理由は"warning"にする。
     */
    log(line: string, severity: Severity = "info", detail?: string) {
      const text = stripCommandPrefix(line);
      useMessagesStore().add(text, severity, detail);
      this.status = text;
    },
    /** 次の操作の案内 (ツールやダイアログの使い方)。ステータスバーだけに表示し、一覧には残さない。 */
    hint(line: string) {
      this.status = stripCommandPrefix(line);
    },
    /**
     * ステータスバーの文を基本の案内へ戻す (記録は残す)。ツールを抜けたときに呼ぶ:
     * 「クリックで点を追加します」のようなツールの案内が、選択ツールへ戻ったあとも残らないようにする。
     */
    clearMessage() {
      this.status = null;
    },
    /** メッセージの一覧の「クリア」。一覧とステータスバーの文を空にする。 */
    clearLog() {
      useMessagesStore().clear();
      this.status = "";
    },
  },
});
