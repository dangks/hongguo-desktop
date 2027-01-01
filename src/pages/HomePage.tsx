import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Loader2 } from "lucide-react";
import clsx from "clsx";
import SeriesCard from "../components/SeriesCard";
import { hongguoApi, type FilterOption, type SeriesItem } from "../lib/api";
import { useWatchProgress } from "../lib/useWatchProgress";

const GENRES = [
  { key: "short_play", label: "短剧" },
  { key: "comic_series", label: "漫剧" },
  { key: "ai_series", label: "AI 短剧" },
];

const PAGE_SIZE = 18;

export default function HomePage() {
  const navigate = useNavigate();
  const watchProgress = useWatchProgress();
  const [genre, setGenre] = useState("short_play");
  const [onlyToday, setOnlyToday] = useState(false);
  const [themeOptions, setThemeOptions] = useState<FilterOption[]>([]);
  const [theme, setTheme] = useState("");
  const [items, setItems] = useState<SeriesItem[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [nextOffset, setNextOffset] = useState(0);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState("");
  const requestId = useRef(0);

  const load = useCallback(
    async (reset: boolean) => {
      const id = ++requestId.current;
      const offset = reset ? 0 : nextOffset;
      if (reset) {
        setLoading(true);
        setError("");
      } else {
        setLoadingMore(true);
      }
      try {
        const page = await hongguoApi.home(
          genre,
          genre === "short_play" && onlyToday,
          PAGE_SIZE,
          offset,
          theme || undefined,
        );
        if (id !== requestId.current || !page) return;
        setItems((prev) => {
          if (reset) return page.items;
          const seen = new Set(prev.map((item) => item.series_id));
          return [...prev, ...page.items.filter((item) => !seen.has(item.series_id))];
        });
        setHasMore(page.has_more);
        setNextOffset(page.next_offset);
      } catch (reason) {
        if (id !== requestId.current) return;
        setError(reason instanceof Error ? reason.message : String(reason));
        if (reset) setItems([]);
      } finally {
        if (id === requestId.current) {
          setLoading(false);
          setLoadingMore(false);
        }
      }
    },
    [genre, onlyToday, nextOffset, theme],
  );

  useEffect(() => {
    void load(true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [genre, onlyToday, theme]);

  useEffect(() => {
    let cancelled = false;
    setTheme("");
    setThemeOptions([]);
    void hongguoApi
      .homeFilters(genre)
      .then((groups) => {
        if (cancelled) return;
        const list = groups ?? [];
        const target =
          list.find((group) => group.row_type.includes("theme")) ??
          list.find((group) => group.row_name.includes("题材")) ??
          null;
        setThemeOptions(target?.items ?? []);
      })
      .catch(() => {
        if (!cancelled) setThemeOptions([]);
      });
    return () => {
      cancelled = true;
    };
  }, [genre]);

  return (
    <section className="flex h-full flex-col p-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold">发现好剧</h1>
          <p className="mt-1 text-sm text-hg-muted">
            精选热门短剧，点击卡片即可播放。
          </p>
        </div>
        <div className="flex items-center gap-2">
          {GENRES.map((item) => (
            <button
              key={item.key}
              type="button"
              onClick={() => {
                setGenre(item.key);
                if (item.key !== "short_play") setOnlyToday(false);
              }}
              className={clsx(
                "rounded-lg px-3 py-1.5 text-xs font-medium transition-colors",
                genre === item.key
                  ? "bg-hg-accent text-white"
                  : "border border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
              )}
            >
              {item.label}
            </button>
          ))}
          {genre === "short_play" && (
            <button
              type="button"
              onClick={() => setOnlyToday((prev) => !prev)}
              className={clsx(
                "rounded-lg px-3 py-1.5 text-xs font-medium transition-colors",
                onlyToday
                  ? "bg-hg-accent/20 text-hg-accent"
                  : "border border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
              )}
            >
              今日上新
            </button>
          )}
        </div>
      </header>

      {themeOptions.length > 0 && (
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <span className="text-xs text-hg-muted">题材</span>
          <button
            type="button"
            onClick={() => setTheme("")}
            className={clsx(
              "rounded-full px-2.5 py-1 text-xs transition-colors",
              theme === ""
                ? "bg-hg-accent text-white"
                : "border border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
            )}
          >
            全部
          </button>
          {themeOptions.map((option) => (
            <button
              key={option.id}
              type="button"
              onClick={() => setTheme(option.id)}
              className={clsx(
                "rounded-full px-2.5 py-1 text-xs transition-colors",
                theme === option.id
                  ? "bg-hg-accent text-white"
                  : "border border-hg-border bg-hg-panel-2 text-hg-muted hover:text-hg-text",
              )}
            >
              {option.name}
            </button>
          ))}
        </div>
      )}

      {loading ? (
        <div className="mt-6 flex flex-1 items-center justify-center gap-2 text-sm text-hg-muted">
          <Loader2 size={16} className="animate-spin" />
          正在加载推荐内容…
        </div>
      ) : error ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          <p className="max-w-md text-center">{error}</p>
          <button
            type="button"
            onClick={() => void load(true)}
            className="rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white hover:bg-hg-accent/90"
          >
            重新加载
          </button>
        </div>
      ) : items.length === 0 ? (
        <div className="mt-6 flex flex-1 items-center justify-center rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          暂无内容
        </div>
      ) : (
        <>
          <div className="mt-5 grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 2xl:grid-cols-6">
            {items.map((item) => (
              <SeriesCard
                key={item.series_id}
                item={item}
                progress={watchProgress[item.series_id]}
                onOpen={(selected) => navigate(`/play/${selected.series_id}`)}
              />
            ))}
          </div>
          {(hasMore || loadingMore) && (
            <div className="flex justify-center py-6">
              <button
                type="button"
                disabled={loadingMore}
                onClick={() => void load(false)}
                className="flex items-center gap-2 rounded-lg border border-hg-border bg-hg-panel-2 px-4 py-2 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-60"
              >
                {loadingMore && <Loader2 size={13} className="animate-spin" />}
                {loadingMore ? "加载中…" : "加载更多"}
              </button>
            </div>
          )}
        </>
      )}
    </section>
  );
}
