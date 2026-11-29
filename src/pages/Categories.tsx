import { useEffect, useState } from "react";
import { api, errorText } from "../api";
import type { PageProps } from "../App";
import { KIND_LABEL } from "../format";
import type { Category, GroupMapping, Rule } from "../types";
import { categoryLabel } from "./Transactions";

export default function CategoriesPage({ notify, version, changed }: PageProps) {
  const [cats, setCats] = useState<Category[]>([]);
  const [rules, setRules] = useState<Rule[]>([]);
  const [groups, setGroups] = useState<GroupMapping[]>([]);
  const [pattern, setPattern] = useState("");
  const [ruleCat, setRuleCat] = useState<number | "">("");
  const [group, setGroup] = useState("");
  const [groupCat, setGroupCat] = useState<number | "">("");
  const [newCat, setNewCat] = useState({ name: "", parent: "" as number | "", kind: "expense" });

  const reload = () => {
    api.categories().then(setCats).catch((e) => notify(errorText(e), true));
    api.rules().then(setRules).catch(() => {});
    api.groups().then(setGroups).catch(() => {});
  };
  useEffect(reload, [version]); // eslint-disable-line react-hooks/exhaustive-deps

  const run = async (f: () => Promise<unknown>, ok: string) => {
    try { await f(); notify(ok); reload(); changed(); } catch (e) { notify(errorText(e), true); }
  };
  const sorted = [...cats].sort((a, b) => categoryLabel(a, cats).localeCompare(categoryLabel(b, cats), "es"));
  const options = sorted.map((c) => <option key={c.id} value={c.id}>{categoryLabel(c, cats)}</option>);

  return (
    <>
      <div className="page-head"><h1>Categorías y reglas</h1></div>
      <div className="grid half">
        <div className="card">
          <h2>Reglas por concepto</h2>
          <p className="small muted">Si el concepto contiene estas palabras, se asigna la categoría. Se aplican en orden de prioridad; las aprendidas de tus cambios van primero.</p>
          <div className="form-row" style={{ marginBottom: 10 }}>
            <input type="text" placeholder="p. ej. mercadona" value={pattern} onChange={(e) => setPattern(e.target.value)} />
            <select value={ruleCat} onChange={(e) => setRuleCat(e.target.value ? Number(e.target.value) : "")} aria-label="Categoría"><option value="">Categoría…</option>{options}</select>
            <button className="btn primary" disabled={!pattern.trim() || ruleCat === ""} onClick={() => run(async () => { await api.addRule(pattern, Number(ruleCat)); setPattern(""); }, "Regla añadida y movimientos recategorizados.")}>Añadir</button>
          </div>
          <div className="table-wrap" style={{ maxHeight: 460 }}>
            <table>
              <thead><tr><th>Contiene</th><th>Categoría</th><th></th></tr></thead>
              <tbody>
                {rules.map((r) => (
                  <tr key={r.id}>
                    <td>{r.pattern} {r.learned && <span className="tag">aprendida</span>}</td>
                    <td>{r.category_name}</td>
                    <td className="num"><button className="btn link" onClick={() => run(() => api.deleteRule(r.id), "Regla eliminada.")}>eliminar</button></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>

        <div className="card">
          <h2>Grupos del Excel de efectivo</h2>
          <p className="small muted">Cada valor de la columna "Grupo" se asigna una vez a una categoría. "Banco" y "Cash" tienen reglas propias en Ajustes.</p>
          <div className="form-row" style={{ marginBottom: 10 }}>
            <input type="text" placeholder="Grupo, p. ej. Gasolina" value={group} onChange={(e) => setGroup(e.target.value)} />
            <select value={groupCat} onChange={(e) => setGroupCat(e.target.value ? Number(e.target.value) : "")} aria-label="Categoría"><option value="">Categoría…</option>{options}</select>
            <button className="btn primary" disabled={!group.trim() || groupCat === ""} onClick={() => run(async () => { await api.setGroup(group, Number(groupCat)); setGroup(""); }, "Grupo asignado.")}>Asignar</button>
          </div>
          <div className="table-wrap" style={{ maxHeight: 460 }}>
            <table>
              <thead><tr><th>Grupo</th><th>Categoría</th><th></th></tr></thead>
              <tbody>
                {groups.map((g) => (
                  <tr key={g.group_name}>
                    <td>{g.group_name}</td>
                    <td>
                      <select value={g.category_id} onChange={(e) => run(() => api.setGroup(g.group_name, Number(e.target.value)), "Grupo actualizado.")} aria-label={`Categoría de ${g.group_name}`}>{options}</select>
                    </td>
                    <td className="num"><button className="btn link" onClick={() => run(() => api.deleteGroup(g.group_name), "Asignación eliminada.")}>quitar</button></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>

      <div className="card" style={{ marginTop: 16 }}>
        <h2>Categorías</h2>
        <div className="form-row" style={{ marginBottom: 12 }}>
          <input type="text" placeholder="Nombre" value={newCat.name} onChange={(e) => setNewCat({ ...newCat, name: e.target.value })} />
          <select value={newCat.kind} onChange={(e) => setNewCat({ ...newCat, kind: e.target.value })} aria-label="Tipo">
            <option value="expense">Gasto</option><option value="income">Ingreso</option><option value="transfer">Traspaso</option>
          </select>
          <select value={newCat.parent} onChange={(e) => setNewCat({ ...newCat, parent: e.target.value ? Number(e.target.value) : "" })} aria-label="Categoría padre">
            <option value="">Sin categoría padre</option>
            {cats.filter((c) => !c.parent_id).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
          <button className="btn primary" disabled={!newCat.name.trim()} onClick={() => run(async () => { await api.createCategory(newCat.name, newCat.parent === "" ? null : newCat.parent, newCat.kind); setNewCat({ name: "", parent: "", kind: "expense" }); }, "Categoría creada.")}>Crear</button>
        </div>
        <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
          {sorted.map((c) => <span key={c.id} className="tag" title={KIND_LABEL[c.kind]}>{categoryLabel(c, cats)}</span>)}
        </div>
      </div>
    </>
  );
}
