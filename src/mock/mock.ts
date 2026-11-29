// Mock para previsualizar la interfaz en el navegador, sin Tauri.
// Usa `fixture.json`, generado por el núcleo Rust con datos INVENTADOS
// (`npm run fixture`). Las mutaciones son aproximadas y solo en memoria.
import fixture from "./fixture.json";
import type {
  AppSettings, Category, Dashboard, GoalInput, GoalProgress, GroupMapping, Rule, Transaction, TxFilter,
} from "../types";

const db = structuredClone(fixture) as unknown as {
  dashboard: Dashboard;
  transactions: Transaction[];
  categories: Category[];
  accounts: unknown[];
  rules: Rule[];
  groups: GroupMapping[];
  goals: GoalProgress[];
  settings: AppSettings;
};
let nextId = 100000;

const notConfigured = (what: string) => Promise.reject(`${what} no está configurado todavía`);

function recompute(g: GoalProgress) {
  g.contributed_cents = g.contributions.reduce((a, c) => a + c.amount_cents, 0);
  g.remaining_cents = Math.max(0, g.target_cents - g.contributed_cents);
  g.percent = (g.contributed_cents * 100) / g.target_cents;
}

function goalFromInput(id: number, input: GoalInput, prev?: GoalProgress): GoalProgress {
  const target =
    input.template === "casa" && input.template_params
      ? Math.round((input.template_params.price_cents * (input.template_params.down_payment_pct + input.template_params.costs_pct)) / 100)
      : input.target_cents;
  const g: GoalProgress = {
    id, name: input.name, target_cents: target, monthly_plan_cents: input.monthly_plan_cents,
    target_date: input.target_date, template: input.template, template_params: input.template_params,
    contributed_cents: 0, remaining_cents: target, percent: 0, avg_monthly_cents: 0, months_remaining: null,
    projected_date: null, projection_basis: "plan", on_track: null, required_monthly_cents: null,
    contributions: prev?.contributions ?? [], history: prev?.history ?? [],
  };
  recompute(g);
  return g;
}

export async function mockInvoke(cmd: string, a: Record<string, any> = {}): Promise<unknown> {
  switch (cmd) {
    case "get_dashboard": return db.dashboard;
    case "list_transactions": {
      const f = a.filter as TxFilter;
      const q = f.search?.trim().toLowerCase();
      return db.transactions.filter((t) =>
        (!f.only_review || t.needs_review) &&
        (!f.only_uncategorized || (t.category_id == null && !t.needs_review)) &&
        (f.account_id == null || t.account_id === f.account_id) &&
        (f.category_id == null || t.category_id === f.category_id) &&
        (!f.from || (t.date ?? "") >= f.from) && (!f.to || (t.date ?? "") <= f.to) &&
        (!q || t.concept.toLowerCase().includes(q) || (t.notes ?? "").toLowerCase().includes(q)),
      ).slice(0, f.limit ?? 500);
    }
    case "list_accounts": return db.accounts;
    case "set_transaction_category": {
      const t = db.transactions.find((x) => x.id === a.id);
      const c = db.categories.find((x) => x.id === a.categoryId);
      if (t && c) {
        t.category_id = c.id; t.category_name = c.name; t.category_source = "manual";
        t.kind = c.kind === "income" ? "income" : c.kind === "transfer" ? "internal_transfer" : "expense";
      }
      return null;
    }
    case "resolve_review": {
      const t = db.transactions.find((x) => x.id === a.id);
      if (t) { t.needs_review = false; t.review_reason = null; if (a.date) t.date = a.date; }
      return null;
    }
    case "list_categories": return db.categories;
    case "create_category":
      db.categories.push({ id: nextId, name: a.name, parent_id: a.parentId, kind: a.kind, color: null });
      return nextId++;
    case "list_rules": return db.rules;
    case "add_rule": {
      const c = db.categories.find((x) => x.id === a.categoryId)!;
      db.rules.unshift({ id: nextId, pattern: String(a.pattern).toLowerCase(), category_id: c.id, category_name: c.name, priority: 20, learned: false });
      return nextId++;
    }
    case "delete_rule": db.rules = db.rules.filter((r) => r.id !== a.id); return null;
    case "list_group_mappings": return db.groups;
    case "set_group_mapping": {
      const c = db.categories.find((x) => x.id === a.categoryId)!;
      const g = String(a.group).toLowerCase();
      db.groups = [...db.groups.filter((x) => x.group_name !== g), { group_name: g, category_id: c.id, category_name: c.name }]
        .sort((x, y) => x.group_name.localeCompare(y.group_name));
      return null;
    }
    case "delete_group_mapping": db.groups = db.groups.filter((x) => x.group_name !== String(a.group).toLowerCase()); return null;
    case "get_settings": return db.settings;
    case "save_settings": db.settings = a.settings; return 0;
    case "list_goals": return db.goals;
    case "create_goal": { const id = nextId++; db.goals.push(goalFromInput(id, a.input)); return id; }
    case "update_goal": {
      const i = db.goals.findIndex((g) => g.id === a.id);
      if (i >= 0) db.goals[i] = goalFromInput(a.id, a.input, db.goals[i]);
      return null;
    }
    case "delete_goal": db.goals = db.goals.filter((g) => g.id !== a.id); return null;
    case "add_contribution": {
      const g = db.goals.find((x) => x.id === a.goalId);
      if (g) { g.contributions.push({ id: nextId, goal_id: g.id, date: a.date, amount_cents: a.amountCents, note: a.note }); recompute(g); }
      return nextId++;
    }
    case "delete_contribution":
      for (const g of db.goals) { g.contributions = g.contributions.filter((c) => c.id !== a.id); recompute(g); }
      return null;
    case "load_sample_data": return [];
    case "clear_sample_data": return null;
    case "sync_excel": return notConfigured("Google Drive");
    case "sync_banks": return notConfigured("Enable Banking (Sabadell y Santander)");
    case "sync_trade_republic": return notConfigured("Trade Republic (sidecar pytr)");
    case "google_sign_in": return notConfigured("El inicio de sesión con Google");
    case "integration_status": return [
      { id: "google", name: "Google Drive (Excel de efectivo)", configured: false, last_sync: null, last_error: null, pending: "Crear el proyecto de Google Cloud y el cliente OAuth \"Desktop\"." },
      { id: "enable_banking", name: "Sabadell y Santander (Enable Banking)", configured: false, last_sync: null, last_error: null, pending: "Crear la app en Enable Banking y vincular las cuentas." },
      { id: "trade_republic", name: "Trade Republic (pytr)", configured: false, last_sync: null, last_error: null, pending: "Empaquetar el sidecar de pytr e iniciar sesión." },
    ];
    default: throw new Error(`mock: comando desconocido ${cmd}`);
  }
}
