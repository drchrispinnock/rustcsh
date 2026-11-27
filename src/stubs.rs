//! Builtins from tw.*, tc.sched.c, tc.who.c, ed.* that depend on terminal
//! or completion machinery. Implemented to the extent needed for scripted
//! use.
use crate::chars::*;
use crate::errors::*;
use crate::glob::*;
use crate::printf::Arg;
use crate::set::*;
use crate::shell::*;

impl Shell {
    pub fn docomplete(&mut self, v: &[Str]) {
        if v.len() < 2 {
            let items: Vec<(Str, Var)> = self.completions.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            for (name, var) in items {
                self.handle_pending_signals();
                self.xprintf("%s\t", &[Arg::S(&c2bytes(&name))]);
                self.tw_pr(&var.vec);
                self.xputchar('\n' as i32);
            }
        } else if v.len() == 2 {
            let p = stripped(&v[1]);
            if let Some(var) = self.completions.get(&p).cloned() {
                self.tw_pr(&var.vec);
                self.xputchar('\n' as i32);
            } else {
                // tw_find: first entry whose name glob-matches
                let keys: Vec<Str> = self.completions.keys().cloned().collect();
                for k in keys {
                    if gmatch_csh(self, &p, &k) {
                        let var = self.completions.get(&k).cloned().unwrap();
                        self.tw_pr(&var.vec);
                        self.xputchar('\n' as i32);
                        break;
                    }
                }
            }
        } else {
            let name = stripped(&v[1]);
            let mut vec: Vec<Str> = v[2..].to_vec();
            let gflag = self.tglob(&vec);
            if gflag != 0 {
                vec = match self.globall(&vec, gflag) {
                    None => self.stderror(ERR_NAME | ERR_NOMATCH, &[]),
                    Some(x) => x,
                };
            }
            trim(&mut vec);
            self.completions.insert(name, Var { vec, flags: VAR_READWRITE });
        }
    }

    fn tw_pr(&mut self, cmp: &[Str]) {
        for (i, w) in cmp.iter().enumerate() {
            self.xputchar('\'' as i32);
            let mut osp = false;
            for &c in w {
                let sp = is_space(c);
                if sp && osp {
                    continue;
                }
                self.xputwchar(c);
                osp = sp;
            }
            self.xputchar('\'' as i32);
            if i + 1 < cmp.len() {
                self.xputchar(' ' as i32);
            }
        }
    }

    pub fn douncomplete(&mut self, v: &[Str]) {
        for pat in &v[1..] {
            loop {
                let keys: Vec<Str> = self.completions.keys().cloned().collect();
                let mut found = None;
                for k in keys {
                    if gmatch_csh(self, &k, pat) {
                        found = Some(k);
                        break;
                    }
                }
                match found {
                    Some(k) => {
                        self.completions.remove(&k);
                    }
                    None => break,
                }
            }
        }
    }

    pub fn showall(&mut self, _v: &[Str]) {}


    pub fn dotermname(&mut self, v: &[Str]) {
        let term = match v.get(1) {
            Some(t) => t.clone(),
            None => {
                let t = self.varval("term");
                if t.is_empty() {
                    self.stderror(ERR_NAME | ERR_TERMINAL, &[]);
                }
                t
            }
        };
        self.xprintf("%S\n", &[Arg::W(&term)]);
    }

    // ---- sched (tc.sched.c) ---------------------------------------
    pub fn dosched(&mut self, v: &[Str]) {
        let cp = match v.get(1) {
            None => {
                let mut fmt = self.varval("sched");
                if fmt.is_empty() {
                    fmt = s2c("%h\t%T\t%R\n");
                }
                let items = self.sched.clone();
                for (k, (t, cmd)) in items.iter().enumerate() {
                    let mut buf: Str = Vec::new();
                    for (i, w) in cmd.iter().enumerate() {
                        if i > 0 {
                            buf.push(' ' as Char);
                        }
                        buf.extend_from_slice(w);
                    }
                    self.sched_count = k as i64 + 1;
                    let bs = c2s(&buf);
                    let out = self.tprintf(crate::prompt::FMT_SCHED, &fmt, Some(&bs), *t, None);
                    for c in out {
                        self.xputwchar(c);
                    }
                }
                return;
            }
            Some(c) => c.clone(),
        };
        if cp.first() == Some(&('-' as Char)) {
            if self.sched.is_empty() {
                self.stderror(ERR_NOSCHED, &[]);
            }
            if v.len() > 2 {
                self.stderror(ERR_SCHEDUSAGE, &[]);
            }
            let count = crate::proc::atoi(&c2s(&cp[1..]));
            if count <= 0 {
                self.stderror(ERR_SCHEDUSAGE, &[]);
            }
            if count as usize > self.sched.len() {
                self.stderror(ERR_SCHEDEV, &[]);
            }
            self.sched.remove(count as usize - 1);
            return;
        }
        if v.len() < 3 {
            self.stderror(ERR_SCHEDCOM, &[]);
        }
        let mut i = 0;
        let mut relative = false;
        if !is_digit(cp[0]) {
            if cp[0] != '+' as Char {
                self.stderror(ERR_SCHEDUSAGE, &[]);
            }
            i += 1;
            relative = true;
        }
        let mut minutes = 0;
        let mut hours = crate::proc::atoi(&c2s(&cp[i..]));
        let at = |k: usize| cp.get(k).copied().unwrap_or(0);
        while at(i) != 0 && at(i) != ':' as Char && at(i) != 'a' as Char && at(i) != 'p' as Char {
            i += 1;
        }
        if at(i) == ':' as Char {
            i += 1;
            minutes = crate::proc::atoi(&c2s(&cp[i..]));
        }
        if hours < 0 || minutes < 0 || hours > 23 || minutes > 59 {
            self.stderror(ERR_SCHEDTIME, &[]);
        }
        while at(i) != 0 && at(i) != 'p' as Char && at(i) != 'a' as Char {
            i += 1;
        }
        if at(i) != 0 && relative {
            self.stderror(ERR_SCHEDREL, &[]);
        }
        if at(i) == 'p' as Char {
            hours += 12;
        }
        let cur = unsafe { libc::time(std::ptr::null_mut()) } as i64;
        let ltp = unsafe {
            let tt: libc::time_t = cur as libc::time_t;
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&tt, &mut tm);
            tm
        };
        let (mut dh, mut dm) = (hours as i64, minutes as i64);
        if !relative {
            dh = hours as i64 - ltp.tm_hour as i64;
            if dh < 0 {
                dh += 24;
            }
            dm = minutes as i64 - ltp.tm_min as i64;
            if dm < 0 {
                dm += 60;
                dh -= 1;
                if dh < 0 {
                    dh = 23;
                }
            }
        }
        let when = cur - ltp.tm_sec as i64 + dh * 3600 + dm * 60;
        let pos = self.sched.iter().position(|(t, _)| when < *t).unwrap_or(self.sched.len());
        self.sched.insert(pos, (when, v[2..].to_vec()));
    }

    pub fn sched_run(&mut self) {
        let now = unsafe { libc::time(std::ptr::null_mut()) } as i64;
        while let Some((t, _)) = self.sched.first() {
            if *t >= now {
                break;
            }
            let (_, cmd) = self.sched.remove(0);
            let mut w = cmd;
            w.push(s2c("\n"));
            let r = self.catch_reset(|s| {
                let mut w = w;
                s.alias(&mut w);
                let n = w.len();
                let mut t = s.syntax(&w, 0, n, 0);
                s.execute(t.as_deref_mut(), -1, None, None, true);
            });
            let _ = r;
        }
    }

}

