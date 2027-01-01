import {
  Info,
  Keyboard,
  LogOut,
  Pin,
  PinOff,
  Power,
  QrCode,
  RefreshCw,
  UserRound,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { confirmAction } from "../components/ConfirmDialog";
import {
  accountErrorMessage,
  cancelQrLogin,
  getAccountStatus,
  getCloudLibrary,
  logoutAccount,
  pollQrLogin,
  startQrLogin,
  syncAccount,
  type AccountStatusSnapshot,
  type CloudLibrarySnapshot,
  type QrLoginStart,
} from "../lib/account";
import { windowApi } from "../lib/tauri";
import { useWindowStore } from "../stores/windowStore";

const SHORTCUTS = [
  { keys: "Ctrl + Alt + H", desc: "显示 / 隐藏主窗口" },
  { keys: "Ctrl + Alt + M", desc: "切换迷你小窗" },
  { keys: "Ctrl + Alt + P", desc: "播放 / 暂停" },
];

type QrStage =
  | "idle"
  | "loading"
  | "waiting"
  | "scanned"
  | "syncing"
  | "expired"
  | "error";

function formatTime(ms: number) {
  return new Date(ms).toLocaleString("zh-CN", { hour12: false });
}

function AccountSection() {
  const [account, setAccount] = useState<AccountStatusSnapshot | null>(null);
  const [cloud, setCloud] = useState<CloudLibrarySnapshot | null>(null);
  const [stage, setStage] = useState<QrStage>("idle");
  const [qr, setQr] = useState<QrLoginStart | null>(null);
  const [secondsLeft, setSecondsLeft] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<"sync" | "logout" | null>(null);
  const deadlineRef = useRef(0);

  useEffect(() => {
    let disposed = false;
    void Promise.all([getAccountStatus(), getCloudLibrary()])
      .then(([status, library]) => {
        if (disposed) return;
        setAccount(status);
        setCloud(library);
      })
      .catch(() => {});
    return () => {
      disposed = true;
      void cancelQrLogin().catch(() => {});
    };
  }, []);

  useEffect(() => {
    if (!qr || (stage !== "waiting" && stage !== "scanned")) return;
    const update = () => {
      const left = Math.max(
        0,
        Math.ceil((deadlineRef.current - Date.now()) / 1000),
      );
      setSecondsLeft(left);
    };
    update();
    const timer = window.setInterval(update, 500);
    return () => window.clearInterval(timer);
  }, [qr, stage]);

  useEffect(() => {
    if (!qr || (stage !== "waiting" && stage !== "scanned")) return;
    let cancelled = false;
    let timer: number | undefined;
    const tick = async () => {
      if (cancelled) return;
      if (Date.now() >= deadlineRef.current) {
        setStage("expired");
        void cancelQrLogin().catch(() => {});
        return;
      }
      try {
        const result = await pollQrLogin(qr.sessionId);
        if (cancelled) return;
        if (result.status === "scanned") {
          setStage("scanned");
        } else if (result.status === "expired") {
          setStage("expired");
          return;
        } else if (result.status === "confirmed") {
          setStage("syncing");
          try {
            const [status, library] = await Promise.all([
              getAccountStatus(),
              syncAccount(),
            ]);
            if (cancelled) return;
            setAccount(status);
            setCloud(library);
            setError(null);
            setQr(null);
            setStage("idle");
          } catch (err) {
            if (cancelled) return;
            if (result.account) setAccount(result.account);
            setError(accountErrorMessage(err));
            setQr(null);
            setStage("idle");
          }
          return;
        }
      } catch (err) {
        if (cancelled) return;
        setError(accountErrorMessage(err));
        setStage("error");
        return;
      }
      timer = window.setTimeout(() => void tick(), 2000);
    };
    timer = window.setTimeout(() => void tick(), 1200);
    return () => {
      cancelled = true;
      if (timer) window.clearTimeout(timer);
    };
  }, [qr, stage]);

  const beginQr = async () => {
    setError(null);
    setStage("loading");
    setQr(null);
    try {
      const session = await startQrLogin();
      deadlineRef.current = Date.now() + Math.max(1, session.expiresInSec) * 1000;
      setSecondsLeft(session.expiresInSec);
      setQr(session);
      setStage("waiting");
    } catch (err) {
      setError(accountErrorMessage(err));
      setStage("error");
    }
  };

  const stopQr = () => {
    setQr(null);
    setStage("idle");
    setError(null);
    void cancelQrLogin().catch(() => {});
  };

  const handleSync = async () => {
    setBusy("sync");
    setError(null);
    try {
      const library = await syncAccount();
      setCloud(library);
      setAccount(await getAccountStatus());
    } catch (err) {
      setError(accountErrorMessage(err));
      const status = await getAccountStatus().catch(() => null);
      if (status) setAccount(status);
      const library = await getCloudLibrary().catch(() => null);
      if (library) setCloud(library);
    } finally {
      setBusy(null);
    }
  };

  const handleLogout = async () => {
    const confirmed = await confirmAction({
      title: "退出登录",
      description: "确定退出登录吗？退出后将不再同步云端收藏、历史与预约。",
      confirmText: "退出登录",
    });
    if (!confirmed) return;
    setBusy("logout");
    setError(null);
    try {
      const status = await logoutAccount();
      setAccount(status);
      setCloud(null);
      setQr(null);
      setStage("idle");
    } catch (err) {
      setError(accountErrorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const signedIn = Boolean(account?.signedIn);
  const qrActive = stage === "waiting" || stage === "scanned";

  return (
    <div className="rounded-2xl border border-hg-border bg-hg-panel/70 p-5">
      <h2 className="flex items-center gap-2 text-sm font-medium">
        <UserRound size={15} />
        红果账号
      </h2>

      {!signedIn ? (
        <div className="mt-4">
          {stage === "idle" ? (
            <>
              <p className="text-xs leading-5 text-hg-muted">
                扫码登录后可同步云端收藏、手机端收藏夹分类、观看历史与预约。登录凭据仅通过 Windows DPAPI 加密保存在本机，不会传给前端页面或写入日志。
              </p>
              <button
                type="button"
                onClick={() => void beginQr()}
                className="mt-3 flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90"
              >
                <QrCode size={14} />
                扫码登录
              </button>
            </>
          ) : (
            <div className="flex flex-col items-start gap-3">
              {qr && (qrActive || stage === "syncing") && (
                <div className="rounded-xl border border-hg-border bg-white p-2">
                  <img
                    src={qr.qrDataUrl}
                    alt="红果账号登录二维码"
                    className="h-40 w-40"
                  />
                </div>
              )}
              <p className="text-xs leading-5 text-hg-muted">
                {stage === "loading" && "正在获取登录二维码…"}
                {stage === "waiting" &&
                  `请使用红果短剧 App 扫码登录（${secondsLeft} 秒后过期）`}
                {stage === "scanned" && "已扫码，请在手机上确认登录"}
                {stage === "syncing" && "登录成功，正在同步云端片库…"}
                {stage === "expired" && "二维码已过期，请重新获取"}
                {stage === "error" && (error ?? "获取二维码失败")}
              </p>
              <div className="flex items-center gap-2">
                {qrActive && (
                  <button
                    type="button"
                    onClick={stopQr}
                    className="rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs font-medium transition-colors hover:border-hg-accent/60"
                  >
                    取消
                  </button>
                )}
                {(stage === "expired" || stage === "error") && (
                  <button
                    type="button"
                    onClick={() => void beginQr()}
                    className="flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90"
                  >
                    <RefreshCw size={13} />
                    重新获取二维码
                  </button>
                )}
              </div>
            </div>
          )}
        </div>
      ) : (
        <div className="mt-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <p className="text-sm font-medium">{account?.nickname || "已登录"}</p>
              <p className="mt-0.5 text-xs text-hg-muted">
                {account?.lastSyncedMs
                  ? `上次同步：${formatTime(account.lastSyncedMs)}`
                  : "尚未同步云端片库"}
              </p>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void handleSync()}
                disabled={busy !== null}
                className="flex items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90 disabled:opacity-50"
              >
                <RefreshCw
                  size={13}
                  className={busy === "sync" ? "animate-spin" : undefined}
                />
                {busy === "sync" ? "同步中…" : "立即同步"}
              </button>
              <button
                type="button"
                onClick={() => void handleLogout()}
                disabled={busy !== null}
                className="flex items-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs font-medium transition-colors hover:border-red-500/60 hover:text-red-400 disabled:opacity-50"
              >
                <LogOut size={13} />
                退出登录
              </button>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap gap-x-5 gap-y-1 text-xs text-hg-muted">
            <span>收藏 {account?.favoritesCount ?? 0}</span>
            <span>历史 {account?.historyCount ?? 0}</span>
            <span>预约 {account?.reservationsCount ?? 0}</span>
          </div>

          <div className="mt-3">
            {qrActive && qr && (
              <div className="flex items-center gap-3 rounded-xl border border-hg-border bg-hg-panel-2 p-3">
                <div className="rounded-lg bg-white p-1.5">
                  <img
                    src={qr.qrDataUrl}
                    alt="红果账号登录二维码"
                    className="h-28 w-28"
                  />
                </div>
                <div className="min-w-0 flex-1">
                  <p className="text-xs leading-5 text-hg-muted">
                    {stage === "waiting"
                      ? `请扫码登录新的红果账号（${secondsLeft} 秒后过期）`
                      : "已扫码，请在手机上确认登录"}
                  </p>
                  <button
                    type="button"
                    onClick={stopQr}
                    className="mt-2 rounded-lg border border-hg-border px-3 py-1 text-xs transition-colors hover:border-hg-accent/60"
                  >
                    取消
                  </button>
                </div>
              </div>
            )}
            {(error || account?.lastError) && (
              <p className="mt-2 text-xs text-red-400">
                {error ?? account?.lastError}
              </p>
            )}
            {busy === null && !qrActive && (
              <button
                type="button"
                onClick={() => void beginQr()}
                className="mt-2 flex items-center gap-1.5 text-xs text-hg-muted underline-offset-2 hover:text-hg-text hover:underline"
              >
                <QrCode size={13} />
                切换账号
              </button>
            )}
          </div>

          {cloud && cloud.signedIn && (
            <div className="mt-4 space-y-4 border-t border-hg-border pt-4">
              {cloud.favorites.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-hg-muted">云端收藏</p>
                  <ul className="mt-2 space-y-1.5">
                    {cloud.favorites.slice(0, 6).map((row) => (
                      <li key={row.series.series_id}>
                        <Link
                          to={`/play/${encodeURIComponent(row.series.series_id)}`}
                          className="flex items-center justify-between gap-3 text-xs hover:text-hg-accent"
                        >
                          <span className="min-w-0">
                            <span className="block truncate">{row.series.title}</span>
                            {row.folderName && (
                              <span className="block truncate text-[11px] text-hg-muted">
                                {row.folderName}
                              </span>
                            )}
                          </span>
                          <span className="shrink-0 text-hg-muted">
                            共 {row.series.episode_cnt} 集
                          </span>
                        </Link>
                      </li>
                    ))}
                  </ul>
                  {cloud.favorites.length > 6 && (
                    <p className="mt-1.5 text-[11px] text-hg-muted">
                      共 {cloud.favorites.length} 部收藏，已合并到本地收藏
                    </p>
                  )}
                </div>
              )}
              {cloud.history.length > 0 && (
                <div>
                  <p className="text-xs font-medium text-hg-muted">云端观看历史</p>
                  <ul className="mt-2 space-y-1.5">
                    {cloud.history.slice(0, 5).map((row) => (
                      <li
                        key={`${row.series.series_id}:${row.episodeId}`}
                        className="flex items-center justify-between gap-3 text-xs"
                      >
                        <Link
                          to={`/play/${encodeURIComponent(row.series.series_id)}`}
                          className="truncate hover:text-hg-accent"
                        >
                          {row.series.title}
                        </Link>
                        <span className="shrink-0 text-hg-muted">
                          第 {row.episodeNumber} 集 ·{" "}
                          {formatTime(row.updatedAtMs)}
                        </span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              {(cloud.onlineReservations.length > 0 ||
                cloud.upcomingReservations.length > 0) && (
                <div>
                  <p className="text-xs font-medium text-hg-muted">我的预约</p>
                  <ul className="mt-2 space-y-1.5">
                    {cloud.onlineReservations.map((row) => (
                      <li
                        key={`online:${row.series.series_id}`}
                        className="flex items-center justify-between gap-3 text-xs"
                      >
                        <Link
                          to={`/play/${encodeURIComponent(row.series.series_id)}`}
                          className="truncate hover:text-hg-accent"
                        >
                          {row.series.title}
                        </Link>
                        <span className="shrink-0 text-emerald-400">
                          {row.publishText || "已上线"}
                        </span>
                      </li>
                    ))}
                    {cloud.upcomingReservations.slice(0, 4).map((row) => (
                      <li
                        key={`upcoming:${row.series.series_id}`}
                        className="flex items-center justify-between gap-3 text-xs"
                      >
                        <span className="truncate">{row.series.title}</span>
                        <span className="shrink-0 text-hg-muted">
                          {row.publishText || "即将上线"}
                        </span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default function SettingsPage() {
  const alwaysOnTop = useWindowStore((state) => state.alwaysOnTop);
  const appInfo = useWindowStore((state) => state.appInfo);
  const togglePin = useWindowStore((state) => state.togglePin);

  return (
    <section className="mx-auto flex w-full max-w-2xl flex-col gap-5 p-6">
      <header>
        <h1 className="text-xl font-semibold">设置</h1>
        <p className="mt-1 text-sm text-hg-muted">
          账号与云同步、窗口行为、快捷键与关于信息。
        </p>
      </header>

      <AccountSection />

      <div className="rounded-2xl border border-hg-border bg-hg-panel/70 p-5">
        <h2 className="flex items-center gap-2 text-sm font-medium">
          <Pin size={15} />
          窗口行为
        </h2>
        <div className="mt-4 flex items-center justify-between gap-4">
          <div>
            <p className="text-sm">窗口置顶</p>
            <p className="mt-0.5 text-xs text-hg-muted">
              迷你小窗模式下始终置顶
            </p>
          </div>
          <button
            type="button"
            onClick={() => void togglePin()}
            className={
              alwaysOnTop
                ? "flex shrink-0 items-center gap-1.5 rounded-lg bg-hg-accent px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-hg-accent/90"
                : "flex shrink-0 items-center gap-1.5 rounded-lg border border-hg-border bg-hg-panel-2 px-3 py-1.5 text-xs font-medium text-hg-text transition-colors hover:border-hg-accent/60"
            }
          >
            {alwaysOnTop ? <PinOff size={14} /> : <Pin size={14} />}
            {alwaysOnTop ? "取消置顶" : "置顶窗口"}
          </button>
        </div>
        <p className="mt-4 text-xs leading-5 text-hg-muted">
          关闭主窗口时自动隐藏到系统托盘，托盘菜单可显示窗口或彻底退出；窗口位置与大小会自动记忆。
        </p>
      </div>

      <div className="rounded-2xl border border-hg-border bg-hg-panel/70 p-5">
        <h2 className="flex items-center gap-2 text-sm font-medium">
          <Keyboard size={15} />
          全局快捷键
        </h2>
        <ul className="mt-4 space-y-2.5">
          {SHORTCUTS.map((item) => (
            <li
              key={item.keys}
              className="flex items-center justify-between text-sm"
            >
              <span className="text-hg-muted">{item.desc}</span>
              <kbd className="rounded-md border border-hg-border bg-hg-panel-2 px-2 py-0.5 font-sans text-xs text-hg-text">
                {item.keys}
              </kbd>
            </li>
          ))}
        </ul>
      </div>

      <div className="rounded-2xl border border-hg-border bg-hg-panel/70 p-5">
        <h2 className="flex items-center gap-2 text-sm font-medium">
          <Info size={15} />
          关于
        </h2>
        <dl className="mt-4 grid grid-cols-[88px_1fr] gap-y-2.5 text-sm">
          <dt className="text-hg-muted">版本</dt>
          <dd>v{appInfo?.version ?? "1.0.0"}</dd>
          <dt className="text-hg-muted">应用标识</dt>
          <dd className="font-mono text-xs leading-5">
            {appInfo?.identifier ?? "com.hongguo.desktop"}
          </dd>
          <dt className="text-hg-muted">许可协议</dt>
          <dd>GPL-3.0</dd>
          <dt className="text-hg-muted">声明</dt>
          <dd className="text-xs leading-5 text-hg-muted">
            非官方客户端，与红果短剧及其运营方无隶属或合作关系，仅供个人学习与技术研究。
          </dd>
        </dl>
        <button
          type="button"
          onClick={() => void windowApi.quit()}
          className="mt-5 flex items-center gap-1.5 rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-1.5 text-xs font-medium text-red-400 transition-colors hover:bg-red-500 hover:text-white"
        >
          <Power size={14} />
          退出应用
        </button>
      </div>
    </section>
  );
}
