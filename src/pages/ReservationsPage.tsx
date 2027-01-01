import { useCallback, useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  CalendarClock,
  Check,
  Clock3,
  Loader2,
  Play,
  RefreshCw,
  UserRound,
} from "lucide-react";
import clsx from "clsx";
import {
  accountErrorMessage,
  getCloudLibrary,
  syncAccount,
  type CloudLibrarySnapshot,
  type CloudReservation,
} from "../lib/account";
import {
  ACCOUNT_CHANGED_EVENT,
  LIBRARY_CHANGED_EVENT,
} from "../lib/events";

function formatDateTime(ms: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "";
  return new Date(ms).toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

function countdownText(ms: number, now: number): string {
  if (!Number.isFinite(ms) || ms <= 0) return "上线时间待定";
  const diff = ms - now;
  if (diff <= 0) return "已到上线时间";
  const days = Math.floor(diff / 86_400_000);
  const hours = Math.ceil((diff % 86_400_000) / 3_600_000);
  if (days > 0) return `还有 ${days} 天${hours > 0 ? ` ${hours} 小时` : ""}`;
  if (hours > 0) return `还有 ${hours} 小时`;
  return "即将上线";
}

function ReservationCard({
  item,
  now,
  onOpen,
}: {
  item: CloudReservation;
  now: number;
  onOpen: (seriesId: string) => void;
}) {
  const series = item.series;
  const online = item.online;
  const publishText =
    item.publishText ||
    (item.publishAtMs > 0 ? formatDateTime(item.publishAtMs) : "上线时间待定");
  return (
    <article
      className={clsx(
        "flex gap-3 rounded-xl border bg-hg-panel/70 p-3 transition-colors sm:gap-4 sm:p-4",
        online
          ? "border-emerald-400/40 hover:border-emerald-400/70"
          : "border-hg-border hover:border-hg-accent/50",
      )}
    >
      <div className="relative aspect-[3/4] w-20 shrink-0 self-start overflow-hidden rounded-lg bg-hg-panel-2 sm:w-24">
        {series.cover ? (
          <img
            src={series.cover}
            alt={series.title}
            loading="lazy"
            className="h-full w-full object-cover"
          />
        ) : (
          <span className="flex h-full w-full items-center justify-center text-hg-muted">
            <Play size={22} className="opacity-40" />
          </span>
        )}
        <span
          className={clsx(
            "absolute left-1.5 top-1.5 rounded px-1.5 py-0.5 text-[10px] font-medium",
            online
              ? "bg-emerald-400 text-black"
              : "bg-black/75 text-hg-accent",
          )}
        >
          {online ? "已上线" : "预约中"}
        </span>
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div className="min-w-0">
            <h3 className="truncate text-sm font-medium text-hg-text">
              {series.title || `剧集 ${series.series_id}`}
            </h3>
            <p className="mt-1 text-xs text-hg-muted">
              {publishText}
              {!online && item.publishAtMs > 0
                ? ` · ${countdownText(item.publishAtMs, now)}`
                : ""}
            </p>
          </div>
          <button
            type="button"
            disabled={!online}
            onClick={() => {
              if (online) onOpen(series.series_id);
            }}
            className={clsx(
              "flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors",
              online
                ? "bg-emerald-400 text-black hover:bg-emerald-300"
                : "cursor-default border border-hg-border bg-hg-panel-2 text-hg-muted",
            )}
          >
            <Play size={13} />
            {online ? "去观看" : "等待上线"}
          </button>
        </div>

        <div className="mt-3 flex items-center gap-1.5 text-[11px]">
          <span className="inline-flex items-center gap-1 font-medium text-emerald-300">
            <Check size={12} />
            已预约
          </span>
          <span className="h-px flex-1 bg-emerald-400/50" />
          <span
            className={clsx(
              "inline-flex items-center gap-1 font-medium",
              online ? "text-emerald-300" : "text-hg-accent",
            )}
          >
            {online ? <Check size={12} /> : <Clock3 size={12} />}
            {online ? "已上线" : "等待上线"}
          </span>
          <span
            className={clsx(
              "h-px flex-1",
              online ? "bg-emerald-400/50" : "bg-hg-border",
            )}
          />
          <span
            className={clsx(
              "inline-flex items-center gap-1",
              online ? "font-medium text-emerald-300" : "text-hg-muted/60",
            )}
          >
            <Play size={11} />
            可观看
          </span>
        </div>

        {series.abstract && (
          <p className="mt-2 line-clamp-2 text-xs leading-5 text-hg-muted">
            {series.abstract}
          </p>
        )}
        <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[11px] text-hg-muted">
          {series.episode_cnt > 0 && (
            <span className="rounded bg-hg-panel-2 px-1.5 py-0.5 text-hg-text/80">
              共 {series.episode_cnt} 集
            </span>
          )}
          {series.category.slice(0, 3).map((category) => (
            <span
              key={`category-${category}`}
              className="rounded bg-hg-panel-2 px-1.5 py-0.5"
            >
              {category}
            </span>
          ))}
          {series.tags.slice(0, 3).map((tag) => (
            <span
              key={`tag-${tag}`}
              className="rounded border border-hg-border px-1.5 py-0.5"
            >
              {tag}
            </span>
          ))}
        </div>
      </div>
    </article>
  );
}

function ReservationGroup({
  title,
  subtitle,
  items,
  emptyText,
  now,
  onOpen,
  online,
}: {
  title: string;
  subtitle: string;
  items: CloudReservation[];
  emptyText: string;
  now: number;
  onOpen: (seriesId: string) => void;
  online: boolean;
}) {
  return (
    <div>
      <div className="flex items-end justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-sm font-semibold text-hg-text">
            <span
              className={clsx(
                "h-2 w-2 rounded-full",
                online ? "bg-emerald-400" : "bg-hg-accent",
              )}
            />
            {title}
            <span className="rounded-full bg-hg-panel-2 px-2 py-0.5 text-[11px] font-normal text-hg-muted">
              {items.length}
            </span>
          </h2>
          <p className="mt-1 text-xs text-hg-muted">{subtitle}</p>
        </div>
      </div>
      {items.length === 0 ? (
        <div className="mt-3 rounded-xl border border-dashed border-hg-border bg-hg-panel/40 px-4 py-6 text-center text-xs text-hg-muted">
          {emptyText}
        </div>
      ) : (
        <div className="mt-3 flex flex-col gap-2.5">
          {items.map((item) => (
            <ReservationCard
              key={item.series.series_id}
              item={item}
              now={now}
              onOpen={onOpen}
            />
          ))}
        </div>
      )}
    </div>
  );
}

export default function ReservationsPage() {
  const navigate = useNavigate();
  const [library, setLibrary] = useState<CloudLibrarySnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [syncing, setSyncing] = useState(false);
  const [error, setError] = useState("");
  const [now, setNow] = useState(() => Date.now());

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const data = await getCloudLibrary();
      setLibrary(data);
    } catch (reason) {
      setError(accountErrorMessage(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    const reload = () => void load();
    window.addEventListener(ACCOUNT_CHANGED_EVENT, reload);
    window.addEventListener(LIBRARY_CHANGED_EVENT, reload);
    return () => {
      window.removeEventListener(ACCOUNT_CHANGED_EVENT, reload);
      window.removeEventListener(LIBRARY_CHANGED_EVENT, reload);
    };
  }, [load]);

  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(timer);
  }, []);

  const handleSync = async () => {
    if (syncing) return;
    setSyncing(true);
    setError("");
    try {
      const data = await syncAccount();
      setLibrary(data);
      setNow(Date.now());
    } catch (reason) {
      setError(accountErrorMessage(reason));
    } finally {
      setSyncing(false);
    }
  };

  const signedIn = Boolean(library?.signedIn);
  const upcoming = library?.upcomingReservations ?? [];
  const onlineList = library?.onlineReservations ?? [];
  const total = upcoming.length + onlineList.length;

  return (
    <section className="flex h-full flex-col p-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold">我的预约</h1>
          <p className="mt-1 text-sm text-hg-muted">
            查看已预约短剧的上线进度与上线时间；登录后可同步账号预约。
          </p>
        </div>
        <div className="flex items-center gap-2">
          {signedIn && (
            <button
              type="button"
              disabled={syncing}
              onClick={() => void handleSync()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs text-hg-text transition-colors hover:border-hg-accent/60 disabled:opacity-50"
            >
              <RefreshCw size={13} className={clsx(syncing && "animate-spin")} />
              {syncing ? "同步中…" : "同步预约"}
            </button>
          )}
        </div>
      </header>

      {error && (
        <p className="mt-4 rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-400">
          {error}
        </p>
      )}
      {library?.lastError && !error && (
        <p className="mt-4 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-300">
          云端同步提示：{library.lastError}
        </p>
      )}

      {loading && !library ? (
        <div className="mt-6 flex flex-1 items-center justify-center gap-2 text-sm text-hg-muted">
          <Loader2 size={16} className="animate-spin" />
          正在读取预约信息…
        </div>
      ) : !signedIn ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 px-6 text-center text-sm text-hg-muted">
          <UserRound size={28} className="opacity-50" />
          <p>登录红果账号后可同步查看我的预约与上线进度</p>
          <button
            type="button"
            onClick={() => navigate("/settings")}
            className="rounded-lg bg-hg-accent px-4 py-2 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90"
          >
            去登录
          </button>
        </div>
      ) : total === 0 ? (
        <div className="mt-6 flex flex-1 flex-col items-center justify-center gap-3 rounded-2xl border border-dashed border-hg-border bg-hg-panel/40 text-sm text-hg-muted">
          <CalendarClock size={26} className="opacity-50" />
          暂无预约短剧
          <span className="text-xs text-hg-muted/75">
            在红果短剧中预约新剧后，登录同步即可在这里查看上线进度
          </span>
        </div>
      ) : (
        <div className="mt-5 flex flex-1 flex-col gap-6">
          <ReservationGroup
            title="即将上线"
            subtitle="已预约，等待上线"
            items={upcoming}
            emptyText="暂无待上线预约"
            now={now}
            online={false}
            onOpen={(seriesId) => navigate(`/play/${seriesId}`)}
          />
          <ReservationGroup
            title="已上线"
            subtitle="预约短剧已上线，可以直接观看"
            items={onlineList}
            emptyText="暂无已上线预约"
            now={now}
            online
            onOpen={(seriesId) => navigate(`/play/${seriesId}`)}
          />
          {library?.lastSyncedMs && (
            <p className="pb-2 text-[11px] text-hg-muted/70">
              上次同步：{formatDateTime(library.lastSyncedMs)}
            </p>
          )}
        </div>
      )}
    </section>
  );
}
