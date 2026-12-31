import { RotateCcw } from 'lucide-react';
import { Component, type ErrorInfo, type ReactNode } from 'react';

interface Props {
  /** What is in here, as people know it: "Dashboard". */
  what: string;
  children: ReactNode;
}

/**
 * Keeps a fault in one place. Without it, React takes everything off the
 * screen when anything on it fails: one bad value in one tile, and the whole
 * window is empty, with its close button gone, too.
 */
export class ErrorBoundary extends Component<Props, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error(`${this.props.what} failed`, error, info.componentStack);
  }

  override render() {
    if (!this.state.failed) return this.props.children;
    return (
      <section role="alert" className="panel flex flex-col items-start gap-3 p-6">
        <h2 className="text-[15px] font-semibold text-text">{this.props.what} ran into a problem</h2>
        <p className="max-w-prose text-[13px] text-muted">Nothing on your PC was changed by this. Try again, or go to another page and come back.</p>
        <button type="button" className="btn-primary inline-flex items-center gap-2" onClick={() => this.setState({ failed: false })}>
          <RotateCcw size={14} aria-hidden /> Try again
        </button>
      </section>
    );
  }
}
