import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
} from "react";
import { useNavigate } from "react-router-dom";
import { Loader2, Search, X } from "lucide-react";
import clsx from "clsx";
import SeriesCard from "../components/SeriesCard";
import {
  hongguoApi,
  libraryApi,
  type FilterOption,
  type SeriesItem,
} from "../lib/api";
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
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchInput, setSearchInput] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [searchItems, setSearchItems] = useState<SeriesItem[]>([]);
  const [searchHasMore, setSearchHasMore] = useState(false);
  const [searchNextOffset, setSearchNextOffset] = useState(0);
  const [searchLoading, setSearchLoading] = useState(false);
  const [searchLoadingMore, setSearchLoadingMore] = useState(false);
  const [searchError, setSearchError] = useState("");
  const searchRequestId = useRef(0);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const searching = searchQuery !== "";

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

  useEffect(() => {
    if (!searchOpen) return;
    const frame = window.requestAnimationFrame(() => {
      searchInputRef.current?.focus();
    });
    return () => window.cancelAnimationFrame(frame);
  }, [searchOpen]);

  const resetSearch = useCallback((close: boolean) => {
    searchRequestId.current += 1;
    setSearchInput("");
    setSearchQuery("");
    setSearchItems([]);
    setSearchHasMore(false);
    setSearchNextOffset(0);
    setSearchLoading(false);
    setSearchLoadingMore(false);
    setSearchError("");
    if (close) setSearchOpen(false);
  }, []);

  const runSearch = useCallback(
    async (keyword: string, reset: boolean, offset = 0) => {
      const id = ++searchRequestId.current;
      if (reset) {
        setSearchQuery(keyword);
        setSearchLoading(true);
        setSearchLoadingMore(false);
        setSearchError("");
        setSearchItems([]);
        setSearchHasMore(false);
        setSearchNextOffset(0);
      } else {
        setSearchLoadingMore(true);
        setSearchError("");
      }
      try {
        const page = await hongguoApi.search(
          keyword,
          PAGE_SIZE,
          reset ? 0 : offset,
        );
        if (id !== searchRequestId.current) return;
        if (!page) {
          if (reset) {
            setSearchItems([]);
            setSearchHasMore(false);
            setSearchNextOffset(0);
          }
          return;
        }
        setSearchItems((prev) => {
          if (reset) return page.items;
          const seen = new Set(prev.map((item) => item.series_id));
          return [
            ...prev,
            ...page.items.filter((item) => !seen.has(item.series_id)),
          ];
        });
        setSearchHasMore(page.has_more);
        setSearchNextOffset(page.next_offset);
      } catch (reason) {
        if (id !== searchRequestId.current) return;
        setSearchError(reason instanceof Error ? reason.message : String(reason));
        if (reset) setSearchItems([]);
      } finally {
        if (id === searchRequestId.current) {
          setSearchLoading(false);
          setSearchLoadingMore(false);
        }
      }
    },
    [],
  );

  const handleSearchSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const keyword = searchInput.trim();
    if (!keyword) {
      if (searchQuery) resetSearch(false);
      return;
    }
    if (keyword !== searchInput) setSearchInput(keyword);
    void libraryApi.addSearchHistory(keyword).catch(() => {});
    void runSearch(keyword, true);
  };

  const handleSearchInputChange = (value: string) => {
    setSearchInput(value);
    if (!value.trim() && searchQuery) resetSearch(false);
  };

  return (
    <section className="flex h-full flex-col p-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold">发现好剧</h1>
          <p className="mt-1 text-sm text-hg-muted">
            精选热门短剧，点击卡片即可播放。
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {searchOpen ? (
            <form onSubmit={handleSearchSubmit} className="flex items-center gap-2">
              <div className="relative">
                <Search
                  size={14}
                  className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-hg-muted"
                />
                <input
                  ref={searchInputRef}
                  value={searchInput}
                  onChange={(event) =>
                    handleSearchInputChange(event.target.value)
                  }
                  placeholder="搜索剧名、演员或关键词"
                  aria-label="搜索短剧"
                  className="w-[260px] max-w-[60vw] rounded-lg border border-hg-border bg-hg-panel-2 py-1.5 pl-8 pr-8 text-xs text-hg-text outline-none transition-colors placeholder:text-hg-muted/70 focus:border-hg-accent/60"
                />
                <button
                  type="button"
                  onClick={() => resetSearch(true)}
                  title="清空并关闭搜索"
                  aria-label="清空并关闭搜索"
                  className="absolute right-2 top-1/2 flex h-4 w-4 -translate-y-1/2 items-center justify-center rounded text-hg-muted transition-colors hover:bg-white/10 hover:text-hg-text"
                >
                  <X size={12} />
                </button>
              </div>
              <button
                type="submit"
                disabled={!searchInput.trim()}
                className="rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90 disabled:opacity-50"
              >
                搜索
              </button>
            </form>
          ) : (
            <>
              <button
                type="button"
                onClick={() => setSearchOpen(true)}
                className="flex items-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs font-medium text-hg-text transition-colors hover:border-hg-accent/60"
              >
                <Search size={14} />
                搜索
              </button>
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
            </>
          )}
        </div>
      </header>

      {!searchOpen && themeOptions.length > 0 && (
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

      {searching ? (
        searchLoading ? (
          <div className="mt-6 flex flex-1 items-center justify-center gap-2 text-sm text-hg-muted">
            <Loader2 size={16} className="animate-spin" />
            正在搜索「{searchQuery}」…
          </div>
        ) : searchError && searchItems.length === 0 ? (
          <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
            <p className="max-w-md text-center">{searchError}</p>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void runSearch(searchQuery, true)}
                className="rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white hover:bg-hg-accent/90"
              >
                重试
              </button>
              <button
                type="button"
                onClick={() => resetSearch(false)}
                className="rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60"
              >
                返回推荐
              </button>
            </div>
          </div>
        ) : searchItems.length === 0 ? (
          <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
            <p>没有找到与「{searchQuery}」相关的短剧</p>
            <button
              type="button"
              onClick={() => resetSearch(false)}
              className="rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60"
            >
              返回推荐
            </button>
          </div>
        ) : (
          <>
            <div className="mt-5 flex items-center justify-between gap-3">
              <p className="truncate text-xs text-hg-muted">
                搜索「{searchQuery}」的结果
              </p>
              <button
                type="button"
                onClick={() => resetSearch(false)}
                className="shrink-0 text-[11px] text-hg-muted transition-colors hover:text-hg-text"
              >
                清除搜索
              </button>
            </div>
            {searchError && (
              <p className="mt-3 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-400">
                {searchError}
              </p>
            )}
            <div className="mt-4 grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 2xl:grid-cols-6">
              {searchItems.map((item) => (
                <SeriesCard
                  key={item.series_id}
                  item={item}
                  progress={watchProgress[item.series_id]}
                  onOpen={(selected) => navigate(`/play/${selected.series_id}`)}
                />
              ))}
            </div>
            {(searchHasMore || searchLoadingMore) && (
              <div className="flex justify-center py-6">
                <button
                  type="button"
                  disabled={searchLoadingMore}
                  onClick={() =>
                    void runSearch(searchQuery, false, searchNextOffset)
                  }
                  className="flex items-center gap-2 rounded-lg border border-hg-border bg-hg-panel-2 px-4 py-2 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-60"
                >
                  {searchLoadingMore && (
                    <Loader2 size={13} className="animate-spin" />
                  )}
                  {searchLoadingMore ? "加载中…" : "加载更多"}
                </button>
              </div>
            )}
          </>
        )
      ) : loading ? (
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
