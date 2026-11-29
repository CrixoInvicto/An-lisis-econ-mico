import { useCallback, useEffect, useState } from "react";
import { api, errorText, isTauri } from "./api";
import DashboardPage from "./pages/Dashboard";
import TransactionsPage from "./pages/Transactions";
import GoalsPage from "./pages/Goals";
import CategoriesPage from "./pages/Categories";
import SettingsPage from "./pages/Settings";

export type Page = "dashboard" | "transactions" | "goals" | "categories" | "settings";
export type Notify = (msg: string, error?: boolean) => void;
export type Nav = (p: Page, opts?: { review?: boolean; uncategorized?: boolean }) => void;

const PAGES: { id: Page; label: string }[] = [
  { id: "dashboard", label: "Resumen" },
  { id: "transactions", label: "Movimientos" },
  { id: "goals", label: "Objetivos" },
  { id: "categories", label: "Categorías y reglas" },
  { id: "settings", label: "Ajustes" },
];

export default function App() {
  const [page, setPage] = useState<Page>("dashboard");
  const [txOpts, setTxOpts] = useState<{ review?: boolean; uncategorized?: boolean }>({});
  const [toast, setToast] = useState<{ msg: string; error: boolean } | null>(null);
  const [review, setReview] = useState(0);
  const [version, setVersion] = useState(0);

  const notify: Notify = useCallback((msg, error = false) => {
    setToast({ msg, error });
    window.setTimeout(() => setToast(null), 5000);
  }, []);
  const changed = useCallback(() => setVersion((v) => v + 1), []);
  const nav: Nav = (p, opts = {}) => { setTxOpts(opts); setPage(p); };

  useEffect(() => {
    api.dashboard().then((d) => setReview(d.kpis.review_count)).catch((e) => notify(errorText(e), true));
  }, [version, notify]);

  const props = { notify, changed, version, nav };
  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand"><span className="brand-mark" aria-hidden /> Finanzas</div>
        {PAGES.map((p) => (
          <button key={p.id} className={`nav-btn ${page === p.id ? "active" : ""}`} onClick={() => nav(p.id)}>
            <span>{p.label}</span>
            {p.id === "transactions" && review > 0 && <span className="nav-badge" title="Movimientos por revisar">{review}</span>}
          </button>
        ))}
        <div className="sidebar-foot">
          {isTauri ? "Base de datos cifrada (SQLCipher)" : "Vista previa en navegador · datos inventados"}
        </div>
      </aside>
      <main className="main">
        {page === "dashboard" && <DashboardPage {...props} />}
        {page === "transactions" && <TransactionsPage key={JSON.stringify(txOpts)} {...props} initial={txOpts} />}
        {page === "goals" && <GoalsPage {...props} />}
        {page === "categories" && <CategoriesPage {...props} />}
        {page === "settings" && <SettingsPage {...props} />}
      </main>
      {toast && <div className={`toast ${toast.error ? "err" : ""}`} role="status">{toast.msg}</div>}
    </div>
  );
}

export interface PageProps {
  notify: Notify;
  changed: () => void;
  version: number;
  nav: Nav;
}
