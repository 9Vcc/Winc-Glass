//! 应用内更新：从 GitHub 或 CNB 的 JSON 清单检查新版本，下载核对后安装。其他安装方式
//! （Windows 便携版）同样检查，找到新版本时只提醒，由下载页或包管理器取得（[`Delivery`]）。
//!
//! 更新清单地址和 Ed25519 公钥可在构建时由 `WINC_UPDATE_GITHUB_MANIFEST`、
//! `WINC_UPDATE_CNB_REPO`、`WINC_UPDATE_CNB_MANIFEST`、`WINC_UPDATE_PUBLIC_KEY` 给出；公钥
//! 存在才启用。应用在启动后 [`FIRST_CHECK`]、之后每隔 [`CHECK_INTERVAL`] 检查一次，按
//! `update.source` 选择来源。用户选择状态栏的提示后才下载（[`install`]），核对长度、SHA-256
//! 和签名后提示重新启动（[`restart`]）。

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
use winc_config::{Json, UpdateSource};
use winc_i18n::t;

use crate::web::{Failure, curl, fetch, wget};
use crate::winc::UpdateState;
use installer as platform;
pub(crate) use installer::system_powershell;

/// 启动后第一次检查前的等待时间。
///
/// 该时长覆盖打开窗口与恢复标签的耗时，避免检查与启动阶段争用网络和线程。
const FIRST_CHECK: Duration = Duration::from_secs(5);
/// 两次检查之间的间隔：86 400 秒，即 24 小时。
///
/// 该值决定了更新提示的最长延迟；按天更新即可满足发布节奏。
const CHECK_INTERVAL: Duration = Duration::from_secs(86_400);
/// 等待下一次检查期间查看系统时间的间隔（10 分钟）。
///
/// 该值决定电脑从睡眠中恢复后最迟多久补上到期的检查；每次只读一次时钟。
const CHECK_POLL: Duration = Duration::from_secs(600);
/// 请求更新清单的等待上限（秒）。
///
/// 超过该时长仍未返回时按检查失败处理。
const FEED_TIMEOUT: u64 = 15;
/// 更新清单文件的大小上限（字节）。
///
/// 清单只有几百字节；限制大小，避免下载到意外的巨大内容。
const MANIFEST_LIMIT: u64 = 1024 * 1024;
/// 下载时读取已下载大小的间隔。
///
/// 取 200 毫秒：进度每秒更新五次，看起来是连续的，读取文件大小的开销可以忽略。
const PROGRESS_POLL: Duration = Duration::from_millis(200);
/// 下载更新包的等待上限（秒）。
///
/// 超过该时长仍未返回时按下载失败处理；该时长按慢速网络下传输完整个安装包留出余量。
const DOWNLOAD_TIMEOUT: u64 = 1800;
/// GitHub 更新清单的默认地址：最新正式 Release 的 `update-windows.json`。
const GITHUB_MANIFEST: &str =
    "https://github.com/9Vcc/Winc-Glass/releases/latest/download/update-windows.json";
/// CNB 更新仓库的默认名称。
const CNB_REPO: &str = "MR9vcc/WincGlass-Updater";
/// 清单中本平台更新包所用的文件名。
const MANIFEST_FILE: &str = "update-windows.json";
/// 自动测速选出的来源在进程内保留的时间（秒）。
///
/// 更新检查每天一次，打开更新日志或下载远端服务进程时复用最近一次结果，避免重复测速。
const SOURCE_CACHE: Duration = Duration::from_secs(600);

/// 更新清单中的一个更新包。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// 版本号，如 `0.1.369`。
    pub version: String,
    /// 下载地址。
    pub url: String,
    /// 文件大小（字节）。
    pub length: u64,
    /// 整个文件的 SHA-256，小写十六进制。
    pub sha256: String,
    /// 整个文件的 Ed25519 签名。
    pub signature: [u8; 64],
}

/// 应用交给更新器的回调，可在任意线程调用。
struct Hooks {
    /// 通知应用找到的新版本号；没有新版本时为 `None`，应用据此撤下提示。
    found: Box<dyn Fn(Option<String>) + Send + Sync>,
    /// 通知应用更新状态的变化。
    state: Box<dyn Fn(UpdateState) + Send + Sync>,
}

/// 找到新版本以后怎样取得它。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// 由应用下载、核对后安装：Windows 的 NSIS 和 MSI 安装包。
    Install,
    /// 由 pacman 从 Winc 的软件源更新：Arch 包。
    Pacman,
    /// 由 Scoop 更新：Scoop 装的 Windows 便携版。
    Scoop,
    /// 只提醒，从下载页取得：Windows 便携版等。
    Download,
}

/// 启用后的更新器。
struct Updater {
    /// 核对签名用的公钥。
    key: VerifyingKey,
    /// 由应用自己更新的安装路径：安装包安装的 `winc.exe`；其他安装方式为 `None`，只提醒。
    target: Option<PathBuf>,
    /// 找到新版本以后怎样取得它。
    delivery: Delivery,
    hooks: Hooks,
}

/// 更新器进行中的任务与已找到的更新包。
#[derive(Default)]
struct Work {
    /// 是否有检查或下载正在进行；同一时间只进行一项任务。
    busy: bool,
    /// 上次检查找到的更新包。
    item: Option<Item>,
    /// 已核对签名、等待进程退出后运行的安装包。
    ready: Option<PathBuf>,
    /// 更新来源切换的代数：切换来源后，旧来源开始的任务不再写入结果或通知应用。
    epoch: u64,
}

static UPDATER: OnceLock<Updater> = OnceLock::new();
static WORK: Mutex<Work> = Mutex::new(Work {
    busy: false,
    item: None,
    ready: None,
    epoch: 0,
});
/// 进程退出后是否启动新版本：由 [`restart`] 置位，由 [`cancel_restart`] 清除。
static RELAUNCH: AtomicBool = AtomicBool::new(false);
/// 最近一次自动测速选出的更新来源和测速时刻。
static PREFERRED: Mutex<Option<(UpdateSource, Instant)>> = Mutex::new(None);

/// 返回是否启用了更新检查。
///
/// 构建时给出了公钥时启用；当前安装不由应用自己更新时只提醒（[`Delivery`]）。
///
/// `tick` 在启动后 [`FIRST_CHECK`]、之后每隔 [`CHECK_INTERVAL`] 在后台线程上调用。
/// 是否调用 [`check`] 由应用按设置决定。
pub fn start(
    found: impl Fn(Option<String>) + Send + Sync + 'static,
    state: impl Fn(UpdateState) + Send + Sync + 'static,
    tick: impl Fn() + Send + 'static,
) -> bool {
    let Some(key) = option_env!("WINC_UPDATE_PUBLIC_KEY").and_then(public_key) else {
        return false;
    };
    let target = platform::locate();
    let delivery = match &target {
        Some(_) => Delivery::Install,
        None if from_pacman() => Delivery::Pacman,
        None if std::env::current_exe().is_ok_and(|exe| from_scoop(&exe)) => Delivery::Scoop,
        None => Delivery::Download,
    };
    let hooks = Hooks {
        found: Box::new(found),
        state: Box::new(state),
    };
    let updater = Updater {
        key,
        target,
        delivery,
        hooks,
    };
    if UPDATER.set(updater).is_err() {
        return true;
    }
    if let Some(error) = platform::take_last_error() {
        report(UpdateState::InstallFailed(error));
    } else {
        report(UpdateState::Idle);
    }
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            tick();
            // 按系统时间计：线程的休眠不计入电脑睡眠的时间，每天合盖的电脑上休眠 24 小时实际
            // 历时数天。
            let checked = std::time::SystemTime::now();
            while checked
                .elapsed()
                .is_ok_and(|passed| passed < CHECK_INTERVAL)
            {
                std::thread::sleep(CHECK_POLL);
            }
        }
    });
    true
}

/// 找到新版本以后怎样取得它；没有启用更新检查时返回 `None`。
pub fn delivery() -> Option<Delivery> {
    UPDATER.get().map(|updater| updater.delivery)
}

/// 是否由 Arch 的 pacman 安装：程序是 `/usr/bin/winc`，pacman 的本地数据库里有 winc 包。
#[allow(
    clippy::disallowed_methods,
    reason = "只访问本机：程序自身和 pacman 的数据库在本机"
)]
pub(crate) fn from_pacman() -> bool {
    false
        && std::env::current_exe().is_ok_and(|exe| exe == Path::new("/usr/bin/winc"))
        && std::fs::read_dir("/var/lib/pacman/local").is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with("winc-"))
        })
}

/// 程序 `exe` 是否由 Scoop 安装：Scoop 在所装程序的目录里留下安装记录，新版叫
/// `scoop-install.json`，旧版叫 `install.json` 和 `manifest.json`。
#[allow(clippy::disallowed_methods, reason = "只访问本机：程序自身所在的目录")]
pub(crate) fn from_scoop(exe: &Path) -> bool {
    let Some(dir) = exe.parent() else {
        return false;
    };
    let has = |name: &str| dir.join(name).is_file();
    has("scoop-install.json") || (has("install.json") && has("manifest.json"))
}

/// 在后台按 `source` 检查更新。
pub fn check(source: UpdateSource) {
    let Some(updater) = UPDATER.get() else {
        return;
    };
    // 已有核对过的更新在等重新启动：不再检查，否则状态退回「发现新版本」，提示随之消失。
    if work(|w| w.ready.is_some()) {
        return;
    }
    let Some(epoch) = begin() else {
        return;
    };
    report(UpdateState::Checking);
    std::thread::spawn(move || {
        // `Err` 是请求或清单格式的原因；`Ok(None)` 表示没有更新的版本。
        let fetched = match source {
            UpdateSource::Auto => fetch_auto_manifest().map(|(_, bytes)| bytes),
            source => fetch(&manifest_url(source), FEED_TIMEOUT, Some(MANIFEST_LIMIT)),
        };
        let newer = fetched
            .and_then(|bytes| String::from_utf8(bytes).map_err(|_| Failure::Invalid))
            .map(|text| {
                newest(&text, std::env::consts::ARCH)
                    .filter(|item| newer(&item.version, winc_version::VERSION))
            });
        let current = work(|w| {
            w.busy = false;
            if w.epoch != epoch {
                return false;
            }
            if let Ok(found) = &newer {
                w.item.clone_from(found);
            }
            true
        });
        if !current {
            return;
        }
        match newer {
            Err(failure) => report(UpdateState::Failed(Some(failure))),
            Ok(None) => {
                (updater.hooks.found)(None);
                report(UpdateState::Latest);
            }
            Ok(Some(item)) => {
                (updater.hooks.found)(Some(item.version.clone()));
                report(UpdateState::Found(item.version));
            }
        }
    });
}

/// 清除上次找到的更新包和已经准备好的更新，并把状态改回未检查。
///
/// 切换更新来源后调用：旧来源找到的更新包不再使用，正在进行的旧来源任务结果也丢弃。
pub fn reset() {
    work(|w| {
        w.epoch = w.epoch.wrapping_add(1);
        w.item = None;
        w.ready = None;
    });
    report(UpdateState::Idle);
}

/// 在后台下载上次检查找到的更新包，核对后准备安装。
///
/// 成功后状态为 [`UpdateState::Ready`]。没有找到过更新包、已有检查或下载在进行、当前安装不由
/// 应用自己更新时不执行任何操作。
pub fn install(source: UpdateSource) {
    let Some(updater) = UPDATER.get() else {
        return;
    };
    let Some(target) = &updater.target else {
        return;
    };
    let Some(item) = work(|w| w.item.clone()) else {
        // 上次退出安装失败后刚重启时，当前进程尚未检查过 appcast；点「重试」时先重新检查。
        check(source);
        return;
    };
    // 已经准备好的更新不重新下载：退出时运行的是那份核对过的文件。
    if work(|w| w.ready.is_some()) {
        return;
    }
    let Some(epoch) = begin() else {
        return;
    };
    report(UpdateState::Downloading(item.version.clone(), 0));
    std::thread::spawn(move || {
        // 百分比变了才通知应用，每次通知都会重画各个窗口。
        let shown = std::cell::Cell::new(0);
        let progress = |percent: u8| {
            if percent != shown.replace(percent) {
                report(UpdateState::Downloading(item.version.clone(), percent));
            }
        };
        let result = platform::prepare(&item, target, &updater.key, &progress);
        let current = work(|w| {
            w.busy = false;
            if w.epoch != epoch {
                return false;
            }
            if let Ok(program) = &result {
                w.ready = Some(program.clone());
            }
            true
        });
        if !current {
            return;
        }
        match result {
            Ok(_) => report(UpdateState::Ready(item.version)),
            Err(e) => {
                eprintln!("winc: 无法安装更新 {}：{e}", item.version);
                report(UpdateState::InstallFailed(e));
            }
        }
    });
}

/// 要求进程退出后启动新版本；调用方随后正常退出。
pub fn restart() {
    RELAUNCH.store(true, Ordering::Relaxed);
}

/// 清除退出后启动新版本的要求。
pub fn cancel_restart() {
    RELAUNCH.store(false, Ordering::Relaxed);
}

/// 事件循环结束、进程退出前调用：把准备好的更新交给 `platform::after_exit`。
/// 该函数在要求过重新启动时于本进程结束后启动新版本；返回是否会启动新版本。
pub fn after_exit() -> bool {
    let Some(program) = work(|w| w.ready.take()) else {
        return false;
    };
    let relaunch = RELAUNCH.load(Ordering::Relaxed);
    platform::after_exit(&program, relaunch)
}

/// 调用应用注册的回调，通知更新状态的变化。
fn report(state: UpdateState) {
    if let Some(updater) = UPDATER.get() {
        (updater.hooks.state)(state);
    }
}

/// 持有 [`WORK`] 锁执行 `f`；锁中毒时取回内部数据继续执行。
fn work<T>(f: impl FnOnce(&mut Work) -> T) -> T {
    f(&mut WORK.lock().unwrap_or_else(PoisonError::into_inner))
}

/// 标记开始一项任务并返回当前来源代数；已有任务在进行时返回 `None`。
fn begin() -> Option<u64> {
    work(|w| {
        if w.busy {
            return None;
        }
        w.busy = true;
        Some(w.epoch)
    })
}

/// 构建时指定的 CNB 更新仓库（`group/repo`）。
pub(crate) fn cnb_repo() -> &'static str {
    option_env!("WINC_UPDATE_CNB_REPO")
        .map(str::trim)
        .filter(|repo| !repo.is_empty())
        .unwrap_or(CNB_REPO)
}

/// 从 `source` 检查更新时读取的清单地址。
pub(crate) fn manifest_url(source: UpdateSource) -> String {
    let github = option_env!("WINC_UPDATE_GITHUB_MANIFEST")
        .map(str::trim)
        .filter(|url| !url.is_empty());
    let cnb = option_env!("WINC_UPDATE_CNB_MANIFEST")
        .map(str::trim)
        .filter(|url| !url.is_empty());
    manifest_url_for(source, github, cnb_repo(), cnb)
}

/// [`manifest_url`] 的纯函数形式，供测试和构建变量覆盖使用。
fn manifest_url_for(
    source: UpdateSource,
    github: Option<&str>,
    cnb_repo: &str,
    cnb: Option<&str>,
) -> String {
    match source {
        UpdateSource::Auto | UpdateSource::GitHub => github.unwrap_or(GITHUB_MANIFEST).to_owned(),
        UpdateSource::Cnb => cnb.map(str::to_owned).unwrap_or_else(|| {
            format!("https://cnb.cool/{cnb_repo}/-/git/raw/main/{MANIFEST_FILE}")
        }),
    }
}

/// 版本 `version` 的文件 `file` 在 `source` 上的下载地址。
pub(crate) fn download_url(source: UpdateSource, version: &str, file: &str) -> String {
    download_url_for(cached_source(source), cnb_repo(), version, file)
}

/// [`download_url`] 的纯函数形式，供测试和构建变量覆盖使用。
fn download_url_for(source: UpdateSource, cnb_repo: &str, version: &str, file: &str) -> String {
    match source {
        UpdateSource::Auto | UpdateSource::GitHub => {
            format!("https://github.com/9Vcc/Winc-Glass/releases/download/v{version}/{file}")
        }
        UpdateSource::Cnb => {
            format!("https://cnb.cool/{cnb_repo}/-/releases/download/v{version}/{file}")
        }
    }
}

/// 返回实际使用的更新来源：自动选择时并发测试两个清单的响应速度，选用更快的可用来源。
pub(crate) fn resolve_source(source: UpdateSource) -> UpdateSource {
    match source {
        UpdateSource::Auto => {
            if let Some(chosen) = cached_preferred(true) {
                return chosen;
            }
            match fetch_auto_manifest() {
                Ok((chosen, _)) => chosen,
                Err(_) => UpdateSource::GitHub,
            }
        }
        source => source,
    }
}

/// 不访问网络，返回最近一次自动测速的结果；尚未测速时按 GitHub 处理。
pub(crate) fn cached_source(source: UpdateSource) -> UpdateSource {
    match source {
        UpdateSource::Auto => cached_preferred(false).unwrap_or(UpdateSource::GitHub),
        source => source,
    }
}

/// 返回缓存的自动测速结果；`fresh` 为真时忽略过期结果。
fn cached_preferred(fresh: bool) -> Option<UpdateSource> {
    let preferred = PREFERRED.lock().unwrap_or_else(PoisonError::into_inner);
    let (chosen, at) = (*preferred)?;
    (!fresh || at.elapsed() < SOURCE_CACHE).then_some(chosen)
}

/// 记下自动测速选出的来源。
fn remember_source(source: UpdateSource) {
    *PREFERRED.lock().unwrap_or_else(PoisonError::into_inner) = Some((source, Instant::now()));
}

/// 并发请求 GitHub 和 CNB 的清单，返回较快成功的来源和内容；两者都失败时返回 GitHub 的错误。
fn fetch_auto_manifest() -> Result<(UpdateSource, Vec<u8>), Failure> {
    let probe = |source| {
        let start = Instant::now();
        fetch(&manifest_url(source), FEED_TIMEOUT, Some(MANIFEST_LIMIT))
            .map(|bytes| (bytes, start.elapsed()))
    };
    let failed = || Err(Failure::Other("probe failed".into()));
    let (github, cnb) = std::thread::scope(|scope| {
        let github = scope.spawn(|| probe(UpdateSource::GitHub));
        let cnb = scope.spawn(|| probe(UpdateSource::Cnb));
        (
            github.join().unwrap_or_else(|_| failed()),
            cnb.join().unwrap_or_else(|_| failed()),
        )
    });
    let (chosen, bytes) = choose_fastest(github, cnb)?;
    remember_source(chosen);
    Ok((chosen, bytes))
}

/// 从两个测速结果中选出来源：两者都成功时取较快者，只有一个成功时取可用的那个。
fn choose_fastest(
    github: Result<(Vec<u8>, Duration), Failure>,
    cnb: Result<(Vec<u8>, Duration), Failure>,
) -> Result<(UpdateSource, Vec<u8>), Failure> {
    match (github, cnb) {
        (Ok((github, github_time)), Ok((cnb, cnb_time))) => {
            if github_time <= cnb_time {
                Ok((UpdateSource::GitHub, github))
            } else {
                Ok((UpdateSource::Cnb, cnb))
            }
        }
        (Ok((github, _)), Err(_)) => Ok((UpdateSource::GitHub, github)),
        (Err(_), Ok((cnb, _))) => Ok((UpdateSource::Cnb, cnb)),
        (Err(error), Err(_)) => Err(error),
    }
}

/// 更新来源对应的 Release 列表页地址。
pub(crate) fn releases_page(source: UpdateSource) -> String {
    match cached_source(source) {
        UpdateSource::Cnb => format!("https://cnb.cool/{}/-/releases", cnb_repo()),
        _ => "https://github.com/9Vcc/Winc-Glass/releases".to_owned(),
    }
}

/// 更新来源对应的最新下载页地址。
pub(crate) fn downloads_page(source: UpdateSource) -> String {
    match cached_source(source) {
        UpdateSource::Cnb => format!("https://cnb.cool/{}/-/releases", cnb_repo()),
        _ => "https://github.com/9Vcc/Winc-Glass/releases/latest".to_owned(),
    }
}

/// 由 base64 编码的 32 字节公钥得出 [`VerifyingKey`]。
fn public_key(base64: &str) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = decode_base64(base64)?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

/// 解码标准 base64，允许 `=` 补齐并忽略空白。
///
/// 出现其他字符时返回 `None`。
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = acc << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// 把 `url` 下载到 `path`：优先使用 `curl`，未安装时使用 `wget`。
///
/// 下载期间每隔 [`PROGRESS_POLL`] 按 `path` 的大小与预期的 `length`（字节）算出已下载的百分比，
/// 交给 `progress`。
///
/// # Errors
///
/// 命令无法运行或下载失败时返回给用户看的原因。
fn download(url: &str, path: &Path, length: u64, progress: &dyn Fn(u8)) -> Result<(), String> {
    let timeout = DOWNLOAD_TIMEOUT.to_string();
    let mut curl = curl();
    let proxied = winc_editor::proxy::configured(&curl);
    let curl = curl
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--max-time", &timeout, "--output"])
        .arg(path)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let (child, wget) = match curl {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let child = wget()
                .args(["--quiet", "--timeout", &timeout, "--output-document"])
                .arg(path)
                .arg(url)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| t!("settings-updates-error-tool", error = e.to_string()))?;
            (child, true)
        }
        result => {
            let failed = |e: io::Error| t!("settings-updates-error-tool", error = e.to_string());
            (result.map_err(failed)?, false)
        }
    };
    let output = watch(child, path, length, progress).map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(crate::web::failure(&output, wget, proxied).message())
}

/// 等下载命令 `child` 结束，期间按 `path` 的大小报告进度（见 [`download`]），返回命令的输出。
///
/// 两个命令都只在出错时写标准错误，内容很少，结束前不读也不会写满管道。
#[allow(clippy::disallowed_methods, reason = "只访问本机：更新包下载到本机")]
fn watch(
    mut child: Child,
    path: &Path,
    length: u64,
    progress: &dyn Fn(u8),
) -> io::Result<std::process::Output> {
    while child.try_wait()?.is_none() {
        let done = std::fs::metadata(path).map_or(0, |m| m.len());
        progress(percent(done, length));
        std::thread::sleep(PROGRESS_POLL);
    }
    child.wait_with_output()
}

/// 已下载 `done` 字节、共 `length` 字节时的百分比，0 到 100；`length` 为 0 时为 0。
pub(crate) fn percent(done: u64, length: u64) -> u8 {
    if length == 0 {
        return 0;
    }
    u8::try_from(done.min(length) * 100 / length).unwrap_or(100)
}

/// 返回 `bytes` 的 SHA-256，小写十六进制。
fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// 核对下载的内容：长度、SHA-256 与清单中的一致，且签名由 `key` 对应的私钥签出。
///
/// # Errors
///
/// 长度、校验和或签名不符时返回错误信息。
fn verify(item: &Item, bytes: &[u8], key: &VerifyingKey) -> Result<(), String> {
    if bytes.len() as u64 != item.length {
        return Err(t!(
            "settings-updates-error-size",
            expected = item.length as usize,
            actual = bytes.len()
        ));
    }
    if sha256_hex(bytes) != item.sha256 {
        return Err(t!("settings-updates-error-checksum").to_owned());
    }
    key.verify_strict(bytes, &Signature::from_bytes(&item.signature))
        .map_err(|_| t!("settings-updates-error-signature").to_owned())
}

/// 无法写入更新包存放的目录 `dir` 时给用户看的原因。
fn cannot_write(dir: &Path, error: &io::Error) -> String {
    let path = dir.display().to_string();
    t!(
        "settings-updates-error-write",
        path = path,
        error = error.to_string()
    )
}

/// 清单中本机架构 `arch` 对应的平台键：`windows-x64` 或 `windows-arm64`。
fn platform_key(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("windows-x64"),
        "aarch64" => Some("windows-arm64"),
        _ => None,
    }
}

/// 把清单中的 SHA-256 规范为小写 64 位十六进制；格式不对时返回 `None`。
fn normalize_sha256(text: &str) -> Option<String> {
    let text = text.trim();
    (text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| text.to_ascii_lowercase())
}

/// 从清单 `manifest` 中取出本机架构 `arch`（如 `x86_64`）和安装类型对应的更新包。
///
/// 平台键为 `windows-x64` 或 `windows-arm64`，安装类型键为 `nsis` 或 `msi`。没有安装类型
/// （便携版）时任取第一个安装包，只用来提醒有新版本。格式不符合时返回 `None`。
fn parse_manifest(manifest: &str, arch: &str, installer: Option<&str>) -> Option<Item> {
    let root = Json::parse(manifest)?;
    let version = root.get("version")?.as_str()?.trim();
    if version.is_empty() {
        return None;
    }
    let platform = platform_key(arch)?;
    let packages = root.get("platforms")?.get(platform)?;
    let package = match installer {
        Some(kind) => packages.get(kind)?,
        None => ["nsis", "msi"]
            .into_iter()
            .find_map(|kind| packages.get(kind))?,
    };
    let url = package.get("url")?.as_str()?;
    if url.trim().is_empty() {
        return None;
    }
    let length = package.get("length")?.as_number()?;
    if !length.is_finite()
        || length < 0.0
        || length.fract() != 0.0
        || length > 9_007_199_254_740_992.0
    {
        return None;
    }
    let sha256 = normalize_sha256(package.get("sha256")?.as_str()?)?;
    let signature_text = package.get("signature")?.as_str()?;
    let signature: [u8; 64] = decode_base64(signature_text)?.try_into().ok()?;
    Some(Item {
        version: version.to_owned(),
        url: url.to_owned(),
        length: length as u64,
        sha256,
        signature,
    })
}

/// 返回清单中本机架构 `arch` 和当前安装方式的更新包。
///
/// 没有匹配的更新包或格式不符合时返回 `None`。
pub fn newest(manifest: &str, arch: &str) -> Option<Item> {
    let installer = platform::current_kind().map(|kind| kind.name());
    parse_manifest(manifest, arch, installer)
}

/// 判断 `version` 是否比 `current` 新，比较包含 `SemVer` 预发布优先级。
pub fn newer(version: &str, current: &str) -> bool {
    winc_config::compare_versions(version, current).is_gt()
}

/// 是否由安装程序装在当前用户之下（NSIS 安装包）；MSI 装在全机之下，便携版没有安装。
pub(crate) fn installed_per_user() -> bool {
    matches!(installer::current_kind(), Some(installer::Kind::Nsis))
}

/// 返回主程序旁的安装包类型名称（`nsis` / `msi`）；便携版返回 `None`。
pub(crate) fn installer_kind(exe: &Path) -> Option<&'static str> {
    installer::kind_at(exe).map(installer::Kind::name)
}

mod installer;
#[cfg(test)]
mod tests;
