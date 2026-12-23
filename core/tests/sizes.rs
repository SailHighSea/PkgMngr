use pkgmngr_core::sizes::{content_length, installer_url, pypi_size};

#[test]
fn the_installers_address_is_read_and_local_ones_are_refused() {
    let show = "Installer:\n  Installer Type: exe\n  Installer Url: https://maker.example/setup.exe\n";
    assert_eq!(installer_url(show).as_deref(), Some("https://maker.example/setup.exe"));
    assert_eq!(installer_url("Installer Url: https://192.168.1.1/a.exe"), None);
    assert_eq!(installer_url("No package found"), None);
}

#[test]
fn only_a_successful_answer_gives_a_size() {
    assert_eq!(content_length("HTTP/1.1 200 OK\r\nContent-Length: 1234\r\n"), Some(1234));
    assert_eq!(content_length("HTTP/2 200 \r\ncontent-length: 7\r\n"), Some(7));
    for junk in ["HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\n", "HTTP/1.1 200 OK\r\nContent-Length: x\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n", ""]
    {
        assert_eq!(content_length(junk), None, "{junk}");
    }
}

#[test]
fn the_wheel_for_this_system_is_preferred() {
    let json = r#"{"urls":[{"filename":"a-1.tar.gz","size":30},{"filename":"a-1-cp312-cp312-win_amd64.whl","size":20},{"filename":"a-1-cp312-cp312-manylinux.whl","size":40}]}"#;
    assert_eq!(pypi_size(json), Some(20));
    assert_eq!(pypi_size(r#"{"urls":[{"filename":"a-1.tar.gz","size":30}]}"#), Some(30));
    for junk in ["", "{}", "[1]", r#"{"urls":[{}]}"#] {
        assert_eq!(pypi_size(junk), None, "{junk}");
    }
}
