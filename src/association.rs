use crate::i18n::tr;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows::core::{HSTRING, PCWSTR};

fn set(key: &str, name: &str, data: &str) -> windows::core::Result<()> {
    let mut handle = HKEY::default();
    let bytes: Vec<u8> = data
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut handle,
            None,
        )
        .ok()?;
        let result = RegSetValueExW(handle, &HSTRING::from(name), None, REG_SZ, Some(&bytes));
        let _ = RegCloseKey(handle);
        result.ok()
    }
}

/// Register the launcher with Windows only when the user opens Default Apps in settings.
pub(crate) fn register() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or(tr("无法定位程序目录"))?;
    let root = crate::update::install_root(dir);
    let launcher = if root != dir {
        crate::update::launcher_at(root).ok_or(tr("无法定位程序目录"))?
    } else {
        exe
    };
    let icon = format!("\"{}\",0", launcher.display());
    let command = format!("\"{}\" \"%1\"", launcher.display());
    let caps = r"Software\FolioFerry\Capabilities";
    for (key, name, value) in [
        (r"Software\Classes\FolioFerry.PDF", "", tr("PDF 文档")),
        (
            r"Software\Classes\FolioFerry.PDF\DefaultIcon",
            "",
            icon.as_str(),
        ),
        (
            r"Software\Classes\FolioFerry.PDF\shell\open\command",
            "",
            command.as_str(),
        ),
        (caps, "ApplicationName", tr("页渡 · FolioFerry")),
        (
            caps,
            "ApplicationDescription",
            tr("页渡 · FolioFerry PDF 阅读器"),
        ),
        (caps, "ApplicationIcon", icon.as_str()),
        (
            r"Software\FolioFerry\Capabilities\FileAssociations",
            ".pdf",
            "FolioFerry.PDF",
        ),
        (r"Software\RegisteredApplications", "FolioFerry", caps),
    ] {
        set(key, name, value).map_err(|e| e.to_string())?;
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}
