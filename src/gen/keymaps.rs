// Generated from ed.defns.c
#![allow(dead_code)]

pub const F_UNASSIGNED: u8 = 1;
pub const F_INSERT: u8 = 2;
pub const F_NEWLINE: u8 = 3;
pub const F_DELPREV: u8 = 4;
pub const F_DELNEXT: u8 = 5;
pub const F_TOEND: u8 = 6;
pub const F_TOBEG: u8 = 7;
pub const F_CHARBACK: u8 = 8;
pub const F_CHARFWD: u8 = 9;
pub const F_QUOTE: u8 = 10;
pub const F_STARTOVER: u8 = 11;
pub const F_REDISP: u8 = 12;
pub const F_TTY_INT: u8 = 13;
pub const F_WORDBACK: u8 = 14;
pub const F_WORDFWD: u8 = 15;
pub const F_CLEARDISP: u8 = 16;
pub const F_COMPLETE: u8 = 17;
pub const F_CORRECT: u8 = 18;
pub const F_UP_HIST: u8 = 19;
pub const F_DOWN_HIST: u8 = 20;
pub const F_UP_SEARCH_HIST: u8 = 21;
pub const F_DOWN_SEARCH_HIST: u8 = 22;
pub const F_HELPME: u8 = 23;
pub const F_LIST_CHOICES: u8 = 24;
pub const F_DELWORDPREV: u8 = 25;
pub const F_DELWORDNEXT: u8 = 26;
pub const F_DIGIT: u8 = 27;
pub const F_KILLEND: u8 = 28;
pub const F_KILLBEG: u8 = 29;
pub const F_METANEXT: u8 = 30;
pub const F_SEND_EOF: u8 = 31;
pub const F_CHARSWITCH: u8 = 32;
pub const F_WHICH: u8 = 33;
pub const F_YANK_KILL: u8 = 34;
pub const F_TTY_DSUSP: u8 = 35;
pub const F_TTY_FLUSHO: u8 = 36;
pub const F_TTY_QUIT: u8 = 37;
pub const F_TTY_TSUSP: u8 = 38;
pub const F_TTY_STOPO: u8 = 39;
pub const F_TTY_STARTO: u8 = 40;
pub const F_ARGFOUR: u8 = 41;
pub const F_SET_MARK: u8 = 42;
pub const F_EXCHANGE_MARK: u8 = 43;
pub const F_LAST_ITEM: u8 = 44;
pub const F_DELNEXT_LIST_EOF: u8 = 45;
pub const V_CMD_MODE: u8 = 46;
pub const V_INSERT: u8 = 47;
pub const F_ARGDIGIT: u8 = 48;
pub const F_KILLREGION: u8 = 49;
pub const F_COPYREGION: u8 = 50;
pub const F_GCHARSWITCH: u8 = 51;
pub const F_RUN_FG_EDITOR: u8 = 52;
pub const F_XKEY: u8 = 53;
pub const F_CASEUPPER: u8 = 54;
pub const F_CASELOWER: u8 = 55;
pub const F_CASECAPITAL: u8 = 56;
pub const V_ZERO: u8 = 57;
pub const V_ADD: u8 = 58;
pub const V_ADDEND: u8 = 59;
pub const V_WORDBEGNEXT: u8 = 60;
pub const F_KILLALL: u8 = 61;
pub const V_INSBEG: u8 = 63;
pub const V_REPLMODE: u8 = 64;
pub const V_REPLONE: u8 = 65;
pub const V_SUBSTLINE: u8 = 66;
pub const V_SUBSTCHAR: u8 = 67;
pub const V_CHGTOEND: u8 = 68;
pub const F_LIST_EOF: u8 = 69;
pub const F_LIST_GLOB: u8 = 70;
pub const F_EXPAND_HISTORY: u8 = 71;
pub const F_MAGIC_SPACE: u8 = 72;
pub const F_INSOVR: u8 = 73;
pub const V_CM_COMPLETE: u8 = 74;
pub const F_COPYPREV: u8 = 75;
pub const F_CORRECT_L: u8 = 76;
pub const F_EXPAND_GLOB: u8 = 77;
pub const F_EXPAND_VARS: u8 = 78;
pub const F_TOGGLE_HIST: u8 = 79;
pub const V_CHGCASE: u8 = 80;
pub const F_EXPAND: u8 = 81;
pub const F_LOAD_AVERAGE: u8 = 82;
pub const V_DELPREV: u8 = 83;
pub const V_DELMETA: u8 = 84;
pub const V_WORDFWD: u8 = 85;
pub const V_WORDBACK: u8 = 86;
pub const V_ENDWORD: u8 = 87;
pub const V_EWORD: u8 = 88;
pub const V_UNDO: u8 = 89;
pub const V_USH_META: u8 = 90;
pub const V_DSH_META: u8 = 91;
pub const V_RSRCH_FWD: u8 = 92;
pub const V_RSRCH_BACK: u8 = 93;
pub const V_CHAR_FWD: u8 = 94;
pub const V_CHAR_BACK: u8 = 95;
pub const V_CHGMETA: u8 = 96;
pub const F_INC_FWD: u8 = 97;
pub const F_INC_BACK: u8 = 98;
pub const V_RCHAR_FWD: u8 = 99;
pub const V_RCHAR_BACK: u8 = 100;
pub const V_CHARTO_FWD: u8 = 101;
pub const V_CHARTO_BACK: u8 = 102;
pub const F_PATH_NORM: u8 = 103;
pub const F_DELNEXT_EOF: u8 = 104;
pub const F_STUFF_CHAR: u8 = 105;
pub const F_COMPLETE_ALL: u8 = 106;
pub const F_LIST_ALL: u8 = 107;
pub const F_COMPLETE_FWD: u8 = 108;
pub const F_COMPLETE_BACK: u8 = 109;
pub const F_DELNEXT_LIST: u8 = 110;
pub const F_COMMAND_NORM: u8 = 111;
pub const F_DABBREV_EXPAND: u8 = 112;
pub const F_DOSIFY_NEXT: u8 = 113;
pub const F_DOSIFY_PREV: u8 = 114;
pub const F_PAGE_UP: u8 = 115;
pub const F_PAGE_DOWN: u8 = 116;
pub const F_YANK_POP: u8 = 117;
pub const F_NEWLINE_HOLD: u8 = 118;
pub const F_NEWLINE_DOWN_HIST: u8 = 119;
pub const F_NUM_FNS: u8 = 120;

/// C editor function for each code (CcFuncTbl), for reference.
pub static FUNC_TBL: &[&str] = &[
    "e_unassigned", "e_unassigned", "e_insert", "e_newline", "e_delprev", "e_delnext",
    "e_toend", "e_tobeg", "e_charback", "e_charfwd", "e_quote", "e_startover",
    "e_redisp", "e_tty_int", "e_wordback", "e_wordfwd", "e_cleardisp", "e_complete",
    "e_correct", "e_up_hist", "e_down_hist", "e_up_search_hist", "e_down_search_hist", "e_helpme",
    "e_list_choices", "e_delwordprev", "e_delwordnext", "e_digit", "e_killend", "e_killbeg",
    "e_metanext", "e_send_eof", "e_charswitch", "e_which", "e_yank_kill", "e_tty_dsusp",
    "e_tty_flusho", "e_tty_quit", "e_tty_tsusp", "e_tty_stopo", "e_tty_starto", "e_argfour",
    "e_set_mark", "e_exchange_mark", "e_last_item", "e_delnext_list_eof", "v_cmd_mode", "v_insert",
    "e_argdigit", "e_killregion", "e_copyregion", "e_gcharswitch", "e_run_fg_editor", "e_unassigned",
    "e_uppercase", "e_lowercase", "e_capitalcase", "v_zero", "v_add", "v_addend",
    "v_wordbegnext", "e_killall", "e_unassigned", "v_insbeg", "v_replmode", "v_replone",
    "v_substline", "v_substchar", "v_chgtoend", "e_list_eof", "e_list_glob", "e_expand_history",
    "e_magic_space", "e_insovr", "v_cm_complete", "e_copyprev", "e_correctl", "e_expand_glob",
    "e_expand_vars", "e_toggle_hist", "v_change_case", "e_expand", "e_load_average", "v_delprev",
    "v_delmeta", "v_wordfwd", "v_wordback", "v_endword", "v_eword", "v_undo",
    "v_ush_meta", "v_dsh_meta", "v_rsrch_fwd", "v_rsrch_back", "v_char_fwd", "v_char_back",
    "v_chgmeta", "e_inc_fwd", "e_inc_back", "v_rchar_fwd", "v_rchar_back", "v_charto_fwd",
    "v_charto_back", "e_normalize_path", "e_delnext_eof", "e_stuff_char", "e_complete_all", "e_list_all",
    "e_complete_fwd", "e_complete_back", "e_delnext_list", "e_normalize_command", "e_dabbrev_expand", "e_dosify_next",
    "e_dosify_prev", "e_page_up", "e_page_down", "e_yank_pop", "e_newline_hold", "e_newline_down_hist",
    "0",
];
/// (name, function, description) as listed by bindkey -l
pub static FUNC_NAMES: &[(&str, u8, &str)] = &[
    ("backward-char", F_CHARBACK, "Move back a character"),
    ("backward-delete-char", F_DELPREV, "Delete the character behind cursor"),
    ("backward-delete-word", F_DELWORDPREV, "Cut from beginning of current word to cursor - saved in cut buffer"),
    ("backward-kill-line", F_KILLBEG, "Cut from beginning of line to cursor - save in cut buffer"),
    ("backward-word", F_WORDBACK, "Move to beginning of current word"),
    ("beginning-of-line", F_TOBEG, "Move to beginning of line"),
    ("capitalize-word", F_CASECAPITAL, "Capitalize the characters from cursor to end of current word"),
    ("change-case", V_CHGCASE, "Vi change case of character under cursor and advance one character"),
    ("clear-screen", F_CLEARDISP, "Clear screen leaving current line on top"),
    ("complete-word", F_COMPLETE, "Complete current word"),
    ("complete-word-fwd", F_COMPLETE_FWD, "Tab forward through files"),
    ("complete-word-back", F_COMPLETE_BACK, "Tab backward through files"),
    ("complete-word-raw", F_COMPLETE_ALL, "Complete current word ignoring programmable completions"),
    ("copy-prev-word", F_COPYPREV, "Copy current word to cursor"),
    ("copy-region-as-kill", F_COPYREGION, "Copy area between mark and cursor to cut buffer"),
    ("dabbrev-expand", F_DABBREV_EXPAND, "Expand to preceding word for which this is a prefix"),
    ("delete-char", F_DELNEXT, "Delete character under cursor"),
    ("delete-char-or-eof", F_DELNEXT_EOF, "Delete character under cursor or signal end of file on an empty line"),
    ("delete-char-or-list", F_DELNEXT_LIST, "Delete character under cursor or list completions if at end of line"),
    ("delete-char-or-list-or-eof", F_DELNEXT_LIST_EOF, "Delete character under cursor, list completions or signal end of file"),
    ("delete-word", F_DELWORDNEXT, "Cut from cursor to end of current word - save in cut buffer"),
    ("digit", F_DIGIT, "Adds to argument if started or enters digit"),
    ("digit-argument", F_ARGDIGIT, "Digit that starts argument"),
    ("down-history", F_DOWN_HIST, "Move to next history line"),
    ("downcase-word", F_CASELOWER, "Lowercase the characters from cursor to end of current word"),
    ("end-of-file", F_SEND_EOF, "Indicate end of file"),
    ("end-of-line", F_TOEND, "Move cursor to end of line"),
    ("exchange-point-and-mark", F_EXCHANGE_MARK, "Exchange the cursor and mark"),
    ("expand-glob", F_EXPAND_GLOB, "Expand file name wildcards"),
    ("expand-history", F_EXPAND_HISTORY, "Expand history escapes"),
    ("expand-line", F_EXPAND, "Expand the history escapes in a line"),
    ("expand-variables", F_EXPAND_VARS, "Expand variables"),
    ("forward-char", F_CHARFWD, "Move forward one character"),
    ("forward-word", F_WORDFWD, "Move forward to end of current word"),
    ("gosmacs-transpose-chars", F_GCHARSWITCH, "Exchange the two characters before the cursor"),
    ("history-search-backward", F_UP_SEARCH_HIST, "Search in history backward for line beginning as current"),
    ("history-search-forward", F_DOWN_SEARCH_HIST, "Search in history forward for line beginning as current"),
    ("insert-last-word", F_LAST_ITEM, "Insert last item of previous command"),
    ("i-search-fwd", F_INC_FWD, "Incremental search forward"),
    ("i-search-back", F_INC_BACK, "Incremental search backward"),
    ("keyboard-quit", F_STARTOVER, "Clear line"),
    ("kill-line", F_KILLEND, "Cut to end of line and save in cut buffer"),
    ("kill-region", F_KILLREGION, "Cut area between mark and cursor and save in cut buffer"),
    ("kill-whole-line", F_KILLALL, "Cut the entire line and save in cut buffer"),
    ("list-choices", F_LIST_CHOICES, "List choices for completion"),
    ("list-choices-raw", F_LIST_ALL, "List choices for completion overriding programmable completion"),
    ("list-glob", F_LIST_GLOB, "List file name wildcard matches"),
    ("list-or-eof", F_LIST_EOF, "List choices for completion or indicate end of file if empty line"),
    ("load-average", F_LOAD_AVERAGE, "Display load average and current process status"),
    ("magic-space", F_MAGIC_SPACE, "Expand history escapes and insert a space"),
    ("newline", F_NEWLINE, "Execute command"),
    ("newline-and-hold", F_NEWLINE_HOLD, "Execute command and keep current line"),
    ("newline-and-down-history", F_NEWLINE_DOWN_HIST, "Execute command and move to next history line"),
    ("normalize-path", F_PATH_NORM, "Expand pathnames, eliminating leading .'s and ..'s"),
    ("normalize-command", F_COMMAND_NORM, "Expand commands to the resulting pathname or alias"),
    ("overwrite-mode", F_INSOVR, "Switch from insert to overwrite mode or vice versa"),
    ("prefix-meta", F_METANEXT, "Add 8th bit to next character typed"),
    ("quoted-insert", F_QUOTE, "Add the next character typed to the line verbatim"),
    ("redisplay", F_REDISP, "Redisplay everything"),
    ("run-fg-editor", F_RUN_FG_EDITOR, "Restart stopped editor"),
    ("run-help", F_HELPME, "Look for help on current command"),
    ("self-insert-command", F_INSERT, "This character is added to the line"),
    ("sequence-lead-in", F_XKEY, "This character is the first in a character sequence"),
    ("set-mark-command", F_SET_MARK, "Set the mark at cursor"),
    ("spell-word", F_CORRECT, "Correct the spelling of current word"),
    ("spell-line", F_CORRECT_L, "Correct the spelling of entire line"),
    ("stuff-char", F_STUFF_CHAR, "Send character to tty in cooked mode"),
    ("toggle-literal-history", F_TOGGLE_HIST, "Toggle between literal and lexical current history line"),
    ("transpose-chars", F_CHARSWITCH, "Exchange the character to the left of the cursor with the one under"),
    ("transpose-gosling", F_GCHARSWITCH, "Exchange the two characters before the cursor"),
    ("tty-dsusp", F_TTY_DSUSP, "Tty delayed suspend character"),
    ("tty-flush-output", F_TTY_FLUSHO, "Tty flush output character"),
    ("tty-sigintr", F_TTY_INT, "Tty interrupt character"),
    ("tty-sigquit", F_TTY_QUIT, "Tty quit character"),
    ("tty-sigtsusp", F_TTY_TSUSP, "Tty suspend character"),
    ("tty-start-output", F_TTY_STARTO, "Tty allow output character"),
    ("tty-stop-output", F_TTY_STOPO, "Tty disallow output character"),
    ("undefined-key", F_UNASSIGNED, "Indicates unbound character"),
    ("universal-argument", F_ARGFOUR, "Emacs universal argument (argument times 4)"),
    ("up-history", F_UP_HIST, "Move to previous history line"),
    ("upcase-word", F_CASEUPPER, "Uppercase the characters from cursor to end of current word"),
    ("vi-beginning-of-next-word", V_WORDBEGNEXT, "Vi goto the beginning of next word"),
    ("vi-add", V_ADD, "Vi enter insert mode after the cursor"),
    ("vi-add-at-eol", V_ADDEND, "Vi enter insert mode at end of line"),
    ("vi-chg-case", V_CHGCASE, "Vi change case of character under cursor and advance one character"),
    ("vi-chg-meta", V_CHGMETA, "Vi change prefix command"),
    ("vi-chg-to-eol", V_CHGTOEND, "Vi change to end of line"),
    ("vi-cmd-mode", V_CMD_MODE, "Enter vi command mode (use alternative key bindings)"),
    ("vi-cmd-mode-complete", V_CM_COMPLETE, "Vi command mode complete current word"),
    ("vi-delprev", V_DELPREV, "Vi move to previous character (backspace)"),
    ("vi-delmeta", V_DELMETA, "Vi delete prefix command"),
    ("vi-endword", V_ENDWORD, "Vi move to the end of the current space delimited word"),
    ("vi-eword", V_EWORD, "Vi move to the end of the current word"),
    ("vi-char-back", V_CHAR_BACK, "Vi move to the character specified backward"),
    ("vi-char-fwd", V_CHAR_FWD, "Vi move to the character specified forward"),
    ("vi-charto-back", V_CHARTO_BACK, "Vi move up to the character specified backward"),
    ("vi-charto-fwd", V_CHARTO_FWD, "Vi move up to the character specified forward"),
    ("vi-insert", V_INSERT, "Enter vi insert mode"),
    ("vi-insert-at-bol", V_INSBEG, "Enter vi insert mode at beginning of line"),
    ("vi-repeat-char-fwd", V_RCHAR_FWD, "Vi repeat current character search in the same search direction"),
    ("vi-repeat-char-back", V_RCHAR_BACK, "Vi repeat current character search in the opposite search direction"),
    ("vi-repeat-search-fwd", V_RSRCH_FWD, "Vi repeat current search in the same search direction"),
    ("vi-repeat-search-back", V_RSRCH_BACK, "Vi repeat current search in the opposite search direction"),
    ("vi-replace-char", V_REPLONE, "Vi replace character under the cursor with the next character typed"),
    ("vi-replace-mode", V_REPLMODE, "Vi replace mode"),
    ("vi-search-back", V_USH_META, "Vi search history backward"),
    ("vi-search-fwd", V_DSH_META, "Vi search history forward"),
    ("vi-substitute-char", V_SUBSTCHAR, "Vi replace character under the cursor and enter insert mode"),
    ("vi-substitute-line", V_SUBSTLINE, "Vi replace entire line"),
    ("vi-word-back", V_WORDBACK, "Vi move to the previous word"),
    ("vi-word-fwd", V_WORDFWD, "Vi move to the next word"),
    ("vi-undo", V_UNDO, "Vi undo last change"),
    ("vi-zero", V_ZERO, "Vi goto the beginning of line"),
    ("which-command", F_WHICH, "Perform which of current command"),
    ("yank", F_YANK_KILL, "Paste cut buffer at cursor position"),
    ("yank-pop", F_YANK_POP, "Replace just-yanked text with yank from earlier kill"),
    ("e_dosify_next", F_DOSIFY_NEXT, "(WIN32 only) Convert each '/' in next word to '\\\\'"),
    ("e_dosify_prev", F_DOSIFY_PREV, "(WIN32 only) Convert each '/' in previous word to '\\\\'"),
    ("e_page_up", F_PAGE_UP, "(WIN32 only) Page visible console window up"),
    ("e_page_down", F_PAGE_DOWN, "(WIN32 only) Page visible console window down"),
];
pub static EMACS_MAP: [u8; 256] = [
    F_SET_MARK, F_TOBEG, F_CHARBACK, F_TTY_INT, F_DELNEXT_LIST_EOF, F_TOEND, F_CHARFWD, F_UNASSIGNED,
    F_DELPREV, F_COMPLETE, F_NEWLINE, F_KILLEND, F_CLEARDISP, F_NEWLINE, F_DOWN_HIST, F_TTY_FLUSHO,
    F_UP_HIST, F_TTY_STARTO, F_REDISP, F_TTY_STOPO, F_CHARSWITCH, F_KILLALL, F_QUOTE, F_KILLREGION,
    F_XKEY, F_YANK_KILL, F_TTY_TSUSP, F_METANEXT, F_TTY_QUIT, F_TTY_DSUSP, F_UNASSIGNED, F_UNASSIGNED,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_DIGIT, F_DIGIT, F_DIGIT, F_DIGIT, F_DIGIT, F_DIGIT, F_DIGIT, F_DIGIT,
    F_DIGIT, F_DIGIT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_DELPREV,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_LIST_CHOICES, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_DELWORDPREV, F_COMPLETE, F_UNASSIGNED, F_UNASSIGNED, F_CLEARDISP, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_RUN_FG_EDITOR, F_COMPLETE, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_COPYPREV,
    F_EXPAND_HISTORY, F_EXPAND_HISTORY, F_UNASSIGNED, F_UNASSIGNED, F_CORRECT_L, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_DABBREV_EXPAND,
    F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT,
    F_ARGDIGIT, F_ARGDIGIT, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_WHICH,
    F_UNASSIGNED, F_NEWLINE_HOLD, F_WORDBACK, F_CASECAPITAL, F_DELWORDNEXT, F_UNASSIGNED, F_WORDFWD, F_UNASSIGNED,
    F_HELPME, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_CASELOWER, F_UNASSIGNED, F_DOWN_SEARCH_HIST, F_XKEY,
    F_UP_SEARCH_HIST, F_UNASSIGNED, F_TOGGLE_HIST, F_CORRECT, F_UNASSIGNED, F_CASEUPPER, F_UNASSIGNED, F_COPYREGION,
    F_UNASSIGNED, F_YANK_POP, F_UNASSIGNED, F_XKEY, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_LAST_ITEM,
    F_UNASSIGNED, F_NEWLINE_HOLD, F_WORDBACK, F_CASECAPITAL, F_DELWORDNEXT, F_UNASSIGNED, F_WORDFWD, F_UNASSIGNED,
    F_HELPME, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_CASELOWER, F_UNASSIGNED, F_DOWN_SEARCH_HIST, F_UNASSIGNED,
    F_UP_SEARCH_HIST, F_UNASSIGNED, F_TOGGLE_HIST, F_CORRECT, F_UNASSIGNED, F_CASEUPPER, F_UNASSIGNED, F_COPYREGION,
    F_UNASSIGNED, F_YANK_POP, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_DELWORDPREV,
];
pub static VI_MAP: [u8; 256] = [
    F_UNASSIGNED, F_TOBEG, F_CHARBACK, F_TTY_INT, F_LIST_EOF, F_TOEND, F_CHARFWD, F_LIST_GLOB,
    F_DELPREV, F_COMPLETE, F_NEWLINE, F_KILLEND, F_CLEARDISP, F_NEWLINE, F_DOWN_HIST, F_TTY_FLUSHO,
    F_UP_HIST, F_TTY_STARTO, F_REDISP, F_TTY_STOPO, F_CHARSWITCH, F_KILLBEG, F_QUOTE, F_DELWORDPREV,
    F_EXPAND, F_TTY_DSUSP, F_TTY_TSUSP, V_CMD_MODE, F_TTY_QUIT, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT,
    F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_INSERT, F_DELPREV,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
];
pub static VICMD_MAP: [u8; 256] = [
    F_UNASSIGNED, F_TOBEG, F_UNASSIGNED, F_TTY_INT, F_LIST_CHOICES, F_TOEND, F_UNASSIGNED, F_LIST_GLOB,
    F_CHARBACK, V_CM_COMPLETE, F_NEWLINE, F_KILLEND, F_CLEARDISP, F_NEWLINE, F_DOWN_HIST, F_TTY_FLUSHO,
    F_UP_HIST, F_TTY_STARTO, F_REDISP, F_TTY_STOPO, F_UNASSIGNED, F_KILLBEG, F_UNASSIGNED, F_DELWORDPREV,
    F_EXPAND, F_UNASSIGNED, F_UNASSIGNED, F_METANEXT, F_TTY_QUIT, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_CHARFWD, F_EXPAND_HISTORY, F_UNASSIGNED, F_UNASSIGNED, F_TOEND, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_EXPAND_GLOB, F_DOWN_HIST, V_RCHAR_BACK, F_UP_HIST, F_UNASSIGNED, V_DSH_META,
    V_ZERO, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT, F_ARGDIGIT,
    F_ARGDIGIT, F_ARGDIGIT, F_UNASSIGNED, V_RCHAR_FWD, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, V_USH_META,
    F_UNASSIGNED, V_ADDEND, V_WORDBACK, V_CHGTOEND, F_KILLEND, V_ENDWORD, V_CHAR_BACK, F_UNASSIGNED,
    F_UNASSIGNED, V_INSBEG, F_DOWN_SEARCH_HIST, F_UP_SEARCH_HIST, F_UNASSIGNED, F_UNASSIGNED, V_RSRCH_BACK, F_XKEY,
    F_UNASSIGNED, F_UNASSIGNED, V_REPLMODE, V_SUBSTLINE, V_CHARTO_BACK, F_UNASSIGNED, F_EXPAND_VARS, V_WORDFWD,
    F_DELPREV, F_UNASSIGNED, F_UNASSIGNED, F_XKEY, F_UNASSIGNED, F_UNASSIGNED, F_TOBEG, F_UNASSIGNED,
    F_UNASSIGNED, V_ADD, F_WORDBACK, V_CHGMETA, V_DELMETA, V_EWORD, V_CHAR_FWD, F_UNASSIGNED,
    F_CHARBACK, V_INSERT, F_DOWN_HIST, F_UP_HIST, F_CHARFWD, F_UNASSIGNED, V_RSRCH_FWD, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, V_REPLONE, V_SUBSTCHAR, V_CHARTO_FWD, V_UNDO, F_EXPAND_VARS, V_WORDBEGNEXT,
    F_DELNEXT_EOF, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, V_CHGCASE, F_DELPREV,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_HELPME,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_XKEY,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_XKEY, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
    F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED, F_UNASSIGNED,
];
