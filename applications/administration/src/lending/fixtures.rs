use laravel::db::{self, Transaction};

pub async fn seed(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let app = equipment_lending::registration();
    let role = app.roles[0];
    let name = role.name;
    let id:i64=db::query!(tx,"INSERT INTO platform_roles(name,application,standard) VALUES({name},'lending',true) RETURNING id").scalar().await?.ok_or_else(||laravel::abort(500))?;
    for &key in role.permissions {
        db::query!(tx, "INSERT INTO platform_grants VALUES({id},{key})")
            .insert()
            .await?;
    }
    db::query!(
        tx,
        "INSERT INTO platform_scoped_roles VALUES(1,1,{id}),(2,1,{id}),(1,2,{id})"
    )
    .insert()
    .await?;
    tx.query("
      UPDATE platform_settings SET applications=jsonb_set(jsonb_set(applications,'{lending,enabled}','true'),'{lending,modules,renewals}','true');
      INSERT INTO memberships(org_id,user_id) VALUES(1,3),(1,4),(1,5),(1,6),(1,7),(1,8),(2,9),(2,10),(2,11);
      INSERT INTO platform_direct SELECT id,'enter lending' FROM users WHERE id>=3;
      INSERT INTO lending_assets(org_id,tag,name) VALUES
        (1,'CAM-014','Sony FX3 cinema camera'),(1,'AUD-008','Zoom H6 field recorder'),
        (1,'LGT-003','Aputure 300d light kit'),(1,'CAM-019','Canon EOS R6 Mark II'),
        (1,'IT-024','MacBook Pro 14″'),(1,'AUD-011','RØDE Wireless PRO'),
        (1,'CAM-023','Sigma 24–70 mm lens'),(1,'IT-032','iPad Air 11″'),
        (1,'TRI-012','Manfrotto video tripod'),(1,'LGT-007','Amaran 60x light kit'),
        (2,'IT-011','ThinkPad X1 Carbon'),(2,'AUD-004','Shure SM7B microphone'),
        (2,'CAM-014','Fujifilm X-T5'),(2,'CAM-021','DJI RS 4 stabilizer');
      INSERT INTO lending_loans(asset_id,borrower,issued_by,issued_at,due_on,renewed_by)
        SELECT asset,person,1,now()-age*interval '1 day',
          (now() AT TIME ZONE 'UTC')::date-age+CASE WHEN renewed THEN 14 ELSE 7 END,
          CASE WHEN renewed THEN 1 END
        FROM (VALUES(1,4,9,false),(2,5,6,false),(3,6,3,false),(4,7,9,true),(11,9,4,false))
          AS loans(asset,person,age,renewed);
    ").unprepared().await?;
    Ok(())
}
