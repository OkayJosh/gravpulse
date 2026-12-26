use crate::domain::entities::ApiCallRecord;
use crate::domain::value_objects::{ModelId, MonthKey, Provider, RequestId, TokenCount};

#[derive(Debug, PartialEq, Eq)]
enum WireValue<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Fixed64,
    Fixed32,
}

fn decode_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut result: u64 = 0;
    let mut shift: u32 = 0;
    while *pos < buf.len() {
        let byte = buf[*pos];
        *pos += 1;
        result |= ((byte & 0x7f) as u64).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            return Some(result);
        }
        shift += 7;
        if shift >= 64 {
            return None;
        }
    }
    None
}

fn decode_fields(buf: &[u8]) -> Option<Vec<(u32, WireValue<'_>)>> {
    let mut pos = 0;
    let mut out = Vec::new();
    while pos < buf.len() {
        let tag = decode_varint(buf, &mut pos)?;
        let field_num = (tag >> 3) as u32;
        let wire_type = tag & 0x07;
        if field_num == 0 {
            return None;
        }
        match wire_type {
            0 => {
                let val = decode_varint(buf, &mut pos)?;
                out.push((field_num, WireValue::Varint(val)));
            }
            1 => {
                if pos + 8 > buf.len() {
                    return None;
                }
                pos += 8;
                out.push((field_num, WireValue::Fixed64));
            }
            2 => {
                let len = decode_varint(buf, &mut pos)? as usize;
                if pos.checked_add(len)? > buf.len() {
                    return None;
                }
                let slice = &buf[pos..pos + len];
                pos += len;
                out.push((field_num, WireValue::Bytes(slice)));
            }
            5 => {
                if pos + 4 > buf.len() {
                    return None;
                }
                pos += 4;
                out.push((field_num, WireValue::Fixed32));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Decodes a raw `gen_metadata.data` protobuf blob into an `ApiCallRecord` if usage fields exist.
///
/// Wire layout observed in Antigravity `conversations/*.db`:
/// - top-level field 1 (message): generator response metadata
///   - field 4 (message): token usage
///     - field 2 (varint): uncached input tokens
///     - field 3 (varint): total output tokens (including thinking tokens)
///     - field 5 (varint): cached input tokens (cache read)
///     - field 11 (string): server request id
///   - field 19 (string): model identifier (e.g. `gemini-4-neon`)
pub fn decode_gen_metadata(blob: &[u8], month: MonthKey) -> Option<ApiCallRecord> {
    let top = decode_fields(blob)?;
    for (field, val) in top {
        if field != 1 {
            continue;
        }
        let WireValue::Bytes(m1_bytes) = val else {
            continue;
        };
        let m1 = decode_fields(m1_bytes)?;
        let mut model_str: Option<String> = None;
        let mut usage_bytes: Option<&[u8]> = None;

        for (f2, v2) in m1 {
            match (f2, v2) {
                (19, WireValue::Bytes(b)) => {
                    model_str = Some(String::from_utf8_lossy(b).into_owned());
                }
                (4, WireValue::Bytes(b)) => {
                    usage_bytes = Some(b);
                }
                _ => {}
            }
        }

        let Some(u_bytes) = usage_bytes else {
            continue;
        };
        let usage_fields = decode_fields(u_bytes)?;
        let mut in_uncached: Option<u64> = None;
        let mut in_cached: Option<u64> = None;
        let mut out_total: Option<u64> = None;
        let mut req_id: Option<RequestId> = None;

        for (uf, uv) in usage_fields {
            match (uf, uv) {
                (2, WireValue::Varint(n)) => in_uncached = Some(n),
                (3, WireValue::Varint(n)) => out_total = Some(n),
                (5, WireValue::Varint(n)) => in_cached = Some(n),
                (11, WireValue::Bytes(b)) => {
                    req_id = RequestId::new(String::from_utf8_lossy(b).into_owned());
                }
                _ => {}
            }
        }

        if in_uncached.is_some() || in_cached.is_some() || out_total.is_some() {
            return Some(ApiCallRecord {
                provider: Provider::Antigravity,
                request_id: req_id,
                session_id: None,
                project: None,
                model_id: ModelId::new(model_str.unwrap_or_else(|| "unknown".to_string())),
                month,
                input_uncached: TokenCount::new(in_uncached.unwrap_or(0)),
                input_cached: TokenCount::new(in_cached.unwrap_or(0)),
                output_total: TokenCount::new(out_total.unwrap_or(0)),
                reasoning_tokens: TokenCount::ZERO,
            });
        }
    }
    None
}

/// Helper for tests and fixtures to encode a protobuf varint field.
#[cfg(test)]
pub fn encode_varint_field(field: u32, mut val: u64, out: &mut Vec<u8>) {
    encode_varint((field as u64) << 3, out);
    loop {
        let mut byte = (val & 0x7f) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

#[cfg(test)]
pub fn encode_bytes_field(field: u32, bytes: &[u8], out: &mut Vec<u8>) {
    encode_varint(((field as u64) << 3) | 2, out);
    encode_varint(bytes.len() as u64, out);
    out.extend_from_slice(bytes);
}

#[cfg(test)]
fn encode_varint(mut val: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (val & 0x7f) as u8;
        val >>= 7;
        if val != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if val == 0 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_blob(model: &str, req_id: &str, in_u: u64, in_c: u64, out: u64) -> Vec<u8> {
        let mut usage = Vec::new();
        encode_varint_field(2, in_u, &mut usage);
        encode_varint_field(3, out, &mut usage);
        if in_c > 0 {
            encode_varint_field(5, in_c, &mut usage);
        }
        encode_bytes_field(11, req_id.as_bytes(), &mut usage);

        let mut m1 = Vec::new();
        encode_bytes_field(4, &usage, &mut m1);
        encode_bytes_field(19, model.as_bytes(), &mut m1);

        let mut top = Vec::new();
        encode_bytes_field(1, &m1, &mut top);
        top
    }

    #[test]
    fn decodes_valid_gen_metadata_blob() {
        let blob = build_blob("gemini-4-neon", "req-abc", 3072, 10435, 241);
        let month = MonthKey::new(2026, 11).unwrap();
        let rec = decode_gen_metadata(&blob, month).expect("should decode");

        assert_eq!(rec.model_id.as_str(), "gemini-4-neon");
        assert_eq!(rec.request_id.unwrap().as_str(), "req-abc");
        assert_eq!(rec.input_uncached.value(), 3072);
        assert_eq!(rec.input_cached.value(), 10435);
        assert_eq!(rec.output_total.value(), 241);
    }

    #[test]
    fn handles_turn_zero_without_cache_field() {
        let blob = build_blob("claude-opus-5-5-medium", "req-0", 43875, 0, 1069);
        let month = MonthKey::new(2026, 11).unwrap();
        let rec = decode_gen_metadata(&blob, month).expect("should decode");

        assert_eq!(rec.input_uncached.value(), 43875);
        assert_eq!(rec.input_cached.value(), 0);
        assert_eq!(rec.output_total.value(), 1069);
    }

    #[test]
    fn returns_none_for_truncated_or_corrupt_bytes() {
        let month = MonthKey::new(2026, 11).unwrap();
        assert!(decode_gen_metadata(&[], month).is_none());
        assert!(decode_gen_metadata(&[0xff, 0xff, 0xff], month).is_none());
        // Valid length prefix claiming 50 bytes when only 2 exist
        assert!(decode_gen_metadata(&[0x0a, 50, 0x01, 0x02], month).is_none());
    }
}
