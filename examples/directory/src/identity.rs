//! An in-memory host adapter. No caller supplies their own grants.
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use suitemod_platform_access::{Directory, Grants, Lookup, Membership, Permission};
use suitemod_platform_core::{Configuration, Platform, PlatformError};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OrganizationId {
    Harbor,
    Summit,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UserId {
    HarborManager,
    HarborReader,
    SummitManager,
}

use directory_demo::StaffPermission;

#[derive(Default)]
pub struct Account {
    pub suspended: bool,
    pub direct: BTreeSet<String>,
    pub roles: BTreeSet<String>,
}

pub struct Organization {
    pub id: OrganizationId,
    pub settings: Configuration,
    pub accounts: BTreeMap<UserId, Account>,
    pub roles: BTreeMap<String, BTreeSet<String>>,
}

impl Organization {
    pub fn new(
        host: &Platform,
        id: OrganizationId,
        enable_export: bool,
    ) -> Result<Self, PlatformError> {
        let mut settings = Configuration::default();
        host.set_application(&mut settings, "staff", true)?;
        if enable_export
            && host
                .modules("staff")
                .is_some_and(|catalog| catalog.contains("export"))
        {
            host.update_modules(
                &mut settings,
                "staff",
                [("reports".into(), true), ("export".into(), true)].into(),
            )?;
        }
        let mut accounts = BTreeMap::new();
        let manager = match id {
            OrganizationId::Harbor => UserId::HarborManager,
            OrganizationId::Summit => UserId::SummitManager,
        };
        accounts.insert(
            manager,
            Account {
                direct: [StaffPermission::Enter.key().into()].into(),
                roles: ["Directory manager".into()].into(),
                ..Account::default()
            },
        );
        if id == OrganizationId::Harbor {
            accounts.insert(
                UserId::HarborReader,
                Account {
                    direct: [StaffPermission::Enter.key().into()].into(),
                    ..Account::default()
                },
            );
        }
        let roles = [(
            "Directory manager".into(),
            [StaffPermission::Export.key().into()].into(),
        )]
        .into();
        Ok(Self {
            id,
            settings,
            accounts,
            roles,
        })
    }
}

impl Directory for Organization {
    type UserId = UserId;
    type OrganizationId = OrganizationId;
    type Error = Infallible;

    fn lookup(
        &self,
        user: &UserId,
        organization: &OrganizationId,
        application: &str,
    ) -> Lookup<'_, UserId, OrganizationId, Infallible> {
        if self.id != *organization || application != "staff" {
            return Ok(None);
        }
        let Some(account) = self.accounts.get(user) else {
            return Ok(None);
        };
        let roles = account
            .roles
            .iter()
            .filter_map(|name| {
                self.roles
                    .get(name)
                    .map(|keys| (name.clone(), keys.clone()))
            })
            .collect();
        Ok(Some(Membership {
            user: *user,
            organization: self.id,
            application: "staff".into(),
            active: !account.suspended,
            eligible: true,
            grants: Grants {
                direct: account.direct.clone(),
                roles,
            },
            configuration: std::borrow::Cow::Borrowed(&self.settings),
        }))
    }
}
