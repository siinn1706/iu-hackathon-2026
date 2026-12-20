import { describe, expect, it } from "vitest";
import { csvDocument, csvNumberField, csvTextField } from "./csv-export";

describe("CSV export encoding", () => {
  it("quotes text per RFC 4180 and doubles embedded quotes", () => {
    expect(csvTextField("set_000001.json")).toBe('"set_000001.json"');
    expect(csvTextField('a,"b"\nc')).toBe('"a,""b""\nc"');
  });

  it("neutralizes spreadsheet formula prefixes", () => {
    for (const prefix of ["=", "+", "-", "@", "\t", "\r"]) {
      const encoded = csvTextField(`${prefix}HYPERLINK("http://x")`);
      expect(encoded.startsWith(`"'${prefix}`)).toBe(true);
    }
    expect(csvTextField("safe=name")).toBe('"safe=name"');
  });

  it("formats numbers and drops non-finite values", () => {
    expect(csvNumberField(-1.23456, 2)).toBe("-1.23");
    expect(csvNumberField(42)).toBe("42");
    expect(csvNumberField(Number.NaN)).toBe("");
    expect(csvDocument([["a", "b"], ["1", "2"]])).toBe("a,b\r\n1,2\r\n");
  });
});
