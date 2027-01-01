import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import clsx from "clsx";
import {
  Check,
  Loader2,
  Maximize2,
  Minimize2,
  Pause,
  Play,
  RotateCcw,
  Settings2,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import {
  hongguoApi,
  type DanmakuItem,
} from "../lib/api";
import {
  PLAYBACK_RATES,
  usePlayerStore,
  type DanmakuSpeed,
} from "../stores/playerStore";
import DanmakuLayer from "./DanmakuLayer";

type Slot = 0 | 1;
type OpenMenu = "volume" | "speed" | "quality" | "danmaku" | null;

interface StageVideoProps {
  className?: string;
  nativeControls?: boolean;
}

const CONTROL_BUTTON =
  "flex h-8 items-center gap-1 rounded-md px-2 text-xs text-white/90 transition-colors hover:bg-white/15 disabled:cursor-not-allowed disabled:opacity-50";
const POPOVER =
  "absolute bottom-full z-30 mb-2 rounded-xl border border-white/10 bg-[#16161e]/95 text-xs text-white shadow-2xl backdrop-blur";

function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "00:00";
  const total = Math.floor(seconds);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  const mm = String(minutes).padStart(2, "0");
  const ss = String(secs).padStart(2, "0");
  return hours > 0 ? `${hours}:${mm}:${ss}` : `${mm}:${ss}`;
}

function rateLabel(rate: number): string {
  return Number.isInteger(rate)
    ? `${rate.toFixed(1)}x`
    : `${rate}x`;
}

function isTextEditingTarget(target: EventTarget | null): boolean {
  const element = target instanceof HTMLElement ? target : null;
  if (!element) return false;
  if (element.isContentEditable || element.closest("[contenteditable='true']")) {
    return true;
  }
  if (element.closest("textarea, select")) return true;
  if (element instanceof HTMLInputElement) {
    return ![
      "range",
      "checkbox",
      "radio",
      "button",
      "submit",
      "reset",
      "file",
      "color",
    ].includes(element.type);
  }
  return false;
}

export default function StageVideo({
  className,
  nativeControls = false,
}: StageVideoProps) {
  const seriesId = usePlayerStore((state) => state.seriesId);
  const episodes = usePlayerStore((state) => state.episodes);
  const episodeIndex = usePlayerStore((state) => state.episodeIndex);
  const pendingIndex = usePlayerStore((state) => state.pendingIndex);
  const media = usePlayerStore((state) => state.media);
  const mediaNonce = usePlayerStore((state) => state.mediaNonce);
  const preparing = usePlayerStore((state) => state.preparing);
  const preparingQuality = usePlayerStore((state) => state.preparingQuality);
  const qualities = usePlayerStore((state) => state.qualities);
  const selectedQuality = usePlayerStore((state) => state.selectedQuality);
  const currentQuality = usePlayerStore((state) => state.currentQuality);
  const qualityError = usePlayerStore((state) => state.qualityError);
  const playbackRate = usePlayerStore((state) => state.playbackRate);
  const volume = usePlayerStore((state) => state.volume);
  const muted = usePlayerStore((state) => state.muted);
  const danmaku = usePlayerStore((state) => state.danmaku);
  const error = usePlayerStore((state) => state.error);
  const position = usePlayerStore((state) => state.position);
  const duration = usePlayerStore((state) => state.duration);
  const selectQuality = usePlayerStore((state) => state.selectQuality);
  const selectEpisode = usePlayerStore((state) => state.selectEpisode);
  const retryEpisode = usePlayerStore((state) => state.retryEpisode);
  const handleMediaReady = usePlayerStore((state) => state.handleMediaReady);
  const handleMediaError = usePlayerStore((state) => state.handleMediaError);
  const clearQualityError = usePlayerStore((state) => state.clearQualityError);
  const setPlaybackRate = usePlayerStore((state) => state.setPlaybackRate);
  const setVolume = usePlayerStore((state) => state.setVolume);
  const toggleMuted = usePlayerStore((state) => state.toggleMuted);
  const setDanmaku = usePlayerStore((state) => state.setDanmaku);
  const handleTimeUpdate = usePlayerStore((state) => state.handleTimeUpdate);
  const handleEnded = usePlayerStore((state) => state.handleEnded);
  const handleError = usePlayerStore((state) => state.handleError);
  const flushHistory = usePlayerStore((state) => state.flushHistory);

  const containerRef = useRef<HTMLDivElement>(null);
  const controlsRef = useRef<HTMLDivElement>(null);
  const video0Ref = useRef<HTMLVideoElement>(null);
  const video1Ref = useRef<HTMLVideoElement>(null);
  const videoRefs = useMemo(
    () => [video0Ref, video1Ref] as const,
    [],
  );

  const [slotSrc, setSlotSrc] = useState<[string | undefined, string | undefined]>([
    undefined,
    undefined,
  ]);
  const slotSrcRef = useRef<[string | undefined, string | undefined]>([
    undefined,
    undefined,
  ]);
  const [slotRev, setSlotRev] = useState<[number, number]>([0, 0]);
  const slotRevRef = useRef<[number, number]>([0, 0]);
  const [activeSlot, setActiveSlot] = useState<Slot>(0);
  const activeSlotRef = useRef<Slot>(0);
  const loadingSlotRef = useRef<Slot | null>(null);
  const loadedNonceRef = useRef<number | null>(null);
  const [switching, setSwitching] = useState(Boolean(media && preparing));
  const [activeReady, setActiveReady] = useState(false);
  const [paused, setPaused] = useState(true);
  const [openMenu, setOpenMenu] = useState<OpenMenu>(null);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [showFullscreenControls, setShowFullscreenControls] = useState(false);
  const controlsInteractingRef = useRef(false);
  const lastRightClickRef = useRef<{ time: number; x: number; y: number } | null>(
    null,
  );
  const [blockedText, setBlockedText] = useState(
    danmaku.blockedWords.join(" "),
  );
  const [danmakuData, setDanmakuData] = useState<{
    vid: string;
    items: DanmakuItem[];
  }>({ vid: "", items: [] });
  const [seekToken, setSeekToken] = useState(0);
  const loadedWindowsRef = useRef<Set<string>>(new Set());
  const currentVidRef = useRef("");

  const episode = episodes[episodeIndex];
  const vid = episode?.vid ?? "";
  currentVidRef.current = vid;
  const totalDuration = duration || episode?.duration || 0;

  const setSlot = useCallback((slot: Slot, src: string | undefined) => {
    const nextSrc: [string | undefined, string | undefined] = [
      ...slotSrcRef.current,
    ];
    nextSrc[slot] = src;
    slotSrcRef.current = nextSrc;
    setSlotSrc(nextSrc);
    const nextRev: [number, number] = [...slotRevRef.current];
    nextRev[slot] += 1;
    slotRevRef.current = nextRev;
    setSlotRev(nextRev);
  }, []);

  const getActiveVideo = useCallback(
    () => videoRefs[activeSlotRef.current].current,
    [videoRefs],
  );

  const isPlayerInteractiveTarget = useCallback((target: EventTarget | null) => {
    const element = target instanceof HTMLElement ? target : null;
    if (!element) return false;
    if (controlsRef.current?.contains(element)) return true;
    return Boolean(
      element.closest(
        "button, input, textarea, select, a, label, [role='button'], [role='switch'], [role='tab'], [contenteditable='true']",
      ),
    );
  }, []);

  const isInBottomRevealZone = useCallback((clientX: number, clientY: number) => {
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect) return false;
    const zone = Math.max(96, Math.min(180, rect.height * 0.2));
    return (
      clientY >= rect.bottom - zone &&
      clientY <= rect.bottom &&
      clientX >= rect.left &&
      clientX <= rect.right
    );
  }, []);

  useEffect(() => {
    return () => flushHistory();
  }, [flushHistory]);

  useEffect(() => {
    if (!media?.url) return;
    if (loadedNonceRef.current === mediaNonce) return;
    loadedNonceRef.current = mediaNonce;
    const active = activeSlotRef.current;
    const hasActiveSource = Boolean(slotSrcRef.current[active]);
    const target: Slot = hasActiveSource ? (active === 0 ? 1 : 0) : active;
    loadingSlotRef.current = target;
    setSwitching(true);
    if (!hasActiveSource) setActiveReady(false);
    setSlot(target, media.url);
  }, [media?.url, mediaNonce, setSlot]);

  useEffect(() => {
    if (pendingIndex === null) return;
    const video = videoRefs[activeSlotRef.current].current;
    if (video && !video.paused) {
      video.pause();
    }
    setPaused(true);
  }, [pendingIndex, videoRefs]);

  useEffect(() => {
    const video = getActiveVideo();
    if (!video) return;
    video.playbackRate = playbackRate;
    video.volume = volume;
    video.muted = muted;
  }, [activeSlot, getActiveVideo, muted, playbackRate, volume]);

  useEffect(() => {
    if (!openMenu) return;
    const onPointerDown = (event: PointerEvent) => {
      if (controlsRef.current?.contains(event.target as Node)) return;
      setOpenMenu(null);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpenMenu(null);
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [openMenu]);

  useEffect(() => {
    const onChange = () =>
      setIsFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener("fullscreenchange", onChange);
    return () => document.removeEventListener("fullscreenchange", onChange);
  }, []);

  useEffect(() => {
    setShowFullscreenControls(false);
    setOpenMenu(null);
    controlsInteractingRef.current = false;
    lastRightClickRef.current = null;
  }, [isFullscreen]);

  useEffect(() => {
    if (isFullscreen && !showFullscreenControls) setOpenMenu(null);
  }, [isFullscreen, showFullscreenControls]);

  useEffect(() => {
    if (nativeControls || !isFullscreen) return;
    const finishInteraction = (event: PointerEvent) => {
      if (!controlsInteractingRef.current) return;
      controlsInteractingRef.current = false;
      setShowFullscreenControls(
        isInBottomRevealZone(event.clientX, event.clientY),
      );
    };
    window.addEventListener("pointerup", finishInteraction);
    window.addEventListener("pointercancel", finishInteraction);
    return () => {
      window.removeEventListener("pointerup", finishInteraction);
      window.removeEventListener("pointercancel", finishInteraction);
    };
  }, [isFullscreen, isInBottomRevealZone, nativeControls]);

  useEffect(() => {
    loadedWindowsRef.current = new Set();
    setDanmakuData({ vid: "", items: [] });
  }, [seriesId, vid]);

  useEffect(() => {
    if (nativeControls || !danmaku.enabled) return;
    if (!seriesId || !vid) return;
    const windowMs = 120000;
    const windowIndex = Math.max(0, Math.floor((position * 1000) / windowMs));
    const start = windowIndex * windowMs;
    const key = `${vid}:${start}`;
    if (loadedWindowsRef.current.has(key)) return;
    loadedWindowsRef.current.add(key);
    void hongguoApi
      .danmaku(seriesId, vid, start, windowMs)
      .then((page) => {
        if (currentVidRef.current !== vid) return;
        setDanmakuData((prev) => {
          const base = prev.vid === vid ? prev.items : [];
          const map = new Map(base.map((item) => [item.id, item]));
          for (const item of page.items) {
            if (!map.has(item.id)) map.set(item.id, item);
          }
          return {
            vid,
            items: [...map.values()].sort(
              (left, right) => left.offset_ms - right.offset_ms,
            ),
          };
        });
      })
      .catch(() => {
        loadedWindowsRef.current.delete(key);
      });
  }, [danmaku.enabled, nativeControls, position, seriesId, vid]);

  const handleLoadedMetadata = (slot: Slot, video: HTMLVideoElement) => {
    const state = usePlayerStore.getState();
    const src = slotSrcRef.current[slot];
    if (!src || !state.media || state.media.url !== src) return;
    if (loadingSlotRef.current !== slot) return;
    if (video.getAttribute("src") !== src) return;
    const oldSlot = activeSlotRef.current;
    const oldVideo = videoRefs[oldSlot].current;
    const wasQualitySwitch = state.preparingQuality;
    const isFreshLoad = state.preparing || state.preparingQuality;
    const shouldPlay = wasQualitySwitch
      ? Boolean(oldVideo && !oldVideo.paused)
      : true;
    const targetTime = isFreshLoad
      ? state.mediaStartAt >= 0
        ? state.mediaStartAt
        : (oldVideo?.currentTime ?? 0)
      : state.position;
    const videoDuration = Number.isFinite(video.duration) ? video.duration : 0;
    if (
      targetTime > 0.05 &&
      (!videoDuration || targetTime < videoDuration - 0.15)
    ) {
      try {
        video.currentTime = targetTime;
      } catch {
        // 忽略个别容器不支持定位的情况
      }
    }
    video.playbackRate = state.playbackRate;
    video.volume = state.volume;
    video.muted = state.muted;
    loadingSlotRef.current = null;
    activeSlotRef.current = slot;
    setActiveSlot(slot);
    setSwitching(false);
    setActiveReady(true);
    setPaused(!shouldPlay);
    if (oldVideo && oldVideo !== video) oldVideo.pause();
    handleMediaReady(src);
    if (shouldPlay) {
      void video.play().catch(() => {});
    }
  };

  const handleVideoError = (slot: Slot) => {
    const src = slotSrcRef.current[slot];
    if (!src) return;
    const state = usePlayerStore.getState();
    if (!state.media || state.media.url !== src) return;
    if (loadingSlotRef.current === slot) {
      loadingSlotRef.current = null;
      setSwitching(false);
      if (slot === activeSlotRef.current) setActiveReady(false);
      handleMediaError(src);
      return;
    }
    if (slot === activeSlotRef.current) {
      setActiveReady(false);
      handleError();
    }
  };

  const switchingEpisode = preparing && pendingIndex !== null;
  const hasPrevEpisode = episodeIndex > 0;
  const hasNextEpisode = episodeIndex + 1 < episodes.length;

  const togglePlay = useCallback(() => {
    const video = getActiveVideo();
    const state = usePlayerStore.getState();
    if (!video || !state.media) return;
    if (state.preparing && state.pendingIndex !== null) return;
    if (video.paused) {
      void video.play().catch(() => {});
    } else {
      video.pause();
    }
  }, [getActiveVideo]);

  const seekTo = (value: number) => {
    const video = getActiveVideo();
    const state = usePlayerStore.getState();
    if (!video || (state.preparing && state.pendingIndex !== null)) return;
    const max = Number.isFinite(video.duration)
      ? video.duration
      : totalDuration;
    const next = Math.min(Math.max(value, 0), max > 0 ? max : value);
    try {
      video.currentTime = next;
    } catch {
      return;
    }
    setSeekToken((token) => token + 1);
    handleTimeUpdate(next, max || 0);
  };

  const toggleFullscreen = useCallback(() => {
    if (document.fullscreenElement) {
      void document.exitFullscreen().catch(() => {});
      return;
    }
    void containerRef.current?.requestFullscreen().catch(() => {});
  }, []);

  useEffect(() => {
    if (nativeControls) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (
        event.defaultPrevented ||
        event.repeat ||
        event.isComposing ||
        event.ctrlKey ||
        event.altKey ||
        event.metaKey
      ) {
        return;
      }
      if (isTextEditingTarget(event.target)) return;
      if (event.code === "Space" || event.key === " ") {
        event.preventDefault();
        togglePlay();
      } else if (event.key === "Enter") {
        event.preventDefault();
        toggleFullscreen();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [nativeControls, toggleFullscreen, togglePlay]);

  const handleStageMouseMove = (event: ReactMouseEvent<HTMLDivElement>) => {
    if (nativeControls || !isFullscreen) return;
    if (isInBottomRevealZone(event.clientX, event.clientY)) {
      setShowFullscreenControls(true);
      return;
    }
    if (controlsInteractingRef.current || openMenu !== null) return;
    setShowFullscreenControls(false);
  };

  const handleStageMouseLeave = () => {
    if (nativeControls || !isFullscreen) return;
    if (controlsInteractingRef.current) return;
    setShowFullscreenControls(false);
  };

  const handleStagePointerDown = (
    event: ReactPointerEvent<HTMLDivElement>,
  ) => {
    if (
      nativeControls ||
      event.button !== 2 ||
      isPlayerInteractiveTarget(event.target) ||
      !media ||
      error
    ) {
      return;
    }
    event.preventDefault();
    const now = performance.now();
    const previous = lastRightClickRef.current;
    if (
      previous &&
      now - previous.time <= 400 &&
      Math.hypot(event.clientX - previous.x, event.clientY - previous.y) <= 12
    ) {
      lastRightClickRef.current = null;
      toggleFullscreen();
      return;
    }
    lastRightClickRef.current = {
      time: now,
      x: event.clientX,
      y: event.clientY,
    };
  };

  const handleDanmakuToggle = () => {
    if (openMenu === "danmaku") {
      setOpenMenu(null);
      return;
    }
    setBlockedText(danmaku.blockedWords.join(" "));
    setOpenMenu("danmaku");
  };

  const qualityLabel = useMemo(() => {
    if (selectedQuality) return selectedQuality;
    if (currentQuality) return `自动·${currentQuality}`;
    return "自动";
  }, [currentQuality, selectedQuality]);

  const showPill =
    activeReady && (preparing || switching) && !error;
  const showCenterLoader =
    !activeReady && (preparing || switching) && !error;
  const loadingText =
    preparingQuality || (switching && pendingIndex === null && preparing)
      ? "正在切换画质…"
      : pendingIndex !== null
        ? `正在加载第 ${pendingIndex + 1} 集…`
        : "正在加载视频…";
  const rateOptions = PLAYBACK_RATES;
  const speedOptions: Array<{ value: DanmakuSpeed; label: string }> = [
    { value: "slow", label: "慢" },
    { value: "normal", label: "中" },
    { value: "fast", label: "快" },
  ];

  return (
    <div
      ref={containerRef}
      className={clsx(
        "relative h-full w-full select-none overflow-hidden bg-black",
        className,
      )}
      onPointerDown={handleStagePointerDown}
      onDoubleClick={(event) => {
        if (
          nativeControls ||
          event.button !== 0 ||
          isPlayerInteractiveTarget(event.target) ||
          !activeReady ||
          error
        ) {
          return;
        }
        togglePlay();
      }}
      onMouseMove={handleStageMouseMove}
      onMouseLeave={handleStageMouseLeave}
      onContextMenu={(event) => {
        if (
          nativeControls ||
          isPlayerInteractiveTarget(event.target) ||
          !media ||
          error
        ) {
          return;
        }
        event.preventDefault();
      }}
    >
      {([0, 1] as const).map((slot) => (
        <video
          key={`slot-${slot}-${slotRev[slot]}`}
          ref={videoRefs[slot]}
          src={slotSrc[slot]}
          playsInline
          preload="auto"
          controls={nativeControls && slot === activeSlot && activeReady}
          className={clsx(
            "absolute inset-0 h-full w-full bg-black object-contain",
            slot === activeSlot && activeReady
              ? "z-[1] opacity-100"
              : "pointer-events-none z-0 opacity-0",
          )}
          onLoadedMetadata={(event) =>
            handleLoadedMetadata(slot, event.currentTarget)
          }
          onPlay={() => {
            if (slot !== activeSlotRef.current) return;
            setPaused(false);
          }}
          onPlaying={() => {
            if (slot !== activeSlotRef.current) return;
            setPaused(false);
          }}
          onPause={() => {
            if (slot !== activeSlotRef.current) return;
            setPaused(true);
          }}
          onTimeUpdate={(event) => {
            if (slot !== activeSlotRef.current) return;
            const video = event.currentTarget;
            handleTimeUpdate(video.currentTime, video.duration || 0);
          }}
          onEnded={() => {
            if (slot !== activeSlotRef.current) return;
            handleEnded();
          }}
          onError={() => handleVideoError(slot)}
        />
      ))}

      {!nativeControls && showCenterLoader && (
        <div className="absolute inset-0 z-30 flex flex-col items-center justify-center gap-2 bg-black text-sm text-white/75">
          <Loader2 size={24} className="animate-spin" />
          {loadingText}
        </div>
      )}

      {!nativeControls && !media && !preparing && !error && (
        <div className="absolute inset-0 z-20 flex flex-col items-center justify-center gap-2 text-sm text-hg-muted">
          <Play size={26} className="opacity-50" />
          选择分集开始播放
        </div>
      )}

      {!nativeControls && showPill && (
        <div className="pointer-events-none absolute left-1/2 top-3 z-30 flex -translate-x-1/2 items-center gap-2 rounded-full border border-white/10 bg-black/70 px-3 py-1.5 text-xs text-white shadow-lg backdrop-blur">
          <Loader2 size={13} className="animate-spin" />
          {loadingText}
        </div>
      )}

      {!nativeControls && danmaku.enabled && vid && activeReady && (
        <DanmakuLayer
          key={vid}
          items={danmakuData.vid === vid ? danmakuData.items : []}
          prefs={danmaku}
          paused={paused}
          seekToken={seekToken}
          getVideo={getActiveVideo}
        />
      )}

      {!nativeControls && qualityError && (
        <div className="absolute left-1/2 top-3 z-30 flex max-w-[90%] -translate-x-1/2 items-center gap-2 rounded-lg border border-amber-400/30 bg-black/80 px-3 py-1.5 text-xs text-amber-200 shadow-lg">
          <span className="truncate">{qualityError}</span>
          <button
            type="button"
            onClick={() => clearQualityError()}
            className="rounded p-0.5 text-amber-200/80 hover:bg-white/10 hover:text-white"
            title="关闭提示"
            aria-label="关闭提示"
          >
            <X size={12} />
          </button>
        </div>
      )}

      {!nativeControls && error && (
        <div className="absolute inset-0 z-40 flex flex-col items-center justify-center gap-3 bg-black/85 px-6 text-center text-sm text-white/80">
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

      {!nativeControls &&
        media &&
        (!isFullscreen || showFullscreenControls) && (
        <div
          ref={controlsRef}
          className="absolute inset-x-0 bottom-0 z-20 bg-gradient-to-t from-black/90 via-black/55 to-transparent px-3 pb-2.5 pt-8"
          onPointerDown={() => {
            controlsInteractingRef.current = true;
          }}
          onDoubleClick={(event) => event.stopPropagation()}
        >
          <input
            type="range"
            min={0}
            max={Math.max(totalDuration, 0.1)}
            step={0.1}
            value={Math.min(position, Math.max(totalDuration, 0.1))}
            disabled={switchingEpisode}
            onChange={(event) => seekTo(Number(event.target.value))}
            className="player-range w-full disabled:cursor-not-allowed disabled:opacity-60"
            style={{
              background: `linear-gradient(to right, var(--color-hg-accent) ${
                totalDuration > 0
                  ? Math.min(100, (position / totalDuration) * 100)
                  : 0
              }%, rgba(255,255,255,0.24) ${
                totalDuration > 0
                  ? Math.min(100, (position / totalDuration) * 100)
                  : 0
              }%)`,
            }}
            aria-label="播放进度"
          />

          <div className="mt-1.5 flex items-center gap-1.5">
            <button
              type="button"
              disabled={!hasPrevEpisode || preparing}
              onClick={() => void selectEpisode(episodeIndex - 1, 0)}
              className={CONTROL_BUTTON}
              title={hasPrevEpisode ? "上一集" : "已是第一集"}
              aria-label="上一集"
            >
              <SkipBack size={16} />
            </button>
            <button
              type="button"
              disabled={switchingEpisode}
              onClick={togglePlay}
              className={CONTROL_BUTTON}
              title={switchingEpisode ? "正在加载分集" : paused ? "播放" : "暂停"}
              aria-label={paused ? "播放" : "暂停"}
            >
              {paused ? <Play size={17} /> : <Pause size={17} />}
            </button>
            <button
              type="button"
              disabled={!hasNextEpisode || preparing}
              onClick={() => void selectEpisode(episodeIndex + 1, 0)}
              className={CONTROL_BUTTON}
              title={hasNextEpisode ? "下一集" : "已是最新一集"}
              aria-label="下一集"
            >
              <SkipForward size={16} />
            </button>
            <span className="min-w-[86px] text-[11px] tabular-nums text-white/80">
              {formatTime(position)} / {formatTime(totalDuration)}
            </span>
            <div className="min-w-0 flex-1" />

            <div className="relative">
              <button
                type="button"
                onClick={handleDanmakuToggle}
                className={clsx(
                  CONTROL_BUTTON,
                  danmaku.enabled ? "text-white" : "text-white/55",
                )}
                title="弹幕设置"
                aria-label="弹幕设置"
              >
                <Settings2 size={15} />
                弹
              </button>
              {openMenu === "danmaku" && (
                <div className={clsx(POPOVER, "right-0 w-72 space-y-3 p-3")}>
                  <div className="flex items-center justify-between">
                    <span className="font-medium">弹幕设置</span>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={danmaku.enabled}
                      onClick={() =>
                        setDanmaku({ enabled: !danmaku.enabled })
                      }
                      className={clsx(
                        "relative h-5 w-9 rounded-full transition-colors",
                        danmaku.enabled
                          ? "bg-hg-accent"
                          : "bg-white/20",
                      )}
                      title={danmaku.enabled ? "关闭弹幕" : "开启弹幕"}
                    >
                      <span
                        className={clsx(
                          "absolute top-0.5 h-4 w-4 rounded-full bg-white transition-all",
                          danmaku.enabled ? "left-[18px]" : "left-0.5",
                        )}
                      />
                    </button>
                  </div>
                  <div className="text-[11px] text-white/55">
                    只读弹幕，不会发送到服务器
                  </div>
                  <label className="block space-y-1">
                    <span className="flex justify-between text-[11px] text-white/75">
                      <span>透明度</span>
                      <span>{Math.round(danmaku.opacity * 100)}%</span>
                    </span>
                    <input
                      type="range"
                      min={20}
                      max={100}
                      step={5}
                      value={Math.round(danmaku.opacity * 100)}
                      onChange={(event) =>
                        setDanmaku({
                          opacity: Number(event.target.value) / 100,
                        })
                      }
                      className="player-range w-full"
                    />
                  </label>
                  <label className="block space-y-1">
                    <span className="flex justify-between text-[11px] text-white/75">
                      <span>字号</span>
                      <span>{danmaku.fontSize}px</span>
                    </span>
                    <input
                      type="range"
                      min={14}
                      max={34}
                      step={2}
                      value={danmaku.fontSize}
                      onChange={(event) =>
                        setDanmaku({ fontSize: Number(event.target.value) })
                      }
                      className="player-range w-full"
                    />
                  </label>
                  <label className="block space-y-1">
                    <span className="flex justify-between text-[11px] text-white/75">
                      <span>显示区域</span>
                      <span>顶部 {danmaku.area}%</span>
                    </span>
                    <input
                      type="range"
                      min={20}
                      max={100}
                      step={10}
                      value={danmaku.area}
                      onChange={(event) =>
                        setDanmaku({ area: Number(event.target.value) })
                      }
                      className="player-range w-full"
                    />
                  </label>
                  <div className="space-y-1">
                    <span className="text-[11px] text-white/75">速度</span>
                    <div className="grid grid-cols-3 gap-1">
                      {speedOptions.map((option) => (
                        <button
                          key={option.value}
                          type="button"
                          onClick={() =>
                            setDanmaku({ speed: option.value })
                          }
                          className={clsx(
                            "rounded-md border px-2 py-1 text-[11px]",
                            danmaku.speed === option.value
                              ? "border-hg-accent/70 bg-hg-accent/20 text-white"
                              : "border-white/10 bg-white/5 text-white/70 hover:bg-white/10",
                          )}
                        >
                          {option.label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <label className="block space-y-1">
                    <span className="text-[11px] text-white/75">屏蔽词</span>
                    <textarea
                      rows={2}
                      value={blockedText}
                      onChange={(event) => {
                        const value = event.target.value;
                        setBlockedText(value);
                        setDanmaku({
                          blockedWords: value.split(/[\s,，;；]+/),
                        });
                      }}
                      placeholder="用逗号、空格或换行分隔"
                      className="w-full resize-none rounded-md border border-white/10 bg-black/40 px-2 py-1.5 text-[11px] text-white outline-none placeholder:text-white/35 focus:border-hg-accent/60"
                    />
                  </label>
                </div>
              )}
            </div>

            <div className="relative">
              <button
                type="button"
                onClick={() =>
                  setOpenMenu((current) =>
                    current === "speed" ? null : "speed",
                  )
                }
                className={CONTROL_BUTTON}
                title="播放倍速"
              >
                {rateLabel(playbackRate)}
              </button>
              {openMenu === "speed" && (
                <div className={clsx(POPOVER, "right-0 w-24 p-1.5")}>
                  {rateOptions.map((rate) => (
                    <button
                      key={rate}
                      type="button"
                      onClick={() => {
                        setPlaybackRate(rate);
                        setOpenMenu(null);
                      }}
                      className={clsx(
                        "flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs",
                        playbackRate === rate
                          ? "bg-hg-accent/20 text-white"
                          : "text-white/80 hover:bg-white/10",
                      )}
                    >
                      {rateLabel(rate)}
                      {playbackRate === rate && <Check size={13} />}
                    </button>
                  ))}
                </div>
              )}
            </div>

            <div className="relative">
              <button
                type="button"
                onClick={() =>
                  setOpenMenu((current) =>
                    current === "quality" ? null : "quality",
                  )
                }
                className={clsx(CONTROL_BUTTON, "max-w-[112px]")}
                title="画质"
              >
                <span className="truncate">{qualityLabel}</span>
              </button>
              {openMenu === "quality" && (
                <div
                  className={clsx(
                    POPOVER,
                    "right-0 max-h-64 w-44 overflow-y-auto p-1.5",
                  )}
                >
                  <button
                    type="button"
                    onClick={() => {
                      void selectQuality("");
                      setOpenMenu(null);
                    }}
                    className={clsx(
                      "flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs",
                      selectedQuality === ""
                        ? "bg-hg-accent/20 text-white"
                        : "text-white/80 hover:bg-white/10",
                    )}
                  >
                    自动
                    {selectedQuality === "" && <Check size={13} />}
                  </button>
                  {qualities.map((option) => (
                    <button
                      key={`${option.label}-${option.codec}`}
                      type="button"
                      onClick={() => {
                        void selectQuality(option.label);
                        setOpenMenu(null);
                      }}
                      className={clsx(
                        "flex w-full items-center justify-between gap-2 rounded-md px-2 py-1.5 text-left text-xs",
                        selectedQuality === option.label
                          ? "bg-hg-accent/20 text-white"
                          : "text-white/80 hover:bg-white/10",
                      )}
                    >
                      <span className="truncate">{option.label}</span>
                      <span className="shrink-0 text-[10px] text-white/40">
                        {option.codec}
                      </span>
                    </button>
                  ))}
                  {qualities.length === 0 && (
                    <p className="px-2 py-2 text-[11px] text-white/50">
                      正在获取可用清晰度…
                    </p>
                  )}
                </div>
              )}
            </div>

            <div className="relative">
              <button
                type="button"
                onClick={() =>
                  setOpenMenu((current) =>
                    current === "volume" ? null : "volume",
                  )
                }
                className={CONTROL_BUTTON}
                title="音量"
                aria-label="音量"
              >
                {muted || volume <= 0 ? (
                  <VolumeX size={17} />
                ) : (
                  <Volume2 size={17} />
                )}
              </button>
              {openMenu === "volume" && (
                <div
                  className={clsx(
                    POPOVER,
                    "left-1/2 flex -translate-x-1/2 flex-col items-center gap-2 p-3",
                  )}
                >
                  <span className="text-[11px] tabular-nums text-white/85">
                    {Math.round((muted ? 0 : volume) * 100)}%
                  </span>
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.01}
                    value={muted ? 0 : volume}
                    onChange={(event) =>
                      setVolume(Number(event.target.value))
                    }
                    className="player-volume-range"
                    aria-label="音量大小"
                  />
                  <button
                    type="button"
                    onClick={() => toggleMuted()}
                    className="rounded-md px-2 py-1 text-[11px] text-white/75 hover:bg-white/10 hover:text-white"
                  >
                    {muted ? "取消静音" : "静音"}
                  </button>
                </div>
              )}
            </div>

            <button
              type="button"
              onClick={toggleFullscreen}
              className={CONTROL_BUTTON}
              title={isFullscreen ? "退出全屏" : "全屏"}
              aria-label={isFullscreen ? "退出全屏" : "全屏"}
            >
              {isFullscreen ? (
                <Minimize2 size={16} />
              ) : (
                <Maximize2 size={16} />
              )}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
