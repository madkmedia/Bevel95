//! The state file, hearts.txt in the program's profile folder: the
//! fields the original kept in the registry under
//! `Software\Microsoft\Windows\CurrentVersion\Applets\Hearts` — the
//! person's name, the three computer players' names and the speed. The
//! sound toggle is per-session in the original (the registry holds no
//! value for it), so it is not persisted here either.

use crate::hearts::options::Speed;

pub struct State {
    pub name: String,
    pub names: [String; 3],
    pub speed: Speed,
}

impl State {
    /// The names the original's registry holds as its defaults.
    pub fn defaults() -> State {
        State {
            name: String::new(),
            names: ["Pauline".into(), "Michele".into(), "Ben".into()],
            speed: Speed::Normal,
        }
    }

    /// The file's `key = value` lines, as the other programs' state files
    /// write them (the keys are the original registry's value names).
    pub fn to_text(&self) -> String {
        let speed = |s: Speed| match s {
            Speed::Slow => "Slow",
            Speed::Normal => "Normal",
            Speed::Fast => "Fast",
        };
        let mut out = String::from("# Hearts settings.\r\n");
        let mut line = |key: &str, value: &str| out.push_str(&format!("{key} = {value}\r\n"));
        line("name", &self.name);
        line("p1name", &self.names[0]);
        line("p2name", &self.names[1]);
        line("p3name", &self.names[2]);
        line("speed", speed(self.speed));
        out
    }

    /// Reads the lines the file carries, defaults standing where a line
    /// or a value is missing.
    pub fn parse(text: &str) -> State {
        let mut state = State::defaults();
        for row in text.lines() {
            let Some((key, value)) = row.split_once(" = ") else { continue };
            match key {
                "name" => state.name = value.to_string(),
                "p1name" => state.names[0] = value.to_string(),
                "p2name" => state.names[1] = value.to_string(),
                "p3name" => state.names[2] = value.to_string(),
                "speed" => {
                    state.speed = match value {
                        "Slow" => Speed::Slow,
                        "Fast" => Speed::Fast,
                        _ => Speed::Normal,
                    };
                }
                _ => {}
            }
        }
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_the_registry_fields() {
        let state = State { name: "Matt".into(), names: ["A".into(), "B".into(), "C".into()], speed: Speed::Fast };
        let text = state.to_text();
        assert!(text.contains("# Hearts settings.\r\n"));
        assert!(text.contains("name = Matt\r\n"));
        let read = State::parse(&text);
        assert_eq!(read.name, "Matt");
        assert_eq!(read.names, ["A", "B", "C"]);
        assert_eq!(read.speed, Speed::Fast);
    }

    #[test]
    fn defaults_stand_where_lines_are_missing() {
        let read = State::parse("name = You\r\njunk line\r\n");
        assert_eq!(read.name, "You");
        assert_eq!(read.names, State::defaults().names);
        assert_eq!(read.speed, Speed::Normal);
    }
}
