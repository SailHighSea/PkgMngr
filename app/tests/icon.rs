/// Inside the parcel, where a black box once was, shows what is behind; an ICO starts 0, 0, 1, 0.
#[test]
fn the_app_icon_is_transparent() {
    let png = image::load_from_memory(include_bytes!("../icons/icon.png")).unwrap().into_rgba8();
    assert_eq!((png.width(), png.get_pixel(128, 180)[3]), (256, 0));
    assert_eq!(&include_bytes!("../icons/icon.ico")[..4], [0, 0, 1, 0]);
}
