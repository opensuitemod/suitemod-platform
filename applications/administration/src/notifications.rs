//! Per-recipient inbox. Only event identifiers are persisted. No actor-controlled
//! content, delivery payloads or external URLs are copied to a recipient.
use crate::{administration::account as authorize, identity::User, security::delivery};
use laravel::{
    auth::Authenticated,
    db::{self, Transaction},
    http::{IntoResponse, Json, Request, Response},
    validation::Validate,
};
use serde::Deserialize;
use serde_json::{Value, json};

pub async fn publish(
    tx: &mut Transaction<'_>,
    recipient: i64,
    category: &str,
) -> laravel::Result<()> {
    db::query!(
        tx,
        "INSERT INTO platform_notifications(recipient,category) VALUES({recipient},{category})"
    )
    .insert()
    .await?;
    Ok(())
}

pub async fn access_change(
    tx: &mut Transaction<'_>,
    recipient: i64,
    kind: &str,
) -> laravel::Result<()> {
    if !matches!(kind, "access" | "membership" | "delegation") {
        return Ok(());
    }
    publish(tx, recipient, kind).await?;
    let email: Option<String> = db::query!(
        tx,
        "SELECT u.email FROM users u JOIN platform_identity i ON i.user_id=u.id
        WHERE u.id={recipient} AND u.active AND i.email_access AND i.verified_at IS NOT NULL"
    )
    .scalar()
    .await?;
    if let Some(email) = email {
        delivery::enqueue(tx, recipient, &email, "access", None).await?;
    }
    Ok(())
}

pub async fn unread(tx: &mut Transaction<'_>, user: i64) -> laravel::Result<i64> {
    Ok(db::query!(
        tx,
        "SELECT count(*) FROM platform_notifications WHERE recipient={user} AND read_at IS NULL"
    )
    .scalar()
    .await?
    .unwrap_or_default())
}

#[derive(db::FromRow)]
struct Row {
    id: i64,
    category: String,
    created: String,
    unread: bool,
}

impl Row {
    fn display(self) -> Value {
        let (title, body, level) = match self.category.as_str() {
            "lending-issued" => (
                "Equipment checked out",
                "See your equipment and due dates in your profile.",
                "info",
            ),
            "lending-renewed" => (
                "Loan extended",
                "Your due date moved forward by seven days.",
                "success",
            ),
            "lending-returned" => (
                "Equipment returned",
                "Your return has been recorded.",
                "success",
            ),
            "access" => (
                "Application access changed",
                "An administrator updated your roles or permissions.",
                "info",
            ),
            "delegation" => (
                "Administration access changed",
                "Your administrative responsibilities changed.",
                "info",
            ),
            "membership" => (
                "Organization access changed",
                "An administrator updated your membership.",
                "info",
            ),
            "password" => (
                "Password changed",
                "Check your sessions if you didn’t make this change.",
                "warning",
            ),
            "replacement" => (
                "Authenticator replaced",
                "Your new authenticator is ready. Keep your new backup codes safe.",
                "success",
            ),
            "lost" => (
                "Account recovery started",
                "Contact your administrator if you didn’t request recovery.",
                "warning",
            ),
            "codes" => (
                "Recovery codes replaced",
                "The previous set can no longer be used.",
                "warning",
            ),
            "passkeys" => (
                "Passkeys changed",
                "Review your registered devices.",
                "warning",
            ),
            "linked" => (
                "Organization sign-in linked",
                "Your account can now use an identity provider.",
                "info",
            ),
            "address" => (
                "Account email changed",
                "Confirm that your new address is correct.",
                "warning",
            ),
            "enrolled" => (
                "Authenticator connected",
                "Your authenticator is ready for your next sign-in.",
                "success",
            ),
            _ => ("Account updated", "Review your account settings.", "info"),
        };
        let link = if self.category.starts_with("lending-") {
            "/administration/profile#loans"
        } else if matches!(
            self.category.as_str(),
            "access" | "delegation" | "membership"
        ) {
            "/administration/profile#assignments"
        } else {
            "/administration/security"
        };
        json!({"id":self.id.to_string(),"title":title,"body":body,"tone":level,"created":self.created,"unread":self.unread,"href":link})
    }
}

fn private_json(value: Value) -> Response {
    Json(value).with_header("cache-control", "private, no-store")
}

const PAGE_SIZE: usize = 20;

pub async fn inbox(user: Authenticated<User>, req: Request) -> laravel::Result<Response> {
    let actor = user.id;
    let query = req.uri().query().unwrap_or_default();
    let before = query
        .strip_prefix("before=")
        .map(str::parse::<i64>)
        .transpose()
        .map_err(|_| laravel::abort(422))?;
    db::transaction(async |tx| {
        authorize(tx, actor).await?;
        let count = unread(tx, actor).await?;
        if query == "count" {
            return Ok(private_json(json!({"unread": count})));
        }
        let limit = (PAGE_SIZE + 1) as i64;
        let mut rows: Vec<Row> = db::query!(
            tx,
            "SELECT id,category,read_at IS NULL AS unread,
             to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI') AS created
             FROM platform_notifications WHERE recipient={actor} AND ({before}::bigint IS NULL OR id<{before})
             ORDER BY id DESC LIMIT {limit}"
        ).select_as().await?;
        let more = rows.len() > PAGE_SIZE;
        rows.truncate(PAGE_SIZE);
        let items: Vec<_> = rows.into_iter().map(Row::display).collect();
        Ok(private_json(json!({"unread": count, "more": more, "items": items})))
    }).await
}

#[derive(Deserialize, Validate)]
#[validate(authenticated)]
pub struct Update {
    action: String,
    id: Option<String>,
    enabled: Option<bool>,
}

async fn update_item(tx: &mut Transaction<'_>, actor: i64, input: Update) -> laravel::Result<()> {
    let id = input
        .id
        .as_deref()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0)
        .ok_or_else(|| laravel::abort(422))?;
    let updated =
        match input.action.as_str() {
            "read" => {
                db::query!(
                    tx,
                    "UPDATE platform_notifications SET read_at=COALESCE(read_at,now())
             WHERE id={id} AND recipient={actor}"
                )
                .update()
                .await?
            }
            "unread" => db::query!(
                tx,
                "UPDATE platform_notifications SET read_at=NULL WHERE id={id} AND recipient={actor}"
            )
            .update()
            .await?,
            "dismiss" => {
                db::query!(
                    tx,
                    "DELETE FROM platform_notifications WHERE id={id} AND recipient={actor}"
                )
                .delete()
                .await?
            }
            "all" => {
                // Newer events arriving while the inbox is open stay unread.
                db::query!(
                    tx,
                    "UPDATE platform_notifications SET read_at=now()
                 WHERE recipient={actor} AND read_at IS NULL AND id<={id}"
                )
                .update()
                .await?;
                return Ok(());
            }
            _ => return Err(laravel::abort(422)),
        };
    if updated == 0 {
        return Err(laravel::abort(404));
    }
    Ok(())
}

pub async fn change(
    user: Authenticated<User>,
    Json(input): Json<Update>,
) -> laravel::Result<Response> {
    let actor = user.id;
    db::transaction(async |tx| {
        authorize(tx, actor).await?;
        if input.action == "email" {
            let enabled = input.enabled.ok_or_else(|| laravel::abort(422))?;
            let updated = db::query!(
                tx,
                "UPDATE platform_identity SET email_access={enabled}
                 WHERE user_id={actor} AND (NOT {enabled} OR verified_at IS NOT NULL)"
            )
            .update()
            .await?;
            if updated == 0 {
                return Err(laravel::abort(422));
            }
        } else {
            update_item(tx, actor, input).await?;
        }
        Ok(private_json(json!({"unread": unread(tx, actor).await?})))
    })
    .await
}
