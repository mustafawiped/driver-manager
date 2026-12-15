//! The fixed, extract-only command lines for vendor packages (`InstallMethod::ExtractedInf`,
//! ARCHITECTURE.md 9.3 to 9.5, D5). The arguments are compiled in; nothing from a catalog or
//! descriptor is ever passed to the package. The caller runs the package (after its hash and
//! signature checks) with these arguments into a new, empty directory, then installs the
//! extracted INFs like any other driver package.

use std::path::Path;

use dm_core::ids::SourceId;

/// The arguments that make a vendor package only extract its files into `out_dir`, or
/// `None` for a source whose packages are not extracted this way.
///
/// - Dell Update Packages: `/s /drivers=<dir>` [verified, Dell DUP documentation].
/// - Lenovo (Inno Setup): `/VERYSILENT /DIR=<dir> /EXTRACT=YES`, the form the descriptor's
///   `ExtractCommand` must have before a draft is made (`fragile::lenovo`).
/// - HP SoftPaqs: `-e -s -f<dir>` [unverified: HP documents `-e -f` and `-s`; not yet
///   tried on a SoftPaq].
pub fn extract_args(source: SourceId, out_dir: &Path) -> Option<Vec<String>> {
    let dir = out_dir.display().to_string();
    match source {
        SourceId::Dell => Some(vec!["/s".into(), format!("/drivers={dir}")]),
        SourceId::Lenovo => Some(vec![
            "/VERYSILENT".into(),
            format!("/DIR={dir}"),
            "/EXTRACT=YES".into(),
        ]),
        SourceId::Hp => Some(vec!["-e".into(), "-s".into(), format!("-f{dir}")]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_only_arguments_per_vendor() {
        let dir = Path::new(r"C:\ProgramData\DriverManager\extract\1");
        assert_eq!(
            extract_args(SourceId::Dell, dir).unwrap(),
            vec!["/s", r"/drivers=C:\ProgramData\DriverManager\extract\1"]
        );
        assert_eq!(
            extract_args(SourceId::Lenovo, dir).unwrap()[1],
            r"/DIR=C:\ProgramData\DriverManager\extract\1"
        );
        assert_eq!(extract_args(SourceId::Hp, dir).unwrap().len(), 3);
        assert_eq!(extract_args(SourceId::Nvidia, dir), None);
        assert_eq!(extract_args(SourceId::WindowsUpdate, dir), None);
    }
}
