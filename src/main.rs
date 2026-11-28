//! tcsh, reimplemented in Rust. Entry point: port of main() in sh.c.
mod chars;
mod dir;
mod dol;
mod editor;
mod errors;
mod exec;
mod exp;
mod func;
mod gen {
    pub mod keymaps;
    pub mod termcaps;
    // termios masks are OS-specific: generated per OS by tools/gen_tables.py
    #[cfg_attr(target_vendor = "apple", path = "ttymodes_macos.rs")]
    #[cfg_attr(not(target_vendor = "apple"), path = "ttymodes_linux.rs")]
    pub mod ttymodes;
}
mod glob;
mod hist;
mod lex;
mod lsf;
mod parse;
mod printf;
mod proc;
mod prompt;
mod sem;
mod set;
mod shell;
mod sig;
mod stubs;
mod term;
mod time;
mod who;

use chars::*;
use errors::*;
use printf::Arg;
use set::*;
use shell::*;

/// tc.vers.c fix_version(): "rustcsh <version> <date> (machtype-vendor-ostype)
/// options ...". Same layout as tcsh minus the C release's ORIGIN tag
/// ("Astron"); like C, the triple comes from the environment getmachine() set.
fn version(sh: &Shell) -> String {
    let env = |n: &str| sh.tgetenv(&s2c(n)).map(|v| c2s(&v)).unwrap_or_else(|| "unknown".into());
    format!(
        "rustcsh {} 2026-11-27 ({}-{}-{}) options wide,nls,dl,al,kan,sm,rh,color,filec",
        env!("CARGO_PKG_VERSION"),
        env("MACHTYPE"),
        env("VENDOR"),
        env("OSTYPE")
    )
}

/// getmachine() from host.defs: $HOSTTYPE, $VENDOR, $OSTYPE, $MACHTYPE.
#[cfg(target_vendor = "apple")]
fn getmachine(sh: &mut Shell) {
    sh.tsetenv("HOSTTYPE", &s2c(if cfg!(target_arch = "aarch64") { "arm64mac" } else { "intel-mac" }));
    sh.tsetenv("VENDOR", &s2c("apple"));
    sh.tsetenv("OSTYPE", &s2c("darwin"));
    sh.tsetenv("MACHTYPE", &s2c(if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" }));
}

/// The linux/GLIBC entry: machine from uname(), $OSTYPE kept if already set
/// (else "linux"), HOSTTYPE = machine-ostype; VENDOR is "intel" only on i386.
#[cfg(not(target_vendor = "apple"))]
fn getmachine(sh: &mut Shell) {
    let mach = unsafe {
        let mut u: libc::utsname = std::mem::zeroed();
        if libc::uname(&mut u) != -1 {
            std::ffi::CStr::from_ptr(u.machine.as_ptr()).to_string_lossy().into_owned()
        } else {
            "unknown".to_string()
        }
    };
    let ostype = match sh.tgetenv(&s2c("OSTYPE")) {
        Some(v) => c2s(&v),
        None => "linux".to_string(),
    };
    sh.tsetenv("HOSTTYPE", &s2c(&format!("{}-{}", mach, ostype)));
    sh.tsetenv("VENDOR", &s2c(if cfg!(target_arch = "x86") { "intel" } else { "unknown" }));
    sh.tsetenv("OSTYPE", &s2c(&ostype));
    sh.tsetenv("MACHTYPE", &s2c(&mach));
}

const HELP_STRING: &str = "\
-b file\t\tbatch mode, read and execute commands from `file' \n\
-c command\trun `command' from next argument \n\
-d\t\tload directory stack from `~/.cshdirs' \n\
-Dname[=value]\tdefine environment variable `name' to `value' (DomainOS only) \n\
-e\t\texit on any error \n\
-f\t\tstart faster by ignoring the start-up file \n\
-F\t\tuse fork() instead of vfork() when spawning (ConvexOS only) \n\
-i\t\tinteractive, even when input is not from a terminal \n\
-l\t\tact as a login shell, must be the only option specified \n\
-m\t\tload the start-up file, whether or not owned by effective user \n\
-n file\t\tno execute mode, just check syntax of the following `file' \n\
-q\t\taccept SIGQUIT for running under a debugger \n\
-s\t\tread commands from standard input \n\
-t\t\tread one line from standard input \n\
-v\t\techo commands after history substitution \n\
-V\t\tlike -v but including commands read from the start-up file \n\
-x\t\techo commands immediately before execution \n\
-X\t\tlike -x but including commands read from the start-up file \n\
--help\t\tprint this message and exit \n\
--version\tprint the version shell variable and exit \n\
\nSee the tcsh(1) manual page for detailed information.\n";

fn getenv_b(name: &str) -> Option<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;
    std::env::var_os(name).map(|v| v.as_bytes().to_vec())
}

fn main() {
    // Silence the default panic message for our error unwinds.
    std::panic::set_hook(Box::new(|info| {
        if info.payload().downcast_ref::<Reset>().is_none() {
            let m = format!("tcsh: internal error: {}\n", info);
            for fd in [shell::FSHDIAG, 2] {
                if unsafe { libc::write(fd, m.as_ptr() as *const libc::c_void, m.len()) } > 0 {
                    break;
                }
            }
        }
    }));
    let argv: Vec<Vec<u8>> = {
        use std::os::unix::ffi::OsStringExt;
        std::env::args_os().map(|a| a.into_vec()).collect()
    };
    let mut sh = Box::new(Shell::new());
    let code = {
        let r = sh.catch_reset(|s| tcsh_main(s, argv));
        match r {
            Ok(c) => c,
            Err(_) => {
                sh.flush();
                1
            }
        }
    };
    sh.flush();
    unsafe { libc::_exit(code) };
}

fn tcsh_main(sh: &mut Shell, argv: Vec<Vec<u8>>) -> i32 {
    unsafe {
        libc::setlocale(libc::LC_MESSAGES, b"\0".as_ptr() as *const libc::c_char);
        libc::setlocale(libc::LC_CTYPE, b"\0".as_ptr() as *const libc::c_char);
    }
    // import environment
    {
        use std::os::unix::ffi::OsStrExt;
        for (k, v) in std::env::vars_os() {
            let mut e = k.as_bytes().to_vec();
            e.push(b'=');
            e.extend_from_slice(v.as_bytes());
            sh.str_environ.push(bytes2c(&e));
        }
    }
    sh.settimes();
    // Make sure we have 0, 1, 2 open
    loop {
        let f = unsafe { libc::open(b"/dev/null\0".as_ptr() as *const libc::c_char, libc::O_RDONLY) };
        if f == -1 {
            unsafe { libc::_exit(1) };
        }
        if f >= 3 {
            unsafe { libc::close(f) };
            break;
        }
    }
    let a0 = String::from_utf8_lossy(&argv[0]).into_owned();
    {
        let t = a0.rsplit('/').next().unwrap_or(&a0);
        let t = t.strip_prefix('-').unwrap_or(t);
        sh.progname = if t.is_empty() { "tcsh".to_string() } else { t.to_string() };
        // The Rust binary is installed as `rustcsh`; it keeps tcsh behaviour
        // (%# prompt char, echo_style, $SHELL) under that name too.
        sh.tcsh = sh.progname.starts_with("tcsh") || sh.progname.starts_with("rustcsh");
    }
    sh.hist = '!' as Char;
    sh.histsub = '^' as Char;
    sh.prch = if sh.tcsh { '>' as Char } else { '%' as Char };
    sh.prchroot = '#' as Char;
    sh.bslash_quote = false;
    sh.anyerror = true;
    sh.setcopy("anyerror", &[], VAR_READWRITE);
    sh.setcopy("history", &s2c("100"), VAR_READWRITE);
    sh.sethistory(100);
    sh.ffile = Some(bytes2c(&argv[0]));
    sh.dolzero = false;
    let mut quitit = a0 == "a.out";
    unsafe {
        sh.uid = libc::getuid();
        sh.gid = libc::getgid();
        sh.euid = libc::geteuid();
        sh.egid = libc::getegid();
    }
    let mut args: Vec<Vec<u8>> = argv.clone();
    sh.loginsh = args[0].first() == Some(&b'-') || (args.len() == 2 && args[1] == b"-l");
    if sh.loginsh && args[0].first() != Some(&b'-') {
        args.truncate(1);
    }
    if sh.loginsh {
        sh.chktim = unsafe { libc::time(std::ptr::null_mut()) } as i64;
        sh.set_ns("loginsh");
    }
    setlocale_all();
    sh.t_period = unsafe { libc::time(std::ptr::null_mut()) } as i64;
    sh.initdesc();
    sh.cdtohome = true;
    sh.setv("cdtohome", Vec::new(), VAR_READWRITE);
    // tty
    unsafe {
        let p = libc::ttyname(sh.shin);
        if !p.is_null() {
            let s = std::ffi::CStr::from_ptr(p).to_bytes().to_vec();
            let s = if s.starts_with(b"/dev/") { s[5..].to_vec() } else { s };
            sh.setv("tty", bytes2c(&s), VAR_READWRITE);
        } else {
            sh.setv("tty", Vec::new(), VAR_READWRITE);
        }
    }
    // AUTOLOGOUT: only for login shells or root, on a real (non-pty)
    // terminal, and not under X.
    if sh.loginsh || sh.uid == 0 {
        let cp = sh.varval("tty");
        if !cp.is_empty() {
            let cp2: Str = match strrchr(&cp, '/') {
                Some(i) if !starts_with(&cp, "pts/") => cp[i + 1..].to_vec(),
                _ => cp.clone(),
            };
            let pseudo = (starts_with(&cp2, "tty") && cp2.len() > 3 && is_alpha(cp2[3])) || c2s(&cp).contains("/pts/");
            if !pseudo && getenv_b("DISPLAY").is_none() {
                sh.setcopy("autologout", &s2c("60"), VAR_READWRITE);
            }
        }
    }
    sig::catch_sigalrm();
    sh.setstatus(0);
    getmachine(&mut *sh);
    // Publish the selected echo style (csh-named shells always get bsd)
    let es = if sh.tcsh { echo_style_name(ECHO_STYLE) } else { "bsd" };
    sh.setcopy("echo_style", &s2c(es), VAR_READWRITE);
    sh.shlvl(1);
    let home = getenv_b("HOME").map(|h| quoted(&bytes2c(&h)));
    match &home {
        None => sh.fast = true,
        Some(h) => sh.setv("home", h.clone(), VAR_READWRITE),
    }
    let hstripped = home.as_ref().map(|h| stripped(h));
    sh.dinit(hstripped.as_ref());
    {
        let euid = sh.euid;
        sh.setv("euid", s2c(&euid.to_string()), VAR_READWRITE);
        match exp::user_name(euid) {
            None => sh.setcopy("euser", &s2c("unknown"), VAR_READWRITE),
            Some(n) => sh.setcopy("euser", &bytes2c(&n), VAR_READWRITE),
        }
        let uid = sh.uid;
        sh.setv("uid", s2c(&uid.to_string()), VAR_READWRITE);
        let gid = sh.gid;
        sh.setv("gid", s2c(&gid.to_string()), VAR_READWRITE);
        let cln = getenv_b("LOGNAME");
        let cus = getenv_b("USER");
        if let Some(u) = &cus {
            sh.setv("user", quoted(&bytes2c(u)), VAR_READWRITE);
        } else if let Some(l) = &cln {
            sh.setv("user", quoted(&bytes2c(l)), VAR_READWRITE);
        } else {
            match exp::user_name(uid) {
                None => sh.setcopy("user", &s2c("unknown"), VAR_READWRITE),
                Some(n) => sh.setcopy("user", &bytes2c(&n), VAR_READWRITE),
            }
        }
        if cln.is_none() {
            let u = sh.varval("user");
            sh.tsetenv("LOGNAME", &u);
        }
        if cus.is_none() {
            let u = sh.varval("user");
            sh.tsetenv("USER", &u);
        }
        let cgr = getenv_b("GROUP");
        if let Some(g) = &cgr {
            sh.setv("group", quoted(&bytes2c(g)), VAR_READWRITE);
        } else {
            match exp::group_name(gid) {
                None => sh.setcopy("group", &s2c("unknown"), VAR_READWRITE),
                Some(n) => sh.setcopy("group", &bytes2c(&n), VAR_READWRITE),
            }
        }
        if cgr.is_none() {
            let g = sh.varval("group");
            sh.tsetenv("GROUP", &g);
        }
    }
    {
        let mut buf = [0u8; 256];
        if unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) } >= 0 {
            let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            sh.tsetenv("HOST", &bytes2c(&buf[..n]));
        } else {
            sh.tsetenv("HOST", &s2c("unknown"));
        }
    }
    match getenv_b("TERM") {
        Some(t) => {
            sh.setv("term", quoted(&bytes2c(&t)), VAR_READWRITE);
            sh.noediting = t == b"unknown" || t == b"dumb" || t == b"network";
            sh.editing = t != b"emacs" && t != b"wm" && !sh.noediting;
        }
        None => {
            sh.noediting = false;
            sh.editing = getenv_b("EMACS").map(|e| e != b"t").unwrap_or(true);
        }
    }
    if sh.editing {
        sh.set_ns("edit");
    }
    sh.set_ns("addsuffix");
    sh.set_ns("csubstnonl");
    sh.setcopy("killring", &s2c("30"), VAR_READWRITE);
    match getenv_b("PATH") {
        None => {
            let p = s2c(PATH_DEFPATH);
            sh.importpath(&p);
        }
        Some(p) => {
            let p = bytes2c(&p);
            sh.importpath(&p);
        }
    }
    {
        let mut sh_len = 0;
        if let Some(s) = getenv_b("SHELL") {
            sh_len = s.len();
            if (sh_len >= 5 && (s.ends_with(b"/tcsh") || s.ends_with(b"/rustcsh"))) || (!sh.tcsh && sh_len >= 4 && s.ends_with(b"/csh")) {
                sh.setv("shell", quoted(&bytes2c(&s)), VAR_READWRITE);
            } else {
                sh_len = 0;
            }
        }
        if sh_len == 0 {
            sh.setcopy("shell", &s2c(PATH_TCSHELL), VAR_READWRITE);
        }
    }
    if let Some(c) = getenv_b("CLICOLOR_FORCE") {
        sh.parse_clicolor_force(true, &bytes2c(&c));
    }
    if let Some(c) = getenv_b("LSCOLORS") {
        sh.parse_lscolors(&bytes2c(&c), false);
    }
    if let Some(c) = getenv_b("LS_COLORS") {
        sh.parse_ls_colors(&bytes2c(&c), false);
    }
    sh.mainpid = unsafe { libc::getpid() };
    sh.doldol = s2c(&sh.mainpid.to_string());
    unsafe {
        libc::sigaction(libc::SIGINT, std::ptr::null(), &mut sh.parintr);
        libc::sigaction(libc::SIGTERM, std::ptr::null(), &mut sh.parterm);
    }
    sh.parintr_ign = sh.parintr.sa_sigaction == libc::SIG_IGN;
    // autoset_kanji
    {
        let cs = unsafe { std::ffi::CStr::from_ptr(libc::nl_langinfo(libc::CODESET)) }.to_string_lossy().to_uppercase();
        if cs.is_empty() || !cs.contains("SHIFT_JIS") {
            if !sh.is_set("nokanji") {
                sh.set_ns("nokanji");
            }
        } else if sh.is_set("nokanji") {
            sh.unsetv("nokanji");
        }
    }
    // fix_version
    let v = version(sh);
    sh.setcopy("version", &s2c(&v), VAR_READWRITE);
    sh.setcopy("tcsh", &s2c("6.24.16"), VAR_READWRITE);

    if args.len() > 1 && args[1] == b"--version" {
        let v = sh.varval("version");
        sh.xprintf("%S\n", &[Arg::W(&v)]);
        sh.xexit(0);
    }
    if args.len() > 1 && args[1] == b"--help" {
        let v = sh.varval("version");
        sh.xprintf("%S\n\n", &[Arg::W(&v)]);
        sh.xprintf("%s", &[Arg::S(HELP_STRING.as_bytes())]);
        sh.xexit(0);
    }

    // Process the arguments.
    let mut batch = false;
    let mut nofile = false;
    let mut nverbose = false;
    let mut nexececho = false;
    let mut rdirs = false;
    let mut targinp: Option<Vec<u8>> = None;
    let mut i = 1usize;
    while i < args.len() && args[i].first() == Some(&b'-') && args[i].len() > 1 && !batch {
        let a = args[i].clone();
        let mut k = 1;
        loop {
            let c = a.get(k).copied().unwrap_or(0);
            k += 1;
            match c {
                0 => {
                    sh.prompt = false;
                    sh.setintr = true;
                    nofile = true;
                }
                b'b' => batch = true,
                b'c' => {
                    if i + 1 >= args.len() {
                        sh.xexit(0);
                    }
                    i += 1;
                    targinp = Some(args[i].clone());
                    sh.prompt = false;
                    nofile = true;
                }
                b'd' => rdirs = true,
                b'e' => sh.exiterr = true,
                b'f' => sh.fast = true,
                b'i' => {
                    sh.intact = true;
                    nofile = true;
                }
                b'm' => sh.mflag = true,
                b'n' => sh.noexec = true,
                b'q' => quitit = true,
                b's' => nofile = true,
                b't' => {
                    sh.onelflg = 2;
                    sh.prompt = false;
                    nofile = true;
                }
                b'v' => nverbose = true,
                b'x' => nexececho = true,
                b'V' => sh.set_ns("verbose"),
                b'X' => sh.set_ns("echo"),
                b'F' => {}
                b' ' | b'\t' | b'\r' | b'\n' => {}
                _ => {
                    sh.exiterr = true;
                    let rest = a[k - 1..].to_vec();
                    let pn = sh.progname.clone();
                    sh.stderror(ERR_TCSHUSAGE, &[Arg::S(&rest), Arg::S(pn.as_bytes())]);
                }
            }
            if k >= a.len() {
                break;
            }
        }
        i += 1;
    }
    if quitit {
        unsafe { libc::signal(libc::SIGQUIT, libc::SIG_DFL) };
    }
    if !nofile && i < args.len() {
        let c = std::ffi::CString::new(args[i].clone()).unwrap_or_default();
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY) };
        if fd < 0 {
            sh.child = 1;
            let e = strerror_last();
            let f = args[i].clone();
            sh.stderror(ERR_SYSTEM, &[Arg::S(&f), Arg::S(e.as_bytes())]);
        }
        sh.dolzero = true;
        sh.ffile = Some(bytes2c(&args[i]));
        let r = sh.dmove(fd, FSHIN);
        sh.shin = if r < 0 {
            match fd {
                0 => FSHIN,
                1 => FSHOUT,
                2 => FSHDIAG,
                _ => {
                    let e = strerror_last();
                    let f = args[i].clone();
                    sh.stderror(ERR_SYSTEM, &[Arg::S(&f), Arg::S(e.as_bytes())]);
                }
            }
        } else {
            r
        };
        close_on_exec(sh.shin, true);
        sh.prompt = false;
        i += 1;
    }
    sh.closem();
    sh.intty = unsafe { libc::isatty(sh.shin) } == 1;
    if !sh.intty {
        if sh.is_set("edit") {
            sh.unsetv("edit");
        }
        sh.editing = false;
    }
    sh.intty |= sh.intact;
    if sh.intty || (sh.intact && unsafe { libc::isatty(sh.shout) } == 1) {
        if !batch && (sh.uid != sh.euid || sh.gid != sh.egid) {
            sh.child = 1;
            let pn = sh.progname.clone();
            let e = strerror_of_errno(libc::EACCES);
            sh.stderror(ERR_SYSTEM, &[Arg::S(pn.as_bytes()), Arg::S(e.as_bytes())]);
        }
    }
    sh.isoutatty = unsafe { libc::isatty(sh.shout) } == 1;
    sh.isdiagatty = unsafe { libc::isatty(sh.shdiag) } == 1;
    if sh.loginsh || sh.intact || (sh.intty && unsafe { libc::isatty(sh.shout) } == 1) {
        sh.setintr = true;
    }
    sh.settell();
    let rest: Vec<Str> = args[i..].iter().map(|a| bytes2c(a)).collect();
    sh.setq(&s2c("argv"), rest, VAR_READWRITE, false);
    if sh.prompt {
        sh.setcopy("prompt", &s2c("%# "), VAR_READWRITE);
        let mut p2 = s2c("%R");
        p2.push('?' as Char | QUOTE);
        p2.push(' ' as Char);
        sh.setcopy("prompt2", &p2, VAR_READWRITE);
        let mut p3 = s2c("CORRECT>%R (y|n|e|a)");
        p3.push('?' as Char | QUOTE);
        p3.push(' ' as Char);
        sh.setcopy("prompt3", &p3, VAR_READWRITE);
    }
    sh.shpgrp = unsafe { libc::getpgrp() };
    sh.opgrp = -1;
    sh.tpgrp = -1;
    if sh.setintr {
        if !quitit {
            unsafe { libc::signal(libc::SIGQUIT, libc::SIG_IGN) };
        }
        sh.pintr_disabled = 1;
        sig::catch_sigint();
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
        for s in [libc::SIGHUP, libc::SIGXCPU, libc::SIGXFSZ] {
            let mut osig: libc::sigaction = unsafe { std::mem::zeroed() };
            unsafe { libc::sigaction(s, std::ptr::null(), &mut osig) };
            if sh.loginsh || osig.sa_sigaction != libc::SIG_IGN {
                sig::catch_sighup(s);
            }
        }
        if !quitit && targinp.is_none() {
            unsafe {
                libc::signal(libc::SIGTSTP, libc::SIG_IGN);
                libc::signal(libc::SIGTTIN, libc::SIG_IGN);
                libc::signal(libc::SIGTTOU, libc::SIG_IGN);
            }
            let f = unsafe {
                if libc::isatty(FSHDIAG) == 1 {
                    FSHDIAG
                } else if libc::isatty(FSHOUT) == 1 {
                    FSHOUT
                } else if libc::isatty(FOLDSTD) == 1 {
                    FOLDSTD
                } else {
                    -1
                }
            };
            let mut notty = false;
            if f != -1 && sh.grabpgrp(f, sh.shpgrp) != -1 {
                sh.opgrp = sh.shpgrp;
                sh.shpgrp = unsafe { libc::getpid() };
                sh.tpgrp = sh.shpgrp;
                unsafe {
                    if libc::tcsetpgrp(f, sh.shpgrp) == -1 {
                        if libc::setpgid(0, sh.shpgrp) == -1 {
                            sh.xprintf("setpgid:", &[]);
                            notty = true;
                        } else if libc::tcsetpgrp(f, sh.shpgrp) == -1 {
                            sh.xprintf("tcsetpgrp:", &[]);
                            notty = true;
                        }
                    } else if sh.shpgrp != libc::getpgrp() && libc::setpgid(0, sh.shpgrp) == -1 {
                        sh.xprintf("setpgid:", &[]);
                        notty = true;
                    }
                }
                if !notty {
                    let d = sh.dcopy(f, FSHTTY);
                    close_on_exec(d, true);
                }
            } else {
                sh.tpgrp = -1;
            }
            if sh.tpgrp == -1 || notty {
                sh.tpgrp = -1;
                let e = strerror_last();
                sh.xprintf("Warning: no access to tty (%s).\n", &[Arg::S(e.as_bytes())]);
                sh.xprintf("%s", &[Arg::S(b"Thus no job control in this shell.\n")]);
                if sh.is_set("edit") {
                    sh.unsetv("edit");
                }
                sh.editing = false;
            }
        }
    }
    if !sh.setintr && !sh.parintr_ign && sh.parintr.sa_sigaction == libc::SIG_DFL {
        sh.setintr = true;
    }
    sig::catch_sigchld();
    if sh.intty && targinp.is_none() {
        editor::ed_setup(sh);
    }
    // startup files
    let osetintr = sh.setintr;
    let r = sh.catch_reset(|s| {
        s.exitset += 1;
        s.haderr = false;
        if !s.fast {
            s.pintr_disabled += 1;
            s.setintr = false;
            let opi = s.parintr_ign;
            s.parintr_ign = true;
            s.srcfile(PATH_DOTCSHRC, false, 0, None);
            if targinp.is_none() && s.onelflg == 0 && !s.havhash {
                s.dohash(None);
            }
            if s.loginsh {
                s.srcfile(PATH_DOTLOGIN, false, 0, None);
            }
            s.pintr_disabled -= 1;
            s.setintr = osetintr;
            s.parintr_ign = opi;
            let h = s.varval("home");
            if !s.srccat(&h, "/.tcshrc") {
                s.srccat(&h, "/.cshrc");
            }
            if targinp.is_none() && s.onelflg == 0 && !s.havhash {
                s.dohash(None);
            }
            s.loadhist(None, false);
            if s.loginsh {
                let h = s.varval("home");
                s.srccat(&h, "/.login");
            }
            if s.loginsh || rdirs {
                s.loaddirs(None);
            }
        }
    });
    let reenter = r.is_err();
    sh.setintr = osetintr;
    sh.exitset = 0;
    if sh.intty && targinp.is_none() {
        editor::ed_init(sh);
    }
    if nverbose {
        sh.set_ns("verbose");
    }
    if nexececho {
        sh.set_ns("echo");
    }
    if let Some(t) = targinp {
        if reenter {
            return finish(sh, 1);
        }
        let a = bytes2c(&t);
        sh.arginp = Some((a.clone(), 0));
        sh.arginp_done = false;
        sh.setv("command", quoted(&a), VAR_READWRITE);
        let mut count = 0;
        let mut k = a.len();
        while k > 0 && a[k - 1] == '\\' as Char {
            count += 1;
            k -= 1;
        }
        if count & 1 != 0 {
            sh.exiterr = true;
            sh.stderror(ERR_ARGC, &[]);
        }
    }
    let setintr = sh.setintr;
    let r = sh.catch_reset(|s| s.process(setintr));
    if let Err(e) = r {
        if e.downcast_ref::<Reset>().is_none() {
            std::panic::resume_unwind(e);
        }
    }
    finish(sh, 0)
}

fn finish(sh: &mut Shell, exitcode: i32) -> i32 {
    sh.handle_pending_signals();
    if sh.intty {
        if sh.loginsh {
            sh.xprintf("logout\n", &[]);
            unsafe { libc::close(sh.shin) };
            sh.child = 1;
            sh.goodbye();
        } else {
            sh.xprintf("exit\n", &[]);
        }
    }
    let _ = exitcode;
    sh.record();
    sh.exitstat();
}
