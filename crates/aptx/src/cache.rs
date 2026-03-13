use std::cell::OnceCell;

use cxx::UniquePtr;

use crate::config::init_config_system;
use crate::depcache::DepCache;
use crate::error::AptErrors;
use crate::iterators::package::Package;
use crate::pkgmanager::raw::{create_problem_resolver, ProblemResolver};
use crate::progress::{AcquireProgress, InstallProgress, OperationProgress};
use crate::raw::IntoRawIter;
use crate::records::{PackageRecords, SourceRecords};
use raw::PkgCacheFile;

/// The main entry point for interacting with libapt-pkg.
///
/// `Cache` wraps `pkgCacheFile` and provides read-only access to package
/// metadata, versions, dependencies, and records. Mutation operations
/// (`update`, `commit`) take `&mut self` to prevent aliased access.
pub struct Cache {
    ptr: UniquePtr<PkgCacheFile>,
    depcache: OnceCell<DepCache>,
    records: OnceCell<PackageRecords>,
    resolver: OnceCell<UniquePtr<ProblemResolver>>,
}

// SAFETY: Cache is Send but NOT Sync. Moving a Cache to another thread
// (e.g., spawn_blocking) is safe because only one thread owns it at a time.
// Cache is automatically !Sync because it contains RefCell (in PackageRecords),
// so Arc<Cache> won't compile — concurrent access is prevented at compile time.
// Do NOT add `unsafe impl Sync for Cache` — libapt-pkg is not thread-safe.
unsafe impl Send for Cache {}

impl Cache {
    /// Create a new Cache with no volatile files.
    pub fn new() -> Result<Cache, AptErrors> {
        Self::with_volatile(&[])
    }

    /// Create a new Cache, adding the given `.deb` files as volatile entries.
    pub fn with_volatile(volatile_files: &[&str]) -> Result<Cache, AptErrors> {
        init_config_system();
        let ptr = unsafe { raw::create_cache(volatile_files) };
        if crate::error::pending_error() {
            return Err(AptErrors::new());
        }
        Ok(Cache {
            ptr,
            depcache: OnceCell::new(),
            records: OnceCell::new(),
            resolver: OnceCell::new(),
        })
    }

    /// Look up a package by name.
    pub fn get<T: AsRef<str>>(&self, name: T) -> Option<Package<'_>> {
        let ptr = self.ptr.find_pkg(name.as_ref());
        if ptr.end() {
            return None;
        }
        Some(Package::new(self, ptr))
    }

    /// Iterate over all packages in the cache.
    pub fn packages(&self) -> impl Iterator<Item = Package<'_>> {
        unsafe { self.ptr.begin() }
            .raw_iter()
            .map(|p| Package::new(self, p))
    }

    /// Get the depcache (lazily initialized).
    pub(crate) fn depcache(&self) -> &DepCache {
        self.depcache
            .get_or_init(|| DepCache::new(unsafe { self.ptr.create_depcache() }))
    }

    /// Get the package records (lazily initialized).
    pub(crate) fn records(&self) -> &PackageRecords {
        self.records
            .get_or_init(|| PackageRecords::new(unsafe { self.ptr.create_records() }))
    }

    /// Get the problem resolver (lazily initialized).
    pub(crate) fn resolver(&self) -> &ProblemResolver {
        self.resolver
            .get_or_init(|| unsafe { create_problem_resolver(&self.depcache().ptr) })
    }

    /// Get the source records.
    pub fn source_records(&self) -> Result<SourceRecords, AptErrors> {
        let ptr = unsafe { self.ptr.source_records() };
        if crate::error::pending_error() {
            return Err(AptErrors::new());
        }
        Ok(SourceRecords::new(ptr))
    }

    /// Find the index file for a given package file.
    pub(crate) unsafe fn find_index(
        &self,
        pkg_file: &crate::PackageFile<'_>,
    ) -> UniquePtr<crate::records::raw::IndexFile> {
        self.ptr.find_index(&pkg_file.ptr)
    }

    /// The priority of a version as shown in `apt policy`.
    pub fn priority(&self, ver: &crate::Version<'_>) -> i32 {
        self.ptr.priority(&ver.ptr)
    }

    // --- Mutation operations take &mut self ---

    /// Update the package lists (equivalent to `apt update`).
    pub fn update(&mut self, progress: &mut AcquireProgress<'_>) -> Result<(), AptErrors> {
        self.ptr.update(progress.mut_status());
        if crate::error::pending_error() {
            return Err(AptErrors::new());
        }
        // Reset cached state since the cache has changed
        self.depcache.take();
        self.records.take();
        self.resolver.take();
        Ok(())
    }

    /// Perform a full upgrade (equivalent to `apt full-upgrade`).
    pub fn upgrade(&mut self, progress: &mut OperationProgress<'_>) -> Result<(), AptErrors> {
        // upgrade_mode 1 = full upgrade
        Ok(self.depcache().ptr.upgrade(progress.pin().as_mut(), 1)?)
    }

    /// Perform a safe upgrade (equivalent to `apt upgrade`).
    pub fn safe_upgrade(&mut self, progress: &mut OperationProgress<'_>) -> Result<(), AptErrors> {
        // upgrade_mode 0 = safe upgrade
        Ok(self.depcache().ptr.upgrade(progress.pin().as_mut(), 0)?)
    }

    /// Resolve dependencies using the problem resolver.
    pub fn resolve(
        &self,
        fix_broken: bool,
        progress: &mut OperationProgress<'_>,
    ) -> Result<(), AptErrors> {
        Ok(self
            .resolver()
            .resolve(fix_broken, progress.pin().as_mut())?)
    }

    /// Fix broken packages.
    pub fn fix_broken(&self) -> bool {
        self.depcache().ptr.fix_broken()
    }

    /// Clear any marked changes in the depcache.
    pub fn clear_marked(&self) -> Result<(), AptErrors> {
        self.depcache().clear_marked()
    }

    /// Get the number of packages marked for install.
    pub fn install_count(&self) -> u32 {
        self.depcache().ptr.install_count()
    }

    /// Get the number of packages marked for removal.
    pub fn delete_count(&self) -> u32 {
        self.depcache().ptr.delete_count()
    }

    /// Get the number of packages marked keep.
    pub fn keep_count(&self) -> u32 {
        self.depcache().ptr.keep_count()
    }

    /// Get the number of broken packages.
    pub fn broken_count(&self) -> u32 {
        self.depcache().ptr.broken_count()
    }

    /// Get the total download size in bytes.
    pub fn download_size(&self) -> u64 {
        self.depcache().ptr.download_size()
    }

    /// Get the disk space change.
    pub fn disk_size(&self) -> crate::util::DiskSpace {
        self.depcache().disk_size()
    }

    /// Commit the marked changes (download + install).
    pub fn commit(
        &mut self,
        acq_progress: &mut AcquireProgress<'_>,
        inst_progress: InstallProgress<'_>,
    ) -> Result<(), AptErrors> {
        use crate::pkgmanager::raw::create_pkgmanager;

        let pkgmanager = unsafe { create_pkgmanager(&self.depcache().ptr) };

        // Get archives
        pkgmanager.get_archives(&self.ptr, &self.records().ptr, acq_progress.mut_status())?;

        // Install
        Self::do_install(&pkgmanager, inst_progress)?;

        // Reset cached state
        self.depcache.take();
        self.records.take();
        self.resolver.take();
        Ok(())
    }

    /// Extract the list of files that need to be downloaded.
    ///
    /// Populates apt's acquire queue without actually downloading.
    /// Returns (uri, dest_path, size, sha256) for each pending item.
    pub fn get_download_uris(&self) -> Result<Vec<DownloadUri>, AptErrors> {
        use crate::pkgmanager::raw::create_pkgmanager;

        let pkgmanager = unsafe { create_pkgmanager(&self.depcache().ptr) };
        let items = pkgmanager
            .get_archives_uris(&self.ptr, &self.records().ptr)
            .map_err(|e| AptErrors::from(e.to_string()))?;

        let mut jobs = Vec::with_capacity(items.len());
        for item in items.iter() {
            let sha = item.sha256().to_str().unwrap_or_default();
            jobs.push(DownloadUri {
                uri: item.uri().to_str().unwrap_or_default().to_string(),
                dest: std::path::PathBuf::from(item.dest().to_str().unwrap_or_default()),
                size: item.size(),
                sha256: if sha.is_empty() {
                    None
                } else {
                    Some(sha.to_string())
                },
            });
        }

        Ok(jobs)
    }

    /// Install already-downloaded packages (skip the download phase).
    ///
    /// Call `get_download_uris()` first, download the files yourself,
    /// then call this to run dpkg.
    pub fn install_only(&mut self, inst_progress: InstallProgress<'_>) -> Result<(), AptErrors> {
        use crate::pkgmanager::raw::create_pkgmanager;

        let pkgmanager = unsafe { create_pkgmanager(&self.depcache().ptr) };

        // Set up dpkg ordering — GetArchives must run on the same pkgmanager
        // that calls DoInstall. We use get_archives() with a quiet progress;
        // the files are already in /var/cache/apt/archives/ so acquire.Run()
        // detects them as complete and downloads nothing.
        let mut acq_progress = AcquireProgress::quiet();
        pkgmanager.get_archives(&self.ptr, &self.records().ptr, acq_progress.mut_status())?;

        Self::do_install(&pkgmanager, inst_progress)?;

        // Reset cached state
        self.depcache.take();
        self.records.take();
        self.resolver.take();
        Ok(())
    }

    fn do_install(
        pkgmanager: &cxx::UniquePtr<crate::pkgmanager::raw::PackageManager>,
        inst_progress: InstallProgress<'_>,
    ) -> Result<(), AptErrors> {
        // Ensure Ctrl+C works during dpkg — libapt-pkg may have set SIG_IGN.
        unsafe {
            libc::signal(libc::SIGINT, libc::SIG_DFL);
        }
        let result = match inst_progress {
            InstallProgress::Fancy(mut fancy) => pkgmanager.do_install(fancy.pin().as_mut()),
            InstallProgress::Fd(fd) => pkgmanager.do_install_fd(fd),
        };

        use crate::pkgmanager::raw::OrderResult;
        match result {
            OrderResult::Completed => Ok(()),
            OrderResult::Failed | OrderResult::Incomplete => {
                if crate::error::pending_error() {
                    Err(AptErrors::new())
                } else {
                    Err(AptErrors::from("Package installation failed".to_string()))
                }
            }
            _ => Err(AptErrors::from("Unknown order result".to_string())),
        }
    }
}

/// A pending download extracted from apt's acquire queue.
#[derive(Debug, Clone)]
pub struct DownloadUri {
    pub uri: String,
    pub dest: std::path::PathBuf,
    pub size: u64,
    pub sha256: Option<String>,
}

#[cxx::bridge]
pub(crate) mod raw {
    unsafe extern "C++" {
        include!("aptx/apt-pkg-c/cache.h");

        type PkgCacheFile;
        type PkgIterator = crate::iterators::PkgIterator;
        type VerIterator = crate::iterators::VerIterator;
        type PkgFileIterator = crate::iterators::PkgFileIterator;
        type PkgDepCache = crate::depcache::raw::PkgDepCache;
        type PkgRecords = crate::records::raw::PkgRecords;
        type SourceRecords = crate::records::raw::SourceRecords;
        type IndexFile = crate::records::raw::IndexFile;
        type AcqTextStatus = crate::acquire::raw::AcqTextStatus;

        unsafe fn create_cache(volatile_files: &[&str]) -> UniquePtr<PkgCacheFile>;

        pub fn find_pkg(self: &PkgCacheFile, name: &str) -> UniquePtr<PkgIterator>;
        unsafe fn begin(self: &PkgCacheFile) -> UniquePtr<PkgIterator>;
        pub fn priority(self: &PkgCacheFile, ver: &VerIterator) -> i32;
        pub fn update(self: &PkgCacheFile, progress: Pin<&mut AcqTextStatus>);
        unsafe fn create_depcache(self: &PkgCacheFile) -> UniquePtr<PkgDepCache>;
        unsafe fn create_records(self: &PkgCacheFile) -> UniquePtr<PkgRecords>;
        unsafe fn source_records(self: &PkgCacheFile) -> UniquePtr<SourceRecords>;
        unsafe fn find_index(self: &PkgCacheFile, file: &PkgFileIterator) -> UniquePtr<IndexFile>;
    }
}
