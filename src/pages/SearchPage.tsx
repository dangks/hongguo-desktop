import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { useNavigate } from "react-router-dom";
import { Loader2, Search, X } from "lucide-react";
import { confirmAction } from "../components/ConfirmDialog";
import SeriesCard from "../components/SeriesCard";
import { hongguoApi, libraryApi, type SearchHistoryItem, type SeriesItem } from "../lib/api";
import { useWatchProgress } from "../lib/useWatchProgress";

const PAGE_SIZE = 20;

export default function SearchPage() {
  const navigate = useNavigate();
  const watchProgress = useWatchProgress();
  const [input, setInput] = useState("");
  const [submitted, setSubmitted] = useState("");
  const [items, setItems] = useState<SeriesItem[]>([]);
  const [hasMore, setHasMore] = useState(false);
  const [nextOffset, setNextOffset] = useState(0);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState("");
  const [searched, setSearched] = useState(false);
  const [history, setHistory] = useState<SearchHistoryItem[]>([]);
  const requestId = useRef(0);

  const loadHistory = useCallback(async () => {
    try {
      const list = await libraryApi.searchHistory(20);
      setHistory(list ?? []);
    } catch {
      setHistory([]);
    }
  }, []);

  useEffect(() => {
    void loadHistory();
  }, [loadHistory]);

  const remember = useCallback(
    (keyword: string) => {
      void libraryApi
        .addSearchHistory(keyword)
        .then(() => loadHistory())
        .catch(() => {});
    },
    [loadHistory],
  );

  const runSearch = useCallback(
    async (query: string, reset: boolean, offset = 0) => {
      const keyword = query.trim();
      if (!keyword) return;
      const id = ++requestId.current;
      if (reset) {
        setLoading(true);
        setError("");
        setItems([]);
        setSubmitted(keyword);
        setSearched(true);
        setHasMore(false);
        setNextOffset(0);
      } else {
        setLoadingMore(true);
      }
      try {
        const page = await hongguoApi.search(keyword, PAGE_SIZE, reset ? 0 : offset);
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
      } finally {
        if (id === requestId.current) {
          setLoading(false);
          setLoadingMore(false);
        }
      }
    },
    [],
  );

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    const keyword = input.trim();
    if (!keyword) return;
    remember(keyword);
    void runSearch(keyword, true);
  };

  const searchFromHistory = (keyword: string) => {
    setInput(keyword);
    remember(keyword);
    void runSearch(keyword, true);
  };

  const removeHistory = async (keyword: string) => {
    const confirmed = await confirmAction({
      title: "移除搜索记录",
      description: `确定移除搜索记录「${keyword}」吗？`,
      confirmText: "移除",
    });
    if (!confirmed) return;
    try {
      await libraryApi.removeSearchHistory(keyword);
      setHistory((prev) => prev.filter((item) => item.query !== keyword));
    } catch {
      // ignore
    }
  };

  const clearHistory = async () => {
    const confirmed = await confirmAction({
      title: "清空搜索记录",
      description: "确定清空全部搜索记录吗？此操作无法恢复。",
      confirmText: "清空",
    });
    if (!confirmed) return;
    try {
      await libraryApi.clearSearchHistory();
      setHistory([]);
    } catch {
      // ignore
    }
  };

  return (
    <section className="flex h-full flex-col p-6">
      <header>
        <h1 className="text-xl font-semibold">搜索</h1>
        <p className="mt-1 text-sm text-hg-muted">
          通过剧名、演员或关键词查找短剧。
        </p>
      </header>
      <form onSubmit={handleSubmit} className="relative mt-5 max-w-xl">
        <Search
          size={16}
          className="absolute left-3 top-1/2 -translate-y-1/2 text-hg-muted"
        />
        <input
          value={input}
          onChange={(event) => setInput(event.target.value)}
          placeholder="输入剧名或关键词后回车搜索"
          className="w-full rounded-xl border border-hg-border bg-hg-panel py-2.5 pl-9 pr-20 text-sm text-hg-text outline-none placeholder:text-hg-muted/70 focus:border-hg-accent/60"
        />
        <button
          type="submit"
          disabled={loading || !input.trim()}
          className="absolute right-2 top-1/2 -translate-y-1/2 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90 disabled:opacity-50"
        >
          搜索
        </button>
      </form>

      {history.length > 0 && (
        <div className="mt-4 max-w-xl">
          <div className="flex items-center justify-between">
            <span className="text-xs text-hg-muted">最近搜索</span>
            <button
              type="button"
              onClick={() => void clearHistory()}
              className="text-[11px] text-hg-muted/70 transition-colors hover:text-hg-text"
            >
              清空
            </button>
          </div>
          <div className="mt-2 flex flex-wrap gap-1.5">
            {history.map((item) => (
              <span
                key={item.query}
                className="inline-flex items-center overflow-hidden rounded-full border border-hg-border bg-hg-panel-2 text-xs text-hg-text"
              >
                <button
                  type="button"
                  onClick={() => searchFromHistory(item.query)}
                  className="max-w-[180px] truncate py-1 pl-3 pr-2 hover:text-hg-accent"
                >
                  {item.query}
                </button>
                <button
                  type="button"
                  onClick={() => void removeHistory(item.query)}
                  title="移除"
                  aria-label={`移除搜索记录 ${item.query}`}
                  className="py-1 pl-1 pr-2 text-hg-muted hover:text-red-400"
                >
                  <X size={12} />
                </button>
              </span>
            ))}
          </div>
        </div>
      )}

      {loading ? (
        <div className="mt-6 flex flex-1 items-center justify-center gap-2 text-sm text-hg-muted">
          <Loader2 size={16} className="animate-spin" />
          正在搜索「{submitted}」…
        </div>
      ) : error ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          <p className="max-w-md text-center">{error}</p>
          <button
            type="button"
            onClick={() => void runSearch(submitted, true)}
            className="rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white hover:bg-hg-accent/90"
          >
            重试
          </button>
        </div>
      ) : searched && items.length === 0 ? (
        <div className="mt-6 flex flex-1 items-center justify-center rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          没有找到与「{submitted}」相关的短剧
        </div>
      ) : items.length > 0 ? (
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
                onClick={() => void runSearch(submitted, false, nextOffset)}
                className="flex items-center gap-2 rounded-lg border border-hg-border bg-hg-panel-2 px-4 py-2 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-60"
              >
                {loadingMore && <Loader2 size={13} className="animate-spin" />}
                {loadingMore ? "加载中…" : "加载更多"}
              </button>
            </div>
          )}
        </>
      ) : (
        <div className="mt-6 flex flex-1 items-center justify-center rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          输入剧名开始搜索
        </div>
      )}
    </section>
  );
}
