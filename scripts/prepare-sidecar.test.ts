import { describe, expect, it } from "vitest";
// @ts-expect-error plain .mjs script without type declarations
import { hostTriple, rustArch, sidecarFileName, targetArg } from "./prepare-sidecar.mjs";

describe("prepare-sidecar (bundling the madake command into the installers)", () => {
  // ja: インストーラーへ同梱するmadakeコマンドのファイル名は、macOSとLinuxでは「madake-ターゲット名」になる。
  it("names the bundled madake command madake-<target> on macOS and Linux", () => {
    expect(sidecarFileName("aarch64-apple-darwin")).toBe("madake-aarch64-apple-darwin");
    expect(sidecarFileName("x86_64-unknown-linux-gnu")).toBe("madake-x86_64-unknown-linux-gnu");
  });

  // ja: Windowsでは同梱するmadakeコマンドのファイル名の末尾に .exe が付く。
  it("adds .exe to the bundled madake command on Windows", () => {
    expect(sidecarFileName("x86_64-pc-windows-msvc")).toBe("madake-x86_64-pc-windows-msvc.exe");
  });

  // ja: ターゲットを指定しなければ、ビルドするマシン自身のターゲット(rustcのhost)を使う。
  it("uses the build machine's own target when none is given", () => {
    expect(hostTriple("rustc 1.90.0\nbinary: rustc\nhost: aarch64-apple-darwin\nrelease: 1.90.0\n")).toBe(
      "aarch64-apple-darwin",
    );
    expect(targetArg([])).toBeNull();
  });

  // ja: --target でターゲットを指定できる(Intel Mac向けのビルドなど)。
  it("accepts a target with --target", () => {
    expect(targetArg(["--target", "x86_64-apple-darwin"])).toBe("x86_64-apple-darwin");
  });

  // ja: Node.jsとRustでアーキテクチャの呼び名が違っても、同じものとして比べられる(x64=x86_64、arm64=aarch64)。
  it("matches the architecture names of Node.js and Rust", () => {
    expect(rustArch("x64")).toBe("x86_64");
    expect(rustArch("arm64")).toBe("aarch64");
  });

  // ja: --target の後にターゲット名が無ければエラーにする。
  it("refuses --target without a target name", () => {
    expect(() => targetArg(["--target"])).toThrow();
  });
});
