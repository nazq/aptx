#![allow(dead_code)]
#![allow(clippy::missing_safety_doc)]

pub mod acquire;
pub mod cache;
pub mod config;
pub mod depcache;
pub mod error;
pub mod iterators;
pub mod pkgmanager;
pub mod progress;
pub mod records;
pub mod tagfile;
pub mod util;

// Re-exports for convenience
pub use cache::{Cache, DownloadUri};
pub use config::{Config, ConfigTree};
pub use depcache::DepCache;
pub use error::{AptError, AptErrors};
pub use iterators::dependency::{create_depends_map, BaseDep, DepFlags, DepType, Dependency};
pub use iterators::files::{PackageFile, VersionFile};
pub use iterators::package::{Marked, Package, PkgCurrentState, PkgInstState, PkgSelectedState};
pub use iterators::provider::Provider;
pub use iterators::version::Version;
pub use progress::{
    AcquireProgress, AptInstallProgress, DynAcquireProgress, DynInstallProgress,
    DynOperationProgress, InstallProgress, OperationProgress,
};
pub use records::{PackageRecords, RecordField, SourceRecords};
pub use tagfile::{parse_tagfile, TagSection};
pub use util::{
    apt_is_locked, apt_lock, apt_lock_inner, apt_unlock, apt_unlock_inner, cmp_versions,
    get_apt_progress_string, time_str, unit_str, DiskSpace, NumSys,
};

/// Trait extension for UniquePtr iterators that may be null/end — converts to Option.
pub(crate) trait MakeSafe {
    fn make_safe(self) -> Option<Self>
    where
        Self: Sized;
}

macro_rules! impl_make_safe {
    ($type:ty) => {
        impl MakeSafe for cxx::UniquePtr<$type> {
            fn make_safe(self) -> Option<Self> {
                if self.as_ref().map_or(true, |p| p.end()) {
                    None
                } else {
                    Some(self)
                }
            }
        }
    };
}

/// Creates a named raw iterator struct wrapping a UniquePtr and iterating via
/// end()/raw_next()/unique().
macro_rules! raw_iter_impl {
    ($name:ident, $type:ty) => {
        pub(crate) struct $name {
            first: bool,
            ptr: cxx::UniquePtr<$type>,
        }

        impl $name {
            pub fn new(ptr: cxx::UniquePtr<$type>) -> Self {
                Self { first: true, ptr }
            }
        }

        impl Iterator for $name {
            type Item = cxx::UniquePtr<$type>;

            fn next(&mut self) -> Option<Self::Item> {
                let inner = self.ptr.as_ref()?;

                if inner.end() {
                    return None;
                }

                if !self.first {
                    self.ptr.pin_mut().raw_next();
                    let inner = self.ptr.as_ref()?;
                    if inner.end() {
                        return None;
                    }
                }
                self.first = false;

                Some(unsafe { self.ptr.as_ref().unwrap().unique() })
            }
        }
    };
}

// Concrete iterator types
raw_iter_impl!(RawPkgIter, iterators::PkgIterator);
raw_iter_impl!(RawVerIter, iterators::VerIterator);
raw_iter_impl!(RawDepIter, iterators::DepIterator);
raw_iter_impl!(RawPrvIter, iterators::PrvIterator);
raw_iter_impl!(RawVerFileIter, iterators::VerFileIterator);
raw_iter_impl!(RawPkgFileIter, iterators::PkgFileIterator);
raw_iter_impl!(RawDescIter, iterators::DescIterator);

// Make safe for all iterator types
impl_make_safe!(iterators::VerIterator);
impl_make_safe!(iterators::PkgIterator);
impl_make_safe!(iterators::DepIterator);
impl_make_safe!(iterators::PrvIterator);
impl_make_safe!(iterators::VerFileIterator);
impl_make_safe!(iterators::PkgFileIterator);
impl_make_safe!(iterators::DescIterator);

/// Convenience trait to convert a UniquePtr into a RawIter.
pub(crate) trait IntoRawIter {
    type Iter: Iterator;
    fn raw_iter(self) -> Self::Iter;
}

macro_rules! impl_into_raw_iter {
    ($type:ty, $iter:ty) => {
        impl IntoRawIter for cxx::UniquePtr<$type> {
            type Iter = $iter;
            fn raw_iter(self) -> Self::Iter {
                <$iter>::new(self)
            }
        }
    };
}

impl_into_raw_iter!(iterators::PkgIterator, RawPkgIter);
impl_into_raw_iter!(iterators::VerIterator, RawVerIter);
impl_into_raw_iter!(iterators::DepIterator, RawDepIter);
impl_into_raw_iter!(iterators::PrvIterator, RawPrvIter);
impl_into_raw_iter!(iterators::VerFileIterator, RawVerFileIter);
impl_into_raw_iter!(iterators::PkgFileIterator, RawPkgFileIter);
impl_into_raw_iter!(iterators::DescIterator, RawDescIter);

/// Module for re-exporting raw FFI types used across the crate.
#[allow(unused_imports)]
pub(crate) mod raw {
    pub(crate) use super::{IntoRawIter, MakeSafe};

    pub use crate::acquire::raw::{acquire_status, AcqTextStatus, ItemDesc, ItemState, PkgAcquire};
    pub use crate::cache::raw::PkgCacheFile;
    pub use crate::depcache::raw::PkgDepCache;
    pub use crate::iterators::{
        DepIterator, DescIterator, PkgFileIterator, PkgIterator, PrvIterator, VerFileIterator,
        VerIterator,
    };
    pub use crate::records::raw::IndexFile;
}
