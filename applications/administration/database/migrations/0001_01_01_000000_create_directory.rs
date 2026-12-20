use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("
        CREATE TABLE users (
            id bigserial PRIMARY KEY, name text NOT NULL, email text NOT NULL UNIQUE,
            password text NOT NULL, remember_token text, active boolean NOT NULL DEFAULT true,
            created_at timestamptz NOT NULL DEFAULT now(), updated_at timestamptz NOT NULL DEFAULT now()
        );
        CREATE TABLE organizations (
            id bigint PRIMARY KEY, name text NOT NULL UNIQUE, active boolean NOT NULL DEFAULT true,
            directory boolean NOT NULL DEFAULT true, reports boolean NOT NULL DEFAULT true,
            export boolean NOT NULL DEFAULT false, revision bigint NOT NULL DEFAULT 0
        );
        CREATE TABLE memberships (
            org_id bigint REFERENCES organizations, user_id bigint REFERENCES users,
            active boolean NOT NULL DEFAULT true, eligible boolean NOT NULL DEFAULT true,
            PRIMARY KEY (org_id, user_id)
        );
        CREATE TABLE direct_grants (
            org_id bigint, user_id bigint, permission text,
            PRIMARY KEY (org_id, user_id, permission),
            FOREIGN KEY (org_id, user_id) REFERENCES memberships
        );
        CREATE TABLE role_grants (
            org_id bigint REFERENCES organizations, role_name text, permission text,
            PRIMARY KEY (org_id, role_name, permission)
        );
        CREATE TABLE member_roles (
            org_id bigint, user_id bigint, role_name text,
            PRIMARY KEY (org_id, user_id, role_name),
            FOREIGN KEY (org_id, user_id) REFERENCES memberships
        );
        CREATE TABLE staff (
            id bigserial PRIMARY KEY, org_id bigint NOT NULL REFERENCES organizations,
            name text NOT NULL, team text NOT NULL, job_title text NOT NULL
        );
        CREATE INDEX staff_directory ON staff(org_id, name, id);
        CREATE TABLE export_history (
            org_id bigint REFERENCES organizations, revision bigint, actor_id bigint NOT NULL REFERENCES users,
            enabled boolean NOT NULL, changed_at timestamptz NOT NULL DEFAULT now(),
            PRIMARY KEY (org_id, revision)
        );
    ").unprepared().await?;
    Ok(())
}
