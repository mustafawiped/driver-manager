# component_legacy: drivers for older hardware from chip and peripheral vendors, and Windows inbox class-driver coverage

Researched 2026-12-08 for Driver Manager (Tauri 2 + Rust + React, Windows 10/11 x64).
Scope: devices from roughly before 2016 whose last vendor driver targets Windows 7/8/8.1 or early Windows 10, end-of-life products, and defunct or merged vendors.
This report builds on `docs/research/chip_vendors.md` (2026-12-07), `mscatalog_wua.md`, `ranking.md` and `verify_install.md`. It does not repeat their current-driver findings. Section 1 lists where they are outdated or incomplete for legacy hardware.

Status tags:
- **verified**: confirmed in a primary source I opened (Microsoft Learn or blog, a vendor site, a live response from a vendor or Microsoft service), or by a read-only local check.
- **partially_verified**: the primary page was unreachable and its content was seen only in a search snippet, or only part of the claim is confirmed.
- **unverified**: secondary sources only, or not confirmed.
- **contradicted**: sources disagree; the sources are named.

## Method and access notes

- **Limited web searching.** The shared WebSearch budget (200 per turn across all agents) ran out early. I made 16 searches; 2 more were refused. After that I only fetched official URLs and links found on official pages, about 100 fetches in total. Some vendor claims therefore rest on search snippets and are marked partially_verified. Section H lists what a follow-up with search budget should close.
- **Sites I could not read:**
  - `www.amd.com` timed out on every attempt.
  - These returned HTTP 403: `nvidia.custhelp.com`, `ftdichip.com`, `www.silabs.com`, `support.creative.com`, `www.marvell.com`, `www.usa.canon.com`.
  - The fetcher refuses `web.archive.org`. I did not try to work around any block.
  - Script-rendered pages had no usable text: the `wch.cn` and `wch-ic.com` driver pages, and the Epson and Brother support answers.
- **Microsoft Update Catalog:** read only through `Search.aspx` HTML pages and `ScopedViewInline.aspx` detail pages. I used a small read-only parser, `%USERPROFILE%\AppData\Local\Temp\claude\s\311403232716\scratchpad\research2\cl_scripts\catq.py`.
  - I ran 46 searches: 41 by hardware ID and 5 by printer or scanner model name. I read the first one or two result pages of each.
  - The saved JSON is in `%USERPROFILE%\AppData\Local\Temp\claude\s\311403232716\scratchpad\research2\cl_cat\`.
  - I opened 8 detail pages.
- **Privacy:** only generic, well-known public device IDs were sent to any service (GTX 285 `10DE:05E3`, Intel 7260 `8086:08B1`, and so on). No ID of this computer left the machine.
- **Local evidence** comes from one Windows 11 Pro machine, build 26200. All checks were read-only:
  - a scan of 739 non-OEM INFs in `C:\Windows\INF` with `inbox_scan.py` and `inbox_find.py` in the same scripts folder;
  - `pnputil /enum-drivers`;
  - signature and chain reads of catalogs already in the driver store.
- I downloaded no driver packages, CABs, installers or archives, and installed or ran nothing.

---

## 0. Key conclusions

1. **For pre-2016 hardware, the Microsoft Update Catalog is usually the best official source, and often the only one, that still has a Microsoft-signed (WHQL) package.**
   - **Vendors removed their downloads or never published Windows 10/11 ones:**
     - Intel 7260/3160: drivers "no longer available".
     - Intel removed 7th to 10th Gen graphics drivers older than 31.0.101.2141 in April 2026.
     - AMD says HD 2000 to 4000 drivers for Windows 8.1/10 come only through Windows Update.
   - **The Catalog still has Windows 10-labelled WHQL packages for them:**
     - Intel 7260: 18.33.17.1 (2019).
     - Intel HD 3000: 9.17.10.4459 (2016, AMD64).
     - GeForce 8800 GT: 21.21.13.4201, which is NVIDIA 342.01 (2016, AMD64).
     - ATI HD 4800: 15.300.1025.0 (2015).
2. **Windows 11 itself ships Microsoft-republished drivers for many legacy third-party chips, matched by exact hardware ID.** Examples:
   - network and Wi-Fi: Intel 7260, 82579LM and PRO/1000 parts; Atheros AR9285 and AR8151; Broadcom BCM4313 and NetXtreme 57xx; Marvell Yukon; VIA Rhine; SiS191; Ralink RT3070 and MediaTek MT7601U; Realtek RTL8139, RTL8168 and RTL8188EU;
   - storage: old Intel, AMD, NVIDIA, VIA and SiS RAID/SATA parts.
   - **Class drivers matched by class code or USB class:** xHCI, EHCI, OHCI and UHCI USB controllers; AHCI and IDE; SDHCI; 1394; NVMe; HD Audio; basic display; UVC; UAC1 and UAC2; CDC-ACM, NCM and MBIM; printer; mass storage; Bluetooth; CCID; MTP.
   - In a 41-device test set, 14 devices had an inbox driver by exact ID and 10 by class. The app must report these as working with the Windows driver, not as missing a driver.
3. **Some device classes have no fallback:**
   - network chips not on the inbox lists (Ethernet has no class driver);
   - controllers in RAID mode (class 0104h);
   - PCI sound cards (class 0401h: Creative, C-Media);
   - vendor-class USB-serial bridges (FTDI, Prolific, Silicon Labs, WCH);
   - pre-UVC webcams;
   - full pen-tablet function;
   - GPUs: only the basic display driver is available.
4. **NVIDIA's lookup with `dch=1` returns nothing for Tesla (GeForce 8/9/100/200/300) and Fermi (400/500) GPUs.** That is the setting in ARCHITECTURE 9.7 and chip_vendors.md.
   - `dch=0` returns 342.01/342.00 and 391.35/391.24/391.01.
   - Four of those five `DownloadURL` values are plain `http://`.
   - The Catalog has the same two final branches as WHQL INF packages.
5. **Legacy WHQL catalogs chain to expired Microsoft roots and are often SHA-1-signed.** Locally, a 2016 SHA-1 WHQL catalog that chains to Microsoft Root Certificate Authority (2001, expired 2021-05-10):
   - is reported Valid by `Get-AuthenticodeSignature`, because it is timestamped;
   - builds a clean chain at signing time with online revocation;
   - reports `NotTimeValid` at the current time, with no revocation errors.

   The pinned-root set in ARCHITECTURE 11.2 must therefore include the expired 2001 root, and chains must be judged at the timestamp time.
6. **The 2026 removal of trust for cross-signed kernel drivers affects exactly the vendor-signed Windows 7-era drivers.** D8 already rejects these. The survivable alternatives are a WHQL package from the Catalog, the inbox driver, or an honest "no supported driver" message.
7. **Printers.** Since 2026-01-15 no new third-party printer drivers are published to Windows Update for Windows 11. From 2026-07-01 the ranking prefers the IPP inbox class driver; the roll-out is confirmed only by secondary reports. Old printers without IPP keep only existing Windows Update or Catalog drivers, or the maker's package.
8. **Vendor legacy archives are hard to automate.** All are HTML-only with no documented API. Many are behind licence, CAPTCHA or bot gates, form wizards or login portals, and several link with `http://`. The only machine-readable legacy sources are the Catalog (undocumented HTML) and NVIDIA's JSON lookup (undocumented).
9. **Comparison with other tools (Part D).** Windows Update alone offers only what publishers targeted at the running OS. Intel DSA says it may not offer updates for discontinued products and excludes chipset and discontinued Wi-Fi drivers. Combining an inbox check, a full Catalog search, the SetupAPI oracle and an end-of-life (EOL) table gives the app wider legacy coverage than any single official tool, using only Microsoft-signed packages.
   - In the 41-ID test set, 37 devices had a Microsoft-signed path: a Windows 10+ Catalog package, an inbox or class driver, or the basic display driver.
   - Only 4 had no supported Windows 10/11 path at all: Audigy, CMI8738, the pre-UVC QuickCam and Intuos3.

---

## 1. Corrections and additions to `docs/research/chip_vendors.md` (2026-12-07)

| chip_vendors.md (or ARCHITECTURE) says | Legacy finding, 2026-12-08 | Effect |
| --- | --- | --- |
| NVIDIA lookup uses `dch=1` (also ARCHITECTURE 9.7); deviceID 1180 (Kepler) returns 475.14 | `dch=1` returns `DriverDownloadIDNotFound` for Tesla `05E3` and Fermi `1080`. `dch=0` returns 342.01 and 342.00 (Tesla) and 391.35, 391.24 and 391.01 (Fermi). The pre-Tesla `0290` (GeForce 7900 GTX) is not found even with `dch=0`. | A `dch=1`-only adapter covers Kepler and newer only. Add a `dch=0` retry, or prefer the Catalog. |
| NVIDIA URL pattern `...-desktop-win10-win11-64bit-international-dch-whql.exe` over HTTPS | Legacy file names are `...-desktop-win10-64bit-international.exe` and `...-international-whql.exe`. The `DownloadURL` is `http://` for 342.00 and for all three 391.x drivers; 342.01 is `https://`. | The HTTPS-only rule needs a rewrite-or-reject step. The file-name pattern cannot be assumed. |
| Intel: link out to the official download page | **April 2026:** Intel removed Arc drivers older than 32.0.101.6987 and 7th-10th Gen graphics drivers older than 31.0.101.2141.<br>**Since 2022-07-27:** 6th-10th Gen graphics are on a legacy model (security and critical fixes only, quarterly).<br>**Wi-Fi:** 7260, 3160 and 7265 Rev C are EOL with no drivers.<br>**Ethernet:** PRO/100 and e1q were dropped from the packages. PRO/1000 PT has the inbox driver only on Windows 10.<br>**DSA:** excludes chipset drivers, GMA 500 and discontinued Wi-Fi. | A link-out for a legacy Intel device may lead nowhere. Check the Catalog and inbox drivers first, and know the EOL state. |
| Realtek: generic audio driver is legacy (R2.83, 2024) | Also listed on realtek.com:<br>**LAN:** Win7 7.154 (2024-04-09), Win8/8.1 8.100 (2024-04-08), Vista 106.35 (2021-09-08), XP 5.836 (2021-07-27).<br>**Card reader:** Win10/11 only for PCIe; a USB driver exists only for Win98/2K.<br>**WLAN:** per-chip packages dated 2018 (Win7/8.1/10). | Link-out only. The Catalog is often newer than realtek.com: RTL8188EU 1030.52.1216.2025 (2026-01-08); RTS5227 10.0.26100.21381 (2025-03-19). |
| All four vendors publish to Windows Update and the Catalog (shown for current drivers) | True for legacy devices too. But the legacy entries stopped in 2015-2019, often carry only Windows 7/8/8.1 labels, and are sometimes submitted by another company: Sapphire for an AMD driver, AMD packages listing Intel HD 3000 IDs, Dawicontrol for Marvell 9123, Allied Telesis for RTL8139. | The Catalog adapter needs an OS-label parser, an AMD64 filter and a check that the submitter differs from the chip vendor (XC-15). |
| Pin the WHCP EKU plus "the Microsoft root" | Legacy WHQL catalogs chain to Microsoft Root Certificate Authority (2001, expired 2021-05-10) through Microsoft Windows Hardware Compatibility PCA (expired 2020-06-05), and are SHA-1-signed. | The root pin set must include expired roots, and the chain must be evaluated at the timestamp time (XC-12). |
| AMD: link-out; the Catalog has current 32.0.x drivers | **From search snippets:**<br>• HD 2000-4000 on Windows 8.1/10 only through Windows Update.<br>• Last Windows 7 driver 21.5.2 (2021-06-21); last 32-bit driver 18.9.3.<br>• 22.6.1 for legacy GCN cards.<br>**Microsoft KB4057291:** Windows Update mistakenly gave HD 2000-4000 cards driver 22.19.128.0. | AMD's site offers nothing to automate for legacy cards. Use Windows Update or the Catalog, and rely on the oracle and risk flags to avoid wrong offers. |

---

## Part A. Cross-cutting findings (Microsoft platform)

### XC-1 Windows Update offers drivers forward; only Windows 8.1 drivers can be expanded to Windows 10 [verified]
- Microsoft Learn, "How to limit or expand a driver's distribution based on Windows version" (updated 2026-05-23):
  - Drivers are always "offered forward": a driver published to one OS release is offered to all later releases.
  - Publishers only need to publish to the lowest OS release.
  - An OS ceiling can stop this, but access to the ceiling feature is limited to selected partners with a business justification.
- **Expansion.** Only Windows 8.1 drivers can be expanded upward to Windows 10. This creates an "Extended" PnP grid entry for Windows 10 1507/1511 (TH1). Windows 10 drivers can be expanded downward. INFs that use a `[BuildNumber]` decoration in their TargetOSVersion cannot be expanded. Expansion does not change the certification level.
- **Hardware Dev Center post** (2026-04-15; v5.0 updated 2026-05-22):
  - For packages submitted from the end of May 2026, HardwareDriverMetadata gains a per-hardware-ID `CeilingOsCode`.
  - Shipping labels whose floor is above that ceiling fail validation.
  - Existing submissions are not backfilled.
- **Implications:**
  - An old driver published once to Windows 10 TH1 (2015) can still be offered to Windows 11 today if its hardware IDs match and nothing outranks it.
  - A package published only for Windows 7 is never offered to Windows 10/11.
  - For legacy devices the Windows Update Agent search (D2) comes first. Catalog entries whose labels name only Windows 7/8/8.1 are "built for an older Windows" (DI-2).
- Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/limit-driver-distribution ; https://techcommunity.microsoft.com/t5/hardware-dev-center/upcoming-changes-to-driver-metadata-and-publishing-validations/ba-p/4511758

### XC-2 Windows 7 driver publishing ended in 2021; SHA-1 is no longer a publishing option [verified]
- Windows Hardware Certification blog (2021-06-17):
  - Microsoft stopped publishing drivers to Windows Update for Windows 7 SP1, Server 2008 and Server 2008 R2.
  - SHA-1 certificates had expired and were no longer a publishing option.
  - WHCP submissions for those OSes stayed open through January 2023, mainly for ESU customers.
  - The post does not say whether existing SHA-1 content stays in the Catalog.
- Microsoft Lifecycle, "SHA-1 signed content to be retired" (2020-08-10, updated 2021-04-28):
  - SHA-1-signed Windows content was removed from the **Download Center** on 2020-08-03.
  - The Microsoft SHA-1 root expired on 2021-05-09.
  - The page does not mention the Update Catalog.
- Observed 2026-12-08: the Catalog still lists and describes legacy driver entries from 2002-2016 (XC-3, XC-14). Old content was not purged from the Catalog.
- Sources: https://techcommunity.microsoft.com/t5/windows-hardware-certification/changes-to-driver-publication-for-windows-7-sp1-windows-server/ba-p/2459992 ; https://learn.microsoft.com/en-us/lifecycle/announcements/sha-1-signed-content-retired

### XC-3 The Catalog still holds legacy drivers that vendors no longer host [verified, live 2026-12-08]
| Device (public ID) | Catalog result (first page) | Vendor site today |
| --- | --- | --- |
| NVIDIA GTX 285 `PCI\VEN_10DE&DEV_05E3` | 90 results; "NVIDIA GeForce GTX 285", Windows 10 and later drivers, last updated 2016-11-13; a Windows 7 WDDM 1.1 entry (2015) | NVIDIA lookup returns 342.01 (2016-12-14) only with `dch=0` (B-2) |
| NVIDIA GTX 580 `PCI\VEN_10DE&DEV_1080` | 256 results; display driver 23.21.13.9135 (= 391.35) for Windows 10, 2018-03-22 | 391.35 (2018-03-27), `dch=0` only, `http://` URL |
| ATI HD 4800 `PCI\VEN_1002&DEV_9442` | 252 results; page 1 is entirely "Windows 10 and later drivers" (2015-08-18 to 2015-11-16); detail page: 15.300.1025.0, X86 (XC-14) | AMD: no Windows 10 driver; only through Windows Update (B-3) |
| Intel Wireless 7260 `PCI\VEN_8086&DEV_08B1` | 744 results; "Intel - net - 18.33.17.1" for Windows 10 1803/1809/1903+ and Windows 8.1, 2019-04-28 | Intel: EOL, drivers no longer available (B-1) |
| Realtek RTL8188EU `USB\VID_0BDA&PID_8179` | 144 results; 1030.52.1216.2025 for Windows 11 24H2+ and Windows 10 Vibranium+, 2026-01-08 | realtek.com: per-chip WLAN pages dated 2017-2018 (B-4) |
| Realtek RTS5227 `PCI\VEN_10EC&DEV_5227` | 809 results; "MTD - 10.0.26100.21381" (Windows 10 Vibranium+, Windows 11 22H2/24H2+), 2025-03-19 | realtek.com: one generic PCIe card-reader package for Win10/11 (B-4) |

- The Version column says "n/a" on most legacy rows; the version is in the title or on the detail page.
- One package appears many times, once per OS label and per architecture. Results are not sorted by date.
- A version-string search (`8.970.100.9001`) returned 0 results, so versions are not reliably searchable.
- Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_10DE%26DEV_05E3 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_10DE%26DEV_1080 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_1002%26DEV_9442 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_8086%26DEV_08B1 ; https://www.catalog.update.microsoft.com/Search.aspx?q=USB%5CVID_0BDA%26PID_8179 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_10EC%26DEV_5227 ; https://www.catalog.update.microsoft.com/Search.aspx?q=8.970.100.9001

### XC-4 Legacy WHQL catalogs chain to Microsoft roots that have expired; Windows keeps those roots [verified; local behaviour in XC-12]
- **Required roots.** Microsoft Learn, "Required trusted root certificates" (updated 2026-02-18), lists these roots as necessary and trusted on Windows 10 and later:
  - Microsoft Root Authority (expires 2020-12-31);
  - Microsoft Root Certificate Authority (expires 2021-05-09);
  - Microsoft Root Certificate Authority 2010 (expires 2035-06-23);
  - Microsoft Root Certificate Authority 2011 (expires 2036-03-22);
  - timestamp roots.
- **Expired roots still validate.** The page says an expired root must still be present to validate content signed before it expired. As long as it is not revoked, it can validate anything signed before its expiry.
- `ranking.md` Q6b already records the roots that Secure Boot kernel signatures must chain to.
- Source: https://learn.microsoft.com/en-us/troubleshoot/windows-server/certificates-and-public-key-infrastructure-pki/trusted-root-certificates-are-required

### XC-5 The 2026 removal of trust for cross-signed kernel drivers [verified]
- **Windows IT Pro Blog** (published 2026-03-26; v3.0 updated 2026-10-22; no newer revision on 2026-12-08):
  - **Scope:** kernel drivers signed through the deprecated cross-signed root program lose default trust.
  - **Still trusted:** WHCP-certified drivers, and a limited set of widely used cross-signed drivers on an allow list.
  - **Evaluation:** an evaluation mode starts with the April 2026 update on Windows 11 24H2, 25H2 and 26H1 and on Windows Server 2025.
  - **Enforcement:** begins after 250 hours, raised from 100 hours with the 2026-06-09 release, plus 3 restarts (2 on Server). All future Windows 11 and Windows Server versions will enforce it.
  - **Not covered:** the post does not mention attestation signing, older WHQL signatures or inbox drivers, and it does not publish the allow list.
- **Microsoft Support, "The Windows driver policy"** (undated; refers to a July 2026 update):
  - **Blocking:** drivers that are neither WHCP-signed nor on the allow list are blocked on systems where the policy is on.
  - **Events:** audit event 3076 and block event 3077, in the Code Integrity/Operational log.
  - **Policy GUIDs:** audit `{784C4414-79F4-4C32-A6A5-F0FB42A51D0D}`, enforce `{8F9CB695-5D48-48D6-A329-7202B44607E3}`.
  - **Status check:** `citool -lp -json`, elevated.
  - **Advice to users:** check optional driver updates in Windows Update, then the manufacturer, then ask the vendor for a WHCP-signed version.
  - **No bypass per driver:** the only option is turning the whole feature off, which Microsoft says reduces security.
- **Legacy impact:** vendor-signed Windows 7-era drivers for discontinued devices are exactly what this removes. A Microsoft-signed WHQL package from the Catalog, even an old one, is the alternative that survives the policy.
- Sources: https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818 ; https://support.microsoft.com/en-us/windows/the-windows-driver-policy-ecd2a78c-750c-415d-93f2-e37302ce0443

### XC-6 Kernel-mode signing baseline [verified]
- From Windows 10 version 1607, new kernel-mode drivers must be signed by Microsoft through the Hardware Dev Center (HLK-certified or attestation).
- PnP treats a driver package as signed only if its catalog file is signed (ms.date 2017-04-20).
- `ranking.md` Q6b covers the exception for pre-2015 cross-signed certificates; XC-5 removes it on 24H2 and later.
- Source: https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-requirements--windows-vista-and-later-

### XC-7 Inbox USB class drivers [verified]
Microsoft Learn, "USB device class drivers included in Windows" (updated 2025-08-15): if a device declares a supported USB-IF class, Windows loads the class driver and needs no other driver. A class driver may not support every feature of the class specification.

| USB class | Inbox driver and INF | Notes for legacy devices |
| --- | --- | --- |
| Audio 01h | usbaudio.sys (wdma_usb.inf); usbaudio2.sys for UAC2 (usbaudio2.inf) | Class-compliant USB headsets and dongles, such as C-Media CM108/CM119-class designs, work without a vendor driver. UAC2 has shipped since Windows 10 1703 (XC-7b). |
| CDC 02h ACM | usbser.sys (usbser.inf) | Loads automatically on Windows 10+ for `USB\Class_02&SubClass_02` (XC-8) |
| CDC 02h NCM / MBIM | UsbNcm.sys / wmbclass.sys | NCM on Windows 11 and Server 2022 |
| HID 03h | hidclass.sys + hidusb.sys (input.inf) | Keyboards, mice and many game controllers |
| Image 06h | usbscan.sys (sti.inf); MTP via wpdmtp.inf | USB transport only; a WIA scanner still needs its maker's WIA driver unless it supports eSCL |
| Printer 07h | usbprint.sys (usbprint.inf) | USB transport only; the print driver is separate (XC-9) |
| Mass storage 08h | usbstor.sys; uaspstor.sys | USB card readers that are mass-storage devices need nothing else |
| Smart card 0Bh | WUDFUsbccidDriver | CCID readers |
| Video 0Eh | usbvideo.sys (usbvideo.inf) | UVC webcams need no driver; pre-UVC webcams have none |
| Wireless E0h/01/01 | bthusb.sys (bth.inf) | Generic USB Bluetooth radios |
| Vendor-specific FFh | none | USB-serial bridges, most USB Wi-Fi and USB Ethernet chips need a vendor or Windows Update driver |

- XC-7b, Microsoft Learn "USB Audio 2.0 Drivers" (ms.date 2025-10-27): a USB Audio 2.0 driver has shipped with Windows since Windows 10 1703. If a partner driver exists on the system or on Windows Update, that driver is installed and overrides the class driver.
- XC-7c, Microsoft Learn "USB Video Class driver overview" (updated 2025-03-25): UVC 1.0 and 1.1 are supported on Windows 7 and Windows 8. UVC 1.5 (H.264) is supported only from Windows 8.
- XC-7d, Microsoft Learn "USB host-side drivers in Windows" (updated 2025-07-18): `Usbxhci.sys` is the USB 3.0 host controller driver. The usbport-based stack serves EHCI, OHCI and UHCI controllers.
- Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes ; https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/usb-2-0-audio-drivers ; https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/usb-video-class-driver-overview ; https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/usb-3-0-driver-stack-architecture

### XC-8 usbser.sys covers only true CDC-ACM devices [verified]
- Microsoft Learn, "USB serial driver (Usbser.sys)" (ms.date 2025-06-11): Windows loads usbser.sys by compatible ID `USB\Class_02&SubClass_02` with no custom INF. A device with class 02 and any other subclass does not get it automatically.
- **Implication:** Arduino-style CDC boards and modems need no driver on Windows 10/11. FTDI, Prolific PL2303, Silicon Labs CP210x and WCH CH340/CH341 bridges declare the vendor class FFh, so they need a vendor or Windows Update driver (B-18 to B-21).
- Source: https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/usb-driver-installation-based-on-compatible-ids

### XC-9 Printers: IPP class driver and the end of servicing for third-party printer drivers [verified plan; the July 2026 roll-out is partially_verified]
- Microsoft Learn, "End of servicing plan for third-party printer drivers on Windows" (ms.date 2025-05-09, updated 2025-07-18). Windows has had inbox support for Mopria-compliant printers over network and USB, through the Microsoft IPP Class Driver, since Windows 10 21H2.
- **Timeline:**
  - September 2023: plan announced.
  - **2026-01-15:** no new printer drivers are published to Windows Update for Windows 11+ and Server 2025+. Updates to existing drivers are approved case by case.
  - **2026-07-01:** printer driver ranking is changed to always prefer the IPP inbox class driver.
  - **2027-07-01:** third-party printer driver updates are no longer allowed, except security fixes. Existing drivers stay installable from Windows Update or the maker's package.
- **Exceptions (from the FAQ):** packages with a Windows 10 or lower ceiling, printers that cannot be Mopria-certified, and native ARM64 drivers can still be signed. The plan applies to Windows 11+ and Server 2025+ only.
- **Multifunction devices:** scanning uses WS-Scan or eSCL. Over USB this works only in IPP-over-USB mode, with eSCL for scanning.
- Whether the 2026-07-01 ranking change shipped as described is confirmed only by secondary reports.
- Sources: https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows ; https://windowsforum.com/news/windows-11-now-prefers-ipp-printer-drivers-what-july-2026-means-for-legacy-printers.446445/ (secondary)

### XC-10 Scanners: inbox WIA transport; Mopria and eSCL scanning [partially_verified]
- usbscan.sys is the USB transport for WIA (XC-7). A non-eSCL USB scanner still needs its maker's WIA driver.
- Mopria Alliance, "Scan with Windows" (undated): Windows 10/11 with a June 2022 update install Mopria-certified scanners without an external driver when Windows Update has none. The page shows a KB number that appears malformed. Only network discovery is described.
- Sources: https://mopria.org/scan-with-windows ; https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows

### XC-11 Windows protected print mode [partially_verified]
- Search snippets of Microsoft Learn describe the mode:
  - it supports only Mopria-certified printers;
  - it stops third-party printer drivers from loading;
  - it removes printers that were installed with third-party drivers.
- The en-us page redirected to a support article that returned 404 on 2026-12-08.
- **Implication:** with protected print mode on, never offer a third-party printer driver.
- Sources (snippets only): https://learn.microsoft.com/el-gr/windows/modern-print/windows-protected-print-mode/more-information-on-windows-protected-print-mode-for-enterprises-and-developers ; https://learn.microsoft.com/en-us/windows-hardware/drivers/print/windows-protected-print-mode-for-enterprises-and-developers

### XC-12 Local behaviour of legacy catalog signatures and revocation [verified locally, one machine]
- **Driver store** (`pnputil /enum-drivers`, read-only): 387 third-party packages.
  - 376 are signed by "Microsoft Windows Hardware Compatibility Publisher".
  - The rest are vendor-signed: Intel Corporation x4, Arduino LLC/srl/SA x5, Adafruit x1, plus Microsoft Windows x1.
- **A 2016 SHA-1 WHQL catalog** (Microsoft's Send To OneNote printer package, `prnSendToOneNote.cat`, DriverVer 11/29/2016):
  - `Get-AuthenticodeSignature` reports Status=Valid.
  - Signer: Microsoft Windows Hardware Compatibility Publisher, NotAfter 2018-07-25, sha1RSA, timestamped by Microsoft Time-Stamp Service.
  - Chain: Microsoft Windows Hardware Compatibility PCA (NotAfter 2020-06-05), then Microsoft Root Certificate Authority (NotAfter 2021-05-10).
  - Built at signing time (VerificationTime = NotBefore + 30 days, online revocation, root excluded): every element OK. The CRL at `http://www.microsoft.com/pki/CRL/products/...` is still served.
  - Built at the current time: every element `NotTimeValid`, with no revocation flags.
- **A 2022 WHQL catalog** (Intel chipset INF): chains through Microsoft Windows Third Party Component CA 2012 to Microsoft Root Certificate Authority 2010; clean.
- **A 2015 vendor-signed SHA-1 catalog** (Arduino LLC):
  - Chain: GlobalSign CodeSigning CA - G2 (NotAfter 2026-04-13, now expired), then GlobalSign Root CA.
  - `Get-AuthenticodeSignature`: Valid (timestamped).
  - Chain at signing time with online revocation: the leaf reports `RevocationStatusUnknown, OfflineRevocation`. The CRL is `http://crl.globalsign.com/gs/gscodesigng2.crl`.
- **Caveats:**
  - I used .NET `X509Chain`, which uses the Windows chain engine, not the exact `CertGetCertificateChain` flags of ARCHITECTURE 11.2.
  - That `Get-AuthenticodeSignature` maps to `WinVerifyTrust` with `WINTRUST_ACTION_GENERIC_VERIFY_V2` is assumed here, not checked in documentation.
  - That Windows 11 still installs SHA-1 WHQL packages today is not proven: the Send To OneNote package may have been installed earlier and migrated.
- **Implications:**
  - Include the 2001 root, and probably Microsoft Root Authority, in the pin set.
  - Evaluate chains at the timestamp time.
  - With the fail-closed revocation rule, legacy vendor-signed EXEs and catalogs whose CA no longer answers will be rejected. That is acceptable for INF packages, because D8 rejects vendor-only signatures anyway. It also blocks legacy `VendorInstaller` EXEs, so the app must explain why.

### XC-13 Windows 11 (build 26200) inbox drivers for legacy devices [verified locally]
There are two kinds:
- class drivers, matched by class code or compatible ID;
- Microsoft-republished third-party device drivers, listed by exact hardware ID. Most have the Provider token `%MSFT%` and keep the vendor's old DriverVer.

**Example legacy IDs and their inbox INF** (`inbox_find.py`):

| Hardware ID | Device | Inbox INF (Provider, DriverVer) |
| --- | --- | --- |
| `PCI\VEN_8086&DEV_08B1` | Intel Wireless 7260 | netwbw02.inf (%MSFT%, 09/18/2013, 17.15.0.5) |
| `PCI\VEN_8086&DEV_1502` | Intel 82579LM | net1ic64.inf (%MSFT%, 08/03/2015, 12.19.1.32) |
| `PCI\VEN_10EC&DEV_8139` | Realtek RTL8139 | netrtl64.inf (%Msft%, 05/30/2008, 6.111.530.2008) |
| `PCI\VEN_10EC&DEV_8168` | Realtek RTL8168 | rt640x64.inf (03/31/2015, 9.001.0412.2015); rtcx21x64.inf (08/10/2017, 1.0.0.14) |
| `USB\VID_0BDA&PID_8179` | Realtek RTL8188EU | netrtwlanu.inf (07/11/2011, 1030.38.0712.2019) |
| `PCI\VEN_14E4&DEV_4727` | Broadcom BCM4313 | netbc64.inf (05/19/2011, 6.30.223.256) |
| `PCI\VEN_14E4&DEV_1681` | Broadcom NetXtreme 57xx | b57nd60a.inf (06/07/2007, 214.0.0.0) |
| `PCI\VEN_168C&DEV_002B` | Atheros AR9285 | netathrx.inf (06/21/2006, 3.0.2.202) |
| `PCI\VEN_1969&DEV_1083` | Atheros AR8151 | netl1c63x64.inf (08/23/2010, 2.1.0.16) |
| `PCI\VEN_11AB&DEV_4364` | Marvell Yukon 88E8056 | netmyk64.inf (09/24/2012, 12.10.16.0) |
| `PCI\VEN_1106&DEV_3106` | VIA Rhine III | netvf63a.inf (08/15/2012, 1.8.0.0) |
| `PCI\VEN_1039&DEV_0191` | SiS191 | netg664.inf (02/26/2009, 2.0.1039.1680) |
| `PCI\VEN_197B&DEV_2381` | JMicron JMB38x SD | sdbus.inf (by exact ID) |
| `USB\VID_148F&PID_3070`, `PID_7601` | Ralink RT3070, MediaTek MT7601U | netr28ux.inf (08/14/2007, 5.01.22.0000) |
| `PCI\VEN_10EC&DEV_5227`, `PCI\VEN_197B&DEV_2363`, `PCI\VEN_1B4B&DEV_9123`, `USB\VID_067B&PID_2303`, `USB\VID_046D&PID_08D7`, GPU IDs (`10DE:0611`, `8086:0126`, `1002:9442`) | card reader, JMB36x, Marvell 9123, PL2303, QuickCam STX, GPUs | no inbox INF by ID |

**Inbox INFs by vendor ID** (`inbox_scan.py vendors`, 739 INFs):

| Vendor | Count | Examples |
| --- | --- | --- |
| Intel | 39 | net1ic64, net1yx64, netwbw02, iastorv (`%INTEL%`, 2010), iastorav, machine.inf (626 IDs) |
| NVIDIA | 6 | nForce Ethernet netnvm64/netnvma, nvraid (`%NVIDIA%`), mshdc; no GPU |
| AMD/ATI | 6 | amdsata (`%AMD%`), amdsbs (`%ATI%`), usbport, displayoverride (3 old IDs); no GPU driver |
| Realtek PCI | 9 | |
| Realtek USB | 6 | |
| Broadcom | 10 | |
| Atheros | 3 + 5 | 3 under PCI `168C`; 5 Attansic/Killer under PCI `1969` |
| Marvell | 3 + 1 | 3 under PCI `11AB`; mvumis (`%Marvell%`) under PCI `1B4B` |
| VIA | 9 | incl. vsmraid/vstxraid (`%VIA%`) |
| SiS | 8 | incl. sisraid2/4 (`%SiS%`) |
| JMicron | 2 | |
| NEC | 6 | USB, 1394, PCMCIA |
| MediaTek / Ralink | 1 + 1 + 3 | netr28x under PCI `14C3` and `1814`; 3 under USB `148F` |
| Ricoh | 3 | |
| TI | 3 | |
| Logitech | 1 | input.inf, 29 HID IDs |
| Prolific | 1 | transfercable.inf, PL25A1 transfer cables only |
| Conexant, Realtek (HD Audio codecs) | 1 each | hdaudss.inf, subsystem-specific IDs |
| ASMedia (1B21), Renesas (1912), Creative (1102), C-Media (13F6), FTDI (0403), Silicon Labs (10C4), WCH (1A86), Wacom (056A), IDT HD Audio | 0 | |

**Class fallbacks** (`inbox_scan.py classes`, `inbox_find.py`):

| Class | Inbox INF |
| --- | --- |
| xHCI `PCI\CC_0C0330` | usbxhci.inf |
| EHCI, OHCI, UHCI `CC_0C0320/0310/0300` | usbport.inf |
| IDE `CC_0101` | mshdc.inf |
| AHCI `CC_0106`/`CC_010601` | mshdc.inf |
| SDHCI `CC_0805` | sdbus.inf |
| 1394 `CC_0C0010` | 1394.inf |
| NVMe `CC_010802` | stornvme.inf |
| HD Audio controller `CC_0403` | hdaudbus.inf |
| HD Audio codec `HDAUDIO\FUNC_01` | hdaudio.inf |
| Display `CC_0300/0301` | display.inf |
| UVC | usbvideo.inf |
| UAC1, UAC2 | wdma_usb.inf, usbaudio2.inf |
| CDC | usbser.inf, usbncm.inf, netwmbclass.inf |
| Printer class | usbprint.inf |
| MTP | wpdmtp.inf |
| Mass storage | usbstor.inf, uaspstor.inf |
| Bluetooth | bth.inf |
| CCID | usbcciddriver.inf, wudfusbcciddriver.inf |
| **No class driver:** RAID `CC_0104`, Ethernet `CC_0200`, other network `CC_0280`, PCI multimedia audio `CC_0401` | none |

### XC-14 Catalog coverage of legacy devices [verified, live 2026-12-08]
I ran 41 hardware-ID searches; the table summarises the first one or two pages of each. "Win10+ entry" means a row labelled Windows 10 or later.

| Device | ID | Results | Newest Win10+ entry seen | Older-OS-only? | Inbox on Win11 |
| --- | --- | --- | --- | --- | --- |
| GeForce 8800 GT | 10DE:0611 | 102 | 2016-11-13 (detail: 21.21.13.4201, AMD64) | no | Basic Display |
| GTX 285 / GTX 580 | 10DE:05E3 / 1080 | 90 / 256 | 2016 / 2018 (23.21.13.9135) | no | Basic Display |
| Intel HD 3000 | 8086:0126 | 121 | 2016-05-18 (detail: 9.17.10.4459, X86 and two AMD64 entries) | no | Basic Display |
| ATI HD 4800 / HD 5770 / R9 280X | 1002:9442 / 68B8 / 6798 | 252 / 124 / 184 | 2015-11-16 (detail: 15.300.1025.0, X86) / 2015-11-03 / 2020-08-20 (27.20.1034.6) | no | Basic Display |
| Intel 7260 / 82579LM | 8086:08B1 / 1502 | 744 / 218 | 2019-04-28 (18.33.17.1) / 2016-07-24 | no | yes (ID) |
| RTL8188EU / RTS5227 | 0BDA:8179 / 10EC:5227 | 144 / 809 | 2026-01-08 / 2025-03-19 | no | yes / no |
| RTL8139 | 10EC:8139 | 1000 (cap) | none on pages read (Win7/8.1 entries to 2013) | yes, on pages read | yes (ID) |
| BCM4313 / NetXtreme 57xx | 14E4:4727 / 1681 | 9 / 82 | 2016-04-14 (7.35.295.6) / none (Server 2008 labels, 2017) | no / yes | yes / yes |
| AR9285 / AR8151 | 168C:002B / 1969:1083 | 826 / 18 | 2017-09-19 (10.0.3.456) / 2017-09-17 (2.1.0.27) | no | yes |
| Yukon 88E8056 | 11AB:4364 | 1000 (cap) | none on pages read (to 2012) | yes | yes |
| Marvell 88SE9123 | 1B4B:9123 | 142 | 2026-08-04, but all rows seen are Dawicontrol packages | no | AHCI class |
| Rhine III / VL805 | 1106:3106 / 3483 | 1000 (cap) / 0 | none on pages read (Win7 to 2011) / none | yes / none | yes / xHCI class |
| SiS191 | 1039:0191 | 425 | none (Vista/7, 2008-2009) | yes | yes |
| JMB36x / JMB38x SD | 197B:2363 / 2381 | 8 / 22 | one 2012 entry with a Win10 Creators Update label / none (to 2012) | no / yes | AHCI class / yes (ID) |
| ASM1042 | 1B21:1042 | 42 | 2019-12-05 (1.16.47.2) | no | xHCI class |
| NEC uPD720200 / Renesas uPD720201 | 1033:0194 / 1912:0014 | 0 / 0 | none | none | xHCI class |
| Audigy / X-Fi | 1102:0004 / 000B | 63 / 70 | none (Vista-8.1, 2006 driver) / 2019-04-25 (6.0.240.26) | yes / no | none |
| CMI8738 | 13F6:0111 | 1000 (cap) | none on pages read (2000/XP) | yes | none |
| Conexant CX20585 / IDT 92HD / Realtek ALC662 | HDAUDIO 14F1:5069 / 111D:76E0 / 10EC:0662 | 94 / 16 / 1000 (cap) | 2012 / 2015 ("Tempo") / 2026-08-10 (6.0.10029.1) | no | generic HD Audio |
| RT3070 / MT7601U | 148F:3070 / 7601 | 11 / 7 | none: MediaTek 5.1.38.0 (2021) labelled "Windows 8.1 Drivers" only | yes | yes (ID) |
| PL2303 / FT232R / CP210x / CH340 | 067B:2303 / 0403:6001 / 10C4:EA60 / 1A86:7523 | 339 / 119 / 31 / 23 | 2024-06-16 (3.9.6.0) / 2024-10-27 (2.12.36.20) / 2025-12-09 (11.5.0.417) / 2025-07-18 (2.1.2025.7) | no | none |
| Wacom Intuos3 | 056A:00B0 | 0 | none | none | HID only (unverified) |
| QuickCam STX (pre-UVC) / C270 | 046D:08D7 / 0825 | 42 / 89 | none (XP-8.1, 2007-2009) / 2025-07-21 (2.3.7.10) | yes / no | none / UVC |

**Totals for the 41 IDs:**
- 26 have a Windows 10+ entry on the pages read.
- 11 show only older-OS labels on the pages read. This is a lower bound, because four of those searches hit the 1000-result cap and results are not sorted by date.
- 4 have no results.
- 14 have an inbox driver by exact ID, 10 have a class fallback, and 7 are GPUs that get only the basic display driver.
- Only 4 devices have neither a Windows 10+ Catalog package nor any inbox or class driver: Audigy, CMI8738, QuickCam STX and Intuos3.

**Detail pages opened:**

| Update ID | Title | Labels | Architecture | Version | Date | Hardware IDs or notes |
| --- | --- | --- | --- | --- | --- | --- |
| `c7091b0c-...` / `35da9f56-...` / `d011cb93-...` | Intel HD Graphics 3000 | Windows 10 and later | X86 / AMD64 / AMD64 | 9.17.10.4459 | 2016-05-19 | 4 IDs |
| `752dcdea-...` | GeForce 8800 GT | | AMD64 | 21.21.13.4201 | 2016-11-14 | IDs 0602 and 0611 |
| `b54bf9ae-...` | ATI HD 4800 | | X86 | 15.300.1025.0 | 2015-11-17 | Company Sapphire Technology Limited, provider AMD; 5 IDs |
| `a06818d1-...` | MediaTek 5.1.38.0 | "Windows 8.1 Drivers" | AMD64 | 5.1.38.0 | 2021-07-20 | RT2870-family IDs |
| `ce1c4154-...` | Ralink 3.0.7.0 | Windows 7 | AMD64 | 3.0.7.0 | 2009-09-15 | one ID |

- Sources: `https://www.catalog.update.microsoft.com/Search.aspx?q=<ID>` for each ID above; `https://www.catalog.update.microsoft.com/ScopedViewInline.aspx?updateid=` with c7091b0c-cc7c-4c86-bfb3-0d8278bb1a07, 35da9f56-3f31-4b6e-9cd7-7b89c3cfacdc, d011cb93-6861-426f-b773-540f84fbbfc0, 752dcdea-807a-46a3-bfe2-731c763da2d9, b54bf9ae-63ff-4ae5-b021-7a1003d97740, a06818d1-63a7-4bb3-bdae-3d6b5592b04b, ce1c4154-727f-45c0-920e-41c8f0a07222

### XC-15 Catalog metadata pitfalls for legacy entries [verified]
- **The submitting company often differs from the chip vendor:**
  - Sapphire is the Company on an AMD HD 4800 driver.
  - 2012 Windows 8 entries titled "Advanced Micro Devices, Inc. - Graphics Adapter WDDM1.2 - Intel(R) HD Graphics 3000" are AMD switchable-graphics packages that list Intel IDs.
  - Every 88SE9123 row seen is a Dawicontrol SCSIAdapter package.
  - RTL8139 results include Allied Telesis packages.
- **Some labels are not OS names:**
  - "Windows Next Graphics Driver Dynamic update" and "Surface Hub 2S drivers" (seen on 82579LM rows).
  - "Windows 10 S Version 1709 and Later Servicing Drivers for testing".
  - "Upgrade & Servicing Drivers" versus "Servicing Drivers".
  - "Windows 10, Vibranium and later"; "Windows - Client, version 21H2 and later".
- **Version and date fields are unreliable:**
  - The Version column is "n/a" on most legacy rows.
  - Some titles embed a date and a version, for example "Canon - Image - 6/22/2006 12:00:00 AM - 10.0.17119.1", labelled Windows 10 1803+.
  - The same version appears several times with different sizes (HD 3000: 59.2 MB X86; 99.6 MB and 49.8 MB AMD64).
  - Architecture is shown only on the detail page.
- **Implications:**
  - Identify packages by hardware ID and INF content, never by title or Company.
  - Require AMD64.
  - Parse labels into an OS floor.
  - Let the SetupAPI oracle decide.

### XC-16 Driver dates are not a usable age signal [verified locally]
- **Inbox INFs on build 26200:**
  - Many carry DriverVer 06/21/2006 with 10.0.26100.x versions (usbport, mshdc, display).
  - INFs serviced recently carry 2026 dates: usbxhci.inf and usbaudio2.inf 11/08/2026; hdaudio.inf and hdaudbus.inf 10/25/2026.
  - hdaudss.inf carries 08/24/2001.
- **Intel chipset INF packages** in the store (WHQL-signed, 2021-2022 catalogs) carry DriverVer 07/18/1968 (10.1.36.7, 10.1.49.9).
- **Microsoft-republished inbox INFs keep the vendor's old dates** (netr28ux.inf 08/14/2007). netwbw02.inf has a trailing comment on its DriverVer line.
- **Implications:**
  - Never call a device "outdated" from the age of its DriverVer.
  - "Legacy" status comes from the EOL table (DI-7) and Catalog or vendor evidence.
  - The INF parser must tolerate comments on the DriverVer line.

---

## Part B. Vendor findings

The five questions are answered for each vendor: (1) the official legacy archive and its policy, (2) Windows Update and Catalog publishing, (3) signing and the effect of 2026, (4) machine-readable endpoints, (5) the inbox class-driver fallback.

### B-1 Intel [verified; the 2019 removal is unverified]
1. **Archive.** The Download Center (`intel.com`, HTTPS) is not a legacy archive. Items are being removed:
   - **Graphics, April 2026** (KB 000102734, last reviewed 2026-04-13): Arc drivers older than 32.0.101.6987 and 7th-10th Gen drivers older than 31.0.101.2141 were removed. No alternative source is named.
   - **Graphics legacy model** (KB 000091662, last reviewed 2026-09-30): from 2022-07-27, 6th-10th Gen graphics, with related Atom, Pentium and Celeron parts, get critical and security fixes only, on a quarterly cadence. 6th Gen has been EOL since 2022-12-30.
   - **Wireless** (KB 000046918, 2026-08-10):
     - 7265 Rev C, 3160 and 7260 are EOL with no drivers.
     - Adapters were removed from the main package at 22.220.0 (8260/8265), 23.50.0 (7265 Rev D, 3168, 3165) and 24.30.1 (AX200); separate pages remain for them.
     - No new Windows 7/8.1 wireless drivers after 21.40.5.
   - **Wireless** (KB 000030330, 2023-01-04): 7260/3160 drivers are no longer available from 2022-12-31; manufacturing ended in October 2016.
   - **Ethernet** (EDC 705831, 2026-10-16):
     - PRO/100 support removed in 24.4.
     - e1q last included in 27.5.
     - Release 25.0 is the last for Windows 7; 27.9 is the last for Windows 8.1.
     - 32-bit Windows 10 e1d removed in 25.2.
   - **Ethernet** (KB 000091061, 2023-07-14): the PRO/1000 PT has only the inbox driver on Windows 10, and no updates are planned.
   - **Utilities** (KB 000094462, 2025-05-28): a table of removal and end-of-support dates for processor utilities.
   - **The November 2019 removal** of old drivers and BIOS files is reported by press only (ghacks, betanews, theregister) [unverified].
2. **Catalog.** Yes. Legacy entries stopped in 2015-2019 (XC-14).
   - **Intel DSA** (KB 000032252, 2024-07-15) does not support chipset drivers, GMA 500, NUC laptop drivers or discontinued wireless adapters.
   - KB 000056718 (2025-02-06) says DSA detects discontinued products but may not offer updates for them.
3. **Signing.** Catalog packages are WHQL. A 2016-era Intel catalog was not tested specifically; the 2016 pattern in XC-12 is expected. The Intel chipset INFs in the local store are WHQL-signed with DriverVer 1968. Four Intel-signed (vendor-only) packages are in the store; their type was not examined.
4. **Machine-readable.** None documented (chip_vendors.md).
5. **Inbox.** Strong: 39 INFs, for example net1ic64 (82579LM), net1yx64, netwbw02 (7260 family), iastorv (ICH RAID), and machine.inf with 626 chipset IDs. GPUs fall back to basic display.
- Sources: https://www.intel.com/content/www/us/en/support/articles/000102734/graphics.html ; https://www.intel.com/content/www/us/en/support/articles/000091662/graphics.html ; https://www.intel.com/content/www/us/en/support/articles/000046918/wireless.html ; https://www.intel.com/content/www/us/en/support/articles/000030330/wireless.html ; https://edc.intel.com/content/www/us/en/design/products/ethernet/adapters-and-devices-user-guide/discontinued-support ; https://www.intel.com/content/www/us/en/support/articles/000091061/ethernet-products/legacy-ethernet-products.html ; https://www.intel.com/content/www/us/en/support/articles/000094462/processors/processor-utilities-and-programs.html ; https://www.intel.com/content/www/us/en/support/articles/000032252/software/software-applications.html ; https://www.intel.com/content/www/us/en/support/articles/000056718/software/software-applications.html

### B-2 NVIDIA [verified for lookups and the Catalog; support-plan dates partially_verified]
1. **Archive.** I could not open a browsable Windows legacy archive (custhelp returned 403). The JSON lookup still serves the legacy branches (`osID=57`, `languageCode=1033`):

| GPU (deviceID) | `dch=1` | `dch=0` |
| --- | --- | --- |
| GTX 285, Tesla (`05E3`) | not found | 342.01 (2016-12-14, IsWHQL 1, https URL, notes say security updates for Tesla GPUs); 342.00 (2016-10-27, `http://` URL) |
| GTX 580, Fermi (`1080`) | not found | 391.35 (2018-03-27), 391.24, 391.01; all `http://...-whql.exe` |
| GeForce 7900 GTX, pre-Tesla (`0290`) | not tried | not found |
| GTX 680, Kepler (`1180`) | 475.14 (2024-07-09), 475.06; "GeForce Security Update Driver"; desktop Kepler security updates through September 2024 | |
| GTX 1080, Pascal (`1B80`) | 582.78 (2026-09-30), 582.66 (2026-06-16); security drivers for Maxwell, Volta and Pascal, which no longer get Game Ready drivers | |

   - NVIDIA's UNIX legacy page maps driver branches to GPU families: 580 Maxwell/Pascal/Volta, 470 Kepler, 390 Fermi, 340 GeForce 8-300, 304 GeForce 6/7. Branches 173.14, 96.43 and 71.86 are discontinued. The page covers UNIX only, but the family map is useful.
   - Support plan (custhelp a_id 5676): Game Ready drivers for Maxwell, Pascal and Volta ended in October 2025, followed by quarterly security updates through October 2028. This comes from press and snippets only [partially_verified].
2. **Catalog.** Yes: GeForce 8800 GT 21.21.13.4201 (= 342.01, AMD64, Windows 10); GTX 580 23.21.13.9135 (= 391.35).
3. **Signing.** The Catalog packages are WHQL. The signatures of legacy EXEs were not checked; no files were downloaded.
4. **Machine-readable.** The undocumented JSON lookup (fragile).
5. **Inbox.** No GPU driver; only nForce Ethernet, RAID and IDE drivers. GPUs get the basic display driver (display.inf, `PCI\CC_0300/0301`).
- Sources: https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&deviceID=05E3&osID=57&dch=0&numberOfResults=2&languageCode=1033 (also `dch=1`; `deviceID` 1080, 0290, 1180, 1B80) ; https://www.nvidia.com/en-us/drivers/unix/legacy-gpu/ ; Catalog sources in XC-14

### B-3 AMD [partially_verified; KB4057291 and the Catalog verified]
1. **Archive.** amd.com timed out. From search snippets of amd.com:
   - HD 2000, 3000 and 4000 drivers for Windows 8.1/10 are available only through Windows Update; the release notes name 8.970.100.9001.
   - GPU-615: HD 4000 and older lack WDDM 1.2, so there are no Windows 10 drivers.
   - GPU-633: no further updates for legacy products.
   - The last Windows 7 driver is 21.5.2 (2021-06-21); the last 32-bit driver is 18.9.3 (from 2018-10-01).
   - 22.6.1 is the legacy driver for some GCN cards.
   - The 990FX chipset's latest driver is 18.10.0830 (2018-09-04).
2. **Catalog.** Yes.
   - HD 4800: 15.300.1025.0 (X86; Company Sapphire, provider AMD).
   - HD 5770: Windows 10 entries to 2015.
   - R9 280X: 27.20.1034.6 (2020).
   - Which package Windows Update actually offers an HD 4000-series card on Windows 10 is not established: 8.970.100.9001 cannot be searched.
   - **KB4057291:** HD 2000, 3000 and 4000 cards mistakenly received 22.19.128.0, and Microsoft shipped a fix through Windows Update and the Catalog. Windows Update has mis-targeted legacy GPU drivers before.
3. **Signing.** Catalog packages are WHQL. The AMD EXE signer is unverified (chip_vendors.md).
4. **Machine-readable.** None usable.
5. **Inbox.** SB7xx/8xx SATA and RAID (amdsata, amdsbs), OHCI and machine.inf. GPUs get the basic display driver.
- Sources: https://support.microsoft.com/en-us/help/4057291 ; snippets of https://www.amd.com/en/resources/support-articles/faqs/GPU-615.html , https://www.amd.com/en/resources/support-articles/faqs/GPU-633.html , https://www.amd.com/en/resources/support-articles/release-notes/RN-RAD-WIN-Legacy.html (all timed out when fetched)

### B-4 Realtek [verified]
1. **Archive.** realtek.com download lists (HTTPS; terms and CAPTCHA gate per chip_vendors.md):
   - **LAN** (cate 584):
     - Win7/2008 R2: 7.154 (2024-04-09).
     - Win8/8.1/2012: 8.100 (2024-04-08).
     - Vista: 106.35 (2021-09-08).
     - XP: 5.836 (2021-07-27).
     - Win10/11: 10.80.50, and NetAdapterCx 11.031.50 (2026-10-05).
   - **Card reader** (cate 590):
     - PCIe for Win10 and Win11 only: V10.0.26100.21378 (2025-01-15).
     - USB CCID: V6.1.7600.42.
     - USB card reader: Win98/2K only.
   - **WLAN** (e.g. RTL8188EE, cate 673): packages listed for Win7/8.1/10, dated 2018-08-22.
   - **HD Audio** (cate 593): R2.83 for Vista to Win10 (2024); R2.74 for 2000/XP; no Windows 11 package.
2. **Catalog.** Yes, often newer than realtek.com (XC-14): RTL8188EU 2026, RTS5227 2025, ALC662 UAD 6.0.10029.1 (2026-08-10).
3. **Signing.** Catalog packages are WHQL; site packages are vendor installers.
4. **Machine-readable.** None (HTML lists).
5. **Inbox.** Strong for network chips: net8192se64, netrtl64, netrtwlane*, rt640x64, rtcx21x64, rtvdevx64, netrtwlanu, rtucx21x64, rtux64w10, rtwlanu_oldic, net8187bv64. Codecs fall back to generic HD Audio. No inbox driver for the RTS5227 card reader.
- Sources: https://www.realtek.com/Download/List?cate_id=584 ; https://www.realtek.com/Download/List?cate_id=590&menu_id=405 ; https://www.realtek.com/Download/List?cate_id=673 ; https://www.realtek.com/Download/List?cate_id=593&menu_id=298 ; https://www.realtek.com/Download/Index?cate_id=203&menu_id=297

### B-5 Broadcom [partially_verified]
1. **Archive.** Download search (HTTPS):
   - a status filter of Current (9720) or Archive (1891);
   - document types "End of Life" (60) and "Obsolescence Notice" (151);
   - older versions through a Versions filter;
   - no statement about consumer Wi-Fi or Bluetooth drivers, and no API.
2. **Catalog.** BCM4313: 7.35.295.6 for Windows 10 (2016). NetXtreme rows are labelled Server 2008.
3. **Signing.** WHQL in the Catalog.
4. **Machine-readable.** None.
5. **Inbox.** Strong: b57nd60a (657 IDs), netbc63a, netbc64, netk57a, net44amd, netevbda and others.
- Source: https://www.broadcom.com/support/download-search

### B-6 Qualcomm Atheros [partially_verified]
1. **Archive.** qualcomm.com/support links only to login portals (Software Center, Createpoint, ChipCode). It has no statement about PC drivers for end users.
2. **Catalog.** AR9285: 10.0.3.456 (2017). AR8151: 2.1.0.27 (2017, Windows 10 1803+).
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** Strong: athw8x, netathrx (511 IDs), netathr10x, netl1c63x64 (1087 IDs), netl1e64, netl160a, netl260a, e2xw10x64. bth.inf lists 4 Atheros Bluetooth IDs.
- Source: https://www.qualcomm.com/support

### B-7 MediaTek / Ralink [verified for the Catalog and inbox; archive unverified]
1. **Archive.** mediatek.com was not checked.
2. **Catalog.**
   - RT3070: MediaTek 5.1.38.0 (AMD64, 2021-07-20), labelled "Windows 8.1 Drivers" only. It covers the RT2870 family. There is also Ralink 3.0.7.0 for Windows 7 (2009).
   - MT7601U: Windows 8/8.1 entries only.
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** netr28ux.inf (2007) covers RT3070 and MT7601U; also netr7364 and netr28x (PCI). A 2021 WHQL driver built for Windows 8.1 is therefore newer than the inbox one. Whether it works better on Windows 11 is unknown.

### B-8 Marvell [partially_verified]
1. **Archive.** marvell.com returned 403.
2. **Catalog.** Yukon entries stop in 2012 (Windows 8/8.1). Every 88SE9123 row seen is a Dawicontrol package (2021-2026).
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** netmyk64 (848 IDs), ykinx64 and mvumis (`%Marvell%`). The 9123 in AHCI mode falls back to generic AHCI.

### B-9 VIA [verified]
1. **Archive.** viatech.com drivers page:
   - Its EOL section says no drivers are provided for new operating systems, and existing ones will not be updated.
   - The silicon driver portal is linked as `http://download.viatech.com/en/support/driversSelect.jsp`. Over HTTPS it served a 4-step form wizard (OS type, OS, driver type, product).
2. **Catalog.** Rhine III entries are Windows 7, up to 2011. The VL805 search returned 0 results.
3. **Signing.** WHQL.
4. **Machine-readable.** None; the portal is a form.
5. **Inbox.** netvf63a (486 IDs), netvg63a, vsmraid and vstxraid (`%VIA%`), plus UHCI, 1394 and SD. xHCI controllers use the class driver.
- Sources: https://www.viatech.com/en/support/drivers/ ; https://download.viatech.com/en/support/driversSelect.jsp

### B-10 SiS [verified]
1. **Archive.** sis.com now presents a maker of human-machine interface (HMI) ICs (touch, pen, MEMS microphones). There is no driver or download section.
2. **Catalog.** SiS191 entries are Vista/7 only (2008-2009).
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** netg664, sisraid2/4 (`%SiS%`); IDE and OHCI use class drivers.
- Source: https://www.sis.com/

### B-11 JMicron [verified]
1. **Archive.** jmicron.com/download lists only documents for current products. There are no JMB36x/JMB38x drivers.
2. **Catalog.** Entries go up to 2012.
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** netjme (Ethernet), and sdbus for 197B:2381. AHCI and IDE use class drivers; there is nothing for RAID mode.
- Sources: https://www.jmicron.com/ ; https://www.jmicron.com/download

### B-12 ASMedia [verified]
1. **Archive.** The homepage has no driver or support links.
2. **Catalog.** ASM1042: 1.16.x for Windows 10 (2015-2019).
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** No driver by ID. xHCI and AHCI use class drivers.
- Source: https://www.asmedia.com.tw/

### B-13 Renesas / NEC USB 3.0 [partially_verified]
1. **Archive.** The uPD720201 product page shows "Active" and Product Longevity 2034. It makes no statement about Windows drivers.
2. **Catalog.** 0 results by hardware ID for `1033:0194` and `1912:0014`. Other query forms were not tried.
3. **Signing.** Not applicable.
4. **Machine-readable.** None.
5. **Inbox.** usbxhci by class code.
- Source: https://www.renesas.com/en/products/upd720201

### B-14 Creative [partially_verified]
1. **Archive.** The support site returned 403.
2. **Catalog.** X-Fi: 6.0.240.26 for Windows 10 1709+ (2019). Audigy: labels go up to Windows 8.1, on a 2006 driver.
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** None. PCI audio (class 0401h) has no class driver.

### B-15 Conexant / Synaptics [partially_verified]
1. **Archive.** synaptics.com has no Conexant audio or touchpad downloads. Its support portals are for Astra and DisplayLink.
2. **Catalog.** CX20585: Windows 7 to 8.1 (2010-2012), plus two Windows 10-labelled entries.
3. **Signing.** WHQL.
4. **Machine-readable.** None.
5. **Inbox.** Generic HD Audio; hdaudss.inf lists one Conexant subsystem.
- Source: https://www.synaptics.com/

### B-16 IDT / Tempo [verified for the Catalog only]
- **Catalog.** "Tempo - Audio Device - IDT High Definition Audio CODEC", labelled Windows 10 and later (2015).
- **Archive.** Not checked.
- **Inbox.** Generic HD Audio.

### B-17 C-Media [verified]
1. **Archive.** The download center has a single driver, CMI8738-LX for the Windows 7 RC (8.17.40), plus USB audio chip datasheets. FAQ Q37 attributes a behaviour to the Windows inbox driver ("UAA").
2. **Catalog.** CMI8738: the pages read show Windows 2000/XP entries (2002-2005), many branded by OEMs such as Matrox.
3. **Signing.** WHQL (XP era).
4. **Machine-readable.** None.
5. **Inbox.** USB audio chips that are class-compliant use usbaudio or usbaudio2. PCI cards have none.
- Sources: https://www.cmedia.com.tw/support/download_center ; https://www.cmedia.com.tw/support/faq

### B-18 Prolific [verified; HXA/XA status unverified]
1. **Archive.** The product page (HTTPS) offers `PL23XX-M_LogoDriver_Setup_4500.zip` (uploaded 2025-09, not downloaded). It notes that PL2303TA, HXD, RA, EA and SA are already EOL. The old ShowProduct URL returns 404.
2. **Catalog.** PL2303: 3.8.39.0 to 3.9.6.0 (2021-2024), Windows 10/11.
3. **Signing.** Catalog WHQL. The site ZIP was not checked.
4. **Machine-readable.** None.
5. **Inbox.** None for PL2303 (vendor class). transfercable.inf covers PL25A1 transfer cables only.
- Source: https://www.prolific.com.tw/en/products/smart-i-o-solution-en/usb-1-1-to-uart-serial-printer/

### B-19 FTDI, B-20 Silicon Labs, B-21 WCH [partially_verified]
- **Archives.** ftdichip.com and silabs.com returned 403. The wch.cn driver pages are script-rendered.
- **Catalog.** All three have current WHQL Ports drivers: FTDI 2.12.36.20 (2024); Silicon Labs 11.5.0.417 (2025, Windows 11 25H2 labels); WCH 2.1.2025.7 (2025).
- **Inbox.** None (XC-8). For these, Windows Update or the Catalog is the right source.

### B-22 Wacom [verified]
1. **Archive.** The driver page lists only 6.4.15 (Windows 10/11 x64, Windows 11 ARM64). Its "Older Versions" links point nowhere.
   - The 6.4.15 release notes (released 2026-10-06) list current product lines.
   - MobileStudio Pro 13/16, the Cintiq Pro Engine and Cintiq Pro 13/16 are excluded and should use 6.4.14-1.
   - Intuos 3/4/5, Bamboo and Graphire are not mentioned.
2. **Catalog.** Intuos3 (`056A:00B0`): 0 results.
3. **Signing.** Not applicable.
4. **Machine-readable.** None.
5. **Inbox.** HID basic input only; pen behaviour is unverified.
- Sources: https://www.wacom.com/en-us/support/product-support/drivers ; https://cdn.wacom.com/u/productsupport/drivers/win/professional/releasenotes/Windows_6.4.15.html

### B-23 Logitech [verified for the Catalog]
- **Catalog.** The pre-UVC QuickCam Communicate STX has XP to 8.1 entries (2007-2009). The C270 has 2.3.7.10 (2025).
- **Inbox.** UVC (usbvideo) and HID (input.inf, 29 Logitech IDs).
- **Archive.** Not checked.

### B-24 to B-27 Printers and scanners: HP, Canon, Epson, Brother [Catalog verified; vendor sites partially_verified]
**Catalog:**

| Model | Results | Newest entry or labels |
| --- | --- | --- |
| HP LaserJet 1020 | 199 | from 2006 up to Hewlett-Packard USB 56.3.5426.2416 (2024-01-15, Windows 11 22H2+ labels) |
| Brother HL-2040 | 128 | Windows 7/8/8.1 labels (2009) |
| Canon CanoScan LiDE 110 | 10 | up to Windows 10 1803 labels |
| Canon LBP2900 | 0 | model-name search |
| Epson Stylus Photo R220 | 0 | model-name search |

- Model-name searches are weaker than searches by USB ID; IDs were not tried.
- **Vendor sites:**
  - Brother states that most models support Windows 11; its per-type statements are script-rendered.
  - Epson's Windows 11 FAQ answers are script-rendered.
  - Canon returned 403.
  - HP was not checked.
- **Fallback.** IPP class driver only if the device supports IPP or Mopria (XC-9). For USB, usbprint is only the transport.
- Sources: https://support.brother.com/g/s/os/win/index.html ; https://epson.com/s/SPT_WIN11-NS ; Catalog searches by model name

### B-28 Webcams in general [verified class behaviour]
UVC devices work with usbvideo (UVC 1.0/1.1 from Windows 7; 1.5 from Windows 8). Pre-UVC webcams have only XP to 8.1 vendor drivers.

---

## Part C. Inbox class-driver fallback matrix for old device classes (Windows 11 build 26200)

| Device class | Inbox fallback | Gap |
| --- | --- | --- |
| USB 3 host (Renesas/NEC, ASMedia, VIA, Etron) | usbxhci by `CC_0C0330` | None for function. Vendor drivers matter only for firmware quirks. |
| USB 1.1/2.0 host | usbport by class (UHCI, OHCI, EHCI) | none |
| SATA in AHCI or IDE mode | mshdc (`CC_0106`, `CC_0101`) | RAID mode (`CC_0104`) needs a vendor driver; some old RAID drivers ship inbox by ID |
| SD/MMC host | sdbus (`CC_0805`) | Non-SDHCI readers such as Realtek RTS5227 need a vendor or Catalog driver |
| 1394 | 1394.inf (`CC_0C0010`) | none |
| NVMe | stornvme | n/a for pre-2016 |
| HD Audio | hdaudbus + generic hdaudio | No vendor jack-retasking or effects |
| PCI sound cards (Creative, C-Media) | none | No sound without the vendor or Catalog driver |
| Ethernet and Wi-Fi | only Microsoft-republished drivers by exact ID (XC-13) | Others need the Catalog or the vendor |
| GPU | basic display (display.inf) | No acceleration, a single resolution set, no multi-monitor (KB4057291 symptom) |
| Webcam | UVC (usbvideo) | Pre-UVC webcams: none |
| USB audio | UAC1, and UAC2 since Windows 10 1703 | Vendor drivers override UAC2 |
| USB serial | CDC-ACM only (usbser) | Vendor-class bridges: none |
| Printers | IPP class driver for Mopria and IPP printers; usbprint transport | Host-based or non-IPP printers need an existing Windows Update, Catalog or maker driver |
| Scanners | eSCL and WS-Scan for Mopria scanners; usbscan transport | Non-eSCL USB scanners need the maker's WIA driver |
| Keyboards, mice, HID | hidclass + input.inf, keyboard.inf, msmouse.inf | none (D17) |
| Pen tablets | HID basic | Full features need the vendor driver; old models are dropped by Wacom |

---

## Part D. Comparison with other tools (legacy coverage)

| Tool | Where its drivers come from | Documented legacy coverage | Weakness for old hardware | How Driver Manager can do better |
| --- | --- | --- | --- | --- |
| Windows Update (Settings, Optional updates) | Packages publishers submitted to Windows Update | Offered forward from the lowest OS published. Windows 8.1 packages reach Windows 10 only if expanded; Windows 7-only packages never do (XC-1). | It shows only what publishers targeted at this OS and shows no Catalog-only packages. It has mis-targeted before (KB4057291: 22.19.128.0 on HD 2000-4000). | Also search the Catalog by every hardware ID, judge with the SetupAPI oracle, flag packages built for older Windows, and show the inbox status. |
| Intel Driver & Support Assistant | Intel Download Center | Excludes chipset drivers, GMA 500, NUC laptop drivers and discontinued wireless adapters. It detects discontinued products but may not offer updates. | Intel removed many legacy downloads (April 2026), so DSA cannot offer them. | The Catalog and inbox drivers cover these devices (7260: inbox 17.15.0.5 and Catalog 18.33.17.1; HD 3000: Catalog 9.17.10.4459). |
| NVIDIA lookup service (used by open-source checkers) | NVIDIA CDN | `dch=1` covers Kepler and newer only; `dch=0` reaches R340 and R390. Some URLs are `http://`. | Our current design uses `dch=1` only, so it misses Tesla and Fermi. | Retry with `dch=0`, enforce HTTPS, and prefer the Catalog's WHQL INF for R340 and R390. |
| AMD Adrenalin / auto-detect | amd.com | Unverified (site unreachable); snippets say HD 2000-4000 drivers come only through Windows Update. | | The Catalog for legacy Radeon cards, plus the KB4057291 lesson: rank checks and risk flags. |
| Third-party "driver updater" apps | Usually their own mirrors | Not assessed here; no sources were opened in this component | Mirrors are excluded by the app's rules | Not a goal: Driver Manager uses only official sources and verified signatures. |

What "better performance" means here, and how to measure it in Phase 3/5:
- **Coverage:** for a fixed test set of legacy IDs (the 41 in XC-14), count the devices with a verified, Microsoft-signed path (a Catalog Windows 10+ package, an inbox driver or a class driver). That count is 37 of 41 today. Compare with Windows Update alone (WUA results on the same hardware; not measured here).
- **Precision:** count wrong offers. A package built for older Windows offered as an "update" counts as wrong unless the user opts in.
- **Cost:** network calls per device. The inbox check is local; Catalog pages are cached.

---

## Part E. Summary table

| vendor | legacy archive | WHQL in Catalog? | signing | machine-readable | class-driver fallback | evidence status |
| --- | --- | --- | --- | --- | --- | --- |
| Intel | Download Center (HTTPS) is not an archive. Apr 2026: 7th-10th Gen graphics < 31.0.101.2141 and Arc < 32.0.101.6987 removed. 7260/3160/7265C EOL, no drivers. PRO/1000 PT inbox only. | Yes; legacy entries stop 2015-2019 (HD 3000 9.17.10.4459 Win10 AMD64; 7260 18.33.17.1) | WHQL; legacy SHA-1 chains to the expired 2001 root; local chipset INFs WHQL with DriverVer 1968 | None documented; DSA skips chipset, GMA 500 and discontinued Wi-Fi | Strong: 39 inbox INFs (net1ic64, net1yx64, netwbw02, iastorv, machine.inf); GPU basic display | verified (2019 removal unverified) |
| NVIDIA | No Windows legacy archive verified. JSON lookup returns R340 342.01 and R390 391.35 only with `dch=0`, several `http://` URLs. R470/R580 security drivers with `dch=1`. | Yes: 8800 GT 21.21.13.4201 (= 342.01) AMD64; GTX 580 23.21.13.9135 (= 391.35) | WHQL in the Catalog; EXEs NVIDIA Authenticode (legacy ones not checked) | Undocumented JSON (fragile) | None; basic display only | verified (support-plan dates partially_verified) |
| AMD | amd.com unreachable. Snippets: HD 2000-4000 only through Windows Update; Win7 final 21.5.2; 22.6.1 legacy. | Yes: HD 4800 15.300.1025.0 (X86, Company Sapphire); HD 5770 2015; R9 280X 27.20.1034.6 (2020) | WHQL; KB4057291 mis-targeting | None usable | SB7xx/8xx SATA/RAID inbox; GPU basic display | partially_verified |
| Realtek | realtek.com lists (HTTPS, gated): LAN Win7 7.154 and Win8.1 8.100 (2024), Vista, XP. WLAN 2018. Audio R2.83 (Vista-10). Card reader Win10/11 only. | Yes, often newer than the site (RTL8188EU 2026; RTS5227 2025; ALC662 2026) | WHQL in the Catalog; site packages are vendor installers | None (HTML) | Strong for network (11+ inbox INFs); generic HD Audio; none for the card reader | verified |
| Broadcom | Download search (HTTPS) with Current/Archive filter and EOL notices; no consumer statement | Yes: BCM4313 7.35.295.6 Win10 (2016); NetXtreme labelled Server 2008 | WHQL | None (HTML search) | Strong: b57nd60a, netbc63a/64, netk57a, netevbda | partially_verified |
| Qualcomm Atheros | Login portals only | Yes: AR9285 10.0.3.456; AR8151 2.1.0.27 (2017) | WHQL | None | Strong: athw8x, netathrx, netathr10x, netl1c63x64, e2xw10x64 | partially_verified |
| MediaTek / Ralink | Not checked | Yes but labelled 8.1 only: 5.1.38.0 AMD64 (2021); MT7601U 8/8.1 only | WHQL | None | Inbox netr28ux (2007), netr7364, netr28x | verified (Catalog, inbox); archive unverified |
| Marvell | marvell.com 403 | Yukon to 2012 (Win8/8.1); 9123 rows are Dawicontrol packages | WHQL | None | netmyk64, ykinx64, mvumis; AHCI class | partially_verified |
| VIA | EOL page: no new drivers, no updates. Portal is a form wizard, linked via `http://` (HTTPS works). | Rhine III Win7 (2011); VL805 none | WHQL | None (form) | netvf63a, netvg63a, vsmraid; xHCI/UHCI/1394/SD classes | verified |
| SiS | None (now an HMI IC company) | SiS191 Vista/7 only (2008-2009) | WHQL | None | netg664, sisraid2/4; IDE/OHCI classes | verified |
| JMicron | Current product documents only | JMB36x/JMB38x up to 2012 | WHQL | None | netjme, sdbus; AHCI/IDE/SD classes; no RAID | verified |
| ASMedia | No driver links | ASM1042 1.16.x Win10 (2015-2019) | WHQL | None | xHCI and AHCI classes | verified |
| Renesas / NEC | uPD720201 "Active", longevity 2034; no driver statement | 0 results by hardware ID | n/a | None | xHCI class | partially_verified |
| Creative | Support site 403 | X-Fi 6.0.240.26 Win10 (2019); Audigy to 8.1 label (2006 driver) | WHQL | None | None (PCI audio) | partially_verified |
| Conexant / Synaptics | No Conexant or touchpad downloads | CX20585 Win7-8.1 (2010-2012), two Win10-labelled | WHQL | None | Generic HD Audio | partially_verified |
| IDT / Tempo | Not checked | "Tempo" IDT codec Win10 (2015) | WHQL | None | Generic HD Audio | verified (Catalog only) |
| C-Media | One CMI8738-LX Win7 RC driver; datasheets | CMI8738 2000/XP entries | WHQL (XP era) | None | USB chips use UAC1/UAC2; PCI none | verified |
| Prolific | PL23XX ZIP (2025) on prolific.com.tw; TA/HXD/RA/EA/SA EOL | Yes: 3.8.39.0-3.9.6.0 (2021-2024) | WHQL in the Catalog; site ZIP not checked | None | None (vendor class) | verified (HXA/XA unverified) |
| FTDI | ftdichip.com 403 | Yes: 2.12.36.20 (2024) | WHQL | None | None | partially_verified |
| Silicon Labs | silabs.com 403 | Yes: 11.5.0.417 (2025) | WHQL | None | None | partially_verified |
| WCH | Pages script-rendered | Yes: 2.1.2025.7 (2025) | WHQL | None | None | partially_verified |
| Wacom | Current 6.4.15 only (Win10/11); excluded models use 6.4.14-1; old lines not listed | Intuos3: 0 results | n/a | None | HID basic only (unverified for pens) | verified |
| Logitech | Not checked | Pre-UVC QuickCam XP-8.1 (2007-2009); C270 2.3.7.10 (2025) | WHQL | None | UVC and HID | verified (Catalog) |
| HP printers | Not checked | LaserJet 1020 up to 2024, Win11 labels | WHQL | None | usbprint transport; IPP class driver only for IPP/Mopria | verified (Catalog) |
| Canon | usa.canon.com 403 | LBP2900: 0 by model name; LiDE 110 to Win10 1803 labels | WHQL | None | IPP/eSCL only if supported | partially_verified |
| Epson | Windows 11 FAQ (answers not readable) | R220: 0 by model name | n/a | None | IPP/eSCL only if supported | partially_verified |
| Brother | "Most models offer support for Windows 11" | HL-2040 Win7/8/8.1 (2009) | WHQL | None | IPP only if supported | verified |
| Webcams (generic) | n/a | n/a | n/a | n/a | UVC 1.0/1.1 from Win7, 1.5 from Win8 (usbvideo); pre-UVC none | verified |

---

## Part F. Design implications

1. **DI-1 Search order for any device.**
   1. **Local inbox and class status**, with no network. Does a non-OEM INF in `C:\Windows\INF` match the device's hardware or compatible IDs (XC-13)?
   2. **Windows Update Agent offers** (D2).
   3. **Catalog search** by the most specific hardware ID first, then less specific IDs, then compatible IDs. Page past page 1 when the search hits many results, because results are not sorted by date (XC-14).
   4. **Vendor link-out**, only if the EOL table (DI-7) does not say the maker has stopped publishing drivers.
   5. **An honest "no supported driver for Windows 10/11" message**, naming the last known official driver and its OS.
2. **DI-2 New risk flag `BuiltForOlderWindows`.**
   - Set it when the best OS label of a package is below Windows 10. Examples: "Windows 7", "Windows 8", "Windows 8.1 Drivers", "Windows 8.1 and later drivers", "Windows Vista", "Windows XP", "Windows Server 2008".
   - Never auto-select such a candidate, even when the oracle says it outranks the installed driver. This happens easily because inbox republished drivers carry old dates, for example netr28ux at 2007 against MediaTek 5.1.38.0 at 2021.
   - Show the reason in plain words: the package was made for Windows 8.1 and Windows does not offer it for this PC.
   - Combine it with `NotOfferedByWindowsUpdate`.
3. **DI-3 Architecture.** Read Architecture from the detail page and keep only AMD64 for x64 hosts. Many legacy rows are X86 (the HD 4800 and HD 3000 examples).
4. **DI-4 Packages submitted by another vendor.**
   - Do not trust the title or the Company. Confirm from the INF that the device's ID is in a model section and that the INF Class equals the device class.
   - Packages such as AMD switchable-graphics drivers listing Intel IDs, or Dawicontrol packages for Marvell IDs, get `AffectsOtherDevices` or `ReplacesOemDriver` and are never auto-selected.
5. **DI-5 Trust anchors for legacy WHQL.**
   - Add Microsoft Root Certificate Authority (2001) to the pinned roots, and Microsoft Root Authority subject to a Phase 4 sample.
   - Evaluate the chain at the signature's timestamp, not at the current time (XC-12).
   - Keep the WHCP EKU check.
   - Keep accepting SHA-1 member hashes for old catalogs, as step 8 already does.
6. **DI-6 NVIDIA.**
   - When `dch=1` returns `DriverDownloadIDNotFound`, query `dch=0` once.
   - Accept only `https://` download URLs on the allow-listed hosts. Rewrite `http://us.download.nvidia.com/...` to `https://`; whether that works for the legacy paths is untested. If it fails, reject with `InsecureUrl`.
   - For Tesla and Fermi, prefer the Catalog's WHQL INF package (342.01 / 391.35 equivalents). It installs as `InfPackage` with no `VendorInstaller`.
   - Map deviceID to driver branch with the UNIX legacy page's family table, kept as data.
7. **DI-7 EOL knowledge table.** Keep it as a versioned, updatable data file (`legacy_status.json`) with these fields:
   - vendor; device family or ID ranges;
   - status (Active, Legacy-security-only, EOL-no-drivers, Inbox-only);
   - last official driver version and OS;
   - source URL; date last checked.

   Seed entries from this report:
   - Intel: 7260/3160/7265C; 6th-10th Gen graphics legacy; drivers removed in April 2026; PRO/1000 PT inbox only; PRO/100 and e1q dropped.
   - NVIDIA: branch-to-family map; end dates for Kepler and for Maxwell, Pascal and Volta.
   - AMD: HD 2000-4000 only through Windows Update; Windows 7 final 21.5.2.
   - VIA: EOL, no updates. Prolific: PL2303 EOL models. Wacom: excluded models.

   Use the table for messages and to avoid dead links, never to block an offer.
8. **DI-8 Inbox is a first-class status.**
   - Devices bound to an inbox INF, including Microsoft-republished third-party INFs with `%MSFT%`, have `SignatureKind::Inbox` and the badge "Up to date (Windows driver)".
   - The device detail shows that the driver ships with Windows.
   - A Catalog vendor package is an "update" only if the oracle ranks it higher and it is not `BuiltForOlderWindows`.
9. **DI-9 Rules per device class.**
   - GPU on basic display: show the last official driver and its Windows version. Offer a Catalog WHQL package only with `BuiltForOlderWindows` and `DisplayFlicker` when it predates Windows 10.
   - Printers: prefer IPP/Mopria. Never offer a third-party printer driver when protected print mode is on.
   - USB-serial bridges: the Catalog first.
   - PCI sound cards and pre-UVC webcams: often "no supported driver".
10. **DI-10 No age heuristics.** Never infer "outdated" or "legacy" from DriverVer dates (1968, 2001 and 2006 dates are normal; XC-16). The INF parser in step 6 must strip comments on the DriverVer line.
11. **DI-11 No dead link-outs.** Before showing a vendor link for a legacy device, check the EOL table. When a download was removed (Intel, April 2026), say that the maker no longer offers it instead of opening a page that is gone.
12. **DI-12 Vendor-only legacy packages.** D8 already rejects them. The message should explain the Windows driver policy (XC-5: events 3076/3077) and point to Microsoft's own advice (Windows Update optional updates, then the maker). Never offer to turn the policy off.
13. **DI-13 Expired vendor certificates.** With fail-closed revocation, legacy `VendorInstaller` EXEs whose CA no longer answers for expired certificates will fail (XC-12). Report this as "signature cannot be verified" with a clear reason, never as a warning the user can override.
14. **DI-14 `http://` links on official pages** (VIA portal, NVIDIA legacy URLs). Rewrite to `https://` only when the host is on the allow-list, and fetch only the HTTPS form. Otherwise fail with `InsecureUrl`.
15. **DI-15 Catalog paging and caching for legacy IDs.** RTL8139, Yukon, Rhine III, CMI8738 and ALC662 hit the 1000-result cap. Query the most specific IDs (with SUBSYS) first, cap the number of pages, cache pages, and record when the classification is a lower bound.
16. **DI-16 Test corpus.**
    - Save the 46 Catalog result pages and 8 detail pages used here as parser fixtures, covering legacy labels, X86 rows, other-company rows and cap-hit searches.
    - Use the 41-ID list as a coverage benchmark against WUA-only results on real legacy hardware.
17. **DI-17 Phase 4 test cases from this machine.**
    - A 2016 SHA-1 WHQL catalog (expected to pass).
    - A 2015 vendor-signed SHA-1 catalog for an INF-only CDC package (expected: rejected by D8, revocation unknown).
    - The 1968-dated Intel chipset INFs (age heuristics must not fire).

## Part G. Risks and unknowns
- **Windows Update offers on Windows 11 are untested.** Whether WUA actually offers the Windows 10-labelled legacy packages (HD 3000 9.17.10.4459, 8800 GT 342.01) to Windows 11 24H2/25H2 with that hardware needs real hardware.
- **Old WDDM drivers on Windows 11.** Whether WDDM 1.x display drivers from 2015-2016 load on Windows 11 at all is not established here. I did not open a source on Windows 11's WDDM requirements.
- **SHA-1 WHQL packages under the 2026 policy.** Whether these (2015-2016) install on Windows 11 24H2+ with the driver policy enforcing is untested. The policy text targets cross-signed drivers only.
- **Catalog classification is partial.** Only one or two pages were read per search, and cap-hit searches may hide newer entries. The "older-OS only" results are lower bounds.
- **Catalog semantics are undocumented:**
  - Company versus provider;
  - "Windows 8.1 and later drivers" versus "Windows 8.1 Drivers";
  - "Windows Next Graphics Driver Dynamic update".
- **Inbox lists change between builds.** This scan is for build 26200 only. Microsoft may remove republished legacy drivers in later builds; no source was checked.
- **Revocation with the exact 11.2 flags is untested.** Locally, .NET `X509Chain` reported no revocation flags for the expired 2016 WHQL chain at the current time, and `RevocationStatusUnknown` for a 2015 vendor chain at signing time.
- **NVIDIA:** HTTPS availability of the legacy `http://` paths is unknown; I made no HEAD requests, to stay read-only. The lookup service itself is undocumented.
- **Vendor positions not readable:** AMD (timeouts), FTDI, Silicon Labs, Marvell, Creative and Canon (403), WCH (script-rendered). Prolific HXA/XA support in current drivers is unknown.
- **The printer ranking change (2026-07-01)** is confirmed only by secondary reports.
- **Limited web searches:** the WebSearch budget ran out, so the literature and press coverage is thinner than planned.

## Part H. Claims to verify
1. AMD: HD 2000-4000 drivers for Windows 8.1/10 only through Windows Update (8.970.100.9001), and the 21.5.2 / 18.9.3 / 22.6.1 finals. Seen only in snippets; amd.com was unreachable.
2. NVIDIA: Maxwell, Pascal and Volta security updates through October 2028, and the Kepler end in September 2024. The Kepler date is in NVIDIA's own lookup notes; the 2028 date comes from press and snippets.
3. Intel's November 2019 removal of legacy downloads (press only).
4. HTTPS availability of NVIDIA's legacy `http://` DownloadURLs (342.00, 391.x).
5. WUA offering the Windows 10-labelled legacy Catalog packages on Windows 11 24H2/25H2.
6. Installation of SHA-1-signed WHQL legacy packages on Windows 11 24H2+ under the 2026 driver policy.
7. Meaning of the Catalog labels "Windows 8.1 and later drivers" and "Windows 8.1 Drivers" (whether either means expanded to Windows 10).
8. Prolific PL2303HXA/XA support in current drivers.
9. That the 2026-07-01 printer ranking change shipped.
10. 0 Catalog results for Renesas `1912:0014` and NEC `1033:0194`, using other query forms.
11. That `CertGetCertificateChain` with ARCHITECTURE 11.2's flags reports no revocation error for expired 2016 WHQL chains.
12. Windows 11 support for WDDM 1.x display drivers.

## Sources opened (2026-12-08 unless noted)
- **Microsoft:**
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/limit-driver-distribution
  - https://techcommunity.microsoft.com/t5/hardware-dev-center/upcoming-changes-to-driver-metadata-and-publishing-validations/ba-p/4511758
  - https://techcommunity.microsoft.com/t5/windows-hardware-certification/changes-to-driver-publication-for-windows-7-sp1-windows-server/ba-p/2459992
  - https://learn.microsoft.com/en-us/lifecycle/announcements/sha-1-signed-content-retired
  - https://learn.microsoft.com/en-us/troubleshoot/windows-server/certificates-and-public-key-infrastructure-pki/trusted-root-certificates-are-required
  - https://techcommunity.microsoft.com/blog/windows-itpro-blog/advancing-windows-driver-security-removing-trust-for-the-cross-signed-driver-pro/4504818
  - https://support.microsoft.com/en-us/windows/the-windows-driver-policy-ecd2a78c-750c-415d-93f2-e37302ce0443
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-requirements--windows-vista-and-later-
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/install/signature-score--windows-vista-and-later-
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/supported-usb-classes
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/usb-driver-installation-based-on-compatible-ids
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/usb-2-0-audio-drivers
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/usb-video-class-driver-overview
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/usbcon/usb-3-0-driver-stack-architecture
  - https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows
  - https://support.microsoft.com/en-us/help/4057291
  - Catalog search and detail pages listed in XC-3 and XC-14
- **Intel:** the KB and EDC URLs listed in B-1.
- **NVIDIA:** the AjaxDriverService lookups listed in B-2; https://www.nvidia.com/en-us/drivers/unix/legacy-gpu/
- **Realtek:** the download lists in B-4.
- **Other vendors:**
  - https://www.broadcom.com/support/download-search
  - https://www.qualcomm.com/support
  - https://www.viatech.com/en/support/drivers/
  - https://download.viatech.com/en/support/driversSelect.jsp
  - https://www.sis.com/
  - https://www.jmicron.com/download
  - https://www.asmedia.com.tw/
  - https://www.renesas.com/en/products/upd720201
  - https://www.synaptics.com/
  - https://www.cmedia.com.tw/support/download_center
  - https://www.cmedia.com.tw/support/faq
  - https://www.prolific.com.tw/en/products/smart-i-o-solution-en/usb-1-1-to-uart-serial-printer/
  - https://www.wacom.com/en-us/support/product-support/drivers
  - https://cdn.wacom.com/u/productsupport/drivers/win/professional/releasenotes/Windows_6.4.15.html
  - https://support.brother.com/g/s/os/win/index.html
  - https://epson.com/s/SPT_WIN11-NS
  - https://mopria.org/scan-with-windows
- **Not reachable:**
  - www.amd.com (timeouts);
  - HTTP 403: nvidia.custhelp.com, ftdichip.com, www.silabs.com, support.creative.com, www.marvell.com, www.usa.canon.com;
  - web.archive.org (refused by the fetcher).
