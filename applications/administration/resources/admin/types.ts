export type Person = {
  id: number;
  name: string;
  email: string;
  active: boolean;
  roles: number[];
  direct: string[];
};
export type Role = {
  id: number;
  name: string;
  standard: boolean;
  assigned: number;
  application: string;
  permissions: string[];
};
export type Application = {
  required: boolean;
  id: string;
  label: string;
  permissions: string[];
  modules: {
    id: string;
    label: string;
    description: string;
    requires: string | null;
  }[];
};
export type Settings = Record<
  string,
  { enabled: boolean; modules: Record<string, boolean> }
>;
export type Model = {
  unread: number;
  assignments?: {
    roles: string[];
    direct: string[];
    memberships: {
      name: string;
      active: boolean;
      roles: string[];
      staff: string[];
      direct: string[];
    }[];
  };
  invitation?: {
    id: string;
    state: string;
    expired: boolean;
    resend: boolean;
  } | null;
  operations?: {
    logs: { area: string; status: number; occurred: string }[];
    jobs: {
      purpose: string;
      transport: string;
      state: string;
      error: string | null;
      attempts: number;
      created: string;
      due: string | null;
      overdue: boolean;
    }[];
  };
  pages: string[];
  authority: Authority;
  fixtures: boolean;
  restricted?: boolean;
  protected?: boolean;
  delegation?: Authority | null;
  organizations?: Organization[];
  organization?: {
    roles: string[];
    members: Member[];
    options: Pick<Role, "id" | "name" | "application">[];
  };
  authentication?: {
    issues: string[];
    oidc: boolean;
    callback: string | null;
    central: boolean;
    scope: string | null;
    providerMfa: boolean;
    passkeys: boolean;
    gateway: boolean;
  };
  delivery?: {
    driver: string;
    problems: string[];
    webhook: boolean;
    messages: {
      id: string;
      user_id: number;
      name: string;
      purpose: string;
      state: string;
      error: string | null;
      attempts: number;
      transport: string;
      created: string;
      resend: boolean;
    }[];
  };
  security?: {
    emailAccess: boolean;
    only: boolean;
    available: boolean;
    remaining: number;
    keys: { id: string; label: string; used: string | null }[];
    email: string;
    verified: boolean;
    external: boolean;
    mfa: boolean;
    sessions: { agent: string | null; current: boolean; seen: string }[];
  };
  sync?: {
    role: string;
    conflict?: boolean;
    add: string[];
    remove: string[];
  }[];
  review?: {
    name: string;
    reason: string;
    sources: Role[];
    direct: string[];
    actions: { key: string; reason: string }[];
  }[];
  memberships?: {
    id: number;
    name: string;
    reason: string;
    exportReason: string;
    direct: string[];
    roles: Record<string, string[]>;
    scoped: string[];
    membership: string;
    decisions: NonNullable<Model["review"]>;
  }[];
  actor: number;
  release?: { id: string; module: string; title: string };
  actorName: string;
  destinations: { id: string; label: string; href: string }[];
  personalLoans?: boolean;
  lending?: import("./lending").Inventory;
  loans?:
    { name: string; tag: string; organization: string; due: string }[] | null;
  staff?: {
    org: number;
    organizations: { id: number; name: string }[];
    rows: { id: number; name: string; team: string; job_title: string }[];
    export: boolean;
  };
  people: Person[];
  roles: Role[];
  apps: Application[];
  settings: Settings;
  color: string;
  revision: number;
  history: {
    subject_id: number | null;
    subject: string | null;
    action: string;
    actor: string;
    occurred: string;
    detail: {
      kind?: string;
      organization?: number;
      target?: number;
      before?: unknown;
      after?: unknown;
    };
  }[];
};
export type Context = {
  model: Model;
  record: number;
  action: string;
  notify: (text: string, error?: boolean) => void;
  save: (data: Record<string, unknown>, destination?: string) => Promise<void>;
  csrf: string;
  busy: boolean;
};
export const root = "/administration/";
export const assigned = (model: Model, user: Person) =>
  model.roles.filter((r) => user.roles.includes(r.id));
export function toggle<T>(values: T[], item: T) {
  return values.includes(item)
    ? values.filter((x) => x !== item)
    : [...values, item];
}
type Authority = { root: boolean; powers: string[]; organizations: number[] };
export type Organization = {
  id: number;
  name: string;
  active: boolean;
  members: number;
  export: boolean;
};
export type Member = {
  id: number;
  name: string;
  active: boolean;
  eligible: boolean;
  protected: boolean;
  roles: string[];
  direct: string[];
  scoped: number[];
};
export function can(m: Model, power: string) {
  return m.authority.root || m.authority.powers.includes(power);
}
export function visible(m: Model, id: string): boolean {
  return m.pages.includes(id);
}
