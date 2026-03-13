use std::cell::OnceCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;

use cxx::UniquePtr;

use crate::raw::{IntoRawIter, MakeSafe};
use crate::{create_depends_map, util, Cache, DepType, Dependency, Provider, Version};

use raw::PkgIterator;

#[derive(Debug, Eq, PartialEq, Hash)]
pub enum PkgSelectedState {
    Unknown = 0,
    Install = 1,
    Hold = 2,
    DeInstall = 3,
    Purge = 4,
}

impl TryFrom<u8> for PkgSelectedState {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, u8> {
        match value {
            0 => Ok(PkgSelectedState::Unknown),
            1 => Ok(PkgSelectedState::Install),
            2 => Ok(PkgSelectedState::Hold),
            3 => Ok(PkgSelectedState::DeInstall),
            4 => Ok(PkgSelectedState::Purge),
            v => Err(v),
        }
    }
}

#[derive(Debug, Eq, PartialEq, Hash)]
pub enum PkgInstState {
    Ok = 0,
    ReInstReq = 1,
    HoldInst = 2,
    HoldReInstReq = 3,
}

impl TryFrom<u8> for PkgInstState {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, u8> {
        match value {
            0 => Ok(PkgInstState::Ok),
            1 => Ok(PkgInstState::ReInstReq),
            2 => Ok(PkgInstState::HoldInst),
            3 => Ok(PkgInstState::HoldReInstReq),
            v => Err(v),
        }
    }
}

#[derive(Debug, Eq, PartialEq, Hash)]
pub enum PkgCurrentState {
    NotInstalled = 0,
    UnPacked = 1,
    HalfConfigured = 2,
    UnInstalled = 3,
    HalfInstalled = 4,
    ConfigFiles = 5,
    Installed = 6,
    TriggersAwaited = 7,
    TriggersPending = 8,
}

impl TryFrom<u8> for PkgCurrentState {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, u8> {
        match value {
            0 => Ok(PkgCurrentState::NotInstalled),
            1 => Ok(PkgCurrentState::UnPacked),
            2 => Ok(PkgCurrentState::HalfConfigured),
            3 => Ok(PkgCurrentState::UnInstalled),
            4 => Ok(PkgCurrentState::HalfInstalled),
            5 => Ok(PkgCurrentState::ConfigFiles),
            6 => Ok(PkgCurrentState::Installed),
            7 => Ok(PkgCurrentState::TriggersAwaited),
            8 => Ok(PkgCurrentState::TriggersPending),
            v => Err(v),
        }
    }
}

#[derive(Debug)]
pub enum Marked {
    NewInstall,
    Install,
    ReInstall,
    Remove,
    Purge,
    Keep,
    Upgrade,
    Downgrade,
    Held,
    None,
}

/// A single unique libapt package.
pub struct Package<'a> {
    pub(crate) ptr: UniquePtr<PkgIterator>,
    pub(crate) cache: &'a Cache,
    rdepends_map: OnceCell<HashMap<DepType, Vec<Dependency<'a>>>>,
}

impl std::ops::Deref for Package<'_> {
    type Target = cxx::UniquePtr<crate::raw::PkgIterator>;

    fn deref(&self) -> &Self::Target {
        &self.ptr
    }
}

impl<'a> Package<'a> {
    pub fn new(cache: &'a Cache, ptr: UniquePtr<PkgIterator>) -> Package<'a> {
        Package {
            ptr,
            cache,
            rdepends_map: OnceCell::new(),
        }
    }

    pub fn rdepends(&self) -> &HashMap<DepType, Vec<Dependency<'a>>> {
        self.rdepends_map.get_or_init(|| {
            create_depends_map(self.cache, unsafe { self.ptr.rdepends().make_safe() })
        })
    }

    pub fn get_version(&self, version_str: &str) -> Option<Version<'a>> {
        for ver in unsafe { self.ptr.versions().raw_iter() } {
            if version_str == ver.version() {
                return Some(Version::new(ver, self.cache));
            }
        }
        None
    }

    pub fn is_installed(&self) -> bool {
        unsafe { !self.current_version().end() }
    }

    pub fn has_versions(&self) -> bool {
        unsafe { !self.ptr.versions().end() }
    }

    pub fn has_provides(&self) -> bool {
        unsafe { !self.ptr.provides().end() }
    }

    pub fn inst_state(&self) -> PkgInstState {
        PkgInstState::try_from(self.ptr.inst_state()).unwrap_or(PkgInstState::Ok)
    }

    pub fn selected_state(&self) -> PkgSelectedState {
        PkgSelectedState::try_from(self.ptr.selected_state()).unwrap_or(PkgSelectedState::Unknown)
    }

    pub fn current_state(&self) -> PkgCurrentState {
        PkgCurrentState::try_from(self.ptr.current_state()).unwrap_or(PkgCurrentState::NotInstalled)
    }

    pub fn installed(&self) -> Option<Version<'a>> {
        Some(Version::new(
            unsafe { self.current_version().make_safe() }?,
            self.cache,
        ))
    }

    pub fn candidate(&self) -> Option<Version<'a>> {
        Some(Version::new(
            unsafe {
                self.cache
                    .depcache()
                    .candidate_version(&self.ptr)
                    .make_safe()?
            },
            self.cache,
        ))
    }

    pub fn install_version(&self) -> Option<Version<'a>> {
        Some(Version::new(
            unsafe {
                self.cache
                    .depcache()
                    .install_version(&self.ptr)
                    .make_safe()?
            },
            self.cache,
        ))
    }

    pub fn versions(&self) -> impl Iterator<Item = Version<'a>> {
        unsafe { self.ptr.versions() }
            .raw_iter()
            .map(|ver| Version::new(ver, self.cache))
    }

    pub fn provides(&self) -> impl Iterator<Item = Provider<'a>> {
        unsafe { self.ptr.provides() }
            .raw_iter()
            .map(|p| Provider::new(p, self.cache))
    }

    pub fn is_upgradable(&self) -> bool {
        self.is_installed() && self.cache.depcache().is_upgradable(&self.ptr)
    }

    pub fn is_auto_installed(&self) -> bool {
        self.cache.depcache().is_auto_installed(&self.ptr)
    }

    pub fn is_auto_removable(&self) -> bool {
        (self.is_installed() || self.marked_install())
            && self.cache.depcache().is_garbage(&self.ptr)
    }

    pub fn marked(&self) -> Marked {
        if self.marked_held() {
            return Marked::Held;
        }
        if self.marked_keep() {
            return Marked::Keep;
        }
        if self.marked_reinstall() {
            return Marked::ReInstall;
        }
        if self.marked_upgrade() && self.is_installed() {
            return Marked::Upgrade;
        }
        if self.marked_new_install() {
            return Marked::NewInstall;
        }
        if self.marked_downgrade() {
            return Marked::Downgrade;
        }
        if self.marked_install() {
            return Marked::Install;
        }
        if self.marked_purge() {
            return Marked::Purge;
        }
        if self.marked_delete() {
            return Marked::Remove;
        }
        Marked::None
    }

    pub fn is_now_broken(&self) -> bool {
        self.cache.depcache().is_now_broken(&self.ptr)
    }

    pub fn is_inst_broken(&self) -> bool {
        self.cache.depcache().is_inst_broken(&self.ptr)
    }

    pub fn marked_new_install(&self) -> bool {
        self.cache.depcache().marked_new_install(&self.ptr)
    }

    pub fn marked_install(&self) -> bool {
        self.cache.depcache().marked_install(&self.ptr)
    }

    pub fn marked_upgrade(&self) -> bool {
        self.cache.depcache().marked_upgrade(&self.ptr)
    }

    pub fn marked_purge(&self) -> bool {
        self.cache.depcache().marked_purge(&self.ptr)
    }

    pub fn marked_delete(&self) -> bool {
        self.cache.depcache().marked_delete(&self.ptr)
    }

    pub fn marked_held(&self) -> bool {
        self.cache.depcache().marked_held(&self.ptr)
    }

    pub fn marked_keep(&self) -> bool {
        self.cache.depcache().marked_keep(&self.ptr)
    }

    pub fn marked_downgrade(&self) -> bool {
        self.cache.depcache().marked_downgrade(&self.ptr)
    }

    pub fn marked_reinstall(&self) -> bool {
        self.cache.depcache().marked_reinstall(&self.ptr)
    }

    pub fn mark_auto(&self, mark_auto: bool) -> bool {
        self.cache.depcache().mark_auto(&self.ptr, mark_auto);
        true
    }

    pub fn mark_keep(&self) -> bool {
        self.cache.depcache().mark_keep(&self.ptr)
    }

    pub fn mark_delete(&self, purge: bool) -> bool {
        self.cache.depcache().mark_delete(&self.ptr, purge)
    }

    pub fn mark_install(&self, auto_inst: bool, from_user: bool) -> bool {
        self.cache
            .depcache()
            .mark_install(&self.ptr, auto_inst, from_user)
    }

    pub fn mark_reinstall(&self, reinstall: bool) -> bool {
        self.cache.depcache().mark_reinstall(&self.ptr, reinstall);
        true
    }

    pub fn protect(&self) {
        self.cache.resolver().protect(&self.ptr)
    }

    pub fn changelog_uri(&self) -> Option<String> {
        let cand = self.candidate()?;

        let src_pkg = cand.source_name();
        let mut src_ver = cand.source_version().to_string();
        let mut section = cand.section().ok()?.to_string();

        if let Ok(src_records) = self.cache.source_records() {
            while let Some(record) = src_records.lookup(src_pkg.to_string(), false) {
                let record_version = record.version();

                match util::cmp_versions(&record_version, &src_ver) {
                    Ordering::Equal | Ordering::Greater => {
                        src_ver = record_version;
                        section = record.section();
                        break;
                    }
                    _ => {}
                }
            }
        }

        let base_url = match cand.package_files().next()?.origin()? {
            "Ubuntu" => "http://changelogs.ubuntu.com/changelogs/pool",
            "Debian" => "http://packages.debian.org/changelogs/pool",
            _ => return None,
        };

        let prefix = if src_pkg.starts_with("lib") {
            format!("lib{}", src_pkg.chars().nth(3)?)
        } else {
            src_pkg.chars().next()?.to_string()
        };

        Some(format!(
            "{base_url}/{}/{prefix}/{src_pkg}/{src_pkg}_{}/changelog",
            if section.contains('/') {
                section.split('/').nth(0)?
            } else {
                "main"
            },
            if let Some(split) = src_ver.split_once(':') {
                split.1
            } else {
                &src_ver
            }
        ))
    }
}

impl Clone for Package<'_> {
    fn clone(&self) -> Self {
        Self {
            ptr: unsafe { self.ptr.unique() },
            cache: self.cache,
            rdepends_map: self.rdepends_map.clone(),
        }
    }
}

impl fmt::Display for Package<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.name())?;
        Ok(())
    }
}

impl fmt::Debug for Package<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let versions: Vec<Version> = self.versions().collect();
        f.debug_struct("Package")
            .field("name", &self.name())
            .field("arch", &self.arch())
            .field("virtual", &versions.is_empty())
            .field("versions", &versions)
            .finish_non_exhaustive()
    }
}

#[cxx::bridge]
pub(crate) mod raw {
    unsafe extern "C++" {
        include!("aptx/apt-pkg-c/package.h");

        type PkgIterator;
        type VerIterator = crate::iterators::VerIterator;
        type PrvIterator = crate::iterators::PrvIterator;
        type DepIterator = crate::iterators::DepIterator;

        pub fn name(self: &PkgIterator) -> &str;
        pub fn arch(self: &PkgIterator) -> &str;
        pub fn fullname(self: &PkgIterator, pretty: bool) -> String;
        pub fn current_state(self: &PkgIterator) -> u8;
        pub fn inst_state(self: &PkgIterator) -> u8;
        pub fn selected_state(self: &PkgIterator) -> u8;
        pub fn is_essential(self: &PkgIterator) -> bool;
        unsafe fn current_version(self: &PkgIterator) -> UniquePtr<VerIterator>;
        unsafe fn versions(self: &PkgIterator) -> UniquePtr<VerIterator>;
        unsafe fn provides(self: &PkgIterator) -> UniquePtr<PrvIterator>;
        unsafe fn rdepends(self: &PkgIterator) -> UniquePtr<DepIterator>;

        #[cxx_name = "Index"]
        pub fn index(self: &PkgIterator) -> u64;
        unsafe fn unique(self: &PkgIterator) -> UniquePtr<PkgIterator>;
        pub fn raw_next(self: Pin<&mut PkgIterator>);
        pub fn end(self: &PkgIterator) -> bool;
    }
}
