# Remove driver and Reinstall driver: plan

Status: built on 2026-12-26 with the four proposals below; the result is ARCHITECTURE.md 12.7.
Firmware is refused for both. Not yet proven with a real driver change: the tests use fakes.

**Goal:** every device's detail gets two buttons, **Remove driver** ("Sürücüyü kaldır") and
**Reinstall driver** ("Sürücüyü yeniden yükle").

Both take the path every change takes today: plan, confirmation, UAC prompt, the helper's own
dialog, restore point, history entry (ARCHITECTURE.md 7.3, 12.1). Nothing runs on one click.

## What already exists

- `DriverInstaller::delete_package(inf, uninstall: true)` calls `DiUninstallDriverW`;
  `export_package` backs a package up; `RollbackMethod::ExportedPackage` installs one package on
  one device with `DiInstallDevice` (`crates/dm-windows/src/install.rs`).
- Rollback method 3 already lists and re-checks every device on a package (12.4).

## Proposed behaviour

**Remove**
- Export the package to `backups\<history-id>` first. If the export fails, stop.
- Then `DiUninstallDriverW`: it removes the *package*, so every device on it moves to its
  next-best driver. The plan lists them (`also_affected`, `AffectsOtherDevices`).
- A driver that ships with Windows cannot be removed: the button is disabled and says why.
- The history entry can be rolled back from the exported package.

**Reinstall**
- Installs the package the device already uses again, from this PC, on this device only.
  No download, and the version stays the same.
- Should also work for drivers that ship with Windows; prove this in the VM first.

## To decide before starting

1. Remove when no other driver matches: refuse (as method 3 does today), or allow it with a
   new "device stops working" risk? Proposed: allow with the risk, but refuse for
   `BootCritical` devices.
2. Keyboard, mouse and network devices: proposed is an extra risk text, since the user can lose
   input or the connection needed to get a driver back.
3. Windows Update may install a removed driver again. Proposed: say so in the confirmation.
4. Managed PCs: proposed is to block both, like `Install`.

## Work

- [x] `dm-core`: `PlanItemKind`, `HistoryAction`, helper orders, any new `RiskFlag`; raise
  `HELPER_PROTOCOL_VERSION` to 3; regenerate the bindings. The contract that
  `delete_package` is only for packages a job added (`platform.rs`) changes here.
- [x] `dm-pipeline`: `PlanSpec`, `Work`, drafts, jobs, and rollback of a `Remove` entry, which
  can cover several devices.
- [x] `dm-helper`: `validate`, `flow`, `dialog`, `history`. The helper derives the INF and the
  affected devices itself and ends `Blocked(PlanChanged)` when they differ from the plan.
- [x] `dm-windows`: reinstall on one device, next to the `ExportedPackage` path.
- [x] `src-tauri`: `plan_remove` and `plan_reinstall` in `commands.rs`, `lib.rs`, `build.rs`,
  permissions and capability.
- [x] `ui`: `PlanSpec` in `lib/plan.ts`, buttons in `DriverSection` (`DeviceDetail.tsx`),
  `ConfirmPlan`, job and history texts, tr and en, preview fixtures. Neither button is gold.
- [x] Docs: ARCHITECTURE.md 7 and 12, CONTRACTS.md, DESIGN.md.
- [x] Tests: helper flow (shared package, in-box, changed set, failed export, cancel), plan and
  history rules, UI plan logic. The real driver changes run only in a VM, never on the user's PC.
