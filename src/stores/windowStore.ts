import { create } from "zustand";
import {
  onWindowStateChanged,
  windowApi,
  type AppInfo,
  type WindowSnapshot,
} from "../lib/tauri";

interface WindowStore extends WindowSnapshot {
  ready: boolean;
  appInfo: AppInfo | null;
  init: () => Promise<void>;
  minimize: () => Promise<void>;
  toggleMaximize: () => Promise<void>;
  close: () => Promise<void>;
  hide: () => Promise<void>;
  togglePin: () => Promise<void>;
  setMini: (mini: boolean) => Promise<void>;
}

export const useWindowStore = create<WindowStore>((set, get) => ({
  mini: false,
  alwaysOnTop: false,
  maximized: false,
  ready: false,
  appInfo: null,
  init: async () => {
    if (get().ready) return;
    set({ ready: true });
    const [snapshot, info] = await Promise.all([
      windowApi.state(),
      windowApi.info(),
    ]);
    if (snapshot) set(snapshot);
    if (info) set({ appInfo: info });
    await onWindowStateChanged((next) => set(next));
  },
  minimize: async () => {
    await windowApi.minimize();
  },
  toggleMaximize: async () => {
    await windowApi.toggleMaximize();
  },
  close: async () => {
    await windowApi.close();
  },
  hide: async () => {
    await windowApi.hide();
  },
  togglePin: async () => {
    const next = !get().alwaysOnTop;
    set({ alwaysOnTop: next });
    await windowApi.setAlwaysOnTop(next);
  },
  setMini: async (mini) => {
    await windowApi.setMini(mini);
  },
}));
