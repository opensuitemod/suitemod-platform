use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("
        ALTER TABLE memberships ADD COLUMN revision bigint NOT NULL DEFAULT 0;
        CREATE INDEX memberships_by_user ON memberships(user_id,org_id);
        CREATE TABLE administration_history (
            id bigserial PRIMARY KEY,
            org_id bigint NOT NULL REFERENCES organizations,
            actor_id bigint NOT NULL REFERENCES users,
            member_id bigint,
            FOREIGN KEY(org_id,member_id) REFERENCES memberships,
            operation text NOT NULL CHECK (operation IN ('rename','suspend','restore')),
            changed_at timestamptz NOT NULL DEFAULT now()
        );
        CREATE INDEX administration_timeline ON administration_history(org_id,id DESC);
    ").unprepared().await?;
    Ok(())
}
