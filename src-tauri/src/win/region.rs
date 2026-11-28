// The region the player picked in Windows' settings, and the code page Windows uses for text of programs that aren't
// Unicode, which goes with the region's system locale.

use windows::Win32::Globalization::{CP_ACP, GetUserDefaultGeoName, MB_ERR_INVALID_CHARS, MultiByteToWideChar};

/// Two letters for a country ("DE", ISO 3166-1), three digits for a wider region ("419", UN M.49), or empty when
/// Windows doesn't say.
pub fn code() -> String {
    let mut buf = [0u16; 16];
    // SAFETY: the call gets the buffer with its length and writes at most that. It returns the characters written
    // with the closing null, or 0 when it fails.
    let len = unsafe { GetUserDefaultGeoName(&mut buf) };
    String::from_utf16_lossy(&buf[..(len.max(1) - 1) as usize])
}

/// `bytes` read as text in the system code page (CP_ACP, "Language for non-Unicode programs" in Windows' settings),
/// the code page older file formats such as a shortcut's LinkInfo use. None for bytes that aren't text in it.
pub fn ansi_text(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    // SAFETY: the wrapper passes the input with its length; with no output buffer the call only returns the number
    // of UTF-16 units the text needs, or 0 when it fails.
    let len = unsafe { MultiByteToWideChar(CP_ACP, MB_ERR_INVALID_CHARS, bytes, None) };
    let mut out = vec![0u16; usize::try_from(len).ok().filter(|&n| n > 0)?];
    // SAFETY: out has room for the units the first call asked for, and the wrapper passes its length.
    let written = unsafe { MultiByteToWideChar(CP_ACP, MB_ERR_INVALID_CHARS, bytes, Some(&mut out)) };
    (written == len).then(|| String::from_utf16_lossy(&out))
}
