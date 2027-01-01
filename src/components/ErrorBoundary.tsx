import { Component, type ErrorInfo, type ReactNode } from "react";
import { AlertTriangle, Check, RotateCcw } from "lucide-react";

interface Props {
  children: ReactNode;
}

interface State {
  error: Error | null;
  copied: boolean;
}

/**
 * Last line of defence for the renderer: a component crash shows a calm,
 * useful panel with the error and a reload button instead of a blank window.
 * Machines, disks and settings are untouched by a UI error.
 */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null, copied: false };

  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("AnyOS interface error", error, info);
  }

  private details(): string {
    const err = this.state.error;
    return err ? `${err.name}: ${err.message}\n${err.stack ?? ""}`.trim() : "Unknown error";
  }

  private copy = () => {
    const text = this.details();
    const clipboard = navigator.clipboard;
    if (!clipboard) return;
    clipboard
      .writeText(text)
      .then(() => this.setState({ copied: true }))
      .catch(() => {
        /* copying is a convenience; the details are visible on screen */
      });
  };

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div
        style={{
          height: "100vh",
          display: "grid",
          placeItems: "center",
          padding: 24,
        }}
      >
        <div
          className="card fade-in"
          role="alert"
          style={{ maxWidth: 580, padding: 28, textAlign: "center" }}
        >
          <div
            style={{
              width: 52,
              height: 52,
              margin: "0 auto 14px",
              borderRadius: 16,
              display: "grid",
              placeItems: "center",
              color: "var(--amber)",
              background: "rgba(251,191,36,0.1)",
              border: "1px solid rgba(251,191,36,0.28)",
            }}
          >
            <AlertTriangle size={24} />
          </div>
          <h2 style={{ fontSize: 19, fontWeight: 620, letterSpacing: "-0.02em" }}>
            This window hit an unexpected error
          </h2>
          <p style={{ marginTop: 8, color: "var(--text-2)", fontSize: 13, lineHeight: 1.6 }}>
            Your machines, shared folders and settings are safe. Reload the window to try again;
            if it keeps happening, the details below can help track it down.
          </p>
          <pre
            style={{
              marginTop: 16,
              padding: 12,
              borderRadius: 12,
              background: "var(--surface)",
              border: "1px solid var(--border)",
              color: "var(--text-2)",
              fontSize: 11.5,
              textAlign: "left",
              whiteSpace: "pre-wrap",
              overflowWrap: "anywhere",
              maxHeight: 150,
              overflowY: "auto",
              userSelect: "text",
            }}
          >
            {this.details()}
          </pre>
          <div style={{ marginTop: 18, display: "flex", justifyContent: "center", gap: 9 }}>
            <button className="btn primary" onClick={() => window.location.reload()}>
              <RotateCcw size={14} /> Reload AnyOS
            </button>
            <button className="btn" onClick={this.copy}>
              {this.state.copied ? <Check size={14} /> : null}
              {this.state.copied ? "Copied" : "Copy error details"}
            </button>
          </div>
        </div>
      </div>
    );
  }
}
