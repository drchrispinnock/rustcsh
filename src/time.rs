//! sh.time.c: timing and nice.
use crate::chars::*;
use crate::errors::*;
use crate::parse::Command;
use crate::printf::Arg;
use crate::shell::*;

pub fn tvadd(a: &mut libc::timeval, b: &libc::timeval) {
    a.tv_sec += b.tv_sec;
    a.tv_usec += b.tv_usec;
    if a.tv_usec >= 1_000_000 {
        a.tv_sec += 1;
        a.tv_usec -= 1_000_000;
    }
}

pub fn tvsub(t1: &libc::timeval, t0: &libc::timeval) -> libc::timeval {
    let mut d = libc::timeval { tv_sec: t1.tv_sec - t0.tv_sec, tv_usec: t1.tv_usec - t0.tv_usec };
    if d.tv_usec < 0 {
        d.tv_sec -= 1;
        d.tv_usec += 1_000_000;
    }
    d
}

pub fn tv_gt(a: &libc::timeval, b: &libc::timeval) -> bool {
    if a.tv_sec == b.tv_sec {
        a.tv_usec > b.tv_usec
    } else {
        a.tv_sec > b.tv_sec
    }
}

pub fn ruadd(ru: &mut libc::rusage, ru2: &libc::rusage) {
    tvadd(&mut ru.ru_utime, &ru2.ru_utime);
    tvadd(&mut ru.ru_stime, &ru2.ru_stime);
    if ru2.ru_maxrss > ru.ru_maxrss {
        ru.ru_maxrss = ru2.ru_maxrss;
    }
    ru.ru_ixrss += ru2.ru_ixrss;
    ru.ru_idrss += ru2.ru_idrss;
    ru.ru_isrss += ru2.ru_isrss;
    ru.ru_minflt += ru2.ru_minflt;
    ru.ru_majflt += ru2.ru_majflt;
    ru.ru_nswap += ru2.ru_nswap;
    ru.ru_inblock += ru2.ru_inblock;
    ru.ru_oublock += ru2.ru_oublock;
    ru.ru_msgsnd += ru2.ru_msgsnd;
    ru.ru_msgrcv += ru2.ru_msgrcv;
    ru.ru_nsignals += ru2.ru_nsignals;
    ru.ru_nvcsw += ru2.ru_nvcsw;
    ru.ru_nivcsw += ru2.ru_nivcsw;
}

impl Shell {
    pub fn settimes(&mut self) {
        let mut ru0: libc::rusage = unsafe { std::mem::zeroed() };
        let mut ruch: libc::rusage = unsafe { std::mem::zeroed() };
        unsafe {
            libc::gettimeofday(&mut self.time0, std::ptr::null_mut());
            libc::getrusage(libc::RUSAGE_SELF, &mut ru0);
            libc::getrusage(libc::RUSAGE_CHILDREN, &mut ruch);
        }
        ruadd(&mut ru0, &ruch);
        self.ru0 = ru0;
        self.seconds0 = unsafe { libc::time(std::ptr::null_mut()) } as i64;
    }

    pub fn dotime(&mut self, _v: &[Str], _t: &mut Command) {
        let mut ru1: libc::rusage = unsafe { std::mem::zeroed() };
        let mut ruch: libc::rusage = unsafe { std::mem::zeroed() };
        let mut timedol = libc::timeval { tv_sec: 0, tv_usec: 0 };
        unsafe {
            libc::getrusage(libc::RUSAGE_SELF, &mut ru1);
            libc::getrusage(libc::RUSAGE_CHILDREN, &mut ruch);
        }
        ruadd(&mut ru1, &ruch);
        unsafe { libc::gettimeofday(&mut timedol, std::ptr::null_mut()) };
        let r0 = self.ru0;
        let t0 = self.time0;
        self.prusage(&r0, &ru1, &timedol, &t0);
    }

    pub fn donice(&mut self, v: &[Str]) {
        let mut nval: i64 = 0;
        match v.get(1) {
            None => nval = 4,
            Some(cp) => {
                if v.len() == 2 && any("+-", cp.first().copied().unwrap_or(0)) {
                    nval = self.getn(cp);
                }
            }
        }
        unsafe {
            *libc::__error() = 0;
            let oval = libc::getpriority(libc::PRIO_PROCESS, 0);
            if oval == -1 && *libc::__error() != 0 {
                let e = strerror_last();
                self.stderror(ERR_SYSTEM, &[Arg::S(b"getpriority"), Arg::S(e.as_bytes())]);
            }
            let n = nval as i32 + oval;
            if libc::setpriority(libc::PRIO_PROCESS, 0, n) == -1 && *libc::__error() != 0 {
                let e = strerror_last();
                self.stderror(ERR_SYSTEM, &[Arg::S(b"setpriority"), Arg::S(e.as_bytes())]);
            }
        }
    }

    pub fn prusage(&mut self, r0: &libc::rusage, r1: &libc::rusage, e: &libc::timeval, b: &libc::timeval) {
        let ohaderr = self.haderr;
        let t: i64 = (r1.ru_utime.tv_sec - r0.ru_utime.tv_sec) as i64 * 100
            + (r1.ru_utime.tv_usec - r0.ru_utime.tv_usec) as i64 / 10000
            + (r1.ru_stime.tv_sec - r0.ru_stime.tv_sec) as i64 * 100
            + (r1.ru_stime.tv_usec - r0.ru_stime.tv_usec) as i64 / 10000;
        let ms: i64 = (e.tv_sec - b.tv_sec) as i64 * 100 + (e.tv_usec - b.tv_usec) as i64 / 10000;
        let mut cp: Vec<u8> = b"%Uu %Ss %E %P\t%X+%Dk %I+%Oio %Fpf+%Ww".to_vec();
        self.set_haderr(false);
        if let Some(vp) = self.adrof("time") {
            if vp.len() >= 2 {
                cp = c2bytes(&vp[1]);
            }
        }
        let mut i = 0;
        while i < cp.len() {
            if cp[i] != b'%' {
                self.xputchar(cp[i] as i32);
                i += 1;
                continue;
            }
            if i + 1 >= cp.len() {
                break;
            }
            i += 1;
            match cp[i] {
                b'U' => self.pdeltat(&r1.ru_utime, &r0.ru_utime),
                b'S' => self.pdeltat(&r1.ru_stime, &r0.ru_stime),
                b'E' => self.pcsecs(ms),
                b'P' => {
                    let v: i64 = if ms == 0 { 0 } else { (t as f64 * 1000.0 / ms as f64) as i64 };
                    self.xprintf("%ld.%01ld%%", &[Arg::I(v / 10), Arg::I(v % 10)]);
                }
                b'W' => {
                    let v = r1.ru_nswap - r0.ru_nswap;
                    self.xprintf("%ld", &[Arg::I(v as i64)]);
                }
                b'X' => {
                    let v = if t == 0 { 0 } else { (r1.ru_ixrss - r0.ru_ixrss) as i64 / t };
                    self.xprintf("%lld", &[Arg::I(v)]);
                }
                b'D' => {
                    let v = if t == 0 {
                        0
                    } else {
                        ((r1.ru_idrss + r1.ru_isrss) - (r0.ru_idrss + r0.ru_isrss)) as i64 / t
                    };
                    self.xprintf("%lld", &[Arg::I(v)]);
                }
                b'K' => {
                    let v = if t == 0 {
                        0
                    } else {
                        ((r1.ru_ixrss + r1.ru_isrss + r1.ru_idrss) - (r0.ru_ixrss + r0.ru_idrss + r0.ru_isrss)) as i64 / t
                    };
                    self.xprintf("%lld", &[Arg::I(v)]);
                }
                b'M' => self.xprintf("%ld", &[Arg::I(r1.ru_maxrss as i64)]),
                b'F' => self.xprintf("%ld", &[Arg::I((r1.ru_majflt - r0.ru_majflt) as i64)]),
                b'R' => self.xprintf("%ld", &[Arg::I((r1.ru_minflt - r0.ru_minflt) as i64)]),
                b'I' => self.xprintf("%ld", &[Arg::I((r1.ru_inblock - r0.ru_inblock) as i64)]),
                b'O' => self.xprintf("%ld", &[Arg::I((r1.ru_oublock - r0.ru_oublock) as i64)]),
                b'r' => self.xprintf("%ld", &[Arg::I((r1.ru_msgrcv - r0.ru_msgrcv) as i64)]),
                b's' => self.xprintf("%ld", &[Arg::I((r1.ru_msgsnd - r0.ru_msgsnd) as i64)]),
                b'k' => self.xprintf("%ld", &[Arg::I((r1.ru_nsignals - r0.ru_nsignals) as i64)]),
                b'w' => self.xprintf("%ld", &[Arg::I((r1.ru_nvcsw - r0.ru_nvcsw) as i64)]),
                b'c' => self.xprintf("%ld", &[Arg::I((r1.ru_nivcsw - r0.ru_nivcsw) as i64)]),
                _ => {}
            }
            i += 1;
        }
        self.xputchar('\n' as i32);
        self.set_haderr(ohaderr);
    }

    fn pdeltat(&mut self, t1: &libc::timeval, t0: &libc::timeval) {
        let td = tvsub(t1, t0);
        self.xprintf("%lld.%03ld", &[Arg::I(td.tv_sec as i64), Arg::I(td.tv_usec as i64 / 1000)]);
    }

    pub fn psecs(&mut self, l: i64) {
        let mut i = l / 3600;
        if i != 0 {
            self.xprintf("%d:", &[Arg::I(i)]);
            i = l % 3600;
            self.p2dig(i / 60);
        } else {
            i = l;
            self.xprintf("%d", &[Arg::I(i / 60)]);
        }
        i %= 60;
        self.xprintf(":", &[]);
        self.p2dig(i);
    }

    pub fn pcsecs(&mut self, l: i64) {
        let mut i = l / 360000;
        if i != 0 {
            self.xprintf("%d:", &[Arg::I(i)]);
            i = (l % 360000) / 100;
            self.p2dig(i / 60);
        } else {
            i = l / 100;
            self.xprintf("%d", &[Arg::I(i / 60)]);
        }
        i %= 60;
        self.xprintf(":", &[]);
        self.p2dig(i);
        self.xprintf(".", &[]);
        self.p2dig(l % 100);
    }

    fn p2dig(&mut self, i: i64) {
        self.xprintf("%u%u", &[Arg::U((i / 10) as u64), Arg::U((i % 10) as u64)]);
    }
}
