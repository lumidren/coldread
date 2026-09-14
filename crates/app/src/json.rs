//! Just enough JSON for a local demo: a writer that cannot produce invalid numbers,
//! and a reader for the small flat objects the page posts.

pub fn num(x: f64) -> String {
    if x.is_finite() {
        let r = (x * 10_000.0).round() / 10_000.0;
        if r == r.trunc() && r.abs() < 1.0e15 {
            format!("{}", r as i64)
        } else {
            format!("{r}")
        }
    } else {
        "null".into()
    }
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            '\t' => o.push(' '),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn arr<T, F: Fn(&T) -> String>(xs: &[T], f: F) -> String {
    let mut o = String::from("[");
    for (i, x) in xs.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&f(x));
    }
    o.push(']');
    o
}

pub fn nums_f32(xs: &[f32]) -> String {
    arr(xs, |x| num(*x as f64))
}

/// An object from key/value pairs whose values are already JSON.
pub fn obj(pairs: &[(&str, String)]) -> String {
    let mut o = String::from("{");
    for (i, (k, v)) in pairs.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&esc(k));
        o.push(':');
        o.push_str(v);
    }
    o.push('}');
    o
}

fn value_after<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("\"{key}\"");
    let i = body.find(&pat)? + pat.len();
    let rest = body[i..].trim_start();
    let rest = rest.strip_prefix(':')?;
    Some(rest.trim_start())
}

pub fn get_num(body: &str, key: &str) -> Option<f64> {
    let v = value_after(body, key)?;
    let end = v.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E')).unwrap_or(v.len());
    v[..end].parse().ok()
}

pub fn get_bool(body: &str, key: &str) -> Option<bool> {
    let v = value_after(body, key)?;
    if v.starts_with("true") {
        Some(true)
    } else if v.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

pub fn get_str(body: &str, key: &str) -> Option<String> {
    let v = value_after(body, key)?;
    let v = v.strip_prefix('"')?;
    let end = v.find('"')?;
    Some(v[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_and_writes() {
        let b = r#"{"layout":"inline4","cc": 498.5, "shuffle" : true, "seed":-3}"#;
        assert_eq!(get_str(b, "layout").as_deref(), Some("inline4"));
        assert_eq!(get_num(b, "cc"), Some(498.5));
        assert_eq!(get_bool(b, "shuffle"), Some(true));
        assert_eq!(get_num(b, "seed"), Some(-3.0));
        assert_eq!(get_num(b, "missing"), None);
        assert_eq!(num(f64::NAN), "null");
        assert_eq!(num(3.0), "3");
        assert_eq!(num(0.12345678), "0.1235");
        assert_eq!(esc("a\"b\nc"), "\"a\\\"b\\nc\"");
        assert_eq!(obj(&[("a", num(1.0)), ("b", esc("x"))]), r#"{"a":1,"b":"x"}"#);
    }
}
