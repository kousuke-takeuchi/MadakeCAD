// 線色の表示名。保存する値 (red など) を、選択中の言語の色名にする。
import { useI18n } from "vue-i18n";

/** 線色の表示名を返す関数。色名の一覧にない値は、そのまま返す。 */
export function useWireColorName(): (color: string) => string {
  const { t, te } = useI18n();
  return (color) => (te(`properties.colors.${color}`) ? t(`properties.colors.${color}`) : color);
}
