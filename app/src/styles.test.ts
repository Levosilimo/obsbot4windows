import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const CSS_PATH = fileURLToPath(new URL("./styles.css", import.meta.url));
const css = readFileSync(CSS_PATH, "utf8");

type Pairs = Record<string, [string, string][]>;

const CONTRACTS: Pairs = {
  light: [
    ["ink", "bg"],
    ["ink", "panel"],
    ["ink", "panel-soft"],
    ["muted", "panel"],
    ["muted", "bg"],
    ["muted", "panel-soft"],
    ["muted", "accent-soft"],
    ["accent-strong", "accent-soft"],
    ["accent-contrast", "accent"],
    ["accent-contrast", "accent-strong"],
    ["red-contrast", "red"],
    ["green", "green-soft"],
    ["amber", "amber-soft"],
    ["red", "red-soft"],
    ["green", "panel"],
    ["amber", "panel"],
    ["red", "panel"],
  ],
  dark: [
    ["ink", "bg"],
    ["ink", "panel"],
    ["ink", "panel-soft"],
    ["muted", "panel"],
    ["muted", "bg"],
    ["muted", "panel-soft"],
    ["muted", "accent-soft"],
    ["accent-strong", "accent-soft"],
    ["accent-contrast", "accent"],
    ["accent-contrast", "accent-strong"],
    ["red-contrast", "red"],
    ["green", "green-soft"],
    ["amber", "amber-soft"],
    ["red", "red-soft"],
    ["green", "panel"],
    ["amber", "panel"],
    ["red", "panel"],
  ],
};

function blockVariables(source: string): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const match of source.matchAll(/^\s*--([\w-]+):\s*(#[0-9a-fA-F]{3,6});/gm)) {
    vars[match[1]] = match[2];
  }
  return vars;
}

function rootBlock(): string {
  const start = css.indexOf(":root {");
  expect(start).toBeGreaterThanOrEqual(0);
  const end = css.indexOf("}", start);
  expect(end).toBeGreaterThan(start);
  return css.slice(start, end);
}

function darkBlock(): string {
  const media = css.indexOf("@media (prefers-color-scheme: dark)");
  expect(media).toBeGreaterThanOrEqual(0);
  const root = css.indexOf(":root {", media);
  expect(root).toBeGreaterThan(media);
  const end = css.indexOf("}", root);
  expect(end).toBeGreaterThan(root);
  return css.slice(root, end);
}

function schemeVariables(scheme: "light" | "dark"): Record<string, string> {
  const base = blockVariables(rootBlock());
  if (scheme === "light") {
    return base;
  }
  return { ...base, ...blockVariables(darkBlock()) };
}

function parseHex(value: string): [number, number, number] {
  const raw = value.slice(1);
  const full = raw.length === 3 ? raw.split("").map((part) => part + part).join("") : raw;
  return [
    parseInt(full.slice(0, 2), 16),
    parseInt(full.slice(2, 4), 16),
    parseInt(full.slice(4, 6), 16),
  ];
}

function luminance(rgb: [number, number, number]): number {
  const linear = rgb.map((channel) => {
    const value = channel / 255;
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
}

function contrast(first: string, second: string): number {
  const a = luminance(parseHex(first));
  const b = luminance(parseHex(second));
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

describe("desktop palette contrast", () => {
  for (const scheme of ["light", "dark"] as const) {
    it(`keeps every ${scheme} text token at WCAG AA contrast`, () => {
      const vars = schemeVariables(scheme);
      const failures: string[] = [];
      let minimum = Number.POSITIVE_INFINITY;
      for (const [foreground, background] of CONTRACTS[scheme]) {
        const fg = vars[foreground];
        const bg = vars[background];
        expect(fg, `${scheme} --${foreground}`).toBeDefined();
        expect(bg, `${scheme} --${background}`).toBeDefined();
        const ratio = contrast(fg, bg);
        minimum = Math.min(minimum, ratio);
        if (ratio < 4.5) {
          failures.push(`${foreground}/${background}=${ratio.toFixed(2)}`);
        }
      }
      expect(minimum).toBeGreaterThanOrEqual(4.5);
      expect(failures).toEqual([]);
    });
  }

  it("uses the measured light and dark minimum ratios", () => {
    const light = schemeVariables("light");
    const dark = schemeVariables("dark");
    expect(contrast(light.muted, light["red-soft"])).toBeGreaterThanOrEqual(4.5);
    expect(contrast(light.green, light["red-soft"])).toBeGreaterThanOrEqual(4.5);
    expect(contrast(dark.accent, dark["accent-soft"])).toBeGreaterThanOrEqual(4.5);
  });

  it("defines the primary and danger button contrast tokens", () => {
    for (const scheme of ["light", "dark"] as const) {
      const vars = schemeVariables(scheme);
      expect(vars["accent-contrast"]).toBeDefined();
      expect(vars["red-contrast"]).toBeDefined();
      expect(contrast(vars["accent-contrast"], vars.accent)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(vars["red-contrast"], vars.red)).toBeGreaterThanOrEqual(4.5);
    }
  });
});
