use std::cell::OnceCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;

use cxx::UniquePtr;

use crate::raw::{IntoRawIter, MakeSafe};
use crate::util::cmp_versions;
use crate::{
    create_depends_map, Cache, DepType, Dependency, Package, PackageFile, PackageRecords, Provider,
    VersionFile,
};

/// Represents a single Version of a package.
pub struct Version<'a> {
    pub(crate) ptr: UniquePtr<VerIterator>,
    cache: &'a Cache,
    depends_map: OnceCell<HashMap<DepType, Vec<Dependency<'a>>>>,
}

// Import the raw VerIterator from the local bridge module
use raw::VerIterator;

impl std::ops::Deref for Version<'_> {
    type Target = UniquePtr<VerIterator>;

    fn deref(&self) -> &Self::Target {
        &self.ptr
    }
}

impl Clone for Version<'_> {
    fn clone(&self) -> Self {
        Self {
            ptr: unsafe { self.ptr.unique() },
            cache: self.cache,
            depends_map: self.depends_map.clone(),
        }
    }
}

impl<'a> Version<'a> {
    pub fn new(ptr: UniquePtr<VerIterator>, cache: &'a Cache) -> Version<'a> {
        Version {
            ptr,
            cache,
            depends_map: OnceCell::new(),
        }
    }

    pub fn provides(&self) -> impl Iterator<Item = Provider<'a>> {
        unsafe { self.ptr.provides() }
            .raw_iter()
            .map(|p| Provider::new(p, self.cache))
    }

    pub fn version_files(&self) -> impl Iterator<Item = VersionFile<'a>> {
        unsafe { self.ptr.version_files() }
            .raw_iter()
            .map(|v| VersionFile::new(v, self.cache))
    }

    pub fn package_files(&self) -> impl Iterator<Item = PackageFile<'a>> {
        self.version_files().map(|v| v.package_file())
    }

    pub fn parent(&self) -> Package<'a> {
        Package::new(self.cache, unsafe { self.parent_pkg() })
    }

    pub fn depends_map(&self) -> &HashMap<DepType, Vec<Dependency<'a>>> {
        self.depends_map
            .get_or_init(|| create_depends_map(self.cache, unsafe { self.depends().make_safe() }))
    }

    pub fn get_depends(&self, key: &DepType) -> Option<&Vec<Dependency<'a>>> {
        self.depends_map().get(key)
    }

    pub fn enhances(&self) -> Option<&Vec<Dependency<'a>>> {
        self.get_depends(&DepType::Enhances)
    }

    pub fn dependencies(&self) -> Option<Vec<&Dependency<'a>>> {
        let mut ret_vec: Vec<&Dependency> = Vec::new();

        for dep_type in [DepType::Depends, DepType::PreDepends] {
            if let Some(dep_list) = self.get_depends(&dep_type) {
                for dep in dep_list {
                    ret_vec.push(dep)
                }
            }
        }

        if ret_vec.is_empty() {
            return None;
        }
        Some(ret_vec)
    }

    pub fn recommends(&self) -> Option<&Vec<Dependency<'a>>> {
        self.get_depends(&DepType::Recommends)
    }

    pub fn suggests(&self) -> Option<&Vec<Dependency<'a>>> {
        self.get_depends(&DepType::Suggests)
    }

    fn desc_lookup(&self) -> Option<&PackageRecords> {
        let desc = unsafe { self.translated_desc().make_safe()? };
        Some(self.cache.records().desc_lookup(&desc))
    }

    pub fn description(&self) -> Option<String> {
        self.desc_lookup()?.long_desc()
    }

    pub fn summary(&self) -> Option<String> {
        self.desc_lookup()?.short_desc()
    }

    pub fn get_record<T: ToString + ?Sized>(&self, field: &T) -> Option<String> {
        self.version_files()
            .next()?
            .lookup()
            .get_field(field.to_string())
    }

    pub fn hash<T: ToString + ?Sized>(&self, hash_type: &T) -> Option<String> {
        self.version_files()
            .next()?
            .lookup()
            .hash_find(hash_type.to_string())
    }

    pub fn sha256(&self) -> Option<String> {
        self.hash("sha256")
    }

    pub fn sha512(&self) -> Option<String> {
        self.hash("sha512")
    }

    pub fn uris(&self) -> impl Iterator<Item = String> + 'a {
        self.version_files().filter_map(|v| {
            let pkg_file = v.package_file();
            if !pkg_file.is_downloadable() {
                return None;
            }
            Some(pkg_file.index_file().archive_uri(&v.lookup().filename()))
        })
    }

    pub fn set_candidate(&self) {
        self.cache.depcache().set_candidate_version(&self.ptr);
    }

    pub fn priority(&self) -> i32 {
        self.cache.priority(self)
    }
}

impl PartialEq for Version<'_> {
    fn eq(&self, other: &Self) -> bool {
        matches!(
            cmp_versions(self.version(), other.version()),
            Ordering::Equal
        )
    }
}

impl Eq for Version<'_> {}

impl Ord for Version<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        cmp_versions(self.version(), other.version())
    }
}

impl PartialOrd for Version<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.version())?;
        Ok(())
    }
}

impl fmt::Debug for Version<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let parent = self.parent();
        f.debug_struct("Version")
            .field("pkg", &parent.name())
            .field("arch", &self.arch())
            .field("version", &self.version())
            .field(
                "is_candidate",
                &parent.candidate().is_some_and(|cand| self == &cand),
            )
            .field("is_installed", &self.is_installed())
            .finish_non_exhaustive()
    }
}

#[cxx::bridge]
pub(crate) mod raw {
    impl CxxVector<VerIterator> {}
    unsafe extern "C++" {
        include!("aptx/apt-pkg-c/package.h");

        type VerIterator;
        type PkgIterator = crate::iterators::PkgIterator;
        type PrvIterator = crate::iterators::PrvIterator;
        type DepIterator = crate::iterators::DepIterator;
        type DescIterator = crate::iterators::DescIterator;
        type VerFileIterator = crate::iterators::VerFileIterator;

        pub fn version(self: &VerIterator) -> &str;
        pub fn arch(self: &VerIterator) -> &str;
        unsafe fn parent_pkg(self: &VerIterator) -> UniquePtr<PkgIterator>;
        pub fn section(self: &VerIterator) -> Result<&str>;
        pub fn priority_str(self: &VerIterator) -> Result<&str>;
        pub fn size(self: &VerIterator) -> u64;
        pub fn installed_size(self: &VerIterator) -> u64;
        pub fn multi_arch(self: &VerIterator) -> u8;
        pub fn multi_arch_type(self: &VerIterator) -> &str;
        #[cxx_name = "Downloadable"]
        pub fn is_downloadable(self: &VerIterator) -> bool;
        pub fn is_installed(self: &VerIterator) -> bool;
        pub fn source_name(self: &VerIterator) -> &str;
        pub fn source_version(self: &VerIterator) -> &str;
        unsafe fn provides(self: &VerIterator) -> UniquePtr<PrvIterator>;
        unsafe fn depends(self: &VerIterator) -> UniquePtr<DepIterator>;
        unsafe fn version_files(self: &VerIterator) -> UniquePtr<VerFileIterator>;
        unsafe fn translated_desc(self: &VerIterator) -> UniquePtr<DescIterator>;

        #[cxx_name = "Index"]
        pub fn index(self: &VerIterator) -> u64;
        unsafe fn unique(self: &VerIterator) -> UniquePtr<VerIterator>;
        pub fn raw_next(self: Pin<&mut VerIterator>);
        pub fn end(self: &VerIterator) -> bool;
    }
}
