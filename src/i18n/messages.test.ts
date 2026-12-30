import { describe, expect, it } from "vitest";
import { LANGUAGES } from "./languages";

/** Every language must have every key, with the same {placeholders}. */
function flatten(value: object, prefix = ""): Record<string, string> {
  return Object.entries(value).reduce<Record<string, string>>(
    (all, [key, entry]) =>
      typeof entry === "string"
        ? { ...all, [prefix + key]: entry }
        : { ...all, ...flatten(entry as object, `${prefix}${key}.`) },
    {},
  );
}

const slots = (text: string) => (text.match(/\{[a-zA-Z]+\}/g) ?? []).sort();
const english = flatten(LANGUAGES[0].messages);

describe.each(LANGUAGES.map((l) => [l.code, l] as const))("%s", (_, language) => {
  const messages = flatten(language.messages);

  it("has exactly English's keys", () => {
    expect(Object.keys(english).filter((k) => !(k in messages))).toEqual([]);
    expect(Object.keys(messages).filter((k) => !(k in english))).toEqual([]);
  });

  it("keeps the same placeholders", () => {
    for (const [key, text] of Object.entries(messages)) {
      expect(slots(text), key).toEqual(slots(english[key] ?? ""));
    }
  });
});
