use laravel::db::Transaction;

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()> {
    tx.query("
    CREATE TABLE platform_notifications (
        id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
        recipient bigint NOT NULL REFERENCES users,
        category text NOT NULL,
        created_at timestamptz NOT NULL DEFAULT now(),
        read_at timestamptz
    );
    CREATE INDEX platform_inbox ON platform_notifications(recipient,id DESC);
    CREATE INDEX platform_unread ON platform_notifications(recipient,id) WHERE read_at IS NULL;
    ALTER TABLE platform_identity ADD COLUMN email_access boolean NOT NULL DEFAULT false;

    CREATE TABLE platform_operations (
        id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
        area text NOT NULL,
        status integer NOT NULL,
        created_at timestamptz NOT NULL DEFAULT now()
    );
    CREATE INDEX platform_operations_expiry ON platform_operations(created_at);
    CREATE INDEX platform_mail_recent ON platform_mail(created_at DESC);
    CREATE INDEX platform_mail_failures ON platform_mail(created_at DESC) WHERE state IN ('failed','bounced','complained','suppressed');
    ").unprepared().await?;
    Ok(())
}
