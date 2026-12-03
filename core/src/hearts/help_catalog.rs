//! The Help book supplied by Hearts: four topics, as the Windows 98 SE
//! reference machine's Hearts Help shows (the person's captures are the
//! source; the text is the original's own). The viewer and styles come
//! from `core::help`. PROVISIONAL: the Win95 era used the WinHelp book
//! (mshearts.hlp with its .cnt); this catalog serves every era the HTML
//! Help way until that is split out.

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
                (Bullet, "The object of Hearts is to have the lowest score at the end of the game."),
            ],
        ),
        Topic::from_paragraphs(
            "Playing Hearts",
            &[
                (Title, "To play Hearts"),
                (Step(1), "To connect to a game that is already being played over a network, click I want to connect to another game."),
                (Step(2), "To start a new game over a network, click I want to be dealer, and then wait for other players to join the game."),
                (Step(3), "To play by yourself against your computer, click I want to be dealer, and then press F2."),
                (Step(4), "Choose three cards to pass to an opponent (except for every fourth hand, when no cards are passed). To select a card to pass, click it. To cancel the selection of a card, click it again."),
                (Step(5), "The player who has the two of clubs starts the play by leading with it."),
                (Step(6), "Each player, moving clockwise, clicks a card to play. You must play a card in the same suit. If you do not have one, you can play any card, except that you cannot play a heart or the queen of spades on the first trick."),
                (Note, "The person who plays the highest card of the same suit as the first card played takes the trick. That player starts the next trick by clicking a card to lead. You cannot lead with a heart until a heart has been played on a previous trick."),
                (Related(vec![0, 2, 3]), "Related Topics"),
            ],
        ),
        Topic::from_paragraphs(
            "Scoring Hearts",
            &[
                (Title, "To score Hearts"),
                (Bullet, "At the end of each hand, you get one point for each heart in your hand and 13 points for the queen of spades. The game continues until one player gets 100 points or more, or until the dealer quits the game."),
                (Bullet, "If you win all the hearts and the queen of spades in one hand (called Shooting the Moon), then you get zero points and each other player is penalized 26 points."),
            ],
        ),
        Topic::from_paragraphs(
            "Strategies and tips",
            &[
                (Title, "Strategies and tips"),
                (Bullet, "Avoid taking a trick containing hearts or the queen of spades. The only time you will want to take such tricks is when you are trying to Shoot the Moon or trying to prevent someone else from successfully Shooting the Moon."),
                (Bullet, "On hands that begin by passing cards to an opponent, pass cards with high values, such as aces or face cards."),
                (Bullet, "Play your highest cards early in the game, while your opponents are likely to have some cards in each suit and will have to play those cards instead of hearts. Tricks that do not contain any hearts or the queen of spades do not add to your score."),
                (Bullet, "Keep track of which cards have been played, particularly whether the queen of spades has been played and whether hearts have been broken (that is, whether a heart has been discarded on an earlier trick)."),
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
