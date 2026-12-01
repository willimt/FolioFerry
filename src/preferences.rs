use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

mod theme;
pub(crate) use theme::CustomTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Palette {
    #[default]
    Zed,
    Fresh,
    Ink,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HighlightColor {
    #[default]
    Yellow,
    Green,
    Pink,
}

impl HighlightColor {
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Yellow => [255, 213, 74],
            Self::Green => [114, 211, 154],
            Self::Pink => [247, 151, 176],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    #[default]
    Continuous,
    Single,
    Facing,
    Cover,
}

impl ViewMode {
    pub(crate) const ALL: [Self; 4] = [Self::Continuous, Self::Single, Self::Facing, Self::Cover];

    pub(crate) fn label(self) -> &'static str {
        tr(self.source_label())
    }

    pub(crate) const fn source_label(self) -> &'static str {
        match self {
            Self::Continuous => "连续滚动",
            Self::Single => "单页浏览",
            Self::Facing => "双页并排",
            Self::Cover => "双页并排 · 单独显示封面",
        }
    }

    pub(crate) const fn shortcut(self) -> &'static str {
        match self {
            Self::Continuous => "Ctrl+1",
            Self::Single => "Ctrl+2",
            Self::Facing => "Ctrl+3",
            Self::Cover => "Ctrl+4",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub ui_font: String,
    pub ui_font_size: f32,
    pub language: crate::i18n::Language,
    pub update_feed: String,
    pub auto_check_updates: bool,
    pub palette: Palette,
    pub custom_theme: CustomTheme,
    pub appearance: Appearance,
    pub default_zoom: u16,
    pub default_view: ViewMode,
    pub enhance_text: bool,
    pub sidebar_width: Option<u16>,
    pub highlight_color: HighlightColor,
    pub pen_color: usize,
    pub thick_pen: bool,
    pub signature_slot: usize,
    pub remember_position: bool,
    pub restore_on_startup: bool,
    pub lookup_enabled: bool,
    pub show_phonetic: bool,
    pub match_lemma: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            ui_font: "Segoe UI".into(),
            ui_font_size: 10.,
            language: crate::i18n::Language::default(),
            update_feed: crate::update::default_feed().into(),
            auto_check_updates: true,
            palette: Palette::Zed,
            custom_theme: CustomTheme::default(),
            appearance: Appearance::System,
            default_zoom: 100,
            default_view: ViewMode::Continuous,
            enhance_text: true,
            sidebar_width: None,
            highlight_color: HighlightColor::Yellow,
            pen_color: 0,
            thick_pen: false,
            signature_slot: 0,
            remember_position: true,
            restore_on_startup: true,
            lookup_enabled: false,
            show_phonetic: true,
            match_lemma: true,
        }
    }
}

pub fn data_dir() -> Result<PathBuf, String> {
    static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
    if let Some(dir) = DIRECTORY.get() {
        return Ok(dir.clone());
    }
    let dir = resolve_data_dir()?;
    Ok(DIRECTORY.get_or_init(|| dir).clone())
}

const USER_FILES: [&str; 6] = [
    "session.json",
    "preferences.json",
    "window-state.json",
    "dictionary.tsv",
    "dictionary.local",
    "bookmarks.json",
];
pub(crate) const SIGNATURE_FILES: [&str; 3] = [
    "handwritten-signature.json",
    "handwritten-signature-2.json",
    "handwritten-signature-3.json",
];
// These migration markers are persisted across releases and are shared with older clients.
const FALLBACK_MARKER: &str = ".paperripple-fallback";
const PROFILE_VERSION: &[u8] = b"2";

#[cfg(windows)]
fn shell_folder(
    id: &windows::core::GUID,
    flags: windows::Win32::UI::Shell::KNOWN_FOLDER_FLAG,
) -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::SHGetKnownFolderPath};
    // The shell allocates a NUL-terminated path for this process's user token.
    unsafe {
        let path = SHGetKnownFolderPath(id, flags, None).ok()?;
        let result = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Some(PathBuf::from(result))
    }
}

#[cfg(windows)]
fn portable_directory(exe_dir: &Path) -> Option<PathBuf> {
    crate::update::launcher_at(exe_dir)?;
    let sid = current_user_sid()?;
    Some(existing_profile(
        exe_dir.join("FolioFerryData").join(&sid),
        exe_dir.join("PaperRippleData").join(&sid),
    ))
}

fn existing_profile(current: PathBuf, legacy: PathBuf) -> PathBuf {
    // Reuse a previous profile in place, including downloaded dictionaries and pending drafts.
    if !has_data(&current) && legacy.is_dir() {
        legacy
    } else {
        current
    }
}

fn profile_directory(root: PathBuf) -> PathBuf {
    existing_profile(root.join("FolioFerry"), root.join("PaperRipple"))
}

pub(crate) fn data_dir_override() -> Option<std::ffi::OsString> {
    env::var_os("FOLIOFERRY_DATA_DIR").or_else(|| env::var_os("PAPERRIPPLE_DATA_DIR"))
}

#[cfg(windows)]
pub(crate) fn current_user_sid() -> Option<String> {
    use windows::Win32::{
        Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, SECURITY_MAX_SID_SIZE,
            TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    use windows::core::PWSTR;

    // The token's user SID is variable-length and is returned inside this same aligned buffer.
    #[repr(C)]
    struct UserInfo {
        user: TOKEN_USER,
        sid_bytes: [u8; SECURITY_MAX_SID_SIZE as usize],
    }
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut info = std::mem::MaybeUninit::<UserInfo>::uninit();
        let mut length = 0;
        let read = GetTokenInformation(
            token,
            TokenUser,
            Some(info.as_mut_ptr().cast()),
            std::mem::size_of::<UserInfo>() as u32,
            &mut length,
        );
        let _ = CloseHandle(token);
        read.ok()?;
        let sid = (*info.as_ptr()).user.User.Sid;
        let mut ptr = PWSTR::null();
        ConvertSidToStringSidW(sid, &mut ptr).ok()?;
        let id = ptr.to_string();
        let _ = LocalFree(Some(HLOCAL(ptr.as_ptr().cast())));
        id.ok()
    }
}

#[cfg(windows)]
fn same_profile(actual: Option<&Path>, inherited: Option<&Path>) -> bool {
    actual
        .zip(inherited)
        .is_some_and(|(a, b)| a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
}

fn resolve_data_dir() -> Result<PathBuf, String> {
    if let Some(path) = data_dir_override() {
        let path = PathBuf::from(path);
        return path
            .is_absolute()
            .then_some(path)
            .ok_or_else(|| tr("FOLIOFERRY_DATA_DIR 必须为绝对路径。").to_string());
    }
    let mut directories = Vec::new();
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{
            FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow, FOLDERID_Profile,
            KF_FLAG_DEFAULT_PATH, KF_FLAG_DONT_VERIFY,
        };
        let profile = shell_folder(
            &FOLDERID_Profile,
            KF_FLAG_DONT_VERIFY | KF_FLAG_DEFAULT_PATH,
        );
        let inherited_profile = env::var_os("USERPROFILE").map(PathBuf::from);
        // Shell redirections can expand %USERPROFILE% from a different account's environment.
        if same_profile(profile.as_deref(), inherited_profile.as_deref()) {
            let known = shell_folder(&FOLDERID_LocalAppData, KF_FLAG_DONT_VERIFY);
            if let Some(legacy) = env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .filter(|path| profile.as_ref().is_some_and(|p| path.starts_with(p)))
                .map(profile_directory)
                .filter(|dir| has_data(dir))
            {
                directories.push(legacy);
            }
            directories.extend(known.map(profile_directory));
        }
        directories.extend(
            shell_folder(
                &FOLDERID_LocalAppData,
                KF_FLAG_DONT_VERIFY | KF_FLAG_DEFAULT_PATH,
            )
            .or_else(|| profile.as_ref().map(|p| p.join("AppData").join("Local")))
            .map(profile_directory),
        );
        // Windows labels LocalLow for programs launched at low integrity. Use the
        // token's default path here to avoid expanding a different user's environment.
        directories.extend(
            shell_folder(
                &FOLDERID_LocalAppDataLow,
                KF_FLAG_DONT_VERIFY | KF_FLAG_DEFAULT_PATH,
            )
            .map(profile_directory),
        );
    }
    #[cfg(not(windows))]
    directories.extend(
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(profile_directory),
    );
    directories.dedup();
    #[cfg(windows)]
    let portable = env::current_exe()
        .ok()
        .and_then(|exe| portable_directory(crate::update::install_root(exe.parent()?)));
    #[cfg(not(windows))]
    let portable: Option<PathBuf> = None;
    select_data_dir(&directories, portable.as_deref(), can_write)
        .map_err(|e| {
            crate::tr_format!(
                "无法迁移阅读器数据：{e}",
                "Could not migrate reader data: {e}"
            )
        })?
        .ok_or_else(|| tr("找不到当前用户的应用数据目录。").to_string())
}

fn has_data(dir: &Path) -> bool {
    USER_FILES
        .iter()
        .chain(&SIGNATURE_FILES)
        .any(|name| dir.join(name).is_file())
        || dir.join("drafts").is_dir()
}

fn migrate_user_data(source: &Path, target: &Path, backfill: bool) -> io::Result<()> {
    if !backfill {
        for name in USER_FILES {
            copy_if_absent(&source.join(name), &target.join(name))?;
        }
    }
    for name in SIGNATURE_FILES {
        copy_if_absent(&source.join(name), &target.join(name))?;
    }
    let drafts = match fs::read_dir(source.join("drafts")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in drafts {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            copy_if_absent(
                &entry.path(),
                &target.join("drafts").join(entry.file_name()),
            )?;
        }
    }
    Ok(())
}

fn select_data_dir(
    profiles: &[PathBuf],
    portable: Option<&Path>,
    writable: impl Fn(&Path) -> bool,
) -> io::Result<Option<PathBuf>> {
    let candidates: Vec<&Path> = profiles
        .iter()
        .map(PathBuf::as_path)
        .chain(portable)
        .collect();
    // Once a fallback has actual records, keep it even if an older copy becomes writable again.
    // Keep readable state available when every candidate is read-only.
    let mut with_data: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|dir| has_data(dir))
        .collect();
    with_data.sort_by_key(|p| {
        std::cmp::Reverse(
            fs::metadata(p.join(FALLBACK_MARKER))
                .and_then(|m| m.modified())
                .ok(),
        )
    });
    let chosen = with_data.iter().copied().find(|p| writable(p)).or_else(|| {
        candidates
            .iter()
            .copied()
            .find(|p| !with_data.contains(p) && writable(p))
    });
    let Some(target) = chosen else {
        return Ok(with_data
            .first()
            .or(candidates.first())
            .map(|p| p.to_path_buf()));
    };
    let selected = Some(target.to_owned());
    let marker = target.join(FALLBACK_MARKER);
    let pending = target.join(".paperripple-migration-pending");
    let legacy = marker.is_file() && fs::read(&marker)? != PROFILE_VERSION;
    if has_data(target) && !legacy && !pending.is_file() {
        return Ok(selected);
    }
    let donor = with_data.iter().copied().find(|p| *p != target);
    if donor.is_none()
        && !pending.is_file()
        && (legacy || candidates.first().copied() == Some(target))
    {
        // An older fallback can still be used while the original profile is unavailable.
        return Ok(selected);
    }
    let _guard = lock_data_file(&target.join("migration.lock"))?;
    if !marker.is_file() || fs::read(&marker)? != PROFILE_VERSION {
        if let Some(source) = donor {
            fs::File::create(&pending)?;
            migrate_user_data(source, target, legacy)?;
        } else if pending.is_file() {
            return Err(io::Error::other(tr("数据迁移尚未完成，源目录暂时不可用。")));
        }
        write_atomic(&marker, PROFILE_VERSION)?;
    }
    if pending.try_exists()? {
        fs::remove_file(pending)?;
    }
    Ok(selected)
}

fn can_write(dir: &Path) -> bool {
    new_temp(dir)
        .and_then(|(file, path)| {
            drop(file);
            fs::remove_file(path)
        })
        .is_ok()
}

fn new_temp(parent: &Path) -> io::Result<(fs::File, PathBuf)> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(parent)?;
    loop {
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temp = parent.join(format!(".write-{}-{sequence}.tmp", std::process::id()));
        match fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)
        {
            Ok(file) => return Ok((file, temp)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

fn copy_if_absent(source: &Path, dest: &Path) -> io::Result<()> {
    if dest.try_exists()? {
        return if dest.is_file() {
            Ok(())
        } else {
            Err(io::Error::other(crate::tr_format!(
                "{} 不是文件",
                "{} is not a file",
                dest.display()
            )))
        };
    }
    let mut source = match fs::File::open(source) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    let (mut out, temp) = new_temp(dest.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let copy = io::copy(&mut source, &mut out).and_then(|_| out.sync_all());
    drop(out);
    // Publish a complete copy only when the destination still does not exist.
    let result = copy.and_then(|_| {
        #[cfg(windows)]
        {
            use windows::{Win32::Storage::FileSystem::MoveFileW, core::HSTRING};
            unsafe { MoveFileW(&HSTRING::from(temp.as_path()), &HSTRING::from(dest)) }
                .map_err(io::Error::other)
        }
        #[cfg(not(windows))]
        {
            fs::hard_link(&temp, dest)
        }
    });
    let _ = fs::remove_file(temp);
    result
}

/// Same-directory temporary files keep each replacement on one filesystem.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (mut file, temp) = new_temp(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let write_result = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = write_result.and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Lock a stable sidecar while the data file itself is atomically replaced.
pub(crate) fn lock_data_file(path: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    // Windows can lock an existing read-only sidecar with a read handle.
    let file = match fs::File::open(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path),
        result => result,
    }?;
    file.lock()?;
    Ok(file)
}

impl Preferences {
    pub fn load() -> Result<Self, String> {
        Self::load_at(&data_dir()?.join("preferences.json"), false)
    }

    fn load_at(path: &Path, recover_invalid: bool) -> Result<Self, String> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let language = env::current_exe()
                    .ok()
                    .map(|exe| crate::i18n::Language::installation_default(&exe))
                    .unwrap_or_default();
                return Ok(Self {
                    language,
                    ..Self::default()
                });
            }
            Err(error) => {
                return Err(crate::tr_format!(
                    "读取设置失败：{error}",
                    "Could not read settings: {error}"
                ));
            }
        };
        let mut prefs: Self = match serde_json::from_slice(&bytes) {
            Ok(value) => value,
            Err(_) if recover_invalid => Self::default(),
            Err(error) => {
                return Err(crate::tr_format!(
                    "设置文件格式错误：{error}",
                    "Invalid settings file: {error}"
                ));
            }
        };
        if crate::update::is_official_feed(&prefs.update_feed) {
            prefs.update_feed = crate::update::default_feed().into();
        }
        if prefs.ui_font.trim().is_empty()
            || prefs.ui_font.len() > 256
            || prefs.ui_font.chars().any(char::is_control)
        {
            prefs.ui_font = "Segoe UI".into();
        }
        prefs.ui_font_size = prefs.ui_font_size.clamp(
            crate::typography::UI_MIN as f32,
            crate::typography::UI_MAX as f32,
        );
        prefs.default_zoom = prefs.default_zoom.clamp(50, 200);
        prefs.pen_color = prefs.pen_color.min(3);
        prefs.signature_slot = prefs.signature_slot.min(2);
        Ok(prefs)
    }

    pub fn update(change: impl FnOnce(&mut Self)) -> Result<Self, String> {
        Self::update_at(&data_dir()?, change)
    }

    fn update_at(directory: &Path, change: impl FnOnce(&mut Self)) -> Result<Self, String> {
        let _lock = lock_data_file(&directory.join("preferences.lock")).map_err(|error| {
            crate::tr_format!("无法锁定设置：{error}", "Could not lock settings: {error}")
        })?;
        let path = directory.join("preferences.json");
        let mut latest = Self::load_at(&path, true)?;
        change(&mut latest);
        let bytes = serde_json::to_vec_pretty(&latest).map_err(|e| e.to_string())?;
        write_atomic(&path, &bytes).map_err(|error| {
            crate::tr_format!("保存设置失败：{error}", "Could not save settings: {error}")
        })?;
        Ok(latest)
    }

    pub fn uses_dark(&self, system_dark: bool) -> bool {
        match self.appearance {
            Appearance::System => system_dark,
            Appearance::Dark => true,
            Appearance::Light => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_repository_feeds_follow_the_installed_edition_and_custom_feeds_stay_selected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        let default_feed = crate::update::default_feed();
        let custom_feed = "https://example.org/updates/manifest.json";
        for (configured, expected) in [
            (
                "https://raw.githubusercontent.com/willimt/PaperRipple/updates/manifest.json",
                default_feed,
            ),
            (
                "https://raw.githubusercontent.com/willimt/PaperRipple/updates/folioferry.json",
                default_feed,
            ),
            (custom_feed, custom_feed),
        ] {
            let prefs = serde_json::json!({ "update_feed": configured });
            fs::write(&path, serde_json::to_vec(&prefs).unwrap()).unwrap();
            assert_eq!(
                Preferences::load_at(&path, false).unwrap().update_feed,
                expected
            );
        }
    }

    #[test]
    fn windows_editing_different_preferences_keep_both_changes() {
        let directory = env::temp_dir().join(format!("folioferry-settings-{}", std::process::id()));
        Preferences::update_at(&directory, |p| *p = Preferences::default()).unwrap();
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|threads| {
            threads.spawn(|| {
                start.wait();
                Preferences::update_at(&directory, |p| p.palette = Palette::Ink).unwrap();
            });
            threads.spawn(|| {
                start.wait();
                Preferences::update_at(&directory, |p| p.default_zoom = 150).unwrap();
            });
        });
        let saved = Preferences::load_at(&directory.join("preferences.json"), false).unwrap();
        assert_eq!(saved.palette, Palette::Ink);
        assert_eq!(saved.default_zoom, 150);
        fs::remove_dir_all(directory).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn inherited_profile_must_match_the_process_user() {
        let account = Path::new(r"C:\Users\Reader");
        assert!(same_profile(
            Some(account),
            Some(Path::new(r"C:\Users\reader"))
        ));
        assert!(!same_profile(
            Some(account),
            Some(Path::new(r"C:\Users\Administrator"))
        ));
        assert!(!same_profile(Some(account), None));
    }

    #[test]
    fn read_only_records_follow_the_writable_fallback_without_overwriting_new_progress() {
        let root = env::temp_dir().join(format!("folioferry-location-{}", std::process::id()));
        let profile = root.join("profile");
        let portable = root.join("portable");
        fs::create_dir_all(&profile).unwrap();
        fs::create_dir_all(&portable).unwrap();
        let profiles = [profile.clone()];
        fs::write(profile.join("session.json"), b"original").unwrap();
        fs::write(profile.join("dictionary.tsv"), b"private word").unwrap();
        assert_eq!(
            select_data_dir(&profiles, Some(&portable), |_| false).unwrap(),
            Some(profile.clone())
        );
        let picked = select_data_dir(&profiles, Some(&portable), |p| p == portable).unwrap();
        assert_eq!(picked.as_deref(), Some(portable.as_path()));
        assert_eq!(
            fs::read(portable.join("session.json")).unwrap(),
            b"original"
        );
        assert_eq!(
            fs::read(portable.join("dictionary.tsv")).unwrap(),
            b"private word"
        );
        fs::write(portable.join("session.json"), b"new progress").unwrap();
        assert_eq!(
            select_data_dir(&profiles, Some(&portable), |_| true).unwrap(),
            Some(portable.clone())
        );
        copy_if_absent(
            &profile.join("session.json"),
            &portable.join("session.json"),
        )
        .unwrap();
        assert_eq!(
            fs::read(portable.join("session.json")).unwrap(),
            b"new progress"
        );
        assert_eq!(fs::read(profile.join("session.json")).unwrap(), b"original");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn low_integrity_uses_the_accounts_low_folder_before_the_portable_drive() {
        let root = env::temp_dir().join(format!("folioferry-locallow-{}", std::process::id()));
        let profile = root.join("Local");
        let low = root.join("LocalLow");
        let portable = root.join("Portable");
        let profiles = [profile.clone(), low.clone()];
        fs::create_dir_all(&profile).unwrap();
        fs::write(profile.join("session.json"), b"saved position").unwrap();
        assert_eq!(
            select_data_dir(&profiles, Some(&portable), |_| true).unwrap(),
            Some(profile.clone())
        );
        assert_eq!(
            select_data_dir(&profiles, Some(&portable), |p| p != profile && can_write(p)).unwrap(),
            Some(low.clone())
        );
        assert_eq!(
            fs::read(low.join("session.json")).unwrap(),
            b"saved position"
        );
        assert!(!portable.exists());
        assert_eq!(
            select_data_dir(&profiles, Some(&portable), |_| true).unwrap(),
            Some(low)
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fallback_copies_drafts_and_signatures_once_and_retries_incomplete_migrations() {
        for legacy in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let old = root.path().join("old");
            let new = root.path().join("new");
            fs::create_dir_all(old.join("drafts")).unwrap();
            fs::write(old.join("drafts/notes"), b"draft").unwrap();
            fs::write(old.join(SIGNATURE_FILES[2]), b"signature").unwrap();
            fs::write(old.join("session.json"), b"old").unwrap();
            fs::create_dir_all(&new).unwrap();
            if legacy {
                fs::write(new.join(FALLBACK_MARKER), b"").unwrap();
                fs::write(new.join("session.json"), b"edited").unwrap();
            }
            let choose = || select_data_dir(std::slice::from_ref(&old), Some(&new), |p| p == new);
            fs::write(new.join("drafts"), b"conflicting file").unwrap();
            assert!(choose().is_err());
            assert_ne!(
                fs::read(new.join(FALLBACK_MARKER)).unwrap_or_default(),
                PROFILE_VERSION
            );
            fs::remove_file(new.join("drafts")).unwrap();
            assert_eq!(choose().unwrap(), Some(new.clone()));
            assert_eq!(fs::read(new.join("drafts/notes")).unwrap(), b"draft");
            assert_eq!(
                fs::read(new.join(SIGNATURE_FILES[2])).unwrap(),
                b"signature"
            );
            assert_eq!(
                fs::read(new.join("session.json")).unwrap(),
                if legacy { &b"edited"[..] } else { &b"old"[..] }
            );
            // A discarded draft must not reappear on the next launch.
            fs::remove_file(new.join("drafts/notes")).unwrap();
            assert_eq!(choose().unwrap(), Some(new.clone()));
            assert!(!new.join("drafts/notes").exists());
        }
    }

    #[test]
    fn lookup_is_opt_in_for_new_and_existing_profiles() {
        assert!(!Preferences::default().lookup_enabled);
        let missing: Preferences = serde_json::from_str(r#"{"default_zoom":125}"#).unwrap();
        assert!(!missing.lookup_enabled);
        let opted_in: Preferences = serde_json::from_str(r#"{"lookup_enabled":true}"#).unwrap();
        assert!(opted_in.lookup_enabled);
    }

    #[test]
    fn text_contrast_defaults_on_and_preserves_an_explicit_opt_out() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("preferences.json");
        fs::write(&file, r#"{"default_zoom":125}"#).unwrap();
        assert!(Preferences::load_at(&file, false).unwrap().enhance_text);
        Preferences::update_at(directory.path(), |p| p.enhance_text = false).unwrap();
        let saved = Preferences::load_at(&file, false).unwrap();
        assert!(!saved.enhance_text);
        assert_eq!(saved.default_zoom, 125);
    }

    #[test]
    fn existing_preferences_enable_reading_history_by_default() {
        let old: Preferences =
            serde_json::from_str(r#"{"default_zoom":125,"lookup_enabled":true}"#).unwrap();
        assert!(old.remember_position && old.restore_on_startup);
        assert_eq!(old.default_zoom, 125);
        assert_eq!(old.ui_font, "Segoe UI");
        assert_eq!(old.ui_font_size, 10.);
        assert!(old.lookup_enabled);
        assert_eq!(old.highlight_color, HighlightColor::Yellow);
    }

    #[test]
    fn clean_installs_use_the_new_profile_and_existing_installs_keep_their_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let new = root.join("FolioFerry");
        let old = root.join("PaperRipple");
        assert_eq!(profile_directory(root.to_path_buf()), new);
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("session.json"), b"old tabs").unwrap();
        assert_eq!(profile_directory(root.to_path_buf()), old);
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("session.json"), b"current tabs").unwrap();
        assert_eq!(profile_directory(root.to_path_buf()), new);
    }
}
