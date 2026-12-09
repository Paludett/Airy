//! Detecção por SO de placeholders de nuvem e identidade de arquivo (hardlinks).
//! Só lê metadados já obtidos pela enumeração: nunca abre nem lê conteúdo (não hidrata).

use std::fs::Metadata;
#[cfg(target_os = "linux")]
use std::path::Path;

#[cfg_attr(not(windows), allow(dead_code))]
const RECALL_ON_OPEN: u32 = 0x0004_0000;
#[cfg_attr(not(windows), allow(dead_code))]
const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const SF_DATALESS: u32 = 0x4000_0000;

/// Atributos do Windows (OneDrive etc.): dados só na nuvem.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn atributo_windows_placeholder(attrs: u32) -> bool {
    attrs & (RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

/// `st_flags` do macOS (iCloud etc.): `SF_DATALESS`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn flags_macos_dataless(flags: u32) -> bool {
    flags & SF_DATALESS != 0
}

/// Arquivo/pasta que existe só como referência à nuvem (não ocupa disco).
pub fn placeholder_nuvem(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        atributo_windows_placeholder(meta.file_attributes())
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        flags_macos_dataless(meta.st_flags())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = meta;
        false
    }
}

/// Identidade `(dispositivo, inode)` para contar hardlinks uma vez.
/// ponytail: Windows sem identidade (`FileIndex` exige abrir o arquivo por handle); passa a
/// contar por nome lá. Upgrade: `GetFileInformationByHandle` com acesso só a atributos.
pub fn identidade(meta: &Metadata) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        (meta.nlink() > 1).then(|| (meta.dev(), meta.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}

/// Linux: pasta dentro de montagem `fuse.*` (nuvem/rede montada) não é varrida.
pub fn em_montagem_remota(caminho: &std::path::Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::sync::OnceLock;
        static FUSE: OnceLock<Vec<std::path::PathBuf>> = OnceLock::new();
        let m = FUSE.get_or_init(|| {
            std::fs::read_to_string("/proc/self/mountinfo")
                .map(|s| montagens_fuse(&s))
                .unwrap_or_default()
        });
        m.iter().any(|p| caminho.starts_with(p))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = caminho;
        false
    }
}

/// Pontos de montagem `fuse.*` de um `mountinfo`.
#[cfg(target_os = "linux")]
pub(crate) fn montagens_fuse(mountinfo: &str) -> Vec<std::path::PathBuf> {
    mountinfo
        .lines()
        .filter_map(|l| {
            let (antes, depois) = l.split_once(" - ")?;
            let ponto = antes.split(' ').nth(4)?;
            depois
                .split(' ')
                .next()?
                .starts_with("fuse.")
                .then(|| Path::new(&ponto.replace("\\040", " ")).to_path_buf())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atributos_windows() {
        assert!(atributo_windows_placeholder(0x0040_0020)); // recall on data access + archive
        assert!(atributo_windows_placeholder(0x0004_0000)); // recall on open
        assert!(!atributo_windows_placeholder(0x20));
    }

    #[test]
    fn flags_macos() {
        assert!(flags_macos_dataless(0x4000_0000));
        assert!(!flags_macos_dataless(0x20));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn mountinfo_fuse() {
        let s = "36 25 0:30 / /home/u/Nuvem\\040X rw - fuse.rclone rclone rw\n\
                 22 1 8:1 / / rw - ext4 /dev/sda1 rw\n";
        assert_eq!(montagens_fuse(s), vec![Path::new("/home/u/Nuvem X")]);
    }
}
