const eurFmt = new Intl.NumberFormat("es-ES", { style: "currency", currency: "EUR" });
const eurShort = new Intl.NumberFormat("es-ES", { style: "currency", currency: "EUR", maximumFractionDigits: 0 });

export const eur = (cents: number) => eurFmt.format(cents / 100);
export const eur0 = (cents: number) => eurShort.format(cents / 100);
export const pct = (v: number, digits = 0) =>
  `${v.toLocaleString("es-ES", { maximumFractionDigits: digits, minimumFractionDigits: digits })} %`;

const MONTHS = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

/** "2026-11" → "nov 26" */
export function monthLabel(ym: string): string {
  const [y, m] = ym.split("-");
  return `${MONTHS[Number(m) - 1]} ${y.slice(2)}`;
}

/** "2026-11-29" → "29/11/2026" */
export function dateEs(iso: string | null): string {
  if (!iso) return "—";
  const [y, m, d] = iso.split("-");
  return `${d}/${m}/${y}`;
}

export function todayIso(): string {
  const d = new Date();
  return new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 10);
}

/** "1.234,56" o "1234.56" → céntimos */
export function parseEurInput(s: string): number | null {
  const t = s.trim().replace(/[€\s]/g, "");
  if (!t) return null;
  const n = t.includes(",") ? Number(t.replace(/\./g, "").replace(",", ".")) : Number(t);
  return Number.isFinite(n) ? Math.round(n * 100) : null;
}

export const KIND_LABEL: Record<string, string> = {
  expense: "Gasto",
  income: "Ingreso",
  internal_transfer: "Traspaso",
  transfer: "Traspaso",
};
