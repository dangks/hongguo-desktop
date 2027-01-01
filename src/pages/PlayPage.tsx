import { useCallback, useEffect, useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import {
  Bookmark,
  BookmarkCheck,
  ChevronLeft,
  Loader2,
  Maximize2,
  Play,
  RotateCcw,
  Star,
} from "lucide-react";
import clsx from "clsx";
import StageVideo from "../components/StageVideo";
import { refreshCloudHistory } from "../lib/account";
import { libraryApi } from "../lib/api";
import {
  FAVORITES_CHANGED_EVENT,
  LIBRARY_CHANGED_EVENT,
  WATCH_LATER_CHANGED_EVENT,
} from "../lib/events";
import { seriesItemFromMeta } from "../lib/series";
import { usePlayerStore } from "../stores/playerStore";
import { useWindowStore } from "../stores/windowStore";

export default function PlayPage() {
  const { seriesId = "" } = useParams();
  const navigate = useNavigate();
  const setMini = useWindowStore((state) => state.setMini);

  const meta = usePlayerStore((state) => state.meta);
  const episodes = usePlayerStore((state) => state.episodes);
  const episodeIndex = usePlayerStore((state) => state.episodeIndex);
  const pendingIndex = usePlayerStore((state) => state.pendingIndex);
  const preparing = usePlayerStore((state) => state.preparing);
  const error = usePlayerStore((state) => state.error);
  const ensureSeries = usePlayerStore((state) => state.ensureSeries);
  const selectEpisode = usePlayerStore((state) => state.selectEpisode);
  const retryEpisode = usePlayerStore((state) => state.retryEpisode);

  const [favorite, setFavorite] = useState(false);
  const [favoriteBusy, setFavoriteBusy] = useState(false);
  const [watchLater, setWatchLater] = useState(false);
  const [watchLaterBusy, setWatchLaterBusy] = useState(false);
  const [actionError, setActionError] = useState("");
  const [watched, setWatched] = useState<Set<number>>(new Set());

  useEffect(() => {
    if (seriesId) void ensureSeries(seriesId);
  }, [seriesId, ensureSeries]);

  useEffect(() => {
    if (seriesId) void refreshCloudHistory().catch(() => {});
  }, [seriesId]);

  const refreshFavorite = useCallback(async () => {
    if (!seriesId) return;
    try {
      const list = await libraryApi.favorites();
      setFavorite((list ?? []).some((item) => item.series_id === seriesId));
    } catch {
      setFavorite(false);
    }
  }, [seriesId]);

  const refreshWatchLater = useCallback(async () => {
    if (!seriesId) return;
    try {
      const list = await libraryApi.watchLater();
      setWatchLater((list ?? []).some((item) => item.series_id === seriesId));
    } catch {
      setWatchLater(false);
    }
  }, [seriesId]);

  useEffect(() => {
    setActionError("");
    setWatched(new Set());
    void refreshFavorite();
    void refreshWatchLater();
  }, [refreshFavorite, refreshWatchLater]);

  useEffect(() => {
    const refresh = () => {
      void refreshFavorite();
      void refreshWatchLater();
    };
    window.addEventListener(LIBRARY_CHANGED_EVENT, refresh);
    window.addEventListener(FAVORITES_CHANGED_EVENT, refresh);
    window.addEventListener(WATCH_LATER_CHANGED_EVENT, refresh);
    return () => {
      window.removeEventListener(LIBRARY_CHANGED_EVENT, refresh);
      window.removeEventListener(FAVORITES_CHANGED_EVENT, refresh);
      window.removeEventListener(WATCH_LATER_CHANGED_EVENT, refresh);
    };
  }, [refreshFavorite, refreshWatchLater]);

  useEffect(() => {
    let cancelled = false;
    if (!seriesId) {
      setWatched(new Set());
      return;
    }
    void libraryApi
      .watchedList(seriesId)
      .then((list) => {
        if (!cancelled) setWatched(new Set(list ?? []));
      })
      .catch(() => {
        if (!cancelled) setWatched(new Set());
      });
    return () => {
      cancelled = true;
    };
  }, [seriesId, episodeIndex]);

  const toggleFavorite = async () => {
    if (!meta || favoriteBusy) return;
    if (favorite && !window.confirm(`确定取消收藏《${meta.title}》吗？`)) return;
    setFavoriteBusy(true);
    setActionError("");
    try {
      if (favorite) {
        await libraryApi.removeFavorite(meta.series_id);
        setFavorite(false);
      } else {
        await libraryApi.saveFavorite({
          series_id: meta.series_id,
          title: meta.title,
          cover: meta.cover || "",
          meta_json: JSON.stringify(seriesItemFromMeta(meta)),
        });
        setFavorite(true);
      }
      window.dispatchEvent(new Event(FAVORITES_CHANGED_EVENT));
      window.dispatchEvent(new Event(LIBRARY_CHANGED_EVENT));
    } catch (reason) {
      setActionError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setFavoriteBusy(false);
    }
  };

  const toggleWatchLater = async () => {
    if (!meta || watchLaterBusy) return;
    if (
      watchLater &&
      !window.confirm(`确定将《${meta.title}》移出稍后再看吗？`)
    ) {
      return;
    }
    setWatchLaterBusy(true);
    setActionError("");
    try {
      if (watchLater) {
        await libraryApi.removeWatchLater(meta.series_id);
        setWatchLater(false);
      } else {
        await libraryApi.saveWatchLater({
          series_id: meta.series_id,
          title: meta.title,
          cover: meta.cover || "",
          meta_json: JSON.stringify(seriesItemFromMeta(meta)),
        });
        setWatchLater(true);
      }
      window.dispatchEvent(new Event(WATCH_LATER_CHANGED_EVENT));
    } catch (reason) {
      setActionError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setWatchLaterBusy(false);
    }
  };

  const episode = episodes[episodeIndex];

  return (
    <section className="mx-auto flex h-full w-full max-w-6xl flex-col gap-4 p-5">
      <header className="flex items-center gap-3">
        <button
          type="button"
          onClick={() => navigate(-1)}
          className="flex h-8 w-8 items-center justify-center rounded-lg border border-hg-border bg-hg-panel-2 text-hg-muted transition-colors hover:text-hg-text"
          title="返回"
          aria-label="返回"
        >
          <ChevronLeft size={17} />
        </button>
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-lg font-semibold">
            {meta?.title || "正在加载剧集…"}
          </h1>
          <p className="truncate text-xs text-hg-muted">
            {episode ? `第 ${episodeIndex + 1} 集` : " "}
            {meta?.category?.length ? ` · ${meta.category.slice(0, 3).join(" · ")}` : ""}
            {meta?.episode_cnt ? ` · 全 ${meta.episode_cnt} 集` : ""}
          </p>
        </div>
        <button
          type="button"
          disabled={!meta || favoriteBusy}
          onClick={() => void toggleFavorite()}
          title={favorite ? "取消收藏" : "收藏"}
          className={clsx(
            "flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs transition-colors disabled:opacity-50",
            favorite
              ? "border-hg-accent/60 bg-hg-accent/15 text-hg-accent"
              : "border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
          )}
        >
          <Star size={14} fill={favorite ? "currentColor" : "none"} />
          {favorite ? "已收藏" : "收藏"}
        </button>
        <button
          type="button"
          disabled={!meta || watchLaterBusy}
          onClick={() => void toggleWatchLater()}
          title={watchLater ? "移出稍后再看" : "稍后再看"}
          className={clsx(
            "flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs transition-colors disabled:opacity-50",
            watchLater
              ? "border-emerald-400/60 bg-emerald-400/15 text-emerald-300"
              : "border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
          )}
        >
          {watchLater ? <BookmarkCheck size={14} /> : <Bookmark size={14} />}
          {watchLater ? "已稍后再看" : "稍后再看"}
        </button>
        <button
          type="button"
          onClick={() => void setMini(true)}
          className="flex items-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60"
        >
          <Maximize2 size={14} />
          小窗播放
        </button>
      </header>
      {actionError && (
        <p className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-400">
          {actionError}
        </p>
      )}

      <div className="flex min-h-0 flex-1 gap-4">
        <div className="relative flex min-w-0 flex-1 items-center justify-center overflow-hidden rounded-2xl bg-black">
          {episodes.length > 0 ? (
            <>
              <StageVideo className="h-full w-full bg-black object-contain" />
              {preparing && (
                <div className="absolute inset-0 flex items-center justify-center bg-black/55 text-xs text-white backdrop-blur-[2px]">
                  <Loader2 size={18} className="mr-2 animate-spin" />
                  {pendingIndex !== null
                    ? `正在加载第 ${pendingIndex + 1} 集…`
                    : "正在解析并解密视频…"}
                </div>
              )}
              {!preparing && error && (
                <div className="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-black/85 px-6 text-center text-sm text-hg-muted">
                  <p>{error}</p>
                  <button
                    type="button"
                    onClick={() => void retryEpisode()}
                    className="flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white hover:bg-hg-accent/90"
                  >
                    <RotateCcw size={13} />
                    重试
                  </button>
                </div>
              )}
            </>
          ) : preparing ? (
            <div className="flex flex-col items-center gap-2 text-sm text-hg-muted">
              <Loader2 size={22} className="animate-spin" />
              正在解析并解密视频…
            </div>
          ) : error ? (
            <div className="flex flex-col items-center gap-3 px-6 text-center text-sm text-hg-muted">
              <p>{error}</p>
              <button
                type="button"
                onClick={() => void retryEpisode()}
                className="flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white hover:bg-hg-accent/90"
              >
                <RotateCcw size={13} />
                重试
              </button>
            </div>
          ) : (
            <div className="flex flex-col items-center gap-2 text-sm text-hg-muted">
              <Play size={26} className="opacity-50" />
              选择分集开始播放
            </div>
          )}
        </div>

        <aside className="flex w-[264px] shrink-0 flex-col rounded-2xl border border-hg-border bg-hg-panel/60">
          <div className="flex items-center justify-between border-b border-hg-border px-4 py-3">
            <span className="text-sm font-medium">选集</span>
            <span className="text-xs text-hg-muted">
              {episodes.length > 0 ? `共 ${episodes.length} 集` : ""}
            </span>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto p-3">
            {episodes.length === 0 ? (
              <p className="px-1 py-6 text-center text-xs text-hg-muted">
                {preparing ? "正在加载分集…" : "暂无分集"}
              </p>
            ) : (
              <div className="grid grid-cols-5 gap-1.5">
                {episodes.map((item, index) => {
                  const isCurrent = index === episodeIndex;
                  const isPending = pendingIndex === index && !isCurrent;
                  const isWatched = watched.has(index);
                  return (
                    <button
                      key={item.vid || index}
                      type="button"
                      disabled={preparing && (isCurrent || isPending)}
                      onClick={() => void selectEpisode(index, 0)}
                      title={
                        isPending
                          ? `第 ${index + 1} 集 · 正在加载`
                          : isCurrent
                            ? `第 ${index + 1} 集 · 正在播放`
                            : isWatched
                              ? `第 ${index + 1} 集 · 已看`
                              : `第 ${index + 1} 集 · 未看`
                      }
                      className={clsx(
                        "rounded-md py-1.5 text-xs transition-colors",
                        isCurrent
                          ? "bg-hg-accent font-semibold text-white shadow-sm shadow-hg-accent/30"
                          : isPending
                            ? "animate-pulse bg-hg-accent/20 font-medium text-hg-accent ring-1 ring-inset ring-hg-accent/70"
                            : isWatched
                              ? "bg-emerald-400/20 font-medium text-emerald-300 ring-1 ring-inset ring-emerald-400/60 hover:bg-emerald-400/30"
                              : "bg-hg-panel-2 font-medium text-hg-text ring-1 ring-inset ring-hg-border hover:bg-white/10 hover:text-white",
                      )}
                    >
                      {index + 1}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
          {meta?.abstract && (
            <div className="border-t border-hg-border px-4 py-3">
              <p className="line-clamp-4 text-[11px] leading-5 text-hg-muted">
                {meta.abstract}
              </p>
            </div>
          )}
        </aside>
      </div>
    </section>
  );
}
