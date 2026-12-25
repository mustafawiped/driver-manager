//! The texts of the helper's own confirmation dialog (D21, ARCHITECTURE.md 12.1). Pure:
//! built only from data the helper verified itself (staged INF, the signature it checked,
//! its own ranking and device reads, its own history), never from display strings or risk
//! lists in the job. `flow` builds the [`ItemSummary`] values from those facts.

use dm_core::{
    plan::RiskFlag,
    signature::SignatureKind,
    t, ts,
    version::{DriverDate, DriverVersion},
};

/// The final texts; `crate::windows` shows them with `TaskDialogIndirect`, with the
/// details expanded from the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogText {
    pub title: String,
    pub instruction: String,
    pub content: String,
    pub details: String,
    pub confirm_label: String,
}

/// How the new driver compares with the one a device uses now, from the staged INF's
/// `DriverVer` and the helper's own read of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    /// The device has no working driver now.
    NoDriver,
    /// The installed driver's version is unknown.
    Unknown,
    Newer,
    SameVersion,
    /// Windows ranks the new driver better, but its version is lower.
    OlderVersion,
}

/// One device an install changes, as the helper read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceLine {
    pub name: String,
    /// The driver it uses now (provider, version, date), or a phrase when it has none.
    pub current: String,
    pub compared: Compared,
}

/// One item the helper is about to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemSummary {
    Install {
        /// The selected devices.
        devices: Vec<DeviceLine>,
        /// Other present devices the helper's own ranking says the package takes.
        also_affected: Vec<DeviceLine>,
        provider: Option<String>,
        version: DriverVersion,
        date: DriverDate,
        /// The catalog signature the helper verified on its staged copy.
        signature: SignatureKind,
        /// The risks the helper found itself.
        risks: Vec<RiskFlag>,
    },
    Rollback {
        device: String,
        /// The driver the device should get back, as history recorded it.
        restores: String,
        /// Other devices that move too (rollback method 3), as the helper read them.
        also_affected: Vec<String>,
        /// The risks the helper found itself.
        risks: Vec<RiskFlag>,
    },
    DeleteBackup {
        device: String,
        /// When the entry whose backup is deleted was written.
        entry_at: String,
    },
    Remove {
        device: String,
        /// The driver that goes (provider, version, date), as the helper read it.
        driver: String,
        /// Other present devices on the package, as the helper read them.
        also_affected: Vec<String>,
        /// The risks the helper found itself.
        risks: Vec<RiskFlag>,
    },
    Reinstall {
        device: String,
        driver: String,
        /// The risks the helper found itself.
        risks: Vec<RiskFlag>,
    },
}

/// What the dialog says about the restore point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreLine {
    /// The helper tries to create a point next.
    WillTry { proceed_without: bool },
    /// The job only deletes backups.
    NotNeeded,
}

fn risk_text(r: RiskFlag) -> &'static str {
    match r {
        RiskFlag::BootCritical => ts!(
            tr: "Windows'un başlaması için kritik cihaz: yanlış bir sürücü Windows'un başlamasını engelleyebilir",
            en: "a device Windows needs to start: a wrong driver can stop Windows from starting",
        ),
        RiskFlag::DisplayFlicker => ts!(
            tr: "ekran kararabilir ya da titreyebilir",
            en: "the screen may go dark or flicker",
        ),
        RiskFlag::NetworkDrop => {
            ts!(tr: "ağ bağlantısı kopabilir", en: "the network connection may drop")
        }
        RiskFlag::AffectsOtherDevices => {
            ts!(tr: "başka cihazlar da değişir", en: "other devices change too")
        }
        RiskFlag::RebootLikely => ts!(
            tr: "büyük olasılıkla yeniden başlatma gerekir",
            en: "a restart is most likely needed",
        ),
        RiskFlag::FragileSource => ts!(
            tr: "kaynak belgelenmemiş ve kırılgan",
            en: "the source is undocumented and fragile",
        ),
        RiskFlag::RunsVendorCode => ts!(
            tr: "üreticinin kendi kurulum programını çalıştırır",
            en: "runs the vendor's own installer",
        ),
        RiskFlag::AttestationSigned => ts!(
            tr: "attestation imzalı (WHQL testinden geçmemiş)",
            en: "attestation signed (did not pass WHQL testing)",
        ),
        RiskFlag::NotOfferedByWindowsUpdate => ts!(
            tr: "Windows Update bu sürücüyü sunmuyor",
            en: "Windows Update does not offer this driver",
        ),
        RiskFlag::ReplacesOemDriver => ts!(
            tr: "bilgisayar üreticisinin sürücüsünün yerini alır",
            en: "replaces the PC maker's driver",
        ),
        RiskFlag::BuiltForOlderWindows => ts!(
            tr: "Windows 7 ya da 8.1 için yapılmış",
            en: "built for Windows 7 or 8.1",
        ),
        RiskFlag::PossiblyWithdrawn => ts!(
            tr: "Windows Update artık sunmuyor; Microsoft sürücüyü geri çekmiş olabilir",
            en: "Windows Update no longer offers it; Microsoft may have withdrawn the driver",
        ),
        RiskFlag::MadeForOtherMaker => ts!(
            tr: "büyük olasılıkla başka bir üreticinin bilgisayarları için yapılmış",
            en: "most likely made for another maker's PCs",
        ),
        RiskFlag::NoOtherDriver => ts!(
            tr: "Windows'ta başka uygun sürücü yok: bir cihaz çalışmayı bırakır",
            en: "Windows has no other matching driver: a device stops working",
        ),
        RiskFlag::MayLoseInput => ts!(
            tr: "klavye, fare ya da dokunmatik yüzey çalışmayabilir",
            en: "the keyboard, mouse or touchpad may stop working",
        ),
        RiskFlag::MayLoseNetwork => ts!(
            tr: "ağ bağlantısı gidebilir ve yeni bir sürücü indirilemeyebilir",
            en: "the network may be lost, and with it the way to download a driver",
        ),
    }
}

fn signature_text(s: SignatureKind) -> &'static str {
    match s {
        SignatureKind::Whql => {
            ts!(tr: "Microsoft tarafından WHQL imzalı", en: "WHQL signed by Microsoft")
        }
        SignatureKind::Attestation => ts!(
            tr: "Microsoft tarafından attestation imzalı",
            en: "attestation signed by Microsoft",
        ),
        SignatureKind::Inbox => ts!(tr: "Windows'un bir parçası", en: "part of Windows"),
        SignatureKind::TrustedPublisher => ts!(
            tr: "güvenilir bir yayıncı tarafından imzalı",
            en: "signed by a trusted publisher",
        ),
        SignatureKind::Untrusted => {
            ts!(tr: "imza güvenilir değil", en: "the signature is not trusted")
        }
        SignatureKind::Unsigned => ts!(tr: "imzasız", en: "unsigned"),
        SignatureKind::Unknown => {
            ts!(tr: "imza belirlenemedi", en: "the signature could not be determined")
        }
    }
}

fn device_line(out: &mut String, d: &DeviceLine) {
    out.push_str(&format!("\n    {}: ", d.name));
    let current = &d.current;
    match d.compared {
        Compared::NoDriver => out.push_str(ts!(
            tr: "şu anda çalışan bir sürücüsü yok",
            en: "has no working driver now",
        )),
        _ => out.push_str(&t!(
            tr: "yerini alacağı sürücü: {current}",
            en: "driver it replaces: {current}",
        )),
    }
    match d.compared {
        Compared::OlderVersion => out.push_str(ts!(
            tr: " (yeni sürücünün sürümü bundan DAHA DÜŞÜK)",
            en: " (the new driver's version is LOWER than this)",
        )),
        Compared::SameVersion => out.push_str(ts!(
            tr: " (yeni sürücüyle aynı sürüm)",
            en: " (the same version as the new driver)",
        )),
        Compared::Unknown => out.push_str(ts!(
            tr: " (kurulu sürüm bilinmiyor)",
            en: " (the installed version is unknown)",
        )),
        Compared::Newer | Compared::NoDriver => {}
    }
}

fn push_risks(out: &mut String, risks: &[RiskFlag]) {
    if !risks.is_empty() {
        let texts: Vec<&str> = risks.iter().map(|r| risk_text(*r)).collect();
        let texts = texts.join("; ");
        out.push_str(&t!(tr: "\n    Riskler: {texts}", en: "\n    Risks: {texts}"));
    }
}

/// The English plural ending for `n` things (Turkish needs none after a number).
fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Builds the dialog for `items` (in job order), in the current language.
pub fn build(items: &[ItemSummary], restore: RestoreLine) -> DialogText {
    let mut details = String::new();
    let (mut installs, mut rollbacks, mut deletes) = (0, 0, 0);
    let (mut removals, mut reinstalls) = (0, 0);
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            details.push_str("\n\n");
        }
        match item {
            ItemSummary::Install {
                devices,
                also_affected,
                provider,
                version,
                date,
                signature,
                risks,
            } => {
                installs += 1;
                let provider = provider
                    .as_deref()
                    .unwrap_or(ts!(tr: "sürücü", en: "driver"));
                let signature = signature_text(*signature);
                details.push_str(&t!(
                    tr: "Kur: {provider} {version} ({date}), {signature}. Kurulacağı cihazlar:",
                    en: "Install: {provider} {version} ({date}), {signature}. Devices it is installed on:",
                ));
                for d in devices {
                    device_line(&mut details, d);
                }
                if !also_affected.is_empty() {
                    details.push_str(ts!(
                        tr: "\n    Windows şu cihazları da bu sürücüye geçirir:",
                        en: "\n    Windows also moves these devices to this driver:",
                    ));
                    for d in also_affected {
                        device_line(&mut details, d);
                    }
                }
                push_risks(&mut details, risks);
            }
            ItemSummary::Rollback {
                device,
                restores,
                also_affected,
                risks,
            } => {
                rollbacks += 1;
                details.push_str(&t!(
                    tr: "Geri al: {device}. Geri dönülecek sürücü: {restores}",
                    en: "Roll back: {device}. Driver it goes back to: {restores}",
                ));
                if !also_affected.is_empty() {
                    let others = also_affected.join(", ");
                    details.push_str(&t!(
                        tr: "\n    Bunlar da değişir: {others}",
                        en: "\n    These change too: {others}",
                    ));
                }
                push_risks(&mut details, risks);
            }
            ItemSummary::DeleteBackup { device, entry_at } => {
                deletes += 1;
                details.push_str(&t!(
                    tr: "Sürücü yedeğini sil: {device} (yedek tarihi: {entry_at}). Bundan sonra bu sürücüye geri dönülemez.",
                    en: "Delete the driver backup: {device} (backup date: {entry_at}). After this, going back to this driver is not possible.",
                ));
            }
            ItemSummary::Remove {
                device,
                driver,
                also_affected,
                risks,
            } => {
                removals += 1;
                details.push_str(&t!(
                    tr: "Sürücüyü kaldır: {device}. Kaldırılacak sürücü: {driver}. Önce yedeği alınır.",
                    en: "Remove the driver: {device}. Driver that is removed: {driver}. It is backed up first.",
                ));
                if !also_affected.is_empty() {
                    let others = also_affected.join(", ");
                    details.push_str(&t!(
                        tr: "\n    Bu cihazlar da aynı sürücüyü kaybeder: {others}",
                        en: "\n    These devices lose the same driver too: {others}",
                    ));
                }
                push_risks(&mut details, risks);
            }
            ItemSummary::Reinstall {
                device,
                driver,
                risks,
            } => {
                reinstalls += 1;
                details.push_str(&t!(
                    tr: "Sürücüyü yeniden yükle: {device}. Aynı sürücü: {driver}",
                    en: "Reinstall the driver: {device}. The same driver: {driver}",
                ));
                push_risks(&mut details, risks);
            }
        }
    }
    let mut parts = Vec::new();
    if installs > 0 {
        let s = plural(installs);
        parts.push(t!(tr: "{installs} sürücü kurulumu", en: "{installs} driver install{s}"));
    }
    if rollbacks > 0 {
        let s = plural(rollbacks);
        parts.push(t!(tr: "{rollbacks} geri alma", en: "{rollbacks} rollback{s}"));
    }
    if deletes > 0 {
        let s = plural(deletes);
        parts.push(t!(tr: "{deletes} yedek silme", en: "{deletes} backup deletion{s}"));
    }
    if removals > 0 {
        let s = plural(removals);
        parts.push(t!(tr: "{removals} sürücü kaldırma", en: "{removals} driver removal{s}"));
    }
    if reinstalls > 0 {
        let s = plural(reinstalls);
        parts.push(t!(tr: "{reinstalls} yeniden yükleme", en: "{reinstalls} reinstall{s}"));
    }
    let restore_text = match restore {
        RestoreLine::NotNeeded => ts!(
            tr: "Hiçbir sürücü değişmeyeceği için geri yükleme noktası oluşturulmaz.",
            en: "No restore point is created, because no driver changes.",
        ),
        RestoreLine::WillTry {
            proceed_without: true,
        } => ts!(
            tr: "Driver Manager önce bir geri yükleme noktası oluşturmayı dener. Windows yeni bir nokta oluşturmazsa devam etmeyi kabul ettiniz.",
            en: "Driver Manager first tries to create a restore point. You agreed to continue if Windows does not create a new one.",
        ),
        RestoreLine::WillTry {
            proceed_without: false,
        } => ts!(
            tr: "Driver Manager önce bir geri yükleme noktası oluşturur. Windows yeni bir nokta oluşturmazsa hiçbir şeyi değiştirmez.",
            en: "Driver Manager first creates a restore point. If Windows does not create a new one, it changes nothing.",
        ),
    };
    let parts = parts.join(", ");
    DialogText {
        title: "Driver Manager".into(),
        instruction: t!(
            tr: "Bu bilgisayarda bu değişiklikler yapılsın mı? ({parts})",
            en: "Make these changes on this PC? ({parts})",
        ),
        content: t!(
            tr: "{restore_text}\nAyrıntılarda, Driver Manager'ın yönetici yetkili yardımcı programının denetlediği her cihaz, sürücü ve risk listelenir.",
            en: "{restore_text}\nThe details list every device, driver and risk that Driver Manager's administrator helper checked.",
        ),
        details,
        confirm_label: if installs > 0 || rollbacks > 0 {
            ts!(tr: "Sürücüleri değiştir", en: "Change drivers")
        } else if removals > 0 {
            ts!(tr: "Sürücüyü kaldır", en: "Remove driver")
        } else if reinstalls > 0 {
            ts!(tr: "Yeniden yükle", en: "Reinstall")
        } else {
            ts!(tr: "Yedekleri sil", en: "Delete backups")
        }
        .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(name: &str, compared: Compared) -> DeviceLine {
        DeviceLine {
            name: name.into(),
            current: "Contoso 30.0.0.1 (2023-01-01)".into(),
            compared,
        }
    }

    #[test]
    fn the_dialog_lists_every_item_and_the_restore_point() {
        let text = build(
            &[
                ItemSummary::Install {
                    devices: vec![line("GPU", Compared::Newer)],
                    also_affected: vec![line("HDMI Audio", Compared::OlderVersion)],
                    provider: Some("Contoso".into()),
                    version: DriverVersion([31, 0, 15, 5222]),
                    date: DriverDate::new(2024, 3, 9).expect("date"),
                    signature: SignatureKind::Attestation,
                    risks: vec![RiskFlag::DisplayFlicker, RiskFlag::BootCritical],
                },
                ItemSummary::Rollback {
                    device: "NIC".into(),
                    restores: "Contoso 1.2.3.4".into(),
                    also_affected: vec![],
                    risks: vec![],
                },
            ],
            RestoreLine::WillTry {
                proceed_without: false,
            },
        );
        assert_eq!(
            text.instruction,
            "Bu bilgisayarda bu değişiklikler yapılsın mı? (1 sürücü kurulumu, 1 geri alma)"
        );
        assert!(text.details.contains(
            "Kur: Contoso 31.0.15.5222 (2024-03-09), Microsoft tarafından attestation imzalı. Kurulacağı cihazlar:"
        ));
        assert!(
            text.details
                .contains("GPU: yerini alacağı sürücü: Contoso 30.0.0.1 (2023-01-01)")
        );
        assert!(
            text.details
                .contains("Windows şu cihazları da bu sürücüye geçirir:")
        );
        assert!(text.details.contains("HDMI Audio: yerini alacağı sürücü"));
        assert!(text.details.contains("DAHA DÜŞÜK"));
        assert!(text.details.contains("Windows'un başlaması için kritik"));
        assert!(
            text.details
                .contains("Geri al: NIC. Geri dönülecek sürücü: Contoso 1.2.3.4")
        );
        assert!(
            text.content
                .contains("Windows yeni bir nokta oluşturmazsa hiçbir şeyi değiştirmez")
        );
        assert_eq!(text.confirm_label, "Sürücüleri değiştir");

        let delete = build(
            &[ItemSummary::DeleteBackup {
                device: "NIC".into(),
                entry_at: "2026-12-01T10:00:00Z".into(),
            }],
            RestoreLine::NotNeeded,
        );
        assert!(delete.content.contains("geri yükleme noktası oluşturulmaz"));
        assert_eq!(delete.confirm_label, "Yedekleri sil");
    }

    #[test]
    fn removals_and_reinstalls_name_the_driver() {
        let restore = RestoreLine::WillTry {
            proceed_without: false,
        };
        let remove = build(
            &[ItemSummary::Remove {
                device: "GPU".into(),
                driver: "Contoso 30.0.0.1".into(),
                also_affected: vec!["HDMI Audio".into()],
                risks: vec![RiskFlag::NoOtherDriver],
            }],
            restore,
        );
        assert!(remove.instruction.contains("1 sürücü kaldırma"));
        assert!(
            remove
                .details
                .contains("Kaldırılacak sürücü: Contoso 30.0.0.1")
        );
        assert!(remove.details.contains("HDMI Audio"));
        assert!(remove.details.contains("çalışmayı bırakır"));
        assert_eq!(remove.confirm_label, "Sürücüyü kaldır");

        let reinstall = build(
            &[ItemSummary::Reinstall {
                device: "GPU".into(),
                driver: "Contoso 30.0.0.1".into(),
                risks: vec![],
            }],
            restore,
        );
        assert!(reinstall.details.contains("Aynı sürücü: Contoso 30.0.0.1"));
        assert_eq!(reinstall.confirm_label, "Yeniden yükle");
    }

    #[test]
    fn a_device_without_a_driver_says_so() {
        let text = build(
            &[ItemSummary::Install {
                devices: vec![line("Card reader", Compared::NoDriver)],
                also_affected: vec![],
                provider: None,
                version: DriverVersion([1, 0, 0, 0]),
                date: DriverDate::new(2024, 1, 1).expect("date"),
                signature: SignatureKind::Whql,
                risks: vec![],
            }],
            RestoreLine::WillTry {
                proceed_without: true,
            },
        );
        assert!(
            text.details
                .contains("Card reader: şu anda çalışan bir sürücüsü yok")
        );
        assert!(!text.details.contains("yerini alacağı"));
        assert!(!text.details.contains("Riskler"));
        assert!(text.content.contains("devam etmeyi kabul ettiniz"));
    }
}
