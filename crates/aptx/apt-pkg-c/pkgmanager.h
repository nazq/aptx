#pragma once
#include <apt-pkg/acquire.h>
#include <apt-pkg/algorithms.h>
#include <apt-pkg/cachefile.h>
#include <apt-pkg/install-progress.h>
#include <apt-pkg/packagemanager.h>
#include <apt-pkg/pkgsystem.h>
#include <apt-pkg/sourcelist.h>
#include <memory>

#include "cache.h"
#include "aptx/src/progress.rs"

using OrderResult = pkgPackageManager::OrderResult;

/// A download item extracted from apt's acquire queue.
struct DownloadItem {
	std::string uri_;
	std::string dest_;
	u64 size_;
	std::string sha256_;

	std::string const& uri() const { return uri_; }
	std::string const& dest() const { return dest_; }
	u64 size() const { return size_; }
	std::string const& sha256() const { return sha256_; }

	DownloadItem(std::string uri, std::string dest, u64 size, std::string sha256)
		: uri_(std::move(uri)), dest_(std::move(dest)), size_(size), sha256_(std::move(sha256)) {};
};

struct PackageManager {
	pkgPackageManager mutable* pkgmanager;

	void get_archives(
		const PkgCacheFile& cache,
		const PkgRecords& records,
		AcqTextStatus& archive_progress
	) const {
		pkgAcquire acquire(&archive_progress);

		// We probably need to let the user set their own pkgSourcePkgCacheFileList,
		// but there hasn't been a need to expose such in the Rust interface
		// yet. pkgSourceList sourcelist = *cache->GetSourceList();

		if (!pkgmanager->GetArchives(
				&acquire, cache.unconst()->GetSourceList(), &records.records
			)) {
			handle_errors();
			throw std::runtime_error(
				"Internal Issue with aptx in pkgmanager_get_archives."
				" Please report this as an issue."
			);
		}

		pkgAcquire::RunResult result = acquire.Run(archive_progress.callback->pulse_interval());

		if (result != pkgAcquire::Continue) {
			// The other variants are either Failed or Cancelled
			// Failed will always have an error for us to handle
			// It's unsure if Cancelled would even require a bool
			// I believe this may be a Keyboard Interrupt situation
			handle_errors();
		}
	}

	/// Populate the acquire queue and extract URIs without downloading.
	///
	/// Calls GetArchives() to build the download queue, then iterates
	/// the queue items to extract URI, destination path, size, and SHA256.
	/// Does NOT call acquire.Run() — the caller downloads externally.
	UniquePtr<std::vector<DownloadItem>> get_archives_uris(
		const PkgCacheFile& cache,
		const PkgRecords& records
	) const {
		pkgAcquire acquire;

		if (!pkgmanager->GetArchives(
				&acquire, cache.unconst()->GetSourceList(), &records.records
			)) {
			handle_errors();
			throw std::runtime_error(
				"Failed to build download queue."
			);
		}

		auto items = std::make_unique<std::vector<DownloadItem>>();

		for (pkgAcquire::ItemIterator I = acquire.ItemsBegin();
		     I != acquire.ItemsEnd(); ++I) {
			pkgAcquire::Item* item = *I;

			// Skip items that are already done (cached .deb files)
			if (item->Complete) continue;
			// Skip items with no URI
			if (item->DescURI().empty()) continue;

			std::string sha256;
			auto hashes = item->GetExpectedHashes();
			auto hash = hashes.find("SHA256");
			if (hash != nullptr) {
				sha256 = hash->HashValue();
			}

			items->push_back(DownloadItem(
				item->DescURI(),
				item->DestFile,
				item->FileSize,
				std::move(sha256)
			));
		}

		return items;
	}

	OrderResult do_install_fd(i32 fd) const {
		APT::Progress::PackageManagerProgressFd install_progress(fd);
		return pkgmanager->DoInstall(&install_progress);
	}

	OrderResult do_install(InstallProgressFancy& callback) const {
		PackageManagerWrapper install_progress(callback);
		return pkgmanager->DoInstall(&install_progress);
	}

	PackageManager(pkgDepCache* depcache) : pkgmanager(_system->CreatePM(depcache)) {};
};

struct ProblemResolver {
	pkgProblemResolver mutable resolver;

	void clear(const PkgIterator& pkg) const { resolver.Clear(pkg); }

	/// Mark a package as protected, i.e. don't let its installation/removal state change when
	/// modifying packages during resolution.
	void protect(const PkgIterator& pkg) const { resolver.Protect(pkg); }

	/// Try to resolve dependency problems by marking packages for installation and removal.
	void resolve(bool fix_broken, OperationProgress& callback) const {
		OpProgressWrapper op_progress(callback);
		resolver.Resolve(fix_broken, &op_progress);
		handle_errors();
	}

	ProblemResolver(pkgDepCache* depcache) : resolver(depcache) {};
};

/// Create the problem resolver.
UniquePtr<ProblemResolver> create_problem_resolver(const PkgDepCache& cache) {
	return std::make_unique<ProblemResolver>(cache.ptr);
}

UniquePtr<PackageManager> create_pkgmanager(const PkgDepCache& cache) {
	// Package Manager needs the DepCache initialized or else invalid memory reference.
	return std::make_unique<PackageManager>(cache.ptr);
}
