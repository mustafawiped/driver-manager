//! The two halves of an INF `DriverVer = mm/dd/yyyy,w.x.y.z` directive.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("invalid driver version `{0}`")]
    Version(String),
    #[error("invalid driver date `{0}`")]
    Date(String),
}

/// Driver version `w.x.y.z`. Each part is 0..=65535; missing trailing parts are 0.
/// The derived `Ord` compares part by part, numerically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct DriverVersion(pub [u16; 4]);

impl FromStr for DriverVersion {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ParseError::Version(s.to_owned());
        let mut parts = [0u16; 4];
        for (i, piece) in s.trim().split('.').enumerate() {
            let slot = parts.get_mut(i).ok_or_else(err)?;
            *slot = piece.trim().parse().map_err(|_| err())?;
        }
        Ok(Self(parts))
    }
}

impl fmt::Display for DriverVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "{a}.{b}.{c}.{d}")
    }
}

impl From<DriverVersion> for String {
    fn from(v: DriverVersion) -> Self {
        v.to_string()
    }
}

impl TryFrom<String> for DriverVersion {
    type Error = ParseError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

/// Calendar date of a driver. Wire format: ISO `YYYY-MM-DD`. The derived `Ord` is chronological.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct DriverDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl DriverDate {
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let valid = (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month);
        valid.then_some(Self { year, month, day })
    }

    /// Parses the INF form `mm/dd/yyyy`.
    pub fn from_inf(s: &str) -> Result<Self, ParseError> {
        let err = || ParseError::Date(s.to_owned());
        let mut it = s.trim().split('/');
        let month = it
            .next()
            .ok_or_else(err)?
            .trim()
            .parse::<u8>()
            .map_err(|_| err())?;
        let day = it
            .next()
            .ok_or_else(err)?
            .trim()
            .parse::<u8>()
            .map_err(|_| err())?;
        let year = it
            .next()
            .ok_or_else(err)?
            .trim()
            .parse::<u16>()
            .map_err(|_| err())?;
        if it.next().is_some() {
            return Err(err());
        }
        Self::new(year, month, day).ok_or_else(err)
    }
}

impl FromStr for DriverDate {
    type Err = ParseError;

    /// Parses the ISO form `YYYY-MM-DD`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ParseError::Date(s.to_owned());
        let mut it = s.trim().split('-');
        let year = it
            .next()
            .ok_or_else(err)?
            .parse::<u16>()
            .map_err(|_| err())?;
        let month = it
            .next()
            .ok_or_else(err)?
            .parse::<u8>()
            .map_err(|_| err())?;
        let day = it
            .next()
            .ok_or_else(err)?
            .parse::<u8>()
            .map_err(|_| err())?;
        if it.next().is_some() {
            return Err(err());
        }
        Self::new(year, month, day).ok_or_else(err)
    }
}

impl fmt::Display for DriverDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl From<DriverDate> for String {
    fn from(d: DriverDate) -> Self {
        d.to_string()
    }
}

impl TryFrom<String> for DriverDate {
    type Error = ParseError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) => {
            29
        }
        2 => 28,
        _ => 0,
    }
}
