import { useEffect, useMemo, useState } from "react";
import { api, errorText } from "../api";
import type { PageProps } from "../App";
import { Chart, axis, base, type Option } from "../components/Chart";
import { dateEs, eur, eur0, monthLabel, parseEurInput, pct, todayIso } from "../format";
import type { GoalInput, GoalProgress } from "../types";

interface FormState {
  name: string;
  target: string;
  monthly: string;
  targetDate: string;
  house: boolean;
  price: string;
  downPct: string;
  costsPct: string;
}

const EMPTY: FormState = { name: "", target: "", monthly: "", targetDate: "", house: false, price: "", downPct: "20", costsPct: "10" };

function toForm(g: GoalProgress): FormState {
  const hp = g.template_params;
  return {
    name: g.name,
    target: String(g.target_cents / 100).replace(".", ","),
    monthly: String(g.monthly_plan_cents / 100).replace(".", ","),
    targetDate: g.target_date ?? "",
    house: g.template === "casa",
    price: hp ? String(hp.price_cents / 100) : "",
    downPct: hp ? String(hp.down_payment_pct) : "20",
    costsPct: hp ? String(hp.costs_pct) : "10",
  };
}

function houseTarget(f: FormState): number | null {
  const price = parseEurInput(f.price);
  const d = Number(f.downPct.replace(",", "."));
  const c = Number(f.costsPct.replace(",", "."));
  if (price == null || !Number.isFinite(d) || !Number.isFinite(c)) return null;
  return Math.round((price * (d + c)) / 100);
}

export default function GoalsPage({ notify, version, changed }: PageProps) {
  const [goals, setGoals] = useState<GoalProgress[]>([]);
  const [editing, setEditing] = useState<number | "new" | null>(null);
  const [form, setForm] = useState<FormState>(EMPTY);

  const reload = () => api.goals().then(setGoals).catch((e) => notify(errorText(e), true));
  useEffect(() => { reload(); }, [version]); // eslint-disable-line react-hooks/exhaustive-deps

  const submit = async () => {
    const monthly = parseEurInput(form.monthly) ?? 0;
    let input: GoalInput;
    if (form.house) {
      const price = parseEurInput(form.price);
      const t = houseTarget(form);
      if (price == null || t == null) return notify("Indica el precio de la vivienda.", true);
      input = {
        name: form.name, target_cents: t, monthly_plan_cents: monthly, target_date: form.targetDate || null, template: "casa",
        template_params: { price_cents: price, down_payment_pct: Number(form.downPct.replace(",", ".")), costs_pct: Number(form.costsPct.replace(",", ".")) },
      };
    } else {
      const t = parseEurInput(form.target);
      if (t == null) return notify("Indica el importe meta.", true);
      input = { name: form.name, target_cents: t, monthly_plan_cents: monthly, target_date: form.targetDate || null, template: null, template_params: null };
    }
    try {
      if (editing === "new") await api.createGoal(input);
      else if (typeof editing === "number") await api.updateGoal(editing, input);
      setEditing(null);
      setForm(EMPTY);
      notify("Objetivo guardado.");
      reload();
      changed();
    } catch (e) { notify(errorText(e), true); }
  };

  return (
    <>
      <div className="page-head">
        <h1>Objetivos financieros</h1>
        <button className="btn primary" onClick={() => { setForm(EMPTY); setEditing("new"); }}>Nuevo objetivo</button>
      </div>

      {editing !== null && (
        <div className="card" style={{ marginBottom: 16 }}>
          <h2>{editing === "new" ? "Nuevo objetivo" : "Editar objetivo"}</h2>
          <div className="form-row">
            <label className="field">Nombre<input type="text" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} placeholder="Entrada de la casa" /></label>
            <label className="chk" style={{ paddingBottom: 8 }}><input type="checkbox" checked={form.house} onChange={(e) => setForm({ ...form, house: e.target.checked })} /> Plantilla "Casa"</label>
            {form.house ? (
              <>
                <label className="field">Precio vivienda (€)<input type="text" inputMode="decimal" value={form.price} onChange={(e) => setForm({ ...form, price: e.target.value })} placeholder="220.000" /></label>
                <label className="field">Entrada no financiada (%)<input type="number" value={form.downPct} onChange={(e) => setForm({ ...form, downPct: e.target.value })} style={{ width: 90 }} /></label>
                <label className="field" title="ITP o IVA, notaría, registro y gestoría. Orientativo: depende de la comunidad autónoma.">Gastos de compra (%) [S]<input type="number" value={form.costsPct} onChange={(e) => setForm({ ...form, costsPct: e.target.value })} style={{ width: 90 }} /></label>
                <div className="field">Meta calculada<b style={{ color: "var(--text)", padding: "7px 0" }}>{houseTarget(form) != null ? eur(houseTarget(form)!) : "—"}</b></div>
              </>
            ) : (
              <label className="field">Importe meta (€)<input type="text" inputMode="decimal" value={form.target} onChange={(e) => setForm({ ...form, target: e.target.value })} placeholder="9.000" /></label>
            )}
            <label className="field">Aportación mensual (€)<input type="text" inputMode="decimal" value={form.monthly} onChange={(e) => setForm({ ...form, monthly: e.target.value })} placeholder="250" /></label>
            <label className="field">Fecha meta (opcional)<input type="date" value={form.targetDate} onChange={(e) => setForm({ ...form, targetDate: e.target.value })} /></label>
            <button className="btn primary" onClick={submit}>Guardar</button>
            <button className="btn" onClick={() => setEditing(null)}>Cancelar</button>
          </div>
          {form.house && <p className="small muted">[S] En España los gastos de compra suelen sumar un 8-12 % del precio según la comunidad autónoma. Es una estimación orientativa.</p>}
        </div>
      )}

      {goals.length === 0 && editing === null && <div className="card empty">Aún no tienes objetivos. Crea uno con su importe meta y la aportación mensual prevista.</div>}

      <div className="grid">
        {goals.map((g) => (
          <GoalCard key={g.id} g={g} notify={notify} onChanged={() => { reload(); changed(); }}
            onEdit={() => { setForm(toForm(g)); setEditing(g.id); window.scrollTo({ top: 0, behavior: "smooth" }); }} />
        ))}
      </div>
    </>
  );
}

function GoalCard({ g, notify, onChanged, onEdit }: { g: GoalProgress; notify: PageProps["notify"]; onChanged: () => void; onEdit: () => void }) {
  const [amount, setAmount] = useState("");
  const [date, setDate] = useState(todayIso());
  const [showList, setShowList] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  const add = async () => {
    const c = parseEurInput(amount);
    if (c == null || c === 0) return notify("Indica un importe distinto de 0.", true);
    try { await api.addContribution(g.id, date, c, null); setAmount(""); onChanged(); } catch (e) { notify(errorText(e), true); }
  };
  const remove = async () => {
    if (!confirmDelete) { setConfirmDelete(true); window.setTimeout(() => setConfirmDelete(false), 4000); return; }
    try { await api.deleteGoal(g.id); onChanged(); } catch (e) { notify(errorText(e), true); }
  };

  const chart: Option = useMemo(() => ({
    ...base,
    grid: { ...base.grid, top: 16 },
    tooltip: { ...base.tooltip, trigger: "axis", valueFormatter: (v: number) => eur(v * 100) },
    xAxis: { ...axis, type: "category", boundaryGap: false, data: g.history.map((h) => monthLabel(h.month)), splitLine: { show: false } },
    yAxis: { ...axis, type: "value", max: (v: { max: number }) => Math.max(v.max, g.target_cents / 100), axisLabel: { color: "#9aa5b1", formatter: (v: number) => eur0(v * 100) } },
    series: [{
      name: "Aportado", type: "line", data: g.history.map((h) => h.cumulative_cents / 100), showSymbol: false, symbolSize: 8,
      lineStyle: { width: 2, color: "#338ced" }, itemStyle: { color: "#338ced" },
      markLine: { symbol: "none", silent: true, lineStyle: { color: "#6e7781", type: "dashed" }, label: { color: "#9aa5b1", formatter: `Meta ${eur0(g.target_cents)}`, position: "insideEndTop" }, data: [{ yAxis: g.target_cents / 100 }] },
    }],
  }), [g]);

  const status = g.on_track == null ? null : g.on_track
    ? <span className="tag good">✓ En plazo</span>
    : <span className="tag bad">✕ No llega a la fecha meta</span>;

  return (
    <div className="card">
      <div className="goal-head">
        <div>
          <h2 style={{ marginBottom: 2 }}>{g.name} {g.template === "casa" && <span className="tag">Casa</span>} {status}</h2>
          <div className="muted small">{eur(g.contributed_cents)} de {eur(g.target_cents)}{g.target_date ? ` · meta ${dateEs(g.target_date)}` : ""}</div>
        </div>
        <div className="goal-pct">{pct(g.percent)}</div>
      </div>
      <div className="progress" style={{ marginTop: 10 }} role="progressbar" aria-valuenow={Math.round(g.percent)} aria-valuemin={0} aria-valuemax={100}>
        <div style={{ width: `${Math.min(100, g.percent)}%` }} />
      </div>
      <div className="stats">
        <Stat l="Falta" v={eur(g.remaining_cents)} />
        <Stat l="Aportación mensual prevista" v={g.monthly_plan_cents > 0 ? eur(g.monthly_plan_cents) : "—"} />
        <Stat l="Media real (6 meses)" v={eur(g.avg_monthly_cents)} />
        <Stat
          l={`Proyección (${g.projection_basis === "plan" ? "según plan" : "según media"})`}
          v={g.months_remaining == null ? "Sin ritmo de ahorro" : g.months_remaining === 0 ? "Conseguido" : `${g.months_remaining} meses · ${dateEs(g.projected_date)}`}
        />
      </div>
      {g.required_monthly_cents != null && g.on_track === false && (
        <p className="small muted">Para llegar en la fecha meta necesitas aportar {eur(g.required_monthly_cents)} al mes.</p>
      )}
      {g.template_params && (
        <p className="small muted">
          Entrada {g.template_params.down_payment_pct} % ({eur(Math.round(g.template_params.price_cents * g.template_params.down_payment_pct / 100))}) + gastos {g.template_params.costs_pct} % ({eur(Math.round(g.template_params.price_cents * g.template_params.costs_pct / 100))}) sobre {eur(g.template_params.price_cents)}.
        </p>
      )}
      {g.history.length > 1 && <Chart option={chart} height={200} label={`Aportado acumulado de ${g.name}`} />}
      <div className="form-row" style={{ marginTop: 12 }}>
        <label className="field">Aportación (€)<input type="text" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} placeholder="250" style={{ width: 120 }} /></label>
        <label className="field">Fecha<input type="date" value={date} onChange={(e) => setDate(e.target.value)} /></label>
        <button className="btn primary" onClick={add}>Añadir aportación</button>
        <button className="btn" onClick={() => setShowList(!showList)}>{showList ? "Ocultar" : "Ver"} aportaciones ({g.contributions.length})</button>
        <button className="btn" onClick={onEdit}>Editar</button>
        <button className="btn danger" onClick={remove}>{confirmDelete ? "¿Seguro? Pulsa otra vez" : "Eliminar"}</button>
      </div>
      {showList && (
        <div className="list" style={{ marginTop: 10 }}>
          {[...g.contributions].reverse().map((c) => (
            <div className="list-row small" key={c.id}>
              <span>{dateEs(c.date)} {c.note && <span className="muted">· {c.note}</span>}</span>
              <span className="num">{eur(c.amount_cents)} <button className="btn link" onClick={async () => { await api.deleteContribution(c.id); onChanged(); }}>quitar</button></span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function Stat({ l, v }: { l: string; v: string }) {
  return <div><div className="stat-l">{l}</div><div className="stat-v">{v}</div></div>;
}
