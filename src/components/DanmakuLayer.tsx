import { useEffect, useRef, useState } from "react";
import type { DanmakuItem } from "../lib/api";
import type { DanmakuPrefs } from "../stores/playerStore";

interface DanmakuLayerProps {
  items: DanmakuItem[];
  prefs: DanmakuPrefs;
  paused: boolean;
  seekToken: number;
  getVideo: () => HTMLVideoElement | null;
}

interface Bullet {
  key: string;
  text: string;
  top: number;
  duration: number;
  fontSize: number;
}

const SPEED_SECONDS = {
  slow: 12,
  normal: 8,
  fast: 5,
} as const;

export default function DanmakuLayer({
  items,
  prefs,
  paused,
  seekToken,
  getVideo,
}: DanmakuLayerProps) {
  const [bullets, setBullets] = useState<Bullet[]>([]);
  const itemsRef = useRef(items);
  const prefsRef = useRef(prefs);
  const pausedRef = useRef(paused);
  const getVideoRef = useRef(getVideo);
  const lastTimeRef = useRef<number | null>(null);
  const emittedRef = useRef<Set<string>>(new Set());
  const laneRef = useRef(0);

  useEffect(() => {
    itemsRef.current = items;
  }, [items]);

  useEffect(() => {
    prefsRef.current = prefs;
  }, [prefs]);

  useEffect(() => {
    pausedRef.current = paused;
  }, [paused]);

  useEffect(() => {
    getVideoRef.current = getVideo;
  }, [getVideo]);

  useEffect(() => {
    emittedRef.current.clear();
    laneRef.current = 0;
    lastTimeRef.current = null;
    setBullets((current) => (current.length ? [] : current));
  }, [seekToken]);

  useEffect(() => {
    let frame = 0;
    let lastCheck = 0;
    const tick = (timestamp: number) => {
      frame = window.requestAnimationFrame(tick);
      if (timestamp - lastCheck < 40) return;
      lastCheck = timestamp;
      const video = getVideoRef.current();
      if (!video) return;
      const now = Number.isFinite(video.currentTime) ? video.currentTime : 0;
      const previous = lastTimeRef.current;
      if (
        previous === null ||
        Math.abs(now - previous) > 1.5
      ) {
        lastTimeRef.current = now;
        emittedRef.current.clear();
        laneRef.current = 0;
        setBullets((current) => (current.length ? [] : current));
        return;
      }
      lastTimeRef.current = now;
      if (pausedRef.current || video.paused) return;
      const currentPrefs = prefsRef.current;
      if (!currentPrefs.enabled) return;
      const blocked = currentPrefs.blockedWords.map((word) =>
        word.toLowerCase(),
      );
      const nowMs = now * 1000;
      const due: DanmakuItem[] = [];
      for (const item of itemsRef.current) {
        if (emittedRef.current.has(item.id)) continue;
        if (item.offset_ms > nowMs + 40) continue;
        if (item.offset_ms < nowMs - 1500) continue;
        const lower = item.text.toLowerCase();
        if (blocked.some((word) => lower.includes(word))) {
          emittedRef.current.add(item.id);
          continue;
        }
        emittedRef.current.add(item.id);
        due.push(item);
      }
      if (!due.length) return;
      const lanes = Math.max(2, Math.floor(currentPrefs.area / 10));
      const laneHeight = currentPrefs.area / lanes;
      const duration = SPEED_SECONDS[currentPrefs.speed] ?? 8;
      const created: Bullet[] = due.map((item) => {
        const lane = laneRef.current % lanes;
        laneRef.current += 1;
        return {
          key: `${item.id}-${laneRef.current}`,
          text: item.text,
          top: lane * laneHeight + laneHeight * 0.25,
          duration,
          fontSize: currentPrefs.fontSize,
        };
      });
      setBullets((current) => [...current, ...created]);
    };
    frame = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(frame);
  }, []);

  if (!prefs.enabled) return null;

  return (
    <div
      className="pointer-events-none absolute inset-0 z-10 overflow-hidden"
      style={{ opacity: prefs.opacity }}
      aria-hidden
    >
      {bullets.map((bullet) => (
        <span
          key={bullet.key}
          className="danmaku-item absolute whitespace-nowrap font-semibold text-white"
          style={{
            top: `${bullet.top}%`,
            fontSize: `${bullet.fontSize}px`,
            animationDuration: `${bullet.duration}s`,
            animationPlayState: paused ? "paused" : "running",
            textShadow: "0 1px 2px rgba(0,0,0,0.95), 0 0 6px rgba(0,0,0,0.75)",
          }}
          onAnimationEnd={() =>
            setBullets((current) =>
              current.filter((entry) => entry.key !== bullet.key),
            )
          }
        >
          {bullet.text}
        </span>
      ))}
    </div>
  );
}
