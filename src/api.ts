// Puente con el backend Rust. En el navegador (sin Tauri) usa un mock con
// datos inventados para poder previsualizar la interfaz.
import { invoke } from "@tauri-apps/api/core";
import type {
  Account, AppSettings, Category, Dashboard, GoalInput, GoalProgress, GroupMapping,
  ImportSummary, IntegrationStatus, Rule, Transaction, TxFilter,
} from "./types";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri) return invoke<T>(cmd, args);
  // En el build de la app (tauri build) el mock no se incluye.
  if (import.meta.env.TAURI_ENV_PLATFORM) throw new Error("Backend de Tauri no disponible");
  const { mockInvoke } = await import("./mock/mock");
  return mockInvoke(cmd, args) as T;
}

// Los nombres de argumento van en camelCase: Tauri los convierte a snake_case.
export const api = {
  dashboard: (from?: string | null, to?: string | null) => call<Dashboard>("get_dashboard", { from, to }),
  transactions: (filter: TxFilter) => call<Transaction[]>("list_transactions", { filter }),
  accounts: () => call<Account[]>("list_accounts"),
  setCategory: (id: number, categoryId: number, learn: boolean) =>
    call<void>("set_transaction_category", { id, categoryId, learn }),
  resolveReview: (id: number, date: string | null) => call<void>("resolve_review", { id, date }),

  categories: () => call<Category[]>("list_categories"),
  createCategory: (name: string, parentId: number | null, kind: string) =>
    call<number>("create_category", { name, parentId, kind }),
  rules: () => call<Rule[]>("list_rules"),
  addRule: (pattern: string, categoryId: number) => call<number>("add_rule", { pattern, categoryId }),
  deleteRule: (id: number) => call<void>("delete_rule", { id }),
  groups: () => call<GroupMapping[]>("list_group_mappings"),
  setGroup: (group: string, categoryId: number) => call<void>("set_group_mapping", { group, categoryId }),
  deleteGroup: (group: string) => call<void>("delete_group_mapping", { group }),

  settings: () => call<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => call<number>("save_settings", { settings }),

  goals: () => call<GoalProgress[]>("list_goals"),
  createGoal: (input: GoalInput) => call<number>("create_goal", { input }),
  updateGoal: (id: number, input: GoalInput) => call<void>("update_goal", { id, input }),
  deleteGoal: (id: number) => call<void>("delete_goal", { id }),
  addContribution: (goalId: number, date: string, amountCents: number, note: string | null) =>
    call<number>("add_contribution", { goalId, date, amountCents, note }),
  deleteContribution: (id: number) => call<void>("delete_contribution", { id }),

  loadSample: () => call<ImportSummary[]>("load_sample_data"),
  clearSample: () => call<void>("clear_sample_data"),
  syncExcel: (force: boolean) => call<ImportSummary>("sync_excel", { force }),
  syncBanks: () => call<ImportSummary>("sync_banks"),
  syncTradeRepublic: () => call<ImportSummary>("sync_trade_republic"),
  googleSignIn: () => call<void>("google_sign_in"),
  integrations: () => call<IntegrationStatus[]>("integration_status"),
};

export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}
