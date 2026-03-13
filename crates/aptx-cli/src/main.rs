mod commands;
mod download;
mod escalate;
mod fetcher;
mod logging;
mod ui;

use std::sync::atomic::{AtomicBool, Ordering};

use clap::{CommandFactory, Parser};
use commands::{Cli, Commands};

/// Global flag set by our SIGINT handler.
pub static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// When true, the signal handler prints a recovery hint before dying.
/// Set during dpkg phases so the user knows to run `aptx repair`.
pub static IN_DPKG: AtomicBool = AtomicBool::new(false);

// Async-signal-safe terminal cleanup sequences.
//
// The install progress bar uses SavePosition/RestorePosition (\x1b7/\x1b8)
// and draws on the last terminal row. On interrupt we need to:
// 1. Reset attributes and show cursor
// 2. Jump to last row, clear the progress bar
// 3. Restore cursor to where content was (saved position)
// 4. Print hint at the content position
//
// Step 1+2: reset attrs, show cursor, go to row 999 (clamped to last), clear line
const CLEANUP_LAST_ROW: &[u8] = b"\x1b[0m\x1b[?25h\x1b[999;1H\x1b[2K";
// Step 3: restore saved cursor position
const RESTORE_POS: &[u8] = b"\x1b8";
// Step 4: the hint message
const INTERRUPT_HINT: &[u8] = b"\r\n\x1b[1;33mInterrupted.\x1b[0m\r\ndpkg may have been interrupted mid-transaction. To recover, run:\r\n\r\n  sudo aptx repair\r\n\r\n";

extern "C" fn sigint_handler(_sig: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);

    // Write hint if we're in the dpkg phase (async-signal-safe).
    if IN_DPKG.load(Ordering::SeqCst) {
        unsafe {
            // Clean up progress bar on stdout (where it's drawn)
            libc::write(
                1,
                CLEANUP_LAST_ROW.as_ptr() as *const libc::c_void,
                CLEANUP_LAST_ROW.len(),
            );
            // Restore cursor to content position on stdout
            libc::write(
                1,
                RESTORE_POS.as_ptr() as *const libc::c_void,
                RESTORE_POS.len(),
            );
            // Print hint on stderr (where user messages go)
            libc::write(
                2,
                CLEANUP_LAST_ROW.as_ptr() as *const libc::c_void,
                CLEANUP_LAST_ROW.len(),
            );
            libc::write(
                2,
                RESTORE_POS.as_ptr() as *const libc::c_void,
                RESTORE_POS.len(),
            );
            libc::write(
                2,
                INTERRUPT_HINT.as_ptr() as *const libc::c_void,
                INTERRUPT_HINT.len(),
            );
        }
    }

    // Re-raise with default handler to actually die.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_DFL);
        libc::raise(libc::SIGINT);
    }
}

/// Get our SIGINT handler as a `sighandler_t` for passing to the library.
pub fn sigint_handler_ptr() -> libc::sighandler_t {
    sigint_handler as *const () as libc::sighandler_t
}

/// Install our SIGINT handler.
pub fn install_sigint_handler() {
    unsafe {
        libc::signal(libc::SIGINT, sigint_handler_ptr());
    }
}

/// Guard that spawns a watchdog thread to continuously re-install our SIGINT
/// handler during dpkg. libapt-pkg fights us for the handler — this wins the
/// race by re-asserting every 50ms.
pub struct DpkgSignalGuard {
    _not_send: std::marker::PhantomData<*const ()>,
}

impl Default for DpkgSignalGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl DpkgSignalGuard {
    pub fn new() -> Self {
        IN_DPKG.store(true, Ordering::SeqCst);
        // Spawn watchdog that re-installs our handler in a tight loop
        std::thread::spawn(|| {
            while IN_DPKG.load(Ordering::SeqCst) {
                install_sigint_handler();
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        });
        Self {
            _not_send: std::marker::PhantomData,
        }
    }
}

impl Drop for DpkgSignalGuard {
    fn drop(&mut self) {
        IN_DPKG.store(false, Ordering::SeqCst);
        install_sigint_handler();
    }
}

fn main() {
    install_sigint_handler();

    let cli = Cli::parse();

    let _guard = logging::init(&cli.log_level, &cli.log_file);

    let result = match cli.command {
        Commands::List(args) => commands::list::run(args),
        Commands::Show(args) => commands::show::run(args),
        Commands::Search(args) => commands::search::run(args),
        Commands::Update(args) => commands::update::run(args),
        Commands::Install(args) => commands::install::run(args),
        Commands::Reinstall(args) => commands::reinstall::run(args),
        Commands::Remove(args) => commands::remove::run(args),
        Commands::Autoremove(args) => commands::autoremove::run(args),
        Commands::Upgrade(args) => commands::upgrade::run(args),
        Commands::Download(args) => commands::download_cmd::run(args),
        Commands::Depends(args) => commands::depends::run(args),
        Commands::Policy(args) => commands::policy::run(args),
        Commands::Clean(args) => commands::clean::run(args),
        Commands::Repair(args) => commands::repair::run(args),
        Commands::Fetch(args) => commands::fetch::run(args),
        Commands::History(args) => commands::history::run(args),
        Commands::Completions(args) => {
            clap_complete::generate(
                args.shell,
                &mut Cli::command(),
                "aptx",
                &mut std::io::stdout(),
            );
            Ok(())
        }
        Commands::Self_(args) => commands::self_cmd::run(args),
    };

    if let Err(e) = result {
        tracing::error!("{e}");
        eprintln!("{e}");
        std::process::exit(1);
    }
}
