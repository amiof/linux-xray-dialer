use std::{fs::File, io::Read, path::Path};

// Both Xray lists store repeated protobuf entries with a field 1 category name.
fn field<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    *input = input.strip_prefix(&[10])?;
    let mut len = 0usize;
    for shift in (0..28).step_by(7) {
        let (&byte, rest) = input.split_first()?;
        *input = rest;
        len |= usize::from(byte & 127) << shift;
        if byte < 128 {
            let (value, rest) = input.split_at_checked(len)?;
            *input = rest;
            return Some(value);
        }
    }
    None
}

fn names(mut input: &[u8]) -> Option<Vec<String>> {
    let mut result = Vec::new();
    while !input.is_empty() {
        let mut entry = field(&mut input)?;
        let name = std::str::from_utf8(field(&mut entry)?).ok()?;
        if name.is_empty() || name.len() > 256 || result.len() >= 100_000 {
            return None;
        }
        result.push(name.to_ascii_lowercase());
    }
    result.sort_unstable();
    result.dedup();
    Some(result)
}

pub fn read(path: &Path) -> Result<Vec<String>, String> {
    const LIMIT: u64 = 128 * 1024 * 1024;
    if !path.is_file() {
        return Err(format!("Missing {}", path.display()));
    }
    let mut data = Vec::new();
    File::open(path)
        .map_err(crate::err)?
        .take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(crate::err)?;
    if data.len() as u64 > LIMIT {
        return Err("Geo file exceeds 128 MiB".into());
    }
    names(&data).ok_or_else(|| format!("Invalid Geo file: {}", path.display()))
}

#[test]
fn categories_skip_payloads_and_reject_truncation() {
    assert_eq!(
        names(b"\x0a\x06\x0a\x02IR\x12\x00\x0a\x04\x0a\x02AD").unwrap(),
        ["ad", "ir"]
    );
    assert!(names(b"\x0a\x04\x0a\x02I").is_none());
}
