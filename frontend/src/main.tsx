import { StrictMode, type ComponentType } from 'react';
import { createRoot } from 'react-dom/client';
import './styles/app.css';
import { ErrorBoundary } from './components/feedback/ErrorBoundary';
import { SHORT_NAME } from './lib/edition';

// The shipped app is not a browser: no devtools and no browser right-click
// menu. Text fields keep theirs (copy/paste); components with their own
// <ContextMenu> call preventDefault themselves.
if (!import.meta.env.DEV) {
  window.addEventListener('contextmenu', (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest('input, textarea, [contenteditable="true"]')) return;
    event.preventDefault();
  });
  window.addEventListener('keydown', (event) => {
    const devtools =
      event.key === 'F12' ||
      (event.ctrlKey && event.shiftKey && ['I', 'J', 'C'].includes(event.key.toUpperCase()));
    if (devtools) event.preventDefault();
  });
}

const container = document.getElementById('root');
if (!container) {
  throw new Error('Root element #root not found');
}

// The controls of the performance overlay load this same page with a hash, and
// get only their own code.
const view = window.location.hash;

async function load(): Promise<ComponentType> {
  if (view === '#overlay-panel') return (await import('./overlay/OverlayPanel')).OverlayPanel;
  return (await import('./App')).App;
}

const root = createRoot(container);
void load().then((Root) => {
  root.render(
    <StrictMode>
      <ErrorBoundary what={SHORT_NAME}>
        <Root />
      </ErrorBoundary>
    </StrictMode>,
  );
});
