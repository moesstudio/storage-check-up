import { ZoomIn, ZoomOut } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { SurfaceBlockState } from "../../types/storage";

interface SectorGridCanvasProps {
  blockStates: SurfaceBlockState[];
  completedBlocks: number;
  goodBlocks: number;
  slowBlocks: number;
  weakBlocks: number;
  badBlocks: number;
  scanning: boolean;
}

export function SectorGridCanvas({
  blockStates,
  completedBlocks,
  goodBlocks,
  slowBlocks,
  weakBlocks,
  badBlocks,
  scanning,
}: SectorGridCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [zoomCluster, setZoomCluster] = useState(false);

  const visibleCount = zoomCluster ? 2500 : 10000;
  const cols = zoomCluster ? 50 : 100;

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const styles = getComputedStyle(document.documentElement);
    const colorMap: Record<SurfaceBlockState, string> = {
      untested: styles.getPropertyValue("--color-border").trim(),
      good: styles.getPropertyValue("--color-success").trim(),
      slow: styles.getPropertyValue("--color-warning").trim(),
      weak: styles.getPropertyValue("--color-sector-weak").trim(),
      bad: styles.getPropertyValue("--color-danger").trim(),
    };
    const activeColor = styles.getPropertyValue("--color-info").trim();
    const bgColor = styles.getPropertyValue("--color-bg").trim();

    const width = canvas.width;
    const height = canvas.height;
    ctx.fillStyle = bgColor;
    ctx.fillRect(0, 0, width, height);

    const rows = Math.ceil(visibleCount / cols);
    const gap = 2;
    const cellW = Math.max(2, (width - gap * (cols - 1)) / cols);
    const cellH = Math.max(2, (height - gap * (rows - 1)) / rows);

    const startOffset = zoomCluster ? Math.max(0, Math.min(completedBlocks - 500, 7500)) : 0;

    for (let i = 0; i < visibleCount; i++) {
      const idx = startOffset + i;
      if (idx >= blockStates.length) break;
      const state = blockStates[idx];
      const col = i % cols;
      const row = Math.floor(i / cols);
      const x = col * (cellW + gap);
      const y = row * (cellH + gap);

      ctx.fillStyle = scanning && idx === completedBlocks ? activeColor : colorMap[state];
      ctx.fillRect(x, y, cellW, cellH);
    }
  }, [blockStates, completedBlocks, scanning, zoomCluster, cols, visibleCount]);

  const pct = blockStates.length > 0 ? Math.round((completedBlocks / blockStates.length) * 100) : 0;

  return (
    <div className="card-surface p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-[14px] font-semibold m-0">
            Sector Surface Map ({blockStates.length.toLocaleString()} blocks)
          </h3>
          <p className="text-[12px] text-[var(--color-text-muted)] font-mono-data m-0">
            {completedBlocks.toLocaleString()} / {blockStates.length.toLocaleString()} verified ({pct}%)
          </p>
        </div>
        <button
          type="button"
          onClick={() => setZoomCluster((z) => !z)}
          className="inline-flex items-center gap-1.5 text-[12px] px-3 py-1.5 rounded-[var(--radius-sm)] bg-[var(--color-surface-elevated)] border border-[var(--color-border)] text-[var(--color-text)] hover:bg-[var(--color-border)] cursor-pointer"
        >
          {zoomCluster ? <ZoomOut className="w-3.5 h-3.5" /> : <ZoomIn className="w-3.5 h-3.5" />}
          <span>{zoomCluster ? "Full 10k Overview" : "Zoom Active Cluster"}</span>
        </button>
      </div>

      <div className="w-full overflow-hidden rounded-[var(--radius-md)] border border-[var(--color-border)] bg-[var(--color-bg)] p-2">
        <canvas
          ref={canvasRef}
          width={900}
          height={320}
          className="w-full h-[260px] md:h-[320px] block"
          aria-label={`Sector map progress ${pct} percent. ${goodBlocks} good, ${slowBlocks} slow, ${weakBlocks} weak, ${badBlocks} bad blocks.`}
        />
      </div>

      <div
        role="progressbar"
        aria-label="Sector verification progress"
        aria-valuenow={pct}
        aria-valuemin={0}
        aria-valuemax={100}
        className="h-2 w-full rounded-[var(--radius-pill)] bg-[var(--color-surface-elevated)] overflow-hidden"
      >
        <div
          className="h-full bg-[var(--color-accent)] transition-all duration-[var(--motion-fast)]"
          style={{ width: `${pct}%` }}
        />
      </div>

      <div className="flex flex-wrap items-center gap-3 text-[12px] font-mono-data">
        <span className="inline-flex items-center gap-1.5">
          <span className="w-3 h-3 rounded-[2px] bg-[var(--color-success)]" />
          Good: {goodBlocks.toLocaleString()}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="w-3 h-3 rounded-[2px] bg-[var(--color-warning)]" />
          Slow: {slowBlocks.toLocaleString()}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="w-3 h-3 rounded-[2px] bg-[var(--color-sector-weak)]" />
          Weak: {weakBlocks.toLocaleString()}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="w-3 h-3 rounded-[2px] bg-[var(--color-danger)]" />
          Bad: {badBlocks.toLocaleString()}
        </span>
        <span className="inline-flex items-center gap-1.5 text-[var(--color-text-muted)]">
          <span className="w-3 h-3 rounded-[2px] bg-[var(--color-border)]" />
          Untested: {(blockStates.length - completedBlocks).toLocaleString()}
        </span>
      </div>
    </div>
  );
}
