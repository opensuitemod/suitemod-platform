use crate::access::SettingsPermission;
use directory_demo::StaffPermission;
use laravel::{db, hash};
use suitemod_platform_access::Permission;

#[db::seeder(default)]
pub async fn demo() -> laravel::Result<()> {
    let password = std::env::var("STAFF_DEMO_PASSWORD").map_err(|_| laravel::abort(500))?;
    let encoded = hash::make(password).await?;
    let digest = encoded.as_str();
    db::transaction(async |tx| {
        let empty_demo: Option<bool> = db::query!(tx,
            "SELECT current_database() = 'suitemod_staff_test'
              AND NOT EXISTS (SELECT FROM users)
              AND NOT EXISTS (SELECT FROM organizations)"
        ).scalar().await?;
        if empty_demo != Some(true) {
            return Err(laravel::abort(403));
        }
        db::query!(tx, "INSERT INTO users (name,email,password) VALUES
            ('Avery Morgan','avery@example.test',{digest}),
            ('Sam Ellis','sam@example.test',{digest})").insert().await?;
        tx.query("
            INSERT INTO organizations(id,name,export) VALUES (1,'Harbor Works',true),(2,'Summit Studios',false);
            INSERT INTO memberships(org_id,user_id)
                SELECT 1,id FROM users WHERE email IN ('avery@example.test','sam@example.test')
                UNION ALL SELECT 2,id FROM users WHERE email='avery@example.test';
            INSERT INTO member_roles SELECT org_id,user_id,'Operations lead' FROM memberships m JOIN users u ON m.user_id=u.id WHERE u.email='avery@example.test';
            INSERT INTO staff(org_id, name, team, job_title) VALUES
                (1,'Amira Patel','Operations','Studio coordinator'),
                (1,'Nico Reyes','Engineering','Software engineer'),
                (1,'Rowan Bell','Design','Product designer'),
                (1,'Sam Ellis','Customer Care','Support lead'),
                (1,'Leila Haddad','Engineering','Engineering manager'),
                (1,'Avery Morgan','Operations','Operations lead'),
                (2,'Nora Chen','Finance','Controller'),
                (2,'Emil Rossi','Production','Producer'),
                (2,'Avery Morgan','Production','Operations lead');
        ").unprepared().await?;
        let entry = StaffPermission::Enter.key();
        let export = StaffPermission::Export.key();
        let manage = SettingsPermission::ManageExports.key();
        db::query!(tx,
            "INSERT INTO direct_grants SELECT org_id,user_id,{entry} FROM memberships"
        ).insert().await?;
        db::query!(tx,
            "INSERT INTO role_grants VALUES (1,'Operations lead',{export}), (2,'Operations lead',{export})"
        ).insert().await?;
        db::query!(tx,
            "INSERT INTO direct_grants SELECT 1,id,{manage} FROM users WHERE email='avery@example.test'"
        ).insert().await?;
        #[cfg(feature="admin")]
        crate::administration::seed::seed(tx,digest).await?;
        Ok(())
    }).await
}
