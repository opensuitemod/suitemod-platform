//! Two fictional organizations share one installation and make independent choices.
use suitemod_platform_core::Availability;

mod identity;
use directory_demo::{StaffPermission, installation, staff_policy};
use identity::{
    Organization,
    OrganizationId::{Harbor, Summit},
    UserId,
    UserId::{HarborManager, HarborReader, SummitManager},
};
use std::convert::Infallible;
use suitemod_platform_access::{Access, AccessError, Permission};

type Denied = AccessError<Infallible>;

fn export(access: &Access, org: &Organization, user: UserId) -> Result<String, Denied> {
    access.authorize(org, &user, &org.id, "staff", StaffPermission::Export)?;

    #[cfg(feature = "export")]
    {
        let staff = [
            (Harbor, "Amira Patel", "Operations"),
            (Summit, "Nora Chen", "Finance"),
            (Harbor, "Sam Ellis", "Customer Care"),
        ];
        let rows = staff
            .into_iter()
            .filter(|(organization, _, _)| *organization == org.id)
            .map(|(_, name, team)| (name, team));
        Ok(directory_export::csv(rows))
    }
    #[cfg(not(feature = "export"))]
    Err(Denied::Unavailable(Availability::NotInstalled))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let access = Access::new(installation()?, [staff_policy()])?;
    let host = access.platform();
    let mut harbor = Organization::new(host, Harbor, true)?;
    let summit = Organization::new(host, Summit, false)?;
    let show = |label: &str, org: &Organization, user: UserId| match export(&access, org, user) {
        Ok(csv) => println!("{label} — export allowed\n{csv}"),
        Err(Denied::UnknownAction) => println!("{label} — export package absent"),
        Err(Denied::Unavailable(Availability::Disabled)) => println!("{label} — export disabled"),
        Err(Denied::Unavailable(Availability::ApplicationDisabled)) => {
            println!("{label} — staff application disabled")
        }
        Err(Denied::NoMembership) => println!("{label} — outside organization"),
        Err(Denied::MissingPermission) => println!("{label} — permission denied"),
        Err(other) => println!("{label} — {other}"),
    };
    println!(
        "Installed modules — {}",
        host.modules("staff")
            .unwrap()
            .ids()
            .collect::<Vec<_>>()
            .join(", ")
    );
    show("Harbor manager", &harbor, HarborManager);
    show("Harbor reader", &harbor, HarborReader);
    show("Summit manager", &summit, SummitManager);
    show("Harbor manager requesting Summit", &summit, HarborManager);
    host.set_application(&mut harbor.settings, "staff", false)?;
    show("Harbor during suspension", &harbor, HarborManager);
    host.set_application(&mut harbor.settings, "staff", true)?;
    show("Harbor after reactivation", &harbor, HarborManager);

    // Simulate an administrator revoking the grant while the same user remains signed in.
    harbor
        .roles
        .get_mut("Directory manager")
        .unwrap()
        .remove(StaffPermission::Export.key());
    access.enter(&harbor, &HarborManager, &Harbor, "staff")?;
    show("Harbor after role revocation", &harbor, HarborManager);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gate_is_required_for_export() {
        let access = Access::new(installation().unwrap(), [staff_policy()]).unwrap();
        let host = access.platform();
        for mask in 0u16..256 {
            let bit = |position: u8| mask & (1 << position) != 0;
            let mut org = Organization::new(host, Harbor, false).unwrap();
            host.set_application(&mut org.settings, "staff", bit(0))
                .unwrap();
            // Simulate stale settings from an installation with other packages.
            org.settings.modules.insert(
                "staff".into(),
                [
                    ("directory".into(), bit(1)),
                    ("reports".into(), bit(2)),
                    ("export".into(), bit(3)),
                ]
                .into(),
            );
            let manager = org.accounts.get_mut(&HarborManager).unwrap();
            if !bit(4) {
                manager.direct.clear();
            }
            if !bit(5) {
                manager.roles.clear();
            }
            manager.suspended = !bit(7);
            let user = if bit(6) { HarborManager } else { SummitManager };
            let result = export(&access, &org, user);
            assert_eq!(
                result.is_ok(),
                cfg!(feature = "export") && mask == 255,
                "mask {mask}"
            );
            if let Ok(csv) = result {
                assert!(csv.contains("Amira Patel"));
                assert!(csv.contains("Sam Ellis"));
                assert!(!csv.contains("Nora Chen"));
            }
        }
    }

    #[cfg(feature = "export")]
    #[test]
    fn a_shared_identity_gets_only_the_current_organizations_grants_and_rows() {
        let access = Access::new(installation().unwrap(), [staff_policy()]).unwrap();
        let first = Organization::new(access.platform(), Harbor, true).unwrap();
        let mut second = Organization::new(access.platform(), Summit, true).unwrap();
        // The same person manages Harbor but has only direct entry at Summit.
        second.accounts.insert(
            HarborManager,
            identity::Account {
                direct: [StaffPermission::Enter.key().into()].into(),
                ..identity::Account::default()
            },
        );
        assert!(export(&access, &first, HarborManager).is_ok());
        access
            .enter(&second, &HarborManager, &Summit, "staff")
            .unwrap();
        assert_eq!(
            export(&access, &second, HarborManager),
            Err(Denied::MissingPermission)
        );
        second
            .accounts
            .get_mut(&HarborManager)
            .unwrap()
            .direct
            .insert(StaffPermission::Export.key().into());
        let rows = export(&access, &second, HarborManager).unwrap();
        assert_eq!(rows, "Name,Team\r\n\"Nora Chen\",\"Finance\"\r\n");
        assert!(
            !export(&access, &first, HarborManager)
                .unwrap()
                .contains("Nora Chen")
        );
    }

    #[cfg(feature = "export")]
    #[test]
    fn switching_organizations_and_revoking_access_take_effect_immediately() {
        let access = Access::new(installation().unwrap(), [staff_policy()]).unwrap();
        let host = access.platform();
        let mut first = Organization::new(host, Harbor, true).unwrap();
        let second = Organization::new(host, Summit, false).unwrap();
        assert!(export(&access, &first, HarborManager).is_ok());
        assert_eq!(
            export(&access, &second, HarborManager),
            Err(Denied::NoMembership)
        );
        assert_eq!(
            export(&access, &second, SummitManager),
            Err(Denied::Unavailable(Availability::Disabled))
        );
        assert!(export(&access, &first, HarborManager).is_ok());
        first
            .roles
            .get_mut("Directory manager")
            .unwrap()
            .remove(StaffPermission::Export.key());
        access
            .enter(&first, &HarborManager, &Harbor, "staff")
            .unwrap();
        assert_eq!(
            export(&access, &first, HarborManager),
            Err(Denied::MissingPermission)
        );
    }
}
