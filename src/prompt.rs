//! tc.prompt.c: prompt and format-string expansion.
use crate::chars::*;
use crate::hist::Hist;
use crate::printf::Arg;
use crate::shell::*;

pub const FMT_PROMPT: i32 = 0;
pub const FMT_WHO: i32 = 1;
pub const FMT_HISTORY: i32 = 2;
pub const FMT_SCHED: i32 = 3;

const STANDOUT: Char = 0x0200_0000;
const BOLD: Char = 0x0400_0000;
const UNDER: Char = 0x0800_0000;

static DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
static MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn itoa(n: i64, min_digits: usize, attr: Char) -> Str {
    let mut s = n.abs().to_string();
    while s.len() < min_digits {
        s.insert(0, '0');
    }
    if n < 0 {
        s.insert(0, '-');
    }
    s.chars().map(|c| c as Char | attr).collect()
}

fn append_mbs(buf: &mut Str, b: &[u8], attr: Char) {
    for c in bytes2c(b) {
        buf.push(c | attr);
    }
}

impl Shell {
    pub fn printprompt(&mut self, promptno: i32, s: Option<&str>) {
        let lclock = unsafe { libc::time(std::ptr::null_mut()) } as i64;
        let cp = match promptno {
            1 => self.varval("prompt2"),
            2 => self.varval("prompt3"),
            3 => match self.oprompt.clone() {
                Some((c, st)) => {
                    let p = self.tprintf(FMT_PROMPT, &c, st.as_deref(), lclock, None);
                    self.emit_prompt(&p);
                    return;
                }
                None => self.varval("prompt"),
            },
            _ => self.varval("prompt"),
        };
        if promptno < 2 {
            self.oprompt = Some((cp.clone(), s.map(|x| x.to_string())));
        }
        let p = self.tprintf(FMT_PROMPT, &cp, s, lclock, None);
        self.prompt_str = p.clone();
        if !self.editing {
            self.emit_prompt(&p);
        }
        if promptno == 0 {
            let rp = self.varval("rprompt");
            let r = self.tprintf(FMT_PROMPT, &rp, None, lclock, None);
            self.rprompt_str = r.clone();
            if !self.editing && !r.is_empty() {
                for c in r {
                    self.putwraw(c);
                }
                self.putraw(' ' as i32);
                self.flush();
            }
        }
    }

    fn emit_prompt(&mut self, p: &[Char]) {
        for &c in p {
            self.putwraw(c);
        }
        self.flush();
    }

    pub fn tprintf(&mut self, what: i32, fmt: &[Char], s: Option<&str>, tim: i64, info: Option<&Hist>) -> Str {
        let mut buf: Str = Vec::new();
        let mut attributes: Char = 0;
        let t = unsafe {
            let tt: libc::time_t = tim as libc::time_t;
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&tt, &mut tm);
            tm
        };
        let mut i = 0usize;
        let at = |k: usize| fmt.get(k).copied().unwrap_or(0);
        while i < fmt.len() && fmt[i] != 0 {
            let c = fmt[i];
            if c == '%' as Char && at(i + 1) != 0 {
                i += 1;
                let cc = fmt[i];
                match char::from_u32(cc & TRIM).unwrap_or('\0') {
                    'R' => {
                        if what == FMT_HISTORY {
                            if let Some(h) = info {
                                let cz = self.fmthist('R', h);
                                append_mbs(&mut buf, &cz, attributes);
                            }
                        } else if let Some(st) = s {
                            append_mbs(&mut buf, st.as_bytes(), attributes);
                        }
                    }
                    '#' => {
                        let scp = if self.uid == 0 || self.euid == 0 { self.prchroot } else { self.prch };
                        if scp != 0 {
                            buf.push(attributes | scp);
                        }
                    }
                    '!' | 'h' => {
                        let cz = match (what, info) {
                            (FMT_HISTORY, Some(h)) => self.fmthist('h', h),
                            (FMT_SCHED, _) => self.sched_count.to_string().into_bytes(),
                            _ => (self.eventno + 1).to_string().into_bytes(),
                        };
                        append_mbs(&mut buf, &cz, attributes);
                    }
                    'T' | '@' | 't' | 'p' | 'P' => {
                        let ch = char::from_u32(cc).unwrap_or('T');
                        let mut ampm = 'a';
                        let mut hr = t.tm_hour as i64;
                        let use_ampm = self.adrof("ampm").is_some() || (ch != 'T' && ch != 'P');
                        if use_ampm {
                            if hr >= 12 {
                                if hr > 12 {
                                    hr -= 12;
                                }
                                ampm = 'p';
                            } else if hr == 0 {
                                hr = 12;
                            }
                        }
                        if t.tm_min != 0 || self.print_prompt_did_ding || what != FMT_PROMPT || self.adrof("noding").is_some() {
                            if t.tm_min != 0 {
                                self.print_prompt_did_ding = false;
                            }
                            let pad = if self.adrof("padhour").is_some() { 2 } else { 0 };
                            buf.extend(itoa(hr, pad, attributes));
                            buf.push(attributes | ':' as Char);
                            buf.extend(itoa(t.tm_min as i64, 2, attributes));
                            if ch == 'p' || ch == 'P' {
                                buf.push(attributes | ':' as Char);
                                buf.extend(itoa(t.tm_sec as i64, 2, attributes));
                            }
                            if use_ampm {
                                buf.push(attributes | ampm as Char);
                                buf.push(attributes | 'm' as Char);
                            }
                        } else {
                            for ch in "DING!".chars() {
                                buf.push(attributes | ch as Char);
                            }
                            self.print_prompt_did_ding = true;
                        }
                    }
                    'M' | 'm' | 'n' | 'l' | 'a' if what == FMT_WHO => {
                        let cz = self.who_info(char::from_u32(cc & TRIM).unwrap_or('n'));
                        append_mbs(&mut buf, &cz, attributes);
                    }
                    'M' => {
                        if let Ok(h) = std::env::var("HOST") {
                            append_mbs(&mut buf, h.as_bytes(), attributes);
                        }
                    }
                    'm' => {
                        if let Ok(h) = std::env::var("HOST") {
                            let short = h.split('.').next().unwrap_or("");
                            append_mbs(&mut buf, short.as_bytes(), attributes);
                        }
                    }
                    '~' | '/' | '.' | 'c' | 'C' => {
                        let mut scp = char::from_u32(cc).unwrap_or('/');
                        if scp == 'c' {
                            scp = '.';
                        }
                        let zfull = self.varval("cwd");
                        if zfull.is_empty() {
                            i += 1;
                            continue;
                        }
                        let mut z = zfull.clone();
                        let mut olduser: Option<Str> = None;
                        if scp == '~' || scp == '.' {
                            if let Some((u, rest)) = self.getusername(&zfull) {
                                olduser = Some(u);
                                z = rest;
                            }
                        }
                        let mut updirs: i32 = 0;
                        let mut pdirs = false;
                        let mut zi = 0usize;
                        if scp == '.' || scp == 'C' {
                            let q = 0usize;
                            for &ch in &z {
                                if ch == '/' as Char {
                                    updirs += 1;
                                }
                            }
                            zi = z.len();
                            if scp == 'C' && z.first() != Some(&('/' as Char)) {
                                updirs += 1;
                            }
                            if at(i + 1) == '0' as Char {
                                pdirs = true;
                                i += 1;
                            }
                            let mut skip: i32;
                            if at(i + 1) >= '1' as Char && at(i + 1) <= '9' as Char {
                                skip = (at(i + 1) - '0' as Char) as i32;
                                i += 1;
                            } else {
                                skip = 1;
                            }
                            updirs -= skip;
                            while skip > 0 {
                                skip -= 1;
                                while zi > q && z.get(zi).copied().unwrap_or(0) != '/' as Char {
                                    zi -= 1;
                                }
                                if skip > 0 && zi > q {
                                    zi -= 1;
                                }
                            }
                            if z.get(zi) == Some(&('/' as Char)) && zi != q {
                                zi += 1;
                            }
                        }
                        if let Some(u) = &olduser {
                            if scp == '~' || (scp == '.' && (pdirs || updirs <= 0)) {
                                buf.push(attributes | '~' as Char);
                                for &ch in u {
                                    buf.push(attributes | ch);
                                }
                            }
                        }
                        if updirs > 0 && pdirs {
                            if self.adrof("ellipsis").is_some() {
                                for _ in 0..3 {
                                    buf.push(attributes | '.' as Char);
                                }
                            } else {
                                buf.push(attributes | '/' as Char);
                                buf.push(attributes | '<' as Char);
                                if updirs > 9 {
                                    buf.push(attributes | '9' as Char);
                                    buf.push(attributes | '+' as Char);
                                } else {
                                    buf.push(attributes | ('0' as Char + updirs as Char));
                                }
                                buf.push(attributes | '>' as Char);
                            }
                        }
                        for &ch in &z[zi.min(z.len())..] {
                            buf.push(attributes | ch);
                        }
                    }
                    'n' => {
                        for ch in self.varval("user") {
                            buf.push(attributes | ch);
                        }
                    }
                    'N' => {
                        for ch in self.varval("euser") {
                            buf.push(attributes | ch);
                        }
                    }
                    'l' => {
                        for ch in self.varval("tty") {
                            buf.push(attributes | ch);
                        }
                    }
                    'd' => append_mbs(&mut buf, DAYS[t.tm_wday as usize % 7].as_bytes(), attributes),
                    'D' => buf.extend(itoa(t.tm_mday as i64, 2, attributes)),
                    'w' => append_mbs(&mut buf, MONTHS[t.tm_mon as usize % 12].as_bytes(), attributes),
                    'W' => buf.extend(itoa(t.tm_mon as i64 + 1, 2, attributes)),
                    'y' => buf.extend(itoa((t.tm_year % 100) as i64, 2, attributes)),
                    'Y' => buf.extend(itoa(t.tm_year as i64 + 1900, 4, attributes)),
                    'S' => attributes |= STANDOUT,
                    'B' => attributes |= BOLD,
                    'U' => attributes |= UNDER,
                    's' => attributes &= !STANDOUT,
                    'b' => attributes &= !BOLD,
                    'u' => attributes &= !UNDER,
                    'L' => {}
                    'j' => {
                        let mut njobs: i64 = self.procs.len() as i64 - 1;
                        if njobs == -1 {
                            njobs += 1;
                        }
                        buf.extend(itoa(njobs, 1, attributes));
                    }
                    '?' => {
                        for ch in self.varval("status") {
                            buf.push(attributes | ch);
                        }
                    }
                    '$' => {
                        let (consumed, _) = self.expdollar(&mut buf, fmt, i, attributes);
                        i = consumed;
                        continue;
                    }
                    '%' => buf.push(attributes | '%' as Char),
                    '{' => attributes |= LITERAL,
                    '}' => attributes &= !LITERAL,
                    _ => {
                        buf.push(attributes | '%' as Char);
                        buf.push(attributes | cc);
                    }
                }
                i += 1;
            } else if c == '\\' as Char || c == '^' as Char {
                let (r, ni) = crate::dol::parseescape(fmt, i, true, self);
                buf.push(attributes | r);
                i = ni + 1;
            } else if c == self.hist && self.hist != 0 {
                let cz = match (what, info) {
                    (FMT_HISTORY, Some(h)) => self.fmthist('h', h),
                    _ => (self.eventno + 1).to_string().into_bytes(),
                };
                append_mbs(&mut buf, &cz, attributes);
                i += 1;
            } else {
                buf.push(attributes | c);
                i += 1;
            }
        }
        buf
    }

    /// expdollar: `i` points at the '$'. Returns the index of the next
    /// character to process.
    pub fn expdollar(&mut self, buf: &mut Str, src: &[Char], i: usize, attr: Char) -> (usize, bool) {
        let mut p = i;
        let mut var: Str = Vec::new();
        let mut curly = false;
        loop {
            p += 1;
            let mut c = src.get(p).copied().unwrap_or(0) & TRIM;
            if var.is_empty() && c == '{' as Char && !curly {
                curly = true;
                p += 1;
                c = src.get(p).copied().unwrap_or(0) & TRIM;
            }
            if !alnum(c) && c != '_' as Char {
                break;
            }
            var.push(c);
        }
        if curly && src.get(p).map(|&c| c & TRIM) == Some('}' as Char) {
            p += 1;
        }
        match self.adrof_c(&var) {
            Some(vec) => {
                for (k, w) in vec.iter().enumerate() {
                    for &ch in w {
                        if ch != '\n' as Char && ch != '\r' as Char {
                            buf.push(ch | attr);
                        }
                    }
                    if k + 1 < vec.len() {
                        buf.push(' ' as Char | attr);
                    }
                }
            }
            None => {
                if let Some(val) = self.tgetenv(&var) {
                    for ch in val {
                        if ch != '\n' as Char && ch != '\r' as Char {
                            buf.push(ch | attr);
                        }
                    }
                } else {
                    return (p, false);
                }
            }
        }
        (p, true)
    }

    /// dollar (tw.parse.c): expand $vars in a word; None if one is unset.
    pub fn dollar(&mut self, old: &[Char]) -> Option<Str> {
        let mut buf: Str = Vec::new();
        let mut i = 0;
        while i < old.len() {
            if old[i] != '$' as Char {
                buf.push(old[i]);
                i += 1;
            } else {
                let (ni, ok) = self.expdollar(&mut buf, old, i, QUOTE);
                if !ok {
                    return None;
                }
                i = ni;
            }
        }
        Some(buf)
    }

    // ---- special aliases (tc.func.c) -------------------------------
    pub fn aliasrun(&mut self, cnt: i32, s1: &str, s2: Option<&[Char]>) {
        if self.seterr.is_some() {
            self.cleanhist();
            self.seterr = None;
        }
        let mut w = vec![s2c(s1)];
        if cnt != 1 {
            w.push(s2.map(|x| x.to_vec()).unwrap_or_default());
        }
        let status = self.getstatus();
        self.alias(&mut w);
        let n = w.len();
        let mut t = self.syntax(&w, 0, n, 0);
        if self.seterr.is_some() {
            self.stderror(crate::errors::ERR_OLD, &[]);
        }
        self.psavejob();
        let tp = if self.tpgrp > 0 { self.tpgrp } else { -1 };
        let r = self.catch_reset(|s| s.execute(t.as_deref_mut(), tp, None, None, true));
        self.prestjob();
        if r.is_err() || self.haderr {
            self.haderr = false;
            if self.precmd_active {
                self.precmd();
            }
            if self.postcmd_active {
                self.postcmd();
            }
        }
        self.pendjob();
        self.cleanhist();
        self.setstrstatus(s2c(&status.to_string()));
    }

    fn special_alias(&mut self, name: &str, which: u8) {
        self.pintr_disabled += 1;
        let active = match which {
            0 => &mut self.precmd_active,
            1 => &mut self.postcmd_active,
            2 => &mut self.cwdcmd_active,
            3 => &mut self.beepcmd_active,
            _ => &mut self.periodic_active,
        };
        if *active {
            self.aliasrun(2, "unalias", Some(&s2c(name)));
            self.xprintf("Faulty alias '%s' removed.\n", &[Arg::S(name.as_bytes())]);
        } else {
            *active = true;
            if self.whyles.is_empty() && self.aliases.contains_key(&s2c(name)) {
                self.aliasrun(1, name, None);
            }
        }
        match which {
            0 => self.precmd_active = false,
            1 => self.postcmd_active = false,
            2 => self.cwdcmd_active = false,
            3 => self.beepcmd_active = false,
            _ => self.periodic_active = false,
        }
        self.pintr_disabled -= 1;
    }

    pub fn precmd(&mut self) {
        self.special_alias("precmd", 0);
    }
    pub fn postcmd(&mut self) {
        self.special_alias("postcmd", 1);
    }
    pub fn cwd_cmd(&mut self) {
        self.special_alias("cwdcmd", 2);
    }
    pub fn beep_cmd(&mut self) {
        self.special_alias("beepcmd", 3);
    }
    pub fn period_cmd(&mut self) {
        if !self.whyles.is_empty() {
            return;
        }
        self.pintr_disabled += 1;
        if self.periodic_active {
            self.aliasrun(2, "unalias", Some(&s2c("periodic")));
            self.xprintf("Faulty alias '%s' removed.\n", &[Arg::S(b"periodic")]);
        } else {
            self.periodic_active = true;
            if self.aliases.contains_key(&s2c("periodic")) {
                let vp = self.varval("tperiod");
                if vp.is_empty() {
                    self.aliasrun(1, "periodic", None);
                } else {
                    let interval = self.getn(&vp);
                    let t = unsafe { libc::time(std::ptr::null_mut()) } as i64;
                    if t - self.t_period >= interval * 60 {
                        self.t_period = t;
                        self.aliasrun(1, "periodic", None);
                    }
                }
            }
        }
        self.periodic_active = false;
        self.pintr_disabled -= 1;
    }

    pub fn job_cmd(&mut self, args: &[Char]) {
        if !self.whyles.is_empty() {
            return;
        }
        self.pintr_disabled += 1;
        if self.jobcmd_active {
            self.aliasrun(2, "unalias", Some(&s2c("jobcmd")));
            self.xprintf("Faulty alias '%s' removed.\n", &[Arg::S(b"jobcmd")]);
        } else {
            self.jobcmd_active = true;
            if self.aliases.contains_key(&s2c("jobcmd")) {
                let pp = self.pcurrjob;
                self.aliasrun(2, "jobcmd", Some(args));
                self.pcurrjob = pp;
            }
        }
        self.jobcmd_active = false;
        self.pintr_disabled -= 1;
    }

    pub fn cleanhist(&mut self) {
        while let Some(h) = self.histlist.first() {
            if h.hnum != crate::hist::HIST_PURGE {
                return;
            }
            self.histlist.remove(0);
        }
    }

    pub fn dowhich(&mut self, v: &[Str]) {
        let mut rv = true;
        for w in &v[1..] {
            rv &= self.cmd_expand(w);
        }
        if !rv {
            self.setstatus(1);
        }
    }

    fn cmd_expand(&mut self, cmd: &[Char]) -> bool {
        if let Some(a) = self.aliases.get(cmd).map(|x| x.vec.clone()) {
            self.xprintf("%S: \t aliased to ", &[Arg::W(cmd)]);
            self.blkpr(&a);
            self.xputchar('\n' as i32);
            true
        } else {
            let mut lex = vec![cmd.to_vec(), s2c("\n")];
            self.tellmewhat(&mut lex, false).0
        }
    }

    pub fn gethomedir(&self, us: &[Char]) -> Option<Str> {
        let n = c2cstring(us);
        unsafe {
            let pw = libc::getpwnam(n.as_ptr());
            if pw.is_null() {
                None
            } else {
                Some(bytes2c(std::ffi::CStr::from_ptr((*pw).pw_dir).to_bytes()))
            }
        }
    }

    pub fn gettilde(&mut self, us: &[Char]) -> Option<Str> {
        if us.first() == Some(&('+' as Char)) || us.first() == Some(&('-' as Char)) {
            return None;
        }
        if let Some((_, h)) = self.tilde_cache.iter().find(|(u, _)| u == us) {
            return Some(h.clone());
        }
        let hd = self.gethomedir(us)?;
        self.tilde_cache.push((us.to_vec(), hd.clone()));
        self.tilde_cache.sort_by(|a, b| a.0.cmp(&b.0));
        Some(hd)
    }

    pub fn gethdir(&mut self, home: &[Char]) -> Option<Str> {
        if home.is_empty() {
            let h = self.varval("home");
            if !h.is_empty() {
                return Some(h);
            }
            return None;
        }
        self.gettilde(home)
    }

    /// getusername: if the path starts with a known home dir, return
    /// (user, remainder).
    pub fn getusername(&self, p: &[Char]) -> Option<(Str, Str)> {
        let h = self.varval("home");
        if !h.is_empty() && p.starts_with(&h) && (p.len() == h.len() || p[h.len()] == '/' as Char) {
            return Some((Vec::new(), p[h.len()..].to_vec()));
        }
        for (u, home) in &self.tilde_cache {
            let j = home.len();
            if p.starts_with(home) && (p.len() == j || p[j] == '/' as Char) {
                return Some((u.clone(), p[j..].to_vec()));
            }
        }
        None
    }

    pub fn shlvl(&mut self, mut val: i32) {
        match std::env::var("SHLVL") {
            Ok(cp) => {
                if self.loginsh {
                    val = 1;
                } else {
                    val += crate::proc::atoi(&cp);
                }
                if val <= 0 {
                    if self.is_set("shlvl") {
                        self.unsetv("shlvl");
                    }
                    self.unsetenv_c(&s2c("SHLVL"));
                } else {
                    let p = s2c(&val.to_string());
                    self.setv("shlvl", p.clone(), crate::set::VAR_READWRITE);
                    self.tsetenv("SHLVL", &p);
                }
            }
            Err(_) => {
                self.setcopy("shlvl", &s2c("1"), crate::set::VAR_READWRITE);
                self.tsetenv("SHLVL", &s2c("1"));
            }
        }
    }
}
