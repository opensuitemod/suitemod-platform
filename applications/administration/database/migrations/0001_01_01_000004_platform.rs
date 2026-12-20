use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("
        CREATE TABLE platform_roles (
            id bigserial PRIMARY KEY, name text NOT NULL UNIQUE, application text NOT NULL,
            standard boolean NOT NULL DEFAULT false
        );
        CREATE TABLE platform_assignments (
            user_id bigint REFERENCES users, role_id bigint REFERENCES platform_roles,
            PRIMARY KEY(user_id,role_id)
        );
        CREATE TABLE platform_grants (
            role_id bigint REFERENCES platform_roles, permission text NOT NULL,
            PRIMARY KEY(role_id,permission)
        );
        CREATE TABLE platform_direct (
            user_id bigint REFERENCES users, permission text NOT NULL,
            PRIMARY KEY(user_id,permission)
        );
        CREATE TABLE platform_settings (
            singleton boolean PRIMARY KEY CHECK(singleton),
            revision bigint NOT NULL DEFAULT 0, color text NOT NULL DEFAULT '#2456dc',
            applications jsonb NOT NULL
        );
        CREATE TABLE platform_history (
            id bigserial PRIMARY KEY, actor_id bigint NOT NULL REFERENCES users,
            subject_id bigint REFERENCES users, action text NOT NULL,
            changed_at timestamptz NOT NULL DEFAULT now()
        );
    ").unprepared().await?;
    Ok(())
}
