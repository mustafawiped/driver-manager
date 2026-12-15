# Microsoft Update Catalog fixtures

Raw responses saved on 2026-12-10 from www.catalog.update.microsoft.com for parser
tests (docs/PHASE3_PLAN.md section 1). Requests carried only public PCI IDs of a
Realtek network chip, a version string, or a made-up ID; no personal data.

| File | Request |
| --- | --- |
| search_pci_ven_10ec_dev_8168_capped.html | Search.aspx?q=PCI\VEN_10EC&DEV_8168 (capped: 1000 results) |
| search_ven_10ec_dev_8168_windows11_partition.html | q=PCI\VEN_10EC&DEV_8168 "Windows 11" (still capped) |
| search_ven_10ec_dev_8168_windows11_partition_page2.html | the same, &p=1 |
| search_ven_10ec_dev_8168_windows7_partition.html | q=PCI\VEN_10EC&DEV_8168 "Windows 7" (still capped) |
| search_l1_subsys_rev.html | q=PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15 (15 results, one page) |
| search_version_282_results.html | q=1168.26.50.2025 (282 results, page 1) |
| search_no_results.html | q=PCI\VEN_FFFF&DEV_0001&SUBSYS_00000000 (no results) |
| search_braces_header_only.html | q=UEFI\RES_{82aa3baa-3c2f-48a4-a942-508b85d567fd}: a query with braces gets the search header and neither a result table nor the no-results text (2026-12-15) |
| details_realtek_10.79.50.1003.html | ScopedViewInline.aspx?updateid=55e4c288-1590-4fed-b4c1-248ebd64da45 |
| details_realtek_net_10.71.312.2024_version_na_in_list.html | ScopedViewInline.aspx for a row whose list version is "n/a" |
| download_realtek_10.79.50.1003.html | POST DownloadDialog.aspx for 55e4c288-...; HTTP 200 with files[0].url, digest, sha256 |

A DownloadDialog.aspx POST for an update ID with no public entry answered HTTP 302
with Location /ErrorInline.aspx?id=2380070948 and an empty body (not saved).
