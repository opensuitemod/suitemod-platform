use super::choices;
use crate::{
    administration::{catalog, history, registered::Branch},
    identity::User,
    notifications,
};
use equipment_lending::{Action, Equipment, LoanError};
use laravel::{
    auth::Authenticated,
    db::{self, Transaction},
    http::Json,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, laravel::validation::Validate)]
#[validate(authenticated)]
pub struct Submission {
    org: i64,
    change: Value,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Add {
        tag: String,
        name: String,
    },
    Issue {
        asset: i64,
        revision: i64,
        borrower: i64,
    },
    Renew {
        asset: i64,
        revision: i64,
    },
    Return {
        asset: i64,
        revision: i64,
    },
}

pub async fn save(
    user: Authenticated<User>,
    Json(form): Json<Submission>,
) -> laravel::Result<&'static str> {
    let command: Command = serde_json::from_value(form.change).map_err(|_| laravel::abort(422))?;
    let actor = user.id;
    let org = form.org;
    db::transaction(async |tx| {
        let (_, memberships) = crate::administration::authority::workspace(tx, actor).await?;
        let branches = choices(&memberships);
        let branch = branches
            .iter()
            .find(|b| b.id == org)
            .ok_or_else(|| laravel::abort(403))?;
        let (asset, subject, action) = match command {
            Command::Add { tag, name } => {
                if !branch.can(Action::Add) {
                    return Err(laravel::abort(403));
                }
                let tag = tag.trim().to_ascii_uppercase();
                let name = name.trim();
                if tag.is_empty()
                    || tag.len() > 32
                    || !tag
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                    || name.is_empty()
                    || name.chars().count() > 100
                    || name.chars().any(char::is_control)
                {
                    return Err(laravel::abort(422));
                }
                let id: i64 = db::query!(
                    tx,
                    "INSERT INTO lending_assets(org_id,tag,name) VALUES({org},{tag},{name})
                    ON CONFLICT (org_id,tag) DO NOTHING RETURNING id"
                )
                .scalar()
                .await?
                .ok_or_else(|| laravel::abort(409))?;
                (id, None, "Added equipment")
            }
            Command::Issue {
                asset, revision, ..
            }
            | Command::Renew { asset, revision }
            | Command::Return { asset, revision } => {
                let (borrower, event, label) =
                    transition(tx, branch, actor, asset, revision, command).await?;
                notifications::publish(tx, borrower, event).await?;
                (asset, Some(borrower), label)
            }
        };
        history::record(
            tx,
            actor,
            subject,
            action,
            json!({"kind":"lending","organization":org,"target":asset}),
        )
        .await
    })
    .await?;
    Ok("saved")
}

#[derive(db::FromRow)]
struct Loan {
    borrower: i64,
    renewed: bool,
}

async fn transition(
    tx: &mut Transaction<'_>,
    branch: &Branch,
    actor: i64,
    asset: i64,
    revision: i64,
    command: Command,
) -> laravel::Result<(i64, &'static str, &'static str)> {
    let org = branch.id;
    // Serialize on the asset, including when there isn't yet a loan to lock.
    let current: Option<i64> = db::query!(
        tx,
        "SELECT revision FROM lending_assets WHERE id={asset} AND org_id={org} FOR UPDATE"
    )
    .scalar()
    .await?;
    if current.ok_or_else(|| laravel::abort(404))? != revision {
        return Err(laravel::abort(409));
    }
    let loan: Option<Loan> = db::query!(
        tx,
        "SELECT borrower,renewed_by IS NOT NULL AS renewed FROM lending_loans
        WHERE asset_id={asset} AND returned_at IS NULL FOR UPDATE"
    )
    .select_one_as()
    .await?;
    let mut equipment = match &loan {
        Some(l) => Equipment::on_loan(org, l.borrower, l.renewed),
        None => Equipment::new(org),
    };
    let denied = |e| match e {
        LoanError::Access(_) => laravel::abort(403),
        LoanError::InvalidTransition => laravel::abort(409),
    };
    let access = catalog::access();
    let event = match command {
        Command::Issue { borrower, .. } => {
            equipment
                .issue(access, branch, actor, borrower)
                .map_err(denied)?;
            let member:Option<i64>=db::query!(tx,"SELECT u.id FROM users u JOIN memberships m ON m.user_id=u.id
                WHERE u.active AND m.active AND m.eligible AND u.id={borrower} AND m.org_id={org} FOR SHARE").scalar().await?;
            if member.is_none() {
                return Err(laravel::abort(422));
            }
            db::query!(tx,"INSERT INTO lending_loans(asset_id,borrower,issued_by) VALUES({asset},{borrower},{actor})").insert().await?;
            (borrower, "lending-issued", "Checked out equipment")
        }
        Command::Renew { .. } => {
            equipment.renew(access, branch, actor).map_err(denied)?;
            let borrower = loan.ok_or_else(|| laravel::abort(409))?.borrower;
            db::query!(tx,"UPDATE lending_loans SET renewed_by={actor},due_on=due_on+7 WHERE asset_id={asset} AND returned_at IS NULL").update().await?;
            (borrower, "lending-renewed", "Renewed equipment loan")
        }
        Command::Return { .. } => {
            let borrower = equipment.check_in(access, branch, actor).map_err(denied)?;
            db::query!(tx,"UPDATE lending_loans SET returned_by={actor},returned_at=now() WHERE asset_id={asset} AND returned_at IS NULL").update().await?;
            (borrower, "lending-returned", "Returned equipment")
        }
        Command::Add { .. } => return Err(laravel::abort(422)),
    };
    db::query!(
        tx,
        "UPDATE lending_assets SET revision=revision+1 WHERE id={asset}"
    )
    .update()
    .await?;
    Ok(event)
}
