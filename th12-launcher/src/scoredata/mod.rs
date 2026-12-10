//! Lectura verificada de `score.dat` de la saga moderna para las estadísticas.
//!
//! Formato según ThScoreFileConverter (y-iihoshi, BSD-2-Clause), reimplementado
//! sin copiar código. Cada lectura se valida (firma, tamaños, checksum, versión
//! y tamaño de cada capítulo, un capítulo por personaje): si algo no cuadra el
//! juego se trata como no soportado y no se muestra nada dudoso.

pub mod classic;
pub mod insights;
pub mod th10_family;

use crate::score::{decrypt_th_crypt, lzss_decompress};

/// ¿Hay lector verificado para este juego? (TH06–TH08 y TH10–TH18)
pub fn supports(game_id: &str) -> bool {
    th10_family::layout_for(game_id).is_some() || classic::supports(game_id)
}

/// Lee y valida el `score.dat` con el lector del juego.
pub fn parse_for(game_id: &str, bytes: &[u8]) -> Result<th10_family::ScoreData, String> {
    match th10_family::layout_for(game_id) {
        Some(layout) => th10_family::parse(bytes, layout),
        None if classic::supports(game_id) => classic::parse(game_id, bytes),
        None => Err("juego sin lector verificado".into()),
    }
}

/// Cabecera de archivo: firma(4) + tamaño total + 2 desconocidos + cifrado + descifrado.
pub const FILE_HEADER_SIZE: usize = 24;
/// Cabecera de capítulo: firma(2) + versión(2) + checksum(4) + tamaño(4).
pub const CHAPTER_HEADER_SIZE: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter<'a> {
    pub signature: [u8; 2],
    pub version: u16,
    pub size: usize,
    pub body: &'a [u8],
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

/// Descifra y descomprime el cuerpo comprobando la cabecera.
pub fn decode_file(bytes: &[u8], expected_signature: &[u8; 4]) -> Result<Vec<u8>, String> {
    if bytes.len() < FILE_HEADER_SIZE {
        return Err("archivo demasiado corto".into());
    }
    if &bytes[..4] != expected_signature {
        return Err(format!(
            "firma {:?}, se esperaba {:?}",
            String::from_utf8_lossy(&bytes[..4]),
            String::from_utf8_lossy(expected_signature)
        ));
    }
    let all = u32_at(bytes, 4).unwrap_or(0) as usize;
    let encoded = u32_at(bytes, 16).unwrap_or(0) as usize;
    let decoded = u32_at(bytes, 20).unwrap_or(0) as usize;
    if all != bytes.len() || all.checked_sub(encoded) != Some(FILE_HEADER_SIZE) {
        return Err("tamaños de cabecera incoherentes".into());
    }
    let body = decrypt_th_crypt(&bytes[FILE_HEADER_SIZE..], encoded);
    let out = lzss_decompress(&body, decoded);
    if out.len() != decoded {
        return Err(format!("descompresión: {} bytes, se esperaban {}", out.len(), decoded));
    }
    Ok(out)
}

/// Capítulos del cuerpo descifrado. Falla si alguno está corrupto (checksum =
/// suma de bytes del campo tamaño y del cuerpo).
pub fn chapters(decoded: &[u8]) -> Result<Vec<Chapter<'_>>, String> {
    let mut out = Vec::new();
    let mut o = 0;
    while o + CHAPTER_HEADER_SIZE <= decoded.len() {
        let version = u16::from_le_bytes([decoded[o + 2], decoded[o + 3]]);
        let checksum = u32_at(decoded, o + 4).unwrap_or(0);
        let size = u32_at(decoded, o + 8).unwrap_or(0) as usize;
        if size < CHAPTER_HEADER_SIZE || o + size > decoded.len() {
            return Err(format!("capítulo con tamaño inválido en {}", o));
        }
        let sum = decoded[o + 8..o + size].iter().fold(0u32, |a, &x| a.wrapping_add(x as u32));
        if sum != checksum {
            return Err(format!("checksum incorrecto en el capítulo de {}", o));
        }
        out.push(Chapter {
            signature: [decoded[o], decoded[o + 1]],
            version,
            size,
            body: &decoded[o + CHAPTER_HEADER_SIZE..o + size],
        });
        o += size;
    }
    Ok(out)
}

/// Texto de longitud fija terminado en NUL, en CP932 (Shift-JIS de Windows).
pub fn cp932_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let (text, _, _) = encoding_rs::SHIFT_JIS.decode(&bytes[..end]);
    text.trim().to_string()
}

#[cfg(test)]
pub(crate) mod test_util {
    /// Construye un capítulo válido (con checksum) para tests.
    pub fn chapter(sig: &[u8; 2], version: u16, body: &[u8]) -> Vec<u8> {
        let size = (super::CHAPTER_HEADER_SIZE + body.len()) as u32;
        let mut summed = size.to_le_bytes().to_vec();
        summed.extend_from_slice(body);
        let checksum = summed.iter().fold(0u32, |a, &x| a.wrapping_add(x as u32));
        let mut out = sig.to_vec();
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&checksum.to_le_bytes());
        out.extend_from_slice(&summed);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capitulos_validan_checksum() {
        let mut data = test_util::chapter(b"CR", 2, &[1, 2, 3]);
        data.extend(test_util::chapter(b"ST", 2, &[9; 4]));
        let ch = chapters(&data).unwrap();
        assert_eq!(ch.len(), 2);
        assert_eq!(&ch[0].signature, b"CR");
        assert_eq!(ch[0].body, &[1, 2, 3]);
        assert_eq!(ch[1].version, 2);
        data[13] ^= 0xff; // corrompe un byte del cuerpo del primero
        assert!(chapters(&data).unwrap_err().contains("checksum"));
    }

    #[test]
    fn test_cabecera_rechaza_firma_y_tamanos() {
        let mut f = b"TH10".to_vec();
        f.extend_from_slice(&[0u8; 20]);
        assert!(decode_file(&f, b"TH11").unwrap_err().contains("firma"));
        assert!(decode_file(&f, b"TH10").unwrap_err().contains("incoherentes"));
        assert!(decode_file(b"TH", b"TH10").is_err());
    }

    #[test]
    fn test_cp932() {
        // 「霊」 en Shift-JIS + relleno NUL
        assert_eq!(cp932_string(&[0x97, 0xEC, 0x00, 0x41]), "霊");
        assert_eq!(cp932_string(b"FXIZ    \0\0"), "FXIZ");
    }
}
