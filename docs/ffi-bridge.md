# FFI Bridge

aptx uses [cxx](https://cxx.rs) to call libapt-pkg's C++ API from Rust.

## File layout

```
crates/aptx/
├── build.rs              # cxx-build compiles C++ and links -lapt-pkg
├── apt-pkg-c/            # C++ bridge headers
│   ├── cache.h           # PkgCacheFile operations
│   ├── package.h         # PkgIterator methods
│   ├── depcache.h        # PkgDepCache mutation methods
│   ├── records.h         # PkgRecords access
│   ├── progress.h        # Rust→C++ progress callback bridge
│   ├── acquire.h         # pkgAcquire operations
│   ├── pkgmanager.h      # PackageManager, ProblemResolver, DownloadItem
│   ├── configuration.h   # _config access
│   ├── types.h           # Shared type definitions
│   ├── util.h            # Utility functions
│   ├── error.h / .cc     # libapt's global _error extraction
│   └── ...
└── src/
    ├── lib.rs            # MakeSafe, raw_iter_impl!, IntoRawIter, re-exports
    ├── cache.rs          # Safe Cache wrapper, DownloadUri type, #[cxx::bridge]
    ├── depcache.rs       # DepCache wrapper
    ├── pkgmanager.rs     # PackageManager/ProblemResolver bridge, DownloadItem
    ├── progress.rs       # AcquireProgress, OperationProgress, InstallProgress,
    │                     # ColorAcquireProgress, #[cxx::bridge]
    ├── acquire.rs        # pkgAcquire bridge types
    ├── records.rs        # PackageRecords, SourceRecords
    ├── iterators/        # Package, Version, Dependency, Provider, Files iterators
    └── ...               # config, error, tagfile, util
```

Each `.h` file has a matching `#[cxx::bridge] mod raw { ... }` block in the
corresponding Rust source file. The `build.rs` compiles all `.h`/`.cc` files
with `cxx_build::bridges()` and links `libapt-pkg`.

## The Deref chain

Wrapper types use a two-level Deref chain to expose C++ methods naturally:

```
Package → UniquePtr<PkgIterator> → PkgIterator (C++ methods)
Version → UniquePtr<VerIterator> → VerIterator (C++ methods)
```

This means you can call C++ bridge methods directly on `Package` without
unwrapping. The `UniquePtr` handles C++ destructor calls automatically.

## Iterator types and `raw_iter_impl!`

cxx opaque types don't work with Rust generics — you can't write
`Iterator<Item = UniquePtr<T>>` where `T` is a cxx type. The `raw_iter_impl!`
macro generates concrete iterator structs for each C++ iterator type:

```rust
raw_iter_impl!(RawPkgIter, iterators::PkgIterator);
raw_iter_impl!(RawVerIter, iterators::VerIterator);
raw_iter_impl!(RawDepIter, iterators::DepIterator);
raw_iter_impl!(RawPrvIter, iterators::PrvIterator);
raw_iter_impl!(RawVerFileIter, iterators::VerFileIterator);
raw_iter_impl!(RawPkgFileIter, iterators::PkgFileIterator);
raw_iter_impl!(RawDescIter, iterators::DescIterator);
```

Each expands to a struct with `next()` that calls the C++ `operator++` bridge
function and checks for end-of-list.

The companion `IntoRawIter` trait provides `.raw_iter()` to convert any
`UniquePtr<CxxIterator>` into the matching concrete Rust iterator.

## `MakeSafe` trait

C++ iterators represent "end" as a special state, not as null. The `MakeSafe`
trait converts `UniquePtr` iterators to `Option`:

```rust
trait MakeSafe {
    fn make_safe(self) -> Option<Self> where Self: Sized;
}
```

Returns `None` when the iterator is at end or the pointer is null.

## DownloadItem (C++ → Rust bridge type)

`pkgmanager.h` defines `DownloadItem`, a C++ struct used to extract download
URIs from apt's acquire queue without actually downloading:

```cpp
struct DownloadItem {
    std::string uri_;
    std::string dest_;
    u64 size_;
    std::string sha256_;
    // ... accessors ...
};
```

The Rust bridge in `pkgmanager.rs` exposes the accessors (`uri`, `dest`,
`size`, `sha256`) as methods on the opaque `DownloadItem` type. The
`get_archives_uris()` method returns `UniquePtr<CxxVector<DownloadItem>>`.

In `cache.rs`, the higher-level `Cache::get_download_uris()` converts these
into `Vec<DownloadUri>` (pure Rust struct) for consumption by downstream code.

## Progress callback bridge

The progress system uses a trait-object pattern to allow customizable output:

- `DynAcquireProgress` — trait with hit/fetch/fail/pulse/start/stop methods
- `AcquireProgress` — wraps a `Box<dyn DynAcquireProgress>` + the C++ `AcqTextStatus`
- Three built-in implementations:
  - `AptAcquireProgress` — mimics default `apt` output
  - `ColorAcquireProgress` — nala-inspired colored output (green hits, blue gets, yellow ignores, red errors, cyan pulse line)
  - Quiet mode — suppresses all output

The `AcquireProgress` struct implements `ExternType` for cxx, allowing it to be
passed by `Pin<&mut>` across the FFI boundary. The C++ side stores a callback
pointer; `Pin` prevents relocation.

Similarly, `OperationProgress` and `InstallProgressFancy` use the same pattern
for operation progress and dpkg install progress respectively.

## Thread safety

libapt-pkg is not thread-safe. Global state (`_error`, `_config`, `_system`)
can be mutated by any call, including "reads."

**Our model:** `Cache` is `Send` but not `Sync`.

- `Cache` can be moved between threads (e.g., into `spawn_blocking`)
- `Cache` cannot be shared between threads simultaneously
- `Send` is implemented via `unsafe impl Send for Cache {}`

Since `Cache` is not `Sync`, only one thread can access it at a time via
ownership. All real parallelism lives in `aptx-fetch` (pure Rust, no libapt
dependency). The serialized libapt path is I/O-bound on disk anyway.

## Adding new bridge functions

1. Add the C++ declaration to the appropriate `.h` file in `apt-pkg-c/`
2. Add the corresponding entry in the `#[cxx::bridge]` block in the matching `.rs` file
3. Add a safe Rust wrapper in the appropriate module
4. Run `cargo build -p aptx` — cxx-build will report mismatches
