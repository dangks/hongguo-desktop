import { useEffect, useRef, useState } from "react";
import clsx from "clsx";
import {
  HashRouter,
  Navigate,
  Route,
  Routes,
  useLocation,
} from "react-router-dom";
import { ConfirmHost } from "./components/ConfirmDialog";
import MiniStage from "./components/MiniStage";
import MiniTitleBar from "./components/MiniTitleBar";
import Sidebar from "./components/Sidebar";
import TitleBar from "./components/TitleBar";
import HistoryPage from "./pages/HistoryPage";
import HomePage from "./pages/HomePage";
import LibraryPage from "./pages/LibraryPage";
import PlayPage from "./pages/PlayPage";
import RankingsPage from "./pages/RankingsPage";
import ReservationsPage from "./pages/ReservationsPage";
import SearchPage from "./pages/SearchPage";
import SettingsPage from "./pages/SettingsPage";
import WatchLaterPage from "./pages/WatchLaterPage";
import { refreshCloudHistory, syncAccountOnStartup } from "./lib/account";
import { onShortcutPlayPause } from "./lib/tauri";
import { useWindowStore } from "./stores/windowStore";

function Shell() {
  const mini = useWindowStore((state) => state.mini);
  const location = useLocation();
  const onPlayPage = location.pathname.startsWith("/play/");
  const [sidebarCollapsed, setSidebarCollapsed] = useState(onPlayPage);
  const previousOnPlayRef = useRef(onPlayPage);

  useEffect(() => {
    const wasOnPlay = previousOnPlayRef.current;
    if (onPlayPage && !wasOnPlay) {
      setSidebarCollapsed(true);
    } else if (!onPlayPage && wasOnPlay) {
      setSidebarCollapsed(false);
    }
    previousOnPlayRef.current = onPlayPage;
  }, [onPlayPage]);

  if (mini) {
    return (
      <div className="flex h-full flex-col bg-hg-bg text-hg-text">
        <MiniTitleBar />
        <MiniStage />
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col bg-hg-bg text-hg-text">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar
          collapsed={sidebarCollapsed}
          onToggle={() => setSidebarCollapsed((value) => !value)}
        />
        <main
          className={clsx(
            "min-w-0 flex-1",
            onPlayPage ? "overflow-hidden" : "overflow-y-auto",
          )}
        >
          <Routes>
            <Route path="/" element={<HomePage />} />
            <Route path="/rankings" element={<RankingsPage />} />
            <Route path="/search" element={<SearchPage />} />
            <Route path="/library" element={<LibraryPage />} />
            <Route path="/watch-later" element={<WatchLaterPage />} />
            <Route path="/history" element={<HistoryPage />} />
            <Route path="/reservations" element={<ReservationsPage />} />
            <Route path="/settings" element={<SettingsPage />} />
            <Route path="/play/:seriesId" element={<PlayPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Routes>
        </main>
      </div>
    </div>
  );
}

export default function App() {
  useEffect(() => {
    void useWindowStore.getState().init();
  }, []);

  useEffect(() => {
    void syncAccountOnStartup();
    const refresh = () => {
      void refreshCloudHistory().catch(() => {});
    };
    const onVisibility = () => {
      if (document.visibilityState === "visible") refresh();
    };
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void onShortcutPlayPause(() => {
      const video =
        document.querySelector<HTMLVideoElement>(
          "video:not(.pointer-events-none)",
        ) ?? document.querySelector<HTMLVideoElement>("video");
      if (!video) return;
      if (video.paused) {
        void video.play().catch(() => {});
      } else {
        video.pause();
      }
    }).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return (
    <HashRouter>
      <Shell />
      <ConfirmHost />
    </HashRouter>
  );
}
