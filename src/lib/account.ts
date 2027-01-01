import type { SeriesItem } from "./api";
import {
  ACCOUNT_CHANGED_EVENT,
  HISTORY_CHANGED_EVENT,
  LIBRARY_CHANGED_EVENT,
} from "./events";
import { callCommand } from "./tauri";

export { LIBRARY_CHANGED_EVENT } from "./events";

export interface AccountStatusSnapshot {
  signedIn: boolean;
  nickname: string;
  lastSyncedMs: number | null;
  favoritesCount: number;
  historyCount: number;
  reservationsCount: number;
  lastError: string | null;
}

export interface QrLoginStart {
  sessionId: number;
  qrDataUrl: string;
  expiresInSec: number;
}

export interface QrPollSnapshot {
  status: "waiting" | "scanned" | "confirmed" | "expired" | string;
  account: AccountStatusSnapshot | null;
}

export interface CloudFavorite {
  series: SeriesItem;
  addedAtMs: number;
  folderId: string;
  folderName: string;
}

export interface CloudHistoryEntry {
  series: SeriesItem;
  episodeId: string;
  episodeNumber: number;
  episodeTitle: string;
  positionSec: number;
  durationSec: number | null;
  updatedAtMs: number;
}

export interface CloudReservation {
  series: SeriesItem;
  online: boolean;
  publishAtMs: number;
  publishText: string;
}

export interface CloudLibrarySnapshot {
  signedIn: boolean;
  nickname: string;
  lastSyncedMs: number | null;
  favorites: CloudFavorite[];
  history: CloudHistoryEntry[];
  onlineReservations: CloudReservation[];
  upcomingReservations: CloudReservation[];
  lastError: string | null;
}

async function accountInvoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  const result = await callCommand<T>(command, args);
  if (result === undefined) {
    throw new Error("账号功能仅在桌面客户端可用");
  }
  return result;
}

export function accountErrorMessage(error: unknown): string {
  const raw = error instanceof Error ? error.message : String(error ?? "");
  const stripped = raw.replace(/^[a-z0-9_]+:\s*/i, "").trim();
  return stripped || "操作失败，请稍后重试";
}

export const getAccountStatus = () =>
  accountInvoke<AccountStatusSnapshot>("account_status");

export const startQrLogin = () => accountInvoke<QrLoginStart>("account_qr_start");

export const pollQrLogin = (sessionId: number) =>
  accountInvoke<QrPollSnapshot>("account_qr_poll", { sessionId });

export const cancelQrLogin = () =>
  callCommand<void>("account_qr_cancel").then(() => undefined);

const HISTORY_SYNC_MIN_INTERVAL_MS = 60_000;
let lastHistorySyncAt = 0;
let historySyncInFlight: Promise<boolean> | null = null;
let accountSyncInFlight: Promise<CloudLibrarySnapshot> | null = null;
let startupSyncInFlight: Promise<CloudLibrarySnapshot | null> | null = null;

export const syncAccount = () => {
  if (accountSyncInFlight) return accountSyncInFlight;
  const run = async () => {
    const previousSyncAt = lastHistorySyncAt;
    lastHistorySyncAt = Date.now();
    try {
      const result = await accountInvoke<CloudLibrarySnapshot>("account_sync");
      lastHistorySyncAt = Date.now();
      window.dispatchEvent(new Event(LIBRARY_CHANGED_EVENT));
      window.dispatchEvent(new Event(HISTORY_CHANGED_EVENT));
      window.dispatchEvent(new Event(ACCOUNT_CHANGED_EVENT));
      return result;
    } catch (error) {
      lastHistorySyncAt = previousSyncAt;
      throw error;
    }
  };
  accountSyncInFlight = run().finally(() => {
    accountSyncInFlight = null;
  });
  return accountSyncInFlight;
};

export const syncAccountOnStartup = (): Promise<CloudLibrarySnapshot | null> => {
  if (startupSyncInFlight) return startupSyncInFlight;
  const run = async () => {
    try {
      const status = await getAccountStatus();
      if (!status.signedIn) return null;
      return await syncAccount();
    } catch {
      return null;
    }
  };
  startupSyncInFlight = run().finally(() => {
    startupSyncInFlight = null;
  });
  return startupSyncInFlight;
};

export const refreshCloudHistory = (force = false): Promise<boolean> => {
  if (accountSyncInFlight) {
    return accountSyncInFlight.then(
      () => false,
      () => false,
    );
  }
  if (startupSyncInFlight) {
    return startupSyncInFlight.then(() => false);
  }
  if (
    !force &&
    Date.now() - lastHistorySyncAt < HISTORY_SYNC_MIN_INTERVAL_MS
  ) {
    return Promise.resolve(false);
  }
  if (historySyncInFlight) return historySyncInFlight;
  const run = async () => {
    const status = await getAccountStatus();
    if (!status.signedIn) return false;
    await accountInvoke<number>("account_sync_history");
    lastHistorySyncAt = Date.now();
    window.dispatchEvent(new Event(HISTORY_CHANGED_EVENT));
    window.dispatchEvent(new Event(LIBRARY_CHANGED_EVENT));
    window.dispatchEvent(new Event(ACCOUNT_CHANGED_EVENT));
    return true;
  };
  historySyncInFlight = run().finally(() => {
    historySyncInFlight = null;
  });
  return historySyncInFlight;
};

export const getCloudLibrary = () =>
  accountInvoke<CloudLibrarySnapshot>("account_cloud_library");

export const logoutAccount = async () => {
  const status = await accountInvoke<AccountStatusSnapshot>("account_logout");
  lastHistorySyncAt = 0;
  window.dispatchEvent(new Event(ACCOUNT_CHANGED_EVENT));
  return status;
};
