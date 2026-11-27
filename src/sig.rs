//! tc.sig.c: queued signal handling.
use crate::shell::Shell;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AlmFun {
    None,
    Logout,
    Lock,
    Sched,
}

static PINTR_PENDING: AtomicBool = AtomicBool::new(false);
static PCHILD_PENDING: AtomicBool = AtomicBool::new(false);
static PHUP_PENDING: AtomicBool = AtomicBool::new(false);
static ALRM_PENDING: AtomicBool = AtomicBool::new(false);

extern "C" fn queue_pintr(_s: libc::c_int) {
    PINTR_PENDING.store(true, Ordering::SeqCst);
}
extern "C" fn queue_pchild(_s: libc::c_int) {
    PCHILD_PENDING.store(true, Ordering::SeqCst);
}
extern "C" fn queue_phup(_s: libc::c_int) {
    PHUP_PENDING.store(true, Ordering::SeqCst);
}
extern "C" fn queue_alrm(_s: libc::c_int) {
    ALRM_PENDING.store(true, Ordering::SeqCst);
}

/// sigset_interrupting: install a handler without SA_RESTART and unblock.
pub fn sigset_interrupting(sig: i32, f: extern "C" fn(libc::c_int)) {
    unsafe {
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = f as usize;
        libc::sigemptyset(&mut act.sa_mask);
        act.sa_flags = 0;
        if libc::sigaction(sig, &act, std::ptr::null_mut()) == 0 {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, sig);
            libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        }
    }
}

pub fn catch_sigint() {
    sigset_interrupting(libc::SIGINT, queue_pintr);
}
pub fn catch_sigchld() {
    sigset_interrupting(libc::SIGCHLD, queue_pchild);
}
pub fn catch_sighup(sig: i32) {
    sigset_interrupting(sig, queue_phup);
}
pub fn catch_sigalrm() {
    sigset_interrupting(libc::SIGALRM, queue_alrm);
}

pub fn clear_pending() {
    PINTR_PENDING.store(false, Ordering::SeqCst);
    PCHILD_PENDING.store(false, Ordering::SeqCst);
    PHUP_PENDING.store(false, Ordering::SeqCst);
    ALRM_PENDING.store(false, Ordering::SeqCst);
}

pub fn restore_after_execash(sh: &mut Shell) {
    // In C the old sigactions are saved and restored; we restore the
    // interactive handlers that the shell normally has.
    if sh.setintr {
        catch_sigint();
    }
}

impl Shell {
    pub fn handle_pending_signals(&mut self) -> bool {
        let mut rv = false;
        if !self.phup_disabled && PHUP_PENDING.swap(false, Ordering::SeqCst) {
            self.handle_interrupt += 1;
            self.phup();
            self.handle_interrupt -= 1;
        }
        if self.pintr_disabled == 0 && PINTR_PENDING.swap(false, Ordering::SeqCst) {
            self.handle_interrupt += 1;
            let r = self.catch_reset(|s| s.pintr());
            self.handle_interrupt -= 1;
            rv = true;
            if let Err(e) = r {
                std::panic::resume_unwind(e);
            }
        }
        if self.pchild_disabled == 0 && PCHILD_PENDING.swap(false, Ordering::SeqCst) {
            self.handle_interrupt += 1;
            self.pchild();
            self.handle_interrupt -= 1;
        }
        if !self.alrmcatch_disabled && ALRM_PENDING.swap(false, Ordering::SeqCst) {
            self.handle_interrupt += 1;
            self.alrmcatch();
            self.handle_interrupt -= 1;
        }
        rv
    }

    /// alrmcatch: run the pending alarm function, then re-arm.
    pub fn alrmcatch(&mut self) {
        match self.alm_fun {
            AlmFun::Logout => self.auto_logout(),
            AlmFun::Lock => self.auto_lock(),
            AlmFun::Sched => self.sched_run(),
            AlmFun::None => {}
        }
        self.setalarm(true);
    }

    /// setalarm: arm SIGALRM for autologout, autolock or the next sched.
    pub fn setalarm(&mut self, lck: bool) {
        let mut alrm_time: u32 = 0;
        if let Some(vp) = self.adrof("autologout") {
            if let Some(cp) = vp.first() {
                let lt = (crate::proc::atoi(&crate::chars::c2s(cp)) as u32).wrapping_mul(60);
                if lt > 0 {
                    alrm_time = lt;
                    self.alm_fun = AlmFun::Logout;
                }
            }
            if let Some(cp) = vp.get(1) {
                let kt = (crate::proc::atoi(&crate::chars::c2s(cp)) as u32).wrapping_mul(60);
                if kt > 0 {
                    if lck {
                        if alrm_time == 0 || kt < alrm_time {
                            alrm_time = kt;
                            self.alm_fun = AlmFun::Lock;
                        }
                    } else if alrm_time != 0 {
                        alrm_time = alrm_time.saturating_sub(kt);
                    }
                }
            }
        }
        if let Some((nl, _)) = self.sched.first() {
            let cl = unsafe { libc::time(std::ptr::null_mut()) } as i64;
            let dif = if *nl > cl { (nl - cl) as u32 } else { 0 };
            if alrm_time == 0 || dif < alrm_time {
                alrm_time = dif + 1;
                self.alm_fun = AlmFun::Sched;
            }
        }
        self.alrmcatch_disabled = false;
        unsafe { libc::alarm(alrm_time) };
    }

    pub fn auto_logout(&mut self) -> ! {
        self.xprintf("auto-logout\n", &[]);
        crate::editor::cooked_mode(self);
        unsafe { libc::close(self.shin) };
        self.setcopy("logout", &crate::chars::s2c("automatic"), crate::set::VAR_READWRITE);
        self.child = 1;
        self.goodbye();
    }

    fn auto_lock(&mut self) {
        // crypt() lives in libc on Darwin, in libcrypt (libxcrypt) on glibc.
        #[cfg_attr(not(target_vendor = "apple"), link(name = "crypt"))]
        extern "C" {
            fn crypt(key: *const libc::c_char, salt: *const libc::c_char) -> *mut libc::c_char;
        }
        let pw = unsafe { libc::getpwuid(self.euid) };
        if pw.is_null() || unsafe { (*pw).pw_passwd.is_null() } {
            self.auto_logout();
        }
        let srpp = unsafe { std::ffi::CStr::from_ptr((*pw).pw_passwd) }.to_bytes().to_vec();
        let name = unsafe { std::ffi::CStr::from_ptr((*pw).pw_name) }.to_bytes().to_vec();
        self.setalarm(false);
        self.xputchar('\n' as i32);
        for _ in 0..5 {
            let pp = self.xgetpass("Password:");
            let ok = unsafe {
                let k = std::ffi::CString::new(pp).unwrap_or_default();
                let sa = std::ffi::CString::new(srpp.clone()).unwrap_or_default();
                let r = crypt(k.as_ptr(), sa.as_ptr());
                !r.is_null() && std::ffi::CStr::from_ptr(r).to_bytes() == &srpp[..]
            };
            if ok {
                if self.ed.raw {
                    self.ed_refresh();
                }
                return;
            }
            self.xprintf("\nIncorrect passwd for %s\n", &[crate::printf::Arg::S(&name)]);
        }
        self.auto_logout();
    }

    fn xgetpass(&mut self, prm: &str) -> Vec<u8> {
        unsafe { libc::signal(libc::SIGINT, libc::SIG_IGN) };
        let fd0 = unsafe { libc::open(b"/dev/tty\0".as_ptr() as *const libc::c_char, libc::O_RDWR) };
        let fd = if fd0 == -1 { self.shin } else { fd0 };
        let mut old: libc::termios = unsafe { std::mem::zeroed() };
        let have = unsafe { libc::tcgetattr(fd, &mut old) } == 0;
        if have {
            let mut t = old;
            t.c_lflag &= !(libc::ECHO | libc::ICANON);
            t.c_cc[libc::VMIN] = 1;
            unsafe { libc::tcsetattr(fd, libc::TCSADRAIN, &t) };
        }
        self.xprintf("%s", &[crate::printf::Arg::S(prm.as_bytes())]);
        self.flush();
        let mut pass = Vec::new();
        loop {
            let mut c = [0u8; 1];
            if self.force_read(fd, &mut c) < 1 || c[0] == b'\n' || c[0] == b'\r' {
                break;
            }
            pass.push(c[0]);
        }
        if have {
            unsafe { libc::tcsetattr(fd, libc::TCSADRAIN, &old) };
        }
        if fd0 != -1 {
            unsafe { libc::close(fd0) };
        }
        if self.setintr {
            catch_sigint();
        } else {
            unsafe { libc::signal(libc::SIGINT, libc::SIG_DFL) };
        }
        pass
    }
}
