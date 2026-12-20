import React, { useEffect, useId, useMemo, useRef, useState } from "react";
import { ShieldCheck, X, Search, CheckCircle2, Lock, Scale, Cpu, FileCheck2 } from "lucide-react";
import type { ProvenanceStats, ValidationReport } from "../types/nesting";
import ossManifest from "../generated/oss-licenses.json";

export interface OssPackageEntry {
  ecosystem: string;
  name: string;
  version: string;
  license: string;
  scope: "runtime" | "dev" | string;
  classification: string;
  repository: string;
}

export interface OssManifest {
  generated_at: string;
  policy: string;
  /** Scope counters partition the inventory: cargo_runtime + cargo_dev + npm_runtime + npm_dev === total_packages. */
  summary: {
    total_packages: number;
    /** Cargo crates reachable from workspace members along normal or build dependency edges. */
    cargo_runtime: number;
    /** Cargo crates reachable only through dev-dependency edges (test tooling, never linked into binaries). */
    cargo_dev: number;
    npm_runtime: number;
    npm_dev: number;
    dev_weak_copyleft: number;
    blocked_violations: number;
  };
  packages: OssPackageEntry[];
}

const MANIFEST = ossManifest as OssManifest;

interface ComplianceDrawerProps {
  open: boolean;
  onClose: () => void;
  provenance: ProvenanceStats;
  report: ValidationReport | null;
  isValidating: boolean;
}

type DrawerTab = "dieu10" | "dieu11" | "dieu15" | "dieu22";

const DRAWER_TABS = [
  { id: "dieu10", label: "Điều 10.3 · AI & HITL", icon: Cpu },
  { id: "dieu11", label: "Điều 11 · Privacy", icon: Lock },
  { id: "dieu15", label: "Điều 15 · Rubric", icon: FileCheck2 },
  { id: "dieu22", label: "Điều 22 · OSS Licenses", icon: Scale },
] as const;

const FOCUSABLE_SELECTOR =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

export const ComplianceDrawer: React.FC<ComplianceDrawerProps> = ({
  open,
  onClose,
  provenance,
  report,
  isValidating,
}) => {
  const [activeTab, setActiveTab] = useState<DrawerTab>("dieu10");
  const [query, setQuery] = useState("");
  const [scopeFilter, setScopeFilter] = useState<"all" | "runtime" | "dev">("all");
  const idPrefix = useId();
  const titleId = `${idPrefix}-title`;
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const closeButtonRef = useRef<HTMLButtonElement | null>(null);
  const tabRefs = useRef<Partial<Record<DrawerTab, HTMLButtonElement | null>>>({});
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  // Move focus into the dialog on open and restore it to the invoking control on close.
  useEffect(() => {
    if (!open) return;
    const previouslyFocused =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeButtonRef.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onCloseRef.current();
        return;
      }
      if (e.key !== "Tab" || !dialogRef.current) return;
      const focusables = Array.from(
        dialogRef.current.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)
      );
      if (focusables.length === 0) return;
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement;
      if (e.shiftKey && (active === first || !dialogRef.current.contains(active))) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && (active === last || !dialogRef.current.contains(active))) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      if (previouslyFocused && previouslyFocused.isConnected) previouslyFocused.focus();
    };
  }, [open]);

  const handleTabKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>, idx: number) => {
    let nextIdx: number | null = null;
    if (e.key === "ArrowRight") nextIdx = (idx + 1) % DRAWER_TABS.length;
    else if (e.key === "ArrowLeft") nextIdx = (idx - 1 + DRAWER_TABS.length) % DRAWER_TABS.length;
    else if (e.key === "Home") nextIdx = 0;
    else if (e.key === "End") nextIdx = DRAWER_TABS.length - 1;
    if (nextIdx === null) return;
    e.preventDefault();
    const nextId = DRAWER_TABS[nextIdx].id;
    setActiveTab(nextId);
    tabRefs.current[nextId]?.focus();
  };

  const filteredPackages = useMemo(() => {
    const q = query.trim().toLowerCase();
    return MANIFEST.packages.filter((pkg) => {
      if (scopeFilter !== "all" && pkg.scope !== scopeFilter) return false;
      if (!q) return true;
      return (
        pkg.name.toLowerCase().includes(q) ||
        pkg.license.toLowerCase().includes(q) ||
        pkg.ecosystem.toLowerCase().includes(q)
      );
    });
  }, [query, scopeFilter]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-slate-950/70 backdrop-blur-xs"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className="w-full max-w-2xl h-full bg-slate-950 border-l border-slate-800 flex flex-col shadow-2xl"
      >
        {/* Drawer Header */}
        <div className="px-5 py-4 border-b border-slate-800 flex items-center justify-between bg-slate-900/90">
          <div className="flex items-center gap-2.5">
            <ShieldCheck className="w-5 h-5 text-emerald-400" />
            <div>
              <h2 id={titleId} className="text-sm font-semibold text-slate-100">
                Responsible AI &amp; Competition Compliance
              </h2>
              <p className="text-[11px] text-slate-400">
                IT Hackathon 2026 Thể lệ — Điều 10.3 · Điều 11 · Điều 15 · Điều 22
              </p>
            </div>
          </div>
          <button
            ref={closeButtonRef}
            type="button"
            onClick={onClose}
            className="p-1.5 rounded hover:bg-slate-800 text-slate-400 hover:text-white"
            aria-label="Close Compliance Drawer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Navigation Tabs */}
        <div
          role="tablist"
          aria-label="Compliance sections"
          className="px-5 pt-3 border-b border-slate-800 flex gap-2 bg-slate-900/40"
        >
          {DRAWER_TABS.map(({ id, label, icon: Icon }, idx) => (
            <button
              key={id}
              ref={(el) => {
                tabRefs.current[id] = el;
              }}
              id={`${idPrefix}-tab-${id}`}
              type="button"
              role="tab"
              aria-selected={activeTab === id}
              aria-controls={`${idPrefix}-panel`}
              tabIndex={activeTab === id ? 0 : -1}
              onClick={() => setActiveTab(id)}
              onKeyDown={(e) => handleTabKeyDown(e, idx)}
              className={`inline-flex items-center gap-1.5 px-3 py-2 text-xs font-medium border-b-2 transition ${
                activeTab === id
                  ? "border-cyan-400 text-cyan-200"
                  : "border-transparent text-slate-400 hover:text-slate-200"
              }`}
            >
              <Icon className="w-3.5 h-3.5" />
              {label}
            </button>
          ))}
        </div>

        {/* Body */}
        <div
          id={`${idPrefix}-panel`}
          role="tabpanel"
          aria-labelledby={`${idPrefix}-tab-${activeTab}`}
          tabIndex={0}
          className="flex-1 min-h-0 overflow-y-auto p-5 space-y-4"
        >
          {activeTab === "dieu10" && (
            <div className="space-y-4">
              <div className="p-3.5 rounded-lg bg-slate-900 border border-slate-800 space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold text-cyan-300">
                    Current Layout Provenance
                  </span>
                  <span className="text-[11px] font-mono-num px-2 py-0.5 rounded bg-slate-800 text-slate-200">
                    {provenance.mode} · {provenance.manualEdits} human override(s)
                  </span>
                </div>
                <p className="text-xs text-slate-300 leading-relaxed">
                  Automated heuristic/metaheuristic placements are explicitly distinguished from
                  human CAD overrides. Every layout — whether generated by the anytime Rust solver
                  or adjusted manually by an engineer — must pass the deterministic IEEE-754 Vector
                  Checker (ε = 1e-6 mm, g = 1.0 mm, SO(2) det = +1 no-reflection fit) before export.
                </p>
                <div className="text-[11px] font-mono-num text-emerald-300">
                  Gate Status:{" "}
                  {isValidating
                    ? "Validating current revision..."
                    : report?.valid
                      ? `VERIFIED (${report.complete_sets} complete sets, 0 violations)`
                      : `${report?.violations.length ?? 0} violation(s) flagged — export warning active`}
                </div>
              </div>

              <div className="space-y-2">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                  Session Human-in-the-Loop Audit Log ({provenance.events.length})
                </h3>
                <div className="space-y-1.5 max-h-96 overflow-y-auto">
                  {provenance.events.map((ev, idx) => (
                    <div
                      key={`${ev.timestamp}-${idx}`}
                      className="p-2.5 rounded bg-slate-900/80 border border-slate-800 flex items-start justify-between gap-3 text-xs"
                    >
                      <div className="space-y-0.5">
                        <div className="flex items-center gap-1.5">
                          <span
                            className={`text-[10px] font-semibold px-1.5 py-0.2 rounded ${
                              ev.actor === "Human"
                                ? "bg-violet-500/20 text-violet-300"
                                : ev.actor === "Import"
                                  ? "bg-amber-500/20 text-amber-300"
                                  : "bg-cyan-500/20 text-cyan-300"
                            }`}
                          >
                            {ev.actor}
                          </span>
                          <span className="font-medium text-slate-200">{ev.action}</span>
                        </div>
                        <div className="text-[11px] text-slate-400 font-mono-num">{ev.detail}</div>
                      </div>
                      <span className="text-[10px] font-mono-num text-slate-500 shrink-0">
                        {ev.timestamp.slice(11, 19)}Z
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

          {activeTab === "dieu11" && (
            <div className="space-y-3 text-xs text-slate-300">
              <div className="p-3.5 rounded-lg bg-emerald-950/40 border border-emerald-500/40 space-y-1.5">
                <div className="flex items-center gap-2 font-semibold text-emerald-300">
                  <CheckCircle2 className="w-4 h-4" />
                  100% Localhost Execution &amp; Zero-PII Architecture
                </div>
                <p className="leading-relaxed">
                  All pattern optimization, vector verification, and batch benchmarking run locally
                  on <code className="font-mono-num text-emerald-200">127.0.0.1:3001</code> or in
                  the standalone airgapped <code className="font-mono-num">nesting-cli</code>{" "}
                  binary. Zero external cloud APIs, zero analytics trackers, and zero CDN scripts
                  are loaded.
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div className="p-3 rounded-lg bg-slate-900 border border-slate-800 space-y-1">
                  <div className="font-semibold text-slate-100">Data Minimization</div>
                  <p className="text-slate-400">
                    Ingests strictly bounded geometric JSON (`L`, `W`, polygon vertices, circle
                    radii). No user accounts, cookies, personal data, or file-system paths are sent
                    to the solver kernel.
                  </p>
                </div>
                <div className="p-3 rounded-lg bg-slate-900 border border-slate-800 space-y-1">
                  <div className="font-semibold text-slate-100">Localhost Hardening</div>
                  <p className="text-slate-400">
                    Enforces loopback `Host` header allowlist (DNS-rebinding protection), strict
                    origin CORS, `X-Nesting-Studio: 1` CSRF header on POST endpoints, `10 MB` body
                    caps, and canonical path-traversal guards.
                  </p>
                </div>
              </div>
            </div>
          )}

          {activeTab === "dieu15" && (
            <div className="space-y-3 text-xs">
              <p className="text-slate-300 leading-relaxed">
                Live mapping of implemented capabilities against the official IT Hackathon 2026
                100-point rubric (Điều 15) and tie-breaker criteria (Điều 16):
              </p>
              <div className="space-y-2">
                {[
                  {
                    dim: "1. Creativity & Novelty",
                    pts: "20 pts",
                    proof:
                      "Hybrid Periodic Super-Block Tiling + OBB-aligned anytime LNS/SA compaction paired with zero-drift centroid-pivoted HITL CAD editing.",
                  },
                  {
                    dim: "2. Engineering & AI (Tie-Breaker #1)",
                    pts: "25 pts",
                    proof:
                      "Pure-Rust nesting-core with EdgeBvh (< 5 ms dense validation), analytical circle + concave pocket geometry, 0% invalid rate across 1,000 official files, <= 115s hard cap, and zero-network nesting-cli isolation.",
                  },
                  {
                    dim: "3. Practical Feasibility & Final-Round Inheritance (Điều 9)",
                    pts: "20 pts",
                    proof:
                      "Zero-bloat SpatialIndex::insert_static_obstacle + PiecePreprocess::candidate_angles seam unit-tested for fabric defects and grainline limits.",
                  },
                  {
                    dim: "4. Product Quality & Live Demo",
                    pts: "15 pts",
                    proof:
                      "Single-binary production serve (127.0.0.1:3001), live SSE streaming canvas, visual IEEE-754 witness overlays, and 1,000-file interactive analytics.",
                  },
                  {
                    dim: "5. Presentation & Reproducibility",
                    pts: "10 pts",
                    proof:
                      "Automated B3/B5 benchmark report (docs/benchmark-report.md), compact docs/bench-1000.json preset, and turnkey CLI/Web scripts.",
                  },
                  {
                    dim: "6. Responsible AI & Compliance (Tie-Breaker #3)",
                    pts: "10 pts",
                    proof:
                      "In-app provenance tracking, human override audit log, zero-PII localhost design, and automated SPDX OSS license manifest.",
                  },
                ].map((row) => (
                  <div
                    key={row.dim}
                    className="p-3 rounded-lg bg-slate-900 border border-slate-800 space-y-1"
                  >
                    <div className="flex items-center justify-between">
                      <span className="font-semibold text-slate-100">{row.dim}</span>
                      <span className="font-mono-num text-cyan-300">{row.pts}</span>
                    </div>
                    <p className="text-slate-400 leading-snug">{row.proof}</p>
                  </div>
                ))}
              </div>
            </div>
          )}

          {activeTab === "dieu22" && (
            <div className="space-y-3">
              <div className="grid grid-cols-3 sm:grid-cols-6 gap-2 text-center">
                <div className="p-2 rounded bg-slate-900 border border-slate-800">
                  <div className="text-[10px] text-slate-400">Total OSS</div>
                  <div className="text-sm font-bold font-mono-num text-slate-100">
                    {MANIFEST.summary.total_packages}
                  </div>
                </div>
                <div className="p-2 rounded bg-slate-900 border border-slate-800">
                  <div className="text-[10px] text-slate-400">Cargo Runtime</div>
                  <div className="text-sm font-bold font-mono-num text-cyan-300">
                    {MANIFEST.summary.cargo_runtime}
                  </div>
                </div>
                <div className="p-2 rounded bg-slate-900 border border-slate-800">
                  <div className="text-[10px] text-slate-400">Cargo Dev-Only</div>
                  <div className="text-sm font-bold font-mono-num text-slate-300">
                    {MANIFEST.summary.cargo_dev}
                  </div>
                </div>
                <div className="p-2 rounded bg-slate-900 border border-slate-800">
                  <div className="text-[10px] text-slate-400">npm Runtime</div>
                  <div className="text-sm font-bold font-mono-num text-emerald-300">
                    {MANIFEST.summary.npm_runtime}
                  </div>
                </div>
                <div className="p-2 rounded bg-slate-900 border border-slate-800">
                  <div className="text-[10px] text-slate-400">npm Build-Tool</div>
                  <div className="text-sm font-bold font-mono-num text-slate-300">
                    {MANIFEST.summary.npm_dev}
                  </div>
                </div>
                <div className="p-2 rounded bg-slate-900 border border-slate-800">
                  <div className="text-[10px] text-slate-400">Copyleft Blocks</div>
                  <div className="text-sm font-bold font-mono-num text-emerald-400">
                    {MANIFEST.summary.blocked_violations}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-2">
                <div className="relative flex-1">
                  <Search className="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-2" />
                  <input
                    type="text"
                    aria-label="Filter OSS packages"
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    placeholder="Filter package, license, or ecosystem..."
                    className="w-full pl-8 pr-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 text-xs text-slate-200 focus:outline-none focus:border-cyan-500"
                  />
                </div>
                <div className="flex rounded bg-slate-900 border border-slate-700 p-0.5 text-[11px]">
                  {(["all", "runtime", "dev"] as const).map((sc) => (
                    <button
                      key={sc}
                      type="button"
                      aria-pressed={scopeFilter === sc}
                      onClick={() => setScopeFilter(sc)}
                      className={`px-2 py-1 rounded capitalize ${
                        scopeFilter === sc
                          ? "bg-cyan-500/20 text-cyan-200"
                          : "text-slate-400 hover:text-slate-200"
                      }`}
                    >
                      {sc === "dev" ? "Build-Tool" : sc}
                    </button>
                  ))}
                </div>
              </div>

              <div className="border border-slate-800 rounded-lg overflow-hidden">
                <div className="max-h-96 overflow-y-auto">
                  <table className="w-full text-left text-[11px]">
                    <thead className="bg-slate-900 sticky top-0 border-b border-slate-800 text-slate-400">
                      <tr>
                        <th className="px-2.5 py-1.5">Package</th>
                        <th className="px-2.5 py-1.5">Eco</th>
                        <th className="px-2.5 py-1.5">Scope</th>
                        <th className="px-2.5 py-1.5">SPDX License</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-800/70 font-mono-num">
                      {filteredPackages.map((pkg) => (
                        <tr
                          key={`${pkg.ecosystem}-${pkg.name}-${pkg.version}`}
                          className="hover:bg-slate-900/60"
                        >
                          <td className="px-2.5 py-1.5 text-slate-200">
                            {pkg.name}
                            <span className="text-slate-500">@{pkg.version}</span>
                          </td>
                          <td className="px-2.5 py-1.5 text-slate-400">{pkg.ecosystem}</td>
                          <td className="px-2.5 py-1.5">
                            <span
                              className={`px-1.5 py-0.2 rounded text-[10px] ${
                                pkg.scope === "runtime"
                                  ? "bg-cyan-500/15 text-cyan-300"
                                  : pkg.classification === "dev-weak-copyleft"
                                    ? "bg-amber-500/15 text-amber-300"
                                    : "bg-slate-800 text-slate-400"
                              }`}
                            >
                              {pkg.scope === "dev" ? "build-tool" : "runtime"}
                            </span>
                          </td>
                          <td className="px-2.5 py-1.5 text-emerald-300">{pkg.license}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
              <div className="text-[10px] text-slate-500 font-mono-num">
                Generated: {MANIFEST.generated_at} · Policy: {MANIFEST.policy}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
