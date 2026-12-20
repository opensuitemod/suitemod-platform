//! Bounded troubleshooting data for protected administrators. Never store
//! request paths, headers, bodies, exception messages, account IDs or tokens.
use laravel::{
    db::{self, Transaction},
    http::{Next, Request, Response, middleware},
};
use serde_json::{Value, json};

#[middleware]
pub async fn capture(req: Request, next: Next) -> Response {
    let area = match req.uri().path() {
        "/administration/oidc" | "/administration/oidc/callback" => "Organization sign-in",
        "/administration/delivery/resend"
        | "/administration/recover"
        | "/administration/verify" => "Account email",
        "/administration/change" => "Administration changes",
        "/administration/notifications" => "Notifications",
        "/administration/directory" => "Directory",
        path if path.starts_with("/staff/") => "Staff",
        _ => "Administration",
    };
    let response = next.run(req).await;
    let status = i32::from(response.status().as_u16());
    if response.status().is_server_error() || status == 429 {
        // Logging must never replace the original response.
        let _ = db::transaction(async |tx| {
            db::query!(
                tx,
                "INSERT INTO platform_operations(area,status) VALUES({area},{status})"
            )
            .insert()
            .await?;
            Ok(())
        })
        .await;
    }
    response
}

pub async fn report(tx: &mut Transaction<'_>) -> laravel::Result<Value> {
    let logs:String=db::query!(tx,"SELECT COALESCE(json_agg(t),'[]')::text FROM (
          SELECT area,status,to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI') AS occurred
          FROM platform_operations WHERE created_at>now()-interval '30 days' ORDER BY id DESC LIMIT 100
        ) t").scalar().await?.unwrap_or_default();
    let jobs:String=db::query!(tx,"SELECT COALESCE(json_agg(t),'[]')::text FROM (
          SELECT purpose,transport,state,error,attempts,
            to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI') AS created,
            CASE WHEN payload IS NOT NULL THEN to_char(due_at AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI') END AS due,
            payload IS NOT NULL AND due_at < now()-interval '5 minutes' AS overdue
          FROM platform_mail WHERE state IN ('failed','bounced','complained','suppressed','retry')
             OR (payload IS NOT NULL AND due_at < now()-interval '5 minutes')
          ORDER BY created_at DESC LIMIT 100
        ) t").scalar().await?.unwrap_or_default();
    let parse = |data: &str| serde_json::from_str::<Value>(data).map_err(|_| laravel::abort(500));
    Ok(json!({"logs":parse(&logs)?,"jobs":parse(&jobs)?}))
}
