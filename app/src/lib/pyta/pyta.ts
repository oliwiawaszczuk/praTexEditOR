// praPyta link. Out (⌘⌥P): the selected fragment (or the paragraph at the cursor) goes to
// praPyta with its place, as the subject of a question asked there. In: praPyta inserts an
// answer as LaTeX at the cursor (an ordinary edit, ⌘Z undoes it) and jumps back to the
// place a question came from. The TeX folder stays ours: nothing here writes to disk.

import { currentProject, openProject, projects } from "#lib/core/projects.svelte.ts";
import { goTo } from "#lib/core/nav.svelte.ts";
import { call, on } from "#lib/core/tauri.ts";
import { editor } from "#lib/editor/bridge.svelte.ts";
import { chooseOption } from "#lib/ui/dialogs.svelte.ts";
import { toast } from "#lib/ui/toast.svelte.ts";

/** Ready-made questions; "" = the user writes their own in praPyta. */
export const TASKS = [
  { value: "own", label: "Własne pytanie", icon: "edit", q: "" },
  { value: "check", label: "Sprawdź poprawność", icon: "check", q: "Sprawdź merytoryczną poprawność tego fragmentu. Wypunktuj błędy i nieścisłości, każdy z krótkim uzasadnieniem." },
  { value: "explain", label: "Wyjaśnij", icon: "help", q: "Wyjaśnij ten fragment prostymi słowami: o co w nim chodzi i dlaczego." },
  { value: "expand", label: "Rozwiń", icon: "plus", q: "Co warto dodać do tego fragmentu, żeby był pełniejszy? Podaj konkretne punkty i źródła (DOI)." },
  { value: "style", label: "Popraw styl", icon: "pen", q: "Popraw styl i język tego fragmentu. Zachowaj sens i polecenia LaTeX, odpowiedz samym poprawionym tekstem." },
] as const;

const base = (p: string): string => p.split(/[\\/]/).pop() ?? p;

export function askRequest(
  ctx: { text: string; path: string; line: number; section: string | null },
  project: { id: string; name: string },
  q: string,
): Record<string, unknown> {
  return {
    op: "ask",
    q,
    source: {
      app: "praTexEditOR",
      title: [project.name, ctx.section].filter(Boolean).join(" · "),
      label: `${base(ctx.path)}:${ctx.line}${ctx.section ? ` · ${ctx.section}` : ""}`,
      text: ctx.text,
      place: { project: project.id, file: ctx.path, line: ctx.line },
    },
    project: { id: project.id, name: project.name },
  };
}

export async function askPyta(): Promise<boolean> {
  const p = currentProject();
  const ctx = editor()?.askContext();
  if (!p || !ctx) return false;
  if (!ctx.text.trim()) {
    toast("Zaznacz fragment, o który chcesz zapytać", { icon: "selection" });
    return true;
  }
  const pick = await chooseOption("Zapytaj praPyta", `${base(ctx.path)}:${ctx.line}${ctx.section ? ` · ${ctx.section}` : ""}`, TASKS.map(({ value, label, icon }) => ({ value, label, icon })));
  const task = TASKS.find((t) => t.value === pick);
  if (!task) return true;
  try {
    const r = await call<{ queued?: boolean }>("pyta_send", { req: askRequest(ctx, p, task.q) });
    if (r.queued) toast("praPyta jest zamknięta: pytanie poczeka do jej uruchomienia", { icon: "info", ms: 4500 });
  } catch (e) {
    toast(String(e), { icon: "alert", error: true, ms: 6000 });
  }
  return true;
}

interface Place {
  project: string | null;
  file: string | null;
  line: number | null;
}

/** The project of `place` open in the project tab, with its editor mounted. */
async function reach(place: Place | null): Promise<void> {
  if (place?.project && currentProject()?.id !== place.project) {
    if (!projects().some((x) => x.id === place.project)) throw "Tego projektu nie ma już w praTexEditOR";
    await openProject(place.project);
  }
  if (!currentProject()) throw "Otwórz projekt, w który wstawić odpowiedź";
  goTo("projekt");
  // The editor chunk mounts with the project view.
  for (let i = 0; i < 20 && !editor(); i++) await new Promise((r) => setTimeout(r, 100));
  if (!editor()) throw "Edytor jeszcze się nie otworzył";
}

async function insert(r: { text: string; note: string; place: Place | null }): Promise<void> {
  await reach(r.place);
  const ed = editor()!;
  if (r.place?.file && ed.cursor()?.path !== r.place.file) await ed.reveal(r.place.file, r.place.line ?? 1);
  const body = `${r.note ? `% praPyta: ${r.note}\n` : ""}${r.text}\n`;
  if (!ed.insertText(body)) throw "Otwórz plik .tex: odpowiedź wstawiam przy kursorze";
}

async function open(place: Place): Promise<void> {
  await reach(place);
  if (place.file) await editor()!.reveal(place.file, place.line ?? 1);
}

export async function startPyta(): Promise<() => void> {
  const reply = (id: number, e?: unknown) => void call("pyta_reply", { id, error: e === undefined ? null : String(e) }).catch(() => {});
  const offs = await Promise.all([
    on<{ id: number; req: { text: string; note: string; place: Place | null } }>("pyta-insert", (p) => {
      insert(p.req).then(() => reply(p.id), (e) => reply(p.id, e));
    }),
    on<{ id: number; req: Place }>("pyta-open", (p) => {
      open(p.req).then(() => reply(p.id), (e) => reply(p.id, e));
    }),
  ]);
  return () => offs.forEach((f) => f());
}
