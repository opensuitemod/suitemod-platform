use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("
        CREATE TABLE lending_assets (
            id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            org_id bigint NOT NULL REFERENCES organizations,
            tag text NOT NULL, name text NOT NULL,
            revision bigint NOT NULL DEFAULT 0,
            UNIQUE (org_id, tag)
        );
        CREATE TABLE lending_loans (
            id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
            asset_id bigint NOT NULL REFERENCES lending_assets,
            borrower bigint NOT NULL REFERENCES users,
            issued_by bigint NOT NULL REFERENCES users,
            issued_at timestamptz NOT NULL DEFAULT now(),
            due_on date NOT NULL DEFAULT ((now() AT TIME ZONE 'UTC')::date + 7),
            renewed_by bigint REFERENCES users,
            returned_by bigint REFERENCES users,
            returned_at timestamptz,
            CHECK ((returned_by IS NULL) = (returned_at IS NULL))
        );
        CREATE UNIQUE INDEX lending_open_asset ON lending_loans(asset_id) WHERE returned_at IS NULL;
        CREATE INDEX lending_open_borrower ON lending_loans(borrower, due_on) WHERE returned_at IS NULL;
    ").unprepared().await?;
    Ok(())
}
