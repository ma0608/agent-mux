use crate::drivers::truncate_chars;

/// Terminal replies (colors, cursor position, device attributes) share the same
/// input stream as the user's keystrokes. Only commit text on an actual submit.
#[derive(Default)]
pub(super) struct PromptDraft {
    line: String,
    escape: String,
    pasting: bool,
}

impl PromptDraft {
    pub fn feed(&mut self, text: &str) -> Option<String> {
        for ch in text.chars() {
            // Escape from a picker can be immediately followed by xterm's
            // focus-out report. Restart the sequence instead of leaking "[O".
            if self.escape == "\x1b" && ch == '\x1b' {
                continue;
            }
            let key = if !self.escape.is_empty() {
                self.escape.push(ch);
                match self.escape.as_bytes()[1] {
                    b']' | b'P' | b'_' | b'^' => {
                        if ch == '\x07'
                            || self.escape.ends_with("\x1b\\")
                            || self.escape.len() >= 1024
                        {
                            self.escape.clear();
                        }
                        continue;
                    }
                    b'[' | b'O' if self.escape.len() == 2 => continue,
                    b'[' if !('@'..='~').contains(&ch) && self.escape.len() < 64 => continue,
                    _ => {}
                }
                let key = match &self.escape[1..] {
                    "[200~" => {
                        self.pasting = true;
                        None
                    }
                    "[201~" => {
                        self.pasting = false;
                        None
                    }
                    "OM" => Some('\r'),
                    seq if seq.chars().count() == 1 && !ch.is_ascii_control() => Some(ch),
                    seq if seq.starts_with('[') && seq.ends_with('u') => {
                        let mut fields = seq[1..seq.len() - 1].split(';');
                        let code = fields
                            .next()
                            .and_then(|s| s.split(':').next()?.parse::<u32>().ok());
                        let mods = fields.next().unwrap_or("1");
                        if mods.ends_with(":3") {
                            None
                        } else {
                            match (code, mods.split(':').next()) {
                                (Some(99 | 117), Some("5")) => Some('\x15'),
                                (Some(code), Some("1")) => char::from_u32(code),
                                _ => None,
                            }
                        }
                    }
                    _ => None,
                };
                self.escape.clear();
                let Some(key) = key else { continue };
                key
            } else if ch == '\x1b' {
                self.escape.push(ch);
                continue;
            } else {
                ch
            };
            match key {
                '\r' | '\n' if !self.pasting => {
                    let title = prompt_title(&self.line);
                    self.line.clear();
                    if title.is_some() {
                        return title;
                    }
                }
                '\x7f' | '\x08' => {
                    self.line.pop();
                }
                '\x03' | '\x15' => self.line.clear(),
                '\r' | '\n' if self.line.len() < 512 => self.line.push('\n'),
                c if self.line.len() < 512 && !c.is_control() => self.line.push(c),
                _ => {}
            }
        }
        None
    }
}

pub(super) fn prompt_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|s| !s.is_empty())?;
    if line.starts_with('/')
        || !line.chars().any(char::is_alphabetic)
        || matches!(
            line.to_ascii_lowercase().as_str(),
            "y" | "n"
                | "yes"
                | "no"
                | "ok"
                | "exit"
                | "quit"
                | "clear"
                | "cls"
                | "prompt submitted"
        )
    {
        return None;
    }
    let task = ["请帮我", "麻烦帮我", "帮我", "请你", "帮忙"]
        .iter()
        .find_map(|prefix| line.strip_prefix(prefix))
        .map(str::trim_start)
        .filter(|s| s.chars().any(char::is_alphabetic))
        .unwrap_or(line);
    Some(truncate_chars(
        task.trim_end_matches(['。', '？', '！', '?', '!']),
        42,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_title_ignores_terminal_replies_commands_and_cancelled_input() {
        let mut focused = PromptDraft::default();
        assert_eq!(focused.feed("\x1b\x1b[O\x1b[I\x1b"), None);
        assert_eq!(
            focused.feed("请帮我修复终端渲染\r").as_deref(),
            Some("修复终端渲染")
        );
        let mut p = PromptDraft::default();
        assert_eq!(
            p.feed("\x1b]11;rgb:0000/aaaa/eeee\x1b\\\x1b[?1;2c\x1b[I\r/resume\r1\r"),
            None
        );
        assert_eq!(p.feed("不要保存\x15请帮我修复登错\x7f录\x1b[13;1:"), None);
        assert_eq!(p.feed("1u"), Some("修复登录".into()));
        assert_eq!(p.feed("\x1b[200~优化终端\r第二行\x1b[201~"), None);
        assert_eq!(p.feed("\x1bOM"), Some("优化终端".into()));
    }
}
