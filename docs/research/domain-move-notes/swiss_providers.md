# Swiss registrars and DNS hosts for a .com (Google Workspace mail) and a .net (LAN A records + ACME DNS-01 from a Raspberry Pi), as of 2026-12-04

Scope: Infomaniak and Hosttech in depth; Hostpoint, cyon, Metanet, Swizzonic and nine.ch checked for a real DNS API; Exoscale (Lausanne-based cloud, DNS host only) added because it is the only other Swiss-based option found with first-class tooling support. All prices were captured on 2026-12-04 unless another date is given. "Incl. VAT" means Swiss VAT at the 8.1 % normal rate. Raw evidence (Hosttech OpenAPI spec, Swizzonic PDF, Hostpoint price fragment) was downloaded during research; the URLs are given inline.

## 1. Registrar: 2026 prices in CHF for .com/.net (registration, renewal, transfer), WHOIS privacy, registrar lock, 2FA

### Takeaway
For renewal, Hosttech (CHF 18.90 per year for .com and .net, incl. VAT, free transfer that adds a paid year) and Infomaniak (about CHF 12.19 for .com and 13.40 for .net per year **excl.** VAT, so about CHF 13.18 and 14.49 incl. VAT) are the cheapest Swiss registrars. Hostpoint costs CHF 20 per year and Swizzonic CHF 63 per year. Infomaniak's live price table loads by JavaScript and could not be read directly, so its figures come from search-indexed snippets of its official pages and should be checked at checkout. Infomaniak sells WHOIS privacy at CHF 2.40 per year and documents 2FA. For Hosttech I found no public statement on WHOIS privacy, registrar lock or 2FA.

### Cited Findings
**Hosttech (hosttech GmbH; prices incl. VAT, captured 2026-12-04)**
- .com: registration CHF 18.90, renewal CHF 18.90, transfer CHF 0.00 — [hosttech .com page](https://www.hosttech.ch/domain-kaufen/tld/com/)
- .net: registration CHF 18.90, renewal CHF 18.90, transfer CHF 0.00 — [hosttech .net page](https://www.hosttech.ch/domain-kaufen/tld/net/)
- Price list footer: "Alle Preise in CHF pro Jahr inkl. MwSt." — [hosttech price list](https://www.hosttech.ch/domain-kaufen/preise/)
- The transfer itself is free, "die Domain muss jedoch im Zuge des Transfers verlängert werden" (the domain must be renewed as part of the transfer; remaining term is kept). In practice an inbound transfer costs one renewal, CHF 18.90. A transfer is blocked within 60 days of registration or of a previous transfer. Holder data must be confirmed by e-mail link within 15 days or the domain is locked — [hosttech .com page](https://www.hosttech.ch/domain-kaufen/tld/com/)
- WHOIS privacy, registrar or transfer lock, and 2FA: none mentioned on the .com/.net pages or the price list, and a targeted search found no hosttech documentation — [hosttech .net page](https://www.hosttech.ch/domain-kaufen/tld/net/); search returned only other providers' pages

**Infomaniak (Infomaniak Network SA, Geneva; prices excl. VAT)**
- The official price page shows "Prices do not include VAT" and "Price not including VAT / year" for .com and .net. The price table itself is rendered client-side and was not in the HTML — [Infomaniak .com prices](https://www.infomaniak.com/en/domains/prices/com), [Infomaniak .net prices](https://www.infomaniak.com/en/domains/prices/net). The German price index embeds `"is_ttc": true` in its page JSON while its text says "Tarif exkl. MwSt.", so the site is internally inconsistent — [Infomaniak Preise](https://www.infomaniak.com/de/domains/preise)
- .com: regular price 12.19 per year; first-year registration 9.90 (shown as a 19 % discount); 1–10-year terms. The renewal row is labelled "€" on an English page, so the currency label is ambiguous. From a search-engine snippet of the official page, not a direct read — [Infomaniak .com prices](https://www.infomaniak.com/en/domains/prices/com) (date of indexing unknown)
- .net: renewal 13.40 per year; first year 11.40 (15 % discount). Also from a search snippet of the official page, with the same "€" labelling issue — [Infomaniak .net prices](https://www.infomaniak.com/en/domains/prices/net) (date of indexing unknown)
- Older or conflicting figures: an Infomaniak news post lists .net at €10.50 per year — [Infomaniak bulk-transfer news](https://news.infomaniak.com/en/bulk-domain-transfer/) (date not captured; possibly outdated). A third-party article dated 2026-01-22 lists .com at €12 and .net at €15 for registration, renewal and transfer, says euro amounts are approximate, and claims "Free WHOIS privacy protection" — [InfoSwitch, Infomaniak Pricing 2026](https://infoswitch.fr/en/blog/infomaniak-pricing-2026-all-services). That free-privacy claim contradicts Infomaniak's own Domain Privacy page below.
- Domain Privacy: "From CHF 3.00 2.40 / year" and "Domain Privacy costs only CHF 2.40 / year, regardless of your domain extension". It is run through "Domain Privacy Trustee SA", which replaces name, e-mail, phone and address with a neutral representative and offers a secure contact form — [Infomaniak Domain Privacy](https://www.infomaniak.com/en/domains/domain-privacy) (captured 2026-12-04)
- Renewal Warranty add-on (protection if a renewal is missed): "From CHF 1.63 / year" — [Infomaniak .com prices](https://www.infomaniak.com/en/domains/prices/com) (captured 2026-12-04)
- 2FA: Infomaniak has an official FAQ on enabling two-factor authentication for Manager logins — [Infomaniak FAQ 1940](https://www.infomaniak.com/de/support/faq/1940/aktivierung-der-doppelten-authentifizierung-bestatigung-in-zwei-schritten)
- Registrar lock: not found in the pages fetched.

**Hostpoint (Hostpoint AG, Rapperswil-Jona; prices incl. VAT, captured 2026-12-04 from Hostpoint's own price fragment)**
- .com: registration CHF 10.00, renewal CHF 20.00, transfer CHF 20.00 ("Transfer inkl. automatische 1-jährige Verlängerung"), restore CHF 131.00 — [Hostpoint domain price fragment](https://www.hostpoint.ch/api/domain-price-api.php?lang=de), loaded by [Hostpoint Domains](https://www.hostpoint.ch/domains/domains.html#domains-prices)
- .net: registration CHF 15.00, renewal CHF 20.00, transfer CHF 20.00, restore CHF 131.00 — [Hostpoint domain price fragment](https://www.hostpoint.ch/api/domain-price-api.php?lang=de)
- VAT: the domains page says "Alle Preise inkl. MWST." in its portfolio section — [Hostpoint Domains](https://www.hostpoint.ch/domains/domains.html). A third-party directory also gives the .com price as CHF 10.00 with a CHF 20.00 renewal, incl. 8.1 % VAT — [search results summarising european-alternatives.eu](https://european-alternatives.eu/product/hostpoint-domain)
- 2FA: Hostpoint has a blog post titled "Improved security with two-factor authentification". Only its title was seen in search; the post was not fetched — [Hostpoint blog](https://www.hostpoint.ch/en/blog/two-factor-authentification/)
- Hostpoint sells a "Domain-Verlustschutz" (protection against losing the domain after a missed renewal) and a "Domain Shield" product. The latter's price was not captured — [Hostpoint Domains](https://www.hostpoint.ch/domains/domains.html)

**Swizzonic (Swizzonic AG, Zurich, formerly switchplus; prices incl. VAT, list "Gültig ab 22.10.2026")**
- .com: registration CHF 39.00, renewal CHF 63.00, holder change CHF 63.00, transfer CHF 0.00, reactivation CHF 145 — [Swizzonic domain price list PDF](https://www.swizzonic.ch/wp-content/uploads/Domain_pricelist_22102026_swizzonic.pdf)
- .net: registration CHF 48.00, renewal CHF 63.00, transfer CHF 0.00, reactivation CHF 145 — [Swizzonic domain price list PDF](https://www.swizzonic.ch/wp-content/uploads/Domain_pricelist_22102026_swizzonic.pdf)
- The footnote on the transfer column says it "Enthält eine automatische Verlängerung der Domain um 1 Jahr" (includes an automatic one-year renewal). "Alle Preise sind in Schweizer Franken angegeben und verstehen sich inklusive CH-MWST." — [same PDF](https://www.swizzonic.ch/wp-content/uploads/Domain_pricelist_22102026_swizzonic.pdf)

**Metanet (METANET AG, Zurich; captured 2026-12-04)**
- .com: CHF 9.90 per year "statt CHF 20.90" (promotion), setup CHF 0.00, transfer fee CHF 18.00, restore CHF 100.00, WHOIS Privacy CHF 5.00, registrar partner "1API GmbH" — [Metanet .com](https://www.metanet.ch/de/e-mail-und-domains/com). The VAT status was not captured.
- The .net page could not be fetched; the URL guessed by analogy returned a different page.

**cyon (cyon GmbH, Basel)**
- cyon's site returned a bot-protection response (HTTP 247 with an empty body) to both curl and WebFetch. Third-party figures conflict: CHF 24.90 per year incl. VAT for .com, and elsewhere CHF 18.90 for registration, transfer and renewal — [WHTop cyon .com](https://www.whtop.com/plans/cyon.ch/46605) (aggregator, unverified, date unknown)

**nine.ch**: no domain price list or registrar offer for .com/.net was found in this research.

### Inferences
- Two-domain yearly renewal cost: Hosttech CHF 37.80 incl. VAT; Infomaniak about CHF 25.59 excl. VAT, about CHF 27.66 incl. VAT, or about CHF 32.85 incl. VAT with Domain Privacy on both; Hostpoint CHF 40.00; Swizzonic CHF 126.00. Metanet's regular .com price appears to be CHF 20.90.
- Infomaniak is cheapest on paper, but its prices exclude VAT and the currency labels on its pages are inconsistent. Read the CHF figure on the order page before deciding.
- A transfer always adds one year at every provider checked: Hosttech's "free" transfer and Hostpoint's or Swizzonic's transfer-plus-renewal end up costing about one renewal.
- Metanet resells through 1API GmbH (Germany), so it is not a direct ICANN registrar. That matters if the "Swiss" criterion includes the registrar of record.

### Gaps
- Infomaniak's live .com/.net CHF prices could not be read directly: the table loads by JS and no static JSON endpoint was found. The figures above come from search snippets of the official pages.
- Hosttech WHOIS privacy and registrar lock: no hosttech source found. Hosttech 2FA: no source found.
- Registrar lock (clientTransferProhibited toggle) for Infomaniak, Hostpoint, Swizzonic and Metanet: not documented in the pages fetched.
- cyon's official prices, and Metanet's .net price and VAT status, are unverified.

## 2. DNS hosting: cost, availability for domains registered elsewhere, limits

### Takeaway
At every provider checked, DNS hosting is free with a domain registered there. For a domain registered elsewhere, Infomaniak sells a separate "DNS zone" (price not found), and Exoscale charges EUR 1 per month per zone, excl. tax. For Hosttech, Hostpoint, cyon, Metanet and Swizzonic I found no external-domain DNS offer.

### Cited Findings
- Hosttech: "Zu jeder Domain gibt es bei uns ausserdem kostenloses DNS-Hosting inklusive" (free DNS hosting with every domain) — [hosttech .net page](https://www.hosttech.ch/domain-kaufen/tld/net/)
- Hosttech's DNS API has `POST /api/user/v1/zones` (create zone, with fields `name`, `email`, `ttl`, `nameserver`, `dnssec`) and `/api/user/v1/nameserversets` — [hosttech DNS API OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml), UI at [api.ns1.hosttech.eu/api/documentation](https://api.ns1.hosttech.eu/api/documentation)
- Infomaniak: if a domain is registered elsewhere, "Order a DNS zone" from the Shop's domain search action menu, then point the registrar at Infomaniak's two name servers. "Once added to your Manager, the zone can be edited." — [Infomaniak FAQ 1914](https://www.infomaniak.com/en/support/faq/1914/add-a-dns-zone-for-external-domain). The FAQ gives no price.
- Infomaniak "DNS Fast Anycast" add-on: "Only CHF 2.79 / year" per domain. Requires "a domain name managed by Infomaniak", and it is "compatible with DNSSEC" — [Infomaniak DNS Anycast](https://www.infomaniak.com/en/domains/dns-anycast) (captured 2026-12-04)
- Infomaniak free DynDNS is included with domains — [Infomaniak .com prices](https://www.infomaniak.com/en/domains/prices/com)
- Hostpoint: "kostenloses DNS-Hosting und viele wertvolle Funktionen" (free DNS hosting and many useful features) included with its domains — [Hostpoint Domains](https://www.hostpoint.ch/domains/domains.html)
- Metanet: "DNS-Verwaltung und Domain-Weiterleitung inklusive" (DNS management and domain forwarding included) — [Metanet .com](https://www.metanet.ch/de/e-mail-und-domains/com)
- Swizzonic: "Alle Domains beinhalten das SwizzFree Produkt mit Hosting, Email, DNS und Onepage Website" (every domain includes SwizzFree with hosting, e-mail, DNS and a one-page website) — [Swizzonic price list page](https://www.swizzonic.ch/company/pricelist/)
- Exoscale DNS subscriptions: Small, 1 zone, EUR 1.00 per month; Medium, 10 zones, EUR 5.00; Large, 50 zones, EUR 25.00. "All prices exclude any applicable tax." Billed per full month with no commitment. The record limit per tier is not stated — [Exoscale pricing](https://www.exoscale.com/pricing/) (captured 2026-12-04)

### Inferences
- If the domains move to Hosttech or Infomaniak as registrar, DNS costs nothing extra; Infomaniak's Fast Anycast is optional. Using Exoscale as DNS host only would cost about EUR 24 per year for two Small zones, plus a separate registrar.
- The rule that Fast Anycast needs a domain managed by Infomaniak suggests the add-on may not apply to an external-domain DNS zone. This is not confirmed.

### Gaps
- Price of Infomaniak's "DNS zone" for an external domain.
- Whether Hosttech's zone-create API or control panel accepts a zone for a domain registered elsewhere, and at what cost.
- Record-count limits per zone for Hosttech, Infomaniak and Exoscale.

## 3. API: public documented DNS API? Auth model, token scoping (per zone / per record / read-only), rate limits, doc URLs

### Takeaway
Only Infomaniak and Hosttech have real, documented DNS APIs among the Swiss registrars. Exoscale has one as a DNS host only. Hostpoint, cyon, Metanet, Swizzonic and nine.ch have no public DNS API: the existing tools use web-login scraping or nothing exists. Neither Infomaniak nor Hosttech documents per-zone or per-record token restrictions. Infomaniak tokens carry coarse product scopes (`domain:read`, `dns:read`, `dns:write`). Hosttech personal access tokens carry only a name, with no scopes at all. A Pi token limited to `_acme-challenge` TXT records is therefore not possible at either.

### Cited Findings
**Infomaniak**
- REST API at `https://api.infomaniak.com` with Bearer tokens. The lego client uses `GET /1/product` to find the domain, and `POST/DELETE /1/domain/{id}/dns/record[/{recordId}]` for records — [lego infomaniak client source](https://github.com/go-acme/lego/blob/master/providers/dns/infomaniak/internal/client.go)
- Tokens are created in the Manager (token list). lego says the token needs `dns:read` and `dns:write` — [lego Infomaniak docs](https://go-acme.github.io/lego/dns/infomaniak/). acme.sh's script header asks for "domain:read, dns:read, dns:write" — [acme.sh dns_infomaniak.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_infomaniak.sh). acme.sh's wiki says "Create a token with Domain scope" — [acme.sh dnsapi2 wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi2#dns_infomaniak)
- Token management (official FAQ): you choose the product or application and a validity period, and confirm with the account password. The token is shown once. "Validity is unlimited by default and can be customized". Tokens "are deactivated automatically after one year without use". There is no limit on the number of tokens. The FAQ describes no restriction to a specific domain or zone — [Infomaniak FAQ 2582](https://www.infomaniak.com/en/support/faq/2582/adicionar-e-gerenciar-os-tokens-de-api-da-infomaniak)
- Rate limit: "limited to 60 requests per minute on our API, and some URI can have an additional custom limit", and the limit cannot be raised. Read via a search snippet; the JS-rendered page could not be fetched — [Infomaniak developer portal, getting started](https://developer.infomaniak.com/getting-started); [Infomaniak API quick start FAQ 2581](https://www.infomaniak.com/en/support/faq/2581/quick-start-guide-infomaniak-api)
- A third-party PyPI client notes that the DNS scopes (domain:read, dns:read, dns:write) are available only through API tokens, not through Infomaniak OAuth2 apps — [pypi infomaniak 0.5.0](https://pypi.org/project/infomaniak/0.5.0/) (third-party)
- API reference portal: [developer.infomaniak.com/docs/api](https://developer.infomaniak.com/docs/api). It is JS-rendered, and its content could not be read by the fetch tools.

**Hosttech**
- OpenAPI 3.0.1 spec "hosttech DNS API v1", version 1.0.0, server `https://api.ns1.hosttech.eu` — [hosttech OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml)
- Auth: `securitySchemes: api_key: type: http, scheme: bearer`, applied globally. Personal access tokens are managed at `/api/v1/auth/personal-access-tokens` (list, create, delete). The create body has only `name`, and the token schema has `id`, `name` and `created_at`, with no scope, zone, read-only or expiry field. A second endpoint, `/api/v1/auth/personal-access-tokens/credentials`, creates a token from `username` + `password` — [hosttech OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml)
- Endpoints: `/api/user/v1/zones` (GET, POST), `/api/user/v1/zones/{zoneId}` (GET, PUT, DELETE), `/api/user/v1/zones/{zoneId}/records` (GET with `?type=` filter, POST), `/api/user/v1/zones/{zoneId}/records/{recordId}` (GET, PUT, DELETE), `/api/user/v1/zones/{zoneId}/dnssec_status`, `/api/user/v1/tools/changeip`, `/api/user/v1/tools/changettl`, `/api/user/v1/nameserversets`, `/api/user/v1/me` — [hosttech OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml)
- Rate limits: the spec has no rate-limit or 429 documentation — [hosttech OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml)
- Tokens are obtained in the customer portal: acme.sh says "You can get yours from https://www.myhosttech.eu/user/dns/api" — [acme.sh dns_hosttech.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_hosttech.sh). The acme.sh wiki describes it as "a DNS API token created in the hosttech portal with DNS editor rights" — [acme.sh dnsapi2 wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi2#dns_hosttech)

**Exoscale (DNS host only)**
- lego `exoscale` uses `EXOSCALE_API_KEY` + `EXOSCALE_API_SECRET` — [lego Exoscale docs](https://go-acme.github.io/lego/dns/exoscale/)
- Exoscale IAM uses policies of rules, each with an `action` and a CEL-style `expression`. The search snippets showed examples for other resources (elastic IPs, SKS node pools by name), not DNS — [Exoscale IAM policy guide](https://community.exoscale.com/product/iam/how-to/policy-guide); [IAM service policy rule schema](https://community.exoscale.com/reference/api/_schemas/iam-service-policy-rule/). The policy-guide URL returned 404 when fetched directly.
- Legacy DNS API documentation: [Exoscale DNS API documentation](https://community.exoscale.ch/documentation/dns/api) (old URL; possibly outdated)

**Others**
- Hostpoint: no public REST API. The unofficial `certbot-dns-hostpoint` plugin automates TXT records through Hostpoint's web endpoints, using the account username and password — [wooky/certbot-dns-hostpoint](https://www.github.com/wooky/certbot-dns-hostpoint) (maintenance status unknown)
- cyon: no official API. acme.sh `dns_cyon` takes `CY_Username`, `CY_Password` and optionally `CY_OTP_Secret` ("Only required if using 2FA", needs `oathtool`). It is built on the unofficial "noplanman/cyon-api" — [acme.sh dns_cyon.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_cyon.sh); [acme.sh dnsapi wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi#dns_cyon)
- Metanet, Swizzonic, nine.ch: a targeted search found no DNS API documentation, and none appears in lego's provider list, acme.sh's dnsapi or dnsapi2 pages read so far, or DNSControl's provider list — [lego DNS providers](https://go-acme.github.io/lego/dns/); [DNSControl providers](https://docs.dnscontrol.org/provider/index)

### Inferences
- The Pi's token will be able to write every record its scope covers. At Infomaniak that is likely every zone in the account (dns:write); at Hosttech it is every zone, plus token management via the credentials endpoint if the password leaks. Ways to reduce the blast radius:
  1. Keep the .net in a separate account from the .com, so a leaked Pi token cannot touch the Workspace MX, SPF, DKIM or DMARC records.
  2. Add a CNAME from `_acme-challenge.<host>` to a throwaway zone or an acme-dns instance whose credentials are the only ones on the Pi. lego and acme.sh both support following CNAMEs (from general knowledge, not checked in this session).
- Infomaniak's 60 requests per minute is more than enough for ACME (a few calls per renewal) and for occasional IaC runs. Hosttech publishes no limit.
- Infomaniak tokens are deactivated after a year without use. A Pi renewing every 60–90 days uses its token regularly, so this should not bite, but it would bite a token used only by a yearly IaC run.

### Gaps
- Infomaniak's full scope catalogue, and whether a token can be bound to one domain or zone or made read-only per zone. The official API reference is JS-only and could not be read.
- Exoscale's DNS-specific IAM operations and attributes: can a policy expression limit a key to TXT records named `_acme-challenge` in one domain? Not confirmed.
- Hosttech token expiry or revocation behaviour beyond DELETE, and any rate limits.

## 4. ACME DNS-01 client support (lego, acme.sh, certbot, Caddy, Traefik)

### Takeaway
Infomaniak has the broadest and best-maintained ACME support: lego `infomaniak`, acme.sh `dns_infomaniak`, an official certbot plugin from Infomaniak's own GitHub organisation, and `caddy-dns/infomaniak`. Hosttech is covered by lego `hosttech`, acme.sh `dns_hosttech`, a brand-new third-party certbot plugin and `caddy-dns/hosttech`. Hostpoint and cyon have only scraping-based tools.

### Cited Findings
- lego `infomaniak`, added in v4.1.0. Env `INFOMANIAK_ACCESS_TOKEN`; optional `INFOMANIAK_ENDPOINT` (default `https://api.infomaniak.com`) and `INFOMANIAK_TTL` (default 300); `_FILE` suffix supported — [lego Infomaniak](https://go-acme.github.io/lego/dns/infomaniak/)
- lego `hosttech`, added in v4.5.0. Its docs list `HOSTTECH_API_KEY` ("API login") and `HOSTTECH_PASSWORD` ("API password"); default TTL 3600, propagation timeout 60 s. API docs link: `https://api.ns1.hosttech.eu/api/documentation` — [lego Hosttech](https://go-acme.github.io/lego/dns/hosttech/); [hosttech.toml](https://github.com/go-acme/lego/blob/master/providers/dns/hosttech/hosttech.toml). The provider source contains no reference to a password variable, and the toml example uses only `HOSTTECH_API_KEY`, which suggests `HOSTTECH_PASSWORD` is a documentation leftover — [lego hosttech.go](https://github.com/go-acme/lego/blob/master/providers/dns/hosttech/hosttech.go)
- acme.sh `dns_infomaniak` (`INFOMANIAK_API_TOKEN`, default TTL 300) and `dns_hosttech` (`Hosttech_Key`) — [acme.sh dnsapi2 wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi2); [dns_infomaniak.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_infomaniak.sh); [dns_hosttech.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_hosttech.sh)
- certbot: `certbot-dns-infomaniak` 0.3.3, uploaded 2026-08-24, homepage `github.com/infomaniak/certbot-dns-infomaniak` (Infomaniak's own GitHub organisation) — [PyPI certbot-dns-infomaniak](https://pypi.org/project/certbot-dns-infomaniak/). `certbot-dns-hosttech` 0.1.0, uploaded 2026-11-09, by bunkerity (third-party, new) — [PyPI certbot-dns-hosttech](https://pypi.org/project/certbot-dns-hosttech/); [bunkerity/certbot-dns-hosttech](https://github.com/bunkerity/certbot-dns-hosttech)
- Caddy: `caddy-dns/infomaniak`, last push 2025-04-20 — [GitHub caddy-dns/infomaniak](https://github.com/caddy-dns/infomaniak). `caddy-dns/hosttech`, last push 2024-04-20 (possibly stale) — [GitHub caddy-dns/hosttech](https://github.com/caddy-dns/hosttech). The newer `libdns/hosttech` was last pushed 2026-06-19 — [GitHub libdns/hosttech](https://github.com/libdns/hosttech). Also `Deroy2112/caddy-hosttech`, last pushed 2026-10-14 — [GitHub Deroy2112/caddy-hosttech](https://github.com/Deroy2112/caddy-hosttech). `caddy-dns/exoscale`, last push 2024-10-04 — [GitHub caddy-dns/exoscale](https://github.com/caddy-dns/exoscale)
- Kubernetes cert-manager webhook for Hosttech: [piccobit/cert-manager-webhook-hosttech](https://github.com/piccobit/cert-manager-webhook-hosttech) (last push 2024-10-21)
- Hostpoint: only the unofficial `certbot-dns-hostpoint` (web scraping) — [wooky/certbot-dns-hostpoint](https://www.github.com/wooky/certbot-dns-hostpoint). Hostpoint is not in lego — [lego DNS providers](https://go-acme.github.io/lego/dns/)
- cyon: acme.sh `dns_cyon` (login credentials + OTP); not in lego — [acme.sh dnsapi wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi#dns_cyon); [lego DNS providers](https://go-acme.github.io/lego/dns/)
- lego has no provider for Hostpoint, cyon, Metanet, Swizzonic, nine, Webland or Netzone — [lego DNS providers](https://go-acme.github.io/lego/dns/)

### Inferences
- Traefik's ACME DNS providers come from lego, so `infomaniak`, `hosttech` and `exoscale` should be available in Traefik under the same codes. This is inferred from Traefik's lego dependency; Traefik's docs were not checked.
- On a Raspberry Pi, lego (a single Go binary) or acme.sh (a shell script) works with either Infomaniak or Hosttech. Infomaniak's 300 s default TXT TTL suits ACME better than lego's 3600 s default for Hosttech, which can be lowered with `HOSTTECH_TTL`.

### Gaps
- Traefik's documentation page listing these providers was not fetched.
- Real-world reliability, such as propagation delays on Hosttech's or Infomaniak's name servers during DNS-01: no first-hand reports were found.

## 5. Infrastructure-as-code: Terraform/OpenTofu, OctoDNS, DNSControl

### Takeaway
Infomaniak is covered by all three tools: an official Terraform/OpenTofu provider `infomaniak/infomaniak` with `infomaniak_zone` and `infomaniak_record`, a third-party `octodns-infomaniak`, and DNSControl `INFOMANIAK` (community-supported). Hosttech has only a zero-star GitHub Terraform provider and an old Ansible collection, with no OctoDNS or DNSControl provider. Exoscale has DNSControl `EXOSCALE` and `octodns-exoscale`.

### Cited Findings
- Terraform Registry `Infomaniak/infomaniak` v1.4.1, published 2026-04-16, tier "community", source `github.com/Infomaniak/terraform-provider-infomaniak`. Docs include `resources/domain_zone.md` and `resources/domain_record.md`, alongside kaas and dbaas — [Terraform Registry API: infomaniak/infomaniak](https://registry.terraform.io/v1/providers/infomaniak/infomaniak)
- OpenTofu registry lists `infomaniak/infomaniak` v1.4.1 with "infomaniak_zone resource allows the user to manage a DNS Zone" and "infomaniak_record resource allows the user to manage a DNS Record" — [OpenTofu registry search](https://api.opentofu.org/registry/docs/search?q=infomaniak); [OpenTofu provider page](https://search.opentofu.org/provider/infomaniak/infomaniak/latest)
- `octodns-infomaniak` 0.1.11, uploaded 2026-11-14, maintainer M0NsTeRRR (third-party), class `octodns_infomaniak.InfomaniakProvider`. "Required permissions for API Tokens are dns:read and dns:write." — [PyPI octodns-infomaniak](https://pypi.org/project/octodns-infomaniak/); [GitHub M0NsTeRRR/octodns-infomaniak](https://github.com/M0NsTeRRR/octodns-infomaniak)
- DNSControl `INFOMANIAK`: DNS provider only, not a registrar, without official support. Concurrent fetching ✅, dual host ✅, create-domains ❌, get-zones ❌, AUTODNSSEC ❌. Record types: A, AAAA, CAA, CNAME, DNAME, DS, MX, NS, SRV, SSHFP, TLSA, TXT. Auth is an account personal access token — [DNSControl Infomaniak provider doc](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/infomaniak.md); [DNSControl provider index](https://docs.dnscontrol.org/provider/index)
- DNSControl has no provider for Hosttech, Hostpoint, Cyon, Metanet, Swizzonic or nine. It has `EXOSCALE` (DNS only, community) and `DESEC` and `GANDI_V5` (not Swiss) — [DNSControl provider index](https://docs.dnscontrol.org/provider/index); [DNSControl Exoscale doc](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/exoscale.md)
- Hosttech Terraform: `DEXPRO-Solutions-GmbH/terraform-provider-hosttech`, 0 stars, last push 2025-02-21 — [GitHub](https://github.com/DEXPRO-Solutions-GmbH/terraform-provider-hosttech). The OpenTofu registry search for "hosttech" returned no results — [OpenTofu registry search](https://api.opentofu.org/registry/docs/search?q=hosttech)
- Hosttech Ansible: `felixfontein/ansible-hosttech_dns`, last push 2022-12-17 (possibly outdated) — [GitHub](https://github.com/felixfontein/ansible-hosttech_dns)
- No `octodns-hosttech` package exists on PyPI (lookup returned not found, 2026-12-04). `octodns-exoscale` 0.1.2 was uploaded 2026-07-24 — [PyPI octodns-exoscale](https://pypi.org/project/octodns-exoscale/)
- Terraform Registry `exoscale/exoscale` v0.78.1 (2026-11-24, tier "partner"). Its docs listing has no DNS-named resource — [Terraform Registry API: exoscale/exoscale](https://registry.terraform.io/v1/providers/exoscale/exoscale)

### Inferences
- For "zone as code" holding the Workspace records (MX, SPF, DKIM, DMARC) plus LAN A records, Infomaniak is the only Swiss option with mature, multi-tool support. DNSControl or OctoDNS would let both zones live in a git repo.
- Hosttech would need either the raw API plus scripts, or the low-maturity Terraform provider.

### Gaps
- Contents of the Infomaniak Terraform `domain_record` docs (supported types, TXT handling): the raw doc URLs on GitHub returned 404, probably a different branch name.
- Whether Exoscale's Terraform provider still manages DNS: no DNS resource is listed for v0.78.1.

## 6. DNSSEC: zone signing; DS records for external DNS hosts

### Takeaway
Infomaniak advertises DNSSEC as included free with every domain. Hosttech's API exposes a per-zone `dnssec` flag, a DNSSEC status check and a DS-record schema, and its name servers "support DNSSEC". Metanet supports DNSSEC through DS data. Whether either registrar accepts DS records for an external DNS host was not confirmed.

### Cited Findings
- Infomaniak: "DNSSEC protection" is listed under "Included with every domain name" — [Infomaniak .com prices](https://www.infomaniak.com/en/domains/prices/com). Fast Anycast is "compatible with DNSSEC" — [Infomaniak DNS Anycast](https://www.infomaniak.com/en/domains/dns-anycast)
- DNSControl's INFOMANIAK provider cannot manage AUTODNSSEC ❌, though it can write DS record types in a zone — [DNSControl Infomaniak doc](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/infomaniak.md)
- Hosttech zones have a `dnssec` boolean and `dnssec_email`. `GET /api/user/v1/zones/{zoneId}/dnssec_status` "Returns some detailed information if dnssec is configured properly". The `DsRecord` schema has key_tag, algorithm (example 8), digest_type (example 2), digest, flags (257) and public_key — [hosttech OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml)
- Hosttech: "Unsere Nameserver unterstützen DNSSEC für erhöhte Sicherheit deiner Website und E-Mails" (our name servers support DNSSEC) — [hosttech .net page](https://www.hosttech.ch/domain-kaufen/tld/net/)
- Metanet: "Wird DNSSEC unterstützt? Ja", data basis "DS" — [Metanet .com](https://www.metanet.ch/de/e-mail-und-domains/com)

### Inferences
- Keeping registrar and DNS host the same (Hosttech+Hosttech or Infomaniak+Infomaniak) avoids manual DS handling.
- The example algorithm 8 (RSASHA256) in Hosttech's DS schema hints that Hosttech may sign with RSA rather than ECDSA (13), but it is only an example value.

### Gaps
- Whether Infomaniak or Hosttech, as registrar, lets the user enter DS records for an external DNS host (for example Exoscale), and through which UI or API.
- Signing algorithms and key-rollover behaviour at either provider.

## 7. Long TXT records (2048-bit DKIM), CAA, minimum TTL

### Takeaway
Both Infomaniak and Hosttech support CAA and TXT records. Hosttech's API documents a minimum TTL of 300 s, for its bulk tool. No source documents how either splits TXT values over 255 characters, which a 2048-bit Google Workspace DKIM key needs. Test this before moving the .com.

### Cited Findings
- Hosttech record types (filter enum): A, AAAA, CAA, CNAME, MX, NS, PTR, SRV, TXT, TLSA. The TXT schema has a single `text` string, with example `'v=spf1 ip4:1.2.3.4/32 -all'`, and no array of strings — [hosttech OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml)
- Hosttech TTL: on `/tools/changettl`, "The TTL (Time to live) (must be 300 or higher)". Zone default example TTL 10800; record example 3600 — [hosttech OpenAPI spec](https://api.ns1.hosttech.eu/api/documentation/api.yaml)
- Infomaniak: CAA, TLSA, SSHFP, DS, DNAME and TXT are supported according to DNSControl's provider feature list — [DNSControl Infomaniak doc](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/infomaniak.md). The default ACME TXT TTL is 300 in both lego and acme.sh — [lego Infomaniak](https://go-acme.github.io/lego/dns/infomaniak/); [dns_infomaniak.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_infomaniak.sh)

### Inferences
- With a single `text` field, Hosttech most likely splits long values into 255-byte strings on the server side, but this is unverified. Create a test TXT record over 255 characters via the API and inspect it with `dig` before migrating the DKIM record.
- For the ACME use case, a 300 s TTL is acceptable at both providers.

### Gaps
- Infomaniak's minimum TTL and its handling of TXT values over 255 characters.
- Whether Hosttech's UI and API accept a DKIM value pasted as a single string or as quoted segments.

## 8. Notable 2025–2026 changes (prices, API, outages, acquisitions)

### Takeaway
I found no ownership change at Infomaniak, Hosttech or Hostpoint in 2025–2026. Swizzonic belongs to the team.blue group (its predecessor switchplus was bought by Combell, team.blue's former name, in 2017) and published a new price list valid from 2026-10-22. 2026 brought many new or updated tool integrations for both Infomaniak and Hosttech. Outage evidence for Infomaniak comes only from crowd-sourced trackers.

### Cited Findings
- Swizzonic's contact page names team.blue as the parent company (seen via search summary) — [Swizzonic contact](https://www.swizzonic.ch/contact-form/?lang=en). Press release: "combell group becomes leading domain provider in switzerland with switchplus" (2017; possibly outdated, but it explains the ownership) — [team.blue press](https://press.team.blue/170216-combell-group-becomes-leading-domain-provider-in-switzerland-with-switchplus)
- Swizzonic's current domain price list is "Gültig ab 22.10.2026" — [Swizzonic price list PDF](https://www.swizzonic.ch/wp-content/uploads/Domain_pricelist_22102026_swizzonic.pdf). Swizzonic also publishes a "NIS2_Art28_Richtlinie_zu_Registrierungsdaten" policy (registration-data policy under the EU NIS2 directive, Article 28) — [Swizzonic NIS2 policy PDF](https://www.swizzonic.ch/wp-content/uploads/NIS2_Art28_Richtlinie_zu_Registrierungsdaten-Swizzonic-AG.pdf) (linked from the price list page)
- Hosttech opened a server location in Berlin, reported 2025-08-27 (the company has had a Berlin office since 2018). No ownership change was reported — [hosttest.de news](https://www.hosttest.de/news/-wir-sagen-der-deutschen-konkurrenz-den-kampf-an-) (via search summary)
- Hostpoint: a search found no acquisition or group change — [Hostpoint company page](https://www.hostpoint.ch/en/hostpoint/company.html) (via search summary)
- Infomaniak tooling in 2026: Terraform provider v1.4.1 with DNS zone and record resources (2026-04-16) — [Terraform Registry](https://registry.terraform.io/v1/providers/infomaniak/infomaniak); certbot-dns-infomaniak 0.3.3 (2026-08-24) — [PyPI](https://pypi.org/project/certbot-dns-infomaniak/); octodns-infomaniak 0.1.11 (2026-11-14) — [PyPI](https://pypi.org/project/octodns-infomaniak/)
- Hosttech tooling in 2026: certbot-dns-hosttech 0.1.0 (2026-11-09) — [PyPI](https://pypi.org/project/certbot-dns-hosttech/); libdns/hosttech (pushed 2026-06-19) — [GitHub](https://github.com/libdns/hosttech); caddy-hosttech (pushed 2026-10-14) — [GitHub](https://github.com/Deroy2112/caddy-hosttech); hosttech-ddns container (pushed 2026-05-18) — [GitHub MasterEvarior/hosttech-ddns](https://github.com/MasterEvarior/hosttech-ddns)
- Infomaniak outage reports (anecdotal, crowd-sourced, cause not stated as DNS): 2026-06-16 (7 reports, resolved), 2026-07-15 (31 reports, resolved), 2026-09-23 (81 reports, "En cours" (ongoing) when indexed) — [statut-services.fr 2026-06-16](https://www.statut-services.fr/incident/infomaniak/2026-06-16); [2026-07-15](https://www.statut-services.fr/incident/infomaniak/2026-07-15); [2026-09-23](https://www.statut-services.fr/incident/infomaniak/2026-09-23). StatusGator lists an undated 17-minute login/dashboard outage (HTTP 500) — [StatusGator Infomaniak](https://statusgator.com/services/infomaniak)
- Infomaniak price drift: an older Infomaniak news post gives .net at €10.50 per year — [Infomaniak news](https://news.infomaniak.com/en/bulk-domain-transfer/). The current official page suggests 13.40 — [Infomaniak .net prices](https://www.infomaniak.com/en/domains/prices/net). I found no official announcement of a price change.

### Inferences
- The Hosttech DNS API spec is still "v1 / 1.0.0", with a 2020-dated example token. It looks stable but has not grown features like token scoping, and the burst of third-party integrations in 2026 suggests an active user base.
- Infomaniak's 2026 investment in Terraform and certbot under its own GitHub organisation signals first-party commitment to DNS automation.

### Gaps
- Official Infomaniak or Hosttech changelogs for DNS API changes in 2025–2026: not found. The Infomaniak developer portal is JS-only.
- Official status-page incident history for either provider: not retrieved.
- Price-change announcements (dates of the Infomaniak .com/.net increases, if any).

## 9. What being Swiss brings (CHF billing, VAT 8.1 %, revised FADP/nDSG, support language)

### Takeaway
All the Swiss registrars bill in CHF. Hosttech, Hostpoint and Swizzonic quote prices incl. 8.1 % Swiss VAT, while Infomaniak quotes excl. VAT. Exoscale prices DNS in EUR excl. tax. Data falls under the revised Swiss FADP. Support is local: German at Hosttech; Infomaniak serves FR, DE, IT and EN with 7/7 support. WHOIS privacy at Infomaniak runs through a dedicated trustee company.

### Cited Findings
- Swiss VAT normal rate: "Normal rate: 8,1 %" — [ESTV VAT rates](https://www.estv.admin.ch/estv/en/home/value-added-tax/vat-rates-switzerland.html)
- Revised Federal Act on Data Protection (FADP, SR 235.1): [Fedlex FADP](https://www.fedlex.admin.ch/eli/cc/2022/491/en); [FDPIC data protection](https://www.edoeb.admin.ch/en/data-protection). It has been in force since 1 September 2023; that date comes from general knowledge, because the Fedlex page is JS-rendered and its text was not read.
- Hosttech prices are "in CHF pro Jahr inkl. MwSt." — [hosttech price list](https://www.hosttech.ch/domain-kaufen/preise/). Hosttech advertises "kompetenten deutschsprachigen Support" (German-language support) — [hosttech .net page](https://www.hosttech.ch/domain-kaufen/tld/net/)
- Infomaniak shows CHF to Swiss visitors (`"currency":"CHF","country":"ch"` in the page data). Prices are excl. VAT ("Prices do not include VAT"), and the site footer lists "Assistance 7/7". The site is in fr, de, it and en — [Infomaniak Preise](https://www.infomaniak.com/de/domains/preise); [Infomaniak .com prices](https://www.infomaniak.com/en/domains/prices/com)
- Infomaniak Domain Privacy uses "Domain Privacy Trustee SA" as the neutral WHOIS representative — [Infomaniak Domain Privacy](https://www.infomaniak.com/en/domains/domain-privacy)
- Hostpoint: "Alle Preise inkl. MWST." — [Hostpoint Domains](https://www.hostpoint.ch/domains/domains.html). Swizzonic: "in Schweizer Franken ... inklusive CH-MWST" — [Swizzonic PDF](https://www.swizzonic.ch/wp-content/uploads/Domain_pricelist_22102026_swizzonic.pdf)
- Metanet: Zurich phone support "044 310 87 66 Mo-Fr von 8:00 bis 18" (Monday–Friday from 8:00 to 18:00), but the registrar partner is 1API GmbH (Germany) — [Metanet .com](https://www.metanet.ch/de/e-mail-und-domains/com)
- Exoscale: DNS priced in EUR, "All prices exclude any applicable tax" — [Exoscale pricing](https://www.exoscale.com/pricing/)

### Inferences
- For a private individual in Switzerland, VAT-inclusive CHF pricing (Hosttech, Hostpoint, Swizzonic) gives the final amount directly. Infomaniak's figures need ×1.081.
- Registry data for .com and .net still goes to Verisign (US) whichever Swiss registrar is used. What being Swiss changes is the registrar-held data, billing, support and the DNS hosting location, not registry-level exposure. This is general domain-system knowledge, not from a fetched source.

### Gaps
- Each provider's statement on where its DNS name servers and customer data are hosted (Swiss data centres) was not retrieved for this note.
- Support languages and hours for Hosttech, Hostpoint and cyon beyond the snippets above.
- Other Swiss hosts with a DNS API surfaced but were not evaluated: Firestorm.ch publishes a "DNS API Powershell example" — [Firestorm KB](https://www.firestorm.ch/en/kb/dns-api-powershell-example/) — and lists .com at CHF 13.00 per year on an aggregator — [WHTop Firestorm](https://www.whtop.com/plans/firestorm.ch/85575). Neither is verified.
