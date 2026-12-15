//! What a job learned about a candidate goes back into the stored search results
//! (ARCHITECTURE.md 7.3, CONTRACTS.md 18): after a dry run the candidate takes the
//! oracle's verdict and rank and the verified signature, a Windows Update result without a
//! public download becomes `WindowsUpdateOnly`, and a package resolved during the job is
//! kept. The device's badge, best candidate and no-driver reason are then recomputed with
//! the rules of 10.5 and 10.6, so a candidate the oracle confirms becomes an offer.

use std::cmp::Ordering;

use dm_core::{
    candidate::{
        DriverCandidate, InstallMethod, NotApplicableReason, PackageRef, Reason, ReasonKind,
        Verdict,
    },
    ids::{CandidateId, SourceId},
    ipc::{DeviceUpdate, DeviceView},
    rank::DriverRank,
    signature::SignatureKind,
    source::TrustTier,
};

use crate::{
    explain::is_estimate_text,
    matching::{CandidateRecord, status_after_search},
    search::SearchState,
};

/// What a job found out about one candidate. `None` fields stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CandidateCheck {
    pub candidate: Option<CandidateId>,
    pub verdict: Option<Verdict>,
    /// Set with `Verdict::NotApplicable`.
    pub not_applicable: Option<NotApplicableReason>,
    /// The rank the oracle computed for the device.
    pub rank: Option<DriverRank>,
    pub signature: Option<SignatureKind>,
    pub install_method: Option<InstallMethod>,
    pub package: Option<PackageRef>,
    /// Put first in the candidate's reasons, replacing the "to be confirmed" estimate.
    pub reason: Option<String>,
    /// RFC 3339 UTC time the oracle confirmed the verdict on this PC (a dry run); copied to
    /// `DriverCandidate::checked_at`.
    pub checked_at: Option<String>,
}

/// 1 = Microsoft, 2 = PC maker, 3 = chip vendor, 4 = a copy already on this PC: the
/// spec's source order, as `SourceDescriptor::priority` gives it (CONTRACTS.md 14).
fn source_priority(source: SourceId) -> u8 {
    match source {
        SourceId::WindowsUpdate | SourceId::MicrosoftUpdateCatalog => 1,
        SourceId::Dell
        | SourceId::Hp
        | SourceId::Lenovo
        | SourceId::Asus
        | SourceId::Acer
        | SourceId::Msi
        | SourceId::Surface => 2,
        SourceId::Nvidia | SourceId::Amd | SourceId::Intel | SourceId::Realtek => 3,
        SourceId::DriverStore | SourceId::WindowsOld | SourceId::LocalFolder => 4,
    }
}

fn tier_order(tier: TrustTier) -> u8 {
    match tier {
        TrustTier::OfficialApi => 0,
        TrustTier::OfficialCatalog => 1,
        TrustTier::FragileScrape => 2,
        TrustTier::LocalCopy => 3,
        TrustTier::LinkOnly => 4,
    }
}

/// 10.5 items 2 and 3, the order `matching` uses: the Windows rule (rank, newer date,
/// higher version when both are known), then source priority, then trust tier.
fn preference(a: &DriverCandidate, b: &DriverCandidate) -> Ordering {
    let rank = |c: &DriverCandidate| c.estimated_rank.unwrap_or(DriverRank(u32::MAX));
    rank(a)
        .cmp(&rank(b))
        .then_with(|| b.date.cmp(&a.date))
        .then_with(|| match (a.version, b.version) {
            (Some(x), Some(y)) => y.cmp(&x),
            _ => Ordering::Equal,
        })
        .then_with(|| source_priority(a.source).cmp(&source_priority(b.source)))
        .then_with(|| tier_order(a.trust).cmp(&tier_order(b.trust)))
        .then_with(|| a.id.cmp(&b.id))
}

/// Offers first, then the other listed candidates, then the hidden ones.
fn group(c: &DriverCandidate) -> u8 {
    if c.hidden_by_default {
        2
    } else if c.verdict.is_offer() {
        0
    } else {
        1
    }
}

fn apply_to_candidate(record: &mut CandidateRecord, check: &CandidateCheck) {
    let c = &mut record.candidate;
    if let Some(verdict) = check.verdict {
        c.verdict = verdict;
        c.not_applicable = if verdict == Verdict::NotApplicable {
            check.not_applicable
        } else {
            None
        };
        if verdict == Verdict::NotApplicable {
            c.hidden_by_default = true;
        }
    }
    if let Some(rank) = check.rank {
        c.estimated_rank = Some(rank);
    }
    if let Some(signature) = check.signature {
        c.signature = signature;
    }
    if let Some(method) = check.install_method {
        c.install_method = method;
    }
    if let Some(package) = &check.package {
        c.package = Some(package.clone());
    }
    if let Some(at) = &check.checked_at {
        c.checked_at = Some(at.clone());
    }
    if let Some(text) = &check.reason {
        c.reasons.retain(|r| !is_estimate_text(r));
        c.reasons.insert(
            0,
            Reason {
                kind: ReasonKind::Version,
                text: text.clone(),
            },
        );
    }
}

/// Applies `check` to the stored candidate of `view`'s device for scan `generation` and
/// recomputes the device's update. `view` is the device as the snapshot lists it, so its
/// `status` is the badge before any search. `None` when the stored results belong to
/// another scan, or the candidate is not stored for that device.
pub fn apply_check(
    search: &SearchState,
    generation: u64,
    view: &DeviceView,
    check: &CandidateCheck,
) -> Option<DeviceUpdate> {
    let id = check.candidate.as_ref()?;
    let mut found = false;
    let update = search.update_outcome(generation, &view.device.id, |outcome| {
        let Some(record) = outcome
            .candidates
            .iter_mut()
            .find(|r| &r.candidate.id == id)
        else {
            return;
        };
        found = true;
        apply_to_candidate(record, check);
        outcome.candidates.sort_by(|a, b| {
            group(&a.candidate)
                .cmp(&group(&b.candidate))
                .then_with(|| preference(&a.candidate, &b.candidate))
        });
        let candidates: Vec<DriverCandidate> = outcome
            .candidates
            .iter()
            .map(|r| r.candidate.clone())
            .collect();
        let best = candidates
            .iter()
            .filter(|c| c.can_be_best())
            .min_by(|a, b| preference(a, b));
        let u = &mut outcome.update;
        u.best_candidate = best.map(|c| c.id.clone());
        u.best_candidate_installable = best.is_some_and(DriverCandidate::is_installable);
        u.status = status_after_search(&view.device, view.status, &candidates, u.check);
        if candidates.iter().any(DriverCandidate::counts_as_update) {
            u.no_driver_reason = None;
            outcome.no_driver = None;
        }
    })?;
    found.then_some(update)
}

#[cfg(test)]
mod tests {
    use dm_core::{device::DeviceStatus, rank::DriverRank};

    use super::*;
    use crate::{
        matching::tests::{date, draft, nic_on_realtek},
        testkit::{self, FakeSource},
    };

    #[tokio::test]
    async fn a_confirmed_candidate_becomes_the_best_offer() {
        let device = nic_on_realtek();
        let mut d = draft("pkg-1");
        d.matched_id = Some(device.hardware_ids[0].clone());
        d.date = Some(date(2026, 1, 1));
        let source = FakeSource::new(SourceId::MicrosoftUpdateCatalog).with(&device, vec![d]);
        let world = testkit::searched(vec![device.clone()], vec![source]).await;
        let view = world.view(&device.id);
        let detail = world.detail(&device.id);
        let candidate = detail.candidates[0].clone();
        assert_eq!(candidate.verdict, Verdict::NeedsPackage);
        assert!(candidate.is_checkable());
        assert_eq!(detail.view.best_candidate, None);

        let update = apply_check(
            &world.search,
            world.generation,
            &view,
            &CandidateCheck {
                candidate: Some(candidate.id.clone()),
                verdict: Some(Verdict::BetterRank),
                rank: Some(DriverRank(0x00FF_0000)),
                signature: Some(SignatureKind::Whql),
                reason: Some("Denetlendi: Windows bunu daha iyi sıralıyor.".into()),
                checked_at: Some("2026-12-15T10:00:00Z".into()),
                ..CandidateCheck::default()
            },
        )
        .unwrap();
        assert_eq!(update.status, DeviceStatus::UpdateAvailable);
        assert_eq!(update.best_candidate.as_ref(), Some(&candidate.id));
        assert!(update.best_candidate_installable);
        let after = world.detail(&device.id).candidates[0].clone();
        assert_eq!(after.signature, SignatureKind::Whql);
        assert_eq!(after.checked_at.as_deref(), Some("2026-12-15T10:00:00Z"));
        assert_eq!(after.estimated_rank, Some(DriverRank(0x00FF_0000)));
        assert_eq!(
            after.reasons[0].text,
            "Denetlendi: Windows bunu daha iyi sıralıyor."
        );
        assert!(!after.reasons.iter().any(is_estimate_text));
        assert_eq!(
            world.view_after(&device.id).status,
            DeviceStatus::UpdateAvailable
        );
    }

    #[tokio::test]
    async fn a_rejected_candidate_is_hidden_and_other_scans_are_left_alone() {
        let device = nic_on_realtek();
        let mut d = draft("pkg-1");
        d.matched_id = Some(device.hardware_ids[0].clone());
        let source = FakeSource::new(SourceId::MicrosoftUpdateCatalog).with(&device, vec![d]);
        let world = testkit::searched(vec![device.clone()], vec![source]).await;
        let view = world.view(&device.id);
        let id = world.detail(&device.id).candidates[0].id.clone();
        let check = CandidateCheck {
            candidate: Some(id.clone()),
            verdict: Some(Verdict::NotApplicable),
            not_applicable: Some(NotApplicableReason::NoMatch),
            ..CandidateCheck::default()
        };
        // Another scan's results are not touched.
        assert_eq!(
            apply_check(&world.search, world.generation + 1, &view, &check),
            None
        );
        let update = apply_check(&world.search, world.generation, &view, &check).unwrap();
        assert_eq!(update.best_candidate, None);
        let after = world.detail(&device.id).candidates[0].clone();
        assert!(after.hidden_by_default);
        assert_eq!(after.not_applicable, Some(NotApplicableReason::NoMatch));
        // An unknown candidate changes nothing.
        let unknown = CandidateCheck {
            candidate: Some(CandidateId::from("nope")),
            ..check
        };
        assert_eq!(
            apply_check(&world.search, world.generation, &view, &unknown),
            None
        );
    }

    #[test]
    fn preference_follows_rank_then_date_then_source_order() {
        let base = testkit::candidate("a", SourceId::Intel);
        let better_rank = DriverCandidate {
            id: CandidateId::from("b"),
            estimated_rank: Some(DriverRank(0x00FF_0000)),
            ..base.clone()
        };
        let worse = DriverCandidate {
            estimated_rank: Some(DriverRank(0x00FF_0001)),
            ..base.clone()
        };
        assert_eq!(preference(&better_rank, &worse), Ordering::Less);
        let microsoft = DriverCandidate {
            id: CandidateId::from("c"),
            source: SourceId::WindowsUpdate,
            ..worse.clone()
        };
        assert_eq!(preference(&microsoft, &worse), Ordering::Less);
        let newer = DriverCandidate {
            date: Some(date(2030, 1, 1)),
            ..worse.clone()
        };
        assert_eq!(preference(&newer, &microsoft), Ordering::Less);
    }
}
