import { create } from "zustand";
import {
  hongguoApi,
  libraryApi,
  type Episode,
  type HistoryItem,
  type PreparedMedia,
  type SeriesMeta,
} from "../lib/api";
import { HISTORY_CHANGED_EVENT } from "../lib/events";

function errorText(reason: unknown): string {
  const raw = reason instanceof Error ? reason.message : String(reason ?? "");
  return raw || "操作失败，请稍后重试";
}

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

function prefetchEpisode(episode: Episode | undefined) {
  if (!episode?.vid) return;
  void hongguoApi.prefetchStream(episode.vid).catch(() => {});
}

interface PlayerState {
  seriesId: string | null;
  meta: SeriesMeta | null;
  episodes: Episode[];
  episodeIndex: number;
  pendingIndex: number | null;
  pendingStartAt: number;
  media: PreparedMedia | null;
  preparing: boolean;
  error: string | null;
  position: number;
  duration: number;
  ensureSeries: (seriesId: string) => Promise<void>;
  selectEpisode: (index: number, startAt?: number) => Promise<void>;
  retryEpisode: () => Promise<void>;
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
    .saveHistory({
      series_id: state.seriesId,
      title: meta.title,
      cover: meta.cover,
      abstract: meta.abstract,
      episode_cnt: meta.episode_cnt,
      episode_vid: episode.vid,
      episode_index: state.episodeIndex,
      position_ms: Math.round(state.position * 1000),
      duration_ms: Math.round(duration * 1000),
    }, force)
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
  preparing: false,
  error: null,
  position: 0,
  duration: 0,

  ensureSeries: async (seriesId) => {
    const state = get();
    if (state.seriesId === seriesId && (state.media || state.preparing)) return;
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
      preparing: true,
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
    const { episodes, seriesId } = previous;
    const episode = episodes[index];
    if (!episode || !seriesId) return;
    if (
      index === previous.episodeIndex &&
      previous.media &&
      !previous.error &&
      startAt === 0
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
      error: null,
    });
    try {
      const media = await hongguoApi.prepareStream(episode.vid);
      if (!media) throw new Error("当前环境不支持视频播放");
      const current = get();
      if (current.seriesId !== seriesId || token !== selectionSeq) return;
      set({
        episodeIndex: index,
        pendingIndex: null,
        pendingStartAt: 0,
        media,
        preparing: false,
        error: null,
        position: startAt,
        duration: 0,
      });
      prefetchEpisode(episodes[index + 1]);
    } catch (reason) {
      const current = get();
      if (current.seriesId !== seriesId || token !== selectionSeq) return;
      set({ preparing: false, error: errorText(reason) });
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

  handleTimeUpdate: (current, duration) => {
    set({
      position: Number.isFinite(current) ? current : 0,
      duration: Number.isFinite(duration) ? duration : 0,
    });
    persistHistory(false);
  },

  handleEnded: () => {
    const { episodeIndex, episodes, seriesId } = get();
    if (seriesId) markWatched(seriesId, episodeIndex);
    if (episodeIndex + 1 < episodes.length) {
      void get().selectEpisode(episodeIndex + 1, 0);
    } else {
      persistHistory(true);
    }
  },

  handleError: () => {
    set({ error: "视频加载失败，请重试" });
  },

  flushHistory: () => {
    persistHistory(true);
  },
}));
