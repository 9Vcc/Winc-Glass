//! `system` 的测试：远端主机上的路径不交给本机的程序。

use super::*;

#[test]
fn files_on_a_remote_host_are_not_handed_to_local_programs() {
    let target = winc_backend::Target::new("devbox").unwrap();
    let file = winc_backend::virtual_path(&target, b"/home/alice/notes.md");
    let refused = |result: io::Result<()>| {
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Unsupported);
    };
    refused(open_with_default_app(&file));
    refused(open_in_browser(&file));
    refused(reveal_in_file_manager(&file));
    refused(move_to_trash(&file));
    refused(open_terminal(file.parent().unwrap(), None));
}

#[test]
fn open_url_distinguishes_unsupported_scheme_from_invalid_address() {
    let scheme = open_url("file:///etc/passwd").unwrap_err();
    assert_eq!(scheme.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(
        scheme.to_string(),
        winc_i18n::t!("common-link-scheme-not-allowed")
    );
    for bad in [
        "https://example.com/a b",
        "https://example.com/\"bad",
        "https://example.com/a\\b",
    ] {
        let err = open_url(bad).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "{bad}");
        assert_eq!(
            err.to_string(),
            winc_i18n::t!("common-link-invalid"),
            "{bad}"
        );
    }
}
