//! Reading and writing a file in the encoding it already has.

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    /// One byte per character (older "ANSI" files): every byte comes back as it was.
    Western,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 with BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Western => "Western (ANSI)",
        }
    }
}

pub fn decode(bytes: &[u8]) -> (String, Encoding) {
    let western = || (bytes.iter().map(|&b| b as char).collect(), Encoding::Western);
    // a UTF-16 file that wouldn't survive the round trip is kept byte for byte instead
    let utf16 = |rest: &[u8], read: fn([u8; 2]) -> u16, encoding| {
        let units: Vec<u16> = rest.chunks_exact(2).map(|c| read([c[0], c[1]])).collect();
        match String::from_utf16(&units) {
            Ok(s) if rest.len() % 2 == 0 => (s, encoding),
            _ => western(),
        }
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => match std::str::from_utf8(rest) {
            Ok(s) => (s.to_string(), Encoding::Utf8Bom),
            Err(_) => western(),
        },
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes, Encoding::Utf16Le),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes, Encoding::Utf16Be),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => (s.to_string(), Encoding::Utf8),
            Err(_) => western(),
        },
    }
}

pub fn encode(text: &str, encoding: Encoding) -> std::io::Result<Vec<u8>> {
    let utf16 = |bom: [u8; 2], write: fn(u16) -> [u8; 2]| {
        bom.into_iter().chain(text.encode_utf16().flat_map(write)).collect()
    };
    Ok(match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [0xEF, 0xBB, 0xBF].iter().chain(text.as_bytes()).copied().collect(),
        Encoding::Utf16Le => utf16([0xFF, 0xFE], u16::to_le_bytes),
        Encoding::Utf16Be => utf16([0xFE, 0xFF], u16::to_be_bytes),
        Encoding::Western => text
            .chars()
            .map(|c| u8::try_from(u32::from(c)))
            .collect::<Result<_, _>>()
            .map_err(|_| std::io::Error::other("some characters don't fit Western (ANSI); choose File Encoding: UTF-8 first"))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_back_byte_for_byte() {
        let samples: [(&[u8], Encoding); 6] = [
            (b"plain\r\n", Encoding::Utf8),
            (b"\xEF\xBB\xBFbom", Encoding::Utf8Bom),
            (b"\xFF\xFEh\0i\0", Encoding::Utf16Le),
            (b"\xFE\xFF\0h\0i", Encoding::Utf16Be),
            (b"caf\xE9 \x93q\x94", Encoding::Western),
            (b"\xFF\xFEodd", Encoding::Western),
        ];
        for (bytes, want) in samples {
            let (text, encoding) = decode(bytes);
            assert_eq!(encoding, want, "{bytes:?}");
            assert_eq!(encode(&text, encoding).expect("encode"), bytes);
        }
        assert!(encode("€", Encoding::Western).is_err());
    }
}
