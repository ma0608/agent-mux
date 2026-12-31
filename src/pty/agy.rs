// Agy emits PreToolUse before asking permission. Its hooks don't report the
// dialog itself. Inspect the live grid, never scrollback or the replay buffer.
pub(super) struct ApprovalScreen {
    terminal: vt100::Parser,
    dirty: bool,
    menu: Option<Menu>,
}

#[derive(Clone, Copy)]
struct Menu {
    question: &'static str,
    choices: u8,
    hotkeys: bool,
}

impl ApprovalScreen {
    pub fn new(rows: u16, cols: u16) -> Self {
        Self {
            terminal: vt100::Parser::new(rows, cols, 0),
            dirty: false,
            menu: None,
        }
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        self.terminal.screen_mut().set_size(rows, cols);
        self.dirty = true;
    }

    pub fn process(&mut self, chunk: &[u8]) {
        self.terminal.process(chunk);
        self.dirty = true;
    }

    fn menu(&mut self) -> Option<Menu> {
        if self.dirty {
            self.menu = detect(&self.terminal.screen().contents());
            self.dirty = false;
        }
        self.menu
    }

    pub fn prompt(&mut self) -> Option<&'static str> {
        self.menu().map(|menu| menu.question)
    }

    // A hook or keystroke can arrive before the next lifecycle poll. Forget
    // answered cells even if the CLI hasn't repainted them yet. Preserve the
    // cursor position for subsequent relative updates.
    pub fn dismiss(&mut self) {
        if self.prompt().is_some() {
            self.terminal.process(b"\x1b[2J");
            self.menu = None;
        }
    }

    pub fn answer(&mut self, bytes: &[u8]) -> bool {
        let answered = match bytes {
            b"\r" | b"\n" | b"\r\n" | b"\x1bOM" | b"\x03" | b"\x1b" => self.menu().is_some(),
            [digit @ b'1'..=b'9'] => self.menu().is_some_and(|menu| *digit - b'0' <= menu.choices),
            b"y" | b"n" | b"a" | b"Y" | b"N" | b"A" => self.menu().is_some_and(|menu| menu.hotkeys),
            _ => false,
        };
        if answered {
            self.dismiss();
        }
        answered
    }
}

const QUESTIONS: &[&str] = &[
    "Run this command?",
    "Run command?",
    "Allow creation of this file?",
    "Accept this file edit?",
    "Allow access to this file?",
    "Allow access to this URL?",
    "Allow calling this tool?",
    "Grant requested permission?",
    "Allow administrator elevation?",
    "Do you trust the contents of this project?",
    "Trust this folder?",
];

fn detect(text: &str) -> Option<Menu> {
    let mut lines = text.lines().rev().map(str::trim).filter(|s| !s.is_empty());
    // ConPTY can redraw a menu in place while the previous, taller frame's
    // bottom rows remain visible. Only consider a footer near the screen edge.
    let footer = lines.by_ref().take(6).find(|line| {
        (line.starts_with("[y] Yes") && line.contains("[n] No"))
            || (line.starts_with("↑/↓") && line.contains("Navigate"))
    })?;
    let hotkeys = footer.starts_with("[y] Yes");

    let mut selected = false;
    let mut yes = false;
    let mut no = false;
    let mut choices = 0;
    for line in lines.take(20) {
        let question = line.strip_prefix("? ").unwrap_or(line);
        if let Some(&question) = QUESTIONS.iter().find(|&&q| q == question) {
            return (hotkeys || (selected && yes && no)).then_some(Menu {
                question,
                choices,
                hotkeys,
            });
        }
        let label = line.trim_start_matches(['>', '❯']).trim_start();
        let label = match label.as_bytes() {
            [digit @ b'1'..=b'9', b'.', b' ', ..] => {
                choices = choices.max(*digit - b'0');
                &label[3..]
            }
            _ => label,
        };
        if label.starts_with("Yes,") || label.starts_with("No,") {
            selected |= line.starts_with(['>', '❯']);
            yes |= label.starts_with("Yes,");
            no |= label.starts_with("No,");
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMAND: &str = "Run this command?\r\n\x1b[32m❯ 1. Yes, run command\x1b[0m\r\n  2. No, cancel\r\n  ↑/↓ Navigate · tab Amend · ctrl+g edit/expand command\r\nesc to cancel     Gemini 4";

    #[test]
    fn split_redraw_and_response_without_enter() {
        let mut screen = ApprovalScreen::new(20, 80);
        for byte in COMMAND.as_bytes() {
            screen.process(&[*byte]);
        }
        assert_eq!(screen.prompt(), Some("Run this command?"));
        for key in [b"\x1b[A".as_slice(), b"y", b"3", b"\x1b[1;1R"] {
            assert!(!screen.answer(key));
        }
        assert!(screen.answer(b"2"));
        screen.process(b"\x1b[?25h");
        assert_eq!(screen.prompt(), None);
    }

    #[test]
    fn no_replay_after_hook_erase_or_ordinary_output() {
        let mut screen = ApprovalScreen::new(20, 80);
        screen.process(COMMAND.as_bytes());
        screen.dismiss();
        screen.process(b"\r\nRun this command?\r\n> 1. Yes, run command\r\n  2. No, cancel");
        assert_eq!(screen.prompt(), None);
        screen.process(b"\x1b[H");
        screen.process(COMMAND.as_bytes());
        assert!(screen.prompt().is_some());
        screen.process(b"\x1b[2J\x1b[H\x1b]0;Run this command?\x07Done");
        assert_eq!(screen.prompt(), None);
    }

    #[test]
    fn trust_file_and_legacy_menus() {
        for (text, reply) in [
            ("Do you trust the contents of this project?\r\n> Yes, I trust this folder\r\n  No, exit\r\n↑/↓ Navigate · enter Confirm", "\r"),
            ("Allow creation of this file?\r\n  1. Yes, allow creation\r\n> 2. No, deny creation\r\n↑/↓ Navigate · f full diff", "1"),
            ("? Run this command?\r\n  Get-Date\r\n  [y] Yes  [n] No  [e] Edit command", "n"),
        ] {
            let mut screen = ApprovalScreen::new(20, 80);
            screen.process(text.as_bytes());
            assert!(screen.answer(reply.as_bytes()));
            assert_eq!(screen.prompt(), None);
        }
    }
}
