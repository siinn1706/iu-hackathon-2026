import { describe, expect, it } from "vitest";
import ossManifestJson from "../generated/oss-licenses.json";
import { createInitialProvenance, recordProvenanceEvent } from "../lib/rigid";
import type { OssManifest, OssPackageEntry } from "./ComplianceDrawer";

const ossManifest: OssManifest = ossManifestJson;

/** Copyleft family identifiers as standalone SPDX tokens (not substrings of other identifiers). */
const COPYLEFT_TOKEN = /(?:^|[\s(/])(?:L?GPL|AGPL|SSPL)(?:-|\+|$|[\s)/])/i;

/** "<id> WITH <exception>" pairs that the audit allowlists as a whole string. */
const ALLOWED_WITH_PAIRS = new Set(["Apache-2.0 WITH LLVM-exception"]);

function findPackage(ecosystem: string, name: string, version: string): OssPackageEntry {
  const pkg = ossManifest.packages.find(
    (p) => p.ecosystem === ecosystem && p.name === name && p.version === version
  );
  if (!pkg) throw new Error(`${ecosystem}:${name}@${version} missing from OSS manifest`);
  return pkg;
}

describe("ComplianceDrawer OSS manifest & HITL provenance invariants", () => {
  it("contains non-empty Cargo and npm third-party entries with zero violations", () => {
    expect(ossManifest.summary.cargo_runtime).toBeGreaterThanOrEqual(5);
    expect(ossManifest.summary.npm_runtime).toBeGreaterThanOrEqual(3);
    expect(ossManifest.summary.blocked_violations).toBe(0);
    expect(ossManifest.packages.length).toBe(ossManifest.summary.total_packages);
  });

  it("partitions every package into exactly one ecosystem scope counter", () => {
    const { summary, packages } = ossManifest;
    expect(
      summary.cargo_runtime + summary.cargo_dev + summary.npm_runtime + summary.npm_dev
    ).toBe(summary.total_packages);

    const count = (eco: string, scope: string) =>
      packages.filter((p) => p.ecosystem === eco && p.scope === scope).length;
    expect(count("cargo", "runtime")).toBe(summary.cargo_runtime);
    expect(count("cargo", "dev")).toBe(summary.cargo_dev);
    expect(count("npm", "runtime")).toBe(summary.npm_runtime);
    expect(count("npm", "dev")).toBe(summary.npm_dev);
    expect(packages.filter((p) => p.classification === "dev-weak-copyleft").length).toBe(
      summary.dev_weak_copyleft
    );
  });

  it("classifies dev-only Cargo crates apart from crates linked into the server binary", () => {
    expect(findPackage("cargo", "tower", "0.4.13").scope).toBe("dev");
    expect(findPackage("cargo", "tower", "0.5.3").scope).toBe("runtime");
    expect(findPackage("cargo", "http-body-util", "0.1.5").scope).toBe("runtime");
    expect(ossManifest.summary.cargo_dev).toBeGreaterThanOrEqual(1);
  });

  it("approves every runtime package as permissive and keeps copyleft identifiers out", () => {
    for (const pkg of ossManifest.packages) {
      expect(pkg.license.trim().length).toBeGreaterThan(0);
      expect(pkg.license).not.toMatch(COPYLEFT_TOKEN);
      expect(["permissive", "dev-weak-copyleft"]).toContain(pkg.classification);
      if (pkg.scope === "runtime") {
        expect(pkg.classification).toBe("permissive");
      } else if (pkg.classification === "dev-weak-copyleft") {
        expect(pkg.license).toMatch(/\bMPL-2\.0\b/);
      }
    }
  });

  it("detects copyleft identifiers as whole SPDX tokens, not substrings", () => {
    for (const expr of [
      "GPL-3.0-only",
      "LGPL-2.1-or-later",
      "AGPL-3.0",
      "SSPL-1.0",
      "MIT OR GPL-2.0+",
      "(MIT AND LGPL-3.0)",
      "MIT/GPL-2.0",
    ]) {
      expect(expr).toMatch(COPYLEFT_TOKEN);
    }
    for (const expr of ["MIT", "Apache-2.0 WITH LLVM-exception", "BSD-3-Clause", "MIT/Apache-2.0"]) {
      expect(expr).not.toMatch(COPYLEFT_TOKEN);
    }
  });

  it("honours SPDX compound expressions, legacy Cargo slash alternatives, and whole-string WITH pairs", () => {
    const urlencoded = findPackage("cargo", "serde_urlencoded", "0.7.1");
    expect(urlencoded.license).toContain("/");
    expect(urlencoded.classification).toBe("permissive");

    const compound = ossManifest.packages.filter((p) => /\s(AND|OR|WITH)\s|\/|\(/.test(p.license));
    expect(compound.length).toBeGreaterThan(0);
    for (const pkg of compound) {
      // Parentheses must be balanced for the expression to have been parsed at all.
      let depth = 0;
      for (const ch of pkg.license) {
        if (ch === "(") depth += 1;
        if (ch === ")") depth -= 1;
        expect(depth).toBeGreaterThanOrEqual(0);
      }
      expect(depth).toBe(0);

      for (const match of pkg.license.matchAll(/([^\s()/]+)\s+WITH\s+([^\s()/]+)/g)) {
        expect(ALLOWED_WITH_PAIRS.has(`${match[1]} WITH ${match[2]}`)).toBe(true);
      }
    }
  });

  it("transitions provenance cleanly across AI Auto-Nested, External Import, and Human-Guided HITL", () => {
    let prov = createInitialProvenance("Init");
    expect(prov.mode).toBe("AI Auto-Nested");
    expect(prov.manualEdits).toBe(0);

    prov = recordProvenanceEvent(prov, "Import", "Imported placements.json", "sample.json");
    expect(prov.mode).toBe("External Import");
    expect(prov.manualEdits).toBe(0);

    prov = recordProvenanceEvent(prov, "Human", "Manual Drag", "Set 1 R1 moved");
    expect(prov.mode).toBe("Human-Guided HITL");
    expect(prov.manualEdits).toBe(1);

    prov = recordProvenanceEvent(prov, "AI", "Auto-Solver Completed", "16 sets");
    // Once human overrides occurred in session, HITL status remains recorded
    expect(prov.mode).toBe("Human-Guided HITL");
    expect(prov.events.length).toBe(4);
  });
});
