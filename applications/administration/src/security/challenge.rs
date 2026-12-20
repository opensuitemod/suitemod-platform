use super::{digest, random_token};
use laravel::{
    db::{self, Transaction},
    session::Session,
};
use serde::{Serialize, de::DeserializeOwned};

pub async fn store<T: Serialize>(
    tx: &mut Transaction<'_>,
    session: &Session,
    user: Option<i64>,
    purpose: &str,
    data: &T,
) -> laravel::Result<()> {
    let nonce = random_token();
    let key = digest(&nonce);
    let payload = laravel::crypt::encrypt(data)?;
    db::query!(
        tx,
        "INSERT INTO platform_challenges
            VALUES({key},{user},{purpose},{payload},now()+interval '5 minutes')"
    )
    .insert()
    .await?;
    session.put(purpose, nonce);
    Ok(())
}

pub async fn take<T: DeserializeOwned>(
    session: &Session,
    purpose: &str,
) -> laravel::Result<(Option<i64>, T)> {
    let key = digest(
        &session
            .pull::<String>(purpose)
            .ok_or_else(|| laravel::abort(403))?,
    );
    #[derive(db::FromRow)]
    struct Item {
        user_id: Option<i64>,
        payload: String,
    }
    let item = db::transaction(async |tx| {
        let rows: Vec<Item> = db::query!(
            tx,
            "DELETE FROM platform_challenges WHERE digest={key} AND purpose={purpose} AND
            expires_at>now() RETURNING user_id,payload"
        )
        .select_as()
        .await?;
        rows.into_iter().next().ok_or_else(|| laravel::abort(403))
    })
    .await?;
    Ok((item.user_id, laravel::crypt::decrypt(&item.payload)?))
}

pub async fn limit(scope: &str, value: &str, max: i32) -> laravel::Result<bool> {
    let key = digest(&format!("{scope}:{}", value.trim().to_lowercase()));
    db::transaction(async |tx| Ok(db::query!(tx, "INSERT INTO platform_attempts VALUES({key},1,now()+interval '5 minutes')
          ON CONFLICT (key) DO UPDATE SET count=CASE WHEN platform_attempts.until_at<=now() THEN 1 ELSE platform_attempts.count+1 END,
          until_at=CASE WHEN platform_attempts.until_at<=now() THEN EXCLUDED.until_at ELSE platform_attempts.until_at END
          WHERE platform_attempts.count<{max} OR platform_attempts.until_at<=now()").update().await? == 1)).await
}
