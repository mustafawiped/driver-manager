# Phase 5 vendor fixtures

Public catalog metadata fetched by hand on 2026-12-15 from the vendors' official hosts,
for parser tests (`dell.rs`, `hp.rs`, `fragile/lenovo.rs`, `fragile/nvidia.rs`). No driver
package or executable was downloaded. Requests carried only a public platform ID, machine
type, product ID or Windows version; no personal data. `.gitattributes` keeps every file
byte-exact (the Lenovo descriptors are pinned by SHA-256).

The CAB files themselves are not kept: the tests pack the XML back into a cabinet in memory
(`test_support::build_cab`), so the signature check runs against a fake verifier.

## dell/

| File | Source | Notes |
| --- | --- | --- |
| CatalogIndexPC_trimmed.xml | `https://downloads.dell.com/catalog/CatalogIndexPC.cab` (456,839 B; Authenticode valid, signer CN=Dell Technologies Inc., OU=DUP Client Creation Service) | Index version 2026.12.11. Kept the `GroupManifest`s for systemIDs 07E8 (Inspiron 24-5488), 0C0B and 0C0C (Latitude 7440) and 0C87 (XPS 13 9340); `InventoryComponent` dropped. UTF-16LE with BOM, as served. |
| XPS_Notebook_0C87_trimmed.xml | `https://downloads.dell.com/FOLDER15320934M/1/XPS_Notebook_0C87.cab` (243,847 B; SHA-256 equals the index's value; same signer) | Manifest version 2026.12.06. Kept components CHYHY (Intel Wi-Fi, `PCIInfo` trimmed to two entries), 7366F (Realtek USB audio, `Generic` IDs), 4R6RN (Intel PPM, no IDs), the first BIOS and W1RMW (application). UTF-16LE with BOM. |

## hp/

| File | Source | Notes |
| --- | --- | --- |
| 8a05_64_11.0.25h2_trimmed.xml | `https://hpia.hpcloud.hp.com/ref/8a05/8a05_64_11.0.25h2.cab` (69,378 B; Authenticode valid, signer CN=HP Inc.) | `DateLastModified` 20261205. Kept `SystemInfo`, up to four `Device`s per kept SoftPaq, `Solutions` sp136712 (software), sp173903 (WLAN driver), sp174853 (audio driver), sp174097 (BIOS), and one superseded entry; `DetailFileInformation` removed. The 24h2 and 23h2 files and the ftp.hp.com fallback path also answered. UTF-8 with BOM. |

## lenovo/

| File | Source | Notes |
| --- | --- | --- |
| 21HM_Win11_trimmed.xml | `https://download.lenovo.com/catalog/21HM_Win11.xml` (44 packages) | Kept five `package` rows: n3xtc02w, nzaa110w, nzawl15w (descriptors below), the BIOS n3xuj35w and nzaoi04w (descriptor not saved; the tests serve it as missing). |
| n3xtc02w_2_.xml, nzaa110w_2_.xml, nzawl15w_2_.xml | `https://download.lenovo.com/pccbbs/mobiles/<name>` | Unmodified (each matches the catalog's SHA-256); they carry Lenovo's enveloped XML signature. |

## nvidia/

| File | Source | Notes |
| --- | --- | --- |
| lookupValueSearch_TypeID3_trimmed.xml | `https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3` | Nine `LookupValue`s kept (RTX 3060, 3060 Ti, 4070 Laptop GPU, 4090 D, Quadro RTX 5000 duplicates, GTX 1080 duplicates); CR separators removed. |
| lookupValueSearch_TypeID4_trimmed.xml | `https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=4` | First eight OS rows (Windows 10 32/64-bit, Windows 11, Windows 7, 8.1, 8); CR separators removed. |
| DriverManualLookup_pfid942_os135.json | `https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&pfid=942&osID=135&dch=1&numberOfResults=1&languageCode=1033` | Served as text/html. `ReleaseNotes` replaced with a short placeholder; everything else as served. |
