import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface WindowSnapshot {
  mini: boolean;
  alwaysOnTop: boolean;
  maximized: boolean;
}

export interface AppInfo {
  version: string;
  name: string;
  identifier: string;
}

export const inTauri = isTauri();

export async function callCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T | undefined> {
  if (!inTauri) return undefined;
  return invoke<T>(command, args);
}

export const windowApi = {
  state: () => callCommand<WindowSnapshot>("window_state"),
  minimize: () => callCommand<void>("window_minimize"),
  toggleMaximize: () => callCommand<void>("window_toggle_maximize"),
  hide: () => callCommand<void>("window_hide"),
  close: () => callCommand<void>("window_close"),
  show: () => callCommand<void>("window_show"),
  setAlwaysOnTop: (enabled: boolean) =>
    callCommand<void>("window_set_always_on_top", { enabled }),
  setMini: (mini: boolean) => callCommand<void>("window_set_mini", { mini }),
  quit: () => callCommand<void>("app_quit"),
  info: () => callCommand<AppInfo>("app_info"),
};

export async function onWindowStateChanged(
  handler: (snapshot: WindowSnapshot) => void,
): Promise<UnlistenFn> {
  if (!inTauri) return () => {};
  return listen<WindowSnapshot>("window-state-changed", (event) =>
    handler(event.payload),
  );
}

export async function onShortcutPlayPause(
  handler: () => void,
): Promise<UnlistenFn> {
  if (!inTauri) return () => {};
  return listen("shortcut:play-pause", () => handler());
}
