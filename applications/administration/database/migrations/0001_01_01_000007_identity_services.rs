use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("
    ALTER TABLE platform_links ADD COLUMN recipient text;
    UPDATE platform_links l SET recipient=u.email FROM users u WHERE l.user_id=u.id;
    ALTER TABLE platform_links ALTER COLUMN recipient SET NOT NULL;
    CREATE TABLE platform_mail (
        id text PRIMARY KEY, user_id bigint NOT NULL REFERENCES users,
        purpose text NOT NULL, recipient_key text NOT NULL, link_digest text,
        payload text, transport text NOT NULL, state text NOT NULL DEFAULT 'pending',
        attempts int NOT NULL DEFAULT 0, due_at timestamptz NOT NULL DEFAULT now(),
        created_at timestamptz NOT NULL DEFAULT now(), expires_at timestamptz NOT NULL,
        remote_id text UNIQUE, error text
    );
    CREATE INDEX platform_mail_due ON platform_mail(due_at) WHERE payload IS NOT NULL;
    CREATE INDEX platform_mail_account ON platform_mail(user_id,created_at DESC);
    CREATE TABLE platform_mail_events (
        id text PRIMARY KEY, received_at timestamptz NOT NULL DEFAULT now()
    );
    CREATE TABLE platform_suppression (recipient_key text PRIMARY KEY, reason text NOT NULL);
    CREATE TABLE platform_recovery (
        user_id bigint NOT NULL REFERENCES users, digest text PRIMARY KEY,
        emergency boolean NOT NULL DEFAULT false
    );
    CREATE INDEX platform_recovery_owner ON platform_recovery(user_id);
    CREATE TABLE platform_challenges (
        digest text PRIMARY KEY, user_id bigint REFERENCES users,
        purpose text NOT NULL, payload text NOT NULL, expires_at timestamptz NOT NULL
    );
    CREATE INDEX platform_challenges_expiry ON platform_challenges(expires_at);
    CREATE TABLE platform_passkeys (
        id text PRIMARY KEY, user_id bigint NOT NULL REFERENCES users,
        label text NOT NULL, credential jsonb NOT NULL,
        created_at timestamptz NOT NULL DEFAULT now(), last_used timestamptz
    );
    CREATE INDEX platform_passkeys_account ON platform_passkeys(user_id);
    ALTER TABLE platform_identity ADD COLUMN handle uuid NOT NULL DEFAULT gen_random_uuid() UNIQUE;
    ALTER TABLE platform_identity ADD COLUMN recovering boolean NOT NULL DEFAULT false;
    CREATE TABLE platform_identities (
        user_id bigint NOT NULL REFERENCES users, issuer text NOT NULL, subject text NOT NULL, sso_only boolean NOT NULL DEFAULT false,
        PRIMARY KEY(issuer,subject), UNIQUE(user_id,issuer)
    );
    CREATE TABLE platform_attempts (
        key text PRIMARY KEY, count int NOT NULL, until_at timestamptz NOT NULL
    );
    CREATE TABLE platform_recovery_requests (
        user_id bigint PRIMARY KEY REFERENCES users, requested_by bigint NOT NULL REFERENCES users,
        expires_at timestamptz NOT NULL
    );
    ").unprepared().await?;
    Ok(())
}
