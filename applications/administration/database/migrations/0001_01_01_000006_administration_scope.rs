use laravel::db::Transaction;

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()> {
    tx.query("
    ALTER TABLE platform_history ADD COLUMN detail jsonb NOT NULL DEFAULT '{}'::jsonb;
    CREATE INDEX platform_history_subject ON platform_history(subject_id,id DESC);
    CREATE TABLE platform_delegation (
        user_id bigint PRIMARY KEY REFERENCES users, powers jsonb NOT NULL,
        organizations jsonb NOT NULL
    );
    CREATE TABLE platform_scoped_roles (
        org_id bigint, user_id bigint, role_id bigint REFERENCES platform_roles,
        PRIMARY KEY(org_id,user_id,role_id),
        FOREIGN KEY(org_id,user_id) REFERENCES memberships
    );
    CREATE TABLE platform_identity (
        user_id bigint PRIMARY KEY REFERENCES users, verified_at timestamptz,
        otp text, last_step bigint, external_subject text UNIQUE
    );
    CREATE TABLE platform_links (
        user_id bigint REFERENCES users, purpose text NOT NULL,
        digest text UNIQUE NOT NULL, issued timestamptz NOT NULL DEFAULT now(),
        PRIMARY KEY(user_id,purpose)
    );
    ALTER TABLE platform_identity ADD COLUMN attempts integer NOT NULL DEFAULT 0, ADD COLUMN attempted_at timestamptz;
    CREATE UNIQUE INDEX platform_email_key ON users(lower(email));
    CREATE UNIQUE INDEX platform_org_key ON organizations(lower(name));
    ").unprepared().await?;
    Ok(())
}
