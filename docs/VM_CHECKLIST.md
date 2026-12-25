# VM checklist: proving installs and rollbacks

Installing, removing and rolling back drivers are covered by automated tests with fakes. What is
missing is the same on a real Windows. This list comes from
[ARCHITECTURE.md, section 20](ARCHITECTURE.md#20-testing) and the limits recorded in
[PHASE4_5_HANDOVER.md](PHASE4_5_HANDOVER.md).

> [!CAUTION]
> Use a virtual machine you can throw away, and take a snapshot first. Do not run this on a PC you
> rely on.

## Before you start

- Windows 10 or 11 x64 with the newest updates. Note the edition and build (`winver`).
- System Protection turned on for `C:`, except where a test says otherwise.
- Driver Manager from the MSI, with "Check for updates and install them automatically" off, so that
  the version does not change while you test.
- The list of driver packages, to compare later: `pnputil /enum-drivers > before.txt`

## Tests

| # | Do this | It passes when |
| --- | --- | --- |
| 1 | Install the MSI | The app opens, and `%ProgramData%\DriverManager` exists |
| 2 | Run a Quick check and a Detailed check | Both end, and the driver list is unchanged |
| 3 | Dry-run one driver | It reports a result, no UAC prompt appears, and `pnputil /enum-drivers` matches `before.txt` |
| 4 | Start an install and decline UAC | Nothing changed |
| 5 | Start an install, accept UAC, press Cancel in the helper's dialog | Nothing changed |
| 6 | Install one Catalog driver | The device uses the new version and works, a restore point exists, and History has the entry |
| 7 | Roll that install back | The device uses the earlier version again |
| 8 | Roll back an install that replaced a driver built into Windows | The device uses the Windows driver again |
| 9 | Remove a third-party driver, then roll the removal back | The backup existed before the removal, and the driver returns |
| 10 | Reinstall a driver | The version stays the same and the device works |
| 11 | Turn System Protection off and install | The app asks before it goes on without a restore point |
| 12 | Install a second driver within 24 hours of the first | If Windows makes no new restore point, the job stops before any change, unless you agreed to go on without one |
| 13 | Disconnect the network after the download and before the install | The install is refused, because revocation cannot be checked. If it goes on, say so: Windows may have had the answer cached |
| 14 | Restart Windows after test 6 | Windows starts, and the device still works |
| 15 | Uninstall Driver Manager | The app is gone, and the installed drivers still work |

A VM has few devices, so you may not find a driver for every test. Say which ones you skipped.

## Send the result

Open an issue with the "VM test result" form. A failure is as useful as a pass.
