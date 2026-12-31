import type { ViewId } from '../types/models';

/**
 * What a version has added that people can switch on or use, newest version
 * last. After an update each of them is marked until somebody points at it or
 * uses it (stores/highlights.ts, components/ui/NewMark.tsx): on the section it is in, on its page in the sidebar,
 * and on itself.
 */
export interface Highlight {
  /** For good: it is what is remembered as seen. */
  id: string;
  /** The version that brought it. */
  version: string;
  view: ViewId;
  /** The name it has on that page. */
  title: string;
}

export const HIGHLIGHTS: Highlight[] = [
  { id: 'atEdges', version: '1.6.2', view: 'widgetBar', title: 'Widgets at the edges' },
  { id: 'gauges', version: '1.6.2', view: 'widgetBar', title: 'Bars of the task manager' },
  { id: 'gpu', version: '1.6.2', view: 'widgetBar', title: 'Graphics card' },
  { id: 'trayFolded', version: '1.6.2', view: 'widgetBar', title: 'Fold the icons in the background' },
  { id: 'alertsFull', version: '1.6.2', view: 'widgetAlerts', title: 'Open long notifications' },
  { id: 'tool-bluetooth', version: '1.6.2', view: 'widgetInside', title: 'Bluetooth' },
  { id: 'tool-displays', version: '1.6.2', view: 'widgetInside', title: 'Displays' },
  { id: 'highlightNew', version: '1.6.2', view: 'settings', title: 'Highlight new options' },
];
