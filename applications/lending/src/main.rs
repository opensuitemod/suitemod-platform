//! One actor, two branches and a loan. All state is in memory.
use equipment_lending::{Equipment, LoanError, registration};
use std::{borrow::Cow, convert::Infallible};
use suitemod_platform_access::{
    AccessError, Directory, Grants, Lookup, Membership, catalog::Catalog,
};
use suitemod_platform_core::Configuration;

struct Branch {
    settings: Configuration,
    grants: Grants,
}

impl Directory for Branch {
    type UserId = u64;
    type OrganizationId = u32;
    type Error = Infallible;

    fn lookup(&self, user: &u64, org: &u32, app: &str) -> Lookup<'_, u64, u32, Infallible> {
        if (*user, *org, app) != (7, 42, "lending") {
            return Ok(None);
        }
        Ok(Some(Membership {
            user: *user,
            organization: *org,
            application: app.into(),
            active: true,
            eligible: true,
            configuration: Cow::Borrowed(&self.settings),
            grants: self.grants.clone(),
        }))
    }
}

fn demonstration() {
    let catalog = Catalog::new([registration()]).unwrap();
    let access = catalog.access();
    let platform = access.platform();
    let app = &catalog.applications()[0];
    let mut branch = Branch {
        settings: Configuration::default(),
        grants: Grants::default(),
    };
    // A host assigns the role explicitly. Merely installing it grants nothing.
    let clerk = &app.roles[0];
    branch.grants.roles.insert(
        clerk.name.into(),
        clerk
            .permissions
            .iter()
            .map(|key| key.to_string())
            .collect(),
    );
    let mut camera = Equipment::new(42);
    assert!(matches!(
        camera.issue(access, &branch, 7, 19),
        Err(LoanError::Access(AccessError::Unavailable(_)))
    ));
    platform
        .set_application(&mut branch.settings, app.id, true)
        .unwrap();
    camera.issue(access, &branch, 7, 19).unwrap();
    println!("North branch issued camera 12 to borrower 19.");
    assert_eq!(
        camera.issue(access, &branch, 7, 24),
        Err(LoanError::InvalidTransition)
    );
    assert_eq!(
        Equipment::new(43).issue(access, &branch, 7, 19),
        Err(LoanError::Access(AccessError::NoMembership))
    );
    #[cfg(feature = "renewals")]
    {
        assert!(matches!(
            camera.renew(access, &branch, 7),
            Err(LoanError::Access(AccessError::Unavailable(_)))
        ));
        platform
            .update_modules(
                &mut branch.settings,
                app.id,
                [("renewals".into(), true)].into(),
            )
            .unwrap();
        camera.renew(access, &branch, 7).unwrap();
        assert_eq!(
            camera.renew(access, &branch, 7),
            Err(LoanError::InvalidTransition)
        );
        println!("Renewals enabled. One extension accepted, a repeat refused.");
    }
    #[cfg(not(feature = "renewals"))]
    assert!(!platform.modules(app.id).unwrap().contains("renewals"));
    assert_eq!(camera.check_in(access, &branch, 7), Ok(19));
    assert_eq!(
        camera.check_in(access, &branch, 7),
        Err(LoanError::InvalidTransition)
    );
    camera.issue(access, &branch, 7, 24).unwrap();
    branch.grants.roles.clear();
    assert_eq!(
        Equipment::new(42).issue(access, &branch, 7, 19),
        Err(LoanError::Access(AccessError::MissingEntry))
    );
    println!("Other branch and revoked clerk denied.");
}

fn main() {
    demonstration();
}

#[test]
fn loan_respects_current_membership_and_features() {
    demonstration();
}
