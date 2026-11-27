//! sh.proc.c: job control and process management.
use crate::chars::*;
use crate::errors::*;
use crate::parse::*;
use crate::printf::Arg;
use crate::shell::*;

pub const PRUNNING: u64 = 1 << 0;
pub const PSTOPPED: u64 = 1 << 1;
pub const PNEXITED: u64 = 1 << 2;
pub const PAEXITED: u64 = 1 << 3;
pub const PSIGNALED: u64 = 1 << 4;
pub const PNOTIFY: u64 = 1 << 5;
pub const PTIME: u64 = 1 << 6;
#[allow(dead_code)] // kept to mirror the C P* flag set
pub const PAWAITED: u64 = 1 << 7;
pub const PFOREGND: u64 = 1 << 8;
pub const PDUMPED: u64 = 1 << 9;
pub const PDIAG: u64 = 1 << 10;
pub const PPOU: u64 = 1 << 11;
pub const PREPORTED: u64 = 1 << 12;
pub const PINTERRUPTED: u64 = 1 << 13;
pub const PPTIME: u64 = 1 << 14;
pub const PNEEDNOTE: u64 = 1 << 15;
pub const PBACKQ: u64 = 1 << 16;
pub const PHUP: u64 = 1 << 17;
pub const PBRACE: u64 = 1 << 18;
pub const PALLSTATES: u64 = PRUNNING | PSTOPPED | PNEXITED | PAEXITED | PSIGNALED | PINTERRUPTED;

pub const NUMBER: i32 = 0x001;
pub const NAME: i32 = 0x002;
pub const REASON: i32 = 0x004;
pub const AMPERSAND: i32 = 0x008;
pub const FANCY: i32 = 0x010;
pub const SHELLDIR: i32 = 0x020;
pub const JOBDIR: i32 = 0x040;
pub const AREASON: i32 = 0x080;
pub const JOBLIST: i32 = 0x100;

const BIGINDEX: i32 = 9;
const META: i32 = 0o200;

/// mesg[] from sh.init.c, in the numeric order the OS's signals give it (the
/// C table is indexed by signal number, so `kill -l` prints it in that order).
/// Which entries exist is per-OS; this is the Darwin/BSD set.
#[cfg(target_vendor = "apple")]
pub static SIGNALS: &[(i32, &str, &str)] = &[
    (libc::SIGHUP, "HUP", "Hangup"),
    (libc::SIGINT, "INT", "Interrupt"),
    (libc::SIGQUIT, "QUIT", "Quit"),
    (libc::SIGILL, "ILL", "Illegal instruction"),
    (libc::SIGTRAP, "TRAP", "Trace/BPT trap"),
    (libc::SIGABRT, "ABRT", "Abort"),
    (libc::SIGEMT, "EMT", "EMT trap"),
    (libc::SIGFPE, "FPE", "Floating exception"),
    (libc::SIGKILL, "KILL", "Killed"),
    (libc::SIGUSR1, "USR1", "User signal 1"),
    (libc::SIGUSR2, "USR2", "User signal 2"),
    (libc::SIGSEGV, "SEGV", "Segmentation fault"),
    (libc::SIGBUS, "BUS", "Bus error"),
    (libc::SIGSYS, "SYS", "Bad system call"),
    (libc::SIGPIPE, "PIPE", "Broken pipe"),
    (libc::SIGALRM, "ALRM", "Alarm clock"),
    (libc::SIGTERM, "TERM", "Terminated"),
    (libc::SIGCHLD, "CHLD", "Child stopped or exited"),
    (libc::SIGIO, "IO", "Asynchronous I/O (select)"),
    (libc::SIGURG, "URG", "Urgent condition on I/O channel"),
    (libc::SIGINFO, "INFO", "Information request"),
    (libc::SIGSTOP, "STOP", "Suspended (signal)"),
    (libc::SIGTSTP, "TSTP", "Suspended"),
    (libc::SIGCONT, "CONT", "Continued"),
    (libc::SIGTTIN, "TTIN", "Suspended (tty input)"),
    (libc::SIGTTOU, "TTOU", "Suspended (tty output)"),
    (libc::SIGWINCH, "WINCH", "Window size changed"),
    (libc::SIGXCPU, "XCPU", "Cputime limit exceeded"),
    (libc::SIGXFSZ, "XFSZ", "Filesize limit exceeded"),
    (libc::SIGVTALRM, "VTALRM", "Virtual time alarm"),
    (libc::SIGPROF, "PROF", "Profiling time alarm"),
];

/// The Linux set: no SIGEMT/SIGINFO, and SIGSTKFLT, SIGPWR and SIGPOLL
/// instead. SIGIO's mesginit() entry is skipped where SIGPOLL == SIGIO, and
/// SIGABRT, SIGCHLD and SIGSYS come before the SIGIOT, SIGCLD and SIGUNUSED
/// aliases, so those names win. The realtime signals are appended at runtime
/// (see SIGNALS below).
#[cfg(not(target_vendor = "apple"))]
static BASE_SIGNALS: &[(i32, &str, &str)] = &[
    (libc::SIGHUP, "HUP", "Hangup"),
    (libc::SIGINT, "INT", "Interrupt"),
    (libc::SIGQUIT, "QUIT", "Quit"),
    (libc::SIGILL, "ILL", "Illegal instruction"),
    (libc::SIGTRAP, "TRAP", "Trace/BPT trap"),
    (libc::SIGABRT, "ABRT", "Abort"),
    (libc::SIGBUS, "BUS", "Bus error"),
    (libc::SIGFPE, "FPE", "Floating exception"),
    (libc::SIGKILL, "KILL", "Killed"),
    (libc::SIGUSR1, "USR1", "User signal 1"),
    (libc::SIGSEGV, "SEGV", "Segmentation fault"),
    (libc::SIGUSR2, "USR2", "User signal 2"),
    (libc::SIGPIPE, "PIPE", "Broken pipe"),
    (libc::SIGALRM, "ALRM", "Alarm clock"),
    (libc::SIGTERM, "TERM", "Terminated"),
    (libc::SIGSTKFLT, "STKFLT", "Stack limit exceeded"),
    (libc::SIGCHLD, "CHLD", "Child stopped or exited"),
    (libc::SIGCONT, "CONT", "Continued"),
    (libc::SIGSTOP, "STOP", "Suspended (signal)"),
    (libc::SIGTSTP, "TSTP", "Suspended"),
    (libc::SIGTTIN, "TTIN", "Suspended (tty input)"),
    (libc::SIGTTOU, "TTOU", "Suspended (tty output)"),
    (libc::SIGURG, "URG", "Urgent condition on I/O channel"),
    (libc::SIGXCPU, "XCPU", "Cputime limit exceeded"),
    (libc::SIGXFSZ, "XFSZ", "Filesize limit exceeded"),
    (libc::SIGVTALRM, "VTALRM", "Virtual time alarm"),
    (libc::SIGPROF, "PROF", "Profiling time alarm"),
    (libc::SIGWINCH, "WINCH", "Window size changed"),
    (libc::SIGPOLL, "POLL", "Pollable event occurred"),
    (libc::SIGPWR, "PWR", "Power failure"),
    (libc::SIGSYS, "SYS", "Bad system call"),
];

/// BASE_SIGNALS plus mesginit()'s realtime entries. glibc's SIGRTMIN/SIGRTMAX
/// are runtime values (it reserves the first few for itself), so, as in C,
/// they are filled in at startup: the first four and last four, each only if
/// it lies strictly inside the range (RTMIN itself always, RTMAX if > RTMIN).
#[cfg(not(target_vendor = "apple"))]
pub static SIGNALS: std::sync::LazyLock<Vec<(i32, &'static str, &'static str)>> = std::sync::LazyLock::new(|| {
    let mut v = BASE_SIGNALS.to_vec();
    let (min, max) = (libc::SIGRTMIN(), libc::SIGRTMAX());
    let nsig = 65; // NSIG on Linux
    if min > 0 && min < nsig {
        v.push((min, "RTMIN", "First Realtime Signal"));
        for (k, iname, pname) in [(1, "RTMIN+1", "Second Realtime Signal"), (2, "RTMIN+2", "Third Realtime Signal"), (3, "RTMIN+3", "Fourth Realtime Signal")] {
            if min + k < max && min + k < nsig {
                v.push((min + k, iname, pname));
            }
        }
    }
    if max > 0 && max < nsig {
        for (k, iname, pname) in [
            (3, "RTMAX-3", "Fourth Last Realtime Signal"),
            (2, "RTMAX-2", "Third Last Realtime Signal"),
            (1, "RTMAX-1", "Second Last Realtime Signal"),
            (0, "RTMAX", "Last Realtime Signal"),
        ] {
            // mesg[] is indexed by number: an entry already set keeps its name
            if max - k > min && !v.iter().any(|e| e.0 == max - k) {
                v.push((max - k, iname, pname));
            }
        }
    }
    v
});

pub fn sig_iname(n: i32) -> Option<&'static str> {
    SIGNALS.iter().find(|s| s.0 == n).map(|s| s.1)
}
pub fn sig_pname(n: i32) -> Option<&'static str> {
    SIGNALS.iter().find(|s| s.0 == n).map(|s| s.2)
}

#[derive(Clone, Debug)]
pub struct Proc {
    pub uid: u64,
    pub job: u64,
    pub flags: u64,
    pub reason: i32,
    pub index: i32,
    pub parentid: libc::pid_t,
    pub procid: libc::pid_t,
    pub jobid: libc::pid_t,
    pub btime: libc::timeval,
    pub etime: libc::timeval,
    pub rusage: libc::rusage,
    pub command: Str,
    pub cwd: Option<Str>,
}

pub fn zero_rusage() -> libc::rusage {
    unsafe { std::mem::zeroed() }
}
fn now_tv() -> libc::timeval {
    let mut tv = libc::timeval { tv_sec: 0, tv_usec: 0 };
    unsafe { libc::gettimeofday(&mut tv, std::ptr::null_mut()) };
    tv
}

impl Shell {
    fn pidx(&self, uid: u64) -> Option<usize> {
        self.procs.iter().position(|p| p.uid == uid)
    }
    /// Members of a job (ring order: creation order, leader first).
    pub fn job_members(&self, job: u64) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.procs.len()).filter(|&i| self.procs[i].job == job).collect();
        v.sort_by_key(|&i| self.procs[i].uid);
        v
    }
    fn leader_of(&self, uid: u64) -> u64 {
        match self.pidx(uid) {
            Some(i) => self.procs[i].job,
            None => uid,
        }
    }

    /// pchild: reap children (called from handle_pending_signals).
    pub fn pchild(&mut self) {
        loop {
            let mut w: libc::c_int = 0;
            let mut ru: libc::rusage = zero_rusage();
            let opts = if self.setintr && (self.intty || self.insource) { libc::WNOHANG | libc::WUNTRACED } else { libc::WNOHANG };
            let pid = unsafe { libc::wait4(-1, &mut w, opts, &mut ru) };
            if pid == 0 || pid == -1 {
                let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if pid == -1 && e == libc::EINTR {
                    continue;
                }
                return;
            }
            let i = match self.procs.iter().position(|p| p.procid == pid) {
                None => continue,
                Some(i) => i,
            };
            let timevar = self.adrof("time").is_some();
            {
                let pp = &mut self.procs[i];
                pp.flags &= !(PRUNNING | PSTOPPED | PREPORTED);
                if libc::WIFSTOPPED(w) {
                    pp.flags |= PSTOPPED;
                    pp.reason = libc::WSTOPSIG(w);
                } else {
                    if pp.flags & (PTIME | PPTIME) != 0 || timevar {
                        pp.etime = now_tv();
                    }
                    pp.rusage = ru;
                    if libc::WIFSIGNALED(w) {
                        if libc::WTERMSIG(w) == libc::SIGINT {
                            pp.flags |= PINTERRUPTED;
                        } else {
                            pp.flags |= PSIGNALED;
                        }
                        if libc::WCOREDUMP(w) {
                            pp.flags |= PDUMPED;
                        }
                        pp.reason = libc::WTERMSIG(w);
                    } else {
                        pp.reason = libc::WEXITSTATUS(w);
                        if pp.reason != 0 {
                            pp.flags |= PAEXITED;
                        } else {
                            pp.flags |= PNEXITED;
                        }
                    }
                }
            }
            let job = self.procs[i].job;
            let members = self.job_members(job);
            let tlim: i64 = c2s(&self.varval("time")).trim().parse().unwrap_or(0);
            let mut jobflags = 0u64;
            let childf = self.child_flag();
            for &m in &members {
                let fp = &mut self.procs[m];
                if fp.flags & (PPTIME | PRUNNING | PSTOPPED) == 0
                    && !childf
                    && timevar
                    && (fp.rusage.ru_utime.tv_sec + fp.rusage.ru_stime.tv_sec) as i64 >= tlim
                {
                    fp.flags |= PTIME;
                }
                jobflags |= fp.flags;
            }
            self.procs[i].flags &= !PFOREGND;
            if members.len() == 1 && self.procs[i].flags & PPTIME != 0 {
                self.procs[i].flags &= !PPTIME;
                self.procs[i].flags |= PTIME;
            }
            if jobflags & (PRUNNING | PREPORTED) == 0 {
                for &m in &members {
                    if self.procs[m].flags & PSTOPPED != 0 {
                        self.procs[m].flags |= PREPORTED;
                    }
                }
                let leader = job;
                if jobflags & PSTOPPED != 0 {
                    if self.pcurrent.is_some() && self.pcurrent != Some(leader) {
                        self.pprevious = self.pcurrent;
                    }
                    self.pcurrent = Some(leader);
                } else {
                    self.pclrcurr(leader);
                }
                if jobflags & PFOREGND != 0 {
                    let lidx = self.pidx(leader);
                    let cwd_differs = match lidx.and_then(|li| self.procs[li].cwd.clone()) {
                        None => true,
                        Some(c) => c != self.dcwd_name(),
                    };
                    if !(jobflags & (PSIGNALED | PSTOPPED | PPTIME) != 0 || cwd_differs) && jobflags & PINTERRUPTED != 0 {
                        self.xputchar(('\r' as Char | QUOTE) as i32);
                        self.xputchar('\n' as i32);
                    }
                } else if jobflags & PNOTIFY != 0 || self.adrof("notify").is_some() {
                    self.xputchar(('\r' as Char | QUOTE) as i32);
                    self.xputchar('\n' as i32);
                    let uid = self.procs[i].uid;
                    self.pprint(uid, NUMBER | NAME | REASON);
                    if jobflags & PSTOPPED == 0 {
                        self.pflush(uid);
                    }
                } else if let Some(li) = self.pidx(leader) {
                    self.procs[li].flags |= PNEEDNOTE;
                    self.neednote = true;
                }
            }
        }
    }

    fn child_flag(&self) -> bool {
        self.child > 0
    }

    pub fn pnote(&mut self) {
        self.neednote = false;
        let uids: Vec<u64> = self.procs.iter().map(|p| p.uid).collect();
        for uid in uids {
            if let Some(i) = self.pidx(uid) {
                if self.procs[i].flags & PNEEDNOTE != 0 {
                    self.pchild_disabled += 1;
                    self.procs[i].flags &= !PNEEDNOTE;
                    let flags = self.pprint(uid, NUMBER | NAME | REASON);
                    if flags & (PRUNNING | PSTOPPED) == 0 {
                        self.pflush(uid);
                    }
                    self.pchild_disabled -= 1;
                }
            }
        }
    }

    /// pwait: wait for the current job.
    pub fn pwait(&mut self) {
        self.procs.retain(|p| p.procid != 0);
        if let Some(j) = self.pcurrjob {
            self.pjwait(j);
        }
    }

    pub fn pjwait(&mut self, uid: u64) {
        let job = self.leader_of(uid);
        let members = self.job_members(job);
        if members.is_empty() {
            return;
        }
        for &m in &members {
            if self.procs[m].flags & (PFOREGND | PRUNNING) == PRUNNING {
                self.xprintf("%s", &[Arg::S(b"BUG: waiting for background job!\n")]);
            }
        }
        let mut oset: libc::sigset_t = unsafe { std::mem::zeroed() };
        let mut set: libc::sigset_t = unsafe { std::mem::zeroed() };
        unsafe {
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGINT);
            libc::sigaddset(&mut set, libc::SIGCHLD);
            libc::sigprocmask(libc::SIG_BLOCK, &set, &mut oset);
        }
        let mut pause_mask = oset;
        unsafe {
            libc::sigdelset(&mut pause_mask, libc::SIGCHLD);
            libc::sigaddset(&mut pause_mask, libc::SIGINT);
        }
        let jobflags;
        let r = self.catch_reset(|s| loop {
            s.handle_pending_signals();
            let members = s.job_members(job);
            let mut jf = 0u64;
            for &m in &members {
                jf |= s.procs[m].flags;
            }
            if jf & PRUNNING == 0 {
                return jf;
            }
            unsafe { libc::sigsuspend(&pause_mask) };
        });
        unsafe { libc::sigprocmask(libc::SIG_SETMASK, &oset, std::ptr::null_mut()) };
        match r {
            Ok(j) => jobflags = j,
            Err(e) => std::panic::resume_unwind(e),
        }
        if self.tpgrp > 0 {
            unsafe { libc::tcsetpgrp(FSHTTY, self.tpgrp) };
        }
        let members = self.job_members(job);
        let leader_cwd = members.first().and_then(|&i| self.procs[i].cwd.clone());
        let cwd_differs = match &leader_cwd {
            None => true,
            Some(c) => *c != self.dcwd_name(),
        };
        if jobflags & (PSIGNALED | PSTOPPED | PTIME) != 0 || cwd_differs {
            if jobflags & PSTOPPED != 0 {
                self.xputchar('\n' as i32);
                if self.adrof("listjobs").is_some() {
                    let mut jc = vec![s2c("jobs")];
                    if eq(&self.varval("listjobs"), "long") {
                        jc.push(s2c("-l"));
                    }
                    self.dojobs(&jc);
                    self.pprint(job, SHELLDIR);
                } else {
                    self.pprint(job, AREASON | SHELLDIR);
                }
            } else {
                self.pprint(job, AREASON | SHELLDIR);
            }
        }
        if jobflags & (PINTERRUPTED | PSTOPPED) != 0
            && self.setintr
            && (self.gointr.is_none() || !eq(self.gointr.as_ref().unwrap(), "-"))
        {
            if jobflags & PSTOPPED == 0 {
                self.pflush(job);
            }
            self.pintr1(false);
        }
        let mut reason: i32 = 0;
        let members = self.job_members(job);
        for &m in &members {
            let fp = &self.procs[m];
            if !self.anyerror && fp.flags & PBRACE == 0 && (fp.flags & PPOU != 0 || fp.flags & PBACKQ != 0) {
                continue;
            }
            if fp.reason != 0 {
                reason = if fp.flags & (PSIGNALED | PINTERRUPTED) != 0 { fp.reason | META } else { fp.reason };
            }
        }
        let backq = members.first().map(|&i| self.procs[i].flags & PBACKQ != 0).unwrap_or(false);
        if reason != 0 && self.adrof("printexitvalue").is_some() && !backq {
            self.xprintf("Exit %d\n", &[Arg::I(reason as i64)]);
        }
        self.setstrstatus(s2c(&reason.to_string()));
        if reason != 0 && self.exiterr {
            self.exitstat();
        }
        self.pflush(job);
    }

    pub fn dowait(&mut self) {
        self.pjobs = true;
        let mut pause_mask: libc::sigset_t = unsafe { std::mem::zeroed() };
        let mut block_mask: libc::sigset_t = unsafe { std::mem::zeroed() };
        let mut old_mask: libc::sigset_t = unsafe { std::mem::zeroed() };
        unsafe {
            libc::sigprocmask(libc::SIG_BLOCK, std::ptr::null(), &mut pause_mask);
            libc::sigdelset(&mut pause_mask, libc::SIGCHLD);
            if self.setintr {
                libc::sigdelset(&mut pause_mask, libc::SIGINT);
            }
            libc::sigprocmask(libc::SIG_BLOCK, std::ptr::null(), &mut block_mask);
            libc::sigaddset(&mut block_mask, libc::SIGCHLD);
            libc::sigprocmask(libc::SIG_BLOCK, &block_mask, &mut old_mask);
        }
        self.handle_pending_signals();
        'lp: loop {
            let running = self.procs.iter().any(|p| p.procid != 0 && p.flags & PRUNNING != 0);
            if !running {
                break;
            }
            unsafe { libc::sigsuspend(&pause_mask) };
            let opd = self.pintr_disabled;
            self.pintr_disabled = 0;
            let gotsig = self.handle_pending_signals();
            self.pintr_disabled = opd;
            if gotsig {
                break 'lp;
            }
        }
        self.pjobs = false;
        unsafe { libc::sigprocmask(libc::SIG_SETMASK, &old_mask, std::ptr::null_mut()) };
    }

    fn pflushall(&mut self) {
        let jobs: Vec<u64> = self.procs.iter().filter(|p| p.procid != 0).map(|p| p.uid).collect();
        for j in jobs {
            if let Some(i) = self.pidx(j) {
                if self.procs[i].procid != 0 {
                    self.pflush(j);
                }
            }
        }
    }

    pub fn pflush(&mut self, uid: u64) {
        let i = match self.pidx(uid) {
            None => return,
            Some(i) => i,
        };
        if self.procs[i].procid == 0 {
            self.xprintf("%s", &[Arg::S(b"BUG: process flushed twice")]);
            return;
        }
        let job = self.procs[i].job;
        self.pclrcurr(job);
        if self.pcurrjob == Some(job) {
            self.pcurrjob = None;
        }
        let li = self.pidx(job).unwrap_or(i);
        let idx = self.procs[li].index;
        for m in self.job_members(job) {
            self.procs[m].index = 0;
            self.procs[m].procid = 0;
            self.procs[m].flags &= !PNEEDNOTE;
        }
        if idx == self.pmaxindex {
            self.pmaxindex = self.procs.iter().map(|p| p.index).max().unwrap_or(0);
        }
    }

    fn pclrcurr(&mut self, job: u64) {
        if self.pcurrent == Some(job) {
            if self.pprevious.is_some() {
                self.pcurrent = self.pprevious;
                self.pprevious = self.pgetcurr(Some(job));
            } else {
                self.pcurrent = self.pgetcurr(Some(job));
                self.pprevious = self.pgetcurr(Some(job));
            }
        } else if self.pprevious == Some(job) {
            self.pprevious = self.pgetcurr(Some(job));
        }
    }

    fn pgetcurr(&self, pp: Option<u64>) -> Option<u64> {
        let mut xp = None;
        for np in &self.procs {
            if Some(np.uid) != self.pcurrent && Some(np.uid) != pp && np.procid != 0 && np.procid == np.jobid {
                if np.flags & PSTOPPED != 0 {
                    return Some(np.uid);
                }
                if xp.is_none() {
                    xp = Some(np.uid);
                }
            }
        }
        xp
    }

    /// unparse: produce the command text for a command tree.
    pub fn unparse(&self, t: &Command) -> Str {
        let mut out = Vec::new();
        padd(&mut out, Some(t));
        out
    }

    pub fn palloc(&mut self, pid: libc::pid_t, t: &Command) {
        self.puid_seq += 1;
        let uid = self.puid_seq;
        let mut flags = (if t.dflg & F_AMPERSAND != 0 { 0 } else { PFOREGND }) | PRUNNING;
        if t.dflg & F_TIME != 0 {
            flags |= PPTIME;
        }
        if t.dflg & F_BACKQ != 0 {
            flags |= PBACKQ;
        }
        if t.dflg & F_HUP != 0 {
            flags |= PHUP;
        }
        if t.dcom.first().and_then(|w| w.first()) == Some(&('{' as Char)) {
            flags |= PBRACE;
        }
        let mut command = Vec::new();
        padd(&mut command, Some(t));
        if t.dflg & F_PIPEOUT != 0 {
            flags |= PPOU;
            if t.dflg & F_STDERR != 0 {
                flags |= PDIAG;
            }
        }
        let mut p = Proc {
            uid,
            job: uid,
            flags,
            reason: 0,
            index: 0,
            parentid: self.shpgrp,
            procid: pid,
            jobid: pid,
            btime: now_tv(),
            etime: libc::timeval { tv_sec: 0, tv_usec: 0 },
            rusage: zero_rusage(),
            command,
            cwd: None,
        };
        if let Some(cj) = self.pcurrjob.and_then(|j| self.pidx(j)) {
            let lead = &self.procs[cj];
            p.index = lead.index;
            p.job = lead.uid;
            p.jobid = lead.procid;
        } else {
            self.pcurrjob = Some(uid);
            p.cwd = Some(self.dcwd_name());
            if self.pmaxindex < BIGINDEX {
                self.pmaxindex += 1;
                p.index = self.pmaxindex;
            } else {
                let mut i = 1;
                loop {
                    if !self.procs.iter().any(|np| np.index == i) {
                        p.index = i;
                        if i > self.pmaxindex {
                            self.pmaxindex = i;
                        }
                        break;
                    }
                    i += 1;
                }
            }
            if self.pcurrent.is_none() {
                self.pcurrent = Some(uid);
            } else if self.pprevious.is_none() {
                self.pprevious = Some(uid);
            }
        }
        self.procs.insert(0, p);
    }

    pub fn psavejob(&mut self) {
        self.pholdjob = self.pcurrjob;
        self.pcurrjob = None;
    }
    pub fn prestjob(&mut self) {
        self.pcurrjob = self.pholdjob;
        self.pholdjob = None;
    }

    pub fn pendjob(&mut self) {
        if let Some(cj) = self.pcurrjob {
            if let Some(i) = self.pidx(cj) {
                if self.procs[i].flags & (PFOREGND | PSTOPPED) == 0 {
                    self.pcurrjob = None;
                    let job = self.procs[i].job;
                    let members = self.job_members(job);
                    let li = members[0];
                    self.xprintf("[%d]", &[Arg::I(self.procs[li].index as i64)]);
                    for &m in &members {
                        self.xprintf(" %d", &[Arg::I(self.procs[m].procid as i64)]);
                    }
                    self.xputchar('\n' as i32);
                }
            }
        }
        self.pholdjob = None;
        self.pcurrjob = None;
    }

    pub fn pprint(&mut self, uid: u64, flag: i32) -> u64 {
        let job = self.leader_of(uid);
        let members = self.job_members(job);
        if members.is_empty() {
            return 0;
        }
        let li = members[0];
        if members.len() == 1 && self.procs[li].flags & PPTIME != 0 {
            self.procs[li].flags &= !PPTIME;
            self.procs[li].flags |= PTIME;
        }
        let mut status: i64 = -1;
        let mut reason: i64 = -1;
        let mut jobflags = 0u64;
        let ohaderr = self.haderr;
        self.set_haderr(flag & JOBLIST == 0);
        let n = members.len();
        for (k, &pi) in members.iter().enumerate() {
            let pp = self.procs[pi].clone();
            let pcond = k != 0;
            jobflags |= pp.flags;
            let pstatus = (pp.flags & PALLSTATES) as i64;
            let linp_nonempty = !self.linbuf.is_empty();
            let mut goto_prcomd = false;
            if pcond
                && linp_nonempty
                && flag & FANCY == 0
                && ((pstatus == status && pp.reason as i64 == reason) || flag & REASON == 0)
            {
                self.xputchar(' ' as i32);
            } else {
                if pcond && !self.linbuf.is_empty() {
                    self.xputchar('\n' as i32);
                }
                if flag & NUMBER != 0 {
                    if k == 0 {
                        let mark = if Some(pp.uid) == self.pcurrent {
                            '+'
                        } else if Some(pp.uid) == self.pprevious {
                            '-'
                        } else {
                            ' '
                        };
                        let pad = if pp.index < 10 { " " } else { "" };
                        self.xprintf("[%d]%s %c ", &[Arg::I(pp.index as i64), Arg::S(pad.as_bytes()), Arg::C(mark as i64)]);
                    } else {
                        self.xprintf("       ", &[]);
                    }
                }
                if flag & FANCY != 0 {
                    self.xprintf("%7d ", &[Arg::I(pp.procid as i64)]);
                }
                if flag & (REASON | AREASON) != 0 {
                    let format = if flag & NAME != 0 { "%-30s" } else { "%s" };
                    let mut skip = false;
                    if pstatus == status {
                        if pp.reason as i64 == reason {
                            self.xprintf(format, &[Arg::S(b"")]);
                            goto_prcomd = true;
                            skip = true;
                        } else {
                            reason = pp.reason as i64;
                        }
                    } else {
                        status = pstatus;
                        reason = pp.reason as i64;
                    }
                    if !skip {
                        match status as u64 {
                            PRUNNING => self.xprintf(format, &[Arg::S(b"Running ")]),
                            PINTERRUPTED | PSTOPPED | PSIGNALED => {
                                if flag & REASON != 0
                                    || (flag & AREASON != 0
                                        && reason != libc::SIGINT as i64
                                        && (reason != libc::SIGPIPE as i64 || pp.flags & PPOU == 0))
                                {
                                    let r = pp.reason & 0o177;
                                    let s = match sig_pname(r) {
                                        Some(n) => n.to_string(),
                                        None => format!("Signal {}", r),
                                    };
                                    self.xprintf(format, &[Arg::S(s.as_bytes())]);
                                } else {
                                    reason = -1;
                                }
                            }
                            PNEXITED | PAEXITED => {
                                if flag & REASON != 0 {
                                    if pp.reason != 0 {
                                        self.xprintf("Exit %-25d", &[Arg::I(pp.reason as i64)]);
                                    } else {
                                        self.xprintf(format, &[Arg::S(b"Done")]);
                                    }
                                }
                            }
                            _ => self.xprintf("BUG: status=%-9o", &[Arg::U(status as u64)]),
                        }
                    }
                }
            }
            let _ = goto_prcomd;
            // prcomd:
            if flag & NAME != 0 {
                self.xprintf("%S", &[Arg::W(&pp.command)]);
                if pp.flags & PPOU != 0 {
                    self.xprintf(" |", &[]);
                }
                if pp.flags & PDIAG != 0 {
                    self.xprintf("&", &[]);
                }
            }
            if flag & (REASON | AREASON) != 0 && pp.flags & PDUMPED != 0 {
                self.xprintf("%s", &[Arg::S(b" (core dumped)")]);
            }
            let last = k == n - 1;
            let lcwd = self.procs[li].cwd.clone().unwrap_or_default();
            if last {
                if flag & AMPERSAND != 0 {
                    self.xprintf(" &", &[]);
                }
                if flag & JOBDIR != 0 && lcwd != self.dcwd_name() {
                    self.xprintf("%s", &[Arg::S(b" (wd: ")]);
                    self.dtildepr(&lcwd);
                    self.xprintf(")", &[]);
                }
            }
            if pp.flags & PPTIME != 0 && (status as u64) & (PSTOPPED | PRUNNING) == 0 {
                if !self.linbuf.is_empty() {
                    self.xprintf("\n\t", &[]);
                }
                let z = zero_rusage();
                self.prusage(&z, &pp.rusage, &pp.etime, &pp.btime);
            }
            if last {
                if !self.linbuf.is_empty() {
                    self.xputchar('\n' as i32);
                }
                if flag & SHELLDIR != 0 && lcwd != self.dcwd_name() {
                    self.xprintf("%s", &[Arg::S(b"(wd now: ")]);
                    let d = self.dcwd_name();
                    self.dtildepr(&d);
                    self.xprintf(")\n", &[]);
                }
            }
        }
        if jobflags & PTIME != 0 && jobflags & (PSTOPPED | PRUNNING) == 0 {
            if (jobflags as i32) & NUMBER != 0 {
                self.xprintf("       ", &[]);
            }
            self.ptprint(job);
        }
        self.set_haderr(ohaderr);
        jobflags
    }

    fn ptprint(&mut self, job: u64) {
        let members = self.job_members(job);
        let mut ru = zero_rusage();
        let mut tetime = libc::timeval { tv_sec: 0, tv_usec: 0 };
        for &m in &members {
            let p = self.procs[m].clone();
            crate::time::ruadd(&mut ru, &p.rusage);
            let diff = crate::time::tvsub(&p.etime, &p.btime);
            if crate::time::tv_gt(&diff, &tetime) {
                tetime = diff;
            }
        }
        let z = zero_rusage();
        let zt = libc::timeval { tv_sec: 0, tv_usec: 0 };
        self.prusage(&z, &ru, &tetime, &zt);
    }

    pub fn dojobs(&mut self, v: &[Str]) {
        let mut flag = NUMBER | NAME | REASON | JOBLIST;
        if self.chkstop != 0 {
            self.chkstop = 2;
        }
        if v.len() > 1 {
            if v.len() > 2 {
                if eq(&v[1], "-l") {
                    flag |= FANCY | JOBDIR;
                } else if eq(&v[1], "-Z") {
                    return;
                } else {
                    self.stderror(ERR_JOBS, &[]);
                }
            }
            flag |= FANCY | JOBDIR;
        }
        for i in 1..=self.pmaxindex {
            let found = self.procs.iter().find(|p| p.index == i && p.procid == p.jobid).map(|p| p.uid);
            if let Some(uid) = found {
                if let Some(pi) = self.pidx(uid) {
                    self.procs[pi].flags &= !PNEEDNOTE;
                }
                if self.pprint(uid, flag) & (PRUNNING | PSTOPPED) == 0 {
                    self.pflush(uid);
                }
            }
        }
    }

    pub fn dofg(&mut self, v: &[Str]) {
        self.okpcntl();
        let mut i = 1;
        loop {
            let pp = self.pfind(v.get(i).map(|x| x.as_slice()));
            if !self.pstart(pp, true) {
                self.pstart_fail(pp);
            } else {
                self.pjwait(pp);
            }
            if !(i < v.len() && i + 1 < v.len()) {
                break;
            }
            i += 1;
        }
    }

    fn pstart_fail(&mut self, pp: u64) -> ! {
        let e = strerror_last();
        let cmd = if let Some(i) = self.pidx(pp) {
            self.procs[i].procid = 0;
            self.procs[i].command.clone()
        } else {
            Vec::new()
        };
        let cb = c2bytes(&cmd);
        self.stderror(ERR_NAME | ERR_BADJOB, &[Arg::S(&cb), Arg::S(e.as_bytes())]);
    }

    pub fn dofg1(&mut self, v: &[Str]) {
        self.okpcntl();
        let pp = self.pfind(Some(&v[0]));
        if !self.pstart(pp, true) {
            self.pstart_fail(pp);
        }
        self.pjwait(pp);
    }

    pub fn dobg(&mut self, v: &[Str]) {
        self.okpcntl();
        let mut i = 1;
        loop {
            let pp = self.pfind(v.get(i).map(|x| x.as_slice()));
            if !self.pstart(pp, false) {
                self.pstart_fail(pp);
            }
            if !(i < v.len() && i + 1 < v.len()) {
                break;
            }
            i += 1;
        }
    }

    pub fn dobg1(&mut self, v: &[Str]) {
        let pp = self.pfind(Some(&v[0]));
        if !self.pstart(pp, false) {
            self.pstart_fail(pp);
        }
    }

    pub fn dostop(&mut self, v: &[Str]) {
        self.pkill(&v[1..], libc::SIGSTOP);
    }

    pub fn dokill(&mut self, v: &[Str]) {
        let mut i = 1;
        let signum: i32;
        if i < v.len() && v[i].first() == Some(&('-' as Char)) {
            if v[i].get(1) == Some(&('l' as Char)) {
                let mut len = 0usize;
                let th = self.term_h() as usize;
                for s in 0..=64 {
                    if let Some(name) = sig_iname(s) {
                        len += name.len() + 1;
                        if len >= th.saturating_sub(1) {
                            self.xputchar('\n' as i32);
                            len = name.len() + 1;
                        }
                        self.xprintf("%s ", &[Arg::S(name.as_bytes())]);
                    }
                }
                self.xputchar('\n' as i32);
                return;
            }
            let mut sigptr: Str = v[i][1..].to_vec();
            if v[i].get(1) == Some(&('s' as Char)) {
                if i + 1 < v.len() {
                    i += 1;
                    sigptr = v[i].clone();
                } else {
                    self.stderror(ERR_NAME | ERR_TOOFEW, &[]);
                }
            }
            if sigptr.first().map(|&c| is_digit(c)).unwrap_or(false) {
                let s = c2s(&sigptr);
                let n = parse_c_ulong(&s);
                match n {
                    Some(n) if (0..=63).contains(&n) => signum = n as i32,
                    _ => self.stderror(ERR_NAME | ERR_BADSIG, &[]),
                }
            } else {
                let s = c2s(&sigptr);
                match SIGNALS.iter().find(|x| x.1 == s) {
                    Some(x) => signum = x.0,
                    None => {
                        self.setname(&s);
                        self.stderror(ERR_NAME | ERR_UNKSIG, &[]);
                    }
                }
            }
            i += 1;
        } else {
            signum = libc::SIGTERM;
        }
        self.pkill(&v[i..], signum);
    }

    fn pkill(&mut self, v: &[Str], signum: i32) {
        let mut vv: Vec<Str> = v.to_vec();
        for w in vv.iter_mut() {
            if w.first() == Some(&('%' as Char)) {
                quote(w);
            }
        }
        let globbed = self.glob_all_or_error(&vv);
        self.pchild_disabled += 1;
        let mut err1 = 0;
        let r = self.catch_reset(|s| {
            for cp in &globbed {
                if cp.first() == Some(&('%' as Char)) {
                    let pp = s.pfind(Some(cp));
                    let job = s.leader_of(pp);
                    let mut jobflags = 0u64;
                    for m in s.job_members(job) {
                        jobflags |= s.procs[m].flags;
                    }
                    match signum {
                        libc::SIGSTOP | libc::SIGTSTP | libc::SIGTTIN | libc::SIGTTOU => {
                            if jobflags & PRUNNING == 0 {
                                s.xprintf("%S: Already suspended\n", &[Arg::W(cp)]);
                                err1 += 1;
                                continue;
                            }
                        }
                        libc::SIGCONT => {
                            if !s.pstart(pp, false) {
                                s.pstart_fail(pp);
                            }
                            continue;
                        }
                        _ => {}
                    }
                    let jobid = s.pidx(job).map(|i| s.procs[i].jobid).unwrap_or(0);
                    if unsafe { libc::killpg(jobid, signum) } < 0 {
                        let e = strerror_last();
                        s.xprintf("%S: %s\n", &[Arg::W(cp), Arg::S(e.as_bytes())]);
                        err1 += 1;
                    }
                    if signum == libc::SIGTERM || signum == libc::SIGHUP {
                        unsafe { libc::killpg(jobid, libc::SIGCONT) };
                    }
                } else if !(cp.first().map(|&c| is_digit(c)).unwrap_or(false) || cp.first() == Some(&('-' as Char))) {
                    s.stderror(ERR_NAME | ERR_JOBARGS, &[]);
                } else {
                    let st = c2s(cp);
                    let pid: libc::pid_t = match st.parse::<i64>() {
                        Ok(p) => p as libc::pid_t,
                        Err(_) => s.stderror(ERR_NAME | ERR_JOBARGS, &[]),
                    };
                    if unsafe { libc::kill(pid, signum) } < 0 {
                        let e = strerror_last();
                        s.xprintf("%d: %s\n", &[Arg::I(pid as i64), Arg::S(e.as_bytes())]);
                        err1 += 1;
                        continue;
                    }
                    if signum == libc::SIGTERM || signum == libc::SIGHUP {
                        unsafe { libc::kill(pid, libc::SIGCONT) };
                    }
                }
            }
        });
        self.pchild_disabled -= 1;
        if let Err(e) = r {
            std::panic::resume_unwind(e);
        }
        if err1 > 0 {
            self.stderror(ERR_SILENT, &[]);
        }
    }

    pub fn pstart(&mut self, pp: u64, foregnd: bool) -> bool {
        self.pchild_disabled += 1;
        let job = self.leader_of(pp);
        for m in self.job_members(job) {
            let np = &mut self.procs[m];
            if np.flags & (PRUNNING | PSTOPPED) != 0 {
                np.flags |= PRUNNING;
                np.flags &= !PSTOPPED;
                if foregnd {
                    np.flags |= PFOREGND;
                } else {
                    np.flags &= !PFOREGND;
                }
            }
        }
        if !foregnd {
            self.pclrcurr(job);
        }
        self.pprint(job, if foregnd { NAME | JOBDIR } else { NUMBER | NAME | AMPERSAND });
        let jobid = self.pidx(job).map(|i| self.procs[i].jobid).unwrap_or(0);
        if foregnd {
            let cmd = self.pidx(job).map(|i| self.procs[i].command.clone()).unwrap_or_default();
            self.job_cmd(&cmd);
        }
        let mut rv = 0;
        if foregnd {
            rv = unsafe { libc::tcsetpgrp(FSHTTY, jobid) };
        }
        if rv != -1 {
            rv = unsafe { libc::killpg(jobid, libc::SIGCONT) };
        }
        self.pchild_disabled -= 1;
        rv != -1
    }

    pub fn panystop(&mut self, neednl: bool) {
        self.chkstop = 2;
        if self.procs.iter().any(|p| p.flags & PSTOPPED != 0) {
            let s: &[u8] = if neednl { b"\n" } else { b"" };
            self.stderror(ERR_STOPPED, &[Arg::S(s)]);
        }
    }

    pub fn pfind(&mut self, cp: Option<&[Char]>) -> u64 {
        let cp: Str = match cp {
            None => {
                return match self.pcurrent {
                    None => self.stderror(ERR_NAME | ERR_JOBCUR, &[]),
                    Some(p) => p,
                }
            }
            Some(c) => stripped(c),
        };
        if cp.len() <= 1 || eq(&cp, "%%") || eq(&cp, "%+") {
            return match self.pcurrent {
                None => self.stderror(ERR_NAME | ERR_JOBCUR, &[]),
                Some(p) => p,
            };
        }
        if eq(&cp, "%-") || eq(&cp, "%#") {
            return match self.pprevious {
                None => self.stderror(ERR_NAME | ERR_JOBPREV, &[]),
                Some(p) => p,
            };
        }
        if is_digit(cp[1]) {
            let idx: i32 = atoi(&c2s(&cp[1..]));
            for p in &self.procs {
                if p.index == idx && p.procid == p.jobid {
                    return p.uid;
                }
            }
            self.stderror(ERR_NAME | ERR_NOSUCHJOB, &[]);
        }
        let mut np: Option<u64> = None;
        let procs = self.procs.clone();
        for p in &procs {
            if p.procid == p.jobid {
                let m = if cp[1] == '?' as Char {
                    let pat = &cp[2..];
                    (0..p.command.len()).any(|k| p.command[k..].starts_with(pat))
                } else {
                    p.command.starts_with(&cp[1..])
                };
                if m {
                    if np.is_some() {
                        self.stderror(ERR_NAME | ERR_AMBIG, &[]);
                    }
                    np = Some(p.uid);
                }
            }
        }
        if let Some(n) = np {
            return n;
        }
        self.stderror(ERR_NAME | if cp[1] == '?' as Char { ERR_JOBPAT } else { ERR_NOSUCHJOB }, &[]);
    }

    pub fn donotify(&mut self, v: &[Str]) {
        let pp = self.pfind(v.get(1).map(|x| x.as_slice()));
        if let Some(i) = self.pidx(pp) {
            self.procs[i].flags |= PNOTIFY;
        }
    }

    /// pfork: fork, set up the child side.
    pub fn pfork(&mut self, t: &Command, wanttty: i32) -> libc::pid_t {
        let mut ignint = false;
        if self.setintr {
            ignint = (self.tpgrp == -1 && t.dflg & F_NOINTERRUPT != 0)
                || self.gointr.as_ref().map(|g| eq(g, "-")).unwrap_or(false);
        }
        if self.child == 16 {
            self.stderror(ERR_NESTING, &[Arg::I(16)]);
        }
        if wanttty < 0 {
            self.pchild_disabled += 1;
        }
        self.flush();
        let pid;
        loop {
            let p = unsafe { libc::fork() };
            if p == -1 {
                if !self.setintr {
                    unsafe { libc::sleep(5) };
                    continue;
                }
                self.stderror(ERR_NOPROC, &[]);
            }
            pid = p;
            break;
        }
        if pid == 0 {
            self.pchild_disabled = 0;
            crate::sig::clear_pending();
            self.settimes();
            let pgrp = match self.pcurrjob.and_then(|j| self.pidx(j)) {
                Some(i) => self.procs[i].jobid,
                None => unsafe { libc::getpid() },
            };
            self.pflushall();
            self.pcurrjob = None;
            self.child += 1;
            unsafe {
                if self.setintr {
                    self.setintr = false;
                    libc::signal(libc::SIGINT, if ignint { libc::SIG_IGN } else { libc::SIG_DFL });
                    libc::signal(libc::SIGQUIT, if ignint { libc::SIG_IGN } else { libc::SIG_DFL });
                    if wanttty >= 0 {
                        libc::signal(libc::SIGTSTP, libc::SIG_DFL);
                        libc::signal(libc::SIGTTIN, libc::SIG_DFL);
                        libc::signal(libc::SIGTTOU, libc::SIG_DFL);
                    }
                    libc::sigaction(libc::SIGTERM, &self.parterm, std::ptr::null_mut());
                } else if self.tpgrp == -1 && t.dflg & F_NOINTERRUPT != 0 {
                    libc::signal(libc::SIGINT, libc::SIG_IGN);
                    libc::signal(libc::SIGQUIT, libc::SIG_IGN);
                }
            }
            self.pgetty(wanttty, pgrp);
            unsafe {
                if t.dflg & F_NOHUP != 0 {
                    libc::signal(libc::SIGHUP, libc::SIG_IGN);
                }
                if t.dflg & F_NICE != 0 {
                    let nval = t.nice;
                    *errno_ptr() = 0;
                    let oval = libc::getpriority(libc::PRIO_PROCESS, 0);
                    if oval == -1 && *errno_ptr() != 0 {
                        let e = strerror_last();
                        self.stderror(ERR_SYSTEM, &[Arg::S(b"getpriority"), Arg::S(e.as_bytes())]);
                    }
                    if libc::setpriority(libc::PRIO_PROCESS, 0, nval + oval) == -1 && *errno_ptr() != 0 {
                        let e = strerror_last();
                        self.stderror(ERR_SYSTEM, &[Arg::S(b"setpriority"), Arg::S(e.as_bytes())]);
                    }
                }
            }
        } else {
            if wanttty >= 0 {
                let mut pgrp = match self.pcurrjob.and_then(|j| self.pidx(j)) {
                    Some(i) => self.procs[i].jobid,
                    None => pid,
                };
                unsafe {
                    if libc::setpgid(pid, pgrp) == -1 && *errno_ptr() == libc::EPERM {
                        self.pcurrjob = None;
                        pgrp = pid;
                        libc::setpgid(pid, pgrp);
                    }
                }
            }
            self.palloc(pid, t);
            if wanttty < 0 {
                self.pchild_disabled -= 1;
            }
        }
        pid
    }

    fn okpcntl(&mut self) {
        if self.tpgrp == -1 {
            self.stderror(ERR_JOBCONTROL, &[]);
        }
        if self.tpgrp == 0 {
            self.stderror(ERR_JOBCTRLSUB, &[]);
        }
    }

    fn setttypgrp(&mut self, pgrp: libc::pid_t) {
        unsafe {
            if libc::tcgetpgrp(FSHTTY) != pgrp {
                let mut old: libc::sigaction = std::mem::zeroed();
                libc::sigaction(libc::SIGTTOU, std::ptr::null(), &mut old);
                libc::signal(libc::SIGTTOU, libc::SIG_IGN);
                libc::tcsetpgrp(FSHTTY, pgrp);
                libc::sigaction(libc::SIGTTOU, &old, std::ptr::null_mut());
            }
        }
    }

    pub fn pgetty(&mut self, mut wanttty: i32, mut pgrp: libc::pid_t) {
        let mut oset: libc::sigset_t = unsafe { std::mem::zeroed() };
        if wanttty > 0 {
            unsafe {
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                libc::sigaddset(&mut set, libc::SIGTSTP);
                libc::sigaddset(&mut set, libc::SIGTTIN);
                libc::sigprocmask(libc::SIG_BLOCK, &set, &mut oset);
            }
        }
        if wanttty >= 0 {
            unsafe {
                if libc::setpgid(0, pgrp) == -1 {
                    pgrp = libc::getpid();
                    if libc::setpgid(0, pgrp) == -1 {
                        let e = strerror_last();
                        self.stderror(ERR_SYSTEM, &[Arg::S(b"setpgid child:\n"), Arg::S(e.as_bytes())]);
                    }
                    wanttty = pgrp;
                }
            }
        }
        if wanttty > 0 {
            self.setttypgrp(pgrp);
            unsafe { libc::sigprocmask(libc::SIG_SETMASK, &oset, std::ptr::null_mut()) };
        }
        if self.tpgrp > 0 {
            self.tpgrp = 0;
        }
    }

    /// Kill all processes marked for hup'ing (from xexit).
    pub fn hup_marked(&mut self) {
        let mypid = unsafe { libc::getpid() };
        let jobs: Vec<u64> = self.procs.iter().filter(|p| p.uid == p.job).map(|p| p.uid).collect();
        for j in jobs {
            for m in self.job_members(j) {
                let np = &self.procs[m];
                if np.flags & PHUP != 0 && np.jobid != self.shpgrp && np.parentid == mypid {
                    if unsafe { libc::killpg(np.jobid, libc::SIGHUP) } != -1 {
                        unsafe { libc::killpg(np.jobid, libc::SIGCONT) };
                        break;
                    }
                }
            }
        }
    }
}

fn pads(out: &mut Str, cp: &[Char]) {
    let cp = if cp.first() == Some(&QUOTE) { &cp[1..] } else { cp };
    out.extend_from_slice(cp);
}

fn padd(out: &mut Str, t: Option<&Command>) {
    let t = match t {
        None => return,
        Some(t) => t,
    };
    match t.dtyp {
        NODE_PAREN => {
            pads(out, &s2c("( "));
            padd(out, t.dspr.as_deref());
            pads(out, &s2c(" )"));
        }
        NODE_COMMAND => {
            for (i, a) in t.dcom.iter().enumerate() {
                pads(out, a);
                if i + 1 < t.dcom.len() {
                    pads(out, &s2c(" "));
                }
            }
        }
        NODE_OR | NODE_AND | NODE_PIPE | NODE_LIST => {
            padd(out, t.dcar.as_deref());
            let sep = match t.dtyp {
                NODE_OR => " || ",
                NODE_AND => " && ",
                NODE_PIPE => " | ",
                _ => "; ",
            };
            pads(out, &s2c(sep));
            padd(out, t.dcdr.as_deref());
            return;
        }
        _ => {}
    }
    if t.dflg & F_PIPEIN == 0 {
        if let Some(l) = &t.dlef {
            pads(out, &s2c(if t.dflg & F_READ != 0 { " << " } else { " < " }));
            pads(out, l);
        }
    }
    if t.dflg & F_PIPEOUT == 0 {
        if let Some(r) = &t.drit {
            pads(out, &s2c(if t.dflg & F_APPEND != 0 { " >>" } else { " >" }));
            if t.dflg & F_STDERR != 0 {
                pads(out, &s2c("&"));
            }
            pads(out, &s2c(" "));
            pads(out, r);
        }
    }
}

pub fn atoi(s: &str) -> i32 {
    let cs = std::ffi::CString::new(s).unwrap_or_default();
    unsafe { libc::atoi(cs.as_ptr()) }
}

fn parse_c_ulong(s: &str) -> Option<i64> {
    // strtoul with base 0: handles 0x, 0 prefix
    let (digits, radix) = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        (h, 16)
    } else if s.len() > 1 && s.starts_with('0') {
        (&s[1..], 8)
    } else {
        (s, 10)
    };
    i64::from_str_radix(digits, radix).ok()
}
