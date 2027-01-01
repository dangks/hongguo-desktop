import { create } from "zustand";
import {
  hongguoApi,
  libraryApi,
  type Episode,
  type HistoryItem,
  type PreparedMedia,
  type QualityOption,
  type SeriesMeta,
} from "../lib/api";
import { HISTORY_CHANGED_EVENT } from "../lib/events";

function errorText(reason: unknown): string {
  const raw = reason instanceof Error ? reason.message : String(reason ?? "");
  return raw || "操作失败，请稍后重试";
}

export const PLAYBACK_RATES = [0.5, 0.75, 1, 1.25, 1.5, 2, 3] as const;

export type DanmakuSpeed = "slow" | "normal" | "fast";

export interface DanmakuPrefs {
  enabled: boolean;
  opacity: number;
  fontSize: number;
  area: number;
  speed: DanmakuSpeed;
  blockedWords: string[];
}

export const DEFAULT_DANMAKU_PREFS: DanmakuPrefs = {
  enabled: true,
  opacity: 0.85,
  fontSize: 16,
  area: 30,
  speed: "slow",
  blockedWords: [],
};

interface PlayerPrefs {
  playbackRate: number;
  volume: number;
  muted: boolean;
  selectedQuality: string;
  danmaku: DanmakuPrefs;
}

const PREFS_KEY = "hongguo.player.prefs.v1";
const PREFS_VERSION = 2;

function clampNumber(value: unknown, min: number, max: number, fallback: number) {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(max, Math.max(min, parsed));
}

function sanitizeBlockedWords(value: unknown): string[] {
  if (!Array.isArray(value)) return [];
  const seen = new Set<string>();
  const words: string[] = [];
  for (const raw of value) {
    if (typeof raw !== "string") continue;
    const word = raw.trim();
    if (!word || seen.has(word.toLowerCase())) continue;
    seen.add(word.toLowerCase());
    words.push(word);
    if (words.length >= 100) break;
  }
  return words;
}

function readPrefs(): PlayerPrefs {
  const fallback: PlayerPrefs = {
    playbackRate: 1,
    volume: 1,
    muted: false,
    selectedQuality: "",
    danmaku: { ...DEFAULT_DANMAKU_PREFS },
  };
  try {
    const raw = window.localStorage.getItem(PREFS_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<PlayerPrefs> & {
      version?: number;
      danmaku?: Partial<DanmakuPrefs>;
    };
    const legacy = parsed.version !== PREFS_VERSION;
    const rate = Number(parsed.playbackRate);
    const danmakuRaw: Partial<DanmakuPrefs> = parsed.danmaku ?? {};
    const rawSpeed =
      danmakuRaw.speed === "slow" ||
      danmakuRaw.speed === "fast" ||
      danmakuRaw.speed === "normal"
        ? danmakuRaw.speed
        : DEFAULT_DANMAKU_PREFS.speed;
    const speed = legacy && rawSpeed === "normal" ? "slow" : rawSpeed;
    const fontSizeRaw =
      legacy && danmakuRaw.fontSize === 22
        ? DEFAULT_DANMAKU_PREFS.fontSize
        : danmakuRaw.fontSize;
    const areaRaw =
      legacy && danmakuRaw.area === 60
        ? DEFAULT_DANMAKU_PREFS.area
        : danmakuRaw.area;
    const prefs: PlayerPrefs = {
      playbackRate: (PLAYBACK_RATES as readonly number[]).includes(rate)
        ? rate
        : 1,
      volume: clampNumber(parsed.volume, 0, 1, 1),
      muted: Boolean(parsed.muted),
      selectedQuality:
        typeof parsed.selectedQuality === "string"
          ? parsed.selectedQuality.trim()
          : "",
      danmaku: {
        enabled:
          typeof danmakuRaw.enabled === "boolean"
            ? danmakuRaw.enabled
            : DEFAULT_DANMAKU_PREFS.enabled,
        opacity: clampNumber(
          danmakuRaw.opacity,
          0.2,
          1,
          DEFAULT_DANMAKU_PREFS.opacity,
        ),
        fontSize: Math.round(
          clampNumber(
            fontSizeRaw,
            14,
            34,
            DEFAULT_DANMAKU_PREFS.fontSize,
          ),
        ),
        area: Math.round(
          clampNumber(areaRaw, 20, 100, DEFAULT_DANMAKU_PREFS.area),
        ),
        speed,
        blockedWords: sanitizeBlockedWords(danmakuRaw.blockedWords),
      },
    };
    if (legacy) writePrefs(prefs);
    return prefs;
  } catch {
    return fallback;
  }
}

function writePrefs(state: PlayerPrefs) {
  try {
    window.localStorage.setItem(
      PREFS_KEY,
      JSON.stringify({
        version: PREFS_VERSION,
        playbackRate: state.playbackRate,
        volume: state.volume,
        muted: state.muted,
        selectedQuality: state.selectedQuality,
        danmaku: state.danmaku,
      }),
    );
  } catch {
    // 忽略本地偏好写入失败
  }
}

const initialPrefs = readPrefs();

let lastSavedAt = 0;
let lastSavedKey = "";
let selectionSeq = 0;
const markedWatched = new Set<string>();

function markWatched(seriesId: string, episodeIndex: number) {
  if (episodeIndex < 0) return;
  const key = `${seriesId}:${episodeIndex}`;
  if (markedWatched.has(key)) return;
  markedWatched.add(key);
  void libraryApi
    .watchedMark(seriesId, episodeIndex)
    .catch(() => markedWatched.delete(key));
}

function prefetchEpisode(episode: Episode | undefined, quality?: string) {
  if (!episode?.vid) return;
  void hongguoApi
    .prefetchStream(episode.vid, quality || undefined)
    .catch(() => {});
}

interface PlayerState {
  seriesId: string | null;
  meta: SeriesMeta | null;
  episodes: Episode[];
  episodeIndex: number;
  pendingIndex: number | null;
  pendingStartAt: number;
  media: PreparedMedia | null;
  mediaNonce: number;
  mediaStartAt: number;
  preparing: boolean;
  preparingQuality: boolean;
  qualities: QualityOption[];
  selectedQuality: string;
  currentQuality: string;
  qualityError: string | null;
  playbackRate: number;
  volume: number;
  muted: boolean;
  danmaku: DanmakuPrefs;
  error: string | null;
  position: number;
  duration: number;
  ensureSeries: (seriesId: string) => Promise<void>;
  selectEpisode: (index: number, startAt?: number) => Promise<void>;
  retryEpisode: () => Promise<void>;
  selectQuality: (label: string) => Promise<void>;
  handleMediaReady: (url: string) => void;
  handleMediaError: (url: string) => void;
  clearQualityError: () => void;
  setPlaybackRate: (rate: number) => void;
  setVolume: (volume: number) => void;
  toggleMuted: () => void;
  setDanmaku: (patch: Partial<DanmakuPrefs>) => void;
  handleTimeUpdate: (current: number, duration: number) => void;
  handleEnded: () => void;
  handleError: () => void;
  flushHistory: () => void;
}

function persistHistory(force = false) {
  const state = usePlayerStore.getState();
  const meta = state.meta;
  const episode = state.episodes[state.episodeIndex];
  if (!state.seriesId || !meta || !episode) return;
  if (!Number.isFinite(state.position) || state.position < 1) return;
  const key = `${state.seriesId}:${episode.vid}`;
  const now = Date.now();
  if (!force && lastSavedKey === key && now - lastSavedAt < 4000) return;
  lastSavedAt = now;
  lastSavedKey = key;
  const duration = state.duration || episode.duration || 0;
  void libraryApi
    .saveHistory(
      {
        series_id: state.seriesId,
        title: meta.title,
        cover: meta.cover,
        abstract: meta.abstract,
        episode_cnt: meta.episode_cnt,
        episode_vid: episode.vid,
        episode_index: state.episodeIndex,
        position_ms: Math.round(state.position * 1000),
        duration_ms: Math.round(duration * 1000),
      },
      force,
    )
    .then(() => {
      window.dispatchEvent(new Event(HISTORY_CHANGED_EVENT));
    })
    .catch(() => {});
}

export const usePlayerStore = create<PlayerState>((set, get) => ({
  seriesId: null,
  meta: null,
  episodes: [],
  episodeIndex: 0,
  pendingIndex: null,
  pendingStartAt: 0,
  media: null,
  mediaNonce: 0,
  mediaStartAt: 0,
  preparing: false,
  preparingQuality: false,
  qualities: [],
  selectedQuality: initialPrefs.selectedQuality,
  currentQuality: "",
  qualityError: null,
  playbackRate: initialPrefs.playbackRate,
  volume: initialPrefs.volume,
  muted: initialPrefs.muted,
  danmaku: initialPrefs.danmaku,
  error: null,
  position: 0,
  duration: 0,

  ensureSeries: async (seriesId) => {
    const state = get();
    if (
      state.seriesId === seriesId &&
      (state.media || state.preparing)
    ) {
      return;
    }
    if (state.seriesId && state.seriesId !== seriesId) persistHistory(true);
    selectionSeq += 1;
    set({
      seriesId,
      meta: null,
      episodes: [],
      episodeIndex: 0,
      pendingIndex: null,
      pendingStartAt: 0,
      media: null,
      mediaNonce: state.mediaNonce + 1,
      mediaStartAt: 0,
      preparing: true,
      preparingQuality: false,
      qualities: [],
      currentQuality: "",
      qualityError: null,
      error: null,
      position: 0,
      duration: 0,
    });
    try {
      const [detail, history] = await Promise.all([
        hongguoApi.detail(seriesId),
        libraryApi.history(100).catch(() => [] as HistoryItem[]),
      ]);
      if (!detail) throw new Error("当前环境不支持访问数据接口");
      if (get().seriesId !== seriesId) return;
      if (detail.episodes.length === 0) {
        set({
          meta: detail.meta,
          episodes: [],
          pendingIndex: null,
          preparing: false,
          error: "该剧暂无可播放的分集",
        });
        return;
      }
      set({ meta: detail.meta, episodes: detail.episodes });
      const saved = (history ?? []).find((item) => item.series_id === seriesId);
      let startIndex = 0;
      let startAt = 0;
      if (saved && saved.position_ms > 0) {
        const index = detail.episodes.findIndex(
          (item) => item.vid === saved.episode_vid,
        );
        if (index >= 0) {
          startIndex = index;
          startAt = saved.position_ms / 1000;
        }
      }
      await get().selectEpisode(startIndex, startAt);
    } catch (reason) {
      if (get().seriesId !== seriesId) return;
      set({ preparing: false, error: errorText(reason) });
    }
  },

  selectEpisode: async (index, startAt = 0) => {
    const previous = get();
    const { episodes, seriesId, selectedQuality } = previous;
    const episode = episodes[index];
    if (!episode || !seriesId) return;
    if (
      index === previous.episodeIndex &&
      previous.media &&
      !previous.error &&
      !previous.preparing &&
      !previous.preparingQuality &&
      startAt === 0
    ) {
      return;
    }
    if (
      previous.preparing &&
      previous.pendingIndex === index &&
      previous.pendingStartAt === startAt
    ) {
      return;
    }
    const previousEpisode = previous.episodes[previous.episodeIndex];
    if (previousEpisode && previous.episodeIndex !== index) {
      persistHistory(true);
      const ratio =
        previous.duration > 0 ? previous.position / previous.duration : 0;
      if (ratio >= 0.9) {
        markWatched(seriesId, previous.episodeIndex);
      }
    }
    const token = ++selectionSeq;
    set({
      pendingIndex: index,
      pendingStartAt: startAt,
      preparing: true,
      preparingQuality: false,
      qualities: [],
      qualityError: null,
      error: null,
    });
    try {
      const qualitiesPromise = hongguoApi
        .qualities(episode.vid)
        .catch(() => [] as QualityOption[]);
      let media: PreparedMedia | undefined;
      if (!selectedQuality) {
        media = await hongguoApi.prepareStream(episode.vid);
      } else {
        try {
          media = await hongguoApi.prepareStream(
            episode.vid,
            selectedQuality,
          );
        } catch {
          if (token !== selectionSeq) return;
          media = await hongguoApi.prepareStream(episode.vid);
        }
      }
      if (!media) throw new Error("当前环境不支持视频播放");
      const current = get();
      if (current.seriesId !== seriesId || token !== selectionSeq) return;
      set({
        media,
        mediaNonce: current.mediaNonce + 1,
        mediaStartAt: startAt,
        qualities: [],
        pendingIndex: index,
        pendingStartAt: startAt,
        preparing: true,
        preparingQuality: false,
        error: null,
        qualityError: null,
      });
      void qualitiesPromise.then((list) => {
        const now = get();
        if (now.seriesId !== seriesId) return;
        const currentVid = now.episodes[now.episodeIndex]?.vid;
        const pendingVid =
          now.pendingIndex !== null
            ? now.episodes[now.pendingIndex]?.vid
            : "";
        if (currentVid === episode.vid || pendingVid === episode.vid) {
          set({ qualities: list });
        }
      });
    } catch (reason) {
      const current = get();
      if (current.seriesId !== seriesId || token !== selectionSeq) return;
      set({
        preparing: false,
        preparingQuality: false,
        error: errorText(reason),
      });
    }
  },

  retryEpisode: async () => {
    const { episodeIndex, pendingIndex, pendingStartAt, position } = get();
    lastSavedKey = "";
    const target = pendingIndex ?? episodeIndex;
    await get().selectEpisode(
      target,
      pendingIndex !== null ? pendingStartAt : position,
    );
  },

  selectQuality: async (label) => {
    const state = get();
    const episode = state.episodes[state.episodeIndex];
    if (!episode || !state.media || state.pendingIndex !== null) return;
    const nextLabel = label.trim();
    if (
      nextLabel === state.selectedQuality &&
      !state.qualityError &&
      !state.preparingQuality
    ) {
      return;
    }
    const seriesId = state.seriesId;
    const token = ++selectionSeq;
    const previousLabel = state.selectedQuality;
    set({
      selectedQuality: nextLabel,
      preparing: true,
      preparingQuality: true,
      qualityError: null,
      error: null,
    });
    writePrefs(get());
    try {
      const media = await hongguoApi.prepareStream(
        episode.vid,
        nextLabel || undefined,
      );
      if (!media) throw new Error("当前环境不支持视频播放");
      const current = get();
      if (
        current.seriesId !== seriesId ||
        token !== selectionSeq ||
        current.episodes[current.episodeIndex]?.vid !== episode.vid
      ) {
        return;
      }
      set({
        media,
        mediaNonce: current.mediaNonce + 1,
        mediaStartAt: -1,
        preparing: true,
        preparingQuality: true,
        error: null,
        qualityError: null,
      });
    } catch (reason) {
      const current = get();
      if (current.seriesId !== seriesId || token !== selectionSeq) return;
      set({
        selectedQuality: previousLabel,
        preparing: false,
        preparingQuality: false,
        qualityError: `画质切换失败：${errorText(reason)}`,
      });
      writePrefs(get());
    }
  },

  handleMediaReady: (url) => {
    const state = get();
    if (!state.media || state.media.url !== url) return;
    if (!state.preparing && !state.preparingQuality) return;
    const pendingIndex = state.pendingIndex;
    const startAt = state.mediaStartAt >= 0 ? state.mediaStartAt : state.position;
    if (pendingIndex !== null) {
      set({
        episodeIndex: pendingIndex,
        pendingIndex: null,
        pendingStartAt: 0,
        preparing: false,
        preparingQuality: false,
        position: startAt,
        duration: 0,
        currentQuality: state.media.definition,
        qualityError: null,
        error: null,
      });
      prefetchEpisode(
        state.episodes[pendingIndex + 1],
        state.selectedQuality,
      );
    } else {
      set({
        preparing: false,
        preparingQuality: false,
        position: startAt,
        currentQuality: state.media.definition,
        qualityError: null,
      });
    }
  },

  handleMediaError: (url) => {
    const state = get();
    if (!state.media || state.media.url !== url) return;
    if (state.pendingIndex !== null) {
      set({
        preparing: false,
        preparingQuality: false,
        error: "视频加载失败，请重试",
      });
      return;
    }
    if (state.preparingQuality) {
      const actual = state.currentQuality;
      const canRestoreActual = state.qualities.some(
        (item) => item.label === actual,
      );
      set({
        preparing: false,
        preparingQuality: false,
        selectedQuality: canRestoreActual ? actual : "",
        qualityError: "该画质播放失败，已保留当前画质",
      });
      writePrefs(get());
      return;
    }
    set({
      preparing: false,
      preparingQuality: false,
      error: "视频加载失败，请重试",
    });
  },

  clearQualityError: () => {
    set({ qualityError: null });
  },

  setPlaybackRate: (rate) => {
    if (!(PLAYBACK_RATES as readonly number[]).includes(rate)) return;
    set({ playbackRate: rate });
    writePrefs(get());
  },

  setVolume: (volume) => {
    const next = clampNumber(volume, 0, 1, get().volume);
    set({ volume: next, muted: next <= 0 ? true : false });
    writePrefs(get());
  },

  toggleMuted: () => {
    set({ muted: !get().muted });
    writePrefs(get());
  },

  setDanmaku: (patch) => {
    const current = get().danmaku;
    const next: DanmakuPrefs = {
      ...current,
      ...patch,
    };
    if (patch.opacity !== undefined) {
      next.opacity = clampNumber(patch.opacity, 0.2, 1, current.opacity);
    }
    if (patch.fontSize !== undefined) {
      next.fontSize = Math.round(
        clampNumber(patch.fontSize, 14, 34, current.fontSize),
      );
    }
    if (patch.area !== undefined) {
      next.area = Math.round(clampNumber(patch.area, 20, 100, current.area));
    }
    if (patch.blockedWords !== undefined) {
      next.blockedWords = sanitizeBlockedWords(patch.blockedWords);
    }
    set({ danmaku: next });
    writePrefs(get());
  },

  handleTimeUpdate: (current, duration) => {
    set({
      position: Number.isFinite(current) ? current : 0,
      duration: Number.isFinite(duration) ? duration : 0,
    });
    persistHistory(false);
  },

  handleEnded: () => {
    const { episodeIndex, episodes, seriesId, preparing } = get();
    if (preparing) return;
    if (seriesId) markWatched(seriesId, episodeIndex);
    if (episodeIndex + 1 < episodes.length) {
      void get().selectEpisode(episodeIndex + 1, 0);
    } else {
      persistHistory(true);
    }
  },

  handleError: () => {
    set({ error: "视频加载失败，请重试", preparing: false });
  },

  flushHistory: () => {
    persistHistory(true);
  },
}));
