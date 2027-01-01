import { useEffect, useRef, useState } from "react";
import { VideoPlayer } from "./VideoPlayer";
import { usePlayerStore } from "../stores/playerStore";

interface StageVideoProps {
  className?: string;
}

export default function StageVideo({ className }: StageVideoProps) {
  const media = usePlayerStore((state) => state.media);
  const preparing = usePlayerStore((state) => state.preparing);
  const position = usePlayerStore((state) => state.position);
  const handleTimeUpdate = usePlayerStore((state) => state.handleTimeUpdate);
  const handleEnded = usePlayerStore((state) => state.handleEnded);
  const handleError = usePlayerStore((state) => state.handleError);
  const videoRef = useRef<HTMLVideoElement>(null);
  const [src, setSrc] = useState<string | undefined>(media?.url);

  useEffect(() => {
    return () => usePlayerStore.getState().flushHistory();
  }, []);

  useEffect(() => {
    if (preparing || !media?.url) {
      videoRef.current?.pause();
      return;
    }
    videoRef.current?.pause();
    setSrc(media.url);
  }, [media?.url, preparing]);

  useEffect(() => {
    if (preparing || !media?.url || !src || media.url !== src) return;
    const video = videoRef.current;
    if (!video) return;
    void video.play().catch(() => {});
  }, [src, media?.url, preparing]);

  return (
    <VideoPlayer
      ref={videoRef}
      src={src}
      autoPlay
      className={className}
      onLoadedMetadata={(video) => {
        const active = usePlayerStore.getState().media;
        if (!active || active.url !== src) return;
        if (
          position > 0.5 &&
          Number.isFinite(video.duration) &&
          position < video.duration - 1
        ) {
          video.currentTime = position;
        }
      }}
      onTimeUpdate={(current, duration) => {
        const active = usePlayerStore.getState();
        if (!active.media || active.preparing) return;
        handleTimeUpdate(current, duration);
      }}
      onEnded={() => {
        const active = usePlayerStore.getState();
        if (!active.media || active.preparing) return;
        handleEnded();
      }}
      onError={() => {
        const active = usePlayerStore.getState();
        if (!active.media || active.preparing) return;
        handleError();
      }}
    />
  );
}
