use super::*;

const FEED: &str = "https://updates.example.test/demo/app/releases/latest/download/latest.json";
const EXE: &str = "https://updates.example.test/demo/app/releases/download/v0.1.10/SnapperDrop_0.1.10_x64-setup.exe";
fn policy() -> Policy {
    Policy { endpoint:FEED.into(), pubkey:String::new(), publisher:String::new() }
}
fn feed(version: &str, target: &str) -> serde_json::Value {
    serde_json::json!({
        "version": version, "pub_date":"2026-12-30T00:00:00Z", "notes":"테스트",
        "platforms": { (target): { "signature":"INVALID-SAMPLE", "url": EXE } }
    })
}

#[test]
fn cannot_redirect_to_another_host_repo_or_unrelated_file() {
    let source = policy();
    let redirected = |url: &str| source.redirect(&Url::parse(url).unwrap(), "latest.json");
    assert!(redirected("https://updates.example.test/demo/app/releases/download/v0.1.10/latest.json"));
    for bad in [
        "http://updates.example.test/demo/app/releases/download/v0.1.10/latest.json",
        "https://a@updates.example.test/demo/app/releases/download/v0.1.10/latest.json",
        "https://updates.example.test:8443/demo/app/releases/download/v0.1.10/latest.json",
        "https://updates.example.test/demo/wrong/releases/download/v0.1.10/latest.json",
        "https://updates.example.test/demo/app/releases/download/v0.1.10/latest.json?q=x",
        "https://updates.example.test/demo/app/releases/download/v0.1.10/latest.json#fragment",
        "https://updates.example.test/demo/app/releases/download/v0.1.10/more/latest.json",
        "https://release-assets.githubusercontent.com/download?test",
        EXE,
    ] { assert!(!redirected(bad)); }
}

#[test]
fn wrong_target_old_or_pre_release_is_not_an_offer_and_bad_signatures_fail_closed() {
    let source = policy();
    let parse = |v: serde_json::Value| source.parse("0.1.9", &serde_json::to_vec(&v).unwrap());
    for v in [feed("0.1.9", TARGET), feed("0.1.8", TARGET), feed("1.0.0-rc.1", TARGET),
        feed("0.1.10", "linux-x86_64")] {
        assert!(matches!(parse(v), Ok(None)));
    }
    assert!(matches!(parse(feed("0.1.10", TARGET)), Err(Fault::Untrusted)));
    let mut bad = feed("0.1.10", TARGET);
    bad["platforms"][TARGET]["url"] = serde_json::json!("https://wrong.example/file.exe");
    assert!(matches!(parse(bad), Err(Fault::InvalidRelease)));
    let mut missing = feed("0.1.10", TARGET);
    missing["platforms"][TARGET].as_object_mut().unwrap().remove("signature");
    assert!(parse(missing).is_err());
    assert!(source.parse("0.1.9", &vec![0; MAX_FEED as usize + 1]).is_err());
}

#[test]
fn reject_short_reads_overflow_and_storage_failure() {
    assert_eq!(complete_size(3, Some(4)), Err(Fault::Network));
    assert_eq!(complete_size(3, None), Ok(()));
    assert_eq!(next_size(100, 1, 100, None), Err(Fault::InvalidRelease));
    assert_eq!(next_size(3, 1, 100, Some(3)), Err(Fault::InvalidRelease));
    assert_eq!(next_size(u64::MAX, 1, u64::MAX, None), Err(Fault::InvalidRelease));
    assert_eq!(reserve(&mut vec![], usize::MAX), Err(Fault::StorageFailed));
}

#[test]
fn withdrawal_changed_candidate_and_offline_recheck_cancel_approval() {
    let offer = Release { version:"0.1.10".into(), signature:"sig".into(), notes:"새 버전".into(),
        url:EXE.into(), published:"2026-12-30T00:00:00Z".into() };
    assert_eq!(unchanged(&offer, Ok(None)), Err(Fault::ReleaseChanged));
    assert_eq!(unchanged(&offer, Err(Fault::Timeout)), Err(Fault::Timeout));
    assert_eq!(unchanged(&offer, Ok(Some(offer.clone()))), Ok(()));
    for changed in [
        Release { version:"0.2.0".into(), ..offer.clone() },
        Release { url:"other".into(), ..offer.clone() },
        Release { signature:"different".into(), ..offer.clone() },
        Release { notes:"수정됨".into(), ..offer.clone() },
    ] { assert_eq!(unchanged(&offer, Ok(Some(changed))), Err(Fault::ReleaseChanged)); }
}

#[test]
fn mismatched_signature_and_file_cannot_pass_the_final_gate() {
    assert!(signature("INVALID-SAMPLE").is_err());
    assert!(signature(&STANDARD.encode(b"changed")).is_err());
    assert!(bound("timestamp:123\tfile:other.exe\tversion:0.1.10","0.1.10").is_err());
    assert!(bound("timestamp:123\tfile:SnapperDrop_0.1.10_x64-setup.exe\tversion:0.1.9","0.1.10").is_err());
    assert!(bound("timestamp:123\tfile:SnapperDrop_0.1.10_x64-setup.exe\tversion:0.1.10","0.1.10").is_ok());
}
