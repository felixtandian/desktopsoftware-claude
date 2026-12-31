/**
 * Which edition this is. The one for the Microsoft Store has its own name and
 * leaves out what the Store does not allow or does itself: updates of the app,
 * and updates of programs by others. `npm run build:store` makes it; see
 * docs/microsoft-store.md.
 */
export const STORE: boolean = import.meta.env.MODE === 'store';

/** The full name, and the short one for the title bar. */
export const APP_NAME = STORE ? 'Desktop Utility & Widgets' : 'Windows All-in-One Utility';
export const SHORT_NAME = STORE ? 'Desktop Utility' : 'All-in-One Utility';
