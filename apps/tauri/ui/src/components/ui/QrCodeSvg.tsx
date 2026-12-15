import { useMemo } from "react";

interface QrCodeSvgProps {
  value: string;
  size?: number;
}

/** Deterministic visual pairing matrix with finder patterns (zero external network calls). */
export function QrCodeSvg({ value, size = 160 }: QrCodeSvgProps) {
  const grid = 21;
  const cells = useMemo(() => {
    const out: boolean[][] = Array.from({ length: grid }, () => Array(grid).fill(false));
    const drawFinder = (ox: number, oy: number) => {
      for (let y = 0; y < 7; y++) {
        for (let x = 0; x < 7; x++) {
          const border = x === 0 || x === 6 || y === 0 || y === 6;
          const inner = x >= 2 && x <= 4 && y >= 2 && y <= 4;
          out[oy + y][ox + x] = border || inner;
        }
      }
    };
    drawFinder(0, 0);
    drawFinder(grid - 7, 0);
    drawFinder(0, grid - 7);

    let hash = 2166136261;
    for (let i = 0; i < value.length; i++) {
      hash ^= value.charCodeAt(i);
      hash = Math.imul(hash, 16777619);
    }

    for (let y = 0; y < grid; y++) {
      for (let x = 0; x < grid; x++) {
        const inFinder =
          (x < 8 && y < 8) || (x >= grid - 8 && y < 8) || (x < 8 && y >= grid - 8);
        if (inFinder) continue;
        hash ^= (x * 31 + y * 17) & 0xff;
        hash = Math.imul(hash, 16777619);
        out[y][x] = (hash & 1) === 1;
      }
    }
    return out;
  }, [value]);

  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${grid} ${grid}`}
      role="img"
      aria-label="Pairing QR code"
      className="rounded-[var(--radius-md)] bg-[var(--color-white)] p-2"
    >
      {cells.map((row, y) =>
        row.map((on, x) =>
          on ? (
            <rect key={`${x}-${y}`} x={x} y={y} width={1} height={1} fill="var(--color-qr-ink)" />
          ) : null
        )
      )}
    </svg>
  );
}
