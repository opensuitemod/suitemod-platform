//! Equipment lending owns its permissions, feature definitions and record checks.
use suitemod_platform_access::{
    Access, AccessError, Directory, Permission,
    catalog::{Feature, Registration, StandardRole},
};

pub const ID: &str = "lending";
const ENTER: &str = "enter lending";
const VIEW: &str = "view equipment";
const ADD: &str = "add equipment";
const RETURN: &str = "return equipment";
const ISSUE: &str = "issue equipment";
#[cfg(feature = "renewals")]
const RENEW: &str = "renew equipment";
const CLERK: &[&str] = &[
    ENTER,
    VIEW,
    ADD,
    RETURN,
    ISSUE,
    #[cfg(feature = "renewals")]
    RENEW,
];

/// The same declaration is consumed by the CLI and by Administration.
pub fn registration() -> Registration {
    Registration {
        id: ID,
        label: "Equipment lending",
        entry: ENTER,
        permissions: CLERK,
        required: false,
        enabled: false,
        roles: &[StandardRole {
            name: "Equipment clerk",
            permissions: CLERK,
        }],
        requirements: &[
            (ISSUE, "loans"),
            (RETURN, "loans"),
            #[cfg(feature = "renewals")]
            (RENEW, "renewals"),
        ],
        modules: vec![
            Feature {
                id: "loans",
                label: "Loans",
                description: "Check equipment out to a borrower.",
                requires: None,
                enabled: true,
            },
            #[cfg(feature = "renewals")]
            Feature {
                id: "renewals",
                label: "Renewals",
                description: "Extend an outstanding loan once.",
                requires: Some("loans"),
                enabled: false,
            },
        ],
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    View,
    Add,
    Return,
    Issue,
    #[cfg(feature = "renewals")]
    Renew,
}
impl Permission for Action {
    fn key(self) -> &'static str {
        match self {
            Self::View => VIEW,
            Self::Add => ADD,
            Self::Return => RETURN,
            Self::Issue => ISSUE,
            #[cfg(feature = "renewals")]
            Self::Renew => RENEW,
        }
    }
}

/// A record loaded from the inventory. The caller cannot change its organization.
#[derive(Debug, PartialEq, Eq)]
pub struct Equipment<Org = u32, User = u64> {
    organization: Org,
    borrower: Option<User>,
    renewed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoanError<E> {
    Access(AccessError<E>),
    InvalidTransition,
}

impl<Org: Eq, User: Eq> Equipment<Org, User> {
    pub fn new(organization: Org) -> Self {
        Self {
            organization,
            borrower: None,
            renewed: false,
        }
    }

    /// Restore a currently open loan from trusted storage.
    pub fn on_loan(organization: Org, borrower: User, renewed: bool) -> Self {
        Self {
            organization,
            borrower: Some(borrower),
            renewed,
        }
    }

    /// Complete the active loan and allow a later checkout.
    pub fn check_in<D: Directory<UserId = User, OrganizationId = Org>>(
        &mut self,
        access: &Access,
        directory: &D,
        actor: User,
    ) -> Result<User, LoanError<D::Error>> {
        access
            .authorize(directory, &actor, &self.organization, ID, Action::Return)
            .map_err(LoanError::Access)?;
        let borrower = self.borrower.take().ok_or(LoanError::InvalidTransition)?;
        self.renewed = false;
        Ok(borrower)
    }

    pub fn issue<D: Directory<UserId = User, OrganizationId = Org>>(
        &mut self,
        access: &Access,
        directory: &D,
        actor: User,
        borrower: User,
    ) -> Result<(), LoanError<D::Error>> {
        access
            .authorize(directory, &actor, &self.organization, ID, Action::Issue)
            .map_err(LoanError::Access)?;
        if self.borrower.is_some() {
            return Err(LoanError::InvalidTransition);
        }
        self.borrower = Some(borrower);
        Ok(())
    }

    #[cfg(feature = "renewals")]
    pub fn renew<D: Directory<UserId = User, OrganizationId = Org>>(
        &mut self,
        access: &Access,
        directory: &D,
        actor: User,
    ) -> Result<(), LoanError<D::Error>> {
        access
            .authorize(directory, &actor, &self.organization, ID, Action::Renew)
            .map_err(LoanError::Access)?;
        if self.borrower.is_none() || self.renewed {
            return Err(LoanError::InvalidTransition);
        }
        self.renewed = true;
        Ok(())
    }
}
