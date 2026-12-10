# mscatalog_wua: Microsoft Update Catalog and the Windows Update Agent (WUA) API as driver sources (checked 2026-12-07)

## Q1 [partially_verified]
Q: Does Microsoft offer any official, documented API for the Microsoft Update Catalog (catalog.update.microsoft.com)?
A: No. I found no Microsoft document that describes a public API, web service or feed for catalog.update.microsoft.com. The Catalog's FAQ and Support pages mention none, and the FAQ describes the site as a listing of updates 'for distribution across a corporate network'. The only documented program that consumes it is WSUS. WSUS calls IUpdateServer.ImportUpdateFromCatalogSite(string updateId, string[] downloadedFilePaths), which 'requires WSUS Administrator privileges'. Microsoft's ImportUpdateToWSUS.ps1 script calls it and replaced the deprecated ActiveX import; an admin copies the UpdateID by hand from the Catalog details page. Microsoft Graph GET /beta/admin/windows/updates/catalog/entries is a different catalog scoped to a tenant. It returns only feature and quality update entries, it is a beta API that Microsoft does not support in production apps, and it works only with work or school accounts. A comment in kbupdate's source says Microsoft offers no feed, so the tool parses web pages.
Notes: No document can state that an API is absent. Every official source I found documents only browser use and WSUS import. The Microsoft Q&A thread has no official Microsoft answer.
Sources: https://www.catalog.update.microsoft.com/FAQ.aspx ; https://www.catalog.update.microsoft.com/Support.aspx ; https://learn.microsoft.com/en-us/windows-server/administration/windows-server-update-services/manage/wsus-and-the-catalog-site ; https://learn.microsoft.com/en-us/previous-versions/windows/desktop/bb530766(v=vs.85) ; https://learn.microsoft.com/en-us/graph/api/windowsupdates-catalog-list-entries?view=graph-rest-beta ; https://learn.microsoft.com/en-us/answers/questions/955950/apis-to-microsoft-update-catalog ; https://raw.githubusercontent.com/potatoqualitee/kbupdate/main/public/Get-KbUpdate.ps1

## Q2a [partially_verified]
Q: Catalog scraping: search URL and result HTML structure (de facto)
A: De facto and fragile. Observed live on 2026-12-07 and in open-source code; no documentation. Search with GET https://www.catalog.update.microsoft.com/Search.aspx?q=<percent-encoded query>. Encode '\' as %5C and '&' as %26. Results are in table id ctl00_catalogBody_updateMatches, with header row tr id='headerRow'. Each result row is tr id='{GUID}_R{n}', with cells td id='{GUID}_C{0..7}_R{n}':
- C1 Title: a id='{GUID}_link', whose onclick calls goToDetails with the GUID
- C2 Products
- C3 Classification
- C4 Last Updated (M/D/YYYY in the responses I saw)
- C5 Version (the driver version, or 'n/a')
- C6 Size: span id='{GUID}_size', plus a hidden span id='{GUID}_originalSize' holding the size in bytes
- C7 input id='{GUID}' class='flatBlueButtonDownload focus-only' value='Download'
The update GUID is the id of that input and the prefix of every row id. The total count is in ctl00_catalogBody_searchDuration, e.g. '1 - 25 of 839 (page 1 of 34)'. An empty search shows ctl00_catalogBody_noResultText; errors show errorPageDisplayedError (e.g. code 8DDD0010).
Notes: Reputable parsers that rely on this structure: ryan-jan/MSCatalog (archived; points to MSCatalogLTS), Marco-online/MSCatalogLTS (active, v2.1.0.2), potatoqualitee/kbupdate (active), Poushec/Poushec.UpdateCatalogParser (C#). Whether the date format changes with locale is unverified.
Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_14E4%26DEV_1677%26SUBSYS_01AD1028 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_8086%26DEV_15F3 ; https://raw.githubusercontent.com/Marco-online/MSCatalogLTS/main/Classes/MSCatalogResponse.Class.ps1 ; https://raw.githubusercontent.com/Marco-online/MSCatalogLTS/main/Classes/MSCatalogUpdate.Class.ps1 ; https://raw.githubusercontent.com/Marco-online/MSCatalogLTS/main/Private/Invoke-CatalogRequest.ps1 ; https://raw.githubusercontent.com/potatoqualitee/kbupdate/main/public/Get-KbUpdate.ps1 ; https://api.github.com/repos/ryan-jan/MSCatalog ; https://github.com/Poushec/Poushec.UpdateCatalogParser

## Q2b [partially_verified]
Q: Catalog scraping: paging, result caps, details page (de facto)
A: De facto. Pages hold 25 rows.
- Paging: append &p=N, which is 0-based. p=1 returned 'page 2 of 34', p=33 returned the last page, and a p past the last page returned no table. MSCatalogLTS loops this way while ctl00_catalogBody_nextPageLink exists, up to 39 extra pages. The archived MSCatalog instead posts the ASP.NET form back with __EVENTTARGET=ctl00$catalogBody$nextPageLinkText plus __EVENTARGUMENT, __VIEWSTATE, __VIEWSTATEGENERATOR and __EVENTVALIDATION.
- Cap: 1000 results. The queries 'Intel', 'Realtek' and 'PCI\VEN_8086' each reported '1 - 25 of 1000 (page 1 of 40)', and p=39 returned rows 976-1000. MSCatalog's README and the Poushec parser also state the 1000 maximum.
- Details: GET ScopedViewInline.aspx?updateid={GUID} (used by MSCatalogLTS and kbupdate). It exposes ScopedViewHandler_driverClass, _driverModel, _driverProvider, _manufacturer, _version, _versionDate and _company, plus the supported hardware IDs in element driverhwIDs.
- Exact match: Microsoft's WSUS article says double quotes search a specific string.
Notes: Sorting in the original MSCatalog also uses ASP.NET postbacks. Microsoft does not document any of these parameters.
Sources: https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_8086%26DEV_15F3&p=1 ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_8086%26DEV_15F3&p=33 ; https://www.catalog.update.microsoft.com/Search.aspx?q=Intel ; https://www.catalog.update.microsoft.com/Search.aspx?q=Intel&p=39 ; https://raw.githubusercontent.com/Marco-online/MSCatalogLTS/main/Public/Get-MSCatalogUpdate.ps1 ; https://raw.githubusercontent.com/Marco-online/MSCatalogLTS/main/Private/Get-UpdateSupportUrl.ps1 ; https://raw.githubusercontent.com/ryan-jan/MSCatalog/master/MSCatalog/Public/Get-MSCatalogUpdate.ps1 ; https://raw.githubusercontent.com/ryan-jan/MSCatalog/master/MSCatalog/Private/Invoke-CatalogRequest.ps1 ; https://raw.githubusercontent.com/ryan-jan/MSCatalog/master/README.md ; https://github.com/Poushec/Poushec.UpdateCatalogParser ; https://www.catalog.update.microsoft.com/ScopedViewInline.aspx?updateid=0dd94a1b-0c59-489a-a747-60c071883f74 ; https://learn.microsoft.com/en-us/windows-server/administration/windows-server-update-services/manage/wsus-and-the-catalog-site

## Q2c [partially_verified]
Q: Catalog scraping: DownloadDialog.aspx request and how file URLs and hashes appear (de facto)
A: De facto.
- Request: POST https://www.catalog.update.microsoft.com/DownloadDialog.aspx as application/x-www-form-urlencoded, with field updateIDs=[{"size":0,"updateID":"{GUID}","uidInfo":"{GUID}"}]. The archived MSCatalog, kbupdate and the OSD module all send this.
- Variants: MSCatalogLTS sends UpdateIDs/UpdateID/UpdateIDInfo as a GET query, and that also worked live. Several objects in one request also worked. An unknown GUID returned HTTP 302.
- Response: HTML with inline JavaScript assignments: downloadInformation[i].updateID, .enTitle, .isHotFix, .files[j].url = '<url>', .files[j].digest = '<base64 SHA-1>', .files[j].sha256 = '<base64 SHA-256>', .files[j].fileName.
- Parsing: tools pull the url and digest lines out with regular expressions.
- SHA-256: the sha256 field was present on 2026-12-07, but neither MSCatalogLTS nor kbupdate reads it.
- SHA-1 check: the digest decoded to the SHA-1 hex that is part of the .cab file name.
Notes: The tested GUIDs were 0dd94a1b-0c59-489a-a747-60c071883f74 (Intel Net 2.1.5.12) and d4fb5e32-5af6-4ea2-9883-5e903345deda (Broadcom). Microsoft does not document the field names.
Sources: https://www.catalog.update.microsoft.com/DownloadDialog.aspx ; https://raw.githubusercontent.com/ryan-jan/MSCatalog/master/MSCatalog/Private/Get-UpdateLinks.ps1 ; https://raw.githubusercontent.com/Marco-online/MSCatalogLTS/main/Private/Get-UpdateLinks.ps1 ; https://raw.githubusercontent.com/potatoqualitee/kbupdate/main/public/Get-KbUpdate.ps1 ; https://www.powershellgallery.com/packages/OSD/21.7.6.1/Content/Private%5CMSCatalog.ps1

## Q2d [partially_verified]
Q: Which hosts serve Catalog files, and do they work over HTTPS?
A: Checked on 2026-12-07 with HEAD requests only.
- Driver files: .cab URLs point to https://catalog.s.download.windowsupdate.com/d/msdownload/update/driver/drvs/YYYY/MM/<id>_<sha1hex>.cab. The host has a valid Microsoft certificate (CN=*.s.download.windowsupdate.com) and returned 200 with application/vnd.ms-cab-compressed and a Content-Length equal to originalSize.
- OS packages: newer ones use https://catalog.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/<guid>/public/<file>, which returned 200 over HTTPS.
- Legacy host: https://download.windowsupdate.com and https://www.download.windowsupdate.com failed the TLS host-name check because the CDN served a fallback certificate; plain http:// worked.
- Open-source handling: kbupdate accepts *.download.windowsupdate.com and catalog.sf.dl.delivery.mp.microsoft.com, and rewrites legacy (www.)download.windowsupdate.com links to https://catalog.s.download.windowsupdate.com. The archived MSCatalog also accepted dl.delivery.mp.microsoft.com.
- Official position: Windows Update binaries are downloaded over plain HTTP from CDNs, and *.windowsupdate.com and *.dl.delivery.mp.microsoft.com are listed as HTTP endpoints. Trust comes from checking signatures and hashes after download, not from TLS.
Notes: Bodies were not downloaded, only headers. That HTTPS works on the catalog.s and catalog.sf hosts is an observation only. The TLS failure on download.windowsupdate.com may depend on which CDN edge answers.
Sources: https://catalog.s.download.windowsupdate.com/d/msdownload/update/driver/drvs/2015/09/200006450_512783ffdee009a1bf8b11f926a20842044b54d8.cab ; https://download.windowsupdate.com/d/msdownload/update/driver/drvs/2015/09/200006450_512783ffdee009a1bf8b11f926a20842044b54d8.cab ; https://catalog.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/d8b7f92b-bd35-4b4c-96e5-46ce984b31e0/public/windows11.0-kb5043080-x64_953449672073f8fb99badb4cc6d5d7849b9c83e8.msu ; https://raw.githubusercontent.com/potatoqualitee/kbupdate/main/private/Get-KbDownloadLink.ps1 ; https://learn.microsoft.com/en-us/windows/deployment/update/windows-update-security ; https://learn.microsoft.com/en-us/troubleshoot/windows-client/deployment/windows-update-issues-troubleshooting

## Q3a [verified]
Q: Can the Catalog be searched by hardware ID strings?
A: Yes. The Catalog FAQ and Microsoft's WSUS article say driver searches can use 'driver model, manufacturer, class, or a 4-part hardware id', for example PCI\VEN_14E4&DEV_1677&SUBSYS_01AD1028. Double quotes search an exact string.
What I observed:
- Shorter IDs also match: PCI\VEN_8086&DEV_15F3 returned 839 results.
- The details page lists the supported hardware IDs in lower case (pci\ven_8086&dev_15f3&rev_01 and so on).
- One package appears many times, once per OS label under Products, such as 'Windows 11 Client, version 24H2 and later, Servicing Drivers'.
- Entries can be submissions from a specific computer maker. The details page shows a 'Company' (an OEM name in the sample), but not the CHID (computer hardware ID) targeting.
Official caveat: publishers can tick 'Limit Public Disclosure of this Shipping Label'. The driver then stays on Windows Update but is hidden from the Catalog and the WSUS catalog.
Notes: Hardware ID search and the Limit Public Disclosure option are documented. The duplicate entries, the Company field and the matching of partial IDs are observations.
Sources: https://www.catalog.update.microsoft.com/FAQ.aspx ; https://learn.microsoft.com/en-us/windows-server/administration/windows-server-update-services/manage/wsus-and-the-catalog-site ; https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_8086%26DEV_15F3 ; https://www.catalog.update.microsoft.com/ScopedViewInline.aspx?updateid=0dd94a1b-0c59-489a-a747-60c071883f74 ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/publish-a-driver-to-windows-update

## Q3b [partially_verified]
Q: File format of a downloaded driver, and is it signed by Microsoft?
A: Format: a .cab file. The HEAD request returned application/vnd.ms-cab-compressed, and Microsoft's Windows Deployment Services (WDS) guide says to download Windows Update driver packages from the Catalog and extract each .cab with Expand.exe or Explorer. The .cab holds a driver package: an INF, a catalog (.cat) holding a hash of every file, the driver .sys files and other files.
Signing, as documented:
- Driver packages distributed through Windows Update carry a WHQL release signature, which is a digitally signed .cat; the INF and binaries are not changed.
- Windows Update validates downloaded files 'through digital signatures and file hashes'.
- A downstream WSUS server 'accepts only updates that are signed by Microsoft certificates'.
Not documented and not tested (I did not download any binary): whether the outer .cab has its own Authenticode signature. Verify the .cat signature chain and that each file's hash is listed in it (what signtool verify /pa or /kp /c checks), rather than relying on the .cab.
Notes: Whether the .cab container is signed should be checked in a development prototype, e.g. WinVerifyTrust on a downloaded .cab.
Sources: https://learn.microsoft.com/en-us/previous-versions/windows/it-pro/windows-server-2008-R2-and-2008/dd759151(v=ws.11) ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/components-of-a-driver-package ; https://learn.microsoft.com/en-us/windows-hardware/drivers/develop/distributing-a-driver-package ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/whql-release-signature ; https://learn.microsoft.com/en-us/windows/deployment/update/windows-update-security ; https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-wsusss/6ddd6cd3-0132-4093-8598-a4258e56446f ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/verifying-the-release-signature ; https://catalog.s.download.windowsupdate.com/d/msdownload/update/driver/drvs/2015/09/200006450_512783ffdee009a1bf8b11f926a20842044b54d8.cab

## Q4a [verified]
Q: WUA search flow, driver criteria, ServerSelection values and the Microsoft Update ServiceID
A: Flow: create UpdateSession (ProgID Microsoft.Update.Session), call IUpdateSession::CreateUpdateSearcher, then IUpdateSearcher::Search(BSTR criteria). ISearchResult.Updates returns an IUpdateCollection.
Criteria:
- Available names: Type ('Driver' or 'Software'; = and !=), IsInstalled, IsHidden, IsAssigned, BrowseOnly (1 means optional), IsPresent, RebootRequired, UpdateID/RevisionNumber, CategoryIDs (contains) and DeploymentAction.
- OR is allowed only at the top level. The default is '( IsInstalled = 0 and IsHidden = 0 )'.
- For drivers, use IsInstalled=0 and Type='Driver' and IsHidden=0. The OSD module uses IsInstalled=0 and Type='Driver'.
- IsAssigned=1 returns at most one driver per local device, and Windows Update offers the best match, which is not necessarily the newest.
ServerSelection: ssDefault=0, ssManagedServer=1, ssWindowsUpdate=2, ssOthers=3. ServiceID is used only with ssOthers.
Service IDs: Microsoft Update is 7971f918-a847-4430-9279-4a52d1efe18d. Microsoft's sample also uses DCAT 855E8A7C-ECB4-4CA3-B045-1DFA50104289 and Store 117cab2d-82b1-4b5a-a08c-4d62dbee7782.
Transient errors to retry: WU_S_SEARCH_LOAD_SHEDDING 0x248001 and WU_E_PT_LOAD_SHEDDING 0x8024402d.
Notes: Search is synchronous, and Microsoft's sample warns that scans may use more memory than normal. Searching a SUS 1.0 managed server with ssDefault or ssManagedServer returns WU_E_LEGACYSERVER.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-search ; https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-uamg/07e2bfa4-6795-4189-b007-cc50b476181a ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-get_serverselection ; https://learn.microsoft.com/en-us/windows/win32/wua_sdk/opt-in-to-microsoft-update ; https://learn.microsoft.com/en-us/windows/win32/wua_sdk/searching--downloading--and-installing-updates ; https://www.powershellgallery.com/packages/OSD/24.4.1.1/Content/Public%5COSDCloudTS%5CStart-WindowsUpdateDrivers.ps1 ; https://learn.microsoft.com/en-us/troubleshoot/windows-client/deployment/windows-update-issues-troubleshooting ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-selects-a-driver-for-a-device

## Q4b [verified]
Q: Can a standard user call Search? Which WUA operations need admin?
A: Microsoft's page 'Securing Interfaces, Methods, and Properties in the WUA API' gives the rules:
- Administrators, Users and Power Users: IUpdateSession/IUpdateSession2, IUpdateSearcher, ISystemInformation and IAutomaticUpdates(Settings). So a standard user can run Search. One caveat: if a non-admin sets IUpdateSession2.UserLocale to a language that is not installed, searches fail.
- Administrators and Power Users only: IUpdateDownloader and IUpdate::CopyFromCache.
- Administrators only: IUpdateInstaller (install and uninstall), IUpdate::AcceptEula, setting IUpdate.IsHidden, and IAutomaticUpdates::Pause/Resume/EnableService.
- Denied calls return E_ACCESSDENIED.
Since Windows Vista, the Power Users group has been cut back to 'little more than regular users'. So run Download and Install from an elevated process. That a non-elevated (filtered) admin token is denied is my inference and is not stated by Microsoft. IUpdate2::CopyToCache documents only that it 'cannot be called from a remote computer'.
Notes: The group table is documented. How it applies under UAC is an inference to confirm in a prototype.
Sources: https://learn.microsoft.com/en-us/windows/win32/wua_sdk/secured-methods-and-properties-in-the-wua-api ; https://learn.microsoft.com/en-us/previous-versions/technet-magazine/hh824683(v=msdn.10) ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdate2-copytocache ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdateinstaller-install ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatedownloader-download

## Q5a [verified]
Q: IWindowsDriverUpdate (2..5) and IWindowsDriverUpdateEntry properties; is the driver version exposed?
A: IWindowsDriverUpdate inherits IUpdate. QueryInterface from an IUpdate works only for driver updates. Its properties:
- DriverClass, DriverHardwareID ('hardware ID or compatible ID that the Windows driver update must match'), DriverManufacturer, DriverModel and DriverProvider, all BSTR.
- DriverVerDate, a DATE (f64 in windows-rs).
- DeviceProblemNumber and DeviceStatus, both LONG (i32).
Later versions add:
- IWindowsDriverUpdate2: CopyToCache, CveIDs, IsPresent, RebootRequired.
- IWindowsDriverUpdate3: BrowseOnly.
- IWindowsDriverUpdate4: PerUser and WindowsDriverUpdateEntries (an IWindowsDriverUpdateEntryCollection).
- IWindowsDriverUpdate5: AutoDownload and AutoSelection.
IWindowsDriverUpdateEntry inherits IDispatch and repeats the same 8 driver properties for each matching device.
The driver version is not exposed: none of these interfaces has a version property. The version appears only by convention in IUpdate.Title, e.g. 'Intel Net Driver Update (2.1.5.12)'. Read the real version from the INF DriverVer line after download.
Notes: The title format comes from the Catalog and is a convention only.
Sources: https://learn.microsoft.com/en-us/windows/desktop/api/Wuapi/nn-wuapi-iwindowsdriverupdate ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nn-wuapi-iwindowsdriverupdate2 ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nn-wuapi-iwindowsdriverupdate3 ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nn-wuapi-iwindowsdriverupdate4 ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nn-wuapi-iwindowsdriverupdate5 ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nn-wuapi-iwindowsdriverupdateentry ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iwindowsdriverupdate-get_driververdate ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iwindowsdriverupdate-get_driverhardwareid ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/UpdateAgent/struct.IWindowsDriverUpdate.html

## Q5b [partially_verified]
Q: Can we obtain the package download URL so our own pipeline downloads and verifies, or must WUA download and install?
A: The API documents the pieces:
- IUpdate::get_DownloadContents returns an IUpdateDownloadContentCollection that lets you 'enumerate the URLs for download contents'.
- IUpdateDownloadContent::get_DownloadUrl is a BSTR giving 'the location of the download content on the server'.
- IUpdateDownloadContent2 adds IsDeltaCompressedContent.
- IUpdate::get_BundledUpdates lists child updates in order; walk them for bundles.
No per-file hash or size is exposed, so our verification must rely on the package signature, or on the Catalog SHA-256 if we cross-reference the update.
Three options:
- (a) WUA does the work: IUpdateDownloader::Download, then IUpdateInstaller::Install. Both need elevation, and WUA validates signatures and hashes itself.
- (b) Our own download and checks, then IUpdate2::CopyToCache(IStringCollection of full file paths) and Install. Microsoft says this 'only works if the provided files are an exact match' for what Windows Update would download.
- (c) Our own download, then a PnP install of the extracted INF.
Unverified: whether DownloadContents is filled in for driver updates before they are downloaded.
Notes: I did not run a local WUA scan, to avoid sending this machine's device data to Microsoft, so DownloadContents was not tested on driver updates. Prototype this.
Sources: https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdate-get_downloadcontents ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nn-wuapi-iupdatedownloadcontent ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatedownloadcontent-get_downloadurl ; https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-uamg/cbf21de0-5b68-4915-9e9d-2196faa190f1 ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nn-wuapi-iupdatedownloadcontent2 ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdate-get_bundledupdates ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdate2-copytocache ; https://learn.microsoft.com/en-us/windows/win32/wua_sdk/secured-methods-and-properties-in-the-wua-api

## Q5c [partially_verified]
Q: Is a Catalog GUID the same as a WUA UpdateID (cross-referencing)?
A: Very likely. Microsoft's WSUS article has admins copy the Catalog 'UpdateID' and pass it to IUpdateServer.ImportUpdateFromCatalogSite. That method 'Imports an update and all of its prerequisites and bundle dependencies' and later syncs 'newer revisions'. That makes the Catalog GUID a Microsoft Update update ID. WUA exposes IUpdate.Identity.UpdateID and accepts the criterion UpdateID='<guid>'. So for a public driver, the UpdateID of a WUA result could be looked up through DownloadDialog.aspx to get its URL and SHA-1/SHA-256 (de facto). Drivers published with 'Limit Public Disclosure' would not resolve this way.
Notes: Not tested end to end.
Sources: https://learn.microsoft.com/en-us/windows-server/administration/windows-server-update-services/manage/wsus-and-the-catalog-site ; https://learn.microsoft.com/en-us/previous-versions/windows/desktop/bb530766(v=vs.85) ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-search ; https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/publish-a-driver-to-windows-update

## Q6a [verified]
Q: Policies that suppress driver offers: exact registry values
A: All of these live under HKLM\Software\Policies\Microsoft\Windows:
- WindowsUpdate\ExcludeWUDriversInQualityUpdate: DWORD 1 = 'Do not include drivers with Windows Updates'; 0 is the default. Applies to Windows 10 1607 and later on Pro, Enterprise, Education and IoT Enterprise.
- WSUS: WindowsUpdate\WUServer and WUStatusServer (REG_SZ) plus WindowsUpdate\AU\UseWUServer=1.
- WindowsUpdate\DoNotConnectToWindowsUpdateInternetLocations=1 limits the client to the intranet update service.
- 'Specify source service for specific classes' (Windows 10 2004 and later): WindowsUpdate\SetPolicyDrivenUpdateSourceForDriverUpdates, where 1 = WSUS (default) and 0 = Windows Update. The ADMX also sets AU\UseUpdateClassPolicySource.
- Device Installation, 'Specify search order for device driver source locations': DriverSearching\SearchOrderConfig, where 1 = always search Windows Update, 2 = only if needed and 0 = never. If unset, administrators choose.
Notes: The SearchOrderConfig value name and its numbers come from the DeviceSetup.admx that ships with Windows, because the CSP page omits them. I did not verify where the non-policy preference is stored, or how the Windows 10/11 'Device installation settings' dialog maps to it.
Sources: https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-update ; https://learn.microsoft.com/en-us/windows/deployment/update/waas-wu-settings ; https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-devicesetup ; local file (Windows-shipped ADMX): %WINDIR%\PolicyDefinitions\DeviceSetup.admx ; local file (Windows-shipped ADMX): %WINDIR%\PolicyDefinitions\WindowsUpdate.admx

## Q6b [partially_verified]
Q: Effect of these policies on our design
A: Documented effects:
- ExcludeWUDriversInQualityUpdate makes Windows Update leave out 'updates that have a Driver classification'.
- With WSUS configured, ssDefault searches the managed server, which offers drivers only if the admin synced and approved them.
- SearchOrderConfig controls whether Plug and Play device installation checks Windows Update. Since Windows 10, Windows checks Windows Update after the first install and offers the best match, not necessarily the newest.
Not documented: whether ExcludeWUDriversInQualityUpdate, SearchOrderConfig or DoNotConnectToWindowsUpdateInternetLocations filter a third-party WUA scan that uses ssWindowsUpdate.
For our design: read these values (standard users can probably read the Policies key, which is an inference). Show 'driver updates managed by your organization', default to report-only when drivers are excluded or come from WSUS, and never override silently.
Notes: How these policies interact with API scans must be tested on a test machine where the policies are applied.
Sources: https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-update ; https://learn.microsoft.com/en-us/windows/deployment/update/waas-wu-settings ; https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-search ; https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-devicesetup ; https://learn.microsoft.com/en-us/windows-hardware/drivers/install/how-windows-selects-a-driver-for-a-device

## Q7 [verified]
Q: windows-rs: feature Win32_System_UpdateAgent, interface names and the UpdateSession CLSID
A: Confirmed in microsoft/windows-rs: the module windows::Win32::System::UpdateAgent sits behind Cargo feature Win32_System_UpdateAgent (= ["Win32_System"]). The feature exists in windows 0.62.2 and in 0.101.0, which crates.io shows as published 2026-11-30.
Other features needed:
- Win32_System_Com: all the interfaces are also gated by it.
- Win32_Foundation: needed for the VARIANT_BOOL members (SetOnline, SetIncludePotentiallySupersededUpdates, BrowseOnly).
- Win32_System_Ole and Win32_System_Variant: needed only for BeginSearch.
Interface names:
- IUpdateSession (IID 816858a4-260d-4260-933a-2585f1abc76b): CreateUpdateSearcher, SetClientApplicationID.
- IUpdateSearcher: Search(&BSTR), SetServerSelection, SetServiceID.
- ISearchResult: ResultCode, Updates.
- IUpdateCollection: Count, get_Item(i32).
- IUpdate: DownloadContents, BundledUpdates.
- IWindowsDriverUpdate (dereferences to IUpdate), IWindowsDriverUpdate2 to 5, and IWindowsDriverUpdateEntry.
Constants:
- UpdateSession CLSID = 4CB43D7F-7EEE-4906-8698-60DA1C38F2FE.
- UpdateCollection = 13639463-00DB-4646-803D-528026140D88.
- UpdateSearcher, UpdateDownloader and UpdateInstaller are also defined.
- ssDefault, ssManagedServer, ssWindowsUpdate, ssOthers = ServerSelection(0..3).
Notes: The GUID values come from the master-branch source, whose Cargo.toml version is 0.101.0. docs.rs returns 404 for this module, so use microsoft.github.io/windows-docs-rs. Get IWindowsDriverUpdate from an IUpdate with Interface::cast.
Sources: https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/windows/src/Windows/Win32/System/UpdateAgent/mod.rs ; https://raw.githubusercontent.com/microsoft/windows-rs/master/crates/libs/windows/Cargo.toml ; https://crates.io/api/v1/crates/windows ; https://crates.io/api/v1/crates/windows/0.101.0 ; https://crates.io/api/v1/crates/windows/0.62.2 ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/UpdateAgent/index.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/UpdateAgent/constant.UpdateSession.html ; https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/UpdateAgent/struct.IWindowsDriverUpdate.html ; https://learn.microsoft.com/en-us/windows/win32/wua_sdk/searching--downloading--and-installing-updates

## DESIGN IMPLICATIONS
- Make the WUA API the primary Microsoft driver source. It is official, Windows evaluates applicability (including OEM targeting), it follows policy, and its content is Microsoft-signed. Run IUpdateSearcher::Search from the non-elevated Tauri backend on a dedicated worker thread with COM initialized (it is synchronous, can be slow and can use a lot of memory). Use the criteria IsInstalled=0 and Type='Driver' and IsHidden=0, use ServerSelection ssWindowsUpdate (2) unless policy points to WSUS, call SetClientApplicationID with the app name, and retry on 0x248001 and 0x8024402d.
- Get IWindowsDriverUpdate from each IUpdate with Interface::cast. Join results to the enumerated devices through IWindowsDriverUpdate4::WindowsDriverUpdateEntries, falling back to DriverHardwareID. Show DriverProvider, DriverManufacturer, DriverClass and DriverVerDate (an OLE DATE as f64), plus DeviceProblemNumber and DeviceStatus. Use BrowseOnly to label optional updates. Take the version shown to users from the package INF DriverVer line, not from parsing the Title.
- Elevation boundary: WUA Download needs Administrators or Power Users, and Install needs Administrators. So either do the WUA download and install in the elevated helper after the user confirms and after the System Restore point, or download without elevation from IUpdateDownloadContent::DownloadUrl, verify, and pass the verified files to the elevated helper. The helper then calls IUpdate2::CopyToCache plus IUpdateInstaller::Install, or does a PnP install of the extracted INF.
- Integrity model: never rely on TLS for Windows Update or Catalog content, because Microsoft serves it over plain HTTP from CDNs. Check the expected size, the Catalog SHA-256 (base64, de facto, falling back to the SHA-1 digest), then WinVerifyTrust on the .cat with a chain to a Microsoft (WHQL) root, and that every file's hash is listed in the .cat. Reject on any mismatch before the install step.
- Build the Catalog adapter as an optional, isolated, feature-flagged module, marked as relying on undocumented behavior. Allow only these hosts: HTML from www.catalog.update.microsoft.com, and content from catalog.s.download.windowsupdate.com and catalog.sf.dl.delivery.mp.microsoft.com over HTTPS. Rewrite legacy (www.)download.windowsupdate.com links to the catalog.s host and reject any other host. Parse by element id, back the parser with saved-response contract tests, and add caching, rate limiting and retry with backoff for 408, 429, 5xx, the 8DDD0010 error page and HTTP 302 on unknown IDs.
- Catalog queries: search the most specific hardware ID first (VEN&DEV&SUBSYS&REV), percent-encode backslash and ampersand, and optionally put the ID in double quotes. Page with &p=N (0-based) and stop at the 1000-result cap. Remove duplicate entries for the same file across OS labels by SHA-256 or file name. Fetch ScopedViewInline.aspx?updateid= for Version, Company and the supported hardware IDs.
- Treat Catalog hits as lower confidence. They may be targeted at a specific OEM's computers without saying so. Require an INF-based applicability check (hardware or compatible ID match, OS and architecture decorations, DriverVer newer than the installed driver) and explicit user confirmation, and warn when Company differs from the system manufacturer.
- Cross-reference: look up a WUA result's IUpdate.Identity.UpdateID through DownloadDialog.aspx to get the public URL and SHA-256. If it is not found (for example, Limit Public Disclosure), fall back to the WUA download path.
- Check policy before offering any install. Read HKLM\Software\Policies\Microsoft\Windows\WindowsUpdate (ExcludeWUDriversInQualityUpdate, WUServer, DoNotConnectToWindowsUpdateInternetLocations, SetPolicyDrivenUpdateSourceForDriverUpdates), ...\WindowsUpdate\AU\UseWUServer and ...\DriverSearching\SearchOrderConfig. Surface 'managed by your organization' and default to report-only when drivers are excluded or come from WSUS.
- Rust dependencies: the windows crate (0.101.x, or 0.62.x if pinned) with features Win32_System_UpdateAgent, Win32_System_Com and Win32_Foundation. Add Win32_System_Ole and Win32_System_Variant only if BeginSearch or other VARIANT APIs are used. Create the session with CoCreateInstance on the UpdateSession CLSID {4CB43D7F-7EEE-4906-8698-60DA1C38F2FE}.
- Do not register the Microsoft Update service (IUpdateServiceManager AddService2). It is a change for the whole machine. ssWindowsUpdate should be enough for drivers, but this is an inference to confirm in the prototype.
- UX: WUA returns the best-ranked match, which is not necessarily the newest, and IsAssigned=1 returns at most one driver per device. Show newer Catalog-only versions separately as 'not offered by Windows Update', with stronger warnings.

## RISKS/UNKNOWNS
- The Catalog has no API and no service-level agreement. The element ids (ctl00_catalogBody_*), the p paging parameter, the DownloadDialog field names and the inline JavaScript layout can change without notice. Existing tools already need retries for incomplete pages and 8DDD0010 errors.
- Catalog use is governed by Microsoft's Terms of Use, which I did not review for clauses on automated access, and the FAQ positions the site for distribution across corporate networks. Microsoft may throttle or block automated clients.
- The files[j].sha256 field is undocumented and I only saw it in the page markup. I did not check that it matches the file, because no binary was downloaded.
- Whether the outer .cab carries its own Authenticode signature is undocumented and untested. Only the WHQL-signed .cat is documented.
- HTTPS to download.windowsupdate.com failed on the CDN edge I reached. That the catalog.s and catalog.sf hosts work over HTTPS is only an observation and could change.
- The Catalog is incomplete (Limit Public Disclosure) and includes packages aimed at specific OEMs' computers, which cannot be reliably identified from Catalog data. Installing one on the wrong hardware is a real risk.
- Unverified: whether IUpdate.DownloadContents is filled in for driver updates before download. Also unverified: whether IUpdate2::CopyToCache accepts driver files downloaded outside WUA, and what privileges it needs.
- Undocumented: how ExcludeWUDriversInQualityUpdate, SearchOrderConfig and DoNotConnectToWindowsUpdateInternetLocations affect a third-party WUA scan that forces ssWindowsUpdate on a managed device.
- The access-control table is documented by group membership. Whether a non-elevated (filtered) admin token gets E_ACCESSDENIED for Download and Install is an inference to confirm in a prototype.
- WUA exposes no driver version string, and title formats vary by publisher.
- That a Catalog GUID equals a WUA UpdateID is inferred from the WSUS import documentation and was not tested end to end. No local WUA scan was run.
- windows 0.101.0 was published on 2026-11-30. Generated API names such as get_Item could change between crate versions.
- I did not research what device and OS data a WUA driver scan sends to Microsoft. Review this for the app's privacy notice.
