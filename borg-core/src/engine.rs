//! Safe access to the C game engine: the permanent FFI boundary.
//!
//! The Borg runs inside the engine's single thread, called from
//! `inkey_hack` (or the `^Z` command). The engine globals read here are
//! stable for the duration of such a call.

use crate::headers;
use core::marker::PhantomData;

// ---------------------------------------------------------------------------
// The Borg state and the engine's entries into the Borg
//
// All Borg state is one `BorgState` (the C globals of borg/*.c). It is
// allocated on the first entry and never freed (the C globals lived for
// the whole process too), and it is reached only here: the engine calls
// into the Borg through four callbacks (the `inkey_hack` hook in borg.rs,
// the `EVENT_BELL` handler in borg_io.rs, the `EVENT_LEAVE_GAME` handler in
// borg_init.rs, and `do_cmd_borg` below), each of which goes through
// `enter`. `enter` hands the callback a `&mut BorgState`, and Borg code
// passes it down explicitly; no Borg code holds the state any other way.
//
// Nested entry (docs/SELF-REVIEW.md U1). A Borg call into the engine that
// waits for a key (a long `msg()` with `auto_more` off goes through
// `msg_flush` -> `anykey` -> `inkey_ex` -> the hook), rings the bell, or
// shows a message can run the Borg again while the outer Borg call is
// still running and holds its `&mut BorgState`. C has the same nesting (no
// guard in `inkey_ex`), so it is kept. To make it sound, every engine
// wrapper that can get there takes the caller's `&mut BorgState` and
// *lends* it for the duration of the engine call (`lend`): the nested
// entry then works on a reborrow of the caller's reference, which the
// caller cannot use until the engine call returns. A nested entry is
// reported on stderr (the harness keeps `stderr.log` per run). A nested
// entry from an engine call that does not lend the state would alias the
// outer reference; it cannot be made sound, so it panics (abort) after the
// report. The lending wrappers are: `msg`, `event_signal`,
// `event_signal_message_null`, `get_string`, `get_com`, `get_com_ex`,
// `get_quantity`, `target_set_interactive`, `screen_save`, `screen_load`,
// `Menu::select`, `project_from_player`, `do_cmd_wiz_cure_all` and
// `do_cmd_redraw`.

// Single thread (docs/SELF-REVIEW.md, review finding 3). The engine is
// single-threaded and calls the Borg only from its own thread. `enter` is
// `pub(crate)` and only the four callbacks call it; three of them are
// private `extern "C"` functions the Borg registers with the engine and
// `do_cmd_borg` is a private `#[no_mangle]` symbol, so no Rust code outside
// the crate can enter. `enter` also checks, on every entry, that the
// engine is set up (`z_info` and `player` allocated: every callback comes
// after `init_angband` and character creation) and that it runs on the
// thread of the first entry (a `ThreadId` compare). The safe wrappers
// below read engine globals; they are meant for Borg code, which only
// runs inside an entry, on the engine thread.

use crate::state::BorgState;

/// The root of the Borg state and the entry bookkeeping.
struct Root {
    /// The one `BorgState` (NULL until the first entry).
    state: *mut BorgState,
    /// How many engine callbacks into the Borg are running.
    depth: u32,
    /// The state lent to the engine call running now (NULL if none).
    lent: *mut BorgState,
    /// The engine thread (the thread of the first entry).
    thread: Option<std::thread::ThreadId>,
}

/// Engine thread only (the Borg never runs on another thread; `enter`
/// checks it).
static mut ROOT: Root =
    Root { state: core::ptr::null_mut(), depth: 0, lent: core::ptr::null_mut(), thread: None };

/// The root, as a raw pointer (no reference to the static is kept).
fn root() -> *mut Root {
    &raw mut ROOT
}

/// Run an engine callback into the Borg with the state (see above). Only
/// the engine's callbacks call it.
pub(crate) fn enter<R>(f: impl FnOnce(&mut BorgState) -> R) -> R {
    // The engine is set up before it calls the Borg (plain pointer reads).
    // SAFETY: plain reads of two pointer globals.
    let ready = unsafe { !headers::init_h::z_info.is_null() && !headers::player_h::player.is_null() };
    assert!(ready, "borg-rs: Borg entered before the engine was set up");
    let me = std::thread::current().id();
    // SAFETY: ROOT is only touched in this function, `lend` and
    // `check_access`, never through a kept reference. The thread check
    // below runs before anything else in ROOT is touched; the first entry
    // records the thread (the engine calls the Borg from one thread only,
    // so the first entry is on the engine thread).
    let (depth, p, saved_lent) = unsafe {
        let root = &mut *root();
        match root.thread {
            None => root.thread = Some(me),
            Some(t) => assert!(t == me, "borg-rs: Borg entered from a second thread"),
        }
        if root.state.is_null() {
            root.state = Box::into_raw(Box::default());
        }
        root.depth += 1;
        let p = if root.depth == 1 { root.state } else { root.lent };
        (root.depth, p, core::mem::replace(&mut root.lent, core::ptr::null_mut()))
    };
    if depth > 1 {
        eprintln!("borg-rs: nested Borg entry (depth {depth})");
        assert!(!p.is_null(), "borg-rs: nested Borg entry from an engine call that does not lend the state");
    }
    // SAFETY: at depth 1 no Borg code is running, so no other reference
    // into the state exists. At depth > 1 `p` is the reference the running
    // Borg code lent to the engine call that led here (`lend`); that code
    // cannot use it until the call returns, which is after `f` returns.
    let r = f(unsafe { &mut *p });
    // SAFETY: as above.
    unsafe {
        let root = &mut *root();
        root.depth -= 1;
        root.lent = saved_lent;
    }
    r
}

/// Run an engine call that may enter the Borg again (see above) with the
/// caller's state lent to that entry.
fn lend<R>(st: &mut BorgState, f: impl FnOnce() -> R) -> R {
    let p: *mut BorgState = st;
    // SAFETY: engine thread only; see `enter`.
    let saved = unsafe {
        // Only the root state can be lent (a `BorgState` made elsewhere
        // would hand a nested entry an unrelated state, and its `access`
        // token would not bind the caller's object handles).
        assert!(core::ptr::eq(p, (*root()).state), "borg-rs: lending a state that is not the Borg's");
        core::mem::replace(&mut (*root()).lent, p)
    };
    let r = f();
    // SAFETY: as above.
    unsafe { (*root()).lent = saved };
    r
}

/// Run the selected PBorg command on the engine thread.
pub fn do_cmd_borg_key(cmd: u8) {
    enter(|st| crate::borg_commands::do_cmd_borg_key(st, cmd))
}

// ---------------------------------------------------------------------------
// Engine object handles (docs/SELF-REVIEW.md L4)
//
// A handle (`CarriedObject`, `StoreObject`, `GameObject`, `FloorObject`)
// is a raw pointer to an engine object plus a lifetime `'a`: the borrow of
// the state's `access` token it was made from (`inven_object(&st.access,
// i)`). Engine objects are freed or replaced only while the game runs,
// i.e. after the Borg returns a key, or inside an engine call that can run
// the game or the Borg again: exactly the calls that lend the state
// (`lend`, they take `&mut BorgState`). So:
//
// * a handle cannot be kept across a lending call: that call needs
//   `&mut st`, which conflicts with the shared borrow of `st.access` the
//   handle holds (a compile error, not a convention);
// * a handle cannot outlive the entry it was made in, nor be stored in
//   `BorgState` (which has no lifetime parameter): `st` itself is only
//   borrowed for the callback (`enter`);
// * the token must be the root state's own field: the constructors check
//   its address at run time (`check_access`), so a token of another
//   `BorgState` (or one moved out with `mem::swap`) panics instead of
//   making a handle that is not tied to the lent state.
//
// Handles stay `Copy` (copies share the lifetime). Mutating other fields
// of the state while a handle is alive is allowed (split borrows, e.g.
// `let BorgState { access, items, .. } = st;`).

/// The token that object handles borrow (`BorgState::access`).
#[derive(Default)]
pub struct Access {
    /// Not zero-sized, so its address identifies the root state's field.
    _addr: u8,
}

/// Panics unless `a` is the `access` field of the root state, inside an
/// entry.
fn check_access(a: &Access) {
    // SAFETY: engine thread only (see `enter`); plain reads of the root,
    // and the field address is computed without making a reference.
    let ok = unsafe {
        let root = &*root();
        root.depth > 0 && !root.state.is_null() && core::ptr::eq(a, core::ptr::addr_of!((*root.state).access))
    };
    assert!(ok, "borg-rs: object handle requested without the Borg state's access token");
}

/// The game's constants (`z_info`), set up by the engine before the Borg
/// can be started.
pub fn z_info() -> &'static headers::init_h::angband_constants {
    // SAFETY: z_info is allocated by init_angband() before any Borg code
    // runs (`enter` checks it) and is never freed while the game runs. It
    // is only written while the game data is parsed, so a `'static` shared
    // reference never overlaps a write.
    unsafe { &*headers::init_h::z_info }
}

use crate::headers::z_type_h::loc;

/// `square_in_bounds_fully(cave, loc(x, y))` on the current level.
pub fn square_in_bounds_fully(x: i32, y: i32) -> bool {
    // SAFETY: `cave` is the current level, valid while the game runs.
    unsafe { headers::cave_h::square_in_bounds_fully(headers::cave_h::cave, loc { x, y }) }
}

/// `distance(grid1, grid2)` (cave-view.c): the game's approximate
/// distance, `max(ay, ax) + min(ay, ax) / 2`. Computed here exactly as C
/// does; panics where C's `int` arithmetic would overflow (`grid2 - grid1`
/// or `abs` of `INT_MIN`, or the final sum), which C leaves undefined.
pub fn distance(grid1: loc, grid2: loc) -> i32 {
    let abs_diff = |a: i32, b: i32| {
        b.checked_sub(a).and_then(i32::checked_abs).expect("distance: coordinate difference overflows int")
    };
    let ay = abs_diff(grid1.y, grid2.y);
    let ax = abs_diff(grid1.x, grid2.x);
    let r = if ay > ax { ay.checked_add(ax >> 1) } else { ax.checked_add(ay >> 1) };
    r.expect("distance: result overflows int")
}

/// Panel geometry of the current terminal (`Term`), as read by
/// `borg_panel_hgt()` / `borg_panel_wid()`.
#[derive(Clone, Copy, Debug)]
pub struct TermGeometry {
    /// `Term == angband_term[0]`
    pub is_main: bool,
    pub wid: i32,
    pub hgt: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub row_top_map: i32,
    pub row_bottom_map: i32,
    pub col_map: i32,
    pub tile_width: i32,
    pub tile_height: i32,
}

/// Read the current terminal's geometry.
pub fn term_geometry() -> TermGeometry {
    use crate::headers::ui_term_h as t;
    // SAFETY: Term and the map/tile globals are set up by the frontend
    // before the Borg runs; we only read plain values.
    unsafe {
        let term = &*t::Term;
        let mode = term.sidebar_mode as usize;
        TermGeometry {
            is_main: t::Term == t::angband_term[0],
            wid: term.wid,
            hgt: term.hgt,
            offset_x: term.offset_x,
            offset_y: term.offset_y,
            row_top_map: t::row_top_map[mode],
            row_bottom_map: t::row_bottom_map[mode],
            col_map: t::col_map[mode],
            tile_width: i32::from(t::tile_width),
            tile_height: i32::from(t::tile_height),
        }
    }
}

// ---------------------------------------------------------------------------
// Terminal

use crate::headers::game_event_h::{game_event_handler, game_event_type};
use crate::headers::__stddef_wchar_t_h::wchar_t;
use core::ffi::c_char;
use std::ffi::CString;

/// An opaque handle to an engine terminal (to restore the active one).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TermHandle(*mut crate::headers::ui_term_h::term);

/// The active terminal (`Term`).
pub fn term_current() -> TermHandle {
    // SAFETY: reads a pointer-sized global.
    unsafe { TermHandle(crate::headers::ui_term_h::Term) }
}

/// `angband_term[j]`, if that window exists.
pub fn angband_term(j: usize) -> Option<TermHandle> {
    // SAFETY: reads a pointer from a fixed-size global array.
    let t = unsafe { crate::headers::ui_term_h::angband_term[j] };
    (!t.is_null()).then_some(TermHandle(t))
}

/// `window_flag[j]`.
pub fn window_flag(j: usize) -> u32 {
    // SAFETY: reads a fixed-size global array.
    unsafe { crate::headers::ui_term_h::window_flag[j] }
}

/// `Term_activate(t)`.
pub fn term_activate(t: TermHandle) {
    // SAFETY: t came from term_current()/angband_term(), a live term.
    unsafe {
        crate::headers::ui_term_h::Term_activate(t.0);
    }
}

/// `Term_get_size(&w, &h)`.
pub fn term_get_size() -> (i32, i32) {
    let (mut w, mut h) = (0, 0);
    // SAFETY: out-pointers to locals.
    unsafe {
        crate::headers::ui_term_h::Term_get_size(&mut w, &mut h);
    }
    (w, h)
}

/// `Term_locate(&x, &y)`: the cursor position.
pub fn term_locate() -> (i32, i32) {
    let (mut x, mut y) = (0, 0);
    // SAFETY: out-pointers to locals.
    unsafe {
        crate::headers::ui_term_h::Term_locate(&mut x, &mut y);
    }
    (x, y)
}

/// `Term_erase(x, y, n)`.
pub fn term_erase(x: i32, y: i32, n: i32) {
    // SAFETY: plain call on the active term; the engine checks the
    // position (`Term_gotoxy`) and clips `n` to the row.
    unsafe {
        crate::headers::ui_term_h::Term_erase(x, y, n);
    }
}

/// `Term_addstr(n, a, s)` with a byte string (no interior NUL).
pub fn term_addstr(n: i32, a: i32, s: &[u8]) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid NUL-terminated string for the call.
    unsafe {
        crate::headers::ui_term_h::Term_addstr(n, a, c.as_ptr());
    }
}

/// `Term_fresh()`.
pub fn term_fresh() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_fresh();
    }
}

/// The attribute and character on screen at (x, y) of the active term
/// (`Term->scr->a[y][x]`, `Term->scr->c[y][x]`).
/// Panics if (x, y) is off the term (C would read outside the screen).
pub fn screen_at(x: i32, y: i32) -> (i32, wchar_t) {
    // SAFETY: `Term` is the active term while the game runs; (x, y) is
    // inside it (checked below), and `scr` rows are allocated for its size.
    unsafe {
        let t = &*crate::headers::ui_term_h::Term;
        assert!((0..t.wid).contains(&x) && (0..t.hgt).contains(&y), "screen position off the term");
        let scr = &*t.scr;
        let a = *(*scr.a.offset(y as isize)).offset(x as isize);
        let c = *(*scr.c.offset(y as isize)).offset(x as isize);
        (a, c)
    }
}

// ---------------------------------------------------------------------------
// Text conversion (locale dependent, like the C code)

/// `wcstombs(dst, src, dst.len())`: convert the NUL-terminated wide
/// string `src` into `dst`. Returns the number of bytes written (not
/// counting the NUL), or `usize::MAX` on a conversion error.
pub fn wcstombs(dst: &mut [u8], src: &[wchar_t]) -> usize {
    assert!(src.contains(&0), "wide string must be NUL-terminated");
    // SAFETY: src is NUL-terminated; wcstombs writes at most dst.len().
    unsafe {
        crate::headers::stdlib_h::wcstombs(dst.as_mut_ptr() as *mut c_char, src.as_ptr(), dst.len())
    }
}

/// `text_mbstowcs(dst, src, n)`: the game's multibyte-to-wide conversion.
/// `src` must be NUL-terminated.
pub fn text_mbstowcs(dst: &mut [wchar_t], src: &[u8], n: i32) -> usize {
    assert!(src.contains(&0), "string must be NUL-terminated");
    assert!(n >= 0 && n as usize <= dst.len());
    // SAFETY: src is NUL-terminated; at most n wide chars are written.
    unsafe {
        crate::headers::z_util_h::text_mbstowcs(dst.as_mut_ptr(), src.as_ptr() as *const c_char, n)
    }
}

// ---------------------------------------------------------------------------
// Messages and events

/// `msg("%s", text)` logs the message and dispatches `EVENT_MESSAGE`.
/// Lends the state because the display handler can wait at a `-more-` prompt.
pub fn msg(st: &mut BorgState, text: &[u8]) {
    let c = CString::new(text).expect("no NUL in message");
    // SAFETY: format string and argument are valid C strings.
    lend(st, || unsafe { crate::headers::message_h::msg(c"%s".as_ptr(), c.as_ptr()) })
}

/// `message_add(text, type)`.
pub fn message_add(text: &[u8], kind: u16) {
    let c = CString::new(text).expect("no NUL in message");
    // SAFETY: c is valid for the call; message_add copies it.
    unsafe { crate::headers::message_h::message_add(c.as_ptr(), kind) }
}

/// `N_GAME_EVENTS` (game-event.h): the size of the engine's handler table,
/// which every event function indexes by the event type without a check.
const N_GAME_EVENTS: game_event_type = crate::headers::game_event_h::EVENT_END + 1;

/// Panics unless `kind` indexes the engine's handler table.
fn check_event(kind: game_event_type) {
    assert!(kind < N_GAME_EVENTS, "game event type {kind} out of range");
}

/// A game event handler (`game_event_handler`), as a safe function: the
/// engine calls it with an event type, the event data (or NULL) and the
/// NULL user pointer registered here.
pub type EventHandler =
    extern "C" fn(game_event_type, *mut crate::headers::game_event_h::game_event_data, *mut core::ffi::c_void);

/// `event_signal_message(type, t, NULL)` (runs event handlers: lends the
/// state).
pub fn event_signal_message_null(st: &mut BorgState, kind: game_event_type, t: i32) {
    check_event(kind);
    // SAFETY: NULL message text is allowed by the engine; the type indexes
    // the handler table (checked).
    lend(st, || unsafe { crate::headers::game_event_h::event_signal_message(kind, t, core::ptr::null()) })
}

/// `event_add_handler(type, fn, NULL)`.
pub fn event_add_handler(kind: game_event_type, f: EventHandler) {
    check_event(kind);
    let f: game_event_handler = f;
    // SAFETY: registers a safe function pointer (no precondition for the
    // engine to meet) with a NULL user pointer; the type indexes the
    // handler table (checked).
    unsafe { crate::headers::game_event_h::event_add_handler(kind, Some(f), core::ptr::null_mut()) }
}

/// `event_remove_handler(type, fn, NULL)`.
pub fn event_remove_handler(kind: game_event_type, f: EventHandler) {
    check_event(kind);
    let f: game_event_handler = f;
    // SAFETY: unregisters a function pointer (a no-op if it is not
    // registered); the type indexes the handler table (checked).
    unsafe {
        crate::headers::game_event_h::event_remove_handler(kind, Some(f), core::ptr::null_mut())
    }
}

// ---------------------------------------------------------------------------
// Player, input, RNG

use crate::headers::ui_event_h::{keypress, ui_event_type};

/// `*player`. Private: the engine writes the player all the time, so the
/// reference is only used for the field reads at hand inside one wrapper,
/// never across an engine call (the compiler does not check this; it is
/// confined to this file).
fn player_ref() -> &'static crate::headers::player_h::player {
    // SAFETY: `player` is allocated at startup and lives for the game
    // (`enter` checks it is set up before any Borg code runs).
    unsafe { &*crate::headers::player_h::player }
}

/// `player->is_dead`
pub fn player_is_dead() -> bool {
    player_ref().is_dead
}

/// `player->died_from` (bytes up to the NUL).
pub fn player_died_from() -> Vec<u8> {
    let d = &player_ref().died_from;
    d.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// `player->full_name` (bytes up to the NUL).
pub fn player_full_name() -> Vec<u8> {
    c_array_bytes(&player_ref().full_name)
}

/// `player_is_shapechanged(player)`.
pub fn player_is_shapechanged() -> bool {
    let p: *const crate::headers::player_h::player = player_ref();
    // SAFETY: p is the live player; the call only reads `p->shape`.
    unsafe { crate::headers::player_util_h::player_is_shapechanged(p) }
}

/// borg-reborn-rs (#551): the name of the player's shape
/// (`player->shape->name`): "normal", "fox", ...
pub fn player_shape_name() -> Vec<u8> {
    let p = player_ref();
    if p.shape.is_null() {
        return Vec::new();
    }
    // SAFETY: `shape` points into the game's shape list, which lives for
    // the game; its `name` is a NUL-terminated string set at parse time.
    unsafe {
        let shape = &*p.shape;
        if shape.name.is_null() {
            return Vec::new();
        }
        core::ffi::CStr::from_ptr(shape.name).to_bytes().to_vec()
    }
}

/// A copy of the game's `savefile` buffer (ui-game.c, `char savefile[1024]`).
pub fn savefile() -> [u8; 1024] {
    // SAFETY: plain copy of a char array global; engine thread.
    let s = unsafe { *core::ptr::addr_of!(crate::headers::ui_game_h::savefile) };
    s.map(|c| c as u8)
}

/// `memcpy(savefile, v, sizeof(savefile))`.
pub fn set_savefile(v: &[u8; 1024]) {
    // SAFETY: plain write of a char array global; engine thread.
    unsafe { *core::ptr::addr_of_mut!(crate::headers::ui_game_h::savefile) = v.map(|c| c as c_char) };
}

/// `path_build(savefile, sizeof(savefile), ANGBAND_DIR_ARCHIVE, leaf)`:
/// builds the path in place (bytes after its NUL are left as they were).
pub fn savefile_path_build_archive(leaf: &[u8]) {
    let leaf = CString::new(leaf).expect("no NUL in file name");
    // SAFETY: savefile has 1024 bytes and path_build writes at most that
    // many; ANGBAND_DIR_ARCHIVE is a C string set up at startup (or NULL,
    // which path_build accepts); leaf is a C string.
    unsafe {
        crate::headers::z_file_h::path_build(
            core::ptr::addr_of_mut!(crate::headers::ui_game_h::savefile) as *mut c_char,
            1024,
            crate::headers::init_h::ANGBAND_DIR_ARCHIVE,
            leaf.as_ptr(),
        );
    }
}

/// `player->upkeep->resting`
pub fn player_resting() -> i32 {
    // SAFETY: upkeep is allocated with the player.
    unsafe { (*player_ref().upkeep).resting }
}

/// `player->upkeep->arena_level`
pub fn player_arena_level() -> bool {
    // SAFETY: upkeep is allocated with the player.
    unsafe { (*player_ref().upkeep).arena_level }
}

/// `cmd_get_nrepeats()`
pub fn cmd_get_nrepeats() -> i32 {
    // SAFETY: plain call.
    unsafe { crate::headers::cmd_core_h::cmd_get_nrepeats() }
}

/// `Term_inkey(&ev, wait, take)`: returns the event type and its key.
pub fn term_inkey(wait: bool, take: bool) -> (ui_event_type, keypress) {
    // SAFETY: ui_event is a C union of plain-data structs that all start
    // with the type; Term_inkey zeroes it first, so reading the key
    // variant is always defined.
    unsafe {
        let mut ev: crate::headers::ui_event_h::ui_event = core::mem::zeroed();
        crate::headers::ui_term_h::Term_inkey(&mut ev, wait, take);
        (ev.type_0, ev.key)
    }
}

/// `flush(0, 0, 0)` (ui-input.c): discard pending input.
pub fn flush_input() {
    // SAFETY: the engine's flush ignores its arguments.
    unsafe { crate::headers::ui_input_h::flush(0, core::ptr::null_mut(), core::ptr::null_mut()) }
}

/// The game RNG's simple-mode state (`Rand_quick`, `Rand_value`).
pub fn rand_state() -> (bool, u32) {
    // SAFETY: plain globals.
    unsafe { (crate::headers::z_rand_h::Rand_quick, crate::headers::z_rand_h::Rand_value) }
}

/// Set `Rand_quick` and `Rand_value`.
pub fn set_rand_state(quick: bool, value: u32) {
    // SAFETY: plain globals, engine thread.
    unsafe {
        crate::headers::z_rand_h::Rand_quick = quick;
        crate::headers::z_rand_h::Rand_value = value;
    }
}

/// The `inkey_hack` callback type (a safe function: the engine has no
/// precondition to meet when it calls it).
pub type InkeyHack = extern "C" fn(core::ffi::c_int) -> keypress;

/// Set or clear `inkey_hack` (ui-input.c).
pub fn set_inkey_hack(f: Option<InkeyHack>) {
    let f: Option<unsafe extern "C" fn(core::ffi::c_int) -> keypress> = f.map(|f| f as _);
    // SAFETY: plain global, engine thread.
    unsafe { crate::headers::ui_input_h::inkey_hack = f }
}

// ---------------------------------------------------------------------------
// Game data lookups

/// Walk the activation list from `activations[1]` and return the index of
/// the first entry whose name equals `name` ignoring case (`my_stricmp`).
pub fn find_activation(name: &str) -> Option<i32> {
    let cname = CString::new(name).expect("no NUL in name");
    // SAFETY: `activations` is loaded at startup; the list is linked
    // through `next` and terminated by NULL; names are C strings.
    unsafe {
        let mut act = crate::headers::object_h::activations.add(1);
        while !act.is_null() {
            if crate::headers::z_util_h::my_stricmp((*act).name, cname.as_ptr()) == 0 {
                return Some((*act).index);
            }
            act = (*act).next;
        }
    }
    None
}

/// An object kind (`struct object_kind`).
pub type ObjectKind = crate::headers::object_h::object_kind;

// Engine tables (docs/SELF-REVIEW.md L5). `k_info`, `r_info`, `a_info`
// and `e_info` are written while the game runs (`aware`, `tried`,
// `everseen` and `ignore` of a kind, `everseen` of an ego -- `object_desc`
// itself sets them --, `cur_num` and `max_num` of a race, randarts at
// birth), so no reference into them is handed out: the accessors return
// a copy of one entry, read at the moment of the call (C reads through a
// pointer at the moment of each field access; the Borg makes no engine
// call that writes an entry between taking a copy and reading it, the
// same argument as for the old reference). `&'static` stays for data
// that nothing writes after the game data is loaded: `z_info`, `kb_info`
// (object bases), the race/class lists and the name strings.

/// `z_info->k_max`: the number of object kinds.
pub fn k_max() -> usize {
    usize::from(z_info().k_max)
}

/// `&k_info[kind]` (panics for `kind >= k_max`). No reference is made.
fn kind_ptr(kind: usize) -> *const ObjectKind {
    assert!(kind < k_max(), "object kind {kind} out of range");
    // SAFETY: plain read of the k_info pointer global (set when the game
    // data is loaded). k_info has k_max entries (index checked), so the
    // offset stays inside the allocation.
    unsafe { crate::headers::object_h::k_info.add(kind) }
}

/// A copy of `k_info[kind]` (panics for `kind >= k_max`).
#[inline]
pub fn kind(kind: usize) -> ObjectKind {
    let p = kind_ptr(kind);
    // SAFETY: p points at a live entry of k_info (see kind_ptr); copied at
    // once, no reference is kept.
    unsafe { *p }
}

/// `k_info[kidx].cost`: the base price of an object kind
/// (borg-reborn-rs #830: the price of a Remove Curse scroll).
pub fn kind_cost_of(kidx: usize) -> i32 {
    self::kind(kidx).cost
}

/// `k_info[kind].base->max_stack`: how many objects of this kind fit in
/// one stack (panics past `k_max` or for a kind without a base, where C
/// would read out of bounds or through NULL).
pub fn kind_max_stack(kind: usize) -> i32 {
    let base = self::kind(kind).base;
    assert!(!base.is_null(), "k_info[{}] has no base", kind);
    // SAFETY: a kind's base points into kb_info, which is allocated with
    // the game data before any Borg code runs and lives for the game
    // (checked non-NULL above).
    unsafe { (*base).max_stack }
}

/// An object base (`struct object_base`).
pub type ObjectBase = crate::headers::object_h::object_base;

/// `kb_info[0 .. TV_MAX]`, the object bases (indexed by tval).
pub fn kb_info() -> &'static [ObjectBase] {
    let n = crate::headers::obj_properties_h::TV_MAX as usize;
    // SAFETY: kb_info is allocated with TV_MAX entries (obj-init.c) when
    // the game data is loaded, before any Borg code runs, and lives for the
    // game. Nothing writes it after loading (no engine code assigns to an
    // object base outside the parser), so a shared `'static` slice never
    // overlaps a write.
    unsafe { std::slice::from_raw_parts(crate::headers::object_h::kb_info, n) }
}

/// `tval_find_idx(name)`: the tval with this name, or -1.
pub fn tval_find_idx(name: &str) -> i32 {
    let c = CString::new(name).expect("no NUL in name");
    // SAFETY: c is a valid C string for the call.
    unsafe { crate::headers::obj_tval_h::tval_find_idx(c.as_ptr()) }
}

/// `tval_find_name(tval)`: the tval's name ("unknown" if there is none).
pub fn tval_find_name(tval: i32) -> &'static [u8] {
    // SAFETY: the result points into the static tval name table (or is a
    // string literal), never NULL.
    unsafe {
        std::ffi::CStr::from_ptr(crate::headers::obj_tval_h::tval_find_name(tval)).to_bytes()
    }
}

/// `lookup_sval(tval, name)`: the sval of the kind with this name, or -1.
pub fn lookup_sval(tval: i32, name: &str) -> i32 {
    lookup_sval_bytes(tval, name.as_bytes())
}

/// `lookup_sval(tval, name)` for a name that may not be UTF-8 (borg.txt
/// bytes).
pub fn lookup_sval_bytes(tval: i32, name: &[u8]) -> i32 {
    let c = CString::new(name).expect("no NUL in name");
    // SAFETY: c is a valid C string; lookup_sval only reads it and k_info.
    unsafe { crate::headers::obj_util_h::lookup_sval(tval, c.as_ptr()) }
}

/// A monster race (`struct monster_race`).
pub type MonsterRace = crate::headers::monster_h::monster_race;

/// `z_info->r_max`: the number of monster races.
pub fn r_max() -> usize {
    usize::from(z_info().r_max)
}

/// A copy of `r_info[r_idx]` (panics for `r_idx >= r_max`; see "Engine
/// tables": `cur_num`/`max_num` change while the game runs).
#[inline]
pub fn race(r_idx: usize) -> MonsterRace {
    assert!(r_idx < r_max(), "monster race {r_idx} out of range");
    // SAFETY: r_info is allocated with z_info->r_max entries when the game
    // data is loaded, before any Borg code runs, and lives for the game
    // (index checked); copied at once, no reference is kept.
    unsafe { *crate::headers::monster_h::r_info.add(r_idx) }
}

/// `r_info[r_idx].name` (bytes up to the NUL).
pub fn race_name(r_idx: usize) -> &'static [u8] {
    race_name_cstr(r_idx).to_bytes()
}

/// `r_info[r_idx].name` as a C string.
pub fn race_name_cstr(r_idx: usize) -> &'static CStr {
    let name = race(r_idx).name;
    assert!(!name.is_null(), "race {r_idx} has no name");
    // SAFETY: a race's name is a C string allocated when the game data is
    // loaded and kept for the game; checked non-null.
    unsafe { CStr::from_ptr(name) }
}

/// `r_info[r_idx].plural` (bytes up to the NUL), `None` for NULL.
pub fn race_plural(r_idx: usize) -> Option<&'static [u8]> {
    let p = race(r_idx).plural;
    // SAFETY: a non-NULL plural is a C string allocated when the game data
    // is loaded and kept for the game.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p).to_bytes() })
}

/// `r_info[r_idx].base->name` (bytes up to the NUL).
pub fn race_base_name(r_idx: usize) -> &'static [u8] {
    let base = race(r_idx).base;
    assert!(!base.is_null(), "race {r_idx} has no base");
    // SAFETY: a race's base points into rb_info, loaded with the game data
    // and kept for the game (checked non-null); its name is checked too.
    unsafe {
        let name = (*base).name;
        assert!(!name.is_null(), "race {r_idx} base has no name");
        CStr::from_ptr(name).to_bytes()
    }
}

/// `k_info[kidx].name` (bytes up to the NUL).
pub fn kind_name(kidx: usize) -> &'static [u8] {
    let name = self::kind(kidx).name;
    assert!(!name.is_null(), "kind {kidx} has no name");
    // SAFETY: a kind's name is a C string allocated when the game data is
    // loaded and kept for the game; checked non-null.
    unsafe { CStr::from_ptr(name).to_bytes() }
}

/// The fields of a game monster (`struct monster`) the Borg observes.
#[derive(Clone, Copy, Debug)]
pub struct MonsterView {
    pub midx: i32,
    pub grid: loc,
    /// Length of the visible health bar. An unknown bar has no stars.
    pub health_stars: Option<u8>,
    #[cfg(feature = "test-stair-handoff")]
    pub(crate) historical_health: Option<(i16, i16)>,
    pub m_timed: [i16; crate::headers::list_mon_timed_h::MON_TMD_MAX as usize],
    pub mspeed: u8,
    /// `race->ridx`, `None` for a NULL race (an unused slot).
    pub ridx: Option<u32>,
    /// `attr`: the colour the monster is drawn in
    pub attr: u8,
    /// `mimicked_obj != NULL`: the monster mimics an object
    pub mimics: bool,
}

/// Copy the fields of a monster.
///
/// SAFETY (caller): `m` points at a `struct monster` of the current level.
unsafe fn monster_view(m: *const crate::headers::monster_h::monster) -> MonsterView {
    let health_stars = if headers::mon_lore_h::monster_is_visible(m)
        && player_timed(headers::list_player_timed_h::TMD_IMAGE) == 0
    {
        health_bar_stars((*m).hp, (*m).maxhp)
    } else {
        None
    };
    let m = &*m;
    MonsterView {
        midx: m.midx,
        grid: m.grid,
        health_stars,
        #[cfg(feature = "test-stair-handoff")]
        historical_health: historical_monster_health_enabled().then_some((m.hp, m.maxhp)),
        m_timed: m.m_timed,
        mspeed: m.mspeed,
        ridx: (!m.race.is_null()).then(|| (*m.race).ridx),
        attr: m.attr,
        mimics: !m.mimicked_obj.is_null(),
    }
}

#[cfg(feature = "test-stair-handoff")]
fn historical_monster_health_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("BORG_TEST_HISTORICAL_MONSTER_HEALTH").as_deref() == Ok("1"))
}

/// Match the star count in ui-display.c:prt_health_aux.
pub(crate) fn health_bar_stars(hp: i16, max_hp: i16) -> Option<u8> {
    if hp < 0 || max_hp <= 0 {
        return None;
    }
    let percent = 100 * i32::from(hp) / i32::from(max_hp);
    Some((percent.min(90) / 10 + 1) as u8)
}

/// The life rating and regeneration trait shown in monster recall.
#[derive(Clone, Copy, Default)]
pub(crate) struct MonsterHealthLore {
    pub life_rating: Option<i32>,
    pub regenerates_quickly: bool,
}

pub(crate) fn monster_health_lore(r_idx: usize) -> MonsterHealthLore {
    assert!(r_idx < r_max(), "monster race {r_idx} out of range");
    // SAFETY: init_angband allocated both tables, and get_lore only indexes
    // that race's current lore. No pointer or reference leaves engine.rs.
    unsafe {
        let race = &*headers::monster_h::r_info.add(r_idx);
        let lore = &*headers::mon_lore_h::get_lore(race);
        let regenerate = headers::list_mon_race_flags_h::RF_REGENERATE as i32;
        MonsterHealthLore {
            life_rating: lore.armour_known.then(|| race.avg_hp).filter(|&rating| rating > 0),
            regenerates_quickly: flag_has(&lore.flags, regenerate)
                && flag_has(&race.flags, regenerate),
        }
    }
}

/// `square_monster(cave, loc(x, y))`, `None` for no monster (or a grid
/// out of bounds: `square_monster` checks it itself, with or without
/// NDEBUG).
pub fn square_monster(x: i32, y: i32) -> Option<MonsterView> {
    // SAFETY: `cave` is the current level; square_monster returns NULL for
    // a grid out of bounds (its own check), else NULL or a live monster of
    // the level, whose race (if any) points into r_info.
    unsafe {
        let m = crate::headers::cave_h::square_monster(crate::headers::cave_h::cave, loc { x, y });
        (!m.is_null()).then(|| monster_view(m))
    }
}

/// `cave->monsters[m_idx]` (any slot, live or not).
pub fn cave_monster(m_idx: i32) -> MonsterView {
    // SAFETY: cave_monster_ptr checks the index into the current level.
    unsafe { monster_view(cave_monster_ptr(m_idx)) }
}

fn cave_monster_ptr(m_idx: i32) -> *const headers::monster_h::monster {
    let max = i32::from(z_info().level_monster_max);
    assert!((0..max).contains(&m_idx), "monster index {m_idx} out of range");
    // SAFETY: `cave->monsters` has z_info->level_monster_max entries
    // (cave_new zeroes them); the index is checked; a slot's race is NULL
    // or a pointer into r_info.
    unsafe {
        let c = &*crate::headers::cave_h::cave;
        c.monsters.add(m_idx as usize)
    }
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn test_monster_hp(m_idx: i32) -> i16 {
    // SAFETY: cave_monster_ptr checks the index into the current level.
    unsafe { (*cave_monster_ptr(m_idx)).hp }
}

/// `rf_has(r_info[r_idx].flags, flag)`.
pub fn race_flag_has(r_idx: usize, flag: u32) -> bool {
    // The flag is checked against the RF_SIZE-byte array by `flag_has`
    // (as the `int` C gets: a value past `i32::MAX` is negative and
    // panics).
    flag_has(&race(r_idx).flags, flag as i32)
}

// ---------------------------------------------------------------------------
// Player class magic (books and spells)

use core::ffi::CStr;

fn class_magic_ref() -> &'static crate::headers::player_h::class_magic {
    // SAFETY: `player->class` points into the class list loaded at startup
    // (it is set at birth and lives for the game).
    unsafe { &(*player_ref().class).magic }
}

/// `player->class->cidx`, or `None` while `player` or `player->class` is
/// not set
pub fn class_cidx_if_set() -> Option<u32> {
    // SAFETY: `player` and `player->class` are only read when non-null; the
    // class list lives for the game.
    unsafe {
        let p = crate::headers::player_h::player;
        if p.is_null() || (*p).class.is_null() {
            return None;
        }
        Some((*(*p).class).cidx)
    }
}

/// `player->class->cidx`
pub fn class_cidx() -> u32 {
    // SAFETY: as in class_magic_ref().
    unsafe { (*player_ref().class).cidx }
}

/// `player->class->magic.num_books`
pub fn class_num_books() -> i32 {
    class_magic_ref().num_books
}

/// `player->class->magic.total_spells`
pub fn class_total_spells() -> i32 {
    class_magic_ref().total_spells
}

/// The plain data of a `struct class_book`.
#[derive(Clone, Copy, Debug)]
pub struct ClassBook {
    pub tval: i32,
    pub sval: i32,
    pub dungeon: bool,
    pub num_spells: i32,
}

fn class_book_ref(book: i32) -> &'static crate::headers::player_h::class_book {
    let m = class_magic_ref();
    assert!(book >= 0 && book < m.num_books, "class book index out of range");
    // SAFETY: `books` has `num_books` entries (checked above).
    unsafe { &*m.books.add(book as usize) }
}

/// `player->class->magic.books[book]` (0 <= book < num_books).
pub fn class_book(book: i32) -> ClassBook {
    let b = class_book_ref(book);
    ClassBook { tval: b.tval, sval: b.sval, dungeon: b.dungeon, num_spells: b.num_spells }
}

/// The plain data of a `struct class_spell`.
#[derive(Clone, Copy, Debug)]
pub struct ClassSpell {
    /// `name` (bytes up to the NUL)
    pub name: &'static [u8],
    pub sidx: i32,
    pub bidx: i32,
    pub slevel: i32,
    pub smana: i32,
    pub sfail: i32,
}

fn class_spell_data(s: &'static crate::headers::player_h::class_spell) -> ClassSpell {
    // SAFETY: spell names are C strings loaded from class.txt that live
    // for the game.
    let name = unsafe { CStr::from_ptr(s.name).to_bytes() };
    ClassSpell {
        name,
        sidx: s.sidx,
        bidx: s.bidx,
        slevel: s.slevel,
        smana: s.smana,
        sfail: s.sfail,
    }
}

fn class_book_spell_ref(book: i32, n: i32) -> &'static crate::headers::player_h::class_spell {
    let b = class_book_ref(book);
    assert!(n >= 0 && n < b.num_spells, "book spell index out of range");
    // SAFETY: `spells` has `num_spells` entries (checked above).
    unsafe { &*b.spells.add(n as usize) }
}

/// `player->class->magic.books[book].spells[n]`.
pub fn class_book_spell(book: i32, n: i32) -> ClassSpell {
    class_spell_data(class_book_spell_ref(book, n))
}

/// `player->class->magic.books[book].spells[n].realm->stat`.
pub fn class_book_spell_realm_stat(book: i32, n: i32) -> i32 {
    let s = class_book_spell_ref(book, n);
    assert!(!s.realm.is_null(), "class spell without a realm");
    // SAFETY: realm points into the static realm list (checked non-NULL).
    unsafe { (*s.realm).stat }
}

fn spell_by_index_ref(index: i32) -> &'static crate::headers::player_h::class_spell {
    // SAFETY: spell_by_index only reads the player's class data and
    // returns NULL or a pointer into it.
    let p = unsafe {
        crate::headers::player_spell_h::spell_by_index(crate::headers::player_h::player, index)
    };
    assert!(!p.is_null(), "spell_by_index: no such spell");
    // SAFETY: non-NULL pointer into the class data, which lives for the game.
    unsafe { &*p }
}

/// `spell_by_index(player, index)` (panics where C would get NULL).
pub fn spell_by_index(index: i32) -> ClassSpell {
    class_spell_data(spell_by_index_ref(index))
}

/// The effect indices of `spell_by_index(player, index)->effect`, in list
/// order (following `next` until NULL).
pub fn spell_effect_indices(index: i32) -> Vec<u16> {
    let s = spell_by_index_ref(index);
    let mut out = Vec::new();
    let mut eff = s.effect;
    while !eff.is_null() {
        // SAFETY: effects form a NULL-terminated list loaded at startup.
        unsafe {
            out.push((*eff).index);
            eff = (*eff).next;
        }
    }
    out
}

/// `spell_okay_to_cast(player, index)` (0 <= index < total_spells; C reads
/// `p->spell_flags[index]` without a check).
pub fn spell_okay_to_cast(index: i32) -> bool {
    assert!(index >= 0 && index < class_total_spells(), "spell index out of range");
    // SAFETY: reads `player->spell_flags[index]`; spell_flags is allocated
    // with total_spells entries at birth (index checked above).
    unsafe {
        crate::headers::player_spell_h::spell_okay_to_cast(crate::headers::player_h::player, index)
    }
}

/// `player->spell_flags[sidx]`.
pub fn player_spell_flags(sidx: i32) -> u8 {
    assert!(sidx >= 0 && sidx < class_total_spells(), "spell index out of range");
    // SAFETY: spell_flags is allocated with total_spells entries at birth.
    unsafe { *player_ref().spell_flags.add(sidx as usize) }
}

/// `player_has(player, flag)`: a player flag in `player->state.pflags`.
pub fn player_has(flag: u32) -> bool {
    // A copy of the PF_SIZE-byte array; `flag_has` checks the flag.
    let f = player_ref().state.pflags;
    flag_has(&f, flag as i32)
}

/// `no_light(player)`: the player's grid is not lit.
pub fn no_light() -> bool {
    // SAFETY: reads the player and the current level.
    unsafe { crate::headers::cave_h::no_light(crate::headers::player_h::player) }
}

/// `all_letters_nohjkl[i]` (ui-menu.c): the menu letters without h/j/k/l
/// (49 bytes with the NUL; panics past it, where C would read out of bounds).
pub fn all_letters_nohjkl(i: i32) -> u8 {
    // SAFETY: a constant array defined in ui-menu.c, declared with its C
    // length (`[c_char; 49]`); nothing writes it.
    unsafe { crate::headers::ui_menu_h::all_letters_nohjkl[i as usize] as u8 }
}

/// `all_letters[i]` (ui-menu.c): the menu letters a-z, A-Z (53 bytes with
/// the NUL; panics past it, where C would read out of bounds).
/// C mirror; the respawn birth menu now uses `all_letters_nohjkl` (0123).
#[allow(dead_code)]
pub fn all_letters(i: usize) -> u8 {
    // SAFETY: a constant array defined in ui-menu.c, declared with its C
    // length (`[c_char; 53]`); nothing writes it.
    unsafe { crate::headers::ui_menu_h::all_letters[i] as u8 }
}

/// `randint0(m)` (z-rand.h): `(int32_t) Rand_div(m)` from the game RNG
/// (the Borg's own RNG while it thinks, see `borg::generate_keypress`).
/// Panics for `m > 0x10000000`, where `Rand_div` divides by zero (its
/// `assert` is compiled out).
pub fn randint0(m: u32) -> i32 {
    assert!(m <= 0x1000_0000, "randint0({m}): Rand_div would divide by zero");
    // SAFETY: plain call (m in Rand_div's domain, checked); the RNG state
    // is engine-thread global.
    unsafe { crate::headers::z_rand_h::Rand_div(m) as i32 }
}

/// borg-reborn-rs (#1061): `player->race->ridx`, or `None` while `player`
/// or `player->race` is not set (as `class_cidx_if_set`).
pub fn race_ridx_if_set() -> Option<u32> {
    // SAFETY: `player` and `player->race` are only read when non-null; the
    // race list lives for the game.
    unsafe {
        let p = crate::headers::player_h::player;
        if p.is_null() || (*p).race.is_null() {
            return None;
        }
        Some((*(*p).race).ridx)
    }
}

/// `player->race->ridx`
pub fn race_ridx() -> u32 {
    // SAFETY: `player->race` points into the race list loaded at startup
    // (set at birth, lives for the game).
    unsafe { (*player_ref().race).ridx }
}

/// `player->noscore`
pub fn player_noscore() -> u16 {
    player_ref().noscore
}

/// `player->noscore = v`
pub fn set_player_noscore(v: u16) {
    // SAFETY: `player` is allocated at startup; plain field store on the
    // engine thread, no reference to it is held across the call.
    unsafe { (*crate::headers::player_h::player).noscore = v }
}

/// `do_cmd_wiz_cure_all(NULL)` (cmd-wizard.c): heal the player fully
/// (shows messages: lends the state).
pub fn do_cmd_wiz_cure_all(st: &mut BorgState) {
    // SAFETY: the command argument is unused by this wizard command (the
    // C Borg passes NULL); it only changes the player on the engine thread.
    lend(st, || unsafe { crate::headers::cmds_h::do_cmd_wiz_cure_all(core::ptr::null_mut()) })
}

/// `option_set(name, val)` (option.c): returns whether the option exists.
pub fn option_set(name: &CStr, val: bool) -> bool {
    // SAFETY: option_set only reads the NUL-terminated name.
    unsafe { crate::headers::option_h::option_set(name.as_ptr(), i32::from(val)) }
}

// ---------------------------------------------------------------------------
// Player class

fn player_class_ref() -> &'static crate::headers::player_h::player_class {
    // SAFETY: the player's class is set at birth, before the Borg runs,
    // and points into the static class list.
    unsafe { &*player_ref().class }
}

/// The `cidx` of the first class in the `classes` list whose name equals
/// `name` ignoring case (`my_stricmp`), or -1.
pub fn find_class(name: &[u8]) -> i32 {
    let cname = CString::new(name).expect("no NUL in name");
    // SAFETY: `classes` is loaded at startup, linked through `next` and
    // terminated by NULL; names are C strings.
    unsafe {
        let mut c = crate::headers::player_h::classes;
        while !c.is_null() {
            if crate::headers::z_util_h::my_stricmp((*c).name, cname.as_ptr()) == 0 {
                return (*c).cidx as i32;
            }
            c = (*c).next;
        }
    }
    -1
}

/// `player->class->magic.spell_weight`
pub fn class_spell_weight() -> i32 {
    player_class_ref().magic.spell_weight
}

/// `player->class->magic.books[book].dungeon`
pub fn class_book_dungeon(book: i32) -> bool {
    // Panics on a book the class does not have (C does not check; callers
    // only pass books the Borg holds, `borg.amt_book[book] != 0`).
    class_book_ref(book).dungeon
}

/// `spell_chance(spell_index)`: the player's fail rate for a spell.
pub fn spell_chance(spell_index: i32) -> i16 {
    // SAFETY: plain call; the engine checks the index itself.
    unsafe { crate::headers::player_spell_h::spell_chance(spell_index) }
}

// ---------------------------------------------------------------------------
// Flags, player flags and race resistances

/// `FLAG_END` (z-bitflag.h): no flag.
pub const FLAG_END: i32 = 0;
/// `FLAG_START` (z-bitflag.h): the first flag.
pub const FLAG_START: i32 = 1;

/// The precondition of C's `flag_has(flags, size, flag)` with
/// `size = size_bytes`: `flag` is `FLAG_END` (C returns false before it
/// reads anything) or a flag whose byte `FLAG_OFFSET(flag)` is below the
/// size. C only `assert`s the upper bound, and the engine is built with
/// `-DNDEBUG`; a negative flag gives a huge `size_t` offset. Panics
/// otherwise (C would read outside the array).
fn check_flag_has(size_bytes: usize, flag: i32) {
    assert!(
        flag == FLAG_END || (flag >= FLAG_START && ((flag - FLAG_START) as usize) / 8 < size_bytes),
        "flag {flag} out of range for a {size_bytes}-byte flag set"
    );
}

/// `flag_has(flags, size, flag)` (z-bitflag.c) on a whole flag array; the
/// function behind `of_has`, `kf_has`, `rf_has` and friends. `FLAG_END`
/// (0) gives false, as in C; a flag outside the array panics (see
/// `check_flag_has`). A transcription of the C function (no FFI call, so
/// it is testable without the engine): for a checked flag it reads the
/// same byte and bit (`FLAG_OFFSET`, `FLAG_BINARY`).
pub fn flag_has(flags: &[u8], flag: i32) -> bool {
    check_flag_has(flags.len(), flag);
    if flag == FLAG_END {
        return false;
    }
    let f = (flag - FLAG_START) as usize;
    flags[f / 8] & (1 << (f % 8)) != 0
}

/// `OF_SIZE`: bytes in an object flag set.
pub const OF_SIZE: usize = 5;

/// `player_flags(player, f)`: the player's race and class object flags.
pub fn player_flags() -> [u8; OF_SIZE] {
    let mut f = [0u8; OF_SIZE];
    // SAFETY: `player` lives for the game; player_flags writes exactly
    // OF_SIZE bytes into f (a copy of the race's flags, then unions).
    unsafe {
        crate::headers::player_h::player_flags(crate::headers::player_h::player, f.as_mut_ptr())
    };
    f
}

/// `player->race->el_info[elem].res_level`.
pub fn player_race_res_level(elem: u32) -> i16 {
    // SAFETY: the race is set at birth and points into the race table,
    // which lives for the game.
    let race = unsafe { &*player_ref().race };
    race.el_info[elem as usize].res_level
}

/// `obj_kind_can_browse(&k_info[kind])`: the player's class can browse
/// books of this kind.
pub fn obj_kind_can_browse(kind: usize) -> bool {
    let k = kind_ptr(kind);
    // SAFETY: k points into k_info (index checked by kind_ptr); the callee only
    // reads the kind and the player's class.
    unsafe { crate::headers::obj_util_h::obj_kind_can_browse(k) }
}

// ---------------------------------------------------------------------------
// Writable files, paths and the clock (borg-log.c)

/// How `file_open()` opens a file for writing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WriteMode {
    /// `MODE_WRITE`: create or truncate.
    Write,
    /// `MODE_APPEND`: create or append.
    Append,
}

/// An engine file opened for writing by `file_open()` (`ang_file *`). Not
/// `Copy`: `close()` consumes it. Dropping it without closing leaks it.
pub struct OpenFile(*mut crate::headers::z_file_h::ang_file);

/// `file_open(path, mode, FTYPE_TEXT)`; `None` where C gets NULL.
pub fn file_open(path: &[u8], mode: WriteMode) -> Option<OpenFile> {
    use crate::headers::z_file_h as z;
    let c = CString::new(path).expect("no NUL in path");
    let m = match mode {
        WriteMode::Write => z::MODE_WRITE,
        WriteMode::Append => z::MODE_APPEND,
    };
    // SAFETY: c is a valid C string for the call; the result is NULL or a
    // file the engine allocated.
    let f = unsafe { z::file_open(c.as_ptr(), m, z::FTYPE_TEXT) };
    (!f.is_null()).then_some(OpenFile(f))
}

impl OpenFile {
    /// `file_put(f, s)` (no NUL in `s`).
    pub fn put(&mut self, s: &[u8]) -> bool {
        let c = CString::new(s).expect("no NUL in file text");
        // SAFETY: self.0 is open (only close() ends it, by value); c is a
        // valid C string.
        unsafe { crate::headers::z_file_h::file_put(self.0, c.as_ptr()) }
    }

    /// `file_close(f)`.
    pub fn close(self) -> bool {
        // SAFETY: self.0 is open and is not used again (self is consumed).
        unsafe { crate::headers::z_file_h::file_close(self.0) }
    }
}

/// `path_build(buf, len, ANGBAND_DIR_ARCHIVE, leaf)`: the path (bytes up
/// to the NUL) as built in a buffer of `len` bytes.
pub fn path_build_archive(len: usize, leaf: &[u8]) -> Vec<u8> {
    // SAFETY: plain read of a pointer global set up at startup.
    path_build_in(unsafe { crate::headers::init_h::ANGBAND_DIR_ARCHIVE }, len, leaf)
}

/// `path_build(buf, len, ANGBAND_DIR_USER, leaf)`: the path (bytes up to
/// the NUL) as built in a buffer of `len` bytes.
pub fn path_build_user(len: usize, leaf: &[u8]) -> Vec<u8> {
    // SAFETY: plain read of a pointer global set up at startup.
    path_build_in(unsafe { crate::headers::init_h::ANGBAND_DIR_USER }, len, leaf)
}

/// `path_build(buf, len, dir, leaf)` for one of the `ANGBAND_DIR_*` globals.
fn path_build_in(dir: *mut c_char, len: usize, leaf: &[u8]) -> Vec<u8> {
    assert!(len >= 1);
    let leaf = CString::new(leaf).expect("no NUL in file name");
    let mut buf = vec![0u8; len];
    // SAFETY: buf has len bytes; dir is an `ANGBAND_DIR_*` C string set up
    // at startup (or NULL, which path_build accepts); leaf is a C string.
    unsafe {
        crate::headers::z_file_h::path_build(buf.as_mut_ptr() as *mut c_char, len, dir, leaf.as_ptr());
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(len);
    buf.truncate(n);
    buf
}

/// `time(NULL)`.
#[cfg(not(windows))]
pub fn time_now() -> i64 {
    // SAFETY: time() accepts a NULL out-pointer.
    unsafe { crate::headers::time_h::time(core::ptr::null_mut()) }
}

/// borg-reborn-rs (#823): Windows' C runtime has no `time` symbol (its
/// header inlines `_time64`); the libc crate links that.
#[cfg(windows)]
pub fn time_now() -> i64 {
    // SAFETY: time() accepts a NULL out-pointer.
    unsafe { libc::time(core::ptr::null_mut()) }
}

/// `strftime(buf, max, fmt, localtime(&t))`: the bytes written (empty
/// where strftime returns 0).
#[cfg(not(windows))]
pub fn strftime_local(t: i64, max: usize, fmt: &CStr) -> Vec<u8> {
    let mut buf = vec![0u8; max];
    // SAFETY: localtime reads t and returns its static struct (or NULL,
    // checked); strftime writes at most max bytes into buf.
    let n = unsafe {
        let tm = crate::headers::time_h::localtime(&t);
        assert!(!tm.is_null(), "localtime failed");
        crate::headers::time_h::strftime(buf.as_mut_ptr() as *mut c_char, max, fmt.as_ptr(), tm)
    };
    buf.truncate(n);
    buf
}

/// borg-reborn-rs (#823): as above with Windows' `localtime_s` and its own
/// `struct tm` (no `tm_gmtoff`), through the libc crate.
#[cfg(windows)]
pub fn strftime_local(t: i64, max: usize, fmt: &CStr) -> Vec<u8> {
    // Windows' struct tm, not the Linux one headers/time_h.rs declares.
    #[allow(clashing_extern_declarations)]
    extern "C" {
        fn strftime(s: *mut c_char, max: usize, fmt: *const c_char, tm: *const libc::tm) -> usize;
    }
    let mut buf = vec![0u8; max];
    // SAFETY: localtime_s fills tm from t (checked); strftime writes at
    // most max bytes into buf.
    let n = unsafe {
        let mut tm: libc::tm = core::mem::zeroed();
        assert!(libc::localtime_s(&mut tm, &t) == 0, "localtime failed");
        strftime(buf.as_mut_ptr() as *mut c_char, max, fmt.as_ptr(), &tm)
    };
    buf.truncate(n);
    buf
}

/// `quit_fmt("%s", text)`: end the game with a message. Never returns.
pub fn quit(text: &[u8]) -> ! {
    let c = CString::new(text).expect("no NUL in message");
    // SAFETY: format string and argument are valid C strings.
    unsafe { crate::headers::z_form_h::quit_fmt(c"%s".as_ptr(), c.as_ptr()) }
    unreachable!("quit() returned")
}

/// `get_string(prompt, buf, len)`: let the player edit the NUL-terminated
/// text in `buf` (at most `len` bytes, NUL included). False on escape.
/// Waits for keys (lends the state).
pub fn get_string(st: &mut BorgState, prompt: &CStr, buf: &mut [u8], len: usize) -> bool {
    assert!(len >= 1 && len <= buf.len() && buf.contains(&0));
    // SAFETY: buf is NUL-terminated and has at least len bytes; get_string
    // writes at most len bytes.
    lend(st, || unsafe {
        crate::headers::game_input_h::get_string(
            prompt.as_ptr(),
            buf.as_mut_ptr() as *mut c_char,
            len,
        )
    })
}

// ---------------------------------------------------------------------------
// Player summary, timed effects, objects (borg-log.c)

/// The bytes of a C string from the game data ("" for NULL, as `strnfmt`
/// prints it).
fn c_bytes(p: *const c_char) -> &'static [u8] {
    if p.is_null() {
        return b"";
    }
    // SAFETY: non-NULL C strings passed here are game data (names) that
    // live for the game.
    unsafe { CStr::from_ptr(p).to_bytes() }
}

/// The bytes of a C char array up to its NUL.
fn c_array_bytes(a: &[c_char]) -> Vec<u8> {
    a.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// The player fields that the death log and map dump print.
#[derive(Clone, Debug)]
pub struct PlayerSummary {
    /// `player->full_name`
    pub full_name: Vec<u8>,
    /// `player->race->name` (NULL reads as "", as in `strnfmt`)
    pub race_name: &'static [u8],
    /// `player->class->name`
    pub class_name: &'static [u8],
    pub lev: i16,
    pub max_lev: i16,
    pub max_exp: i32,
    pub max_depth: i16,
    pub au: i32,
    pub depth: i16,
    /// `player->died_from`
    pub died_from: Vec<u8>,
    pub word_recall: i16,
}

/// #759: computed attack rates from the player's own state, already in
/// the permitted player_state read category (docs/ENGINE-READS.md). Blows
/// are hundredths and shots tenths (player-attack.c:991,1087).
pub fn player_attack_rates() -> (i32, i32) {
    let p = player_ref();
    (p.state.num_blows, p.state.num_shots)
}

/// #759 review: own computed blessed-weapon hit bonus, as in
/// player-attack.c:chance_of_melee_hit_base:89-95 (574b618c).
pub fn player_blessed_weapon_bonus() -> i32 {
    if player_ref().state.bless_wield { 2 } else { 0 }
}

/// #759/#758: own displayed speed, including current haste/slow effects.
pub fn player_combat_speed() -> i32 {
    player_ref().state.speed
}

/// The effective CON index used for poison recovery (game-world.c, decrease_timeouts).
/// The engine's stat calculation includes equipment, curses and shape changes.
pub(crate) fn player_con_index() -> i32 {
    use crate::headers::list_stats_h::STAT_CON;
    player_ref().state.stat_ind[STAT_CON as usize]
}

/// borg-reborn-rs (#1028): the player's energy (`player->energy`), spent
/// `move_energy` an action and refilled by `turn_energy` each game turn
/// (game-world.c:1092).
pub fn player_energy() -> i32 {
    i32::from(player_ref().energy)
}

/// Read the player's summary fields.
pub fn player_summary() -> PlayerSummary {
    let p = player_ref();
    // SAFETY: race and class point into the static race/class lists (set
    // at birth, live for the game).
    let (race, class) = unsafe { ((*p.race).name, (*p.class).name) };
    PlayerSummary {
        full_name: c_array_bytes(&p.full_name),
        race_name: c_bytes(race),
        class_name: c_bytes(class),
        lev: p.lev,
        max_lev: p.max_lev,
        max_exp: p.max_exp,
        max_depth: p.max_depth,
        au: p.au,
        depth: p.depth,
        died_from: c_array_bytes(&p.died_from),
        word_recall: p.word_recall,
    }
}

/// `player->timed[idx]` (idx < TMD_MAX).
pub fn player_timed(idx: u32) -> i16 {
    assert!(idx < crate::headers::player_timed_h::TMD_MAX, "timed index out of range");
    // SAFETY: timed is allocated with TMD_MAX entries with the player.
    unsafe { *player_ref().timed.add(idx as usize) }
}

#[cfg(feature = "test-combat-heal")]
pub(crate) fn set_test_poison(duration: i16) {
    // SAFETY: the live test player owns a TMD_MAX-element timer array.
    unsafe { *player_ref().timed.add(crate::headers::list_player_timed_h::TMD_POISONED as usize) = duration; }
}

/// `player_of_has(player, flag)`: an object flag on the player.
pub fn player_of_has(flag: u32) -> bool {
    // C: `of_has(p->state.flags, flag)`, i.e. `flag_has` on OF_SIZE bytes.
    check_flag_has(player_ref().state.flags.len(), flag as i32);
    // SAFETY: reads the player's state only; the flag is FLAG_END or inside
    // the OF_SIZE-byte array (checked above).
    unsafe {
        crate::headers::player_util_h::player_of_has(crate::headers::player_h::player, flag as i32)
    }
}

/// The game turn (`turn`).
pub fn game_turn() -> i32 {
    // SAFETY: plain global, engine thread.
    unsafe { crate::headers::game_world_h::turn }
}

/// `object_desc(buf, 80, obj, mode, player)` (bytes up to the NUL).
fn object_desc80(obj: *const crate::headers::object_h::object, mode: u32) -> Vec<u8> {
    let mut buf = [0u8; 80];
    // SAFETY: obj is NULL or a live object of the player or a store
    // (callers); object_desc writes at most 80 bytes, NUL included.
    unsafe {
        crate::headers::obj_desc_h::object_desc(
            buf.as_mut_ptr() as *mut c_char,
            buf.len(),
            obj,
            mode,
            crate::headers::player_h::player,
        );
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf[..n].to_vec()
}

/// How many pack slots remain after the engine accounts for the quiver.
pub(crate) fn pack_slots_free() -> i32 {
    extern "C" {
        fn pack_slots_used(player: *const crate::headers::player_h::player) -> i32;
    }
    // SAFETY: the active player and gear are initialized before the Borg runs.
    i32::from(z_info().pack_size) - unsafe { pack_slots_used(crate::headers::player_h::player) }
}

/// `player->body.count`: the number of equipment slots.
pub fn body_count() -> u16 {
    player_ref().body.count
}

/// `object_desc()` of `player->body.slots[i].obj` (NULL: "(nothing)").
pub fn equip_desc(i: usize, mode: u32) -> Vec<u8> {
    let body = &player_ref().body;
    assert!(i < usize::from(body.count), "equipment slot out of range");
    // SAFETY: slots has body.count entries (checked).
    let obj = unsafe { (*body.slots.add(i)).obj };
    object_desc80(obj, mode)
}

/// `object_desc()` of `player->upkeep->quiver[i]` (i < quiver_size).
pub fn quiver_desc(i: usize, mode: u32) -> Vec<u8> {
    assert!(i < usize::from(z_info().quiver_size), "quiver slot out of range");
    // SAFETY: the quiver is allocated with z_info->quiver_size entries
    // with the player's upkeep.
    let obj = unsafe { *(*player_ref().upkeep).quiver.add(i) };
    object_desc80(obj, mode)
}

/// `store_stock_list(&stores[store], list, z_info->store_inven_max)`, then
/// `object_desc()` of each list entry, in order.
pub fn store_stock_descs(store: usize, mode: u32) -> Vec<Vec<u8>> {
    let n = usize::from(z_info().store_inven_max);
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    let mut list: Vec<*mut crate::headers::object_h::object> = vec![core::ptr::null_mut(); n];
    // SAFETY: stores has store_max entries (checked); list has room for
    // the n entries store_stock_list fills.
    unsafe {
        crate::headers::store_h::store_stock_list(
            crate::headers::store_h::stores.add(store),
            list.as_mut_ptr(),
            n as i32,
        );
    }
    list.iter().map(|&o| object_desc80(o, mode)).collect()
}

// ---------------------------------------------------------------------------
// Store stock (borg-store.c)

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NormalStock {
    Unlisted,
    Intermittent,
    Staple,
}

/// borg-reborn-rs (#1241): the public shop catalogue, independent of rolled stock.
/// Engine store.c: parse_always(), parse_normal(), and store_maint().
pub(crate) fn normal_store_stock(access: &Access, kind: u32) -> NormalStock {
    use crate::headers::list_terrain_h::{FEAT_HOME, FEAT_STORE_BLACK};
    use crate::headers::object_h::object_kind;
    use crate::headers::store_h::stores;

    check_access(access);
    let mut stock = NormalStock::Unlisted;
    // SAFETY: store initialization populates store_max entries and each
    // populated catalogue owns its parsed number of non-null kind pointers.
    unsafe {
        for store in core::slice::from_raw_parts(stores, usize::from(z_info().store_max)) {
            if store.feat == FEAT_HOME as i32 || store.feat == FEAT_STORE_BLACK as i32 {
                continue;
            }
            let has_kind = |table: *const *mut object_kind, count: usize| {
                count > 0 && core::slice::from_raw_parts(table, count)
                    .iter().any(|&entry| (*entry).kidx == kind)
            };
            if has_kind(store.always_table, store.always_num) {
                return NormalStock::Staple;
            }
            if has_kind(store.normal_table, store.normal_num) {
                stock = NormalStock::Intermittent;
            }
        }
    }
    stock
}

/// An object in a store's stock (an entry of `store_stock_list`). Bound
/// to the borrow of the state's `access` token (see "Engine object
/// handles"): the stock only changes while the game runs.
#[derive(Clone, Copy)]
pub struct StoreObject<'a>(*const crate::headers::object_h::object, PhantomData<&'a Access>);

/// `store_stock_list(&stores[store], list, z_info->store_inven_max)`: the
/// entries before the first NULL, in order.
pub fn store_stock(access: &Access, store: usize) -> Vec<StoreObject<'_>> {
    check_access(access);
    let n = usize::from(z_info().store_inven_max);
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    let mut list: Vec<*mut crate::headers::object_h::object> = vec![core::ptr::null_mut(); n];
    // SAFETY: stores has store_max entries (checked); list has room for
    // the n entries store_stock_list fills.
    unsafe {
        crate::headers::store_h::store_stock_list(
            crate::headers::store_h::stores.add(store),
            list.as_mut_ptr(),
            n as i32,
        );
    }
    list.iter().take_while(|o| !o.is_null()).map(|&o| StoreObject(o, PhantomData)).collect()
}

/// Re-review of #1583 at 3d8be19b (P2): the stock slots `store` has free
/// (store.c:841: `stock_num < stock_size` takes a new stack).
pub fn store_free_slots(access: &Access, store: usize) -> i32 {
    check_access(access);
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    // SAFETY: stores has store_max entries (checked); the fields are plain data.
    unsafe {
        let shop = crate::headers::store_h::stores.add(store);
        i32::from((*shop).stock_size) - i32::from((*shop).stock_num)
    }
}

fn native_sale_quote(obj: *const crate::headers::object_h::object, shop: usize, quantity: i32) -> i32 {
    assert!(shop < usize::from(z_info().store_max));
    assert!(quantity >= 1);
    // SAFETY: callers hold a live object handle and validated quantity; the
    // public store offer includes native owner caps and Black Market rules.
    unsafe { crate::headers::store_h::store_sale_quote(crate::headers::store_h::stores.add(shop), obj, quantity) }
}

fn with_object_quantity<T>(
    source: *const crate::headers::object_h::object,
    quantity: i32,
    read: impl FnOnce(*const crate::headers::object_h::object) -> T,
) -> Option<T> {
    use crate::headers::object_h::object;
    extern "C" {
        fn object_copy_amt(dest: *mut object, src: *const object, amount: i32);
        fn object_wipe(obj: *mut object);
    }
    // borg-reborn-rs (#1354): a quantity the native stack does not hold
    // (the Borg's model of the stack can be stale) is no answer, not an
    // abort: release builds have panic=abort, so the assert ended the game.
    if !quantity_in_stack(quantity, object_number(source)) {
        return None;
    }
    // SAFETY: callers hold a live object handle. The native copy owns its
    // allocated fields, which are released after the read-only query.
    unsafe {
        let mut split = std::mem::MaybeUninit::<object>::zeroed();
        object_copy_amt(split.as_mut_ptr(), source, quantity);
        let result = read(split.as_ptr());
        object_wipe(split.as_mut_ptr());
        Some(result)
    }
}

/// `obj->number` of a live object handle.
fn object_number(source: *const crate::headers::object_h::object) -> i32 {
    // SAFETY: callers hold a live object handle; reading number cannot re-enter.
    unsafe { i32::from((*source).number) }
}

/// borg-reborn-rs (#1354): `quantity` copies can be split from a stack of `number`.
fn quantity_in_stack(quantity: i32, number: i32) -> bool {
    quantity > 0 && quantity <= number
}

impl<'a> StoreObject<'a> {
    /// Review of #1602 at a8e8a52d (P2): `quark_str(obj->note)`, the stack's
    /// inscription, as bytes ("" without one). The Borg's store descriptions
    /// (ODESC_STORE) leave it out. The slice lives as long as the handle's
    /// `access` borrow (#1483).
    pub(crate) fn note(self) -> &'a [u8] {
        // SAFETY: the handle borrows a live stock object; quark_str returns a
        // NUL-terminated string owned by the quark table.
        unsafe {
            let q = (*self.0).note;
            if q == 0 { b"" } else { c_bytes(crate::headers::z_quark_h::quark_str(q)) }
        }
    }
}

impl StoreObject<'_> {
    /// #1448: the capacity of the receiving shop for `quantity` copies of this
    /// (Home) stack, as the sale command would split it (store_check_num).
    pub fn store_accepts_quantity(self, shop: usize, quantity: i32) -> bool {
        use crate::headers::{object_h::object, store_h::{store, stores}};
        extern "C" {
            fn store_check_num(shop: *mut store, obj: *const object) -> bool;
        }
        assert!(shop < usize::from(z_info().store_max));
        with_object_quantity(self.0, quantity, |split| {
            // SAFETY: the temporary split and store are live for this query.
            unsafe { store_check_num(stores.add(shop), split) }
        })
        .unwrap_or(false)
    }


    /// Quote the same split stack the purchase prompt will confirm.
    pub fn purchase_quote_quantity(self, shop: usize, quantity: i32) -> i32 {
        assert!(shop < usize::from(z_info().store_max));
        with_object_quantity(self.0, quantity, |split| {
            // SAFETY: the temporary split and store are live for this query.
            unsafe { crate::headers::store_h::price_item(crate::headers::store_h::stores.add(shop), split, false, quantity) }
        })
        // #1354: copies the store does not hold cost more than any purse.
        .unwrap_or(i32::MAX)
    }

    /// The native shop quote for one copy, as displayed to the player.
    /// This is not the historical Borg's optimistic price approximation.
    pub fn purchase_quote(self, store: usize) -> i32 {
        self.check_value_qty(1);
        assert!(store < usize::from(z_info().store_max), "store index out of range");
        // SAFETY: the handle borrows a live stock object; stores has the
        // checked number of entries. price_item reads the object/player
        // and returns the same public quote the store UI uses; no callbacks.
        unsafe { crate::headers::store_h::price_item(crate::headers::store_h::stores.add(store), self.0, false, 1) }
    }

    /// Native capacity for this offered stack; no inventory mutation.
    pub fn carry_capacity(self) -> i32 {
        // SAFETY: both player and borrowed object are live; query is read-only.
        unsafe { crate::headers::obj_gear_h::inven_carry_num(crate::headers::player_h::player, self.0) }
    }

    pub fn quiver_stack_room(self) -> i32 {
        // SAFETY: live object/player; counts native compatible quiver room only.
        unsafe { crate::headers::obj_gear_h::inven_quiver_stack_room(crate::headers::player_h::player, self.0) }
    }

    pub fn merge_capacity(self) -> i32 {
        // SAFETY: live object/player; native helper only counts existing room.
        unsafe { crate::headers::obj_gear_h::inven_merge_num(crate::headers::player_h::player, self.0) }
    }

    pub fn sale_quote(self, shop: usize, quantity: i32) -> i32 {
        // borg-reborn-rs (#1354): copies the store does not hold fetch
        // nothing (callers read > 0 as worth it), instead of an abort.
        if !quantity_in_stack(quantity, object_number(self.0)) {
            return 0;
        }
        native_sale_quote(self.0, shop, quantity)
    }

    /// `object_desc(buf, 120, obj, mode, player)` (bytes up to the NUL).
    pub fn desc120(self, mode: u32) -> Vec<u8> {
        let mut buf = [0u8; 120];
        // SAFETY: self is a live store object (see the type); object_desc
        // writes at most 120 bytes, NUL included.
        unsafe {
            crate::headers::obj_desc_h::object_desc(
                buf.as_mut_ptr() as *mut c_char,
                buf.len(),
                self.0,
                mode,
                crate::headers::player_h::player,
            );
        }
        let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        buf[..n].to_vec()
    }

    /// `tval_can_have_charges(obj)`
    pub fn can_have_charges(self) -> bool {
        // SAFETY: self is a live store object; the call only reads it.
        unsafe { crate::headers::obj_tval_h::tval_can_have_charges(self.0) }
    }

    /// C computes `value * qty`, `pval * qty` and divides by
    /// `obj->number` in plain `int` (obj-power.c): panics outside the domain
    /// where that is defined for any item value. The Borg only prices one
    /// item (`qty` 1) of a ware, which always has `number >= 1`.
    fn check_value_qty(self, qty: i32) {
        assert!((0..=1).contains(&qty), "object value of {qty} items: C's value * qty may overflow");
        // SAFETY: self is a live store object (lifetime-bound handle); a
        // plain field read.
        let number = unsafe { (*self.0).number };
        assert!(number > 0, "object value of an empty stack: C divides by obj->number");
    }

    /// `object_value_real(obj, qty)`; `qty` 0 or 1 (see `check_value_qty`).
    pub fn value_real(self, qty: i32) -> i32 {
        self.check_value_qty(qty);
        // SAFETY: self is a live store object; the call only reads it; qty
        // and number are in the domain checked above.
        unsafe { crate::headers::obj_power_h::object_value_real(self.0, qty) }
    }

    /// `object_value(obj, qty)`; `qty` 0 or 1 (see `check_value_qty`).
    pub fn value(self, qty: i32) -> i32 {
        self.check_value_qty(qty);
        // SAFETY: self is a live store object; the call only reads it; qty
        // and number are in the domain checked above.
        unsafe { crate::headers::obj_power_h::object_value(self.0, qty) }
    }
}

/// `stores[store].owner->max_cost`
pub fn store_owner_max_cost(store: usize) -> i32 {
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    // SAFETY: stores has store_max entries (checked), each with an owner
    // set when the stores are created.
    unsafe {
        let owner = (*crate::headers::store_h::stores.add(store)).owner;
        assert!(!owner.is_null(), "store without owner");
        (*owner).max_cost
    }
}

/// `f_info[feat].shopnum`
pub fn feat_shopnum(feat: usize) -> u8 {
    assert!(feat < crate::headers::cave_h::FEAT_MAX as usize, "feature out of range");
    // SAFETY: f_info is allocated with FEAT_MAX entries when the game data
    // is loaded (index checked).
    unsafe { (*crate::headers::cave_h::f_info.add(feat)).shopnum }
}

/// `z_info->store_max`: the number of stores.
pub fn store_max() -> u16 {
    z_info().store_max
}

/// `f_info[stores[store].feat].name` (bytes up to the NUL).
pub fn store_feat_name(store: usize) -> Vec<u8> {
    assert!(store < usize::from(z_info().store_max), "store index out of range");
    // SAFETY: stores has store_max entries (checked); each store's feature
    // is a valid f_info index whose name is a NUL-terminated string set
    // when the game data is loaded.
    unsafe {
        let feat = (*crate::headers::store_h::stores.add(store)).feat;
        assert!(
            (0..crate::headers::cave_h::FEAT_MAX as i32).contains(&feat),
            "feature out of range"
        );
        let name = (*crate::headers::cave_h::f_info.add(feat as usize)).name;
        assert!(!name.is_null(), "feature without a name");
        std::ffi::CStr::from_ptr(name).to_bytes().to_vec()
    }
}

/// `square_shopnum(cave, player->grid)`: the store at the player's grid,
/// or -1.
pub fn player_square_shopnum() -> i32 {
    // SAFETY: `cave` is the current level and the player's grid is inside
    // it; the call only reads the square.
    unsafe { crate::headers::cave_h::square_shopnum(headers::cave_h::cave, player_ref().grid) }
}

/// `player->opts.opt[opt]` (the `OPT(player, ...)` macro).
pub fn player_opt(opt: u32) -> bool {
    // borg-reborn-rs (#328): upstream 42cd156ac has the standard store UI.
    // Never index the donor-only option into the receiving player_options.
    if opt == crate::headers::list_options_h::OPT_store_buy_direct { return false; }
    player_ref().opts.opt[opt as usize]
}

// ---------------------------------------------------------------------------
// Map and messages (borg-log.c)

/// `square_monster(cave, loc(x, y))->midx`, or `None` for no monster.
pub fn square_monster_midx(x: i32, y: i32) -> Option<i32> {
    // SAFETY: `cave` is the current level; square_monster checks the
    // bounds itself (NULL outside); the result is NULL or a live monster.
    unsafe {
        let m = crate::headers::cave_h::square_monster(crate::headers::cave_h::cave, loc { x, y });
        (!m.is_null()).then(|| (*m).midx)
    }
}

/// `f_info[feat].d_char`.
pub fn feat_d_char(feat: usize) -> wchar_t {
    assert!(feat < crate::headers::cave_h::FEAT_MAX as usize, "feature index out of range");
    // SAFETY: f_info is allocated with FEAT_MAX entries when the game data
    // is loaded and lives for the game (index checked).
    unsafe { (*crate::headers::cave_h::f_info.add(feat)).d_char }
}

/// `messages_num()`
pub fn messages_num() -> u16 {
    // SAFETY: plain call.
    unsafe { crate::headers::message_h::messages_num() }
}

/// `message_str(age)` (bytes up to the NUL; "" for no such message).
pub fn message_str(age: u16) -> Vec<u8> {
    // SAFETY: message_str returns a string owned by the message list (or
    // a literal); it is copied out at once.
    unsafe { c_bytes(crate::headers::message_h::message_str(age)).to_vec() }
}

// ---------------------------------------------------------------------------
// More terminal output (borg-log.c)

/// `Term_putstr(x, y, n, a, s)` (no NUL in `s`).
pub fn term_putstr(x: i32, y: i32, n: i32, a: i32, s: &[u8]) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid C string for the call.
    unsafe {
        crate::headers::ui_term_h::Term_putstr(x, y, n, a, c.as_ptr());
    }
}

/// `Term_putch(x, y, a, c)`.
pub fn term_putch(x: i32, y: i32, a: i32, c: wchar_t) {
    // SAFETY: plain call on the active term; the engine checks the
    // position (`Term_gotoxy`).
    unsafe {
        crate::headers::ui_term_h::Term_putch(x, y, a, c);
    }
}

/// `Term_clear()`.
pub fn term_clear() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_clear();
    }
}

/// `prt(s, row, col)` (no NUL in `s`).
pub fn prt(s: &[u8], row: i32, col: i32) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid C string for the call.
    unsafe { crate::headers::ui_output_h::prt(c.as_ptr(), row, col) }
}

// ---------------------------------------------------------------------------
// Carried objects (borg-inventory.c)

/// A game object the player carries (pack, equipment or quiver) that has
/// a kind. Opaque: the pointer stays on the FFI side (`engine`). Bound to
/// the borrow of the state's `access` token (see "Engine object handles").
#[derive(Clone, Copy)]
pub struct CarriedObject<'a>(*const crate::headers::object_h::object, PhantomData<&'a Access>);

impl<'a> CarriedObject<'a> {
    /// `quark_str(obj->note)`, the whole inscription, as bytes ("" without
    /// one). obj-util.c:check_for_inscrip searches this string; the Borg's
    /// `item_note` is cut to the 80-byte description (review of #1482).
    /// The slice lives as long as the handle's `access` borrow (#1483):
    /// z-quark.c:quarks_free frees every quark when a game ends.
    pub(crate) fn note(self) -> &'a [u8] {
        // SAFETY: the carried object is live while the `access` borrow
        // lasts; a non-zero quark is a valid index into the quark table,
        // whose strings are never written or freed during a game.
        unsafe {
            let q = (*self.0).note;
            if q == 0 { b"" } else { c_bytes(crate::headers::z_quark_h::quark_str(q)) }
        }
    }
}

impl CarriedObject<'_> {
    /// The individual ignore flag set by "This item only".
    pub(crate) fn marked_ignored(self) -> bool {
        use crate::headers::object_h::OBJ_NOTICE_IGNORE;
        // SAFETY: the carried object is live. Its known copy may be absent.
        unsafe {
            let known = (*self.0).known;
            !known.is_null() && (*known).notice & OBJ_NOTICE_IGNORE as u8 != 0
        }
    }

    /// #1573 (third review of #1578): whether `quantity` copies of this stack,
    /// split as the deposit command would, merge into the Home stack `home`, as
    /// store.c:store_check_num asks for the Home (847: `object_mergeable` in
    /// `OSTACK_PACK` mode, obj-pile.c:512).
    pub fn merges_into(self, home: StoreObject<'_>, quantity: i32) -> bool {
        use crate::headers::object_h::object;
        extern "C" {
            fn object_mergeable(obj1: *const object, obj2: *const object, mode: u32) -> bool;
        }
        const OSTACK_PACK: u32 = 0x02; // obj-pile.h:32
        with_object_quantity(self.0, quantity, |split| {
            // SAFETY: the Home stack and the temporary split are live for this query.
            unsafe { object_mergeable(home.0, split, OSTACK_PACK) }
        })
        .unwrap_or(false)
    }

    /// Re-review of #1583 at 3d8be19b (P2): whether `quantity` copies of this
    /// stack, split as the sale command would, merge into the shop stack `stock`,
    /// as store.c:store_check_num asks for a shop (854: `object_mergeable` in
    /// `OSTACK_STORE` mode).
    pub fn merges_into_shop(self, stock: StoreObject<'_>, quantity: i32) -> bool {
        use crate::headers::object_h::object;
        extern "C" {
            fn object_mergeable(obj1: *const object, obj2: *const object, mode: u32) -> bool;
        }
        const OSTACK_STORE: u32 = 0x01; // obj-pile.h:31
        with_object_quantity(self.0, quantity, |split| {
            // SAFETY: the shop stack and the temporary split are live for this query.
            unsafe { object_mergeable(stock.0, split, OSTACK_STORE) }
        })
        .unwrap_or(false)
    }

    /// Check the store's capacity for the same quantity the command would split.
    pub fn store_accepts_quantity(self, shop: usize, quantity: i32) -> bool {
        use crate::headers::{object_h::object, store_h::{store, stores}};
        extern "C" {
            fn store_check_num(shop: *mut store, obj: *const object) -> bool;
        }
        assert!(shop < usize::from(z_info().store_max));
        with_object_quantity(self.0, quantity, |split| {
            // SAFETY: the temporary split and store are live for this query.
            unsafe { store_check_num(stores.add(shop), split) }
        })
        // #1354: copies the Borg does not carry are not accepted.
        .unwrap_or(false)
    }

    /// The game's worthless-item check, including the no-selling rune exception.
    pub fn shops_refuse_as_worthless(self) -> bool {
        extern "C" {
            fn tval_has_variable_power(obj: *const object) -> bool;
        }
        // SAFETY: the carried handle supplies a live, nonempty pack object.
        let value = unsafe { crate::headers::obj_power_h::object_value(self.0, 1) };
        if value > 0 {
            return false;
        }
        let no_selling = player_opt(crate::headers::list_options_h::OPT_birth_no_selling);
        // SAFETY: the engine function only reads the carried object.
        let unknown_variable_power = no_selling && unsafe { tval_has_variable_power(self.0) }
            && !GameObject::from(self).runes_known();
        !unknown_variable_power
    }

    pub fn sale_quote(self, shop: usize, quantity: i32) -> i32 {
        // borg-reborn-rs (#1354): copies the Borg does not carry fetch nothing
        // (every caller reads > 0 as a sale worth making), instead of an abort.
        if !quantity_in_stack(quantity, object_number(self.0)) {
            return 0;
        }
        native_sale_quote(self.0, shop, quantity)
    }


    /// `obj && obj->kind`
    /// (`access` is checked by the caller, before it reads the slot.)
    fn with_kind<'a>(_access: &'a Access, obj: *const crate::headers::object_h::object) -> Option<CarriedObject<'a>> {
        if obj.is_null() {
            return None;
        }
        // SAFETY: a non-NULL slot of the player's pack, body or quiver
        // points at a live object.
        let kind = unsafe { (*obj).kind };
        (!kind.is_null()).then_some(CarriedObject(obj, PhantomData))
    }
}

/// `player->upkeep->inven[i]` (i < pack_size), if it is an object with a
/// kind.
pub fn inven_object(access: &Access, i: usize) -> Option<CarriedObject<'_>> {
    check_access(access);
    assert!(i < usize::from(z_info().pack_size), "pack slot out of range");
    // SAFETY: inven is allocated with pack_size + 1 entries with the
    // player's upkeep (index checked).
    CarriedObject::with_kind(access, unsafe { *(*player_ref().upkeep).inven.add(i) })
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn carry_test_potion(st: &mut BorgState, sval: i32) {
    use crate::headers::list_tvals_h::TV_POTION;
    use crate::headers::object_h::{object, object_kind};
    use crate::headers::player_h::player;
    use crate::headers::z_rand_h::{aspect, MINIMISE};

    extern "C" {
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_set_base_known(p: *mut player, obj: *mut object);
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
    }

    // SAFETY: the native fixture runs on the engine thread in town after
    // birth. The kind comes from the live table and the engine owns both
    // allocations after inven_carry. Lend state for any inventory events.
    lend(st, || unsafe {
        let kind = lookup_kind(TV_POTION as i32, sval);
        assert!(!kind.is_null() && !(*kind).aware, "fixture potion must be unknown");
        let obj = object_new();
        object_prep(obj, kind, 0, MINIMISE);
        (*obj).known = object_new();
        object_set_base_known(player, obj);
        inven_carry(player, obj, false, false);
    });
}

/// borg-reborn-rs (#1361): the recorded level 27 Dwarf Priest's weapons on
/// a dungeon level, in a constructed kit (the recorded save is not public).
/// The gear is replaced by a Wooden Torch, Soft Leather Armour of fire
/// resistance, a Sling and Iron Shots, rations, a prayer book loaded to
/// slow the STR 10 Priest, and a Shovel of Earthquakes (1d2) (+18,+11)
/// <+4 STR, +1 TUNNEL> in the pack; with `weapon`, 'Narthanc' is wielded,
/// as on the recorded save. The shovel's STR lifts the slowness, so the
/// full power trial prefers it, while the ranked plan's equipment power
/// prefers the dagger. All runes are known, as for a character of that
/// level.
#[cfg(feature = "test-stair-handoff")]
pub(crate) fn setup_test_digger_kit(st: &mut BorgState, weapon: bool) {
    use crate::headers::list_tvals_h::{TV_BOW, TV_DIGGING, TV_FOOD, TV_LIGHT, TV_PRAYER_BOOK, TV_SHOT, TV_SOFT_ARMOR};
    use crate::headers::object_h::{artifact, ego_item, object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::z_rand_h::{aspect, MINIMISE};
    use crate::headers::list_object_modifiers_h::OBJ_MOD_TUNNEL;
    use crate::headers::list_stats_h::OBJ_MOD_STR;

    extern "C" {
        static player_exp: [i32; 50];
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn lookup_artifact_name(name: *const c_char) -> *const artifact;
        fn lookup_ego_item(name: *const c_char, tval: i32, sval: i32) -> *mut ego_item;
        fn make_fake_artifact(obj: *mut object, art: *const artifact) -> bool;
        fn ego_apply_magic(obj: *mut object, level: i32);
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_copy(dest: *mut object, src: *const object);
        fn object_free(obj: *mut object);
        fn object_flavor_aware(p: *mut player, obj: *mut object);
        fn gear_object_for_use(p: *mut player, obj: *mut object, qty: i32, message: bool, none_left: *mut bool) -> *mut object;
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
        fn inven_wield(obj: *mut object, slot: i32);
        fn wield_slot(obj: *const object) -> i32;
        fn player_learn_all_runes(p: *mut player);
        fn update_stuff(p: *mut player);
        fn weight_remaining(p: *mut player) -> i32;
    }

    // SAFETY: test-only setup on the engine thread, on the first dungeon
    // think. The kinds, the artifact and the ego come from the live tables;
    // the engine owns the objects once they enter the gear.
    lend(st, || unsafe {
        while !(*player).gear.is_null() {
            let first = (*player).gear;
            let detached = gear_object_for_use(player, first, i32::from((*first).number), false, &mut false);
            object_free((*detached).known);
            object_free(detached);
        }
        (*player).lev = 27;
        (*player).max_lev = 27;
        (*player).exp = player_exp[25] * i32::from((*player).expfact) / 100;
        (*player).max_exp = (*player).exp;
        // Inside weapon_value's max depth 25-40 tunnelling band (#1320).
        (*player).max_depth = 27;
        (*player).stat_cur = [10, 10, 18, 14, 17];
        (*player).stat_max = (*player).stat_cur;
        player_learn_all_runes(player);

        let know = |obj: *mut object| {
            let known = object_new();
            object_copy(known, obj);
            (*obj).known = known;
            (*known).notice |= OBJ_NOTICE_ASSESSED as u8;
            (*obj).notice |= OBJ_NOTICE_ASSESSED as u8;
            object_flavor_aware(player, obj);
            obj
        };
        let plain = |tval: u32, name: &CStr, qty: u8| {
            let kind = lookup_kind(tval as i32, lookup_sval(tval as i32, name.to_str().unwrap()));
            assert!(!kind.is_null(), "unknown fixture item {name:?}");
            let obj = object_new();
            object_prep(obj, kind, 0, MINIMISE);
            (*obj).number = qty;
            if tval == TV_LIGHT { (*obj).timeout = 4500; }
            know(obj)
        };
        let wear = |obj: *mut object| {
            inven_carry(player, obj, false, false);
            inven_wield(obj, wield_slot(obj));
        };
        wear(plain(TV_LIGHT, c"Wooden Torch", 1));
        let armour = plain(TV_SOFT_ARMOR, c"Soft Leather Armour", 1);
        // Fire resistance from the armour, so Narthanc's is not needed.
        let fire = crate::headers::list_elements_h::ELEM_FIRE as usize;
        (*armour).el_info[fire].res_level = 1;
        (*(*armour).known).el_info[fire].res_level = 1;
        wear(armour);
        inven_carry(player, plain(TV_FOOD, c"Ration of Food", 5), false, false);
        // A launcher, so Narthanc's Fire Bolt is not the only ranged attack
        // (borg_ranged::wear_coverage would veto the shovel).
        wear(plain(TV_BOW, c"Sling", 1));
        inven_carry(player, plain(TV_SHOT, c"Iron Shot", 30), false, false);

        // ego_item.txt: of Earthquakes is IMPACT, STR[d4], TUNNEL[d6] and
        // ACID_3; the recorded one is (+18,+11) <+4, +1>.
        let sval = lookup_sval(TV_DIGGING as i32, "Shovel");
        let shovel = object_new();
        object_prep(shovel, lookup_kind(TV_DIGGING as i32, sval), 27, MINIMISE);
        (*shovel).ego = lookup_ego_item(c"of Earthquakes".as_ptr(), TV_DIGGING as i32, sval);
        assert!(!(*shovel).ego.is_null());
        ego_apply_magic(shovel, 27);
        (*shovel).to_h = 18;
        (*shovel).to_d = 11;
        (*shovel).modifiers[OBJ_MOD_STR as usize] = 4;
        (*shovel).modifiers[OBJ_MOD_TUNNEL as usize] = 1;
        inven_carry(player, know(shovel), false, false);

        if weapon {
            let art = lookup_artifact_name(c"Narthanc".as_ptr());
            assert!(!art.is_null());
            let dagger = object_new();
            assert!(make_fake_artifact(dagger, art));
            wear(know(dagger));
        }
        update_stuff(player);
        // player-calcs.c:2224-2226 slows a player carrying more than half
        // the limit, 100 * adj_str_wgt[STR], by one per tenth of it;
        // weight_remaining is 60 * adj_str_wgt less the load less one.
        // The carried prayer book brings the load to 75% of the limit.
        let total = (*(*player).upkeep).total_weight;
        let adj = (weight_remaining(player) + total + 1) / 60;
        let book = plain(TV_PRAYER_BOOK, c"[Novice's Handbook]", 1);
        (*book).weight = (75 * adj - total) as i16;
        (*(*book).known).weight = (*book).weight;
        inven_carry(player, book, false, false);
        (*(*player).upkeep).update |= 1; // PU_BONUS (player-calcs.h:36).
        update_stuff(player);
    });
}

/// borg-reborn-rs (#1505): the recorded High-Elf Paladin's weapons on a
/// dungeon level, in a constructed kit (the recorded save is in
/// borg-cemetery). The gear is replaced by a Wooden Torch, Soft Leather
/// Armour of fire resistance, a Sling and Iron Shots and rations (as in
/// `setup_test_digger_kit`, so that no ranged coverage is lost), STR 18/10,
/// and two weapons:
/// - `upgrade` false: 'Narthanc' wielded and a War Hammer (3d3) (+2,+5)
///   <+1 STR> in the pack, one rune of it unknown (a `{??}` item, which the
///   ranked plan leaves to the routine trial). A prayer book is loaded to
///   0.6 of the carry limit with 'Narthanc' wielded plus half a pound: one
///   point of speed lost, the speed threshold the hammer's STR keeps clear
///   (adj_str_wgt of 18/10 is 22, of 18/20 is 24).
/// - `upgrade` true: a plain Dagger wielded and 'Narthanc' in the pack, a
///   light load: a genuine upgrade the plan must still make.
#[cfg(feature = "test-stair-handoff")]
pub(crate) fn setup_test_weight_kit(st: &mut BorgState, case: &str) {
    let upgrade = case == "weight-upgrade";
    // Review of #1506: 'Narthanc' Fire Bolt as the only ranged attack.
    let no_launcher = case == "weight-swap-ranged";
    // Review of #1506: a known War Hammer (+2,+6) [+6] <+1 STR> beside
    // 'Narthanc', the hidden-rune hammer wielded.
    let third = case == "weight-third-weapon";
    use crate::headers::list_tvals_h::{TV_BOW, TV_FOOD, TV_HAFTED, TV_LIGHT, TV_PRAYER_BOOK, TV_SHOT, TV_SOFT_ARMOR, TV_SWORD};
    use crate::headers::object_h::{artifact, object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::z_rand_h::{aspect, MINIMISE};
    use crate::headers::list_stats_h::OBJ_MOD_STR;

    extern "C" {
        static player_exp: [i32; 50];
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn lookup_artifact_name(name: *const c_char) -> *const artifact;
        fn make_fake_artifact(obj: *mut object, art: *const artifact) -> bool;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_copy(dest: *mut object, src: *const object);
        fn object_free(obj: *mut object);
        fn object_flavor_aware(p: *mut player, obj: *mut object);
        fn gear_object_for_use(p: *mut player, obj: *mut object, qty: i32, message: bool, none_left: *mut bool) -> *mut object;
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
        fn inven_wield(obj: *mut object, slot: i32);
        fn wield_slot(obj: *const object) -> i32;
        fn player_learn_all_runes(p: *mut player);
        fn update_stuff(p: *mut player);
        fn weight_remaining(p: *mut player) -> i32;
    }

    // SAFETY: test-only setup on the engine thread, on the first dungeon
    // think. The kinds and the artifact come from the live tables; the
    // engine owns the objects once they enter the gear.
    lend(st, || unsafe {
        while !(*player).gear.is_null() {
            let first = (*player).gear;
            let detached = gear_object_for_use(player, first, i32::from((*first).number), false, &mut false);
            object_free((*detached).known);
            object_free(detached);
        }
        // Past the unidentified-weapon bonus (level 15, depth 10), as in
        // the digger kit.
        (*player).lev = 27;
        (*player).max_lev = 27;
        (*player).exp = player_exp[25] * i32::from((*player).expfact) / 100;
        (*player).max_exp = (*player).exp;
        (*player).max_depth = 27;
        // STR 18/10: adj_str_wgt 22; the hammer's +1 makes it 18/20, 24.
        (*player).stat_cur = [28, 10, 14, 14, 17];
        (*player).stat_max = (*player).stat_cur;
        player_learn_all_runes(player);

        let know = |obj: *mut object| {
            let known = object_new();
            object_copy(known, obj);
            (*obj).known = known;
            (*known).notice |= OBJ_NOTICE_ASSESSED as u8;
            (*obj).notice |= OBJ_NOTICE_ASSESSED as u8;
            object_flavor_aware(player, obj);
            obj
        };
        let plain = |tval: u32, name: &CStr, qty: u8| {
            let kind = lookup_kind(tval as i32, lookup_sval(tval as i32, name.to_str().unwrap()));
            assert!(!kind.is_null(), "unknown fixture item {name:?}");
            let obj = object_new();
            object_prep(obj, kind, 0, MINIMISE);
            (*obj).number = qty;
            if tval == TV_LIGHT { (*obj).timeout = 4500; }
            know(obj)
        };
        let wear = |obj: *mut object| {
            inven_carry(player, obj, false, false);
            inven_wield(obj, wield_slot(obj));
        };
        wear(plain(TV_LIGHT, c"Wooden Torch", 1));
        let armour = plain(TV_SOFT_ARMOR, c"Soft Leather Armour", 1);
        let fire = crate::headers::list_elements_h::ELEM_FIRE as usize;
        (*armour).el_info[fire].res_level = 1;
        (*(*armour).known).el_info[fire].res_level = 1;
        wear(armour);
        inven_carry(player, plain(TV_FOOD, c"Ration of Food", 5), false, false);
        if !no_launcher {
            wear(plain(TV_BOW, c"Sling", 1));
            inven_carry(player, plain(TV_SHOT, c"Iron Shot", 30), false, false);
        }

        let mut hidden: *mut object = std::ptr::null_mut();
        let narthanc = || {
            let art = lookup_artifact_name(c"Narthanc".as_ptr());
            assert!(!art.is_null());
            let obj = object_new();
            assert!(make_fake_artifact(obj, art));
            know(obj)
        };
        if upgrade {
            wear(plain(TV_SWORD, c"Dagger", 1));
            inven_carry(player, narthanc(), false, false);
        } else {
            wear(narthanc());
            // A known War Hammer (3d3) (+2,+5) <+1 STR> with one hidden rune:
            // the known copy lacks its cold resistance, so the item is `{??}`.
            let hammer = plain(TV_HAFTED, c"War Hammer", 1);
            (*hammer).to_h = 2;
            (*hammer).to_d = 5;
            (*hammer).modifiers[OBJ_MOD_STR as usize] = 1;
            (*(*hammer).known).to_h = 2;
            (*(*hammer).known).to_d = 5;
            (*(*hammer).known).modifiers[OBJ_MOD_STR as usize] = 1;
            let cold = crate::headers::list_elements_h::ELEM_COLD as usize;
            (*hammer).el_info[cold].res_level = 1;
            inven_carry(player, hammer, false, false);
            if third {
                let better = plain(TV_HAFTED, c"War Hammer", 1);
                (*better).to_h = 2;
                (*better).to_d = 6;
                (*better).to_a = 6;
                (*better).modifiers[OBJ_MOD_STR as usize] = 1;
                (*(*better).known).to_h = 2;
                (*(*better).known).to_d = 6;
                (*(*better).known).to_a = 6;
                (*(*better).known).modifiers[OBJ_MOD_STR as usize] = 1;
                inven_carry(player, better, false, false);
            }
            hidden = hammer;
        }
        update_stuff(player);
        if !upgrade {
            // player-calcs.c:2224-2226 slows a player carrying more than half
            // the limit, 100 * adj_str_wgt[STR], by one per tenth of it;
            // weight_remaining is 60 * adj_str_wgt less the load less one.
            // Load the pack to 0.6 of the limit and half a pound over.
            let total = (*(*player).upkeep).total_weight;
            let adj = (weight_remaining(player) + total + 1) / 60;
            let book = plain(TV_PRAYER_BOOK, c"[Novice's Handbook]", 1);
            (*book).weight = (60 * adj + 5 - total) as i16;
            (*(*book).known).weight = (*book).weight;
            inven_carry(player, book, false, false);
            (*(*player).upkeep).update |= 1; // PU_BONUS (player-calcs.h:36).
            update_stuff(player);
            // The load is set with 'Narthanc' wielded. The third-weapon case
            // starts with the hidden-rune hammer wielded instead.
            if third {
                inven_wield(hidden, wield_slot(hidden));
                update_stuff(player);
            }
        }
    });
}

/// borg-reborn-rs (#1438): known escapes put in the pack: `empty-staff` a
/// Staff of Teleportation with no charges, `charged-staff` one with three,
/// `split-staffs` an empty singleton and a charged stack of two (inscribed
/// apart so they stay two stacks), `scrolls` two Scrolls of Teleportation and
/// one of Teleport Level, `cooling-activation` and `ready-activation` the
/// worn artifact cloak 'Colannon' (TELE_LONG) with and without a timeout.
#[cfg(feature = "test-stair-handoff")]
pub(crate) fn carry_test_escapes(st: &mut BorgState, case: &str) {
    use crate::headers::list_tvals_h::{TV_ROD, TV_SCROLL, TV_STAFF, TV_WAND};
    use crate::headers::object_h::{object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::z_rand_h::{aspect, MINIMISE};

    extern "C" {
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_copy(dest: *mut object, src: *const object);
        fn object_flavor_aware(p: *mut player, obj: *mut object);
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
        fn update_stuff(p: *mut player);
    }

    extern "C" {
        fn quark_add(s: *const c_char) -> usize;
        fn lookup_artifact_name(name: *const c_char) -> *const crate::headers::object_h::artifact;
        fn make_fake_artifact(obj: *mut object, art: *const crate::headers::object_h::artifact) -> bool;
        fn inven_wield(obj: *mut object, slot: i32);
        fn wield_slot(obj: *const object) -> i32;
        fn player_learn_all_runes(p: *mut player);
    }
    if let Some(timeout) = match case { "cooling-activation" => Some(100), "ready-activation" => Some(0), _ => None } {
        // SAFETY: test-only setup on the engine thread in town; the engine
        // owns the cloak once it enters the gear.
        lend(st, || unsafe {
            let art = lookup_artifact_name(c"Colannon".as_ptr());
            assert!(!art.is_null());
            let obj = object_new();
            assert!(make_fake_artifact(obj, art));
            (*obj).timeout = timeout;
            let known = object_new();
            object_copy(known, obj);
            (*obj).known = known;
            (*known).notice |= OBJ_NOTICE_ASSESSED as u8;
            (*obj).notice |= OBJ_NOTICE_ASSESSED as u8;
            object_flavor_aware(player, obj);
            inven_carry(player, obj, false, false);
            inven_wield(obj, wield_slot(obj));
            player_learn_all_runes(player);
            update_stuff(player);
        });
        return;
    }
    // (tval, name, number, charges, inscription)
    let items: &[(u32, &str, u8, i16, Option<&CStr>)] = match case {
        "empty-staff" => &[(TV_STAFF, "Teleportation", 1, 0, None)],
        "charged-staff" => &[(TV_STAFF, "Teleportation", 1, 3, None)],
        "split-staffs" => &[(TV_STAFF, "Teleportation", 1, 0, Some(c"@u1")), (TV_STAFF, "Teleportation", 2, 4, Some(c"@u2"))],
        "empty-healing-staff" => &[(TV_STAFF, "Healing", 1, 0, None)],
        "charged-healing-staff" => &[(TV_STAFF, "Healing", 1, 2, None)],
        "split-wands" => &[(TV_WAND, "Magic Missile", 1, 0, Some(c"@a1")), (TV_WAND, "Magic Missile", 2, 6, Some(c"@a2"))],
        // A rod's `charges` 0 is a rod still charging (a timeout), more is ready.
        "split-rods" => &[(TV_ROD, "Treasure Location", 1, 0, Some(c"@z1")), (TV_ROD, "Treasure Location", 2, 1, Some(c"@z2"))],
        "charging-rod" => &[(TV_ROD, "Treasure Location", 1, 0, None)],
        "split-recall-rods" => &[(TV_ROD, "Recall", 1, 0, Some(c"@z1")), (TV_ROD, "Recall", 2, 1, Some(c"@z2"))],
        "scrolls" => &[(TV_SCROLL, "Teleportation", 2, 0, None), (TV_SCROLL, "Teleport Level", 1, 0, None)],
        _ => panic!("unknown escape case {case}"),
    };
    // SAFETY: test-only setup on the engine thread in town; the engine owns
    // each object once it enters the pack.
    lend(st, || unsafe {
        for &(tval, name, number, charges, inscription) in items {
            let kind = lookup_kind(tval as i32, lookup_sval(tval as i32, name));
            assert!(!kind.is_null(), "unknown fixture item {name}");
            let obj = object_new();
            object_prep(obj, kind, 0, MINIMISE);
            (*obj).number = number;
            if tval == TV_STAFF || tval == TV_WAND { (*obj).pval = charges; }
            if tval == TV_ROD { (*obj).timeout = if charges == 0 { 1000 } else { 0 }; }
            if let Some(text) = inscription { (*obj).note = quark_add(text.as_ptr()); }
            let known = object_new();
            object_copy(known, obj);
            (*obj).known = known;
            (*known).notice |= OBJ_NOTICE_ASSESSED as u8;
            (*obj).notice |= OBJ_NOTICE_ASSESSED as u8;
            object_flavor_aware(player, obj);
            inven_carry(player, obj, false, false);
        }
        update_stuff(player);
    });
}

/// borg-reborn-rs (#1361): a known plain Dagger (1d4) (+0,+0) put in the
/// pack, a combat weapon far below the fixture's Shovel of Earthquakes in
/// power.
#[cfg(feature = "test-stair-handoff")]
pub(crate) fn carry_test_dagger(st: &mut BorgState) {
    use crate::headers::list_tvals_h::TV_SWORD;
    use crate::headers::object_h::{object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::z_rand_h::{aspect, MINIMISE};

    extern "C" {
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_copy(dest: *mut object, src: *const object);
        fn object_flavor_aware(p: *mut player, obj: *mut object);
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
        fn update_stuff(p: *mut player);
    }

    // SAFETY: test-only setup on the engine thread during a dungeon think;
    // the engine owns the object once it enters the pack.
    lend(st, || unsafe {
        let kind = lookup_kind(TV_SWORD as i32, lookup_sval(TV_SWORD as i32, "Dagger"));
        assert!(!kind.is_null());
        let obj = object_new();
        object_prep(obj, kind, 0, MINIMISE);
        let known = object_new();
        object_copy(known, obj);
        (*obj).known = known;
        (*known).notice |= OBJ_NOTICE_ASSESSED as u8;
        (*obj).notice |= OBJ_NOTICE_ASSESSED as u8;
        object_flavor_aware(player, obj);
        inven_carry(player, obj, false, false);
        update_stuff(player);
    });
}

#[cfg(feature = "test-town-loadout")]
pub(crate) fn setup_test_town_loadout(
    st: &mut BorgState,
    excess: i32,
    has_whip: bool,
    pack_whip: bool,
    gold: i32,
    reserve_overlap: bool,
    recall_at_home: bool,
    swap_ring: bool,
    dungeon_books: bool,
    swap_spare: bool,
    digger: bool,
) {
    use crate::headers::list_tvals_h::*;
    use crate::headers::object_h::{object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::store_h::stores;
    use crate::headers::z_rand_h::{aspect, MINIMISE};

    extern "C" {
        static player_exp: [i32; 50];
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_copy(dest: *mut object, src: *const object);
        fn object_free(obj: *mut object);
        fn gear_object_for_use(p: *mut player, obj: *mut object, qty: i32, message: bool, none_left: *mut bool) -> *mut object;
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
        fn wield_slot(obj: *const object) -> i32;
        fn home_carry(obj: *mut object);
        fn object_flavor_aware(p: *mut player, obj: *mut object);
        fn update_stuff(p: *mut player);
        fn weight_remaining(p: *mut player) -> i32;
        fn delete_monster_idx(c: *mut crate::headers::cave_h::chunk, idx: i32);
        fn player_learn_all_runes(p: *mut player);
    }

    let pack_size = i32::from(z_info().pack_size);
    // SAFETY: test-only setup on the engine thread after birth. The engine
    // owns the constructed objects once they enter gear or Home. Lend state
    // while the native inventory commands can emit events.
    lend(st, || unsafe {
        while !(*player).gear.is_null() {
            let first = (*player).gear;
            let detached = gear_object_for_use(player, first, i32::from((*first).number), false, &mut false);
            object_free((*detached).known);
            object_free(detached);
        }
        (*player).lev = 20;
        (*player).max_lev = 20;
        (*player).exp = player_exp[18] * i32::from((*player).expfact) / 100;
        (*player).max_exp = (*player).exp;
        (*player).max_depth = 10;
        (*player).recall_depth = 10;
        (*player).au = gold;
        (*player).stat_cur = [14, 12, 17, 14, 13];
        (*player).stat_max = (*player).stat_cur;

        let make = |tval: u32, name: &CStr, qty, weight: Option<i16>, to_h: Option<i16>| {
            let sval = crate::headers::obj_util_h::lookup_sval(tval as i32, name.as_ptr());
            let kind = lookup_kind(tval as i32, sval);
            assert!(!kind.is_null(), "unknown fixture item {name:?}");
            let obj = object_new();
            object_prep(obj, kind, 0, MINIMISE);
            (*obj).number = qty;
            if let Some(weight) = weight { (*obj).weight = weight; }
            if let Some(to_h) = to_h { (*obj).to_h = to_h; }
            if tval == TV_LIGHT { (*obj).timeout = 4500; }
            let known = object_new();
            object_copy(known, obj);
            (*obj).known = known;
            (*known).notice |= OBJ_NOTICE_ASSESSED as u8;
            (*obj).notice |= OBJ_NOTICE_ASSESSED as u8;
            obj
        };
        for (tval, name, weight) in [
            (TV_HAFTED, c"Lead-Filled Mace", None),
            (TV_SOFT_ARMOR, c"Leather Scale Mail", None),
            (TV_SHIELD, c"Leather Shield", Some(100)),
            (TV_BOW, c"Sling", None),
            (TV_LIGHT, c"Wooden Torch", None),
        ] {
            let obj = make(tval, name, 1, weight, None);
            inven_carry(player, obj, false, false);
            let slot = wield_slot(obj) as usize;
            (*(*player).body.slots.add(slot)).obj = obj;
            (*(*player).upkeep).equip_cnt += 1;
        }
        for (tval, name, qty) in [
            (TV_SHOT, c"Rounded Pebble", 37),
            (TV_SHOT, c"Iron Shot", 20),
            (TV_FOOD, c"Ration of Food", 4),
        ] {
            let obj = make(tval, name, qty, None, None);
            object_flavor_aware(player, obj);
            inven_carry(player, obj, false, false);
        }
        let home = stores.add(crate::borg_store::BORG_HOME);
        assert_eq!((*home).stock_num, 0);
        if has_whip {
            let whip = make(TV_HAFTED, c"Whip", 1, None, None);
            // A modest known damage bonus makes this a usable Priest weapon.
            (*whip).to_d = 3;
            (*(*whip).known).to_d = 3;
            if pack_whip { inven_carry(player, whip, false, false); } else { home_carry(whip); }
        }
        if recall_at_home {
            let recall = make(TV_SCROLL, c"Word of Recall", 1, None, None);
            object_flavor_aware(player, recall);
            home_carry(recall);
        } else {
            let recall = make(TV_SCROLL, c"Word of Recall", 1, None, None);
            object_flavor_aware(player, recall);
            object_free((*recall).known);
            object_free(recall);
        }
        if reserve_overlap {
            for (tval, name) in [(TV_MUSHROOM, c"Second Sight"), (TV_POTION, c"Speed")] {
                let item = make(tval, name, 1, None, None);
                object_flavor_aware(player, item);
                home_carry(item);
            }
        }
        if swap_ring {
            // #1317: a resist swap the worn kit lacks. object.txt: Resist
            // Poison is an EASY_KNOW ring granting RES_POIS[1].
            let ring = make(TV_RING, c"Resist Poison", 1, None, None);
            object_flavor_aware(player, ring);
            home_carry(ring);
        }
        if dungeon_books {
            // #1318: class.txt marks [Healing and Sanctuary] a Priest dungeon
            // book and [Arcane Control] a Mage one. The pack carries a second
            // copy of the Priest book.
            home_carry(make(TV_PRAYER_BOOK, c"[Healing and Sanctuary]", 1, None, None));
            home_carry(make(TV_MAGIC_BOOK, c"[Arcane Control]", 1, None, None));
            inven_carry(player, make(TV_PRAYER_BOOK, c"[Healing and Sanctuary]", 1, None, None), false, false);
        }
        if swap_spare {
            // #1315: a carried runner-up shield the ranked plan would store,
            // and one free Home stack for it.
            // Review of #1324: the worn piece's kind, with a known -1 armour
            // bonus, so the copy limit counts both and the stacks differ.
            let shield = make(TV_SHIELD, c"Leather Shield", 1, None, None);
            (*shield).to_a = -1;
            (*(*shield).known).to_a = -1;
            inven_carry(player, shield, false, false);
        }
        // Distinct known bonuses keep the inert Home filler in separate stacks.
        if digger {
            // #1320: a plain Shovel (object.txt: DIG_1, pval 0) at max depth
            // 30, inside weapon_value's 25-40 tunnelling band.
            inven_carry(player, make(TV_DIGGING, c"Shovel", 1, None, None), false, false);
            (*player).max_depth = 30;
        }
        let home_space = (*home).stock_size - i16::from(pack_whip) - i16::from(swap_spare);
        while i16::from((*home).stock_num) < home_space {
            let count = i16::from((*home).stock_num);
            home_carry(make(TV_ARROW, c"Arrow", 1, None, Some(1 + count)));
            assert_eq!(i16::from((*home).stock_num), count + 1);
        }
        if pack_whip {
            let slots = pack_size - 2; // Two native quiver slots, 37 and 20 shots.
            for bonus in 0..(slots - 3) {
                let item = make(TV_GLOVES, c"Set of Leather Gloves", 1, Some(1), Some(1 + bonus as i16));
                inven_carry(player, item, false, false);
            }
        }
        update_stuff(player);
        let carried = (*(*player).upkeep).total_weight;
        // player-calcs.c:weight_remaining():1756-1764 returns room under
        // 60% of the limit less one. The planner starts charging at 50%.
        let allowance = (weight_remaining(player) + carried + 1) * 5 / 6;
        let ballast = allowance + excess - carried;
        assert!(ballast > 0);
        // The carried prayer book supplies the rest of the recorded burden.
        let book = make(TV_PRAYER_BOOK, c"[Novice's Handbook]", 1, Some(ballast as i16), None);
        inven_carry(player, book, false, false);
        // PU_HP | PU_MANA, engine/angband/src/player-calcs.h:38-39.
        (*(*player).upkeep).update |= 0b1100;
        update_stuff(player);
        (*player).chp = (*player).mhp;
        (*player).csp = (*player).msp;
        player_learn_all_runes(player);
        // Isolate the native town commands from unrelated town-monster flight.
        let cave = crate::headers::cave_h::cave;
        for idx in 1..i32::from((*cave).mon_max) {
            let monster = crate::headers::cave_h::cave_monster(cave, idx);
            if !(*monster).race.is_null() {
                delete_monster_idx(cave, idx);
            }
        }
    });
}

/// borg-reborn-rs (#1448): a CL20 Priest in town with no gold, wielding a
/// Dagger (1d4) (+25,+50); two spare Daggers (+20,+40) and (+20,+38) at Home;
/// the Glaive of Pain (artifact.txt: 6d9 (+0,+30), no flags, no activation)
/// in the pack, the lowest-power spare of three under a cap of two. (An
/// artifact with an activation, such as 'Narthanc', outranks plain spares in
/// `borg_power_equipment`: the damage terms saturate.) All runes known, the
/// town monsters removed. Under `birth_no_selling` (the default) a shop quotes
/// 0 gold for it.
///
/// With `protected_staff` (PR #1479 review) the Home and pack hold instead one
/// Scroll of Teleportation at Home and, carried, three Scrolls of Word of
/// Recall (a DL10 recall depth, so the next trip is checked at DL10) and a
/// Staff of Teleportation with 5 charges: the only teleport the pack carries,
/// so the #1417 gate reserve keeps it whole.
#[cfg(feature = "test-town-loadout")]
pub(crate) fn setup_test_zero_sale(st: &mut BorgState, setup: &str) {
    use crate::headers::list_tvals_h::{TV_FOOD, TV_LIGHT, TV_POTION, TV_SCROLL, TV_SOFT_ARMOR, TV_STAFF, TV_SWORD};
    use crate::headers::object_h::{artifact, object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::store_h::stores;
    use crate::headers::z_rand_h::{aspect, MINIMISE};

    extern "C" {
        static player_exp: [i32; 50];
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn lookup_artifact_name(name: *const c_char) -> *const artifact;
        fn make_fake_artifact(obj: *mut object, art: *const artifact) -> bool;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_copy(dest: *mut object, src: *const object);
        fn object_free(obj: *mut object);
        fn object_flavor_aware(p: *mut player, obj: *mut object);
        fn gear_object_for_use(p: *mut player, obj: *mut object, qty: i32, message: bool, none_left: *mut bool) -> *mut object;
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
        fn inven_wield(obj: *mut object, slot: i32);
        fn wield_slot(obj: *const object) -> i32;
        fn home_carry(obj: *mut object);
        fn player_learn_all_runes(p: *mut player);
        fn update_stuff(p: *mut player);
        fn delete_monster_idx(c: *mut crate::headers::cave_h::chunk, idx: i32);
    }

    // SAFETY: test-only setup on the engine thread in town after birth; the
    // engine owns each object once it enters the gear or Home.
    lend(st, || unsafe {
        while !(*player).gear.is_null() {
            let first = (*player).gear;
            let detached = gear_object_for_use(player, first, i32::from((*first).number), false, &mut false);
            object_free((*detached).known);
            object_free(detached);
        }
        (*player).lev = 20;
        (*player).max_lev = 20;
        (*player).exp = player_exp[18] * i32::from((*player).expfact) / 100;
        (*player).max_exp = (*player).exp;
        (*player).max_depth = 10;
        (*player).recall_depth = 10;
        (*player).au = 0;
        (*player).stat_cur = [16, 12, 17, 14, 15];
        (*player).stat_max = (*player).stat_cur;
        player_learn_all_runes(player);

        let know = |obj: *mut object| {
            let known = object_new();
            object_copy(known, obj);
            (*obj).known = known;
            (*known).notice |= OBJ_NOTICE_ASSESSED as u8;
            (*obj).notice |= OBJ_NOTICE_ASSESSED as u8;
            object_flavor_aware(player, obj);
            obj
        };
        let plain = |tval: u32, name: &str, qty: u8| {
            let kind = lookup_kind(tval as i32, lookup_sval(tval as i32, name));
            assert!(!kind.is_null(), "unknown fixture item {name}");
            let obj = object_new();
            object_prep(obj, kind, 0, MINIMISE);
            (*obj).number = qty;
            if tval == TV_LIGHT { (*obj).timeout = 4500; }
            obj
        };
        let dagger = |to_h: i16, to_d: i16| {
            let obj = plain(TV_SWORD, "Dagger", 1);
            (*obj).to_h = to_h;
            (*obj).to_d = to_d;
            know(obj)
        };
        let wear = |obj: *mut object| {
            inven_carry(player, obj, false, false);
            inven_wield(obj, wield_slot(obj));
        };
        wear(dagger(25, 50));
        wear(know(plain(TV_SOFT_ARMOR, "Soft Leather Armour", 1)));
        wear(know(plain(TV_LIGHT, "Wooden Torch", 1)));
        inven_carry(player, know(plain(TV_FOOD, "Ration of Food", 5)), false, false);
        let home = stores.add(crate::borg_store::BORG_HOME);
        assert_eq!((*home).stock_num, 0);
        assert!(matches!(setup, "zero-sale" | "protected-staff" | "speed-surplus" | "pooled-staves"), "unknown setup {setup}");
        if setup == "protected-staff" {
            home_carry(know(plain(TV_SCROLL, "Teleportation", 1)));
            inven_carry(player, know(plain(TV_SCROLL, "Word of Recall", 3)), false, false);
            let staff = plain(TV_STAFF, "Teleportation", 1);
            (*staff).pval = 5;
            inven_carry(player, know(staff), false, false);
        } else if setup == "pooled-staves" {
            // #1718 (re-reviews of #1692 and #1695): two Staves of Detect Evil
            // sharing one charge, the one detection device the row wants.
            let staves = plain(TV_STAFF, "Detect Evil", 2);
            (*staves).pval = 1;
            inven_carry(player, know(staves), false, false);
        } else if setup == "speed-surplus" {
            // Rereview of #1479: a carried gate stash of a kind the departure rules do
            // not discard, against a weaker source of another capability at Home (a
            // Rune of Protection: Glyph ranks 30 against Speed's 85).
            home_carry(know(plain(TV_SCROLL, "Rune of Protection", 1)));
            inven_carry(player, know(plain(TV_SCROLL, "Word of Recall", 3)), false, false);
            inven_carry(player, know(plain(TV_POTION, "Speed", 5)), false, false);
        } else {
            home_carry(dagger(20, 40));
            home_carry(dagger(20, 38));
            let art = lookup_artifact_name(c"of Pain".as_ptr());
            assert!(!art.is_null());
            let glaive = object_new();
            assert!(make_fake_artifact(glaive, art));
            inven_carry(player, know(glaive), false, false);
        }
        // PU_BONUS | PU_HP | PU_MANA, engine/angband/src/player-calcs.h:36-39.
        (*(*player).upkeep).update |= 0b1101;
        update_stuff(player);
        (*player).chp = (*player).mhp;
        (*player).csp = (*player).msp;
        let cave = crate::headers::cave_h::cave;
        for idx in 1..i32::from((*cave).mon_max) {
            let monster = crate::headers::cave_h::cave_monster(cave, idx);
            if !(*monster).race.is_null() {
                delete_monster_idx(cave, idx);
            }
        }
    });
}

#[cfg(feature = "test-town-loadout")]
pub(crate) fn strengthen_test_town_loadout(st: &mut BorgState) {
    use crate::headers::player_h::player;
    extern "C" { fn update_stuff(p: *mut player); }
    // SAFETY: test-only adjustment on the engine thread with a live player.
    lend(st, || unsafe {
        (*player).stat_cur[0] = 18;
        (*player).stat_max[0] = 18;
        (*(*player).upkeep).update |= 1; // PU_BONUS (player-calcs.h:36).
        update_stuff(player);
    });
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn set_test_terrain(st: &mut BorgState, at: loc, feat: u32) {
    use crate::headers::cave_h::{cave, chunk};
    extern "C" {
        fn square_set_feat(c: *mut chunk, grid: loc, feat: i32);
        fn square_memorize(c: *mut chunk, grid: loc);
    }
    assert!(square_in_bounds_fully(at.x, at.y));
    assert!(matches!(
        feat,
        headers::list_terrain_h::FEAT_CLOSED | headers::list_terrain_h::FEAT_OPEN | headers::list_terrain_h::FEAT_GRANITE
    ));
    // SAFETY: the initialized native fixture owns the engine thread. The
    // grid and feature are valid, and redraw events may re-enter the Borg.
    lend(st, || unsafe {
        square_set_feat(cave, at, feat as i32);
        square_memorize(cave, at);
    });
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn place_test_monster(st: &mut BorgState, at: loc, race: usize) {
    use crate::headers::cave_h::{cave, chunk};
    use crate::headers::monster_h::{monster_group_info, monster_race, r_info, MON_GROUP_LEADER};
    extern "C" {
        fn place_new_monster(c: *mut chunk, grid: loc, race: *mut monster_race,
            sleep: bool, group_ok: bool, group: monster_group_info, origin: u8) -> bool;
    }
    assert!(square_in_bounds_fully(at.x, at.y));
    assert!((1..usize::from(r_max()) - 1).contains(&race));
    // SAFETY: the initialized native fixture has a live level and race
    // table. Both indices are in bounds and UI events may re-enter.
    lend(st, || unsafe {
        assert!(place_new_monster(cave, at, r_info.add(race), false, false,
            monster_group_info { index: 0, role: MON_GROUP_LEADER }, 0));
    });
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn alter_test_grid(st: &mut BorgState, direction: i32) {
    use crate::headers::cmd_core_h::{command, CMD_ALTER, CTX_GAME};
    extern "C" {
        fn cmd_set_arg_direction(cmd: *mut command, name: *const c_char, direction: i32);
        fn do_cmd_alter(cmd: *mut command);
    }
    assert!((1..=9).contains(&direction) && direction != 5);
    // SAFETY: the initialized fixture owns the engine thread. A zeroed
    // command has empty argument slots. The engine may re-enter on UI events.
    lend(st, || unsafe {
        let mut cmd: command = std::mem::zeroed();
        cmd.context = CTX_GAME;
        cmd.code = CMD_ALTER;
        cmd_set_arg_direction(&mut cmd, c"direction".as_ptr(), direction);
        do_cmd_alter(&mut cmd);
    });
}

#[cfg(feature = "test-cursed-spares")]
pub(crate) fn carry_test_lanterns(st: &mut BorgState) {
    use crate::headers::list_object_modifiers_h::OBJ_MOD_STEALTH;
    use crate::headers::list_tvals_h::TV_LIGHT;
    use crate::headers::obj_curse_h::curses;
    use crate::headers::object_h::{curse, object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::z_rand_h::{aspect, MINIMISE};

    extern "C" {
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn lookup_curse(name: *const c_char) -> i32;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_set_base_known(p: *mut player, obj: *mut object);
        fn append_object_curse(obj: *mut object, pick: i32, power: i32) -> bool;
        fn player_learn_curse(p: *mut player, curse: *mut curse);
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
    }

    let (torch, lantern) = (st.item_val.sv_light_torch, st.item_val.sv_light_lantern);
    // SAFETY: the fixture runs on the engine thread after birth. Native
    // gear and kind/curse tables are live, and the pack owns the new objects
    // and their known copies after inven_carry. Lend state for engine events.
    lend(st, || unsafe {
        // Leave the birth torches in place but remove them as usable spares.
        let mut obj = (*player).gear;
        while !obj.is_null() {
            if u32::from((*obj).tval) == TV_LIGHT && i32::from((*obj).sval) == torch {
                (*obj).timeout = 3;
            }
            obj = (*obj).next;
        }

        let kind = lookup_kind(TV_LIGHT as i32, lantern);
        let paralysis = lookup_curse(c"paralysis".as_ptr());
        assert!(!kind.is_null() && paralysis > 0);
        for (fuel, cursed) in [(1200, false), (7500, true)] {
            let obj = object_new();
            object_prep(obj, kind, 0, MINIMISE);
            (*obj).timeout = fuel;
            if cursed {
                // Leave one unidentified rune alongside the known curse.
                (*obj).modifiers[OBJ_MOD_STEALTH as usize] = 1;
                assert!(append_object_curse(obj, paralysis, 20));
            }
            (*obj).known = object_new();
            object_set_base_known(player, obj);
            (*(*obj).known).notice |= OBJ_NOTICE_ASSESSED as u8;
            inven_carry(player, obj, false, false);
        }
        player_learn_curse(player, curses.add(paralysis as usize));
    });
}

#[cfg(feature = "test-town-review")]
pub(crate) fn equip_test_sandal_spares(st: &mut BorgState, case: &str) {
    use crate::headers::list_tvals_h::{TV_ARROW, TV_BOOTS, TV_RING};
    use crate::headers::object_h::{object, object_kind, OBJ_NOTICE_ASSESSED};
    use crate::headers::player_h::player;
    use crate::headers::z_rand_h::{aspect, MINIMISE};

    extern "C" {
        static player_exp: [i32; 50];
        fn lookup_kind(tval: i32, sval: i32) -> *mut object_kind;
        fn object_new() -> *mut object;
        fn object_prep(obj: *mut object, kind: *mut object_kind, level: i32, roll: aspect);
        fn object_set_base_known(p: *mut player, obj: *mut object);
        fn object_flavor_aware(p: *mut player, obj: *mut object);
        fn player_know_object(p: *mut player, obj: *mut object);
        fn inven_carry(p: *mut player, obj: *mut object, absorb: bool, message: bool);
        fn inven_wield(obj: *mut object, slot: i32);
        fn home_carry(obj: *mut object);
        fn slot_by_name(p: *mut player, name: *const c_char) -> i32;
    }

    let rings = case == "gear-rings";
    let tval = if rings { TV_RING } else { TV_BOOTS } as i32;
    let sval = lookup_sval(tval, if rings { "Protection" } else { "Pair of Leather Sandals" });
    let arrows = lookup_sval(TV_ARROW as i32, "Arrow");
    // SAFETY: the fixture runs on the engine thread in town after birth.
    // The kind and body slot belong to the live player tables, and the
    // engine owns the objects and their known copies after inven_carry.
    lend(st, || unsafe {
        assert_eq!((*player).depth, 0);
        let kind = lookup_kind(tval, sval);
        let first = slot_by_name(player, if rings { c"right hand" } else { c"feet" }.as_ptr());
        assert!(!kind.is_null() && (0..i32::from((*player).body.count)).contains(&first));
        if case != "1" {
            // A level-six character can finish its visit even if its first
            // supplies consume the starting gold.
            (*player).au = 500;
            (*player).lev = 6;
            (*player).max_lev = 6;
            (*player).exp = player_exp[4] * i32::from((*player).expfact) / 100;
            (*player).max_exp = (*player).exp;
        }
        let specs: &[(u8, i16, i16, i32)] = match case {
            "gear-full-home" => &[(1, 7, 20, first), (1, 11, 20, -2), (1, 8, 20, -1),
                (1, 4, 20, -2), (1, 2, 5, -1), (1, 1, 20, -2)],
            "gear-rings" => &[(1, 4, 2, first), (1, 7, 2, first + 1), (2, 12, 2, -1),
                (1, 3, 2, -2), (1, 1, 2, -2)],
            "ranked-home" => &[(1, 7, 0, first), (1, 4, 0, -1), (3, 0, 0, -2)],
            _ => &[(1, 7, 0, first), (3, 0, 0, -1)],
        };
        for &(quantity, to_a, weight, target) in specs {
            let obj = object_new();
            object_prep(obj, kind, 0, MINIMISE);
            (*obj).number = quantity;
            (*obj).to_a = to_a;
            if weight > 0 { (*obj).weight = weight; }
            (*obj).known = object_new();
            object_set_base_known(player, obj);
            (*(*obj).known).notice |= OBJ_NOTICE_ASSESSED as u8;
            if rings { object_flavor_aware(player, obj); }
            player_know_object(player, obj);
            if target == -2 {
                home_carry(obj);
                continue;
            }
            inven_carry(player, obj, false, false);
            if target >= 0 {
                inven_wield(obj, target);
            }
        }
        if case == "gear-full-home" {
            let home = crate::headers::store_h::stores.add(crate::borg_store::BORG_HOME);
            let arrow_kind = lookup_kind(TV_ARROW as i32, arrows);
            assert!(!arrow_kind.is_null());
            for bonus in i16::from((*home).stock_num)..(*home).stock_size {
                let obj = object_new();
                object_prep(obj, arrow_kind, 0, MINIMISE);
                (*obj).to_h = bonus;
                (*obj).known = object_new();
                object_set_base_known(player, obj);
                player_know_object(player, obj);
                home_carry(obj);
            }
            assert_eq!(i16::from((*home).stock_num), (*home).stock_size);
        }
    });
}

/// `player->body.slots[i].obj` (i < body.count), if it is an object with a
/// kind.
pub fn equip_object(access: &Access, i: usize) -> Option<CarriedObject<'_>> {
    check_access(access);
    let body = &player_ref().body;
    assert!(i < usize::from(body.count), "equipment slot out of range");
    // SAFETY: slots has body.count entries (checked).
    CarriedObject::with_kind(access, unsafe { (*body.slots.add(i)).obj })
}

/// `player->upkeep->quiver[i]` (i < quiver_size), if it is an object with
/// a kind.
pub fn quiver_object(access: &Access, i: usize) -> Option<CarriedObject<'_>> {
    check_access(access);
    assert!(i < usize::from(z_info().quiver_size), "quiver slot out of range");
    // SAFETY: the quiver is allocated with z_info->quiver_size entries
    // with the player's upkeep (index checked).
    CarriedObject::with_kind(access, unsafe { *(*player_ref().upkeep).quiver.add(i) })
}

/// `object_desc(buf, 256, obj, ODESC_FULL, player)` (bytes up to the NUL).
pub fn object_desc_full(obj: CarriedObject<'_>) -> Vec<u8> {
    let mut buf = [0u8; 256];
    // SAFETY: obj is a live carried object (its lifetime keeps it from
    // crossing a call that runs the game); object_desc writes at most
    // 256 bytes, NUL included.
    unsafe {
        crate::headers::obj_desc_h::object_desc(
            buf.as_mut_ptr() as *mut c_char,
            buf.len(),
            obj.0,
            crate::headers::obj_desc_h::ODESC_FULL,
            crate::headers::player_h::player,
        );
    }
    let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf[..n].to_vec()
}

/// Process-local opaque learning task, stable while the native object lives.
/// A freed address can be reused and alias a still-unresolved task. It is not a
/// generation identity and must not be persisted across save/load.
/// No STORE/SPOIL flag and no hidden sval or generation level is exposed.
pub fn object_learning_key(obj: CarriedObject<'_>) -> Vec<u8> {
    // Ownership identity is opaque: it conveys no hidden kind or rune.
    // Unlike combat descriptions it is stable while this object learns runes.
    (obj.0 as usize).to_ne_bytes().to_vec()
}
/// Fixture-only bridge to the production learning key. Never linked into
/// a normal Borg. The caller supplies a live native object.
#[cfg(feature = "test-town-review")]
#[no_mangle]
pub unsafe extern "C" fn borg_rs_test_learning_identity(obj: *const crate::headers::object_h::object) -> u64 {
    assert!(!obj.is_null());
    object_learning_key(CarriedObject(obj, PhantomData)).into_iter()
        .fold(1469598103934665603u64, |hash, b| (hash ^ u64::from(b)).wrapping_mul(1099511628211))
}

// Danger (borg-danger.c): cave squares, game tables and monster blows

/// `square_in_bounds(cave, loc(x, y))` on the current level.
pub fn square_in_bounds(x: i32, y: i32) -> bool {
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // function only compares the grid with the level's size.
    unsafe { headers::cave_h::square_in_bounds(headers::cave_h::cave, loc { x, y }) }
}

/// `square_isvault(cave, loc(x, y))` on the current level. Panics if the
/// grid is out of bounds (the engine's own `assert` is compiled out in the
/// release build, so C would read outside the level).
pub fn square_isvault(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_isvault(headers::cave_h::cave, loc { x, y }) }
}

/// `square_isno_teleport(cave, loc(x, y))` on the current level: the
/// grid forbids teleporting (borg-escape.c). Panics if the grid is out of
/// bounds (the engine would read outside the level).
pub fn square_isno_teleport(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_isno_teleport(headers::cave_h::cave, loc { x, y }) }
}

/// `adj_dex_safe[i]` (player-calcs.c); panics out of range.
pub fn adj_dex_safe(i: usize) -> i32 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::player_calcs_h::adj_dex_safe[i] }
}

/// `adj_str_hold[i]` (player-calcs.c); panics out of range.
pub fn adj_str_hold(i: usize) -> i32 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::player_calcs_h::adj_str_hold[i] }
}

/// `extract_energy[speed]` (game-world.c); panics out of range.
pub fn extract_energy(speed: usize) -> u8 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::game_world_h::extract_energy[speed] }
}

/// `square_isglow(cave, loc(x, y))` on the current level. Panics if the
/// grid is out of bounds (as `square_isvault`).
pub fn square_isglow(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_isglow(headers::cave_h::cave, loc { x, y }) }
}

/// `square_islit(cave, loc(x, y))` on the current level. Panics if the
/// grid is out of bounds (as `square_isglow`).
pub fn square_islit(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_islit(headers::cave_h::cave, loc { x, y }) }
}

/// `panel_contains(y, x)` (game-input.c, `textui_panel_contains`): is the
/// grid on the current map panel? The arguments are C `unsigned int`s (a
/// negative value wraps, as in C).
pub fn panel_contains(y: i32, x: i32) -> bool {
    // SAFETY: plain call; the hook reads the main term's offsets and size.
    unsafe { headers::game_input_h::panel_contains(y as u32, x as u32) }
}

/// `feat_is_trap_holding(feat)` (cave.c): can the terrain feature hold a
/// trap?
/// C mirror; the visible-trap exploration case was removed from the
/// dark-flow scan (0127).
#[allow(dead_code)]
pub fn feat_is_trap_holding(feat: i32) -> bool {
    assert!((0..crate::headers::cave_h::FEAT_MAX as i32).contains(&feat), "feature out of range");
    // SAFETY: plain call; reads `f_info[feat]` (index checked above).
    unsafe { headers::cave_h::feat_is_trap_holding(feat) }
}

/// `ddx_ddd[i]` (cave.c): the x offsets of the 8 directions (and 0).
pub fn ddx_ddd(i: usize) -> i16 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::cave_h::ddx_ddd[i] }
}

/// `ddy_ddd[i]` (cave.c): the y offsets of the 8 directions (and 0).
pub fn ddy_ddd(i: usize) -> i16 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::cave_h::ddy_ddd[i] }
}

/// `ddd[i]` (cave.c): the keypad directions in `ddx_ddd` order (and 5).
pub fn ddd(i: usize) -> i16 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::cave_h::ddd[i] }
}

/// `ddx[dir]` (cave.c): the x offset of keypad direction `dir` (0..9).
pub fn ddx(dir: usize) -> i16 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::cave_h::ddx[dir] }
}

/// `ddy[dir]` (cave.c): the y offset of keypad direction `dir` (0..9).
pub fn ddy(dir: usize) -> i16 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::cave_h::ddy[dir] }
}

/// `feat_is_shop(feat)` (cave-square.c): the terrain is a shop entrance.
pub fn feat_is_shop(feat: i32) -> bool {
    assert!((0..crate::headers::cave_h::FEAT_MAX as i32).contains(&feat), "feature out of range");
    // SAFETY: plain call; reads `f_info[feat]` (index checked above).
    unsafe { headers::cave_h::feat_is_shop(feat) }
}

/// One blow of a monster race (`r_info[r_idx].blow[k]`).
#[derive(Clone, Copy)]
pub struct RaceBlow {
    /// `effect->name`
    pub effect_name: &'static CStr,
    /// Static hit power from blow_effects.txt (mon-attack.c:336-355).
    pub hit_power: i32,
    /// `dice.dice`
    pub dice: i32,
    /// `dice.sides`
    pub sides: i32,
    /// borg-reborn-rs (#505): `dice.base`, the fixed part of `randcalc`
    pub base: i32,
    /// borg-reborn-rs (#505): `dice.m_bonus`, the level-scaled part
    pub m_bonus: i32,
}

/// `r_info[r_idx].blow[k]` for `k < z_info->mon_blows_max`, or `None` when
/// the blow has no method (the end of the race's blows).
pub fn race_blow(r_idx: usize, k: usize) -> Option<RaceBlow> {
    assert!(k < usize::from(z_info().mon_blows_max));
    let blows = race(r_idx).blow;
    assert!(!blows.is_null(), "race {r_idx} has no blow array");
    // SAFETY: a race's blow array has z_info->mon_blows_max entries
    // (checked above), allocated when the game data is loaded and kept
    // for the game. A blow with a method has an effect with a name (the
    // C code dereferences both without a check; asserted here).
    unsafe {
        let b = &*blows.add(k);
        if b.method.is_null() {
            return None;
        }
        assert!(!b.effect.is_null(), "race {r_idx} blow {k} has no effect");
        let name = (*b.effect).name;
        assert!(!name.is_null(), "race {r_idx} blow {k} effect has no name");
        Some(RaceBlow { effect_name: CStr::from_ptr(name), hit_power: (*b.effect).power, dice: b.dice.dice, sides: b.dice.sides, base: b.dice.base, m_bonus: b.dice.m_bonus })
    }
}

// ---------------------------------------------------------------------------
// Game objects and object tables (borg-item-analyze.c)

use crate::headers::object_h::{element_info, object, object_kind};

/// A live game object (`const struct object *`): a carried object, a
/// store ware, or the player's knowledge of one (`obj->known`). Opaque:
/// the pointer stays on the FFI side. Made only from a `CarriedObject` or
/// a `StoreObject` (or as their `known`), with the same lifetime (see
/// "Engine object handles").
#[derive(Clone, Copy)]
pub struct GameObject<'a>(*const object, PhantomData<&'a Access>);

impl<'a> From<StoreObject<'a>> for GameObject<'a> {
    fn from(o: StoreObject<'a>) -> Self {
        GameObject(o.0, PhantomData)
    }
}

impl<'a> From<CarriedObject<'a>> for GameObject<'a> {
    fn from(o: CarriedObject<'a>) -> Self {
        GameObject(o.0, PhantomData)
    }
}

impl<'a> GameObject<'a> {

    fn obj(&self) -> &object {
        // SAFETY: the handle was made from a live object (a CarriedObject
        // or StoreObject, or its `known`), and its lifetime keeps it from
        // crossing an engine call that runs the game (the only place
        // objects are freed). The reference is only used for the field
        // read at hand, never across an engine call.
        unsafe { &*self.0 }
    }

    /// The object's kind (panics where C would dereference NULL). Private:
    /// the reference into k_info (which the engine writes, L5) is only used
    /// for one field read, never across an engine call.
    fn kind(&self) -> &object_kind {
        let k = self.obj().kind;
        assert!(!k.is_null(), "object without a kind");
        // SAFETY: non-NULL kinds point into k_info, which lives for the game.
        unsafe { &*k }
    }

    /// `obj->kind != NULL`
    pub fn has_kind(self) -> bool {
        !self.obj().kind.is_null()
    }
    /// `obj->number`
    pub fn number(self) -> u8 {
        self.obj().number
    }
    /// `obj->tval`
    pub fn tval(self) -> u8 {
        self.obj().tval
    }
    /// `obj->sval`
    pub fn sval(self) -> u8 {
        self.obj().sval
    }
    /// `obj->pval`
    pub fn pval(self) -> i16 {
        self.obj().pval
    }
    /// `obj->timeout`
    pub fn timeout(self) -> i16 {
        self.obj().timeout
    }
    /// `obj->ac`
    pub fn ac(self) -> i16 {
        self.obj().ac
    }
    /// `obj->dd`
    pub fn dd(self) -> u8 {
        self.obj().dd
    }
    /// `obj->ds`
    pub fn ds(self) -> u8 {
        self.obj().ds
    }
    /// `obj->to_h`
    pub fn to_h(self) -> i16 {
        self.obj().to_h
    }
    /// `obj->to_d`
    pub fn to_d(self) -> i16 {
        self.obj().to_d
    }
    /// `obj->to_a`
    pub fn to_a(self) -> i16 {
        self.obj().to_a
    }
    /// `obj->modifiers`
    pub fn modifiers(self) -> [i16; 16] {
        self.obj().modifiers
    }
    /// `obj->el_info`
    pub fn el_info(self) -> [element_info; 25] {
        self.obj().el_info
    }

    /// `obj->known`, if not NULL.
    pub fn known(self) -> Option<GameObject<'a>> {
        let k = self.obj().known;
        (!k.is_null()).then_some(GameObject(k, PhantomData))
    }

    /// `object_fully_known(obj)`
    pub fn fully_known(self) -> bool {
        // SAFETY: reads the live object (and its known version) only.
        unsafe { crate::headers::obj_knowledge_h::object_fully_known(self.0) }
    }
    /// `object_runes_known(obj)`
    pub fn runes_known(self) -> bool {
        // SAFETY: reads the live object (and its known version) only.
        unsafe { crate::headers::obj_knowledge_h::object_runes_known(self.0) }
    }
    /// `object_flavor_is_aware(obj)` (the object must have a kind).
    pub fn flavor_is_aware(self) -> bool {
        // SAFETY: reads the object's kind only.
        unsafe { crate::headers::obj_knowledge_h::object_flavor_is_aware(self.0) }
    }
    /// `object_flags_known(obj, flags)`
    pub fn flags_known(self) -> [u8; OF_SIZE] {
        let mut f = [0u8; OF_SIZE];
        // SAFETY: reads the live object (C dereferences `obj->known`, as
        // here); writes exactly OF_SIZE bytes into f.
        unsafe { crate::headers::obj_util_h::object_flags_known(self.0, f.as_mut_ptr()) };
        f
    }
    /// `object_weight_one(obj)`
    pub fn weight_one(self) -> i16 {
        // SAFETY: reads the live object and the curse table only.
        unsafe { crate::headers::obj_util_h::object_weight_one(self.0) }
    }

    /// `obj->kind->kidx`
    pub fn kind_kidx(self) -> u32 {
        self.kind().kidx
    }
    /// `obj->kind->level`
    pub fn kind_level(self) -> i32 {
        self.kind().level
    }
    /// `obj->kind->cost`
    pub fn kind_cost(self) -> i32 {
        self.kind().cost
    }
    /// `randcalc(obj->kind->time, 0, MINIMISE)` (draws no random numbers).
    pub fn kind_time_min(self) -> i32 {
        let t = self.kind().time;
        // SAFETY: pure arithmetic on a copied value; MINIMISE uses no RNG.
        unsafe { crate::headers::z_rand_h::randcalc(t, 0, crate::headers::z_rand_h::MINIMISE) }
    }

    /// `obj->curses[0 .. curse_max].power`, or `None` for NULL `curses`.
    pub fn curse_powers(self) -> Option<Vec<i32>> {
        let p = self.obj().curses;
        if p.is_null() {
            return None;
        }
        let n = usize::from(z_info().curse_max);
        // SAFETY: a non-NULL curses array has z_info->curse_max entries.
        let c = unsafe { std::slice::from_raw_parts(p, n) };
        Some(c.iter().map(|c| c.power).collect())
    }
    /// `obj->slays[0 .. slay_max]`, or `None` for NULL `slays`.
    pub fn slays(self) -> Option<Vec<bool>> {
        let p = self.obj().slays;
        if p.is_null() {
            return None;
        }
        let n = usize::from(z_info().slay_max);
        // SAFETY: a non-NULL slays array has z_info->slay_max entries.
        Some(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
    /// `obj->brands[0 .. brand_max]`, or `None` for NULL `brands`.
    pub fn brands(self) -> Option<Vec<bool>> {
        let p = self.obj().brands;
        if p.is_null() {
            return None;
        }
        let n = usize::from(z_info().brand_max);
        // SAFETY: a non-NULL brands array has z_info->brand_max entries.
        Some(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
    /// `obj->activation->index`, or `None` for no activation.
    pub fn activation_index(self) -> Option<i32> {
        let a = self.obj().activation;
        // SAFETY: a non-NULL activation points into the activation list,
        // which lives for the game.
        (!a.is_null()).then(|| unsafe { (*a).index })
    }
    /// `obj->artifact->aidx`, or `None` for no artifact.
    pub fn artifact_aidx(self) -> Option<u32> {
        let a = self.obj().artifact;
        // SAFETY: a non-NULL artifact points into a_info (lives for the game).
        (!a.is_null()).then(|| unsafe { (*a).aidx })
    }
    /// `obj->ego->eidx`, or `None` for no ego.
    pub fn ego_eidx(self) -> Option<u32> {
        let e = self.obj().ego;
        // SAFETY: a non-NULL ego points into e_info (lives for the game).
        (!e.is_null()).then(|| unsafe { (*e).eidx })
    }
}

/// An artifact (`struct artifact`).
pub type Artifact = crate::headers::object_h::artifact;

/// A copy of `a_info[aidx]` (panics for `aidx >= a_max`; see "Engine
/// tables": randart generation rewrites the table).
pub fn artifact(aidx: usize) -> Artifact {
    assert!(aidx < usize::from(z_info().a_max), "artifact {aidx} out of range");
    // SAFETY: a_info is allocated with z_info->a_max entries when the game
    // data is loaded, before any Borg code runs, and lives for the game
    // (index checked); copied at once, no reference is kept.
    unsafe { *crate::headers::object_h::a_info.add(aidx) }
}

/// An ego item type (`struct ego_item`).
pub type EgoItem = crate::headers::object_h::ego_item;

/// A copy of `e_info[eidx]` (panics for `eidx >= e_max`; see "Engine
/// tables": `everseen` changes while the game runs).
pub fn ego(eidx: usize) -> EgoItem {
    assert!(eidx < usize::from(z_info().e_max), "ego item {eidx} out of range");
    // SAFETY: e_info is allocated with z_info->e_max entries when the game
    // data is loaded, before any Borg code runs, and lives for the game
    // (index checked); copied at once, no reference is kept.
    unsafe { *crate::headers::object_h::e_info.add(eidx) }
}

/// `curses[i].name` (i < curse_max; panics where C would read NULL).
pub fn curse_name(i: usize) -> &'static [u8] {
    assert!(i < usize::from(z_info().curse_max), "curse index out of range");
    // SAFETY: curses has z_info->curse_max entries (index checked), loaded
    // at startup and kept for the game.
    let name = unsafe { (*crate::headers::obj_curse_h::curses.add(i)).name };
    assert!(!name.is_null(), "curse {i} has no name");
    // SAFETY: a non-NULL curse name is a C string that lives for the game.
    unsafe { CStr::from_ptr(name).to_bytes() }
}

/// `(slays[i].race_flag, slays[i].multiplier)` (i < slay_max).
pub fn slay_race_flag_multiplier(i: usize) -> (i32, i32) {
    assert!(i < usize::from(z_info().slay_max), "slay index out of range");
    // SAFETY: slays has z_info->slay_max entries (index checked), loaded at
    // startup and kept for the game.
    let s = unsafe { &*crate::headers::obj_slays_h::slays.add(i) };
    (s.race_flag, s.multiplier)
}

/// `r_info[r_idx].blow[k].effect->name` (bytes), or `None` when the blow
/// has no effect (`effect == NULL`), for `k < z_info->mon_blows_max`. Unlike
/// `race_blow` this does not look at the method (borg-fight-attack.c tests
/// only the effect).
pub fn race_blow_effect_name(r_idx: usize, k: usize) -> Option<&'static [u8]> {
    assert!(k < usize::from(z_info().mon_blows_max));
    let blows = race(r_idx).blow;
    assert!(!blows.is_null(), "race {r_idx} has no blow array");
    // SAFETY: a race's blow array has z_info->mon_blows_max entries
    // (checked above), allocated when the game data is loaded and kept for
    // the game; a non-NULL effect points into the blow effect list, whose
    // names are C strings kept for the game (checked non-NULL: C would
    // pass NULL to strcmp).
    unsafe {
        let b = &*blows.add(k);
        if b.effect.is_null() {
            return None;
        }
        let name = (*b.effect).name;
        assert!(!name.is_null(), "race {r_idx} blow {k} effect has no name");
        Some(CStr::from_ptr(name).to_bytes())
    }
}

/// `(brands[i].resist_flag, brands[i].vuln_flag, brands[i].multiplier)`
/// (i < brand_max).
pub fn brand_resist_vuln_multiplier(i: usize) -> (i32, i32, i32) {
    assert!(i < usize::from(z_info().brand_max), "brand index out of range");
    // SAFETY: brands has z_info->brand_max entries (index checked), loaded
    // at startup and kept for the game.
    let b = unsafe { &*crate::headers::obj_slays_h::brands.add(i) };
    (b.resist_flag, b.vuln_flag, b.multiplier)
}

/// `brands[i].name` (i < brand_max), for the start-up brand check's notes.
pub fn brand_name(i: usize) -> String {
    assert!(i < usize::from(z_info().brand_max), "brand index out of range");
    // SAFETY: brands has z_info->brand_max entries (index checked), loaded
    // at startup and kept for the game; a brand's name is a C string.
    let b = unsafe { &*crate::headers::obj_slays_h::brands.add(i) };
    if b.name.is_null() {
        return String::new();
    }
    // SAFETY: a non-NULL brand name is a NUL-terminated string.
    unsafe { std::ffi::CStr::from_ptr(b.name) }.to_string_lossy().into_owned()
}

/// `player_has_temporary_brand(player, idx)` (obj-slays.c).
pub fn player_has_temporary_brand(idx: i32) -> bool {
    // SAFETY: `player` lives for the game; the callee only reads the
    // player's timed effects and the brand list.
    unsafe { crate::headers::obj_slays_h::player_has_temporary_brand(crate::headers::player_h::player, idx) }
}

/// `player_has_temporary_slay(player, idx)` (obj-slays.c).
pub fn player_has_temporary_slay(idx: i32) -> bool {
    // SAFETY: as player_has_temporary_brand.
    unsafe { crate::headers::obj_slays_h::player_has_temporary_slay(crate::headers::player_h::player, idx) }
}

/// `get_angle_to_grid[y][x]` (generate.c, 41x41); panics out of range.
pub fn get_angle_to_grid(y: usize, x: usize) -> u8 {
    // SAFETY: a constant table of the engine (declared with its C size);
    // nothing writes it.
    unsafe { headers::generate_h::get_angle_to_grid[y][x] }
}

/// `lookup_obj_property(OBJ_PROPERTY_FLAG, flag)->power`, or `None` where
/// the lookup gives NULL.
pub fn obj_flag_power(flag: i32) -> Option<i32> {
    // SAFETY: the property list is loaded at startup; the result is NULL
    // or an entry of it.
    unsafe {
        let p = crate::headers::obj_properties_h::lookup_obj_property(
            crate::headers::obj_properties_h::OBJ_PROPERTY_FLAG as i32,
            flag,
        );
        (!p.is_null()).then(|| (*p).power)
    }
}

/// `flag_next(flags, size, flag)` (z-bitflag.c) on a whole flag array: the
/// first set flag from `flag` on, or `FLAG_END` (0). Panics for
/// `flag < FLAG_START`: C reads before the array there (for `FLAG_END`,
/// which its comment says starts at the beginning, `FLAG_OFFSET(0)` is
/// `SIZE_MAX / 8` stored in an `int`, i.e. -1). A start past the last flag
/// reads nothing and gives `FLAG_END`, as in C.
///
/// A transcription of the C loop (no FFI call): `for (f = flag; f <
/// FLAG_MAX(size); f++) if (flags[FLAG_OFFSET(f)] & FLAG_BINARY(f)) return
/// f;`. From `flag >= FLAG_START` every offset is inside the array.
pub fn flag_next(flags: &[u8], flag: i32) -> i32 {
    assert!(flag >= FLAG_START, "flag_next from flag {flag} (before FLAG_START)");
    // C's `FLAG_MAX(size)` is an `int`.
    assert!(flags.len() <= (i32::MAX as usize - 1) / 8, "flag set too large");
    let max_flags = (flags.len() * 8) as i32 + FLAG_START;
    (flag..max_flags)
        .find(|&f| {
            let f0 = (f - FLAG_START) as usize;
            flags[f0 / 8] & (1 << (f0 % 8)) != 0
        })
        .unwrap_or(FLAG_END)
}

/// The effects of `k_info[kind]` as `(index, subtype)`, in list order
/// (following `next` until NULL).
pub fn kind_effects(kind: usize) -> Vec<(u16, i32)> {
    let mut out = Vec::new();
    let mut e = self::kind(kind).effect;
    while !e.is_null() {
        // SAFETY: effects form a NULL-terminated list loaded at startup.
        unsafe {
            out.push(((*e).index, (*e).subtype));
            e = (*e).next;
        }
    }
    out
}

/// Mean loaded kind values for an explicitly hypothetical catalogue item.
pub fn kind_value_average(value: crate::headers::z_rand_h::random_value) -> i32 {
    // SAFETY: pure arithmetic; AVERAGE does not roll RNG.
    unsafe { crate::headers::z_rand_h::randcalc(value, 0, crate::headers::z_rand_h::AVERAGE) }
}

/// Loaded rod cooldown, evaluated without drawing random numbers.
pub fn kind_recharge_average(kind: usize) -> i32 {
    // SAFETY: kind data lives for the game; AVERAGE draws no RNG values.
    unsafe { crate::headers::z_rand_h::randcalc(self::kind(kind).time, 0, crate::headers::z_rand_h::AVERAGE) }
}

/// Average effect magnitudes, read without advancing the game's RNG.
/// The list and dice expressions belong to immutable loaded kind data.
pub fn kind_effect_values(kind: usize, level: i32) -> Vec<(u16, i32, i64)> {
    effect_values(self::kind(kind).effect, level)
}

pub fn spell_effect_values(index: i32, level: i32) -> Vec<(u16, i32, i64)> {
    effect_values(spell_by_index_ref(index).effect, level)
}

pub(crate) fn activation_effect_values(index: i32, kind: usize, level: i32) -> Vec<(u16, i32, i64)> {
    // SAFETY: the loaded activation array is a linked catalogue. The index
    // being looked up is from known equipment, and each effect is read only.
    unsafe {
        let mut act = crate::headers::object_h::activations.add(1);
        while !act.is_null() {
            if (*act).index == index { return effect_values((*act).effect, level); }
            act = (*act).next;
        }
    }
    kind_effect_values(kind, level)
}

fn effect_values(mut e: *const crate::headers::object_h::effect, level: i32) -> Vec<(u16, i32, i64)> {
    let mut out = Vec::new();
    while !e.is_null() {
        // SAFETY: same loaded NULL-terminated list as kind_effects; AVERAGE
        // evaluates bound dice expressions without rolling random numbers.
        unsafe {
            let mut value = crate::headers::z_rand_h::random_value { base: 0, dice: 0, sides: 0, m_bonus: 0 };
            let mut amount = if (*e).dice.is_null() { 0 } else {
                crate::headers::z_dice_h::dice_evaluate((*e).dice, level,
                    crate::headers::z_rand_h::AVERAGE, &mut value)
            };
            if u32::from((*e).index) == crate::headers::list_effects_h::EF_TIMED_DEC && (*e).other > 0 {
                amount = i32::from(player_timed((*e).subtype as u32)) / (*e).other;
            }
            out.push(((*e).index, (*e).subtype, i64::from(amount)));
            e = (*e).next;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Floor objects and object kinds (borg-flow-take.c)

/// `k_info[kidx].base->name` (bytes up to the NUL), or `None` when the
/// kind has no base (`base` is NULL). Panics for `kidx >= z_info->k_max`.
pub fn kind_base_name(kidx: usize) -> Option<&'static [u8]> {
    let base = self::kind(kidx).base;
    // SAFETY: a non-NULL kind base points into kb_info, which (with its
    // names) lives for the game.
    (!base.is_null()).then(|| c_bytes(unsafe { (*base).name }))
}

/// `tval_is_book_k(&k_info[kidx])`.
pub fn tval_is_book_k(kidx: usize) -> bool {
    let k = kind_ptr(kidx);
    // SAFETY: k points into k_info (index checked by kind_ptr); the callee only
    // reads the kind's tval.
    unsafe { crate::headers::obj_tval_h::tval_is_book_k(k) }
}

/// An object lying on the floor of the current level (an entry of a
/// grid's object pile). Opaque: the pointer stays on the FFI side
/// (`engine`). The pile only changes while the game runs; the handle is
/// bound to the borrow of the state's `access` token (see "Engine object
/// handles").
#[derive(Clone, Copy)]
pub struct FloorObject<'a>(*mut crate::headers::object_h::object, PhantomData<&'a Access>);

impl<'a> FloorObject<'a> {
    /// `quark_str(obj->note)` when the object has a note (`obj->note`
    /// non-zero), as bytes. The slice lives as long as the handle's
    /// `access` borrow (#1483): z-quark.c:quarks_free frees every quark
    /// when a game ends.
    pub fn note(self) -> Option<&'a [u8]> {
        // SAFETY: a live floor object while the `access` borrow lasts; a
        // non-zero quark is a valid index into the quark table. Quark
        // strings are never written or freed during a game (the table only
        // grows; a string keeps its address).
        unsafe {
            let q = (*self.0).note;
            (q != 0).then(|| c_bytes(crate::headers::z_quark_h::quark_str(q)))
        }
    }
}

impl FloorObject<'_> {
    /// A copy of `*obj->kind` (a floor object always has a kind; it points
    /// into `k_info`, which the engine writes at run time: L5).
    pub fn kind(self) -> ObjectKind {
        // SAFETY: a live floor object; its kind points into k_info, which
        // lives for the game (checked non-NULL); copied at once.
        unsafe {
            let k = (*self.0).kind;
            assert!(!k.is_null(), "floor object without a kind");
            *k
        }
    }

    /// `object_fully_known(obj)`.
    pub fn fully_known(self) -> bool {
        // SAFETY: a live floor object; the callee only reads it.
        unsafe { crate::headers::obj_knowledge_h::object_fully_known(self.0) }
    }

    /// `(obj->to_a, obj->to_h, obj->to_d)`.
    pub fn to_ahd(self) -> (i16, i16, i16) {
        // SAFETY: a live floor object (plain field reads).
        unsafe { ((*self.0).to_a, (*self.0).to_h, (*self.0).to_d) }
    }

    /// `obj->pval`.
    pub fn pval(self) -> i16 {
        // SAFETY: a live floor object (plain field read).
        unsafe { (*self.0).pval }
    }

    /// borg-reborn-rs (#1667, review of efb36e1): `obj->known->number`, the
    /// copies the player last saw in the pile (obj-knowledge.c:object_see
    /// copies `obj->number` on sight; a sensed object has none known yet).
    pub fn known_number(self) -> Option<u8> {
        // SAFETY: a live floor object; `known` is NULL or a live object.
        unsafe {
            let k = (*self.0).known;
            (!k.is_null()).then(|| (*k).number)
        }
    }

    /// `obj->known != NULL`.
    pub fn has_known(self) -> bool {
        // SAFETY: a live floor object (plain field read).
        unsafe { !(*self.0).known.is_null() }
    }
}

/// borg-reborn-rs (#1726): the kinds of trap a chest whose pval is `pval`
/// holds, `(physical, magic)`, as `do_cmd_disarm_chest` reads them
/// (obj-chest.c:666-675): each trap of the `chest_traps` list
/// (chest_trap.txt) whose pval bit is set, magic when its `magic` flag is.
/// Both are false for a pval of 1 or less (no trap, or disarmed).
pub fn chest_trap_kinds(pval: i32) -> (bool, bool) {
    extern "C" {
        static mut chest_traps: *mut crate::headers::object_h::chest_trap;
    }
    let (mut physical, mut magic) = (false, false);
    if pval <= 1 {
        return (physical, magic);
    }
    // SAFETY: `chest_traps` is the engine's list, built from chest_trap.txt
    // at start-up and never changed during a game; each `next` is NULL or a
    // live entry. Plain reads on the engine thread.
    unsafe {
        let mut t = core::ptr::addr_of!(chest_traps).read();
        while !t.is_null() {
            if (*t).pval & pval != 0 {
                if (*t).magic {
                    magic = true;
                } else {
                    physical = true;
                }
            }
            t = (*t).next;
        }
    }
    (physical, magic)
}

/// borg-reborn-rs (#1726, review of 1c603d18): `player->state.skills[s]`,
/// the effective skill the engine uses (player-calcs.c: the current level,
/// stats, equipment and hunger).
pub fn player_skill(s: u32) -> i32 {
    player_ref().state.skills[s as usize]
}

/// borg-reborn-rs (#1726, reviews of 1c603d18 and e26a9917): the chest the
/// engine's `D` (and Alter) at `(x, y)` acts on,
/// `chest_check(player, grid, CHEST_TRAPPED)` (obj-chest.c:425-448): the
/// first object of the pile that `ignore_item_ok` keeps and that is a
/// trapped chest (`pval > 1`) whose traps the player knows
/// (`known->pval`); its `(kidx, pval)`.
pub fn known_trapped_chest(x: i32, y: i32) -> Option<(u32, i32)> {
    use crate::headers::list_tvals_h::TV_CHEST;
    extern "C" {
        fn ignore_item_ok(
            p: *const crate::headers::player_h::player,
            obj: *const crate::headers::object_h::object,
        ) -> bool;
    }
    // SAFETY: `cave` is the current level and `player` is set up;
    // square_object checks the bounds; each object of the pile is live and
    // has a kind; `next` and `known` are NULL or live objects;
    // ignore_item_ok only reads them.
    unsafe {
        let mut o = headers::cave_h::square_object(headers::cave_h::cave, loc { x, y });
        while !o.is_null() {
            let k = (*o).known;
            if !ignore_item_ok(crate::headers::player_h::player, o)
                && u32::from((*o).tval) == TV_CHEST
                && (*o).pval > 1
                && !k.is_null()
                && (*k).pval != 0
            {
                return Some(((*(*o).kind).kidx, i32::from((*o).pval)));
            }
            o = (*o).next;
        }
    }
    None
}

/// borg-reborn-rs (#1726, reviews of 5e81e36a and 95a3d67b): whether a
/// walk into `(x, y)` turns into an Alter (`move_player`, cmd-cave.c:
/// 1058-1083): no monster there (one is attacked first), and a closed door,
/// or a disarmable trap when the player is not trap-safe (a walk does not
/// disarm then, 1309-1312), on a grid the player knows. The Alter then
/// rolls the confusion again (cmd-cave.c:958-992).
pub fn walk_alters(x: i32, y: i32) -> bool {
    if !square_in_bounds(x, y) {
        return false;
    }
    extern "C" {
        fn square_iscloseddoor(c: *mut headers::cave_h::chunk, grid: loc) -> bool;
        fn square_isknown(c: *mut headers::cave_h::chunk, grid: loc) -> bool;
    }
    let grid = loc { x, y };
    let trapsafe = player_is_trapsafe();
    // SAFETY: `cave` is the current level; the grid is in bounds; the
    // callees only read it.
    unsafe {
        let c = headers::cave_h::cave;
        (*headers::cave_h::square(c, grid)).mon <= 0
            && (square_iscloseddoor(c, grid) || (!trapsafe && headers::cave_h::square_isdisarmabletrap(c, grid)))
            && square_isknown(c, grid)
    }
}

/// borg-reborn-rs (#1726, review of e26a9917): `player_is_trapsafe(player)`
/// (player-util.c:1073-1078): a chest's trap does not go off
/// (obj-chest.c:718-724).
pub fn player_is_trapsafe() -> bool {
    extern "C" {
        #[link_name = "player_is_trapsafe"]
        fn c_player_is_trapsafe(p: *const crate::headers::player_h::player) -> bool;
    }
    // SAFETY: `player` is set up; the callee only reads it.
    unsafe { c_player_is_trapsafe(crate::headers::player_h::player) }
}

/// `borg_get_top_object(cave, loc(x, y))` (borg-flow-take.c): the first
/// object of the grid's pile that is neither ignored by the player
/// (`known->notice & OBJ_NOTICE_IGNORE`) nor of an ignored kind, or `None`.
/// An out-of-bounds grid has no pile (`square_object` checks it).
pub fn top_floor_object(access: &Access, x: i32, y: i32) -> Option<FloorObject<'_>> {
    use crate::headers::object_h::OBJ_NOTICE_IGNORE;
    check_access(access);
    // SAFETY: `cave` is the current level, valid while the game runs;
    // square_object returns NULL for a grid out of bounds (its own check,
    // kept with NDEBUG), else the head of the grid's pile (or NULL). Each
    // object of a pile is live and has a kind, and its `next` and `known`
    // pointers are NULL or live objects.
    unsafe {
        let mut o = headers::cave_h::square_object(headers::cave_h::cave, loc { x, y });
        while !o.is_null() {
            let ignored_known = !(*o).known.is_null()
                && i32::from((*(*o).known).notice) & OBJ_NOTICE_IGNORE as i32 != 0;
            if !(ignored_known || (*(*o).kind).ignore != 0) {
                break;
            }
            o = (*o).next;
        }
        (!o.is_null()).then_some(FloorObject(o, PhantomData))
    }
}


// ---------------------------------------------------------------------------
// Borg start-up (borg-init.c)

/// `do_cmd_redraw()`: redraw the whole screen (signals events: lends the
/// state).
pub fn do_cmd_redraw(st: &mut BorgState) {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_command_h::do_cmd_redraw() })
}

/// `event_signal(type)` (a message flush can wait for a key: lends the
/// state).
pub fn event_signal(st: &mut BorgState, kind: game_event_type) {
    check_event(kind);
    // SAFETY: plain call; handlers get no data, as in C; the type indexes
    // the handler table (checked).
    lend(st, || unsafe { crate::headers::game_event_h::event_signal(kind) })
}

/// `screensaver` (option.c).
pub fn screensaver() -> bool {
    // SAFETY: plain read of a bool global on the engine thread.
    unsafe { crate::headers::option_h::screensaver }
}

/// `(tile_width, tile_height)` (ui-term.c).
pub fn tile_size() -> (u8, u8) {
    // SAFETY: plain reads of two byte globals on the engine thread.
    unsafe { (crate::headers::ui_term_h::tile_width, crate::headers::ui_term_h::tile_height) }
}

/// `player->upkeep->redraw |= flags`.
pub fn player_redraw_add(flags: u32) {
    // SAFETY: `player` and its upkeep are allocated at startup and live for
    // the game; single-threaded write.
    unsafe { (*(*crate::headers::player_h::player).upkeep).redraw |= flags }
}

/// `player->opts.hitpoint_warn = v`.
pub fn set_player_hitpoint_warn(v: u8) {
    // SAFETY: `player` is allocated at startup; single-threaded write.
    unsafe { (*crate::headers::player_h::player).opts.hitpoint_warn = v }
}

/// `player_id2class(id)->name` (panics where C would read through NULL).
pub fn class_name_by_id(id: u32) -> &'static [u8] {
    // SAFETY: player_id2class returns NULL or an entry of the static class
    // list, whose name is a C string that lives for the game.
    unsafe {
        let c = crate::headers::player_h::player_id2class(id);
        assert!(!c.is_null(), "player_id2class returned NULL");
        CStr::from_ptr((*c).name).to_bytes()
    }
}

/// `ITYPE_MAX` (obj-ignore.h): the number of ignore types.
pub const ITYPE_MAX: usize = crate::headers::obj_ignore_h::ITYPE_MAX as usize;

/// `k_info[kind].ignore = v`.
pub fn set_kind_ignore(kind: usize, v: u8) {
    assert!(kind < usize::from(z_info().k_max));
    // SAFETY: k_info has z_info->k_max entries (checked); single-threaded
    // write of a byte field.
    unsafe { (*crate::headers::object_h::k_info.add(kind)).ignore = v }
}

/// `ignore_level[0 .. ITYPE_MAX]` (obj-ignore.c).
pub fn ignore_level() -> [u8; ITYPE_MAX] {
    // SAFETY: ignore_level is a static array of ITYPE_MAX bytes, declared
    // with its C length in the header (so the read stays inside the
    // static); plain copy on the engine thread.
    unsafe { *core::ptr::addr_of!(crate::headers::obj_ignore_h::ignore_level) }
}

/// `ignore_level[i] = levels[i]` for all ignore types.
pub fn set_ignore_level(levels: &[u8; ITYPE_MAX]) {
    // SAFETY: as ignore_level(); single-threaded write.
    unsafe { *core::ptr::addr_of_mut!(crate::headers::obj_ignore_h::ignore_level) = *levels }
}

/// `ego_ignore_types[ego][0 .. ITYPE_MAX]` (obj-ignore.c).
pub fn ego_ignore_types(ego: usize) -> [bool; ITYPE_MAX] {
    assert!(ego < usize::from(z_info().e_max));
    // SAFETY: ego_ignore_types has z_info->e_max rows (checked) of
    // ITYPE_MAX bools each, allocated by ignore_init() at startup.
    unsafe {
        *(*crate::headers::obj_ignore_h::ego_ignore_types.add(ego) as *const [bool; ITYPE_MAX])
    }
}

/// `ego_ignore_types[ego][i] = types[i]` for all ignore types.
pub fn set_ego_ignore_types(ego: usize, types: &[bool; ITYPE_MAX]) {
    assert!(ego < usize::from(z_info().e_max));
    // SAFETY: as ego_ignore_types(); single-threaded write.
    unsafe {
        *(*crate::headers::obj_ignore_h::ego_ignore_types.add(ego) as *mut [bool; ITYPE_MAX]) =
            *types;
    }
}

/// `ignore_birth_init()` (obj-ignore.c): reset the ignore settings.
pub fn ignore_birth_init() {
    // SAFETY: plain call on the engine thread.
    unsafe { crate::headers::obj_ignore_h::ignore_birth_init() }
}

// ---------------------------------------------------------------------------
// The Borg's ^Z command interface (borg-commands.c). The calls that can
// wait for a key (`get_com`, `get_com_ex`, `get_quantity`, `menu_select`,
// `target_set_interactive`, `screen_save`/`screen_load` (message flush),
// `project` (display events)) lend the caller's state (see `enter`).

/// `player->grid`
pub fn player_grid() -> loc {
    player_ref().grid
}

/// `player->depth`. borg-reborn-rs (#208): the errands' depth.
pub fn player_depth() -> i32 {
    i32::from(player_ref().depth)
}

/// Destination of an automatic Recall from town.
pub(crate) fn town_recall_destination() -> Option<i32> {
    use crate::headers::list_options_h::{OPT_birth_force_descend, OPT_birth_levels_persist};
    use crate::headers::player_h::player;

    let live = player_ref();
    // player_get_recall_depth() prompts only after visiting the dungeon
    // and when descent is optional. The Borg has no handler for that prompt.
    if live.max_depth > 0
        && player_opt(OPT_birth_levels_persist)
        && !player_opt(OPT_birth_force_descend)
    {
        return None;
    }

    extern "C" {
        fn player_set_recall_depth(p: *mut player);
    }

    // game-world.c:process_world() calls this before a Recall from town.
    // SAFETY: player-util.c:player_set_recall_depth():79-93 writes only
    // recall_depth. Its quest checks only read the original quest data.
    let mut snapshot = *live;
    unsafe { player_set_recall_depth(&mut snapshot) };
    Some(i32::from(snapshot.recall_depth))
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn set_test_recall_depths(max_depth: i16, recall_depth: i16) {
    // SAFETY: test-only setup on the engine thread after birth.
    unsafe {
        let player = crate::headers::player_h::player;
        (*player).max_depth = max_depth;
        (*player).recall_depth = recall_depth;
    }
}

/// `player->opts.lazymove_delay`
pub fn player_lazymove_delay() -> u8 {
    player_ref().opts.lazymove_delay
}

/// `player->opts.lazymove_delay = v`
pub fn set_player_lazymove_delay(v: u8) {
    // SAFETY: `player` is allocated at startup; single-threaded write.
    unsafe { (*crate::headers::player_h::player).opts.lazymove_delay = v }
}

/// `player->opts.delay_factor`
pub fn player_delay_factor() -> u8 {
    player_ref().opts.delay_factor
}

/// `player->opts.delay_factor = v`
pub fn set_player_delay_factor(v: u8) {
    // SAFETY: `player` is allocated at startup; single-threaded write.
    unsafe { (*crate::headers::player_h::player).opts.delay_factor = v }
}

/// `Term_save()`
pub fn term_save() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_save();
    }
}

/// `Term_load()`
pub fn term_load() {
    // SAFETY: plain call on the active term (with no saved screen it
    // loads a blank one).
    unsafe {
        crate::headers::ui_term_h::Term_load();
    }
}

/// Switch the Borg selected by the shared Ctrl-Z prompt.
pub fn switch_borg() {
    extern "C" {
        fn borg_switch_selection();
    }
    // SAFETY: a call on the engine thread with no arguments.
    unsafe { borg_switch_selection() }
}

/// `Term_flush()`: discard pending keypresses.
pub fn term_flush() {
    // SAFETY: plain call on the active term.
    unsafe {
        crate::headers::ui_term_h::Term_flush();
    }
}

/// `target_okay()`
pub fn target_okay() -> bool {
    // SAFETY: plain call; reads the target and the current level.
    unsafe { crate::headers::target_h::target_okay() }
}

/// `target_get(&grid)`
pub fn target_get() -> loc {
    let mut l = loc { x: 0, y: 0 };
    // SAFETY: out-pointer to a local.
    unsafe { crate::headers::target_h::target_get(&mut l) };
    l
}

/// `get_com(prompt, &cmd)`: the result and the key as the C `char`
/// (byte). Waits for a key (lends the state).
pub fn get_com(st: &mut BorgState, prompt: &CStr) -> (bool, u8) {
    let mut cmd: c_char = 0;
    // SAFETY: valid prompt and out-pointer to a local.
    let r = lend(st, || unsafe { crate::headers::game_input_h::get_com(prompt.as_ptr(), &mut cmd) });
    (r, cmd as u8)
}

/// `get_com_ex(prompt, &ke)`; the event itself is dropped. Waits for a
/// key (lends the state).
pub fn get_com_ex(st: &mut BorgState, prompt: &CStr) -> bool {
    // SAFETY: ui_event is plain data (zeroed = EVT_NONE); valid prompt and
    // out-pointer to a local.
    lend(st, || unsafe {
        let mut ke: crate::headers::ui_event_h::ui_event = core::mem::zeroed();
        crate::headers::ui_input_h::get_com_ex(prompt.as_ptr(), &mut ke)
    })
}

/// `get_quantity(prompt, max)`. Waits for keys (lends the state).
pub fn get_quantity(st: &mut BorgState, prompt: &CStr, max: i32) -> i32 {
    // SAFETY: valid prompt.
    lend(st, || unsafe { crate::headers::game_input_h::get_quantity(prompt.as_ptr(), max) })
}

/// `target_set_interactive(mode, x, y, allow_pathfinding)`. Waits for
/// keys (lends the state).
pub fn target_set_interactive(st: &mut BorgState, mode: i32, x: i32, y: i32, allow_pathfinding: bool) -> bool {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_target_h::target_set_interactive(mode, x, y, allow_pathfinding) })
}

/// `print_rel(c, a, y, x)`: draw a character at a map grid (if it is on
/// the panel).
pub fn print_rel(c: u8, a: u8, y: i32, x: i32) {
    // SAFETY: plain call; the function checks the grid against the panel
    // and each map window before it draws (any x, y).
    unsafe { crate::headers::ui_map_h::print_rel(wchar_t::from(c), a, y, x) }
}

/// `prt_map()`: redraw the map.
pub fn prt_map() {
    // SAFETY: plain call on the engine thread.
    unsafe { crate::headers::ui_map_h::prt_map() }
}

/// `c_put_str(attr, s, row, col)` (no NUL in `s`).
pub fn c_put_str(attr: u8, s: &[u8], row: i32, col: i32) {
    let c = CString::new(s).expect("no NUL in term text");
    // SAFETY: c is a valid C string for the call.
    unsafe { crate::headers::ui_output_h::c_put_str(attr, c.as_ptr(), row, col) }
}

/// `screen_save()` (flushes messages, which can wait for a key: lends
/// the state).
pub fn screen_save(st: &mut BorgState) {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_output_h::screen_save() })
}

/// `screen_load()` (flushes messages, which can wait for a key: lends
/// the state).
pub fn screen_load(st: &mut BorgState) {
    // SAFETY: plain call on the engine thread.
    lend(st, || unsafe { crate::headers::ui_output_h::screen_load() })
}

/// `window_make(origin_x, origin_y, end_x, end_y)`
pub fn window_make(origin_x: i32, origin_y: i32, end_x: i32, end_y: i32) {
    // SAFETY: plain call; draws on the active term.
    unsafe { crate::headers::ui_output_h::window_make(origin_x, origin_y, end_x, end_y) }
}

/// One `display_row` call of a menu.
#[derive(Clone, Copy, Debug)]
pub struct MenuRow {
    pub oid: i32,
    pub cursor: bool,
    pub row: i32,
    pub col: i32,
    pub width: i32,
}

/// The row display of the menu shown by `Menu::select` (lifetime erased;
/// only set while `select` runs).
static mut MENU_DISPLAY: Option<*mut dyn FnMut(MenuRow)> = None;

unsafe extern "C" fn menu_display_row(
    _menu: *mut crate::headers::ui_menu_h::menu,
    oid: core::ffi::c_int,
    cursor: bool,
    row: core::ffi::c_int,
    col: core::ffi::c_int,
    width: core::ffi::c_int,
) {
    let f = MENU_DISPLAY.expect("menu row drawn outside Menu::select");
    (*f)(MenuRow { oid, cursor, row, col, width });
}

/// The row functions of a Borg menu: only `display_row`, as the
/// `menu_iter`s of borg-commands.c.
static MENU_ITER: crate::headers::ui_menu_h::menu_iter = crate::headers::ui_menu_h::menu_iter {
    get_tag: None,
    valid_row: None,
    display_row: Some(menu_display_row),
    row_handler: None,
    resize: None,
};

/// A scrolling menu (`menu_new(MN_SKIN_SCROLL, iter)`). As in C it is
/// never freed.
pub struct Menu(*mut crate::headers::ui_menu_h::menu);

impl Menu {
    /// `menu_new(MN_SKIN_SCROLL, &iter)`
    pub fn new_scroll() -> Menu {
        // SAFETY: MENU_ITER is a static that outlives the menu.
        let m = unsafe {
            crate::headers::ui_menu_h::menu_new(crate::headers::ui_menu_h::MN_SKIN_SCROLL, &MENU_ITER)
        };
        assert!(!m.is_null());
        Menu(m)
    }

    /// `menu_setpriv(m, count, data)`. The private data is never read
    /// (the row display does not use it); a pointer to the row functions
    /// is stored.
    pub fn setpriv(&mut self, count: i32) {
        // SAFETY: live menu; the data pointer is only stored.
        unsafe {
            crate::headers::ui_menu_h::menu_setpriv(
                self.0,
                count,
                &MENU_ITER as *const _ as *mut core::ffi::c_void,
            )
        }
    }

    /// `menu_layout(m, &area)`
    pub fn layout(&mut self, area: crate::headers::ui_output_h::region) -> bool {
        // SAFETY: live menu; the region is read during the call.
        unsafe { crate::headers::ui_menu_h::menu_layout(self.0, &area) }
    }

    /// `menu_select(m, notify, popup)`: the type of the returned event.
    /// `display` draws a row (the `display_row` of the C iterator).
    /// Waits for keys (lends the state; `display` cannot use it).
    pub fn select(
        &mut self,
        st: &mut BorgState,
        notify: i32,
        popup: bool,
        display: &mut dyn FnMut(MenuRow),
    ) -> ui_event_type {
        let p: *mut (dyn FnMut(MenuRow) + '_) = display;
        // SAFETY: the pointer is only used by menu_display_row while this
        // call runs (restored before returning), so the erased lifetime is
        // never outlived; engine thread only.
        lend(st, || unsafe {
            let saved = MENU_DISPLAY;
            MENU_DISPLAY = Some(core::mem::transmute::<
                *mut (dyn FnMut(MenuRow) + '_),
                *mut (dyn FnMut(MenuRow) + 'static),
            >(p));
            let ev = crate::headers::ui_menu_h::menu_select(self.0, notify, popup);
            MENU_DISPLAY = saved;
            ev.type_0
        })
    }

    /// `m->cursor`
    pub fn cursor(&self) -> i32 {
        // SAFETY: live menu.
        unsafe { (*self.0).cursor }
    }
}

/// The projections the Borg's `^Z` targeting display draws (borg-commands.c).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Projection {
    /// `project(source_player(), 0, grid, 1, PROJ_MISSILE, PROJECT_BEAM, 0, 0, NULL)`
    Beam,
    /// `project(source_player(), 10, grid, 50, PROJ_MISSILE, PROJECT_ARC, 60, 4, NULL)`
    Arc,
}

/// `project(source_player(), rad, loc(x, y), dam, typ, flg, arc,
/// diameter, NULL)` with the arguments of one of the Borg's projections.
/// `project` has preconditions it does not check (`typ` indexes the
/// projection table, the blast fits its 256-grid arrays, the path stays
/// on the level), so only these two fixed shapes are offered, at a grid in
/// bounds (panics otherwise). Signals display events (lends the state).
pub fn project_from_player(st: &mut BorgState, shape: Projection, x: i32, y: i32) -> bool {
    use crate::headers::list_elements_h::PROJ_MISSILE;
    use crate::headers::project_h::{PROJECT_ARC, PROJECT_BEAM};
    let (rad, dam, flg, degrees_of_arc, diameter_of_source) = match shape {
        Projection::Beam => (0, 1, PROJECT_BEAM as i32, 0, 0),
        Projection::Arc => (10, 50, PROJECT_ARC as i32, 60, 4),
    };
    let typ = PROJ_MISSILE as i32;
    assert!(square_in_bounds(x, y), "projection target out of bounds");
    // SAFETY: a NULL object is allowed; the type is a projection, the
    // radius and arc are the Borg's (an arc of radius 10 and 60 degrees,
    // or a beam: within the 256 grids), and the path runs between two
    // grids of the level (the player's and the checked target).
    lend(st, || unsafe {
        crate::headers::project_h::project(
            crate::headers::source_h::source_player(),
            rad,
            loc { x, y },
            dam,
            typ,
            flg,
            degrees_of_arc,
            diameter_of_source,
            core::ptr::null(),
        )
    })
}

/// `SQUARE_SIZE`: bytes in a square's info flags.
pub const SQUARE_SIZE: usize = (crate::headers::cave_h::SQUARE_MAX as usize).div_ceil(8);

/// `square(cave, loc(x, y))->feat`; panics out of bounds (the engine's
/// assert is compiled out).
pub fn square_feat(x: i32, y: i32) -> u8 {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { (*headers::cave_h::square(headers::cave_h::cave, loc { x, y })).feat }
}

/// `square(cave, loc(x, y))->info` (`SQUARE_SIZE` bytes); panics out of
/// bounds.
pub fn square_info(x: i32, y: i32) -> [u8; SQUARE_SIZE] {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds and its
    // info points at SQUARE_SIZE bytes.
    unsafe {
        let sq = headers::cave_h::square(headers::cave_h::cave, loc { x, y });
        *((*sq).info as *const [u8; SQUARE_SIZE])
    }
}

/// `f_info[feat].name` (feat < FEAT_MAX; panics on a NULL name, where C
/// would crash in `c_put_str`).
pub fn feat_name(feat: i32) -> &'static [u8] {
    assert!((0..crate::headers::cave_h::FEAT_MAX as i32).contains(&feat), "feature out of range");
    // SAFETY: f_info has FEAT_MAX entries (index checked), loaded at
    // startup and kept for the game.
    let name = unsafe { (*crate::headers::cave_h::f_info.add(feat as usize)).name };
    assert!(!name.is_null(), "feature without a name");
    // SAFETY: a non-NULL game data string.
    unsafe { CStr::from_ptr(name).to_bytes() }
}

/// `k_info[kidx].name` as `%s` prints it (NULL prints as "").
pub fn kind_name_or_empty(kidx: usize) -> &'static [u8] {
    c_bytes(self::kind(kidx).name)
}

/// `a_info[aidx].name` as `%s` prints it (NULL prints as "").
pub fn artifact_name_or_empty(aidx: usize) -> &'static [u8] {
    c_bytes(artifact(aidx).name)
}

/// `object_flags(player->upkeep->inven[n], f)` (all zero for an empty
/// slot); `0 <= n <= pack_size` (the array has a NULL entry at
/// `pack_size`).
pub fn inven_object_flags(n: i32) -> [u8; OF_SIZE] {
    assert!((0..=i32::from(z_info().pack_size)).contains(&n), "pack slot out of range");
    let mut f = [0u8; OF_SIZE];
    // SAFETY: inven has pack_size + 1 entries (index checked); object_flags
    // accepts NULL and writes OF_SIZE bytes.
    unsafe {
        let obj = *(*player_ref().upkeep).inven.add(n as usize);
        crate::headers::obj_util_h::object_flags(obj, f.as_mut_ptr());
    }
    f
}

// ---------------------------------------------------------------------------
// Map updates (borg-update.c)

/// `cave->width`, `cave->height` of the current level.
pub fn cave_size() -> (i32, i32) {
    // SAFETY: `cave` is the current level, valid while the game runs.
    unsafe {
        let c = &*headers::cave_h::cave;
        (c.width, c.height)
    }
}

/// What `map_info()` reports about a grid (the fields the Borg reads).
#[derive(Clone, Copy, Debug)]
pub struct MapGrid {
    /// `m_idx`: the visible monster (0 = none)
    pub m_idx: u32,
    /// `f_idx`: the remembered feature (after mimics)
    pub f_idx: u32,
    /// `first_kind`: `(kidx, d_attr, d_char)` of the first visible object
    /// kind, `None` for NULL
    pub first_kind: Option<(u32, u8, wchar_t)>,
    /// `lighting` (`LIGHTING_*`). Never read: the corrected "Floors" branch
    /// of `borg_update_map` tests `square_islit()` instead.
    #[allow(dead_code)]
    pub lighting: u32,
    pub in_view: bool,
    pub is_player: bool,
    /// `g.trap && trf_has(g.trap->flags, TRF_GLYPH)`: the trap the player
    /// remembers on the grid is a glyph (better-borg-c patch 0098).
    pub glyph: bool,
}

/// `map_info(loc(x, y), &g)` (cave-map.c). It also memorizes the grid
/// when the player sees it, as in C. Panics out of bounds (the engine's
/// asserts are compiled out).
pub fn map_info(x: i32, y: i32) -> MapGrid {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    let mut g = headers::cave_h::grid_data {
        m_idx: 0,
        f_idx: 0,
        first_kind: core::ptr::null_mut(),
        trap: core::ptr::null_mut(),
        multiple_objects: false,
        unseen_object: false,
        unseen_money: false,
        lighting: 0,
        in_view: false,
        is_player: false,
        hallucinate: false,
    };
    // SAFETY: the grid is in bounds (checked); map_info fills every field
    // the Borg reads; first_kind is NULL or an object kind of the game
    // data, which lives for the game. g.trap is NULL or an engine-owned
    // remembered trap, valid until the next engine mutation; copy its flag
    // before returning, without retaining any reference.
    unsafe {
        headers::cave_h::map_info(loc { x, y }, &mut g);
        MapGrid {
            m_idx: g.m_idx,
            f_idx: g.f_idx,
            first_kind: (!g.first_kind.is_null()).then(|| {
                let k = &*g.first_kind;
                (k.kidx, k.d_attr, k.d_char)
            }),
            lighting: g.lighting,
            in_view: g.in_view,
            is_player: g.is_player,
            glyph: !g.trap.is_null()
                && flag_has(&(*g.trap).flags, headers::list_trap_flags_h::TRF_GLYPH as i32),
        }
    }
}

/// `square(cave, loc(x, y))->trap` is set and the (first) trap on the grid
/// is a glyph: `trf_has(trap_info[...->t_idx].flags, TRF_GLYPH)`. False
/// without a trap, where better-borg-c patch 0098 reads through NULL (the
/// local 0098 guard). Panics out of bounds or for a bad trap index.
pub fn square_trap_is_glyph(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level and the grid is in bounds; the
    // square's trap pointer is NULL or an engine-owned trap; trap_info has
    // z_info->trap_max entries (index checked); the kind's flag array is
    // copied.
    unsafe {
        let sq = headers::cave_h::square(headers::cave_h::cave, loc { x, y });
        trap_head_is_glyph((*sq).trap, |t_idx| {
            assert!(t_idx < usize::from(z_info().trap_max), "trap index out of range");
            let flags = (*headers::trap_h::trap_info.add(t_idx)).flags;
            flag_has(&flags, headers::list_trap_flags_h::TRF_GLYPH as i32)
        })
    }
}

/// The local 0098 guard: whether the trap list head `trap` (the cave's
/// `square(cave, loc)->trap`) is a glyph, where `kind_is_glyph(t_idx)` reads
/// the trap kind. False for a NULL head, without reading any kind.
///
/// # Safety
/// `trap` must be NULL or point to a valid trap.
unsafe fn trap_head_is_glyph(
    trap: *const headers::trap_h::trap,
    kind_is_glyph: impl FnOnce(usize) -> bool,
) -> bool {
    if trap.is_null() {
        return false;
    }
    // SAFETY: non-null, valid by the caller's contract.
    kind_is_glyph(usize::from(unsafe { (*trap).t_idx }))
}

/// `square_shopnum(cave, loc(x, y))`: the store of a shop entrance (-1
/// otherwise). Panics out of bounds.
pub fn square_shopnum(x: i32, y: i32) -> i32 {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { headers::cave_h::square_shopnum(headers::cave_h::cave, loc { x, y }) }
}

/// `square_isdisarmabletrap(cave, loc(x, y))`. Panics out of bounds.
pub fn square_isdisarmabletrap(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { headers::cave_h::square_isdisarmabletrap(headers::cave_h::cave, loc { x, y }) }
}

/// `square_iswebbed(cave, loc(x, y))`. Panics out of bounds.
pub fn square_iswebbed(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level; the grid is in bounds.
    unsafe { headers::cave_h::square_iswebbed(headers::cave_h::cave, loc { x, y }) }
}

// ---------------------------------------------------------------------------
// Messages (borg-messages.c)

/// A C string of game data as owned bytes, `None` for NULL.
fn opt_text(p: *const c_char) -> Option<Vec<u8>> {
    // SAFETY: non-NULL pointers passed here are game data strings that live
    // for the game.
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p).to_bytes().to_vec() })
}

/// `inkey_flag` (ui-input.c): the game is waiting for a command.
pub fn inkey_flag() -> bool {
    // SAFETY: plain read of a bool global; engine thread.
    unsafe { crate::headers::ui_input_h::inkey_flag }
}

/// `player->wizard`
pub fn player_wizard() -> bool {
    player_ref().wizard
}

/// `TERM_XTRA_NOISE` (ui-term.h): make a noise.
pub const TERM_XTRA_NOISE: i32 = 7;
/// `TERM_XTRA_DELAY` (ui-term.h): wait some milliseconds.
pub const TERM_XTRA_DELAY: i32 = 13;

/// `Term_xtra(n, v)` on the current terminal, for `TERM_XTRA_NOISE` and
/// `TERM_XTRA_DELAY` only (the ones the Borg uses; other actions, such as
/// `TERM_XTRA_EVENT`, process input; panics). The headless frontend
/// ignores the noise and does not sleep.
pub fn term_xtra(n: i32, v: i32) -> i32 {
    assert!(n == TERM_XTRA_NOISE || n == TERM_XTRA_DELAY, "Term_xtra action {n} not supported");
    // SAFETY: the active terminal is set up by the frontend; a noise or
    // delay request (checked) never waits for a key.
    unsafe { crate::headers::ui_term_h::Term_xtra(n, v) }
}

/// `square_iswarded(cave, loc(x, y))` on the current level: a glyph of
/// warding (or another protective rune) on the grid. Panics if the grid
/// is out of bounds (as `square_isvault`).
pub fn square_iswarded(x: i32, y: i32) -> bool {
    assert!(square_in_bounds(x, y), "grid out of bounds");
    // SAFETY: `cave` is the current level, valid while the game runs; the
    // grid is in bounds (checked above).
    unsafe { headers::cave_h::square_iswarded(headers::cave_h::cave, loc { x, y }) }
}

/// The texts of one level of a monster spell (`struct
/// monster_spell_level`), `None` for NULL.
pub struct SpellLevelTexts {
    pub blind_message: Option<Vec<u8>>,
    pub message: Option<Vec<u8>>,
    pub miss_message: Option<Vec<u8>>,
}

/// The monster spells (`monster_spells`, in list order): each spell's
/// `index` and the texts of its levels (in list order).
pub fn monster_spell_texts() -> Vec<(u16, Vec<SpellLevelTexts>)> {
    use crate::headers::monster_h::{monster_spell, monster_spell_level};
    let mut out = Vec::new();
    // SAFETY: `monster_spells` is parsed game data (NULL-ended lists,
    // never freed while the game runs); the nodes are only read.
    unsafe {
        let mut spell = crate::headers::monster_h::monster_spells as *const monster_spell;
        while !spell.is_null() {
            let mut levels = Vec::new();
            let mut lv = (*spell).level as *const monster_spell_level;
            while !lv.is_null() {
                levels.push(SpellLevelTexts {
                    blind_message: opt_text((*lv).blind_message),
                    message: opt_text((*lv).message),
                    miss_message: opt_text((*lv).miss_message),
                });
                lv = (*lv).next;
            }
            out.push(((*spell).index, levels));
            spell = (*spell).next;
        }
    }
    out
}

/// `pain_messages[idx].messages` (`None` for NULL); panics unless
/// `idx < z_info->mp_max`.
pub fn pain_texts(idx: usize) -> [Option<Vec<u8>>; 7] {
    assert!(idx < usize::from(z_info().mp_max), "pain index out of range");
    // SAFETY: plain read of a pointer global set up by the game's init.
    let p = unsafe { crate::headers::monster_h::pain_messages };
    assert!(!p.is_null(), "no pain messages");
    // SAFETY: `pain_messages` has `mp_max` entries (index checked) of game
    // data that live for the game.
    let pain = unsafe { &*p.add(idx) };
    core::array::from_fn(|i| opt_text(pain.messages[i]))
}

/// The blow methods (`blow_methods[0 .. z_info->blow_methods_max]`): each
/// method's `msgt` and the `act_msg` of its messages (in list order,
/// `None` for NULL).
pub fn blow_method_texts() -> Vec<(i32, Vec<Option<Vec<u8>>>)> {
    use crate::headers::mon_blows_h::blow_message;
    let n = usize::from(z_info().blow_methods_max);
    // SAFETY: plain read of a pointer global set up by the game's init.
    let base = unsafe { crate::headers::mon_blows_h::blow_methods };
    assert!(n == 0 || !base.is_null(), "no blow methods");
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        // SAFETY: `blow_methods` has `blow_methods_max` entries of parsed
        // game data (NULL-ended message lists) that live for the game.
        unsafe {
            let m = &*base.add(i);
            let mut texts = Vec::new();
            let mut msg = m.messages as *const blow_message;
            while !msg.is_null() {
                texts.push(opt_text((*msg).act_msg));
                msg = (*msg).next;
            }
            out.push((m.msgt, texts));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// The player as borg-trait.c reads it

/// `player->race`: the player's race (race list entry, set at birth).
pub fn player_race_info() -> &'static crate::headers::player_h::player_race {
    let r = player_ref().race;
    assert!(!r.is_null(), "player has no race");
    // SAFETY: `player->race` points into the race list loaded at startup
    // (set at birth, lives for the game); non-NULL (checked above). The
    // race list is only written while it is parsed (no runtime field),
    // so a `'static` shared reference never overlaps a write.
    unsafe { &*r }
}

/// `player->class`: the player's class (class list entry, set at birth).
pub fn player_class_info() -> &'static crate::headers::player_h::player_class {
    let c = player_ref().class;
    assert!(!c.is_null(), "player has no class");
    // SAFETY: `player->class` points into the class list loaded at
    // startup (set at birth, lives for the game); non-NULL (checked above).
    // The class list (with its magic) is only written while it is parsed,
    // so a `'static` shared reference never overlaps a write.
    unsafe { &*c }
}

/// The player fields that borg-trait.c reads (`borg_notice_player`,
/// `borg_notice_equipment`), copied.
#[derive(Clone, Copy, Debug)]
pub struct PlayerNotice {
    pub lev: i16,
    pub max_lev: i16,
    pub total_winner: u16,
    pub exp: i32,
    pub max_exp: i32,
    pub depth: i16,
    pub max_depth: i16,
    pub au: i32,
    pub word_recall: i16,
    pub chp: i16,
    pub mhp: i16,
    pub csp: i16,
    pub msp: i16,
    pub stat_cur: [i16; 5],
    pub stat_max: [i16; 5],
    /// `player->player_hp` (hit points per level)
    pub player_hp: [i16; 50],
    /// `player->upkeep->new_spells`
    pub new_spells: i32,
    /// `player->obj_k->modifiers` (the modifier runes the player knows)
    pub obj_k_modifiers: [i16; 16],
}

/// Read the player fields of `PlayerNotice`.
pub fn player_notice() -> PlayerNotice {
    let p = player_ref();
    assert!(!p.upkeep.is_null() && !p.obj_k.is_null(), "player not set up");
    // SAFETY: `upkeep` and `obj_k` are allocated with the player (checked
    // non-NULL above) and live for the game.
    let (new_spells, obj_k_modifiers) = unsafe { ((*p.upkeep).new_spells, (*p.obj_k).modifiers) };
    PlayerNotice {
        lev: p.lev,
        max_lev: p.max_lev,
        total_winner: p.total_winner,
        exp: p.exp,
        max_exp: p.max_exp,
        depth: p.depth,
        max_depth: p.max_depth,
        au: p.au,
        word_recall: p.word_recall,
        chp: p.chp,
        mhp: p.mhp,
        csp: p.csp,
        msp: p.msp,
        stat_cur: p.stat_cur,
        stat_max: p.stat_max,
        player_hp: p.player_hp,
        new_spells,
        obj_k_modifiers,
    }
}

/// borg-reborn-rs (review of #1565): the player knows the resistance rune
/// of `elem`: `player->obj_k->el_info[elem].res_level == 1`, what
/// `player_learn_rune` stores (`obj-knowledge.c:1300-1302`, only 0 or 1)
/// and what `equip_learn_element` (`obj-knowledge.c:2131-2140`) tests before
/// it writes its exposure marker. With the rune known, every object's known
/// resistance to `elem` is its real one.
pub fn player_knows_element_rune(elem: u32) -> bool {
    let p = player_ref();
    assert!(!p.obj_k.is_null(), "player not set up");
    assert!(elem < crate::headers::object_h::ELEM_MAX, "element out of range");
    // SAFETY: `obj_k` is allocated with the player (checked non-NULL above)
    // and lives for the game; `elem` is below ELEM_MAX (checked above).
    unsafe { (*p.obj_k).el_info[elem as usize].res_level == 1 }
}

/// `modify_stat_value(value, amount)` (player-util.c): a stat value
/// raised or lowered by `amount` points.
pub fn modify_stat_value(value: i32, amount: i32) -> i16 {
    // player-util.c, step by step as C does it; panics where C's `int`
    // arithmetic would overflow (`value += 10` past INT_MAX, `0 - amount`
    // for INT_MIN), which C leaves undefined.
    let mut value = value;
    if amount > 0 {
        for _ in 0..amount {
            if value < 18 {
                value += 1;
            } else {
                value = value.checked_add(10).expect("modify_stat_value: value overflows int");
            }
        }
    } else if amount < 0 {
        let n = 0i32.checked_sub(amount).expect("modify_stat_value: -amount overflows int");
        for _ in 0..n {
            if value >= 18 + 10 {
                value -= 10;
            } else if value > 18 {
                value = 18;
            } else if value > 3 {
                value -= 1;
            }
        }
    }
    // `return (value);` from an int to `int16_t`: gcc keeps the low 16 bits
    value as i16
}

/// `adj_str_blow[i]` (player-calcs.c); panics out of range.
pub fn adj_str_blow(i: usize) -> i32 {
    // SAFETY: a constant table of the engine; nothing writes it.
    unsafe { headers::player_calcs_h::adj_str_blow[i] }
}

/// The food levels of player-timed.c: (`PY_FOOD_WEAK`, `PY_FOOD_HUNGRY`,
/// `PY_FOOD_FULL`, `PY_FOOD_MAX`).
pub fn py_food_levels() -> (i32, i32, i32, i32) {
    use crate::headers::player_timed_h as t;
    // SAFETY: plain reads of int globals the game sets at init and never
    // changes afterwards.
    unsafe { (t::PY_FOOD_WEAK, t::PY_FOOD_HUNGRY, t::PY_FOOD_FULL, t::PY_FOOD_MAX) }
}

#[cfg(feature = "test-town-review")]
#[no_mangle]
pub extern "C" fn borg_rs_test_home_attempt(stored: bool, success: bool, kind: u32) -> u32 {
    enter(|st| crate::borg_town_live::test_home_attempt(st, stored, success, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monster_health_bar_uses_the_engines_ten_star_bands() {
        let cases = [(-1, 100, None), (0, 0, None), (0, 100, Some(1)),
                     (9, 100, Some(1)), (10, 100, Some(2)), (89, 100, Some(9)),
                     (90, 100, Some(10)), (100, 100, Some(10))];
        for (hp, max_hp, stars) in cases {
            assert_eq!(health_bar_stars(hp, max_hp), stars, "{hp}/{max_hp}");
        }
    }

    // `flag_has`/`flag_next` need no engine: these are the boundaries of
    // review finding 2 (docs/SELF-REVIEW.md F2).

    fn trap_with_index(t_idx: u8) -> headers::trap_h::trap {
        headers::trap_h::trap {
            t_idx,
            kind: core::ptr::null_mut(),
            next: core::ptr::null_mut(),
            grid: loc { x: 0, y: 0 },
            power: 0,
            timeout: 0,
            flags: [0; 2],
        }
    }

    /// The local 0098 guard: a grid whose rune is gone from the cave (NULL
    /// trap head, as after a rune is broken out of view) is not a glyph, and
    /// no trap kind is read (better-borg-c patch 0098 read through NULL).
    #[test]
    fn trap_head_is_glyph_without_a_trap_is_false() {
        // SAFETY: NULL is allowed.
        let glyph = unsafe {
            trap_head_is_glyph(core::ptr::null(), |_| panic!("kind read without a trap"))
        };
        assert!(!glyph);
    }

    #[test]
    fn trap_head_is_glyph_reads_the_head_kind() {
        let rune = trap_with_index(7);
        // SAFETY: a valid trap.
        unsafe {
            assert!(trap_head_is_glyph(&rune, |t_idx| t_idx == 7));
            assert!(!trap_head_is_glyph(&rune, |t_idx| t_idx == 3));
        }
    }

    #[test]
    fn flag_has_end_is_false_even_on_an_empty_set() {
        assert!(!flag_has(&[], FLAG_END));
        assert!(!flag_has(&[0xff], FLAG_END));
    }

    #[test]
    fn flag_has_matches_the_c_macros() {
        // FLAG_OFFSET(2) = 0, FLAG_BINARY(2) = 1 << 1
        assert!(flag_has(&[0x02], 2));
        assert!(!flag_has(&[0x02], 1));
        assert!(flag_has(&[0x01], 1));
        assert!(flag_has(&[0x80], 8));
        assert!(flag_has(&[0x00, 0x01], 9));
        assert!(flag_has(&[0x00, 0x80], 16));
        assert!(!flag_has(&[0xff, 0x7f], 16));
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_past_an_empty_set_panics() {
        // the reviewer's reproducer: C read address 0x2
        flag_has(&[], 9);
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_past_the_last_byte_panics() {
        // C read the byte after a one-byte allocation
        flag_has(&[0], 9);
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_negative_panics() {
        flag_has(&[0xff; 8], -1);
    }

    #[test]
    fn flag_next_matches_the_c_loop() {
        let f = [0b0000_0101u8, 0, 0b1000_0000];
        assert_eq!(flag_next(&f, FLAG_START), 1);
        assert_eq!(flag_next(&f, 2), 3);
        assert_eq!(flag_next(&f, 4), 24);
        assert_eq!(flag_next(&f, 25), FLAG_END);
        // a start past FLAG_MAX reads nothing
        assert_eq!(flag_next(&f, 1000), FLAG_END);
        assert_eq!(flag_next(&[], FLAG_START), FLAG_END);
    }

    #[test]
    #[should_panic(expected = "before FLAG_START")]
    fn flag_next_from_flag_end_panics() {
        // C reads flags[-1]
        flag_next(&[0xff], FLAG_END);
    }

    #[test]
    #[should_panic(expected = "before FLAG_START")]
    fn flag_next_negative_panics() {
        flag_next(&[0xff], -5);
    }

    #[test]
    #[should_panic(expected = "without the Borg state's access token")]
    fn handle_outside_an_entry_panics() {
        // no entry is running in a unit test: a token of a fresh state is
        // refused (every handle constructor checks it before it reads
        // anything of the engine)
        let st = BorgState::default();
        check_access(&st.access);
    }
}

#[cfg(test)]
mod arith_tests {
    //! `distance` and `modify_stat_value` are computed in Rust, as C does
    //! (checked against the C functions on 547,157 inputs, see
    //! docs/REVIEW-RESPONSE-821cad310.md); the inputs where C's `int`
    //! arithmetic overflows panic (second review of 821cad310, finding 2).
    use super::{distance, loc, modify_stat_value};

    #[test]
    fn values_as_c() {
        assert_eq!(distance(loc { x: 0, y: 0 }, loc { x: 3, y: 4 }), 5);
        assert_eq!(distance(loc { x: 10, y: -2 }, loc { x: -10, y: -2 }), 20);
        assert_eq!(modify_stat_value(17, 2), 28);
        assert_eq!(modify_stat_value(28, -1), 18);
        assert_eq!(modify_stat_value(20, -1), 18);
        assert_eq!(modify_stat_value(5, -3), 3);
        assert_eq!(modify_stat_value(32760, 1), 32770i32 as i16); // C's int16_t
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn distance_min_int() {
        distance(loc { x: i32::MIN, y: 0 }, loc { x: 1, y: 0 });
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn stat_max_int() {
        modify_stat_value(i32::MAX, 1);
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn stat_min_amount() {
        modify_stat_value(18, i32::MIN);
    }
}

// borg-reborn-rs (#328): keep the donor-only option outside the native ABI.
#[cfg(test)]
mod receiving_options_tests {
    #[test]
    fn standard_store_ui_does_not_read_a_donor_only_option() {
        use crate::headers::option_h::player_options;
        assert_eq!(crate::headers::option_h::OPT_MAX, 46);
        assert_eq!(std::mem::size_of::<player_options>(), 50);
        assert_eq!(std::mem::offset_of!(player_options, hitpoint_warn), 46);
        // No player/engine exists in this test: a read would fail.
        assert!(!super::player_opt(crate::headers::list_options_h::OPT_store_buy_direct));
    }
}

// borg-reborn-rs (#371): read-only authorization from the validated frontend.
// Non-harness builds retain all ordinary birth-option restrictions.
pub fn synthetic_start() -> bool {
    #[cfg(feature = "borgh")]
    {
        extern "C" {
            fn borgh_synthetic_start() -> bool;
        }
        // SAFETY: the linked headless frontend returns one immutable mode bit.
        unsafe { borgh_synthetic_start() }
    }
    #[cfg(not(feature = "borgh"))]
    {
        false
    }
}

// borg-reborn-rs (#1354): store queries for more copies than the stack holds
// answer "no" instead of aborting the game.
#[cfg(test)]
mod quantity_in_stack_tests {
    use super::quantity_in_stack;

    #[test]
    fn only_copies_the_stack_holds() {
        assert!(quantity_in_stack(1, 1));
        assert!(quantity_in_stack(3, 5));
        assert!(quantity_in_stack(5, 5));
        assert!(!quantity_in_stack(6, 5), "a stale model asks for more than the stack");
        assert!(!quantity_in_stack(0, 5));
        assert!(!quantity_in_stack(-1, 5));
        assert!(!quantity_in_stack(1, 0));
    }
}
