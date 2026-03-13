use cxx::UniquePtr;

use crate::raw::PrvIterator;
use crate::{Cache, Package, Version};

pub struct Provider<'a> {
    pub(crate) ptr: UniquePtr<PrvIterator>,
    cache: &'a Cache,
}

impl<'a> Provider<'a> {
    pub fn new(ptr: UniquePtr<PrvIterator>, cache: &'a Cache) -> Provider<'a> {
        Provider { ptr, cache }
    }

    pub fn name(&self) -> &str {
        self.ptr.name()
    }

    pub fn version_str(&self) -> Option<&str> {
        self.ptr.version_str().ok()
    }

    pub fn target_package(&self) -> Package<'a> {
        Package::new(self.cache, unsafe { self.ptr.target_pkg() })
    }

    pub fn target_version(&self) -> Version<'a> {
        Version::new(unsafe { self.ptr.target_ver() }, self.cache)
    }
}

impl std::fmt::Display for Provider<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if let Some(ver) = self.version_str() {
            write!(f, "{} (= {ver})", self.name())
        } else {
            write!(f, "{}", self.name())
        }
    }
}

impl std::fmt::Debug for Provider<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Provider")
            .field("name", &self.name())
            .field("version", &self.version_str())
            .finish()
    }
}

#[cxx::bridge]
pub(crate) mod raw {
    unsafe extern "C++" {
        include!("aptx/apt-pkg-c/package.h");

        type PrvIterator;
        type PkgIterator = crate::iterators::PkgIterator;
        type VerIterator = crate::iterators::VerIterator;

        pub fn name(self: &PrvIterator) -> &str;
        pub fn version_str(self: &PrvIterator) -> Result<&str>;
        unsafe fn target_pkg(self: &PrvIterator) -> UniquePtr<PkgIterator>;
        unsafe fn target_ver(self: &PrvIterator) -> UniquePtr<VerIterator>;

        #[cxx_name = "Index"]
        pub fn index(self: &PrvIterator) -> u64;
        unsafe fn unique(self: &PrvIterator) -> UniquePtr<PrvIterator>;
        pub fn raw_next(self: Pin<&mut PrvIterator>);
        pub fn end(self: &PrvIterator) -> bool;
    }
}
