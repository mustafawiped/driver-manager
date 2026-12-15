//! An incremental parser for server-sent events (the WHATWG "event stream" format), as the
//! Messages API streams them. Bytes arrive in chunks that may split anywhere: inside a
//! line, inside a CRLF pair, or inside a UTF-8 sequence.
//!
//! Lines end with LF, CRLF or a lone CR. A line starting with `:` is a comment. `event`
//! sets the event's type, `data` lines are joined with LF, `id` and `retry` are ignored (the
//! client never reconnects), and an empty line dispatches the event if it has data.

/// One dispatched event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    /// The `event` field; `None` when the event had none (the spec's "message").
    pub event: Option<String>,
    /// The `data` lines joined with LF.
    pub data: String,
}

/// A line longer than this fails the stream instead of growing without bound. The
/// biggest single line is a content block with a fetched web page in it.
const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// The stream is not a valid event stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SseError {
    /// A line is not UTF-8.
    NotUtf8,
    /// A line is longer than the parser accepts.
    LineTooLong,
}

impl std::fmt::Display for SseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotUtf8 => f.write_str("an event-stream line is not UTF-8"),
            Self::LineTooLong => f.write_str("an event-stream line is too long"),
        }
    }
}

#[derive(Debug, Default)]
pub struct SseParser {
    /// Bytes of the current, unfinished line.
    line: Vec<u8>,
    /// The previous chunk ended with CR: an LF at the start of the next one belongs to it.
    after_cr: bool,
    /// Nothing was read yet: a UTF-8 byte-order mark is skipped.
    at_start: bool,
    event: Option<String>,
    data: String,
    has_data: bool,
}

impl SseParser {
    pub fn new() -> Self {
        Self {
            at_start: true,
            ..Self::default()
        }
    }

    /// Feeds one chunk and returns the events it completed, in order.
    pub fn push(&mut self, mut chunk: &[u8]) -> Result<Vec<SseEvent>, SseError> {
        let mut out = Vec::new();
        if self.at_start && !chunk.is_empty() {
            // A BOM can itself be split; only a complete one at the very start is skipped.
            self.line.extend_from_slice(chunk);
            if self.line.len() < 3 && b"\xEF\xBB\xBF".starts_with(&self.line) {
                return Ok(out);
            }
            self.at_start = false;
            let pending = std::mem::take(&mut self.line);
            let rest = pending
                .strip_prefix(b"\xEF\xBB\xBF".as_slice())
                .unwrap_or(&pending);
            return self.push_bytes(rest, out);
        }
        if self.after_cr && chunk.first() == Some(&b'\n') {
            chunk = &chunk[1..];
        }
        self.after_cr = false;
        self.push_bytes(chunk, std::mem::take(&mut out))
    }

    fn push_bytes(
        &mut self,
        mut chunk: &[u8],
        mut out: Vec<SseEvent>,
    ) -> Result<Vec<SseEvent>, SseError> {
        while let Some(end) = chunk.iter().position(|&b| b == b'\n' || b == b'\r') {
            self.line.extend_from_slice(&chunk[..end]);
            let cr = chunk[end] == b'\r';
            chunk = &chunk[end + 1..];
            if cr {
                match chunk.first() {
                    Some(b'\n') => chunk = &chunk[1..],
                    Some(_) => {}
                    // The LF of a CRLF may be the next chunk's first byte.
                    None => self.after_cr = true,
                }
            }
            let line = std::mem::take(&mut self.line);
            if let Some(event) = self.line_done(&line)? {
                out.push(event);
            }
        }
        if self.line.len() + chunk.len() > MAX_LINE_BYTES {
            return Err(SseError::LineTooLong);
        }
        self.line.extend_from_slice(chunk);
        Ok(out)
    }

    fn line_done(&mut self, line: &[u8]) -> Result<Option<SseEvent>, SseError> {
        if line.is_empty() {
            let data = std::mem::take(&mut self.data);
            let event = self.event.take();
            let has_data = std::mem::replace(&mut self.has_data, false);
            return Ok(has_data.then_some(SseEvent { event, data }));
        }
        let line = std::str::from_utf8(line).map_err(|_| SseError::NotUtf8)?;
        if line.starts_with(':') {
            return Ok(None);
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "event" => self.event = Some(value.to_owned()),
            "data" => {
                if self.has_data {
                    self.data.push('\n');
                }
                self.data.push_str(value);
                self.has_data = true;
            }
            // `id` and `retry` matter only for reconnecting, which this client never does;
            // unknown fields are ignored by the spec.
            _ => {}
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(event: Option<&str>, data: &str) -> SseEvent {
        SseEvent {
            event: event.map(str::to_owned),
            data: data.to_owned(),
        }
    }

    fn parse_in_pieces(input: &[u8], size: usize) -> Vec<SseEvent> {
        let mut parser = SseParser::new();
        let mut out = Vec::new();
        for chunk in input.chunks(size) {
            out.extend(parser.push(chunk).unwrap());
        }
        out
    }

    const STREAM: &str = "event: message_start\ndata: {\"a\":1}\n\n: a comment\nevent: ping\r\ndata: {}\r\n\r\nevent: content_block_delta\rdata: {\"text\":\"Grüße 👋\"}\r\rdata: line one\ndata: line two\n\n";

    #[test]
    fn parses_events_with_lf_crlf_and_cr_line_ends() {
        let expected = vec![
            ev(Some("message_start"), "{\"a\":1}"),
            ev(Some("ping"), "{}"),
            ev(Some("content_block_delta"), "{\"text\":\"Grüße 👋\"}"),
            ev(None, "line one\nline two"),
        ];
        assert_eq!(parse_in_pieces(STREAM.as_bytes(), STREAM.len()), expected);
    }

    #[test]
    fn chunks_may_split_anywhere_even_inside_utf8_and_crlf() {
        let whole = parse_in_pieces(STREAM.as_bytes(), STREAM.len());
        for size in 1..=17 {
            assert_eq!(
                parse_in_pieces(STREAM.as_bytes(), size),
                whole,
                "size {size}"
            );
        }
    }

    #[test]
    fn comments_fields_without_colon_bom_and_events_without_data() {
        let input =
            "\u{feff}: hello\nevent: lonely\n\nretry: 10\nid: 7\ndata\ndata:x\nunknown: y\n\n";
        assert_eq!(parse_in_pieces(input.as_bytes(), 2), vec![ev(None, "\nx")]);
    }

    #[test]
    fn an_unfinished_event_is_not_dispatched() {
        let mut parser = SseParser::new();
        assert!(parser.push(b"event: a\ndata: 1\n").unwrap().is_empty());
        assert_eq!(parser.push(b"\n").unwrap(), vec![ev(Some("a"), "1")]);
    }

    #[test]
    fn invalid_utf8_is_an_error() {
        let mut parser = SseParser::new();
        assert_eq!(parser.push(b"data: \xff\xfe\n\n"), Err(SseError::NotUtf8));
    }
}
