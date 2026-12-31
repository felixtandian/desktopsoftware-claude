export type MouseSide = 'left' | 'right';
export type KeyboardStyle = 'glass' | 'outline';
export type PressedColor = 'accent' | 'white' | 'green' | 'cyan' | 'yellow';
export type KeyLegends = 'symbols' | 'names';

/** Mirrors `KeyboardSettings` in crates/app/src/keyboard/mod.rs. */
export interface KeyboardSettings {
  enabled: boolean;
  /** Scan codes of the keys shown (see keys.ts). */
  keys: number[];
  mouse: boolean;
  sideButtons: boolean;
  wheel: boolean;
  /** Position as a percentage of the screen, 0 = left / top. */
  x: number;
  y: number;
  /** Size of the keys in percent (50-250), and of the mouse too while `sameSize`. */
  size: number;
  sameSize: boolean;
  mouseSize: number;
  mouseSide: MouseSide;
  /** The mouse has a place of its own, `mouseX` and `mouseY`. */
  separate: boolean;
  mouseX: number;
  mouseY: number;
  /** Keys of the monitors to draw on: none is the main one, "all" is every one. */
  monitors: string[];
  /** Draw on the monitor the mouse is on instead. */
  followMouse: boolean;
  /** Fades out while nobody uses the PC. */
  hideIdle: boolean;
  /** A dot among the keys shows the microphone in a call (needs the widgets). */
  voiceDot: boolean;
  /** Opacity of the glass, 0-100. */
  opacity: number;
  style: KeyboardStyle;
  pressedColor: PressedColor;
  legends: KeyLegends;
}

/** Mirrors `Input` in crates/app/src/keyboard/parse.rs. */
export interface KeyboardInput {
  down: number[];
  tapped: number[];
  /** The shown lock keys (Caps, Num, Scroll lock) that are on. */
  on?: number[];
}

/** Mirrors `KeyboardMonitor` in crates/app/src/keyboard/mod.rs: physical pixels. */
export interface KeyboardMonitor {
  key: string;
  number: number;
  name: string;
  primary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  /** Without the taskbar: left, top, width, height. */
  work: [number, number, number, number];
  /** 96 is 100 %. */
  dpi: number;
}

/** A part of a monitor, as fractions of it. */
export interface Area {
  left: number;
  top: number;
  width: number;
  height: number;
}

export const KEYBOARD_SETTINGS_EVENT = 'keyboard://settings';
export const KEYBOARD_INPUT_EVENT = 'keyboard://input';
export const KEYBOARD_SCREENS_EVENT = 'keyboard://screens';
export const KEYBOARD_VOICE_EVENT = 'keyboard://voice';

/** 0 no call, 1 open and silent, 2 talking, 3 muted, 4 deafened. */
export type VoiceState = 0 | 1 | 2 | 3 | 4;

/** Mirrors `Voice` in crates/app/src/keyboard/voice.rs. */
export interface Voice {
  state: VoiceState;
  /** The widgets program runs; without it there is no state. */
  widgets: boolean;
}

/** Mouse buttons and wheel ticks, numbered above every scan code (as in Rust). */
export const MOUSE = {
  left: 0xf001,
  right: 0xf002,
  middle: 0xf003,
  x1: 0xf004,
  x2: 0xf005,
  wheelUp: 0xf006,
  wheelDown: 0xf007,
} as const;
