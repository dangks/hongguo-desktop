import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import clsx from "clsx";
import { Info, TriangleAlert } from "lucide-react";

export interface ConfirmOptions {
  title: string;
  description?: string;
  confirmText?: string;
  cancelText?: string;
  tone?: "danger" | "default";
}

interface ConfirmRequest {
  id: number;
  options: ConfirmOptions;
  resolve: (confirmed: boolean) => void;
}

let queue: ConfirmRequest[] = [];
let notify: (() => void) | null = null;
let nextId = 1;

function emit() {
  notify?.();
}

function settle(id: number, confirmed: boolean) {
  const current = queue[0];
  if (!current || current.id !== id) return;
  queue = queue.slice(1);
  current.resolve(confirmed);
  emit();
}

export function confirmAction(options: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    queue = [...queue, { id: nextId++, options, resolve }];
    emit();
  });
}

export function ConfirmHost() {
  const [request, setRequest] = useState<ConfirmRequest | null>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const descriptionId = useId();

  useEffect(() => {
    const sync = () => setRequest(queue[0] ?? null);
    notify = sync;
    sync();
    return () => {
      if (notify === sync) notify = null;
    };
  }, []);

  useEffect(() => {
    if (!request) return;
    const frame = window.requestAnimationFrame(() => {
      cancelRef.current?.focus();
    });
    return () => window.cancelAnimationFrame(frame);
  }, [request]);

  useEffect(() => {
    if (!request) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        settle(request.id, false);
        return;
      }
      if (event.key !== "Tab") return;
      const focusable = dialogRef.current?.querySelectorAll<HTMLElement>(
        'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
      );
      if (!focusable || focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [request]);

  if (!request) return null;

  const { options } = request;
  const danger = (options.tone ?? "danger") === "danger";

  return createPortal(
    <div
      className="confirm-overlay fixed inset-0 z-[200] flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) settle(request.id, false);
      }}
    >
      <div
        ref={dialogRef}
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={options.description ? descriptionId : undefined}
        className="confirm-dialog w-full max-w-[380px] overflow-hidden rounded-2xl border border-white/10 bg-[#181820] shadow-2xl shadow-black/60"
      >
        <div className="p-5">
          <div className="flex items-start gap-3.5">
            <div
              className={clsx(
                "flex h-10 w-10 shrink-0 items-center justify-center rounded-xl ring-1 ring-inset",
                danger
                  ? "bg-red-500/15 text-red-300 ring-red-400/25"
                  : "bg-hg-accent/15 text-hg-accent ring-hg-accent/25",
              )}
            >
              {danger ? <TriangleAlert size={20} /> : <Info size={20} />}
            </div>
            <div className="min-w-0 flex-1 pt-0.5">
              <h2
                id={titleId}
                className="text-base font-semibold leading-6 text-hg-text"
              >
                {options.title}
              </h2>
              {options.description && (
                <p
                  id={descriptionId}
                  className="mt-1.5 whitespace-pre-line text-[13px] leading-5 text-hg-muted"
                >
                  {options.description}
                </p>
              )}
            </div>
          </div>
          <div className="mt-5 flex justify-end gap-2">
            <button
              ref={cancelRef}
              type="button"
              onClick={() => settle(request.id, false)}
              className="rounded-lg border border-hg-border bg-white/[0.03] px-4 py-2 text-xs font-medium text-hg-muted transition-colors hover:bg-white/10 hover:text-hg-text focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/25"
            >
              {options.cancelText ?? "取消"}
            </button>
            <button
              type="button"
              onClick={() => settle(request.id, true)}
              className={clsx(
                "rounded-lg px-4 py-2 text-xs font-medium text-white transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-offset-[#181820]",
                danger
                  ? "bg-gradient-to-r from-red-500 to-orange-500 shadow-lg shadow-red-500/20 hover:brightness-110 focus-visible:ring-red-400"
                  : "bg-hg-accent shadow-lg shadow-hg-accent/20 hover:bg-hg-accent/90 focus-visible:ring-hg-accent",
              )}
            >
              {options.confirmText ?? "确定"}
            </button>
          </div>
        </div>
      </div>
    </div>,
    document.body,
  );
}
