// Tipos espejo de los structs de Rust (crates/finanzas-core).

export type TxKind = "expense" | "income" | "internal_transfer";

export interface Account {
  id: number;
  name: string;
  kind: "cash" | "bank" | "broker";
  source: string;
  currency: string;
}

export interface Category {
  id: number;
  name: string;
  parent_id: number | null;
  kind: "expense" | "income" | "transfer";
  color: string | null;
}

export interface Transaction {
  id: number;
  account_id: number;
  account_name: string;
  external_id: string;
  date: string | null;
  date_estimated: boolean;
  amount_cents: number;
  currency: string;
  concept: string;
  source_group: string | null;
  notes: string | null;
  category_id: number | null;
  category_name: string | null;
  kind: TxKind;
  category_source: string | null;
  needs_review: boolean;
  review_reason: string | null;
  transfer_link_id: number | null;
  suggested_category_id: number | null;
  suggested_category_name: string | null;
}

export interface TxFilter {
  from?: string | null;
  to?: string | null;
  account_id?: number | null;
  category_id?: number | null;
  search?: string | null;
  only_review?: boolean;
  only_uncategorized?: boolean;
  limit?: number | null;
}

export interface Kpis {
  month: string;
  income_cents: number;
  expense_cents: number;
  savings_cents: number;
  savings_rate: number | null;
  net_worth_cents: number;
  review_count: number;
  uncategorized_count: number;
}

export interface Dashboard {
  kpis: Kpis;
  monthly: { month: string; income_cents: number; expense_cents: number; net_cents: number }[];
  by_category: { category_id: number | null; name: string; color: string | null; amount_cents: number }[];
  category_period: [string, string];
  net_worth: { month: string; balance_cents: number }[];
  accounts: { account_id: number; name: string; kind: string; source: string; balance_cents: number }[];
}

export interface Rule {
  id: number;
  pattern: string;
  category_id: number;
  category_name: string;
  priority: number;
  learned: boolean;
}

export interface GroupMapping {
  group_name: string;
  category_id: number;
  category_name: string;
}

export interface HouseParams {
  price_cents: number;
  down_payment_pct: number;
  costs_pct: number;
}

export interface GoalInput {
  name: string;
  target_cents: number;
  monthly_plan_cents: number;
  target_date: string | null;
  template: string | null;
  template_params: HouseParams | null;
}

export interface Contribution {
  id: number;
  goal_id: number;
  date: string;
  amount_cents: number;
  note: string | null;
}

export interface GoalProgress {
  id: number;
  name: string;
  target_cents: number;
  monthly_plan_cents: number;
  target_date: string | null;
  template: string | null;
  template_params: HouseParams | null;
  contributed_cents: number;
  remaining_cents: number;
  percent: number;
  avg_monthly_cents: number;
  months_remaining: number | null;
  projected_date: string | null;
  projection_basis: "plan" | "media";
  on_track: boolean | null;
  required_monthly_cents: number | null;
  contributions: Contribution[];
  history: { month: string; cumulative_cents: number }[];
}

export interface CashRules {
  bank_group_names: string[];
  bank_negative_is_transfer: boolean;
  bank_positive_is_transfer: boolean;
  cash_group_names: string[];
  cash_is_expense: boolean;
  cash_category_name: string;
  bank_link_account: string;
  transfer_link_days: number;
}

export interface AppSettings {
  cash_rules: CashRules;
  excel: { sheet_name: string; min_year: number };
  drive_file_id: string | null;
}

export interface ImportSummary {
  source: string;
  unchanged: boolean;
  inserted: number;
  updated: number;
  deleted: number;
  review: number;
  skipped: number;
  linked_transfers: number;
  warnings: string[];
}

export interface IntegrationStatus {
  id: string;
  name: string;
  configured: boolean;
  last_sync: string | null;
  last_error: string | null;
  pending: string | null;
}
