//! "Why this driver" (ARCHITECTURE.md 10.7) and "why no driver" (10.8, D30).
//!
//! Reasons are built only from facts the app checked or the source reported, in plain
//! words in the user's language (`dm_core::lang`), most important first. A candidate that
//! is not offered says first why not.

use dm_core::{
    candidate::{
        DriverCandidate, InstallMethod, MatchInfo, MatchKind, NotApplicableReason, Reason,
        ReasonKind, Verdict,
    },
    device::{Device, InboxKind},
    ids::SourceId,
    plan::RiskFlag,
    search::{CheckState, NoDriverExplanation, NoDriverReason, Rejection, ScreenStep},
    signature::SignatureKind,
    source::TrustTier,
    t, ts,
};

use crate::{
    matching::{Basis, Scored, WuLookup, installed_match},
    status::has_missing_driver,
};

/// The text of 9.2 for a Windows Update draft without a public download.
pub fn windows_update_only() -> &'static str {
    ts!(
        tr: "Windows Update bu bilgisayar için bu sürücüyü sunuyor, ancak herkese açık bir indirme yok. Sürücüyü Ayarlar > Windows Update bölümünden kurun.",
        en: "Windows Update offers this driver for this PC, but there is no public download. Install it from Settings > Windows Update.",
    )
}
/// Added to `windows_update_only` when the Microsoft Update Catalog source is off.
pub fn catalog_off_hint() -> &'static str {
    ts!(
        tr: "Microsoft Update Catalog kaynağını açarsanız uygulama sürücüyü indirebilir.",
        en: "Turn on the Microsoft Update Catalog source and the app can download the driver.",
    )
}
/// D23 wording.
pub fn built_for_older_windows() -> &'static str {
    ts!(
        tr: "Windows 7/8.1 için yapılmış ve Microsoft imzalı. Windows Update bu Windows sürümü için sunmuyor.",
        en: "Built for Windows 7/8.1 and signed by Microsoft. Windows Update does not offer it for this version of Windows.",
    )
}
/// D34 wording.
pub fn possibly_withdrawn() -> &'static str {
    ts!(
        tr: "Windows Update bu sürücüyü daha önce sunuyordu, artık sunmuyor. Microsoft sürücüyü geri çekmiş olabilir.",
        en: "Windows Update used to offer this driver and no longer does. Microsoft may have withdrawn it.",
    )
}
/// D22, R9 wording ([unverified] signal, V-40).
pub fn made_for_other_maker() -> &'static str {
    ts!(
        tr: "Büyük olasılıkla başka bir üreticinin bilgisayarları için yapılmış.",
        en: "Most likely made for another maker's PCs.",
    )
}
/// Marks the "to be confirmed" texts (a possible update, an unknown version), in both
/// languages: a check replaces the `ReasonKind::Version` reasons that contain either
/// (`recheck`), whichever language they were written in.
pub const TO_BE_CONFIRMED: [&str; 2] = ["doğrulanacak", "to be confirmed"];
/// Ends the "listed for it" estimates, which a check replaces too (`recheck`). Both
/// languages, as `TO_BE_CONFIRMED`.
pub const ESTIMATE_NOTE: [&str; 2] = [
    "Windows'un bunu nasıl sıralayacağı, paket denetlenene kadar yalnızca bir tahmindir.",
    "How Windows will rank this is only an estimate until the package is checked.",
];

/// A version reason that only estimates, which a check replaces. It matches the
/// constants above, which every such text is built from, in either language.
pub fn is_estimate_text(reason: &Reason) -> bool {
    reason.kind == ReasonKind::Version
        && TO_BE_CONFIRMED
            .iter()
            .chain(ESTIMATE_NOTE.iter())
            .any(|marker| reason.text.contains(marker))
}

fn reason(kind: ReasonKind, text: impl Into<String>) -> Reason {
    Reason {
        kind,
        text: text.into(),
    }
}

/// Why a candidate is not applicable, in one sentence.
pub fn not_applicable_text(reason: NotApplicableReason, inf_class: Option<&str>) -> String {
    match reason {
        NotApplicableReason::InfClass => {
            let class = inf_class.map_or_else(
                || ts!(tr: "donanım yazılımı, uzantı ya da yazılım bileşeni", en: "firmware, extension or software component").to_owned(),
                |c| c.trim().to_owned(),
            );
            t!(
                tr: "Bu cihaz için bir sürücü değil. Paket türü: {class}. Uygulama bu türdeki paketleri kurmaz.",
                en: "Not a driver for this device. Package type: {class}. The app does not install packages of this type.",
            )
        }
        NotApplicableReason::Architecture => t!(
            tr: "64 bit (x64) Windows için yapılmamış.",
            en: "Not built for 64-bit (x64) Windows.",
        ),
        NotApplicableReason::OsLabel => t!(
            tr: "Microsoft Update Catalog bunu yalnızca uygulamanın hiçbir zaman sürücü sunmadığı Windows sürümleri için listeliyor (Windows Vista öncesi ya da Dynamic Update yayınları).",
            en: "The Microsoft Update Catalog lists this only for Windows versions the app never offers drivers for (before Windows Vista, or Dynamic Update releases).",
        ),
        NotApplicableReason::DetailsGate => t!(
            tr: "Microsoft Update Catalog ayrıntıları cihazınızın kimliklerinden hiçbirini listelemiyor ya da paketin dilleri uymuyor.",
            en: "The Microsoft Update Catalog details list none of your device's IDs, or the package's languages do not fit.",
        ),
        NotApplicableReason::NoMatch => t!(
            tr: "Windows bunu bu cihazla eşleştirmiyor.",
            en: "Windows does not match this to this device.",
        ),
        NotApplicableReason::NoX64Package => t!(
            tr: "Pakette 64 bit (x64) Windows için sürücü yok.",
            en: "The package has no driver for 64-bit (x64) Windows.",
        ),
        NotApplicableReason::NoX64Binary => t!(
            tr: "Paketteki bir sürücü dosyası 64 bit (x64) Windows için yapılmamış.",
            en: "A driver file in the package is not built for 64-bit (x64) Windows.",
        ),
        NotApplicableReason::OsExcluded => t!(
            tr: "Paket bu Windows sürümünü desteklemiyor.",
            en: "The package does not support this version of Windows.",
        ),
        NotApplicableReason::DriverModelRemoved => t!(
            tr: "Paket, Windows'un artık desteklemediği bir sürücü modeli kullanıyor. Büyük olasılıkla çalışmaz.",
            en: "The package uses a driver model Windows no longer supports. It most likely will not work.",
        ),
        NotApplicableReason::PackageDefective => t!(
            tr: "Paket kusurlu: kurulum için gereken bir bölüm eksik.",
            en: "The package is defective: a section needed to install it is missing.",
        ),
    }
}

fn match_text(m: &MatchInfo) -> String {
    let id = &m.id;
    match (m.kind, m.position) {
        (MatchKind::HardwareId, 0) => t!(
            tr: "Cihazınızın en belirgin kimliği olan hardware ID ile eşleşiyor: `{id}`",
            en: "Matches your device's most specific ID, its hardware ID: `{id}`",
        ),
        (MatchKind::HardwareId, _) => t!(
            tr: "Cihazınızın bir hardware ID değeriyle eşleşiyor: `{id}`",
            en: "Matches one of your device's hardware IDs: `{id}`",
        ),
        (MatchKind::CompatibleId, _) => t!(
            tr: "Cihazınızın bir compatible ID değeriyle eşleşiyor: `{id}`. Bu, hardware ID eşleşmesinden daha az belirgindir.",
            en: "Matches one of your device's compatible IDs: `{id}`. This is less specific than a hardware ID match.",
        ),
    }
}

/// How the candidate's match compares with the installed driver's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchCompare {
    /// The candidate matches a hardware ID, the installed driver a compatible ID.
    HardwareBeatsCompatible,
    /// Same kind, a more specific ID.
    MoreSpecific,
    /// The installed driver matches a hardware ID, the candidate a compatible ID.
    InstalledHardware,
    /// Same kind, the installed driver's ID is more specific.
    InstalledMoreSpecific,
}

fn match_comparison(
    candidate: Option<&MatchInfo>,
    installed: Option<&MatchInfo>,
) -> Option<MatchCompare> {
    let (c, i) = (candidate?, installed?);
    match (c.kind, i.kind) {
        (MatchKind::HardwareId, MatchKind::CompatibleId) => {
            Some(MatchCompare::HardwareBeatsCompatible)
        }
        (MatchKind::CompatibleId, MatchKind::HardwareId) => Some(MatchCompare::InstalledHardware),
        _ if c.position < i.position => Some(MatchCompare::MoreSpecific),
        _ if c.position > i.position => Some(MatchCompare::InstalledMoreSpecific),
        _ => None,
    }
}

fn verdict_text(device: &Device, scored: &Scored) -> Option<String> {
    let c = &scored.candidate;
    let installed = installed_match(device);
    let comparison = match_comparison(c.matched.as_ref(), installed.as_ref());
    let text = match scored.basis {
        Basis::NotApplicable(reason) => not_applicable_text(reason, c.inf_class.as_deref()),
        Basis::UnsignedRank => t!(
            tr: "Windows bu paketi imzasız sayıyor, bu yüzden uygulama sunmuyor.",
            en: "Windows counts this package as unsigned, so the app does not offer it.",
        ),
        Basis::WindowsRank => match c.verdict {
            Verdict::FillsMissing => t!(
                tr: "Cihazınızın çalışan bir sürücüsü yok ve Windows bu sürücüyü cihazla eşleştiriyor.",
                en: "Your device has no working driver, and Windows matches this driver to it.",
            ),
            Verdict::BetterRank => match comparison {
                Some(MatchCompare::HardwareBeatsCompatible) => t!(
                    tr: "Windows bunu kurulu sürücüden daha iyi sıralıyor: hardware ID eşleşmesi, kurulu sürücünün compatible ID eşleşmesinden üstündür.",
                    en: "Windows ranks this above the installed driver: a hardware ID match beats the installed driver's compatible ID match.",
                ),
                Some(MatchCompare::MoreSpecific) => t!(
                    tr: "Windows bunu kurulu sürücüden daha iyi sıralıyor: daha belirgin bir kimlikle eşleşiyor.",
                    en: "Windows ranks this above the installed driver: it matches a more specific ID.",
                ),
                _ => t!(
                    tr: "Windows bunu kurulu sürücüden daha iyi sıralıyor.",
                    en: "Windows ranks this above the installed driver.",
                ),
            },
            Verdict::Newer => t!(
                tr: "Windows bunu kurulu sürücüyle aynı sıraya koyuyor ve bu sürücü daha yeni.",
                en: "Windows ranks this the same as the installed driver, and this driver is newer.",
            ),
            Verdict::Same => t!(
                tr: "Windows bunu kurulu sürücüyle aynı sıraya koyuyor; tarihi ve sürümü de aynı.",
                en: "Windows ranks this the same as the installed driver; its date and version are the same too.",
            ),
            Verdict::Older => t!(
                tr: "Windows bunu kurulu sürücüyle aynı sıraya koyuyor, ancak bu sürücü daha eski.",
                en: "Windows ranks this the same as the installed driver, but this driver is older.",
            ),
            Verdict::LowerRank => match comparison {
                Some(MatchCompare::InstalledHardware) => t!(
                    tr: "Windows kurulu sürücüyü tutar: kurulu sürücü bir hardware ID ile eşleşiyor, bu ise yalnızca bir compatible ID ile.",
                    en: "Windows keeps the installed driver: it matches a hardware ID, this one only a compatible ID.",
                ),
                Some(MatchCompare::InstalledMoreSpecific) => t!(
                    tr: "Windows kurulu sürücüyü tutar: kurulu sürücü daha belirgin bir kimlikle eşleşiyor.",
                    en: "Windows keeps the installed driver: it matches a more specific ID.",
                ),
                _ => t!(
                    tr: "Windows kurulu sürücüyü tutar: kurulu sürücü daha iyi sırada.",
                    en: "Windows keeps the installed driver: it ranks higher.",
                ),
            },
            Verdict::NotApplicable | Verdict::NeedsPackage => return None,
        },
        Basis::SameAsInstalled => t!(
            tr: "Sağlayıcısı, sürümü ve tarihi kurulu sürücüyle aynı.",
            en: "Its provider, version and date are the same as the installed driver's.",
        ),
        Basis::FillsMissing => {
            let basic = device
                .driver
                .as_ref()
                .is_some_and(|d| d.inbox == Some(InboxKind::BasicDisplay));
            let note = estimate_note();
            if basic {
                t!(
                    tr: "Görüntü bağdaştırıcınız temel görüntü sürücüsüyle çalışıyor ve bu sürücü onun için listelenmiş. {note}",
                    en: "Your display adapter runs on the basic display driver, and this driver is listed for it. {note}",
                )
            } else {
                t!(
                    tr: "Cihazınızın çalışan bir sürücüsü yok ve bu sürücü onun için listelenmiş. {note}",
                    en: "Your device has no working driver, and this driver is listed for it. {note}",
                )
            }
        }
        Basis::LowerMatch => match installed.as_ref().map(|m| m.kind) {
            Some(MatchKind::HardwareId) => t!(
                tr: "Windows kurulu sürücüyü tutar: kurulu sürücü daha belirgin bir hardware ID ile eşleşiyor.",
                en: "Windows keeps the installed driver: it matches a more specific hardware ID.",
            ),
            _ => t!(
                tr: "Windows kurulu sürücüyü tutar: kurulu sürücü daha belirgin bir kimlikle eşleşiyor.",
                en: "Windows keeps the installed driver: it matches a more specific ID.",
            ),
        },
        Basis::VendorConfident => match c.verdict {
            Verdict::BetterRank => t!(
                tr: "Tahmin: kurulu sürücüden daha belirgin bir kimlikle eşleşiyor ve daha yeni.",
                en: "Estimate: it matches a more specific ID than the installed driver and is newer.",
            ),
            _ => t!(
                tr: "Tahmin: kurulu sürücüyle aynı kimlikle eşleşiyor ve daha yeni.",
                en: "Estimate: it matches the same ID as the installed driver and is newer.",
            ),
        },
        Basis::ToBeConfirmed => match c.install_method {
            InstallMethod::WindowsUpdateOnly => t!(
                tr: "Olası güncelleme, doğrulanacak: bunu yalnızca Windows Update sıralayıp kurabilir.",
                en: "Possible update, to be confirmed: only Windows Update can rank and install it.",
            ),
            InstallMethod::VendorInstaller => t!(
                tr: "Olası güncelleme, doğrulanacak: üreticinin kurulum programı çalışmadan sıralanamaz.",
                en: "Possible update, to be confirmed: it cannot be ranked without running the vendor's installer.",
            ),
            _ => t!(
                tr: "Olası güncelleme, doğrulanacak: Windows bunu ancak paket indirildikten sonra sıralayabilir.",
                en: "Possible update, to be confirmed: Windows can rank it only after the package is downloaded.",
            ),
        },
    };
    Some(text)
}

/// The estimate note of the current language (the `ESTIMATE_NOTE` entry for it).
fn estimate_note() -> &'static str {
    ts!(
        tr: "Windows'un bunu nasıl sıralayacağı, paket denetlenene kadar yalnızca bir tahmindir.",
        en: "How Windows will rank this is only an estimate until the package is checked.",
    )
}

fn dates_text(device: &Device, c: &DriverCandidate) -> Option<String> {
    if c.date.is_none() && c.version.is_none() {
        return None;
    }
    let describe = |date: Option<String>, version: Option<String>| match (date, version) {
        (Some(d), Some(v)) => t!(tr: "tarih {d}, sürüm {v}", en: "date {d}, version {v}"),
        (Some(d), None) => t!(
            tr: "tarih {d}, sürüm doğrulanacak",
            en: "date {d}, version to be confirmed",
        ),
        (None, Some(v)) => t!(tr: "sürüm {v}", en: "version {v}"),
        (None, None) => String::new(),
    };
    let candidate = describe(
        c.date.map(|d| d.to_string()),
        c.version.map(|v| v.to_string()),
    );
    let mut text = capitalize(&candidate);
    text.push('.');
    if let Some(driver) = &device.driver {
        let installed = describe(
            driver.date.map(|d| d.to_string()),
            driver.version.map(|v| v.to_string()),
        );
        if !installed.is_empty() {
            text.push_str(ts!(tr: " Kurulu sürücü: ", en: " Installed driver: "));
            text.push_str(&installed);
            text.push('.');
        }
    }
    Some(text)
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn signature_text(c: &DriverCandidate) -> Option<&'static str> {
    if c.install_method == InstallMethod::WindowsUpdateOnly {
        return None;
    }
    let checked = c.trust == TrustTier::LocalCopy;
    Some(match (c.signature, checked) {
        (SignatureKind::Whql, true) => ts!(
            tr: "Microsoft imzalı (Windows Hardware Compatibility Publisher, WHQL).",
            en: "Signed by Microsoft (Windows Hardware Compatibility Publisher, WHQL).",
        ),
        (SignatureKind::Inbox, _) => {
            ts!(tr: "Windows ile birlikte gelir.", en: "Ships with Windows.")
        }
        (SignatureKind::Attestation, true) => ts!(
            tr: "Microsoft tarafından attestation yoluyla, Windows donanım testlerinden geçmeden imzalanmış.",
            en: "Signed by Microsoft through attestation, without passing the Windows hardware tests.",
        ),
        (SignatureKind::TrustedPublisher, true) => ts!(
            tr: "Üreticinin bilinen yayıncısı tarafından imzalanmış.",
            en: "Signed by the vendor's known publisher.",
        ),
        (SignatureKind::Untrusted, true) => ts!(
            tr: "İmzası, uygulamanın kabul ettiği imzalardan değil.",
            en: "Its signature is not one the app accepts.",
        ),
        (SignatureKind::Unsigned, true) => ts!(tr: "İmzalı değil.", en: "Not signed."),
        (SignatureKind::Unknown, true) => ts!(
            tr: "İmzası doğrulanamadı.",
            en: "Its signature could not be checked.",
        ),
        (SignatureKind::Whql, false) => ts!(
            tr: "Microsoft imzalı (WHQL) olması bekleniyor. Uygulama imzayı indirdikten sonra denetler.",
            en: "Expected to be signed by Microsoft (WHQL). The app checks the signature after downloading.",
        ),
        (SignatureKind::Attestation, false) => ts!(
            tr: "Microsoft tarafından attestation yoluyla imzalanmış olması bekleniyor. Uygulama imzayı indirdikten sonra denetler.",
            en: "Expected to be signed by Microsoft through attestation. The app checks the signature after downloading.",
        ),
        (_, false) => ts!(
            tr: "Uygulama imzayı indirdikten sonra denetler.",
            en: "The app checks the signature after downloading.",
        ),
    })
}

fn source_texts(scored: &Scored) -> Vec<String> {
    let c = &scored.candidate;
    let mut texts = Vec::new();
    match (c.source, scored.lookup) {
        (SourceId::WindowsUpdate, Some(WuLookup::NoPublicEntry)) => {
            texts.push(windows_update_only().to_owned());
        }
        (SourceId::WindowsUpdate, Some(WuLookup::CatalogOff)) => {
            texts.push(format!("{} {}", windows_update_only(), catalog_off_hint()));
        }
        _ => {}
    }
    let name = scored.source_name;
    match c.source {
        SourceId::WindowsUpdate if c.optional => {
            texts.push(t!(
                tr: "Windows Update'in sunduğu isteğe bağlı bir güncelleme.",
                en: "An optional update offered by Windows Update.",
            ));
        }
        SourceId::WindowsUpdate => {
            texts.push(t!(
                tr: "Windows Update bu bilgisayar için sunuyor.",
                en: "Windows Update offers it for this PC.",
            ));
        }
        SourceId::MicrosoftUpdateCatalog => {
            let mut text = t!(
                tr: "Microsoft Update Catalog'da bulundu. Bu, belgelenmemiş bir kaynaktır.",
                en: "Found in the Microsoft Update Catalog. This is an undocumented source.",
            );
            if c.risks.contains(&RiskFlag::NotOfferedByWindowsUpdate) {
                text.push_str(ts!(
                    tr: " Windows Update bunu bu bilgisayara sunmuyor.",
                    en: " Windows Update does not offer it to this PC.",
                ));
            }
            texts.push(text);
        }
        SourceId::DriverStore => {
            texts.push(t!(
                tr: "Zaten bu bilgisayarda (Driver Store). Windows tarafından sıralandı.",
                en: "Already on this PC (Driver Store). Ranked by Windows.",
            ));
        }
        _ if c.trust == TrustTier::FragileScrape => {
            texts.push(t!(
                tr: "Bulan kaynak: {name}. Bu, belgelenmemiş bir kaynaktır.",
                en: "Found by: {name}. This is an undocumented source.",
            ));
        }
        _ => texts.push(t!(tr: "Bulan kaynak: {name}.", en: "Found by: {name}.")),
    }
    if c.source == SourceId::WindowsUpdate && scored.lookup == Some(WuLookup::Failed) {
        texts.push(t!(
            tr: "Uygulama indirme adresini henüz bulamadı. İndirmeden önce yeniden dener.",
            en: "The app has not found the download address yet. It tries again before downloading.",
        ));
    }
    if !scored.also_found_by.is_empty() {
        let names: Vec<&str> = scored.also_found_by.iter().map(|(_, name)| *name).collect();
        let names = names.join(", ");
        texts.push(t!(
            tr: "Bunu bulan diğer kaynaklar: {names}.",
            en: "Also found by: {names}.",
        ));
    }
    texts
}

fn older_windows_text(device: &Device, c: &DriverCandidate) -> String {
    let mut text = built_for_older_windows().to_owned();
    if let Some(date) = c.date {
        text.push_str(&t!(tr: " Yayın tarihi: {date}.", en: " Release date: {date}."));
    }
    if device.driver.as_ref().is_some_and(|d| {
        matches!(
            d.inbox,
            Some(InboxKind::Generic | InboxKind::DeviceSpecific)
        )
    }) {
        text.push_str(ts!(
            tr: " Cihazınız şu anda Windows ile gelen bir sürücü kullanıyor.",
            en: " Your device now uses a driver that ships with Windows.",
        ));
    }
    text
}

fn warning_texts(device: &Device, c: &DriverCandidate) -> Vec<String> {
    let mut texts = Vec::new();
    if c.risks.contains(&RiskFlag::PossiblyWithdrawn) {
        texts.push(possibly_withdrawn().to_owned());
    }
    if c.risks.contains(&RiskFlag::BuiltForOlderWindows) {
        texts.push(older_windows_text(device, c));
    }
    if c.risks.contains(&RiskFlag::MadeForOtherMaker) {
        texts.push(made_for_other_maker().to_owned());
    }
    if c.risks.contains(&RiskFlag::ReplacesOemDriver) {
        texts.push(t!(
            tr: "Bir yonga üreticisinin sürücüsü: bilgisayarınızın üreticisinin sağladığı sürücünün yerini alır.",
            en: "A chip maker's driver: it replaces the driver your PC's maker provides.",
        ));
    }
    texts
}

/// The reasons of one candidate, most important first.
pub(crate) fn reasons(device: &Device, scored: &Scored) -> Vec<Reason> {
    let c = &scored.candidate;
    if let Basis::NotApplicable(not_applicable) = scored.basis {
        let mut list = vec![reason(
            ReasonKind::Compatibility,
            not_applicable_text(not_applicable, c.inf_class.as_deref()),
        )];
        list.extend(
            source_texts(scored)
                .into_iter()
                .map(|t| reason(ReasonKind::Source, t)),
        );
        return list;
    }

    let verdict = verdict_text(device, scored).map(|t| reason(ReasonKind::Version, t));
    let mut list = Vec::new();
    let warnings: Vec<Reason> = warning_texts(device, c)
        .into_iter()
        .map(|t| reason(ReasonKind::Warning, t))
        .collect();
    // Hidden by D34: the warning says why first.
    let withdrawn = c.risks.contains(&RiskFlag::PossiblyWithdrawn);
    if withdrawn {
        list.extend(warnings.iter().take(1).cloned());
    }
    // Not offered: the verdict says why first.
    if !c.verdict.is_offer() {
        list.extend(verdict.clone());
    }
    if let Some(m) = &c.matched {
        list.push(reason(ReasonKind::Match, match_text(m)));
    }
    if c.verdict.is_offer() {
        list.extend(verdict);
    }
    if let Some(text) = dates_text(device, c) {
        list.push(reason(ReasonKind::Version, text));
    }
    if let Some(text) = signature_text(c) {
        list.push(reason(ReasonKind::Signature, text));
    }
    list.extend(
        source_texts(scored)
            .into_iter()
            .map(|t| reason(ReasonKind::Source, t)),
    );
    list.extend(warnings.into_iter().skip(usize::from(withdrawn)));
    list
}

/// The device cannot be identified (R12): no hardware IDs, or vendor ID 0000 or FFFF.
pub fn is_unidentified(device: &Device) -> bool {
    let Some(first) = device.hardware_ids.first() else {
        return true;
    };
    let upper = first.to_ascii_uppercase();
    ["VEN_", "VID_"].iter().any(|tag| {
        upper.find(tag).is_some_and(|at| {
            let id = upper.get(at + 4..at + 8).unwrap_or_default();
            id == "0000" || id == "FFFF"
        })
    })
}

/// The check that turned a candidate down and its sentence, or `None` when it is listed
/// as a possible driver.
fn rejection(device: &Device, scored: &Scored) -> Option<Rejection> {
    let c = &scored.candidate;
    let step = match scored.basis {
        Basis::NotApplicable(reason) => match reason {
            NotApplicableReason::InfClass => ScreenStep::InfClass,
            NotApplicableReason::Architecture => ScreenStep::Architecture,
            NotApplicableReason::OsLabel => ScreenStep::OsLabel,
            NotApplicableReason::DetailsGate => ScreenStep::DetailsGate,
            NotApplicableReason::NoMatch => ScreenStep::Rank,
            NotApplicableReason::NoX64Package
            | NotApplicableReason::NoX64Binary
            | NotApplicableReason::OsExcluded
            | NotApplicableReason::DriverModelRemoved
            | NotApplicableReason::PackageDefective => ScreenStep::Package,
        },
        Basis::UnsignedRank => ScreenStep::Signature,
        _ if c.risks.contains(&RiskFlag::PossiblyWithdrawn) => ScreenStep::PossiblyWithdrawn,
        _ if c.hidden_by_default && c.risks.contains(&RiskFlag::BuiltForOlderWindows) => {
            ScreenStep::OlderWindows
        }
        _ if matches!(
            c.verdict,
            Verdict::Same | Verdict::Older | Verdict::LowerRank
        ) =>
        {
            ScreenStep::Rank
        }
        _ => return None,
    };
    let detail = match step {
        ScreenStep::PossiblyWithdrawn => possibly_withdrawn().to_owned(),
        ScreenStep::OlderWindows => t!(
            tr: "Windows 7/8.1 için yapılmış. Bunun yerine bu Windows sürümü için yapılmış bir sürücü sunuluyor.",
            en: "Built for Windows 7/8.1. A driver built for this version of Windows is offered instead.",
        ),
        _ => verdict_text(device, scored).unwrap_or_default(),
    };
    Some(Rejection {
        source: c.source,
        candidate: Some(c.id.clone()),
        title: c.title.clone(),
        step,
        detail,
    })
}

/// 10.8: why no driver is offered, for a device that is missing its driver or runs on a
/// driver that ships with Windows, once a source has answered for it. `None` while no
/// source has reached the device (never "no driver" for a device not searched), when it
/// has a listed offer or a to-be-confirmed candidate, or for other devices.
pub(crate) fn no_driver(
    device: &Device,
    scored: &[Scored],
    check: CheckState,
) -> Option<NoDriverExplanation> {
    if !matches!(
        check,
        CheckState::Partial | CheckState::CatalogPending | CheckState::Complete
    ) {
        return None;
    }
    let missing = has_missing_driver(device);
    let inbox = device.driver.as_ref().and_then(|d| d.inbox);
    if !missing && inbox.is_none() {
        return None;
    }
    let open = scored.iter().any(|s| {
        !s.candidate.hidden_by_default
            && (s.candidate.verdict.is_offer() || s.candidate.verdict.is_pending())
    });
    if open {
        return None;
    }

    let applicable: Vec<&Scored> = scored
        .iter()
        .filter(|s| s.candidate.verdict != Verdict::NotApplicable)
        .collect();
    let reason = if is_unidentified(device) {
        NoDriverReason::Unidentified
    } else if !missing {
        NoDriverReason::InboxIsBest
    } else if !scored.is_empty() && applicable.is_empty() {
        // Every candidate failed a metadata check: the reason those checks map to when
        // they agree (D26, D30); R3 is provisional in Phase 3.
        let mut mapped = scored
            .iter()
            .filter_map(|s| s.candidate.not_applicable)
            .map(NotApplicableReason::no_driver_reason);
        let first = mapped.next();
        match first {
            Some(r) if mapped.all(|m| m == r) => r,
            _ => NoDriverReason::NoOfficialSource,
        }
    } else if !applicable.is_empty()
        && applicable
            .iter()
            .all(|s| s.candidate.risks.contains(&RiskFlag::MadeForOtherMaker))
    {
        NoDriverReason::OemTargetedOnly
    } else {
        NoDriverReason::NoOfficialSource
    };

    Some(NoDriverExplanation {
        reason,
        provisional: reason != NoDriverReason::InboxIsBest,
        incomplete: matches!(check, CheckState::Partial | CheckState::CatalogPending),
        evidence: scored.iter().filter_map(|s| rejection(device, s)).collect(),
    })
}

/// One plain sentence per no-driver reason, for logs and tests. The UI words them itself;
/// none says that only unofficial sites have a driver.
pub fn no_driver_text(reason: NoDriverReason) -> &'static str {
    match reason {
        NoDriverReason::InboxIsBest => ts!(
            tr: "Bulunan en iyi sürücü, Windows ile gelen sürücü.",
            en: "The best driver found is the one that ships with Windows.",
        ),
        NoDriverReason::NoX64Package => ts!(
            tr: "Bulunan paketlerin hiçbirinde 64 bit (x64) Windows için sürücü yok.",
            en: "None of the packages found has a driver for 64-bit (x64) Windows.",
        ),
        NoDriverReason::OsExcluded => ts!(
            tr: "Bulunan paketler bu Windows sürümü için yapılmamış.",
            en: "The packages found are not built for this version of Windows.",
        ),
        NoDriverReason::DriverModelRemoved => ts!(
            tr: "Bulunan paketler, Windows'un artık desteklemediği bir sürücü modeli kullanıyor.",
            en: "The packages found use a driver model Windows no longer supports.",
        ),
        NoDriverReason::SignatureNotAccepted => ts!(
            tr: "Bulunan paketlerin hiçbirinde uygulamanın kabul ettiği bir imza yok.",
            en: "None of the packages found has a signature the app accepts.",
        ),
        NoDriverReason::BlockedVulnerable => ts!(
            tr: "Bulunan paketler, güvenlik açığı bilinen sürücüler.",
            en: "The packages found are drivers with known vulnerabilities.",
        ),
        NoDriverReason::BlockedHvci => ts!(
            tr: "Bulunan paketler, bellek bütünlüğü açıkken yüklenmez.",
            en: "The packages found do not load while memory integrity is on.",
        ),
        NoDriverReason::ManagedByPolicy => ts!(
            tr: "Bu bilgisayardaki sürücü güncellemelerini kuruluşunuz yönetiyor.",
            en: "Your organization manages driver updates on this PC.",
        ),
        NoDriverReason::OemTargetedOnly => ts!(
            tr: "Bulunan paketler büyük olasılıkla başka bir üreticinin bilgisayarları için yapılmış.",
            en: "The packages found are most likely made for another maker's PCs.",
        ),
        NoDriverReason::VendorArchiveGone => ts!(
            tr: "Üreticinin bu cihaz için sürücü arşivi artık yok.",
            en: "The vendor's driver archive for this device is gone.",
        ),
        NoDriverReason::NoOfficialSource => ts!(
            tr: "Uygulamanın kullandığı resmî kaynakların hiçbirinde bu cihaz için sürücü yok. Uygulama resmî olmayan indirme sitelerini kullanmaz.",
            en: "None of the official sources the app uses has a driver for this device. The app does not use unofficial download sites.",
        ),
        NoDriverReason::PackageDefective => ts!(
            tr: "Bulunan tek paket kusurlu.",
            en: "The only package found is defective.",
        ),
        NoDriverReason::Unidentified => ts!(
            tr: "Cihaz tanımlanamıyor.",
            en: "The device cannot be identified.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use dm_core::{
        candidate::OsLabelClass,
        device::DeviceStatus,
        search::{CoverageState, SourceCoverage},
        source::CandidateDraft,
    };

    use super::*;
    use crate::{
        matching::{
            DeviceOutcome, evaluate_device, not_reached,
            tests::{CATALOG, WU, complete, date, draft, nic, nic_on_realtek, sourced, system},
        },
        status::tests::{set_inbox, with_problem},
    };

    fn outcome(
        device: &Device,
        drafts: Vec<crate::matching::SourcedDraft>,
        coverage: Vec<SourceCoverage>,
    ) -> DeviceOutcome {
        let before = crate::status::status_before_search(device, &Default::default());
        evaluate_device(device, before, &system(), &drafts, coverage)
    }

    #[test]
    fn unidentified_devices() {
        let mut d = nic();
        assert!(!is_unidentified(&d));
        d.hardware_ids = vec![r"PCI\VEN_FFFF&DEV_0001".into()];
        assert!(is_unidentified(&d));
        d.hardware_ids = vec![r"USB\VID_0000&PID_0000".into()];
        assert!(is_unidentified(&d));
        d.hardware_ids.clear();
        assert!(is_unidentified(&d));
    }

    #[test]
    fn inbox_drivers_with_nothing_better_are_r1_and_final() {
        let mut inbox = nic_on_realtek();
        inbox.driver.as_mut().unwrap().inf_name = "netrtl64.inf".into();
        let inbox = set_inbox(inbox, false);
        assert_eq!(
            inbox.driver.as_ref().unwrap().inbox,
            Some(InboxKind::DeviceSpecific)
        );
        let same = CandidateDraft {
            version: inbox.driver.as_ref().unwrap().version,
            date: inbox.driver.as_ref().unwrap().date,
            ..draft("same")
        };
        let o = outcome(
            &inbox,
            vec![sourced(CATALOG, same)],
            vec![complete(SourceId::MicrosoftUpdateCatalog)],
        );
        assert_eq!(o.update.status, DeviceStatus::UpToDate);
        let n = o.no_driver.unwrap();
        assert_eq!(n.reason, NoDriverReason::InboxIsBest);
        assert!(!n.provisional && !n.incomplete);
        assert_eq!(n.evidence.len(), 1);
        assert_eq!(n.evidence[0].step, ScreenStep::Rank);
        assert_eq!(o.update.no_driver_reason, Some(NoDriverReason::InboxIsBest));
    }

    #[test]
    fn never_offered_labels_only_give_a_provisional_r3() {
        let missing = with_problem(nic(), 28);
        let xp = CandidateDraft {
            os_label_class: Some(OsLabelClass::PreVista),
            ..draft("xp")
        };
        let o = outcome(
            &missing,
            vec![sourced(CATALOG, xp)],
            vec![complete(SourceId::MicrosoftUpdateCatalog)],
        );
        let n = o.no_driver.unwrap();
        assert_eq!(n.reason, NoDriverReason::OsExcluded);
        assert!(n.provisional);
        assert_eq!(n.evidence[0].step, ScreenStep::OsLabel);
    }

    #[test]
    fn mixed_or_missing_evidence_is_r11_and_other_makers_r9() {
        let missing = with_problem(nic(), 28);
        let o = outcome(&missing, vec![], vec![complete(SourceId::WindowsUpdate)]);
        assert_eq!(
            o.no_driver.unwrap().reason,
            NoDriverReason::NoOfficialSource
        );

        let fw = CandidateDraft {
            inf_class: Some("Firmware".into()),
            ..draft("fw")
        };
        let gate = CandidateDraft {
            screened_out: Some(NotApplicableReason::DetailsGate),
            ..draft("gate")
        };
        let o = outcome(
            &missing,
            vec![sourced(WU, fw), sourced(CATALOG, gate)],
            vec![
                complete(SourceId::WindowsUpdate),
                complete(SourceId::MicrosoftUpdateCatalog),
            ],
        );
        let n = o.no_driver.unwrap();
        assert_eq!(n.reason, NoDriverReason::NoOfficialSource);
        assert_eq!(n.evidence.len(), 2);

        // Hidden, withdrawn, made for another maker: R9.
        let other = CandidateDraft {
            risks: vec![RiskFlag::MadeForOtherMaker, RiskFlag::PossiblyWithdrawn],
            ..draft("oem")
        };
        let o = outcome(
            &missing,
            vec![sourced(CATALOG, other)],
            vec![complete(SourceId::MicrosoftUpdateCatalog)],
        );
        assert_eq!(o.no_driver.unwrap().reason, NoDriverReason::OemTargetedOnly);
    }

    #[test]
    fn incomplete_searches_say_so_and_unreached_devices_get_no_answer() {
        let missing = with_problem(nic(), 28);
        let partial = SourceCoverage {
            too_many_results: false,
            state: CoverageState::Partial,
            ..complete(SourceId::MicrosoftUpdateCatalog)
        };
        let o = outcome(&missing, vec![], vec![partial]);
        let n = o.no_driver.unwrap();
        assert!(n.incomplete && n.provisional);
        assert_eq!(o.update.check, CheckState::Partial);

        let o = outcome(&missing, vec![], vec![not_reached(SourceId::WindowsUpdate)]);
        assert_eq!(o.update.check, CheckState::NotCheckedYet);
        assert!(o.no_driver.is_none() && o.update.no_driver_reason.is_none());
    }

    #[test]
    fn third_party_drivers_and_open_candidates_get_no_explanation() {
        let o = outcome(
            &nic_on_realtek(),
            vec![],
            vec![complete(SourceId::WindowsUpdate)],
        );
        assert!(o.no_driver.is_none());
        let missing = with_problem(nic(), 28);
        let o = outcome(
            &missing,
            vec![sourced(WU, draft("x"))],
            vec![complete(SourceId::WindowsUpdate)],
        );
        assert!(o.no_driver.is_none());
    }

    #[test]
    fn reasons_follow_the_documented_wording() {
        let installed = nic_on_realtek();
        let wu = CandidateDraft {
            optional: true,
            date: Some(date(2026, 3, 1)),
            matched_id: Some(r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15".into()),
            ..draft("opt")
        };
        let o = outcome(
            &installed,
            vec![sourced(WU, wu)],
            vec![complete(SourceId::WindowsUpdate)],
        );
        let texts: Vec<&str> = o.candidates[0]
            .candidate
            .reasons
            .iter()
            .map(|r| r.text.as_str())
            .collect();
        assert_eq!(
            texts,
            [
                "Olası güncelleme, doğrulanacak: Windows bunu ancak paket indirildikten sonra sıralayabilir.",
                r"Cihazınızın en belirgin kimliği olan hardware ID ile eşleşiyor: `PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15`",
                "Tarih 2026-03-01, sürüm doğrulanacak. Kurulu sürücü: tarih 2025-07-09, sürüm 1168.26.50.2025.",
                "Microsoft imzalı (WHQL) olması bekleniyor. Uygulama imzayı indirdikten sonra denetler.",
                "Windows Update'in sunduğu isteğe bağlı bir güncelleme.",
            ]
        );
        assert!(
            no_driver_text(NoDriverReason::NoOfficialSource)
                .contains("resmî olmayan indirme sitelerini kullanmaz")
        );
    }

    #[test]
    fn reasons_are_english_when_the_language_is_english() {
        use dm_core::lang::{Language, with};
        let installed = nic_on_realtek();
        let wu = CandidateDraft {
            optional: true,
            date: Some(date(2026, 3, 1)),
            matched_id: Some(r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15".into()),
            ..draft("opt")
        };
        let o = with(Language::En, || {
            outcome(
                &installed,
                vec![sourced(WU, wu)],
                vec![complete(SourceId::WindowsUpdate)],
            )
        });
        let texts: Vec<&str> = o.candidates[0]
            .candidate
            .reasons
            .iter()
            .map(|r| r.text.as_str())
            .collect();
        assert_eq!(
            texts,
            [
                "Possible update, to be confirmed: Windows can rank it only after the package is downloaded.",
                r"Matches your device's most specific ID, its hardware ID: `PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15`",
                "Date 2026-03-01, version to be confirmed. Installed driver: date 2025-07-09, version 1168.26.50.2025.",
                "Expected to be signed by Microsoft (WHQL). The app checks the signature after downloading.",
                "An optional update offered by Windows Update.",
            ]
        );
        assert!(
            with(Language::En, || no_driver_text(
                NoDriverReason::NoOfficialSource
            ))
            .contains("does not use unofficial download sites")
        );
    }

    #[test]
    fn estimates_are_recognised_in_either_language() {
        use dm_core::lang::{Language, with};
        let version = |text: String| Reason {
            kind: ReasonKind::Version,
            text,
        };
        for written in [Language::Tr, Language::En] {
            let note = version(with(written, || format!("x. {}", estimate_note())));
            let pending = version(with(
                written,
                || t!(tr: "tarih 2026-03-01, sürüm doğrulanacak", en: "date 2026-03-01, version to be confirmed"),
            ));
            for now in [Language::Tr, Language::En] {
                assert!(
                    with(now, || is_estimate_text(&note)),
                    "{written:?} read in {now:?}"
                );
                assert!(
                    with(now, || is_estimate_text(&pending)),
                    "{written:?} read in {now:?}"
                );
            }
        }
        // The constants are what the texts are built from.
        assert_eq!(with(Language::Tr, estimate_note), ESTIMATE_NOTE[0]);
        assert_eq!(with(Language::En, estimate_note), ESTIMATE_NOTE[1]);
    }
}
