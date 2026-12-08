//! The Share window: how to share a vault through Nextcloud (INTENTIONS 76).
use onecoat_viewer::share::{screenshots, steps, CREDIT, NEXTCLOUD_GUIDE, VIDEO};

#[test]
fn the_links_go_to_nextclouds_guide_and_the_video() {
    assert!(NEXTCLOUD_GUIDE.starts_with("https://docs.nextcloud.com/") && NEXTCLOUD_GUIDE.contains("sharing"));
    // The video is not made yet; once it is, it is a YouTube link.
    if let Some(v) = VIDEO {
        assert!(v.starts_with("https://www.youtube.com/") || v.starts_with("https://youtu.be/"), "{v}");
    }
}

#[test]
fn the_steps_are_there_in_both_languages_and_name_the_vault() {
    for de in [false, true] {
        let s = steps("Notizen", de);
        assert!(s.len() >= 4, "{s:?}");
        assert!(s.iter().all(|x| !x.trim().is_empty()));
        assert!(s.iter().any(|x| x.contains("Notizen")), "the vault's folder is named: {s:?}");
    }
    assert_ne!(steps("V", false), steps("V", true));
}

#[test]
fn the_screenshots_decode_and_are_credited() {
    let shots = screenshots();
    assert_eq!(shots.len(), 2);
    for s in shots {
        let img = image::load_from_memory(s.png).expect("a PNG");
        assert!(img.width() > 100 && img.height() > 100);
        assert!(!s.caption_en.is_empty() && !s.caption_de.is_empty());
    }
    assert!(CREDIT.contains("CC BY 3.0") && CREDIT.contains("Nextcloud"));
}
