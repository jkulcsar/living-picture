# European registrars and DNS hosts: INWX, Netcup, Hetzner, deSEC, Gandi (state as of 2026-12-04)

Scope: replacing ChangeIP for one .com (Google Workspace mail: MX, SPF, DKIM, DMARC) and one .net (LAN A records plus ACME DNS-01 for a wildcard Let's Encrypt certificate renewed by a Raspberry Pi), owned by a private individual in Switzerland. All prices below were fetched on 2026-12-04 unless another date is given. "Inference" items are my reasoning, not source statements.

## 1. Registrar: .com/.net prices, VAT, WHOIS privacy, registrar lock, 2FA

### Takeaway
INWX (via inwx.ch, in CHF) and Hetzner are the cheapest at roughly 14 to 17 per domain per year with renewal equal to registration. Gandi is now by far the most expensive on renewal (EUR 31.98 for .com and EUR 40.00 for .net, excl. VAT, though Swiss residents pay no VAT). deSEC and Hetzner's DNS product are DNS-only; Hetzner sells domains separately through its "Domain Registration Robot".

### Cited Findings

**Price table (fetched 2026-12-04)**

| Provider | .com register / renew / transfer | .net register / renew / transfer | Currency, VAT | Source |
|---|---|---|---|---|
| INWX (inwx.ch) | CHF 17.08 / 17.08 / 17.08; restore CHF 115.15; WHOIS privacy CHF 4.62 | CHF 17.19 / 17.19 / 17.19; restore CHF 114.60; WHOIS privacy CHF 4.62 | CHF, CSV export with `vat/1` (VAT-inclusive, see Inferences) | [inwx.ch CSV price list](https://www.inwx.ch/en/domain/pricelist/vat/1/file/csv) |
| INWX (inwx.de) | EUR 15.50 / 15.50 / 15.50; restore EUR 104.50; WHOIS privacy EUR 4.19 | EUR 15.60 / 15.60 / 15.60; restore EUR 104.00; WHOIS privacy EUR 4.19 | EUR, CSV export with `vat/1` | [inwx.de CSV price list](https://www.inwx.de/en/domain/pricelist/vat/1/file/csv) |
| INWX (inwx.com) | 13.50 / 18.50 (renew) / 18.50 (transfer); restore 125.40 | 18.72 / 18.72 / 18.72 | currency presumably USD (not labelled in CSV) | [inwx.com CSV price list](https://www.inwx.com/en/domain/pricelist/vat/1/file/csv) |
| Hetzner (Domain Registration Robot) | EUR 14.50/yr; transfer not listed; restore EUR 52.00 one-time | EUR 14.00/yr; restore EUR 52.00 | EUR excl. VAT | [hetzner.com/registrationrobot](https://www.hetzner.com/registrationrobot?country=ot) |
| Netcup | "from EUR 1.38 per month", shown incl. 19% German VAT ("prices may vary by country"); renewal/transfer not listed | not listed on the page | EUR incl. 19% DE VAT | [netcup buy-register-domain](https://www.netcup.com/en/domains/buy-register-domain) |
| Gandi (France price grid) | EUR 11.65 first year / EUR 31.98 renewal / EUR 11.65 transfer; restore EUR 51.58 | EUR 11.99 first year (promo; regular EUR 17.26) / EUR 40.00 renewal / EUR 14.22 transfer; restore EUR 103.88 | EUR excl. VAT; "Non-EU residents ... are not charged VAT" | [Gandi TLD prices "c"](https://www.gandi.net/en/domain/tld?prefix=c), [Gandi TLD prices "n"](https://www.gandi.net/en/domain/tld?prefix=n) |
| deSEC | not a registrar (DNS only) | not a registrar | n/a | [DNSControl provider table: DESEC Registrar ❌](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/index.md) |

- The INWX CSV header columns are: TLD; New registration; Provider switch (= transfer); Renewal; Trade; Whois Privacy; Trustee Service; Update; Restoration. Renewal equals registration for .com/.net on inwx.ch and inwx.de — [inwx.de CSV](https://www.inwx.de/en/domain/pricelist/vat/1/file/csv)
- INWX's HTML price list pages show only volume-discount tiers (e.g. inwx.ch tier 1 >250 domains: .com CHF 14.44, .net CHF 16.10) and state tiers are "quoted as net prices plus the applicable VAT" and are not automatic — [inwx.ch price list](https://www.inwx.ch/en/domain/pricelist); [inwx.com price list](https://www.inwx.com/en/domain/pricelist)
- INWX's knowledge base: transfer cost is in the "Change provider" column, renewal in the "Renewal" column of the price list — [INWX KB: What does a domain transfer cost?](https://kb.inwx.com/en-us/16-transfer/17-was-kostet-ein-domain-transfer)
- Hetzner price conflicts: aggregator whtop lists Hetzner .com at EUR 13.50/yr ([whtop](https://www.whtop.com/plans/hetzner.com/38617)); a June 2026 competitor comparison lists Hetzner .com at EUR 16.07/yr follow-up rate and says Hetzner does not offer DNSSEC ([RespawnHost domains, June 2026](https://respawnhost.com/en/domains/)). Hetzner's own page (fetched 2026-12-04) says EUR 14.50 excl. VAT — [hetzner.com/registrationrobot](https://www.hetzner.com/registrationrobot?country=ot)
- Hetzner publishes a konsoleH domain "Price adjustments" page ("we can no longer absorb the price increases") but the snippet seen did not include .com/.net rows — [Hetzner docs: price adjustments](https://docs.hetzner.com/konsoleh/domain/domain-price-adjustments)
- Netcup price conflicts: another netcup page showed .com at about EUR 1.16/month (undated, via search snippet) — [netcup domaincheck](https://www.netcup.com/domain/domaincheck); aggregator lists netcup .com at EUR 19.20/yr — [whtop netcup](https://www.whtop.com/plans/netcup.com/101857) (aggregator, unverified)
- Gandi Swiss-market page (fr-CH) shows .net at CHF 16.90/yr registration (promo CHF 11.69), "taxes excluded" (via search snippet) — [Gandi fr-CH .net](https://www.gandi.net/fr-CH/domain/tld/net)
- A third-party review (checked November 2026) says Gandi's .com renewal is more than three times its GBP 14.33 registration price — [profiletree Gandi review](https://profiletree.com/gandi-domain-review/) (secondary)
- WHOIS privacy: INWX charges for it (CHF 4.62 / EUR 4.19 per the CSV "Whois Privacy" column) — [inwx.ch CSV](https://www.inwx.ch/en/domain/pricelist/vat/1/file/csv). Gandi's domain page does not mention a privacy product; it notes GDPR prevents publishing non-company owners' contact data — [gandi.net/en/domain](https://www.gandi.net/en/domain)
- Registrar/registry lock: INWX offers Registry Lock, activated via INWX Support, for .com, .net, .ch, .li, .eu and others — [INWX Registry Lock](https://www.inwx.ch/en/offer/registrylock)
- 2FA: INWX supports TOTP 2FA and "does not allow TOTP codes to be reused" — [DNSControl INWX docs](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/inwx.md). Gandi: "Your Gandi account supports Multifactor authentication (MFA) using the WebAuthn standard" — [gandi.net/en/domain](https://www.gandi.net/en/domain). deSEC: "2-Factor Authentication can be set up through the web interface", and "Enabling 2FA does not affect API tokens" — [deSEC account docs](https://desec.readthedocs.io/en/latest/auth/account.html)

### Inferences
- The inwx.ch CSV figures are VAT-inclusive at the Swiss 8.1% rate: CHF 15.80 × 1.081 = 17.08 and CHF 15.90 × 1.081 = 17.19 exactly; likewise inwx.de EUR 15.50 / 1.19 ≈ EUR 13.03 net. So INWX appears to charge Swiss VAT to Swiss customers via inwx.ch. Annual renewal for both domains at INWX.ch ≈ CHF 34.27 incl. VAT.
- Gandi for a Swiss private resident: no VAT charged, but renewal of both domains ≈ EUR 71.98/yr (31.98 + 40.00), about double INWX/Hetzner. The low first-year/transfer price is a promo hook; an inbound transfer adds one year at the transfer price, then renewals at the high rate.
- Hetzner .com + .net ≈ EUR 28.50/yr excl. VAT; whether Hetzner adds Swiss VAT for a Swiss private customer was not established.
- Netcup .com at EUR 1.38/month ≈ EUR 16.56/yr incl. German VAT (computed); price for a non-EU customer is likely lower net, but unverified.

### Gaps
- Netcup .net price, netcup renewal/transfer prices, and netcup VAT treatment for Swiss customers: not found on netcup's public pages.
- Hetzner .com/.net transfer price, Hetzner's VAT treatment for Swiss private customers, and whether ordering via Robot requires an existing Hetzner customer account: not confirmed.
- WHOIS privacy price/availability at Gandi, Hetzner and netcup; 2FA at Hetzner and netcup; registrar lock details at Gandi, Hetzner and netcup: no source found in this pass.
- No official 2026 Gandi announcement of a renewal increase was found; the current renewal figures come from Gandi's live price pages.

## 2. DNS hosting: cost, limits, availability for domains registered elsewhere

### Takeaway
deSEC and Hetzner host DNS free for domains registered anywhere. INWX DNS is free only for INWX-registered domains (external domains need a paid nameserver package). Netcup's DNS (and its API) only covers domains using netcup nameservers, i.e. registered at netcup. Gandi markets free LiveDNS with Gandi-registered domains; external hosting is unconfirmed.

### Cited Findings
- Hetzner: "We do not charge for our DNS Zones." Up to 500 records per zone, up to 50 records per RRset, up to 4096 characters per record value; minimum TTL "At least 60 seconds"; "To use our DNS, you have to own a domain" which can be registered with Hetzner or another provider — [Hetzner DNS overview](https://docs.hetzner.com/networking/dns/overview)
- Hetzner: default 25 zones per account, raisable via support ticket (FAQ, via search snippet) — [Hetzner DNS overview (legacy)](https://docs.hetzner.com/dns-console/dns/general/dns-overview)
- Hetzner nameservers for new zones: hydrogen.ns.hetzner.com, oxygen.ns.hetzner.com, helium.ns.hetzner.de; secondary zones supported (up to 4 primaries, TSIG hmac-md5/sha1/sha256) — [Hetzner DNS overview](https://docs.hetzner.com/networking/dns/overview)
- deSEC: "Users can register an account free of charge"; `limit_domains` "grows with the domains you have delegated to us securely (with DNSSEC enabled)" unless explicitly set — [deSEC account docs](https://desec.readthedocs.io/en/latest/auth/account.html)
- deSEC: when the domain limit is reached the API returns 403; Public Suffix List domains and `.internal` cannot be registered; dedyn.io subdomains limited to one per account — [deSEC domain management](https://desec.readthedocs.io/en/latest/dns/domains.html)
- INWX: most nameserver features are free with every domain managed at INWX; "For domains held with other registrars, our nameserver packages are available" (via search snippet) — [INWX KB nameserver](https://kb.inwx.com/en-us/3-nameserver)
- INWX Anycast DNS page: nameserver packages extend the network to domains at other registrars, "independent of the registrar"; secondary DNS with TSIG included; no prices on the page — [INWX Anycast DNS](https://www.inwx.ch/en/hosting/anycast-dns)
- Netcup: "With the DNS API you can make modifications to DNS zones of domains that are connected via our netcup nameservers ... If you use external nameservers, we cannot provide an API for these." — [netcup: our API](https://www.netcup.com/en/helpcenter/documentation/domain/our-api)
- Gandi: "Your domain's DNS (domain name system) is free, secure, and available with DNSSEC", listed among items included "at no extra cost" with a Gandi domain — [gandi.net/en/domain](https://www.gandi.net/en/domain)
- Gandi via DNSControl: GANDI_V5 will not create a zone for a domain not in the Gandi account ("You'll need to do that via the web UI manually") — [DNSControl GANDI_V5](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/gandiv5.md)

### Inferences
- For a "registrar here, DNS elsewhere" split, deSEC or Hetzner can host both zones independent of registrar. Netcup and (probably) Gandi force registrar = DNS host.
- deSEC's domain cap is not an issue for two domains, but it is tied to DNSSEC-secured delegation, so DS records must be published at the registrar.

### Gaps
- INWX nameserver package price for external domains: not found.
- Whether Gandi LiveDNS accepts zones for domains registered elsewhere: no source confirmed either way.
- Netcup record/zone limits: not documented on pages fetched.
- deSEC's numeric default `limit_domains`: not stated in docs.

## 3. API: auth model, token scoping, rate limits, docs; provider-specific API status

### Takeaway
deSEC is the only provider that can issue a token restricted to writing just the `_acme-challenge` TXT RRset of one zone, with optional IP allow-list and expiry. Hetzner tokens are project-wide (read or read/write), so isolation means a dedicated project for the .net zone. Gandi PATs can be limited to selected domains but not records, and expire after at most one year. INWX uses account login (plus TOTP) with sub-accounts/roles; netcup uses one customer-wide API key/password with no documented scoping, and is mid-migration to a new "CloudDNS" API.

### Cited Findings

**deSEC (API docs: https://desec.readthedocs.io/en/latest/)**
- Token flags: `perm_manage_tokens` (off by default), `perm_create_domain` (off), `perm_delete_domain` (off), `auto_policy`, `allowed_subnets` (default `0.0.0.0/0, ::/0`; client must connect from a listed subnet), `max_age`, `max_unused_period`, read-only `is_valid` — [deSEC tokens](https://desec.readthedocs.io/en/latest/auth/tokens.html)
- Token policies: fields `domain`, `subname`, `type` (each string or `null` = wildcard) and `perm_write` (default false). Tokens with no policies are privileged; with at least one policy they are restricted. A default policy (all `null`) must exist before more specific ones and cannot be removed while others exist. Most specific match wins, priority order (domain,subname,type) → (domain,subname,null) → (domain,null,type) → (domain,null,null) → (null,subname,type) → (null,subname,null) → (null,null,type) → default. Wildcard subnames are not expanded — [deSEC tokens](https://desec.readthedocs.io/en/latest/auth/tokens.html)
- Caveat: "All tokens can read any RRset in the account, regardless of policy"; restricted tokens cannot retrieve account info; a restricted token that also has `perm_manage_tokens` can remove its own restrictions — [deSEC tokens](https://desec.readthedocs.io/en/latest/auth/tokens.html)
- Rate limits (sliding window, per account unless noted): `dns_api_cheap` reads 10/s, 50/min; `dns_api_expensive` 10/s, 300/min, 1000/h; `dns_api_per_domain_expensive` RRset writes per domain 2/s, 15/min, 100/h, 300/day; `dyndns` 2 per 2 min per domain; `user` 2000/day; 429 with `Retry-After` — [deSEC rate limits](https://desec.readthedocs.io/en/latest/rate-limits.html)

**Hetzner (API docs: https://docs.hetzner.cloud/reference/cloud#dns)**
- Old DNS Console/API timeline (Hetzner FAQ, via search snippet): 10 November 2025 creation of new zones in DNS Console & DNS API no longer possible; April 2026 automatic migration of remaining zones into the Hetzner Console; May 2026 shutdown of the old DNS Console & DNS API — [Hetzner DNS beta FAQ (now 404)](https://docs.hetzner.com/networking/dns/faq/beta); [Hetzner news: DNS beta](https://www.hetzner.com/de/news/dns-beta/)
- Shutdown confirmed: "Hetzner shut down the legacy DNS Console API (`dns.hetzner.com`) in May 2026" and octodns-hetzner 3.0.0 (2026-10-28) removed the `dnsapi` backend — [octodns-hetzner README/CHANGELOG](https://github.com/octodns/octodns-hetzner)
- Cloud API DNS: Hetzner changelog lists "manage DNS zones via the Hetzner Cloud API" dated Oct 07 (2025) with official integrations hcloud CLI, hcloud-go, hcloud-python, Terraform, Ansible, external-dns and cert-manager (via search snippet) — [Hetzner Cloud changelog](https://docs.hetzner.cloud/changelog)
- "Tokens created in the old DNS Console do not work with the new Cloud API"; "As API tokens are scoped per project, you can restrict access to specific zones by placing them in separate projects"; optional zone protection and RRSet change protection; integration renames: acme.sh `dns_hetzner` → `dns_hetznercloud`, DNSControl `HETZNER` → `HETZNER_V2`; migration is one-way and the zone is locked during migration — [Hetzner: features and differences](https://docs.hetzner.com/networking/dns/migration-to-hetzner-console/features-and-differences/)
- Token permissions: "Read" = GET only; "Read & Write" = GET, DELETE, PUT, POST — [Hetzner: generating an API token](https://docs.hetzner.com/cloud/api/getting-started/generating-api-token)
- Rate limit: default 3600 requests per hour per project, 429 when exceeded, recovers ~1/s; each token is bound to the project it was created in (via search snippet) — [Hetzner Cloud API reference](https://docs.hetzner.cloud/reference/cloud)
- DNSControl HETZNER_V2 caveats: root NS records cannot be removed; SOA cannot be changed via API — [DNSControl HETZNER_V2](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/hetznerv2.md)

**INWX (API docs: https://www.inwx.de/en/help/apidoc, redirects to account.inwx.de)**
- "DomRobot XML-RPC, JSON-RPC API"; methods include `account.login`, `account.unlock`, `account.addrole`/`getroles`/`removerole`, `nameserver.createRecord`/`updateRecord`/`deleteRecord`, and `dnssec.*` (enablednssec, adddnskey, listkeys, ...) — [INWX API doc index](https://account.inwx.de/en/help/apidoc)
- 2FA interplay: clients pass the TOTP shared secret (lego `INWX_SHARED_SECRET`; DNSControl `totp-key`) and call `account.unlock`; TOTP codes cannot be reused so only one login per 30 s; DNSControl recommends "sub-account - with specific permission sets - dedicated for API access with two-factor authentication disabled"; anyone with the credentials file "will have *full* access to your INWX account" — [DNSControl INWX](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/inwx.md); [lego INWX](https://github.com/go-acme/lego/blob/master/providers/dns/inwx/inwx.toml)
- INWX markets its DNS API with "role-based access control and an IP whitelist set up through support" and "Real-time changes without delay" — [INWX Anycast DNS](https://www.inwx.ch/en/hosting/anycast-dns)
- INWX enforces RFC 7505: mixing null MX and regular MX fails with error 2308 — [DNSControl INWX](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/inwx.md)
- Sandbox (OTE) supported (lego `INWX_SANDBOX`; DNSControl `sandbox`) — [lego INWX](https://github.com/go-acme/lego/blob/master/providers/dns/inwx/inwx.toml)

**Netcup (API docs: https://ccp.netcup.net/run/webservice/servers/endpoint.php and https://www.netcup.com/en/helpcenter/documentation/domain/our-api)**
- Legacy CCP API: SOAP endpoint, `?WSDL`, and JSON at `?JSON`; `login(customernumber, apikey, apipassword)` returns `apisessionid`; functions `infoDnsZone`, `infoDnsRecords`, `updateDnsRecords`, `updateDnsZone`; DNSSEC can be enabled "every 24 hours"; with DNSSEC the zone is re-signed "after a few minutes"; zone TTL recommended 3600–172800 — [netcup CCP API endpoint docs](https://ccp.netcup.net/run/webservice/servers/endpoint.php)
- Keys created in CCP under Master Data > API, several allowed and individually deletable; one API password per customer account, generated by netcup, regenerating invalidates the old one; sessions expire after 15 minutes of inactivity; no rate limits stated; no scoping described — [netcup: our API](https://www.netcup.com/en/helpcenter/documentation/domain/our-api) (page updated 2026-09-30)
- New: "With the new netcup API, you can now automatically manage DNS records for your CloudDNS domains via the API"; Legacy API info applies to older domains — [netcup: our API](https://www.netcup.com/en/helpcenter/documentation/domain/our-api)
- DNSControl NETCUP caveats: no per-record TTL ("will always show a TTL of 0"), NS records not supported — [DNSControl NETCUP](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/netcup.md)

**Gandi (API docs: https://api.gandi.net/docs/livedns/, auth: https://api.gandi.net/docs/authentication/)**
- PATs: tied to one organization; access to whole organization or selected products; permissions per product family; expiration mandatory: 7, 30, 60, 90 days or 1 year; shown once; Bearer header; API keys "now deprecated" — [Gandi PAT docs](https://docs.gandi.net/en/managing_an_organization/organizations/personal_access_token.html)
- Needed permission for DNS: "Manage domain name technical configurations", which implies "See and renew domain names"; scope can be limited "to a select number of products (domain names)"; optional `sharing_id` to scope calls to an organization — [DNSControl GANDI_V5](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/gandiv5.md)
- Rate limit: 30 requests every 2 seconds, stated for the classic API, higher limits on request (via search snippet) — [Gandi reseller FAQ](https://docs.gandi.net/de/reseller/faq/index.html)

### Inferences
- Pi token recipe on deSEC: create a token with no `perm_*` flags; add default policy (`domain=null, subname=null, type=null, perm_write=false`); add policy (`domain=<the .net zone>, subname=_acme-challenge, type=TXT, perm_write=true`); optionally `max_unused_period` (e.g. 120 days) and `allowed_subnets` (only useful with a stable public IP). The token can still read the .com zone's records, which are public anyway. This matches the "write only `_acme-challenge` TXT" requirement exactly.
- Hetzner: put the .net zone alone in its own project and give the Pi a Read & Write token for that project; it can then rewrite all .net records but cannot touch the .com. RRSet change protection is a guard against accidents, not a security boundary (a write token can presumably lift it; not verified).
- Gandi: a PAT limited to the .net domain with "Manage domain name technical configurations" is zone-scoped but also grants "See and renew domain names", and the 1-year max lifetime forces yearly rotation on the Pi.
- INWX and netcup credentials on a Pi are effectively whole-account credentials (INWX can be narrowed with a sub-account/role whose granularity I could not verify). A common workaround for any of these is CNAME-delegating `_acme-challenge` to a deSEC zone, so only a deSEC token sits on the Pi.

### Gaps
- Hetzner: whether tokens support expiry or IP allow-lists (not on the token page); exact official shutdown date in May 2026 (no official page found; the beta FAQ URL now 404s).
- INWX: which permissions a sub-account role can be limited to (per domain? DNS-only?), IP whitelist details, API rate limits.
- Netcup: rate limits; whether the new netcup API offers scoped tokens; whether lego/acme.sh/certbot netcup plugins (all built on the legacy CCP API) work for CloudDNS-migrated domains.
- Gandi: LiveDNS-specific rate limits; IP restrictions; read-only PATs.

## 4. ACME DNS-01 client support (lego, acme.sh, certbot, Caddy, Traefik)

### Takeaway
All five are supported by lego and acme.sh, have a certbot plugin (all third-party to certbot; deSEC's is published by deSEC itself), and have a caddy-dns module. Hetzner users must use the new Cloud-API variants (`dns_hetznercloud`, lego `hetzner` now pointing at the Cloud API).

### Cited Findings
| Provider | lego code (credentials; default propagation timeout / poll / TTL) | acme.sh script | certbot plugin (PyPI, latest) | Caddy module |
|---|---|---|---|---|
| deSEC | `desec` (`DESEC_TOKEN`; 120 s / 4 s / TTL 3600) — [lego desec](https://github.com/go-acme/lego/blob/master/providers/dns/desec/desec.toml) | `dns_desec.sh` — [acme.sh dnsapi](https://github.com/acmesh-official/acme.sh/tree/master/dnsapi) | `certbot-dns-desec` 1.3.2 (2025-08-30), repo desec-io — [PyPI](https://pypi.org/project/certbot-dns-desec/) | `caddy-dns/desec` (pushed 2026-11-29) — [GitHub](https://github.com/caddy-dns/desec) |
| Hetzner | `hetzner` (`HETZNER_API_TOKEN`; 60 s / 2 s / TTL 120; API link = Cloud API DNS) — [lego hetzner](https://github.com/go-acme/lego/blob/master/providers/dns/hetzner/hetzner.toml) | `dns_hetznercloud.sh` (old `dns_hetzner` renamed) — [acme.sh dnsapi](https://github.com/acmesh-official/acme.sh/tree/master/dnsapi); [Hetzner differences](https://docs.hetzner.com/networking/dns/migration-to-hetzner-console/features-and-differences/) | `certbot-dns-hetzner-cloud` 1.1.0 (2026-10-20) — [PyPI](https://pypi.org/project/certbot-dns-hetzner-cloud/); also `certbot-dns-hetzner` 4.0.0 (2026-04-20) — [PyPI](https://pypi.org/project/certbot-dns-hetzner/) | `caddy-dns/hetzner` (pushed 2026-05-28) — [GitHub](https://github.com/caddy-dns/hetzner) |
| INWX | `inwx` (`INWX_USERNAME`, `INWX_PASSWORD`, optional `INWX_SHARED_SECRET`; 360 s / 2 s / TTL 300) — [lego inwx](https://github.com/go-acme/lego/blob/master/providers/dns/inwx/inwx.toml) | `dns_inwx.sh` — [acme.sh dnsapi](https://github.com/acmesh-official/acme.sh/tree/master/dnsapi) | `certbot-dns-inwx` 3.0.3 (2025-06-06), oGGy990 — [PyPI](https://pypi.org/project/certbot-dns-inwx/) | `caddy-dns/inwx` (pushed 2025-11-27) — [GitHub](https://github.com/caddy-dns/inwx) |
| Netcup | `netcup` (`NETCUP_CUSTOMER_NUMBER`, `NETCUP_API_KEY`, `NETCUP_API_PASSWORD`; 900 s / 30 s) — [lego netcup](https://github.com/go-acme/lego/blob/master/providers/dns/netcup/netcup.toml) | `dns_netcup.sh` — [acme.sh dnsapi](https://github.com/acmesh-official/acme.sh/tree/master/dnsapi) | `certbot-dns-netcup` 2.1.0 (2026-10-15), coldfix — [PyPI](https://pypi.org/project/certbot-dns-netcup/) | `caddy-dns/netcup` (pushed 2025-06-11) — [GitHub](https://github.com/caddy-dns/netcup) |
| Gandi | `gandiv5` (`GANDIV5_PERSONAL_ACCESS_TOKEN`; `GANDIV5_API_KEY` deprecated; 1200 s / 20 s / TTL 300) — [lego gandiv5](https://github.com/go-acme/lego/blob/master/providers/dns/gandiv5/gandiv5.toml) | `dns_gandi_livedns.sh` — [acme.sh dnsapi](https://github.com/acmesh-official/acme.sh/tree/master/dnsapi) | `certbot-plugin-gandi` 1.5.2 (2025-02-25), obynio — [PyPI](https://pypi.org/project/certbot-plugin-gandi/) | `caddy-dns/gandi` (pushed 2026-10-13) — [GitHub](https://github.com/caddy-dns/gandi) |

- Netcup ACME experience (anecdotal/plugin docs): certbot-dns-netcup recommends propagation ≥ 900 s; caddy-dns/netcup example uses `propagation_delay 600s`, `propagation_timeout 900s`; Caddy forum users report failures and timeouts up to 1800 s — [certbot-dns-netcup PyPI](https://pypi.org/project/certbot-dns-netcup); [caddy-dns/netcup](https://github.com/caddy-dns/netcup); [Caddy forum thread](https://caddy.community/t/dns-01-challenge-failing-with-netcup-dns-plugin/16652)
- lego's older `gandi` code (classic API key, 2400 s timeout) still exists alongside `gandiv5` — [lego gandi](https://github.com/go-acme/lego/blob/master/providers/dns/gandi/gandi.toml)

### Inferences
- Traefik's ACME DNS providers are implemented by lego, so the lego codes above should apply to Traefik as well (not verified against Traefik's docs in this pass).
- The lego default propagation timeouts are a reasonable proxy for real-world API-to-authoritative latency: Hetzner (60 s) and deSEC (120 s) are fast; INWX moderate (360 s); Gandi (1200 s) and netcup (900 s) slow.
- certbot plugins for Hetzner: `certbot-dns-hetzner-cloud` is explicitly for the Cloud API; whether `certbot-dns-hetzner` 4.0.0 switched to the Cloud API was not verified.

### Gaps
- Whether the netcup plugins support netcup's new CloudDNS API.
- Whether caddy-dns/hetzner (last push 2026-05-28) uses the Cloud API.
- Traefik provider names not checked directly.

## 5. Infrastructure-as-code: Terraform/OpenTofu, OctoDNS, DNSControl

### Takeaway
Hetzner (official partner Terraform provider with DNS, official-org OctoDNS provider) and INWX (Terraform provider published by INWX's own GitHub org, DNSControl as both DNS and registrar) are best covered. deSEC has community Terraform/OctoDNS plus DNSControl. Gandi's Terraform provider has had no release since January 2024. Netcup has only DNSControl and small unofficial Terraform repos.

### Cited Findings
- Terraform registry (queried 2026-12-04 via registry API):
  - `hetznercloud/hcloud` 1.71.0, published 2026-12-02, tier "partner" — [registry](https://registry.terraform.io/providers/hetznercloud/hcloud); Terraform is among the official integrations for Cloud API DNS (via search snippet) — [Hetzner changelog](https://docs.hetzner.cloud/changelog)
  - Legacy DNS-Console providers: `timohirt/hetznerdns` 2.2.0 (2022-10-15) and `germanbrew/hetznerdns` 3.5.0 (2025-10-24), community — [registry timohirt](https://registry.terraform.io/providers/timohirt/hetznerdns); [registry germanbrew](https://registry.terraform.io/providers/germanbrew/hetznerdns)
  - `inwx/inwx` 1.7.1, published 2026-09-01, tier "community", source github.com/inwx/terraform-provider-inwx — [registry](https://registry.terraform.io/providers/inwx/inwx)
  - `Valodim/desec` 0.6.1, published 2025-05-12, community — [registry](https://registry.terraform.io/providers/Valodim/desec)
  - `go-gandi/gandi` 2.3.0, published 2024-01-09, community — [registry](https://registry.terraform.io/providers/go-gandi/gandi)
  - Netcup: no registry hit; GitHub repos such as `rixlhq/terraform-provider-netcup` (12 stars, pushed 2026-12-03) exist — [GitHub search](https://github.com/search?q=terraform-provider-netcup&type=repositories)
- OctoDNS:
  - `octodns/octodns-hetzner` 3.0.0 (2026-10-28): Cloud API only via `hcloud`; 2.0.0 (2026-02-12) added the hcloud backend plus DS/TLSA/PTR — [octodns-hetzner](https://github.com/octodns/octodns-hetzner)
  - `octodns/octodns-gandi` (octodns org, pushed 2026-11-18) — [GitHub](https://github.com/octodns/octodns-gandi)
  - `rootshell-labs/octodns-desec` (community, pushed 2026-11-01, `pip install octodns-desec`) — [GitHub](https://github.com/rootshell-labs/octodns-desec)
  - `fjaeckel/octodns-inwx` (community, 1 star, pushed 2026-11-25, uses DomRobot XML-RPC) — [GitHub](https://github.com/fjaeckel/octodns-inwx)
  - Netcup: no OctoDNS provider found.
- DNSControl (none has "official support"; contributor maintainers listed): DESEC (DNS only; AUTODNSSEC ✅; create-domains ✅), GANDI_V5 (DNS + registrar; AUTODNSSEC ❌; create-domains ❌), HETZNER_V2 (DNS only; AUTODNSSEC ❌; create-domains ✅), INWX (DNS + registrar; AUTODNSSEC ✅; create-domains ✅), NETCUP (DNS only; dual-host ❌, create-domains ❌, get-zones ❌, AUTODNSSEC ❌) — [DNSControl provider index](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/index.md)
- deSEC rate limit affects IaC: "deSEC enforces a daily limit of 300 RRset creation/deletion/modification per domain" — [DNSControl DESEC](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/desec.md)

### Inferences
- For a two-zone personal setup, DNSControl is the one tool that covers all five providers; deSEC and INWX are the strongest combination in it (both support AUTODNSSEC; INWX also manages registrar NS delegation).
- The `go-gandi/gandi` Terraform provider looks stale (no release in almost three years); treat it as possibly unmaintained.
- Legacy `hetznerdns` Terraform providers targeted the shut-down DNS Console API and are likely broken for migrated zones unless they added Cloud API support (not verified).

### Gaps
- OpenTofu registry availability was not checked separately (the OpenTofu registry generally mirrors these providers, but unverified).
- Whether the hcloud Terraform provider's DNS resources are GA or beta, and their exact resource names, were not confirmed.
- Scope of the unofficial netcup Terraform repos (CCP DNS vs. server/SCP API) unverified.

## 6. DNSSEC: zone signing and registrar DS acceptance

### Takeaway
deSEC (always-on automatic signing), INWX (activatable, CDS/CDNSKEY) and Gandi LiveDNS (automatic) sign zones; netcup can enable DNSSEC on its zones; Hetzner's DNS does not sign zones. INWX, netcup and Gandi as registrars accept manual DNSSEC data for external nameservers; Hetzner as registrar is unknown.

### Cited Findings
- deSEC: domains return a `keys` array with DNSKEY and DS (SHA-256 and SHA-384 digests); `managed` flag marks deSEC-managed keys; "The parent zone should publish the combined DS records, usually through the registrar" — [deSEC domain management](https://desec.readthedocs.io/en/latest/dns/domains.html); CDS records are published and queryable (`dig +short @ns1.desec.io example.com CDS`) — [DNSControl DESEC](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/desec.md)
- Hetzner: Hetzner Console FAQ "Currently, Hetzner Console does not include support for DNSSEC" and DS-record doc says Hetzner only offers DS records, no DNSKEY (via search snippet) — [Hetzner DS record doc](https://docs.hetzner.com/de/networking/dns/record-types/ds-record/); a June 2026 comparison also says Hetzner does not offer DNSSEC — [RespawnHost](https://respawnhost.com/en/domains/)
- INWX: DNSSEC "Can be activated directly in the INWX Control Panel" with CDS/CDNSKEY records provided (automatic sync depends on the parent registry) — [INWX Anycast DNS](https://www.inwx.ch/en/hosting/anycast-dns); automatic DNSSEC only for domains on INWX nameservers, manual setup for external nameservers (via search snippet) — [INWX KB nameserver](https://kb.inwx.com/en-us/3-nameserver); API methods `dnssec.adddnskey`, `dnssec.enablednssec` etc. — [INWX API doc](https://account.inwx.de/en/help/apidoc)
- Netcup: `dnssecstatus` boolean per zone, enable possible every 24 hours, re-sign after a few minutes — [netcup CCP API](https://ccp.netcup.net/run/webservice/servers/endpoint.php); with external nameservers, "The zone must be correctly signed by your nameserver before you can send the information to the registrar", entering public key, flags and algorithm from the DNS provider — [netcup own nameserver](https://www.netcup.com/en/helpcenter/documentation/domain/own-nameserver); a deSEC forum thread reports netcup DNSSEC problems for some users (anecdotal) — [talk.desec.io](https://talk.desec.io/t/netcup-the-domain-is-not-is-not-managed-by-nameserver-ns1-desec-io/662)
- Gandi: enabling DNSSEC on LiveDNS is automatic; the DNSSEC menu only appears with LiveDNS nameservers; with external nameservers DNSSEC can be activated manually (via search snippet) — [Gandi DNSSEC docs](https://docs.gandi.net/en/domain_names/advanced_users/dnssec.html)

### Inferences
- deSEC as DNS host plus INWX/Gandi/netcup as registrar is a workable DNSSEC chain (deSEC exposes DNSKEY as well as DS, which matters for netcup's key-based form). Hetzner DNS hosting means no DNSSEC for the mail domain.
- deSEC's domain limit growing with securely delegated domains means DNSSEC delegation is effectively expected at deSEC.

### Gaps
- Whether Hetzner's Domain Registration Robot accepts DS/DNSKEY for .com/.net.
- Whether Gandi's manual DNSSEC form takes DS or DNSKEY data.

## 7. Long TXT (DKIM), CAA, minimum TTL, propagation speed for DNS-01

### Takeaway
All five support CAA and TXT. Minimum TTL: Hetzner 60 s, INWX 300 s, deSEC server-set (historically 3600 s, sample 900 s), netcup no per-record TTL, Gandi not documented (lego defaults to 300 s). For DNS-01 speed, Hetzner and deSEC are fast, INWX claims real-time, netcup needs 10–15 min and Gandi's lego default allows 20 min.

### Cited Findings
- CAA and TXT supported by DESEC, GANDI_V5, HETZNER_V2, INWX, NETCUP in DNSControl's record-type matrix — [DNSControl provider index](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/index.md); Hetzner Console record types include CAA, TXT, TLSA, HTTPS, SVCB, DS — [Hetzner differences](https://docs.hetzner.com/networking/dns/migration-to-hetzner-console/features-and-differences/)
- Hetzner record value up to 4096 characters; TTL at least 60 s — [Hetzner DNS overview](https://docs.hetzner.com/networking/dns/overview)
- INWX: default TTL 3600, cannot be set below 300 (via search snippet) — [INWX KB: can I change the TTL](https://kb.inwx.com/en-us/3-nameserver/120-can-i-change-the-ttl)
- deSEC: `minimum_ttl` is read-only and "set automatically by the server"; sample shows 900; lower values require an exception request — [deSEC domain management](https://desec.readthedocs.io/en/latest/dns/domains.html); forum history of a 3600 s minimum, and a 2025 report of a new dedyn.io domain with `minimum_ttl` 60 (anecdotal) — [talk.desec.io TTL range](https://talk.desec.io/t/are-there-any-plans-to-increase-the-ttl-range/266); [libdns/desec PR](https://gh.r-mj.com/libdns/desec/pull/10); max TTL 86400 — [deSEC RRsets](https://desec.readthedocs.io/en/latest/dns/rrsets.html)
- Netcup: no per-record TTL — [DNSControl NETCUP](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/netcup.md); changes "are usually updated within about 10 minutes" — [netcup DNS settings](https://www.netcup.com/en/helpcenter/documentation/domain/dns-settings)
- Propagation defaults in lego (proxy for observed latency): Hetzner 60 s, deSEC 120 s, INWX 360 s, netcup 900 s, Gandi v5 1200 s — [lego providers](https://github.com/go-acme/lego/tree/master/providers/dns)
- INWX claims "Real-time changes without delay" — [INWX Anycast DNS](https://www.inwx.ch/en/hosting/anycast-dns)
- A deSEC forum thread is titled "Inconsistent propagation between authoritative nameservers during ACME DNS-01 challenge" (not read; anecdotal) — [talk.desec.io](https://talk.desec.io/t/inconsistent-propagation-between-authoritative-nameservers-during-acme-dns-01-challenge/1790)

### Inferences
- A 2048-bit DKIM key (~410 characters of base64) fits Hetzner's 4096-character value limit; how each provider splits it into 255-byte strings was not documented on the pages read.
- deSEC's 3600 s-class minimum TTL is harmless for ACME TXT records (the validator queries authoritative servers) but matters if LAN A records need fast changes.

### Gaps
- Long TXT handling (automatic splitting into multiple strings vs. manual quoting) for INWX, netcup, Gandi and deSEC: not documented in sources found.
- Gandi LiveDNS minimum TTL: not found (lego default 300 s suggests 300 is accepted).

## 8. Notable 2025–2026 changes

### Takeaway
The biggest changes: Hetzner retired its old DNS Console and API in May 2026 (new Cloud API, new tokens, renamed integrations), netcup is migrating domains to "CloudDNS" with a new API (legacy CCP DNS API for older domains), and Gandi has kept renewal prices high after the Your.Online merger and had a multi-day outage in March 2025.

### Cited Findings
- Hetzner: new zones blocked 10 Nov 2025, auto-migration April 2026, shutdown May 2026 (via search snippet) — [Hetzner DNS beta FAQ](https://docs.hetzner.com/networking/dns/faq/beta); shutdown confirmed — [octodns-hetzner](https://github.com/octodns/octodns-hetzner); a Proxmox forum thread covers the ACME plugin break — [Proxmox forum](https://forum.proxmox.com/threads/acme-plugin-hetzner-dns-console-is-moving-to-the-hetzner-console.174363)
- Netcup: "gradually transitioning new registrations to CloudDNS"; "Existing domains will be migrated to the new system gradually"; new DNSSEC tab and Nameserver Sets; page last updated 5 November 2026 — [netcup CloudDNS](https://www.netcup.com/en/helpcenter/documentation/domain/cloud-dns); new netcup API manages CloudDNS records — [netcup: our API](https://www.netcup.com/en/helpcenter/documentation/domain/our-api)
- Gandi: merged with Total Webhosting Solutions into Your.Online in 2023 with price increases including mailbox fees (via search snippets) — [Domain Incite](https://domainincite.com/tag/gandi); [Tuta blog](https://tuta.com/blog/gandi-removes-free-mail-service); blog post on a ~60% .com renewal increase (undated post; secondary source dates it to an August 2024 price list) — [nkrycek blog](https://nkrycek.mataroa.blog/blog/gandis-com-renewal-price-is-up-60/)
- Gandi outage 8–10 March 2025: "an issue on a specific filer in production that affected multiple API and microservices"; email (SMTP/IMAP/POP3), webmail, hosting and logins affected; one reader said DNS "appeared unaffected" — [The Register, 2025-03-11](https://www.theregister.com/2025/03/11/gandi_domain_registrar_outage/)
- Gandi 2026 incidents (third-party tracker): e.g. .fi domain operations ~1 h on 2026-04-17, .as registrations ~1 day in March 2026 — [isdown Gandi history](https://isdown.app/status/gandi/outage-history) (aggregator)
- Gandi API keys deprecated in favour of PATs — [Gandi PAT docs](https://docs.gandi.net/en/managing_an_organization/organizations/personal_access_token.html)
- INWX: April 2024 price adjustment covered other TLDs (.lu, .biz, ...), not .com/.net (older than 2025) — [INWX price adjustment news](https://inwx.de/en/news/1183/preisanpassung); INWX Terraform provider 1.7.1 released 2026-09-01 — [registry](https://registry.terraform.io/providers/inwx/inwx)
- deSEC: certbot-dns-desec 1.3.2 released 2025-08-30; caddy-dns/desec active (pushed 2026-11-29) — [PyPI](https://pypi.org/project/certbot-dns-desec/); [GitHub](https://github.com/caddy-dns/desec)

### Inferences
- Netcup is a moving target for automation in 2026–2027: existing ACME/IaC tooling targets the legacy CCP API, and domains are being moved to CloudDNS, so a new netcup customer could land on CloudDNS with immature tooling.
- Hetzner's migration is complete, so its tooling (lego, acme.sh `dns_hetznercloud`, octodns 3.x, DNSControl HETZNER_V2, hcloud Terraform) should now be stable on the Cloud API.

### Gaps
- No official Gandi 2025–2026 price-change announcement was found.
- No 2025–2026 incident reports found for INWX, deSEC or netcup DNS in this pass (absence of evidence, not evidence of absence).
- Official Hetzner page with the exact May 2026 shutdown date was not found.
