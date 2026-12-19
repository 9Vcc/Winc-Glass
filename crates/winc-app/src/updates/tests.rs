//! 应用内更新的测试：JSON 清单的读取与选包、版本比较、更新地址，以及下载、核对和替换
//! （用 `file://` 地址，不连网）。

use ed25519_dalek::{Signer, SigningKey};
use winc_i18n::t;

use super::*;

/// 测试用的签名密钥。
fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

/// 标准 base64 编码（测试中生成清单用）。
fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n =
            chunk.iter().fold(0u32, |acc, &b| acc << 8 | u32::from(b)) << (8 * (3 - chunk.len()));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `path` 的 `file://` 地址：Windows 上为 `file:///C:/…`。
pub(super) fn file_url(path: &Path) -> String {
    let path = path.display().to_string().replace('\\', "/");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

/// 有没有 `curl`：下载类的测试要用它，没有时跳过这些测试。
pub(super) fn has_curl() -> bool {
    crate::web::command("curl")
        .arg("--version")
        .output()
        .is_ok()
}

/// 清单中的一个安装包条目。
fn package_json(url: &str, bytes: &[u8], key: &SigningKey) -> String {
    format!(
        r#"{{"url":"{url}","length":{},"sha256":"{}","signature":"{}"}}"#,
        bytes.len(),
        sha256_hex(bytes),
        encode_base64(&key.sign(bytes).to_bytes())
    )
}

/// 测试用清单：x64 有 NSIS 和 MSI，arm64 只有 NSIS。
fn manifest(key: &SigningKey) -> String {
    format!(
        r#"{{
  "version": "0.3.799",
  "page": "https://github.com/9Vcc/Winc-Glass/releases/tag/v0.3.799",
  "pub_date": "2026-12-19T00:00:00Z",
  "platforms": {{
    "windows-x64": {{
      "nsis": {},
      "msi": {}
    }},
    "windows-arm64": {{
      "nsis": {}
    }}
  }}
}}"#,
        package_json("https://x/setup.exe", b"x64 nsis", key),
        package_json("https://x/setup.msi", b"x64 msi!", key),
        package_json("https://x/arm.exe", b"arm", key),
    )
}

#[test]
fn the_manifest_selects_the_package_for_this_architecture_and_installer() {
    let key = signing_key();
    let manifest = manifest(&key);
    let nsis = parse_manifest(&manifest, "x86_64", Some("nsis")).unwrap();
    assert_eq!(
        (
            nsis.version.as_str(),
            nsis.url.as_str(),
            nsis.length,
            nsis.sha256.as_str()
        ),
        (
            "0.3.799",
            "https://x/setup.exe",
            b"x64 nsis".len() as u64,
            sha256_hex(b"x64 nsis").as_str()
        )
    );
    assert_eq!(nsis.signature, key.sign(b"x64 nsis").to_bytes());
    let msi = parse_manifest(&manifest, "x86_64", Some("msi")).unwrap();
    assert_eq!(msi.url, "https://x/setup.msi");
    assert_eq!(
        parse_manifest(&manifest, "aarch64", Some("nsis"))
            .unwrap()
            .url,
        "https://x/arm.exe"
    );
    // 便携版没有安装类型，任取一个安装包只用来提醒版本。
    assert_eq!(
        parse_manifest(&manifest, "x86_64", None).unwrap().url,
        "https://x/setup.exe"
    );
    assert_eq!(parse_manifest(&manifest, "aarch64", Some("msi")), None);
    assert_eq!(parse_manifest(&manifest, "riscv64", Some("nsis")), None);
    assert_eq!(newest(&manifest, "x86_64").unwrap().version, "0.3.799");
}

#[test]
fn malformed_or_incomplete_manifests_are_rejected() {
    let key = signing_key();
    let sig = encode_base64(&key.sign(b"data").to_bytes());
    let sha = sha256_hex(b"data");
    let with_package = |package: &str| {
        format!(r#"{{"version":"1.0.0","platforms":{{"windows-x64":{{"nsis":{package}}}}}}}"#)
    };
    assert_eq!(parse_manifest("not json", "x86_64", Some("nsis")), None);
    assert_eq!(parse_manifest("{}", "x86_64", Some("nsis")), None);
    assert_eq!(
        parse_manifest(
            &with_package(&format!(
                r#"{{"url":"https://x","length":4,"sha256":"{sha}","signature":"{sig}"}}"#
            )),
            "x86_64",
            Some("nsis")
        )
        .unwrap()
        .length,
        4
    );
    // 校验和不是 64 位十六进制、签名长度不对、长度不是非负整数、没有地址：都不算。
    for package in [
        format!(r#"{{"url":"https://x","length":4,"sha256":"abc","signature":"{sig}"}}"#),
        format!(
            r#"{{"url":"https://x","length":4,"sha256":"{}","signature":"{}"}}"#,
            "z".repeat(64),
            sig
        ),
        format!(
            r#"{{"url":"https://x","length":4,"sha256":"{sha}","signature":"{}"}}"#,
            encode_base64(&[1; 8])
        ),
        format!(r#"{{"url":"https://x","length":-1,"sha256":"{sha}","signature":"{sig}"}}"#),
        format!(r#"{{"url":"https://x","length":4.5,"sha256":"{sha}","signature":"{sig}"}}"#),
        format!(r#"{{"url":"","length":4,"sha256":"{sha}","signature":"{sig}"}}"#),
        format!(r#"{{"length":4,"sha256":"{sha}","signature":"{sig}"}}"#),
    ] {
        assert_eq!(
            parse_manifest(&with_package(&package), "x86_64", Some("nsis")),
            None,
            "{package}"
        );
    }
    // 清单没有对应平台或安装类型。
    let manifest = with_package(&format!(
        r#"{{"url":"https://x","length":4,"sha256":"{sha}","signature":"{sig}"}}"#
    ));
    assert_eq!(parse_manifest(&manifest, "aarch64", Some("nsis")), None);
    assert_eq!(parse_manifest(&manifest, "x86_64", Some("msi")), None);
}

#[test]
fn verify_checks_size_checksum_and_signature() {
    let key = signing_key();
    let bytes = b"new installer bytes";
    let mut item = Item {
        version: "9.9.9".into(),
        url: "https://x".into(),
        length: bytes.len() as u64,
        sha256: sha256_hex(bytes),
        signature: key.sign(bytes).to_bytes(),
    };
    let verifying = key.verifying_key();
    assert_eq!(verify(&item, bytes, &verifying), Ok(()));

    // 长度不对。
    assert_eq!(
        verify(&item, b"short", &verifying),
        Err(t!(
            "settings-updates-error-size",
            expected = item.length as usize,
            actual = 5usize
        )
        .to_string())
    );
    // 同样长度但内容不同：校验和不符。
    let changed = b"new installer bytez";
    assert_eq!(changed.len(), bytes.len());
    assert_eq!(
        verify(&item, changed, &verifying),
        Err(t!("settings-updates-error-checksum").to_string())
    );
    // 清单中的校验和不对。
    item.sha256 = sha256_hex(b"other");
    assert_eq!(
        verify(&item, bytes, &verifying),
        Err(t!("settings-updates-error-checksum").to_string())
    );
    // 校验和对、签名不对。
    item.sha256 = sha256_hex(bytes);
    let other = SigningKey::from_bytes(&[9; 32]).verifying_key();
    assert_eq!(
        verify(&item, bytes, &other),
        Err(t!("settings-updates-error-signature").to_string())
    );
    item.signature = [0; 64];
    assert_eq!(
        verify(&item, bytes, &verifying),
        Err(t!("settings-updates-error-signature").to_string())
    );
}

#[test]
fn urls_follow_the_update_source() {
    let defaults = (
        "https://github.com/9Vcc/Winc-Glass/releases/latest/download/update-windows.json",
        "https://cnb.cool/MR9vcc/WincGlass-Updater/-/git/raw/main/update-windows.json",
    );
    assert_eq!(
        manifest_url_for(UpdateSource::Auto, None, CNB_REPO, None),
        defaults.0
    );
    assert_eq!(
        manifest_url_for(UpdateSource::GitHub, None, CNB_REPO, None),
        defaults.0
    );
    assert_eq!(
        manifest_url_for(UpdateSource::Cnb, None, CNB_REPO, None),
        defaults.1
    );
    assert_eq!(
        manifest_url_for(
            UpdateSource::GitHub,
            Some("https://example.test/github.json"),
            CNB_REPO,
            Some("https://example.test/cnb.json")
        ),
        "https://example.test/github.json"
    );
    assert_eq!(
        manifest_url_for(
            UpdateSource::Cnb,
            Some("https://example.test/github.json"),
            "group/repo",
            Some("https://example.test/cnb.json")
        ),
        "https://example.test/cnb.json"
    );
    assert_eq!(
        manifest_url_for(UpdateSource::Cnb, None, "group/repo", None),
        "https://cnb.cool/group/repo/-/git/raw/main/update-windows.json"
    );
    assert_eq!(
        download_url_for(
            UpdateSource::GitHub,
            CNB_REPO,
            "0.3.798",
            "Winc-0.3.798-windows-x64-setup.exe"
        ),
        "https://github.com/9Vcc/Winc-Glass/releases/download/v0.3.798/Winc-0.3.798-windows-x64-setup.exe"
    );
    assert_eq!(
        download_url_for(
            UpdateSource::Auto,
            CNB_REPO,
            "0.3.798",
            "Winc-0.3.798-windows-x64-setup.exe"
        ),
        "https://github.com/9Vcc/Winc-Glass/releases/download/v0.3.798/Winc-0.3.798-windows-x64-setup.exe"
    );
    assert_eq!(
        download_url_for(
            UpdateSource::Cnb,
            "group/repo",
            "0.3.798",
            "Winc-0.3.798-windows-x64-setup.exe"
        ),
        "https://cnb.cool/group/repo/-/releases/download/v0.3.798/Winc-0.3.798-windows-x64-setup.exe"
    );
    assert_eq!(
        releases_page(UpdateSource::GitHub),
        "https://github.com/9Vcc/Winc-Glass/releases"
    );
    assert_eq!(
        releases_page(UpdateSource::Cnb),
        "https://cnb.cool/MR9vcc/WincGlass-Updater/-/releases"
    );
    assert_eq!(
        downloads_page(UpdateSource::GitHub),
        "https://github.com/9Vcc/Winc-Glass/releases/latest"
    );
}

#[test]
fn auto_source_picks_the_fastest_available_source() {
    let ok =
        |bytes: &[u8], millis: u64| Ok((bytes.to_vec(), std::time::Duration::from_millis(millis)));
    let failed = || Err(Failure::Invalid);
    assert_eq!(
        choose_fastest(ok(b"github", 120), ok(b"cnb", 80)),
        Ok((UpdateSource::Cnb, b"cnb".to_vec()))
    );
    assert_eq!(
        choose_fastest(ok(b"github", 80), ok(b"cnb", 120)),
        Ok((UpdateSource::GitHub, b"github".to_vec()))
    );
    assert_eq!(
        choose_fastest(ok(b"github", 80), ok(b"cnb", 80)),
        Ok((UpdateSource::GitHub, b"github".to_vec()))
    );
    assert_eq!(
        choose_fastest(failed(), ok(b"cnb", 50)),
        Ok((UpdateSource::Cnb, b"cnb".to_vec()))
    );
    assert_eq!(
        choose_fastest(ok(b"github", 50), failed()),
        Ok((UpdateSource::GitHub, b"github".to_vec()))
    );
    assert!(choose_fastest(failed(), failed()).is_err());
}

#[test]
fn only_newer_versions_count() {
    assert!(newer("0.3.799", "0.3.798"));
    assert!(!newer("0.3.797", "0.3.798"));
    assert!(!newer("0.3.798", "0.3.798"));
    assert!(!newer("0.3.798-beta.1", "0.3.798"));
}

/// 生成本机试用的更新源：把 `WINC_DEMO_PAYLOAD` 作为版本 9.9.9 放进 `WINC_DEMO_FEED` 目录，配上
/// 用测试密钥签好的 `update-windows.json`，并打印构建时要设的 `WINC_UPDATE_GITHUB_MANIFEST` 和
/// `WINC_UPDATE_PUBLIC_KEY`。
#[test]
#[ignore = "生成试用的更新源，手动运行"]
fn demo_manifest() {
    let dir = PathBuf::from(std::env::var_os("WINC_DEMO_FEED").expect("WINC_DEMO_FEED"));
    let payload =
        std::fs::read(std::env::var_os("WINC_DEMO_PAYLOAD").expect("WINC_DEMO_PAYLOAD")).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let key = signing_key();
    let arch = std::env::consts::ARCH;
    let platform = platform_key(arch).expect("unsupported architecture");
    let name = format!("Winc-9.9.9-{platform}-setup.exe");
    std::fs::write(dir.join(&name), &payload).unwrap();
    let signature = encode_base64(&key.sign(&payload).to_bytes());
    let url = file_url(&dir.join(&name));
    let entry = format!(
        r#"{{"url":"{url}","length":{},"sha256":"{}","signature":"{signature}"}}"#,
        payload.len(),
        sha256_hex(&payload)
    );
    let manifest = format!(
        r#"{{
  "version": "9.9.9",
  "platforms": {{
    "{platform}": {{
      "nsis": {entry},
      "msi": {entry}
    }}
  }}
}}
"#
    );
    std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
    println!(
        "WINC_UPDATE_GITHUB_MANIFEST={}",
        file_url(&dir.join(MANIFEST_FILE))
    );
    println!(
        "WINC_UPDATE_PUBLIC_KEY={}",
        encode_base64(key.verifying_key().as_bytes())
    );
}
