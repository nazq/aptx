use std::fmt::Write as _;
use std::io::{stdout, Write};
use std::os::fd::RawFd;
use std::pin::Pin;

use cxx::{ExternType, UniquePtr};

use crate::config::Config;
use crate::error::raw::pending_error;
use crate::raw::{acquire_status, AcqTextStatus, ItemDesc, ItemState, PkgAcquire};
use crate::util::{time_str, unit_str, NumSys};

/// Customize the output shown during file downloads.
pub trait DynAcquireProgress {
    fn pulse_interval(&self) -> usize;
    fn hit(&mut self, item: &ItemDesc);
    fn fetch(&mut self, item: &ItemDesc);
    fn fail(&mut self, item: &ItemDesc);
    fn pulse(&mut self, status: &AcqTextStatus, owner: &PkgAcquire);
    fn done(&mut self, item: &ItemDesc);
    fn start(&mut self);
    fn stop(&mut self, status: &AcqTextStatus);
}

/// Customize the output of operation progress.
pub trait DynOperationProgress {
    fn update(&mut self, operation: String, percent: f32);
    fn done(&mut self);
}

/// Customize the output of installation progress.
pub trait DynInstallProgress {
    fn status_changed(
        &mut self,
        pkgname: String,
        steps_done: u64,
        total_steps: u64,
        action: String,
    );
    fn error(&mut self, pkgname: String, steps_done: u64, total_steps: u64, error: String);
}

/// A struct aligning with `apt`'s AcquireStatus.
pub struct AcquireProgress<'a> {
    status: UniquePtr<AcqTextStatus>,
    inner: Box<dyn DynAcquireProgress + 'a>,
}

impl<'a> AcquireProgress<'a> {
    pub fn new(inner: impl DynAcquireProgress + 'a) -> Self {
        Self {
            status: unsafe { acquire_status() },
            inner: Box::new(inner),
        }
    }

    pub fn apt() -> Self {
        Self::new(AptAcquireProgress::new())
    }

    pub fn quiet() -> Self {
        Self::new(AptAcquireProgress::disable())
    }

    /// Nala-inspired colored output with green hits, blue gets, red errors.
    pub fn styled() -> Self {
        Self::new(ColorAcquireProgress::new())
    }

    pub fn mut_status(&mut self) -> Pin<&mut AcqTextStatus> {
        unsafe {
            let raw_ptr = &mut *(self as *mut AcquireProgress);
            let mut status = self.status.pin_mut();
            status.as_mut().set_callback(raw_ptr);
            status
        }
    }

    pub(crate) fn pulse_interval(&mut self) -> usize {
        self.inner.pulse_interval()
    }

    pub(crate) fn hit(&mut self, item: &ItemDesc) {
        self.inner.hit(item)
    }

    pub(crate) fn fetch(&mut self, item: &ItemDesc) {
        self.inner.fetch(item)
    }

    pub(crate) fn fail(&mut self, item: &ItemDesc) {
        self.inner.fail(item)
    }

    pub(crate) fn pulse(&mut self, owner: &PkgAcquire) {
        self.inner.pulse(&self.status, owner)
    }

    pub(crate) fn start(&mut self) {
        self.inner.start()
    }

    pub(crate) fn done(&mut self, item: &ItemDesc) {
        self.inner.done(item)
    }

    pub(crate) fn stop(&mut self) {
        self.inner.stop(&self.status)
    }
}

impl Default for AcquireProgress<'_> {
    fn default() -> Self {
        Self::apt()
    }
}

// SAFETY: AcquireProgress is only passed by Pin<&mut> across the FFI boundary.
// The C++ side (AcqTextStatus) stores a pointer but never copies/moves the struct.
// Trivial is required by cxx for shared types; we rely on Pin preventing relocation.
unsafe impl ExternType for AcquireProgress<'_> {
    type Id = cxx::type_id!("AcquireProgress");
    type Kind = cxx::kind::Trivial;
}

/// Allows lengthy operations to communicate their progress.
pub struct OperationProgress<'a> {
    inner: Box<dyn DynOperationProgress + 'a>,
}

impl<'a> OperationProgress<'a> {
    pub fn new(inner: impl DynOperationProgress + 'static) -> Self {
        Self {
            inner: Box::new(inner),
        }
    }

    pub fn quiet() -> Self {
        Self::new(NoOpProgress {})
    }

    fn update(&mut self, operation: String, percent: f32) {
        self.inner.update(operation, percent)
    }

    fn done(&mut self) {
        self.inner.done()
    }

    pub fn pin(&mut self) -> Pin<&mut OperationProgress<'a>> {
        Pin::new(self)
    }
}

impl Default for OperationProgress<'_> {
    fn default() -> Self {
        Self::quiet()
    }
}

// SAFETY: OperationProgress is only passed by Pin<&mut> across the FFI boundary.
// The C++ side (OpProgressWrapper) stores a pointer but never copies/moves the struct.
unsafe impl ExternType for OperationProgress<'_> {
    type Id = cxx::type_id!("OperationProgress");
    type Kind = cxx::kind::Trivial;
}

/// Enum for displaying Progress of Package Installation.
pub enum InstallProgress<'a> {
    Fancy(InstallProgressFancy<'a>),
    Fd(RawFd),
}

impl InstallProgress<'_> {
    pub fn new(inner: impl DynInstallProgress + 'static) -> Self {
        Self::Fancy(InstallProgressFancy::new(inner))
    }

    pub fn fd(fd: RawFd) -> Self {
        Self::Fd(fd)
    }

    pub fn apt() -> Self {
        Self::new(AptInstallProgress::new())
    }
}

impl Default for InstallProgress<'_> {
    fn default() -> Self {
        Self::apt()
    }
}

/// Struct for displaying Progress of Package Installation.
pub struct InstallProgressFancy<'a> {
    inner: Box<dyn DynInstallProgress + 'a>,
}

impl<'a> InstallProgressFancy<'a> {
    pub fn new(inner: impl DynInstallProgress + 'static) -> Self {
        Self {
            inner: Box::new(inner),
        }
    }

    pub fn apt() -> Self {
        Self::new(AptInstallProgress::new())
    }

    fn status_changed(
        &mut self,
        pkgname: String,
        steps_done: u64,
        total_steps: u64,
        action: String,
    ) {
        self.inner
            .status_changed(pkgname, steps_done, total_steps, action)
    }

    fn error(&mut self, pkgname: String, steps_done: u64, total_steps: u64, error: String) {
        self.inner.error(pkgname, steps_done, total_steps, error)
    }

    pub fn pin(&mut self) -> Pin<&mut InstallProgressFancy<'a>> {
        Pin::new(self)
    }
}

impl Default for InstallProgressFancy<'_> {
    fn default() -> Self {
        Self::apt()
    }
}

// SAFETY: InstallProgressFancy is only passed by Pin<&mut> across the FFI boundary.
// The C++ side (PackageManagerWrapper) stores a pointer but never copies/moves the struct.
unsafe impl ExternType for InstallProgressFancy<'_> {
    type Id = cxx::type_id!("InstallProgressFancy");
    type Kind = cxx::kind::Trivial;
}

struct NoOpProgress {}

impl DynOperationProgress for NoOpProgress {
    fn update(&mut self, _operation: String, _percent: f32) {}
    fn done(&mut self) {}
}

fn terminal_size() -> (u16, u16) {
    #[repr(C)]
    struct Winsize {
        ws_row: u16,
        ws_col: u16,
        ws_xpixel: u16,
        ws_ypixel: u16,
    }
    let mut ws = Winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: TIOCGWINSZ is a standard ioctl for getting terminal dimensions.
    let ret = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
    if ret == 0 && ws.ws_row > 0 && ws.ws_col > 0 {
        (ws.ws_row, ws.ws_col)
    } else {
        (24, 80)
    }
}

fn terminal_width() -> usize {
    terminal_size().1 as usize
}

fn terminal_height() -> usize {
    terminal_size().0 as usize
}

/// Default acquire progress that mimics `apt update` output.
#[derive(Default, Debug)]
pub struct AptAcquireProgress {
    lastline: usize,
    pulse_interval: usize,
    disable: bool,
    config: Config,
}

impl AptAcquireProgress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn disable() -> Self {
        AptAcquireProgress {
            disable: true,
            ..Default::default()
        }
    }

    fn clear_last_line(&mut self, term_width: usize) {
        if self.disable || self.lastline == 0 {
            return;
        }

        let lastline = self.lastline.min(term_width);
        print!("\r{}", " ".repeat(lastline));
        print!("\r");
        stdout().flush().unwrap();
    }
}

impl DynAcquireProgress for AptAcquireProgress {
    fn pulse_interval(&self) -> usize {
        self.pulse_interval
    }

    fn hit(&mut self, item: &ItemDesc) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        println!("\rHit:{} {}", item.owner().id(), item.description());
    }

    fn fetch(&mut self, item: &ItemDesc) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        let mut string = format!("\rGet:{} {}", item.owner().id(), item.description());
        let file_size = item.owner().file_size();
        if file_size != 0 {
            string.push_str(&format!(" [{}]", unit_str(file_size, NumSys::Decimal)));
        }
        println!("{string}");
    }

    fn done(&mut self, _item: &ItemDesc) {}

    fn start(&mut self) {
        self.lastline = 0;
    }

    fn stop(&mut self, owner: &AcqTextStatus) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        if pending_error() {
            return;
        }
        if owner.fetched_bytes() != 0 {
            println!(
                "Fetched {} in {} ({}/s)",
                unit_str(owner.fetched_bytes(), NumSys::Decimal),
                time_str(owner.elapsed_time()),
                unit_str(owner.current_cps(), NumSys::Decimal)
            );
        } else {
            println!("Nothing to fetch.");
        }
    }

    fn fail(&mut self, item: &ItemDesc) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        let mut show_error = true;
        let error_text = item.owner().error_text();
        let desc = format!("{} {}", item.owner().id(), item.description());

        match item.owner().status() {
            ItemState::StatIdle | ItemState::StatDone => {
                println!("\rIgn: {desc}");
                let key = "Acquire::Progress::Ignore::ShowErrorText";
                if error_text.is_empty() || self.config.bool(key, false) {
                    show_error = false;
                }
            }
            _ => {
                println!("\rErr: {desc}");
            }
        }

        if show_error {
            println!("\r{error_text}");
        }
    }

    fn pulse(&mut self, status: &AcqTextStatus, owner: &PkgAcquire) {
        if self.disable {
            return;
        }

        let term_width = terminal_width().saturating_sub(1);
        let mut string = String::new();
        let mut percent_str = format!("\r{:.0}%", status.percent());
        let mut eta_str = String::new();

        let current_cps = status.current_cps();
        if current_cps != 0 {
            let _ = write!(
                eta_str,
                " {} {}",
                unit_str(current_cps, NumSys::Decimal),
                time_str(status.total_bytes().saturating_sub(status.current_bytes()) / current_cps)
            );
        }

        for worker in owner.workers().iter() {
            let mut work_string = String::new();
            work_string.push_str(" [");

            let Ok(item) = worker.item() else {
                if !worker.status().is_empty() {
                    work_string.push_str(&worker.status());
                    work_string.push(']');
                }
                continue;
            };

            let id = item.owner().id();
            if id != 0 {
                let _ = write!(work_string, " {id} ");
            }
            work_string.push_str(&item.short_desc());

            let sub = item.owner().active_subprocess();
            if !sub.is_empty() {
                work_string.push(' ');
                work_string.push_str(&sub);
            }

            work_string.push(' ');
            work_string.push_str(&unit_str(worker.current_size(), NumSys::Decimal));

            if worker.total_size() > 0 && !item.owner().complete() {
                let _ = write!(
                    work_string,
                    "/{} {}%",
                    unit_str(worker.total_size(), NumSys::Decimal),
                    (worker.current_size() * 100) / worker.total_size()
                );
            }

            work_string.push(']');

            if (string.len() + work_string.len() + percent_str.len() + eta_str.len()) > term_width {
                break;
            }

            string.push_str(&work_string);
        }

        if string.is_empty() {
            string = " [Working]".to_string()
        }

        percent_str.push_str(&string);

        if !eta_str.is_empty() {
            let fill_size = percent_str.len() + eta_str.len();
            if fill_size < term_width {
                percent_str.push_str(&" ".repeat(term_width - fill_size))
            }
        }

        percent_str.push_str(&eta_str);

        print!("{percent_str}");
        stdout().flush().unwrap();

        if self.lastline > percent_str.len() {
            self.clear_last_line(term_width);
        }

        self.lastline = percent_str.len();
    }
}

// ── Colored acquire progress (uses owo-colors) ─────────────────────────────

use owo_colors::OwoColorize;

/// Nala-inspired colored acquire progress.
///
/// Instead of plain `Hit:` / `Get:` / `Err:` prefixes, renders with color:
/// - Hit   → green
/// - Get   → blue with file sizes
/// - Ign   → yellow
/// - Err   → red
/// - Pulse → cyan progress line
/// - Summary → colored fetch stats
#[derive(Default, Debug)]
pub struct ColorAcquireProgress {
    lastline: usize,
    pulse_interval: usize,
    disable: bool,
    config: Config,
}

impl ColorAcquireProgress {
    pub fn new() -> Self {
        Self::default()
    }

    fn clear_last_line(&mut self, term_width: usize) {
        if self.disable || self.lastline == 0 {
            return;
        }
        let lastline = self.lastline.min(term_width);
        print!("\r{}", " ".repeat(lastline));
        print!("\r");
        stdout().flush().unwrap();
    }
}

impl DynAcquireProgress for ColorAcquireProgress {
    fn pulse_interval(&self) -> usize {
        self.pulse_interval
    }

    fn hit(&mut self, item: &ItemDesc) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        println!(
            "\r{}{} {}",
            "Hit:".green().bold(),
            format_args!("{}", item.owner().id()).green(),
            item.description().green()
        );
    }

    fn fetch(&mut self, item: &ItemDesc) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        let id = item.owner().id();
        let desc = item.description();
        let file_size = item.owner().file_size();
        if file_size != 0 {
            println!(
                "\r{}{} {} {}",
                "Get:".blue().bold(),
                id.blue(),
                desc.blue(),
                format!("[{}]", unit_str(file_size, NumSys::Decimal)).dimmed()
            );
        } else {
            println!("\r{}{} {}", "Get:".blue().bold(), id.blue(), desc.blue());
        }
    }

    fn done(&mut self, _item: &ItemDesc) {}

    fn start(&mut self) {
        self.lastline = 0;
    }

    fn stop(&mut self, owner: &AcqTextStatus) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        if pending_error() {
            return;
        }
        if owner.fetched_bytes() != 0 {
            println!(
                "{} {} {} ({})",
                "Fetched".bold(),
                unit_str(owner.fetched_bytes(), NumSys::Decimal)
                    .green()
                    .bold(),
                format!("in {}", time_str(owner.elapsed_time())).bold(),
                format!("{}/s", unit_str(owner.current_cps(), NumSys::Decimal)).cyan()
            );
        } else {
            println!("{}", "Nothing to fetch.".dimmed());
        }
    }

    fn fail(&mut self, item: &ItemDesc) {
        if self.disable {
            return;
        }
        self.clear_last_line(terminal_width().saturating_sub(1));
        let mut show_error = true;
        let error_text = item.owner().error_text();
        let id = item.owner().id();
        let desc = item.description();

        match item.owner().status() {
            ItemState::StatIdle | ItemState::StatDone => {
                println!(
                    "\r{}{} {}",
                    "Ign:".yellow().bold(),
                    id.yellow(),
                    desc.yellow()
                );
                let key = "Acquire::Progress::Ignore::ShowErrorText";
                if error_text.is_empty() || self.config.bool(key, false) {
                    show_error = false;
                }
            }
            _ => {
                println!("\r{}{} {}", "Err:".red().bold(), id.red(), desc.red());
            }
        }

        if show_error {
            println!("\r  {}", error_text.red());
        }
    }

    fn pulse(&mut self, status: &AcqTextStatus, owner: &PkgAcquire) {
        if self.disable {
            return;
        }

        let term_width = terminal_width().saturating_sub(1);

        let pct_text = format!("{:.0}%", status.percent());
        let percent_visible_len = pct_text.len() + 1; // +1 for \r
        let percent_str = format!("\r{}", pct_text.cyan().bold());

        let mut eta_str = String::new();
        let mut eta_visible_len = 0usize;

        let current_cps = status.current_cps();
        if current_cps != 0 {
            let speed = unit_str(current_cps, NumSys::Decimal);
            let time =
                time_str(status.total_bytes().saturating_sub(status.current_bytes()) / current_cps);
            let eta_text = format!(" {speed} {time}");
            eta_visible_len = eta_text.len();
            eta_str = format!(" {}", eta_text.trim().dimmed());
        }

        let mut workers_str = String::new();
        let mut workers_visible_len = 0usize;

        for worker in owner.workers().iter() {
            let Ok(item) = worker.item() else {
                continue;
            };

            let mut work_text = String::new();
            let mut work_len = 2usize; // " ["

            let id = item.owner().id();
            if id != 0 {
                let id_part = format!(" {id} ");
                work_text.push_str(&id_part);
                work_len += id_part.len();
            }

            let short = item.short_desc();
            work_text.push_str(&short);
            work_len += short.len();

            let sub = item.owner().active_subprocess();
            if !sub.is_empty() {
                work_text.push(' ');
                work_text.push_str(&sub);
                work_len += 1 + sub.len();
            }

            let cur = unit_str(worker.current_size(), NumSys::Decimal);
            work_text.push(' ');
            work_text.push_str(&cur);
            work_len += 1 + cur.len();

            if worker.total_size() > 0 && !item.owner().complete() {
                let total = unit_str(worker.total_size(), NumSys::Decimal);
                let pct = (worker.current_size() * 100) / worker.total_size();
                let extra = format!("/{total} {pct}%");
                work_text.push_str(&extra);
                work_len += extra.len();
            }

            work_len += 1; // "]"

            if (workers_visible_len + work_len + percent_visible_len + eta_visible_len) > term_width
            {
                break;
            }

            write!(workers_str, " {}", format!("[{work_text}]").dimmed()).unwrap();
            workers_visible_len += work_len;
        }

        if workers_str.is_empty() {
            workers_str = format!(" {}", "[Working]".dimmed());
            workers_visible_len = 10;
        }

        let mut output = percent_str;
        output.push_str(&workers_str);

        let total_visible = percent_visible_len + workers_visible_len;

        if !eta_str.is_empty() {
            let fill_size = total_visible + eta_visible_len;
            if fill_size < term_width {
                output.push_str(&" ".repeat(term_width - fill_size));
            }
        }
        output.push_str(&eta_str);

        print!("{output}");
        stdout().flush().unwrap();

        let visible_len = percent_visible_len + workers_visible_len + eta_visible_len;
        if self.lastline > visible_len {
            self.clear_last_line(term_width);
        }
        self.lastline = visible_len;
    }
}

/// Default struct to handle the output of a transaction.
pub struct AptInstallProgress {
    config: Config,
    /// Optional override for the signal handler installed on each tick.
    /// When `None`, defaults to `SIG_DFL`. When `Some(handler)`, installs
    /// that handler instead — allowing the CLI to use a graceful handler
    /// that sets a flag without immediately killing the process.
    sigint_handler: Option<libc::sighandler_t>,
}

impl AptInstallProgress {
    pub fn new() -> Self {
        Self {
            config: Config::new(),
            sigint_handler: None,
        }
    }

    /// Set a custom SIGINT handler to install on each progress tick.
    /// This overrides the default `SIG_DFL` behavior, allowing the caller
    /// to intercept Ctrl+C for graceful cleanup.
    pub fn with_sigint_handler(mut self, handler: libc::sighandler_t) -> Self {
        self.sigint_handler = Some(handler);
        self
    }
}

impl Default for AptInstallProgress {
    fn default() -> Self {
        Self::new()
    }
}

impl DynInstallProgress for AptInstallProgress {
    fn status_changed(
        &mut self,
        _pkgname: String,
        steps_done: u64,
        total_steps: u64,
        action: String,
    ) {
        // libapt-pkg installs a SIGINT handler that catches but doesn't
        // terminate. Re-assert our handler on every tick so the next Ctrl+C
        // actually works. The CLI may set a graceful handler via
        // `with_sigint_handler` to intercept the signal for clean exit.
        unsafe {
            libc::signal(libc::SIGINT, self.sigint_handler.unwrap_or(libc::SIG_DFL));
        }

        use crossterm::cursor;
        use crossterm::style::{self, Attribute};
        use crossterm::terminal::{Clear, ClearType};

        let term_height = terminal_height();
        let term_width = terminal_width();

        let fraction = if total_steps > 0 {
            steps_done as f64 / total_steps as f64
        } else {
            0.0
        };
        let percent = (fraction * 100.0).min(100.0) as u64;

        let pct_text = format!("{}%", percent);

        // Fixed visible: " Progress  " (11) + "  " (2) + pct
        let fixed_len = 11 + 2 + pct_text.len();
        let remaining = term_width.saturating_sub(fixed_len);
        // Split remaining between action text and bar
        let action_max = remaining / 3;
        let display_action = if action.len() > action_max && action_max > 4 {
            format!("…{}", &action[action.len() - (action_max - 1)..])
        } else if action_max <= 4 {
            String::new()
        } else {
            action
        };

        let used = fixed_len + display_action.len() + 2; // +2 for "  " before bar
        let bar_w = term_width.saturating_sub(used);
        let filled = (bar_w as f64 * fraction).round() as usize;
        let empty = bar_w.saturating_sub(filled);

        // Save cursor, jump to the last row, draw, restore
        crossterm::execute!(stdout(), cursor::SavePosition).unwrap();
        crossterm::execute!(
            stdout(),
            cursor::MoveTo(0, term_height.saturating_sub(1) as u16)
        )
        .unwrap();
        crossterm::execute!(stdout(), Clear(ClearType::CurrentLine)).unwrap();

        print!(
            " {}  {}  {}  {}{}",
            "Progress".green().bold(),
            display_action.dimmed(),
            pct_text,
            "━".repeat(filled).green(),
            "━".repeat(empty).dimmed(),
        );

        crossterm::execute!(stdout(), style::SetAttribute(Attribute::Reset)).unwrap();
        stdout().flush().unwrap();
        crossterm::execute!(stdout(), cursor::RestorePosition).unwrap();
    }

    fn error(&mut self, _pkgname: String, _steps_done: u64, _total_steps: u64, _error: String) {}
}

#[allow(clippy::needless_lifetimes)]
#[cxx::bridge]
pub(crate) mod raw {
    extern "Rust" {
        type AcquireProgress<'a>;
        type OperationProgress<'a>;
        type InstallProgressFancy<'a>;

        fn update(self: &mut OperationProgress, operation: String, percent: f32);
        fn done(self: &mut OperationProgress);

        fn status_changed(
            self: &mut InstallProgressFancy,
            pkgname: String,
            steps_done: u64,
            total_steps: u64,
            action: String,
        );

        fn error(
            self: &mut InstallProgressFancy,
            pkgname: String,
            steps_done: u64,
            total_steps: u64,
            error: String,
        );

        fn pulse_interval(self: &mut AcquireProgress) -> usize;
        fn hit(self: &mut AcquireProgress, item: &ItemDesc);
        fn fetch(self: &mut AcquireProgress, item: &ItemDesc);
        fn fail(self: &mut AcquireProgress, item: &ItemDesc);
        fn pulse(self: &mut AcquireProgress, owner: &PkgAcquire);
        fn done(self: &mut AcquireProgress, item: &ItemDesc);
        fn start(self: &mut AcquireProgress);
        fn stop(self: &mut AcquireProgress);
    }

    extern "C++" {
        type ItemDesc = crate::acquire::raw::ItemDesc;
        type PkgAcquire = crate::acquire::raw::PkgAcquire;
        include!("aptx/apt-pkg-c/types.h");
    }
}
