# `--ultra` Verifier Ranking Report — Kongming Autonomous Audit

> **Model-Tier Note**: On this runtime all five parallel `ultra-planner-ro` candidates and the `ultra-kongming-ro` verifier inherited the active session's strongest model (`Gemini Carbon (High)`), so this run is **same-tier best-of-5** (independent parallel samples + blind rubric selection), not asymmetric cross-tier verification.

## De-Anonymization Mapping (Controller Private Key)

| Anonymized Label | Original Candidate | Conversation ID | Total Score (/120) | Rank |
|------------------|--------------------|-----------------|-------------------:|:----:|
| **Candidate A** | **Candidate #1 (WINNER)** | `3880a902-8277-479c-8de3-7b5e949e7269` | **106 / 120** | **1** |
| **Candidate B** | Candidate #2 | `fb2ff3b1-71d4-4628-960d-5ae947de2917` | 104 / 120 | 2 |
| **Candidate D** | Candidate #3 | `b7fda09f-25ff-4cbc-a785-27d1765e217b` | 102 / 120 | 3 |
| **Candidate E** | Candidate #5 | `2691baf8-5601-44e6-93eb-f638f06508fa` | 97 / 120 | 4 |
| **Candidate C** | Candidate #4 | `6cfebac4-ae72-4a9e-827f-7cfe692f8f34` | 96 / 120 | 5 |

---

## 1. Hard Constraint Audit (`HC1..HC3`)

| Candidate | Original | HC1: Full Confirmed Scope, Zero Bloat | HC2: Official `02 - Đề thi` Mathematical & Anti-Cheat Fidelity | HC3: `ak-plan` Canonical Structural Invariants | Gate Status |
|-----------|----------|:-------------------------------------:|:--------------------------------------------------------------:|:----------------------------------------------:|:-----------:|
| Candidate A | #1 | PASS | PASS | PASS | ELIGIBLE |
| Candidate B | #2 | PASS | PASS | PASS | ELIGIBLE |
| Candidate C | #4 | PASS | PASS | PASS | ELIGIBLE |
| Candidate D | #3 | PASS | PASS | PASS | ELIGIBLE |
| Candidate E | #5 | PASS | PASS | PASS | ELIGIBLE |

---

## 2. Rubric Scorecard (`1–20` per Criterion, Max `120`)

| Candidate (Orig) | C1: Exact Geometry & Checker | C2: Rust Nesting Solver Quality | C3: Vertical Phasing & Win11 Reliability | C4: CAD UX, Streaming & HITL Editor | C5: Final Round Seam & `03 - Thể lệ` | C6: Verification Rigor & Maintainability | **Total (/120)** |
|------------------|:----------------------------:|:-------------------------------:|:----------------------------------------:|:-----------------------------------:|:------------------------------------:|:----------------------------------------:|:----------------:|
| **Candidate A (#1)** | 16 | 17 | **18** | **18** | **19** | **18** | **106 / 120** |
| Candidate B (#2) | 17 | **18** | 16 | 17 | **19** | 17 | 104 / 120 |
| Candidate D (#3) | **19** | 16 | 17 | 16 | 17 | 17 | 102 / 120 |
| Candidate E (#5) | **19** | 13 | 15 | 15 | **19** | 16 | 97 / 120 |
| Candidate C (#4) | 18 | 14 | 14 | **18** | 17 | 15 | 96 / 120 |

---

## 3. Winner Decision & Deciding Rationale

- **Selected Winner**: **Candidate A (Original Candidate #1)** — materialized unchanged into `plan.md` and `phase-01..06-*.md` per `ultra-verifier-mode.md` asymmetric finalizer rules (no blending).
- **Confidence Note**: `margin=low` (`+2` points over Candidate B / #2) and `unanimous=no` (Candidate B edged `C2` via 1D capsule-scanline intervals; Candidates D/E led `C1`).
- **Deciding Strengths of Candidate #1**:
  1. **Tightest Deadline-First Critical Path (`16h`, `C3: 18/20`, `C6: 18/20`)**: Valid standalone CLI solver at Phase 1 (`3h`), upgraded anytime multi-set engine at Phase 2 (`6.5h`), full streaming Web CAD Studio at Phase 3 (`9.5h`), pinned `axum = "0.7"` matching `:name` routes, zero-port in-process `tower::ServiceExt::oneshot` server tests, `pnpm 10.33.2` license-keyed map parser, and full `1,000`-file official corpus verification gate in Phase 6.
  2. **Race-Free Single-Request `POST /api/solve` SSE & Precision CAD UX (`C4: 18/20`)**: Uses `fetch()` `ReadableStream` SSE parsing (eliminating two-request `POST -> EventSource` fast-exit races), pure `y_svg = W - y_math` projection + `SVGSVGElement.getScreenCTM().inverse()` hit-testing, preservation of raw external coordinates on JSON import so external `RigidFitError`s are never masked, and offline `bench.json` loading in `BenchmarkView.tsx`.
  3. **Known Improvement Opportunities Handed to Post-Materialization Red-Team Gate**: Input non-self-intersection edge check, algebraic `(C/R, S/R)` vs `atan2` in `SO(2)` rigid-fit, explicit `Start-Process / finally { Stop-Process }` live smoke script in Phase 6 Verification, and optional high-`n` / client-checker enhancements.

---

## 4. Verifier Receipt

```text
ultra: picked=1/5 margin=low unanimous=no rejected_all=no
```
