//! Read a bounded, stable page. Search text stays out of URLs and access logs.
use super::authorize;
use laravel::db;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    resource: String,
    page: i64,
    query: Option<String>,
    filter: Option<String>,
    sort: Option<String>,
    descending: bool,
}

pub async fn page(actor: i64, input: Filter) -> laravel::Result<String> {
    let Filter {
        resource,
        page,
        query,
        filter,
        sort,
        descending,
    } = input;
    let (query, filter, sort) = (
        query.unwrap_or_default(),
        filter.unwrap_or_default(),
        sort.unwrap_or_default(),
    );
    let (filters, sorts): (&[&str], &[&str]) = match resource.as_str() {
        "users" => (
            &["", "active", "inactive"],
            &["", "name", "email", "active"],
        ),
        "roles" => (
            &["", "standard", "custom"],
            &[
                "",
                "name",
                "application",
                "standard",
                "permissions",
                "assigned",
            ],
        ),
        _ => return Err(laravel::abort(422)),
    };
    if !(0..=1_000_000).contains(&page)
        || query.len() > 800
        || query.contains('\0')
        || !filters.contains(&filter.as_str())
        || !sorts.contains(&sort.as_str())
    {
        return Err(laravel::abort(422));
    }
    let offset = page * 10;
    let query = query.trim();
    let users = resource == "users";
    db::transaction(async |tx|{
        let auth=authorize(tx,actor).await?;
        if !auth.permits(&resource){return Err(laravel::abort(403))}
        let profiles=auth.can("profiles");
        let full=auth.root;
        let payload:Option<String>=db::query!(tx,"
        WITH params AS (
          SELECT CAST({users} AS boolean) AS users, lower(CAST({query} AS text)) AS needle,
            CAST({filter} AS text) AS choice, CAST({sort} AS text) AS field,
            CAST({descending} AS boolean) AS reverse
        ), matches AS (
          SELECT u.id,u.name,u.email,u.active, NULL::text AS application, NULL::boolean AS standard,
            NULL::bigint AS permissions, NULL::bigint AS assigned
          FROM users u, params p WHERE p.users
            AND (p.choice='' OR u.active=(p.choice='active'))
            AND (p.needle='' OR strpos(lower(u.name),p.needle)>0 OR strpos(lower(u.email),p.needle)>0
              OR EXISTS(SELECT FROM platform_assignments a JOIN platform_roles r ON a.role_id=r.id
                WHERE a.user_id=u.id AND strpos(lower(r.name),p.needle)>0))
          UNION ALL
          SELECT r.id,r.name,NULL,NULL,r.application,r.standard,
            (SELECT count(*) FROM platform_grants WHERE role_id=r.id),
            (SELECT count(*) FROM (SELECT user_id FROM platform_assignments WHERE role_id=r.id UNION SELECT user_id FROM platform_scoped_roles WHERE role_id=r.id) assigned)
          FROM platform_roles r, params p WHERE NOT p.users
            AND (p.choice='' OR r.standard=(p.choice='standard'))
            AND (p.needle='' OR strpos(lower(r.name),p.needle)>0 OR strpos(lower(r.application),p.needle)>0)
        ), sortable AS (
          SELECT m.*,p.reverse,CASE p.field WHEN 'name' THEN lower(m.name)
            WHEN 'application' THEN m.application WHEN 'email' THEN m.email
            WHEN 'active' THEN m.active::text WHEN 'standard' THEN m.standard::text END AS text_key,
          CASE p.field WHEN 'permissions' THEN m.permissions WHEN 'assigned' THEN m.assigned END AS num_key
          FROM matches m,params p
        ), selected AS (
          SELECT id,name,email,active,application,standard,permissions,assigned FROM sortable
          ORDER BY CASE WHEN reverse THEN text_key END DESC, text_key,
                   CASE WHEN reverse THEN num_key END DESC, num_key, id
          LIMIT 10 OFFSET {offset}
        )
        SELECT json_build_object('total',(SELECT count(*) FROM matches),'rows',ARRAY(
            SELECT CASE WHEN s.email IS NULL THEN
               json_build_object('id',s.id,'name',s.name,'application',s.application,
                 'editable',{full} AND NOT s.standard AND s.application<>'administration',
                 'standard',s.standard,'permissions',s.permissions,'assigned',s.assigned)
            ELSE json_build_object('id',s.id,'name',s.name,'email',s.email,'active',s.active,
              'editable',{profiles} AND NOT EXISTS(SELECT FROM platform_delegation WHERE user_id=s.id) AND s.id<>{actor} AND NOT EXISTS(
                  SELECT FROM platform_assignments a JOIN platform_roles r ON r.id=a.role_id
                  WHERE a.user_id=s.id AND r.application='administration'),
              'roles',ARRAY(SELECT r.name FROM platform_assignments a JOIN platform_roles r ON r.id=a.role_id
                  WHERE a.user_id=s.id ORDER BY r.id)) END FROM selected s
        ))::text").scalar().await?;
        payload.ok_or_else(||laravel::abort(500))
    }).await
}
