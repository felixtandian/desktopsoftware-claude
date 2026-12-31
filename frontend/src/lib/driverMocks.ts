// Deterministic Driver Updater mocks for browser-only UI work (`?mockBridge=1`).
import { mockEmit } from './events';
import type {
  BackupManifest,
  ComponentsReport,
  DeviceDriver,
  DisplayStatus,
  DriverCategory,
  FixReport,
  GhostDevice,
  HistoryEntry,
  MakerUpdate,
  Program,
  ProgramsReport,
  ScanItem,
  ScanReport,
} from '../types/drivers';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function device(name: string, category: DriverCategory, provider: string, version: string, date: string, problemCode = 0, problem: string | null = null, isVirtual = false, index = 0): DeviceDriver {
  return {
    deviceId: `MOCK\\${name.replace(/\W+/g, '_').toUpperCase()}\\${index}`,
    name,
    category,
    class: category,
    manufacturer: provider,
    provider,
    version,
    date,
    inf: 'oem12.inf',
    signed: true,
    signer: 'Microsoft Windows Hardware Compatibility Publisher',
    hardwareIds: [`PCI\\VEN_MOCK&DEV_${name.length}`],
    problemCode,
    problem,
    isVirtual,
  };
}

function offer(id: string, title: string, version: string, date: string, provider: string) {
  return { updateId: id, title, provider, manufacturer: provider, model: '', hardwareId: '', class: '', version, date, sizeBytes: 48_000_000, description: '', source: 'windowsUpdate' as 'windowsUpdate' | 'catalog' };
}

let report: ScanReport | null = null;
let ignored = new Set<string>();

/** A plausible sample PC (the browser preview can't read real hardware). */
function sampleDevices(): DeviceDriver[] {
  const cpu = Array.from({ length: 16 }, (_, index) => device('AMD Ryzen 7 7800X3D 8-Core Processor', 'processor', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, false, index));
  return [
    ...cpu,
    device('NVIDIA GeForce RTX 4070', 'display', 'NVIDIA', '32.0.15.6094', '2026-06-11'),
    device('AMD Radeon(TM) Graphics', 'display', 'Advanced Micro Devices, Inc.', '31.0.24027.1012', '2025-04-02'),
    device('Realtek(R) Audio', 'audio', 'Realtek Semiconductor Corp.', '6.0.9549.1', '2025-08-21'),
    device('NVIDIA High Definition Audio', 'audio', 'NVIDIA', '1.4.6.3', '2026-07-23'),
    device('Realtek Gaming 2.5GbE Family Controller', 'network', 'Realtek', '10.68.815.2024', '2025-08-15'),
    device('Intel(R) Wi-Fi 6E AX210 160MHz', 'network', 'Intel', '22.250.1.2', '2025-11-02'),
    device('Samsung SSD 990 PRO 2TB', 'storage', 'Microsoft', '10.0.26100.1', '2006-06-21'),
    device('Intel(R) Wireless Bluetooth(R)', 'bluetooth', 'Intel Corporation', '23.60.0.1', '2026-07-01'),
    device('AMD GPIO Controller', 'system', 'Advanced Micro Devices, Inc', '2.2.0.130', '2025-03-04'),
    device('AMD SMBus', 'system', 'Advanced Micro Devices, Inc', '5.12.0.44', '2025-05-12'),
    device('PCI Simple Communications Controller', 'system', '', '', '', 28, 'No driver is installed for this device.'),
    device('USB Root Hub (USB 3.0)', 'usb', 'Microsoft', '10.0.26100.2', '2006-06-21'),
    device('HID Keyboard Device', 'input', 'Microsoft', '10.0.26100.1', '2006-06-21'),
    device('WAN Miniport (IP)', 'network', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, true),
    device('WAN Miniport (IPv6)', 'network', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, true),
    device('Microsoft Kernel Debug Network Adapter', 'network', 'Microsoft', '10.0.26100.1', '2006-06-21', 0, null, true),
  ];
}

const OFFERS: Record<string, ReturnType<typeof offer>> = {
  'NVIDIA GeForce RTX 4070': offer('u-gpu', 'NVIDIA - Display - 32.0.16.1742', '32.0.16.1742', '2026-09-30', 'NVIDIA'),
  'Realtek(R) Audio': offer('u-audio', 'Realtek Semiconductor Corp. - MEDIA - 6.0.10042.1', '6.0.10042.1', '2026-09-08', 'Realtek'),
  'Intel(R) Wi-Fi 6E AX210 160MHz': offer('u-wifi', 'Intel - Net - 23.60.1.2', '23.60.1.2', '2026-10-14', 'Intel'),
};

const MAKER_UPDATES: MakerUpdate[] = [
  { id: 'nvidia:621.47', maker: 'NVIDIA', name: 'GeForce Game Ready Driver', device: 'NVIDIA GeForce RTX 4070', installed: '617.42', latest: '621.47', date: '2026-12-01', size: '1.04 GB', url: 'https://www.nvidia.com/en-us/drivers/', ignored: false },
  { id: 'amd-chipset:8.11.26.148', maker: 'AMD', name: 'AMD Chipset Software', device: 'Chipset', installed: '7.09.23.2230', latest: '8.11.26.148', date: null, size: null, url: 'https://www.amd.com/en/support/download/drivers.html', ignored: false },
];

const program = (id: string, name: string, publisher: string, installed: string, latest: string, outdated = installed !== latest): Program => ({ id, name, publisher, installed, latest, outdated, ignored: false });
let programs: ProgramsReport | null = null;
const PROGRAMS: ProgramsReport = {
  checkedAtMs: Date.now(), tracked: 17676, unknown: 6, unnamedGear: false, wingetAvailable: true, error: null,
  programs: [
    program('Git.Git', 'Git', 'The Git Development Community', '2.56.0.4', '2.56.1.2'),
    program('OpenJS.NodeJS.24', 'Node.js', 'Node.js Foundation', '24.22.1', '24.22.3'),
    program('M2Team.NanaZip', 'NanaZip', 'M2Team', '7.0.1882.0', '7.0.1935.0'),
    program('VideoLAN.VLC', 'VLC media player', 'VideoLAN', '3.0.21', '3.0.24'),
    program('OBSProject.OBSStudio', 'OBS Studio', 'OBS Project', '33.0.3', '33.0.3'),
    program('Valve.Steam', 'Steam', 'Valve Corporation', '2.10.91.91', '2.10.91.91'),
    program('Cfx.re.FiveM', 'FiveM', 'Cfx.re', '', '2.0.0.25776', false),
  ],
  gear: [
    { maker: 'Logitech', connected: true, program: 'Logitech G HUB', installed: '2026.6.984112', latest: '2026.8.1032159', date: null, status: 'outdated', wingetId: 'Logitech.GHUB', page: 'https://www.logitechg.com/en-us/innovation/g-hub.html' },
    { maker: 'GameSir', connected: false, program: 'GameSir Connect 1.14.5', installed: '1.14.5', latest: '1.17.12', date: '2026-07-13', status: 'outdated', wingetId: null, page: 'https://gamesir.com/pages/gamesir-connect-software' },
    { maker: 'ATK', connected: true, program: null, installed: null, latest: '3.2.38', date: null, status: 'notInstalled', wingetId: null, page: 'https://desktop.atkgear.com/' },
    { maker: 'MCHOSE', connected: true, program: null, installed: null, latest: null, date: null, status: 'notInstalled', wingetId: null, page: 'https://www.mchose.store/pages/mchose-hub' },
  ],
};

function buildReport(): ScanReport {
  const items: ScanItem[] = sampleDevices().map((d) => {
    const found = OFFERS[d.name];
    const status = found ? 'outdated' : d.problemCode === 28 ? 'missing' : d.problemCode ? 'problem' : 'upToDate';
    return { device: d, status, offer: found ?? null, ignored: false };
  });
  return { scannedAtMs: Date.now(), items, unmatchedOffers: [offer('u-chipset', 'Advanced Micro Devices, Inc - System - 6.10.17.152', '6.10.17.152', '2026-08-01', 'AMD')], online: true, offerError: null, makerUpdates: MAKER_UPDATES.map((update) => ({ ...update, ignored: ignored.has(update.id) })), sources: ['Windows Update', 'Microsoft Update Catalog', 'NVIDIA', 'AMD chipset'].map((name) => ({ name, ok: true, error: null })) };
}

const history: HistoryEntry[] = [
  { id: 'h1', atMs: Date.now() - 3 * 86_400_000, kind: 'install', title: 'NVIDIA GeForce RTX 2060 SUPER', detail: 'NVIDIA - Display - 32.0.15.6094 - Installed.', ok: true, deviceId: 'x', oldVersion: '31.0.15.5222', newVersion: '32.0.15.6094', backupId: 'b1', oldInf: 'oem25.inf', newInf: 'oem31.inf', rolledBack: false },
  { id: 'h2', atMs: Date.now() - 5 * 86_400_000, kind: 'backup', title: 'Full driver backup', detail: '24 drivers backed up', ok: true, deviceId: null, oldVersion: null, newVersion: null, backupId: 'b1', oldInf: null, newInf: null, rolledBack: false },
  { id: 'h3', atMs: Date.now() - 6 * 86_400_000, kind: 'fix', title: 'Fix no sound', detail: 'Stop audio services: Done.; Start Windows Audio: Done.', ok: true, deviceId: null, oldVersion: null, newVersion: null, backupId: null, oldInf: null, newInf: null, rolledBack: false },
];

const backups: BackupManifest[] = [
  {
    id: 'b1',
    createdMs: Date.now() - 5 * 86_400_000,
    label: 'Full backup',
    drivers: [
      { deviceName: 'NVIDIA GeForce RTX 2060 SUPER', deviceId: 'x', inf: 'oem25.inf', version: '31.0.15.5222', date: '2026-03-02', provider: 'NVIDIA', folder: 'oem25' },
      { deviceName: 'Realtek(R) Audio', deviceId: 'y', inf: 'oem20.inf', version: '6.0.9549.1', date: '2025-08-21', provider: 'Realtek Semiconductor Corp.', folder: 'oem20' },
      { deviceName: 'Intel(R) Wi-Fi 6 AX201', deviceId: 'z', inf: 'oem8.inf', version: '22.250.1.2', date: '2025-11-02', provider: 'Intel', folder: 'oem8' },
    ],
    failed: [],
    sizeBytes: 1_240_000_000,
  },
];

const components: ComponentsReport = {
  wingetAvailable: true,
  components: [
    { id: 'directx', name: 'DirectX End-User Runtime', group: 'DirectX', description: 'Legacy DirectX 9-11 libraries many older games still load.', wingetId: 'Microsoft.DirectX', installed: true, version: null },
    { id: 'vc2015-x64', name: 'Visual C++ 2015-2022 (x64)', group: 'Visual C++', description: 'Runtime for most modern 64-bit games and apps.', wingetId: 'Microsoft.VCRedist.2015+.x64', installed: true, version: '14.52.37025.0' },
    { id: 'vc2015-x86', name: 'Visual C++ 2015-2022 (x86)', group: 'Visual C++', description: 'Runtime for modern 32-bit games, launchers and anti-cheat.', wingetId: 'Microsoft.VCRedist.2015+.x86', installed: true, version: '14.52.37025.0' },
    { id: 'vc2012-x64', name: 'Visual C++ 2012 (x64)', group: 'Visual C++', description: 'Needed by games built with Visual Studio 2012.', wingetId: 'Microsoft.VCRedist.2012.x64', installed: false, version: null },
    { id: 'dotnet-desktop-8', name: '.NET Desktop Runtime 8', group: '.NET', description: 'Runtime for launchers and tools built on .NET 8.', wingetId: 'Microsoft.DotNet.DesktopRuntime.8', installed: true, version: '8.0.34' },
    { id: 'xna', name: 'XNA Framework 4.0', group: 'Runtimes', description: 'Required by XNA games.', wingetId: 'Microsoft.XNARedist', installed: false, version: null },
    { id: 'openal', name: 'OpenAL', group: 'Runtimes', description: '3D audio library used by many games.', wingetId: 'CreativeTechnology.OpenAL', installed: false, version: null },
    { id: 'physx', name: 'NVIDIA PhysX', group: 'Runtimes', description: 'Physics engine runtime for PhysX games.', wingetId: 'Nvidia.PhysX', installed: true, version: '9.26.0703' },
  ],
};

const ghosts: GhostDevice[] = [
  { deviceId: 'USB\\VID_0781&PID_5581\\1', name: 'SanDisk Ultra USB Device', class: 'DiskDrive', category: 'storage' },
  { deviceId: 'USB\\VID_046D&PID_C52B\\2', name: 'Logitech USB Receiver', class: 'HIDClass', category: 'input' },
  { deviceId: 'PCI\\VEN_10DE&DEV_1F08\\3', name: 'NVIDIA GeForce RTX 2060 (previous)', class: 'Display', category: 'display' },
  { deviceId: 'ROOT\\NET\\0001', name: 'TAP-Windows Adapter V9', class: 'Net', category: 'network' },
];

const fix = (title: string, labels: string[]): FixReport => ({ title, steps: labels.map((label) => ({ label, ok: true, detail: 'Done.' })), restartRecommended: title.includes('network'), suggestUpdate: null });

function job(kind: string, title: string, percent: number | null, message: string) {
  mockEmit('job://progress', { id: `mock-${kind}`, kind, title, percent, message });
}

export async function mockDrivers(command: string, args?: Record<string, unknown>): Promise<unknown> {
  switch (command) {
    case 'programs_last':
      return programs;
    case 'programs_check':
      job('programCheck', 'Check program updates', null, 'Comparing your programs with the newest versions');
      await wait(900);
      programs = { ...PROGRAMS, checkedAtMs: Date.now() };
      mockEmit('job://done', { id: 'mock-programCheck', kind: 'programCheck', title: 'Check program updates', ok: true, summary: '4 program updates found.', undo: null, finishedAtMs: Date.now() });
      return programs;
    case 'programs_update': {
      const { ids } = args as { ids: string[] };
      await wait(1200);
      const from = programs ?? PROGRAMS;
      programs = { ...from, programs: from.programs.map((item) => (ids.includes(item.id) ? { ...item, installed: item.latest, outdated: false } : item)) };
      return { results: ids.map((id) => ({ id, ok: true, message: 'Updated.' })), report: programs };
    }
    case 'programs_set_ignored': {
      const { id, ignore } = args as { id: string; ignore: boolean };
      const from = programs ?? PROGRAMS;
      programs = { ...from, programs: from.programs.map((item) => (item.id === id ? { ...item, ignored: ignore } : item)) };
      return programs;
    }
    case 'drivers_last_scan':
      return report;
    case 'drivers_inventory':
      await wait(300);
      return sampleDevices();
    case 'drivers_scan': {
      const steps: [number, string][] = [
        [5, 'Reading devices and installed drivers'],
        [22, 'Found 32 devices. Checking Windows Update for newer drivers'],
        [48, 'Checking Windows Update for newer drivers'],
        [71, 'Checking Windows Update for newer drivers'],
        [90, 'Comparing drivers'],
      ];
      for (const [percent, message] of steps) {
        job('driverScan', 'Driver scan', percent, message);
        await wait(650);
      }
      report = buildReport();
      for (const item of report.items) item.ignored = item.offer !== null && ignored.has(item.offer.updateId);
      mockEmit('job://done', { id: 'mock-driverScan', kind: 'driverScan', title: 'Driver scan', ok: true, summary: '4 driver updates available.', undo: null, finishedAtMs: Date.now() });
      return report;
    }
    case 'drivers_set_ignored': {
      const { updateId, ignore } = args as { updateId: string; ignore: boolean };
      ignored = new Set(ignored);
      if (ignore) ignored.add(updateId);
      else ignored.delete(updateId);
      if (report) {
        for (const item of report.items) {
          item.ignored = item.offer !== null && ignored.has(item.offer.updateId);
          if (item.offer) item.status = item.ignored ? 'upToDate' : 'outdated';
        }
        report = { ...report, makerUpdates: report.makerUpdates.map((update) => ({ ...update, ignored: ignored.has(update.id) })) };
      }
      return report;
    }
    case 'drivers_install': {
      const ids = (args as { updateIds: string[] }).updateIds;
      for (const [index, id] of ids.entries()) {
        job('driverInstall', 'Update drivers', 10 + (index / ids.length) * 85, `Installing ${id}`);
        await wait(900);
      }
      if (report) {
        for (const item of report.items) if (item.offer && ids.includes(item.offer.updateId)) Object.assign(item, { offer: null, status: 'upToDate' });
        report = { ...report, unmatchedOffers: report.unmatchedOffers.filter((o) => !ids.includes(o.updateId)) };
      }
      mockEmit('job://done', { id: 'mock-driverInstall', kind: 'driverInstall', title: 'Update drivers', ok: true, summary: `${ids.length} drivers updated.`, undo: null, finishedAtMs: Date.now() });
      return { results: ids.map((id) => ({ updateId: id, title: id, ok: true, message: 'Installed.' })), rebootRequired: false };
    }
    case 'drivers_history':
      return history;
    case 'drivers_rollback':
      return 'Rolled back to the previous driver.';
    case 'drivers_backups':
      return backups;
    case 'drivers_backup_create':
      await wait(1200);
      return backups[0];
    case 'drivers_backup_restore':
      await wait(800);
      return [{ inf: 'oem25.inf', deviceName: 'NVIDIA GeForce RTX 2060 SUPER', ok: true, message: 'Restored.' }];
    case 'drivers_backups_reveal':
      return null;
    case 'game_components':
      await wait(400);
      return components;
    case 'game_components_install': {
      const ids = (args as { ids: string[] }).ids;
      await wait(1200);
      for (const component of components.components) if (ids.includes(component.id)) component.installed = true;
      return ids.map((id) => ({ id, ok: true, message: `${id} installed.` }));
    }
    case 'drivers_fix': {
      const tool = (args as { tool: string }).tool;
      await wait(900);
      if (tool === 'sound') return fix('Fix no sound', ['Stop audio services', 'Start Audio Endpoint Builder', 'Start Windows Audio', 'Check devices']);
      if (tool === 'network') return fix('Fix network failure', ['Flush DNS cache', 'Reset Winsock', 'Reset TCP/IP', 'Check devices']);
      return fix('Scan for hardware changes', ['Scan for hardware changes']);
    }
    case 'drivers_restart_device':
      return fix('Restart device', ['Restart device']);
    case 'drivers_ghosts':
      await wait(500);
      return ghosts;
    case 'drivers_ghosts_remove':
      return fix('Clean invalid device data', (args as { deviceIds: string[] }).deviceIds.map((id) => `Remove ${id}`));
    case 'drivers_display_status':
      return { adapters: ['NVIDIA GeForce RTX 2060 SUPER (32.0.16.1742)'], basicDriver: false, problems: [] } satisfies DisplayStatus;
    case 'drivers_export_report':
      return 'C:\\mock\\driver-report.txt';
    default:
      throw new Error(`No driver mock for "${command}".`);
  }
}
