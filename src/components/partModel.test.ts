// 部品の3Dモデルのパスの仕様テスト (画面29)。
import { describe, expect, it } from "vitest";
import linking from "../../freecad-addon/madakecad_link/linking.py?raw";
import { MODEL_EXTENSIONS, modelFileName, modelPathError } from "./partModel";

describe("3D model path of a part", () => {
  // ja: 受け付ける拡張子は、FreeCADアドオンが挿入できる拡張子と同じ
  it("accepts exactly the extensions the FreeCAD add-on can insert", () => {
    const tuples = linking.match(/^(?:MODEL|FCSTD)_EXTENSIONS = \(.*\)$/gm) ?? [];
    const addon = tuples.flatMap((line) => [...line.matchAll(/"\.(\w+)"/g)].map((m) => m[1]));
    expect(MODEL_EXTENSIONS.map((e) => e.toLowerCase())).toEqual(addon);
  });

  // ja: 対応する形式の絶対パスは、拡張子の大文字と小文字に関係なく受け付ける
  it("accepts an absolute path of a supported format whatever the letter case", () => {
    for (const path of ["/m/a.step", "/m/a.STP", "/m/a.Iges", "/m/a.igs", "/m/a.brep", "/m/a.brp", "/m/a.fcstd", "C:\\m\\a.step", "d:/m/a.step", "\\\\server\\share\\a.step"]) {
      expect(modelPathError(path), path).toBeNull();
    }
  });

  // ja: 空欄は誤りにしない (登録の解除に使う)
  it("does not call an empty path an error", () => {
    expect(modelPathError("")).toBeNull();
  });

  // ja: STLのような対応していない形式は誤りにする
  it("rejects an unsupported format", () => {
    expect(modelPathError("/m/a.stl")).toBe("format");
    expect(modelPathError("/m/step")).toBe("format");
  });

  // ja: フォルダの先頭から書いていないパスは誤りにする
  it("rejects a relative path", () => {
    expect(modelPathError("models/a.step")).toBe("relative");
    expect(modelPathError("a.step")).toBe("relative");
  });

  // ja: 行に表示するファイル名は、区切りが / でも \ でもパスの最後の部分
  it("takes the last part of the path as the file name", () => {
    expect(modelFileName("/Users/designer/models/RLY-24V.step")).toBe("RLY-24V.step");
    expect(modelFileName("C:\\models\\RLY-24V.step")).toBe("RLY-24V.step");
  });
});
