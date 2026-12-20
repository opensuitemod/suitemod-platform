//! Laravel supplies the authenticated user. The application owns row scope and
//! delegates grants, entry and module decisions to the shared Platform policy.
use crate::identity::User;
use directory_demo::{StaffPermission, staff_application, staff_policy};
use laravel::{
    auth::policy,
    container::{Inject, Registrar},
    foundation::ServiceProvider,
};
use std::{borrow::Cow, convert::Infallible};
use suitemod_platform_access::{Access, Directory, Grants, Lookup, Membership, Permission};
use suitemod_platform_core::{Availability, Configuration, Platform};

#[derive(Clone, Copy)]
pub enum SettingsPermission {
    ManageExports,
}

impl Permission for SettingsPermission {
    fn key(self) -> &'static str {
        match self {
            Self::ManageExports => "manage staff exports",
        }
    }
}

pub struct PlatformProvider;
impl ServiceProvider for PlatformProvider {
    fn register(&self, app: &mut Registrar) {
        let policy = staff_policy().module_action(SettingsPermission::ManageExports, "directory");
        let host = Platform::new([staff_application()], [directory_export::registration()])
            .expect("invalid staff definitions");
        app.instance(Access::new(host, [policy]).expect("invalid staff policy"));
    }
}

/// A single transaction's result. Never register this in the application container.
pub struct OrganizationContext {
    pub access: Inject<Access>,
    pub user: i64,
    pub org: i64,
    pub name: String,
    pub revision: i64,
    pub active: bool,
    pub eligible: bool,
    pub settings: Configuration,
    pub grants: Grants,
}

impl Directory for OrganizationContext {
    type UserId = i64;
    type OrganizationId = i64;
    type Error = Infallible;

    fn lookup(&self, user: &i64, org: &i64, app: &str) -> Lookup<'_, i64, i64, Infallible> {
        if *user != self.user || *org != self.org || app != "staff" {
            return Ok(None);
        }
        Ok(Some(Membership {
            user: self.user,
            organization: self.org,
            application: app.into(),
            active: self.active,
            eligible: self.eligible,
            configuration: Cow::Borrowed(&self.settings),
            grants: self.grants.clone(),
        }))
    }
}

pub struct StaffPolicy;

impl StaffPolicy {
    pub fn can_view(id: i64, ctx: &OrganizationContext) -> bool {
        ctx.access.enter(ctx, &id, &ctx.org, "staff").is_ok()
            && ctx
                .access
                .platform()
                .availability(&ctx.settings, "staff", "directory")
                == Availability::Enabled
    }
    pub fn can_export(id: i64, ctx: &OrganizationContext) -> bool {
        Self::can_view(id, ctx)
            && ctx
                .access
                .authorize(ctx, &id, &ctx.org, "staff", StaffPermission::Export)
                .is_ok()
    }
}

#[policy]
impl StaffPolicy {
    pub fn view(user: &User, ctx: &OrganizationContext) -> bool {
        Self::can_view(user.id, ctx)
    }
    pub fn export(user: &User, ctx: &OrganizationContext) -> bool {
        Self::can_export(user.id, ctx)
    }

    pub fn manage(user: &User, ctx: &OrganizationContext) -> bool {
        ctx.access
            .authorize(
                ctx,
                &user.id,
                &ctx.org,
                "staff",
                SettingsPermission::ManageExports,
            )
            .is_ok()
    }
}
