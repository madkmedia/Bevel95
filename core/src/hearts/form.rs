//! Hearts' window: the whole game, from the deal to the score sheet, drawn
//! and driven without Windows (the host only shows the pixels, runs the
//! timers and carries the menus).
//!
//! Behaviour follows the 2001 `MSHearts` decompile (the person's
//! MECHANICS.md names every address): the pass rotates left/right/across/hold
//! by hand, the exchange lands the received cards in the slots the passed
//! ones left and raises them until the OK, the computer players answer
//! without delay one card at a time, a taken trick waits a second
//! (FUN_01008a1f's SetTimer 1000), and the point piles lie face-up between
//! hands. The window is 534x411 (the 98 SE capture: menu 20, felt 381,
//! status 30 with the sunken text well; the earlier wine numbers were
//! wine's own chrome, provisional).
//! real 9x guest confirms it) and cannot be resized.

use crate::fb::{Framebuffer, Rect};
use crate::hearts::ai;
use crate::hearts::board::{Table, TablePhase, FELT, HAND_ORIGIN, PASS_BUTTON};
use crate::hearts::game::{
    deal_hands, Card, PassDir, Player, Rules, Trick, HUMAN, NUM_PLAYERS,
};
use crate::hearts::menu::{self, Command, MenuAction};
use crate::kit;
use crate::solitaire::game::Suit;
use crate::kit::{Effect, Key, Mods, Press};
use crate::text::Fonts;
use crate::window::{self, TitleButton};

pub const TITLE: &str = "The Microsoft Hearts Network";
/// The measured client: menu bar (20 rows where the kit's own band is 19,
/// so the felt begins one row later), felt (rows 20..400 in the real
/// window; here 0..380 under the kit's menu), status (30, with the well).
pub const SIZE: (i32, i32) = (534, 411);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Icon,
    Minimize,
    Close,
    Menu(usize),
    /// The felt: picking, passing and playing all happen here.
    Board,
    /// A menu command that opens a program-owned window (options, scores,
    /// help, about).
    Ask(Command),
}

/// A hand's progress, driven by the host's timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The welcome dialog stands; the table behind is bare felt, as the
    /// original's first moments show (measured against the wine capture).
    Welcome,
    Dealing,
    PassSelect,
    PassAccept,
    Play,
    /// The trick's one-second hold (FUN_01008a1f's SetTimer 1000).
    TrickClear,
    /// The hand is over: the piles lie on the table until the next deal.
    HandEnd,
    GameOver { won: bool },
}

pub struct HeartsWindow {
    pub era: crate::theme::Era,
    menus: menu::MenuBar,
    titles: Vec<Rect>,
    pressed: Option<Part>,
    active: bool,
    keys: bool,

    /// The dealt seed, so a run repeats with HEARTS_SEED.
    pub seed: u32,
    pub phase: Phase,
    pub hand_no: usize,
    pub pass_dir: PassDir,
    pub hands: [[Option<Card>; 13]; NUM_PLAYERS],
    pub scores: [i32; NUM_PLAYERS],
    pub piles: [Vec<Card>; NUM_PLAYERS],
    pub names: [String; NUM_PLAYERS],
    /// The trick in play.
    pub trick: Trick,
    pub trick_leader: usize,
    pub first_trick: bool,
    pub hearts_broken: bool,
    pub queen_played: bool,
    pub seen: [ai::Seen; NUM_PLAYERS],
    pub moon: ai::MoonState,
    /// The three cards picked for the pass, by slot.
    pub selected: Vec<bool>,
    /// The cards received, raised until the OK.
    pub incoming: Vec<Card>,
    /// The running totals after each played hand, oldest first.
    pub history: Vec<[i32; NUM_PLAYERS]>,
    /// Each opponent's pass, chosen at the deal (the white dots mark them).
    pub ai_picks: Vec<Vec<Card>>,
    /// The dots' board positions, from the picks' slots (measured).
    pub dots: Vec<(usize, (i32, i32))>,
    /// Where the measured client sits inside the window: under the menu bar.
    pub client_origin: (i32, i32),
    /// Ticks of the 70 ms beat since the last computer play.
    pub beat: u32,
    /// Ticks of the 70 ms beat into the trick's one-second hold.
    pub clear_ticks: u32,
    pub sound_on: bool,
    /// The card sound waiting for the host's beat (the heart or the queen).
    cue: Option<crate::hearts::audio::Cue>,
    /// The animation speed from the Options dialog (the registry's "speed").
    pub speed: crate::hearts::options::Speed,
    /// The Options dialog's edits, handed over when it closes.
    pub pending_speed: crate::hearts::options::Speed,
    pub pending_names: [String; 3],
    pub options_accepted: bool,
    pub status: String,
    /// Sticky evidence for the scripted game (self-test).
    pub ever_passed: bool,
    pub pass_log: Vec<PassDir>,
    pub first_led_two_clubs: bool,
    pub total_played: u32,
    pub ever_over: bool,
}

impl HeartsWindow {
    pub fn new(seed: u32, names: [String; NUM_PLAYERS]) -> Self {
        let mut window = HeartsWindow {
            era: crate::theme::Era::Win98,
            menus: menu::MenuBar::default(),
            titles: vec![],
            pressed: None,
            active: true,
            keys: false,
            seed,
            phase: Phase::Dealing,
            hand_no: 0,
            pass_dir: PassDir::Left,
            hands: std::array::from_fn(|_| std::array::from_fn(|_| None)),
            scores: [0; NUM_PLAYERS],
            piles: std::array::from_fn(|_| vec![]),
            names,
            trick: Trick::new(0, true),
            trick_leader: 0,
            first_trick: true,
            hearts_broken: false,
            queen_played: false,
            seen: std::array::from_fn(|_| ai::seen_init(&[None; 13])),
            moon: ai::MoonState { possible: true, candidate: None, candidate_is_human: false },
            selected: vec![],
            incoming: vec![],
            history: vec![],
            ai_picks: vec![],
            dots: vec![],
            client_origin: (0, crate::window::MENU_BAR_Y + crate::window::MENU_BAR_H),
            beat: 0,
            clear_ticks: 0,
            sound_on: true,
            cue: None,
            speed: crate::hearts::options::Speed::Normal,
            pending_speed: crate::hearts::options::Speed::Normal,
            pending_names: ["Pauline".into(), "Michele".into(), "Ben".into()],
            options_accepted: false,
            status: String::new(),
            ever_passed: false,
            pass_log: vec![],
            first_led_two_clubs: false,
            total_played: 0,
            ever_over: false,
        };
        // The welcome dialog stands until its OK: the first deal follows
        // it (welcome_ok), the table behind showing bare felt with the
        // greeting in the status line, as the original's start shows.
        window.phase = Phase::Welcome;
        window.status = "Welcome to the Microsoft Hearts Network.".to_string();
        window
    }

    /// The welcome dialog's OK: the typed name becomes the person's, and
    /// the first deal follows at once.
    pub fn welcome_ok(&mut self, name: String) {
        let name = name.trim().to_string();
        if !name.is_empty() {
            self.names[0] = name;
        }
        self.deal(self.seed);
    }

    /// FUN_01007f89's deal: the seed's thirteen consecutive picks per seat,
    /// each hand sorted into its suits, the two of clubs leading the first
    /// trick, the pass direction from the hand number, and the opponents'
    /// passes chosen at once (FUN_01003f44 runs at the deal).
    pub fn deal(&mut self, seed: u32) {
        self.seed = seed;
        self.hands = deal_hands(seed, 0);
        self.pass_dir = PassDir::for_hand(self.hand_no);
        self.trick = Trick::new(0, true);
        self.first_trick = true;
        self.hearts_broken = false;
        self.queen_played = false;
        self.piles = std::array::from_fn(|_| vec![]);
        self.selected = vec![false; 13];
        self.incoming = vec![];
        self.trick_leader = self
            .hands
            .iter()
            .position(|h| h.contains(&Some(Card { suit: crate::solitaire::game::Suit::Clubs, rank: 2 })))
            .unwrap_or(HUMAN);
        self.seen = std::array::from_fn(|s| ai::seen_init(&self.hands[s]));
        self.moon = ai::MoonState { possible: true, candidate: None, candidate_is_human: false };
        self.ai_picks = (1..NUM_PLAYERS).map(|s| ai::choose_pass(&self.player_at(s))).collect();
        self.beat = 0;
        self.clear_ticks = 0;
        self.phase = if self.pass_dir == PassDir::Hold {
            // hold hands skip the pass entirely
            {
                self.trick = Trick::new(self.trick_leader, true);
            }
            Phase::Play
        } else {
            Phase::PassSelect
        };
        self.status = match self.pass_dir {
            PassDir::Hold => "Waiting for the two of clubs...".to_string(),
            _ => format!(
                "Select three cards to pass to {}.",
                self.names[Self::pass_target(HUMAN, self.pass_dir)]
            ),
        };
    }

    /// FUN_01008fc9's dots: three white 2x2 marks beside each opponent's
    /// stack, one on each card their player will pass away, at the measured
    /// offsets (west/east 3 px inside the edge at the card's top + 6; the
    /// north row 2 px below the row near the card's centre).
    pub fn dots(&self) -> Vec<(usize, (i32, i32))> {
        let mut dots = vec![];
        for s in 1..NUM_PLAYERS {
            for c in &self.ai_picks[s - 1] {
                let Some(slot) = self.hands[s].iter().position(|h| *h == Some(*c)) else { continue };
                let (x, y) = match s {
                    1 => (85, 83 + slot as i32 * 15 + 6),
                    2 => (141 + slot as i32 * 15 + 34, 123),
                    _ => (449, 83 + slot as i32 * 15 + 6),
                };
                dots.push((s, (x, y)));
            }
        }
        dots
    }

    fn player_at(&self, seat: usize) -> Player {
        Player { hand: self.hands[seat], pile: self.piles[seat].clone(), score: self.scores[seat], is_human: seat == HUMAN }
    }

    /// The seat this seat passes to (left: (seat + 1) % 4).
    fn pass_target(seat: usize, dir: PassDir) -> usize {
        (seat + dir.target_offset()) % NUM_PLAYERS
    }

    /// The seat the human receives from on this pass.
    fn pass_receiver(seat: usize, dir: PassDir) -> usize {
        (seat + NUM_PLAYERS - dir.target_offset()) % NUM_PLAYERS
    }

    /// FUN_01006591 + FUN_01008f9a: the exchange. Each seat's three cards
    /// leave, and the received cards land in the slots the passed ones
    /// left, in slot order; the received three stay raised until the OK.
    pub fn exchange(&mut self, human_picks: &[usize]) {
        let mut picks: [Vec<Card>; NUM_PLAYERS] = std::array::from_fn(|_| Vec::new());
        for slot in human_picks {
            if let Some(c) = self.hands[HUMAN][*slot] {
                picks[HUMAN].push(c);
            }
        }
        for (s, chosen) in self.ai_picks.iter().enumerate() {
            picks[s + 1] = chosen.clone();
        }
        let mut vacated: [Vec<usize>; NUM_PLAYERS] = std::array::from_fn(|_| vec![]);
        for (s, own) in picks.iter().enumerate() {
            for c in own {
                if let Some(slot) = self.hands[s].iter().position(|h| *h == Some(*c)) {
                    vacated[s].push(slot);
                    self.hands[s][slot] = None;
                }
            }
        }
        for (s, own) in picks.iter().enumerate() {
            let t = Self::pass_target(s, self.pass_dir);
            for (i, c) in own.iter().enumerate() {
                if let Some(&slot) = vacated[t].get(i) {
                    self.hands[t][slot] = Some(*c);
                }
            }
        }
        self.incoming = picks[Self::pass_receiver(HUMAN, self.pass_dir)].clone();
        // the hands sort into their suits once the cards have changed places
        for hand in self.hands.iter_mut() {
            crate::hearts::game::sort_hand(hand);
        }
        for s in 0..NUM_PLAYERS {
            self.seen[s] = ai::seen_init(&self.hands[s]);
        }
        // the two of clubs may have been passed away: whoever holds her
        // now leads the first trick
        self.trick_leader = self
            .hands
            .iter()
            .position(|h| h.contains(&Some(Card { suit: crate::solitaire::game::Suit::Clubs, rank: 2 })))
            .unwrap_or(self.trick_leader);
        self.ever_passed = true;
        self.pass_log.push(self.pass_dir);
        self.phase = Phase::PassAccept;
        self.status = "Press OK to accept cards.".to_string();
    }

    /// FUN_0100681c + FUN_010076e4: a click on the board at (x, y) picks for
    /// the pass or plays a card, through the original's columnar hit test.
    pub fn board_click(&mut self, x: i32, y: i32) {
        // the press arrives in window coordinates; the board lives below the
        // menu bar
        let (x, y) = (x - self.client_origin.0, y - self.client_origin.1);
        if std::env::var("HEARTS_LOG_CLICKS").is_ok() {
            
            eprintln!("board_click at ({x},{y}) -> slot {:?}", self.hand_slot(x, y));
        }
        let Some(slot) = self.hand_slot(x, y) else { return };
        match self.phase {
            Phase::PassSelect => {
                if let Some(flag) = self.selected.get_mut(slot) {
                    *flag = !*flag;
                }
            }
            Phase::Play => {
                if self.trick_leader_next() != HUMAN {
                    return;
                }
                let Some(card) = self.hands[HUMAN][slot] else { return };
                let hand = self.hands[HUMAN].iter().filter_map(|s| *s).collect::<Vec<_>>();
                if Rules::legal(&card, &hand, &self.trick, self.hearts_broken) {
                    self.play_card(HUMAN, card);
                } else if self.first_trick && !(card.suit == crate::solitaire::game::Suit::Clubs && card.rank == 2) {
                    self.status = "You must lead the two of clubs.".to_string();
                } else if card.is_point() && hand.iter().any(|c| !c.is_point()) {
                    self.status = "You cannot play a point card on the first trick.  Select again.".to_string();
                } else if card.suit == crate::solitaire::game::Suit::Hearts && !self.hearts_broken {
                    self.status = "Hearts has not been broken.  Choose another suit.".to_string();
                } else if let Some(led) = self.trick.led_suit() {
                    self.status = format!("You must follow suit.  Play a {}.", suit_name(led));
                }
            }
            _ => {}
        }
    }

    /// The Pass button (measured 105x28 at (215, 255)): picking three cards
    /// exchanges; on the accept screen the OK starts the play.
    pub fn board_button_click(&mut self, x: i32, y: i32) {
        let (x, y) = (x - self.client_origin.0, y - self.client_origin.1);
        if !PASS_BUTTON.contains(x, y) {
            return;
        }
        match &self.phase {
            Phase::PassSelect => {
                let picked: Vec<usize> = (0..13).filter(|&s| self.selected[s]).collect();
                if picked.len() == 3 {
                    self.exchange(&picked);
                }
            }
            Phase::PassAccept => {
                self.begin_play();
            }
            _ => {}
        }
    }

    /// The next seat to play, from the trick's leader and its plays.
    pub fn trick_leader_next(&self) -> usize {
        if self.trick.is_full() {
            return self.trick_winner();
        }
        (self.trick_leader + self.trick.plays.len()) % NUM_PLAYERS
    }

    fn trick_winner(&self) -> usize {
        self.trick.winner().unwrap_or(HUMAN)
    }



    /// FUN_010076e4 + FUN_01003b26: a card leaves its slot onto the trick.
    pub fn play_card(&mut self, seat: usize, card: Card) {
        // FUN_010079cd: the first heart breaks hearts; the queen plays her
        // own sound. The cue rides to the host on the beat (take_cue).
        self.hands[seat].iter_mut().for_each(|h| if *h == Some(card) { *h = None });
        self.trick.plays.push((card, seat));
        self.total_played += 1;
        // FUN_010079cd: the first heart of the hand breaks hearts and plays
        // the resource 401 sound; the queen plays her own (402) every time.
        // The cue rides to the host on the beat (take_cue).
        let broke = !self.hearts_broken && card.suit == crate::solitaire::game::Suit::Hearts;
        if broke {
            self.hearts_broken = true;
        }
        self.cue = if card.value() == 47 {
            Some(crate::hearts::audio::Cue::Queen)
        } else if broke {
            Some(crate::hearts::audio::Cue::Heart)
        } else {
            self.cue
        };
        if card.value() == 47 {
            self.queen_played = true;
        }
        if seat == HUMAN && self.first_trick && self.trick.plays.len() == 1 {
            self.first_led_two_clubs = card.value() == 4;
        }
        if self.trick.is_full() {
            self.phase = Phase::TrickClear;
            self.clear_ticks = 0;
            self.status = format!("{} takes the trick.", self.names[self.trick_winner()]);
        } else {
            self.beat = 0;
            let next = self.trick_leader_next();
            self.status = if next == HUMAN {
                "Select a card to play.".to_string()
            } else {
                format!("Waiting for {} to move...", self.names[next])
            };
        }
    }

    /// The host's beat: the computer players answer one at a time, a taken
    /// trick waits its second, and a finished hand waits for the person.
    pub fn tick(&mut self) {
        match self.phase {
            Phase::Play => {
                // the computer answers on the next beat: the original's
                // posted commands land between cards
                self.beat = self.beat.wrapping_add(1);
                if self.beat >= 1 && self.trick.plays.len() < NUM_PLAYERS {
                    let seat = self.trick_leader_next();
                    if seat != HUMAN {
                        self.computer_play(seat);
                    }
                }
            }
            Phase::TrickClear => {
                self.clear_ticks += 1;
                if self.clear_ticks >= 14 {
                    // FUN_01008a1f's 1000 ms are up: the winner takes the
                    // point cards into their pile (FUN_0100920c)
                    self.collect_trick();
                }
            }
            _ => {}
        }
    }

    /// FUN_01003b26 -> FUN_01003938/01006e58: the computer's card.
    fn computer_play(&mut self, seat: usize) {
        let hand = self.hands[seat];
        let seen = self.seen[seat];
        let trick = self.trick.clone();
        let ctx = ai::build_ctx(seat, &hand, &seen, &trick);
        let card = if ctx.own_lead {
            ai::choose_lead(&ctx, self.hearts_broken, self.queen_played)
        } else {
            ai::choose_follow(&hand, &ctx, &trick, self.hearts_broken, self.queen_played, self.moon)
        };
        self.play_card(seat, card);
    }

    /// FUN_0100920c: the winner takes the trick's point cards; the moon's
    /// candidate is tracked while it is still possible (FUN_010084e4).
    pub fn collect_trick(&mut self) {
        let winner = self.trick_winner();
        let cards: Vec<Card> = self.trick.plays.iter().map(|(c, _)| *c).collect();
        for c in &cards {
            if c.is_point() {
                self.piles[winner].push(*c);
            }
        }
        for s in 0..NUM_PLAYERS {
            ai::seen_clear_played(&mut self.seen[s], &cards);
        }
        let trick_has_points = cards.iter().any(|c| c.is_point());
        if self.moon.possible && trick_has_points {
            match self.moon.candidate {
                None => {
                    self.moon.candidate = Some(winner);
                    self.moon.candidate_is_human = winner == HUMAN;
                }
                Some(same) if same == winner => {}
                Some(_) => self.moon.possible = false,
            }
        }
        let hand_done = self.hands.iter().all(|h| h.iter().all(|s| s.is_none()));
        if hand_done {
            self.score_hand();
            if self.scores.iter().any(|s| *s >= 100) {
                self.ever_over = true;
                // FUN_010051f7: 99 < total ends the game; the lowest wins
                let min = self.scores.iter().copied().min().unwrap_or(0);
                let won = self.scores[HUMAN] == min;
                self.status = if won { "Game Over -- You Win" } else { "Game Over" }.to_string();
                self.phase = Phase::GameOver { won };
            } else {
                self.hand_no += 1;
                self.status = "Score".to_string();
                self.phase = Phase::HandEnd;
            }
        } else {
            self.first_trick = false;
            self.trick_leader = winner;
            self.trick = Trick::new(winner, false);
            self.beat = 0;
            self.status = format!("{} takes the trick.", self.names[winner]);
            self.phase = Phase::Play;
        }
    }

    /// FUN_010092c7: the queen 13, every other point card 1; a full pile of
    /// fourteen shot the moon — the shooter hands back 26 and everyone else
    /// takes 26 (FUN_010084e4).
    pub fn score_hand(&mut self) {
        let pts: [i32; NUM_PLAYERS] =
            std::array::from_fn(|s| self.piles[s].iter().map(|c| c.points()).sum());
        let moon = self.piles.iter().position(|p| p.len() >= 14);
        let add: [i32; NUM_PLAYERS] = match moon {
            Some(m) => std::array::from_fn(|s| if s == m { pts[s] - 26 } else { pts[s] + 26 }),
            None => pts,
        };
        for (s, a) in add.iter().enumerate() {
            self.scores[s] += a;
        }
        // The sheet's rows are the running totals, as a person keeping
        // score on paper writes them (each row the total so far, each
        // previous one crossed out) — FUN_010050a6 keeps the last twelve.
        self.history.push(self.scores);
        if self.history.len() > 12 {
            self.history.remove(0);
        }
    }

    /// The sound cue the last played card earned (the heart or the queen),
    /// taken once by the host, which plays it on the beat.
    pub fn take_cue(&mut self) -> Option<crate::hearts::audio::Cue> {
        self.cue.take()
    }

    /// F2 (the HEARTSACCEL resource): a new game from a fresh seed, totals
    /// kept until the hundred-point end.
    pub fn new_game(&mut self, seed: u32) {
        self.deal(seed);
    }

    /// The host reads these when the Options dialog closes with OK.
    pub fn options_edited(&self) -> (crate::hearts::options::Speed, [String; 3]) {
        (self.pending_speed, self.pending_names.clone())
    }

    /// Whether the Options dialog closed through OK.
    pub fn options_form_accepted(&self) -> bool {
        self.options_accepted
    }

    /// The Options dialog hands its edits over before closing.
    pub fn set_options_edits(&mut self, speed: crate::hearts::options::Speed, names: [String; 3], accepted: bool) {
        self.pending_speed = speed;
        self.pending_names = names;
        self.options_accepted = accepted;
    }

    /// FUN_0100a0a0: after the game's sheet closes, the totals reset and a
    /// fresh game deals at once, seeded from the clock as at any deal.
    pub fn restart_after_game_over(&mut self) {
        self.scores = [0; NUM_PLAYERS];
        self.history = vec![];
        self.hand_no = 0;
        self.deal(crate::hearts::game::time_seed());
    }

    /// The score sheet's OK at a hand's end (not the game's): the next
    /// hand deals at once, totals and history kept — the sheet showed them.
    pub fn continue_after_scores(&mut self, seed: u32) {
        self.deal(seed);
    }

    pub fn begin_play(&mut self) {
        self.incoming = vec![];
        self.phase = Phase::Play;
        self.status = if self.trick_leader == HUMAN && self.first_trick {
            "You must lead the two of clubs.".to_string()
        } else if self.trick_leader == HUMAN {
            "Select a card to play.".to_string()
        } else {
            format!("Waiting for {} to move...", self.names[self.trick_leader_next()])
        };
    }

    /// The hand's slot under (x, y): the original's columnar hit test
    /// (FUN_0100621b) — the strip runs 12 strides wide plus one card, its
    /// top sits 20 pixels above the card row for the raised cards, and the
    /// slot is (x - x0) / 0xf clamped to the last card.
    pub fn hand_slot(&self, x: i32, y: i32) -> Option<usize> {
        let (hx, hy) = HAND_ORIGIN[HUMAN];
        let cards: Vec<usize> = (0..13).filter(|&s| self.hands[HUMAN][s].is_some()).collect();
        let count = cards.len();
        if count == 0 {
            return None;
        }
        if y < hy - 20 || y >= hy + 96 {
            return None;
        }
        if x < hx || x >= hx + (count as i32 - 1) * 15 + 71 {
            return None;
        }
        let column = (((x - hx) / 15) as usize).min(count - 1);
        Some(cards[column])
    }

    /// The menu bar's title rectangles (the native tracker asks for them).
    pub fn title_rect(&self, menu: usize) -> Option<Rect> {
        self.titles.get(menu).copied()
    }

    /// The given menu's entries (the native tracker paints them).
    pub fn menu(&self, index: usize) -> crate::paint::Menu {
        self.menus.menu(index, self.sound_on)
    }

    pub fn show_menu(&mut self, menu: Option<usize>) {
        self.menus.show_menu(menu);
    }

    pub fn back_to_bar(&mut self, menu: usize) {
        self.menus.back_to_bar(menu);
    }

    pub fn reached_by_keyboard(&mut self, keyboard: bool) {
        self.menus.reached_by_keyboard(keyboard);
    }

    /// The native popup has closed (by pick or by Escape): the bar's state
    /// clears, so the function keys work again.
    pub fn menu_closed(&mut self) {
        self.menus.leave();
    }

    /// The board snapshot the painter draws.
    pub fn table(&self) -> Table<'_> {
        Table {
            hands: &self.hands,
            trick: &self.trick,
            piles: &self.piles,
            phase: match &self.phase {
                Phase::Dealing => TablePhase::Dealing,
                Phase::Welcome => TablePhase::Welcome,
                Phase::PassSelect => {
                    TablePhase::PassSelect { selection: &self.selected }
                }
                Phase::PassAccept => TablePhase::PassAccept,
                Phase::Play => TablePhase::Play,
                Phase::TrickClear => TablePhase::Play,
                Phase::HandEnd => TablePhase::HandEnd,
                Phase::GameOver { .. } => TablePhase::HandEnd,
            },
            incoming: &self.incoming,
            names: &self.names,
            dots: &self.dots,
            pass_dir: self.pass_dir,
        }
    }
}

/// The seat a pass receives from: the one whose pass targets `seat`.
pub fn pass_receiver(seat: usize, dir: PassDir) -> usize {
    (seat + NUM_PLAYERS - dir.target_offset()) % NUM_PLAYERS
}

fn suit_name(suit: crate::solitaire::game::Suit) -> &'static str {
    match suit {
        Suit::Clubs => "club",
        Suit::Diamonds => "diamond",
        Suit::Hearts => "heart",
        Suit::Spades => "spade",
    }
}



impl kit::Form for HeartsWindow {
    type Part = Part;

    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (i32, i32) {
        window::outer_size(SIZE)
    }

    fn layout(&mut self, fonts: &Fonts) {
        self.titles = window::menu_bar_layout(fonts, &menu::MENUS);
    }

    fn paint(&self, fb: &mut Framebuffer, theme: &crate::theme::Theme, fonts: &Fonts) {
        let icon = crate::hearts::art::icon(self.era, 16);
        let buttons = self.title_buttons();
        let frame = crate::window::Frame {
            era: self.era,
            title: TITLE,
            icon: Some(&icon),
            active: self.active,
            buttons: &buttons,
        };
        window::paint_frame(fb, theme, fonts, &frame);
        let looks = self.menus.looks();
        window::paint_menu_bar(
            fb, theme, fonts, self.era, &menu::MENUS, &self.titles, &looks, self.show_keys(), self.active,
        );
        // the felt and everything on it, offset by the menu bar's strip:
        // the client (534x411) begins under the menu bar, at the row the
        // real window's felt begins (the 98 SE capture)
        let (ox, oy) = self.client_origin;
        // the client paints itself: felt, table, status line
        let mut client = Framebuffer::new(534, 411, FELT);
        {
            let c = theme.colors;
            let table = self.table();
            table.paint(&mut client, fonts);
            // the status panel (30 rows), as the 98 capture shows: three
            // face rows, the sunken well the text sits in (dark top and
            // left, white bottom and right), four face rows, then the
            // panel's edge — shadow over black, against the frame.
            let rule_y = 381;
            client.fill(crate::fb::Rect { x: 0, y: rule_y, w: 534, h: 30 }, c.face);
            let well = crate::fb::Rect { x: 6, y: rule_y + 3, w: 522, h: 21 };
            client.frame(well, c.shadow, c.highlight);
            fonts.regular.draw(&mut client, 17, rule_y + 7, &self.status, c.text);
            client.fill(crate::fb::Rect { x: 0, y: rule_y + 28, w: 534, h: 1 }, c.shadow);
            client.fill(crate::fb::Rect { x: 0, y: rule_y + 29, w: 534, h: 1 }, c.dark_shadow);
        }
        fb.blit(&client, ox, oy);
    }

    fn hit(&self, x: i32, y: i32) -> Option<Part> {
        if let Some(i) = self.titles.iter().position(|r| r.contains(x, y)) {
            return Some(Part::Menu(i));
        }
        let places = [Part::Minimize, Part::Close, Part::Board];
        places.into_iter().find(|&p| self.rect(p).is_some_and(|r| r.contains(x, y)))
    }

    fn rect(&self, part: Part) -> Option<Rect> {
        Some(match part {
            Part::Icon => Rect::new(window::FRAME + 2, window::FRAME + 1, 16, 16),
            Part::Minimize => game_title_button_rect(TitleButton::Minimize),
            Part::Close => game_title_button_rect(TitleButton::Close),
            Part::Menu(i) => return self.titles.get(i).copied(),
            Part::Board => Rect::new(0, window::MENU_BAR_Y + window::MENU_BAR_H, 534, 381),
            Part::Ask(_) => return None,
        })
    }

    fn enabled(&self, part: Self::Part) -> bool {
        part != Part::Minimize || true // the original's window minimises like any other
    }

    fn focus(&self) -> Self::Part {
        Part::Board
    }

    fn set_focus(&mut self, _part: Self::Part) {}

    fn tab_stops(&self) -> Vec<Self::Part> {
        vec![]
    }

    fn set_pressed(&mut self, part: Option<Self::Part>) {
        self.pressed = part;
    }

    fn show_keys(&mut self) {
        self.keys = true;
    }

    fn enter(&self) -> Self::Part {
        Part::Board
    }

    fn escape(&self) -> Self::Part {
        Part::Board
    }

    fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Self::Part>>> {
        if std::env::var("HEARTS_LOG_KEYS").is_ok() {
            let code = match key {
                Key::Other(v) => format!("vk {v:#x}"),
                k => format!("{k:?}"),
            };
            let _ = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open("hearts-keys.log")
                .and_then(|mut f| std::io::Write::write_all(&mut f, format!("Hearts: key {code} shift {} ctrl {}
", mods.shift, mods.ctrl).as_bytes()));
        }
        if let Some(action) = self.menus.key(key, mods) {
            return Some(self.menu_action(action));
        }
        if mods.shift || mods.ctrl {
            return None;
        }
        match key {
            // F2 (HEARTSACCEL): a new game
            Key::Other(0x71) => {
                self.new_game(crate::hearts::game::time_seed());
                Some(vec![])
            }
            // F7 options, F9 score: program-owned windows
            Key::Other(0x76) => Some(vec![Effect::Activate(Part::Ask(Command::Options))]),
            Key::Other(0x78) => Some(vec![Effect::Activate(Part::Ask(Command::Score))]),
            _ => None,
        }
    }

    fn alt_key(&mut self, key: Key) -> bool {
        self.menus.alt_key(key)
    }

    fn access(&mut self, ch: char) -> Vec<Effect<Self::Part>> {
        if let Some(action) = self.menus.access(ch) {
            self.menu_action(action)
        } else {
            Vec::new()
        }
    }

    fn typed(&mut self, ch: char) -> Vec<Effect<Self::Part>> {
        if let Some(action) = self.menus.typed(ch) {
            self.menu_action(action)
        } else {
            Vec::new()
        }
    }

    fn space(&mut self) -> Vec<Effect<Self::Part>> {
        Vec::new()
    }

    fn press(&mut self, part: Option<Self::Part>, x: i32, y: i32) -> Press<Self::Part> {
        let Some(part) = part else { return Press::Nothing };
        match part {
            Part::Menu(i) => {
                self.menus.press(i);
                Press::Act(part)
            }
            Part::Icon | Part::Minimize | Part::Close => Press::Hold(part),
            Part::Board => {
                self.board_button_click(x, y);
                self.board_click(x, y);
                Press::Act(part)
            }
            Part::Ask(_) => Press::Nothing,
        }
    }

    fn menu_key(&mut self) -> Vec<Effect<Self::Part>> {
        // Alt alone selects the first title; the popup itself is tracked by
        // the host, like the other programs'.
        self.menus.menu_key();
        vec![]
    }

    fn hover(&mut self, x: i32, y: i32) -> bool {
        self.menus.hover(x, y)
    }

    fn pointer_left(&mut self) -> bool {
        self.menus.pointer_left()
    }

    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

/// The game's own title bar buttons, as the 98 SE capture measures them:
/// 16x14 on the caption's fifth row, Close's right edge two pixels from
/// the window's right, one pixel between the buttons (the fixed-window
/// metrics; the kit's own are its dialogs').
fn game_title_button_rect(button: TitleButton) -> Rect {
    let x = match button {
        TitleButton::Close => 534 - 17,
        TitleButton::Maximize | TitleButton::Help => 534 - 34,
        TitleButton::Minimize => 534 - 51,
    };
    Rect::new(x, 5, window::TITLE_BUTTON.0, window::TITLE_BUTTON.1)
}

impl HeartsWindow {
    fn title_buttons(&self) -> [crate::window::ButtonLook; 3] {
        let look = |button, part: Part, enabled| crate::window::ButtonLook {
            button,
            rect: game_title_button_rect(button),
            pressed: self.pressed == Some(part),
            enabled,
        };
        [
            look(TitleButton::Minimize, Part::Minimize, true),
            // The window does not resize: its maximize is grayed, as the
            // original's is.
            look(TitleButton::Maximize, Part::Close, false),
            look(TitleButton::Close, Part::Close, true),
        ]
    }

    fn show_keys(&self) -> bool {
        !self.keys
    }

    fn menu_action(&mut self, action: MenuAction) -> Vec<Effect<Part>> {
        match action {
            MenuAction::Handled => vec![],
            MenuAction::Open(menu) => {
                self.menus.show_menu(Some(menu));
                vec![]
            }
            MenuAction::SystemMenu => vec![Effect::Activate(Part::Icon)],
            MenuAction::Run(command) => {
                match command {
                    // the networked game's F2 item: a new game from a fresh
                    // seed, as the F2 key deals
                    Command::NewGame => {
                        self.new_game(crate::hearts::game::time_seed());
                        vec![]
                    }
                    Command::Options | Command::Score | Command::HelpTopics | Command::Quote
                    | Command::About => {
                        vec![Effect::Activate(Part::Ask(command))]
                    }
                    Command::Sound => {
                        self.sound_on = !self.sound_on;
                        vec![]
                    }
                    Command::Exit => vec![Effect::Close],
                }
            }
        }
    }
}

/// F8 toggles the sound through the menu; F2 deals through the accelerator.
pub const CARD_W: i32 = 71;



#[cfg(test)]
mod preview {
    use super::*;
    use crate::text::stored;

    fn render(window: &HeartsWindow, path: &str) {
        let size = kit::Form::size(window);
        let mut fb = Framebuffer::new(size.0, size.1, FELT);
        let era = window.era;
        let theme = crate::theme::theme(era);
        let regular = stored("MS Sans Serif", 11, false).unwrap();
        let bold = stored("MS Sans Serif", 11, true).unwrap();
        let fonts = Fonts { regular: &regular, bold: &bold };
        kit::Form::paint(window, &mut fb, theme, &fonts);
        let mut ppm = "P6\n534 411\n255\n".to_string().into_bytes();
        for y in 0..411i32 {
            for x in 0..534i32 {
                let p = fb.get(x, y);
                ppm.push((p >> 16) as u8);
                ppm.push((p >> 8) as u8);
                ppm.push(p as u8);
            }
        }
        std::fs::write(path, ppm).unwrap();
    }

    fn names() -> [String; 4] {
        ["Matt".into(), "Pauline".into(), "Michele".into(), "Ben".into()]
    }

    #[test]
    #[ignore]
    fn paint_the_states() {
        // 1. the pass prompt: the dealt hands, dots beside the stacks
        let mut w = HeartsWindow::new(9, names());
        w.welcome_ok("Matt".into());
        {
            let regular = stored("MS Sans Serif", 11, false).unwrap();
            let bold = stored("MS Sans Serif", 11, true).unwrap();
            kit::Form::layout(&mut w, &Fonts { regular: &regular, bold: &bold });
        }
        render(&w, "/tmp/opencode/port-pass-select.ppm");
        // 2. three picked: they rise and the button turns usable
        let picks: Vec<usize> = (0..3).collect();
        for &slot in &picks {
            w.board_click(HAND_ORIGIN[HUMAN].0 + slot as i32 * 15 + 5, HAND_ORIGIN[HUMAN].1 + 40);
        }
        render(&w, "/tmp/opencode/port-pass-picked.ppm");
        // 3. passed: the incoming three rise until the OK
        w.board_button_click(267, 269);
        render(&w, "/tmp/opencode/port-accept.ppm");
        // 4. play: the two of clubs led, two answers on the board
        w.board_button_click(267, 269);
        if let Some(slot) = w.hands[HUMAN].iter().position(|h| *h == Some(crate::hearts::game::from_value(4))) {
            let x = HAND_ORIGIN[HUMAN].0 + slot as i32 * 15 + 5;
            w.board_click(x, HAND_ORIGIN[HUMAN].1 + 40);
        }
        // the two answers come from the computer players; the person leads
        // the two of clubs when they hold her
        for _ in 0..40 {
            if w.trick.plays.len() >= 3 || !matches!(w.phase, Phase::Play) {
                break;
            }
            if w.trick_leader_next() == HUMAN
                && let Some(slot) = w.hands[HUMAN]
                    .iter()
                    .position(|h| *h == Some(crate::hearts::game::from_value(4)))
            {
                w.board_click(HAND_ORIGIN[HUMAN].0 + slot as i32 * 15 + 5, HAND_ORIGIN[HUMAN].1 + 40);
            }
            w.tick();
        }
        render(&w, "/tmp/opencode/port-play.ppm");
    }
}
