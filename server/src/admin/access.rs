//! Who may do what. Every route asks here.
use super::error::Error;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// In rising order: each role can do everything the one before can.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Role { Viewer, Editor, Owner }

#[derive(Clone, Copy, Debug)]
pub enum Permission { ReadApp, ChangeApp, CreateApp, ManageTeam }

impl Role {
    pub fn can(self, permission: Permission) -> bool {
        match permission {
            Permission::ReadApp => true,
            Permission::ChangeApp => self >= Role::Editor,
            Permission::CreateApp | Permission::ManageTeam => self == Role::Owner,
        }
    }
}

/// The person who sent this request, as the database knows them now.
#[derive(Clone, Debug, Serialize)]
pub struct Member {
    pub id: i32,
    pub name: String,
    pub email: String,
    /// For all apps, also later ones. None: only the apps below.
    pub role: Option<Role>,
    pub apps: BTreeMap<i32, Role>,
    /// Until then nothing else is possible.
    pub must_change_password: bool,
}

impl Member {
    /// The higher of the general role and the role for this app.
    pub fn role_in(&self, app: i32) -> Option<Role> { self.role.max(self.apps.get(&app).copied()) }

    pub fn require(&self, permission: Permission) -> Result<(), Error> {
        if self.role.is_some_and(|r| r.can(permission)) { Ok(()) } else { Err(Error::Forbidden) }
    }

    /// An app that somebody may not see looks like one that does not exist.
    pub fn require_in(&self, permission: Permission, app: i32) -> Result<(), Error> {
        match self.role_in(app) {
            None => Err(Error::NotFound),
            Some(role) if role.can(permission) => Ok(()),
            Some(_) => Err(Error::Forbidden),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Permission::*, Role::*, *};

    #[test]
    fn what_each_role_can_do() {
        let table = [(Viewer, [true, false, false, false]), (Editor, [true, true, false, false]), (Owner, [true; 4])];
        for (role, expected) in table { assert_eq!([ReadApp, ChangeApp, CreateApp, ManageTeam].map(|p| role.can(p)), expected, "{role:?}"); }
    }

    #[test]
    fn the_higher_role_counts_and_other_apps_stay_hidden() {
        let member = |role, apps: &[(i32, Role)]| Member { id: 1, name: String::new(), email: String::new(), role, apps: apps.iter().copied().collect(), must_change_password: false };
        let one_app = member(None, &[(1, Editor)]);
        assert!(one_app.require_in(ChangeApp, 1).is_ok());
        assert!(matches!(one_app.require_in(ReadApp, 2), Err(Error::NotFound)));
        assert!(matches!(one_app.require(ReadApp), Err(Error::Forbidden)));
        let mixed = member(Some(Viewer), &[(1, Editor)]);
        assert!(mixed.require_in(ChangeApp, 1).is_ok());
        assert!(matches!(mixed.require_in(ChangeApp, 2), Err(Error::Forbidden)));
        assert_eq!(member(Some(Editor), &[(1, Viewer)]).role_in(1), Some(Editor));
    }
}
