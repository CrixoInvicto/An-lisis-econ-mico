import { useEffect, useState } from "react";
import { api, errorText } from "../api";
import type { PageProps } from "../App";
import { dateEs, eur, KIND_LABEL } from "../format";
import type { Account, Category, Transaction, TxFilter } from "../types";

export function categoryLabel(c: Category, all: Category[]): string {
  const parent = c.parent_id ? all.find((p) => p.id === c.parent_id) : null;
  return parent ? `${parent.name} › ${c.name}` : c.name;
}

export default function TransactionsPage({ notify, changed, version, initial }: PageProps & { initial: { review?: boolean; uncategorized?: boolean } }) {
  const [rows, setRows] = useState<Transaction[]>([]);
  const [cats, setCats] = useState<Category[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [learn, setLearn] = useState(true);
  const [f, setF] = useState<TxFilter>({ only_review: !!initial.review, only_uncategorized: !!initial.uncategorized, limit: 1000 });
  const [reviewDates, setReviewDates] = useState<Record<number, string>>({});

  useEffect(() => {
    api.categories().then(setCats).catch(() => {});
    api.accounts().then(setAccounts).catch(() => {});
  }, [version]);

  useEffect(() => {
    const t = window.setTimeout(() => api.transactions(f).then(setRows).catch((e) => notify(errorText(e), true)), 150);
    return () => window.clearTimeout(t);
  }, [f, version, notify]);

  const sortedCats = [...cats].sort((a, b) => categoryLabel(a, cats).localeCompare(categoryLabel(b, cats), "es"));

  const setCategory = async (t: Transaction, categoryId: number) => {
    try {
      await api.setCategory(t.id, categoryId, learn);
      notify(learn ? `Categoría guardada. Se ha creado una regla para "${t.concept}".` : "Categoría guardada.");
      changed();
    } catch (e) { notify(errorText(e), true); }
  };

  const resolve = async (t: Transaction) => {
    const date = reviewDates[t.id] || null;
    if (!t.date && !date) { notify("Indica una fecha válida antes de resolver.", true); return; }
    try { await api.resolveReview(t.id, date); changed(); } catch (e) { notify(errorText(e), true); }
  };

  return (
    <>
      <div className="page-head">
        <h1>Movimientos</h1>
        <span className="muted small">{rows.length} movimientos{rows.length >= (f.limit ?? 0) ? " (límite)" : ""}</span>
      </div>
      <div className="filters">
        <input type="search" placeholder="Buscar concepto o nota" value={f.search ?? ""} onChange={(e) => setF({ ...f, search: e.target.value })} />
        <select value={f.account_id ?? ""} onChange={(e) => setF({ ...f, account_id: e.target.value ? Number(e.target.value) : null })} aria-label="Cuenta">
          <option value="">Todas las cuentas</option>
          {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
        </select>
        <select value={f.category_id ?? ""} onChange={(e) => setF({ ...f, category_id: e.target.value ? Number(e.target.value) : null })} aria-label="Categoría">
          <option value="">Todas las categorías</option>
          {sortedCats.map((c) => <option key={c.id} value={c.id}>{categoryLabel(c, cats)}</option>)}
        </select>
        <input type="date" value={f.from ?? ""} onChange={(e) => setF({ ...f, from: e.target.value || null })} aria-label="Desde" />
        <input type="date" value={f.to ?? ""} onChange={(e) => setF({ ...f, to: e.target.value || null })} aria-label="Hasta" />
        <label className="chk"><input type="checkbox" checked={!!f.only_review} onChange={(e) => setF({ ...f, only_review: e.target.checked })} /> Revisar</label>
        <label className="chk"><input type="checkbox" checked={!!f.only_uncategorized} onChange={(e) => setF({ ...f, only_uncategorized: e.target.checked })} /> Sin categoría</label>
        <label className="chk" title="Al cambiar una categoría, crea una regla con ese concepto"><input type="checkbox" checked={learn} onChange={(e) => setLearn(e.target.checked)} /> Aprender de mis cambios</label>
      </div>

      <div className="card" style={{ padding: 0 }}>
        <div className="table-wrap">
          <table>
            <thead>
              <tr><th>Fecha</th><th>Concepto</th><th>Cuenta</th><th>Grupo (origen)</th><th>Categoría</th><th className="num">Importe</th></tr>
            </thead>
            <tbody>
              {rows.map((t) => (
                <tr key={t.id}>
                  <td style={{ whiteSpace: "nowrap" }}>
                    {dateEs(t.date)} {t.date_estimated && <span className="tag est" title="Fecha vacía en el Excel: se ha heredado la de la fila anterior">estimada</span>}
                  </td>
                  <td>
                    {t.concept || <span className="muted">—</span>}
                    {t.notes && <div className="small muted">{t.notes}</div>}
                    {t.needs_review && (
                      <div className="form-row" style={{ marginTop: 4 }}>
                        <span className="tag review">Revisar: {t.review_reason}</span>
                        <input type="date" value={reviewDates[t.id] ?? ""} onChange={(e) => setReviewDates({ ...reviewDates, [t.id]: e.target.value })} aria-label="Fecha correcta" />
                        <button className="btn" onClick={() => resolve(t)}>Resolver</button>
                      </div>
                    )}
                  </td>
                  <td className="small">{t.account_name}</td>
                  <td className="small muted">{t.source_group ?? ""}</td>
                  <td>
                    <select className="cat-select" value={t.category_id ?? ""} onChange={(e) => e.target.value && setCategory(t, Number(e.target.value))} aria-label="Categoría">
                      <option value="">Sin categoría</option>
                      {sortedCats.map((c) => <option key={c.id} value={c.id}>{categoryLabel(c, cats)}</option>)}
                    </select>{" "}
                    {t.suggested_category_id && t.category_source !== "manual" && (
                      <button className="btn link small" title="Sugerencia por el concepto" onClick={() => setCategory(t, t.suggested_category_id!)}>
                        ¿{t.suggested_category_name}?
                      </button>
                    )}
                    {t.kind === "internal_transfer" && (
                      <span className="tag transfer" title={t.transfer_link_id ? "Enlazado con el movimiento de la otra cuenta" : "Traspaso entre cuentas propias"}>
                        {KIND_LABEL[t.kind]}{t.transfer_link_id ? " · enlazado" : ""}
                      </span>
                    )}
                  </td>
                  <td className={`num ${t.amount_cents >= 0 ? "pos" : "neg"}`}>{eur(t.amount_cents)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {rows.length === 0 && <div className="empty">No hay movimientos con estos filtros.</div>}
        </div>
      </div>
    </>
  );
}
