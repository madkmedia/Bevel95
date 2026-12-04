//! The Help book supplied by Hearts: four topics, matching the Windows 98
//! reference machine's table of contents (the person's captures give the
//! topics, their order and what each page covers). The text is written
//! for this implementation, as Minesweeper's Help is — the information is
//! the game's own rules, not the original's words. The viewer and styles
//! come from `core::help`. PROVISIONAL: the Win95 era used the WinHelp
//! book (mshearts.hlp with its .cnt); this catalog serves every era the
//! HTML Help way until that is split out.

use crate::help::{Catalog, Entry, EntryIcon, Style, Topic};
use crate::theme::Era;
use Style::{Bullet, Note, Related, Step, Title};

fn page(label: &str, topic: usize) -> Entry {
    Entry { label: label.into(), depth: 0, topic: Some(topic), icon: EntryIcon::Page }
}

pub fn catalog(_era: Era) -> Catalog {
    let topics = vec![
        Topic::from_paragraphs(
            "The object of Hearts",
            &[
                (Title, "The object of Hearts"),
                (
                    Bullet,
                    "Hearts is a card game for four players. The winner is the one with the lowest score when the game ends.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Playing Hearts",
            &[
                (Title, "How a hand is played"),
                (
                    Step(1),
                    "Thirteen cards go to each player. On most hands you pass three of yours to the player on your left; every fourth hand has no pass.",
                ),
                (
                    Step(2),
                    "Click the three cards to pass, and press the button on the table. The cards that come back are raised; press the button again to take them.",
                ),
                (Step(3), "Whoever holds the two of clubs leads it."),
                (
                    Step(4),
                    "Play moves clockwise. Follow suit when you can; otherwise any card goes, except that no heart and not the queen of spades may land on the first trick.",
                ),
                (
                    Step(5),
                    "The highest card of the suit that was led takes the trick, and its taker leads the next one.",
                ),
                (
                    Note,
                    "Hearts are broken when a heart is discarded on an earlier trick; until then no hand may lead with one.",
                ),
                (Related(vec![0, 2, 3]), "Related Topics"),
            ],
        ),
        Topic::from_paragraphs(
            "Scoring Hearts",
            &[
                (Title, "How Hearts is scored"),
                (
                    Bullet,
                    "Each heart in your pile is one point against you; the queen of spades is 13. Hands are scored until someone reaches 100 or more.",
                ),
                (
                    Bullet,
                    "Take all the hearts and the queen of spades in one hand — Shooting the Moon — and you score nothing while every other player takes 26.",
                ),
            ],
        ),
        Topic::from_paragraphs(
            "Strategies and tips",
            &[
                (Title, "Strategies and tips"),
                (
                    Bullet,
                    "Tricks with hearts or the queen of spades cost you; take them only to shoot the moon, or to stop somebody else from shooting it.",
                ),
                (Bullet, "On passing hands, get rid of your highest cards — aces and face cards — first."),
                (
                    Bullet,
                    "Play your high cards early, while every suit still has cards: later, rivals throw low hearts on your winners instead. A trick without points is free.",
                ),
                (
                    Bullet,
                    "Watch what has been played — above all whether the queen of spades has fallen and whether hearts have been broken.",
                ),
                (Related(vec![1, 2]), "Related Topics"),
            ],
        ),
    ];
    Catalog {
        title: "Hearts Help".into(),
        home: 0,
        contents: vec![
            page("The object of Hearts", 0),
            page("Playing Hearts", 1),
            page("Scoring Hearts", 2),
            page("Strategies and tips", 3),
        ],
        topics,
        index: vec![],
    }
}
