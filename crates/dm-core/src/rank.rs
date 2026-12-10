//! Windows driver rank (`0xSSGGTHHH`) and the PnP selection rule.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    candidate::Verdict,
    version::{DriverDate, DriverVersion},
};

/// A rank as Windows reports it (`SP_DRVINSTALL_PARAMS.Rank`, `DEVPKEY_Device_DriverRank`).
/// The derived `Ord` is numeric: `Less` is the better driver. On the wire a plain number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DriverRank(pub u32);

/// How a device ID matched the INF entry (the `T` nibble).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MatchType {
    /// T=0: a device hardware ID matched the INF hardware ID.
    HardwareToHardware,
    /// T=1: a device hardware ID matched an INF compatible ID.
    HardwareToCompatible,
    /// T=2: a device compatible ID matched the INF hardware ID.
    CompatibleToHardware,
    /// T=3: a device compatible ID matched an INF compatible ID.
    CompatibleToCompatible,
    /// T>3: not defined by the documentation.
    Undefined,
}

impl DriverRank {
    /// `SIGNERSCORE_SIGNED_MASK`: any of these bits set means unsigned or unknown signature.
    pub const SIGNED_MASK: u32 = 0xF000_0000;

    /// `SS`. 0x00 for trusted signers under AllSigningEqual; 0x80 and up for unsigned.
    pub fn signature_score(self) -> u8 {
        (self.0 >> 24) as u8
    }

    /// `GG`, from the INF `FeatureScore` directive; 0xFF when the INF sets none.
    pub fn feature_score(self) -> u8 {
        ((self.0 >> 16) & 0xFF) as u8
    }

    pub fn match_type(self) -> MatchType {
        match (self.0 >> 12) & 0xF {
            0 => MatchType::HardwareToHardware,
            1 => MatchType::HardwareToCompatible,
            2 => MatchType::CompatibleToHardware,
            3 => MatchType::CompatibleToCompatible,
            _ => MatchType::Undefined,
        }
    }

    /// `HHH`. For compatible-to-compatible matches it packs two indexes; use `device_id_index`.
    pub fn id_score(self) -> u16 {
        (self.0 & 0xFFF) as u16
    }

    /// Index into the device's hardware-ID list (T=0, 1) or compatible-ID list (T=2, 3).
    /// 0 is the most specific ID.
    pub fn device_id_index(self) -> u16 {
        match self.match_type() {
            MatchType::CompatibleToCompatible => self.id_score() & 0xFF,
            _ => self.id_score(),
        }
    }

    /// The device's own ID string this rank says matched.
    pub fn matched_id<'a>(
        self,
        hardware_ids: &'a [String],
        compatible_ids: &'a [String],
    ) -> Option<&'a str> {
        let list = match self.match_type() {
            MatchType::HardwareToHardware | MatchType::HardwareToCompatible => hardware_ids,
            MatchType::CompatibleToHardware | MatchType::CompatibleToCompatible => compatible_ids,
            MatchType::Undefined => return None,
        };
        list.get(usize::from(self.device_id_index()))
            .map(String::as_str)
    }

    /// Windows treats the package as signed (`rank & SIGNERSCORE_SIGNED_MASK == 0`).
    pub fn is_signed(self) -> bool {
        self.0 & Self::SIGNED_MASK == 0
    }
}

/// `SP_INF_SIGNER_INFO_V2_W.SignerScore` from `SetupVerifyInfFileW` (setupapi.h `SIGNERSCORE_*`).
/// Unlike the rank's `SS` byte it still separates in-box, WHQL and Authenticode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SignerScore(pub u32);

impl SignerScore {
    pub const LOGO_PREMIUM: Self = Self(0x0D00_0001);
    pub const LOGO_STANDARD: Self = Self(0x0D00_0002);
    pub const INBOX: Self = Self(0x0D00_0003);
    pub const UNCLASSIFIED: Self = Self(0x0D00_0004);
    pub const WHQL: Self = Self(0x0D00_0005);
    pub const AUTHENTICODE: Self = Self(0x0F00_0000);
    pub const UNSIGNED: Self = Self(0x8000_0000);
    pub const W9X_SUSPECT: Self = Self(0xC000_0000);
    pub const UNKNOWN: Self = Self(0xFF00_0000);

    /// Microsoft-signed tiers: logo, in-box, unclassified, WHQL.
    pub fn is_microsoft(self) -> bool {
        (Self::LOGO_PREMIUM.0..=Self::WHQL.0).contains(&self.0)
    }
}

/// The three keys PnP compares, in order, when several drivers match one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionKey {
    pub rank: DriverRank,
    /// `None` counts as 00/00/0000, the oldest possible date.
    pub date: Option<DriverDate>,
    /// `None` counts as 0.0.0.0.
    pub version: Option<DriverVersion>,
}

impl SelectionKey {
    /// `Ordering::Less` when Windows would pick `self` over `other`:
    /// lower rank, then newer date, then higher version.
    pub fn preference(&self, other: &Self) -> Ordering {
        self.rank
            .cmp(&other.rank)
            .then_with(|| other.date.cmp(&self.date))
            .then_with(|| other.version.cmp(&self.version))
    }
}

/// Judges a candidate against the installed driver with the PnP selection rule.
///
/// `installed` is `None` when the device has no driver, or a "driver missing" problem
/// code. Signature policy is separate (`SignatureKind::acceptable_for_inf`); an unsigned
/// candidate already loses here to any signed installed driver, because its rank carries
/// a non-zero signature score.
pub fn verdict(installed: Option<&SelectionKey>, candidate: &SelectionKey) -> Verdict {
    let Some(installed) = installed else {
        return Verdict::FillsMissing;
    };
    match candidate.rank.cmp(&installed.rank) {
        Ordering::Less => Verdict::BetterRank,
        Ordering::Greater => Verdict::LowerRank,
        Ordering::Equal => match candidate.preference(installed) {
            Ordering::Less => Verdict::Newer,
            Ordering::Equal => Verdict::Same,
            Ordering::Greater => Verdict::Older,
        },
    }
}
