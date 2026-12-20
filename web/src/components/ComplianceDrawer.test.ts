import { describe, expect, it } from "vitest";
import ossManifest from "../generated/oss-licenses.json";
import { createInitialProvenance, recordProvenanceEvent } from "../lib/rigid";

describe("ComplianceDrawer OSS manifest & HITL provenance invariants", () => {
  it("contains non-empty Cargo and npm third-party entries with zero GPL/AGPL/SSPL violations", () => {
    expect(ossManifest.summary.cargo_runtime).toBeGreaterThanOrEqual(5);
    expect(ossManifest.summary.npm_runtime).toBeGreaterThanOrEqual(3);
    expect(ossManifest.summary.blocked_violations).toBe(0);
    expect(ossManifest.packages.length).toBe(ossManifest.summary.total_packages);

    for (const pkg of ossManifest.packages) {
      expect(pkg.license.length).toBeGreaterThan(0);
      expect(pkg.license).not.toMatch(/(^|\s)(GPL|AGPL|SSPL)-/i);
      if (pkg.scope === "runtime") {
        expect(pkg.classification).toBe("permissive");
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
