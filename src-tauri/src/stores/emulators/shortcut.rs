// Windows shortcuts (.lnk): the file a shortcut starts, read from the shortcut's own bytes as Microsoft's [MS-SHLLINK]
// describes them (section 2.1 ShellLinkHeader, 2.1.1 LinkFlags, 2.2 LinkTargetIDList, 2.3 LinkInfo, 2.3.1 VolumeID):
// https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-shllink/16cb4ca1-9339-4d0c-a68d-bf1d6cc0f943
// Only the LinkInfo's local path is read: the target's full path as Windows saved it. A shortcut without one (to a
// server, a store app or a web page) has no file on a drive to give.

use crate::files::on_a_drive;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// The ShellLinkHeader's size and LinkCLSID (00021401-0000-0000-C000-000000000046, as the file stores it).
const HEADER_SIZE: usize = 0x4C;
const CLSID: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
// LinkFlags.
const HAS_LINK_TARGET_ID_LIST: u32 = 1;
const HAS_LINK_INFO: u32 = 1 << 1;
const FORCE_NO_LINK_INFO: u32 = 1 << 8;
// LinkInfoFlags: the VolumeID and LocalBasePath are there. Without it the target is only on a server.
const VOLUME_ID_AND_LOCAL_BASE_PATH: u32 = 1;
// A LinkInfo header this size or bigger has the offsets of the Unicode paths.
const UNICODE_HEADER: usize = 0x24;
// VolumeID's DriveType for a network drive.
const DRIVE_REMOTE: u32 = 4;

/// The file on a drive that the shortcut at `path` points to. None for a file that can't be read or isn't a shortcut,
/// for a shortcut without a local path, and for one whose target is on a network drive or a server.
pub fn target(path: &Path) -> Option<PathBuf> {
    parse(&std::fs::read(path).ok()?).filter(|p| on_a_drive(p))
}

fn parse(link: &[u8]) -> Option<PathBuf> {
    if offset(link, 0)? != HEADER_SIZE || link.get(4..20)? != CLSID {
        return None;
    }
    let flags = u32_at(link, 0x14)?;
    if flags & HAS_LINK_INFO == 0 || flags & FORCE_NO_LINK_INFO != 0 {
        return None;
    }
    let mut at = HEADER_SIZE;
    if flags & HAS_LINK_TARGET_ID_LIST != 0 {
        // IDListSize, then the list.
        at += 2 + usize::from(u16::from_le_bytes(link.get(at..at + 2)?.try_into().ok()?));
    }
    // LinkInfoSize: every offset and string of the LinkInfo lies within it.
    let size = offset(link, at)?;
    local_path(link.get(at..at + size)?)
}

/// The LinkInfo's LocalBasePath followed by its CommonPathSuffix: the Unicode pair when the header has their offsets,
/// else the pair in the system code page.
fn local_path(info: &[u8]) -> Option<PathBuf> {
    if u32_at(info, 8)? & VOLUME_ID_AND_LOCAL_BASE_PATH == 0 {
        return None;
    }
    if u32_at(info, offset(info, 12)? + 4)? == DRIVE_REMOTE {
        return None;
    }
    let mut path = OsString::new();
    if offset(info, 4)? >= UNICODE_HEADER {
        path.push(wide_at(info, offset(info, 28)?)?);
        path.push(wide_at(info, offset(info, 32)?)?);
    } else {
        path.push(ansi_at(info, offset(info, 16)?)?);
        path.push(ansi_at(info, offset(info, 24)?)?);
    }
    Some(PathBuf::from(path))
}

/// The NUL-terminated string in the system code page at `at`.
fn ansi_at(info: &[u8], at: usize) -> Option<OsString> {
    let bytes = info.get(at..)?;
    let text = &bytes[..bytes.iter().position(|&b| b == 0)?];
    crate::win::region::ansi_text(text).map(OsString::from)
}

/// The NUL-terminated UTF-16 string at `at`.
fn wide_at(info: &[u8], at: usize) -> Option<OsString> {
    let units: Vec<u16> = info.get(at..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(OsString::from_wide(&units[..units.iter().position(|&u| u == 0)?]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// A 32-bit size or offset.
fn offset(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32_at(bytes, at)?).ok()
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{put, scratch};
    use super::*;

    /// Runs `script` in Windows PowerShell from a UTF-16 file with its byte order mark, so the non-ASCII paths in it
    /// reach PowerShell as they are.
    fn powershell(dir: &Path, script: &str) {
        let file = dir.join("make-shortcuts.ps1");
        let bytes: Vec<u8> = [0xFF, 0xFE].into_iter().chain(script.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        std::fs::write(&file, bytes).unwrap();
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&file)
            .status()
            .unwrap();
        assert!(status.success(), "PowerShell could not make the shortcuts");
    }

    fn quoted(p: &Path) -> String {
        format!("'{}'", p.display().to_string().replace('\'', "''"))
    }

    /// Makes the shortcut `lnk` to `to` the way Explorer's New > Shortcut does, through WScript.Shell.
    pub fn shortcut(lnk: &Path, to: &Path) {
        let dir = lnk.parent().unwrap();
        std::fs::create_dir_all(dir).unwrap();
        powershell(
            dir,
            &format!(
                "$s = (New-Object -ComObject WScript.Shell).CreateShortcut({})\n$s.TargetPath = {}\n$s.Save()\n",
                quoted(lnk),
                quoted(to)
            ),
        );
    }

    /// The same file: Windows saves a shortcut's path in its long form, and the scratch folder may be in short form.
    fn same(found: Option<PathBuf>, file: &Path) -> bool {
        found.is_some_and(|p| std::fs::canonicalize(p).ok() == Some(std::fs::canonicalize(file).unwrap()))
    }

    #[test]
    fn reads_the_target_of_shortcuts_windows_made() {
        let root = scratch("shortcuts");
        let spaces = put(&root.join(r"Emu Folder\With Spaces\retroarch.exe"), "MZ");
        let accents = put(&root.join(r"Jeux Émulateurs\Ñandú\retroarch.exe"), "MZ");
        let wide = put(&root.join(r"Spiele 游戏\retroarch.exe"), "MZ");
        let lnk = |name: &str| root.join(name);
        shortcut(&lnk("spaces.lnk"), &spaces);
        // WScript.Shell keeps the path in the system code page, the LinkInfo's ANSI string.
        shortcut(&lnk("accents.lnk"), &accents);
        // WScript.Shell refuses letters outside the system code page; Shell.Application's ShellLinkObject takes any
        // path, and Windows then saves the Unicode one too.
        shortcut(&lnk("wide.lnk"), &spaces);
        powershell(
            &root,
            &format!(
                "$l = (New-Object -ComObject Shell.Application).NameSpace({}).ParseName('wide.lnk').GetLink\n\
                 $l.Path = {}\n$l.Save()\n",
                quoted(&root),
                quoted(&wide)
            ),
        );
        assert!(same(target(&lnk("spaces.lnk")), &spaces));
        assert!(same(target(&lnk("accents.lnk")), &accents));
        assert!(same(target(&lnk("wide.lnk")), &wide));

        // Negative controls, each a copy of the shortcut that reads: cut short, marked as on a network drive, or
        // with no local path (a server's only).
        let bytes = std::fs::read(lnk("spaces.lnk")).unwrap();
        let info = HEADER_SIZE + 2 + usize::from(u16::from_le_bytes([bytes[HEADER_SIZE], bytes[HEADER_SIZE + 1]]));
        assert!(parse(&bytes).is_some());
        std::fs::write(lnk("damaged.lnk"), &bytes[..info + 20]).unwrap();
        assert_eq!(target(&lnk("damaged.lnk")), None);
        let mut remote = bytes.clone();
        let drive_type = info + offset(&bytes, info + 12).unwrap() + 4;
        remote[drive_type..drive_type + 4].copy_from_slice(&DRIVE_REMOTE.to_le_bytes());
        assert_eq!(parse(&remote), None);
        let mut server = bytes.clone();
        server[info + 8..info + 12].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(parse(&server), None);
        assert_eq!(target(&put(&lnk("text.lnk"), "not a shortcut")), None);
        assert_eq!(target(&lnk("gone.lnk")), None);
        let _ = std::fs::remove_dir_all(root);
    }
}
