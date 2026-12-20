import { describe, expect, it } from "vitest";
import {
  applyRigidPose,
  assertUploadSize,
  buildEditorStatesFromOutput,
  createNewCompleteSet,
  editorStatesToOutput,
  extractRigidPose,
  formatPlacementsJson12,
  MAX_UPLOAD_BYTES,
  normalizeAngleRad,
  renumberSetIdsContiguous,
  round12,
  validateUploadedBenchSummary,
  validateUploadedInputSpec,
  validateUploadedOutputSpec,
  vertexCentroid,
} from "./rigid";
import { signedArea2D } from "./coords";
import type {
  CirclePieceDef,
  EditorPlacementState,
  InputSpec,
  Point2D,
  PolygonPieceDef,
} from "../types/nesting";

function procrustesResidual(p: Point2D[], q: Point2D[]): number {
  const pBar = vertexCentroid(p);
  const qBar = vertexCentroid(q);
  let c = 0;
  let s = 0;
  for (let i = 0; i < p.length; i++) {
    const px = p[i][0] - pBar[0];
    const py = p[i][1] - pBar[1];
    const qx = q[i][0] - qBar[0];
    const qy = q[i][1] - qBar[1];
    c += px * qx + py * qy;
    s += px * qy - py * qx;
  }
  const r = Math.hypot(c, s);
  const cos = c / r;
  const sin = s / r;
  let maxErr = 0;
  for (let i = 0; i < p.length; i++) {
    const px = p[i][0] - pBar[0];
    const py = p[i][1] - pBar[1];
    const hx = qBar[0] + cos * px - sin * py;
    const hy = qBar[1] + sin * px + cos * py;
    maxErr = Math.max(maxErr, Math.hypot(q[i][0] - hx, q[i][1] - hy));
  }
  return maxErr;
}

describe("rigid pose engine (zero drift, zero reflection, centroid-anchored)", () => {
  const asymmetricConcave: PolygonPieceDef = {
    id: "CONCAVE_TROUSER",
    quantity: 2,
    vertices: [
      [120, 40],
      [360, 35],
      [360, 85],
      [180, 95],
      [180, 210],
      [340, 215],
      [340, 265],
      [115, 260],
    ],
  };

  it("accumulates < 1e-11 mm Procrustes residual across 1,000 sequential random drags & rotations", () => {
    let state: EditorPlacementState = {
      instanceId: "inst_1",
      set_id: 1,
      piece_id: asymmetricConcave.id,
      pose: { cx: 450, cy: 320, thetaRad: 0 },
      locked: false,
    };

    const origArea = signedArea2D(asymmetricConcave.vertices);
    let seed = 1234567;
    const nextRand = () => {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      return seed / 0xffffffff;
    };

    for (let step = 0; step < 1000; step++) {
      const dx = (nextRand() - 0.5) * 40;
      const dy = (nextRand() - 0.5) * 40;
      const dTheta = (nextRand() - 0.5) * Math.PI * 2;
      state = {
        ...state,
        pose: {
          cx: state.pose!.cx + dx,
          cy: state.pose!.cy + dy,
          thetaRad: normalizeAngleRad(state.pose!.thetaRad + dTheta),
        },
        rawOverride: undefined,
      };
    }

    const finalPlacement = applyRigidPose(asymmetricConcave, state);
    if (!finalPlacement.vertices) throw new Error("expected polygon placement");

    const residual = procrustesResidual(asymmetricConcave.vertices, finalPlacement.vertices);
    expect(residual).toBeLessThan(1e-11);
    // CCW winding (det = +1) preserved strictly
    expect(signedArea2D(finalPlacement.vertices)).toBeCloseTo(origArea, 6);
  });

  it("rotates around vertex centroid without translating centroid and matches CCW angle parity", () => {
    const cx = 600;
    const cy = 400;
    const pl90 = applyRigidPose(asymmetricConcave, {
      instanceId: "inst_rot",
      set_id: 1,
      piece_id: asymmetricConcave.id,
      pose: { cx, cy, thetaRad: Math.PI / 2 },
      locked: false,
    });
    if (!pl90.vertices) throw new Error("expected polygon");

    const cAfter = vertexCentroid(pl90.vertices);
    expect(cAfter[0]).toBeCloseTo(cx, 10);
    expect(cAfter[1]).toBeCloseTo(cy, 10);

    const extracted = extractRigidPose(asymmetricConcave, pl90);
    expect(extracted).not.toBeNull();
    expect(extracted!.cx).toBeCloseTo(cx, 10);
    expect(extracted!.cy).toBeCloseTo(cy, 10);
    expect(extracted!.thetaRad).toBeCloseTo(Math.PI / 2, 10);
  });

  it("handles large fabric roll coordinates (L = 12,000 mm) without 2^53 float overflow", () => {
    const largeX = 11999.123456789012;
    const rounded = round12(largeX);
    expect(Math.abs(rounded - largeX)).toBeLessThan(1e-11);
    expect(round12(12000.125)).toBe(12000.125);

    const json = formatPlacementsJson12({
      placements: [
        {
          set_id: 1,
          piece_id: "C1",
          center: [largeX, -0.0],
        },
      ],
    });
    expect(json).toMatch(/11999\.1234567890\d{2}/);
    expect(json).toContain("0.000000000000");
    expect(json).not.toContain("-0.000000000000");
    const parsed = JSON.parse(json) as { placements: Array<{ center: [number, number] }> };
    expect(Math.abs(parsed.placements[0].center[0] - largeX)).toBeLessThan(1e-11);
  });

  it("handles Circle pieces cleanly and returns pose=null for malformed external placements", () => {
    const circleDef: CirclePieceDef = { id: "BADGE", quantity: 1, radius: 45 };
    const circleState: EditorPlacementState = {
      instanceId: "c1",
      set_id: 1,
      piece_id: "BADGE",
      pose: { cx: 150.25, cy: 200.75, thetaRad: 1.23 },
      locked: false,
    };
    const pl = applyRigidPose(circleDef, circleState);
    expect(pl.center).toEqual([150.25, 200.75]);
    const extracted = extractRigidPose(circleDef, pl);
    expect(extracted).toEqual({ cx: 150.25, cy: 200.75, thetaRad: 0 });

    // Malformed external polygon with wrong vertex count -> pose: null
    const malformed = extractRigidPose(asymmetricConcave, {
      set_id: 1,
      piece_id: asymmetricConcave.id,
      vertices: [
        [0, 0],
        [10, 0],
        [10, 10],
      ],
    });
    expect(malformed).toBeNull();
  });
});

describe("rigid pose orientation guard", () => {
  const triangle: PolygonPieceDef = {
    id: "TRI",
    quantity: 1,
    vertices: [
      [0, 0],
      [100, 0],
      [20, 60],
    ],
  };

  it("rejects a mirror-reflected (clockwise) placement instead of recovering a pose", () => {
    const mirrored: Point2D[] = triangle.vertices.map(([x, y]) => [500 - x, 200 + y]);
    expect(signedArea2D(mirrored)).toBeLessThan(0);
    expect(
      extractRigidPose(triangle, { set_id: 1, piece_id: "TRI", vertices: mirrored })
    ).toBeNull();
  });

  it("rejects a degenerate zero-area placement", () => {
    expect(
      extractRigidPose(triangle, {
        set_id: 1,
        piece_id: "TRI",
        vertices: [
          [0, 0],
          [10, 0],
          [20, 0],
        ],
      })
    ).toBeNull();
  });

  it("still recovers a pure translation of a CCW piece", () => {
    const moved: Point2D[] = triangle.vertices.map(([x, y]) => [x + 300, y + 40]);
    const pose = extractRigidPose(triangle, { set_id: 1, piece_id: "TRI", vertices: moved });
    expect(pose).not.toBeNull();
    expect(pose!.thetaRad).toBeCloseTo(0, 12);
  });
});

describe("locked placement matching compares every vertex", () => {
  const rect: PolygonPieceDef = {
    id: "RECT",
    quantity: 1,
    vertices: [
      [0, 0],
      [100, 0],
      [100, 40],
      [0, 40],
    ],
  };
  const input: InputSpec = { L: 1000, W: 500, pieces: [rect] };
  const locked = {
    set_id: 1,
    piece_id: "RECT",
    vertices: [
      [10, 10],
      [110, 10],
      [110, 50],
      [10, 50],
    ] as Point2D[],
  };

  it("marks an exact solver echo of a locked target as locked", () => {
    const states = buildEditorStatesFromOutput(input, { placements: [locked] }, [locked]);
    expect(states[0].locked).toBe(true);
  });

  it("does not lock a placement that only shares the first vertex with the target", () => {
    // Same first vertex, rotated 180° about it: a different placement entirely.
    const rotated = {
      set_id: 1,
      piece_id: "RECT",
      vertices: [
        [10, 10],
        [-90, 10],
        [-90, -30],
        [10, -30],
      ] as Point2D[],
    };
    const states = buildEditorStatesFromOutput(input, { placements: [rotated] }, [locked]);
    expect(states[0].locked).toBe(false);
  });
});

describe("new complete set staging", () => {
  it("keeps an asymmetric piece fully on the sheet despite its centroid offset", () => {
    // Vertex centroid sits far from the bounding-box centre (heavy cluster near x = 0).
    const wedge: PolygonPieceDef = {
      id: "WEDGE",
      quantity: 3,
      vertices: [
        [0, 0],
        [5, 0],
        [10, 0],
        [600, 0],
        [10, 180],
        [5, 180],
        [0, 180],
      ],
    };
    const input: InputSpec = { L: 900, W: 250, pieces: [wedge] };
    const added = createNewCompleteSet(input, []);
    expect(added).toHaveLength(3);
    const out = editorStatesToOutput(input, added);
    for (const pl of out.placements) {
      if (!pl.vertices) throw new Error("expected polygon placement");
      for (const [x, y] of pl.vertices) {
        expect(x).toBeGreaterThanOrEqual(0);
        expect(x).toBeLessThanOrEqual(input.L);
        expect(y).toBeGreaterThanOrEqual(0);
        expect(y).toBeLessThanOrEqual(input.W);
      }
    }
  });

  it("assigns the next set id after the current maximum", () => {
    const circle: CirclePieceDef = { id: "C", quantity: 1, radius: 20 };
    const input: InputSpec = { L: 400, W: 200, pieces: [circle] };
    const existing: EditorPlacementState[] = [
      { instanceId: "a", set_id: 4, piece_id: "C", pose: { cx: 50, cy: 50, thetaRad: 0 }, locked: false },
    ];
    expect(createNewCompleteSet(input, existing)[0].set_id).toBe(5);
  });
});

describe("contiguous set_id renumbering", () => {
  it("maps positive ids to 1..n in order and leaves non-positive ids untouched", () => {
    const items = [7, 3, 3, 0, -2, 12, 7].map((set_id, i) => ({ set_id, tag: i }));
    const out = renumberSetIdsContiguous(items);
    expect(out.map((s) => s.set_id)).toEqual([2, 1, 1, 0, -2, 3, 2]);
    expect(out.map((s) => s.tag)).toEqual([0, 1, 2, 3, 4, 5, 6]);
  });

  it("returns the original array when ids are already contiguous", () => {
    const items = [1, 2, 2, 3].map((set_id) => ({ set_id }));
    expect(renumberSetIdsContiguous(items)).toBe(items);
  });
});

describe("uploaded input.json validation", () => {
  const valid = {
    L: 2000,
    W: 800,
    pieces: [
      {
        id: "P",
        quantity: 2,
        vertices: [
          [0, 0],
          [100, 0],
          [0, 100],
        ],
        allowed_angles_deg: [
          [357, 3],
          [-3, 3],
          [90, 90],
        ],
      },
      { id: "C", quantity: 1, radius: 30 },
    ],
    forbidden_zones: [
      {
        vertices: [
          [500, 100],
          [550, 100],
          [550, 150],
        ],
      },
      { center: [900, 400], radius: 25 },
    ],
    extra: "ignored",
  };
  const clone = () => JSON.parse(JSON.stringify(valid)) as Record<string, unknown> & typeof valid;

  it("accepts a well-formed spec with wrap-around angle windows and both zone forms", () => {
    const spec = validateUploadedInputSpec(clone());
    expect(spec.pieces).toHaveLength(2);
    expect(spec.forbidden_zones).toHaveLength(2);
    expect(spec.pieces[0].allowed_angles_deg).toEqual([
      [357, 3],
      [-3, 3],
      [90, 90],
    ]);
    expect("extra" in spec).toBe(false);
  });

  it("rejects malformed vertex tuples", () => {
    const three = clone();
    (three.pieces[0].vertices as unknown[])[1] = [100, 0, 5];
    expect(() => validateUploadedInputSpec(three)).toThrow(/pieces\[0\]\.vertices\[1\]/);
    const text = clone();
    (text.pieces[0].vertices as unknown[])[2] = ["0", 100];
    expect(() => validateUploadedInputSpec(text)).toThrow(/finite number/);
    const nan = clone();
    (nan.pieces[0].vertices as unknown[])[0] = [null, 0];
    expect(() => validateUploadedInputSpec(nan)).toThrow();
  });

  it("rejects non-integer, non-positive, and over-limit quantities", () => {
    for (const q of [0, -1, 1.5, "2", 41]) {
      const bad = clone();
      (bad.pieces[1] as Record<string, unknown>).quantity = q;
      expect(() => validateUploadedInputSpec(bad)).toThrow(/quantity/);
    }
    const total = clone();
    total.pieces[0].quantity = 39;
    total.pieces[1].quantity = 2;
    expect(() => validateUploadedInputSpec(total)).toThrow(/total quantity/);
  });

  it("rejects malformed forbidden_zones", () => {
    const both = clone();
    (both.forbidden_zones[0] as Record<string, unknown>).radius = 5;
    expect(() => validateUploadedInputSpec(both)).toThrow(/exactly one/);
    const zeroR = clone();
    (zeroR.forbidden_zones[1] as Record<string, unknown>).radius = 0;
    expect(() => validateUploadedInputSpec(zeroR)).toThrow(/radius/);
    const badCenter = clone();
    (badCenter.forbidden_zones[1] as Record<string, unknown>).center = [1, 2, 3];
    expect(() => validateUploadedInputSpec(badCenter)).toThrow(/center/);
    const tooMany = clone();
    tooMany.forbidden_zones = Array.from({ length: 65 }, () => ({ center: [1, 1], radius: 1 })) as never;
    expect(() => validateUploadedInputSpec(tooMany)).toThrow(/forbidden_zones/);
    const notArray = clone();
    (notArray as Record<string, unknown>).forbidden_zones = { center: [1, 1], radius: 1 };
    expect(() => validateUploadedInputSpec(notArray)).toThrow(/array/);
  });

  it("rejects out-of-range or malformed allowed_angles_deg windows", () => {
    const range = clone();
    range.pieces[0].allowed_angles_deg = [[0, 721]];
    expect(() => validateUploadedInputSpec(range)).toThrow(/allowed_angles_deg/);
    const span = clone();
    span.pieces[0].allowed_angles_deg = [[-360, 720]];
    expect(() => validateUploadedInputSpec(span)).toThrow(/span/);
    const empty = clone();
    empty.pieces[0].allowed_angles_deg = [];
    expect(() => validateUploadedInputSpec(empty)).toThrow(/1\.\.=16/);
    const many = clone();
    many.pieces[0].allowed_angles_deg = Array.from({ length: 17 }, () => [0, 10] as [number, number]);
    expect(() => validateUploadedInputSpec(many)).toThrow(/1\.\.=16/);
  });

  it("rejects pieces that are both or neither polygon and circle, and duplicate ids", () => {
    const both = clone();
    (both.pieces[1] as Record<string, unknown>).vertices = [
      [0, 0],
      [1, 0],
      [0, 1],
    ];
    expect(() => validateUploadedInputSpec(both)).toThrow(/exactly one/);
    const dup = clone();
    dup.pieces[1].id = "P";
    expect(() => validateUploadedInputSpec(dup)).toThrow(/duplicate/);
    expect(() => validateUploadedInputSpec(null)).toThrow(/object/);
    expect(() => validateUploadedInputSpec({ L: 10, W: 10, pieces: [] })).toThrow(/pieces/);
  });

  it("caps uploads at 10 MB before reading", () => {
    expect(() => assertUploadSize({ size: MAX_UPLOAD_BYTES, name: "ok.json" })).not.toThrow();
    expect(() => assertUploadSize({ size: MAX_UPLOAD_BYTES + 1, name: "big.json" })).toThrow(/10 MB/);
  });
});

describe("uploaded placements.json validation", () => {
  it("passes non-positive set ids through for the checker to flag", () => {
    const out = validateUploadedOutputSpec({
      placements: [
        { set_id: 0, piece_id: "C", center: [1, 2] },
        {
          set_id: -3,
          piece_id: "P",
          vertices: [
            [0, 0],
            [1, 0],
            [0, 1],
          ],
        },
      ],
    });
    expect(out.placements.map((p) => p.set_id)).toEqual([0, -3]);
  });

  it("rejects ambiguous or malformed placements", () => {
    expect(() =>
      validateUploadedOutputSpec({
        placements: [{ set_id: 1, piece_id: "C", center: [1, 2], vertices: [[0, 0]] }],
      })
    ).toThrow(/exactly one/);
    expect(() =>
      validateUploadedOutputSpec({ placements: [{ set_id: 1.5, piece_id: "C", center: [1, 2] }] })
    ).toThrow(/integer/);
    expect(() =>
      validateUploadedOutputSpec({ placements: [{ set_id: 1, piece_id: "C", center: [1, "2"] }] })
    ).toThrow(/finite/);
    expect(() => validateUploadedOutputSpec({ placements: "nope" })).toThrow(/array/);
  });
});

describe("uploaded bench summary validation", () => {
  const record = {
    file_name: "set_000001.json",
    piece_types: 3,
    pieces_per_set: 7,
    max_vertices: 12,
    set_area_mm2: 1234.5,
    n_max: 10,
    complete_sets: 8,
    wasted_area_mm2: 500.25,
    utilization_pct: 71.2,
    elapsed_ms: 240,
    valid: true,
  };
  const summary = {
    files_evaluated: 1,
    valid_count: 1,
    invalid_count: 0,
    total_sets: 8,
    mean_sets: 8,
    mean_utilization_pct: 71.2,
    median_utilization_pct: 71.2,
    mean_wasted_area_mm2: 500.25,
    p50_ms: 240,
    p95_ms: 240,
    max_ms: 240,
    seed: 42,
    timeout_ms: 250,
    records: [record],
    job_id: 7,
  };

  it("accepts a well-formed summary including an optional job id", () => {
    const parsed = validateUploadedBenchSummary(JSON.parse(JSON.stringify(summary)));
    expect(parsed.records).toHaveLength(1);
    expect(parsed.job_id).toBe(7);
  });

  it("rejects records whose fields would crash numeric formatting", () => {
    const badUtil = { ...summary, records: [{ ...record, utilization_pct: "71.2" }] };
    expect(() => validateUploadedBenchSummary(badUtil)).toThrow(/utilization_pct/);
    const badValid = { ...summary, records: [{ ...record, valid: "yes" }] };
    expect(() => validateUploadedBenchSummary(badValid)).toThrow(/valid/);
    const badName = { ...summary, records: [{ ...record, file_name: 12 }] };
    expect(() => validateUploadedBenchSummary(badName)).toThrow(/file_name/);
    const missingMean = { ...summary } as Record<string, unknown>;
    delete missingMean.mean_utilization_pct;
    expect(() => validateUploadedBenchSummary(missingMean)).toThrow(/mean_utilization_pct/);
    expect(() => validateUploadedBenchSummary({ ...summary, job_id: -1 })).toThrow(/job_id/);
    expect(() => validateUploadedBenchSummary({ ...summary, records: null })).toThrow(/records/);
  });
});
