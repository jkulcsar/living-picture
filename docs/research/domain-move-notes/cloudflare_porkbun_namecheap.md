# Cloudflare (Registrar + DNS) vs Porkbun vs Namecheap: registrar and DNS host for a .com (Google Workspace mail) and a .net (LAN A records + ACME DNS-01 from a Raspberry Pi)

Research date: 2026-12-04. All prices are USD unless stated. "Checked" dates are when the source was read or the date the source itself states. Anything dated before 2025 is flagged as possibly outdated.

Context used throughout: the .com carries MX/SPF/DKIM/DMARC for Google Workspace; the .net will carry private-address A records plus `_acme-challenge` TXT records written by a Raspberry Pi for a wildcard Let's Encrypt certificate. The question is which provider gives the cheapest, safest automation.

## 1. Registrar: .com/.net prices (registration, renewal, inbound transfer), at-cost model, ICANN fee, VAT for a Swiss private customer, WHOIS privacy, registrar lock, 2FA

### Takeaway
Cloudflare is cheapest (at cost: .com $11.17, .net $11.86 as of 2026-12-04, transfer the same and including a 1-year extension), Porkbun is about $0.65/yr more (.com $11.81, .net $12.52, same price for registration, renewal and transfer), and Namecheap is far more expensive at renewal (.com ~$20.18, .net ~$18.78, per a Porkbun-run comparison). Both Verisign TLDs are going up: .com wholesale rose on 2026-11-01, and .net wholesale rises on 2027-03-01, which affects all three. Whether any of them charges Swiss VAT (8.1%) to a private customer could not be confirmed.

### Cited Findings

**Price table (USD, per year, checked 2026-12-04)**

| | .com reg | .com renew | .com transfer | .net reg | .net renew | .net transfer |
|---|---|---|---|---|---|---|
| Cloudflare | 11.17 | 11.17 | at cost (see below) | 11.86 | 11.86 | at cost |
| Porkbun | 11.81 | 11.81 | 11.81 | 12.52 | 12.52 | 12.52 |
| Namecheap | 12.28 | 20.18 | not found | 12.68 | 18.78 | not found |

- Porkbun's own public pricing endpoint returned, on 2026-12-04: .com registration/renewal/transfer $11.81/$11.81/$11.81; .net $12.52/$12.52/$12.52. It also lists coupons: `AWESOMENESS` ($1 off, first year only, 1 per user) on registration and `EXODUS` ($1 off, not first-year-only, up to 100 per user) on transfers — [Porkbun pricing API](https://api.porkbun.com/api/json/v3/pricing/get)
- Porkbun's competitor cost calculator (competitor prices sourced from tldes.com, "last checked 2026-12-04"): .com Cloudflare $11.17/$11.17 (5-yr $55.85), Porkbun $11.81/$11.81 ($59.05), Namecheap $12.28 first year / $20.18 renewal ($93.00); .net Cloudflare $11.86/$11.86 ($59.30), Porkbun $12.52/$12.52 ($62.60), Namecheap $12.68/$18.78 ($87.80). Excludes taxes and transfer prices. Note: this is published by Porkbun, a competitor — [Porkbun calculator .com](https://porkbun.com/about/domain-cost-calculator/com.txt); [Porkbun calculator .net](https://porkbun.com/about/domain-cost-calculator/net.txt)
- tldes.com (price tracker, "updated 30 minutes ago" on 2026-12-04) lists Cloudflare as the cheapest .com at $11.17 and the cheapest .net at $11.86 — [tldes .com](https://tldes.com/com); [tldes .net](https://tldes.com/net)
- Conflict: cfdomainpricing.com (an unofficial Cloudflare price mirror) still showed .com at $10.46 with data `updatedAt 2026-10-13`, i.e. before the 2026-11-01 Verisign increase; it shows .net at $11.86 (same date) — [cfdomainpricing.com](https://cfdomainpricing.com/); [prices.json](https://cfdomainpricing.com/prices.json)
- Namecheap promotional first-year .com prices seen on 2026-12-04: $6.68 (new customers, 1 domain, promo code) and $9.18 (limited, until 2026-12-05); .net promo from $11.18 — [tldes .com](https://tldes.com/com); [tldes .net](https://tldes.com/net). Older third-party readings of Namecheap .com renewal: $18.48 (PriceWorld, read 2026-06-15; FrontDesk Review, Sept 2026), i.e. before the Verisign increase — [PriceWorld](https://priceworld.com/domains/namecheap/); [FrontDesk Review](https://frontdeskreview.com/software/domain-registrars/namecheap/)
- Namecheap announced registry-driven price increases for .xyz, .monster, .quest and other TLDs effective 2026-08-25 (the snippet seen does not show .com/.net) — [Namecheap blog](https://www.namecheap.com/blog/price-increase-for-xyz-monster-quest-and-more-domains/)

**Wholesale (registry) price changes behind these numbers**
- Verisign raised the .com wholesale fee from $10.26 to $10.97, effective 2026-11-01 (announced with Q1 2026 results on 2026-04-23). The registry agreement allows up to 7% more in each of 2027, 2028 and 2029 (allowed, not certain); 2025 had no increase — [Verisign Q1 2026 release](https://investor.verisign.com/news-releases/news-release-details/verisign-reports-first-quarter-2026-results); [Domain Name Wire 2026-04-23](https://domainnamewire.com/2026/04/23/breaking-verisign-raising-wholesale-com-prices/)
- Verisign will raise the .net wholesale price by 10%, from $10.91 to $12.00, effective 2027-03-01 (announced 2026-08-27). Customers also pay about $0.20 in ICANN fees plus any registrar markup, and "renewing before March 1, 2027 can keep the old price for up to ten years" — [Domain Name Wire 2026-08-27](https://domainnamewire.com/2026/08/27/verisign-announces-net-price-increase/)
- An antitrust lawsuit naming Verisign and ICANN over .com pricing was reported in September 2026 (it alleges a rise from $7.85 to $10.26 since 2021). Seen only in search-result summaries, not read in full — [Finimize](https://finimize.com/content/vrsn-asset-snapshot)

**Cloudflare Registrar model**
- At cost: "you pay the registry and ICANN list price with no markup"; renewals at cost; up to 10 years of renewal; auto-renew tried about 30 days before expiry; "All renewals are final" (no refunds) — [Cloudflare Registrar FAQ](https://developers.cloudflare.com/registrar/faq/)
- Transfers: "Cloudflare domains are at-cost with no markup fees. Most transfers include a one-year extension from your current expiration date." You are billed when you enter the auth code — [Cloudflare Registrar docs (llms-full)](https://developers.cloudflare.com/registrar/llms-full.txt); [FAQ](https://developers.cloudflare.com/registrar/faq/)
- Transfer-in prerequisite: the domain must first be added to Cloudflare and be active on a full setup (Cloudflare authoritative DNS) before an auth code can be entered — [Cloudflare Registrar docs (llms-full)](https://developers.cloudflare.com/registrar/llms-full.txt)
- WHOIS: "Cloudflare Registrar also offers redacted WHOIS information by default"; personal information is "redacted when permitted by the registry" — [Cloudflare Registrar docs (llms-full)](https://developers.cloudflare.com/registrar/llms-full.txt); free WHOIS privacy for .com is also stated on [Cloudflare .com product page](https://www.cloudflare.com/application-services/products/registrar/buy-com-domains)
- Locks: a 60-day transfer lock after a registrant-contact change (opt-out checkbox before accepting); a 30-day lock after moving the domain between Cloudflare accounts; administrative locks for legal, abuse or payment reasons; an optional "Domain Protection Service" — [Cloudflare Registrar FAQ](https://developers.cloudflare.com/registrar/faq/); [Registrar docs (llms-full)](https://developers.cloudflare.com/registrar/llms-full.txt)

**Porkbun registrar features**
- WHOIS privacy is enabled automatically on new registrations where the TLD supports it (an account default that can be overridden); no separate privacy price appears in the pricing endpoint — [Porkbun API full reference](https://porkbun.com/llms-full.txt); [Porkbun pricing API](https://api.porkbun.com/api/json/v3/pricing/get)
- Registrar lock: the domain objects expose `securityLock`. A changelog entry admits that domains registered through the API had not actually been transfer-locked at the registry ("dead code"); this is now fixed and new API registrations come back with `clientTransferProhibited` — [Porkbun API full reference, changelog](https://porkbun.com/llms-full.txt)
- 2FA: the account supports TOTP and email-based 2FA (as described in the partner login endpoint). API keys work whether or not account 2FA is enabled — [Porkbun API full reference](https://porkbun.com/llms-full.txt); [Porkbun API overview](https://porkbun.com/api/json/v3/documentation)

**VAT / tax for a Swiss private customer**
- Cloudflare's sales-tax page has sections for the US, Russia, Singapore, Taiwan, Canada, Malaysia, South Africa, India and Kenya, but none for Switzerland — [Cloudflare sales tax](https://developers.cloudflare.com/billing/understand/sales-tax/)
- Namecheap: "We do not supply VAT documentation as we do not tax any domain purchases or value added services" (updated Dec 2023; possibly outdated) — [Namecheap KB: VAT](https://www.namecheap.com/support/knowledgebase/article.aspx/9204/7/do-you-include-vat-in-your-prices/)
- Swiss rule: foreign businesses selling to Swiss customers must register for Swiss VAT once their worldwide taxable turnover exceeds CHF 100,000 a year — [Stripe Tax: Switzerland](https://docs.stripe.com/tax/supported-countries/europe/switzerland). The standard rate is 8.1% — [DigitalOcean Switzerland tax](https://docs.digitalocean.com/platform/billing/taxes/che/)

### Inferences
- Cloudflare's .com at $11.17 equals the new $10.97 wholesale plus the $0.20 ICANN fee, which is consistent with at-cost pricing. The $10.46 on cfdomainpricing.com is stale (it is the old $10.26 + $0.20).
- Cloudflare's .net at $11.86 is $0.95 above the $10.91 wholesale. That is consistent with $10.91 + $0.75 (a .net registry-level ICANN fee, from my background knowledge, not verified here) + $0.20 ICANN fee. If that holds, at-cost .net goes to about $12.95 from 2027-03-01.
- Porkbun's markup over Cloudflare is about $0.64 (.com) and $0.66 (.net) per year. For two domains that is about $1.30/yr. Using the transfer coupon (`EXODUS`, $1 off) roughly offsets one year.
- Namecheap costs about $7–9/yr more per domain at renewal than the other two. Over 5 years that is about $65–70 more for the pair.
- Renewing the .net for several years before 2027-03-01 (at any of the three) locks in the $10.91 wholesale price.
- A transfer of a gTLD adds one year at the gaining registrar, so the transfer price is effectively one year's renewal at every provider.

### Gaps
- Namecheap's own inbound-transfer prices for .com/.net and its official list renewal price: namecheap.com returned HTTP 403 to automated fetches. The figures above come from a Porkbun-published comparison sourced from tldes.com.
- Whether Cloudflare, Porkbun or Namecheap actually adds 8.1% Swiss VAT at checkout for a Swiss private individual: no primary source found. Check at checkout or on an invoice.
- Porkbun VAT treatment: nothing found.
- Cloudflare and Namecheap 2FA methods (TOTP, WebAuthn/passkeys) were not verified in this session. Namecheap's WHOIS privacy (believed free "Withheld for Privacy") and its registrar-lock UI were not verified either.

## 2. DNS hosting: cost, registrar-to-DNS coupling, exit implications, limits

### Takeaway
Cloudflare Registrar forces Cloudflare DNS: no third-party nameservers. To leave Cloudflare DNS later you must transfer the domain to another registrar first. Porkbun and Namecheap let you point the domain at any nameservers. Porkbun can also move a domain's DNS to your own Cloudflare account via OAuth. All three include basic DNS at no extra cost. Cloudflare's free-plan record quota for new zones is 200 records, which is ample here.

### Cited Findings
- "All domains on Cloudflare Registrar use Cloudflare nameservers"; third-party nameservers are not possible. Business/Enterprise can use custom Cloudflare-branded nameservers, and subdomains can be delegated elsewhere. Otherwise "you must move the domain to another registrar" — [Cloudflare Registrar FAQ](https://developers.cloudflare.com/registrar/faq/)
- "Cloudflare Registrar requires your domain to use Cloudflare for authoritative DNS (full setup). You cannot use another DNS provider while registered with Cloudflare" — [Cloudflare Registrar docs (llms-full)](https://developers.cloudflare.com/registrar/llms-full.txt). The DNS docs repeat that a Cloudflare Registrar domain "must remain on Cloudflare nameservers"; to use another DNS provider "you will have to transfer your domain from Cloudflare" — [Cloudflare DNS docs (llms-full)](https://developers.cloudflare.com/dns/llms-full.txt)
- Exit constraints: ICANN blocks transfers within 60 days of a registrant-data or registrar change; Cloudflare adds a 60-day lock after registrant-contact changes unless you opt out; DNSSEC must be turned off for an inter-account move — [Cloudflare Registrar FAQ](https://developers.cloudflare.com/registrar/faq/)
- Cloudflare DNS record quota per zone: free zones created on or after 2024-09-01: 200 records (1,000 for older free zones); Pro/Business: 3,500. Batch record changes are available on all plans (Free: 200 records per batch) — [Cloudflare DNS docs (llms-full), "Per-zone quota"](https://developers.cloudflare.com/dns/llms-full.txt)
- Porkbun keeps a zone for every domain in the account even when it is delegated elsewhere; writes to a non-authoritative zone succeed but return a `warnings` string naming the real nameservers. `GET /dns/preflight/{domain}` checks for breaking changes (DNSSEC active during an NS change, SPF over 10 lookups, CNAME exclusivity) — [Porkbun API DNS reference](https://porkbun.com/llms/dns); [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- Porkbun can move a domain's DNS to the customer's own Cloudflare account (`/cloudflare/connect`, OAuth). It then exposes Cloudflare record CRUD through `/cloudflare/*` endpoints, and a rollback endpoint returns the domain to Porkbun DNS — [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- Namecheap DNS limits: 800 records per domain (A, AAAA, ALIAS, CNAME, MX, SRV, TXT, NS and URL records combined) (page updated 2026-04-01) — [Namecheap DNS limits](https://www.namecheap.com/support/knowledgebase/article.aspx/10058/10/namecheap-dns-limits/)
- Namecheap supports Custom DNS (external nameservers) with DS-record management — [Namecheap KB: DNSSEC for Custom DNS](https://www.namecheap.com/support/knowledgebase/article.aspx/9722/2232/managing-dnssec-for-domains-pointed-to-custom-dns)
- Cloudflare's docs say Cloudflare DNS for externally registered domains works by changing nameservers at the registrar to the Cloudflare-assigned ones — [Cloudflare DNS docs (llms-full)](https://developers.cloudflare.com/dns/llms-full.txt)

### Inferences
- A split setup is possible: register at Porkbun or Namecheap and host DNS at Cloudflare (free plan). It keeps Cloudflare's API and token model and keeps the ability to change DNS host without a registrar transfer. The cost is $0.65/yr more (Porkbun) or about $8/yr more (Namecheap) per domain than Cloudflare Registrar. It also means DS records must be entered at the registrar if DNSSEC is used.
- With Cloudflare Registrar + DNS, a later move off Cloudflare DNS is a registrar transfer: an auth code, 5–7 days, a year's renewal at the new registrar, and DNSSEC off first. It is not a quick nameserver switch.

### Gaps
- Porkbun DNS record-count limits per zone: not found.
- Namecheap PremiumDNS price and whether Namecheap FreeDNS (for externally registered domains) still exists: not verified.
- Whether Porkbun DNS can host zones for domains registered elsewhere: not verified.

## 3. API: auth model, token scoping, IP allow-lists, rate limits, prerequisites, docs

### Takeaway
None of the three can scope a credential to a single record or RRset such as `_acme-challenge`. The finest grain is per zone (Cloudflare) or per domain (Porkbun).
- **Cloudflare** has the most mature tokens: per-zone, read or edit per permission group, client-IP filtering and expiry.
- **Porkbun** now (API v3.120) has comparable per-key controls: domain allowlist, a `dns`-only permission scope, and an IPv4/IPv6 CIDR allowlist. It also needs a per-domain API opt-in.
- **Namecheap** has one account-wide key with no documented scoping, an IPv4-only whitelist and an eligibility gate ($50 balance or spend, or 20 domains). Its `setHosts` rewrites the whole zone on every change. That makes it the weakest choice for a Pi-held credential, especially on a domain carrying mail records.

### Cited Findings

**Cloudflare**
- Tokens are built from policies (Account/User/Zone) with resource rules selecting specific accounts or zones. Permissions are Read or Edit per permission group. Example: Zone DNS Read for a single zone. Optional "Client IP Address Filtering" and "Token expiration". No per-record or per-subdomain scoping is mentioned — [Cloudflare: create API token](https://developers.cloudflare.com/fundamentals/api/get-started/create-token/)
- New tokens use a scannable `cfut_` prefix. Account-owned tokens (service tokens not tied to a user) exist alongside user tokens, but only work with endpoints in a compatibility matrix — [Cloudflare: create API token](https://developers.cloudflare.com/fundamentals/api/get-started/create-token/)
- Rate limits: 1,200 requests per 5 minutes per user, cumulative across dashboard, keys and tokens (exceeding blocks all calls for 5 minutes with HTTP 429); 200 req/s per IP; 50 user tokens per user; 500 account tokens per account — [Cloudflare API limits](https://developers.cloudflare.com/fundamentals/api/reference/limits/)
- lego's recommended least-privilege setup for Cloudflare: a `Zone / Zone / Read` token (`CF_ZONE_API_TOKEN`) plus a `Zone / DNS / Edit` token scoped to the zones the host manages (`CF_DNS_API_TOKEN`). The Global API Key "allows Lego to read and change everything" — [lego Cloudflare provider source](https://github.com/go-acme/lego/blob/master/providers/dns/cloudflare/cloudflare.toml); [lego docs](https://go-acme.github.io/lego/dns/cloudflare/)
- Registrar API (beta, blog published 2026-04-15): search, availability/price check and registration only. Renewals, transfers and contact updates are "future work". Premium domains need explicit fee acknowledgement. Reachable via the Cloudflare MCP — [Cloudflare blog: Registrar API beta](https://blog.cloudflare.com/registrar-api-beta). The docs mention a 100-domain-per-account cap across dashboard and API registrations and a separate sandbox — [Cloudflare Registrar API docs](https://developers.cloudflare.com/registrar/registrar-api/)
- API docs: [Cloudflare API reference](https://developers.cloudflare.com/api/)

**Porkbun (API v3.120 as of 2026-12-04)**
- Auth: `X-API-Key` + `X-Secret-API-Key` headers (or `apikey`/`secretapikey` in the JSON body); Bearer token also accepted on GET — [Porkbun DNS API reference](https://porkbun.com/llms/dns)
- Per-key restrictions, configured at porkbun.com/account/api:
  - **Source IP allowlist:** IPv4 and IPv6, bare or CIDR; other IPs get 403 `IP_NOT_ALLOWED`.
  - **Target domain allowlist:** exact match; "Subdomains inside DNS records are scoped under the parent domain, which is what gets checked".
  - **Permissions:** `read` (always included), `dns` (DNS records, URL forwarding), `domains` (nameservers, contacts, auto-renew, glue, DNSSEC, transfer settings…), `email`, `hosting`, `purchase`, `funding`, `account`. UI presets are "Read-only" and "Manage, but no purchases".

  Each DNS endpoint documents its needed scope (`read` for retrieve, `dns` for create/edit/delete) — [Porkbun API full reference, "API key restrictions"](https://porkbun.com/llms-full.txt); [Porkbun DNS API reference](https://porkbun.com/llms/dns)
- Per-domain API opt-in: a domain not opted in returns `API_ACCESS_DISABLED`. Only the account holder can enable it, per domain or for all domains, in account settings. As of v3.116 this also applies to the `/cloudflare/*` endpoints (a breaking change) — [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- Rate limits: a general per-API-key budget of 20 requests per 2 seconds, plus a per-account budget, reported in `X-RateLimit-*` headers. It is "not being enforced yet" (`X-RateLimit-Mode: observe`), and enforcement "will be announced". Per-operation limits apply, e.g. availability checks at 10 per 10 seconds per account. 429 responses carry `Retry-After` — [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- Other automation features: `Idempotency-Key` (24 h replay), `dryRun` on writes, webhooks (`dns.record.created/updated/deleted`, `domain.expiring`, etc.), sandbox keys (`pk1_sb_`) with fake credit, `X-API-Version` header. The URL stays at `/v3` and minor versions are backward-compatible. DNS edits by ID or by name+type, and dated zone restore points — [Porkbun API overview](https://porkbun.com/api/json/v3/documentation); [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- `api-ipv4.porkbun.com` forces IPv4 (mentioned for `/ping`) — [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- API docs: [overview](https://porkbun.com/api/json/v3/documentation), [OpenAPI spec](https://porkbun.com/api/json/v3/spec), [full reference](https://porkbun.com/llms-full.txt)

**Namecheap**
- Eligibility for production API access: at least 20 domains, or at least $50 account balance, or at least $50 spent in the last 2 years, or any SSL purchase. Otherwise contact support (API FAQ updated 2026-11-30) — [Namecheap API FAQ](https://www.namecheap.com/support/knowledgebase/article.aspx/9739/63/api-faq/)
- At least one IP must be whitelisted before the API works; "Only IPv4 addresses can be used" — [Namecheap API FAQ](https://www.namecheap.com/support/knowledgebase/article.aspx/9739/63/api-faq/)
- Rate limits: 50/min, 700/hour, 8,000/day across the whole key — [Namecheap API FAQ](https://www.namecheap.com/support/knowledgebase/article.aspx/9739/63/api-faq/)
- No read-only or scoped keys are documented on the FAQ page — [Namecheap API FAQ](https://www.namecheap.com/support/knowledgebase/article.aspx/9739/63/api-faq/)
- Whole-zone rewrite: acme.sh's Namecheap plugin warns: "Due to Namecheap's API limitation all the records of your domain will be read and re applied, make sure to have a backup of your records" — [acme.sh dns_namecheap.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_namecheap.sh)
- lego calls the requirements "opaque" (its note on the thresholds dates from 2020-08) — [lego Namecheap provider source](https://github.com/go-acme/lego/blob/master/providers/dns/namecheap/namecheap.toml)
- Anecdotal: a web search summary attributed to a user the remark that, after enabling the API, they had to "keep an eye on your IP and potentially whitelist another IP every ~60 days". The exact originating page was not confirmed; candidates in the results were the ncheap crate README and a lemm.ee thread — [ncheap README](https://docs.rs/crate/ncheap/0.8.0/source/README.md); [lemm.ee thread](https://lemm.ee/post/16098009/6612645) (anecdotal, unverified attribution)
- API docs: [Namecheap API intro](https://www.namecheap.com/support/api/intro/), [API methods](https://www.namecheap.com/support/api/methods.aspx) (both return 403 to automated fetches)

### Inferences
- Pi blast radius: put only the .net zone in reach of the Pi.
  - Cloudflare: a token with `Zone:DNS:Edit` + `Zone:Zone:Read` on the .net zone only, a client-IP filter and an expiry date.
  - Porkbun: a key with domain allowlist = the .net only, permission `dns` only, and an IP allowlist.

  Either way a leaked key cannot touch the .com mail records, but it can rewrite any record in the .net zone (including the LAN A records).
- To get closer to "only `_acme-challenge`" on any provider: CNAME `_acme-challenge.<name>` to a name in a separate, throwaway zone (or an acme-dns instance) and give the Pi credentials only for that zone. lego, acme.sh and certbot follow CNAMEs for DNS-01. This is standard ACME practice, not provider-specific, and not verified here per client.
- Namecheap is a poor fit for the Pi:
  - The single key can manage the whole account, including the .com.
  - It needs an IPv4 whitelist that breaks when a residential IP changes.
  - The account must meet the $50/20-domain gate (two domains at about $12–20 each will not reach $50 spent unless paid up front for several years).
  - `setHosts` rewrites every record in the zone each time, so a bug or race during renewal can damage other records.
- Porkbun's IPv6 CIDR support allows the allowlist to target a stable delegated IPv6 prefix, if the home ISP provides one. Cloudflare's IP filter supports this too per general knowledge (not verified in this session).
- Porkbun's API changelog shows rapid iteration (v3.6x to v3.120 within the period covered), with some breaking changes despite the backward-compatibility promise (e.g. the `/cloudflare/*` opt-in). Automation code should watch `X-API-Version`.

### Gaps
- Cloudflare's IP-filter details (CIDR/IPv6/deny-list) were not shown on the page read. Cloudflare's DNS-record create/edit endpoint-level rate limits beyond the global 1,200/5 min were not checked.
- Dates of Porkbun changelog versions (the changelog is undated). Exactly when per-key scopes and domain allowlists arrived is unknown, though they are present at v3.120.
- Namecheap: whether API keys can be made read-only or IP-restricted beyond the whitelist; the maximum number of whitelisted IPs.

## 4. ACME DNS-01 client support (lego, acme.sh, certbot, Caddy, Traefik)

### Takeaway
All three are supported by lego and acme.sh. Cloudflare has the best ecosystem: an official certbot plugin and the most popular Caddy module. Porkbun has actively maintained third-party certbot and Caddy plugins. Namecheap's certbot plugin has not been updated since 2022, and every client inherits Namecheap's whole-zone rewrite and IPv4-whitelist issues.

### Cited Findings

| Client | Cloudflare | Porkbun | Namecheap |
|---|---|---|---|
| lego provider code | `cloudflare` (since v0.3.0; `CF_DNS_API_TOKEN`, `CF_ZONE_API_TOKEN`) | `porkbun` (since v4.4.0) | `namecheap` (since v0.3.0; `NAMECHEAP_API_USER`, `NAMECHEAP_API_KEY`, `NAMECHEAP_SANDBOX`; default TXT TTL 120 s, propagation timeout 3600 s) |
| acme.sh dnsapi | `dns_cf` (`CF_Token`, `CF_Account_ID`, `CF_Zone_ID`) | `dns_porkbun` (`PORKBUN_API_KEY`, `PORKBUN_SECRET_API_KEY`; creates TXT with ttl 120) | `dns_namecheap` (`NAMECHEAP_API_KEY`, `NAMECHEAP_USERNAME`, `NAMECHEAP_SOURCEIP`; rewrites all records) |
| certbot | `certbot-dns-cloudflare` — official, v5.10.0 (2026-11-10) | `certbot-dns-porkbun` — third-party (infinityofspace), v0.11.0 (2025-10-07) | `certbot-dns-namecheap` — third-party (knoxell), v1.0.0 (2022-10-08, stale) |
| Caddy module | `caddy-dns/cloudflare` (last push 2026-03-23, ~1,050 stars) | `caddy-dns/porkbun` (last push 2025-05-09) | `caddy-dns/namecheap` (last push 2025-12-03) |

Sources:
- lego: [Cloudflare](https://go-acme.github.io/lego/dns/cloudflare/) / [source](https://github.com/go-acme/lego/blob/master/providers/dns/cloudflare/cloudflare.toml); [Porkbun](https://go-acme.github.io/lego/dns/porkbun/) / [source](https://github.com/go-acme/lego/blob/master/providers/dns/porkbun/porkbun.toml); [Namecheap](https://go-acme.github.io/lego/dns/namecheap/) / [source](https://github.com/go-acme/lego/blob/master/providers/dns/namecheap/namecheap.toml)
- acme.sh: [dns_cf.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_cf.sh); [dns_porkbun.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_porkbun.sh); [dns_namecheap.sh](https://github.com/acmesh-official/acme.sh/blob/master/dnsapi/dns_namecheap.sh); [acme.sh dnsapi wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi)
- certbot (PyPI release dates read 2026-12-04): [certbot-dns-cloudflare](https://pypi.org/project/certbot-dns-cloudflare/); [certbot-dns-porkbun](https://pypi.org/project/certbot-dns-porkbun/) / [GitHub](https://github.com/infinityofspace/certbot_dns_porkbun); [certbot-dns-namecheap](https://pypi.org/project/certbot-dns-namecheap/) / [GitHub](https://github.com/knoxell/certbot-dns-namecheap)
- Caddy (GitHub API, read 2026-12-04): [caddy-dns/cloudflare](https://github.com/caddy-dns/cloudflare); [caddy-dns/porkbun](https://github.com/caddy-dns/porkbun); [caddy-dns/namecheap](https://github.com/caddy-dns/namecheap)

### Inferences
- Traefik's ACME DNS challenge uses lego providers, so `cloudflare`, `porkbun` and `namecheap` should all work in Traefik under those codes. This is from general knowledge; Traefik's docs were not read in this session.
- On a Raspberry Pi, lego (a single static Go binary) or acme.sh (shell) are the lightest options and both support all three providers. Porkbun's 600-second minimum TTL (section 7) does not slow ACME validation, because Let's Encrypt queries authoritative servers. The clients' 120-second TTL request will probably be raised to the account minimum.

### Gaps
- Traefik provider list not verified directly.
- The certbot third-party plugin list on certbot's docs site was not read; the plugin data comes from PyPI.

## 5. Infrastructure-as-code: Terraform/OpenTofu, OctoDNS, DNSControl

### Takeaway
- **Cloudflare:** first-class everywhere: official Terraform/OpenTofu provider, an OctoDNS provider in the octodns org, and a DNSControl provider with "official support".
- **Namecheap:** an official-namespace Terraform provider and a community DNSControl provider (DNS + registrar), but no live OctoDNS provider.
- **Porkbun:** community-only: several Terraform providers (none official; the once-popular one is archived), a recently active community OctoDNS provider, and a community DNSControl provider (DNS + registrar) with no named maintainer.

### Cited Findings
- Terraform/OpenTofu:
  - `cloudflare/cloudflare` is official; the repo was last pushed 2026-11-30 (~1,365 stars). In the OpenTofu registry, `opentofu/cloudflare` and `hashicorp/cloudflare` are aliases of `cloudflare/cloudflare` — [GitHub repo](https://github.com/cloudflare/terraform-provider-cloudflare); [OpenTofu registry index](https://api.opentofu.org/registry/docs/providers/index.json)
  - `namecheap/namecheap` is in Namecheap's own GitHub org; last pushed 2026-12-03 (~173 stars). Namecheap's KB documents it. `namecheap/spaceship` also exists — [GitHub repo](https://github.com/namecheap/terraform-provider-namecheap); [Namecheap KB](https://namecheap.com/support/knowledgebase/article.aspx/10502/2208/namecheap-terraform-provider); [OpenTofu registry index](https://api.opentofu.org/registry/docs/providers/index.json)
  - Porkbun has community providers only:
    - `jianyuan/porkbun` (last push 2026-11-26)
    - `marcfrederick/porkbun` (2026-09-01)
    - `vitvio/porkbun` (2026-09-10)
    - `kyswtn/porkbun` (2025-01-17)
    - `cullenmcdermott/porkbun`, archived (last push 2025-02-21)

    [jianyuan](https://github.com/jianyuan/terraform-provider-porkbun); [vitvio](https://github.com/vitvio/terraform-provider-porkbun); [kyswtn](https://github.com/kyswtn/terraform-provider-porkbun); [marcfrederick](https://github.com/marcfrederick/terraform-provider-porkbun); [cullenmcdermott (archived)](https://github.com/cullenmcdermott/terraform-provider-porkbun); [OpenTofu registry index](https://api.opentofu.org/registry/docs/providers/index.json)
- OctoDNS:
  - Cloudflare: `octodns/octodns-cloudflare` (in the octodns org; last push 2026-11-18) — [GitHub](https://github.com/octodns/octodns-cloudflare)
  - Porkbun: community `major/octodns-porkbun` (last push 2026-12-01) and `loganlinn/octodns-porkbun` (2024-09-08, possibly stale) — [major/octodns-porkbun](https://github.com/major/octodns-porkbun); [loganlinn/octodns-porkbun](https://github.com/loganlinn/octodns-porkbun)
  - Namecheap: only `solvaholic/octodns-namecheap`, archived (last push 2022-01-29) — [GitHub](https://github.com/solvaholic/octodns-namecheap)
- DNSControl provider matrix (read 2026-12-04):
  - `CLOUDFLAREAPI`: official support yes, DNS provider yes, registrar no; AUTODNSSEC no.
  - `NAMECHEAP`: official support no, DNS provider yes, registrar yes; AUTODNSSEC no.
  - `PORKBUN`: official support no, DNS provider yes, registrar yes; AUTODNSSEC no.
  - Maintainers: CLOUDFLAREAPI by GitHub user "tresni", NAMECHEAP by "willpower232". No maintainer is listed for PORKBUN.
  - All three support CAA in DNSControl's record-type lists.

  [DNSControl provider index](https://docs.dnscontrol.org/provider/index) ([source](https://github.com/StackExchange/dnscontrol/blob/main/documentation/provider/index.md))

### Inferences
- For a two-zone hobby setup, DNSControl is the lowest-friction way to keep both zones in git: one JS file, and it supports all three. Cloudflare is the only one with "official" (integration-tested) support.
- DNSControl's "registrar" support for Porkbun and Namecheap means it can also manage nameserver delegation there. For Cloudflare Registrar this is moot, because nameservers are fixed.
- Choosing Porkbun means relying on small community IaC projects. The archived `cullenmcdermott` provider shows the churn risk.

### Gaps
- Cloudflare Terraform provider v5 (a 2025 rewrite with breaking resource changes, from background knowledge): its migration status and stability were not verified in this session.
- No independent assessment of the Namecheap Terraform provider's handling of `setHosts` whole-zone semantics.

## 6. DNSSEC: zone signing by each DNS service; DS acceptance for external DNS

### Takeaway
All three DNS services can sign zones with a one-click toggle. Porkbun and Namecheap, as registrars, accept DS records for external DNS hosts: Porkbun through the UI and API, Namecheap through the UI. Cloudflare Registrar does not need that, because it is always on Cloudflare DNS. If registrar and DNS host are split (e.g. Porkbun registrar + Cloudflare DNS), DS records go in at the registrar.

### Cited Findings
- Cloudflare: "Cloudflare Registrar offers one-click DNSSEC activation… free to all Cloudflare customers" (Configuration > Enable DNSSEC); DNSSEC can be re-enabled after a transfer — [Cloudflare Registrar docs (llms-full)](https://developers.cloudflare.com/registrar/llms-full.txt); "free one-click DNSSEC" — [Cloudflare .com page](https://www.cloudflare.com/application-services/products/registrar/buy-com-domains)
- Porkbun:
  - Zones on Porkbun nameservers: a "Porkbun DNSSEC" toggle in domain Details creates the DNSSEC record. The KB article is titled "How to enable Porkbun's Cloudflare DNSSEC" (updated 2026-09-02) — [Porkbun KB 216](https://kb.porkbun.com/article/216-how-to-enable-porkbuns-cloudflare-dnssec)
  - External nameservers: a separate guide covers DS entry — [Porkbun KB 93](https://kb.porkbun.com/article/93-how-to-install-dnssec)
  - API: `/dns/getDnssecRecords`, `/dns/createDnssecRecord` (keyTag, alg, digestType, digest; validated per registry against algorithms deprecated by RFC 9904/9905/9906) and `/dns/deleteDnssecRecord`. DS-type records within the zone are allowed for delegating subdomains with DNSSEC — [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- Namecheap:
  - BasicDNS/PremiumDNS: a DNSSEC toggle in Advanced DNS, set "automatically", taking about 60 min (updated 2025-01-16) — [Namecheap KB 9723](https://namecheap.com/support/knowledgebase/article.aspx/9723/2232/managing-dnssec-for-domains-pointed-to-premium-or-basicdns/)
  - Custom DNS: DS records can be added after enabling DNSSEC — [Namecheap KB 9722](https://www.namecheap.com/support/knowledgebase/article.aspx/9722/2232/managing-dnssec-for-domains-pointed-to-custom-dns)
  - Not supported on Namecheap Shared/Reseller hosting nameservers, nor on PremiumDNS for domains not registered at Namecheap — [Namecheap KB 9718](https://www.namecheap.com/support/knowledgebase/article.aspx/9718/2232/nameservers-and-tlds-supportedunsupported-by-dnssec)

### Inferences
- The title of Porkbun KB 216 suggests Porkbun's authoritative DNS/DNSSEC runs on Cloudflare infrastructure. This is unconfirmed. If true, a Cloudflare network outage could affect Porkbun-hosted zones too.
- Porkbun's `/dns/preflight` "dnssec-active" blocker addresses the classic failure: changing nameservers while DS records are still published takes the domain dark. This matters during the ChangeIP exit. If ChangeIP has DNSSEC on, remove the DS record and wait out its TTL before switching.

### Gaps
- Which algorithm Cloudflare, Porkbun and Namecheap sign with (e.g. ECDSA P-256 / alg 13) was not checked.
- Whether ChangeIP currently publishes DS records for the domains is outside this note's scope.

## 7. Long TXT records (2048-bit DKIM), CAA, minimum TTL

### Takeaway
All three handle CAA. Cloudflare and Namecheap explicitly handle long TXT values: Cloudflare splits them into 255-character strings automatically, and Namecheap accepts up to 2,500 characters in the TXT value and supports 2048-bit DKIM. Minimum TTL is 60 s at Cloudflare (non-Enterprise), "typically 600 s" at Porkbun, and was not found for Namecheap.

### Cited Findings
- Cloudflare TXT: a TXT record is made of character strings of at most 255 characters each; longer values "must be split into multiple strings", which Cloudflare does; SPF/DKIM/DMARC receivers concatenate them — [Cloudflare DNS docs (llms-full), TXT FAQ](https://developers.cloudflare.com/dns/llms-full.txt)
- Cloudflare TTL: DNS-only records take 60 s (non-Enterprise) or 30 s (Enterprise) up to 1 day; "Auto" = 300 s — [Cloudflare DNS docs (llms-full), TTL](https://developers.cloudflare.com/dns/llms-full.txt)
- Cloudflare CAA: listed among CLOUDFLAREAPI's supported record types — [DNSControl provider index](https://docs.dnscontrol.org/provider/index)
- Porkbun TTL: "Minimum is determined by account settings (typically 600). Defaults to the account minimum if omitted or 0" — [Porkbun DNS API reference](https://porkbun.com/llms/dns)
- Porkbun record types include A, AAAA, CNAME, MX, TXT, SRV, CAA, ALIAS; SMIMEA and OPENPGPKEY were added in a 2026-era API version; DS records can be added inside the zone — [Porkbun API overview](https://porkbun.com/api/json/v3/documentation); [Porkbun API full reference](https://porkbun.com/llms-full.txt)
- Namecheap: TXT Value up to 2,500 symbols, TXT Host up to 60; CAA supported; 800 records per domain (updated 2026-04-01) — [Namecheap DNS limits](https://www.namecheap.com/support/knowledgebase/article.aspx/10058/10/namecheap-dns-limits/)
- Namecheap 2048-bit DKIM: can be pasted as one TXT value (October 2024; possibly outdated) — [Spam Resource](https://www.spamresource.com/2024/10/tiny-tip-tuesday-namecheap-supports.html). Namecheap's TXT/DKIM how-to — [Namecheap KB 317](https://www.namecheap.com/support/knowledgebase/article/317/2237/how-to-create-txt-records/)

### Inferences
- Google Workspace's 2048-bit DKIM TXT (about 410 characters) should work at Cloudflare and Namecheap as pasted. At Porkbun, nothing indicates a problem, but the exact TXT length limit was not confirmed.
- Porkbun's 600-second minimum TTL is a mild drawback for LAN A records that might change. It does not matter for ACME.

### Gaps
- Porkbun's maximum TXT value length and how it handles values over 255 characters (auto-split vs. requiring quoted strings): not found.
- Namecheap's minimum TTL: not found on the pages read.
- Cloudflare's maximum TXT content length: not confirmed in this session.

## 8. Notable 2025–2026 changes: prices, API changes/deprecations, outages, acquisitions, policies

### Takeaway
- **Prices:** registry-driven increases hit everyone: .com +7% from 2026-11-01, .net +10% from 2027-03-01, and .org on 2026-06-01.
- **Cloudflare:** launched a Registrar API beta (2026-04) and moved to a scannable token format. It had several dashboard/API outages (2025-09-12, plus 2026 incidents, including a 2026-02-20 BYOIP/BGP outage).
- **Porkbun:** shipped a fast-moving v3 API with per-key scopes, webhooks and Cloudflare-account integration, and passed 4 million domains (2026-08). It also fixed a bug that had left newly registered API domains unlocked.
- **Namecheap:** had a roughly 15-hour outage on 2026-08-13 (DNS management down, resolution up). No API changes were found.

### Cited Findings
- Verisign .com: $10.26 to $10.97 from 2026-11-01; up to 7% per year allowed for 2027–2029 — [Verisign Q1 2026](https://investor.verisign.com/news-releases/news-release-details/verisign-reports-first-quarter-2026-results); [DNW 2026-04-23](https://domainnamewire.com/2026/04/23/breaking-verisign-raising-wholesale-com-prices/)
- Verisign .net: $10.91 to $12.00 from 2027-03-01 — [DNW 2026-08-27](https://domainnamewire.com/2026/08/27/verisign-announces-net-price-increase/)
- .org registry price increase effective 2026-06-01 (Porkbun's .org was expected to go from $10.74 to about $13–14) — [webhosting.today 2026-03-16](https://webhosting.today/2026/03/16/org-domain-prices-are-going-up-on-june-1)
- Cloudflare Registrar API beta (2026-04-15; search/check/register only) — [Cloudflare blog](https://blog.cloudflare.com/registrar-api-beta)
- Cloudflare API tokens now use the `cfut_` prefix (date not given) — [Cloudflare docs](https://developers.cloudflare.com/fundamentals/api/get-started/create-token/)
- Cloudflare dashboard and API outage on 2025-09-12 (root cause in the Tenant Service API) — [Cloudflare blog post-mortem](https://blog.cloudflare.com/deep-dive-into-cloudflares-sept-12-dashboard-and-api-outage/)
- Cloudflare outage on 2026-02-20 affecting BYOIP customers (BGP; the 1.1.1.1 resolver was not affected) — [Cloudflare blog](https://blog.cloudflare.com/cloudflare-outage-february-20-2026/)
- Third-party status trackers list further 2026 Cloudflare dashboard/API incidents (e.g. 2026-03-11 about 3 h, 2026-11-20 EU-region 31 min, 2026-11-26 about 2 h 13 min) and a DNS Records API incident where record create/update calls failed (date unclear). These are aggregator data, not verified against cloudflarestatus.com — [isdown 702736](https://isdown.app/status/cloudflare/incidents/702736-cloudflare-dashboard-and-api-errors); [isdown 692099](https://isdown.app/status/cloudflare/incidents/692099-cloudflare-dashboard-and-cloudflare-api-service-issues-in-eu-region)
- Porkbun:
  - API v3.120. Changelog items: per-key IP/domain restrictions; permission scopes (`read`, `dns`, `domains`, …); domain-limited key requests; the breaking change enforcing API opt-in on `/cloudflare/*` (v3.116); a general rate-limit budget in observe mode; `/dns/preflight`; webhooks; SMIMEA/OPENPGPKEY record types; and the fix for API-registered domains not being registry-locked — [Porkbun API full reference, changelog](https://porkbun.com/llms-full.txt)
  - Passed 4 million domains under management (announced 2026-08-06) — [Porkbun newsroom](https://porkbun.com/about/newsroom/porkbun-4-million-domains)
  - No acquisition or major outage found in 2025–2026 searches — [Porkbun newsroom](https://porkbun.com/about/newsroom)
- Namecheap:
  - 2026-08-13 outage after a power/cooling failure at its Phoenix datacenter, about 15 hours to full repair. DNS management was unavailable, but DNS resolution stayed up. Sources disagree on the cause (cooling vs. a storm) — [TechRadar](https://techradar.com/pro/we-failed-you-today-namecheap-down-for-several-hours-after-a-data-center-cooling-failure-leaving-customers-furious); [StatusCake](https://www.statuscake.com/?p=191411); [Namecheap blog](https://www.namecheap.com/blog/namecheap-service-outage-update/)
  - Later 2026 incidents were hosting/EasyWP-related, plus planned sandbox/production network maintenance on 2026-08-25/26 — [Namecheap status updates](https://www.namecheap.com/status-updates/?p=103069)
  - API FAQ updated 2026-11-30 (eligibility rules unchanged from what lego recorded in 2020) — [Namecheap API FAQ](https://www.namecheap.com/support/knowledgebase/article.aspx/9739/63/api-faq/)

### Inferences
- Price risk is symmetric across the three, because all pass through Verisign's increases. Cloudflare's at-cost model is the only one where no markup can be added at renewal. Porkbun's markup has been small and flat (about $0.65), and Namecheap's renewal premium is large.
- The Cloudflare outages mostly hit the dashboard and API, not authoritative DNS answers. For the Pi, that means a failed renewal attempt that should be retried, not a mail outage. Certificate renewal has about 30 days of slack, so this is low risk.
- Porkbun's API is evolving fast and is aimed at AI-agent automation (MCP server, Claude/ChatGPT connectors, scoped keys). That is good for the Pi use case, but expect churn. The changelog shows real bugs found and fixed (registry lock, read-only key writing files).

### Gaps
- Cloudflare's large outages of 2025-11-18 and 2025-12-05 (from background knowledge) were not re-verified in this session.
- No primary source found on Namecheap API deprecations, or on Namecheap/Porkbun ownership changes, in 2025–2026.
- No Hacker News or Reddit threads were reviewed for real-world API experience; anecdotal evidence is limited to the single Namecheap IP-whitelist report above.
