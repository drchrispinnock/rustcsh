//! tc.who.c: watching logins and logouts ($watch, log).
use crate::chars::*;
use crate::errors::*;
use crate::shell::*;

const ONLINE: u32 = 0o1;
const OFFLINE: u32 = 0o2;
const CHANGED: u32 = 0o4;
const STMASK: u32 = 0o7;
const ANNOUNCE: u32 = 0o10;
const CLEARED: u32 = 0o20;
const MAILINTVL: i64 = 600;
const PATH_UTMP: &str = "/var/run/utmpx";

#[derive(Clone, Debug, Default)]
pub struct Who {
    pub tty: Vec<u8>,
    pub name: Vec<u8>,
    pub new: Vec<u8>,
    pub host: Vec<u8>,
    pub time: i64,
    pub status: u32,
}

pub struct WatchState {
    pub list: Vec<Who>,
    pub period: i64,
    pub stlast: i64,
    pub cur: Option<Who>,
}

impl Default for WatchState {
    fn default() -> Self {
        WatchState { list: Vec::new(), period: 0, stlast: 1, cur: None }
    }
}

fn cfield(b: &[libc::c_char]) -> Vec<u8> {
    b.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

impl Shell {
    pub fn resetwatch(&mut self) {
        self.watch.period = 0;
        self.watch.stlast = 0;
    }

    pub fn watch_login(&mut self, force: bool) {
        let firsttime = self.watch.stlast == 1;
        let v = self.adrof("watch");
        if v.is_none() && !force {
            return;
        }
        let mut vp: Vec<Str> = Vec::new();
        let mut interval = MAILINTVL;
        if !force {
            vp = v.unwrap();
            crate::glob::trim(&mut vp);
            if vp.len() % 2 == 1 {
                let first = vp.remove(0);
                if !first.is_empty() && first.iter().all(|&c| is_digit(c)) {
                    interval = self.getn(&first) * 60;
                }
            }
        } else {
            interval = 0;
        }
        let t = unsafe { libc::time(std::ptr::null_mut()) } as i64;
        if t - self.watch.period < interval {
            return;
        }
        self.watch.period = t;
        let st = match crate::exp::stat_path(PATH_UTMP.as_bytes()) {
            None => {
                if !force {
                    self.xprintf("cannot stat %s.  Please \"unset watch\".\n", &[crate::printf::Arg::S(PATH_UTMP.as_bytes())]);
                }
                return;
            }
            Some(s) => s,
        };
        if self.watch.stlast == st.st_mtime as i64 {
            return;
        }
        self.watch.stlast = st.st_mtime as i64;
        for wp in self.watch.list.iter_mut() {
            wp.status = OFFLINE | CLEARED;
        }
        unsafe {
            libc::setutxent();
            loop {
                let u = libc::getutxent();
                if u.is_null() {
                    break;
                }
                let u = &*u;
                if u.ut_type != libc::USER_PROCESS {
                    continue;
                }
                let line = cfield(&u.ut_line);
                let name = cfield(&u.ut_user);
                let host = cfield(&u.ut_host);
                let utime = u.ut_tv.tv_sec as i64;
                if name.is_empty() && line.is_empty() {
                    continue;
                }
                let pos = self.watch.list.iter().position(|w| w.tty >= line);
                match pos {
                    Some(i) if self.watch.list[i].tty == line => {
                        let wp = &mut self.watch.list[i];
                        if utime < wp.time {
                            continue;
                        }
                        if name.is_empty() {
                            wp.time = utime;
                            wp.status = OFFLINE;
                        } else if name == wp.name {
                            wp.time = utime;
                            wp.status = ONLINE | ANNOUNCE;
                        } else {
                            wp.new = name;
                            wp.host = host;
                            wp.time = utime;
                            wp.status = if wp.name.is_empty() { ONLINE } else { CHANGED };
                        }
                    }
                    _ => {
                        let mut nw = Who { tty: line, host, time: utime, ..Default::default() };
                        if name.is_empty() {
                            nw.status = OFFLINE;
                        } else {
                            nw.new = name;
                            nw.status = ONLINE;
                        }
                        let at = pos.unwrap_or(self.watch.list.len());
                        self.watch.list.insert(at, nw);
                    }
                }
            }
            libc::endutxent();
        }
        if force || vp.is_empty() {
            return;
        }
        let mut k = 0;
        let mut alldone = false;
        while !alldone && k + 1 < vp.len() && !vp[k].is_empty() && !vp[k + 1].is_empty() {
            let (pu, pt) = (vp[k].clone(), vp[k + 1].clone());
            k += 2;
            if eq(&pu, "any") && eq(&pt, "any") {
                alldone = true;
            }
            for i in 0..self.watch.list.len() {
                let wp = self.watch.list[i].clone();
                let um = eq(&pu, "any")
                    || crate::glob::gmatch_csh(self, &bytes2c(&wp.name), &pu)
                    || crate::glob::gmatch_csh(self, &bytes2c(&wp.new), &pu);
                let tm = eq(&pt, "any") || crate::glob::gmatch_csh(self, &bytes2c(&wp.tty), &pt);
                if wp.status & ANNOUNCE != 0 || !um || !tm {
                    continue;
                }
                if wp.status & CLEARED != 0 {
                    let period = self.watch.period;
                    let w = &mut self.watch.list[i];
                    w.time = period;
                    w.status &= !CLEARED;
                }
                let wp = self.watch.list[i].clone();
                if wp.status & OFFLINE != 0 && !wp.name.is_empty() {
                    if !firsttime {
                        self.print_who(&wp);
                    }
                    let w = &mut self.watch.list[i];
                    w.name.clear();
                    w.status |= ANNOUNCE;
                    continue;
                }
                if wp.status & (ONLINE | CHANGED) != 0 {
                    if !firsttime {
                        self.print_who(&wp);
                    }
                    let w = &mut self.watch.list[i];
                    w.name = w.new.clone();
                    w.status |= ANNOUNCE;
                }
            }
        }
    }

    fn print_who(&mut self, wp: &Who) {
        let cp = match self.adrof("who") {
            Some(v) if !v.is_empty() => v[0].clone(),
            _ => s2c("%n has %a %l from %m."),
        };
        self.watch.cur = Some(wp.clone());
        let s = self.tprintf(crate::prompt::FMT_WHO, &cp, None, wp.time, None);
        self.watch.cur = None;
        for c in s {
            self.xputwchar(c);
        }
        self.xputchar('\n' as i32);
    }

    /// who_info: %n %a %l %m %M for the who format.
    pub fn who_info(&self, c: char) -> Vec<u8> {
        let wp = match &self.watch.cur {
            None => return Vec::new(),
            Some(w) => w,
        };
        match c {
            'n' => match wp.status & STMASK {
                ONLINE | CHANGED => wp.new.clone(),
                OFFLINE => wp.name.clone(),
                _ => Vec::new(),
            },
            'a' => match wp.status & STMASK {
                ONLINE => b"logged on".to_vec(),
                OFFLINE => b"logged off".to_vec(),
                CHANGED => {
                    let mut v = b"replaced ".to_vec();
                    v.extend_from_slice(&wp.name);
                    v.extend_from_slice(b" on");
                    v
                }
                _ => Vec::new(),
            },
            'm' | 'M' => {
                if wp.host.is_empty() {
                    return b"local".to_vec();
                }
                let h = &wp.host;
                if c == 'M' {
                    return h.to_ascii_lowercase();
                }
                // up to the first '.', keeping a ":display" part
                let mut out = Vec::new();
                let mut flg = if h.first().map(|b| b.is_ascii_digit()).unwrap_or(false) { 0u8 } else { b'.' };
                let mut i = 0;
                while i < h.len() {
                    if h[i] == flg {
                        match h[i..].iter().position(|&b| b == b':') {
                            None => break,
                            Some(j) => i += j,
                        }
                    }
                    if h[i] == b':' {
                        flg = 0;
                    }
                    out.push(h[i].to_ascii_lowercase());
                    i += 1;
                }
                out
            }
            'l' => wp.tty.clone(),
            _ => vec![b'%', c as u8],
        }
    }

    pub fn dolog(&mut self) {
        if self.adrof("watch").is_none() {
            self.stderror(ERR_NOWATCH, &[]);
        }
        self.resetwatch();
        for w in self.watch.list.iter_mut() {
            w.name.clear();
        }
    }
}
