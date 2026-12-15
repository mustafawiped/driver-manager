use dm_core::{
    candidate::{DriverCandidate, InstallMethod, OsLabelClass, PackageRef, Verdict},
    device::{DriverWarning, InboxKind, ProblemCode},
    error::{AppError, ErrorCode},
    helper_proto::ToHelper,
    ids::{CandidateId, DeviceId, JobId, SourceId},
    ipc::{DeviceUpdate, SearchDepth, SearchEvent, SearchRequest},
    job::{DryRunReport, ItemOutcome, JobEvent, JobStage, JobStarted, StageEvent},
    rank::{DriverRank, MatchType, SelectionKey, verdict},
    search::{CheckState, IdLevel, NoDriverReason, QueryRecord, StopReason},
    settings::Settings,
    signature::{SignatureInfo, SignatureKind},
    source::TrustTier,
    system::{FormFactor, MemoryIntegrity, UpdatePolicy},
    version::{DriverDate, DriverVersion},
};

fn key(rank: u32, (year, month, day): (u16, u8, u8), version: &str) -> SelectionKey {
    SelectionKey {
        rank: DriverRank(rank),
        date: DriverDate::new(year, month, day),
        version: Some(version.parse().unwrap()),
    }
}

#[test]
fn rank_fields_decode() {
    let rank = DriverRank(0x00FF_2005);
    assert_eq!(rank.match_type(), MatchType::CompatibleToHardware);
    assert_eq!(rank.feature_score(), 0xFF);
    assert_eq!(rank.device_id_index(), 5);
    assert!(rank.is_signed());
    assert!(!DriverRank(0x80FF_0001).is_signed());

    let hardware_ids = vec!["PCI\\VEN_8086&DEV_15F3".to_string()];
    let compatible_ids: Vec<String> = (0..6).map(|i| format!("COMPAT{i}")).collect();
    assert_eq!(
        rank.matched_id(&hardware_ids, &compatible_ids),
        Some("COMPAT5")
    );
}

#[test]
fn verdict_follows_the_windows_selection_rule() {
    // An older OEM driver matched on a hardware ID beats a newer generic driver
    // matched on a compatible ID: rank first, date second, version last.
    let oem = key(0x00FF_0001, (2022, 1, 10), "10.0.0.1");
    let generic = key(0x00FF_2001, (2024, 6, 1), "31.0.0.0");
    assert_eq!(verdict(Some(&generic), &oem), Verdict::BetterRank);
    assert_eq!(verdict(Some(&oem), &generic), Verdict::LowerRank);

    let installed = key(0x00FF_0000, (2023, 5, 1), "1.0.0.0");
    assert_eq!(
        verdict(Some(&installed), &key(0x00FF_0000, (2024, 1, 1), "1.0.0.0")),
        Verdict::Newer
    );
    assert_eq!(
        verdict(Some(&installed), &key(0x00FF_0000, (2023, 5, 1), "1.0.0.1")),
        Verdict::Newer
    );
    assert_eq!(
        verdict(Some(&installed), &key(0x00FF_0000, (2023, 5, 1), "1.0.0.0")),
        Verdict::Same
    );
    // A higher version does not beat a newer date.
    assert_eq!(
        verdict(Some(&installed), &key(0x00FF_0000, (2022, 1, 1), "9.0.0.0")),
        Verdict::Older
    );
    assert_eq!(verdict(None, &installed), Verdict::FillsMissing);
}

#[test]
fn to_be_confirmed_candidates_are_never_offers() {
    for v in [Verdict::FillsMissing, Verdict::BetterRank, Verdict::Newer] {
        assert!(v.is_offer());
        assert!(!v.is_pending());
    }
    assert!(!Verdict::NeedsPackage.is_offer());
    assert!(Verdict::NeedsPackage.is_pending());
    assert!(!Verdict::LowerRank.is_offer());
}

#[test]
fn windows_update_only_candidates_are_never_installable() {
    // Windows Update has a driver for a device with none, but no public download.
    let offered = DriverCandidate {
        id: CandidateId::from("c"),
        device_id: DeviceId::from("d"),
        source: SourceId::WindowsUpdate,
        trust: TrustTier::OfficialApi,
        title: "Network adapter driver".into(),
        provider: Some("Intel".into()),
        version: None,
        date: DriverDate::new(2024, 6, 1),
        matched: None,
        os_applicability: None,
        arch: None,
        inf_class: Some("Net".into()),
        optional: false,
        package: None,
        install_method: InstallMethod::WindowsUpdateOnly,
        signature: SignatureKind::Whql,
        estimated_rank: None,
        verdict: Verdict::FillsMissing,
        risks: vec![],
        reasons: vec![],
        not_applicable: None,
        os_label_class: None,
        hidden_by_default: false,
        data_as_of: None,
        checked_at: None,
    };
    assert!(offered.verdict.is_offer());
    assert!(!offered.is_installable());

    let downloadable = DriverCandidate {
        install_method: InstallMethod::InfPackage,
        ..offered
    };
    assert!(downloadable.is_installable());
}

#[test]
fn only_candidates_a_dry_run_can_confirm_are_checkable() {
    let pending = DriverCandidate {
        id: CandidateId::from("c"),
        device_id: DeviceId::from("d"),
        source: SourceId::WindowsUpdate,
        trust: TrustTier::OfficialApi,
        title: "Network adapter driver".into(),
        provider: Some("Intel".into()),
        version: None,
        date: DriverDate::new(2024, 6, 1),
        matched: None,
        os_applicability: None,
        arch: None,
        inf_class: Some("Net".into()),
        optional: false,
        package: None,
        install_method: InstallMethod::InfPackage,
        signature: SignatureKind::Whql,
        estimated_rank: None,
        verdict: Verdict::NeedsPackage,
        risks: vec![],
        reasons: vec![],
        not_applicable: None,
        os_label_class: None,
        hidden_by_default: false,
        data_as_of: None,
        checked_at: None,
    };
    assert!(pending.is_checkable());
    assert!(!pending.is_installable());
    // No INF to rank, or nothing to download.
    for method in [
        InstallMethod::VendorInstaller,
        InstallMethod::WindowsUpdateOnly,
    ] {
        let candidate = DriverCandidate {
            install_method: method,
            ..pending.clone()
        };
        assert!(!candidate.is_checkable(), "{method:?}");
    }
}

#[test]
fn package_file_names_are_checked() {
    assert!(PackageRef::is_valid_file_name("sp12345.exe"));
    for bad in [
        "..\\x.exe",
        "C:\\x.exe",
        "a.exe:s",
        "CON.cab",
        "com1",
        "",
        "x/y.cab",
    ] {
        assert!(!PackageRef::is_valid_file_name(bad), "{bad}");
    }
}

#[test]
fn problem_codes_and_form_factor() {
    assert!(ProblemCode::FAILED_INSTALL.means_missing_driver());
    assert!(ProblemCode::FAILED_POST_START.means_failing_driver());
    assert!(!ProblemCode::DISABLED.means_missing_driver());
    assert_eq!(FormFactor::from_smbios_chassis(0x0A), FormFactor::Portable);
    // Bit 7 is the chassis-lock flag.
    assert_eq!(FormFactor::from_smbios_chassis(0x83), FormFactor::Desktop);
}

#[test]
fn settings_defaults_are_conservative() {
    let settings = Settings::default();
    assert!(!settings.privacy_notice_accepted);
    let nvidia = settings
        .sources
        .iter()
        .find(|s| s.id == SourceId::Nvidia)
        .unwrap();
    assert!(!nvidia.enabled);
    // One entry per `SourceId`; the link-out sources and the Driver Store start on, the
    // other local sources off (D24), and the Catalog gets one request at a time (D22).
    assert_eq!(settings.sources.len(), SourceId::ALL.len());
    assert!(settings.validate().is_ok());
    assert_eq!(settings.catalog_concurrency, 1);
    assert!(settings.is_enabled(SourceId::DriverStore));
    assert!(
        !settings.is_enabled(SourceId::WindowsOld) && !settings.is_enabled(SourceId::LocalFolder)
    );
    for id in [SourceId::Acer, SourceId::Msi, SourceId::Surface] {
        assert!(settings.sources.iter().any(|s| s.id == id && s.enabled));
    }
    // Only an administrator's policy allows attestation-signed packages.
    assert!(!UpdatePolicy::default().allow_attestation_signed);
}

#[test]
fn driver_version_orders_numerically() {
    let a: DriverVersion = "31.0.15.5222".parse().unwrap();
    let b: DriverVersion = "31.0.15.10000".parse().unwrap();
    assert!(b > a);
    assert_eq!(
        "1.2".parse::<DriverVersion>().unwrap(),
        DriverVersion([1, 2, 0, 0])
    );
    assert!("1.2.3.4.5".parse::<DriverVersion>().is_err());
    assert!("70000.0.0.0".parse::<DriverVersion>().is_err());
    assert!("".parse::<DriverVersion>().is_err());
}

#[test]
fn inf_dates_parse_and_validate() {
    assert_eq!(
        DriverDate::from_inf("03/01/2024").unwrap(),
        DriverDate::new(2024, 3, 1).unwrap()
    );
    assert!(DriverDate::from_inf("02/30/2024").is_err());
    assert!(DriverDate::from_inf("13/01/2024").is_err());
    assert_eq!(
        DriverDate::new(2024, 2, 29).unwrap().to_string(),
        "2024-02-29"
    );
    assert!(DriverDate::new(2023, 2, 29).is_none());
}

#[test]
fn wire_format_is_stable() {
    let v: DriverVersion = "1.2.3.4".parse().unwrap();
    assert_eq!(serde_json::to_string(&v).unwrap(), "\"1.2.3.4\"");

    // Newtype structs travel as their inner value.
    assert_eq!(
        serde_json::to_string(&DeviceId::from("a")).unwrap(),
        "\"a\""
    );
    assert_eq!(serde_json::to_string(&DriverRank(5)).unwrap(), "5");
    assert_eq!(
        serde_json::to_string(&ProblemCode::FAILED_INSTALL).unwrap(),
        "28"
    );
    assert_eq!(
        serde_json::to_string(&SourceId::Surface).unwrap(),
        "\"surface\""
    );

    let err = AppError::new(
        ErrorCode::HashMismatch,
        "Package hash differs from the published hash.",
    );
    let json = serde_json::to_value(&err).unwrap();
    assert_eq!(json["code"], "hashMismatch");
    assert_eq!(json["retriable"], false);

    let ev = SearchEvent::SourceStarted(SourceId::WindowsUpdate);
    assert_eq!(
        serde_json::to_string(&ev).unwrap(),
        r#"{"kind":"sourceStarted","data":"windows-update"}"#
    );

    let started = JobEvent::Started(JobStarted {
        job_id: JobId::from("j"),
        dry_run: false,
    });
    assert_eq!(
        serde_json::to_string(&started).unwrap(),
        r#"{"kind":"started","data":{"jobId":"j","dryRun":false}}"#
    );

    let job = JobEvent::Stage(StageEvent {
        item: Some(0),
        stage: JobStage::Verifying,
    });
    assert_eq!(
        serde_json::to_string(&job).unwrap(),
        r#"{"kind":"stage","data":{"item":0,"stage":"verifying"}}"#
    );

    let outcome: ItemOutcome = serde_json::from_value(serde_json::json!({
        "result": "wouldInstall",
        "detail": {
            "devices": ["d"],
            "alsoAffected": [],
            "verdict": "betterRank",
            "signature": {
                "kind": "whql",
                "signer": null,
                "issuer": null,
                "certSha256": null,
                "signedAt": null,
                "ekus": []
            }
        }
    }))
    .unwrap();
    let report = DryRunReport {
        devices: vec![DeviceId::from("d")],
        also_affected: vec![],
        verdict: Verdict::BetterRank,
        signature: SignatureInfo {
            kind: SignatureKind::Whql,
            signer: None,
            issuer: None,
            cert_sha256: None,
            signed_at: None,
            ekus: vec![],
        },
    };
    assert_eq!(outcome, ItemOutcome::WouldInstall(report));

    assert_eq!(
        serde_json::to_string(&ToHelper::Cancel).unwrap(),
        r#"{"type":"cancel"}"#
    );
    let hello = ToHelper::Hello {
        protocol: 1,
        nonce: "n".into(),
    };
    assert_eq!(
        serde_json::to_string(&hello).unwrap(),
        r#"{"type":"hello","protocol":1,"nonce":"n"}"#
    );
}

#[test]
fn phase3_wire_format_is_stable() {
    assert_eq!(
        serde_json::to_string(&SourceId::DriverStore).unwrap(),
        r#""driver-store""#
    );
    assert_eq!(
        serde_json::to_string(&SourceId::WindowsOld).unwrap(),
        r#""windows-old""#
    );
    assert_eq!(
        serde_json::to_string(&SourceId::LocalFolder).unwrap(),
        r#""local-folder""#
    );
    assert_eq!(
        serde_json::to_string(&InboxKind::BasicDisplay).unwrap(),
        r#""basicDisplay""#
    );
    assert_eq!(
        serde_json::to_string(&InboxKind::DeviceSpecific).unwrap(),
        r#""deviceSpecific""#
    );
    assert_eq!(
        serde_json::to_string(&MemoryIntegrity::NotRunning).unwrap(),
        r#""notRunning""#
    );
    assert_eq!(
        serde_json::to_string(&OsLabelClass::Legacy81).unwrap(),
        r#""legacy81""#
    );
    assert_eq!(
        serde_json::to_string(&OsLabelClass::PreVista).unwrap(),
        r#""preVista""#
    );
    assert_eq!(
        serde_json::to_string(&TrustTier::LocalCopy).unwrap(),
        r#""localCopy""#
    );
    assert_eq!(
        serde_json::to_string(&InstallMethod::LocalPackage).unwrap(),
        r#""localPackage""#
    );
    assert_eq!(
        serde_json::to_string(&DriverWarning::DriverPolicy2026).unwrap(),
        r#""driverPolicy2026""#
    );

    let update = DeviceUpdate {
        device_id: DeviceId::from("d"),
        status: dm_core::device::DeviceStatus::Unknown,
        check: CheckState::NotCheckedYet,
        no_driver_reason: Some(NoDriverReason::InboxIsBest),
        best_candidate: None,
        best_candidate_installable: false,
    };
    assert_eq!(
        serde_json::to_value(SearchEvent::DeviceUpdated(update)).unwrap(),
        serde_json::json!({
            "kind": "deviceUpdated",
            "data": {
                "deviceId": "d",
                "status": "unknown",
                "check": "notCheckedYet",
                "noDriverReason": "inboxIsBest",
                "bestCandidate": null,
                "bestCandidateInstallable": false
            }
        })
    );

    let query = QueryRecord {
        level: IdLevel::WithoutRevision,
        id: r"PCI\VEN_10EC&DEV_8168&SUBSYS_11111111".into(),
        partition: Some(r#""Windows 10""#.into()),
        reported_total: Some(1000),
        rows: 25,
        capped: true,
        cached: false,
        at: "2026-12-10T10:00:00Z".into(),
    };
    let value = serde_json::to_value(&query).unwrap();
    assert_eq!(value["level"], "withoutRevision");
    assert_eq!(value["reportedTotal"], 1000);
    assert_eq!(value["partition"], r#""Windows 10""#);

    assert_eq!(
        serde_json::to_string(&StopReason::OutOfTime).unwrap(),
        r#""outOfTime""#
    );
    let request: SearchRequest = serde_json::from_value(serde_json::json!({
        "devices": null,
        "sources": ["driver-store"],
        "searchDeeper": true
    }))
    .unwrap();
    assert_eq!(request.sources, Some(vec![SourceId::DriverStore]));
    assert!(request.search_deeper);
    assert_eq!(
        request.depth,
        SearchDepth::Quick,
        "a request without a depth is quick"
    );
    assert!(!SearchRequest::default().search_deeper);
    let detailed: SearchRequest = serde_json::from_value(serde_json::json!({
        "devices": null,
        "sources": null,
        "searchDeeper": false,
        "depth": "detailed"
    }))
    .unwrap();
    assert_eq!(detailed.depth, SearchDepth::Detailed);
    assert_eq!(
        serde_json::to_string(&SearchDepth::Quick).unwrap(),
        r#""quick""#
    );
}
