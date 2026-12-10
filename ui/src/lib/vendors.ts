// Vendor names for the hardware ID decoder, only for IDs we are certain of. PCI and USB vendor
// IDs are separate namespaces (8086 is Intel on PCI, 8087 is Intel on USB), so the table is
// keyed by namespace. Unknown IDs show only their hex value.

export type VendorNamespace = "pci" | "usb";

const VENDORS: Readonly<Record<VendorNamespace, Readonly<Record<string, string>>>> = {
  pci: {
    "8086": "Intel",
    "10DE": "NVIDIA",
    "1002": "AMD",
    "1022": "AMD",
    "10EC": "Realtek",
    "14E4": "Broadcom",
    "168C": "Qualcomm Atheros",
    "17CB": "Qualcomm",
    "144D": "Samsung",
    "15B7": "Western Digital",
    "1C5C": "SK hynix",
    "1B21": "ASMedia",
    "1B4B": "Marvell",
    // PC makers, which appear as the subsystem vendor of their own boards.
    "1028": "Dell",
    "103C": "HP",
    "17AA": "Lenovo",
  },
  usb: {
    "046D": "Logitech",
    "045E": "Microsoft",
    "8087": "Intel",
    "0BDA": "Realtek",
    "05AC": "Apple",
    "1532": "Razer",
    "0A5C": "Broadcom",
    "1050": "Yubico",
  },
};

/** The vendor's name for a four-digit hex ID in one namespace, or `null` when unknown. */
export function vendorName(namespace: VendorNamespace, id: string): string | null {
  return VENDORS[namespace][id.toUpperCase()] ?? null;
}

/** Brand names for driver providers whose reported name is longer than the brand. */
const PROVIDER_BRANDS: Readonly<Record<string, string>> = {
  intel: "Intel",
  "realtek semiconductor": "Realtek",
  "advanced micro devices": "AMD",
  nvidia: "NVIDIA",
  microsoft: "Microsoft",
  dell: "Dell",
};

/** A legal form at the end of a company name: "Corporation", "Corp.", ", Inc.", "Co., Ltd.", ... */
const LEGAL_FORM = /,?\s+(?:corporation|corp\.?|incorporated|inc\.?|co\.,?\s*ltd\.?|ltd\.?|limited|llc|gmbh)$/i;

/**
 * The driver provider as the device list shows it: without "(R)" and the legal form, and
 * with the brand for the few long names in `PROVIDER_BRANDS` ("Intel Corporation" and
 * "Intel(R) Corporation" are both "Intel"). The detail panel shows the reported name.
 */
export function shortProviderName(provider: string): string {
  const reported = provider.trim();
  let name = reported.replace(/\((?:R|TM)\)/gi, "").replace(/\s+/g, " ").trim();
  for (let previous = ""; previous !== name; ) {
    previous = name;
    name = name.replace(LEGAL_FORM, "").trim();
  }
  if (name === "") return reported;
  return PROVIDER_BRANDS[name.toLowerCase()] ?? name;
}
