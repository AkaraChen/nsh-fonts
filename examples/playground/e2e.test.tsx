import { expect, open, test } from "nsh/test";

interface FontsInfoSnapshot {
  version: string;
  available: boolean;
}

interface PlaygroundSnapshot {
  platform: string;
  platformVersion: string;
  available: boolean;
  info: FontsInfoSnapshot;
  count: number;
  families: string[];
}

const SNAPSHOT_PREFIX = "E2E_SNAPSHOT:";

function isStrictlySortedByCodePoints(values: string[]): boolean {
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

test("renders and verifies real-platform Fonts results and search filtering", async () => {
  const app = await open("./App.tsx");
  await app.waitFor("id:e2e-snapshot");
  await app.waitUntil(() => app.texts().some((t) => t.startsWith(SNAPSHOT_PREFIX)));

  const raw = app.texts().find((t) => t.startsWith(SNAPSHOT_PREFIX));
  expect(raw).toBeDefined();
  const snapshot = JSON.parse(raw!.slice(SNAPSHOT_PREFIX.length)) as PlaygroundSnapshot;

  expect(snapshot.info.version).toBe("0.2.0");
  expect(snapshot.info.available).toBe(snapshot.available);
  expect(snapshot.count).toBe(snapshot.families.length);
  expect(new Set(snapshot.families).size).toBe(snapshot.families.length);
  expect(snapshot.families.every((name) => name.trim().length > 0 && name.trim() === name)).toBe(true);
  expect(isStrictlySortedByCodePoints(snapshot.families)).toBe(true);

  let searchProbe: string | null = null;

  if (snapshot.platform === "web") {
    expect(snapshot.available).toBe(false);
    expect(snapshot.info.available).toBe(false);
    expect(snapshot.families).toEqual([]);
  } else if (snapshot.platform === "macos" || snapshot.platform === "ios") {
    expect(snapshot.available).toBe(true);
    expect(snapshot.families.length > 0).toBe(true);
    expect(snapshot.families).toContain("Helvetica Neue");
    searchProbe = "Helvetica";
  } else if (snapshot.platform === "windows") {
    expect(snapshot.available).toBe(true);
    expect(snapshot.families.length > 0).toBe(true);
    expect(snapshot.families).toContain("Segoe UI");
    searchProbe = "Segoe UI";
  } else if (snapshot.platform === "linux") {
    expect(snapshot.available).toBe(true);
    expect(snapshot.families.length > 0).toBe(true);
    expect(snapshot.families).toContain("DejaVu Sans");
    searchProbe = "DejaVu";
  } else if (snapshot.platform === "android") {
    expect(snapshot.available).toBe(true);
    expect(snapshot.families.length > 0).toBe(true);
    const androidFont = snapshot.families.find(
      (f) => f === "Roboto" || f.startsWith("Roboto") || f === "Droid Sans Mono" || f === "Noto Serif",
    );
    expect(androidFont).toBeDefined();
    searchProbe = androidFont!;
  } else {
    throw new Error(`unexpected platform in E2E snapshot: ${snapshot.platform}`);
  }

  let filteredCount: number | null = null;
  if (searchProbe !== null) {
    const probe = searchProbe;
    const expectedMatches = snapshot.families.filter((name) =>
      name.toLowerCase().includes(probe.toLowerCase()),
    );
    expect(expectedMatches.length > 0).toBe(true);

    await app.type("id:font-search", probe);
    expect(app.value("id:font-search")).toBe(probe);
    const expectedCountText = `Showing ${expectedMatches.length} of ${snapshot.count} font families`;
    await app.waitUntil(() => app.texts().some((t) => t === expectedCountText));
    expect(app.texts()).toContain(expectedMatches[0]!);
    filteredCount = expectedMatches.length;
  }

  const summary = {
    available: snapshot.available,
    count: snapshot.count,
    sample: snapshot.families.slice(0, 5),
    searchProbe,
    filteredCount,
  };
  console.log(
    `[e2e] platform=${snapshot.platform} version=${snapshot.platformVersion} summary=${JSON.stringify(summary)}`,
  );
});
