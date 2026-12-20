import { Component, Fragment, type ErrorInfo, type ReactNode } from "react";

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  error: Error | null;
  /** Bumped to remount the subtree with fresh state after a crash. */
  sessionKey: number;
}

/**
 * Top-level render-crash guard. Shows a recovery banner instead of a blank page and lets the
 * user restart the Studio session (remounting the app with fresh state) without a reload.
 */
export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = { error: null, sessionKey: 0 };

  static getDerivedStateFromError(error: Error): Partial<ErrorBoundaryState> {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error("Garment Nesting Studio crashed while rendering", error, info.componentStack);
  }

  private resetSession = (): void => {
    this.setState((s) => ({ error: null, sessionKey: s.sessionKey + 1 }));
  };

  render(): ReactNode {
    const { error, sessionKey } = this.state;
    if (error) {
      return (
        <div className="flex h-screen items-center justify-center bg-slate-950 p-6 text-slate-100">
          <div
            role="alert"
            className="w-full max-w-lg space-y-3 rounded-lg border border-rose-500/60 bg-rose-950/60 p-5"
          >
            <h1 className="text-sm font-semibold text-rose-200">The Studio hit an unexpected error</h1>
            <p className="text-xs leading-relaxed text-rose-100/90">
              The current session could not be rendered. Exported files are unaffected. Reset the
              session to start again from the sample fixture.
            </p>
            <pre className="max-h-40 overflow-auto whitespace-pre-wrap rounded bg-slate-950/80 p-2 font-mono-num text-[11px] text-rose-200/90">
              {error.message}
            </pre>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={this.resetSession}
                className="rounded-md bg-cyan-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-cyan-400"
              >
                Reset session
              </button>
              <button
                type="button"
                onClick={() => window.location.reload()}
                className="rounded-md border border-slate-600 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700"
              >
                Reload page
              </button>
            </div>
          </div>
        </div>
      );
    }
    return <Fragment key={sessionKey}>{this.props.children}</Fragment>;
  }
}
