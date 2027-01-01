import { useCallback, useEffect, useState } from "react";
import { NavLink } from "react-router-dom";
import clsx from "clsx";
import {
  CalendarClock,
  ChevronLeft,
  ChevronRight,
  Clock3,
  History,
  Home,
  Settings,
  Star,
  Trophy,
  UserRound,
} from "lucide-react";
import {
  getAccountStatus,
  type AccountStatusSnapshot,
} from "../lib/account";
import { ACCOUNT_CHANGED_EVENT, LIBRARY_CHANGED_EVENT } from "../lib/events";
import { useWindowStore } from "../stores/windowStore";

const NAV_ITEMS = [
  { to: "/", label: "首页", icon: Home, end: true },
  { to: "/rankings", label: "排行榜", icon: Trophy, end: false },
  { to: "/library", label: "收藏", icon: Star, end: false },
  { to: "/watch-later", label: "稍后再看", icon: Clock3, end: false },
  { to: "/history", label: "历史", icon: History, end: false },
  { to: "/reservations", label: "我的预约", icon: CalendarClock, end: false },
  { to: "/settings", label: "设置", icon: Settings, end: false },
];

interface SidebarProps {
  collapsed?: boolean;
  onToggle?: () => void;
}

function formatSyncedAt(ms: number): string {
  const date = new Date(ms);
  const now = new Date();
  const sameDay = date.toDateString() === now.toDateString();
  return date.toLocaleString("zh-CN", {
    ...(sameDay ? {} : { month: "2-digit", day: "2-digit" }),
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

export default function Sidebar({
  collapsed = false,
  onToggle,
}: SidebarProps) {
  const appInfo = useWindowStore((state) => state.appInfo);
  const [account, setAccount] = useState<AccountStatusSnapshot | null>(null);

  const refreshAccount = useCallback(() => {
    void getAccountStatus()
      .then((status) => setAccount(status))
      .catch(() => {});
  }, []);

  useEffect(() => {
    refreshAccount();
    const refresh = () => refreshAccount();
    window.addEventListener(ACCOUNT_CHANGED_EVENT, refresh);
    window.addEventListener(LIBRARY_CHANGED_EVENT, refresh);
    return () => {
      window.removeEventListener(ACCOUNT_CHANGED_EVENT, refresh);
      window.removeEventListener(LIBRARY_CHANGED_EVENT, refresh);
    };
  }, [refreshAccount]);

  const signedIn = Boolean(account?.signedIn);
  const nickname = account?.nickname?.trim() ?? "";
  const avatarText = nickname ? Array.from(nickname)[0] : "";
  const version = appInfo?.version ?? "1.0.0";

  return (
    <aside
      className={clsx(
        "flex shrink-0 flex-col border-r border-hg-border bg-hg-panel/60",
        collapsed ? "w-[60px]" : "w-[196px]",
      )}
    >
      <div
        className={clsx(
          "flex shrink-0 items-center pt-2",
          collapsed ? "justify-center" : "justify-end px-3",
        )}
      >
        <button
          type="button"
          onClick={onToggle}
          className="flex h-7 w-7 items-center justify-center rounded-md text-hg-muted transition-colors hover:bg-white/5 hover:text-hg-text"
          title={collapsed ? "展开侧栏" : "收起侧栏"}
          aria-label={collapsed ? "展开侧栏" : "收起侧栏"}
        >
          {collapsed ? <ChevronRight size={16} /> : <ChevronLeft size={16} />}
        </button>
      </div>
      <nav
        className={clsx(
          "flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto",
          collapsed ? "p-2" : "p-3",
        )}
      >
        {NAV_ITEMS.map(({ to, label, icon: Icon, end }) => (
          <NavLink
            key={to}
            to={to}
            end={end}
            title={collapsed ? label : undefined}
            className={({ isActive }) =>
              clsx(
                "flex items-center rounded-lg text-sm transition-colors",
                collapsed
                  ? "justify-center px-0 py-2.5"
                  : "gap-2.5 px-3 py-2",
                isActive
                  ? "bg-hg-accent/15 font-medium text-hg-accent"
                  : "text-hg-muted hover:bg-white/5 hover:text-hg-text",
              )
            }
          >
            <Icon size={16} className="shrink-0" />
            {!collapsed && <span className="truncate">{label}</span>}
          </NavLink>
        ))}
      </nav>
      <div
        className={clsx(
          "border-t border-hg-border",
          collapsed ? "p-2" : "p-3",
        )}
      >
        <NavLink
          to="/settings"
          title={
            signedIn
              ? `${nickname || "已登录"} · 账号与同步设置`
              : "未登录 · 前往设置登录"
          }
          className={clsx(
            "flex rounded-lg transition-colors hover:bg-white/5",
            collapsed
              ? "justify-center px-0 py-1.5"
              : "items-center gap-2.5 px-1 py-1.5",
          )}
        >
          <span
            className={clsx(
              "flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-xs ring-1",
              signedIn
                ? "bg-hg-accent/15 text-hg-accent ring-hg-accent/40"
                : "bg-hg-panel-2 text-hg-muted ring-hg-border",
            )}
          >
            {avatarText || <UserRound size={15} />}
          </span>
          {!collapsed && (
            <span className="min-w-0 flex-1">
              <span className="block truncate text-xs font-medium text-hg-text">
                {signedIn ? nickname || "已登录" : "未登录"}
              </span>
              <span className="mt-0.5 block truncate text-[10px] text-hg-muted">
                {signedIn
                  ? account?.lastSyncedMs
                    ? `已同步 · ${formatSyncedAt(account.lastSyncedMs)}`
                    : "已登录 · 等待同步"
                  : "仅离线模式"}
              </span>
            </span>
          )}
        </NavLink>
        {!collapsed && (
          <div className="mt-2 px-1 text-[11px] text-hg-muted">
            <p>版本 v{version}</p>
            <p className="mt-0.5 opacity-70">非官方 · 仅供学习研究</p>
          </div>
        )}
      </div>
    </aside>
  );
}
