# Security

Driver Manager runs a helper as administrator and installs kernel-level software, so security
reports matter here more than most.

## Report a vulnerability

Please do not open a public issue. Use **Report a vulnerability** on this repository's
[Security tab](https://github.com/mustafawiped/driver-manager/security). Say which version you used,
what an attacker needs, what they gain, and how to reproduce it.

One person maintains this project in their own time. There is no bounty, and no promised response
time.

Fixes go into the newest release only. Older versions are not patched.

## What counts

Especially:

- making `dm-helper.exe` do something its own confirmation dialog did not show;
- installing a package that fails the signature, catalog, hash or ranking checks;
- reaching a host outside `crates/dm-sources/allowlist.json` during a search or a download;
- replacing files between the check and the install, or misusing `%ProgramData%\DriverManager`;
- installing an app update that the project's key did not sign.

## Known and accepted

- Builds are not code-signed yet, so Windows cannot show who published them.
- Malware that already runs as your user can control the app like you can. It still meets the UAC
  prompt and the helper's own dialog.
- A driver certified by Microsoft can still be buggy or vulnerable. The app does not check packages
  against a list of known vulnerable drivers.

The threat model is in [docs/ARCHITECTURE.md, section 13](docs/ARCHITECTURE.md#13-security).
