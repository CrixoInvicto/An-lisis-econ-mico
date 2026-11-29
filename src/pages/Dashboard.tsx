import { useEffect, useMemo, useState } from "react";
import { api, errorText } from "../api";
import type { PageProps } from "../App";
import { Chart, axis, base, type Option } from "../components/Chart";
import { eur, eur0, monthLabel, pct } from "../format";
import type { Dashboard, GoalProgress } from "../types";

const SERIES_1 = "#338ced";
const SERIES_2 = "#e76624";
const ACCOUNT_KIND: Record<string, string> = { cash: "Efectivo", bank: "Banco", broker: "Bróker" };

export default function DashboardPage({ notify, version, nav }: PageProps) {
  const [d, setD] = useState<Dashboard | null>(null);
  const [goals, setGoals] = useState<GoalProgress[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    api.dashboard().then(setD).catch((e) => notify(errorText(e), true));
    api.goals().then(setGoals).catch(() => {});
  }, [version, notify]);

  const monthly: Option = useMemo(() => {
    const m = d?.monthly ?? [];
    return {
      ...base,
      legend: { top: 0, left: 0, textStyle: { color: "#9aa5b1" }, itemWidth: 12, itemHeight: 12 },
      tooltip: { ...base.tooltip, trigger: "axis", axisPointer: { type: "shadow" }, valueFormatter: (v: number) => eur(v * 100) },
      xAxis: { ...axis, type: "category", data: m.map((p) => monthLabel(p.month)), splitLine: { show: false } },
      yAxis: { ...axis, type: "value", axisLabel: { color: "#9aa5b1", formatter: (v: number) => eur0(v * 100) } },
      series: [
        { name: "Ingresos", type: "bar", data: m.map((p) => p.income_cents / 100), itemStyle: { color: SERIES_1, borderRadius: [4, 4, 0, 0] }, barGap: "10%", barMaxWidth: 18 },
        { name: "Gastos", type: "bar", data: m.map((p) => p.expense_cents / 100), itemStyle: { color: SERIES_2, borderRadius: [4, 4, 0, 0] }, barMaxWidth: 18 },
      ],
    };
  }, [d]);

  const byCategory: Option = useMemo(() => {
    const all = d?.by_category ?? [];
    const top = all.slice(0, 8);
    const rest = all.slice(8).reduce((a, c) => a + c.amount_cents, 0);
    const rows = rest > 0 ? [...top, { name: "Resto", amount_cents: rest }] : top;
    const total = all.reduce((a, c) => a + c.amount_cents, 0) || 1;
    const data = [...rows].reverse();
    return {
      ...base,
      grid: { ...base.grid, top: 8, right: 70 },
      tooltip: { ...base.tooltip, trigger: "item", formatter: (p: any) => `${p.name}<br/><b>${eur(p.value * 100)}</b> · ${pct((p.value * 10000) / total, 1)}` },
      xAxis: { ...axis, type: "value", axisLabel: { show: false }, splitLine: { show: false } },
      yAxis: { ...axis, type: "category", data: data.map((r) => r.name), axisLine: { show: false } },
      series: [{
        type: "bar", data: data.map((r) => r.amount_cents / 100), barMaxWidth: 16,
        itemStyle: { color: SERIES_1, borderRadius: [0, 4, 4, 0] },
        label: { show: true, position: "right", color: "#9aa5b1", formatter: (p: any) => eur0(p.value * 100) },
      }],
    };
  }, [d]);

  const netWorth: Option = useMemo(() => {
    const n = d?.net_worth ?? [];
    return {
      ...base,
      grid: { ...base.grid, top: 12 },
      tooltip: { ...base.tooltip, trigger: "axis", valueFormatter: (v: number) => eur(v * 100) },
      xAxis: { ...axis, type: "category", boundaryGap: false, data: n.map((p) => monthLabel(p.month)), splitLine: { show: false } },
      yAxis: { ...axis, type: "value", scale: true, axisLabel: { color: "#9aa5b1", formatter: (v: number) => eur0(v * 100) } },
      series: [{
        name: "Patrimonio", type: "line", data: n.map((p) => p.balance_cents / 100), smooth: 0.25, showSymbol: false, symbolSize: 8,
        lineStyle: { width: 2, color: SERIES_1 }, itemStyle: { color: SERIES_1 },
        areaStyle: { color: { type: "linear", x: 0, y: 0, x2: 0, y2: 1, colorStops: [{ offset: 0, color: "#338ced33" }, { offset: 1, color: "#338ced00" }] } },
      }],
    };
  }, [d]);

  const loadSample = async () => {
    setLoading(true);
    try {
      await api.loadSample();
      notify("Datos de ejemplo cargados.");
      setD(await api.dashboard());
      setGoals(await api.goals());
    } catch (e) { notify(errorText(e), true); } finally { setLoading(false); }
  };

  if (!d) return <div className="empty">Cargando…</div>;
  const k = d.kpis;
  const empty = d.accounts.length === 0;

  return (
    <>
      <div className="page-head">
        <h1>Resumen</h1>
        <span className="muted small">Mes en curso: {monthLabel(k.month)}</span>
      </div>

      {empty && (
        <div className="card empty">
          <p>Aún no hay movimientos. Las conexiones con Google, Sabadell, Santander y Trade Republic se activan en Ajustes cuando estén las cuentas.</p>
          <button className="btn primary" disabled={loading} onClick={loadSample}>{loading ? "Cargando…" : "Cargar datos de ejemplo"}</button>
        </div>
      )}

      {!empty && (k.review_count > 0 || k.uncategorized_count > 0) && (
        <div className="banner warn">
          <span className="icon" aria-hidden>!</span>
          <span>
            {k.review_count > 0 && <><button className="btn link" onClick={() => nav("transactions", { review: true })}>{k.review_count} por revisar</button> (fecha imposible o dato no válido). </>}
            {k.uncategorized_count > 0 && <><button className="btn link" onClick={() => nav("transactions", { uncategorized: true })}>{k.uncategorized_count} sin categoría</button>.</>}
          </span>
        </div>
      )}

      {!empty && (
        <>
          <div className="grid kpis">
            <Kpi label="Gastos del mes" value={eur(k.expense_cents)} sub="Sin traspasos internos" />
            <Kpi label="Ingresos del mes" value={eur(k.income_cents)} />
            <Kpi label="Ahorro del mes" value={eur(k.savings_cents)} sub={k.savings_rate == null ? "Sin ingresos este mes" : `Tasa de ahorro ${pct(k.savings_rate)}`} />
            <Kpi label="Patrimonio" value={eur(k.net_worth_cents)} sub="Suma de cuentas (sin valorar cartera)" />
          </div>

          <div className="grid two" style={{ marginTop: 16 }}>
            <div className="card">
              <h2>Ingresos y gastos · últimos 12 meses</h2>
              <Chart option={monthly} label="Barras de ingresos y gastos por mes" />
            </div>
            <div className="card">
              <h2>Gasto por categoría · últimos 12 meses</h2>
              <Chart option={byCategory} label="Barras de gasto por categoría" />
            </div>
          </div>

          <div className="grid two" style={{ marginTop: 16 }}>
            <div className="card">
              <h2>Patrimonio</h2>
              <Chart option={netWorth} height={240} label="Línea de patrimonio acumulado por mes" />
            </div>
            <div className="card">
              <h2>Cuentas</h2>
              <div className="list">
                {d.accounts.map((a) => (
                  <div className="list-row" key={a.account_id}>
                    <span>{a.name} <span className="tag">{ACCOUNT_KIND[a.kind] ?? a.kind}</span></span>
                    <span className="num">{eur(a.balance_cents)}</span>
                  </div>
                ))}
              </div>
              {goals.length > 0 && (
                <>
                  <h2 style={{ marginTop: 18 }}>Objetivos</h2>
                  {goals.map((g) => (
                    <div key={g.id} style={{ marginBottom: 10, cursor: "pointer" }} onClick={() => nav("goals")}>
                      <div className="goal-head small"><span>{g.name}</span><span className="num">{pct(g.percent)}</span></div>
                      <div className="progress" role="progressbar" aria-valuenow={Math.round(g.percent)} aria-valuemin={0} aria-valuemax={100}>
                        <div style={{ width: `${Math.min(100, g.percent)}%` }} />
                      </div>
                    </div>
                  ))}
                </>
              )}
            </div>
          </div>
        </>
      )}
    </>
  );
}

function Kpi({ label, value, sub }: { label: string; value: string; sub?: string }) {
  return (
    <div className="card">
      <div className="kpi-label">{label}</div>
      <div className="kpi-value">{value}</div>
      {sub && <div className="kpi-sub">{sub}</div>}
    </div>
  );
}
