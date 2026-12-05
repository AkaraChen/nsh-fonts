import { computed, mount, platform, Scroll, signal, Text, View } from "nsh";
import { Input } from "nsh/base";
import os from "os";
import { Fonts } from "nsh-fonts";

export function Playground() {
  const available = Fonts.available();
  const info = Fonts.info();
  const allFamilies = Fonts.families();
  const query = signal("");
  const filtered = computed(() => {
    const q = query().trim().toLowerCase();
    return q ? allFamilies.filter((name) => name.toLowerCase().includes(q)) : allFamilies;
  });

  const runtimePlatform = platform.os === "web" || os.arch() === "wasm32" ? "web" : os.platform();
  const snapshot = {
    platform: runtimePlatform,
    platformVersion: platform.version,
    available,
    info,
    count: allFamilies.length,
    families: allFamilies,
  };

  return (
    <Scroll class="flex-1 bg-background p-4">
      <View class="gap-3">
        <Text class="text-lg font-semibold text-foreground">nsh-fonts playground</Text>
        <Text class="text-xs text-muted-foreground">
          {`available: ${available} · crate ${info.version} · ${allFamilies.length} families`}
        </Text>
        <Input
          testID="font-search"
          placeholder="Search font families..."
          autoCorrect={false}
          autoCapitalize="none"
          defaultValue=""
          onChange={({ value }) => query.set(value)}
          class="rounded border border-border bg-card px-3 py-2 text-sm text-foreground"
        />
        <Text testID="font-count" class="text-xs text-muted-foreground">
          {`Showing ${filtered().length} of ${allFamilies.length} font families`}
        </Text>
        <Text testID="e2e-snapshot" class="text-xs text-muted-foreground">
          {`E2E_SNAPSHOT:${JSON.stringify(snapshot)}`}
        </Text>
        <View class="gap-1">
          <Each of={filtered()}>
            {(family) => (
              <View class="rounded border border-border px-3 py-2">
                <Text class="text-sm text-foreground" style={{ fontFamily: family() }}>
                  {family()}
                </Text>
              </View>
            )}
          </Each>
        </View>
      </View>
    </Scroll>
  );
}

mount(() => <Playground />);
