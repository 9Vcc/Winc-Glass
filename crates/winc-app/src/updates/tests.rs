//! 应用内更新的测试：appcast 的读取、版本比较，以及下载、核对和替换（用 `file://`
//! 地址，不连网）。

use ed25519_dalek::{Signer, SigningKey};

use super::*;

/// 测试用的签名密钥。
fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

/// 标准 base64 编码（测试中生成 appcast 用）。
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

/// 一项 appcast 条目的 XML。
fn item_xml(version: &str, arch: &str, url: &str, length: usize, signature: &str) -> String {
    format!(
        "<item><title>{version}</title><sparkle:version>{version}</sparkle:version>\
         <sparkle:shortVersionString>{version}</sparkle:shortVersionString>\
         <enclosure url=\"{url}\" length=\"{length}\" type=\"application/octet-stream\" \
         sparkle:os=\"{os}\" arch=\"{arch}\" sparkle:edSignature=\"{signature}\"/></item>",
        os = platform::OS,
    )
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

/// 整个 appcast。
fn appcast(items: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<rss version=\"2.0\" \
         xmlns:sparkle=\"{SPARKLE}\"><channel><title>winc</title>{}</channel></rss>\n",
        items.concat()
    )
}

/// 在 `feed` 末尾加上 Sparkle 格式的签名注释，用 `key` 签。
fn sign_feed(feed: &str, key: &SigningKey) -> String {
    let signature = encode_base64(&key.sign(feed.as_bytes()).to_bytes());
    format!(
        "{feed}<!-- sparkle-signatures:\nedSignature: {signature}\nlength: {}\n-->\n",
        feed.len()
    )
}

#[test]
fn the_newest_item_for_this_architecture_wins() {
    let sig = encode_base64(&[1; 64]);
    let xml = appcast(&[
        item_xml("0.1.9", "x86_64", "https://x/9", 10, &sig),
        item_xml("0.1.10", "x86_64", "https://x/10", 20, &sig),
        item_xml("0.2.0", "aarch64", "https://x/a", 30, &sig),
    ]);
    let item = newest(&xml, "x86_64").unwrap();
    assert_eq!(
        (item.version.as_str(), item.url.as_str(), item.length),
        ("0.1.10", "https://x/10", 20)
    );
    assert_eq!(item.signature, [1; 64]);
    assert_eq!(newest(&xml, "aarch64").unwrap().version, "0.2.0");
    assert_eq!(newest(&xml, "riscv64"), None);
    // 签名长度不对、没有 `sparkle:os`、不是 XML：都不算。
    let short = appcast(&[item_xml(
        "1.0.0",
        "x86_64",
        "https://x",
        1,
        &encode_base64(&[1; 8]),
    )]);
    assert_eq!(newest(&short, "x86_64"), None);
    let mac = appcast(&[item_xml("1.0.0", "x86_64", "https://x", 1, &sig)
        .replace(&format!(" sparkle:os=\"{}\"", platform::OS), "")]);
    assert_eq!(newest(&mac, "x86_64"), None);
    assert_eq!(newest("not xml", "x86_64"), None);
}

/// appcast 的签名：签的是注释之前的内容；改动内容、换了密钥、没有签名都不认。
#[test]
fn feeds_must_carry_a_matching_signature() {
    let key = signing_key();
    let feed = appcast(&[item_xml(
        "1.0.0",
        "x86_64",
        "https://x",
        1,
        &encode_base64(&[1; 64]),
    )]);
    let signed = sign_feed(&feed, &key);
    let part = signed_part(signed.as_bytes(), &key.verifying_key()).unwrap();
    assert_eq!(part, feed.as_bytes());
    let tampered = signed.replace("1.0.0", "9.0.0");
    assert_eq!(signed_part(tampered.as_bytes(), &key.verifying_key()), None);
    let other = SigningKey::from_bytes(&[9; 32]).verifying_key();
    assert_eq!(signed_part(signed.as_bytes(), &other), None);
    assert_eq!(signed_part(feed.as_bytes(), &key.verifying_key()), None);
}

/// 请求多个通道时，连不上的、内容不对的、没签名的都不影响结果，取到第一个签名对得上的 appcast。
#[test]
fn the_first_verified_feed_wins() {
    if !has_curl() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("winc-feeds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let key = signing_key();
    let good = dir.join("good.xml");
    std::fs::write(&good, sign_feed(&appcast(&[]), &key)).unwrap();
    let unsigned = dir.join("unsigned.xml");
    std::fs::write(&unsigned, appcast(&[])).unwrap();
    let broken = dir.join("broken.xml");
    std::fs::write(&broken, sign_feed("<html>maintenance</html>", &key)).unwrap();
    let url = file_url;
    let feeds = [
        url(&dir.join("missing.xml")),
        url(&unsigned),
        url(&broken),
        url(&good),
    ];
    let verifying = key.verifying_key();
    assert!(race(&feeds, &verifying).unwrap().contains("<channel>"));
    assert!(race(&feeds[..3], &verifying).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 生成本机试用的更新源：把 `WINC_DEMO_PAYLOAD` 作为版本 9.9.9 放进 `WINC_DEMO_FEED` 目录，配上
/// 用测试密钥签好的 appcast，并打印构建时要设的 `WINC_UPDATE_PUBLIC_KEY`。
#[test]
#[ignore = "生成试用的更新源，手动运行"]
fn demo_feed() {
    let dir = PathBuf::from(std::env::var_os("WINC_DEMO_FEED").expect("WINC_DEMO_FEED"));
    let payload =
        std::fs::read(std::env::var_os("WINC_DEMO_PAYLOAD").expect("WINC_DEMO_PAYLOAD")).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    let key = signing_key();
    let arch = std::env::consts::ARCH;
    let name = format!("winc-9.9.9-{arch}.AppImage");
    std::fs::write(dir.join(&name), &payload).unwrap();
    let signature = encode_base64(&key.sign(&payload).to_bytes());
    let url = file_url(&dir.join(&name));
    let feed = appcast(&[item_xml("9.9.9", arch, &url, payload.len(), &signature)]);
    std::fs::write(dir.join(FEED_FILE), sign_feed(&feed, &key)).unwrap();
    println!(
        "WINC_UPDATE_PUBLIC_KEY={}",
        encode_base64(key.verifying_key().as_bytes())
    );
}
