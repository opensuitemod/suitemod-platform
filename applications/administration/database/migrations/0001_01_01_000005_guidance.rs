use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE TABLE guidance_notices (
        actor_id bigint NOT NULL REFERENCES users,
        panel text NOT NULL,
        release_id text NOT NULL,
        delivered_at timestamptz NOT NULL DEFAULT now(),
        PRIMARY KEY(actor_id,panel,release_id)
    )").unprepared().await?;
    Ok(())
}
