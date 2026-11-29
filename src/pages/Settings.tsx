import { useEffect, useState } from "react";
import { api, errorText, isTauri } from "../api";
import type { PageProps } from "../App";
import type { AppSettings, IntegrationStatus } from "../types";

export default function SettingsPage({ notify, version, changed }: PageProps) {
  const [s, setS] = useState<AppSettings | null>(null);
  const [integrations, setIntegrations] = useState<IntegrationStatus[]>([]);
  const [busy, setBusy] = useState(false);

  const reload = () => {
    api.settings().then(setS).catch((e) => notify(errorText(e), true));
    api.integrations().then(setIntegrations).catch(() => {});
  };
  useEffect(reload, [version]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!s) return <div className="empty">Cargando…</div>;
  const r = s.cash_rules;
  const setR = (patch: Partial<typeof r>) => setS({ ...s, cash_rules: { ...r, ...patch } });
  const list = (v: string) => v.split(",").map((x) => x.trim().toLowerCase()).filter(Boolean);

  const save = async () => {
    try {
      const linked = await api.saveSettings(s);
      notify(`Ajustes guardados. Movimientos recategorizados; ${linked} traspasos enlazados.`);
      changed();
    } catch (e) { notify(errorText(e), true); }
  };

  const action = async (f: () => Promise<unknown>, ok: string) => {
    setBusy(true);
    try { await f(); notify(ok); changed(); } catch (e) { notify(errorText(e), true); } finally { setBusy(false); reload(); }
  };

  const sync: Record<string, () => Promise<unknown>> = {
    google: () => api.syncExcel(false),
    enable_banking: () => api.syncBanks(),
    trade_republic: () => api.syncTradeRepublic(),
  };

  return (
    <>
      <div className="page-head"><h1>Ajustes</h1></div>

      <div className="card" style={{ marginBottom: 16 }}>
        <h2>Reglas del Excel de efectivo</h2>
        <div className="grid half">
          <div>
            <label className="field">Grupos que significan "efectivo ingresado en el banco"
              <input type="text" value={r.bank_group_names.join(", ")} onChange={(e) => setR({ bank_group_names: list(e.target.value) })} />
            </label>
            <p className="small"><label className="chk"><input type="checkbox" checked={r.bank_negative_is_transfer} onChange={(e) => setR({ bank_negative_is_transfer: e.target.checked })} /> "Banco" negativo = traspaso a la cuenta bancaria, no es gasto</label></p>
            <p className="small"><label className="chk"><input type="checkbox" checked={r.bank_positive_is_transfer} onChange={(e) => setR({ bank_positive_is_transfer: e.target.checked })} /> "Banco" positivo = retirada de efectivo del banco, no es ingreso <span className="tag review">[S] suposición</span></label></p>
            <div className="form-row">
              <label className="field">Cuenta destino (enlazar con su abono)<input type="text" value={r.bank_link_account} onChange={(e) => setR({ bank_link_account: e.target.value })} /></label>
              <label className="field">Margen de fechas (días)<input type="number" min={0} max={15} value={r.transfer_link_days} onChange={(e) => setR({ transfer_link_days: Number(e.target.value) })} style={{ width: 90 }} /></label>
            </div>
          </div>
          <div>
            <label className="field">Grupos que significan "gasto en efectivo sin detalle"
              <input type="text" value={r.cash_group_names.join(", ")} onChange={(e) => setR({ cash_group_names: list(e.target.value) })} />
            </label>
            <p className="small"><label className="chk"><input type="checkbox" checked={r.cash_is_expense} onChange={(e) => setR({ cash_is_expense: e.target.checked })} /> "Cash" = gasto en efectivo <span className="tag review">[S] suposición</span></label></p>
            <label className="field">Categoría para "Cash"<input type="text" value={r.cash_category_name} onChange={(e) => setR({ cash_category_name: e.target.value })} /></label>
            <div className="form-row" style={{ marginTop: 10 }}>
              <label className="field">Hoja del Excel<input type="text" value={s.excel.sheet_name} onChange={(e) => setS({ ...s, excel: { ...s.excel, sheet_name: e.target.value } })} style={{ width: 110 }} /></label>
              <label className="field">Fechas anteriores a este año van a Revisar<input type="number" value={s.excel.min_year} onChange={(e) => setS({ ...s, excel: { ...s.excel, min_year: Number(e.target.value) } })} style={{ width: 100 }} /></label>
            </div>
          </div>
        </div>
        <p className="small muted">Confirmado: "Banco" es efectivo ingresado en Sabadell y se enlaza con el abono en Sabadell (mismo importe, fecha ± {r.transfer_link_days} días) para no contarlo dos veces.</p>
        <button className="btn primary" onClick={save}>Guardar y recategorizar</button>
      </div>

      <div className="card" style={{ marginBottom: 16 }}>
        <h2>Conexiones</h2>
        <div className="list">
          {integrations.map((i) => (
            <div className="list-row" key={i.id}>
              <div>
                <div>{i.name} {i.configured ? <span className="tag good">✓ Conectado</span> : <span className="tag">Pendiente de configurar</span>}</div>
                {!i.configured && i.pending && <div className="small muted">{i.pending}</div>}
                {i.last_sync && <div className="small muted">Última sincronización: {new Date(i.last_sync).toLocaleString("es-ES")}</div>}
                {i.last_error && <div className="small" style={{ color: "#f47174" }}>Último error: {i.last_error}</div>}
              </div>
              <div className="form-row">
                {i.id === "google" && <button className="btn" disabled={busy} onClick={() => action(() => api.googleSignIn(), "Sesión iniciada.")}>Iniciar sesión con Google</button>}
                <button className="btn" disabled={busy} onClick={() => action(sync[i.id], "Sincronizado.")}>Sincronizar</button>
              </div>
            </div>
          ))}
        </div>
        <p className="small muted">El Excel se lee desde Google Drive en memoria: nunca se guarda el .xlsx en el PC. Trade Republic usa pytr en modo solo lectura.</p>
      </div>

      <div className="card">
        <h2>Datos de ejemplo</h2>
        <p className="small muted">Movimientos y objetivos inventados para probar la app sin conectar cuentas.</p>
        <div className="form-row">
          <button className="btn" disabled={busy || !isTauri} onClick={() => action(() => api.loadSample(), "Datos de ejemplo cargados.")}>Cargar datos de ejemplo</button>
          <button className="btn danger" disabled={busy || !isTauri} onClick={() => action(() => api.clearSample(), "Datos de ejemplo borrados.")}>Borrar datos de ejemplo</button>
        </div>
      </div>
    </>
  );
}
