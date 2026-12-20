use super::catalog::{ADMIN_PERMISSIONS, defaults};
use laravel::db::{self, Transaction};

pub async fn seed(tx: &mut Transaction<'_>, digest: &str) -> laravel::Result<()> {
    let settings = serde_json::to_string(&defaults()).expect("serialize example configuration");
    db::query!(tx,"INSERT INTO platform_settings(singleton,applications) VALUES(true,CAST({settings} AS jsonb))").insert().await?;
    db::query!(
        tx,
        "INSERT INTO users(name,email,password,active) VALUES
        ('Maya Chen','maya@northline.test',{digest},true),
        ('Rafael Ortiz','rafael@northline.test',{digest},true),
        ('Amara Ellis','amara@northline.test',{digest},true),
        ('Jonah Reed','jonah@northline.test',{digest},true),
        ('Elena Vargas','elena@northline.test',{digest},true),
        ('Mateo Ruiz','mateo@northline.test',{digest},false),
        ('Nadia Patel','nadia@northline.test',{digest},true),
        ('Isabel Costa','isabel@northline.test',{digest},true),
        ('Liam Davis','liam@northline.test',{digest},true)"
    )
    .insert()
    .await?;
    tx.query(
        "
        INSERT INTO platform_identity(user_id,verified_at) VALUES (1,now());
        INSERT INTO platform_notifications(recipient,category,created_at,read_at) VALUES
            (1,'delegation',now()-interval '4 days',now()-interval '3 days'),
            (1,'membership',now()-interval '1 day',NULL),
            (1,'access',now()-interval '25 minutes',NULL);
        INSERT INTO platform_roles(name,application,standard) VALUES
        ('Platform Administrator','administration',true),
        ('Stock counter','inventory',true), ('Receiving clerk','purchasing',true),
        ('Warehouse lead','inventory',false), ('Inventory planner','inventory',false),
        ('Buyer','purchasing',false), ('Purchasing manager','purchasing',true),
        ('Order packer','shipping',true), ('Dispatch lead','shipping',false);
        INSERT INTO platform_assignments VALUES
        (1,1),(2,8),(3,2),(3,3),(4,4),(5,5),(5,6),(6,3),(7,7),(8,8),(9,9),(10,5),(11,2);
        INSERT INTO platform_direct VALUES (3,'view unit costs');
        INSERT INTO platform_grants VALUES
        (2,'enter inventory'),(2,'count stock'),(3,'enter purchasing'),(3,'receive deliveries'),
        (4,'enter inventory'),(4,'approve counts'),(4,'transfer stock'),
        (5,'enter inventory'),(5,'view stock'),(6,'enter purchasing'),(6,'manage suppliers'),
        (7,'enter purchasing'),(7,'approve purchases'),(8,'enter shipping'),(8,'pack orders'),
        (9,'enter shipping'),(9,'dispatch orders');
    ",
    )
    .unprepared()
    .await?;
    for &key in ADMIN_PERMISSIONS {
        db::query!(tx, "INSERT INTO platform_grants VALUES(1,{key})")
            .insert()
            .await?;
    }
    #[cfg(feature = "lending")]
    crate::lending::fixtures::seed(tx).await?;
    Ok(())
}
