use super::*;
use egui::pos2;
use stage::{Fault, State};
use ui::{Hit, ResultAction, View};

fn test_packages() -> &'static [Package] {
    assert!(PACKAGES.len() >= 4);
    PACKAGES
}
#[test]
fn preview() {
    let mut v = View::new(test_packages());
    let mut r = raster::Renderer::new();
    r.render(&v);
    r.render(&v);
    assert!(r.pixels.len() == ui::W * ui::H);
    if std::env::var_os("ORBIT_PREVIEW").is_some() {
        assert!(
            PACKAGES.iter().all(|p| !p.bytes.is_empty()),
            "official previews require real payloads"
        );
        std::fs::create_dir_all("qa").unwrap();
        r.write_png("qa/preview.png");
        v.choose(2);
        v.activate(Some(Hit::Launch));
        r.render(&v);
        r.write_png("qa/vpn-confirm.png");
        v.activate(Some(Hit::Back));
        v.choose(1);
        v.change_status(State::Error(Fault::Child));
        r.render(&v);
        r.write_png("qa/retry.png");
    }
}
#[test]
fn selection_is_not_installation() {
    let mut v = View::new(test_packages());
    for i in 0..4 {
        let hit = v.hit(pos2(492., 130. + 84. * i as f32));
        assert_eq!(hit, Some(Hit::Entry(i)));
        assert_eq!(v.activate(hit), ResultAction::None);
        assert_eq!(v.selected, i);
        assert!(!v.status.busy());
    }
    let h = v.hit(pos2(748., 520.));
    assert_eq!(h, Some(Hit::Launch));
    assert_eq!(v.activate(h), ResultAction::Open(3));
    assert!(v.hit(pos2(748., 520.)).is_none());
    assert_eq!(v.activate(h), ResultAction::None);
    v.change_status(State::Running);
    assert_eq!(v.escape(), ResultAction::None);
    assert!(v.denied_close);
    v.change_status(State::Closed);
    assert_eq!(v.escape(), ResultAction::Close);
}
#[test]
fn vpn_warning_is_explicit() {
    let mut v = View::new(test_packages());
    v.choose(2);
    assert_eq!(v.activate(Some(Hit::Launch)), ResultAction::None);
    assert!(v.confirm);
    assert_eq!(v.focus, Some(Hit::Back));
    for x in 666..=911 {
        assert_ne!(v.hit(pos2(x as f32, 520.)), Some(Hit::Launch));
    }
    assert_eq!(v.hit(pos2(431., 520.)), Some(Hit::Launch));
    assert!(v.hit(pos2(393., 129.)).is_none());
    assert_eq!(v.escape(), ResultAction::None);
    assert!(!v.confirm);
    v.activate(Some(Hit::Launch));
    v.tab(false);
    assert_eq!(v.activate(v.focus), ResultAction::Open(2));
    assert_eq!(v.status, State::Verifying);
}
#[test]
fn future_catalog_pages() {
    let nine = Box::leak(vec![PACKAGES[0]; 9].into_boxed_slice());
    let mut v = View::new(nine);
    assert_eq!(v.hit(pos2(850., 43.)), None);
    for expected in [4, 8] {
        let a = v.hit(pos2(891., 45.));
        assert_eq!(a, Some(Hit::Next));
        v.activate(a);
        assert_eq!(v.selected, expected);
    }
    assert_eq!(v.hit(pos2(891., 45.)), None);
    assert!(v.hit(pos2(410., 207.)).is_none());
    v.activate(Some(Hit::Previous));
    assert_eq!(v.selected, 4);
}
#[test]
fn locked_build_matches_catalog() {
    assert_eq!(
        catalog::parse(include_str!("../assets/catalog.tsv"))
            .unwrap()
            .len(),
        PACKAGES.len()
    );
    for p in PACKAGES {
        if p.bytes.is_empty() {
            assert!(!cfg!(windows));
            continue;
        }
        assert!(catalog::matches_payload(p.bytes, &p.digest));
    }
}
