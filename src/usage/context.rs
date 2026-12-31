use super::{ClaudeMsg, CodexAcc};
use serde::Serialize;
use serde_json::Value;
use std::collections::{VecDeque, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};

pub(super) const MAX_POINTS: usize = 96;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ContextPoint {
    pub(crate) seq: u64,
    pub(crate) model: String,
    pub(crate) input: u64,
    pub(crate) cached: u64,
    pub(crate) written: u64,
    pub(crate) output: u64,
    pub(crate) limit: Option<u64>,
    pub(crate) compacted: bool,
    pub(crate) parts: ContextParts,
}

impl ContextPoint {
    // Omp, Claude and Agy report uncached input. Codex already includes both caches.
    pub(super) fn new(input: u64, cached: u64, written: u64, output: u64) -> Self {
        Self {
            input: input.saturating_add(cached).saturating_add(written),
            cached,
            written,
            output,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ContextParts {
    pub(crate) user: u64,
    pub(crate) assistant: u64,
    pub(crate) tools: u64,
    pub(crate) injected: u64,
    pub(crate) system: u64,
}

// Approximate visible text only. Do not stringify arbitrary message objects:
// they can include images, reasoning, signatures, and duplicate provider data.
fn tokens(value: &Value) -> u64 {
    match value {
        Value::String(s) => (s.len() as u64).div_ceil(4),
        Value::Array(blocks) => blocks.iter().map(tokens).sum(),
        Value::Object(_) => match value["type"].as_str() {
            Some("tool_result") => tokens(&value["content"]),
            Some("tool_use" | "toolCall") => tokens(&value["name"]),
            Some("text" | "input_text" | "output_text") | None => tokens(&value["text"]),
            _ => 0,
        },
        _ => 0,
    }
}

impl ContextParts {
    fn message(&mut self, msg: &Value, injected: bool) {
        let content = &msg["content"];
        match msg["role"].as_str() {
            Some("toolResult" | "tool") => self.tools += tokens(content),
            Some("system") => self.system += tokens(content),
            Some("developer" | "custom" | "branchSummary" | "compactionSummary") => {
                self.injected += tokens(content);
            }
            Some("user") => {
                let bucket = if injected { &mut self.injected } else { &mut self.user };
                if let Some(blocks) = content.as_array() {
                    for block in blocks {
                        if block["type"] == "tool_result" {
                            self.tools += tokens(block);
                        } else {
                            *bucket += tokens(block);
                        }
                    }
                } else {
                    *bucket += tokens(content);
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
pub(super) struct Timeline {
    pub(super) points: VecDeque<ContextPoint>,
    parts: ContextParts,
    compacted: bool,
    // Codex logs the response before its token_count, unlike Omp and Claude.
    pending_assistant: u64,
    // Omp compaction can retain a suffix beginning at firstKeptEntryId.
    checkpoints: VecDeque<(String, ContextParts)>,
    // Claude may repeat a completed block while emitting other blocks for the same ID.
    claude_blocks: VecDeque<u64>,
}

impl Timeline {
    pub(super) fn push(&mut self, mut point: ContextPoint) -> u64 {
        point.seq = self.points.back().map_or(1, |p| p.seq + 1);
        point.parts = self.parts;
        point.compacted = std::mem::take(&mut self.compacted);
        if self.points.len() == MAX_POINTS {
            self.points.pop_front();
        }
        let seq = point.seq;
        self.points.push_back(point);
        seq
    }

    fn compact(&mut self) {
        self.compacted = true;
        self.pending_assistant = 0;
        self.parts = ContextParts::default();
    }

    pub(super) fn assistant(&mut self, msg: &Value) {
        self.parts.assistant += tokens(&msg["content"]);
    }

    pub(super) fn omp_content(&mut self, row: &Value) {
        match row["type"].as_str() {
            Some("message" | "custom_message") => {
                if let Some(id) = row["id"].as_str() {
                    if self.checkpoints.len() == MAX_POINTS {
                        self.checkpoints.pop_front();
                    }
                    self.checkpoints.push_back((id.to_owned(), self.parts));
                }
                if row["type"] == "custom_message" {
                    self.parts.injected += tokens(&row["content"]);
                } else {
                    self.parts.message(&row["message"], false);
                }
            }
            Some("compaction") => {
                let before = self.parts;
                self.compact();
                if let Some(id) = row["firstKeptEntryId"].as_str()
                    && let Some((_, prefix)) = self.checkpoints.iter().find(|(key, _)| key == id)
                {
                    self.parts = ContextParts {
                        user: before.user - prefix.user,
                        assistant: before.assistant - prefix.assistant,
                        tools: before.tools - prefix.tools,
                        injected: before.injected - prefix.injected,
                        system: before.system - prefix.system,
                    };
                }
                self.checkpoints.clear();
                self.parts.injected += tokens(&row["summary"]);
            }
            Some("branch_summary") => self.parts.injected += tokens(&row["summary"]),
            _ => {}
        }
    }

    pub(super) fn claude_content(&mut self, row: &Value) {
        match row["type"].as_str() {
            Some("system") if row["subtype"] == "compact_boundary" => self.compact(),
            Some("system") => self.parts.system += tokens(&row["content"]),
            Some("assistant") => {
                let msg = &row["message"];
                let Some(id) = msg["id"].as_str().filter(|s| !s.is_empty()) else {
                    return self.assistant(msg);
                };
                let content = &msg["content"];
                let blocks = content.as_array().map_or(std::slice::from_ref(content), Vec::as_slice);
                for block in blocks {
                    let count = tokens(block);
                    if count == 0 {
                        continue;
                    }
                    let mut hash = DefaultHasher::new();
                    id.hash(&mut hash);
                    block.as_str().or_else(|| block["text"].as_str()).hash(&mut hash);
                    block["id"].as_str().hash(&mut hash);
                    let key = hash.finish();
                    if !self.claude_blocks.contains(&key) {
                        if self.claude_blocks.len() == MAX_POINTS {
                            self.claude_blocks.pop_front();
                        }
                        self.claude_blocks.push_back(key);
                        self.parts.assistant += count;
                    }
                }
            }
            Some("user") => self.parts.message(
                &row["message"],
                row["isMeta"] == true || row["isCompactSummary"] == true,
            ),
            _ => {}
        }
    }

    pub(super) fn claude_request(
        &mut self,
        entry: &mut ClaudeMsg,
        model: Option<&str>,
        msg: &Value,
        usage: &Value,
    ) {
        let mut point = ContextPoint::new(entry.input, entry.cache_read, entry.cache_write, entry.output);
        point.limit = native_limit(msg, usage);
        if entry.seq == 0 {
            point.model = model.unwrap_or_default().to_owned();
            entry.seq = self.push(point);
        } else if let Some(first) = self.points.front()
            && let Some(index) = entry.seq.checked_sub(first.seq)
            && let Some(prev) = self.points.get_mut(index as usize)
        {
            // Update the original request in place, without consuming a later
            // compaction or including this request's response in its own prompt.
            prev.input = point.input;
            prev.cached = point.cached;
            prev.written = point.written;
            prev.output = point.output;
            prev.limit = point.limit.or(prev.limit);
        }
    }

    fn codex_item(&mut self, item: &Value) {
        // Some rollouts flush token_count before the final response block.
        // A new input makes any outstanding response part of the next prompt.
        if item["role"] == "user"
            || matches!(item["type"].as_str(), Some("function_call_output" | "custom_tool_call_output"))
        {
            self.parts.assistant += std::mem::take(&mut self.pending_assistant);
        }
        match item["type"].as_str() {
            Some("message") if item["role"] == "assistant" => {
                self.pending_assistant += tokens(&item["content"]);
            }
            Some("message") => self.parts.message(item, false),
            Some("function_call" | "custom_tool_call") => {
                self.pending_assistant += tokens(&item["arguments"]) + tokens(&item["input"]);
            }
            Some("function_call_output" | "custom_tool_call_output") => {
                self.parts.tools += tokens(&item["output"]);
            }
            _ => {}
        }
    }

    pub(super) fn codex(
        &mut self,
        row: &Value,
        acc: &CodexAcc,
        previous: Option<(u64, u64, u64, u64)>,
    ) {
        let payload = &row["payload"];
        match row["type"].as_str() {
            Some("response_item") => self.codex_item(payload),
            Some("compacted") => {
                self.compact();
                if let Some(items) = payload["replacement_history"].as_array() {
                    for item in items {
                        self.codex_item(item);
                    }
                    self.parts.assistant += std::mem::take(&mut self.pending_assistant);
                } else {
                    self.parts.injected += tokens(&payload["message"]);
                }
            }
            Some("event_msg") if payload["type"] == "context_compacted" && !self.compacted => {
                self.compact();
            }
            Some("event_msg") if previous != acc.prev_snapshot => {
                let info = &payload["info"];
                let last = &info["last_token_usage"];
                let Some(now) = acc.prev_snapshot else { return };
                // Without a native last request, the first cumulative snapshot
                // (especially on resume) is only a baseline, never a prompt size.
                let prev = previous.filter(|p| p.0 <= now.0 && p.3 <= now.3);
                if !last.is_object() && prev.is_none() {
                    self.parts.assistant += std::mem::take(&mut self.pending_assistant);
                    self.compacted = false;
                    return;
                }
                let prev = prev.unwrap_or_default();
                let delta = |key: &str, current: u64, old| {
                    if last.is_object() {
                        super::u64_field(last, key)
                    } else {
                        current.saturating_sub(old)
                    }
                };
                let point = ContextPoint {
                    model: acc.model.clone().unwrap_or_default(),
                    input: delta("input_tokens", now.0, prev.0),
                    cached: delta("cached_input_tokens", now.1, prev.1),
                    written: delta("cache_write_input_tokens", now.2, prev.2),
                    output: delta("output_tokens", now.3, prev.3),
                    limit: info["model_context_window"].as_u64().filter(|v| *v > 0),
                    ..ContextPoint::default()
                };
                if point.input != 0 || point.output != 0 {
                    self.push(point);
                    self.parts.assistant += std::mem::take(&mut self.pending_assistant);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn native_limit(msg: &Value, usage: &Value) -> Option<u64> {
    [msg, usage].into_iter().find_map(|v| {
        v["contextWindow"]
            .as_u64()
            .or_else(|| v["context_window"].as_u64())
            .filter(|n| *n != 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Accumulator, AgentKind};

    #[test]
    fn compaction_retains_only_the_kept_suffix_and_summary() {
        let mut timeline = Timeline::default();
        let mut acc = Accumulator::new(AgentKind::Omp).unwrap();
        for line in [
            r#"{"type":"message","id":"a","message":{"role":"user","content":"private request"}}"#,
            r#"{"type":"message","id":"b","message":{"role":"assistant","content":"answer","model":"one","usage":{"input":500}}}"#,
            r#"{"type":"message","id":"c","message":{"role":"toolResult","content":[{"type":"text","text":"private data"}]}}"#,
            r#"{"type":"compaction","summary":"note","firstKeptEntryId":"c"}"#,
            r#"{"type":"model_change","model":"provider/two"}"#,
            r#"{"type":"message","message":{"role":"assistant","usage":{"input":50},"content":"next"}}"#,
            r#"{"type":"message","message":{"role":"assistant","usage":{"input":60}}}"#,
        ] {
            acc.ingest_line(line, &mut timeline);
        }
        let point = &timeline.points[1];
        assert!(point.compacted);
        assert_eq!(point.model, "two");
        assert_eq!(point.parts, ContextParts {
            tools: 3,
            injected: 1,
            ..ContextParts::default()
        });
        assert!(!timeline.points[2].compacted);
        assert_eq!(timeline.points[2].parts.assistant, 1);
        let json = serde_json::to_string(&timeline.points).unwrap();
        assert!(!json.contains("private"));
    }

    #[test]
    fn codex_deltas_exclude_current_response_and_honor_compaction() {
        let mut timeline = Timeline::default();
        let mut acc = Accumulator::new(AgentKind::Codex).unwrap();
        for line in [
            r#"{"type":"turn_context","payload":{"model":"a"}}"#,
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"test"}]}}"#,
            r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"answer"}]}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"model_context_window":1000,"total_token_usage":{"input_tokens":50,"output_tokens":2},"last_token_usage":{"input_tokens":50,"output_tokens":2}}}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":130,"output_tokens":8}}}}"#,
            r#"{"type":"compacted","payload":{"message":"note"}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":130,"output_tokens":8}}}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":150,"output_tokens":10}}}}"#,
        ] {
            acc.ingest_line(line, &mut timeline);
        }
        let first = &timeline.points[0];
        assert_eq!(first.limit, Some(1000));
        assert_eq!((first.parts.user, first.parts.assistant), (1, 0));
        let second = &timeline.points[1];
        assert_eq!((second.input, second.output, second.parts.assistant), (80, 6, 2));
        let third = &timeline.points[2];
        assert!(third.compacted);
        assert_eq!((third.input, third.parts.user, third.parts.injected), (20, 0, 1));
    }

    #[test]
    fn resumed_cumulative_only_snapshot_is_a_baseline() {
        let mut timeline = Timeline::default();
        let mut acc = Accumulator::new(AgentKind::Codex).unwrap();
        for line in [
            r#"{"type":"turn_context","payload":{"model":"a"}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":98000,"output_tokens":500}}}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":98123,"output_tokens":510}}}}"#,
        ] {
            acc.ingest_line(line, &mut timeline);
        }
        assert_eq!(timeline.points.len(), 1);
        let point = &timeline.points[0];
        assert_eq!((point.seq, point.input, point.output), (1, 123, 10));
        assert_eq!(acc.snapshot(&acc.conversation.models()).unwrap().requests, None);
    }

    #[test]
    fn streaming_updates_preserve_prompt_and_cannot_revive_evicted_points() {
        let mut timeline = Timeline::default();
        let mut acc = Accumulator::new(AgentKind::Claude).unwrap();
        let done = r#"{"type":"assistant","message":{"id":"first","model":"m","stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":3},"content":[{"type":"text","text":"reply"}]}}"#;
        for line in [
            r#"{"type":"system","subtype":"compact_boundary"}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"test"},{"type":"tool_result","content":"abcdefgh"}]}}"#,
            r#"{"type":"assistant","message":{"id":"first","model":"m","usage":{"input_tokens":8},"content":[{"type":"text","text":"reply"}]}}"#,
            done,
        ] {
            acc.ingest_line(line, &mut timeline);
        }
        let first = &timeline.points[0];
        assert!(first.compacted);
        assert_eq!((first.input, first.output), (10, 3));
        assert_eq!((first.parts.user, first.parts.tools, first.parts.assistant), (1, 2, 0));
        for _ in 0..MAX_POINTS {
            acc.ingest_line(
                r#"{"type":"assistant","message":{"model":"m","usage":{"input_tokens":24}}}"#,
                &mut timeline,
            );
        }
        acc.ingest_line(done, &mut timeline);
        assert_eq!(timeline.points.len(), MAX_POINTS);
        assert_eq!(timeline.points[0].seq, 2);
        assert_eq!(timeline.points[0].parts.assistant, 2);
        assert_eq!(timeline.points.back().unwrap().seq, 97);
        let rows = acc.conversation.models();
        assert_eq!(rows[0].requests, Some(97));
        assert_eq!(rows[0].input, 10 + 96 * 24);
    }
}
