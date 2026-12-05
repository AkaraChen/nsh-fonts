import { expect, open, test } from "nsh/test";
import os from "os";
import { Fonts } from "nsh-fonts";

function isSortedByCodePoints(values: string[]): boolean {
  for (let i = 1; i < values.length; i++) {
    const prev = [...values[i - 1]!];
    const curr = [...values[i]!];
    const len = Math.min(prev.length, curr.length);
    let cmp = 0;
    for (let j = 0; j < len; j++) {
      const a = prev[j]!.codePointAt(0)!;
      const b = curr[j]!.codePointAt(0)!;
      if (a !== b) {
        cmp = a - b;
        break;
      }
    }
    if (cmp === 0) {
      cmp = prev.length - curr.length;
    }
    if (cmp >= 0) {
      return false;
    }
  }
  return true;
}

function hostFontProbe(families: string[]): { expectedFont: string; query: string } {
  switch (os.platform()) {
    case "linux":
      return { expectedFont: "DejaVu Sans", query: "DejaVu" };
    case "macos":
      return { expectedFont: "Helvetica Neue", query: "Helvetica" };
    case "windows":
      return { expectedFont: "Segoe UI", query: "Segoe" };
    default: {
      const fallback = families[0]!;
      return { expectedFont: fallback, query: fallback };
    }
  }
}

test("Fonts.available, Fonts.info, and Fonts.families return sorted unique family names", () => {
  expect(Fonts.available()).toBe(true);
  const info = Fonts.info();
  expect(info.version).toBe("0.1.0");
  expect(info.available).toBe(true);

  const families = Fonts.families();
  expect(families.length > 0).toBe(true);
  expect(new Set(families).size).toBe(families.length);
  expect(families.every((name) => name.trim().length > 0 && name.trim() === name)).toBe(true);
  expect(isSortedByCodePoints(families)).toBe(true);

  const { expectedFont } = hostFontProbe(families);
  expect(families).toContain(expectedFont);
});

test("playground renders font families and filters via the search input", async () => {
  const allFamilies = Fonts.families();
  const { expectedFont, query } = hostFontProbe(allFamilies);
  const hostPlatform = os.platform();
  const appPlatform =
    hostPlatform === "macos" || hostPlatform === "windows" || hostPlatform === "linux" ? hostPlatform : "linux";

  const app = await open("./App.tsx", { platform: appPlatform, width: 900, height: 700 });
  await app.waitFor("text:nsh-fonts playground");
  await app.waitUntil(() => app.texts().some((t) => t.startsWith("available: true")));
  await app.waitFor(`text:Showing ${allFamilies.length} of ${allFamilies.length} font families`);

  const expected = allFamilies.filter((name) => name.toLowerCase().includes(query.toLowerCase()));
  expect(expected.length > 0).toBe(true);

  await app.type("id:font-search", query);
  await app.waitFor(`text:Showing ${expected.length} of ${allFamilies.length} font families`);
  expect(app.texts()).toContain(expectedFont);
});
