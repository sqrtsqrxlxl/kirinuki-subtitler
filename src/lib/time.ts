/** 75.5 -> "01:15.50"; hours appear only when needed. */
export function formatTime(t: number, decimals = 2): string {
  const unit = 10 ** decimals;
  const n = Math.round(Math.max(0, t) * unit);
  const s = Math.floor(n / unit);
  const pad = (v: number) => String(v).padStart(2, "0");
  const h = Math.floor(s / 3600);
  const base = `${h ? `${h}:` : ""}${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}`;
  return decimals ? `${base}.${String(n % unit).padStart(decimals, "0")}` : base;
}

/** Reads "1:02:03.5", "2:03" or "3.5". Null when it isn't a time. */
export function parseTime(text: string): number | null {
  const parts = text.trim().replace(",", ".").split(":");
  if (parts.length > 3 || !parts.every((p, i) => (i === parts.length - 1 ? /^\d+(\.\d*)?$/ : /^\d+$/).test(p))) return null;
  return parts.reduce((total, p) => total * 60 + Number(p), 0);
}
