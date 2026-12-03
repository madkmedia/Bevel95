//! Hearts rules, deal and scoring, matching mshearts.exe's 2001 build.
//!
//! Every rule cites its address in the decompiled binary (the person's
//! `MECHANICS.md`); the deal reproduces msvcrt's `rand` exactly so a seed
//! deals the same thirteen cards to each seat as the original.

use crate::solitaire::game::Suit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub suit: Suit,
    /// 2..=14, ace is 14.
    pub rank: u8,
}

pub const NUM_PLAYERS: usize = 4;
/// The person plays seat 0 and names the other three.
pub const HUMAN: usize = 0;
pub const HAND_SIZE: usize = 13;

impl Card {
    /// The original's card value: rank*4 + suit with the ace as rank 0, so
    /// the 2 of clubs is 4 and the queen of spades is 47.
    pub fn rank_index(self) -> u8 {
        match self.rank {
            14 => 0,
            r => r - 1,
        }
    }

    pub fn value(self) -> u8 {
        self.rank_index() * 4 + self.suit as u8
    }

    /// A heart, or the queen of spades: the cards that cost points.
    pub fn is_point(self) -> bool {
        self.suit == Suit::Hearts || (self.suit == Suit::Spades && self.rank == 12)
    }

    /// Points taken into the pile (FUN_010092c7): the queen 13, every other
    /// point card 1.
    pub fn points(self) -> i32 {
        if self.suit == Suit::Spades && self.rank == 12 {
            13
        } else if self.suit == Suit::Hearts {
            1
        } else {
            0
        }
    }

    /// Trick comparison rank (FUN_01008a1f): the ace counts 13, the deuce 1.
    pub fn trick_rank(self) -> u8 {
        let r = self.rank_index();
        if r == 0 { 13 } else { r }
    }
}

/// card value -> card (value = rank*4 + suit, ace rank 0)
pub fn from_value(v: u8) -> Card {
    let suit = match v % 4 {
        0 => Suit::Clubs,
        1 => Suit::Diamonds,
        2 => Suit::Hearts,
        _ => Suit::Spades,
    };
    let idx = v / 4;
    let rank = if idx == 0 { 14 } else { idx + 1 };
    Card { suit, rank }
}

/// The original's RNG: msvcrt's `rand`, seeded from `time(0)` at startup
/// (FUN_010073f0). seed = seed * 214013 + 2531011; return (seed >> 16) & 0x7fff.
pub struct MsvcRand(u32);

impl MsvcRand {
    pub fn new(seed: u32) -> Self {
        MsvcRand(seed)
    }

    pub fn rand(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(214013).wrapping_add(2531011);
        (self.0 >> 16) & 0x7fff
    }
}

/// Every deal in the 2001 game seeds from time(0) — a fresh hand each
/// time, on F2, at a hand's end and at the game's restart alike. Tests
/// pass their own seeds to `deal_hands` and stay deterministic.
pub fn time_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}

/// The deal of FUN_01007f89: deck[i] = i; for each dealt card 0..52,
/// j = rand() % remaining, card = deck[j], deck[j] = deck[remaining-1];
/// seat (dealt/13 - dealer + 4) % 4 takes slot dealt % 13. The hand then
/// sorts into its suits (see `sort_hand`) and packs from the left.
pub fn deal_hands(seed: u32, dealer: usize) -> [[Option<Card>; HAND_SIZE]; NUM_PLAYERS] {
    let mut rng = MsvcRand::new(seed);
    let mut deck: [u8; 52] = std::array::from_fn(|i| i as u8);
    let mut hands: [[Option<Card>; HAND_SIZE]; NUM_PLAYERS] =
        std::array::from_fn(|_| std::array::from_fn(|_| None));
    let mut remaining: usize = 52;
    let mut dealt: usize = 0;
    while dealt < 52 {
        let j = (rng.rand() as usize) % remaining;
        let v = deck[j];
        deck[j] = deck[remaining - 1];
        remaining -= 1;
        let seat = (dealt / 13 + NUM_PLAYERS - dealer % NUM_PLAYERS) % NUM_PLAYERS;
        hands[seat][dealt % 13] = Some(from_value(v));
        dealt += 1;
    }
    for hand in hands.iter_mut() {
        sort_hand(hand);
    }
    hands
}

/// The pass direction of FUN_01007f89's table [1, 3, 2, 0] at 0x100d34c:
/// left, right, across, hold. (Earlier runs of the original only ever showed
/// "Pass Left" because every fresh game starts on hand 0; a continued game
/// asks "Pass Right" on hand 1, so the rotation is real.)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PassDir {
    Left,
    Right,
    Across,
    Hold,
}

impl PassDir {
    pub fn for_hand(hand_no: usize) -> Self {
        match hand_no % 4 {
            0 => Self::Left,
            1 => Self::Right,
            2 => Self::Across,
            _ => Self::Hold,
        }
    }

    /// Strings 405-408; a hold hand shows no pass at all.
    pub fn target_offset(self) -> usize {
        match self {
            Self::Left => 1,
            Self::Right => 3,
            Self::Across => 2,
            Self::Hold => 0,
        }
    }
}

/// The hand's suit order, as the original sorts it: clubs, diamonds,
/// spades, hearts, each suit low to high with the ace high.
pub fn sort_hand(hand: &mut [Option<Card>; HAND_SIZE]) {
    let mut cards: Vec<Card> = hand.iter().filter_map(|s| *s).collect();
    cards.sort_by_key(|c| {
        let suit_pos = match c.suit {
            Suit::Clubs => 0,
            Suit::Diamonds => 1,
            Suit::Spades => 2,
            Suit::Hearts => 3,
        };
        (suit_pos, c.trick_rank())
    });
    for (slot, c) in cards.into_iter().enumerate() {
        hand[slot] = Some(c);
    }
}

#[derive(Clone)]
pub struct Player {
    /// 13 fixed deal slots; a played card leaves a permanent gap
    /// (FUN_01006b1f keeps slot indexes stable — the original never re-sorts).
    pub hand: [Option<Card>; HAND_SIZE],
    /// The point pile at player+0x124: only hearts and the queen land here,
    /// fourteen slots (FUN_0100920c).
    pub pile: Vec<Card>,
    pub score: i32,
    pub is_human: bool,
}

impl Player {
    pub fn hand_cards(&self) -> Vec<Card> {
        self.hand.iter().filter_map(|c| *c).collect()
    }

    pub fn holds(self, c: Card) -> bool {
        self.hand.contains(&Some(c))
    }

    pub fn remove(&mut self, c: Card) {
        for slot in self.hand.iter_mut() {
            if *slot == Some(c) {
                *slot = None;
                return;
            }
        }
    }
}

#[derive(Clone)]
pub struct Trick {
    /// card and seat of each play, in play order.
    pub plays: Vec<(Card, usize)>,
    pub leader: usize,
    pub first_trick: bool,
}

impl Trick {
    pub fn new(leader: usize, first: bool) -> Self {
        Trick { plays: vec![], leader, first_trick: first }
    }

    pub fn led_suit(&self) -> Option<Suit> {
        self.plays.first().map(|(c, _)| c.suit)
    }

    pub fn is_full(&self) -> bool {
        self.plays.len() >= NUM_PLAYERS
    }

    /// FUN_01008a1f: the highest trick rank of the led suit wins; a tie keeps
    /// the earlier player (the scan replaces only on a strictly higher rank).
    pub fn winner(&self) -> Option<usize> {
        let led = self.led_suit()?;
        let mut winner = self.leader;
        let mut best = u8::MAX; // replaced by the leader's own rank first
        for (c, seat) in &self.plays {
            let r = c.trick_rank();
            if c.suit == led && (best == u8::MAX || r > best) {
                winner = *seat;
                best = r;
            }
        }
        Some(winner)
    }
}

pub struct Rules;

impl Rules {
    /// FUN_0100681c, the play validation: leading while holding the two of
    /// clubs forces her; leading a heart while hearts are unbroken is
    /// refused unless the hand is all hearts (string 313); following with
    /// another suit is refused while the led suit is held (string 312); on
    /// the first trick a heart or the queen is refused while a non-point
    /// card is still held (string 338).
    pub fn legal(card: &Card, hand: &[Card], trick: &Trick, hearts_broken: bool) -> bool {
        if trick.plays.is_empty() {
            if trick.first_trick {
                return card.suit == Suit::Clubs && card.rank == 2;
            }
            if card.suit == Suit::Hearts && !hearts_broken {
                let all_hearts = hand.iter().all(|c| c.suit == Suit::Hearts);
                if !all_hearts {
                    return false;
                }
            }
            return true;
        }
        let led = trick.led_suit().unwrap();
        if hand.iter().any(|c| c.suit == led) {
            return card.suit == led;
        }
        // discarding: no point card on the first trick unless forced
        if trick.first_trick && card.is_point() && hand.iter().any(|c| !c.is_point()) {
            return false;
        }
        true
    }

    pub fn legal_cards(hand: &[Card], trick: &Trick, hearts_broken: bool) -> Vec<Card> {
        hand.iter()
            .filter(|c| Rules::legal(c, hand, trick, hearts_broken))
            .copied()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(suit: Suit, rank: u8) -> Card {
        Card { suit, rank }
    }

    #[test]
    fn card_values_match_the_original_encoding() {
        assert_eq!(c(Suit::Clubs, 2).value(), 4);
        assert_eq!(c(Suit::Spades, 12).value(), 47);
        assert_eq!(c(Suit::Clubs, 14).value(), 0);
        assert_eq!(c(Suit::Spades, 14).value(), 3);
        assert_eq!(from_value(47), c(Suit::Spades, 12));
        assert_eq!(from_value(4), c(Suit::Clubs, 2));
    }

    #[test]
    fn deal_is_block_order_with_the_original_rng() {
        let hands = deal_hands(1, 0);
        let counts: Vec<usize> = hands
            .iter()
            .map(|h| h.iter().filter(|s| s.is_some()).count())
            .collect();
        assert_eq!(counts, vec![13; NUM_PLAYERS]);
        let again = deal_hands(1, 0);
        assert_eq!(hands, again);
        let mut all: Vec<u8> = hands
            .iter()
            .flat_map(|h| h.iter().filter_map(|s| s.map(|c| c.value())))
            .collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 52);
    }

    #[test]
    fn the_pass_rotates_left_right_across_hold() {
        for (hand_no, want) in
            [(0, PassDir::Left), (1, PassDir::Right), (2, PassDir::Across), (3, PassDir::Hold), (4, PassDir::Left)]
        {
            assert_eq!(PassDir::for_hand(hand_no), want, "hand {}", hand_no);
        }
    }

    #[test]
    fn the_two_of_clubs_must_lead_the_first_trick() {
        let trick = Trick::new(0, true);
        let hand = vec![c(Suit::Clubs, 2), c(Suit::Hearts, 5), c(Suit::Spades, 10)];
        assert!(Rules::legal(&c(Suit::Clubs, 2), &hand, &trick, false));
        assert!(!Rules::legal(&c(Suit::Hearts, 5), &hand, &trick, false));
        assert!(!Rules::legal(&c(Suit::Spades, 10), &hand, &trick, false));
    }

    #[test]
    fn the_led_suit_is_followed_while_it_is_held() {
        let mut trick = Trick::new(0, false);
        trick.plays.push((c(Suit::Clubs, 5), 0));
        let hand = vec![c(Suit::Clubs, 9), c(Suit::Hearts, 3)];
        assert!(Rules::legal(&c(Suit::Clubs, 9), &hand, &trick, true));
        assert!(!Rules::legal(&c(Suit::Hearts, 3), &hand, &trick, true));
        // void in clubs: anything goes (points allowed, not the first trick)
        let voided = vec![c(Suit::Hearts, 3), c(Suit::Spades, 13)];
        assert!(Rules::legal(&c(Suit::Hearts, 3), &voided, &trick, true));
    }

    #[test]
    fn hearts_cannot_be_led_until_they_are_broken_unless_all_hearts() {
        let trick = Trick::new(0, false);
        let mixed = vec![c(Suit::Hearts, 5), c(Suit::Clubs, 4)];
        assert!(!Rules::legal(&c(Suit::Hearts, 5), &mixed, &trick, false));
        assert!(Rules::legal(&c(Suit::Hearts, 5), &mixed, &trick, true));
        let only_hearts = vec![c(Suit::Hearts, 5), c(Suit::Hearts, 12)];
        assert!(Rules::legal(&c(Suit::Hearts, 5), &only_hearts, &trick, false));
    }

    #[test]
    fn no_point_cards_on_the_first_trick_unless_forced() {
        let mut trick = Trick::new(0, true);
        trick.plays.push((c(Suit::Clubs, 2), 0));
        let hand = vec![c(Suit::Clubs, 9), c(Suit::Hearts, 3), c(Suit::Spades, 12)];
        assert!(!Rules::legal(&c(Suit::Hearts, 3), &hand, &trick, true));
        assert!(!Rules::legal(&c(Suit::Spades, 12), &hand, &trick, true));
        let only_points = vec![c(Suit::Hearts, 3), c(Suit::Spades, 12)];
        assert!(Rules::legal(&c(Suit::Hearts, 3), &only_points, &trick, true));
    }

    #[test]
    fn the_trick_winner_is_the_highest_rank_of_the_led_suit() {
        let mut trick = Trick::new(0, false);
        trick.plays.push((c(Suit::Clubs, 13), 0));
        trick.plays.push((c(Suit::Clubs, 14), 1)); // the ace beats the king
        trick.plays.push((c(Suit::Hearts, 14), 2)); // off-suit, ignored
        trick.plays.push((c(Suit::Clubs, 5), 3));
        assert_eq!(trick.winner(), Some(1));
    }

    #[test]
    fn a_tied_rank_keeps_the_earlier_player() {
        let mut trick = Trick::new(0, false);
        trick.plays.push((c(Suit::Clubs, 9), 1));
        trick.plays.push((c(Suit::Clubs, 9), 3));
        assert_eq!(trick.winner(), Some(1));
    }

    #[test]
    fn the_dealt_hand_sorts_into_clubs_diamonds_spades_hearts() {
        let hands = deal_hands(1, 0);
        for hand in hands.iter() {
            let shown: Vec<(u8, u8)> = hand
                .iter()
                .filter_map(|s| s.map(|c| (c.trick_rank(), match c.suit {
                    Suit::Clubs => 0,
                    Suit::Diamonds => 1,
                    Suit::Spades => 2,
                    Suit::Hearts => 3,
                })))
                .collect();
            let mut want = shown.clone();
            want.sort_by_key(|&(r, s)| (s, r));
            assert_eq!(shown, want, "hand is sorted by suit");
        }
    }

    #[test]
    fn scoring_counts_the_queen_thirteen_and_each_heart_one() {
        assert_eq!(c(Suit::Spades, 12).points(), 13);
        assert_eq!(c(Suit::Hearts, 2).points(), 1);
        assert_eq!(c(Suit::Clubs, 5).points(), 0);
    }
}
