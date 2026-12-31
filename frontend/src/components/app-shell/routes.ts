import {
  Activity,
  AppWindow,
  ArchiveRestore,
  Gamepad2,
  Radar,
  Stethoscope,
  Bell,
  BellRing,
  Boxes,
  CloudSun,
  Cog,
  Copy,
  Eye,
  FolderTree,
  Gauge,
  HardDrive,
  History,
  House,
  Keyboard,
  LayoutDashboard,
  LayoutGrid,
  LayoutPanelLeft,
  PackageCheck,
  ListChecks,
  Palette,
  PanelBottom,
  Pill,
  RefreshCw,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Trash2,
  Wrench,
  Zap,
} from 'lucide-react';
import { lazy } from 'react';
import type { ComponentType, LazyExoticComponent } from 'react';
import type { ViewId } from '../../types/models';
import { STORE } from '../../lib/edition';

export type NavIcon = ComponentType<{ size?: number; className?: string; strokeWidth?: number; 'aria-hidden'?: boolean }>;

export type RouteGroup = 'home' | 'monitor' | 'storage' | 'clean' | 'optimize' | 'activity' | 'drivers' | 'care' | 'desktop' | 'see' | 'open' | 'work' | 'system';

/** The sections of the app; each has its own sidebar. Settings is shared. */
export type AppMode = 'utility' | 'drivers' | 'widgets';

export interface RouteDef {
  id: ViewId;
  /** Sidebar the page belongs to; 'shared' pages (Settings) keep the current one. */
  mode: AppMode | 'shared';
  label: string;
  group: RouteGroup;
  icon: NavIcon;
  /** Page heading: bold lead + muted continuation. */
  lead: string;
  sub: string;
  /** Extra words the command palette matches on. */
  keywords: string;
  /** Lazily loaded page; absent while the page is still being built. */
  page?: LazyExoticComponent<ComponentType>;
  /** What the unfinished page will do, shown in its preview state. */
  soon?: string;
  /** Existing page that covers part of an unfinished one. */
  meanwhile?: ViewId;
}

export const GROUP_LABEL: Record<RouteGroup, string> = {
  home: 'Home',
  monitor: 'Monitor',
  storage: 'Storage',
  clean: 'Clean',
  optimize: 'Optimize',
  activity: 'Activity',
  drivers: 'Driver Updater',
  care: 'Care',
  desktop: 'Desktop',
  see: 'What you see',
  open: 'What opens',
  work: 'How it works',
  system: 'System',
};

/** Sidebar order of the groups in each mode (system = Settings, pinned to the bottom). */
export const GROUP_ORDER: Record<AppMode, RouteGroup[]> = {
  utility: ['home', 'monitor', 'storage', 'clean', 'optimize', 'activity'],
  drivers: ['drivers', 'care'],
  widgets: ['desktop', 'see', 'open', 'work'],
};

/** Page each mode opens on when you switch to it the first time. */
export const MODE_HOME: Record<AppMode, ViewId> = { utility: 'dashboard', drivers: 'driverScan', widgets: 'widgets' };

// Pages are code-split: each loads the first time it is opened.
const named = <K extends string>(loader: () => Promise<Record<K, ComponentType>>, key: K) =>
  lazy(() => loader().then((module) => ({ default: module[key] })));

/**
 * The Store edition runs from a package: no administrator rights, and what it writes to the registry nobody else sees.
 * It also may not offer programs of others, and the Store itself has the updates and the news.
 */
const NOT_IN_THE_STORE: ViewId[] = [
  'services', 'debloat', 'startup', 'effects', 'updater', 'changelog',
  'driverScan', 'programs', 'driverComponents', 'driverBackup', 'driverTools', 'driverHistory',
];

const EVERY_ROUTE: RouteDef[] = [
  {
    id: 'dashboard', mode: 'utility', label: 'Dashboard', group: 'home', icon: LayoutGrid,
    lead: 'Welcome back.', sub: "Here's how your PC is doing.",
    keywords: 'home overview health score',
    page: named(() => import('../dashboard/DashboardPage'), 'DashboardPage'),
  },
  {
    id: 'performance', mode: 'utility', label: 'Performance', group: 'monitor', icon: Gauge,
    lead: 'Performance.', sub: 'CPU, memory, GPU and network, live.',
    keywords: 'cpu ram memory gpu network throughput charts history',
    page: named(() => import('../performance/PerformancePage'), 'PerformancePage'),
  },
  {
    id: 'overlay', mode: 'utility', label: 'Overlay', group: 'monitor', icon: Activity,
    lead: 'Overlay.', sub: 'Live stats on top of games and apps.',
    keywords: 'fps hud osd in-game overlay statistics afterburner gpu temperature alt+w',
    page: named(() => import('../overlay/OverlayPage'), 'OverlayPage'),
  },
  {
    id: 'keyboard', mode: 'utility', label: 'Keyboard', group: 'monitor', icon: Keyboard,
    lead: 'Keyboard.', sub: 'Your keys and mouse on the screen as you press them.',
    keywords: 'keys mouse key press input display overlay wasd stream recording side buttons mouse 4 5 wheel keystrokes',
    page: named(() => import('../keyboard/KeyboardPage'), 'KeyboardPage'),
  },
  {
    id: 'displayColor', mode: 'utility', label: 'Display colours', group: 'monitor', icon: SlidersHorizontal,
    lead: 'Display colours.', sub: 'Grade each monitor on its own.',
    keywords: 'color colour grading monitor screen brightness contrast gamma vibrance saturation hue temperature warm night nvidia amd calibration preset',
    page: named(() => import('../displaycolor/DisplayColorPage'), 'DisplayColorPage'),
  },
  {
    id: 'processes', mode: 'utility', label: 'Processes', group: 'monitor', icon: Boxes,
    lead: 'Processes.', sub: "What's running and what it costs.",
    keywords: 'task manager kill end task priority apps',
    page: named(() => import('../monitor/ProcessesPage'), 'ProcessesPage'),
  },
  {
    id: 'services', mode: 'utility', label: 'Services', group: 'monitor', icon: Cog,
    lead: 'Services.', sub: 'Windows services, start types and status.',
    keywords: 'services.msc start stop disable automatic manual',
    page: named(() => import('../monitor/ServicesPage'), 'ServicesPage'),
  },
  {
    id: 'disks', mode: 'utility', label: 'Disks & health', group: 'storage', icon: HardDrive,
    lead: 'Disks.', sub: 'Capacity and SMART health for every drive.',
    keywords: 'storage smart health drives ssd hdd explorer folders',
    page: named(() => import('../disks/DisksPage'), 'DisksPage'),
  },
  {
    id: 'analyzer', mode: 'utility', label: 'Space analyzer', group: 'storage', icon: FolderTree,
    lead: 'Space analyzer.', sub: 'See what fills your drives.',
    keywords: 'treemap folder size explorer right click',
    page: named(() => import('../analyzer/AnalyzerPage'), 'AnalyzerPage'),
  },
  {
    id: 'largefiles', mode: 'utility', label: 'Large & duplicates', group: 'storage', icon: Copy,
    lead: 'Large & duplicate files.', sub: 'Reclaim space from copies and giants.',
    keywords: 'duplicate finder big files hash',
    page: named(() => import('../analyzer/LargeFilesPage'), 'LargeFilesPage'),
  },
  {
    id: 'cleaner', mode: 'utility', label: 'Cleaner', group: 'clean', icon: Trash2,
    lead: 'Cleaner.', sub: 'Reclaim space. Every file is quarantined first.',
    keywords: 'clean temp prefetch recycle bin junk cache',
    page: named(() => import('../cleaner/CleanerPage'), 'CleanerPage'),
  },
  {
    id: 'quarantine', mode: 'utility', label: 'Quarantine', group: 'clean', icon: ShieldCheck,
    lead: 'Quarantine.', sub: 'Cleaned files, kept 30 days for restore.',
    keywords: 'restore undo deleted files',
    page: named(() => import('../quarantine/QuarantinePage'), 'QuarantinePage'),
  },
  {
    id: 'debloat', mode: 'utility', label: 'Debloat', group: 'optimize', icon: Sparkles,
    lead: 'Debloat.', sub: 'Trim features and telemetry. Reversible.',
    keywords: 'telemetry tweaks privacy ads appx copilot widgets',
    page: named(() => import('../debloat/DebloatPage'), 'DebloatPage'),
  },
  {
    id: 'startup', mode: 'utility', label: 'Startup', group: 'optimize', icon: Activity,
    lead: 'Startup.', sub: 'What launches with Windows.',
    keywords: 'startup boot autorun run keys',
    page: named(() => import('../startup/StartupPage'), 'StartupPage'),
  },
  {
    id: 'power', mode: 'utility', label: 'Power plans', group: 'optimize', icon: Zap,
    lead: 'Power plans.', sub: 'Pick a plan and keep it active.',
    keywords: 'powercfg battery performance ultimate',
    page: named(() => import('../power/PowerPage'), 'PowerPage'),
  },
  {
    id: 'effects', mode: 'utility', label: 'Visual effects', group: 'optimize', icon: Eye,
    lead: 'Visual effects.', sub: "Windows' Performance Options, live.",
    keywords: 'animations appearance performance options transparency',
    page: named(() => import('../effects/VisualEffectsPage'), 'VisualEffectsPage'),
  },
  {
    id: 'notifications', mode: 'utility', label: 'Notifications', group: 'activity', icon: Bell,
    lead: 'Notifications.', sub: 'Everything the utility did for you.',
    keywords: 'jobs history undo alerts',
    page: named(() => import('../notifications/NotificationsPage'), 'NotificationsPage'),
  },
  {
    id: 'audit', mode: 'utility', label: 'Audit log', group: 'activity', icon: ListChecks,
    lead: 'Audit log.', sub: 'Every privileged action, recorded.',
    keywords: 'history log actions outcomes',
    page: named(() => import('../audit/AuditPage'), 'AuditPage'),
  },
  {
    id: 'updater', mode: 'utility', label: 'Updates', group: 'activity', icon: RefreshCw,
    lead: 'Updates.', sub: 'Keep the utility current.',
    keywords: 'updater version check release',
    page: named(() => import('../updater/UpdaterPage'), 'UpdaterPage'),
  },
  {
    id: 'changelog', mode: 'utility', label: 'Changelog', group: 'activity', icon: History,
    lead: 'Changelog.', sub: 'What shipped, newest first.',
    keywords: "what's new release notes version",
    page: named(() => import('../changelog/ChangelogPage'), 'ChangelogPage'),
  },
  {
    id: 'driverScan', mode: 'drivers', label: 'Scan', group: 'drivers', icon: Radar,
    lead: 'Driver Updater.', sub: 'Find outdated, missing and broken drivers.',
    keywords: 'driver update outdated missing scan windows update whql gpu audio network',
    page: named(() => import('../drivers/DriverScanPage'), 'DriverScanPage'),
  },
  {
    id: 'programs', mode: 'drivers', label: 'Program updates', group: 'drivers', icon: PackageCheck,
    lead: 'Program updates.', sub: 'Your programs and device software.',
    keywords: 'software update winget outdated apps programs mouse keyboard controller logitech razer redragon atk mchose gamesir firmware',
    page: named(() => import('../drivers/ProgramsPage'), 'ProgramsPage'),
  },
  {
    id: 'driverComponents', mode: 'drivers', label: 'Game components', group: 'drivers', icon: Gamepad2,
    lead: 'Game components.', sub: 'DirectX, Visual C++, .NET, XNA and more.',
    keywords: 'directx vcredist visual c++ redistributable dotnet xna openal physx vulkan game dll',
    page: named(() => import('../drivers/GameComponentsPage'), 'GameComponentsPage'),
  },
  {
    id: 'driverBackup', mode: 'drivers', label: 'Backup & restore', group: 'care', icon: ArchiveRestore,
    lead: 'Backup & restore.', sub: 'Keep a copy of every driver.',
    keywords: 'driver backup restore export pnputil rollback',
    page: named(() => import('../drivers/DriverBackupPage'), 'DriverBackupPage'),
  },
  {
    id: 'driverTools', mode: 'drivers', label: 'Fix tools', group: 'care', icon: Stethoscope,
    lead: 'Fix tools.', sub: 'One-click repairs for common hardware problems.',
    keywords: 'fix no sound network failure device error invalid ghost devices resolution system information',
    page: named(() => import('../drivers/DriverToolsPage'), 'DriverToolsPage'),
  },
  {
    id: 'driverHistory', mode: 'drivers', label: 'History', group: 'care', icon: History,
    lead: 'Driver history.', sub: 'Every update, backup and fix, with rollback.',
    keywords: 'driver update history rollback undo',
    page: named(() => import('../drivers/DriverHistoryPage'), 'DriverHistoryPage'),
  },
  {
    id: 'widgets', mode: 'widgets', label: 'Home', group: 'desktop', icon: House,
    lead: 'Widgets.', sub: 'A new look for your desktop.',
    keywords: 'smooth widgets bar taskbar start menu shell beautify desktop glass dock minimal advanced control overview turn on off reset',
    page: named(() => import('../widgets/WidgetsPage'), 'WidgetsPage'),
  },
  {
    id: 'widgetBar', mode: 'widgets', label: 'Bar', group: 'see', icon: PanelBottom,
    lead: 'Bar.', sub: 'What is on it, and where it sits.',
    keywords: 'widgets bar islands order top bottom hide icons cpu memory disk network screens taskbar',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetBarPage'),
  },
  {
    id: 'widgetLook', mode: 'widgets', label: 'Look', group: 'see', icon: Palette,
    lead: 'Look.', sub: 'Colour, glass, size and movement.',
    keywords: 'widgets theme accent colour glass blur dark light size animation shadow',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetLookPage'),
  },
  {
    id: 'widgetWindows', mode: 'widgets', label: 'Window glass', group: 'see', icon: AppWindow,
    lead: 'Window glass.', sub: 'The glass of the widgets behind your other apps.',
    keywords: 'widgets glass explorer settings apps transparent blur windows acrylic mica',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetWindowsPage'),
  },
  {
    id: 'widgetDesktop', mode: 'widgets', label: 'Desktop & lock screen', group: 'see', icon: LayoutDashboard,
    lead: 'Desktop and lock screen.', sub: 'Your icons, cards on your wallpaper, and Alt + Tab.',
    keywords: 'alt tab window switcher flip 3d cover flow widgets desktop cards wallpaper lock screen clock calendar notes sticky to do weather music photo weekday title gadgets rainmeter',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetDesktopPage'),
  },
  {
    id: 'widgetNotch', mode: 'widgets', label: 'Motion island', group: 'see', icon: Pill,
    lead: 'Motion island.', sub: 'What goes on right now, at the edge of the screen.',
    keywords: 'widgets motion island notch top iphone mac nook live activities music calls discord airpods battery downloads messages ai agents timer pill',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetNotchPage'),
  },
  {
    id: 'widgetPanels', mode: 'widgets', label: 'Panels & search', group: 'open', icon: LayoutPanelLeft,
    lead: 'Panels and search.', sub: 'What opens from the pill and with the Windows key.',
    keywords: 'widgets home panel music timer stash todo notifications calendar pill start search',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetPanelsPage'),
  },
  {
    id: 'widgetAlerts', mode: 'widgets', label: 'Notifications', group: 'open', icon: BellRing,
    lead: 'Notifications.', sub: 'Where they appear, and when they don’t.',
    keywords: 'widgets do not disturb quiet notification island pill login codes screenshots',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetAlertsPage'),
  },
  {
    id: 'widgetKeys', mode: 'widgets', label: 'Keys & privacy', group: 'work', icon: Keyboard,
    lead: 'Keys and privacy.', sub: 'What the widgets take over, and what they keep.',
    keywords: 'widgets windows key alt tab win v clipboard history privacy shortcuts start with windows games',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetKeysPage'),
  },
  {
    id: 'widgetAccounts', mode: 'widgets', label: 'Weather & accounts', group: 'work', icon: CloudSun,
    lead: 'Weather and accounts.', sub: 'What the widgets know about you, only if you tell them.',
    keywords: 'widgets town city language name clock calendar github ai limits claude codex',
    page: named(() => import('../widgets/SettingsPages'), 'WidgetAccountsPage'),
  },
  {
    id: 'widgetInside', mode: 'widgets', label: 'What’s inside', group: 'desktop', icon: Sparkles,
    lead: 'What’s inside.', sub: 'Every widget, tool and shortcut.',
    keywords: 'widgets features list all colour picker color screenshot night light cast task manager batteries shortcuts gallery help',
    page: named(() => import('../widgets/InsidePage'), 'WidgetInsidePage'),
  },
  {
    id: 'settings', mode: 'shared', label: 'Settings', group: 'system', icon: Wrench,
    lead: 'Settings.', sub: 'Preferences and appearance.',
    keywords: 'preferences theme accent dark light admin elevation',
    page: named(() => import('../settings/SettingsPage'), 'SettingsPage'),
  },
];

/** Whether this edition has the page. */
export const isHere = (id: ViewId): boolean => !STORE || !NOT_IN_THE_STORE.includes(id);

export const ROUTES = EVERY_ROUTE.filter((route) => isHere(route.id));

const BY_ID = new Map(EVERY_ROUTE.map((route) => [route.id, route]));

export function routeFor(id: ViewId): RouteDef {
  const route = BY_ID.get(id);
  if (!route) throw new Error(`Unknown view: ${id}`);
  return route;
}

/** Where a page is, by the sidebar people know it from: "Widgets / Bar". */
export function placeName(id: ViewId): string {
  const route = routeFor(id);
  const section = { drivers: 'Driver Updater', widgets: 'Widgets', utility: GROUP_LABEL[route.group], shared: 'App' }[route.mode];
  return `${section} / ${route.label}`;
}
