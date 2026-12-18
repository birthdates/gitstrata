//! Minimal, dependency-free RFC 8259 JSON encoder with safe string escaping.

use std::fmt::Write;

/// A lightweight JSON builder that emits compact valid JSON.
pub struct JsonWriter {
    buf: String,
}

impl JsonWriter {
    pub fn new() -> Self {
        Self {
            buf: String::with_capacity(4096),
        }
    }

    pub fn finish(self) -> String {
        self.buf
    }

    pub fn raw(&mut self, s: &str) {
        self.buf.push_str(s);
    }

    pub fn str(&mut self, s: &str) {
        self.buf.push('"');
        for ch in s.chars() {
            match ch {
                '"' => self.buf.push_str("\\\""),
                '\\' => self.buf.push_str("\\\\"),
                '\n' => self.buf.push_str("\\n"),
                '\r' => self.buf.push_str("\\r"),
                '\t' => self.buf.push_str("\\t"),
                '\u{08}' => self.buf.push_str("\\b"),
                '\u{0c}' => self.buf.push_str("\\f"),
                c if (c as u32) < 0x20 => {
                    let _ = write!(self.buf, "\\u{:04x}", c as u32);
                }
                c => self.buf.push(c),
            }
        }
        self.buf.push('"');
    }

    pub fn opt_str(&mut self, s: Option<&str>) {
        match s {
            Some(v) => self.str(v),
            None => self.buf.push_str("null"),
        }
    }

    pub fn bool(&mut self, b: bool) {
        self.buf.push_str(if b { "true" } else { "false" });
    }

    pub fn u64(&mut self, n: u64) {
        let _ = write!(self.buf, "{n}");
    }

    pub fn i64(&mut self, n: i64) {
        let _ = write!(self.buf, "{n}");
    }

    pub fn f64(&mut self, n: f64) {
        if !n.is_finite() {
            self.buf.push('0');
        } else {
            let _ = write!(self.buf, "{n}");
        }
    }

    pub fn key(&mut self, k: &str, first: &mut bool) {
        if !*first {
            self.buf.push(',');
        }
        *first = false;
        self.str(k);
        self.buf.push(':');
    }

    pub fn obj<F: FnOnce(&mut Self, &mut bool)>(&mut self, f: F) {
        self.buf.push('{');
        let mut first = true;
        f(self, &mut first);
        self.buf.push('}');
    }

    pub fn arr<T, F: FnMut(&mut Self, &T)>(&mut self, items: &[T], mut f: F) {
        self.buf.push('[');
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.buf.push(',');
            }
            f(self, item);
        }
        self.buf.push(']');
    }
}

impl Default for JsonWriter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_control_characters_and_quotes() {
        let mut w = JsonWriter::new();
        w.str("a\"b\\c\nd\te\u{0007}");
        assert_eq!(w.finish(), "\"a\\\"b\\\\c\\nd\\te\\u0007\"");
    }

    #[test]
    fn guards_non_finite_floats() {
        let mut w = JsonWriter::new();
        w.obj(|w, f| {
            w.key("nan", f);
            w.f64(f64::NAN);
            w.key("inf", f);
            w.f64(f64::INFINITY);
            w.key("ok", f);
            w.f64(42.5);
        });
        assert_eq!(w.finish(), "{\"nan\":0,\"inf\":0,\"ok\":42.5}");
    }
}
