//! The computer players: a behaviour-level port of the decompiled AI of
//! mshearts.exe. Every rule cites its address in the person's MECHANICS.md.
//!
//! Card facts used throughout (FUN_01003772 and friends): value =
//! rank*4 + suit with the ace as rank 0, so rank_index runs A=0 .. K=12 and
//! a trick comparison rank maps the ace to 13. Suit codes: 0 clubs,
//! 1 diamonds, 2 hearts, 3 spades — the original's `card % 4`.

use crate::hearts::game::*;
use crate::solitaire::game::Suit;

// ---------- seen matrix (player+0x1e0, 4 suits x 14 ranks) ----------

/// FUN_01006b1f: every card starts outstanding; the player's own thirteen
/// are cleared. FUN_01006b5e clears each played card at trick end, and
/// FUN_01006b95/6bca/6cc0 count what remains.
pub type Seen = [[bool; 14]; 4];

pub fn seen_init(hand: &[Option<Card>]) -> Seen {
    let mut seen = [[true; 14]; 4];
    for c in hand.iter().filter_map(|s| *s) {
        seen[c.suit as usize][c.trick_rank() as usize] = false;
    }
    seen
}

pub fn seen_clear_played(seen: &mut Seen, played: &[Card]) {
    for c in played {
        seen[c.suit as usize][c.trick_rank() as usize] = false;
    }
}

/// FUN_01006b95: outstanding cards ranked strictly above my lowest of `suit`.
fn outstanding_higher(seen: &Seen, hand: &[Option<Card>], suit: Suit) -> usize {
    let Some(low) = lowest_rank(hand, suit) else { return 0 };
    let mut n = 0;
    for r in (low + 1)..=13 {
        if seen[suit as usize][r as usize] {
            n += 1;
        }
    }
    n
}

/// FUN_01006bca: outstanding cards ranked strictly below my lowest of `suit`.
fn outstanding_lower(seen: &Seen, hand: &[Option<Card>], suit: Suit) -> usize {
    let Some(low) = lowest_rank(hand, suit) else { return 0 };
    let mut n = 0;
    for r in 1..low {
        if seen[suit as usize][r as usize] {
            n += 1;
        }
    }
    n
}

/// FUN_01006cc0: outstanding cards ranked strictly above this card, same suit.
fn outstanding_above_card(seen: &Seen, card: Card) -> usize {
    let r = card.trick_rank();
    let mut n = 0;
    for above in (r + 1)..=13 {
        if seen[card.suit as usize][above as usize] {
            n += 1;
        }
    }
    n
}

fn lowest_rank(hand: &[Option<Card>], suit: Suit) -> Option<u8> {
    hand.iter()
        .filter_map(|s| *s)
        .filter(|c| c.suit == suit)
        .map(|c| c.trick_rank())
        .min()
}

fn suit_code(suit: Suit) -> usize {
    match suit {
        Suit::Clubs => 0,
        Suit::Diamonds => 1,
        Suit::Hearts => 2,
        Suit::Spades => 3,
    }
}

// ---------- passing (FUN_01003f44 / FUN_01003e28) ----------

/// The 13 rank priorities of FUN_01003e28's table at 0x100d064: ace, king,
/// queen, jack, ten .. deuce (bit = rank_index).
const RANK_PRIORITY: [u32; 13] =
    [1, 4096, 2048, 1024, 512, 256, 128, 64, 32, 16, 8, 4, 2];

const MASK_AQK_SPADES: u32 = 0x1801; // ace, queen, king
const MASK_AJQK_HEARTS: u32 = 0x1c01; // ace, jack, queen, king
const MASK_HIGH: u32 = 0x1f81; // ace, eight .. king
const MASK_MID: u32 = 0x7e; // two .. seven

/// The suit priority table at 0x100d098: hearts, spades, diamonds, clubs.
const SUIT_PRIORITY: [Suit; 4] = [
    Suit::Hearts,
    Suit::Spades,
    Suit::Diamonds,
    Suit::Clubs,
];

/// FUN_01003e28: walk the rank-priority table, and for every rank still set
/// in `mask` pass the held card of `suit` carrying it, until three cards are
/// selected. Cards leave hand order untouched.
fn pass_rank_mask(hand: &mut [Option<Card>; HAND_SIZE], mask: u32, suit: Suit, out: &mut Vec<Card>) {
    for m in RANK_PRIORITY {
        if out.len() >= 3 {
            return;
        }
        if m & mask == 0 {
            continue;
        }
        let want_rank = if m == 1 { 14 } else { (m.trailing_zeros() + 1) as u8 };
        if let Some(slot) = hand
            .iter()
            .position(|s| matches!(s, Some(c) if c.suit == suit && c.rank == want_rank))
        {
            out.push(hand[slot].unwrap());
            hand[slot] = None;
        }
    }
}

/// FUN_01003f44: the five passing steps, in order, stopping at three cards:
/// ace/king/queen of spades; ace/king/queen/jack of hearts; the high cards
/// of a suit with fewer than two mid cards (2-7); a whole suit held in at
/// most (3 - selected) cards; the rest by rank priority.
pub fn choose_pass(player: &Player) -> Vec<Card> {
    let mut hand = player.hand;
    let bm = {
        let mut bm = [0u32; 4];
        for c in hand.iter().filter_map(|s| *s) {
            bm[suit_code(c.suit)] |= 1 << c.rank_index();
        }
        bm
    };
    let mut out: Vec<Card> = vec![];
    pass_rank_mask(&mut hand, bm[3] & MASK_AQK_SPADES, Suit::Spades, &mut out);
    pass_rank_mask(&mut hand, bm[2] & MASK_AJQK_HEARTS, Suit::Hearts, &mut out);
    for &suit in SUIT_PRIORITY.iter() {
        if out.len() >= 3 {
            break;
        }
        if suit == Suit::Spades {
            continue;
        }
        let code = suit_code(suit);
        let mid = bm[code] & MASK_MID;
        if mid.count_ones() < 2 {
            pass_rank_mask(&mut hand, bm[code] & MASK_HIGH, suit, &mut out);
        }
    }
    for &suit in SUIT_PRIORITY.iter() {
        if out.len() >= 3 {
            break;
        }
        let all = bm[suit_code(suit)];
        if (all.count_ones() as usize) <= 3 - out.len() {
            pass_rank_mask(&mut hand, all, suit, &mut out);
        }
    }
    for &suit in SUIT_PRIORITY.iter() {
        if out.len() >= 3 {
            break;
        }
        pass_rank_mask(&mut hand, bm[suit_code(suit)], suit, &mut out);
    }
    out
}

// ---------- per-turn context (FUN_01003772) ----------

pub struct TurnCtx {
    pub seen: Seen,
    /// leading, no card on the table yet.
    pub own_lead: bool,
    pub seat: usize,
    pub led_suit: Suit,
    /// the highest led-suit rank so far, the ace as 13 (+0x184).
    pub win_rank: u8,
    /// the hearts on the table plus 13 for the queen (+0x188).
    pub trick_points: i32,
    pub cards: Vec<Card>,
    /// my lowest card per suit (+0x1b0).
    pub low: [Option<Card>; 4],
    /// my highest card per suit (+0x190+).
    pub high: [Option<Card>; 4],
    /// my queen of spades, when held (+0x18c).
    pub q_in_hand: Option<Card>,
    /// my overall lowest card (+0x1d8).
    pub lowest_overall: Option<Card>,
    pub hand_count: usize,
}

/// FUN_01003772: build the per-turn scratch context from my hand and the trick.
pub fn build_ctx(seat: usize, hand: &[Option<Card>; HAND_SIZE], seen: &Seen, trick: &Trick) -> TurnCtx {
    let mut ctx = TurnCtx {
        seen: *seen,
        own_lead: trick.plays.is_empty(),
        seat,
        led_suit: Suit::Clubs,
        win_rank: 0,
        trick_points: 0,
        cards: hand.iter().filter_map(|s| *s).collect(),
        low: [None; 4],
        high: [None; 4],
        q_in_hand: None,
        lowest_overall: None,
        hand_count: hand.iter().filter(|s| s.is_some()).count(),
    };
    if let Some(&(led, _)) = trick.plays.first() {
        ctx.led_suit = led.suit;
        ctx.win_rank = led.trick_rank();
        ctx.trick_points = if led.is_point() { led.points() } else { 0 };
        for (c, _) in trick.plays.iter().skip(1) {
            if c.suit == led.suit && c.trick_rank() > ctx.win_rank {
                ctx.win_rank = c.trick_rank();
            }
            if c.is_point() {
                ctx.trick_points += c.points();
            }
        }
    }
    for c in hand.iter().filter_map(|s| *s) {
        let r = c.trick_rank();
        if c.value() == 47 {
            ctx.q_in_hand = Some(c);
        }
        let code = suit_code(c.suit);
        let low = &mut ctx.low[code];
        if low.is_none() || r < low.unwrap().trick_rank() {
            *low = Some(c);
        }
        let high = &mut ctx.high[code];
        if high.is_none() || r > high.unwrap().trick_rank() {
            *high = Some(c);
        }
        let lo = &mut ctx.lowest_overall;
        if lo.is_none() || r < lo.unwrap().trick_rank() {
            *lo = Some(c);
        }
    }
    ctx
}

// ---------- leading (FUN_01006e58 / 01006d92 / 01006bfa / 01006dd6) ----------

/// FUN_01006d92: pick a suit to lead, spades first down to clubs: the suit
/// must be held, hearts only when broken, someone must still hold a higher
/// card, and nobody may hold a lower card ("I hold the floor").
fn pick_floor_suit(ctx: &TurnCtx, hearts_broken: bool) -> i32 {
    let mut suit: i32 = 3;
    loop {
        let s = floor_suit(suit);
        let holds = ctx.low[suit as usize].is_some();
        let hearts_ok = s != Suit::Hearts || hearts_broken;
        if holds
            && hearts_ok
            && outstanding_higher(&ctx.seen, &ctx.low, s) >= 1
            && outstanding_lower(&ctx.seen, &ctx.low, s) == 0
        {
            return suit;
        }
        suit -= 1;
        if suit < 0 {
            return -1;
        }
    }
}

fn floor_suit(code: i32) -> Suit {
    match code {
        0 => Suit::Clubs,
        1 => Suit::Diamonds,
        2 => Suit::Hearts,
        _ => Suit::Spades,
    }
}

/// FUN_01006bfa: fallback — the suit with the most outstanding higher cards,
/// ties broken by the lower lowest rank; hearts skipped while unbroken;
/// hearts again if nothing else qualifies.
fn pick_fallback_suit(ctx: &TurnCtx, hearts_broken: bool) -> Suit {
    let mut best: i32 = -1;
    let mut best_count: i32 = -1;
    for suit in 0..4i32 {
        let s = floor_suit(suit);
        if ctx.low[suit as usize].is_none() {
            continue;
        }
        if s == Suit::Hearts && !hearts_broken {
            continue;
        }
        let n = outstanding_higher(&ctx.seen, &ctx.low, s) as i32;
        let ties_better = best != -1
            && n == best_count
            && ctx.low[suit as usize].map(|c| c.trick_rank())
                < ctx.low[best as usize].map(|c| c.trick_rank());
        if n > best_count || ties_better {
            best = suit;
            best_count = n;
        }
    }
    if best == -1 {
        Suit::Hearts
    } else {
        floor_suit(best)
    }
}

/// FUN_01006dd6: the "safe low" — among my cards of `suit`, start at my
/// lowest and trade up only while the candidate's outstanding-higher count
/// stays under the current best and above half of it.
fn safe_low(ctx: &TurnCtx, suit: Suit) -> Card {
    let start = ctx.low[suit_code(suit)].unwrap();
    let mut best = start;
    let mut best_beaters = outstanding_above_card(&ctx.seen, start);
    for c in ctx.cards.iter().copied() {
        if c.suit != suit || c == start {
            continue;
        }
        let beaters = outstanding_above_card(&ctx.seen, c);
        if beaters < best_beaters && beaters * 2 > best_beaters {
            best = c;
            best_beaters = beaters;
        }
    }
    best
}

/// FUN_01006e58: the lead choice.
pub fn choose_lead(ctx: &TurnCtx, hearts_broken: bool, queen_played: bool) -> Card {
    // holding the two of clubs -> lead her (value 4)
    if let Some(c) = ctx.cards.iter().copied().find(|c| c.value() == 4) {
        return c;
    }
    // the low-spade lead: queen unplayed, spades held without Q/K/A
    if !queen_played
        && let Some(low_spade) = ctx.low[3]
        && ctx.high[3].unwrap().trick_rank() < 11
        && ctx.hand_count <= 10
    {
        return low_spade;
    }
    let suit = match pick_floor_suit(ctx, hearts_broken) {
        -1 => pick_fallback_suit(ctx, hearts_broken),
        s => floor_suit(s),
    };
    let lowest = ctx.low[suit_code(suit)].unwrap();
    // FUN_01006e58's branch: (hand < 9 || suit == hearts || queen unplayed)
    // -> lowest, else the safe low of FUN_01006dd6.
    if ctx.hand_count < 9 || suit == Suit::Hearts || !queen_played {
        lowest
    } else {
        safe_low(ctx, suit)
    }
}

// ---------- the duck card (FUN_010036fa) and one-below (FUN_01006d08) ----------

/// FUN_010036fa: my highest card of the led suit strictly below the current
/// winner; while the ace of spades is winning and I hold the queen, she IS
/// the card.
fn duck_card(ctx: &TurnCtx) -> Option<Card> {
    if let Some(q) = ctx.q_in_hand
        && ctx.led_suit == Suit::Spades
        && ctx.win_rank == 13
    {
        return Some(q);
    }
    let suit = ctx.led_suit;
    let mut best: Option<Card> = None;
    for c in ctx.cards.iter().copied() {
        if c.suit != suit {
            continue;
        }
        if c.trick_rank() < ctx.win_rank && best.is_none_or(|b| c.trick_rank() > b.trick_rank()) {
            best = Some(c);
        }
    }
    best
}

/// FUN_01006d08: my highest card of the same suit strictly below `card`.
fn one_below(ctx: &TurnCtx, card: Card) -> Option<Card> {
    let mut best: Option<Card> = None;
    for c in ctx.cards.iter().copied() {
        if c.suit == card.suit
            && c.trick_rank() < card.trick_rank()
            && best.is_none_or(|b| c.trick_rank() > b.trick_rank())
        {
            best = Some(c);
        }
    }
    best
}

// ---------- void dump suit (FUN_01006c5f) ----------

/// FUN_01006c5f: dump suit = the one with the most outstanding lower cards,
/// ties by lower lowest rank; hearts only when `allow_hearts`; hearts when
/// nothing qualifies.
fn pick_dump_suit(ctx: &TurnCtx, allow_hearts: bool) -> i32 {
    let mut best: i32 = -1;
    let mut best_lower: i32 = -1;
    for suit in 0..4i32 {
        let s = floor_suit(suit);
        if ctx.low[suit as usize].is_none() {
            continue;
        }
        if s == Suit::Hearts && !allow_hearts {
            continue;
        }
        let n = outstanding_lower(&ctx.seen, &ctx.low, s) as i32;
        let ties_better = best != -1
            && n == best_lower
            && ctx.low[suit as usize].map(|c| c.trick_rank())
                < ctx.low[best as usize].map(|c| c.trick_rank());
        if n > best_lower || ties_better {
            best = suit;
            best_lower = n;
        }
    }
    if best == -1 {
        2
    } else {
        best
    }
}

// ---------- following (FUN_01003938) ----------

/// Moon tracking read from the game (FUN_01008a1f keeps game+0x170/0x174/0x178):
/// while the moon is live and the same seat keeps winning point tricks, that
/// seat is the candidate shooter; shooter_is_human distinguishes the person.
#[derive(Clone, Copy)]
pub struct MoonState {
    pub possible: bool,
    pub candidate: Option<usize>,
    pub candidate_is_human: bool,
}

/// FUN_01003938: the follow/void choice.
pub fn choose_follow(
    hand: &[Option<Card>; HAND_SIZE],
    ctx: &TurnCtx,
    trick: &Trick,
    hearts_broken: bool,
    queen_played: bool,
    moon: MoonState,
) -> Card {
    let first_trick = trick.first_trick;
    let two_clubs_led = trick.plays.first().is_some_and(|(c, _)| c.value() == 4);
    let led = ctx.led_suit;
    let mine: Vec<Card> = hand.iter().filter_map(|s| *s).filter(|c| c.suit == led).collect();
    let legal = {
        let all: Vec<Card> = hand.iter().filter_map(|s| *s).collect();
        Rules::legal_cards(&all, trick, hearts_broken)
    };

    // ----- void in the led suit -----
    if mine.is_empty() {
        // the queen first, but never onto the first trick's two of clubs (338)
        if !(two_clubs_led && first_trick)
            && let Some(q) = ctx.q_in_hand
            && legal.contains(&q)
        {
            return q;
        }
        // bare king/ace of spades while the queen is unplayed
        if !queen_played
            && let Some(high) = ctx.high[3]
            && high.trick_rank() > 11
            && let Some(sp) = legal.iter().copied().filter(|c| c.suit == Suit::Spades).max_by_key(|c| c.trick_rank())
        {
            return sp;
        }
        // dump suit: most outstanding lower cards; hearts only off the 2♣ lead
        let allow_hearts = !(two_clubs_led && first_trick);
        let mut suit = pick_dump_suit(ctx, allow_hearts);
        if two_clubs_led && first_trick && suit == 3 {
            // the queen alone cannot land on the first trick
            if ctx.high[3].is_some_and(|c| c.value() == 47) {
                suit = pick_dump_suit(ctx, false);
            }
        }
        let dump = ctx.high[suit as usize]
            .or_else(|| legal.iter().copied().max_by_key(|c| c.trick_rank()))
            .unwrap_or_else(|| legal[0]);
        if !legal.contains(&dump) {
            return legal
                .iter()
                .copied()
                .filter(|c| c.suit == floor_suit(suit))
                .max_by_key(|c| c.trick_rank())
                .unwrap_or_else(|| legal.iter().copied().max_by_key(|c| c.trick_rank()).unwrap());
        }
        return dump;
    }

    // ----- following -----
    let single = mine.len() == 1;
    if first_trick || single {
        // highest of the suit (the legal list already blocks first-trick points)
        return *legal.iter().max_by_key(|c| c.trick_rank()).unwrap();
    }

    let low = ctx.low[suit_code(led)].unwrap();
    let high = ctx.high[suit_code(led)].unwrap();
    let last_seat = trick.plays.len() == NUM_PLAYERS - 1;
    let cheap_win_gate = ctx.lowest_overall.is_some_and(|c| c.trick_rank() < 7);

    if last_seat && ctx.win_rank < high.trick_rank() && cheap_win_gate {
        // a clean cheap win: take a pointless trick with my highest
        if ctx.trick_points == 0 && Some(high) != ctx.q_in_hand {
            return high;
        }
        // a cheap spade trick while holding K/A spades and the queen unplayed
        if !queen_played
            && led == Suit::Spades
            && ctx.trick_points < 4
            && high.trick_rank() > 11
            && let Some(sp) = legal.iter().copied().filter(|c| c.suit == Suit::Spades).max_by_key(|c| c.trick_rank())
        {
            return sp;
        }
    }

    // the last seat able to win with the queen on top plays the lowest instead
    if last_seat && ctx.win_rank < high.trick_rank() && Some(high) == ctx.q_in_hand {
        return low;
    }

    // duck: highest card strictly below the current winner
    if let Some(duck) = duck_card(ctx)
        && legal.contains(&duck)
    {
        let shooter_candidate = moon.candidate;
        if !moon.possible || !moon.candidate_is_human || shooter_candidate == Some(ctx.seat) {
            return duck;
        }
        // the human is the candidate shooter: play one card lower, keep
        // my higher cards to beat her later
        if let Some(below) = one_below(ctx, duck)
            && legal.contains(&below)
        {
            return below;
        }
        return duck;
    }
    // no duck available: forced to win — lowest unless that is the queen
    if Some(low) != ctx.q_in_hand && legal.contains(&low) {
        return low;
    }
    *legal.iter().max_by_key(|c| c.trick_rank()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hearts::game::from_value;

    fn h(vals: &[u8]) -> [Option<Card>; 13] {
        let mut hand: [Option<Card>; 13] = std::array::from_fn(|_| None);
        for (i, v) in vals.iter().enumerate() {
            hand[i] = Some(from_value(*v));
        }
        hand
    }

    fn player(hand: [Option<Card>; 13]) -> Player {
        Player { hand, pile: vec![], score: 0, is_human: false }
    }

    #[test]
    fn the_pass_takes_the_queen_and_bare_high_spades_first() {
        let p = player(h(&[47, 3, 51, 16, 17, 20, 21, 24, 25, 28, 29, 33, 36]));
        let picks = choose_pass(&p);
        assert_eq!(picks.len(), 3);
        assert!(picks.iter().any(|c| c.value() == 47), "queen first");
        assert!(picks.iter().any(|c| c.value() == 3), "ace of spades second");
        assert!(picks.iter().any(|c| c.value() == 51), "king of spades third");
    }

    #[test]
    fn the_pass_takes_high_hearts_before_short_suits() {
        let p = player(h(&[2, 50, 20, 21, 24, 25, 28, 29, 33, 36, 37, 40, 41]));
        let picks = choose_pass(&p);
        assert!(picks.iter().any(|c| c.value() == 2));
        assert!(picks.iter().any(|c| c.value() == 50));
    }

    #[test]
    fn the_seen_matrix_counts_outstanding_cards() {
        let hand = h(&[4, 8, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 51]);
        let mut seen = seen_init(&hand);
        assert!(!seen[3][12], "my king of spades is not outstanding");
        assert!(seen[3][13], "the ace of spades still is");
        seen_clear_played(&mut seen, &[from_value(0)]);
        assert!(!seen[0][13], "the ace of clubs has been played");
        assert_eq!(outstanding_higher(&seen, &hand, Suit::Clubs), 0);
    }

    #[test]
    fn the_safe_low_applies_to_non_heart_suits() {
        let hand = h(&[8, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 3, 0]);
        let seen = seen_init(&hand);
        let trick = Trick::new(1, false);
        let ctx = build_ctx(1, &hand, &seen, &trick);
        assert!(ctx.hand_count >= 9);
        let card = choose_lead(&ctx, true, true);
        assert_eq!(card.value(), 8);
    }

    #[test]
    fn the_safe_low_trades_up_while_beaters_allow() {
        let hand = h(&[16, 24, 32, 47, 3, 51, 2, 6, 10, 14, 18, 22, 26]);
        let mut seen = seen_init(&hand);
        for r in [1usize, 2, 3, 5, 7, 9, 10, 11, 12, 13] {
            seen[0][r] = true;
        }
        let trick = Trick::new(1, false);
        let ctx = build_ctx(1, &hand, &seen, &trick);
        let card = choose_lead(&ctx, false, true);
        assert_eq!(card.value(), 32, "the five of clubs trades up to the nine");
    }

    #[test]
    fn the_lead_prefers_floor_suits_spades_first() {
        let hand = h(&[4, 8, 12, 16, 20, 24, 31, 35, 39, 43, 47, 0, 2]);
        let seen = seen_init(&hand);
        let trick = Trick::new(0, false);
        let ctx = build_ctx(0, &hand, &seen, &trick);
        let card = choose_lead(&ctx, true, false);
        assert_eq!(card.value(), 4, "the two of clubs leads from the floor suit");
    }

    #[test]
    fn the_duck_takes_the_queen_when_the_ace_of_spades_wins() {
        let hand = h(&[47, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 3, 51]);
        let seen = seen_init(&hand);
        let mut trick = Trick::new(0, false);
        trick.plays.push((from_value(3), 0)); // ace of spades led
        trick.plays.push((from_value(27), 1));
        let ctx = build_ctx(1, &hand, &seen, &trick);
        let moon = MoonState { possible: false, candidate: None, candidate_is_human: false };
        let card = choose_follow(&hand, &ctx, &trick, true, true, moon);
        assert_eq!(card.value(), 47);
    }

    #[test]
    fn a_void_dumps_the_queen_then_bare_high_spades() {
        let hand = h(&[4, 8, 12, 16, 20, 47, 51, 32, 36, 40, 44, 48, 25]);
        let seen = seen_init(&hand);
        let mut trick = Trick::new(0, false);
        trick.plays.push((from_value(14), 0)); // five of hearts led
        let ctx = build_ctx(1, &hand, &seen, &trick);
        let moon = MoonState { possible: false, candidate: None, candidate_is_human: false };
        let card = choose_follow(&hand, &ctx, &trick, true, false, moon);
        assert_eq!(card.value(), 47);
    }

    #[test]
    fn a_clean_cheap_win_plays_the_highest() {
        let hand = h(&[4, 0, 16, 20, 24, 28, 32, 36, 40, 44, 48, 33, 37]);
        let seen = seen_init(&hand);
        let mut trick = Trick::new(0, false);
        trick.plays.push((from_value(20), 0)); // six of clubs led
        trick.plays.push((from_value(24), 1));
        trick.plays.push((from_value(28), 2));
        let ctx = build_ctx(1, &hand, &seen, &trick);
        let moon = MoonState { possible: false, candidate: None, candidate_is_human: false };
        let card = choose_follow(&hand, &ctx, &trick, true, true, moon);
        assert_eq!(card.value(), 0, "the ace of clubs takes the cheap trick");
    }
}
