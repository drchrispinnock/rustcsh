//! sh.set.c: shell variables.
use crate::chars::*;
use crate::errors::*;
use crate::glob::*;
use crate::printf::Arg;
use crate::shell::*;
use std::collections::BTreeMap;

pub const VAR_READONLY: i32 = 1;
pub const VAR_READWRITE: i32 = 2;
pub const VAR_NOGLOB: i32 = 4;
pub const VAR_NOERROR: i32 = 8;
pub const VAR_FIRST: i32 = 32;
pub const VAR_LAST: i32 = 64;
pub const VAR_ALL: i32 = -1;

pub const NOCLOBBER_DEFAULT: i32 = 1;
pub const NOCLOBBER_NOTEMPTY: i32 = 2;
pub const NOCLOBBER_ASK: i32 = 4;

#[derive(Clone, Debug, Default)]
pub struct Var {
    pub vec: Vec<Str>,
    pub flags: i32,
}

pub type VarTable = BTreeMap<Str, Var>;

impl Shell {
    // ---- lookup helpers ------------------------------------------------
    pub fn adrof(&self, name: &str) -> Option<Vec<Str>> {
        self.shvhed.get(&s2c(name)).map(|v| v.vec.clone())
    }
    pub fn adrof_c(&self, name: &[Char]) -> Option<Vec<Str>> {
        self.shvhed.get(name).map(|v| v.vec.clone())
    }
    pub fn is_set(&self, name: &str) -> bool {
        self.shvhed.contains_key(&s2c(name))
    }
    /// First word of variable or empty.
    pub fn varval(&self, name: &str) -> Str {
        self.varval_c(&s2c(name))
    }
    pub fn varval_c(&self, name: &[Char]) -> Str {
        match self.shvhed.get(name) {
            Some(v) if !v.vec.is_empty() => v.vec[0].clone(),
            _ => Vec::new(),
        }
    }

    pub fn setcopy(&mut self, var: &str, val: &[Char], flags: i32) {
        self.setv_c(&s2c(var), val.to_vec(), flags);
    }
    pub fn setv(&mut self, var: &str, val: Str, flags: i32) {
        self.setv_c(&s2c(var), val, flags);
    }
    pub fn setv_c(&mut self, var: &[Char], val: Str, flags: i32) {
        self.set1(var, vec![val], flags, false);
    }
    pub fn set_ns(&mut self, var: &str) {
        self.setcopy(var, &[], VAR_READWRITE);
    }

    /// set1: glob the value (unless VAR_NOGLOB), apply -f/-l, then setq.
    pub fn set1(&mut self, var: &[Char], vec: Vec<Str>, mut flags: i32, alias: bool) {
        let mut vec = vec;
        if flags & VAR_NOGLOB == 0 {
            let gflag = self.tglob(&vec);
            if gflag != 0 {
                vec = match self.globall(&vec, gflag) {
                    None => self.stderror(ERR_NAME | ERR_NOMATCH, &[]),
                    Some(v) => v,
                };
            }
        }
        if flags & (VAR_FIRST | VAR_LAST) != 0 {
            if vec.len() > 1 {
                let n = vec.len();
                let mut keep = vec![true; n];
                if flags & VAR_FIRST != 0 {
                    for i in 1..n {
                        for j in 0..i {
                            if keep[i] && keep[j] && vec[j] == vec[i] {
                                keep[i] = false;
                                break;
                            }
                        }
                    }
                } else {
                    for i in 0..n.saturating_sub(1) {
                        for j in i + 1..n {
                            if keep[i] && keep[j] && vec[j] == vec[i] {
                                keep[i] = false;
                            }
                        }
                    }
                }
                vec = vec.into_iter().zip(keep).filter(|(_, k)| *k).map(|(v, _)| v).collect();
            }
            flags &= !(VAR_FIRST | VAR_LAST);
        }
        self.setq(var, vec, flags, alias);
    }

    pub fn setq(&mut self, name: &[Char], mut vec: Vec<Str>, flags: i32, alias: bool) {
        let tbl = if alias { &mut self.aliases } else { &mut self.shvhed };
        if let Some(c) = tbl.get(name) {
            if c.flags & VAR_READONLY != 0 {
                if flags & VAR_NOERROR != 0 {
                    return;
                }
                let n = c2bytes(name);
                self.stderror(ERR_READONLY | ERR_NAME, &[Arg::S(&n)]);
            }
        }
        trim(&mut vec);
        let tbl = if alias { &mut self.aliases } else { &mut self.shvhed };
        tbl.insert(name.to_vec(), Var { vec, flags });
    }

    pub fn update_vars(&mut self, vp: &[Char]) {
        let name = c2s(vp);
        match name.as_str() {
            "path" => match self.adrof("path") {
                None => self.stderror(ERR_NAME | ERR_UNDVAR, &[]),
                Some(p) => {
                    self.exportpath(&p);
                    self.dohash(None);
                }
            },
            "noclobber" => match self.adrof("noclobber") {
                None => self.stderror(ERR_NAME | ERR_UNDVAR, &[]),
                Some(p) => self.no_clobber = set_noclobber(&p),
            },
            "histchars" => {
                let pn = self.varval("histchars");
                self.hist = pn.first().copied().unwrap_or(0);
                if self.hist != 0 {
                    self.histsub = pn.get(1).copied().unwrap_or(0);
                } else {
                    self.histsub = self.hist;
                }
            }
            "promptchars" => {
                let pn = self.varval("promptchars");
                self.prch = pn.first().copied().unwrap_or(0);
                if self.prch != 0 {
                    self.prchroot = pn.get(1).copied().unwrap_or(0);
                } else {
                    self.prchroot = self.prch;
                }
            }
            "histlit" => self.hist_lit = true,
            "user" => {
                let v = self.varval("user");
                self.tsetenv("USER", &v);
                self.tsetenv("LOGNAME", &v);
            }
            "group" => {
                let v = self.varval("group");
                self.tsetenv("GROUP", &v);
            }
            "loginsh" => self.loginsh = true,
            "anyerror" => self.anyerror = true,
            "symlinks" => {
                let pn = self.varval("symlinks");
                self.symlinks = if eq(&pn, "ignore") {
                    SYM_IGNORE
                } else if eq(&pn, "expand") {
                    SYM_EXPAND
                } else if eq(&pn, "chase") {
                    SYM_CHASE
                } else {
                    0
                };
            }
            "term" => {
                let cp = self.varval("term");
                self.tsetenv("TERM", &cp);
                if self.noediting && !eq(&cp, "network") && !eq(&cp, "unknown") && !eq(&cp, "dumb") {
                    self.editing = true;
                    self.noediting = false;
                    self.set_ns("edit");
                }
            }
            "home" => {
                let cp = self.varval("home");
                let canon = self.dcanon(&cp);
                self.setv("home", canon.clone(), VAR_READWRITE);
                self.tsetenv("HOME", &canon);
                self.dtilde();
            }
            "edit" => {
                self.editing = true;
                self.noediting = false;
            }
            "vimode" => {
                self.vimode = true;
                self.ed.vi = true;
                self.ed.map = crate::gen::keymaps::VI_MAP.to_vec();
            }
            "shlvl" => {
                let v = self.varval("shlvl");
                self.tsetenv("SHLVL", &v);
            }
            "ignoreeof" => {
                self.numeof = 0;
                let cp = self.varval("ignoreeof");
                for &c in &cp {
                    if !is_digit(c) {
                        self.numeof = 0;
                        break;
                    }
                    self.numeof = self.numeof * 10 + (c - '0' as Char) as i32;
                }
                if self.numeof <= 0 {
                    self.numeof = 26;
                }
            }
            "backslash_quote" => self.bslash_quote = true,
            "compat_expr" => self.compat_expr = true,
            "dirstack" => self.dsetstack(),
            "history" => {
                let v = self.varval("history");
                let n = self.getn(&v);
                self.sethistory(n as i32);
            }
            "implicitcd" => {
                self.implicit_cd = if eq(&self.varval("implicitcd"), "verbose") { 2 } else { 1 };
            }
            "cdtohome" => self.cdtohome = true,
            "watch" => self.resetwatch(),
            "color" => self.set_color_context(),
            _ => {}
        }
    }

    pub fn doset(&mut self, v: &[Str]) {
        let mut flags = VAR_READWRITE;
        let mut first_match = false;
        let mut last_match = false;
        let mut i = 1;
        loop {
            let mut changed = false;
            if i < v.len() && eq(&v[i], "-r") {
                flags = VAR_READONLY;
                i += 1;
                changed = true;
            }
            if i < v.len() && eq(&v[i], "-f") && !last_match {
                first_match = true;
                i += 1;
                changed = true;
            }
            if i < v.len() && eq(&v[i], "-l") && !first_match {
                last_match = true;
                i += 1;
                changed = true;
            }
            if !changed {
                break;
            }
        }
        if i >= v.len() {
            self.plist(false, flags);
            return;
        }
        let mut p: Str = v[i].clone();
        i += 1;
        loop {
            let mut hadsub = false;
            let mut subscr = 0;
            if p.is_empty() || !letter(p[0]) {
                self.stderror(ERR_NAME | ERR_VARBEGIN, &[]);
            }
            let mut k = 1;
            while k < p.len() && alnum(p[k]) {
                k += 1;
            }
            let vname: Str = p[..k].to_vec();
            let mut rest: Str = p[k..].to_vec();
            if rest.first() == Some(&('[' as Char)) {
                hadsub = true;
                let (sub, r) = self.getinx(&rest);
                subscr = sub;
                rest = r;
            }
            if !rest.is_empty() && rest[0] != '=' as Char {
                self.stderror(ERR_NAME | ERR_VARALNUM, &[]);
            }
            let mut value: Str;
            if rest.first() == Some(&('=' as Char)) {
                value = rest[1..].to_vec();
                if value.is_empty() && i < v.len() && v[i].first() == Some(&('(' as Char)) {
                    value = v[i].clone();
                    i += 1;
                }
            } else if i < v.len() && eq(&v[i], "=") {
                i += 1;
                if i < v.len() {
                    value = v[i].clone();
                    i += 1;
                } else {
                    value = Vec::new();
                }
            } else {
                value = Vec::new();
            }
            if eq(&value, "(") {
                if hadsub {
                    self.stderror(ERR_NAME | ERR_SYNTAX, &[]);
                }
                let mut e = i;
                loop {
                    if e >= v.len() {
                        self.stderror(ERR_NAME | ERR_MISSING, &[Arg::C(')' as i64)]);
                    }
                    if v[e].first() == Some(&(')' as Char)) {
                        break;
                    }
                    e += 1;
                }
                let vecp: Vec<Str> = v[i..e].to_vec();
                let mut f = flags;
                if first_match {
                    f |= VAR_FIRST;
                } else if last_match {
                    f |= VAR_LAST;
                }
                self.set1(&vname, vecp, f, false);
                i = e + 1;
            } else if hadsub {
                self.asx(&vname, subscr, &value);
            } else {
                self.setv_c(&vname, value, flags);
            }
            self.update_vars(&vname);
            if i >= v.len() {
                break;
            }
            p = v[i].clone();
            i += 1;
        }
    }

    fn getinx(&mut self, cp: &[Char]) -> (i32, Str) {
        let mut ip: i32 = 0;
        let mut k = 1;
        while k < cp.len() && is_digit(cp[k]) {
            ip = ip.wrapping_mul(10).wrapping_add((cp[k] - '0' as Char) as i32);
            k += 1;
        }
        if cp.get(k) != Some(&(']' as Char)) {
            self.stderror(ERR_NAME | ERR_SUBSCRIPT, &[]);
        }
        (ip, cp[k + 1..].to_vec())
    }

    fn asx(&mut self, vp: &[Char], subscr: i32, p: &[Char]) {
        self.getvx(vp, subscr);
        let flags = self.shvhed.get(vp).unwrap().flags;
        if flags & VAR_READONLY != 0 {
            let n = c2bytes(vp);
            self.stderror(ERR_READONLY | ERR_NAME, &[Arg::S(&n)]);
        }
        let nv = self.globone(p, G_APPEND);
        let var = self.shvhed.get_mut(vp).unwrap();
        var.vec[(subscr - 1) as usize] = nv;
    }

    fn getvx(&mut self, vp: &[Char], subscr: i32) -> Vec<Str> {
        let v = match self.shvhed.get(vp) {
            None => self.udvar(vp),
            Some(v) => v.vec.clone(),
        };
        if subscr < 1 || subscr as usize > v.len() {
            self.stderror(ERR_NAME | ERR_RANGE, &[]);
        }
        v
    }

    pub fn dolet(&mut self, v: &[Str]) {
        let mut i = 1;
        if i >= v.len() {
            self.prvars();
            return;
        }
        let mut words: Vec<Str> = v.to_vec();
        let mut p: Str = words[i].clone();
        i += 1;
        loop {
            let mut hadsub = false;
            let mut subscr = 0;
            let mut k = 0;
            if !p.is_empty() && letter(p[0]) {
                while k < p.len() && alnum(p[k]) {
                    k += 1;
                }
            }
            if k == 0 || !letter(p[0]) {
                self.stderror(ERR_NAME | ERR_VARBEGIN, &[]);
            }
            let vname: Str = p[..k].to_vec();
            let mut rest: Str = p[k..].to_vec();
            if rest.first() == Some(&('[' as Char)) {
                hadsub = true;
                let (s, r) = self.getinx(&rest);
                subscr = s;
                rest = r;
            }
            if rest.is_empty() && i < words.len() {
                rest = words[i].clone();
                i += 1;
            }
            let op = match rest.first() {
                Some(&c) if c != 0 => c,
                _ => self.stderror(ERR_NAME | ERR_ASSIGN, &[]),
            };
            let mut rest: Str = rest[1..].to_vec();
            if rest.is_empty() && i >= words.len() {
                self.stderror(ERR_NAME | ERR_ASSIGN, &[]);
            }
            let val: Str;
            if op == '=' as Char {
                val = self.xset(&rest, &mut words, &mut i);
            } else {
                let c = rest.first().copied().unwrap_or(0);
                rest = if rest.is_empty() { rest } else { rest[1..].to_vec() };
                if any("+-", c) {
                    if c != op || !rest.is_empty() {
                        self.stderror(ERR_NAME | ERR_UNKNOWNOP, &[]);
                    }
                    val = s2c("1");
                } else {
                    if any("<>", op) {
                        if c != op {
                            self.stderror(ERR_NAME | ERR_UNKNOWNOP, &[]);
                        }
                        self.stderror(ERR_NAME | ERR_SYNTAX, &[]);
                    }
                    if c != '=' as Char {
                        self.stderror(ERR_NAME | ERR_UNKNOWNOP, &[]);
                    }
                    val = self.xset(&rest, &mut words, &mut i);
                }
            }
            if op == '=' as Char {
                if hadsub {
                    self.asx(&vname, subscr, &val);
                } else {
                    self.setv_c(&vname, val, VAR_READWRITE);
                }
            } else if hadsub {
                let gv = self.getvx(&vname, subscr);
                let r = self.operate(op, &gv[(subscr - 1) as usize], &val);
                self.asx(&vname, subscr, &r);
            } else {
                let cur = self.varval_c(&vname);
                let r = self.operate(op, &cur, &val);
                self.setv_c(&vname, r, VAR_READWRITE);
            }
            self.update_vars(&vname);
            if i >= words.len() {
                break;
            }
            p = words[i].clone();
            i += 1;
        }
    }

    fn xset(&mut self, cp: &[Char], words: &mut Vec<Str>, i: &mut usize) -> Str {
        if !cp.is_empty() {
            *i -= 1;
            words[*i] = cp.to_vec();
        }
        let mut pos = *i;
        let n = self.expr(words, &mut pos);
        *i = pos;
        s2c(&n.to_string())
    }

    fn operate(&mut self, op: Char, vp: &[Char], p: &[Char]) -> Str {
        let mut v: Vec<Str> = Vec::new();
        if op != '=' as Char {
            if !vp.is_empty() {
                v.push(vp.to_vec());
            }
            v.push(vec![op]);
            if op == '<' as Char || op == '>' as Char {
                v.push(vec![op]);
            }
        }
        v.push(p.to_vec());
        let mut pos = 0;
        let n = self.expr(&v, &mut pos);
        if pos < v.len() {
            self.stderror(ERR_NAME | ERR_EXPRESSION, &[]);
        }
        s2c(&n.to_string())
    }

    pub fn getn(&mut self, cp: &[Char]) -> i64 {
        let mut i = 0;
        let at = |k: usize| cp.get(k).copied().unwrap_or(0);
        let mut sign = false;
        if at(0) == '+' as Char && at(1) != 0 {
            i += 1;
        }
        if at(i) == '-' as Char {
            sign = true;
            i += 1;
            if !is_digit(at(i)) {
                self.stderror(ERR_NAME | ERR_BADNUM, &[]);
            }
        }
        let base: i64 = if at(i) == '0' as Char && at(i + 1) != 0 && self.is_set("parseoctal") { 8 } else { 10 };
        let mut n: i64 = 0;
        while is_digit(at(i)) {
            if base == 8 && at(i) >= '8' as Char {
                self.stderror(ERR_NAME | ERR_BADNUM, &[]);
            }
            n = n.wrapping_mul(base).wrapping_add((at(i) - '0' as Char) as i64);
            i += 1;
        }
        if at(i) != 0 {
            self.stderror(ERR_NAME | ERR_BADNUM, &[]);
        }
        if sign {
            -n
        } else {
            n
        }
    }

    pub fn unset(&mut self, v: &[Str]) {
        let did_edit = self.is_set("edit");
        self.unset1(v, false);
        if !self.is_set("histchars") {
            self.hist = '!' as Char;
            self.histsub = '^' as Char;
        }
        if !self.is_set("ignoreeof") {
            self.numeof = 0;
        }
        if !self.is_set("promptchars") {
            self.prch = if self.tcsh { '>' as Char } else { '%' as Char };
            self.prchroot = '#' as Char;
        }
        if !self.is_set("noclobber") {
            self.no_clobber = 0;
        }
        if !self.is_set("histlit") {
            self.hist_lit = false;
        }
        if !self.is_set("loginsh") {
            self.loginsh = false;
        }
        if !self.is_set("anyerror") {
            self.anyerror = false;
        }
        if !self.is_set("edit") {
            self.editing = false;
        }
        if !self.is_set("backslash_quote") {
            self.bslash_quote = false;
        }
        if !self.is_set("compat_expr") {
            self.compat_expr = false;
        }
        if !self.is_set("symlinks") {
            self.symlinks = 0;
        }
        if !self.is_set("implicitcd") {
            self.implicit_cd = 0;
        }
        if !self.is_set("cdtohome") {
            self.cdtohome = false;
        }
        if did_edit && self.noediting && !self.is_set("edit") {
            self.noediting = false;
        }
        if !self.is_set("vimode") {
            self.vimode = false;
        }
        if !self.is_set("history") {
            self.sethistory(0);
        }
        if !self.is_set("color") {
            self.set_color_context();
        }
    }

    pub fn unset1(&mut self, v: &[Str], alias: bool) {
        for pat in &v[1..] {
            let mut cnt = 0;
            loop {
                let found = {
                    let tbl = if alias { &self.aliases } else { &self.shvhed };
                    let keys: Vec<Str> = tbl.keys().cloned().collect();
                    let mut f = None;
                    for k in keys {
                        if gmatch_csh(self, &k, pat) {
                            f = Some(k);
                            break;
                        }
                    }
                    f
                };
                match found {
                    None => break,
                    Some(k) => {
                        let tbl = if alias { &self.aliases } else { &self.shvhed };
                        if tbl.get(&k).unwrap().flags & VAR_READONLY != 0 {
                            let n = c2bytes(&k);
                            self.stderror(ERR_READONLY | ERR_NAME, &[Arg::S(&n)]);
                        }
                        let tbl = if alias { &mut self.aliases } else { &mut self.shvhed };
                        tbl.remove(&k);
                        cnt += 1;
                    }
                }
            }
            if cnt == 0 {
                self.setname(&c2s(pat));
            }
        }
    }

    pub fn unsetv(&mut self, var: &str) {
        let k = s2c(var);
        if self.shvhed.remove(&k).is_none() {
            self.udvar(&k);
        }
    }

    pub fn shift(&mut self, v: &[Str]) {
        let name: Str = match v.get(1) {
            None => s2c("argv"),
            Some(n) => stripped(n),
        };
        let argv = match self.shvhed.get(&name) {
            None => self.udvar(&name),
            Some(a) => a.vec.clone(),
        };
        if argv.is_empty() {
            self.stderror(ERR_NAME | ERR_NOMORE, &[]);
        }
        self.shvhed.get_mut(&name).unwrap().vec.remove(0);
        self.update_vars(&name);
    }

    pub fn exportpath(&mut self, val: &[Str]) {
        let mut buf: Str = Vec::new();
        let mut i = 0;
        while i < val.len() {
            buf.extend_from_slice(&val[i]);
            i += 1;
            if i >= val.len() || eq(&val[i], ")") {
                break;
            }
            buf.push(':' as Char);
        }
        self.tsetenv("PATH", &buf);
    }

    /// Print variables (plist).
    pub fn plist(&mut self, alias: bool, what: i32) {
        let tbl = if alias { &self.aliases } else { &self.shvhed };
        let items: Vec<(Str, Var)> = tbl.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (name, v) in items {
            if v.flags & what != 0 {
                self.handle_pending_signals();
                let len = v.vec.len();
                self.xprintf("%S\t", &[Arg::W(&name)]);
                if len != 1 {
                    self.xputchar('(' as i32);
                }
                self.blkpr(&v.vec);
                if len != 1 {
                    self.xputchar(')' as i32);
                }
                self.xputchar('\n' as i32);
            }
        }
    }
}

fn set_noclobber(val: &[Str]) -> i32 {
    let mut nc = NOCLOBBER_DEFAULT;
    for w in val {
        if eq(w, ")") {
            return nc;
        }
        if eq(w, "notempty") {
            nc |= NOCLOBBER_NOTEMPTY;
        } else if eq(w, "ask") {
            nc |= NOCLOBBER_ASK;
        }
    }
    nc
}
