import { routeFor } from '../components/app-shell/routes';
import type { ChangePlace } from '../data/changePlaces';
import { useUiStore } from '../stores/uiStore';
import { spotlight } from './spotlight';

/** Opens the page a change is on and lights the option up there, or the title of the page. Every time, not only once. */
export function goToChange({ view, spot }: ChangePlace): void {
  useUiStore.getState().navigate(view);
  spotlight(spot ?? routeFor(view).lead, true);
}
