use std::fmt::Write;

pub(super) fn build_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::build_segment;

    #[test]
    fn build_segment_keeps_safe_bytes() {
        assert_eq!(build_segment("38a4cc03-x_y.z~"), "38a4cc03-x_y.z~");
    }

    #[test]
    fn build_segment_encodes_other_bytes() {
        assert_eq!(build_segment("a b/c?é"), "a%20b%2Fc%3F%C3%A9");
    }
}
