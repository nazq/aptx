use std::cell::OnceCell;

use cxx::UniquePtr;

use crate::raw::{IndexFile, PkgFileIterator, VerFileIterator};
use crate::{Cache, PackageRecords};

pub struct VersionFile<'a> {
    pub(crate) ptr: UniquePtr<VerFileIterator>,
    cache: &'a Cache,
}

impl<'a> VersionFile<'a> {
    pub fn new(ptr: UniquePtr<VerFileIterator>, cache: &'a Cache) -> VersionFile<'a> {
        VersionFile { ptr, cache }
    }

    pub fn lookup(&self) -> &PackageRecords {
        self.cache.records().ver_lookup(&self.ptr)
    }

    pub fn package_file(&self) -> PackageFile<'a> {
        PackageFile::new(unsafe { self.ptr.package_file() }, self.cache)
    }
}

pub struct PackageFile<'a> {
    pub(crate) ptr: UniquePtr<PkgFileIterator>,
    cache: &'a Cache,
    index: OnceCell<UniquePtr<IndexFile>>,
}

impl<'a> PackageFile<'a> {
    pub fn new(ptr: UniquePtr<PkgFileIterator>, cache: &'a Cache) -> PackageFile<'a> {
        PackageFile {
            ptr,
            cache,
            index: OnceCell::new(),
        }
    }

    pub fn index_file(&self) -> &IndexFile {
        self.index
            .get_or_init(|| unsafe { self.cache.find_index(self) })
    }

    pub fn filename(&self) -> Option<&str> {
        self.ptr.filename().ok()
    }

    pub fn archive(&self) -> Option<&str> {
        self.ptr.archive().ok()
    }

    pub fn origin(&self) -> Option<&str> {
        self.ptr.origin().ok()
    }

    pub fn codename(&self) -> Option<&str> {
        self.ptr.codename().ok()
    }

    pub fn label(&self) -> Option<&str> {
        self.ptr.label().ok()
    }

    pub fn site(&self) -> Option<&str> {
        self.ptr.site().ok()
    }

    pub fn component(&self) -> Option<&str> {
        self.ptr.component().ok()
    }

    pub fn arch(&self) -> Option<&str> {
        self.ptr.arch().ok()
    }

    pub fn index_type(&self) -> Option<&str> {
        self.ptr.index_type().ok()
    }

    pub fn is_downloadable(&self) -> bool {
        self.ptr.is_downloadable()
    }
}

impl PartialEq for PackageFile<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.ptr.index() == other.ptr.index()
    }
}

impl Eq for PackageFile<'_> {}

impl std::hash::Hash for PackageFile<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.ptr.index().hash(state);
    }
}

#[cxx::bridge]
pub(crate) mod raw {
    unsafe extern "C++" {
        include!("aptx/apt-pkg-c/package.h");

        type VerFileIterator;
        type DescIterator;
        type PkgFileIterator;

        pub fn filename(self: &PkgFileIterator) -> Result<&str>;
        pub fn archive(self: &PkgFileIterator) -> Result<&str>;
        pub fn origin(self: &PkgFileIterator) -> Result<&str>;
        pub fn codename(self: &PkgFileIterator) -> Result<&str>;
        pub fn label(self: &PkgFileIterator) -> Result<&str>;
        pub fn site(self: &PkgFileIterator) -> Result<&str>;
        pub fn component(self: &PkgFileIterator) -> Result<&str>;
        pub fn arch(self: &PkgFileIterator) -> Result<&str>;
        pub fn index_type(self: &PkgFileIterator) -> Result<&str>;
        pub fn is_downloadable(self: &PkgFileIterator) -> bool;

        #[cxx_name = "Index"]
        pub fn index(self: &PkgFileIterator) -> u64;
        unsafe fn unique(self: &PkgFileIterator) -> UniquePtr<PkgFileIterator>;
        pub fn raw_next(self: Pin<&mut PkgFileIterator>);
        pub fn end(self: &PkgFileIterator) -> bool;

        unsafe fn package_file(self: &VerFileIterator) -> UniquePtr<PkgFileIterator>;
        #[cxx_name = "Index"]
        pub fn index(self: &VerFileIterator) -> u64;
        unsafe fn unique(self: &VerFileIterator) -> UniquePtr<VerFileIterator>;
        pub fn raw_next(self: Pin<&mut VerFileIterator>);
        pub fn end(self: &VerFileIterator) -> bool;

        #[cxx_name = "Index"]
        pub fn index(self: &DescIterator) -> u64;
        unsafe fn unique(self: &DescIterator) -> UniquePtr<DescIterator>;
        pub fn raw_next(self: Pin<&mut DescIterator>);
        pub fn end(self: &DescIterator) -> bool;
    }
}
