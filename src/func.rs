//! sh.func.c and sh.init.c: builtin commands and control flow.
use crate::chars::*;
use crate::dol::parseescape;
use crate::errors::*;
use crate::exp::TEXP_NOGLOB;
use crate::glob::*;
use crate::lex::Ain;
use crate::parse::*;
use crate::printf::Arg;
use crate::set::*;
use crate::shell::*;

pub const TC_BREAK: i32 = 0;
pub const TC_BRKSW: i32 = 1;
pub const TC_CASE: i32 = 2;
pub const TC_DEFAULT: i32 = 3;
pub const TC_ELSE: i32 = 4;
pub const TC_END: i32 = 5;
pub const TC_ENDIF: i32 = 6;
pub const TC_ENDSW: i32 = 7;
pub const TC_EXIT: i32 = 8;
pub const TC_FOREACH: i32 = 9;
pub const TC_GOTO: i32 = 10;
pub const TC_IF: i32 = 11;
pub const TC_LABEL: i32 = 12;
pub const TC_LET: i32 = 13;
pub const TC_SET: i32 = 14;
pub const TC_SWITCH: i32 = 15;
#[allow(dead_code)] // kept to mirror the C TC_* table
pub const TC_TEST: i32 = 16;
#[allow(dead_code)]
pub const TC_THEN: i32 = 17;
pub const TC_WHILE: i32 = 18;

pub static SRCHN: &[(&str, i32)] = &[
    ("@", TC_LET),
    ("break", TC_BREAK),
    ("breaksw", TC_BRKSW),
    ("case", TC_CASE),
    ("default", TC_DEFAULT),
    ("else", TC_ELSE),
    ("end", TC_END),
    ("endif", TC_ENDIF),
    ("endsw", TC_ENDSW),
    ("exit", TC_EXIT),
    ("foreach", TC_FOREACH),
    ("goto", TC_GOTO),
    ("if", TC_IF),
    ("label", TC_LABEL),
    ("set", TC_SET),
    ("switch", TC_SWITCH),
    ("while", TC_WHILE),
];

/// Keyword lookup ignoring heredoc state (used by the parser).
pub fn srchx(cp: &[Char]) -> Option<i32> {
    SRCHN.iter().find(|(n, _)| eq(cp, n)).map(|(_, v)| *v)
}

fn isrchx(n: i32) -> &'static str {
    SRCHN.iter().find(|(_, v)| *v == n).map(|(n, _)| *n).unwrap_or("")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum B {
    Zip,
    Let,
    Alias,
    Alloc,
    Bg,
    Bindkey,
    Break,
    Breaksw,
    Builtins,
    Case,
    Cd,
    Complete,
    Continue,
    Default,
    Dirs,
    Echo,
    Echotc,
    Else,
    End,
    Endif,
    Endsw,
    Eval,
    Exec,
    Exit,
    Fg,
    Filetest,
    Foreach,
    Glob,
    Goto,
    Hashstat,
    History,
    Hup,
    If,
    Jobs,
    Kill,
    Limit,
    Log,
    Login,
    Logout,
    LsF,
    Nice,
    Nohup,
    Notify,
    Onintr,
    Popd,
    Printenv,
    Pushd,
    Rehash,
    Repeat,
    Sched,
    Set,
    Setenv,
    Settc,
    Setty,
    Shift,
    Source,
    Stop,
    Suspend,
    Switch,
    Telltc,
    Termname,
    Time,
    Umask,
    Unalias,
    Uncomplete,
    Unhash,
    Unlimit,
    Unset,
    Unsetenv,
    Wait,
    Where,
    Which,
    While,
    // pseudo builtins
    Label,
    Fg1,
    Bg1,
}

const INF: i32 = i32::MAX;

pub static BFUNC: &[(&str, B, i32, i32)] = &[
    (":", B::Zip, 0, INF),
    ("@", B::Let, 0, INF),
    ("alias", B::Alias, 0, INF),
    ("alloc", B::Alloc, 0, 1),
    ("bg", B::Bg, 0, INF),
    ("bindkey", B::Bindkey, 0, 8),
    ("break", B::Break, 0, 0),
    ("breaksw", B::Breaksw, 0, 0),
    ("builtins", B::Builtins, 0, 0),
    ("case", B::Case, 0, 1),
    ("cd", B::Cd, 0, INF),
    ("chdir", B::Cd, 0, INF),
    ("complete", B::Complete, 0, INF),
    ("continue", B::Continue, 0, 0),
    ("default", B::Default, 0, 0),
    ("dirs", B::Dirs, 0, INF),
    ("echo", B::Echo, 0, INF),
    ("echotc", B::Echotc, 0, INF),
    ("else", B::Else, 0, INF),
    ("end", B::End, 0, 0),
    ("endif", B::Endif, 0, 0),
    ("endsw", B::Endsw, 0, 0),
    ("eval", B::Eval, 0, INF),
    ("exec", B::Exec, 1, INF),
    ("exit", B::Exit, 0, INF),
    ("fg", B::Fg, 0, INF),
    ("filetest", B::Filetest, 2, INF),
    ("foreach", B::Foreach, 3, INF),
    ("glob", B::Glob, 0, INF),
    ("goto", B::Goto, 1, 1),
    ("hashstat", B::Hashstat, 0, 0),
    ("history", B::History, 0, 2),
    ("hup", B::Hup, 0, INF),
    ("if", B::If, 1, INF),
    ("jobs", B::Jobs, 0, 2),
    ("kill", B::Kill, 1, INF),
    ("limit", B::Limit, 0, 3),
    ("log", B::Log, 0, 0),
    ("login", B::Login, 0, 1),
    ("logout", B::Logout, 0, 0),
    ("ls-F", B::LsF, 0, INF),
    ("nice", B::Nice, 0, INF),
    ("nohup", B::Nohup, 0, INF),
    ("notify", B::Notify, 0, INF),
    ("onintr", B::Onintr, 0, 2),
    ("popd", B::Popd, 0, INF),
    ("printenv", B::Printenv, 0, 1),
    ("pushd", B::Pushd, 0, INF),
    ("rehash", B::Rehash, 0, 3),
    ("repeat", B::Repeat, 2, INF),
    ("sched", B::Sched, 0, INF),
    ("set", B::Set, 0, INF),
    ("setenv", B::Setenv, 0, 2),
    ("settc", B::Settc, 2, 2),
    ("setty", B::Setty, 0, INF),
    ("shift", B::Shift, 0, 1),
    ("source", B::Source, 1, INF),
    ("stop", B::Stop, 1, INF),
    ("suspend", B::Suspend, 0, 0),
    ("switch", B::Switch, 1, INF),
    ("telltc", B::Telltc, 0, INF),
    ("termname", B::Termname, 0, 1),
    ("time", B::Time, 0, INF),
    ("umask", B::Umask, 0, 1),
    ("unalias", B::Unalias, 1, INF),
    ("uncomplete", B::Uncomplete, 1, INF),
    ("unhash", B::Unhash, 0, 0),
    ("unlimit", B::Unlimit, 0, INF),
    ("unset", B::Unset, 1, INF),
    ("unsetenv", B::Unsetenv, 1, INF),
    ("wait", B::Wait, 0, 0),
    ("where", B::Where, 1, INF),
    ("which", B::Which, 1, INF),
    ("while", B::While, 1, INF),
];

#[derive(Clone, Debug)]
pub struct Biltin {
    pub name: String,
    pub id: B,
    pub min: i32,
    pub max: i32,
}

/// A loop record (struct whyle).
#[derive(Clone, Debug)]
pub struct Whyle {
    pub w_start: Ain,
    pub w_end: Ain,
    pub w_fe: Vec<Str>,
    pub w_fe_pos: usize,
    pub w_fename: Option<Str>,
}

impl Ain {
    pub fn is_unknown_file(&self) -> bool {
        matches!(self, Ain::File(0))
    }
}

/// Limits table for macOS.
pub struct Limit {
    pub con: i32,
    pub name: &'static str,
    pub div: i64,
    pub scale: &'static str,
}

pub fn limits() -> Vec<Limit> {
    vec![
        Limit { con: libc::RLIMIT_CPU as i32, name: "cputime", div: 1, scale: "seconds" },
        Limit { con: libc::RLIMIT_FSIZE as i32, name: "filesize", div: 1024, scale: "kbytes" },
        Limit { con: libc::RLIMIT_DATA as i32, name: "datasize", div: 1024, scale: "kbytes" },
        Limit { con: libc::RLIMIT_STACK as i32, name: "stacksize", div: 1024, scale: "kbytes" },
        Limit { con: libc::RLIMIT_CORE as i32, name: "coredumpsize", div: 1024, scale: "kbytes" },
        Limit { con: libc::RLIMIT_RSS as i32, name: "memoryuse", div: 1024, scale: "kbytes" },
        Limit { con: libc::RLIMIT_NOFILE as i32, name: "descriptors", div: 1, scale: "" },
        Limit { con: libc::RLIMIT_MEMLOCK as i32, name: "memorylocked", div: 1024, scale: "kbytes" },
        Limit { con: libc::RLIMIT_NPROC as i32, name: "maxproc", div: 1, scale: "" },
    ]
}

impl Shell {
    pub fn isbfunc(&self, t: &mut Command) -> Option<Biltin> {
        let cp = t.dcom.first()?.clone();
        if cp.first().map(|c| c & QUOTE != 0).unwrap_or(false) {
            return None;
        }
        if cp.first() != Some(&(':' as Char)) && cp.last() == Some(&(':' as Char)) {
            return Some(Biltin { name: c2s(&cp), id: B::Label, min: 0, max: 0 });
        }
        if cp.first() == Some(&('%' as Char)) {
            if t.dflg & F_AMPERSAND != 0 {
                t.dflg &= !F_AMPERSAND;
                return Some(Biltin { name: c2s(&cp), id: B::Bg1, min: 0, max: 0 });
            }
            return Some(Biltin { name: c2s(&cp), id: B::Fg1, min: 0, max: 0 });
        }
        let plain: Str = cp.iter().map(|&c| c & TRIM).collect();
        for (n, id, mn, mx) in BFUNC {
            if eq(&plain, n) {
                return Some(Biltin { name: n.to_string(), id: *id, min: *mn, max: *mx });
            }
        }
        None
    }

    pub fn func(&mut self, t: &mut Command, bp: &Biltin) {
        let dcom = t.dcom.clone();
        self.xechoit(&dcom);
        self.setname(&bp.name);
        let i = dcom.len() as i32 - 1;
        if i < bp.min {
            self.stderror(ERR_NAME | ERR_TOOFEW, &[]);
        }
        if i > bp.max {
            self.stderror(ERR_NAME | ERR_TOOMANY, &[]);
        }
        let v = dcom;
        match bp.id {
            B::Zip | B::Label | B::Case | B::Default | B::Endif | B::Endsw => {}
            B::Let => self.dolet(&v),
            B::Alias => self.doalias(&v),
            B::Alloc => self.showall(&v),
            B::Bg => self.dobg(&v),
            B::Bindkey => self.dobindkey(&v),
            B::Break => self.dobreak(),
            B::Breaksw => self.doswbrk(),
            B::Builtins => self.dobuiltins(),
            B::Cd => self.dochngd(&v),
            B::Complete => self.docomplete(&v),
            B::Continue => self.docontin(),
            B::Dirs => self.dodirs(&v),
            B::Echo => self.xecho(' ' as Char, &v),
            B::Echotc => self.doechotc(&v),
            B::Else => self.doelse(),
            B::End => self.doend(),
            B::Eval => self.doeval(&v),
            B::Exec => self.execash(t),
            B::Exit => self.doexit(&v),
            B::Fg => self.dofg(&v),
            B::Filetest => self.dofiletest(&v),
            B::Foreach => self.doforeach(&v),
            B::Glob => {
                self.xecho(0, &v);
                self.flush();
            }
            B::Goto => self.dogoto(&v),
            B::Hashstat => self.hashstat(),
            B::History => self.dohist(&v),
            B::Hup => self.dohup(),
            B::If => self.doif(&v, t),
            B::Jobs => self.dojobs(&v),
            B::Kill => self.dokill(&v),
            B::Limit => self.dolimit(&v),
            B::Log => self.dolog(),
            B::Login => self.dologin(&v),
            B::Logout => self.dologout(),
            B::LsF => self.dolist(&v),
            B::Nice => self.donice(&v),
            B::Nohup => self.donohup(),
            B::Notify => self.donotify(&v),
            B::Onintr => self.doonintr(&v),
            B::Popd => self.dopopd(&v),
            B::Printenv => self.doprintenv(&v),
            B::Pushd => self.dopushd(&v),
            B::Rehash => self.dohash(Some(&v)),
            B::Repeat => self.dorepeat(t),
            B::Sched => self.dosched(&v),
            B::Set => self.doset(&v),
            B::Setenv => self.dosetenv(&v),
            B::Settc => self.dosettc(&v),
            B::Setty => self.dosetty(&v),
            B::Shift => self.shift(&v),
            B::Source => self.dosource(&v),
            B::Stop => self.dostop(&v),
            B::Suspend => self.dosuspend(),
            B::Switch => self.doswitch(&v),
            B::Telltc => self.dotelltc(&v),
            B::Termname => self.dotermname(&v),
            B::Time => self.dotime(&v, t),
            B::Umask => self.doumask(&v),
            B::Unalias => self.unset1(&v, true),
            B::Uncomplete => self.douncomplete(&v),
            B::Unhash => self.dounhash(),
            B::Unlimit => self.dounlimit(&v),
            B::Unset => self.unset(&v),
            B::Unsetenv => self.dounsetenv(&v),
            B::Wait => self.dowait(),
            B::Where => self.dowhere(&v),
            B::Which => self.dowhich(&v),
            B::While => self.dowhile(&v),
            B::Fg1 => self.dofg1(&v),
            B::Bg1 => self.dobg1(&v),
        }
    }

    fn doonintr(&mut self, v: &[Str]) {
        if self.parintr_ign {
            return;
        }
        if self.setintr && self.intty {
            self.stderror(ERR_NAME | ERR_TERMINAL, &[]);
        }
        self.gointr = None;
        match v.get(1) {
            None => {
                if self.setintr {
                    crate::sig::catch_sigint();
                } else {
                    unsafe { libc::signal(libc::SIGINT, libc::SIG_DFL) };
                }
                self.gointr = None;
            }
            Some(vv) => {
                let vv = stripped(vv);
                if eq(&vv, "-") {
                    unsafe { libc::signal(libc::SIGINT, libc::SIG_IGN) };
                    self.gointr = Some(s2c("-"));
                } else {
                    self.gointr = Some(vv);
                    crate::sig::catch_sigint();
                }
            }
        }
    }

    fn donohup(&mut self) {
        if self.intty {
            self.stderror(ERR_NAME | ERR_TERMINAL, &[]);
        }
        if !self.setintr {
            unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN) };
            self.phup_disabled = true;
        }
    }

    fn dohup(&mut self) {
        if self.intty {
            self.stderror(ERR_NAME | ERR_TERMINAL, &[]);
        }
        if !self.setintr {
            unsafe { libc::signal(libc::SIGHUP, libc::SIG_DFL) };
        }
    }

    fn dofiletest(&mut self, v: &[Str]) {
        let ftest = v[1].clone();
        if ftest.first() != Some(&('-' as Char)) {
            self.stderror(ERR_NAME | ERR_FILEINQ, &[]);
        }
        let globbed = self.glob_all_or_error(&v[2..]);
        let mut p = 0;
        while p < globbed.len() {
            let res = self.filetest(&ftest, &globbed, &mut p, TEXP_NOGLOB);
            self.xprintf("%S", &[Arg::W(&res)]);
            if p < globbed.len() {
                self.xprintf(" ", &[]);
            }
        }
        self.xprintf("\n", &[]);
    }

    pub fn prvars(&mut self) {
        self.plist(false, VAR_ALL);
    }

    fn doalias(&mut self, v: &[Str]) {
        if v.len() < 2 {
            self.plist(true, VAR_ALL);
        } else if v.len() == 2 {
            let p = stripped(&v[1]);
            if let Some(a) = self.aliases.get(&p).map(|x| x.vec.clone()) {
                self.blkpr(&a);
                self.xputchar('\n' as i32);
            }
        } else {
            let p = &v[1];
            if eq(p, "alias") || eq(p, "unalias") {
                self.setname(&c2s(p));
                self.stderror(ERR_NAME | ERR_DANGER, &[]);
            }
            let name = stripped(p);
            self.set1(&name, v[2..].to_vec(), VAR_READWRITE, true);
        }
    }

    fn dologout(&mut self) {
        self.islogin();
        self.goodbye();
    }

    fn dologin(&mut self, v: &[Str]) {
        self.islogin();
        let a = self.adrof("savehist").is_some();
        self.rechist(None, a);
        let args: Vec<std::ffi::CString> = v.iter().map(|w| c2cstring(w)).collect();
        let mut ptrs: Vec<*const libc::c_char> = args.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe {
            libc::execv(b"/bin/login\0".as_ptr() as *const libc::c_char, ptrs.as_ptr());
            libc::execv(b"/usr/bin/login\0".as_ptr() as *const libc::c_char, ptrs.as_ptr());
        }
        self.untty();
        self.xexit(1);
    }

    fn islogin(&mut self) {
        if self.chkstop == 0 && self.setintr {
            self.panystop(false);
        }
        if self.loginsh {
            return;
        }
        self.stderror(ERR_NOTLOGIN, &[]);
    }

    fn doif(&mut self, v: &[Str], kp: &mut Command) {
        let mut p = 1usize;
        let i = if self.noexec { 1 } else { self.expr(v, &mut p) };
        if p >= v.len() {
            self.stderror(ERR_NAME | ERR_EMPTYIF, &[]);
        }
        if eq(&v[p], "then") {
            if p + 1 < v.len() {
                self.stderror(ERR_NAME | ERR_IMPRTHEN, &[]);
            }
            self.setname("then");
            if i == 0 {
                self.search(TC_IF, 0, None);
            }
            return;
        }
        if i != 0 {
            kp.dcom = v[p..].to_vec();
            self.reexecute(kp);
            self.donefds();
        }
    }

    pub fn reexecute(&mut self, kp: &mut Command) {
        kp.dflg &= F_SAVE;
        kp.dflg |= F_REPEAT;
        let tp = if self.tpgrp > 0 { self.tpgrp } else { -1 };
        self.execute(Some(kp), tp, None, None, true);
    }

    fn doelse(&mut self) {
        if !self.noexec {
            self.search(TC_ELSE, 0, None);
        }
    }

    fn dogoto(&mut self, v: &[Str]) {
        let lp = self.globone(&v[1], G_ERROR);
        if !self.noexec {
            self.gotolab(&lp);
        }
    }

    pub fn gotolab(&mut self, lab: &[Char]) {
        self.zlast = TC_GOTO;
        let n = self.whyles.len();
        for k in (0..n).rev() {
            if self.whyles[k].w_end.is_unknown_file() {
                self.search(TC_BREAK, 0, None);
                let t = self.btell();
                if k < self.whyles.len() {
                    self.whyles[k].w_end = t;
                }
            } else {
                let e = self.whyles[k].w_end.clone();
                self.bseek(&e);
            }
        }
        self.search(TC_GOTO, 0, Some(lab.to_vec()));
        self.wfree();
    }

    fn doswitch(&mut self, v: &[Str]) {
        let mut p = 1;
        if p >= v.len() || v[p].first() != Some(&('(' as Char)) {
            self.stderror(ERR_SYNTAX, &[]);
        }
        p += 1;
        let cp: Str = if v.get(p).and_then(|w| w.first()) == Some(&(')' as Char)) {
            Vec::new()
        } else {
            let c = v.get(p).cloned().unwrap_or_default();
            p += 1;
            c
        };
        let w = v.get(p).cloned();
        p += 1;
        if w.as_ref().and_then(|w| w.first()) != Some(&(')' as Char)) {
            p -= 1;
        }
        if p < v.len() {
            self.stderror(ERR_SYNTAX, &[]);
        }
        let lp = self.globone(&cp, G_ERROR);
        if !self.noexec {
            self.search(TC_SWITCH, 0, Some(lp));
        }
    }

    fn dobreak(&mut self) {
        if self.whyles.is_empty() {
            self.stderror(ERR_NAME | ERR_NOTWHILE, &[]);
        }
        if !self.noexec {
            self.toend();
        }
    }

    fn doexit(&mut self, v: &[Str]) {
        if self.chkstop == 0 && (self.intty || self.intact) && self.evalvec.is_none() {
            self.panystop(false);
        }
        if v.len() > 1 {
            let mut p = 1;
            let n = self.expr(v, &mut p);
            self.setstrstatus(s2c(&n.to_string()));
            if p < v.len() {
                self.stderror(ERR_NAME | ERR_EXPRESSION, &[]);
            }
        }
        self.btoeof();
        unsafe { libc::close(self.shin) };
        self.shin_closed = true;
    }

    fn doforeach(&mut self, v: &[Str]) {
        let sp = stripped(&v[1]);
        if sp.is_empty() || !letter(sp[0]) {
            self.stderror(ERR_NAME | ERR_VARBEGIN, &[]);
        }
        let mut k = 1;
        while k < sp.len() && alnum(sp[k]) {
            k += 1;
        }
        if k != sp.len() {
            self.stderror(ERR_NAME | ERR_VARALNUM, &[]);
        }
        let cp = v[1].clone();
        let rest = &v[2..];
        if rest.is_empty()
            || rest[0].first() != Some(&('(' as Char))
            || rest[rest.len() - 1].first() != Some(&(')' as Char))
        {
            self.stderror(ERR_NAME | ERR_NOPAREN, &[]);
        }
        let words = &rest[1..];
        let gflag = self.tglob(words);
        let fe = if gflag != 0 {
            match self.globall(words, gflag) {
                None => {
                    if !self.noexec {
                        self.stderror(ERR_NAME | ERR_NOMATCH, &[]);
                    }
                    Vec::new()
                }
                Some(v) => v,
            }
        } else {
            let mut w = words.to_vec();
            trim(&mut w);
            w
        };
        let start = self.btell();
        self.whyles.push(Whyle { w_start: start, w_end: Ain::File(0), w_fe: fe, w_fe_pos: 0, w_fename: Some(cp) });
        self.zlast = TC_FOREACH;
        if self.intty {
            self.preread();
        }
        if !self.noexec {
            self.doagain();
        }
    }

    fn dowhile(&mut self, v: &[Str]) {
        let again = match self.whyles.last() {
            Some(w) => w.w_start.seekeq(&self.lineloc) && w.w_fename.is_none(),
            None => false,
        };
        let mut p = 1;
        let status = if self.noexec {
            0
        } else if self.intty && !again {
            (self.exp0(v, &mut p, 1) == 0) as i32
        } else {
            (self.expr(v, &mut p) == 0) as i32
        };
        if p < v.len() && !self.noexec {
            self.stderror(ERR_NAME | ERR_EXPRESSION, &[]);
        }
        if !again {
            let ll = self.lineloc.clone();
            self.whyles.push(Whyle { w_start: ll, w_end: Ain::File(0), w_fe: Vec::new(), w_fe_pos: 0, w_fename: None });
            self.zlast = TC_WHILE;
            if self.intty {
                self.preread();
                self.doagain();
                return;
            }
        }
        if status != 0 {
            self.toend();
        }
    }

    fn preread(&mut self) {
        if let Some(w) = self.whyles.last_mut() {
            w.w_end = Ain::Invalid;
        }
        self.search(TC_BREAK, 0, None);
        let t = self.btell();
        if let Some(w) = self.whyles.last_mut() {
            w.w_end = t;
        }
    }

    fn doend(&mut self) {
        if self.whyles.is_empty() {
            self.stderror(ERR_NAME | ERR_NOTWHILE, &[]);
        }
        let t = self.btell();
        self.whyles.last_mut().unwrap().w_end = t;
        if !self.noexec {
            self.doagain();
        }
    }

    fn docontin(&mut self) {
        if self.whyles.is_empty() {
            self.stderror(ERR_NAME | ERR_NOTWHILE, &[]);
        }
        if !self.noexec {
            self.doagain();
        }
    }

    fn doagain(&mut self) {
        let w = self.whyles.last().unwrap().clone();
        if w.w_fename.is_none() {
            self.bseek(&w.w_start);
            return;
        }
        if w.w_fe_pos + 1 >= w.w_fe.len() {
            self.dobreak();
            return;
        }
        let val = quoted(&w.w_fe[w.w_fe_pos]);
        self.whyles.last_mut().unwrap().w_fe_pos += 1;
        let name = w.w_fename.clone().unwrap();
        self.setv_c(&name, val, VAR_READWRITE);
        self.bseek(&w.w_start);
    }

    fn dorepeat(&mut self, kp: &mut Command) {
        let mut i: i64 = 1;
        loop {
            let n = kp.dcom.get(1).cloned().unwrap_or_default();
            i *= self.getn(&n);
            kp.dcom.drain(0..2.min(kp.dcom.len()));
            if !(kp.dcom.first().map(|w| eq(w, "repeat")).unwrap_or(false)) {
                break;
            }
        }
        if self.noexec {
            i = 1;
        }
        while i > 0 {
            self.handle_pending_signals();
            self.reexecute(kp);
            i -= 1;
        }
        self.donefds();
    }

    fn doswbrk(&mut self) {
        if !self.noexec {
            self.search(TC_BRKSW, 0, None);
        }
    }

    pub fn srchx_sh(&self, cp: &[Char]) -> i32 {
        if self.inheredoc {
            return -1;
        }
        srchx(cp).unwrap_or(-1)
    }

    pub fn search(&mut self, type_: i32, mut level: i32, goal: Option<Str>) {
        self.stype = type_;
        self.sgoal = goal.clone();
        let goal = goal.unwrap_or_default();
        if type_ == TC_GOTO {
            self.bseek(&Ain::File(0));
        }
        let mut wlevel = 0;
        loop {
            let mut histent: Vec<Str> = Vec::new();
            if self.intty && self.fseekp == self.fbuf.len() && self.aret == crate::lex::Aret::F {
                let s = isrchx(if type_ == TC_BREAK { self.zlast } else { type_ });
                self.printprompt(1, Some(s));
            }
            let mut word: Str = Vec::new();
            self.getword(Some(&mut word));
            if self.intty && !word.is_empty() {
                histent.push(word.clone());
            }
            let kw = self.srchx_sh(&word);
            let mut done = false;
            match kw {
                TC_ELSE => {
                    if level == 0 && type_ == TC_IF {
                        done = true;
                    }
                }
                TC_IF => {
                    // C relies on the buffer keeping the last word read
                    // when getword() hits the end of the line.
                    loop {
                        let mut w2: Str = Vec::new();
                        if !self.getword(Some(&mut w2)) {
                            break;
                        }
                        if self.intty {
                            histent.push(w2.clone());
                        }
                        word = w2;
                    }
                    if (type_ == TC_IF || type_ == TC_ELSE) && eq(&word, "then") {
                        level += 1;
                    }
                }
                TC_ENDIF => {
                    if type_ == TC_IF || type_ == TC_ELSE {
                        level -= 1;
                    }
                }
                TC_FOREACH | TC_WHILE => {
                    wlevel += 1;
                    if type_ == TC_BREAK {
                        level += 1;
                    }
                }
                TC_END => {
                    if type_ == TC_BRKSW && wlevel == 0 {
                        self.whyles.pop();
                    }
                    if type_ == TC_BREAK {
                        level -= 1;
                    }
                    wlevel -= 1;
                }
                TC_SWITCH => {
                    if type_ == TC_SWITCH || type_ == TC_BRKSW {
                        level += 1;
                    }
                }
                TC_ENDSW => {
                    if type_ == TC_SWITCH || type_ == TC_BRKSW {
                        level -= 1;
                    }
                }
                TC_LABEL => {
                    let mut w2: Str = Vec::new();
                    if type_ == TC_GOTO && self.getword(Some(&mut w2)) && w2 == goal {
                        level = -1;
                    }
                }
                TC_CASE => {
                    if type_ == TC_SWITCH && level == 0 {
                        let mut w2: Str = Vec::new();
                        self.getword(Some(&mut w2));
                        if w2.last() == Some(&(':' as Char)) {
                            w2.pop();
                        }
                        let cp = stripped(&self.dfix1(&w2));
                        if gmatch_csh(self, &goal, &cp) {
                            level = -1;
                        }
                    }
                }
                TC_DEFAULT => {
                    if type_ == TC_SWITCH && level == 0 {
                        level = -1;
                    }
                }
                _ => {
                    if (type_ == TC_GOTO || (type_ == TC_SWITCH && level == 0))
                        && word.last() == Some(&(':' as Char))
                    {
                        word.pop();
                        if (type_ == TC_GOTO && word == goal) || (type_ == TC_SWITCH && eq(&word, "default")) {
                            level = -1;
                        }
                    }
                }
            }
            if done {
                break;
            }
            if self.intty {
                let mut ent = histent;
                let rest = self.histgetword();
                ent.extend(rest);
                self.savehist(Some(&ent), false);
            } else {
                self.getword(None);
            }
            if level < 0 {
                break;
            }
        }
    }

    fn search_past(&mut self) -> ! {
        match self.stype {
            TC_IF => self.stderror(ERR_NAME | ERR_NOTFOUND, &[Arg::S(b"then/endif")]),
            TC_ELSE => self.stderror(ERR_NAME | ERR_NOTFOUND, &[Arg::S(b"endif")]),
            TC_BRKSW | TC_SWITCH => self.stderror(ERR_NAME | ERR_NOTFOUND, &[Arg::S(b"endsw")]),
            TC_BREAK => self.stderror(ERR_NAME | ERR_NOTFOUND, &[Arg::S(b"end")]),
            TC_GOTO => {
                let g = self.sgoal.clone().unwrap_or_default();
                self.setname(&c2s(&g));
                self.stderror(ERR_NAME | ERR_NOTFOUND, &[Arg::S(b"label")]);
            }
            _ => self.stderror(ERR_SILENT, &[]),
        }
    }

    /// Read the rest of the line as words for the history list (ending with "\n").
    fn histgetword(&mut self) -> Vec<Str> {
        let mut out: Vec<Str> = Vec::new();
        let mut c = self.readc(true);
        let mut d: Char = 0;
        loop {
            let mut tmp: Str = Vec::new();
            while c == ' ' as Char || c == '\t' as Char {
                c = self.readc(true);
            }
            if c == '#' as Char {
                loop {
                    c = self.readc(true);
                    if c == CHAR_ERR || c == '\n' as Char {
                        break;
                    }
                }
            }
            if c == CHAR_ERR {
                self.search_past();
            }
            if c == '\n' as Char {
                out.push(s2c("\n"));
                return out;
            }
            self.unreadc(c);
            let mut first = true;
            loop {
                let e = c == '\\' as Char;
                c = self.readc(true);
                let mut e2 = e;
                if c == '\\' as Char && !e {
                    c = self.readc(true);
                    if c == '\n' as Char {
                        e2 = true;
                        c = ' ' as Char;
                    } else {
                        self.unreadc(c);
                        c = '\\' as Char;
                    }
                }
                if (c == '\'' as Char || c == '"' as Char) && !e2 {
                    if d == 0 {
                        d = c;
                    } else if d == c {
                        d = 0;
                    }
                }
                if c == CHAR_ERR {
                    self.search_past();
                }
                tmp.push(c);
                if !first && d == 0 && c == '(' as Char && !e2 {
                    break;
                }
                first = false;
                if !(d != 0 || e2 || (c != ' ' as Char && c != '\t' as Char && c != '\n' as Char)) {
                    break;
                }
            }
            tmp.pop();
            if !tmp.is_empty() {
                out.push(tmp);
            }
            if c == '\n' as Char {
                out.push(s2c("\n"));
                return out;
            }
        }
    }

    /// getword: read one word for search(). With None, skip to end of line.
    fn getword(&mut self, mut wp: Option<&mut Str>) -> bool {
        let mut found = false;
        if let Some(w) = wp.as_deref_mut() {
            w.clear();
        }
        let mut c = self.readc(true);
        let mut d: Char = 0;
        loop {
            while c == ' ' as Char || c == '\t' as Char {
                c = self.readc(true);
            }
            if c == '#' as Char {
                loop {
                    c = self.readc(true);
                    if c == CHAR_ERR || c == '\n' as Char {
                        break;
                    }
                }
            }
            if c == CHAR_ERR {
                self.search_past();
            }
            if c == '\n' as Char {
                if wp.is_some() {
                    break;
                }
                return false;
            }
            self.unreadc(c);
            found = true;
            let mut first = true;
            loop {
                c = self.readc(true);
                if c == '\\' as Char {
                    c = self.readc(true);
                    if c == '\n' as Char {
                        c = ' ' as Char;
                    }
                }
                if c == '\'' as Char || c == '"' as Char {
                    if d == 0 {
                        d = c;
                    } else if d == c {
                        d = 0;
                    }
                }
                if c == CHAR_ERR {
                    self.search_past();
                }
                if let Some(w) = wp.as_deref_mut() {
                    w.push(c);
                }
                if d == 0 && c == ')' as Char {
                    if !first && wp.is_some() {
                        // past_word_end
                        self.unreadc(c);
                        if let Some(w) = wp.as_deref_mut() {
                            w.pop();
                        }
                        return found;
                    } else {
                        if let Some(w) = wp.as_deref_mut() {
                            w.truncate(1);
                        }
                        return found;
                    }
                }
                if !first && d == 0 && c == '(' as Char {
                    if wp.is_some() {
                        self.unreadc(c);
                        if let Some(w) = wp.as_deref_mut() {
                            w.pop();
                        }
                        return found;
                    } else {
                        break;
                    }
                }
                first = false;
                if !((d != 0 || (c != ' ' as Char && c != '\t' as Char)) && c != '\n' as Char) {
                    break;
                }
            }
            if wp.is_some() {
                break;
            }
        }
        // past_word_end:
        self.unreadc(c);
        if found {
            if let Some(w) = wp.as_deref_mut() {
                w.pop();
            }
        }
        found
    }

    fn toend(&mut self) {
        let unknown = self.whyles.last().unwrap().w_end.is_unknown_file();
        if unknown {
            self.search(TC_BREAK, 0, None);
            let t = self.btell();
            let t = match t {
                Ain::File(n) => Ain::File(n.saturating_sub(1)),
                x => x,
            };
            if let Some(w) = self.whyles.last_mut() {
                w.w_end = t;
            }
        } else {
            let e = self.whyles.last().unwrap().w_end.clone();
            self.bseek(&e);
        }
        self.wfree();
    }

    pub fn wfree(&mut self) {
        let o = self.btell();
        while let Some(wp) = self.whyles.last() {
            let keep = match (&wp.w_start, &wp.w_end, &o) {
                (Ain::File(s), Ain::File(e), Ain::File(of)) => *of >= *s && (*e == 0 || *of < *e),
                (Ain::Alias(_, s, _), Ain::Alias(_, e, _), Ain::Alias(_, of, _)) => {
                    *of >= *s && (*e == 0 || *of < *e)
                }
                (Ain::Eval(_, s, _, _), Ain::Eval(_, e, _, _), Ain::Eval(_, of, _, _)) => {
                    *of >= *s && (*e == 0 || *of < *e)
                }
                _ => false,
            };
            if keep {
                break;
            }
            self.whyles.pop();
        }
    }

    pub fn xecho(&mut self, sep: Char, v: &[Str]) {
        let mut nonl = false;
        let mut echo_style = 1; // BSD_ECHO
        if let Some(vp) = self.adrof("echo_style") {
            if let Some(s) = vp.first() {
                if eq(s, "bsd") {
                    echo_style = 1;
                } else if eq(s, "sysv") {
                    echo_style = 2;
                } else if eq(s, "both") {
                    echo_style = 3;
                } else if eq(s, "none") {
                    echo_style = 0;
                }
            }
        }
        if v.len() > 1 {
            let globbed = self.glob_all_or_error(&v[1..]);
            let mut i = 0;
            if (echo_style & 1) != 0 && sep == ' ' as Char && !globbed.is_empty() && eq(&globbed[0], "-n") {
                nonl = true;
                i += 1;
            }
            while i < globbed.len() {
                self.handle_pending_signals();
                let cp = &globbed[i];
                let mut k = 0;
                while k < cp.len() && cp[k] != 0 {
                    let mut c = cp[k];
                    if (echo_style & 2) != 0 && c == '\\' as Char {
                        let (r, nk) = parseescape(cp, k, false, self);
                        if r == CHAR_ERR {
                            c = '\\' as Char;
                        } else if r == CHAR_EOF {
                            nonl = true;
                            break;
                        } else {
                            c = r;
                            k = nk;
                        }
                    }
                    self.xputwchar(c | QUOTE);
                    k += 1;
                }
                if nonl && k < cp.len() {
                    break;
                }
                i += 1;
                if i < globbed.len() {
                    self.xputchar((sep | QUOTE) as i32);
                }
            }
        }
        if sep != 0 && !nonl {
            self.xputchar('\n' as i32);
        } else {
            self.flush();
        }
    }

    fn doprintenv(&mut self, v: &[Str]) {
        if v.len() < 2 {
            self.xlate_cr = true;
            let env = self.str_environ.clone();
            for e in env {
                self.handle_pending_signals();
                self.xprintf("%S\n", &[Arg::W(&e)]);
            }
            self.xlate_cr = false;
        } else if let Some(e) = self.tgetenv(&v[1]) {
            let old = self.output_raw;
            self.output_raw = true;
            self.xprintf("%S\n", &[Arg::W(&e)]);
            self.output_raw = old;
        } else {
            self.setstatus(1);
        }
    }

    fn dosetenv(&mut self, v: &[Str]) {
        if v.len() < 2 {
            self.doprintenv(&v[..1]);
            return;
        }
        let vp = v[1].clone();
        if vp.is_empty() || !letter(vp[0]) {
            self.stderror(ERR_NAME | ERR_VARBEGIN, &[]);
        }
        let mut k = 1;
        while k < vp.len() && (alnum(vp[k]) || vp[k] == '.' as Char) {
            k += 1;
        }
        if k != vp.len() {
            self.stderror(ERR_NAME | ERR_VARALNUM, &[]);
        }
        let lp0 = v.get(2).cloned().unwrap_or_default();
        let lp = self.globone(&lp0, G_APPEND);
        self.tsetenv_c(&vp, &lp);
        let name = c2s(&vp);
        match name.as_str() {
            "PATH" => {
                self.importpath(&lp);
                self.dohash(None);
            }
            "LANG" | "LC_ALL" | "LC_CTYPE" | "LC_NUMERIC" | "LC_TIME" | "LC_COLLATE" | "LC_MESSAGES"
            | "LC_MONETARY" => {
                crate::shell::setlocale_all();
            }
            "TERM" => {
                self.setv("term", quoted(&lp), VAR_READWRITE);
                let t = c2s(&lp);
                if self.noediting && t != "unknown" && t != "dumb" {
                    self.editing = true;
                    self.noediting = false;
                    self.set_ns("edit");
                }
            }
            "HOME" => {
                let canon = self.dcanon(&lp);
                self.setv("home", quoted(&canon), VAR_READWRITE);
                self.dtilde();
            }
            "SHLVL" => self.setv("shlvl", quoted(&lp), VAR_READWRITE),
            "USER" => self.setv("user", quoted(&lp), VAR_READWRITE),
            "GROUP" => self.setv("group", quoted(&lp), VAR_READWRITE),
            "CLICOLOR_FORCE" => self.parse_clicolor_force(true, &lp),
            "LS_COLORS" => self.parse_ls_colors(&lp, false),
            "LSCOLORS" => self.parse_lscolors(&lp, false),
            _ => {}
        }
    }

    fn dounsetenv(&mut self, v: &[Str]) {
        for pat in &v[1..] {
            loop {
                let mut found = None;
                let env = self.str_environ.clone();
                for e in &env {
                    let n: Str = e.iter().take_while(|&&c| c != '=' as Char).copied().collect();
                    if gmatch_csh(self, &n, pat) {
                        found = Some(n);
                        break;
                    }
                }
                let name = match found {
                    None => break,
                    Some(n) => n,
                };
                self.unsetenv_c(&name);
                let ns = c2s(&name);
                match ns.as_str() {
                    "LANG" | "LC_ALL" | "LC_CTYPE" | "LC_NUMERIC" | "LC_TIME" | "LC_COLLATE"
                    | "LC_MESSAGES" | "LC_MONETARY" => crate::shell::setlocale_all(),
                    "CLICOLOR_FORCE" => self.parse_clicolor_force(false, &[]),
                    "LS_COLORS" => {
                        self.parse_ls_colors(&[], false);
                        if let Some(o) = self.tgetenv(&s2c("LSCOLORS")) {
                            self.parse_lscolors(&o, true);
                            self.setstatus(0);
                        }
                    }
                    "LSCOLORS" => {
                        self.parse_lscolors(&[], false);
                        if let Some(o) = self.tgetenv(&s2c("LS_COLORS")) {
                            self.parse_ls_colors(&o, true);
                            self.setstatus(0);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // ---- environment -------------------------------------------------
    pub fn tgetenv(&self, name: &[Char]) -> Option<Str> {
        let n = stripped(name);
        for e in &self.str_environ {
            if e.len() > n.len() && e.starts_with(&n) && e[n.len()] == '=' as Char {
                return Some(e[n.len() + 1..].to_vec());
            }
        }
        None
    }

    pub fn tsetenv(&mut self, name: &str, val: &[Char]) {
        self.tsetenv_c(&s2c(name), val);
    }

    pub fn tsetenv_c(&mut self, name: &[Char], val: &[Char]) {
        let n = stripped(name);
        let mut ent = n.clone();
        ent.push('=' as Char);
        ent.extend(val.iter().map(|&c| c & TRIM));
        let nb = c2bytes(&n);
        let vb = c2bytes(&stripped(val));
        if let (Ok(cn), Ok(cv)) = (std::ffi::CString::new(nb), std::ffi::CString::new(vb)) {
            unsafe { libc::setenv(cn.as_ptr(), cv.as_ptr(), 1) };
        }
        for e in self.str_environ.iter_mut() {
            if e.len() > n.len() && e.starts_with(&n) && e[n.len()] == '=' as Char {
                *e = ent;
                return;
            }
        }
        self.str_environ.push(ent);
    }

    pub fn unsetenv_c(&mut self, name: &[Char]) {
        let n = stripped(name);
        if let Ok(cn) = std::ffi::CString::new(c2bytes(&n)) {
            unsafe { libc::unsetenv(cn.as_ptr()) };
        }
        if let Some(i) = self
            .str_environ
            .iter()
            .position(|e| e.len() > n.len() && e.starts_with(&n) && e[n.len()] == '=' as Char)
        {
            self.str_environ.remove(i);
        }
    }

    fn doumask(&mut self, v: &[Str]) {
        match v.get(1) {
            None => {
                let i = unsafe { libc::umask(0) };
                unsafe { libc::umask(i) };
                self.xprintf("%o\n", &[Arg::U(i as u64)]);
            }
            Some(cp) => {
                let mut i: i64 = 0;
                let mut k = 0;
                while k < cp.len() && is_digit(cp[k]) && cp[k] != '8' as Char && cp[k] != '9' as Char {
                    i = i * 8 + (cp[k] - '0' as Char) as i64;
                    k += 1;
                }
                if k < cp.len() || !(0..=0o777).contains(&i) {
                    self.stderror(ERR_NAME | ERR_MASK, &[]);
                }
                unsafe { libc::umask(i as libc::mode_t) };
            }
        }
    }

    fn findlim(&mut self, cp: &[Char]) -> Limit {
        let mut res: Option<Limit> = None;
        for lp in limits() {
            if s2c(lp.name).starts_with(cp) {
                if res.is_some() {
                    self.stderror(ERR_NAME | ERR_AMBIG, &[]);
                }
                res = Some(lp);
            }
        }
        match res {
            Some(r) => r,
            None => self.stderror(ERR_NAME | ERR_LIMIT, &[]),
        }
    }

    fn dolimit(&mut self, v: &[Str]) {
        let mut i = 1;
        let mut hard = false;
        if i < v.len() && eq(&v[i], "-h") {
            hard = true;
            i += 1;
        }
        if i >= v.len() {
            for lp in limits() {
                self.plim(&lp, hard);
            }
            return;
        }
        let lp = self.findlim(&v[i]);
        if i + 1 >= v.len() {
            self.plim(&lp, hard);
            return;
        }
        let limit = self.getval(&lp, &v[i + 1..]);
        if self.setlim(&lp, hard, limit) < 0 {
            self.stderror(ERR_SILENT, &[]);
        }
    }

    fn getval(&mut self, lp: &Limit, v: &[Str]) -> u64 {
        let cp = &v[0];
        let s = c2s(cp);
        let f0 = atof(&s);
        let mut f = f0 as f32;
        let mut k = 0;
        while k < cp.len() && (is_digit(cp[k]) || cp[k] == '.' as Char || cp[k] == 'e' as Char || cp[k] == 'E' as Char) {
            k += 1;
        }
        let mut tail: Str = cp[k..].to_vec();
        if tail.is_empty() {
            if v.len() < 2 {
                return ((f * lp.div as f32) + 0.5) as u64;
            }
            tail = v[1].clone();
        }
        let is_cpu = lp.con == libc::RLIMIT_CPU as i32;
        let c0 = tail[0];
        let badscal = |sh: &mut Shell| -> ! { sh.stderror(ERR_NAME | ERR_SCALEF, &[]) };
        match char::from_u32(c0).unwrap_or('\0') {
            ':' => {
                if !is_cpu {
                    badscal(self);
                }
                if f == 0.0 {
                    return 0;
                }
                return (f * 60.0 + atof(&c2s(&tail[1..])) as f32) as u64;
            }
            'h' => {
                if !is_cpu {
                    badscal(self);
                }
                self.limtail(&tail, "hours");
                f *= 3600.0;
            }
            'm' => {
                if is_cpu {
                    self.limtail(&tail, "minutes");
                    f *= 60.0;
                } else {
                    self.limtail2(&tail, "megabytes", "mbytes");
                    f *= 1024.0 * 1024.0;
                }
            }
            's' => {
                if !is_cpu {
                    badscal(self);
                }
                self.limtail(&tail, "seconds");
            }
            'G' | 'g' => {
                tail[0] = 'g' as Char;
                if is_cpu {
                    badscal(self);
                }
                self.limtail2(&tail, "gigabytes", "gbytes");
                f *= 1024.0 * 1024.0 * 1024.0;
            }
            'M' => {
                if is_cpu {
                    badscal(self);
                }
                tail[0] = 'm' as Char;
                self.limtail2(&tail, "megabytes", "mbytes");
                f *= 1024.0 * 1024.0;
            }
            'k' => {
                if is_cpu {
                    badscal(self);
                }
                self.limtail2(&tail, "kilobytes", "kbytes");
                f *= 1024.0;
            }
            'b' => {
                if is_cpu {
                    badscal(self);
                }
                self.limtail(&tail, "blocks");
                f *= 512.0;
            }
            'u' => {
                self.limtail(&tail, "unlimited");
                return libc::RLIM_INFINITY;
            }
            _ => badscal(self),
        }
        f += 0.5;
        if f > libc::RLIM_INFINITY as f32 {
            libc::RLIM_INFINITY
        } else {
            f as u64
        }
    }

    fn limtail(&mut self, cp: &[Char], s: &str) {
        if strtail(cp, s) {
            self.stderror(ERR_BADSCALE, &[Arg::S(s.as_bytes())]);
        }
    }
    fn limtail2(&mut self, cp: &[Char], s1: &str, s2: &str) {
        if strtail(cp, s1) && strtail(cp, s2) {
            self.stderror(ERR_BADSCALE, &[Arg::S(s1.as_bytes())]);
        }
    }

    fn plim(&mut self, lp: &Limit, hard: bool) {
        self.xprintf("%-13.13s", &[Arg::S(lp.name.as_bytes())]);
        let mut rl = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        unsafe { libc::getrlimit(lp.con as _, &mut rl) };
        let limit = if hard { rl.rlim_max } else { rl.rlim_cur };
        if limit == libc::RLIM_INFINITY {
            self.xprintf("unlimited", &[]);
        } else if lp.con == libc::RLIMIT_CPU as i32 {
            self.psecs(limit as i64);
        } else {
            self.xprintf("%ld %s", &[Arg::I((limit / lp.div as u64) as i64), Arg::S(lp.scale.as_bytes())]);
        }
        self.xputchar('\n' as i32);
    }

    fn dounlimit(&mut self, v: &[Str]) {
        let mut lerr = 0;
        let mut hard = false;
        let mut force = false;
        let mut i = 1;
        while i < v.len() && v[i].first() == Some(&('-' as Char)) {
            for &c in &v[i][1..] {
                match char::from_u32(c).unwrap_or('\0') {
                    'f' => force = true,
                    'h' => hard = true,
                    _ => self.stderror(ERR_ULIMUS, &[]),
                }
            }
            i += 1;
        }
        if i >= v.len() {
            for lp in limits() {
                if self.setlim(&lp, hard, libc::RLIM_INFINITY) < 0 {
                    lerr += 1;
                }
            }
            if !force && lerr > 0 {
                self.stderror(ERR_SILENT, &[]);
            }
            return;
        }
        while i < v.len() {
            let lp = self.findlim(&v[i]);
            i += 1;
            if self.setlim(&lp, hard, libc::RLIM_INFINITY) < 0 && !force {
                self.stderror(ERR_SILENT, &[]);
            }
        }
    }

    fn setlim(&mut self, lp: &Limit, hard: bool, limit: u64) -> i32 {
        let mut rl = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        unsafe { libc::getrlimit(lp.con as _, &mut rl) };
        if hard {
            rl.rlim_max = limit;
        } else if limit == libc::RLIM_INFINITY && self.euid != 0 {
            rl.rlim_cur = rl.rlim_max;
        } else {
            rl.rlim_cur = limit;
        }
        if rl.rlim_cur > rl.rlim_max {
            rl.rlim_max = rl.rlim_cur;
        }
        if unsafe { libc::setrlimit(lp.con as _, &rl) } < 0 {
            let err = strerror_last();
            let op = if limit == libc::RLIM_INFINITY { "remove" } else { "set" };
            let ty = if hard { " hard" } else { "" };
            let bn = self.bname.clone();
            self.xprintf(
                "%s: %s: Can't %s%s limit (%s)\n",
                &[Arg::S(bn.as_bytes()), Arg::S(lp.name.as_bytes()), Arg::S(op.as_bytes()), Arg::S(ty.as_bytes()), Arg::S(err.as_bytes())],
            );
            return -1;
        }
        0
    }

    fn dosuspend(&mut self) {
        if self.loginsh {
            self.stderror(ERR_SUSPLOG, &[]);
        }
        self.untty();
        unsafe {
            let mut old: libc::sigaction = std::mem::zeroed();
            libc::sigaction(libc::SIGTSTP, std::ptr::null(), &mut old);
            libc::signal(libc::SIGTSTP, libc::SIG_DFL);
            libc::kill(0, libc::SIGTSTP);
            libc::sigaction(libc::SIGTSTP, &old, std::ptr::null_mut());
        }
        if self.tpgrp != -1 {
            if self.grabpgrp(FSHTTY, self.opgrp) == -1 {
                let e = strerror_last();
                self.stderror(ERR_SYSTEM, &[Arg::S(b"tcgetpgrp"), Arg::S(e.as_bytes())]);
            }
            unsafe {
                libc::setpgid(0, self.shpgrp);
                libc::tcsetpgrp(FSHTTY, self.shpgrp);
            }
        }
    }

    fn doeval(&mut self, v: &[Str]) {
        if v.len() < 2 {
            return;
        }
        let words = &v[1..];
        let gflag = self.tglob(words);
        let vv = if gflag != 0 {
            match self.globall(words, gflag) {
                None => self.stderror(ERR_NOMATCH, &[]),
                Some(x) => x,
            }
        } else {
            let mut w = words.to_vec();
            trim(&mut w);
            w
        };
        // Save state
        let s_evalvec = self.evalvec.take();
        let s_evalvec_pos = self.evalvec_pos;
        let s_evalp = self.evalp.take();
        let s_evalvec_done = self.evalvec_done;
        let s_didfds = self.didfds;
        let s_shin = self.shin;
        let s_shout = self.shout;
        let s_shdiag = self.shdiag;
        let save_in = self.dcopy_cloexec(self.shin);
        let save_out = self.dcopy_cloexec(self.shout);
        let save_diag = self.dcopy_cloexec(self.shdiag);
        self.flush();
        self.evalvec = Some(std::rc::Rc::new(vv));
        self.evalvec_pos = 0;
        self.evalvec_done = false;
        self.evalp = None;
        self.shin = self.dcopy_cloexec(0);
        self.shout = self.dcopy_cloexec(1);
        self.shdiag = self.dcopy_cloexec(2);
        self.didfds = false;
        let r = self.catch_reset(|s| s.process(false));
        // cleanup (doeval_cleanup)
        self.flush();
        self.evalvec = s_evalvec;
        self.evalvec_pos = s_evalvec_pos;
        self.evalp = s_evalp;
        self.evalvec_done = s_evalvec_done;
        self.doneinp = false;
        self.didfds = s_didfds;
        unsafe {
            if save_in != self.shin {
                libc::close(self.shin);
            }
            if save_out != self.shout {
                libc::close(self.shout);
            }
            if save_diag != self.shdiag {
                libc::close(self.shdiag);
            }
        }
        self.shin = self.dmove(save_in, s_shin);
        crate::shell::close_on_exec(self.shin, true);
        self.shout = self.dmove(save_out, s_shout);
        crate::shell::close_on_exec(self.shout, true);
        self.shdiag = self.dmove(save_diag, s_shdiag);
        crate::shell::close_on_exec(self.shdiag, true);
        if self.didfds {
            unsafe {
                libc::dup2(self.shin, 0);
                libc::dup2(self.shout, 1);
                libc::dup2(self.shdiag, 2);
            }
        }
        if r.is_err() {
            self.stderror(ERR_SILENT, &[]);
        }
    }

    fn dobuiltins(&mut self) {
        let maxwidth = BFUNC.iter().map(|b| b.0.len()).max().unwrap_or(0) + 1;
        let th = self.term_h();
        let mut columns = (th + 1) / maxwidth as i32;
        if columns == 0 {
            columns = 1;
        }
        let n = BFUNC.len() as i32;
        let rows = (n + (columns - 1)) / columns;
        let mut b = 0usize;
        for row in 0..rows {
            for col in 0..columns {
                if b < BFUNC.len() {
                    let name = BFUNC[b].0;
                    self.xprintf("%s", &[Arg::S(name.as_bytes())]);
                    if col < columns - 1 {
                        for _ in name.len()..maxwidth {
                            self.xputchar(' ' as i32);
                        }
                    }
                    b += 1;
                }
            }
            if row < rows - 1 {
                self.xputchar('\n' as i32);
            }
        }
        self.xputchar('\n' as i32);
        self.flush();
    }

    pub fn get_yn(&mut self, prompt: &str) -> bool {
        self.xprintf("%s", &[Arg::S(prompt.as_bytes())]);
        self.flush();
        let mut c = [0u8; 1];
        self.force_read(self.shin, &mut c);
        let doit = c[0] == b'Y' || c[0] == b'y';
        while c[0] != b'\n' && self.force_read(self.shin, &mut c) == 1 {}
        doit
    }
}

fn strtail(cp: &[Char], s: &str) -> bool {
    let sb = s.as_bytes();
    let mut i = 0;
    while i < cp.len() && i < sb.len() && cp[i] == sb[i] as Char {
        i += 1;
    }
    i < cp.len()
}

pub fn atof(s: &str) -> f64 {
    let cs = std::ffi::CString::new(s).unwrap_or_default();
    unsafe { libc::atof(cs.as_ptr()) }
}
