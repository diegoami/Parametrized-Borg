//! Execute the town plan through the existing store UI, refreshing after
//! every transaction. Default-off: the historical chooser remains control.
use crate::borg_town_home::{self, Role};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_h::{BORG_TOWN_NO_STORES, BORG_TOWN_PLAN};
use crate::borg_store::BORG_HOME;
use crate::borg_headers::borg_trait_h::BI_CDEPTH;
use crate::borg_io::{borg_keypress, borg_keypresses, borg_note, KC_ENTER};
use crate::borg_town_record::action;
use crate::borg_town_loadout::{self, Next, Swap};
use crate::borg_town_recall_loadout as recall_loadout;
use crate::borg_town_shadow::TownAction;
use crate::state::BorgState;

#[derive(Clone, PartialEq, Eq)]
struct SaleStamp {
    shop: i16,
    slot: usize,
    desc: [core::ffi::c_char; 80],
    qty: u8,
    value: i32,
}

impl SaleStamp {
    fn of(shop: i16, slot: usize, item: &crate::borg_headers::borg_item_h::borg_item) -> Self {
        Self { shop, slot, desc: item.desc, qty: item.iqty, value: item.value }
    }
    fn matches(&self, item: &crate::borg_headers::borg_item_h::borg_item) -> bool {
        self.desc == item.desc && self.qty == item.iqty && self.value == item.value
    }
}

#[derive(Clone, PartialEq, Eq)]
struct CarryContext {
    gold: i32,
    inventory: Vec<([core::ffi::c_char; 80], u8)>,
}
impl CarryContext {
    fn of(st: &BorgState) -> Self {
        Self { gold: st.borg.tr(crate::borg_headers::borg_trait_h::BI_GOLD),
            inventory: st.items.items.iter().map(|i| (i.desc, i.iqty)).collect() }
    }
    /// borg-reborn-rs (#507): every slot of `st.items.items`, the quiver
    /// included (it runs to `quiver_end()`), so an arrow purchase that
    /// merges into the quiver still counts its copies.
    fn quantity(&self) -> u32 { self.inventory.iter().map(|i| u32::from(i.1)).sum() }
}
#[derive(Clone)]
struct BuyAttempt {
    offer: SaleStamp,
    context: CarryContext,
    item: crate::borg_headers::borg_item_h::borg_item,
    keep: bool,
    home_intent: Option<HomeIntent>,
    kind_before: u32,
    /// borg-reborn-rs (#507): copies asked for at the quantity prompt; 1 outside a purchase.
    qty: i32,
}

#[derive(Clone, Copy)]
enum HomeIntent {
    Stash,
    Dispose(i16),
}

#[derive(Clone, Copy)]
struct HomeDisposal {
    item: borg_item,
    shop: i16,
    qty: i32,
    kind_before: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HomeStock {
    Kind(u32),
    Artifact(u8),
}

impl HomeStock {
    fn of(item: &borg_item) -> Self {
        if item.art_idx != 0 { Self::Artifact(item.art_idx) } else { Self::Kind(item.kind) }
    }

    fn carried(self, st: &BorgState) -> u32 {
        st.items.items.iter().filter(|item| Self::of(item) == self).map(|item| u32::from(item.iqty)).sum()
    }
}

/// borg-reborn-rs (#1399): a queued drop is not proof that the stack left
/// the pack. Settled with the sales and purchases (`settle_sale`).
#[derive(Clone, Copy)]
struct DropAttempt {
    stock: HomeStock,
    carried: u32,
    turn: i32,
    /// The Home disposal this drop serves (review of #1401): restored when
    /// the drop does not take, so the next turn retries the same variant
    /// and quantity.
    disposal: Option<HomeDisposal>,
}

/// Settle a queued drop against the copies carried now. A drop that did not
/// take is rejected for its game turn and gives back its Home disposal.
/// `true` when the drop was rejected.
fn settle_drop(live: &mut LiveState, attempt: DropAttempt, carried_now: u32) -> bool {
    if drop_took(attempt, carried_now) { return false; }
    live.rejected_drops.push((attempt.stock, attempt.turn));
    if live.disposal.is_none() { live.disposal = attempt.disposal; }
    true
}

/// A Home disposal by drop waits while its drop is rejected at this game
/// turn: `home_followup` keeps it for the next turn instead of clearing it.
fn disposal_waits(live: &LiveState, d: &HomeDisposal, turn: i32) -> bool {
    d.shop < 0 && drop_rejected_at(&live.rejected_drops, HomeStock::of(&d.item), turn)
}

/// The drop took when fewer copies are carried than when it was queued.
fn drop_took(attempt: DropAttempt, carried_now: u32) -> bool {
    carried_now < attempt.carried
}

/// A drop that made no inventory change is not sent again while the game
/// turn stands still (a refused drop costs no game time).
fn drop_rejected_at(rejected: &[(HomeStock, i32)], stock: HomeStock, turn: i32) -> bool {
    rejected.iter().any(|&(s, t)| s == stock && t == turn)
}

struct HomeMove {
    stock: HomeStock,
    stored: bool,
    carried: u32,
}

fn carried_kind(st: &BorgState, kind: u32) -> u32 {
    count_kind(&st.items.items, kind)
}

fn count_kind(items: &[crate::borg_headers::borg_item_h::borg_item], kind: u32) -> u32 {
    items.iter().filter(|i| i.kind == kind).map(|i| u32::from(i.iqty)).sum()
}

fn copy_limit(limit: i32, tval: u8, kind: u32) -> Option<u32> {
    use crate::headers::list_tvals_h::{TV_ARROW, TV_BOLT, TV_SHOT};
    (limit > 0 && kind > 0 && !matches!(u32::from(tval), TV_ARROW | TV_BOLT | TV_SHOT))
        .then_some(limit as u32)
}

fn excess_copies(items: &[crate::borg_headers::borg_item_h::borg_item], item: &crate::borg_headers::borg_item_h::borg_item, limit: i32) -> u32 {
    copy_limit(limit, item.tval, item.kind).map_or(0, |cap|
        count_kind(items, item.kind).saturating_sub(cap).min(u32::from(item.iqty)))
}

fn configured_limit(st: &BorgState) -> i32 {
    st.cfg(crate::borg_headers::borg_h::BORG_TOWN_MAX_NON_MISSILE_COPIES)
}

pub fn acquisition_room(st: &BorgState, tval: u8, kind: u32) -> i32 {
    copy_limit(configured_limit(st), tval, kind)
        .map_or(i32::MAX, |limit| limit.saturating_sub(carried_kind(st, kind)) as i32)
}

pub(crate) fn home_at_limit(st: &BorgState, item: &crate::borg_headers::borg_item_h::borg_item) -> bool {
    let limit = crate::borg_town_utility::home_stack_limit();
    limit > 0 && item.aware && crate::borg_town_utility::home_limited_kind(item.tval)
        && st.store.shops[BORG_HOME].ware.iter()
            .filter(|ware| ware.iqty > 0 && ware.kind == item.kind).count() >= limit
}

/// borg-reborn-rs (#1241): known Home excess can clear in one transaction.
pub(crate) fn batch_home_disposal(st: &BorgState, item: &borg_item) -> bool {
    home_at_limit(st, item) || crate::borg_town_capability::unwanted_home_item(st, item)
        || unsuitable_home_overflow(st, item)
}

fn unsuitable_home_overflow(st: &BorgState, item: &borg_item) -> bool {
    if !borg_town_home::enabled(st) {
        return false;
    }
    let role = borg_town_home::classify(st, item, false, 0);
    role == Role::Reject || role.common()
}

pub(crate) fn home_buy_available(st: &BorgState) -> bool {
    // #1446: a gate reserve tops a kind up a copy at a time until its target.
    !st.think.town_live.reserve_bought || crate::borg_town_gate_reserve::active(st)
}

/// Rereview of #1479: the copies of `kind` a Home purchase this visit has just
/// carried out and the stash step is about to store (`stash_qty`), if any.
pub(crate) fn pending_stash(st: &BorgState, kind: u32) -> Option<i32> {
    let live = &st.think.town_live;
    (live.stash == Some(kind)).then(|| live.stash_qty.max(1))
}

pub(crate) fn home_kind_cleared(st: &BorgState, kind: u32) -> bool {
    st.think.town_live.cleared_kinds.contains(&kind)
}

fn overflow_action(st: &BorgState) -> Option<TownAction> {
    let limit = configured_limit(st);
    if limit <= 0 { return None; }
    let pack = st.items.items.iter().take(crate::borg_item::inven_wield() as usize);
    let excess: Vec<_> = pack.enumerate().rev().filter_map(|(slot, item)| {
        let quantity = excess_copies(&st.items.items, item, limit);
        // #1315 (second review of #1324): the active swap stack keeps one
        // copy carried, where the swap notice looks for it.
        let quantity = if crate::borg_junk::is_swap(st, slot as i32) {
            quantity.min(u32::from(item.iqty).saturating_sub(1))
        } else { quantity };
        (quantity > 0).then_some((slot, item, quantity as i32))
    }).collect();
    // Try Home even when it has no empty slot. A matching partial stack
    // may still take some or all of the excess.
    for shop in std::iter::once(BORG_HOME).chain(0..BORG_HOME) {
        for &(slot, item, excess) in &excess {
            if shop == BORG_HOME && (home_at_limit(st, item)
                || crate::borg_town_capability::unwanted_home_item(st, item) || unsuitable_home_overflow(st, item)) { continue; }
            if sale_rejected(st, shop as i16, item) { continue; }
            if shop != BORG_HOME && !crate::borg_store_sell::borg_store_buys(item, shop as i32) { continue; }
            let excess = if shop == BORG_HOME { excess }
                else { crate::borg_store_sell::disposable_book_quantity(st, item, excess) };
            let Some(native) = crate::engine::inven_object(&st.access, slot) else { continue; };
            let Some(quantity) = (1..=excess).rev().find(|&n| native.store_accepts_quantity(shop, n)) else { continue; };
            let code = if shop == BORG_HOME { action::STORE } else { action::SELL };
            return Some(TownAction { code, at: [shop as i64, slot as i64, i64::from(quantity), 0] });
        }
    }
    None
}

impl HomeMove {
    fn pending(st: &BorgState, a: TownAction) -> Option<Self> {
        let (item, stored) = match a.code {
            action::STORE => (st.items.items.get(a.at[1] as usize)?, true),
            action::TAKE_HOME | action::DROP_HOME => (st.store.shops[BORG_HOME].ware.get(a.at[1] as usize)?, false),
            _ => return None,
        };
        let stock = HomeStock::of(item);
        Some(Self { stock, stored, carried: stock.carried(st) })
    }
}

// borg-reborn-rs (#1239): execute the wear command after the store closes.
// Keep the UI-only wear step outside the replayable purchase plan.
const WEAR_FOR_DEPARTURE: i64 = -2;
const DROP_SURPLUS: i64 = -4;
const WEAR_UPGRADE: i64 = -5;

/// #1316: Home backups that add a missing protection do not count against
/// `junk_gear_alternatives`.
pub(crate) fn home_backup_protections() -> bool {
    gear_home_backups() && crate::params::value(crate::params::Param::town_home_backup_protections) != 0
}

/// #1416: the most spare melee weapons kept at Home and in the pack
/// together; 0 is no cap.
pub(crate) fn home_melee_spares() -> usize {
    if gear_home_backups() { crate::params::value(crate::params::Param::town_home_melee_spares) as usize } else { 0 }
}

/// #1586: a spare Home has no room for displaces a second spare of another slot.
pub(crate) fn spare_displacement() -> bool {
    crate::params::value(crate::params::Param::town_home_spare_displacement) != 0
}

/// #1573: spare equipment leaves the pack at the first chance in town.
pub(crate) fn unload_spares() -> bool {
    crate::params::value(crate::params::Param::town_unload_spares) != 0
}

pub(crate) fn gear_home_backups() -> bool {
    crate::params::value(crate::params::Param::town_gear_home_backups) > 0
        && crate::borg_junk::gear_alternatives() > 0
}

#[derive(Default)]
pub struct LiveState {
    // borg-reborn-rs (#1395): why the planner left the current store with
    // nothing done, the stores left so at a game turn, and the last hold.
    exit_reason: Option<&'static str>,
    idle_visits: Vec<IdleVisit>,
    idle_held: Option<(i16, i32)>,
    /// The last store action the planner chose outside (review of #1414).
    entry_request: Option<crate::core_trace::PlannedAction>,
    /// The current store visit: the outside request that brought the Borg
    /// in and each attempt inside, kept until the visit ends (re-review of
    /// #1414), through follow-up re-entries of the same store.
    visit: Option<StoreVisit>,
    /// The game turn of the planner's current decision and the Borg clock
    /// (`time.now`, one per think) it was read at: set by `choose`, so the
    /// hold reads no engine state from `buy_rejected`/`sale_rejected` and
    /// ignores a turn left from an earlier think.
    now_turn: Option<(i32, i32)>,
    clock: Option<i32>,
    pending_sale: Option<SaleStamp>,
    rejected_sales: Vec<SaleStamp>,
    pending_buy: Option<BuyAttempt>,
    rejected_buys: Vec<BuyAttempt>,
    pending_home: Option<HomeMove>,
    // borg-reborn-rs (#1399): the last queued drop, and drops that made no
    // inventory change, with the game turn they were refused at.
    pending_drop: Option<DropAttempt>,
    rejected_drops: Vec<(HomeStock, i32)>,
    /// Home transactions confirmed this visit: (item kind, true = stored,
    /// false = taken out). The planner re-solves after every action and one
    /// unit can look better on each side in turn; the reverse of a confirmed
    /// Home move is not offered again within the visit (borg-rs#90).
    home_moves: Vec<(HomeStock, bool)>,
    reserve_bought: bool,
    stash: Option<u32>,
    /// #1446: the copies the stash purchase added, stored whatever stack
    /// they merged into.
    stash_qty: i32,
    disposal: Option<HomeDisposal>,
    cleared_kinds: Vec<u32>,
    // borg-reborn-rs (#1239): remember confirmed trims for this visit.
    pending_quiver_trim: Option<(u32, u32, bool)>, // Item kind, previous carried count, and whether to log the measured result.
    trimmed_quiver_kinds: Vec<u32>,
    /// borg-reborn-rs (#1668): the kinds this visit's arrival unload sold,
    /// dropped or stored to shed weight; with `town_arrival_no_buyback` the
    /// visit does not buy or take them back.
    shed_kinds: Vec<u32>,
    /// Review of #1672 (P2-1): the kind an arrival shed was queued for and
    /// the copies carried then; `settle_sale` adds it to `shed_kinds` only
    /// when the refreshed inventory carries fewer (a refused sale or a step
    /// to clear floor sheds nothing). It waits through the walk to the shop
    /// until then, or until a newer shed replaces it, or the visit ends.
    pending_shed: Option<(u32, u32)>,
    /// borg-reborn-rs (#1673): the copies this visit's planner sold, dropped
    /// or stored at the Home (any disposal, not only the arrival's); with
    /// `town_visit_no_buyback` the visit does not buy or take back an
    /// identical copy (`same_copy`).
    disposed: Vec<borg_item>,
    /// #1673: the disposal queued last and the identical copies carried
    /// then; `settle_disposal` adds it to `disposed` once fewer are carried,
    /// as `pending_shed`.
    pending_disposal: Option<(borg_item, u32)>,
    /// Re-review of #1674 at 03cb58cd: offers refused because no quantity the
    /// Borg could take for use (room and gold as they were) avoided buying
    /// back a disposal; read by `bought_back` only, with the carried state
    /// unchanged, so a Home withdrawal that discards the stack never sees it.
    refused_buybacks: Vec<(SaleStamp, CarryContext)>,
    /// borg-reborn-rs (#1652): the stacks of the allocation trim's set still
    /// to drop this visit, in order (`allocation_trim`).
    allocation_trim: Vec<QuiverStack>,
    /// #859: the level clock (`time.level`, when the current level was
    /// entered) at the last departure-room note. A town visit starts on
    /// arriving in town, so this notes once a visit; two departures with no
    /// level change between them share one note.
    room_noted_level: Option<i32>,
    /// #1438: the same for the Cure Critical Wounds shortage note.
    ccw_noted_level: Option<i32>,
    /// borg-reborn-rs (review of #1476): the level clock of the visit whose
    /// departure is trimming supply surplus; purchases wait until it leaves.
    departure_trim_level: Option<i32>,
    // borg-reborn-rs (#1239): departure swaps span several native commands.
    departure: bool,
    departure_swap: Option<Swap>,
    departure_slots: [bool; 12],
    departure_failure: Option<&'static str>,
    arrival_unloaded: bool,
    arrival_sale_planned: bool,
    retained_gear: Vec<crate::borg_headers::borg_item_h::borg_item>,
    pub(crate) recall_loadout: recall_loadout::Loadout,
    /// #1435: the Home budget's loop guards, across visits.
    pub(crate) home_budget: crate::borg_town_home_budget::Memory,
    /// borg-reborn-rs (#1664): the carry cost (`Carry`, unloaded speed and
    /// Strength included) this town visit's planner prices the load at, as of
    /// its latest think. On leaving town (`observe_depth`) it becomes
    /// `trip_carry`.
    town_carry: Option<crate::borg_town_carry::Carry>,
    /// borg-reborn-rs (#1664): the carry cost of the last departure from
    /// town, which the dungeon and the next town's arrival cleanup read
    /// (`trip_carry`). Neither the dungeon, nor the next visit's own pricing,
    /// nor a level clock reset in town (`borg_money_scum`) changes it until
    /// the Borg leaves town again.
    trip_carry: Option<crate::borg_town_carry::Carry>,
    /// borg-reborn-rs (#1664, review of #1669 at `de841a4c`): the depth the
    /// last update saw, apart from `status.old_depth`, which a map reset
    /// sets to a sentinel (126, 128) and so can hide a departure (a Teleport
    /// Level read after the stuck-in-town reset).
    observed_depth: Option<i32>,
    /// borg-reborn-rs (#1667): the load (tenths of a pound) on the first
    /// update after the last departure from town, which the dungeon's slowed
    /// drop and priced pickups let grow by `junk_slow_shed_slack` percent.
    trip_weight: Option<i64>,
    /// borg-reborn-rs (#1680, review of #1682 at `f4d171b`): the speed
    /// points that load cost at departure, with the weight limit then
    /// (`borg_town_carry::slowness`), so a later Strength change does not
    /// rewrite the baseline `junk_slow_shed_slack_points` counts from.
    trip_penalty: Option<i32>,
}

/// borg-reborn-rs (#1664): the carry cost of the last departure from town;
/// None before any town visit with the carry cost on.
pub(crate) fn trip_carry(st: &BorgState) -> Option<crate::borg_town_carry::Carry> {
    st.think.town_live.trip_carry
}

/// borg-reborn-rs (#1664): each update (`borg_update`) reports the depth;
/// on leaving town (the last depth seen 0, now deeper) the visit's price
/// becomes the trip's. Only this transition moves it: `LiveState`'s rebuild
/// on a new level clock (`new_level` here) also runs on a clock reset in
/// town, and `status.old_depth` can hold a map-reset sentinel.
pub(crate) fn observe_depth(st: &mut BorgState) {
    let depth = st.borg.tr(BI_CDEPTH);
    let weight = i64::from(st.borg.tr(crate::borg_headers::borg_trait_h::BI_WEIGHT));
    let carry = i64::from(st.borg.tr(crate::borg_headers::borg_trait_h::BI_CARRY));
    observe(&mut st.think.town_live, depth, weight, carry);
}

fn observe(live: &mut LiveState, depth: i32, weight: i64, carry: i64) {
    if live.observed_depth == Some(0) && depth > 0 { depart(live, weight, carry); }
    live.observed_depth = Some(depth);
}

/// borg-reborn-rs (#1667): the load the Borg left town with last; None
/// before any departure (a game loaded in the dungeon).
pub(crate) fn trip_weight(st: &BorgState) -> Option<i64> {
    st.think.town_live.trip_weight
}

/// borg-reborn-rs (#1680, review of #1682 at `f4d171b`): the speed points
/// the departure's load cost when the Borg left town; None before any
/// departure.
pub(crate) fn trip_penalty(st: &BorgState) -> Option<i32> {
    st.think.town_live.trip_penalty
}

/// borg-reborn-rs (#1664, review of #1669 at `de841a4c`): a new character
/// (reincarnation reuses the state) starts with no carry price saved.
pub(crate) fn forget_carry(st: &mut BorgState) {
    let live = &mut st.think.town_live;
    (live.town_carry, live.trip_carry, live.observed_depth, live.trip_weight) = (None, None, None, None);
    live.trip_penalty = None;
}

fn depart(live: &mut LiveState, weight: i64, limit: i64) {
    if let Some(carry) = live.town_carry.take() { live.trip_carry = Some(carry); }
    live.trip_weight = Some(weight);
    live.trip_penalty = Some(crate::borg_town_carry::slowness(weight, limit));
}

/// borg-reborn-rs (#1664): this visit's carry cost as the planner prices the
/// load now; the last town think before departure is the trip's.
fn save_town_carry(st: &mut BorgState) {
    if let Some(kit) = crate::borg_town_carry::live(st) {
        st.think.town_live.town_carry = Some(kit.carry);
    }
}

/// #1435: the Home stores and withdrawals this visit has confirmed.
pub(crate) fn home_moves_count(st: &BorgState) -> usize {
    st.think.town_live.home_moves.len()
}

/// Confirm a queued Home move against the refreshed inventory, even if
/// stacks were reordered or merged.
fn settle_home(st: &mut BorgState) {
    if let Some(attempt) = st.think.town_live.pending_home.take() {
        let carried = attempt.stock.carried(st);
        let confirmed = if attempt.stored { carried < attempt.carried } else { carried > attempt.carried };
        if confirmed {
            st.think.town_live.home_moves.push((attempt.stock, attempt.stored));
        }
    }
}

/// Whether this visit moved the item into (`stored`) or out of Home.
pub(crate) fn home_moved(st: &BorgState, item: &borg_item, stored: bool) -> bool {
    let stock = HomeStock::of(item);
    st.think.town_live.home_moves.contains(&(stock, stored))
}

/// The state a new level starts from: the visit's own history dropped, what
/// lasts across visits kept (the retained gear, already filtered, the Recall
/// loadout, the Home budget's guards and, #1664, both carry prices and the
/// depth last seen, which only `observe_depth` moves: the level clock also
/// resets within town).
fn new_level(old: &mut LiveState, level: i32, retained_gear: Vec<borg_item>) -> LiveState {
    let mut recall_loadout = std::mem::take(&mut old.recall_loadout);
    recall_loadout.new_visit();
    let home_budget = std::mem::take(&mut old.home_budget).new_visit();
    LiveState {
        clock: Some(level), retained_gear, recall_loadout, home_budget,
        town_carry: old.town_carry,
        trip_carry: old.trip_carry,
        observed_depth: old.observed_depth,
        trip_weight: old.trip_weight,
        trip_penalty: old.trip_penalty,
        ..LiveState::default()
    }
}

/// The native store may reject an otherwise plausible offer (for example,
/// its stock is full). A queued command is not proof of a transaction.
pub(crate) fn settle_sale(st: &mut BorgState) {
    if st.think.town_live.clock != Some(st.borg.time.level) {
        // borg-reborn-rs (#1239): carry forward only gear still at Home.
        let mut retained_gear = std::mem::take(&mut st.think.town_live.retained_gear);
        retained_gear.retain(|saved| st.store.shops.get(BORG_HOME).is_some_and(|home|
            home.ware.iter().any(|item| borg_town_loadout::same_item(item, saved))));
        st.think.town_live = new_level(&mut st.think.town_live, st.borg.time.level, retained_gear);
    }
    settle_home(st);
    let items = st.items.items.clone();
    settle_shed(&mut st.think.town_live, |kind| count_kind(&items, kind));
    settle_disposal(&mut st.think.town_live, |item| count_copies(&items, item));
    if settle_quiver_trim(st) {
        borg_note(st, &format!("# Quiver after trim: {} usable shots, {} free pack slots",
            crate::borg_junk::usable_quiver_count(st), crate::engine::pack_slots_free()));
    }
    if let Some(attempt) = st.think.town_live.pending_buy.take() {
        let now = CarryContext::of(st);
        if now.quantity() > attempt.context.quantity() || now.gold < attempt.context.gold {
            // The copies actually bought: what the pack gained, at most the
            // copies asked for (a stack can merge into an equipped quiver
            // slot the pack count does not cover, so never below one).
            let gained = now.quantity().saturating_sub(attempt.context.quantity());
            let bought = (gained as i32).clamp(1, attempt.qty.max(1));
            // The gold the transaction took, as the engine charged it: for
            // a stack of charged devices, price_item's total is not N times
            // the price of one (review of #509, F2).
            let paid = paid_for(attempt.context.gold, now.gold, attempt.item.cost, bought);
            crate::borg_store_buy::confirm_purchase(st, &attempt.item, i32::from(attempt.offer.shop), attempt.keep, bought, paid);
            let gained = carried_kind(st, attempt.item.kind).saturating_sub(attempt.kind_before);
            match attempt.home_intent.filter(|_| gained > 0) {
                Some(HomeIntent::Stash) => {
                    st.think.town_live.stash = Some(attempt.item.kind);
                    st.think.town_live.stash_qty = (gained as i32).min(attempt.qty.max(1)).max(1);
                    st.think.town_live.reserve_bought = true;
                }
                Some(HomeIntent::Dispose(shop)) => {
                    st.think.town_live.disposal = Some(HomeDisposal {
                        item: attempt.item, shop, qty: (gained as i32).min(attempt.qty),
                        kind_before: attempt.kind_before,
                    });
                    st.think.town_live.cleared_kinds.push(attempt.item.kind);
                }
                None => {}
            }
        } else {
            st.think.town_live.rejected_buys.push(attempt);
            borg_note(st, "# Town plan: purchase made no progress; exclude unchanged offer/context");
            mark_queued_attempt(st, "the purchase made no progress");
        }
    }
    if let Some(attempt) = st.think.town_live.pending_sale.take() {
        if st.items.items.get(attempt.slot).is_some_and(|it| attempt.matches(it)) {
            st.think.town_live.rejected_sales.push(attempt);
            borg_note(st, "# Town plan: sale made no inventory change; exclude that offer this visit");
            mark_queued_attempt(st, "the sale made no inventory change");
        }
    }
    if let Some(attempt) = st.think.town_live.pending_drop.take() {
        let carried = attempt.stock.carried(st);
        if settle_drop(&mut st.think.town_live, attempt, carried) {
            borg_note(st, "# Town plan: drop made no inventory change; not repeated this game turn");
        }
    }
}

pub fn sale_rejected(st: &BorgState, shop: i16, item: &crate::borg_headers::borg_item_h::borg_item) -> bool {
    if store_held(st, shop) { return true; }
    st.think.town_live.rejected_sales.iter().any(|s| s.shop == shop && s.matches(item))
}

pub fn buy_rejected(st: &BorgState, shop: i16, slot: usize) -> bool {
    withdrawal_rejected(st, shop, slot) || bought_back(st, shop, slot)
}

/// #1673: an identical copy of what the visit's planner disposed of, bought
/// or taken back for use. A Home withdrawal queued to sell or discard the
/// piece (`release_home_stack`, the #1586 displacement) is no buy-back, so it
/// asks `withdrawal_rejected` instead (review of #1674, P1).
fn bought_back(st: &BorgState, shop: i16, slot: usize) -> bool {
    visit_no_buyback() && (offers_disposed_copy(st, shop, slot) || refused_buyback(st, shop, slot))
}

fn refused_buyback(st: &BorgState, shop: i16, slot: usize) -> bool {
    let Some(item) = st.store.shops.get(shop as usize).and_then(|s| s.ware.get(slot)) else { return false; };
    let context = CarryContext::of(st);
    st.think.town_live.refused_buybacks.iter().any(|(offer, at)|
        offer.shop == shop && offer.slot == slot && offer.matches(item) && *at == context)
}

/// Re-review of #1674 at 03cb58cd (P2): the quantity to take instead of
/// `wanted`, which would buy back a disposal: the most copies up to `wanted`
/// that do not, else the fewest above it up to `most` (what room and gold
/// allow), so a pair of better wands is still bought when one of them would
/// only replace the wand given away. None when no quantity avoids it.
fn buyback_free_quantity(disposed: &[borg_item], item: &borg_item, wanted: i32, most: i32) -> Option<i32> {
    let free = |q: &i32| !undoes_disposal(disposed, item, *q);
    (1..=wanted.min(most)).rev().find(free).or_else(|| (wanted + 1..=most).find(free))
}

/// A staff or wand is a copy only at the quantity bought, which the executor
/// sets (`undoes_disposal`, re-review of #1674 at 8e16e113): not here.
fn offers_disposed_copy(st: &BorgState, shop: i16, slot: usize) -> bool {
    st.store.shops.get(shop as usize).and_then(|s| s.ware.get(slot))
        .is_some_and(|item| st.think.town_live.disposed.iter().any(|d| !charged(d) && same_copy(d, item)))
}

/// Re-review of #1674 at 8e16e113 (P2): `qty` copies taken from `item` undo
/// one of the visit's disposals: the same piece, and the charges those
/// copies carry (`distribute_charges`) equal what as many disposed copies
/// held. Asked with the quantity the executor settled on (room and gold), so
/// one wand of a better pair, holding what one disposed wand held, is
/// refused, and the pair is not.
fn undoes_disposal(disposed: &[borg_item], item: &borg_item, qty: i32) -> bool {
    let qty = u8::try_from(qty.clamp(1, i32::from(u8::MAX))).unwrap_or(1);
    disposed.iter().any(|d| same_identity(d, item) && charges_at(d, item, qty))
}

/// `buy_rejected` without #1673's guard: for a withdrawal that disposes of
/// the piece.
pub(crate) fn withdrawal_rejected(st: &BorgState, shop: i16, slot: usize) -> bool {
    if store_held(st, shop) { return true; }
    let Some(item) = st.store.shops.get(shop as usize).and_then(|s| s.ware.get(slot)) else { return true; };
    // borg-reborn-rs (#1239): suppress trimmed ammo until the next visit
    // so the ranged reserve cannot immediately buy it back.
    if st.think.town_live.trimmed_quiver_kinds.contains(&item.kind) { return true; }
    // borg-reborn-rs (#1668): nor what the arrival unload shed this visit.
    if no_buyback() && st.think.town_live.shed_kinds.contains(&item.kind) { return true; }
    let context = CarryContext::of(st);
    st.think.town_live.rejected_buys.iter().any(|a|
        a.offer.shop == shop && a.offer.slot == slot && a.offer.matches(item) && a.context == context)
}

pub fn active(st: &BorgState) -> bool { st.cfg(BORG_TOWN_PLAN) == 1 }

/// borg-reborn-rs (#507): the copies of a planned purchase to type at the quantity prompt:
/// the plan's copies, capped by the shop's stack, the pack's room
/// (`inven_carry_num`) and the gold at the price of one (`price_item`).
/// Never more than store.c's `store_purchase` offers as its maximum, so a
/// quantity of two or more always meets the prompt (it is skipped at 1).
/// The floor of 1 is never typed and never reached when nothing is
/// affordable: store_purchase refuses with "You do not have enough gold"
/// before its prompt, and the settle then records no progress. Do not turn
/// the floor into a refusal here.
fn purchase_quantity(planned: i64, stack: u8, room: i32, price: i32, gold: i32) -> i32 {
    let afford = if price > 0 { gold / price } else { i32::from(stack) };
    let planned = i32::try_from(planned.clamp(1, i64::from(u8::MAX))).unwrap_or(1);
    planned.min(i32::from(stack)).min(room).min(afford).max(1)
}

/// borg-reborn-rs (#507): the gold a purchase took, from the purse before and
/// after it; the price of one times the copies when the purse did not fall
/// (a Home take, which costs nothing, or no observed change).
fn paid_for(before: i32, after: i32, unit: i32, copies: i32) -> i32 {
    if after < before { before - after } else { unit.saturating_mul(copies) }
}

/// The copies the pending live purchase asks for; 1 when there is none.
pub fn buy_quantity(st: &BorgState) -> i32 {
    st.think.town_live.pending_buy.as_ref().map_or(1, |a| a.qty)
}

fn clear(st: &mut BorgState) {
    st.borg.goal.shop = -1;
    st.borg.goal.ware = -1;
    st.borg.goal.item = -1;
    st.think.town_action = None;
}

/// Map model actions to shop goals. Home disposal withdraws the stack
/// first so the next solve can sell or drop it from the pack.
fn goal(a: TownAction) -> Option<(i16, i16, i16)> {
    let slot = i16::try_from(a.at[1]).ok()?;
    if slot < 0 || a.at[2] <= 0 { return None; }
    match a.code {
        action::BUY | action::BUY_FOR_HOME if (0..7).contains(&a.at[0]) => Some((a.at[0] as i16, slot, -1)),
        action::SELL if (0..7).contains(&a.at[0]) => Some((a.at[0] as i16, -1, slot)),
        action::STORE => Some((7, -1, slot)),
        action::TAKE_HOME | action::SELL_HOME | action::DROP_HOME => Some((7, slot, -1)),
        action::DROP | WEAR_FOR_DEPARTURE | WEAR_UPGRADE | DROP_SURPLUS => Some((-1, -1, slot)),
        recall_loadout::WEAR => Some((a.at[0] as i16, -1, slot)),
        _ => None,
    }
}

fn visit_gate(st: &mut BorgState) -> Option<bool> {
    if st.borg.tr(BI_CDEPTH) != 0 { return Some(false); }
    if st.cfg(BORG_TOWN_NO_STORES) != 0 { why(st, "no stores (borg_town_no_stores)"); clear(st); return Some(false); }
    if let Some(shop) = st.borg.shop_override {
        clear(st);
        st.borg.goal.shop = shop;
        return Some(true);
    }
    None
}

pub(crate) fn set_action(st: &mut BorgState, a: TownAction) -> bool {
    let Some((shop, ware, item)) = goal(a) else { why(st, "the planned action has no store"); clear(st); return false; };
    if visit_no_buyback() { queue_disposal(st, a); }
    st.borg.goal.shop = shop;
    st.borg.goal.ware = ware;
    st.borg.goal.item = item;
    st.think.town_action = Some(a);
    true
}

/// borg-reborn-rs (#1395): a store visit that queued no transaction: the
/// store, the game turn and the carried state when it was left.
#[derive(Clone)]
struct IdleVisit {
    shop: i16,
    turn: i32,
    context: Carried,
    stock: Vec<(u32, u8, i32)>,
}

/// borg-reborn-rs (re-review of #1414): one store visit as a `store_exit`
/// record reports it.
struct StoreVisit {
    shop: i16,
    requested: Option<crate::core_trace::PlannedAction>,
    attempts: Vec<crate::core_trace::StoreAttempt>,
}

/// Inside a store: open its visit, or continue it on a follow-up re-entry of
/// the same store. The request is the last store action chosen outside.
pub(crate) fn begin_visit(st: &mut BorgState) {
    if !active(st) { return; }
    let shop = st.think.shop_num;
    if st.think.town_live.visit.as_ref().is_some_and(|v| v.shop == shop) { return; }
    let requested = st.think.town_live.entry_request;
    st.think.town_live.visit = Some(StoreVisit { shop, requested, attempts: Vec::new() });
}

/// Record an attempt inside the current visit.
fn record_attempt(st: &mut BorgState, action: crate::core_trace::PlannedAction, outcome: &str) {
    if let Some(visit) = st.think.town_live.visit.as_mut() {
        visit.attempts.push(crate::core_trace::StoreAttempt { action, outcome: outcome.into() });
    }
}

/// A queued attempt the engine did not carry out, as settlement found.
fn mark_queued_attempt(st: &mut BorgState, outcome: &str) {
    if let Some(attempt) = st.think.town_live.visit.as_mut()
        .and_then(|v| v.attempts.iter_mut().rev().find(|a| a.outcome == QUEUED))
    {
        attempt.outcome = outcome.into();
    }
}

const QUEUED: &str = "queued";

/// The store's wares as the Borg last read them: kind, copies and price per
/// slot (empty slots as empty). Review of #1414: a change releases the hold.
fn stock_of(st: &BorgState, shop: i16) -> Vec<(u32, u8, i32)> {
    usize::try_from(shop).ok().and_then(|s| st.store.shops.get(s)).map_or_else(Vec::new, |store| {
        store.ware.iter().map(|w| if w.iqty == 0 { (0, 0, 0) } else { (w.kind, w.iqty, w.cost) }).collect()
    })
}

/// What the Borg carries, for #1395's hold: gold and, slot by slot, the
/// kind, artifact and copies. Not the descriptions: a store shows the same
/// item with another description than the dungeon does.
#[derive(Clone, PartialEq, Eq)]
struct Carried {
    gold: i32,
    slots: Vec<(u32, u8, u8)>,
}

impl Carried {
    fn of(st: &BorgState) -> Self {
        Self { gold: st.borg.tr(crate::borg_headers::borg_trait_h::BI_GOLD),
            // An empty slot can keep a stale kind; it is still empty.
            slots: st.items.items.iter()
                .map(|i| if i.iqty == 0 { (0, 0, 0) } else { (i.kind, i.art_idx, i.iqty) }).collect() }
    }
}

/// Why the planner leaves the store with nothing done (#1395).
fn why(st: &mut BorgState, reason: &'static str) {
    st.think.town_live.exit_reason = Some(reason);
}

/// borg-reborn-rs (#1395): the live planner leaves the store of this think
/// with no transaction queued. Record why in the core trace and remember the
/// visit, so the same store is not entered again at this game turn while the
/// pack and purse are unchanged. Entering with `5` and leaving cost no game
/// time (cmd-cave.c:do_cmd_hold sets `energy_use = 0` after the store UI).
pub(crate) fn note_idle_visit(st: &mut BorgState) {
    if !active(st) { return; }
    let shop = st.think.shop_num;
    let reason = st.think.town_live.exit_reason.take().unwrap_or("the planner chose no transaction here");
    // The visit ends here: the Borg leaves with nothing done.
    let visit = st.think.town_live.visit.take().filter(|v| v.shop == shop);
    let (requested, attempts) = visit.map_or((st.think.town_live.entry_request, Vec::new()), |v| (v.requested, v.attempts));
    crate::core_trace::record_store_exit(shop, reason, requested, attempts, st.borg.goal.shop, st.think.town_action.map(|a| a.code));
    let visit = IdleVisit { shop, turn: crate::engine::game_turn(), context: Carried::of(st), stock: stock_of(st, shop) };
    st.think.town_live.idle_visits.retain(|v| v.shop != shop);
    st.think.town_live.idle_visits.push(visit);
}

/// The store was left with nothing done at this game turn, carrying the
/// same, its stock as the Borg read it unchanged.
fn idle_here(visits: &[IdleVisit], shop: i16, turn: i32, context: &Carried, stock: &[(u32, u8, i32)]) -> bool {
    visits.iter().any(|v| v.shop == shop && v.turn == turn && v.context == *context && v.stock == stock)
}

/// Forget the idle visit of a store (a human's shop request was served).
pub(crate) fn forget_idle_visit(st: &mut BorgState, shop: i16) {
    st.think.town_live.idle_visits.retain(|v| v.shop != shop);
}

/// The planner's store action as the trace records it.
fn planned(st: &BorgState) -> Option<crate::core_trace::PlannedAction> {
    st.think.town_action.map(|a| crate::core_trace::PlannedAction {
        shop: i32::from(st.borg.goal.shop), code: a.code, at: a.at,
    })
}

/// borg-reborn-rs (#1395): the store's last visit did nothing at this game
/// turn and the Borg carries the same: its offers count as rejected
/// (`buy_rejected`, `sale_rejected`), so the planner chooses another store's
/// action. Once the turn moves or the carried state changes it is planned
/// again.
pub(crate) fn store_held(st: &BorgState, shop: i16) -> bool {
    // Review of #1414: a store the human asked for is never held.
    if st.borg.shop_override == Some(shop) { return false; }
    let live = &st.think.town_live;
    live.now_turn.is_some_and(|(turn, think)| think == st.borg.time.now
        && idle_here(&live.idle_visits, shop, turn, &Carried::of(st), &stock_of(st, shop)))
}

/// borg-reborn-rs (#1395): outside, a destination still held (a kept
/// destination is not replanned) is given up for this think, and the next
/// one plans without it. `true` when held.
fn hold_idle_store(st: &mut BorgState) -> bool {
    let shop = st.borg.goal.shop;
    if st.borg.in_shop || shop < 0 || !store_held(st, shop) { return false; }
    let turn = crate::engine::game_turn();
    if st.think.town_live.idle_held != Some((shop, turn)) {
        st.think.town_live.idle_held = Some((shop, turn));
        borg_note(st, &format!("# Town plan: store {} did nothing at this game turn; not entering it again until something changes (#1395)", shop + 1));
    }
    clear(st);
    true
}

/// Like `choose`, for the excess-stock trip. "Nothing in excess" says
/// nothing about the visit (it is asked before `choose` on most outside
/// thinks, a follow-up re-entry included), so only a chosen store is noted.
pub fn choose_overflow(st: &mut BorgState) -> bool {
    if !choose_overflow_plan(st) { return false; }
    let chosen = !hold_idle_store(st) || choose_overflow_plan(st) && !hold_idle_store(st);
    note_request(st, chosen);
    chosen
}

fn choose_overflow_plan(st: &mut BorgState) -> bool {
    st.think.town_live.now_turn = Some((crate::engine::game_turn(), st.borg.time.now));
    if st.borg.tr(BI_CDEPTH) != 0 || !active(st) || configured_limit(st) <= 0
        || st.cfg(BORG_TOWN_NO_STORES) != 0 || st.borg.shop_override.is_some()
        || st.think.town_live.disposal.is_some() || st.think.town_live.stash.is_some()
        || st.think.town_live.pending_buy.as_ref().is_some_and(|a| a.home_intent.is_some())
        // borg-reborn-rs (#1140): the poison triage goes first.
        || crate::borg_poison::town_triage_holds(st) {
        return false;
    }
    // borg-reborn-rs (#1239): leave staged swap gear alone during departure.
    if preparing_loadout(st) { return false; }
    let Some(action) = overflow_action(st) else { return false; };
    settle_sale(st);
    if sale_rejected(st, action.at[0] as i16, &st.items.items[action.at[1] as usize]) {
        return overflow_action(st).is_some_and(|a| set_action(st, a));
    }
    set_action(st, action)
}

fn home_followup(st: &mut BorgState) -> Option<TownAction> {
    if st.think.town_live.disposal.is_none() && st.think.town_live.stash.is_none() { return None; }
    let pack_end = crate::borg_item::inven_wield() as usize;
    let waits = st.think.town_live.disposal
        .is_some_and(|d| disposal_waits(&st.think.town_live, &d, crate::engine::game_turn()));
    if let Some(d) = st.think.town_live.disposal.filter(|_| !waits) {
        let to_dispose = (carried_kind(st, d.item.kind).saturating_sub(d.kind_before) as i32).min(d.qty);
        let stack = st.items.items[..pack_end].iter().enumerate().find(|(_, item)| {
            to_dispose > 0 && item.iqty > 0 && borg_town_home::same_variant(item, &d.item)
                && (d.shop < 0 || !sale_rejected(st, d.shop, item))
        });
        if let Some((slot, item)) = stack {
            let code = if d.shop < 0 { action::DROP } else { action::SELL };
            return Some(TownAction { code,
                at: [i64::from(d.shop), slot as i64, i64::from(to_dispose.min(i32::from(item.iqty))), 0] });
        }
        st.think.town_live.disposal = None;
    }
    if let Some(kind) = st.think.town_live.stash {
        // PR #1459 review: no store once the visit's Home budget is spent.
        if !crate::borg_town_home_budget::moves_left(st) {
            st.think.town_live.stash = None;
            return None;
        }
        // #1446: the purchased copies, in the stack they merged into.
        let wanted = st.think.town_live.stash_qty.max(1);
        let stack = st.items.items[..pack_end].iter().enumerate().find(|(slot, item)| {
            item.iqty >= 1 && item.kind == kind && !sale_rejected(st, BORG_HOME as i16, item)
                && crate::borg_town_home_budget::deposit_fits(st, item, wanted.min(i32::from(item.iqty)))
                && crate::engine::inven_object(&st.access, *slot)
                    .is_some_and(|o| o.store_accepts_quantity(BORG_HOME, wanted.min(i32::from(item.iqty))))
        });
        if let Some((slot, item)) = stack {
            let mut quantity = wanted.min(i32::from(item.iqty));
            // PR #1459 review: the same per-stack floor and move history as an ordinary
            // deposit: a copy the departure needs, or one taken out this visit, stays.
            if let Some(keep) = crate::borg_town_gate_reserve::keep(st, item, slot) {
                quantity = quantity.min(i32::from(item.iqty) - keep);
            }
            if quantity > 0 {
                return Some(TownAction { code: action::STORE, at: [BORG_HOME as i64, slot as i64, i64::from(quantity), 0] });
            }
        }
        st.think.town_live.stash = None;
    }
    None
}

/// borg-reborn-rs (#1239): select the shopping policy for live play,
/// historical replays and a paired Zoo comparison.
pub(crate) fn shop_overloaded() -> bool {
    crate::params::value(crate::params::Param::town_shop_overloaded) == 1
}

/// #1621: the weight does not bind the healing tier (`cure_tier`'s
/// `unlimited_weight`) where the solve has no weight limit: overloaded
/// shopping, and the carry cost, which prices the load instead of the
/// `carry / 2` allowance. The planner and the healing refill both ask this.
pub(crate) fn tier_weight_unlimited() -> bool {
    shop_overloaded() || crate::borg_town_carry::enabled()
}

pub(crate) fn unload_on_arrival(st: &BorgState) -> bool {
    active(st) && st.cfg(BORG_TOWN_NO_STORES) == 0
        && crate::params::value(crate::params::Param::town_shop_overloaded) == 2
}

pub(crate) fn arrival_pending(st: &BorgState) -> bool {
    st.borg.tr(BI_CDEPTH) == 0 && unload_on_arrival(st)
        && (st.think.town_live.clock != Some(st.borg.time.level) || !st.think.town_live.arrival_unloaded)
}

pub(crate) fn departure_preparing(st: &BorgState) -> bool {
    st.think.town_live.clock == Some(st.borg.time.level) && st.think.town_live.departure
}

pub(crate) fn preparing_loadout(st: &BorgState) -> bool {
    let live = &st.think.town_live;
    active(st) && live.clock == Some(st.borg.time.level)
        && (live.departure || arrival_pending(st)
            || shop_overloaded() && live.departure_slots.contains(&true) || recall_loadout::pending(st)
            // Re-review of #1476 (P2): the swap a departure trim starts may
            // acquire its lighter piece, beyond the trim's purchase limit.
            || live.departure_trim_level == Some(st.borg.time.level))
}

/// Retention marks belong to Home stock. A later pickup with the same
/// properties is still ordinary pack gear.
pub(crate) fn retained_home_gear(st: &BorgState, slot: usize) -> bool {
    home_gear_recorded(st, &st.store.shops[BORG_HOME].ware[slot])
}

fn home_gear_recorded(st: &BorgState, item: &borg_item) -> bool {
    recall_loadout::retained_at_home(st, item)
        || active(st) && st.think.town_live.retained_gear.iter().any(|saved| borg_town_loadout::same_item(item, saved))
}

pub(crate) fn loadout_pending(st: &BorgState) -> bool {
    preparing_loadout(st) && (st.think.town_live.departure_swap.is_some() || recall_loadout::pending(st))
}

fn continue_loadout(st: &mut BorgState) -> Option<TownAction> {
    let mut swap = st.think.town_live.departure_swap.take()?;
    let next = match swap.next(st) {
        Next::Town(action) => action,
        Next::Wear(slot) => TownAction { code: WEAR_FOR_DEPARTURE, at: [-1, slot as i64, 1, 0] },
        Next::Done => {
            if let Some(item) = swap.retained().filter(|item| !home_gear_recorded(st, item)) {
                st.think.town_live.retained_gear.push(item);
            }
            borg_note(st, "# Town loadout: displaced gear stored at Home");
            return None;
        }
        Next::Failed => {
            st.think.town_live.departure_failure = Some("the Home loadout transaction could not complete");
            borg_note(st, "# Town loadout: transaction could not complete");
            return None;
        }
    };
    st.think.town_live.departure_swap = Some(swap);
    Some(next)
}

fn quiver_drop(st: &BorgState, slot: usize) -> TownAction {
    TownAction { code: action::DROP, at: [-1, slot as i64, i64::from(st.items.items[slot].iqty), 0] }
}

fn enchanted_quiver_trim(st: &BorgState, required_weight: i64) -> Option<TownAction> {
    let room = crate::borg_town_utility::departure_room();
    // borg-reborn-rs (#1577): with the carry cost, a trim regains a speed point.
    let shortfall = if crate::borg_town_carry::enabled() { crate::borg_town_carry::trim_shortfall(st) }
        else { room.weight + required_weight - crate::borg_town_budget::Facts::of(st).allowance() };
    let need_slot = crate::engine::pack_slots_free() < room.slots.max(1);
    crate::borg_junk::town_enchanted_quiver_surplus(st, shortfall, need_slot)
        .filter(|&slot| carry_trim_pays(st, slot, need_slot))
        .map(|slot| quiver_drop(st, slot))
}

/// borg-reborn-rs (#1652): the `at[3]` of a quiver drop the allocation trim
/// queued. The executor lets only this drop through at a
/// `town_quiver_trim_reserve` of 0 (review of #1653): the other quiver trims
/// keep that setting's "0 disables the trim".
const ALLOCATION_TRIM: i64 = 1652;

/// borg-reborn-rs (#1652): a quiver stack of a set the allocation trim is
/// dropping: its kind, bonuses and copies, to find it again after the
/// quiver is re-sorted.
type QuiverStack = (u32, i64, i64, u8);

fn quiver_stack(item: &borg_item) -> QuiverStack {
    (item.kind, i64::from(item.to_h), i64::from(item.to_d), item.iqty)
}

/// borg-reborn-rs (#1652): the planner left a slot-opening purchase out for
/// want of a pack slot (`LivePlan::slot_value`): the extra quiver allocation
/// whose shots are worth the least, at the class's percent
/// (`town_quiver_extra_slot_percent`), gives way if they are worth less than
/// that purchase (`borg_town_quiver::release_one_allocation`). Never below
/// the class reserve or the trip's exploration supply, never the quiver's
/// last allocation. The set is held until every stack of it is dropped,
/// weakest first, one a think (review of #1653: a set abandoned half-way
/// would spend stacks and free no slot); it is let go only when a stack of it
/// is no longer in the quiver as it was.
fn allocation_trim(st: &mut BorgState, slot_value: i64) -> Option<TownAction> {
    // borg-reborn-rs (#1728): the ammunition kept with no launcher gives way
    // first, whole, to any purchase the pack has no slot for (it is worth
    // nothing to the planner: `Model::supplies` gives it no rows). Inscribed
    // and dropped by `drop_surplus`, so it is not picked up again.
    if slot_value > 0 && st.think.town_live.allocation_trim.is_empty() {
        if let Some(drop) = crate::borg_junk::unlaunched_ammo_drop(st, true) {
            borg_note(st, &format!("# Quiver gives way: unlaunched ammunition (the slot {slot_value})"));
            return Some(TownAction { code: DROP_SURPLUS, at: [-1, drop.slot as i64, i64::from(drop.quantity), 0] });
        }
    }
    if !crate::borg_town_quiver::enabled() { st.think.town_live.allocation_trim.clear(); return None; }
    let start = crate::borg_item::quiver_start() as usize;
    let end = crate::borg_item::quiver_end() as usize;
    let find = |st: &BorgState, stack: QuiverStack| (start..end.min(st.items.items.len()))
        .find(|&slot| st.items.items[slot].iqty > 0 && quiver_stack(&st.items.items[slot]) == stack);
    let pending = std::mem::take(&mut st.think.town_live.allocation_trim);
    let (slot, left, note) = if let Some((&next, rest)) = pending.split_first() {
        // A stack of the set no longer as it was: the set is let go.
        let Some(slot) = find(st, next).filter(|_| rest.iter().all(|&s| find(st, s).is_some())) else { return None };
        (slot, rest.to_vec(), format!("# Quiver gives way: dropping the next stack, {} left after it", rest.len()))
    } else {
        let (slots, release) = allocation_release(st, slot_value)?;
        let stacks: Vec<QuiverStack> = slots.iter().map(|&slot| quiver_stack(&st.items.items[slot])).collect();
        (slots[0], stacks[1..].to_vec(), format!(
            "# Quiver gives way: {} stack(s) free an allocation (shots worth {} at the class's percent, the slot {}); dropping the weakest, {} left after it",
            release.entries.len(), release.loss, slot_value, stacks.len() - 1))
    };
    st.think.town_live.allocation_trim = left;
    borg_note(st, &note);
    let mut drop = quiver_drop(st, slot);
    drop.at[3] = ALLOCATION_TRIM;
    Some(drop)
}

/// The quiver slots of the set `allocation_trim` drops, weakest first, and
/// the whole release.
fn allocation_release(st: &BorgState, slot_value: i64) -> Option<(Vec<usize>, crate::borg_town_quiver::Release)> {
    use crate::borg_town_quiver::{extra_percent, release_one_allocation, reserve, Entry};
    use crate::headers::list_tvals_h::{TV_ARROW, TV_BOLT, TV_SHOT};
    if slot_value <= 0 { return None; }
    let start = crate::borg_item::quiver_start() as usize;
    let quiver = st.items.items.get(start..crate::borg_item::quiver_end() as usize)?;
    let sizes = crate::engine::z_info();
    let thrown = u32::from(sizes.thrown_quiver_mult).max(1);
    let ammo_tval = st.borg.tr(crate::borg_headers::borg_trait_h::BI_AMMO_TVAL);
    let entries: Vec<Entry> = quiver.iter().map(|item| {
        let ammo = matches!(u32::from(item.tval), TV_SHOT | TV_ARROW | TV_BOLT);
        Entry {
            units: u32::from(item.iqty) * if ammo { 1 } else { thrown },
            usable: if crate::borg_junk::usable_quiver_ammo(item, ammo_tval) { u32::from(item.iqty) } else { 0 },
            eligible: ammo && item.iqty > 0 && item.aware && item.ident && !item.cursed && !item.curses.contains(&true)
                && item.ego_idx == 0 && item.art_idx == 0 && item.to_h >= 0 && item.to_d >= 0 && item.weight > 0
                && !item.desc.contains(&(b'{' as core::ffi::c_char)),
            rank: crate::borg_ranged::missile_damage_twice(item, 0),
        }
    }).collect();
    let supplies = crate::borg_town_capability::carried_supplies(st);
    let loss = |set: &[usize]| {
        let removed: Vec<(usize, i64)> = set.iter().map(|&i| (start + i, i64::from(quiver[i].iqty))).collect();
        (!supplies.keeps_exploration_supplies(&removed)).then(|| supplies.removal_loss_of(&removed))
    };
    let release = release_one_allocation(&entries, u32::from(sizes.quiver_slot_size), reserve(), extra_percent(), slot_value, loss)?;
    Some((release.entries.iter().map(|&i| start + i).collect(), release))
}

/// borg-reborn-rs (#1577, review of #1583, P2): with the carry cost, a quiver
/// stack dropped for weight must regain a speed point (its whole weight
/// reaching the band) for more than its ammunition loses
/// (`Model::removal_loss` a copy); one dropped for a pack slot the Borg wants
/// (`for_slot`) stands on that alone, if it does release one (re-review of
/// #1583, P2: `borg_junk::quiver_frees_slot`).
fn carry_trim_pays(st: &BorgState, slot: usize, for_slot: bool) -> bool {
    let Some(kit) = crate::borg_town_carry::live(st) else { return true };
    if for_slot && crate::borg_junk::quiver_frees_slot(st, slot) { return true; }
    let item = &st.items.items[slot];
    let weight = i64::from(item.iqty) * i64::from(item.weight);
    let loss = crate::borg_town_capability::carried_supplies(st).removal_loss(slot).saturating_mul(i64::from(item.iqty));
    kit.reward(0, weight) > loss
}

/// #1473: `town_arrival_planned_disposals`.
/// `town_arrival_no_buyback`.
fn no_buyback() -> bool {
    crate::params::value(crate::params::Param::town_arrival_no_buyback) != 0
}

/// borg-reborn-rs (#1668): queue an arrival unload's sale, drop or Home
/// deposit, and remember its kind (`shed_kinds`). The arrival priced the
/// copy against the load it arrived with; the purchase solve after it prices
/// the lighter pack, where the same copy can cost no speed at all (a speed
/// band is a step), so it bought back what the arrival had just given away
/// (a Priest handed a Novice's Handbook over for nothing and bought one for
/// 25 gold 11 game turns later).
fn shed_action(st: &mut BorgState, a: TownAction) -> bool {
    if no_buyback() {
        if let Some(item) = disposed_item(st, a) {
            st.think.town_live.pending_shed = Some((item.kind, carried_kind(st, item.kind)));
        }
    }
    set_action(st, a)
}

/// The carried stack a sale, drop or Home deposit gives up.
fn disposed_item(st: &BorgState, a: TownAction) -> Option<borg_item> {
    if !matches!(a.code, action::SELL | action::STORE | action::DROP | DROP_SURPLUS) { return None; }
    usize::try_from(a.at[1]).ok().and_then(|slot| st.items.items.get(slot)).copied().filter(|item| item.iqty > 0)
}

/// `town_visit_no_buyback` (#1673).
fn visit_no_buyback() -> bool {
    crate::params::value(crate::params::Param::town_visit_no_buyback) != 0
}

/// borg-reborn-rs (#1673): remember a disposal the visit's planner queues,
/// whatever chose it. The planner re-solves after every transaction, on a
/// pack the disposal made lighter: the speed cost is a step per band and
/// gold is worth nothing to it (`borg_town_w_gold` 0), so it bought the copy
/// straight back (a Priest handed a Cure Light Wounds potion to the
/// Alchemist for no gold and bought one for 20 gold 16 game turns later).
fn queue_disposal(st: &mut BorgState, a: TownAction) {
    if let Some(item) = disposed_item(st, a) {
        let before = count_copies(&st.items.items, &item);
        st.think.town_live.pending_disposal = Some((transferred(&item, a.at[2]), before));
    }
}

/// Review of #1674 (P2-2): the copies a disposal of `planned` from `item`
/// moves, as the engine splits them (obj-pile.c:753-758, `object_copy_amt`,
/// and obj-util.c:960-979, `distribute_charges`): a staff or wand part takes
/// `pval * amt / number` of the charges. A rod's timeout and `pval` are its
/// recharge, not what it is, so `same_copy` reads neither.
fn transferred(item: &borg_item, planned: i64) -> borg_item {
    let amt = u8::try_from(planned.clamp(1, i64::from(item.iqty.max(1)))).unwrap_or(item.iqty);
    let pval = if charged(item) && item.iqty > 0 {
        (i32::from(item.pval) * i32::from(amt) / i32::from(item.iqty)) as i16
    } else { item.pval };
    borg_item { iqty: amt, pval, ..*item }
}

fn charged(item: &borg_item) -> bool {
    use crate::headers::list_tvals_h::{TV_STAFF, TV_WAND};
    matches!(u32::from(item.tval), TV_STAFF | TV_WAND)
}

/// Re-review of #1674 (P2): the charges `copies` taken from the stack carry
/// away (`distribute_charges`: `pval * copies / number`).
fn charges_of(item: &borg_item, copies: u8) -> i32 {
    if item.iqty == 0 { return 0; }
    i32::from(item.pval) * i32::from(copies) / i32::from(item.iqty)
}

/// Re-review of #1674 (P2): `b`'s charges are `a`'s at the quantity the
/// disposal moved: `a`'s copies (as many as `b` offers) against the same
/// number taken from `b`. Two wands of 11 charges are not two of 10, though
/// one copy of each holds 5. A rod's `pval` is whether it is charged
/// (borg_item_analyze.rs, from its timeout), not what it is: not read.
fn charges_match(a: &borg_item, b: &borg_item) -> bool {
    charges_at(a, b, a.iqty.min(b.iqty))
}

/// `copies` of `b` hold the charges as many of `a` held (never more copies
/// than either has). Only staves and wands carry charges.
fn charges_at(a: &borg_item, b: &borg_item, copies: u8) -> bool {
    if !charged(a) { return true; }
    let copies = copies.min(a.iqty).min(b.iqty);
    charges_of(a, copies) == charges_of(b, copies)
}

/// #1673: `b` is a copy of `a`: the same object, charges and fuel included,
/// so buying it back undoes the disposal. A better or a recharged item of the
/// same kind (another enchantment, a wand with charges, a fresh torch) is
/// not one: replacing the disposed item with it is a real exchange.
///
/// Review of #1674: the charges are compared as the engine splits them, at
/// the quantity the disposal moved (P2-2, `charges_match`); a light's timeout is its fuel, which lights stacking share
/// (obj-pile.c:481-482); the elemental resistances count too, since two
/// pieces of one ego can roll different ones (obj-make.c:407-418, P2-3).
fn same_copy(a: &borg_item, b: &borg_item) -> bool {
    same_identity(a, b) && charges_match(a, b)
}

/// `same_copy` but the charges: what the piece is. A rod's `pval` (charged or
/// not) and any device's charges are left out.
fn same_identity(a: &borg_item, b: &borg_item) -> bool {
    use crate::headers::list_tvals_h::{TV_LIGHT, TV_ROD};
    let light = u32::from(a.tval) == TV_LIGHT;
    let plain_pval = !charged(a) && u32::from(a.tval) != TV_ROD;
    borg_town_loadout::same_item(a, b) && b.iqty > 0
        && (!plain_pval || a.pval == b.pval)
        && (!light || a.timeout == b.timeout)
        && a.el_info.iter().zip(&b.el_info).all(|(x, y)| x.res_level == y.res_level && x.flags == y.flags)
}

fn count_copies(items: &[borg_item], item: &borg_item) -> u32 {
    items.iter().filter(|i| same_copy(item, i)).map(|i| u32::from(i.iqty)).sum()
}

/// #1673: as `settle_shed`, for `pending_disposal`.
fn settle_disposal(live: &mut LiveState, carried: impl Fn(&borg_item) -> u32) {
    if let Some((item, before)) = live.pending_disposal {
        if carried(&item) < before {
            if !live.disposed.iter().any(|d| same_copy(d, &item)) { live.disposed.push(item); }
            live.pending_disposal = None;
        }
    }
}

fn remember_shed(kinds: &mut Vec<u32>, kind: u32) {
    if !kinds.contains(&kind) { kinds.push(kind); }
}

/// Review of #1672 (P2-1): the queued shed's kind joins `shed_kinds` when
/// `carried` (that kind's copies now) is below what was carried when it was
/// queued; until then it stays queued (the sale is queued outside and made
/// in the shop, thinks later).
fn settle_shed(live: &mut LiveState, carried: impl Fn(u32) -> u32) {
    if let Some((kind, before)) = live.pending_shed {
        if carried(kind) < before {
            remember_shed(&mut live.shed_kinds, kind);
            live.pending_shed = None;
        }
    }
}

fn planned_disposals_first() -> bool {
    crate::params::value(crate::params::Param::town_arrival_planned_disposals) != 0
}

/// Review of #1476: the live planner keeps every protected copy
/// (`Model::protected_supply`) out of its sales and drops.
pub(crate) fn protects_trip_supplies(st: &BorgState) -> bool {
    planned_disposals_first() && unload_on_arrival(st)
}

/// #1473: the live planner's first sale, Home deposit or drop of a pack item,
/// ahead of its purchases: what the visit would shed anyway (spare books,
/// devices, unknown potions, the copies past its own keep value per weight),
/// before the arrival unload drops supplies the purchase side would buy back.
fn planned_disposal(st: &mut BorgState) -> Option<TownAction> {
    crate::borg_town_shadow::live_disposal(st).filter(|&a| goal(a).is_some())
}

/// #1473: start the lighter Home loadout (`borg_town_loadout::propose`) if
/// one is safe and not yet tried on this visit.
fn lighter_kit(st: &mut BorgState) -> Option<TownAction> {
    if !crate::borg_town_home_budget::moves_left(st) { return None; }
    let tried = st.think.town_live.departure_slots;
    let swap = borg_town_loadout::propose(st, &tried, false)?;
    borg_note(st, "# Town loadout: preparing a lighter kit at Home before dropping a protected supply");
    st.think.town_live.departure_slots[swap.equipment_index()] = true;
    st.think.town_live.departure_swap = Some(swap);
    continue_loadout(st)
}

/// borg-reborn-rs (review of #1476): this visit's departure is trimming.
pub(crate) fn departure_trimming(st: &BorgState) -> bool {
    st.think.town_live.departure_trim_level == Some(st.borg.time.level)
}

/// borg-reborn-rs (review of #1476, P2): the purchases after the arrival
/// unload can use up the departure room. When the planner would leave short
/// of it, trim again as the arrival does (supply surplus cheapest per pound,
/// a quiver trim and the lighter Home loadout before a protected copy), with
/// no purchases until the Borg leaves. `None`: nothing to trim, leave.
fn departure_trim(st: &mut BorgState) -> Option<bool> {
    // #1577: with the carry cost the planner's own speed pricing unloads.
    if !planned_disposals_first() || !unload_on_arrival(st) || crate::borg_town_carry::enabled() { return None; }
    let allowance = crate::borg_town_budget::Facts::of(st).allowance();
    if allowance >= crate::borg_town_utility::departure_room().weight { return None; }
    let mut drop = crate::borg_junk::surplus_drop(st, true);
    if drop.is_some_and(|drop| crate::borg_junk::protected_supply_drop(st, &drop)) {
        if enchanted_quiver_trim(st, 0).is_some() {
            drop = None;
        } else if allowance < 0 {
            if let Some(a) = lighter_kit(st) {
                st.think.town_live.departure_trim_level = Some(st.borg.time.level);
                return Some(set_action(st, a));
            }
        }
    }
    let a = match drop {
        Some(drop) => TownAction { code: DROP_SURPLUS, at: [-1, drop.slot as i64, i64::from(drop.quantity), 0] },
        None => match enchanted_quiver_trim(st, 0) {
            Some(trim) => trim,
            None => protected_deposit(st)?,
        },
    };
    st.think.town_live.departure_trim_level = Some(st.borg.time.level);
    if st.borg.in_shop && a.code != action::STORE {
        why(st, "departure trim: a drop waits outside");
        clear(st);
        return Some(false);
    }
    Some(set_action(st, a))
}

/// borg-reborn-rs (review of #1476): with no other surplus left and the pack
/// within the carry allowance, protected surplus (past its target and the
/// Cure Critical Wounds floor) goes to the Home for the departure room
/// rather than being dropped, within the Home's move and supply budgets.
fn protected_deposit(st: &BorgState) -> Option<TownAction> {
    if crate::borg_town_budget::Facts::of(st).allowance() < 0 || !crate::borg_town_home_budget::moves_left(st) {
        return None;
    }
    // Re-review of #1476 (P1): a deposit the Home refused this visit
    // (`settle_sale`), or one copy of which it would not take now, is not
    // chosen again; the next eligible stack is, or the Borg leaves.
    let accepts = |slot: usize, copies: i32| {
        slot < crate::borg_item::inven_wield() as usize
            && crate::engine::inven_object(&st.access, slot).is_some_and(|o| o.store_accepts_quantity(BORG_HOME, copies))
            && crate::borg_town_home_budget::deposit_fits(st, &st.items.items[slot], copies)
    };
    let refused = |slot: usize| {
        let item = &st.items.items[slot];
        sale_rejected(st, BORG_HOME as i16, item) || home_at_limit(st, item) || !accepts(slot, 1)
    };
    let drop = crate::borg_junk::protected_room_surplus(st, refused)?;
    let copies = (1..=i32::from(drop.quantity)).rev().find(|&n| accepts(drop.slot, n))?;
    Some(TownAction { code: action::STORE, at: [BORG_HOME as i64, drop.slot as i64, i64::from(copies), 0] })
}

/// Re-review of #1476 (P1): a planner sale or Home deposit of this pack slot
/// that the shop refused this visit, or that the Home would not take now.
pub(crate) fn disposal_refused(st: &BorgState, slot: usize, store: bool, sell_shop: i16) -> bool {
    if slot >= crate::borg_item::inven_wield() as usize { return true; }
    let Some(item) = st.items.items.get(slot) else { return true; };
    if !store { return sell_shop >= 0 && sale_rejected(st, sell_shop, item); }
    sale_rejected(st, BORG_HOME as i16, item)
        || !crate::engine::inven_object(&st.access, slot).is_some_and(|o| o.store_accepts_quantity(BORG_HOME, 1))
}

/// Cleanup runs once on arrival. A temporary acquisition is allowed while
/// an observed exchange is in progress, until the old item reaches Home.
fn unload_arrival_kit(st: &mut BorgState) -> Option<bool> {
    if let Some(a) = continue_loadout(st) {
        return Some(set_action(st, a));
    }
    let allowance = crate::borg_town_budget::Facts::of(st).allowance();
    // borg-reborn-rs (#1577): with the carry cost, the arrival lightens while
    // the load costs speed, and a supply drop must regain more than it loses
    // (`borg_junk::supply_surplus`).
    let slowed = crate::borg_town_carry::enabled().then(|| crate::borg_town_carry::slowed(st) > 0);
    let encumbered = slowed.unwrap_or(allowance < 0);
    let lighten = slowed.unwrap_or(allowance < crate::borg_town_utility::departure_room().weight);
    // #1473: the planner's own disposals come before any supply drop.
    let planned_first = lighten && planned_disposals_first();
    let mut drop = crate::borg_junk::surplus_drop(st, lighten && !planned_first);
    if planned_first && drop.is_none() {
        // Review of #1684 (P2): the copies the curves value at nothing go
        // before the planner's priced disposals (`junk_shed_unvalued`); the
        // re-review at 44afb883: through the same guarded pick and the same
        // protected supply checks below as any supply drop.
        // #1728: the ammunition kept with no launcher goes first of all.
        let early = crate::borg_junk::unlaunched_ammo_drop(st, false).or_else(|| crate::borg_junk::unvalued_drop(st));
        if early.is_none() {
            if let Some(disposal) = planned_disposal(st) {
                st.think.town_live.arrival_sale_planned = true;
                return Some(shed_action(st, disposal));
            }
        }
        drop = early.or_else(|| crate::borg_junk::surplus_drop(st, true));
        // #1473: an encumbered pack tries a quiver trim (review of #1476) and
        // the lighter Home loadout before it spends a copy the trip relies on.
        if drop.is_some_and(|drop| crate::borg_junk::protected_supply_drop(st, &drop)) {
            if enchanted_quiver_trim(st, 0).is_some() {
                drop = None;
            } else if encumbered {
                if let Some(a) = lighter_kit(st) { return Some(set_action(st, a)); }
            }
        }
    }
    let mut sale = None;
    if let Some(surplus) = drop.filter(|drop| drop.sell_first) {
        if crate::borg_spare_gear::teaches_on_sale(&st.items.items[surplus.slot]) {
            // Review of #1312: give what a shop takes, never drop it.
            sale = unknown_rune_gift(st, surplus.slot, surplus.quantity);
            if sale.is_none() { drop = None; }
        } else {
            sale = spare_sale(st, surplus.slot, &st.items.items[surplus.slot], surplus.quantity);
        }
    }
    let trim = drop.is_none().then(|| enchanted_quiver_trim(st, 0)).flatten();
    if lighten || drop.is_some() || trim.is_some() {
        if let Some(sale) = sale {
            st.think.town_live.arrival_sale_planned = true;
            return Some(shed_action(st, sale));
        }
        if st.borg.in_shop {
            why(st, "arrival unload: a drop or trim waits outside");
            clear(st);
            return Some(false);
        }
        if let Some(drop) = drop {
            return Some(shed_action(st, TownAction {
                code: DROP_SURPLUS,
                at: [-1, drop.slot as i64, i64::from(drop.quantity), 0],
            }));
        }
        if let Some(trim) = trim { return Some(set_action(st, trim)); }
        if encumbered {
            let tried = st.think.town_live.departure_slots;
            if let Some(swap) = crate::borg_town_home_budget::moves_left(st).then(|| borg_town_loadout::propose(st, &tried, false)).flatten() {
                borg_note(st, "# Town loadout: preparing a lighter kit at Home");
                st.think.town_live.departure_slots[swap.equipment_index()] = true;
                st.think.town_live.departure_swap = Some(swap);
                if let Some(a) = continue_loadout(st) {
                    return Some(set_action(st, a));
                }
            }
            borg_note(st, "# Town loadout: no safe way to reach the carry allowance on arrival");
        }
    }
    st.think.town_live.arrival_unloaded = true;
    // After an arrival sale, resume the usual wear and swap checks outside
    // before the general town planner can offer any of the retained kit.
    if st.think.town_live.arrival_sale_planned {
        why(st, "arrival sale done: the wear and swap checks run outside first");
        clear(st);
        return Some(false);
    }
    None
}

/// Make the unburdened allowance an execution limit even when a planner
/// action could only fit after doing another transaction.
pub(crate) fn shopping_weight_capacity(st: &BorgState, weight: i16) -> i32 {
    if !unload_on_arrival(st) || loadout_pending(st) {
        return i32::MAX;
    }
    if departure_trimming(st) { return 0; }
    // borg-reborn-rs (#1577): with the carry cost, no weight limit here: the
    // plan priced the load, and slots, gold and the store's own limits remain.
    if crate::borg_town_carry::enabled() { return i32::MAX; }
    let allowance = crate::borg_town_budget::Facts::of(st).allowance();
    copies_under_weight_limit(allowance, weight)
}

/// #1264: use one affordable copy to meet a supply target that the ordinary
/// weight ceiling would block. Recheck the real supply after each transaction.
fn exploration_restock(st: &BorgState) -> Option<TownAction> {
    use crate::borg_town_stock::{Candidate, Stock};
    // #1577: with the carry cost no weight ceiling blocks a restock.
    if !crate::borg_junk::exploration_first() || !unload_on_arrival(st) || loadout_pending(st)
        || crate::borg_town_carry::enabled()
    {
        return None;
    }
    let mut stock = Stock::of(st);
    for (slot, item) in st.store.shops[BORG_HOME].ware.iter().enumerate() {
        if item.iqty == 0 { continue; }
        stock.candidates.push(Candidate {
            shop: BORG_HOME as u8, slot: slot as u8, kind: item.kind, tval: item.tval, sval: item.sval,
            price: 0, qty: i32::from(item.iqty), weight: i32::from(item.weight),
            slots_cost: 0, stack_count: 0, class: 0,
        });
    }
    let allowance = crate::borg_town_budget::Facts::of(st).allowance();
    stock.candidates.retain(|c| {
        c.qty > 0 && (allowance < 0 || i64::from(c.weight) > allowance)
    });
    if stock.candidates.is_empty() {
        return None;
    }
    // borg-reborn-rs (#1574, review of 48e12f72, P2, 4): an offer the selector below
    // would refuse is dropped first, so it neither counts as the healing tier's
    // replacement nor takes a cap's room.
    for c in &mut stock.candidates {
        let (shop, slot) = (usize::from(c.shop), usize::from(c.slot));
        let item = &st.store.shops[shop].ware[slot];
        let price = crate::engine::store_stock(&st.access, shop).get(slot)
            .filter(|offer| offer.carry_capacity() > 0)
            .map(|offer| if shop == BORG_HOME { 0 } else { offer.purchase_quote(shop) });
        if !item.aware || item.cursed || acquisition_room(st, item.tval, item.kind) == 0
            || buy_rejected(st, c.shop as i16, slot)
            || shop == BORG_HOME && home_moved(st, item, true)
            || price.is_none_or(|price| !borg_town_loadout::affordable(st, shop, price))
        {
            c.qty = 0;
        }
    }
    crate::borg_town_capability::cap_stock(st, &mut stock);
    // borg-reborn-rs (#1574, review of df3b50ff, P2, 5): the healing tier holds here
    // too, so this restock does not buy or take a lesser cure the planner would not.
    let trip = crate::borg_town_usefulness::Trip::of(st);
    let budget = crate::borg_town_budget::Budget::of(st, &stock, &trip);
    // Review of 30a5f200 (P2, 5): this path buys past the weight allowance, so the
    // replacement is counted without it.
    let tier = crate::borg_town_capability::cure_tier(st, &stock, &budget, &trip, true);
    let urgent: Vec<usize> = budget.urgent.iter().map(|purchase| purchase.candidate).collect();
    crate::borg_town_capability::tier_stock(&mut stock, &tier, &urgent);
    let model = crate::borg_town_capability::resupply_model(st, &stock);
    stock.candidates.iter().filter_map(|c| {
        let (shop, slot) = (usize::from(c.shop), usize::from(c.slot));
        let item = &st.store.shops[shop].ware[slot];
        // #1574: a candidate the caps or the healing tier left no copies of.
        if c.qty <= 0 || !item.aware || item.cursed
            || acquisition_room(st, item.tval, item.kind) == 0
            || buy_rejected(st, c.shop as i16, slot)
            || shop == BORG_HOME && home_moved(st, item, true)
            || !model.supplies_shortfall(c.shop, c.slot)
        {
            return None;
        }
        let offer = *crate::engine::store_stock(&st.access, shop).get(slot)?;
        let price = if shop == BORG_HOME { 0 } else { offer.purchase_quote(shop) };
        if offer.carry_capacity() <= 0 || !borg_town_loadout::affordable(st, shop, price) {
            return None;
        }
        let gold = i64::from(st.borg.tr(crate::borg_headers::borg_trait_h::BI_GOLD));
        let floor = crate::borg_store_buy::recall_purchase_floor();
        if shop != BORG_HOME && floor > 0 && !crate::borg_town_utility::recall_urgent(st)
            && crate::borg_town_budget::is_recall_scroll(st, item.tval, item.sval)
            && i64::from(price) > crate::borg_store_buy::recall_purchase_budget(gold, floor)
        {
            return None;
        }
        let route = TownAction {
            code: if shop == BORG_HOME { action::TAKE_HOME } else { action::BUY },
            at: [i64::from(c.shop), i64::from(c.slot), 1, i64::from(price)],
        };
        Some(((std::cmp::Reverse(model.ware(c.shop, c.slot, 1)), price, item.weight), route))
    }).min_by_key(|(rank, _)| *rank).map(|(_, route)| route)
}

/// #1620 (A1·4, A4·3): the `(shop, slot)` offers the healing tier leaves
/// copies of, for the healing refill (`borg_healing_restock::purchase_among`):
/// the stock as the planner builds it (`borg_town_shadow::evaluate_for`), the
/// tier computed on the uncapped stock with the planner's weight policy
/// (overloaded shopping or the carry cost, `#1621`) and a Home stack counted
/// only while it is available (aware, not stored or moved this visit, not
/// refused, not retained gear, room for it), then the caps. `None` while the
/// tier is off. It does not rebuild the planner's live caps of the wares
/// (`cap_torch`, the weight capacity), the try-on slot costs or the unsuitable
/// kinds, so it can leave an offer the planner dropped for those reasons.
pub(crate) fn healing_tier_offers(st: &BorgState) -> Option<Vec<(usize, usize)>> {
    use crate::borg_town_stock::{Candidate, Stock};
    let mut stock = Stock::of(st);
    let mut class = stock.candidates.iter().map(|c| c.class).max().unwrap_or(0).saturating_add(1);
    for (slot, item) in st.store.shops[BORG_HOME].ware.iter().enumerate() {
        if item.iqty == 0 { continue; }
        let available = item.aware && acquisition_room(st, item.tval, item.kind) > 0
            && !buy_rejected(st, BORG_HOME as i16, slot)
            && !home_moved(st, item, true)
            && !retained_home_gear(st, slot);
        // As the planner's own Home candidates: a stack of its own, which takes a
        // pack slot unless the pack already holds a stack it merges into.
        let joins = crate::engine::store_stock(&st.access, BORG_HOME).get(slot)
            .is_some_and(|offer| offer.merge_capacity() >= 1);
        stock.candidates.push(Candidate {
            shop: BORG_HOME as u8, slot: slot as u8, kind: item.kind, tval: item.tval, sval: item.sval,
            price: 0, qty: i32::from(available), weight: i32::from(item.weight),
            slots_cost: i32::from(!joins), stack_count: 0, class,
        });
        class = class.saturating_add(1);
    }
    let trip = crate::borg_town_usefulness::Trip::of(st);
    let budget = crate::borg_town_budget::Budget::of(st, &stock, &trip);
    let tier = crate::borg_town_capability::cure_tier(st, &stock, &budget, &trip, tier_weight_unlimited());
    if !tier.any() { return None; }
    let urgent: Vec<usize> = budget.urgent.iter().map(|purchase| purchase.candidate).collect();
    crate::borg_town_capability::tier_stock(&mut stock, &tier, &urgent);
    crate::borg_town_capability::cap_stock(st, &mut stock);
    Some(stock.candidates.iter().filter(|c| c.qty > 0)
        .map(|c| (usize::from(c.shop), usize::from(c.slot))).collect())
}

fn copies_under_weight_limit(allowance: i64, weight: i16) -> i32 {
    if allowance < 0 {
        0
    } else if weight <= 0 {
        i32::MAX
    } else {
        (allowance / i64::from(weight)) as i32
    }
}

pub fn choose(st: &mut BorgState) -> bool {
    // borg-reborn-rs (#1395): a held destination is replanned at once,
    // without the held store's offers, so another store's action is chosen.
    let chosen = choose_plan(st)
        && (!hold_idle_store(st) || choose_plan(st) && !hold_idle_store(st));
    // Every result, no store included, reaches the visit record (re-review
    // of #1414).
    note_request(st, chosen);
    chosen
}

/// Outside, the store action the Borg walks to (or re-enters for) is the
/// request a later `store_exit` record names (review of #1414). A decision
/// outside for another store, or for none, ends the current visit; one for
/// the same store keeps it (a follow-up re-entry). A decision for no store
/// also drops the last request, so a later entry without a new one names
/// none (re-review of #1414).
fn note_request(st: &mut BorgState, chosen: bool) {
    if st.borg.in_shop { return; }
    let shop = if chosen { st.borg.goal.shop } else { -1 };
    st.think.town_live.entry_request = if shop >= 0 { planned(st) } else { None };
    if st.think.town_live.visit.as_ref().is_some_and(|v| v.shop != shop) {
        st.think.town_live.visit = None;
    }
}

fn choose_plan(st: &mut BorgState) -> bool {
    settle_sale(st);
    st.think.town_live.exit_reason = None;
    st.think.town_live.now_turn = Some((crate::engine::game_turn(), st.borg.time.now));
    if let Some(result) = visit_gate(st) { return result; }
    save_town_carry(st);
    // borg-reborn-rs (#1140, `deal_with_poison`): the poison first, and no
    // sale or excess trip while selling pays nothing during it.
    if let Some(a) = crate::borg_poison::town_triage_action(st) {
        recall_loadout::observe_command(st, false);
        return set_action(st, a);
    }
    let no_sale = crate::borg_poison::no_sale_now(st);
    if !no_sale {
        if let Some(a) = home_followup(st) { return set_action(st, a); }
    }
    // borg-reborn-rs (#1239): keep the historical order for control runs.
    let overloaded_shopping = shop_overloaded();
    if !overloaded_shopping && !no_sale && !recall_loadout::pending(st) {
        if let Some(a) = overflow_action(st) { return set_action(st, a); }
    }
    if st.borg.time.now.wrapping_sub(st.borg.time.level) > 2000
        || st.borg.antibounce_count > 1350 {
        if overloaded_shopping && crate::borg_town_budget::Facts::of(st).allowance() < 0 {
            st.think.town_live.departure_failure = Some("the town visit reached its time or movement limit");
            note_departure_room(st);
        }
        recall_loadout::observe_command(st, false);
        why(st, "the town visit reached its time or bounce limit");
        clear(st);
        return false;
    }
    // #1573: spare equipment first, before the arrival unload drops supplies
    // and before the urgent purchases, which skip the gear cleanup below.
    if !no_sale {
        if let Some(a) = unload_spare(st) { return set_action(st, a); }
    }
    if arrival_pending(st) && !no_sale {
        if let Some(decision) = unload_arrival_kit(st) {
            return decision;
        }
    }
    if overloaded_shopping && !no_sale {
        if let Some(a) = continue_loadout(st) { return set_action(st, a); }
        if let Some(a) = overflow_action(st).filter(|_| !preparing_loadout(st)) { return set_action(st, a); }
    }
    // Review of #1476: a lighter loadout the departure trim started.
    if departure_trimming(st) && !no_sale {
        if let Some(a) = continue_loadout(st) { return set_action(st, a); }
    }
    // borg-reborn-rs (#1239): finish the Recall-first transaction before replanning.
    if recall_loadout::pending(st) {
        if no_sale {
            recall_loadout::observe_command(st, false);
        } else if let Some(a) = recall_loadout::advance(st) {
            return set_action(st, a);
        }
        clear(st);
    }
    // While walking, retain only the destination. On entering a store the
    // plan is recomputed against freshly read inventory and stock indices.
    if !st.borg.in_shop && st.borg.goal.shop >= 0 && st.think.town_action.is_some() {
        return true;
    }
    if !no_sale {
        if let Some(restock) = exploration_restock(st) {
            return set_action(st, restock);
        }
    }
    let plan = crate::borg_town_shadow::live_plan(st);
    let a = plan.action;
    let recall_first = recall_loadout::enabled(st);
    // #1652: a purchase the pack has no slot for: an extra quiver allocation
    // gives way first. With the Recall-first loadout (#1239) the exchange
    // goes first (owner, review of #1653: it frees the weight as well as the
    // slot), and the trim waits for it below.
    if !recall_first && !no_sale && !plan.urgent_action && !loadout_pending(st) {
        if let Some(trim) = allocation_trim(st, plan.slot_value) { return set_action(st, trim); }
    }
    // After urgent shopping, clear redundant gear before optional purchases
    // can consume the rest of this town visit.
    let cutoff = crate::borg_junk::gear_alternatives();
    if cutoff > 0 && !no_sale && !plan.urgent_action {
        let cleanup = if gear_home_backups() {
            // Leave blocked urgent purchases to quiver relief and the
            // Recall-first exchange before changing the equipment plan.
            if recall_first && crate::borg_town_budget::Facts::of(st).allowance() < plan.urgent.weight {
                None
            } else {
                organize_gear(st)
            }
        } else {
            ranked_gear_cleanup(st, cutoff)
        };
        if let Some(cleanup) = cleanup { return set_action(st, cleanup); }
    }
    // #1417: before Recall, bring the pack up to the gate the descent reaches.
    if !no_sale && !plan.urgent_action && !loadout_pending(st) {
        if let Some(withdraw) = crate::borg_town_gate_reserve::withdraw(st) { return set_action(st, withdraw); }
    }
    // #1264: the earlier policy offers inferior spares before other disposals.
    if cutoff == 0 && !no_sale && matches!(a.code,
        action::LEAVE | action::DROP | action::SELL | action::STORE | action::SELL_HOME | action::DROP_HOME)
    {
        if let Some(sale) = inferior_spare_sale(st) { return set_action(st, sale); }
        if a.code == action::DROP || crate::borg_inventory::borg_first_empty_inventory_slot(st) < 0 {
            let code = if crate::borg_junk::exploration_first() { DROP_SURPLUS } else { action::DROP };
            let drop = crate::borg_junk::find_inferior_spare(st, |_, slot, item| {
                Some(TownAction { code, at: [-1, slot as i64, i64::from(item.iqty), 0] })
            });
            if let Some(drop) = drop { return set_action(st, drop); }
        }
    }
    // borg-reborn-rs (#1239): evaluate quiver trimming after shopping.
    let trim = if !unload_on_arrival(st) && !no_sale && (overloaded_shopping || !st.borg.in_shop)
        && (matches!(a.code, action::LEAVE | action::DROP | action::SELL | action::STORE)
            || recall_first && !plan.urgent_action)
    {
        let reserve = crate::params::value(crate::params::Param::town_quiver_trim_reserve);
        let allowance = crate::borg_town_budget::Facts::of(st).allowance();
        let required = if recall_first { plan.urgent.weight } else { 0 };
        // #1577: with the carry cost, a plain trim regains a speed point.
        let carry_short = crate::borg_town_carry::enabled().then(|| crate::borg_town_carry::trim_shortfall(st));
        let plain = if reserve > 0 && carry_short.map_or(allowance < required, |short| short > 0) {
            let shortfall = carry_short.unwrap_or(crate::borg_town_utility::departure_room().weight + required - allowance);
            crate::borg_junk::town_quiver_surplus(st, reserve, shortfall)
                .filter(|&slot| carry_trim_pays(st, slot, false))
                .map(|slot| quiver_drop(st, slot))
        } else { None };
        plain.or_else(|| enchanted_quiver_trim(st, required))
    } else { None };
    if !overloaded_shopping {
        if let Some(drop) = trim { return set_action(st, drop); }
    }
    // Finish shopping normally while carrying unidentified potions. A
    // purchase may identify the stack before the planner can sell it.
    if matches!(a.code, action::BUY | action::BUY_FOR_HOME | action::TAKE_HOME | action::LEAVE) {
        if let Some(refill) = crate::borg_healing_restock::purchase_among(st, Some(a), || healing_tier_offers(st)).filter(|_| {
            a.code == action::LEAVE || !crate::borg_healing_restock::carries_unknown_potion(st)
        }) {
            return set_action(st, refill);
        }
    }
    if let Some(drop) = trim {
        if st.borg.in_shop { why(st, "a quiver trim waits outside"); clear(st); return false; }
        return set_action(st, drop);
    }
    if !overloaded_shopping {
        let may_start = recall_first && !no_sale && !plan.urgent_action
            && (!st.borg.in_shop || (st.think.shop_num == BORG_HOME as i16
                && crate::borg_town_budget::Facts::of(st).allowance() >= plan.urgent.weight));
        if may_start {
            if let Some(swap) = crate::borg_town_home_budget::moves_left(st).then(|| recall_loadout::start(st, plan.urgent, plan.gold)).flatten() { return set_action(st, swap); }
        }
        // #1652: the exchange offered nothing (or is done): the quiver gives way.
        if may_start && !loadout_pending(st) {
            if let Some(trim) = allocation_trim(st, plan.slot_value) { return set_action(st, trim); }
        }
        if a.code == action::LEAVE && !no_sale {
            if let Some(decision) = departure_trim(st) { return decision; }
        }
        if a.code == action::LEAVE { note_departure_room(st); }
        return set_action(st, a);
    }
    // borg-reborn-rs (#1239): swap only after shopping and quiver trims.
    // Defer the decision at a shop so the wear step uses the dungeon UI.
    if a.code == action::LEAVE {
        let allowance = crate::borg_town_budget::Facts::of(st).allowance();
        let restoring = allowance >= 0;
        let already_preparing = departure_preparing(st);
        if !st.borg.in_shop && !no_sale && !restoring { st.think.town_live.departure = true; }
        if !st.borg.in_shop && !no_sale && (!restoring || !st.think.town_live.retained_gear.is_empty()) {
            let tried = st.think.town_live.departure_slots;
            if let Some(swap) = crate::borg_town_home_budget::moves_left(st).then(|| borg_town_loadout::propose(st, &tried, restoring)).flatten() {
                borg_note(st, if restoring { "# Town loadout: recovering a stored upgrade" }
                    else { "# Town loadout: preparing a lighter kit at Home" });
                st.think.town_live.departure_slots[swap.equipment_index()] = true;
                st.think.town_live.departure_swap = Some(swap);
                if let Some(a) = continue_loadout(st) { return set_action(st, a); }
            }
        }
        if departure_preparing(st) && !already_preparing {
            // The regular plan had no shopping left. Give recently acquired
            // surplus a chance to leave, with urgent purchases still allowed.
            let departure = crate::borg_town_shadow::live_plan(st).action;
            if departure.code != action::LEAVE { return set_action(st, departure); }
        }
        if !st.borg.in_shop || restoring { note_departure_room(st); }
    }
    set_action(st, a)
}

/// borg-reborn-rs (#1438): the Cure Critical Wounds the next depth band's gate
/// wants against what the visit leaves carried, for the trip the purchase
/// planner priced (`Journey::of`, the same depth). Weaker cures never count;
/// a shortage, whether the Alchemist was out or the purse was, is noted once
/// a visit, and the Recall decision then refuses the destination. Called as
/// the Borg leaves town (`leave_town`), the one exit shopping, a time limit
/// and the stairs all share.
pub(crate) fn note_ccw_shortage(st: &mut BorgState) {
    let journey = crate::borg_town_utility::Journey::of(st);
    let wanted = crate::borg_town_capability::ccw_gate_floor(st, &journey);
    let carried = st.borg.tr(crate::borg_headers::borg_trait_h::BI_ACCW);
    if carried >= wanted { return; }
    let level = st.borg.time.level;
    if st.think.town_live.ccw_noted_level.replace(level) == Some(level) { return; }
    let band = i64::from(crate::params::value(crate::params::Param::prepared_dl10_min_depth));
    let start = crate::borg_town_capability::ccw_floor_start();
    borg_note(st, &ccw_shortage_message(carried, wanted, journey.depth, band, start));
}

/// #1438's message for a trip at the gate's depth or deeper (the Recall decision
/// then refuses the destination); #1433 (review of #1478, P3): a shortage on an
/// earlier trip (bought from DL5) is a stocking target for the DL10 gate, not a
/// failed readiness check, and says so.
fn ccw_shortage_message(carried: i32, wanted: i32, depth: i64, band: i64, start: i64) -> String {
    if depth >= band {
        format!("# Town: leaving with {carried} of {wanted} Cure Critical Wounds for DL{depth}; weaker cures do not count (#1438)")
    } else {
        format!("# Town: leaving with {carried} of {wanted} Cure Critical Wounds; the DL{band} gate wants them, bought from DL{start} on (#1433)")
    }
}

#[cfg(test)]
mod ccw_shortage_tests {
    use super::ccw_shortage_message;

    #[test]
    fn an_early_shortage_names_the_gate_it_stocks_for() {
        let at_gate = ccw_shortage_message(1, 3, 10, 10, 5);
        assert!(at_gate.contains("1 of 3 Cure Critical Wounds for DL10"), "{at_gate}");
        let early = ccw_shortage_message(0, 3, 5, 10, 5);
        assert!(!early.contains("for DL5"), "not a readiness failure at DL5: {early}");
        assert!(early.contains("0 of 3") && early.contains("DL10 gate"), "{early}");
        // Review of #1478, P3: the start is the configured one, not the trip depth.
        let later = ccw_shortage_message(0, 3, 7, 10, 5);
        assert!(later.contains("bought from DL5 on") && !later.contains("DL7"), "{later}");
    }
}

/// borg-reborn-rs (#859): what a departure leaves free, against the room
/// `town_departure_free_weight` and `town_departure_free_slots` ask for, in
/// the messages a zoo run counts. Nothing when both are off.
/// borg-reborn-rs (#1239): also report overload and its cause at departure.
fn note_departure_room(st: &mut BorgState) {
    let room = crate::borg_town_utility::departure_room();
    let facts = crate::borg_town_budget::Facts::of(st);
    if room == crate::borg_town_utility::Room::default() && (!shop_overloaded() || facts.allowance() >= 0) { return; }
    let level = st.borg.time.level;
    if st.think.town_live.room_noted_level.replace(level) == Some(level) { return; }
    if shop_overloaded() && facts.allowance() < 0 {
        let reason = st.think.town_live.departure_failure
            .unwrap_or("no safe lighter loadout with room at Home");
        borg_note(st, &format!("# Town loadout: leaving over the carry allowance; {reason}"));
    }
    let pack = &st.items.items[..crate::borg_item::inven_wield() as usize];
    let slots = facts.pack_capacity - crate::borg_town_stock::pack_slots_used_of(pack);
    let note = format!("# Town departure room: weight {} free (keep {}), slots {} free (keep {})",
        facts.allowance(), room.weight, slots, room.slots);
    borg_note(st, &note);
    // borg-reborn-rs (#1577): what the load costs at departure, when it costs speed.
    let lost = crate::borg_town_carry::slowed(st);
    if crate::borg_town_carry::enabled() && lost > 0 {
        let top = crate::borg_town_carry::live(st).map_or(0, |kit| kit.carry.top);
        borg_note(st, &format!("# Town departure load: {lost} speed lost to weight (durable speed {top} unloaded)"));
    }
}

/// Execute the planned store action; each attempt and its outcome join the
/// visit's record (re-review of #1414).
pub fn execute_store(st: &mut BorgState) -> bool {
    let action = planned(st);
    let queued = execute_store_action(st);
    #[cfg(feature = "test-town-review")]
    if queued && std::env::var("BORG_TEST_DROP_STORE_COMMAND").ok().and_then(|v| v.parse::<i16>().ok()) == Some(st.think.shop_num) {
        // The native regression drops the queued command, as if the game had
        // refused it: settlement then finds that nothing changed.
        crate::borg_io::borg_flush(st);
        for _ in 0..3 { crate::borg_io::borg_keypress(st, crate::borg_io::ESCAPE); }
    }
    if let Some(action) = action {
        let outcome = if queued { QUEUED } else { st.think.town_live.exit_reason.unwrap_or("not queued") };
        record_attempt(st, action, outcome);
    }
    queued
}

fn execute_store_action(st: &mut BorgState) -> bool {
    let Some(a) = st.think.town_action else { why(st, "no planned action"); return false; };
    if st.borg.goal.shop != st.think.shop_num || st.think.shop_num < 0 {
        why(st, "the planned action is for another store");
        return false;
    }
    // borg-reborn-rs (#1395): the native regression refuses one store's
    // transactions and keeps the destination, as the #1395 Warrior's inside
    // handler did, to check that the Borg does not re-enter at a frozen turn.
    #[cfg(feature = "test-town-review")]
    if std::env::var("BORG_TEST_REFUSE_STORE").ok().and_then(|v| v.parse::<i16>().ok()) == Some(st.think.shop_num) {
        why(st, "test: the store refuses (BORG_TEST_REFUSE_STORE)");
        return false;
    }
    if a.code == recall_loadout::WEAR {
        recall_loadout::wear(st, a.at[1] as i32);
        clear(st);
        return true;
    }
    let home_disposal = matches!(a.code, action::SELL_HOME | action::DROP_HOME);
    let purchase = matches!(a.code, action::BUY | action::BUY_FOR_HOME);
    if home_disposal || purchase || a.code == action::TAKE_HOME {
        let shop = st.think.shop_num as usize;
        let slot = a.at[1] as usize;
        let Some(item) = st.store.shops[shop].ware.get(slot).copied().filter(|i| i.iqty > 0) else {
            why(st, "the planned ware is gone");
            clear(st);
            return false;
        };
        let offer = crate::engine::store_stock(&st.access, shop).get(slot)
            .copied();
        let gold = st.borg.tr(crate::borg_headers::borg_trait_h::BI_GOLD);
        let reserve = st.cfg(crate::borg_headers::borg_h::BORG_SUM_EXCLUDED_FROM_BLACK_MARKET);
        // The configured share, not the purse threshold (#1103): the plan this
        // action comes from was made at this purse (it is rebuilt after every
        // action) and has already closed the Black Market to ordinary purchases
        // below the threshold; an urgent one keeps the cap (review of #1112, F1).
        let percentage = st.cfg(crate::borg_headers::borg_h::BORG_BLACK_MARKET_MAX_PERCENTAGE);
        let protects_gold = shop == crate::borg_town_stock::BORG_BLACK_MARKET && (reserve > 0 || percentage >= 0);
        let mut purchase_gold = if protects_gold {
            crate::borg_town_budget::black_market_budget(i64::from(gold), i64::from(reserve), i64::from(percentage), 0) as i32
        } else { gold };
        let recall_floor = crate::borg_store_buy::recall_purchase_floor();
        // #859: an urgent Recall (the dive gate's) is not held back by the floor.
        let protects_recall = a.code == action::BUY && recall_floor > 0
            && crate::borg_town_budget::is_recall_scroll(st, item.tval, item.sval)
            && !crate::borg_town_utility::recall_urgent(st);
        if protects_recall {
            purchase_gold = purchase_gold.min(crate::borg_store_buy::recall_purchase_budget(i64::from(gold), recall_floor) as i32);
        }
        let weight_room = shopping_weight_capacity(st, item.weight);
        let reserve_restock = weight_room == 0 && matches!(a.code, action::BUY | action::TAKE_HOME)
            && exploration_restock(st).is_some_and(|route| route.code == a.code && route.at[..2] == a.at[..2]);
        let room_under_cap = if home_disposal { i32::MAX }
            else { acquisition_room(st, item.tval, item.kind).min(weight_room.max(i32::from(reserve_restock))) };
        let mut fits = room_under_cap > 0 && offer.is_some_and(|o| o.carry_capacity() > 0);
        let mut qty = 1;
        if let Some(offer) = offer.filter(|_| fits && a.code == action::TAKE_HOME) {
            qty = purchase_quantity(a.at[2], item.iqty, offer.carry_capacity().min(room_under_cap), 0, 0);
        }
        if let Some(offer) = offer.filter(|_| fits && purchase) {
            qty = purchase_quantity(a.at[2], item.iqty, offer.carry_capacity().min(room_under_cap),
                offer.purchase_quote(shop), purchase_gold);
            if protects_gold || protects_recall {
                let priced = (1..=qty).rev().find(|&n| offer.purchase_quote_quantity(shop, n) <= purchase_gold);
                fits = priced.is_some();
                qty = priced.unwrap_or(1);
            }
        }
        if let Some(offer) = offer.filter(|_| home_disposal) {
            if a.code == action::DROP_HOME || crate::borg_town_home::enabled(st) || batch_home_disposal(st, &item) {
                qty = purchase_quantity(a.at[2], item.iqty, offer.carry_capacity(), 0, 0);
            }
        }
        let home_intent = if a.code == action::BUY_FOR_HOME {
            Some(HomeIntent::Stash)
        } else if home_disposal && (crate::borg_town_home::enabled(st)
            || crate::borg_junk::gear_alternatives() > 0) && !loadout_pending(st) {
            let destination = if a.code == action::DROP_HOME { -1 } else { a.at[0] as i16 };
            Some(HomeIntent::Dispose(destination))
        } else { None };
        let kind_before = home_intent.map_or(0, |_| carried_kind(st, item.kind));
        // Re-review of #1674 at 8e16e113 (P2): a device bought back is judged
        // at the quantity settled on here. Re-review at 03cb58cd (P2): another
        // quantity the room and gold allow is taken instead when it is no
        // buy-back; the offer is refused (for use only, `refused_buybacks`)
        // only when none is.
        if !home_disposal && fits && visit_no_buyback() && undoes_disposal(&st.think.town_live.disposed, &item, qty) {
            let most = offer.map_or(qty, |offer| {
                let room = offer.carry_capacity().min(room_under_cap);
                let most = if purchase {
                    purchase_quantity(i64::from(item.iqty), item.iqty, room, offer.purchase_quote(shop), purchase_gold)
                } else { purchase_quantity(i64::from(item.iqty), item.iqty, room, 0, 0) };
                if purchase && (protects_gold || protects_recall) {
                    (1..=most).rev().find(|&n| offer.purchase_quote_quantity(shop, n) <= purchase_gold).unwrap_or(qty)
                } else { most }
            }).max(qty);
            match buyback_free_quantity(&st.think.town_live.disposed, &item, qty, most) {
                Some(other) => {
                    borg_note(st, &format!("# Town plan: taking {other} instead of {qty}: {qty} would buy back what this visit disposed of"));
                    qty = other;
                }
                None => {
                    st.think.town_live.refused_buybacks.push((SaleStamp::of(shop as i16, slot, &item), CarryContext::of(st)));
                    borg_note(st, "# Town plan: the purchase would buy back what this visit disposed of");
                    recall_loadout::observe_command(st, false);
                    why(st, "the purchase would buy back what this visit disposed of");
                    clear(st);
                    return false;
                }
            }
        }
        let attempt = BuyAttempt { offer: SaleStamp::of(shop as i16, slot, &item),
            context: CarryContext::of(st), item, keep: !home_disposal, home_intent, kind_before, qty };
        if !fits {
            st.think.town_live.rejected_buys.push(attempt);
            borg_note(st, "# Town plan: native carrying preflight rejected purchase");
            recall_loadout::observe_command(st, false);
            why(st, "the carrying preflight rejected the purchase");
            clear(st);
            return false;
        }
        if reserve_restock {
            borg_note(st, "# Town restock: accepting weight for an exploration reserve");
        }
        st.think.town_live.pending_buy = Some(attempt);
    }
    let reason = if a.code == action::BUY_FOR_HOME { Some("buying a reserve") }
        else if home_disposal && st.think.town_live.pending_buy.as_ref().is_some_and(|b| b.home_intent.is_some()) {
            Some("withdrawing low-priority stock")
        } else if a.code == action::STORE && st.think.town_live.stash.is_some() { Some("storing a reserve") }
        else { None };
    if let Some(reason) = reason { borg_note(st, &format!("# Home reserve: {reason}")); }
    borg_note(st, &format!("# Town plan executing action {} at shop {} slot {}", a.code, st.think.shop_num, a.at[1]));
    let moved = HomeMove::pending(st, a);
    let executed = match a.code {
        action::BUY | action::BUY_FOR_HOME | action::TAKE_HOME => crate::borg_store_buy::borg_think_shop_buy(st),
        action::SELL_HOME | action::DROP_HOME => crate::borg_store_buy::take_selected_for_disposal(st),
        action::SELL | action::STORE => {
            let slot = a.at[1] as usize;
            let stamp = SaleStamp::of(st.think.shop_num, slot, &st.items.items[slot]);
            // PR #1459 rereview: the exact merge check at the store itself. A supply
            // that needs a slot its group has not got is refused, once, and held.
            if a.code == action::STORE && st.think.shop_num == BORG_HOME as i16
                && !crate::borg_town_home_budget::deposit_fits(st, &st.items.items[slot], a.at[2] as i32)
            {
                st.think.town_live.rejected_sales.push(stamp);
                borg_note(st, "# Home budget: no slot in the group for this deposit");
                st.think.town_action = None;
                why(st, "the Home budget has no slot for the deposit");
                return false;
            }
            let sold = crate::borg_store_sell::sell_selected_quantity(st, a.at[2] as i32);
            if a.code == action::STORE && st.think.town_live.stash == Some(st.items.items[slot].kind) {
                st.think.town_live.stash = None;
            }
            if a.code == action::SELL && st.think.town_live.disposal.is_some_and(|d|
                d.shop == st.think.shop_num && borg_town_home::same_variant(&st.items.items[slot], &d.item))
            {
                st.think.town_live.disposal = None;
            }
            if sold { st.think.town_live.pending_sale = Some(stamp); }
            sold
        }
        _ => false,
    };
    if recall_loadout::pending(st) { recall_loadout::observe_command(st, executed); }
    if executed {
        st.think.town_live.pending_home = moved;
        st.think.town_action = None;
    }
    else {
        st.think.town_live.pending_buy = None;
        why(st, "the transaction could not be queued");
    }
    executed
}

/// The copies a planned drop types: the plan's split when the stack may be
/// split (it is one of `splits`' kinds) and the split leaves some carried,
/// else the whole stack.
fn drop_quantity(planned: i64, qty: i64, splits: bool) -> i64 {
    if splits && (1..qty).contains(&planned) { planned } else { qty }
}

/// borg-reborn-rs (#1397): with `town_drop_clear_floor`, the plain DROP
/// first steps off a shop entrance, stairs or a pile
/// (`borg_junk::step_to_drop_floor`); 0 drops wherever the Borg stands, as
/// before #1397.
fn drop_floor_step(st: &mut BorgState) -> Option<bool> {
    if crate::params::value(crate::params::Param::town_drop_clear_floor) == 0 { return None; }
    crate::borg_junk::step_to_drop_floor(st)
}

/// A drop is an outside action, not a request to route to shop -1.
pub fn execute_outside(st: &mut BorgState) -> bool {
    if !active(st) || st.borg.in_shop { return false; }
    let Some(a) = st.think.town_action else { return false; };
    let slot = a.at[1] as usize;
    if a.code == WEAR_UPGRADE {
        let worn = crate::borg_item_wear::wear_ranked_upgrade(st, slot, a.at[3] as usize);
        clear(st);
        return worn;
    }
    if a.code == recall_loadout::WEAR {
        recall_loadout::wear(st, slot as i32);
        clear(st);
        return true;
    }
    // borg-reborn-rs (#1239): run the wear step using the dungeon UI.
    if a.code == WEAR_FOR_DEPARTURE {
        // cmd-obj.c:do_cmd_wield (265–336), obj-gear.c:inven_wield
        // (930–1008). A single pack item frees its slot on wield.
        borg_keypress(st, u32::from(b'w'));
        borg_keypress(st, crate::engine::all_letters_nohjkl(slot as i32) as i8 as u32);
        clear(st);
        return true;
    }
    if a.code == DROP_SURPLUS {
        let acted = crate::borg_junk::drop_surplus(st, crate::borg_junk::SurplusDrop {
            slot, quantity: a.at[2] as u8, sell_first: false,
        });
        clear(st);
        return acted;
    }
    if a.code != action::DROP { return false; }
    let Some(item) = st.items.items.get(slot) else { clear(st); return false; };
    let qty = i64::from(item.iqty);
    if qty == 0 { clear(st); return false; }
    let stock = HomeStock::of(item);
    if drop_rejected_at(&st.think.town_live.rejected_drops, stock, crate::engine::game_turn()) {
        clear(st);
        return false;
    }
    if slot >= crate::borg_item::quiver_start() as usize {
        let reserve = crate::params::value(crate::params::Param::town_quiver_trim_reserve);
        // #1652 (review of #1653): only the allocation trim's own drop runs at
        // a reserve of 0; it keeps its own floor (`borg_town_quiver::reserve`).
        let allocation = a.at[3] == ALLOCATION_TRIM && crate::borg_town_quiver::enabled();
        if reserve == 0 && !allocation || a.at[2] != qty { clear(st); return false; }
        // borg-reborn-rs (#1397): never drop from a shop entrance or stairs.
        let (enchanted, kind) = (item.to_h != 0 || item.to_d != 0, item.kind);
        if let Some(stepped) = drop_floor_step(st) { clear(st); return stepped; }
        // borg-reborn-rs (#1239): settle the trim from refreshed inventory.
        // #1652: an allocation trim's kind is not bought back this visit either.
        if shop_overloaded() || enchanted || allocation {
            st.think.town_live.pending_quiver_trim = Some((kind, carried_kind(st, kind), enchanted));
        }
        if enchanted {
            borg_note(st, &format!("# Quiver before trim: {} usable shots, {} free pack slots",
                crate::borg_junk::usable_quiver_count(st), crate::engine::pack_slots_free()));
        }
        crate::borg_junk::town_drop_quiver_stack(st, slot, qty);
        note_pending_drop(st, stock, None);
        clear(st);
        return true;
    }
    if slot >= crate::borg_item::inven_wield() as usize { clear(st); return false; }
    // A split Restore Life Levels stack leaves the protected copies carried.
    // borg-reborn-rs (#1151, review of #1155): so does a split fuel stack
    // (torches, flasks), whose floor is the light reserve. Other drops stay
    // whole: a split applied to every drop moved a smoke game (review of #989).
    // borg-reborn-rs (#1239): departure can split above the trip reserve.
    let fuel = matches!(u32::from(item.tval),
        crate::headers::list_tvals_h::TV_LIGHT | crate::headers::list_tvals_h::TV_FLASK);
    let home_disposal = st.think.town_live.disposal
        .is_some_and(|d| d.shop < 0 && borg_town_home::same_variant(item, &d.item));
    let splits = home_disposal || (crate::borg_item_use::is_restore_life(item, st.item_val.sv_potion_restore_life)
        && crate::borg_town_capability::restore_life_reserve(st) > 0) || home_at_limit(st, item) || fuel || departure_preparing(st);
    let drop_qty = drop_quantity(a.at[2], qty, splits);
    if i64::from(crate::borg_store_sell::disposable_book_quantity(st, item, drop_qty as i32)) < drop_qty {
        clear(st);
        return false;
    }
    // borg-reborn-rs (#1397): the first think after a shop visit is on its
    // entrance, where no object can lie: step to clear floor, then drop.
    if let Some(stepped) = drop_floor_step(st) { clear(st); return stepped; }
    let letter = crate::engine::all_letters_nohjkl(slot as i32) as i8 as u32;
    let disposal = if home_disposal { st.think.town_live.disposal.take() } else { None };
    if home_disposal {
        borg_note(st, "# Home reserve: discarding lower-priority stock");
    } else if drop_qty < qty && departure_preparing(st) {
        borg_note(st, "# Town plan dropping surplus copies for departure");
    } else {
        borg_note(st, "# Town plan dropping worthless stack");
    }
    borg_keypress(st, u32::from(b'{'));
    borg_keypress(st, letter);
    borg_keypresses(st, b"borg ignore");
    borg_keypress(st, KC_ENTER);
    borg_keypress(st, u32::from(b'd'));
    borg_keypress(st, letter);
    if qty > 1 {
        borg_keypresses(st, drop_qty.to_string().as_bytes());
        borg_keypress(st, KC_ENTER);
    }
    note_pending_drop(st, stock, disposal);
    clear(st);
    true
}

/// borg-reborn-rs (#1399): remember the drop just queued, to settle it on
/// the next town decision.
fn note_pending_drop(st: &mut BorgState, stock: HomeStock, disposal: Option<HomeDisposal>) {
    st.think.town_live.pending_drop = Some(DropAttempt {
        stock, carried: stock.carried(st), turn: crate::engine::game_turn(), disposal,
    });
}

fn settle_quiver_trim(st: &mut BorgState) -> bool {
    let Some((kind, before, enchanted)) = st.think.town_live.pending_quiver_trim.take() else { return false; };
    if carried_kind(st, kind) >= before { return false; }
    if !st.think.town_live.trimmed_quiver_kinds.contains(&kind) {
        st.think.town_live.trimmed_quiver_kinds.push(kind);
    }
    enchanted
}

/// Use a shop with room for the whole inferior spare stack.
pub(crate) fn inferior_spare_sale(st: &mut BorgState) -> Option<TownAction> {
    crate::borg_junk::find_inferior_spare(st, |st, slot, item| spare_sale(st, slot, item, item.iqty))
}

fn ranked_gear_cleanup(st: &mut BorgState, cutoff: usize) -> Option<TownAction> {
    if loadout_pending(st) { return None; }
    if let Some(drop) = crate::borg_junk::ranked_pack_spare(st, cutoff) {
        return spare_sale(st, drop.slot, &st.items.items[drop.slot], drop.quantity)
            .or(Some(TownAction { code: DROP_SURPLUS,
                at: [-1, drop.slot as i64, i64::from(drop.quantity), 0] }));
    }
    for slot in 0..st.store.shops[BORG_HOME].ware.len() {
        let quantity = crate::borg_spare_gear::redundant_copies(st, crate::borg_spare_gear::GearLocation::Home(slot), cutoff);
        if let Some(action) = release_home_gear(st, slot, quantity) { return Some(action); }
    }
    None
}

fn release_home_gear(st: &BorgState, slot: usize, quantity: u8) -> Option<TownAction> {
    // #1573 (review of #1578): a piece the unload stored this visit stays.
    if unload_active(st) && home_moved(st, &st.store.shops[BORG_HOME].ware[slot], true) { return None; }
    release_home_stack(st, slot, quantity)
}

/// `release_home_gear` without the guard for this visit's deposits: a piece
/// the #1586 displacement releases leaves for good, and a piece taken from
/// Home this visit is not stored again (`unload_spare`).
fn release_home_stack(st: &BorgState, slot: usize, quantity: u8) -> Option<TownAction> {
    if quantity == 0 || withdrawal_rejected(st, BORG_HOME as i16, slot) { return None; }
    let item = &st.store.shops[BORG_HOME].ware[slot];
    let stock = crate::engine::store_stock(&st.access, BORG_HOME);
    let offer = stock.get(slot)?;
    let quantity = i32::from(quantity).min(offer.carry_capacity());
    if quantity <= 0 { return None; }
    let sale = (0..BORG_HOME).find(|&shop| crate::borg_store_sell::borg_store_buys(item, shop as i32)
        && !sale_rejected(st, shop as i16, item) && sale_accepted(offer.sale_quote(shop, quantity), item)
        && offer.store_accepts_quantity(shop, quantity));
    Some(sale.map_or(
        TownAction { code: action::DROP_HOME, at: [BORG_HOME as i64, slot as i64, i64::from(quantity), 0] },
        |shop| TownAction { code: action::SELL_HOME, at: [shop as i64, slot as i64, i64::from(quantity), 0] }))
}

/// #1315: the copy-limit cleanup, for the native town fixtures.
#[cfg(feature = "test-town-loadout")]
pub(crate) fn overflow_action_for_test(st: &BorgState) -> Option<TownAction> {
    overflow_action(st)
}

/// #1315: the ranked gear step, for the native town fixtures.
#[cfg(feature = "test-town-loadout")]
pub(crate) fn organize_gear_for_test(st: &mut BorgState) -> Option<TownAction> {
    organize_gear(st)
}

fn organize_gear(st: &mut BorgState) -> Option<TownAction> {
    use crate::borg_spare_gear::{can_rank, cleanup_slot, gear_plan, planned_slot, redundant_copies, GearLocation};
    if preparing_loadout(st) || crate::engine::player_is_shapechanged() { return None; }
    if !st.borg.in_shop && !crate::borg_item_wear::ranked_wear_safe(st) { return None; }
    let pack = crate::borg_item::inven_wield() as usize;
    let groups: std::collections::BTreeSet<_> = st.items.items[..pack].iter()
        .filter_map(|item| cleanup_slot(st, item))
        .chain(st.store.shops[BORG_HOME].ware.iter().filter_map(planned_slot)).collect();
    let mut release_pack = crate::borg_junk::surplus_light_drop(st).and_then(|drop| pack_gear_disposal(st, drop.slot, drop.quantity));
    let mut release_home = None;
    let mut stash = None;
    for group in groups {
        let plan = gear_plan(st, group, true);
        match plan.upgrade {
            // Review of #1506: the whole-kit check of `borg_wear_stuff`, so the
            // organizer does not wear what the ordinary pass declined.
            Some((GearLocation::Pack(slot), target)) if crate::borg_item_wear::ranked_wear_fits(st, slot, target)
                && !crate::borg_item_wear::ranked_upgrade_lowers_power(st, slot, target) => {
                return Some(TownAction { code: WEAR_UPGRADE, at: [-1, slot as i64, 1, target as i64] });
            }
            Some((GearLocation::Home(slot), _)) => {
                let item = &st.store.shops[BORG_HOME].ware[slot];
                if !buy_rejected(st, BORG_HOME as i16, slot) && shopping_weight_capacity(st, item.weight) > 0
                    && crate::engine::store_stock(&st.access, BORG_HOME).get(slot).is_some_and(|o| o.carry_capacity() > 0)
                {
                    return Some(TownAction { code: action::TAKE_HOME, at: [BORG_HOME as i64, slot as i64, 1, 0] });
                }
            }
            _ => {}
        }
        // Review of #1311: the planned upgrade was not made on this pass, so
        // gear that beats the worn piece stays.
        let pending = plan.upgrade.is_some();
        for entry in plan.stock {
            match entry.source {
                GearLocation::Pack(slot) => {
                    let item = &st.items.items[slot];
                    // #1573 (re-review of #1578): one copy of a blocked upgrade stays.
                    let release = if unload_active(st) {
                        kept_upgrade_release(entry.release, item.iqty, entry.beats_worn, pending,
                            crate::engine::pack_slots_free() == 0)
                    } else { entry.release };
                    if release > 0 && release_pack.is_none() && !(pending && entry.beats_worn) {
                        release_pack = pack_gear_disposal(st, slot, release);
                    }
                    // A withdrawn inferior variant does not block storing
                    // the selected backup of the same kind.
                    // #1315: the active swap is carried; a swap at Home is
                    // never used (borg_trait_swap.rs reads the pack only).
                    if entry.stash > 0 && stash.is_none()
                        && crate::borg_town_home_budget::moves_left(st)
                        && !crate::borg_town_home_budget::outside(st, item)
                        // #1573 (fourth review of #1578): the early cleanup runs
                        // before the planner records its Home budget; keep the cap.
                        && (!unload_active(st) || home_gear_room(st, slot, entry.stash))
                        && !crate::borg_junk::is_swap(st, slot as i32)
                        && !sale_rejected(st, BORG_HOME as i16, item)
                        && crate::engine::inven_object(&st.access, slot)
                            .is_some_and(|o| o.store_accepts_quantity(BORG_HOME, i32::from(entry.stash)))
                    {
                        stash = Some(TownAction { code: action::STORE,
                            at: [BORG_HOME as i64, slot as i64, i64::from(entry.stash), 0] });
                    }
                }
                GearLocation::Home(slot) if release_home.is_none() && !(pending && entry.beats_worn) => {
                    release_home = release_home_gear(st, slot, entry.release);
                }
                _ => {}
            }
        }
    }
    if release_pack.is_none() {
        release_pack = crate::borg_junk::unplanned_pack_excess(st, false)
            .or_else(|| crate::borg_spare_gear::unknown_rune_excess(st, false))
            .and_then(|drop| pack_gear_disposal(st, drop.slot, drop.quantity));
    }
    // #1435: gear the Home budget has put outside the gear group leaves
    // (sold, or dropped when no shop buys it), the lowest ranked first by
    // the order of the stock; a staged loadout stays.
    if release_home.is_none() && crate::borg_town_home_budget::enabled() {
        for slot in 0..st.store.shops[BORG_HOME].ware.len() {
            let item = &st.store.shops[BORG_HOME].ware[slot];
            if item.iqty == 0 || !crate::borg_town_home_budget::outside(st, item)
                || crate::borg_town_home::gear_slot(item).is_none() || retained_home_gear(st, slot)
            { continue; }
            let item = *item;
            if !crate::borg_town_home_budget::may_remove(st, &item) { continue; }
            release_home = release_home_gear(st, slot, item.iqty);
            if release_home.is_some() { break; }
        }
    }
    if release_home.is_none() {
        for slot in 0..st.store.shops[BORG_HOME].ware.len() {
            let item = &st.store.shops[BORG_HOME].ware[slot];
            if !can_rank(item) || planned_slot(item).is_some() { continue; }
            let quantity = redundant_copies(st, GearLocation::Home(slot), crate::borg_junk::unplanned_gear_cutoff());
            release_home = release_home_gear(st, slot, quantity);
            if release_home.is_some() { break; }
        }
    }
    release_pack.or(release_home).or(stash)
}

/// #1573: where a spare piece of equipment goes: an identified piece to Home
/// while Home accepts it; else to a shop that takes it (`shop`: offered for an
/// unidentified piece, which the transfer identifies, and for one the gear
/// plan releases); otherwise to the floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpareDestination {
    Home,
    Shop(usize),
    Discard,
}

fn spare_destination(identified: bool, home_accepts: bool, shop: Option<usize>) -> SpareDestination {
    match shop {
        _ if identified && home_accepts => SpareDestination::Home,
        Some(shop) => SpareDestination::Shop(shop),
        None => SpareDestination::Discard,
    }
}

/// #1573: pack equipment the unload may clear. Lights (fuel and the light
/// reserve, #1546), diggers (the engine wields a carried one to tunnel,
/// cmd-cave.c:534-583), throwing weapons (#1200), the One Ring, the active
/// swap and a piece with the player's own inscription keep their own rules.
fn spare_unload_kind(item: &borg_item, swap: bool) -> bool {
    use crate::headers::list_tvals_h::{TV_DIGGING, TV_LIGHT};
    item.iqty > 0 && crate::borg_spare_gear::wearable_tval(item.tval)
        && !matches!(u32::from(item.tval), TV_LIGHT | TV_DIGGING)
        && !item.one_ring && !swap
        && !crate::engine::flag_has(&item.flags, crate::headers::list_object_flags_h::OF_THROWING as i32)
        && crate::borg_spare_gear::game_tags_only(&item.desc)
}

/// #1573: what the ranked gear plan does with a pack piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SparePlan {
    /// The plan wears it next, or keeps it while its upgrade waits (review
    /// of #1311: a piece that beats the worn one).
    Wear,
    /// Review of #1578: a stack that beats the worn piece, which the plan
    /// cannot wear while the pack is full and the stack would not leave its
    /// slot (`gear_plan`'s `wear_allowed`). One copy stays; with one left, the
    /// plan can wear it.
    KeepOne,
    /// The plan releases every copy.
    Release,
    /// A backup, or a piece the plan does not rank.
    Spare,
}

/// #1573 (re-review of #1578): the copies of a pack stack the ranked cleanup
/// may release. A stack that beats the worn piece while no upgrade is chosen
/// (`pending` false) and a full pack keeps the plan from wearing one (the
/// stack would not leave its slot) keeps one copy, even when the melee cap
/// releases every copy.
fn kept_upgrade_release(release: u8, copies: u8, beats_worn: bool, pending: bool, pack_full: bool) -> u8 {
    if beats_worn && !pending && pack_full && copies > 1 { release.min(copies - 1) } else { release }
}

fn spare_plan(st: &mut BorgState, slot: usize) -> SparePlan {
    use crate::borg_spare_gear::{gear_plan, planned_slot, GearLocation};
    let Some(group) = planned_slot(&st.items.items[slot]) else { return SparePlan::Spare; };
    let plan = gear_plan(st, group, true);
    let entry = plan.stock.iter().find(|entry| entry.source == GearLocation::Pack(slot));
    let beats_worn = entry.is_some_and(|entry| entry.beats_worn);
    let blocked = st.items.items[slot].iqty > 1 && crate::engine::pack_slots_free() == 0;
    match plan.upgrade {
        Some((GearLocation::Pack(source), _)) if source == slot => return SparePlan::Wear,
        Some(_) if beats_worn => return SparePlan::Wear,
        None if beats_worn && blocked => return SparePlan::KeepOne,
        _ => {}
    }
    if entry.is_some_and(|entry| entry.stash == 0 && entry.release >= st.items.items[slot].iqty) {
        SparePlan::Release
    } else {
        SparePlan::Spare
    }
}

/// #1573 (owner): "at the first opportunity in town, clear every spare
/// equipment item PBorg has no plan to wear". The first pack piece found
/// goes to Home (identified) or to a shop (unidentified: a shop sale
/// teaches every rune, store.c:532-534 and 1948-1952, at 0 gold under
/// `birth_no_selling`), else it is dropped. A refused deposit or sale is
/// remembered for the visit (`sale_rejected`), so the next decision drops it.
/// #1573: the unload applies. The ranked gear plan names what the Borg plans
/// to wear; the Recall-first exchange (town_shop_overloaded 0 or 1) wears a
/// lighter carried piece, so it is off there.
fn unload_active(st: &BorgState) -> bool {
    unload_spares() && gear_home_backups() && !recall_loadout::enabled(st)
        && active(st) && st.cfg(BORG_TOWN_NO_STORES) == 0 && !loadout_pending(st)
        && !recall_loadout::pending(st) && !departure_trimming(st) && !crate::engine::player_is_shapechanged()
}

/// #1573: Home takes `qty` copies of the identified pack piece in `slot`: the
/// native store has room, the #1435 budget has room in its gear group (a
/// merge the engine accepts needs no slot, reviews of #1578) and keeps the piece inside, moves
/// are left, and Home has not refused it this visit.
fn home_takes_spare(st: &BorgState, slot: usize, qty: u8) -> bool {
    let item = &st.items.items[slot];
    item.aware && !item.needs_ident && crate::borg_town_home_budget::moves_left(st)
        && !crate::borg_town_home_budget::outside(st, item)
        && !sale_rejected(st, BORG_HOME as i16, item)
        && home_gear_room(st, slot, qty)
        && crate::engine::inven_object(&st.access, slot)
            .is_some_and(|o| o.store_accepts_quantity(BORG_HOME, i32::from(qty)))
}

/// #1416: a released melee weapon is over the cap of spare melee weapons at
/// Home and in the pack together, so Home has no room for it.
fn over_melee_cap(item: &borg_item) -> bool {
    home_melee_spares() > 0 && crate::borg_spare_gear::melee_weapon(item)
}

/// #1573 (reviews of #1578): `qty` copies of the pack piece in `slot` fit the
/// #1435 gear group at Home: the deposit merges into a Home stack by the
/// engine's own test (`CarriedObject::merges_into`), or the group has a slot.
fn home_gear_room(st: &BorgState, slot: usize, qty: u8) -> bool {
    crate::engine::inven_object(&st.access, slot).is_some_and(|o| {
        let merges = crate::engine::store_stock(&st.access, BORG_HOME).into_iter()
            .any(|home| o.merges_into(home, i32::from(qty)));
        crate::borg_town_home_budget::gear_room_for(st, merges)
    })
}

/// #1573 (review of #1578): while the unload applies, an identified spare the
/// ranked cleanup releases goes to Home first, when Home takes it.
fn spare_home_deposit(st: &BorgState, slot: usize, qty: u8) -> Option<TownAction> {
    let item = &st.items.items[slot];
    (unload_active(st)
        && (spare_unload_kind(item, crate::borg_junk::is_swap(st, slot as i32))
            // #1589 (review): a light that gives the class no light follows #1573 too.
            || crate::borg_light::unsuitable_light(st, item))
        && !over_melee_cap(item) && home_takes_spare(st, slot, qty))
        .then(|| TownAction { code: action::STORE, at: [BORG_HOME as i64, slot as i64, i64::from(qty), 0] })
}

/// #1573 (review of #1578): the shops that buy a piece, by the Borg's table and
/// by the native buy lists the table leaves out: the General Store buys
/// lights and cloaks, the Armoury cloaks (lib/gamedata/store.txt:43, 48 and
/// 84). The Black Market has no buy list and takes anything, whatever
/// `birth_no_selling` (store.c:store_will_buy, 524-555; re-review of #1578).
fn native_store_buys(item: &borg_item, shop: i32) -> bool {
    use crate::headers::list_tvals_h::{TV_CLOAK, TV_LIGHT};
    crate::borg_store_sell::borg_store_buys(item, shop) || match (shop, u32::from(item.tval)) {
        (0, TV_LIGHT | TV_CLOAK) | (1, TV_CLOAK) | (6, _) => true,
        _ => false,
    }
}

/// #1573 (owner): "at the first opportunity in town, clear every spare
/// equipment item PBorg has no plan to wear". The ranked cleanup runs first,
/// now ahead of the urgent purchases: it wears upgrades, makes Home room for
/// backups (#1435) and releases what the plan releases, an identified piece to
/// Home first (`spare_home_deposit`). Then the first pack piece still carried
/// goes to Home (identified), or to a shop (unidentified: a shop sale teaches
/// every rune, store.c:532-534 and 1948-1952, at 0 gold under
/// `birth_no_selling`; or released by the plan), else it is dropped. A refused
/// deposit or sale is remembered for the visit (`sale_rejected`), so the next
/// decision drops it.
fn unload_spare(st: &mut BorgState) -> Option<TownAction> {
    if !unload_active(st) { return None; }
    if let Some(a) = organize_gear(st) { return Some(a); }
    let pack = crate::borg_item::inven_wield() as usize;
    for slot in 0..pack {
        let item = st.items.items[slot];
        if !spare_unload_kind(&item, crate::borg_junk::is_swap(st, slot as i32)) { continue; }
        // #1586: a piece just taken from Home (a displaced one on its way out)
        // is not stored again this visit.
        if home_moved(st, &item, false) { continue; }
        let plan = spare_plan(st, slot);
        let qty = match plan {
            SparePlan::Wear => continue,
            SparePlan::KeepOne => item.iqty - 1,
            _ => item.iqty,
        };
        let identified = item.aware && !item.needs_ident;
        let home_accepts = identified && !(plan == SparePlan::Release && over_melee_cap(&item))
            && home_takes_spare(st, slot, qty);
        // A released piece leaves as the ranked cleanup releases it: to a shop
        // that takes it (#1448: 0 gold for a melee spare under the cap).
        // #1416: a melee weapon the cap releases is sold in town; any other
        // identified piece Home refuses is dropped (re-review of #1578).
        let gift = if !identified { native_gift(st, slot, qty) }
            else if plan == SparePlan::Release && over_melee_cap(&item) { spare_sale(st, slot, &item, qty) } else { None };
        let shop = gift.map(|a| a.at[0] as usize);
        let destination = spare_destination(identified, home_accepts, shop);
        if destination == SpareDestination::Discard {
            if let Some(room) = displace_for(st, slot) {
                if st.think.town_action.is_none_or(|a| a.code != room.code || a.at != room.at) {
                    borg_note(st, &format!("# Town: Home slot {} gives way to the spare in slot {slot} (#1586)", room.at[1]));
                }
                return Some(room);
            }
        }
        let chosen = match destination {
            SpareDestination::Home => TownAction { code: action::STORE,
                at: [BORG_HOME as i64, slot as i64, i64::from(qty), 0] },
            SpareDestination::Shop(_) => gift?,
            SpareDestination::Discard => TownAction { code: DROP_SURPLUS,
                at: [-1, slot as i64, i64::from(qty), 0] },
        };
        if st.think.town_action.is_none_or(|a| a.code != chosen.code || a.at != chosen.at) {
            borg_note(st, &format!("# Town: unloading spare gear (slot {slot}, {qty} copies) to {destination:?} (#1573)"));
        }
        return Some(chosen);
    }
    None
}

/// #1586: a Home gear stack for the displacement rule.
#[derive(Clone, Copy)]
struct HomeGear {
    /// The equipment slot it fills (both ring fingers are one).
    group: usize,
    value: i32,
    artifact: bool,
    /// It may leave this visit: not staged and not refused.
    movable: bool,
}

/// #1586: the spares a slot holds before another is "already a spare":
/// `town_home_spares_per_slot`, twice that for the ring fingers.
fn backups_per_slot(group: usize) -> usize {
    let per_slot = crate::params::value(crate::params::Param::town_home_spares_per_slot).max(1) as usize;
    if group == crate::borg_item::inven_wield() as usize + 2 { 2 * per_slot } else { per_slot }
}

/// #1586 (owner): the Home stack an incoming spare of `incoming` displaces:
/// only when its own slot holds fewer than its backups at Home, from a slot
/// that holds more; the least valuable, an artifact last, then the first.
fn displacement_victim(home: &[HomeGear], incoming: usize, per_slot: impl Fn(usize) -> usize) -> Option<usize> {
    let held = |group: usize| home.iter().filter(|gear| gear.group == group).count();
    if held(incoming) >= per_slot(incoming) { return None; }
    home.iter().enumerate()
        .filter(|(_, gear)| gear.movable && gear.group != incoming && held(gear.group) > per_slot(gear.group))
        .min_by_key(|&(index, gear)| (gear.artifact, gear.value, index))
        .map(|(index, _)| index)
}

fn gear_group(item: &borg_item) -> Option<usize> {
    let wield = crate::borg_item::inven_wield() as usize;
    crate::borg_town_home::gear_slot(item).map(|slot| if slot == wield + 3 { wield + 2 } else { slot })
}

/// #1586: make Home room for the identified pack spare in `slot` by releasing
/// a second spare of another slot (`displacement_victim`).
fn displace_for(st: &BorgState, slot: usize) -> Option<TownAction> {
    let item = &st.items.items[slot];
    if !spare_displacement() || !unload_active(st) || !item.aware || item.needs_ident
        || !crate::borg_town_home_budget::moves_left(st) || crate::borg_town_home_budget::outside(st, item)
        || sale_rejected(st, BORG_HOME as i16, item)
    {
        return None;
    }
    let incoming = gear_group(item)?;
    let ware = &st.store.shops[BORG_HOME].ware;
    let slots: Vec<usize> = (0..ware.len()).filter(|&i| ware[i].iqty > 0 && gear_group(&ware[i]).is_some()).collect();
    let home: Vec<HomeGear> = slots.iter().map(|&i| HomeGear {
        group: gear_group(&ware[i]).unwrap_or(usize::MAX),
        value: ware[i].value,
        artifact: ware[i].art_idx != 0,
        movable: !retained_home_gear(st, i) && !withdrawal_rejected(st, BORG_HOME as i16, i),
    }).collect();
    let victim = slots[displacement_victim(&home, incoming, backups_per_slot)?];
    release_home_stack(st, victim, ware[victim].iqty)
}

/// `unknown_rune_gift` by the native buy lists (`native_store_buys`).
fn native_gift(st: &BorgState, slot: usize, quantity: u8) -> Option<TownAction> {
    let item = &st.items.items[slot];
    (1..=quantity).rev().find_map(|copies| spare_sale_by(st, slot, item, copies, native_store_buys))
}

fn pack_gear_disposal(st: &BorgState, slot: usize, quantity: u8) -> Option<TownAction> {
    if let Some(deposit) = spare_home_deposit(st, slot, quantity) { return Some(deposit); }
    let item = &st.items.items[slot];
    // #1573 (re-review of #1578): while the unload applies, an identified
    // spare Home refuses is dropped, a melee weapon over the cap excepted.
    if unload_active(st) && item.aware && !item.needs_ident && !over_melee_cap(item)
        && (spare_unload_kind(item, crate::borg_junk::is_swap(st, slot as i32))
            || crate::borg_light::unsuitable_light(st, item))
    {
        if let Some(room) = displace_for(st, slot) { return Some(room); }
        return Some(TownAction { code: DROP_SURPLUS, at: [-1, slot as i64, i64::from(quantity), 0] });
    }
    if crate::borg_spare_gear::teaches_on_sale(item) {
        return unknown_rune_gift(st, slot, quantity);
    }
    Some(spare_sale(st, slot, item, quantity).unwrap_or(TownAction {
        code: DROP_SURPLUS, at: [-1, slot as i64, i64::from(quantity), 0],
    }))
}

/// Review of #1312: gear with unknown runes never goes to the floor in town.
/// Offer the largest quantity a shop accepts. With no taker, defer.
fn unknown_rune_gift(st: &BorgState, slot: usize, quantity: u8) -> Option<TownAction> {
    let item = &st.items.items[slot];
    (1..=quantity).rev().find_map(|copies| spare_sale(st, slot, item, copies))
}

/// #1416 (review): under `birth_no_selling` (the game's default) every sale
/// quotes 0 gold (store.c price_item) although the shop takes the item, so a
/// zero quote is no refusal there; with selling on, a zero quote is.
/// Rereview of #1416: only for a melee weapon under the cap
/// (`town_home_melee_spares`), so 0 keeps the earlier disposal of other gear.
fn sale_accepted(quote: i32, item: &borg_item) -> bool {
    quote > 0 || crate::engine::player_opt(crate::headers::list_options_h::OPT_birth_no_selling)
        && home_melee_spares() > 0 && crate::borg_spare_gear::melee_weapon(item)
}

fn spare_sale(st: &BorgState, slot: usize, item: &borg_item, quantity: u8) -> Option<TownAction> {
    spare_sale_by(st, slot, item, quantity, crate::borg_store_sell::borg_store_buys)
}

fn spare_sale_by(st: &BorgState, slot: usize, item: &borg_item, quantity: u8,
    buys: fn(&borg_item, i32) -> bool) -> Option<TownAction> {
    // #1308: a shop that accepts gear with unknown runes teaches every rune
    // on the sale, even when it pays nothing (store.c:532-534, 1948-1952).
    let teaches = crate::borg_spare_gear::teaches_on_sale(item);
    if item.value <= 0 && !teaches {
        return None;
    }
    let native = crate::engine::inven_object(&st.access, slot)?;
    let quantity = i32::from(quantity);
    let shop = (0..BORG_HOME).find(|&shop| {
        !sale_rejected(st, shop as i16, item)
            && buys(item, shop as i32)
            && native.store_accepts_quantity(shop, quantity)
            && (crate::borg_junk::gear_alternatives() == 0 || teaches || sale_accepted(native.sale_quote(shop, quantity), item))
    })?;
    Some(TownAction { code: action::SELL, at: [shop as i64, slot as i64, i64::from(quantity), 0] })
}

/// Controlled refreshed-inventory observations for the native regression fixture.
/// UI commands are queued by production code, then discarded by the fixture.
#[cfg(feature = "test-town-review")]
pub(crate) fn test_home_attempt(st: &mut BorgState, stored: bool, success: bool, kind: u32) -> u32 {
    *st = BorgState::default();
    st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
    st.core.cfg[BORG_TOWN_PLAN as usize] = 1;
    st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
    st.borg.time.level = 100;
    st.think.town_live.clock = Some(100);
    let mut item = crate::borg_item::blank_item();
    item.kind = kind;
    item.tval = crate::headers::list_tvals_h::TV_FLASK as u8;
    item.iqty = 2;
    st.items.items = vec![if stored { item } else { crate::borg_item::blank_item() }];
    st.store.shops = (0..8).map(|_| crate::borg_store::BorgShop::default()).collect();
    st.store.shops[BORG_HOME].ware = vec![item];
    st.borg.goal.shop = 7;
    st.borg.goal.ware = if stored { -1 } else { 0 };
    st.borg.goal.item = if stored { 0 } else { -1 };
    st.think.shop_num = 7;
    st.borg.in_shop = true;
    st.think.town_action = Some(TownAction {
        code: if stored { action::STORE } else { action::TAKE_HOME }, at: [7, 0, 1, 0],
    });
    crate::borg_io::borg_init_io(st);
    let queued = execute_store(st);
    let before = home_moved(st, &item, stored);
    if success {
        item.iqty = 1;
        st.items.items[0] = item;
    }
    settle_sale(st);
    let after = home_moved(st, &item, stored);
    let rejected = !stored && buy_rejected(st, 7, 0);
    // The new visit must clear both confirmed and pending history.
    st.borg.time.level += 1;
    settle_sale(st);
    let reset = !home_moved(st, &item, stored) && st.think.town_live.pending_home.is_none();
    crate::borg_io::borg_free_io(st);
    u32::from(queued) | (u32::from(before) << 1) | (u32::from(after) << 2)
        | (u32::from(rejected) << 3) | (u32::from(reset) << 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1573 (owner): an identified spare goes to Home while Home accepts it,
    /// an unidentified (or released) one to a shop that takes it, else either
    /// is dropped.
    #[test]
    fn spare_destination_follows_the_owner_rule() {
        use SpareDestination::*;
        assert_eq!(spare_destination(true, true, None), Home);
        assert_eq!(spare_destination(true, false, None), Discard, "Home full or refused");
        assert_eq!(spare_destination(true, false, Some(2)), Shop(2), "a melee weapon over the #1416 cap, Home refusing");
        assert_eq!(spare_destination(true, true, Some(2)), Home, "Home first, released or not");
        assert_eq!(spare_destination(false, false, Some(2)), Shop(2), "unidentified (the transfer identifies it) or released");
        assert_eq!(spare_destination(false, true, Some(2)), Shop(2));
        assert_eq!(spare_destination(false, true, None), Discard, "no shop takes it");
    }

    /// Review of #1578 (P2): the native buy lists take a cloak at the General
    /// Store and the Armoury (store.txt:48, 84), which the Borg's table omits.
    #[test]
    fn native_buy_lists_take_cloaks_and_lights() {
        use crate::headers::list_tvals_h::*;
        let piece = |tval: u32| borg_item { iqty: 1, tval: tval as u8, ..crate::borg_item::blank_item() };
        let cloak = piece(TV_CLOAK);
        assert!(!crate::borg_store_sell::borg_store_buys(&cloak, 0) && !crate::borg_store_sell::borg_store_buys(&cloak, 1));
        assert!(native_store_buys(&cloak, 0) && native_store_buys(&cloak, 1));
        assert!(native_store_buys(&piece(TV_LIGHT), 0));
        assert!(!native_store_buys(&cloak, 2) && !native_store_buys(&cloak, 5), "the weaponsmith and the Magic shop do not");
        assert!(native_store_buys(&piece(TV_SHIELD), 1) && !native_store_buys(&piece(TV_SHIELD), 0));
        assert!(native_store_buys(&piece(TV_RING), 6), "the Black Market takes a ring");
    }

    /// #1586 (owner): a spare for an empty slot displaces the least valuable
    /// piece of a slot that already has a spare at Home, never the only one.
    #[test]
    fn a_second_spare_gives_way_to_an_empty_slot() {
        let gear = |group: usize, value: i32| HomeGear { group, value, artifact: false, movable: true };
        let one = |_: usize| 1;
        // Two body armours and one helm at Home; a shield arrives.
        let home = [gear(30, 500), gear(30, 200), gear(31, 100)];
        assert_eq!(displacement_victim(&home, 32, one), Some(1), "the cheaper second armour, not the only helm");
        assert_eq!(displacement_victim(&home, 30, one), None, "its own slot already has a spare");
        assert_eq!(displacement_victim(&[gear(30, 500), gear(31, 100)], 32, one), None, "no slot has two");
        let mut art = home;
        art[1].artifact = true;
        assert_eq!(displacement_victim(&art, 32, one), Some(0), "an artifact goes last");
        art[0].movable = false;
        assert_eq!(displacement_victim(&art, 32, one), Some(1), "staged or refused: the other copy");
        art[1].movable = false;
        assert_eq!(displacement_victim(&art, 32, one), None);
        // Ring fingers hold two backups.
        let rings = |g: usize| if g == 40 { 2 } else { 1 };
        assert_eq!(displacement_victim(&[gear(40, 9), gear(40, 8)], 32, rings), None, "a ring pair is one backup set");
        assert_eq!(displacement_victim(&[gear(40, 9), gear(40, 8), gear(40, 7)], 32, rings), Some(2));
        assert_eq!(displacement_victim(&[gear(30, 5), gear(30, 4), gear(40, 1)], 40, rings), Some(1), "one ring: room for its pair");
        // town_home_spares_per_slot 2: a slot holds two before it gives way.
        let two = |_: usize| 2;
        assert_eq!(displacement_victim(&home, 32, two), None, "two body armours are within the limit");
        assert_eq!(displacement_victim(&[gear(30, 5), gear(30, 4), gear(30, 3), gear(32, 1)], 32, two), Some(2),
            "a third armour gives way to a second shield");
    }

    /// Re-review of #1578 (P1): a full pack blocks the wear of a better stack;
    /// the cleanup keeps one copy even when it would release them all.
    #[test]
    fn a_blocked_upgrade_keeps_one_copy() {
        assert_eq!(kept_upgrade_release(2, 2, true, false, true), 1, "the melee cap released both");
        assert_eq!(kept_upgrade_release(1, 2, true, false, true), 1);
        assert_eq!(kept_upgrade_release(2, 2, true, false, false), 2, "pack room: the plan can wear one");
        assert_eq!(kept_upgrade_release(2, 2, false, false, true), 2, "not better than the worn piece");
        assert_eq!(kept_upgrade_release(1, 1, true, false, true), 1, "one copy leaves its slot when worn");
        assert_eq!(kept_upgrade_release(2, 2, true, true, true), 2, "an upgrade is pending: the caller keeps it");
    }

    /// #1573: armour, shields, rings and launchers can be unloaded; lights,
    /// diggers, throwing weapons, the One Ring, the swap and a piece with the
    /// player's own inscription cannot.
    #[test]
    fn spare_unload_kind_keeps_gear_with_its_own_rules() {
        use crate::headers::list_tvals_h::*;
        let piece = |tval: u32| borg_item { iqty: 1, aware: true, tval: tval as u8, ..crate::borg_item::blank_item() };
        for tval in [TV_SOFT_ARMOR, TV_SHIELD, TV_RING, TV_AMULET, TV_BOW, TV_SWORD, TV_BOOTS, TV_CLOAK] {
            assert!(spare_unload_kind(&piece(tval), false), "tval {tval}");
        }
        for tval in [TV_LIGHT, TV_DIGGING, TV_POTION, TV_SCROLL, TV_FLASK] {
            assert!(!spare_unload_kind(&piece(tval), false), "tval {tval}");
        }
        assert!(!spare_unload_kind(&piece(TV_SHIELD), true), "the active swap stays");
        assert!(!spare_unload_kind(&borg_item { iqty: 0, ..piece(TV_SHIELD) }, false), "an empty slot");
        assert!(!spare_unload_kind(&borg_item { one_ring: true, ..piece(TV_RING) }, false));
        let mut thrown = piece(TV_POLEARM);
        let bit = (crate::headers::list_object_flags_h::OF_THROWING as i32 - crate::engine::FLAG_START) as usize;
        thrown.flags[bit / 8] |= 1 << (bit % 8);
        assert!(!spare_unload_kind(&thrown, false), "a throwing weapon");
        let described = |text: &str| {
            let mut item = piece(TV_SHIELD);
            for (to, from) in item.desc.iter_mut().zip(text.bytes()) { *to = from as core::ffi::c_char; }
            item
        };
        assert!(spare_unload_kind(&described("a Wicker Shield of Resist Acid [2,+2]"), false));
        assert!(spare_unload_kind(&described("a Leather Shield [8,+3] {??}"), false), "the game's own tag");
        assert!(!spare_unload_kind(&described("a Leather Shield [8,+3] {@w2}"), false), "the player's inscription");
    }

    /// borg-reborn-rs (#1395): a store left with nothing done holds only at
    /// the same game turn with the same pack and purse, and only that store.
    #[test]
    fn idle_visit_holds_only_the_same_store_turn_and_carried_state() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st.items.items = vec![crate::borg_item::blank_item(); 3];
        st.store.shops = (0..8).map(|_| crate::borg_store::BorgShop { ware: vec![crate::borg_item::blank_item(); 2] }).collect();
        st.store.shops[4].ware[0].kind = 7;
        st.store.shops[4].ware[0].iqty = 3;
        st.store.shops[4].ware[0].cost = 20;
        let context = Carried::of(&st);
        let stock = stock_of(&st, 4);
        let visits = [IdleVisit { shop: 4, turn: 267_008, context: context.clone(), stock: stock.clone() }];
        assert!(idle_here(&visits, 4, 267_008, &context, &stock));
        assert!(!idle_here(&visits, 4, 267_018, &context, &stock), "the game turn moved");
        assert!(!idle_here(&visits, 5, 267_008, &context, &stock), "another store");
        st.items.items[0].iqty = 1;
        assert!(!idle_here(&visits, 4, 267_008, &Carried::of(&st), &stock), "the pack changed");
        st.items.items[0].desc[0] = b'x' as core::ffi::c_char;
        st.items.items[0].iqty = 0;
        assert!(idle_here(&visits, 4, 267_008, &Carried::of(&st), &stock), "a store's description is not a change");
        st.items.items[1].kind = 93;
        assert!(idle_here(&visits, 4, 267_008, &Carried::of(&st), &stock), "an empty slot's stale kind is not a change");
        st.items.items[0].iqty = 0;
        st.borg.trait_[crate::borg_headers::borg_trait_h::BI_GOLD as usize] = 10;
        assert!(!idle_here(&visits, 4, 267_008, &Carried::of(&st), &stock), "the purse changed");
        st.borg.trait_[crate::borg_headers::borg_trait_h::BI_GOLD as usize] = 0;
        assert!(idle_here(&visits, 4, 267_008, &Carried::of(&st), &stock_of(&st, 4)));
        // Review of #1414: a stock or price change releases the hold.
        st.store.shops[4].ware[0].cost = 15;
        assert!(!idle_here(&visits, 4, 267_008, &Carried::of(&st), &stock_of(&st, 4)), "a price changed");
        st.store.shops[4].ware[0].cost = 20;
        st.store.shops[4].ware[1].kind = 9;
        st.store.shops[4].ware[1].iqty = 1;
        assert!(!idle_here(&visits, 4, 267_008, &Carried::of(&st), &stock_of(&st, 4)), "new stock");
    }

    /// Re-review of #1476 (P2): a departure trim in progress is a loadout in
    /// preparation, so the lighter swap it starts (`loadout_pending`) keeps
    /// its temporary acquisition room (`shopping_weight_capacity`); another
    /// visit's trim is not.
    #[test]
    fn a_departure_trim_prepares_the_loadout_for_its_visit_only() {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.core.cfg[BORG_TOWN_PLAN as usize] = 1;
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st.borg.time.level = 500;
        st.think.town_live.clock = Some(500);
        assert!(!preparing_loadout(&st));
        st.think.town_live.departure_trim_level = Some(500);
        assert!(departure_trimming(&st) && preparing_loadout(&st));
        st.think.town_live.departure_trim_level = Some(400);
        assert!(!departure_trimming(&st) && !preparing_loadout(&st), "an earlier visit's trim");
    }

    /// Re-review of #1414: the outside request survives a queued attempt and
    /// its failed settlement, and a follow-up re-entry of the same store;
    /// an outside decision for another store ends the visit.
    #[test]
    fn store_visit_keeps_its_request_and_each_attempt() {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.core.cfg[BORG_TOWN_PLAN as usize] = 1;
        let buy = TownAction { code: action::BUY, at: [0, 4, 1, 6] };
        st.think.town_action = Some(buy);
        st.borg.goal.shop = 0;
        note_request(&mut st, true);
        let request = planned(&st);
        st.borg.in_shop = true;
        st.think.shop_num = 0;
        begin_visit(&mut st);
        record_attempt(&mut st, request.unwrap(), QUEUED);
        st.think.town_action = None;
        mark_queued_attempt(&mut st, "the purchase made no progress");
        st.borg.in_shop = false;
        st.think.town_action = Some(buy);
        note_request(&mut st, true);
        st.borg.in_shop = true;
        begin_visit(&mut st);
        let visit = st.think.town_live.visit.as_ref().expect("the visit continues");
        assert_eq!(visit.requested, request);
        assert_eq!(visit.attempts.len(), 1);
        assert_eq!(visit.attempts[0].outcome, "the purchase made no progress");
        st.borg.in_shop = false;
        st.think.town_action = Some(TownAction { code: action::BUY, at: [4, 0, 1, 0] });
        st.borg.goal.shop = 4;
        note_request(&mut st, true);
        assert!(st.think.town_live.visit.is_none(), "a decision for another store ends it");
    }

    /// Re-review of #1414: a visit left early (to drink, say) and followed
    /// outside by a decision for no store ends; returning to the same store
    /// opens a fresh visit, with no stale request or attempts.
    #[test]
    fn no_store_decision_ends_the_visit_and_the_next_one_starts_fresh() {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.core.cfg[BORG_TOWN_PLAN as usize] = 1;
        st.think.town_action = Some(TownAction { code: action::BUY, at: [4, 1, 1, 0] });
        st.borg.goal.shop = 4;
        note_request(&mut st, true);
        st.borg.in_shop = true;
        st.think.shop_num = 4;
        begin_visit(&mut st);
        let request = planned(&st).unwrap();
        record_attempt(&mut st, request, QUEUED);
        // The store handler leaves to drink: no store_exit, the visit stays.
        st.borg.in_shop = false;
        assert!(st.think.town_live.visit.is_some());
        // Outside, the planner chooses no store (choose routes it here).
        clear(&mut st);
        note_request(&mut st, false);
        assert!(st.think.town_live.visit.is_none());
        assert!(st.think.town_live.entry_request.is_none());
        // Back in the same store without a new request: a fresh visit.
        st.borg.in_shop = true;
        begin_visit(&mut st);
        let visit = st.think.town_live.visit.as_ref().unwrap();
        assert_eq!((visit.shop, visit.requested, visit.attempts.len()), (4, None, 0));
    }

    /// Review of #1414: a store the human asked for is never held, and a
    /// held store's offers count as rejected for buys and sales alike.
    #[test]
    fn held_store_rejects_offers_but_not_a_human_request() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st.items.items = vec![crate::borg_item::blank_item(); 3];
        st.store.shops = (0..8).map(|_| crate::borg_store::BorgShop { ware: vec![crate::borg_item::blank_item(); 2] }).collect();
        st.store.shops[4].ware[0].kind = 7;
        st.store.shops[4].ware[0].iqty = 3;
        st.borg.time.now = 26_701;
        st.think.town_live.idle_visits = vec![IdleVisit { shop: 4, turn: 267_008,
            context: Carried::of(&st), stock: stock_of(&st, 4) }];
        st.think.town_live.now_turn = Some((267_008, 26_701));
        assert!(store_held(&st, 4));
        assert!(buy_rejected(&st, 4, 0));
        assert!(sale_rejected(&st, 4, &crate::borg_item::blank_item()));
        assert!(!store_held(&st, 5) && !buy_rejected(&st, 5, 0));
        st.borg.shop_override = Some(4);
        assert!(!store_held(&st, 4), "the human asked for this store");
        st.borg.shop_override = None;
        st.borg.time.now += 1;
        assert!(!store_held(&st, 4), "a turn left from an earlier think is ignored");
    }

    /// borg-reborn-rs (#1399): a drop whose stack is still carried is
    /// refused while the game turn stands still, and allowed once it moves;
    /// a drop that took is not refused.
    /// Review of #1401: a refused Home split keeps its disposal (variant and
    /// copies), waits out the game turn, and is retried on the next one; a
    /// drop that took leaves the disposal cleared, as before #1399.
    #[test]
    fn refused_home_split_keeps_its_disposal_for_the_next_turn() {
        let mut item = crate::borg_item::blank_item();
        item.kind = 42;
        item.iqty = 5;
        let d = HomeDisposal { item, shop: -1, qty: 3, kind_before: 2 };
        let attempt = DropAttempt { stock: HomeStock::of(&item), carried: 5, turn: 4325, disposal: Some(d) };

        let mut live = LiveState::default();
        assert!(settle_drop(&mut live, attempt, 5), "nothing left the pack");
        let kept = live.disposal.expect("the refused split keeps its disposal");
        assert_eq!((kept.qty, kept.kind_before, kept.shop), (3, 2, -1));
        assert!(disposal_waits(&live, &kept, 4325), "not repeated this game turn");
        assert!(!disposal_waits(&live, &kept, 4335), "retried once the turn moves");

        let mut live = LiveState::default();
        assert!(!settle_drop(&mut live, attempt, 2), "three copies left the pack");
        assert!(live.disposal.is_none() && live.rejected_drops.is_empty());
    }

    #[test]
    fn failed_drop_is_refused_for_its_game_turn_only() {
        let stock = HomeStock::Kind(42);
        let attempt = DropAttempt { stock, carried: 3, turn: 4325, disposal: None };
        assert!(drop_took(attempt, 0));
        assert!(drop_took(attempt, 2), "a split drop that left some copies took");
        assert!(!drop_took(attempt, 3));
        assert!(!drop_took(attempt, 4), "picked up again: the drop did not take");
        let rejected = [(stock, attempt.turn)];
        assert!(drop_rejected_at(&rejected, stock, 4325));
        assert!(!drop_rejected_at(&rejected, stock, 4335));
        assert!(!drop_rejected_at(&rejected, HomeStock::Kind(43), 4325));
        assert!(!drop_rejected_at(&rejected, HomeStock::Artifact(7), 4325));
    }

    #[test]
    fn a_queued_sale_requires_observed_inventory_progress() {
        let mut it = crate::borg_item::blank_item();
        it.iqty = 3;
        it.value = 20;
        let stamp = SaleStamp::of(4, 0, &it);
        assert!(stamp.matches(&it), "unchanged item is not a completed sale");
        it.iqty = 2;
        assert!(!stamp.matches(&it), "one copy really left");
        it.iqty = 3;
        it.desc[0] = b'K' as core::ffi::c_char;
        assert!(!stamp.matches(&it), "a different item in the slot must not be rejected");
    }
    #[test]
    fn a_planned_purchase_types_its_copies_capped_by_the_native_offer() {
        // 120 arrows planned, 99 in the stack, room for 80, 1 gold each, 200 gold.
        assert_eq!(purchase_quantity(120, 99, 80, 1, 200), 80, "the pack's room caps it");
        assert_eq!(purchase_quantity(120, 40, 80, 1, 200), 40, "the shop's stack caps it");
        assert_eq!(purchase_quantity(120, 99, 80, 3, 200), 66, "the gold at the price of one caps it");
        assert_eq!(purchase_quantity(5, 99, 80, 1, 200), 5, "the plan's copies when nothing binds");
        // Never 0: the prompt is skipped at 1 and the native code refuses
        // what cannot be paid for or carried.
        assert_eq!(purchase_quantity(0, 99, 80, 1, 200), 1);
        assert_eq!(purchase_quantity(5, 99, 80, 50, 20), 1);
        assert_eq!(purchase_quantity(5, 99, 0, 1, 200), 1);
        assert_eq!(purchase_quantity(5, 99, 80, 0, 0), 5, "a free ware is capped by the stack only");
    }
    /// #1151 (review of #1155): a split drop of a fuel stack no shop buys
    /// leaves the light reserve carried: 30 of 34 torches, not all 34.
    /// Kinds that may not split, and a plan for the whole stack or more, drop
    /// the whole stack.
    #[test]
    fn a_split_drop_keeps_the_reserved_copies() {
        assert_eq!(drop_quantity(30, 34, true), 30);
        assert_eq!(drop_quantity(30, 34, false), 34, "a kind that may not split");
        assert_eq!(drop_quantity(34, 34, true), 34);
        assert_eq!(drop_quantity(0, 34, true), 34);
        assert_eq!(drop_quantity(1, 1, true), 1);
    }
    #[test]
    fn a_purchase_logs_the_gold_it_took() {
        // 8 wands with uneven charges: one is 52 gold, not 70 (review F2).
        assert_eq!(paid_for(500, 448, 70, 1), 52);
        assert_eq!(paid_for(200, 178, 1, 22), 22, "22 arrows at 1 gold");
        assert_eq!(paid_for(200, 200, 0, 3), 0, "a Home take costs nothing");
    }
    #[test]
    fn the_pending_purchase_reports_its_copies() {
        let mut st = state();
        assert_eq!(buy_quantity(&st), 1, "no pending purchase asks for one");
        let item = crate::borg_item::blank_item();
        st.think.town_live.pending_buy = Some(BuyAttempt { offer: SaleStamp::of(1, 0, &item),
            context: CarryContext::of(&st), item, keep: true, home_intent: None, kind_before: 0, qty: 40 });
        assert_eq!(buy_quantity(&st), 40);
    }
    fn state() -> BorgState {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st.core.cfg[BORG_TOWN_PLAN as usize] = 1;
        st
    }
    #[test]
    fn disabled_stores_cancel_a_live_destination() {
        let mut st = state();
        st.core.cfg[BORG_TOWN_NO_STORES as usize] = 1;
        st.borg.goal.shop = 4;
        st.think.town_action = Some(TownAction { code: action::BUY, at: [4, 2, 1, 10] });
        assert_eq!(visit_gate(&mut st), Some(false));
        assert_eq!(st.borg.goal.shop, -1);
        assert!(st.think.town_action.is_none());
    }
    #[test]
    fn manual_shop_override_cancels_cached_actions() {
        let mut st = state();
        st.borg.shop_override = Some(7);
        st.think.town_action = Some(TownAction { code: action::BUY, at: [4, 2, 1, 10] });
        assert_eq!(visit_gate(&mut st), Some(true));
        assert_eq!((st.borg.goal.shop, st.borg.goal.ware, st.borg.goal.item), (7, -1, -1));
        assert!(st.think.town_action.is_none());
    }
    #[test]
    fn actions_route_pack_and_home_indices_to_the_correct_ui() {
        let a = |code, shop, slot| TownAction { code, at: [shop, slot, 1, 0] };
        assert_eq!(goal(a(action::BUY, 4, 2)), Some((4, 2, -1)));
        assert_eq!(goal(a(action::SELL, 1, 3)), Some((1, -1, 3)));
        assert_eq!(goal(a(action::STORE, 7, 3)), Some((7, -1, 3)));
        assert_eq!(goal(a(action::TAKE_HOME, 7, 5)), Some((7, 5, -1)));
        assert_eq!(goal(a(action::SELL_HOME, 4, 5)), Some((7, 5, -1)));
        assert_eq!(goal(a(action::DROP_HOME, 7, 5)), Some((7, 5, -1)));
        assert_eq!(goal(a(action::DROP, -1, 3)), Some((-1, -1, 3)));
        assert_eq!(goal(a(action::LEAVE, -1, -1)), None);
        assert_eq!(goal(a(action::BUY, 99, 2)), None);
        assert_eq!(goal(a(action::SELL, 1, -1)), None);
    }
    #[test]
    fn home_moves_are_remembered_per_direction() {
        let mut st = state();
        let item = borg_item { kind: 42, ..crate::borg_item::blank_item() };
        st.think.town_live.home_moves.push((HomeStock::of(&item), true));
        assert!(home_moved(&st, &item, true));
        assert!(!home_moved(&st, &item, false), "only the executed direction is recorded");
        assert!(!home_moved(&st, &borg_item { kind: 43, ..item }, true));
        // A new visit rebuilds LiveState (settle_sale), dropping the moves.
        st.think.town_live = LiveState::default();
        assert!(!home_moved(&st, &item, true));
    }
    /// #1668: a kind shed is remembered once, for the visit only: the
    /// rebuild on a new level clock forgets it.
    #[test]
    fn a_shed_kind_lasts_the_visit() {
        // Review of #1672 (P2-1): only a shed the inventory confirms counts.
        let mut live = LiveState { pending_shed: Some((42, 4)), ..LiveState::default() };
        settle_shed(&mut live, |_| 4);
        assert!(live.shed_kinds.is_empty(), "refused or not yet done: nothing shed");
        assert_eq!(live.pending_shed, Some((42, 4)), "still waiting for the shop");
        settle_shed(&mut live, |kind| if kind == 42 { 3 } else { 9 });
        assert_eq!((live.shed_kinds.clone(), live.pending_shed), (vec![42], None));
        let mut live = LiveState::default();
        remember_shed(&mut live.shed_kinds, 42);
        remember_shed(&mut live.shed_kinds, 42);
        assert_eq!(live.shed_kinds, vec![42]);
        let next = new_level(&mut live, 2, Vec::new());
        assert!(next.shed_kinds.is_empty());
    }
    /// #1673: a disposal of the visit is remembered once the inventory
    /// carries fewer identical copies, for the visit only; it blocks an
    /// identical copy, not a better or recharged item of the same kind.
    #[test]
    fn a_disposed_copy_is_not_bought_back() {
        let potion = borg_item { kind: 42, iqty: 4, tval: 26, ..crate::borg_item::blank_item() };
        let mut live = LiveState { pending_disposal: Some((potion, 4)), ..LiveState::default() };
        settle_disposal(&mut live, |_| 4);
        assert!(live.disposed.is_empty(), "refused or not yet done: nothing disposed");
        settle_disposal(&mut live, |_| 3);
        assert!(live.pending_disposal.is_none());
        assert_eq!(live.disposed.len(), 1);
        live.pending_disposal = Some((potion, 3));
        settle_disposal(&mut live, |_| 2);
        assert_eq!(live.disposed.len(), 1, "remembered once");
        let one = borg_item { iqty: 1, ..potion };
        assert!(live.disposed.iter().any(|d| same_copy(d, &one)), "the same potion, any stack size");
        let wand = borg_item { kind: 7, tval: crate::headers::list_tvals_h::TV_WAND as u8, iqty: 1, pval: 0, ..crate::borg_item::blank_item() };
        assert!(!same_copy(&wand, &borg_item { pval: 10, ..wand }), "a charged wand replaces an empty one");
        let torch = borg_item { kind: 8, tval: crate::headers::list_tvals_h::TV_LIGHT as u8, iqty: 1, timeout: 1400, ..crate::borg_item::blank_item() };
        assert!(!same_copy(&torch, &borg_item { timeout: 5000, ..torch }), "a fresh torch replaces a spent one");
        let dagger = borg_item { kind: 9, iqty: 1, ..crate::borg_item::blank_item() };
        assert!(!same_copy(&dagger, &borg_item { to_h: 3, to_d: 3, ..dagger }), "an enchanted copy is an upgrade");
        assert!(!same_copy(&dagger, &borg_item { iqty: 0, ..dagger }), "an empty slot");
        let next = new_level(&mut live, 2, Vec::new());
        assert!(next.disposed.is_empty() && next.pending_disposal.is_none());
    }

    /// Review of #1674 (P2-2, P2-3): a disposal records the copies it moves,
    /// charges split as the engine splits them, and a copy is compared per
    /// copy, with its resistances; a rod's recharge is not its identity.
    #[test]
    fn a_disposed_copy_is_the_part_the_engine_moves() {
        use crate::headers::list_tvals_h::{TV_LIGHT, TV_ROD, TV_WAND};
        let wands = borg_item { kind: 7, tval: TV_WAND as u8, iqty: 2, pval: 10, ..crate::borg_item::blank_item() };
        let one = transferred(&wands, 1);
        assert_eq!((one.iqty, one.pval), (1, 5), "one of two wands takes half the charges");
        assert!(same_copy(&one, &borg_item { iqty: 1, pval: 5, ..wands }), "the deposited wand itself");
        assert!(!same_copy(&one, &borg_item { iqty: 1, pval: 10, ..wands }), "a better wand is bought");
        assert!(same_copy(&one, &wands), "one copy of the stack left holds 5 too");
        // Re-review of #1674 (P2): compared at the quantity moved.
        assert!(same_copy(&wands, &wands), "the two wands themselves");
        assert!(!same_copy(&wands, &borg_item { pval: 11, ..wands }), "two wands of 11 are better than two of 10");
        // Re-review of #1674 at 8e16e113 (P2): judged at the quantity bought.
        let better = borg_item { pval: 11, ..wands };
        assert!(undoes_disposal(&[wands], &better, 1), "one of the better pair holds what one disposed wand held");
        assert!(!undoes_disposal(&[wands], &better, 2), "the pair is better");
        assert!(undoes_disposal(&[one], &borg_item { iqty: 1, pval: 5, ..wands }, 1), "the deposited wand itself");
        assert!(!undoes_disposal(&[one], &borg_item { iqty: 1, pval: 10, ..wands }, 1));
        // Re-review of #1674 at 03cb58cd (P2): another quantity, not the offer refused.
        assert_eq!(buyback_free_quantity(&[wands], &better, 1, 2), Some(2), "the better pair instead of one");
        assert_eq!(buyback_free_quantity(&[wands], &better, 1, 1), None, "only one affordable: refused");
        assert_eq!(buyback_free_quantity(&[one], &borg_item { iqty: 1, pval: 5, ..wands }, 1, 1), None);
        assert_eq!(transferred(&wands, 9).iqty, 2, "never more than the stack");
        let mut resist = borg_item { kind: 9, iqty: 1, ..crate::borg_item::blank_item() };
        resist.el_info[3].res_level = 1;
        let other = borg_item { kind: 9, iqty: 1, ..crate::borg_item::blank_item() };
        assert!(!same_copy(&resist, &other), "another resistance is another piece");
        let rod = borg_item { kind: 11, tval: TV_ROD as u8, iqty: 1, timeout: 30, ..crate::borg_item::blank_item() };
        assert!(same_copy(&rod, &borg_item { timeout: 0, pval: 1, ..rod }), "a rod recharging is the same rod");
        let torch = borg_item { kind: 8, tval: TV_LIGHT as u8, iqty: 1, timeout: 1400, ..crate::borg_item::blank_item() };
        assert!(!same_copy(&torch, &borg_item { timeout: 5000, ..torch }), "a light's fuel is what it is");
    }

    /// Review of #1674 (P1): a Home withdrawal that disposes of the piece
    /// (the #1586 displacement, `release_home_stack`) is no buy-back.
    #[test]
    fn a_withdrawal_to_discard_is_not_a_buy_back() {
        let mut st = state();
        st.items.items = vec![crate::borg_item::blank_item()];
        st.store.shops = (0..8).map(|_| crate::borg_store::BorgShop::default()).collect();
        let robe = borg_item { kind: 30, iqty: 1, ..crate::borg_item::blank_item() };
        st.store.shops[BORG_HOME].ware = vec![robe];
        st.think.town_live.disposed.push(robe);
        assert!(offers_disposed_copy(&st, BORG_HOME as i16, 0), "a take for use is refused (with the switch)");
        assert!(!withdrawal_rejected(&st, BORG_HOME as i16, 0), "a release to discard it is not");
        // Re-review of #1674 at 03cb58cd (P2): a refused buy-back is for use only.
        st.think.town_live.disposed.clear();
        let refusal = (SaleStamp::of(BORG_HOME as i16, 0, &robe), CarryContext::of(&st));
        st.think.town_live.refused_buybacks.push(refusal);
        assert!(refused_buyback(&st, BORG_HOME as i16, 0));
        assert!(!withdrawal_rejected(&st, BORG_HOME as i16, 0), "an eviction still may take it");
        st.items.items[0].iqty = 1;
        assert!(!refused_buyback(&st, BORG_HOME as i16, 0), "scoped to the carried state");
    }
    /// #1664: the departure's carry cost survives the dungeon and the next
    /// town's arrival cleanup; the next visit's own price replaces it only
    /// on leaving town again, not on a level clock reset in town.
    #[test]
    fn the_departure_carry_lasts_until_the_next_departure() {
        use crate::borg_town_carry::Carry;
        let (a, b) = (Carry { unit: 100, top: 110, ..Carry::default() }, Carry { unit: 300, top: 112, ..Carry::default() });
        // Visit A prices at `a` in town; no departure yet.
        let mut live = LiveState { clock: Some(100), town_carry: Some(a), ..LiveState::default() };
        observe(&mut live, 0, 1000, 1500);
        assert_eq!(live.trip_carry, None);
        // A clock reset in town (borg_money_scum) rebuilds the state: the
        // visit's history goes, the prices stay where they were.
        live.cleared_kinds.push(7);
        let mut live = new_level(&mut live, 1, Vec::new());
        observe(&mut live, 0, 1000, 1500);
        assert!(live.cleared_kinds.is_empty());
        assert_eq!((live.town_carry, live.trip_carry), (Some(a), None));
        // Leaving town: `a` is the trip's, and the load it left with (#1667).
        observe(&mut live, 1, 1079, 1500);
        assert_eq!((live.town_carry, live.trip_carry, live.trip_weight), (None, Some(a), Some(1079)));
        // #1680: and the speed points that load cost then (1079 under 1500: two).
        assert_eq!(live.trip_penalty, Some(2));
        // Deeper, and back in town: still `a`, and the departure's load.
        let mut live = new_level(&mut live, 102, Vec::new());
        observe(&mut live, 3, 1400, 1500);
        assert_eq!(live.trip_weight, Some(1079));
        let mut live = new_level(&mut live, 103, Vec::new());
        observe(&mut live, 0, 1000, 1500);
        assert_eq!(live.trip_carry, Some(a));
        // The visit saves its first price `b`; the arrival cleanup reads `a`,
        // and so does a clock reset in town.
        live.town_carry = Some(b);
        assert_eq!(live.trip_carry, Some(a), "the arrival cleanup keeps the departure's price");
        let mut live = new_level(&mut live, 1, Vec::new());
        observe(&mut live, 0, 1000, 1500);
        assert_eq!(live.trip_carry, Some(a), "a clock reset in town is no departure");
        // Leaving again: `b`.
        observe(&mut live, 2, 1000, 1500);
        assert_eq!(live.trip_carry, Some(b));
        // A departure with no town price saved (carry cost off) keeps `b`.
        observe(&mut live, 0, 1000, 1500);
        observe(&mut live, 1, 1000, 1500);
        assert_eq!(live.trip_carry, Some(b));
        // Moving between dungeon levels departs nothing.
        live.town_carry = Some(a);
        observe(&mut live, 4, 1000, 1500);
        assert_eq!(live.trip_carry, Some(b));
    }
    /// Review of #1669 at `de841a4c` (P2): the departure is read from the
    /// depths themselves, so a map-reset sentinel in `status.old_depth` (the
    /// stuck-in-town reset, then a Teleport Level) does not hide it.
    #[test]
    fn a_departure_after_a_map_reset_is_still_one() {
        use crate::borg_town_carry::Carry;
        let a = Carry { unit: 100, top: 110, ..Carry::default() };
        let mut live = LiveState { town_carry: Some(a), ..LiveState::default() };
        observe(&mut live, 0, 1000, 1500);
        // The reset rebuilds the state (old_depth 126 makes a new level).
        let mut live = new_level(&mut live, 5, Vec::new());
        observe(&mut live, 1, 1000, 1500);
        assert_eq!(live.trip_carry, Some(a));
        // A state that never saw the town (loaded in the dungeon) departs nothing.
        let mut fresh = LiveState { town_carry: Some(a), ..LiveState::default() };
        observe(&mut fresh, 2, 1000, 1500);
        assert_eq!((fresh.trip_carry, fresh.trip_weight), (None, None));
    }
    #[test]
    fn same_kind_artifacts_have_independent_home_moves() {
        let mut st = home_state();
        let dagger = borg_item { art_idx: 1, ..st.items.items[0] };
        let other = borg_item { art_idx: 2, ..dagger };
        st.items.items[0] = dagger;
        st.think.town_live.pending_home = HomeMove::pending(&st, TownAction { code: action::STORE, at: [7, 0, 1, 0] });
        st.items.items[0] = other;
        settle_home(&mut st);
        assert!(home_moved(&st, &dagger, true));
        assert!(!home_moved(&st, &other, true));
    }

    fn home_state() -> BorgState {
        let mut st = state();
        let mut item = crate::borg_item::blank_item();
        item.kind = 42;
        item.iqty = 3;
        st.items.items = vec![item, crate::borg_item::blank_item()];
        st.store.shops = (0..8).map(|_| crate::borg_store::BorgShop::default()).collect();
        st.store.shops[BORG_HOME].ware = vec![item];
        st
    }
    #[test]
    fn confirmed_quiver_trims_block_reacquisition_until_the_next_visit() {
        let mut st = home_state();
        let kind = st.items.items[0].kind;
        let shop = BORG_HOME as i16;
        st.think.town_live.pending_quiver_trim = Some((kind, 3, false));
        settle_quiver_trim(&mut st);
        assert!(!buy_rejected(&st, shop, 0));

        st.think.town_live.pending_quiver_trim = Some((kind, 3, false));
        st.items.items[0].iqty = 1;
        settle_quiver_trim(&mut st);
        assert!(buy_rejected(&st, shop, 0));

        st.think.town_live = LiveState::default();
        assert!(!buy_rejected(&st, shop, 0));
    }
    #[test]
    fn home_history_waits_for_successful_store_and_take() {
        for (code, stored, after) in [(action::STORE, true, 2), (action::TAKE_HOME, false, 4),
            (action::DROP_HOME, false, 6)] {
            let mut st = home_state();
            let item = st.items.items[0];
            st.think.town_live.pending_home = HomeMove::pending(&st, TownAction { code, at: [7, 0, 1, 0] });
            assert!(!home_moved(&st, &item, stored), "queuing is not confirmation");
            st.items.items[0].iqty = after;
            // A refreshed inventory may put the stack in another slot.
            st.items.items.swap(0, 1);
            settle_home(&mut st);
            assert!(home_moved(&st, &item, stored));
            assert!(!home_moved(&st, &item, !stored));
            assert!(st.think.town_live.pending_home.is_none());
            settle_home(&mut st);
            assert_eq!(st.think.town_live.home_moves.len(), 1);
        }
    }
    #[test]
    fn canceled_home_moves_do_not_constrain_the_visit() {
        for code in [action::STORE, action::TAKE_HOME, action::DROP_HOME] {
            let mut st = home_state();
            st.think.town_live.pending_home = HomeMove::pending(&st, TownAction { code, at: [7, 0, 1, 0] });
            st.items.items.swap(0, 1);
            settle_home(&mut st);
            assert!(st.think.town_live.home_moves.is_empty());
            assert!(st.think.town_live.pending_home.is_none());
            // Later unrelated progress cannot resurrect a rejected attempt.
            st.items.items[1].iqty = 2;
            settle_home(&mut st);
            assert!(st.think.town_live.home_moves.is_empty());
        }
    }

    #[test]
    fn rejected_buys_are_scoped_to_the_offer_and_carrying_context() {
        let mut st=state();st.items.items=vec![crate::borg_item::blank_item()];
        st.store.shops=(0..8).map(|_|crate::borg_store::BorgShop::default()).collect();
        st.store.shops[4].ware=vec![crate::borg_item::blank_item()];st.store.shops[4].ware[0].iqty=3;
        let item=st.store.shops[4].ware[0];
        st.think.town_live.rejected_buys.push(BuyAttempt {offer:SaleStamp::of(4,0,&item),context:CarryContext::of(&st),item,keep:true,home_intent:None,kind_before:0,qty:1});
        assert!(buy_rejected(&st,4,0));st.items.items[0].iqty=1;assert!(!buy_rejected(&st,4,0));
        st.items.items[0].iqty=0;st.store.shops[4].ware[0].iqty=2;assert!(!buy_rejected(&st,4,0));
    }

}


#[cfg(test)]
mod departure_limit_tests {
    #[test]
    fn ordinary_shopping_stops_at_the_carry_allowance() {
        assert_eq!(super::copies_under_weight_limit(-1, 0), 0);
        assert_eq!(super::copies_under_weight_limit(0, 22), 0);
        assert_eq!(super::copies_under_weight_limit(43, 22), 1);
        assert_eq!(super::copies_under_weight_limit(44, 22), 2);
    }

    use super::*;
    use crate::headers::list_tvals_h::{TV_ARROW, TV_BOLT, TV_POTION, TV_SHOT};

    #[test]
    fn limits_the_total_across_stacks_and_exempts_all_missiles() {
        let mut full = crate::borg_item::blank_item();
        full.kind = 1;
        full.tval = TV_POTION as u8;
        full.iqty = 40;
        let partial = crate::borg_headers::borg_item_h::borg_item { iqty: 6, ..full };
        let items = [full, partial];
        assert_eq!(excess_copies(&items, &full, 35), 11);
        assert_eq!(excess_copies(&items, &partial, 35), 6);
        assert_eq!(excess_copies(&items, &full, 30), 16);
        assert_eq!(excess_copies(&items, &full, 0), 0);
        for missile in [TV_ARROW, TV_BOLT, TV_SHOT] {
            let item = crate::borg_headers::borg_item_h::borg_item { tval: missile as u8, ..full };
            assert_eq!(excess_copies(&[item], &item, 35), 0);
        }
    }
}
