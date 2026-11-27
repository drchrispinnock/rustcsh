//! sh.hist.c: history list management.
use crate::chars::*;
use crate::errors::*;
use crate::printf::Arg;
use crate::shell::*;

pub const HIST_PURGE: i32 = -500000;

pub const HIST_ONLY: i32 = 0x001;
pub const HIST_SAVE: i32 = 0x002;
pub const HIST_LOAD: i32 = 0x004;
pub const HIST_REV: i32 = 0x008;
pub const HIST_CLEAR: i32 = 0x010;
pub const HIST_MERGE: i32 = 0x020;
pub const HIST_TIME: i32 = 0x040;

#[derive(Clone, Debug)]
pub struct Hist {
    /// Words, including the trailing "\n" word for real commands.
    pub hlex: Vec<Str>,
    pub hnum: i32,
    pub href: i32,
    pub htime: i64,
    pub histline: Option<Str>,
}

impl Hist {
    /// The event's words without the final newline word.
    pub fn words_nonl(&self) -> Vec<Str> {
        let mut v = self.hlex.clone();
        if v.last().map(|w| w.first() == Some(&('\n' as Char))).unwrap_or(false) {
            v.pop();
        }
        v
    }
}

fn now() -> i64 {
    unsafe { libc::time(std::ptr::null_mut()) as i64 }
}

impl Shell {
    fn discard_excess(&mut self, hlen: i32) {
        if self.histlist.is_empty() {
            return;
        }
        let hl = hlen.max(0) as usize;
        while self.histlist.len() > hl {
            let np = &self.histlist[0];
            if self.eventno - np.href >= hlen || hlen == 0 {
                self.histlist.remove(0);
            } else {
                break;
            }
        }
        while self.histlist.len() > hl {
            let np = self.histlist.last().unwrap();
            if self.eventno - np.href >= hlen || hlen == 0 {
                self.histlist.pop();
            } else {
                break;
            }
        }
        if self.histlist.len().saturating_sub((hlen >> 4).max(0) as usize) <= hl {
            return;
        }
        let mut i = 0;
        while self.histlist.len() > hl && i < self.histlist.len() {
            let np = &self.histlist[i];
            if self.eventno - np.href >= hlen || hlen == 0 {
                self.histlist.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Add the command to the history list.
    pub fn savehist(&mut self, sp: Option<&Vec<Str>>, mflg: bool) {
        if let Some(sp) = sp {
            if sp.first().map(|w| w.first() == Some(&('\n' as Char))).unwrap_or(true) {
                return;
            }
            self.eventno += 1;
            let ev = self.eventno;
            let hl = self.histlen;
            self.enthist(ev, sp.clone(), true, mflg, hl);
        }
        let hl = self.histlen;
        self.discard_excess(hl);
    }

    pub fn enthist_purge(&mut self, lp: Vec<Str>) {
        self.enthist(HIST_PURGE, lp, false, false, -1);
    }

    /// Enter a new command into the history list. Returns its index.
    pub fn enthist(&mut self, event: i32, lp: Vec<Str>, docopy: bool, mflg: bool, _hlen: i32) -> usize {
        let dp = self.varval("histdup");
        let mut reuse: Option<usize> = None;
        let mut ptime_hint = false;
        let _ = ptime_hint;
        if !dp.is_empty() {
            if eq(&dp, "erase") {
                if let Some(i) = self.histlist.iter().position(|h| h.hlex == lp) {
                    let ht = self.histlist[i].htime;
                    if self.htime != 0 && ht > self.htime {
                        self.htime = ht;
                    }
                    ptime_hint = true;
                    self.histlist.remove(i);
                }
            } else if eq(&dp, "all") {
                if let Some(i) = self.histlist.iter().position(|h| h.hlex == lp) {
                    self.eventno -= 1;
                    reuse = Some(i);
                }
            } else if eq(&dp, "prev") {
                if !self.histlist.is_empty() && self.histlist[0].hlex == lp {
                    reuse = Some(0);
                    self.eventno -= 1;
                }
            }
        }
        let t = if self.htime != 0 {
            let t = self.htime;
            self.htime = 0;
            t
        } else {
            now()
        };
        if let Some(i) = reuse {
            self.histlist[i].htime = t;
            return i;
        }
        let histline = if docopy && self.histvalid { Some(self.histline.clone()) } else { None };
        let mut np = Hist { hlex: lp, hnum: event, href: event, htime: t, histline };
        let pos;
        if mflg {
            // Insert so that the times are decreasing.
            // Insert after the last entry whose time is >= ours (C's
            // mergeInsertionPoint followed by the duplicate scan).
            let mut k = 0;
            while k < self.histlist.len() && self.histlist[k].htime > np.htime {
                k += 1;
            }
            while k < self.histlist.len() && self.histlist[k].htime == np.htime {
                if self.histlist[k].hlex == np.hlex {
                    self.eventno -= 1;
                    return k;
                }
                k += 1;
            }
            // bubble Hnum & Href down
            for p in 0..k {
                let (n, r) = (self.histlist[p].hnum, self.histlist[p].href);
                self.histlist[p].hnum = np.hnum;
                self.histlist[p].href = np.href;
                np.hnum = n;
                np.href = r;
            }
            pos = k;
        } else {
            pos = 0;
        }
        self.histlist.insert(pos, np);
        pos
    }

    fn phist(&mut self, idx: usize, hflg: i32) {
        let hp = self.histlist[idx].clone();
        if hp.href < 0 {
            return;
        }
        if hflg & HIST_ONLY != 0 {
            let old = self.output_raw;
            self.output_raw = true;
            if hflg & HIST_TIME != 0 {
                self.xprintf("#+%010lu\n", &[Arg::U(hp.htime as u64)]);
            }
            if self.hist_lit && hp.histline.is_some() {
                self.xprintf("%S\n", &[Arg::W(hp.histline.as_ref().unwrap())]);
            } else {
                self.prlex(&hp.hlex);
            }
            self.output_raw = old;
        } else {
            let mut cp = s2c("%h\t%T\t%R\n");
            if let Some(v) = self.adrof("history") {
                if v.len() >= 2 {
                    cp = v[1].clone();
                }
            }
            let p = self.tprintf(crate::prompt::FMT_HISTORY, &cp, None, hp.htime, Some(&hp));
            for c in p {
                self.xputwchar(c);
            }
        }
    }

    fn dophist(&mut self, mut n: i32, hflg: i32) {
        if hflg & HIST_REV == 0 {
            let len = self.histlist.len();
            if len == 0 {
                return;
            }
            let start = if n < 0 || n as usize >= len {
                len - 1
            } else {
                let mut i = 0;
                loop {
                    n -= 1;
                    if !(n > 0 && i + 1 < len) {
                        break;
                    }
                    i += 1;
                }
                i
            };
            let mut i = start as isize;
            while i >= 0 {
                self.phist(i as usize, hflg);
                i -= 1;
            }
        } else {
            let mut i = 0;
            while n > 0 && i < self.histlist.len() {
                n -= 1;
                self.phist(i, hflg);
                i += 1;
            }
        }
    }

    pub fn dohist(&mut self, vp: &[Str]) {
        let h = self.varval("history");
        if self.getn(&h) == 0 {
            return;
        }
        let mut hflg = 0;
        let mut i = 1;
        while i < vp.len() && vp[i].first() == Some(&('-' as Char)) {
            for &c in &vp[i][1..] {
                match char::from_u32(c).unwrap_or('\0') {
                    'c' => hflg |= HIST_CLEAR,
                    'h' => hflg |= HIST_ONLY,
                    'r' => hflg |= HIST_REV,
                    'S' => hflg |= HIST_SAVE,
                    'L' => hflg |= HIST_LOAD,
                    'M' => hflg |= HIST_MERGE,
                    'T' => hflg |= HIST_TIME,
                    _ => self.stderror(ERR_HISTUS, &[Arg::S(b"chrSLMT")]),
                }
            }
            i += 1;
        }
        if hflg & HIST_CLEAR != 0 {
            self.histlist.clear();
        }
        let arg = vp.get(i).cloned();
        if hflg & (HIST_LOAD | HIST_MERGE) != 0 {
            self.loadhist(arg, hflg & HIST_MERGE != 0);
        } else if hflg & HIST_SAVE != 0 {
            self.rechist(arg, true);
        } else {
            let n = match &arg {
                Some(a) => self.getn(a),
                None => {
                    let h = self.varval("history");
                    self.getn(&h)
                }
            };
            self.dophist(n as i32, hflg);
        }
    }

    pub fn fmthist(&self, fmt: char, hp: &Hist) -> Vec<u8> {
        match fmt {
            'h' => crate::printf::sprintf("%6d", &[Arg::I(hp.hnum as i64)]),
            'R' => {
                if self.hist_lit && hp.histline.is_some() {
                    c2bytes_q(hp.histline.as_ref().unwrap())
                } else {
                    c2bytes_q(&sprlex(&hp.hlex))
                }
            }
            _ => Vec::new(),
        }
    }

    pub fn rechist(&mut self, xfname: Option<Str>, rf: bool) {
        if xfname.is_none() && !rf {
            return;
        }
        let ophup = self.phup_disabled;
        self.phup_disabled = true;
        let mut snum = self.varval("savehist");
        if snum.is_empty() {
            snum = self.varval("history");
            if snum.is_empty() {
                snum = s2c("2147483647");
            }
        }
        let fname = match xfname {
            None => {
                let f = self.varval("histfile");
                if f.is_empty() {
                    spl(&self.varval("home"), &s2c("/.history"))
                } else {
                    f
                }
            }
            Some(f) => self.globone(&f, crate::glob::G_ERROR),
        };
        let oldidfds = self.didfds;
        self.didfds = false;
        if let Some(sh) = self.adrof("savehist") {
            let merge = sh.iter().skip(1).any(|w| eq(w, "merge"));
            if merge {
                let fc = fname.clone();
                let _ = self.catch_reset(|s| s.loadhist(Some(fc), true));
            }
        }
        let path = format!("{}.{}", c2s(&fname), self.randsuf());
        let cpath = std::ffi::CString::new(path.clone()).unwrap();
        let fp = unsafe { libc::open(cpath.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o600) };
        if fp == -1 {
            self.didfds = oldidfds;
            self.phup_disabled = ophup;
            return;
        }
        unsafe {
            let cf = c2cstring(&fname);
            let mut st: libc::stat = std::mem::zeroed();
            if libc::stat(cf.as_ptr(), &mut st) != -1 {
                libc::fchown(fp, st.st_uid, st.st_gid);
                libc::fchmod(fp, st.st_mode);
            }
        }
        self.flush();
        let ftmp = self.shout;
        self.shout = fp;
        let dumphist = vec![s2c("history"), s2c("-hT"), snum];
        self.dohist(&dumphist);
        self.flush();
        unsafe { libc::close(fp) };
        self.shout = ftmp;
        self.didfds = oldidfds;
        let cf = c2cstring(&fname);
        unsafe { libc::rename(cpath.as_ptr(), cf.as_ptr()) };
        self.phup_disabled = ophup;
    }

    pub fn loadhist(&mut self, fname: Option<Str>, mflg: bool) {
        let f = match fname {
            Some(f) => f,
            None => {
                let f = self.varval("histfile");
                if !f.is_empty() {
                    f
                } else {
                    s2c("~/.history")
                }
            }
        };
        let cmd = vec![s2c("source"), s2c(if mflg { "-m" } else { "-h" }), f];
        self.dosource(&cmd);
    }

    pub fn sethistory(&mut self, n: i32) {
        self.histlen = n;
        self.discard_excess(n);
    }

    pub fn randsuf(&self) -> String {
        let t = now();
        let pid = unsafe { libc::getpid() };
        format!("{:x}{:x}", t, pid)
    }
}

/// Words joined by spaces (sprlex).
pub fn sprlex(words: &[Str]) -> Str {
    let mut out: Str = Vec::new();
    for (i, w) in words.iter().enumerate() {
        if w.first() == Some(&('\n' as Char)) {
            break;
        }
        if i > 0 {
            out.push(' ' as Char);
        }
        out.extend_from_slice(w);
    }
    out
}

fn c2bytes_q(s: &[Char]) -> Vec<u8> {
    let mut out = Vec::new();
    for &c in s {
        one_wctomb(&mut out, c & TRIM);
    }
    out
}
