import { describe, expect, it } from "vitest";
import { askRequest, TASKS } from "./pyta.ts";

describe("praPyta request", () => {
  it("carries the place back to this file and line", () => {
    const r = askRequest({ text: "Spin to…", path: "/p/rozdzial.tex", line: 12, section: "Wstęp" }, { id: "p1", name: "Praca" }, TASKS[2].q);
    expect(r.source).toEqual({
      app: "praTexEditOR",
      title: "Praca · Wstęp",
      label: "rozdzial.tex:12 · Wstęp",
      text: "Spin to…",
      place: { project: "p1", file: "/p/rozdzial.tex", line: 12 },
    });
    expect(r.project).toEqual({ id: "p1", name: "Praca" });
    expect(r.q).toContain("Wyjaśnij");
  });
});
