//! 远端搜索和列出文件的测试：条件与结果的编解码、不合格式的数据，以及在本机目录上按条件搜索。

use super::*;

fn request(mode: Mode) -> Request {
    Request {
        query: Query {
            text: "needle".into(),
            case_sensitive: true,
            include: "src, *.rs".into(),
            exclude: "target".into(),
            ..Query::default()
        },
        region: Some("cn".into()),
        limit: 20_000,
        mode,
        root: b"/srv/app".to_vec(),
        paths: vec![b"/srv/app".to_vec(), b"/srv/lib".to_vec()],
        skip: vec![b"/srv/app/src/main.rs".to_vec()],
        exclude: Exclusion {
            root: b"/srv/app".to_vec(),
            patterns: Some(vec!["build".into(), "*.log".into()]),
        },
    }
}

#[test]
fn malformed_data_is_rejected() {
    let encoded = request(Mode::Files).encode();
    assert!(Request::decode(&encoded[..encoded.len() - 1]).is_err());
    assert!(Request::decode(&[encoded.as_slice(), b"x"].concat()).is_err());

    let mut stream = Vec::new();
    write_record(&mut stream, &Record::Skipped(7)).unwrap();
    // 在一条结果中间结束、长度超过上限、未知的种类。
    let cut = &stream[..stream.len() - 1];
    assert!(read_record(&mut &cut[..]).is_err());
    let huge = u32::MAX.to_le_bytes();
    assert!(read_record(&mut &huge[..]).is_err());
    let unknown = [1, 0, 0, 0, 9];
    assert!(read_record(&mut &unknown[..]).is_err());
    // 高亮范围超出预览，或落在多字节字符中间。
    for highlight in [4..99, 1..2] {
        let mut stream = Vec::new();
        let record = Record::File {
            path: b"a".to_vec(),
            matches: vec![LineMatch {
                line: 1,
                cols: 0..1,
                preview: "é=1;".into(),
                highlight,
            }],
            lossy: false,
        };
        write_record(&mut stream, &record).unwrap();
        assert!(read_record(&mut stream.as_slice()).is_err());
    }
}
