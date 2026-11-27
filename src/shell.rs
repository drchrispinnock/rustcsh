//! Global shell state (the C globals), error handling (sh.err.c), output
//! (sh.print.c), descriptor helpers (sh.misc.c) and the main loop (sh.c).
use crate::chars::*;
use crate::dol::DolState;
use crate::errors::*;
use crate::exec::HashState;
use crate::func::Whyle;
use crate::hist::Hist;
use crate::lex::{Ain, Aret, Excl};
use crate::printf::{doprnt, Arg};
use crate::proc::Proc;
use crate::set::*;
use std::rc::Rc;

pub const FSHTTY: i32 = 15;
pub const FSHIN: i32 = 16;
pub const FSHOUT: i32 = 17;
pub const FSHDIAG: i32 = 18;
pub const FOLDSTD: i32 = 19;
pub const FSAFE: i32 = 2;

pub const SYM_IGNORE: i32 = 1;
pub const SYM_EXPAND: i32 = 2;
pub const SYM_CHASE: i32 = 3;

pub const CHAR_EOF: Char = 0xFFFF_FFFE;

pub const PATH_TCSHELL: &str = "/usr/local/bin/tcsh";
pub const PATH_BSHELL: &str = "/bin/sh";
pub const PATH_DOTCSHRC: &str = "/etc/csh.cshrc";
pub const PATH_DOTLOGIN: &str = "/etc/csh.login";
pub const PATH_DOTLOGOUT: &str = "/etc/csh.logout";
pub const PATH_DEFPATH: &str = "/usr/bin:/bin";

/// Marker payload for the error unwind (C's longjmp to reslab).
pub struct Reset;

/// MB_CUR_MAX: a macro over a libc-private hook, spelled differently per libc.
#[cfg(target_vendor = "apple")]
pub fn mb_cur_max() -> i32 {
    extern "C" {
        fn ___mb_cur_max() -> libc::c_int;
    }
    unsafe { ___mb_cur_max() }
}
#[cfg(not(target_vendor = "apple"))]
pub fn mb_cur_max() -> i32 {
    extern "C" {
        fn __ctype_get_mb_cur_max() -> libc::size_t;
    }
    unsafe { __ctype_get_mb_cur_max() as i32 }
}

/// `errno`: a macro over a per-libc accessor.
#[cfg(any(target_vendor = "apple", target_os = "freebsd", target_os = "dragonfly"))]
pub unsafe fn errno_ptr() -> *mut libc::c_int {
    libc::__error()
}
#[cfg(not(any(target_vendor = "apple", target_os = "freebsd", target_os = "dragonfly")))]
pub unsafe fn errno_ptr() -> *mut libc::c_int {
    libc::__errno_location()
}

pub fn setlocale_all() {
    unsafe {
        libc::setlocale(libc::LC_ALL, b"\0".as_ptr() as *const libc::c_char);
        libc::setlocale(libc::LC_COLLATE, b"\0".as_ptr() as *const libc::c_char);
        libc::setlocale(libc::LC_CTYPE, b"\0".as_ptr() as *const libc::c_char);
    }
}

pub fn close_on_exec(fd: i32, on: bool) {
    if fd < 0 {
        return;
    }
    unsafe {
        libc::fcntl(fd, libc::F_SETFD, if on { libc::FD_CLOEXEC } else { 0 });
    }
}

pub fn strerror_of_errno(e: i32) -> String {
    unsafe {
        let p = libc::strerror(e);
        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}
pub fn strerror_last() -> String {
    strerror_of_errno(unsafe { *errno_ptr() })
}
pub fn strerror_of(e: &std::io::Error) -> String {
    strerror_of_errno(e.raw_os_error().unwrap_or(0))
}

pub struct SavedState {
    insource: bool,
    shin: i32,
    oldstd: i32,
    shout: i32,
    shdiag: i32,
    intty: bool,
    whyles: Vec<Whyle>,
    gointr: Option<Str>,
    arginp: Option<(Str, usize)>,
    arginp_done: bool,
    evalp: Option<(usize, usize)>,
    evalvec: Option<Rc<Vec<Str>>>,
    evalvec_pos: usize,
    evalvec_done: bool,
    alvecp: Option<(usize, usize)>,
    alvec: Option<Rc<Vec<Str>>>,
    alvec_pos: usize,
    onelflg: i32,
    enterhist: i32,
    justpr: i32,
    hist: Char,
    cantell: bool,
    fbuf: Vec<Char>,
    fseekp: usize,
    inpartial: Vec<u8>,
    aret: Aret,
    peekread: Char,
    argv: Option<Vec<Str>>,
    av_given: bool,
}

pub struct Shell {
    // --- input / lexer
    pub peekc: Char,
    pub peekd: Char,
    pub peekread: Char,
    pub excl: Excl,
    pub labuf: Str,
    pub lap: usize,
    pub hadhist: bool,
    pub hleft: i32,
    pub histline: Str,
    pub histvalid: bool,
    pub lhsb: Str,
    pub slhs: Str,
    pub rhsb: Str,
    pub quesarg: i32,
    pub lineloc: Ain,
    pub postcmd_active: bool,
    pub enterhist: i32,
    pub htime: i64,
    pub hist: Char,
    pub histsub: Char,
    pub intty: bool,
    pub onelflg: i32,
    pub bslash_quote: bool,
    pub paraml: Vec<Str>,
    pub alhist: Option<Rc<Vec<Str>>>,
    pub eventno: i32,
    pub lastev: i32,
    pub histlist: Vec<Hist>,
    pub justpr: i32,
    pub aret: Aret,
    pub alvec: Option<Rc<Vec<Str>>>,
    pub alvec_pos: usize,
    pub alvecp: Option<(usize, usize)>,
    pub arun: bool,
    pub evalvec: Option<Rc<Vec<Str>>>,
    pub evalvec_pos: usize,
    pub evalp: Option<(usize, usize)>,
    pub evalvec_done: bool,
    pub arginp: Option<(Str, usize)>,
    pub arginp_done: bool,
    pub fbuf: Vec<Char>,
    pub fseekp: usize,
    pub inpartial: Vec<u8>,
    pub shin: i32,
    pub shout: i32,
    pub shdiag: i32,
    pub oldstd: i32,
    pub shin_closed: bool,
    pub doneinp: bool,
    pub sincereal: i32,
    pub numeof: i32,
    pub chkstop: i32,
    pub loginsh: bool,
    pub progname: String,
    pub editing: bool,
    pub noediting: bool,
    pub cantell: bool,
    pub whyles: Vec<Whyle>,
    // --- errors
    pub seterr: Option<Vec<u8>>,
    pub bname: String,
    pub haderr: bool,
    pub didfds: bool,
    pub exitset: i32,
    pub exiterr: bool,
    pub child: i32,
    pub anyerror: bool,
    pub handle_interrupt: i32,
    // --- history
    pub histlen: i32,
    pub hist_lit: bool,
    pub output_raw: bool,
    pub xlate_cr: bool,
    pub phup_disabled: bool,
    // --- variables
    pub shvhed: VarTable,
    pub aliases: VarTable,
    pub str_environ: Vec<Str>,
    pub prch: Char,
    pub prchroot: Char,
    pub tcsh: bool,
    pub no_clobber: i32,
    pub symlinks: i32,
    pub vimode: bool,
    pub compat_expr: bool,
    pub implicit_cd: i32,
    pub cdtohome: bool,
    // --- dol / glob
    pub dol: DolState,
    pub backpid: libc::pid_t,
    pub doldol: Str,
    pub dolzero: bool,
    pub ffile: Option<Str>,
    pub inheredoc: bool,
    pub tilde_cache: Vec<(Str, Str)>,
    // --- processes
    pub procs: Vec<Proc>,
    pub puid_seq: u64,
    pub pcurrent: Option<u64>,
    pub pprevious: Option<u64>,
    pub pcurrjob: Option<u64>,
    pub pholdjob: Option<u64>,
    pub pmaxindex: i32,
    pub neednote: bool,
    pub pchild_disabled: i32,
    pub pintr_disabled: i32,
    pub alrmcatch_disabled: bool,
    pub pjobs: bool,
    pub tpgrp: libc::pid_t,
    pub opgrp: libc::pid_t,
    pub shpgrp: libc::pid_t,
    pub mainpid: libc::pid_t,
    pub setintr: bool,
    pub insource: bool,
    pub gointr: Option<Str>,
    pub parterm: libc::sigaction,
    pub parintr: libc::sigaction,
    pub parintr_ign: bool,
    pub nosigchld: bool,
    pub csigset: libc::sigset_t,
    // --- exec
    pub exerr: Option<String>,
    pub expath: Option<Str>,
    pub havhash: bool,
    pub hs: HashState,
    pub uid: libc::uid_t,
    pub euid: libc::uid_t,
    pub gid: libc::gid_t,
    pub egid: libc::gid_t,
    pub is1atty: bool,
    pub is2atty: bool,
    pub isoutatty: bool,
    pub isdiagatty: bool,
    pub intact: bool,
    pub noexec: bool,
    pub fast: bool,
    pub mflag: bool,
    pub prompt: bool,
    // --- time
    pub time0: libc::timeval,
    pub ru0: libc::rusage,
    pub seconds0: i64,
    pub t_period: i64,
    // --- dirs
    pub dring: Vec<Str>,
    pub dcwd: usize,
    pub printd: bool,
    pub bequiet: bool,
    // --- prompt / special aliases
    pub oprompt: Option<(Str, Option<String>)>,
    pub prompt_str: Str,
    pub rprompt_str: Str,
    pub print_prompt_did_ding: bool,
    pub precmd_active: bool,
    pub cwdcmd_active: bool,
    pub beepcmd_active: bool,
    pub periodic_active: bool,
    pub jobcmd_active: bool,
    // --- search
    pub stype: i32,
    pub sgoal: Option<Str>,
    pub zlast: i32,
    // --- output
    pub linbuf: Vec<u8>,
    pub lbuffed: bool,
    // --- misc
    pub record_done: bool,
    pub phup_again: bool,
    pub completions: VarTable,
    pub color_context_ls: bool,
    pub colors: crate::lsf::Colors,
    pub ls_colors: Option<Str>,
    pub lscolors: Option<Str>,
    pub sched: Vec<(i64, Vec<Str>)>,
    pub chktim: i64,
    pub err_reset: bool,
    pub inputbuf: Str,
    pub alist: Vec<Str>,
    pub term_h_val: i32,
    pub ed: crate::editor::Ed,
    pub comp_suffix: Option<Option<Char>>,
    pub term: crate::term::TermState,
    pub pending_reset: bool,
    pub watch: crate::who::WatchState,
    pub alm_fun: crate::sig::AlmFun,
    pub sched_count: i64,
}

impl Shell {
    pub fn new() -> Shell {
        Shell {
            peekc: 0,
            peekd: 0,
            peekread: 0,
            excl: Excl::default(),
            labuf: Vec::new(),
            lap: 0,
            hadhist: false,
            hleft: 0,
            histline: Vec::new(),
            histvalid: false,
            lhsb: Vec::new(),
            slhs: Vec::new(),
            rhsb: Vec::new(),
            quesarg: -1,
            lineloc: Ain::File(0),
            postcmd_active: false,
            enterhist: 0,
            htime: 0,
            hist: '!' as Char,
            histsub: '^' as Char,
            intty: false,
            onelflg: 0,
            bslash_quote: false,
            paraml: Vec::new(),
            alhist: None,
            eventno: 0,
            lastev: 0,
            histlist: Vec::new(),
            justpr: 0,
            aret: Aret::F,
            alvec: None,
            alvec_pos: 0,
            alvecp: None,
            arun: false,
            evalvec: None,
            evalvec_pos: 0,
            evalp: None,
            evalvec_done: false,
            arginp: None,
            arginp_done: false,
            fbuf: Vec::new(),
            fseekp: 0,
            inpartial: Vec::new(),
            shin: 0,
            shout: 1,
            shdiag: 2,
            oldstd: 0,
            shin_closed: false,
            doneinp: false,
            sincereal: 0,
            numeof: 0,
            chkstop: 0,
            loginsh: false,
            progname: "tcsh".to_string(),
            editing: false,
            noediting: false,
            cantell: false,
            whyles: Vec::new(),
            seterr: None,
            bname: String::new(),
            haderr: false,
            didfds: false,
            exitset: 0,
            exiterr: false,
            child: 0,
            anyerror: true,
            handle_interrupt: 0,
            histlen: 0,
            hist_lit: false,
            output_raw: false,
            xlate_cr: false,
            phup_disabled: false,
            shvhed: VarTable::new(),
            aliases: VarTable::new(),
            str_environ: Vec::new(),
            prch: '>' as Char,
            prchroot: '#' as Char,
            tcsh: true,
            no_clobber: 0,
            symlinks: 0,
            vimode: false,
            compat_expr: false,
            implicit_cd: 0,
            cdtohome: false,
            dol: DolState::default(),
            backpid: 0,
            doldol: Vec::new(),
            dolzero: false,
            ffile: None,
            inheredoc: false,
            tilde_cache: Vec::new(),
            procs: Vec::new(),
            puid_seq: 0,
            pcurrent: None,
            pprevious: None,
            pcurrjob: None,
            pholdjob: None,
            pmaxindex: 0,
            neednote: false,
            pchild_disabled: 0,
            pintr_disabled: 0,
            alrmcatch_disabled: false,
            pjobs: false,
            tpgrp: -1,
            opgrp: -1,
            shpgrp: 0,
            mainpid: 0,
            setintr: false,
            insource: false,
            gointr: None,
            parterm: unsafe { std::mem::zeroed() },
            parintr: unsafe { std::mem::zeroed() },
            parintr_ign: false,
            nosigchld: false,
            csigset: unsafe { std::mem::zeroed() },
            exerr: None,
            expath: None,
            havhash: false,
            hs: HashState::default(),
            uid: 0,
            euid: 0,
            gid: 0,
            egid: 0,
            is1atty: false,
            is2atty: false,
            isoutatty: false,
            isdiagatty: false,
            intact: false,
            noexec: false,
            fast: false,
            mflag: false,
            prompt: true,
            time0: libc::timeval { tv_sec: 0, tv_usec: 0 },
            ru0: unsafe { std::mem::zeroed() },
            seconds0: 0,
            t_period: 0,
            dring: Vec::new(),
            dcwd: 0,
            printd: false,
            bequiet: false,
            oprompt: None,
            prompt_str: Vec::new(),
            rprompt_str: Vec::new(),
            print_prompt_did_ding: false,
            precmd_active: false,
            cwdcmd_active: false,
            beepcmd_active: false,
            periodic_active: false,
            jobcmd_active: false,
            stype: 0,
            sgoal: None,
            zlast: 0,
            linbuf: Vec::new(),
            lbuffed: true,
            record_done: false,
            phup_again: false,
            completions: VarTable::new(),
            color_context_ls: false,
            colors: crate::lsf::Colors::default(),
            ls_colors: None,
            lscolors: None,
            sched: Vec::new(),
            chktim: 0,
            err_reset: false,
            inputbuf: Vec::new(),
            alist: Vec::new(),
            term_h_val: 0,
            ed: crate::editor::Ed::default(),
            comp_suffix: None,
            term: crate::term::TermState::default(),
            pending_reset: false,
            watch: crate::who::WatchState::default(),
            alm_fun: crate::sig::AlmFun::None,
            sched_count: 0,
        }
    }

    // =================================================================
    // Error handling
    // =================================================================

    /// Run `f`, catching error unwinds (C setexit/longjmp).
    pub fn catch_reset<R>(&mut self, f: impl FnOnce(&mut Shell) -> R) -> Result<R, Box<dyn std::any::Any + Send>> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || f(self)))
    }

    pub fn reset(&mut self) -> ! {
        std::panic::resume_unwind(Box::new(Reset));
    }

    pub fn setname(&mut self, s: &str) {
        self.bname = s.to_string();
    }

    fn format_err(&self, id: u32, args: &[Arg]) -> Vec<u8> {
        let mut id = id;
        if id as usize >= ELST.len() {
            id = ERR_INVALID;
        }
        let mut out = Vec::new();
        doprnt(&mut |c| out.push(c as u8), ELST[id as usize].as_bytes(), args);
        out
    }

    pub fn seterror(&mut self, id: u32, args: &[Arg]) {
        if self.seterr.is_none() {
            let s = self.format_err(id, args);
            self.seterr = Some(s);
        }
    }

    pub fn stderror(&mut self, id: u32, args: &[Arg]) -> ! {
        if std::env::var_os("TCSH_RS_DEBUG").is_some() {
            let m = format!("stderror({:x}) at:\n{}\n", id, std::backtrace::Backtrace::force_capture());
            unsafe { libc::write(self.shdiag, m.as_ptr() as *const libc::c_void, m.len()) };
        }
        let flags = id & ERR_FLAGS;
        let id = id & !ERR_FLAGS;
        if flags & ERR_SILENT == 0 {
            self.flush();
            self.set_haderr(true);
            if self.enterhist != 0 {
                self.xprintf("Can't load history: ", &[]);
            }
            if flags & ERR_NAME != 0 {
                let b = self.bname.clone();
                self.xprintf("%s: ", &[Arg::S(b.as_bytes())]);
            }
            if flags & ERR_OLD != 0 {
                let s = self.seterr.clone().unwrap_or_default();
                self.xprintf("%s.\n", &[Arg::S(&s)]);
            } else {
                let s = self.format_err(id, args);
                self.xprintf("%s", &[Arg::S(&s)]);
                self.xprintf(".\n", &[]);
            }
        }
        self.seterr = None;
        self.fixerror();
        self.err_reset = true;
        self.reset();
    }

    pub fn fixerror(&mut self) {
        self.didfds = false;
        if self.exitset == 0 || self.exiterr || self.child > 0 {
            self.xexit(1);
        }
        self.btoeof();
        self.setstatus(1);
        if self.tpgrp > 0 {
            unsafe { libc::tcsetpgrp(FSHTTY, self.tpgrp) };
        }
    }

    pub fn udvar(&mut self, name: &[Char]) -> ! {
        self.setname(&c2s(name));
        self.stderror(ERR_NAME | ERR_UNDVAR, &[]);
    }

    // =================================================================
    // Status
    // =================================================================
    pub fn setstatus(&mut self, n: i32) {
        let v = s2c(if n != 0 { "1" } else { "0" });
        self.setv("status", v, VAR_READWRITE | VAR_NOERROR);
    }
    pub fn setstrstatus(&mut self, s: Str) {
        self.setv("status", s, VAR_READWRITE | VAR_NOERROR);
    }
    pub fn getstatus(&mut self) -> i64 {
        let v = self.varval("status");
        self.getn(&v)
    }

    // =================================================================
    // Output (sh.print.c)
    // =================================================================
    pub fn set_haderr(&mut self, v: bool) {
        if self.haderr != v {
            self.flush();
        }
        self.haderr = v;
    }

    pub fn xprintf(&mut self, fmt: &str, args: &[Arg]) {
        let mut tmp: Vec<i32> = Vec::new();
        doprnt(&mut |c| tmp.push(c), fmt.as_bytes(), args);
        for c in tmp {
            self.xputchar(c);
        }
    }

    pub fn xputwchar(&mut self, c: Char) {
        let mut buf = Vec::new();
        one_wctomb(&mut buf, c & CHAR);
        for b in buf {
            self.xputchar((b as u32 | (c & !CHAR)) as i32);
        }
    }

    pub fn putwraw(&mut self, c: Char) {
        let mut buf = Vec::new();
        one_wctomb(&mut buf, c & CHAR);
        for b in buf {
            self.putraw((b as u32 | (c & !CHAR)) as i32);
        }
    }

    pub fn xputchar(&mut self, c0: i32) {
        let c0 = c0 as u32;
        let mut c = c0 & (CHAR | QUOTE);
        if !self.output_raw && (c & QUOTE) == 0 {
            let mb1 = mb_cur_max() == 1;
            let b = c & 0xFF;
            let iscntrl = b < 0x20 || b == 0x7f || (mb1 && (0x80..0xa0).contains(&b));
            if c < 0x100 && iscntrl && (b < 0x80 || mb1) {
                if c != '\t' as u32 && c != '\n' as u32 && (self.xlate_cr || c != '\r' as u32) {
                    self.putraw('^' as i32);
                    if c == 0o177 {
                        c = '?' as u32;
                    } else {
                        c |= 0o100;
                    }
                }
            } else if c < 0x100 && b >= 0x80 && mb1 && !c_isprint(b) {
                self.putraw('\\' as i32);
                self.putraw((((c >> 6) & 7) + '0' as u32) as i32);
                self.putraw((((c >> 3) & 7) + '0' as u32) as i32);
                c = (c & 7) + '0' as u32;
            }
            self.putraw(c as i32);
        } else {
            c &= TRIM;
            self.putpure(c as i32);
        }
        if self.lbuffed && (c & CHAR) == '\n' as u32 {
            self.flush();
        }
    }

    pub fn putraw(&mut self, c: i32) {
        self.putpure(c);
    }

    pub fn putpure(&mut self, c: i32) {
        self.linbuf.push((c as u32 & 0xFF) as u8);
        if self.linbuf.len() >= 2048 - 10 {
            self.flush();
        }
    }

    pub fn drainoline(&mut self) {
        self.linbuf.clear();
    }

    pub fn flush(&mut self) {
        if self.linbuf.is_empty() {
            return;
        }
        let unit = if self.haderr {
            if self.didfds {
                2
            } else {
                self.shdiag
            }
        } else if self.didfds {
            1
        } else {
            self.shout
        };
        let buf = std::mem::take(&mut self.linbuf);
        let mut off = 0;
        while off < buf.len() {
            let r = unsafe { libc::write(unit, buf[off..].as_ptr() as *const libc::c_void, buf.len() - off) };
            if r < 0 {
                let e = unsafe { *errno_ptr() };
                if e == libc::EINTR {
                    continue;
                }
                break;
            }
            off += r as usize;
        }
    }

    pub fn blkpr(&mut self, av: &[Str]) {
        for (i, w) in av.iter().enumerate() {
            self.xprintf("%S", &[Arg::W(w)]);
            if i + 1 < av.len() {
                self.xprintf(" ", &[]);
            }
        }
    }

    pub fn prlex(&mut self, words: &[Str]) {
        for (i, w) in words.iter().enumerate() {
            self.xprintf("%S", &[Arg::W(w)]);
            if i + 1 < words.len() && words[i + 1].first() != Some(&('\n' as Char)) {
                self.xputchar(' ' as i32);
            }
        }
    }

    // =================================================================
    // descriptors (sh.misc.c)
    // =================================================================
    pub fn dcopy(&mut self, i: i32, j: i32) -> i32 {
        if i == j || i < 0 || (j < 0 && i > FSAFE) {
            return i;
        }
        if j >= 0 {
            unsafe { libc::dup2(i, j) };
            return j;
        }
        renum(i, j)
    }
    pub fn dmove(&mut self, i: i32, j: i32) -> i32 {
        if i == j || i < 0 {
            return i;
        }
        if j >= 0 {
            unsafe {
                libc::dup2(i, j);
                if j != i {
                    libc::close(i);
                }
            }
            return j;
        }
        let j = self.dcopy(i, j);
        if j != i {
            unsafe { libc::close(i) };
        }
        j
    }
    pub fn dcopy_cloexec(&mut self, i: i32) -> i32 {
        let r = self.dcopy(i, -1);
        close_on_exec(r, true);
        r
    }
    pub fn closem(&mut self) {
        let n = 256;
        for f in 0..n {
            if f != self.shin && f != self.shout && f != self.shdiag && f != self.oldstd && f != FSHTTY {
                unsafe {
                    let mut st: libc::stat = std::mem::zeroed();
                    if libc::fstat(f, &mut st) == 0 && (st.st_mode & libc::S_IFMT) != libc::S_IFSOCK {
                        libc::close(f);
                    }
                }
            }
        }
    }
    pub fn donefds(&mut self) {
        unsafe {
            libc::close(0);
            libc::close(1);
            libc::close(2);
        }
        self.didfds = false;
    }
    pub fn initdesc(&mut self) {
        self.didfds = false;
        self.shin = self.dcopy(0, FSHIN);
        close_on_exec(self.shin, true);
        self.shout = self.dcopy(1, FSHOUT);
        close_on_exec(self.shout, true);
        self.shdiag = self.dcopy(2, FSHDIAG);
        close_on_exec(self.shdiag, true);
        self.oldstd = self.dcopy(self.shin, FOLDSTD);
        close_on_exec(self.oldstd, true);
        self.isdiagatty = self.shdiag >= 0 && unsafe { libc::isatty(self.shdiag) } == 1;
        self.isoutatty = self.shdiag >= 0 && unsafe { libc::isatty(self.shout) } == 1;
    }

    pub fn force_read(&mut self, fd: i32, buf: &mut [u8]) -> isize {
        loop {
            let r = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if r < 0 && unsafe { *errno_ptr() } == libc::EINTR {
                self.handle_pending_signals();
                continue;
            }
            return r;
        }
    }

    pub fn grabpgrp(&mut self, fd: i32, desired: libc::pid_t) -> i32 {
        for _ in 0..100 {
            let pgrp = unsafe { libc::tcgetpgrp(fd) };
            if pgrp == -1 {
                return -1;
            }
            if pgrp == desired {
                return 0;
            }
            unsafe {
                let mut old: libc::sigaction = std::mem::zeroed();
                libc::sigaction(libc::SIGTTIN, std::ptr::null(), &mut old);
                libc::signal(libc::SIGTTIN, libc::SIG_DFL);
                libc::kill(0, libc::SIGTTIN);
                libc::sigaction(libc::SIGTTIN, &old, std::ptr::null_mut());
            }
        }
        unsafe { *errno_ptr() = libc::EPERM };
        -1
    }

    pub fn untty(&mut self) {
        if self.tpgrp > 0 && self.opgrp != self.shpgrp {
            unsafe {
                libc::setpgid(0, self.opgrp);
                libc::tcsetpgrp(FSHTTY, self.opgrp);
            }
        }
    }

    // =================================================================
    // exit
    // =================================================================
    pub fn xexit(&mut self, i: i32) -> ! {
        self.flush();
        self.hup_marked();
        self.untty();
        crate::editor::restore_tty(self);
        unsafe { libc::_exit(i) };
    }

    pub fn exitstat(&mut self) -> ! {
        self.child = 1;
        let s = self.getstatus_noerr();
        self.xexit(s as i32);
    }

    fn getstatus_noerr(&mut self) -> i64 {
        let v = self.varval("status");
        let s = c2s(&v);
        s.trim().parse::<i64>().unwrap_or_else(|_| self.getn(&v))
    }

    pub fn record(&mut self) {
        if self.record_done {
            return;
        }
        self.record_done = true;
        let ophup = self.phup_disabled;
        self.phup_disabled = true;
        if !self.fast {
            let sd = self.adrof("savedirs").is_some();
            self.recdirs(None, sd);
            let sh = self.adrof("savehist").is_some();
            self.rechist(None, sh);
        }
        self.phup_disabled = ophup;
    }

    pub fn goodbye(&mut self) -> ! {
        self.record();
        if self.loginsh {
            unsafe {
                libc::signal(libc::SIGQUIT, libc::SIG_IGN);
                libc::signal(libc::SIGINT, libc::SIG_IGN);
                libc::signal(libc::SIGTERM, libc::SIG_IGN);
                libc::signal(libc::SIGHUP, libc::SIG_IGN);
            }
            self.phup_disabled = true;
            self.setintr = false;
            let _ = self.catch_reset(|s| {
                if s.adrof("logout").is_none() {
                    s.setcopy("logout", &s2c("normal"), VAR_READWRITE);
                }
                s.srcfile(PATH_DOTLOGOUT, false, 0, None);
                if s.adrof("home").is_some() {
                    let h = s.varval("home");
                    s.srccat(&h, "/.logout");
                }
            });
        }
        self.exitstat();
    }

    pub fn phup(&mut self) {
        if self.phup_again {
            return;
        }
        self.phup_again = true;
        if self.loginsh {
            self.setcopy("logout", &s2c("hangup"), VAR_READWRITE);
            self.srcfile(PATH_DOTLOGOUT, false, 0, None);
            if self.adrof("home").is_some() {
                let h = self.varval("home");
                self.srccat(&h, "/.logout");
            }
        }
        self.record();
        let jobs: Vec<u64> = self.procs.iter().filter(|p| p.uid == p.job).map(|p| p.uid).collect();
        for j in jobs {
            for m in self.job_members(j) {
                let np = &mut self.procs[m];
                if np.flags & crate::proc::PFOREGND != 0 && np.jobid != self.shpgrp {
                    np.flags &= !crate::proc::PHUP;
                    let jid = np.jobid;
                    if unsafe { libc::killpg(jid, libc::SIGHUP) } != -1 {
                        unsafe { libc::killpg(jid, libc::SIGCONT) };
                        break;
                    }
                }
            }
        }
        self.xexit(libc::SIGHUP);
    }

    pub fn pintr(&mut self) {
        self.pintr1(true);
    }

    pub fn pintr1(&mut self, wantnl: bool) -> ! {
        if self.setintr && self.pjobs {
            self.pjobs = false;
            self.xputchar('\n' as i32);
            self.dojobs(&[s2c("jobs")]);
            self.stderror(ERR_NAME | ERR_INTR, &[]);
        }
        crate::editor::cooked_mode(self);
        if self.evalvec.is_some() {
            self.doneinp = true;
        }
        self.drainoline();
        if let Some(g) = self.gointr.clone() {
            self.gotolab(&g);
            self.reset();
        } else if self.intty && wantnl {
            self.putraw('\r' as i32);
            self.putraw('\n' as i32);
        }
        self.stderror(ERR_SILENT, &[]);
    }

    // =================================================================
    // Main loop (sh.c process)
    // =================================================================
    pub fn process(&mut self, catch: bool) {
        let mut didexitset = false;
        loop {
            // setexit()
            if !didexitset {
                self.exitset += 1;
                didexitset = true;
            }
            if self.haderr {
                if !catch {
                    self.doneinp = false;
                    self.exitset -= 1;
                    self.reset();
                }
                self.haderr = false;
                self.closem();
                continue;
            }
            if self.doneinp {
                self.doneinp = false;
                break;
            }
            self.err_reset = false;
            self.pending_reset = false;
            let r = self.catch_reset(|s| s.process_one(catch));
            if self.pending_reset {
                self.pending_reset = false;
                self.haderr = true;
            }
            match r {
                Ok(()) => {}
                Err(e) => {
                    if e.downcast_ref::<Reset>().is_none() {
                        std::panic::resume_unwind(e);
                    }
                    // landed at setexit: loop back to check haderr/doneinp.
                    // An error that unwound out of a nested level leaves the
                    // cleanup stack inconsistent, so C sets haderr.
                    if self.err_reset {
                        self.haderr = true;
                    }
                    self.err_reset = false;
                }
            }
        }
        self.exitset -= 1;
        self.handle_pending_signals();
    }

    fn process_one(&mut self, catch: bool) {
        self.pendjob();
        self.justpr = self.enterhist;
        if self.chkstop > 0 {
            self.chkstop -= 1;
        }
        if self.neednote {
            self.pnote();
        }
        if self.intty && self.prompt && self.evalvec.is_none() {
            self.mailchk();
            self.watch_login(false);
            self.sched_run();
            self.period_cmd();
            self.precmd();
            if self.fseekp == self.fbuf.len() && self.aret == Aret::F {
                self.printprompt(0, None);
            }
            self.flush();
            self.setalarm(true);
        }
        self.seterr = None;
        if self.setintr {
            self.pintr_disabled = 0;
        }
        let r = self.catch_reset(|s| s.lex(true));
        if self.setintr {
            self.pintr_disabled = 0;
        }
        let hadhist = match r {
            Ok((_, h)) => h,
            Err(e) => std::panic::resume_unwind(e),
        };
        unsafe { libc::alarm(0) }; // Autologout OFF
        self.alrmcatch_disabled = true;
        if (hadhist && self.seterr.is_none() && self.intty && self.whyles.is_empty())
            || (self.enterhist == 0 && self.adrof("verbose").is_some())
        {
            let odidfds = self.didfds;
            self.flush();
            self.haderr = true;
            self.didfds = false;
            let p = self.paraml.clone();
            self.prlex(&p);
            self.flush();
            self.haderr = false;
            self.didfds = odidfds;
        }
        if self.enterhist != 0 || (catch && self.intty && self.whyles.is_empty() && !self.arun) {
            let p = self.paraml.clone();
            let m = self.enterhist > 1;
            self.savehist(Some(&p), m);
        }
        if self.enterhist == 0 && self.seterr.is_some() {
            self.stderror(ERR_OLD, &[]);
        }
        if self.justpr != 0 {
            return;
        }
        let mut pl = self.paraml.clone();
        self.alias(&mut pl);
        self.paraml = pl;
        if self.prompt {
            self.rmstar();
        }
        let w = self.paraml.clone();
        let n = w.len();
        let mut t = self.syntax(&w, 0, n, 0);
        if self.seterr.is_some() {
            self.stderror(ERR_OLD, &[]);
        }
        self.postcmd();
        let tp = if self.tpgrp > 0 { self.tpgrp } else { -1 };
        self.execute(t.as_deref_mut(), tp, None, None, true);
        let ib = self.inputbuf.clone();
        self.setcopy("_", &ib, VAR_READWRITE | VAR_NOGLOB);
    }

    // =================================================================
    // source (sh.c)
    // =================================================================
    pub fn srccat(&mut self, cp: &[Char], dp: &str) -> bool {
        let onlyown = !self.mflag;
        if eq(cp, "/") {
            return self.srcfile(dp, onlyown, 0, None);
        }
        let ep = spl(cp, &s2c(dp));
        let s = c2s(&ep);
        self.srcfile(&s, onlyown, 0, None)
    }

    pub fn srcfile(&mut self, f: &str, onlyown: bool, flag: i32, av: Option<Vec<Str>>) -> bool {
        let c = match std::ffi::CString::new(f) {
            Ok(c) => c,
            Err(_) => return false,
        };
        let unit = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY) };
        if unit == -1 {
            return false;
        }
        let unit = self.dmove(unit, -1);
        close_on_exec(unit, true);
        self.srcunit(unit, onlyown, flag, av);
        true
    }

    fn st_save(&mut self, unit: i32, hflg: i32, av: Option<Vec<Str>>) -> SavedState {
        let mut st = SavedState {
            insource: self.insource,
            shin: self.shin,
            oldstd: -1,
            shout: -1,
            shdiag: -1,
            intty: self.intty,
            whyles: std::mem::take(&mut self.whyles),
            gointr: self.gointr.take(),
            arginp: self.arginp.take(),
            arginp_done: self.arginp_done,
            evalp: self.evalp.take(),
            evalvec: self.evalvec.take(),
            evalvec_pos: self.evalvec_pos,
            evalvec_done: self.evalvec_done,
            alvecp: self.alvecp.take(),
            alvec: self.alvec.take(),
            alvec_pos: self.alvec_pos,
            onelflg: self.onelflg,
            enterhist: self.enterhist,
            justpr: self.justpr,
            hist: if hflg != 0 { self.hist } else { 0 },
            cantell: self.cantell,
            fbuf: std::mem::take(&mut self.fbuf),
            fseekp: self.fseekp,
            inpartial: std::mem::take(&mut self.inpartial),
            aret: self.aret,
            peekread: self.peekread,
            argv: None,
            av_given: false,
        };
        if self.didfds {
            if need_save_fd(0, self.oldstd) {
                st.oldstd = self.oldstd;
                self.oldstd = self.dmove(0, -1);
                close_on_exec(self.oldstd, true);
            }
            if need_save_fd(1, self.shout) {
                st.shout = self.shout;
                self.shout = self.dmove(1, -1);
                close_on_exec(self.shout, true);
            }
            if need_save_fd(2, self.shdiag) {
                st.shdiag = self.shdiag;
                self.shdiag = self.dmove(2, -1);
                close_on_exec(self.shdiag, true);
            }
            self.donefds();
        }
        if let Some(av) = av {
            if !av.is_empty() {
                st.argv = self.adrof("argv");
                st.av_given = true;
                self.setq(&s2c("argv"), av, VAR_READWRITE, false);
            }
        }
        self.shin = unit;
        self.fseekp = 0;
        self.aret = Aret::F;
        self.peekread = 0;
        self.settell();
        self.arginp = None;
        self.arginp_done = false;
        self.onelflg = 0;
        self.intty = unsafe { libc::isatty(self.shin) } == 1;
        self.evalvec_done = false;
        self.alvec_pos = 0;
        self.enterhist = hflg;
        if self.enterhist != 0 {
            self.hist = 0;
        }
        self.insource = true;
        st
    }

    fn st_restore(&mut self, st: SavedState) {
        unsafe { libc::close(self.shin) };
        self.fbuf = st.fbuf;
        self.fseekp = st.fseekp;
        self.inpartial = st.inpartial;
        self.aret = st.aret;
        self.peekread = st.peekread;
        self.insource = st.insource;
        self.shin = st.shin;
        unsafe {
            if st.oldstd != -1 {
                libc::close(self.oldstd);
                self.oldstd = st.oldstd;
            }
            if st.shout != -1 {
                self.flush();
                libc::close(self.shout);
                self.shout = st.shout;
            }
            if st.shdiag != -1 {
                self.flush();
                libc::close(self.shdiag);
                self.shdiag = st.shdiag;
            }
        }
        self.arginp = st.arginp;
        self.arginp_done = st.arginp_done;
        self.onelflg = st.onelflg;
        self.evalp = st.evalp;
        self.evalvec = st.evalvec;
        self.evalvec_pos = st.evalvec_pos;
        self.evalvec_done = st.evalvec_done;
        self.alvecp = st.alvecp;
        self.alvec = st.alvec;
        self.alvec_pos = st.alvec_pos;
        self.intty = st.intty;
        self.whyles = st.whyles;
        self.gointr = st.gointr;
        if st.hist != 0 {
            self.hist = st.hist;
        }
        self.enterhist = st.enterhist;
        self.cantell = st.cantell;
        self.justpr = st.justpr;
        if st.av_given {
            match st.argv {
                Some(a) => self.setq(&s2c("argv"), a, VAR_READWRITE, false),
                None => {
                    if self.is_set("argv") {
                        self.unsetv("argv");
                    }
                }
            }
        }
    }

    fn srcunit(&mut self, unit: i32, onlyown: bool, hflg: i32, av: Option<Vec<Str>>) {
        if unit < 0 {
            return;
        }
        if onlyown {
            unsafe {
                let mut stb: libc::stat = std::mem::zeroed();
                if libc::fstat(unit, &mut stb) < 0 {
                    libc::close(unit);
                    return;
                }
            }
        }
        let opd = self.pintr_disabled;
        if self.setintr {
            self.pintr_disabled += 1;
        }
        self.flush();
        let st = self.st_save(unit, hflg, av);
        let r = self.catch_reset(|s| s.process(false));
        self.flush();
        self.st_restore(st);
        self.pintr_disabled = opd;
        if let Err(e) = r {
            std::panic::resume_unwind(e);
        }
    }

    pub fn dosource(&mut self, t: &[Str]) {
        let mut i = 1;
        let mut hflg = 0;
        if i < t.len() && eq(&t[i], "-h") {
            i += 1;
            if i >= t.len() {
                self.stderror(ERR_NAME | ERR_HFLAG, &[]);
            }
            hflg = 1;
        } else if i < t.len() && eq(&t[i], "-m") {
            i += 1;
            if i >= t.len() {
                self.stderror(ERR_NAME | ERR_MFLAG, &[]);
            }
            hflg = 2;
        }
        let f = self.globone(&t[i], crate::glob::G_ERROR);
        let file = c2s(&f);
        i += 1;
        let rest = self.glob_all_or_error(&t[i..]);
        if !self.srcfile(&file, false, hflg, Some(rest)) && hflg == 0 && !self.bequiet {
            let e = strerror_last();
            self.stderror(ERR_SYSTEM, &[Arg::S(file.as_bytes()), Arg::S(e.as_bytes())]);
        }
    }

    pub fn importpath(&mut self, cp: &[Char]) {
        let mut pv: Vec<Str> = Vec::new();
        if !cp.is_empty() {
            for part in cp.split(|&c| c == ':' as Char) {
                pv.push(if part.is_empty() { s2c(".") } else { part.to_vec() });
            }
        }
        self.setq(&s2c("path"), pv, VAR_READWRITE, false);
    }

    fn mailchk(&mut self) {
        let v = match self.adrof("mail") {
            None => return,
            Some(v) => v,
        };
        let t = unsafe { libc::time(std::ptr::null_mut()) } as i64;
        let mut cnt = v.len();
        let mut vi = 0;
        let mut intvl: i64 = 600;
        if cnt > 0 && v[0].iter().all(|&c| is_digit(c)) && !v[0].is_empty() {
            cnt -= 1;
            intvl = self.getn(&v[0]);
            vi = 1;
        }
        if intvl < 1 {
            intvl = 1;
        }
        if self.chktim + intvl > t {
            return;
        }
        for f in &v[vi..] {
            let fb = c2bytes(f);
            let st = match crate::exp::stat_path(&fb) {
                None => continue,
                Some(s) => s,
            };
            let new = st.st_mtime as i64 > self.seconds0;
            if (st.st_mode & libc::S_IFMT) == libc::S_IFDIR {
                continue;
            }
            if st.st_size == 0
                || st.st_atime >= st.st_mtime
                || (st.st_atime as i64 <= self.chktim && st.st_mtime as i64 <= self.chktim)
                || (self.loginsh && !new)
            {
                continue;
            }
            let ty: &[u8] = if new { b"new " } else { b"" };
            if cnt == 1 {
                self.xprintf("You have %smail.\n", &[Arg::S(ty)]);
            } else {
                self.xprintf("You have %smail in %s.\n", &[Arg::S(ty), Arg::S(&fb)]);
            }
        }
        self.chktim = t;
    }

    /// TermH: the terminal width as known to the editor (0 until the
    /// editor has initialized the terminal, as in C).
    pub fn term_h(&self) -> i32 {
        self.term_h_val
    }

    pub fn query_term_width(&self) -> i32 {
        unsafe {
            let mut ws: libc::winsize = std::mem::zeroed();
            if libc::ioctl(self.shout, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 {
                return ws.ws_col as i32;
            }
        }
        if let Some(c) = self.tgetenv(&s2c("COLUMNS")) {
            if let Ok(n) = c2s(&c).parse::<i32>() {
                return n;
            }
        }
        80
    }

    fn rmstar(&mut self) {
        if self.adrof("rmstar").is_none() {
            return;
        }
        let mut we = 0usize;
        let n = self.paraml.len();
        while we < n && self.paraml[we].first() == Some(&(';' as Char)) {
            we += 1;
        }
        while we < self.paraml.len() {
            let mut cmd = self.paraml[we].clone();
            if cmd.first() == Some(&QUOTE) {
                cmd.remove(0);
            }
            if eq(&stripped(&cmd), "rm") {
                let mut args = we + 1;
                let at0 = |s: &Shell, k: usize| s.paraml.get(k).and_then(|w| w.first().copied()).unwrap_or(0);
                let mut ask = at0(self, args) != '-' as Char;
                let mut silent = false;
                while at0(self, args) == '-' as Char && !silent {
                    for &c in &self.paraml[args][1..] {
                        silent = c == 'i' as Char || c == 'f' as Char;
                        if silent {
                            break;
                        }
                    }
                    args += 1;
                }
                ask = ask || !silent;
                if ask {
                    let mut star = false;
                    while args < self.paraml.len() && at0(self, args) != ';' as Char && !star {
                        if eq(&self.paraml[args], "*") {
                            star = true;
                        }
                        args += 1;
                    }
                    if star && !self.get_yn("Do you really want to delete all files? [N/y] ") {
                        let tmp = we;
                        while tmp < self.paraml.len()
                            && at0(self, tmp) != '\n' as Char
                            && at0(self, tmp) != ';' as Char
                        {
                            self.paraml.remove(tmp);
                        }
                        if tmp < self.paraml.len() && at0(self, tmp) == ';' as Char {
                            self.paraml.remove(tmp);
                        }
                        continue;
                    }
                }
            }
            we += 1;
            while we < self.paraml.len() && self.paraml[we].first() != Some(&(';' as Char)) {
                we += 1;
            }
            if we < self.paraml.len() && self.paraml[we].first() == Some(&(';' as Char)) {
                we += 1;
            }
        }
    }
}

fn c_isprint(b: u32) -> bool {
    unsafe { libc::isprint(b as libc::c_int) != 0 }
}

fn renum(i: i32, j: i32) -> i32 {
    let k = unsafe { libc::dup(i) };
    if k < 0 {
        return -1;
    }
    if j == -1 && k > FSAFE {
        return k;
    }
    if k != j {
        let r = renum(k, j);
        unsafe { libc::close(k) };
        return r;
    }
    k
}

fn need_save_fd(d1: i32, d2: i32) -> bool {
    unsafe {
        let mut s1: libc::stat = std::mem::zeroed();
        let mut s2: libc::stat = std::mem::zeroed();
        libc::fstat(d1, &mut s1) != -1
            && libc::fstat(d2, &mut s2) != -1
            && (s1.st_ino != s2.st_ino || s1.st_dev != s2.st_dev)
    }
}

/// ECHO_STYLE from sh.h / config_p.h, as the xecho() bitmask (1 = BSD -n,
/// 2 = SYSV backslash escapes): the linux config selects BOTH_ECHO, Darwin
/// leaves the BSD_ECHO default.
#[cfg(target_vendor = "apple")]
pub const ECHO_STYLE: i32 = 1;
#[cfg(not(target_vendor = "apple"))]
pub const ECHO_STYLE: i32 = 3;

pub fn echo_style_name(style: i32) -> &'static str {
    match style {
        0 => "none",
        1 => "bsd",
        2 => "sysv",
        _ => "both",
    }
}
