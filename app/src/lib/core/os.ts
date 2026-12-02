// Things that are named or done differently per system (Finder / Explorer / file manager).

import { call } from "./tauri.ts";
import { showError } from "#lib/ui/dialogs.svelte.ts";
import { toast } from "#lib/ui/toast.svelte.ts";

const ua = (): string => (typeof navigator === "undefined" ? "" : `${navigator.platform} ${navigator.userAgent}`);

export const isWindows = (): boolean => /Win/i.test(ua());
const isMacOs = (): boolean => /Mac|iPhone|iPad/i.test(ua());
export const isLinux = (): boolean => !/Mac|iPhone|iPad|Win/i.test(ua());

/** "Pokaż w Finderze" / "…w Eksploratorze" / "…w menedżerze plików". */
export function revealLabel(): string {
  if (isMacOs()) return "Pokaż w Finderze";
  return isWindows() ? "Pokaż w Eksploratorze" : "Pokaż w menedżerze plików";
}

/** The system PDF viewer: Preview on macOS, whatever is the default elsewhere. */
export const openPdfLabel = (): string => (isMacOs() ? "Otwórz w Podglądzie" : "Otwórz w domyślnej przeglądarce PDF");

/** The TeX distribution that brings latexmk + pdfLaTeX/LuaLaTeX on this system. */
export function texDist(): { name: string; url: string; hint: string } {
  if (isMacOs()) return { name: "MacTeX", url: "https://tug.org/mactex/", hint: "albo BasicTeX + tlmgr install latexmk" };
  if (isWindows()) return { name: "MiKTeX", url: "https://miktex.org/download", hint: "albo TeX Live; po instalacji kliknij „Wykryj ponownie”" };
  return { name: "TeX Live", url: "https://tug.org/texlive/", hint: "z menedżera pakietów, np. texlive-latex-extra i latexmk" };
}

/** Open an http(s) address in the default browser; failures are shown. */
export function openUrl(url: string): void {
  void call("open_url", { url }).catch((e) => showError("Nie udało się otworzyć adresu", e));
}

/** Select `path` in the system file manager; failures are shown, never swallowed. */
export function revealInOs(pid: string, path: string): void {
  void call("fs_reveal", { pid, path }).catch((e) => showError(`Nie udało się: ${revealLabel().toLowerCase()}`, e));
}

/** Copy an absolute path to the clipboard. */
export async function copyAbsPath(path: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(path);
    toast(`Skopiowano: ${path}`, { icon: "copy" });
  } catch (e) {
    showError("Nie udało się skopiować ścieżki", e);
  }
}
