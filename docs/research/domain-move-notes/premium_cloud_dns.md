# Premium / cloud registrars and DNS hosts: DNSimple, AWS Route 53 (+ Route 53 Domains), Google Cloud DNS (+ Cloud Domains, Google Domains to Squarespace), Bunny DNS

Research date: 2026-12-04. Unless stated otherwise, every price below was read from the live official page on 2026-12-04 and is in USD, excluding tax. Scenario: one .com zone carrying Google Workspace mail (MX, SPF, DKIM, DMARC), one .net zone with LAN A records plus `_acme-challenge` TXT records written by a Raspberry Pi for a wildcard Let's Encrypt certificate. Private individual in Switzerland, moving away from ChangeIP. All examples use example.com / example.net.

## 1. Registrar: .com/.net registration, renewal and inbound transfer prices; WHOIS privacy; registrar lock; 2FA; Swiss VAT

### Takeaway
Only DNSimple and Route 53 Domains can take an inbound transfer of both domains. DNSimple charges $16.70 (.com) and $17.00 (.net) per year; Route 53 charges $16.00 and $17.00 per year (price PDF generated 2026-11-12), plus 8.1% Swiss VAT. Both include free WHOIS privacy and a transfer lock. Google Cloud Domains lists $12/yr for both TLDs but has not accepted transfers in from other registrars since January 2024. Bunny is not a registrar.

### Cited Findings
**DNSimple (registrar)**
- .com: registration $16.70/yr, renewal $16.70/yr, transfer $16.70, restore after expiry $116; "Prices in US dollars." No effective date is shown on the page (read 2026-12-04). — [DNSimple .com TLD page](https://dnsimple.com/tlds/com-domains)
- .net: "Register a .net domain for $17/year, renew for $17 and transfer for $17"; restore $119; USD. — [DNSimple .net TLD page](https://dnsimple.com/tlds/net-domains)
- Conflict: a search-engine snippet of DNSimple's own pages showed .com at $15.50 for registration, renewal and transfer, with restore at $116. The live page fetched 2026-12-04 shows $16.70. The snippet is probably a stale cache, possibly from before the late-2026 Verisign .com wholesale increase. — [search result pointing to dnsimple.com/tlds/com-domains](https://dnsimple.com/tlds/com-domains)
- "Register, transfer, and renew supported domains without a subscription." DNS hosting, by contrast, requires an active subscription (plan). — [DNSimple .com TLD page](https://dnsimple.com/tlds/com-domains)
- "WHOIS privacy is free on .com domains"; the same holds for .net. Transfer lock is supported ("Yes"). DNSSEC is "supported, and DNSimple can manage it for you." — [.com page](https://dnsimple.com/tlds/com-domains), [.net page](https://dnsimple.com/tlds/net-domains)
- Multi-factor authentication and WHOIS privacy are listed as "Included" on every plan, including the free Solo plan. — [DNSimple pricing](https://dnsimple.com/pricing)
- The pricing page says nothing about VAT or taxes. — [DNSimple pricing](https://dnsimple.com/pricing)

**AWS Route 53 Domains**
- Standard price list PDF (the URL still carries a 2014 date stamp, but the file metadata says it was created 2026-11-12): .com registration and renewal $16.00/yr, transfer $16.00 ("Renewed with Transfer"), restoration $62.00, change of ownership $0.00. .net registration and renewal $17.00/yr, transfer $17.00, restoration $62.00. "All charges exclude fees and taxes." "Promotional Credit cannot be used for Amazon Route 53 domain name registration fees." — [Route 53 domain pricing PDF](https://d32ze2gidvkk54.cloudfront.net/Amazon_Route_53_Domain_Registration_Pricing_20140731.pdf)
- The main Route 53 pricing page does not list domain prices. It says pricing "varies by TLD" and offers no volume discounts. — [Route 53 pricing](https://aws.amazon.com/route53/pricing/)
- Privacy protection is "enabled by default for all the contacts" when a domain is registered or transferred in. The registrar is either Amazon Registrar (all contact info hidden by default) or Gandi (everything hidden except organization name). Privacy has to be set the same way for all four contacts. — [Route 53 privacy protection docs](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-privacy-protection.html)
- Transfer lock: "The domain registries for all generic TLDs and many geographic TLDs support locking." It is toggled with "Turn on/off transfer lock" and appears in WHOIS as `clientTransferProhibited`. — [Route 53 domain lock docs](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-lock.html)
- Quota: 20 domains per AWS account for new customers (since March 2021). — [Route 53 quotas](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/DNSLimitations.html)
- Swiss VAT: AWS bills customers with accounts in Switzerland or Liechtenstein 8.1% VAT, effective 1 January 2024, invoiced through the Swiss branch of Amazon Web Services EMEA SARL. Conflict: another AWS help page says Amazon Web Services, Inc. charges the VAT as a non-established supplier. Either way, 8.1% applies. — [AWS tax help: Switzerland](https://aws.amazon.com/tax-help/switzerland)

**Google Cloud Domains / Google Domains / Squarespace**
- Cloud Domains price list (fetched 2026-12-04): ".com $12.00 / 1 year", ".net $12.00 / 1 year". The page also notes: "On September 7, 2023 Squarespace acquired all domain registrations and related customer accounts from Google Domains." There is no free usage, and Cloud Domains billing must be used. — [Cloud Domains pricing](https://cloud.google.com/domains/pricing)
- Transfer-in is deprecated: announced October 19, 2023, effective January 22, 2024. "You can't transfer a registered domain from a third-party domain registrar to Cloud Domains." "Transfer-In of your domain registrations from third-party domain registrars into Cloud Domains isn't possible. You can transfer-out." The page was last updated 2026-12-03, so this still holds. — [Cloud Domains feature deprecations](https://docs.cloud.google.com/domains/docs/deprecations/feature-deprecations)
- The Cloud Domains UI, API and gcloud CLI "continue to be supported", and new registrations remain possible. Registrations made after the migration name Squarespace as registrar of record, with Google Cloud acting as a reseller. — [Cloud Domains FAQ](https://docs.cloud.google.com/domains/docs/faq)
- On domains migrated to Squarespace, contact privacy setting `PRIVATE_CONTACT_DATA` becomes `REDACTED_CONTACT_DATA`. — [Cloud Domains feature deprecations](https://docs.cloud.google.com/domains/docs/deprecations/feature-deprecations)
- Google Cloud for Swiss customers: a Google support page says new accounts in EMEA, Switzerland explicitly included, are automatically set to the Business account type and cannot use Individual. This source is a Workspace billing page and may not apply to Cloud. Switzerland is listed at 8.1% VAT. — [Google support answer](https://support.google.com/a/answer/1231283?hl=da), [Google Cloud VAT overview](https://docs.cloud.google.com/billing/docs/resources/vat-overview)

**Bunny**
- The Bunny DNS pricing page and docs only cover DNS hosting, with no domain registration offering. — [Bunny DNS pricing](https://bunny.net/pricing/dns/)

### Inferences
- Plausible inbound-transfer targets for both domains: DNSimple ($33.70/yr for .com + .net, VAT treatment unknown) and Route 53 Domains ($33.00/yr plus 8.1% VAT, about $35.67/yr). A transfer adds one year of registration at the same price at both registrars.
- Google cannot be the registrar for this move because Cloud Domains no longer accepts inbound transfers. Google would be DNS hosting only (Cloud DNS), with the registrar elsewhere. Bunny is likewise DNS hosting only.
- Route 53 restoration ($62) is much cheaper than DNSimple's ($116/$119). That only matters if a renewal is missed.
- Both registrars price above wholesale-plus-small-margin registrars (for comparison, NameSilo cites Verisign's .com wholesale at about $10.40 in older data). The premium buys API, DNSSEC and IAM integration rather than cheaper renewals. — [NameSilo blog (date unclear, possibly outdated)](https://www.namesilo.com/blog/en/domain-pricing/domain-pricing-registration-vs-renewal-costs)

### Gaps
- DNSimple: whether it charges Swiss VAT to a Swiss private customer was not found on its pricing or TLD pages.
- 2FA for AWS (root/IAM MFA) and Google (Google account 2-Step Verification) are standard platform features, but no page was fetched to confirm them this session. Bunny dashboard 2FA was not verified either.
- The AWS domain price PDF has no explicit "effective from" date; only the file metadata date (2026-11-12) is available.
- No confirmation was found on whether Google Cloud Billing (as opposed to Workspace) allows Individual accounts in Switzerland.

## 2. DNS hosting: cost per zone and per query at tiny scale; free tiers; plan requirements

### Takeaway
For two zones at very low query volume, approximate annual DNS hosting costs are: Google Cloud DNS about $4.80, Bunny $12 (a $1/month platform minimum; zones and queries are free since 2026-06-24), Route 53 about $12 plus pennies for queries, and DNSimple Solo $12. DNSimple's free Solo plan lacks scoped API tokens. Getting them requires Solo Pro at $19/month, about $240/yr with the two zones.

### Cited Findings
**DNSimple (plans as listed 2026-12-04; support article last updated 2026-11-24)**
- Solo: "Free" base fee, 1 user, $0.50 per hosted zone per month, 50,000 queries per zone per month included and then $0.80 per million, 100 records per zone (hard cap: "you can't add records to a zone that is at or above its limit"). Full API access is included; scoped API tokens are not; DNSSEC is included; DNSimple as secondary is not. Email forwarding costs $2 for 1,000 messages/month; there is no SLA. — [DNSimple pricing](https://dnsimple.com/pricing)
- Solo Pro: $19/month, 1 "power user", $0.50/zone/month, 250,000 queries/zone/month included and then $0.70/M, 500 records/zone and then $1/month per extra block of 500. Scoped API tokens, DNSSEC and secondary DNS are included. — [DNSimple pricing](https://dnsimple.com/pricing)
- Teams: $29/month including 1 seat (extra seats $29 each), $0.50/zone, 500,000 queries/zone included and then $0.60/M, 1,000 records/zone, 99% SLA. Enterprise is custom with a 100% SLA. — [DNSimple pricing](https://dnsimple.com/pricing)
- "Solo Pro is billed monthly only." Solo is "No base subscription fee", pay-as-you-go. — [DNSimple Plans (support)](https://support.dnsimple.com/articles/dnsimple-plans/)
- No yearly prices are published. — [DNSimple pricing](https://dnsimple.com/pricing)

**Route 53 (pricing page read 2026-12-04, © 2026)**
- "$0.50 per hosted zone per month for the first 25 hosted zones", then $0.10. "A hosted zone that is deleted within 12 hours of creation is not charged." — [Route 53 pricing](https://aws.amazon.com/route53/pricing/)
- Standard queries cost "$0.40 per million queries (first 1 billion queries per month)". Queries to Alias records pointing at AWS resources are free. Latency queries are $0.60/M and geo queries $0.70/M. — [Route 53 pricing](https://aws.amazon.com/route53/pricing/)
- Default quotas: 500 hosted zones and 10,000 records per hosted zone. More than 10,000 records incurs extra charges. — [Route 53 quotas](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/DNSLimitations.html)

**Google Cloud DNS (pricing page read 2026-12-04)**
- "★Note: There is no free tier for Cloud DNS." The charge is per zone per month "(regardless of whether you use your zone)", plus queries. — [Cloud DNS pricing](https://cloud.google.com/dns/pricing)
- Managed zones: 0–25 zones cost $0.000273973 per hour ($0.20/month), 25–10,000 cost $0.10/month equivalent, and over 10,000 cost $0.03. Billing is "prorated by the percentage of the month they exist… measured by hour." — [Cloud DNS pricing](https://cloud.google.com/dns/pricing)
- Regular queries are $0.40 per 1,000,000 up to 1 billion per month, then $0.20. Billing is proportional: "500,000 queries would be charged $0.20." Routing-policy queries are $0.70/M. Prices apply to public, private and forwarding zones combined. — [Cloud DNS pricing](https://cloud.google.com/dns/pricing)

**Bunny DNS**
- "Manage up to 500 DNS zones completely free"; standard and smart queries are "FREE*", described as "unlimited DNS queries at no cost". A $1 monthly minimum applies "if this is the only product you use." A 14-day trial is available with no card required. — [Bunny DNS pricing](https://bunny.net/pricing/dns/)
- Changelog 2026-06-24, "Bunny DNS is now free": query fees removed, hosting free for up to 500 domains per account, smart records and health monitoring included, and "the $1/month platform minimum still applies." — [Bunny DNS changelog](https://bunny.net/docs/dns/changelog.md)

### Inferences
- Annual DNS-hosting cost for 2 zones with well under 1M queries/month, excluding tax:
  - Cloud DNS: 2 × $0.20 × 12 = $4.80, plus about $0.40 × (millions of queries). Realistically under $6/yr.
  - Route 53: 2 × $0.50 × 12 = $12.00, plus queries at the same $0.40/M. Realistically $12–13/yr. Add 8.1% Swiss VAT.
  - Bunny: $12/yr (the $1/month minimum). Bunny's page does not say whether VAT is added on top.
  - DNSimple Solo: 2 × $0.50 × 12 = $12/yr. The 50k queries per zone per month allowance should cover a personal mail domain plus a LAN-only .net.
  - DNSimple Solo Pro (needed for scoped tokens): $19 × 12 + $12 = $240/yr.
- Combined registrar + DNS, before VAT and DNSSEC:
  - DNSimple Solo: about $45.70/yr.
  - DNSimple Solo Pro: about $273.70/yr.
  - Route 53 + Route 53 Domains: about $45/yr (about $48.65 with 8.1% VAT).
  - Cloud DNS + a third-party registrar: about $5/yr plus that registrar.
  - Bunny + a third-party registrar: $12/yr plus that registrar.
- The 100-record cap on DNSimple Solo is irrelevant at this scale.

### Gaps
- Whether Bunny, DNSimple or Google add Swiss VAT for a Swiss private customer was not found on their pricing pages. Google Cloud lists 8.1% for Switzerland, but the account-type caveat in section 1 applies.
- Not verified this session: whether Route 53 prorates the hosted-zone fee for partial months. The page only mentions the 12-hour rule.

## 3. API: auth model, token scoping (per zone / per record / read-only), rate limits, documentation

### Takeaway
Route 53 has the finest-grained least privilege: IAM conditions can restrict a credential to UPSERT/DELETE of `_acme-challenge.example.net` TXT records in one hosted zone. Google Cloud DNS comes close with IAM Conditions on individual RRsets (`resource.name` ending in `/rrsets/<name>./TXT`). DNSimple scopes only by zone or domain, read-only or full, and only from Solo Pro ($19/month) upwards. Bunny has a full-access account key plus newer "scoped API keys" limited by product, resource, IP and expiry, but its documentation does not show whether a single DNS zone (let alone a record) can be the scope.

### Cited Findings
**Route 53 (AWS IAM, SigV4)**
- Service-specific condition keys for `ChangeResourceRecordSets`:
  - `route53:ChangeResourceRecordSetsNormalizedRecordNames` (multi-valued; lowercase, no trailing dot, other characters as `\NNN` octal escapes, e.g. `\052` for `*`)
  - `route53:ChangeResourceRecordSetsRecordTypes` (uppercase)
  - `route53:ChangeResourceRecordSetsActions` (CREATE / UPSERT / DELETE, uppercase)

  AWS's example combines all three with `ForAllValues:StringEquals` on `arn:aws:route53:::hostedzone/<ID>`. AWS recommends allow-based rather than deny-based policies "due to text normalization that is required." "Route 53 doesn't support tag-based condition keys." — [Route 53 IAM conditions](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/specifying-rrset-conditions.html)
- lego's documented least-privilege production policy: "Write access is limited to a specified hosted zone's DNS TXT records", using `ForAllValues:StringEquals` with `ChangeResourceRecordSetsNormalizedRecordNames = _acme-challenge.example.com` and `RecordTypes = TXT`. It also grants `route53:GetChange`, `route53:ListResourceRecordSets` and `route53:ListHostedZonesByName`. Setting `AWS_HOSTED_ZONE_ID` pins the zone. `AWS_ASSUME_ROLE_ARN`/`AWS_EXTERNAL_ID` support STS AssumeRole, and `AWS_PROFILE` is supported. — [lego route53 provider](https://go-acme.github.io/lego/dns/route53/)
- Rate limits (updated model): the account-level request bucket holds a 50-request burst and refills at 10 requests/second, with the same default per action. Separately, change throughput is a burst of 1,500 record changes refilling at 100 changes/second; an UPSERT costs 2 tokens and CREATE/DELETE cost 1. Throttled calls return HTTP 400 `Throttling` / `Rate exceeded`. A concurrent ChangeResourceRecordSets on the same zone returns `PriorRequestNotComplete`. — [Route 53 throttling](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/throttling-api-requests.html), [Route 53 quotas](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/DNSLimitations.html)
- An AWS blog announced "change-based throttling" and the doubling of the default request rate from 5 to 10 req/s. An older Knowledge Center article still cites 5 req/s, which is outdated. The announcement date was not found. — [AWS Networking blog](https://aws.amazon.com/blogs/networking-and-content-delivery/introducing-change-based-throttling-for-amazon-route-53-apis/), [AWS KC (outdated)](https://www.repost.aws/knowledge-center/route-53-avoid-throttling-errors)
- Request size limits: at most 1,000 ResourceRecord elements and 32,000 characters of `Value` per ChangeResourceRecordSets; UPSERT counts double. — [Route 53 quotas](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/DNSLimitations.html)
- API docs: [Route 53 API reference: ChangeResourceRecordSets](https://docs.aws.amazon.com/Route53/latest/APIReference/API_ChangeResourceRecordSets.html)

**Google Cloud DNS (Google IAM: service accounts / OAuth)**
- IAM can be set at project level (default) or on an individual managed zone, through `setIamPolicy` / `gcloud dns managed-zones set-iam-policy`. — [Cloud DNS roles and permissions](https://docs.cloud.google.com/dns/docs/access-control), [per-zone IAM guide](https://docs.cloud.google.com/dns/docs/zones/iam-per-resource-zones)
- RRset-level IAM Conditions use the attributes `resource.type` (`dns.googleapis.com/ResourceRecordSet`, `dns.googleapis.com/Change`) and `resource.name`. Record name and type sit in the suffix, e.g. `/rrsets/api.example.com./A`, and "resource names in IAM conditions use the numeric managed zone ID".
- Two methods are documented: (1) `roles/dns.admin` with a condition, in permissive mode (`|| resource.type != 'dns.googleapis.com/ResourceRecordSet'`) or restrictive mode; (2) custom roles split into a record-set role and a non-record-set role.
- Limitations: restrictive mode blocks `dns.resourceRecordSets.list` and describing the zone, and gcloud transactions need `--skip-soa-update`.
- The page gives no explicit `_acme-challenge` example. Adapted from its pattern: `resource.name.endsWith('/rrsets/_acme-challenge.example.net./TXT')`.
- — [Cloud DNS per-zone IAM and RRset conditions](https://docs.cloud.google.com/dns/docs/zones/iam-per-resource-zones)
- Zone-level permissions were first introduced as a preview in 2022 (possibly outdated as to status). — [Google Cloud blog](https://cloud.google.com/blog/products/networking/introducing-managed-zone-permissions-for-cloud-dns)
- Quotas: API requests per day are governed per project, and there is a "Write limit for a minute for a region" covering any create/modify/delete of a record. The numeric values were not extracted. The page was last updated 2026-12-03. — [Cloud DNS quotas](https://docs.cloud.google.com/dns/quotas)

**DNSimple (HTTP Basic or OAuth2 bearer tokens)**
- Token types:
  - User token: every account the user can access.
  - Account token: one account. There are two kinds: "classic", which gives full access to every resource in the account, and "scoped".
  - Scoped tokens have access level "read-only or full access". Certificates, domains, registrar and zones "can be restricted to specific resources", and for zones you choose all zones or only selected ones. Individual records cannot be restricted. Scoped tokens limited to specific zones only see those zones in `/zones` and `/domains`.
  - "A classic token is available on every plan." "Creating a scoped token requires the Solo Pro plan or higher." If you downgrade, existing scoped tokens keep working but can't be edited. Expiry is not mentioned.
  - Page last updated 2026-12-02. — [DNSimple API Access Token](https://support.dnsimple.com/articles/api-access-token/)
- Rate limits: "up to 2400 requests per hour" authenticated, 30/hour unauthenticated. Sandbox at `api.sandbox.dnsimple.com`. DNSimple recommends account tokens over user tokens. Scoped account tokens are "available on the Solo Pro, Teams and Enterprise plans." — [DNSimple API v2 docs](https://developer.dnsimple.com/v2/)
- Conflict: for out-of-scope resources, the 2023 launch blog says scoped tokens get a 403, while the API reference describes 404. — [DNSimple blog, scoped access tokens (Nov 2023, possibly outdated)](https://blog.dnsimple.com/2023/11/scoped-access-tokens/)

**Bunny (`AccessKey` header)**
- "Authenticate using the `AccessKey` header with your account API key." — [bunny.net API overview](https://bunny.net/docs/reference/bunnynet-api-overview)
- "Your API key has full access to your account." Regenerating it disables the old key immediately. Storage zones, Stream libraries and databases have their own separate keys. — [bunny.net API keys](https://bunny.net/docs/account/api-keys.md)
- Scoped API keys: a scoped key "is limited to the permissions, resources, and IP addresses you choose, and it expires on a date you set." It uses the same `AccessKey` header and is recommended "for scripts, CI jobs, and integrations." The docs do not say whether DNS zones are a scopable resource, whether read-only access exists, or when the feature was introduced. — [bunny.net API authentication](https://bunny.net/docs/api-reference/authentication.md), [bunny.net API keys](https://bunny.net/docs/account/api-keys)
- The List API Keys endpoint returns a `Roles` field per key. — [List API Keys](https://bunny.net/docs/api-reference/core/api-keys/list-api-keys)
- No rate limits are documented on the API overview page. — [bunny.net API overview](https://bunny.net/docs/reference/bunnynet-api-overview)

### Inferences
- Because the ACME zone (.net) is separate from the mail zone (.com), zone-level scoping already keeps a compromised Pi away from the MX/SPF/DKIM/DMARC records:
  - DNSimple Solo Pro: a scoped token with full access to only the .net zone.
  - Google: an IAM binding on the .net managed zone only.
  - Bunny: possibly, if scoped keys accept a single DNS zone as the resource (unverified).
  - Record-level restriction (Route 53, Google) adds protection for the LAN A records in .net.
- DNSimple Solo (free) offers only a classic account token. Putting it on a Pi would expose the whole account, including registrar operations such as transfers and contact changes. The registrar scope on scoped tokens suggests classic tokens cover registrar endpoints.
- Credential hygiene on the Pi:
  - Route 53 and Google need long-lived secrets on the device: an IAM access key, or a service-account JSON key, respectively. AWS IAM Roles Anywhere or Google Workload Identity Federation could avoid static keys, but this was not researched.
  - DNSimple and Bunny use a single bearer token or key.
- Rate limits are irrelevant at this scale: one challenge every ~60 days.

### Gaps
- Bunny: no documentation found on whether scoped keys can be limited to one DNS zone or to DNS write only.
- Cloud DNS: the GA/Preview status of RRset IAM Conditions was not stated on the page, and numeric API quotas were not extracted.
- DNSimple: no documented token expiry. Whether classic tokens can call registrar endpoints was inferred, not confirmed.

## 4. ACME DNS-01 client support (lego, acme.sh, certbot, Caddy, Traefik)

### Takeaway
All four DNS hosts are supported by lego and acme.sh, and all have a Caddy module. Certbot has official plugins for DNSimple, Route 53 and Google, but only a third-party plugin for Bunny, last pushed in 2024. Squarespace and Google Domains have no ACME DNS support (the Caddy google-domains module is archived).

### Cited Findings
- lego provider codes and the version each was added in:
  - `dnsimple` (v0.3.0)
  - `route53` (v0.3.0)
  - `gcloud` (v0.3.0, listed as "Google Cloud")
  - `bunny` (v4.11.0)

  Squarespace and Google Domains are not listed. — [lego DNS providers](https://go-acme.github.io/lego/dns/)
- lego `bunny` uses `BUNNY_API_KEY`, with `BUNNY_TTL` defaulting to 60 and `BUNNY_PROPAGATION_TIMEOUT` to 120 seconds. Example: `lego run --dns bunny -d '*.example.com'`. — [lego bunny.toml on GitHub](https://github.com/go-acme/lego/blob/master/providers/dns/bunny/bunny.toml)
- Latest lego release: v5.8.2, 2026-11-30. — [lego releases](https://github.com/go-acme/lego/releases)
- acme.sh dnsapi scripts:
  - `dns_dnsimple`: `DNSimple_OAUTH_TOKEN`, which must be an account token rather than a user token.
  - `dns_aws`: `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`, plus optional `AWS_DNS_SLOWRATE`.
  - `dns_gcloud`: uses the active gcloud CLI configuration, with optional `CLOUDSDK_ACTIVE_CONFIG_NAME`.
  - — [acme.sh dnsapi wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi)
- `dns_bunny`: uses `BUNNY_API_KEY`. — [acme.sh dnsapi2 wiki](https://github.com/acmesh-official/acme.sh/wiki/dnsapi2)
- Certbot plugins:
  - Official DNS plugins include certbot-dns-dnsimple, certbot-dns-route53 and certbot-dns-google.
  - Third party: "dns-bunny", "DNS Authentication using BunnyDNS". — [Certbot user guide](https://eff-certbot.readthedocs.io/en/stable/using.html), [mwt/certbot-dns-bunny](https://github.com/mwt/certbot-dns-bunny)
  - The certbot-dns-bunny repo was last pushed 2024-08-26 (possibly unmaintained). — [GitHub API data for mwt/certbot-dns-bunny](https://github.com/mwt/certbot-dns-bunny)
- Caddy modules in the caddy-dns org, with last push dates:
  - `route53`: 2026-11-12
  - `dnsimple`: 2026-03-03
  - `googleclouddns`: 2025-06-25
  - `bunny`: 2025-05-25
  - `google-domains`: archived, last push 2023-02-09

  — [caddy-dns GitHub org](https://github.com/caddy-dns)

### Inferences
- Traefik's ACME DNS challenge is built on lego, so the lego provider codes above (dnsimple, route53, gcloud, bunny) should work in Traefik. This was not verified on Traefik's docs this session.
- For a Raspberry Pi:
  - lego (a single static Go binary) or acme.sh (shell) avoids installing the gcloud SDK or Python AWS libraries. acme.sh's `dns_gcloud` depends on the gcloud CLI, which is heavy on a Pi 1 B+ (ARMv6).
  - lego `gcloud` uses a service-account JSON instead.

### Gaps
- Not checked: whether lego/acme.sh Bunny integrations work with Bunny's new scoped API keys (same header, so likely), and whether lego `gcloud` works with restrictive-mode RRset conditions, given that listing is blocked in that mode.
- Squarespace entries were not found in the first half of the acme.sh dnsapi2 page (the page was truncated).

## 5. Infrastructure as code: Terraform/OpenTofu, OctoDNS, DNSControl

### Takeaway
All four hosts have Terraform providers and DNSControl providers. In DNSControl, Route 53 and Google are core-maintained, while DNSimple and Bunny are community-maintained. For OctoDNS, the DNSimple, Route 53 and Google providers live in the octodns org, while Bunny's is a third-party module. DNSimple and Route 53 can also manage the registrar side (nameservers) in DNSControl.

### Cited Findings
- DNSControl:
  - `DNSIMPLE`: DNS and registrar; community-maintained; AUTODNSSEC yes; CAA yes.
  - `ROUTE53`: DNS and registrar; officially maintained.
  - `GCLOUD`: DNS only; official; AUTODNSSEC and CAA yes.
  - `BUNNY_DNS`: DNS only; community; AUTODNSSEC and CAA yes.
  - No Squarespace provider. — [DNSControl provider list](https://docs.dnscontrol.org/provider/index)
- OctoDNS: `octodns_dnsimple`, `octodns_route53` and `octodns_googlecloud` are in the octodns org; `octodns_bunny` is maintained by a third party (relkian). — [octoDNS docs](https://octodns.readthedocs.io/en/latest/)
- The octodns-bunny repo was last pushed 2025-07-27. — [relkian/octodns-bunny](https://github.com/relkian/octodns-bunny)
- Terraform:
  - hashicorp/aws has `aws_route53_record`, `aws_route53_key_signing_key` and `aws_route53domains_registered_domain` (the last manages registrar settings such as nameservers, lock and privacy). — [terraform-provider-aws docs dir](https://github.com/hashicorp/terraform-provider-aws/tree/main/website/docs/r)
  - hashicorp/google has `google_dns_record_set`. — [terraform-provider-google docs dir](https://github.com/hashicorp/terraform-provider-google/tree/main/website/docs/r)
  - dnsimple/dnsimple latest release v2.2.1 (2026-09-11). — [dnsimple/terraform-provider-dnsimple](https://github.com/dnsimple/terraform-provider-dnsimple)
  - BunnyWay/bunnynet latest release v0.21.0 (2026-12-01), with `dns_zone`, `dns_record`, `dns_script` and `dns_script_variable` resources. The registry listing is registry.terraform.io/providers/BunnyWay/bunnynet. — [BunnyWay/terraform-provider-bunnynet](https://github.com/BunnyWay/terraform-provider-bunnynet)

### Inferences
- OpenTofu generally consumes the same providers through its own registry mirror. OpenTofu availability was not explicitly checked for each provider.
- For a two-zone personal setup, DNSControl is the lightest option: a single JS file, preview/push, and registrar NS management with DNSimple or Route 53. Bunny's community DNSControl provider and third-party octoDNS module carry more maintenance risk than the others.

### Gaps
- Not determined: whether the DNSimple Terraform provider covers registrar resources (registration, transfer lock) as well as zone records. The 0.x version of the Bunny provider suggests API churn risk.

## 6. DNSSEC: zone signing, cost, DS records at the registrar

### Takeaway
All four DNS hosts can sign zones. DNSimple includes DNSSEC on every plan and manages DS records itself when it is also the registrar. Route 53 signing is free on the Route 53 side but needs an AWS KMS key in us-east-1 at $1/month, plus about $0.15 per 10,000 signing requests. Google Cloud DNS signing has no separate price line. Bunny enables DNSSEC through the API and returns the DS record to submit at the registrar.

### Cited Findings
- DNSimple: DNSSEC is "Included" on all plans, Solo included. — [DNSimple pricing](https://dnsimple.com/pricing)
- As registrar, "DNSSEC is supported, and DNSimple can manage it for you" for .com and .net. — [.com page](https://dnsimple.com/tlds/com-domains)
- Route 53 signing: "Route 53 does not charge you to enable DNSSEC signing on your public hosted zones", but AWS KMS charges apply. — [Route 53 pricing](https://aws.amazon.com/route53/pricing/)
- Route 53 KMS key requirements: the customer-managed key must be in US East (N. Virginia) and be asymmetric with spec ECC_NIST_P256. Charges apply per key, whether you or Route 53 created it. For cost estimates, assume a daily refresh that generates 15 RRSIGs via KMS `Sign`. — [Route 53 DNSSEC CMK docs](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/dns-configuring-dnssec-cmk-requirements.html)
- At most 2 KSKs per hosted zone. — [Route 53 quotas](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/DNSLimitations.html)
- KMS pricing: "Each AWS KMS key… costs $1/month (prorated hourly)", the same for asymmetric keys. Requests to Sign and similar operations on asymmetric keys "are excluded from the free tier." A worked example prices ECC-256 signing at "$0.15 per 10,000 requests." — [AWS KMS pricing](https://aws.amazon.com/kms/pricing/)
- Google Cloud DNS: enable with `gcloud dns managed-zones update ZONE --dnssec-state on`. DNSSEC cannot be enabled or disabled on existing zones with more than 3,000 RRsets. — [Cloud DNS DNSSEC config](https://docs.cloud.google.com/dns/docs/dnssec-config)
- The Cloud DNS pricing page has no DNSSEC line item (the saved page text contains no "DNSSEC" string). — [Cloud DNS pricing](https://cloud.google.com/dns/pricing)
- Bunny: `POST /dnszone/{id}/dnssec` "enables DNSSEC on a zone and returns a DS record"; the CLI command `bunny dns zone dnssec` prints the DS record "to register at your domain registrar." — [Bunny DNSSEC docs](https://docs.bunny.net/dns/dnssec), [Bunny API: enable DNSSEC](https://docs.bunny.net/api-reference/core/dns-zone/enable-dnssec-on-a-dns-zone.md)
- DNSControl reports AUTODNSSEC support for DNSIMPLE, GCLOUD and BUNNY_DNS, and not for ROUTE53. — [DNSControl provider list](https://docs.dnscontrol.org/provider/index)
- Terraform supports Route 53 KSKs via `aws_route53_key_signing_key`. — [terraform-provider-aws docs dir](https://github.com/hashicorp/terraform-provider-aws/tree/main/website/docs/r)

### Inferences
- Route 53 DNSSEC cost per KMS key: $12/yr plus about 450 Sign requests/month per zone (about $0.007/month), so roughly $12/yr per key plus 8.1% VAT. Whether one KMS key can back KSKs in both hosted zones was not verified; if it can, the cost stays $12/yr total, otherwise $24/yr.
- If DNS is hosted at Google or Bunny, the DS record must be submitted at the registrar (DNSimple, Route 53 Domains or a cheap registrar). Check that the chosen registrar exposes DS management in its UI/API.
- With registrar and DNS at the same company (DNSimple, or Route 53 + Route 53 Domains), the DS hand-off is automatic or one-click. DNSimple states this explicitly; Route 53 was not confirmed this session.

### Gaps
- Not confirmed: whether Route 53 Domains automatically publishes DS records for zones signed in Route 53 (versus a manual "add key" step), and whether one KMS key can serve multiple zones.
- No official statement was found that Cloud DNS DNSSEC is free. That is inferred from its absence on the pricing page.

## 7. Long TXT records (2048-bit DKIM), CAA, minimum TTL

### Takeaway
DNSimple auto-splits long TXT values into 255-character strings, and its minimum TTL is 60 seconds. Route 53 requires you to enter long DKIM keys as multiple quoted strings yourself. DNSControl reports CAA support for DNSimple, Google and Bunny. TTL floors for Route 53, Google and Bunny were not confirmed from official pages this session.

### Cited Findings
- DNSimple: long values are split into 255-character strings at publish time, so a 2048-bit DKIM key can be pasted "as a single, unquoted string." — [DNSimple TXT record format](https://support.dnsimple.com/articles/txt-record-format/), [DNSimple TXT records](https://support.dnsimple.com/articles/txt-record/)
- DNSimple TTL: minimum 1 minute (60 s), default 3,600 s, maximum 3 days. DNSimple "may contact you" if a TTL is too low for the traffic. — [DNSimple TTL reference](https://support.dnsimple.com/articles/what-minimum-time-to-live/), [What is TTL](https://support.dnsimple.com/articles/what-is-ttl/)
- Route 53: AWS has a Knowledge Center article on DKIM TXT errors that describes splitting long values into multiple quoted strings. It was surfaced via search, not fetched in full. — [AWS KC: Route 53 DKIM TXT error](https://aws.amazon.com/premiumsupport/knowledge-center/route53-resolve-dkim-text-record-error/)
- Route 53 per-request limit: 32,000 characters of `Value`. — [Route 53 quotas](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/DNSLimitations.html)
- Google's own Workspace guidance covers the 255-character limit for 2048-bit DKIM keys. — [Google Workspace help](https://support.google.com/a/answer/11613097)
- CAA: DNSControl's feature matrix lists CAA "Yes" for DNSIMPLE, GCLOUD and BUNNY_DNS. The ROUTE53 row was truncated in the fetched copy. — [DNSControl provider list](https://docs.dnscontrol.org/provider/index)
- Bunny: a 2026-10-23 dashboard update "fixes MX record and TTL editing issues in Bunny DNS." — [Bunny DNS changelog](https://bunny.net/docs/dns/changelog.md)
- lego's Bunny integration defaults the challenge TXT TTL to 60 s. — [lego bunny.toml](https://github.com/go-acme/lego/blob/master/providers/dns/bunny/bunny.toml)

### Inferences
- For the Workspace DKIM record, DNSimple is the most forgiving: paste the key as given. On Route 53 the key must be split into `"…" "…"` chunks of 255 characters or less. IaC tools (DNSControl, octoDNS) usually handle the split.
- A 60-second TTL for `_acme-challenge` is supported on DNSimple (floor 60) and used by default by lego on Bunny.

### Gaps
- Not fetched this session: Route 53 minimum TTL (believed to be 0 s per the API reference), Cloud DNS minimum TTL, Bunny minimum TTL, Bunny/Cloud DNS handling of TXT values longer than 255 characters, and Route 53 CAA support (believed supported).

## 8. Notable 2025–2026 changes (pricing, API, outages)

### Takeaway
The biggest changes are:
- Bunny DNS became free on 2026-06-24 (only the $1/month platform minimum remains) and gained scoped API keys.
- DNSimple restructured to a free Solo plan plus $0.50/zone, put scoped tokens behind a $19/month Solo Pro tier, and raised query overage fees in September 2026.
- Route 53 raised its API rate limits through change-based throttling.

Google Domains is gone and Cloud Domains cannot receive transfers. On outages, AWS us-east-1 had a major DynamoDB DNS-automation outage on 2025-10-19/20, and Bunny had several DNS incidents in 2025–2026, per third-party trackers.

### Cited Findings
- Bunny: "Bunny DNS is now free" (2026-06-24). DNS CLI commands entered public preview on 2026-06-08 and include DNSSEC management. Scriptable DNS and record presets arrived 2026-07-20, and the MX/TTL dashboard fix 2026-10-23. — [Bunny DNS changelog](https://bunny.net/docs/dns/changelog.md)
- Bunny's scoped API keys are documented, but no introduction date is given. — [bunny.net API authentication](https://bunny.net/docs/api-reference/authentication.md)
- DNSimple: the current plans are Solo (free + $0.50/zone), Solo Pro ($19), Teams ($29) and Enterprise; the support article was last updated 2026-11-24. — [DNSimple Plans](https://support.dnsimple.com/articles/dnsimple-plans/)
- Third-party tracker (unofficial): on 2026-09-06, query overage went from $0.10/M to $0.80/M on Solo and from $0.10/M to $0.60/M on Teams. Around 2026-11-01, the record caps on Solo Pro and Teams changed from hard caps to $1/month per 500-record block. — [PricingSaaS DNSimple diffs 2026W45](https://pricingsaas.com/companies/dnsimple/diffs/2026W45)
- Another tracker lists "Solo Free added; Solo Pro added at $19; Solo removed", and some aggregators claim there is "no forever-free tier". This conflicts with DNSimple's live page showing Solo as "Free". Treat as unverified. — [Toolradar DNSimple](https://toolradar.com/tools/dnsimple.md)
- Per-zone pricing itself dates from DNSimple's October 2023 pricing update (older than 2025). — [DNSimple blog, Oct 2023](https://blog.dnsimple.com/2023/10/pricing-updates/)
- Route 53: change-based throttling raised the default request rate from 5 to 10 req/s and added a limit of 100 record changes/s. — [AWS blog](https://aws.amazon.com/blogs/networking-and-content-delivery/introducing-change-based-throttling-for-amazon-route-53-apis/), [Route 53 throttling](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/throttling-api-requests.html)
- Route 53 domain price list regenerated 2026-11-12 (PDF metadata): .com $16, .net $17. — [Route 53 domain pricing PDF](https://d32ze2gidvkk54.cloudfront.net/Amazon_Route_53_Domain_Registration_Pricing_20140731.pdf)
- AWS outage, 2025-10-19 23:48 PDT to 2025-10-20 14:20 PDT, in us-east-1: a latent race condition in DynamoDB's DNS management automation left an empty DNS record for the regional endpoint. It cascaded to EC2, NLB, Lambda and others. AWS disabled the DynamoDB DNS Planner/Enactor automation worldwide. No source confirmed Route 53 authoritative DNS answering was affected. — [AWS post-event summary](https://aws.amazon.com/message/101925), [InfoQ](https://www.infoq.com/news/2025/11/aws-dynamodb-outage-postmortem)
- Route 53 quota management and DNSSEC KMS keys are both pinned to us-east-1. — [Route 53 quotas](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/DNSLimitations.html), [Route 53 DNSSEC CMK docs](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/dns-configuring-dnssec-cmk-requirements.html)
- Bunny incidents (third-party trackers; dates may be unreliable):
  - "Intermittent DNS failures" on 2025-11-23 lasting about 3 days; CDN not impacted.
  - A roughly 2-hour outage on 2026-05-21 from "a configuration issue with one of its primary domains, bunny.net", impacting most services.
  - A status-page incident attributes an outage of website, dashboard, API, CDN and DNS to a registrar-side suspension of Bunny's own domain (date not shown).
  - Earlier postmortems ("stack overflow of death" DNS collapse; "Partial DNS Outage") predate 2025 and may be outdated.
  - — [isdown.app Bunny outage history](https://isdown.app/status/bunny-net/outage-history), [status.bunny.net incident](https://status.bunny.net/incidents/j1syhng2crfy), [Bunny blog: DNS collapse](https://bunny.net/blog/the-stack-overflow-of-death-dns-collapse/), [Bunny blog: partial DNS outage](https://bunny.net/blog/partial-dns-outage)
- Google Domains / Squarespace:
  - Sale effective 2023-09-07. On migrated domains, Google Domains DNS is frozen ("you can't make any changes to your DNS records"), and Dynamic DNS "no longer work[s]". — [Cloud Domains pricing note](https://cloud.google.com/domains/pricing), [Cloud Domains feature deprecations](https://docs.cloud.google.com/domains/docs/deprecations/feature-deprecations), [Cloud Domains FAQ](https://docs.cloud.google.com/domains/docs/faq)
  - Squarespace Domains has no public DNS API for domain owners, per an unofficial developer-docs pack ("dashboard-only"). Squarespace does run a reseller API and supports Domain Connect for third-party record provisioning. The official Squarespace help only documents manual dashboard record editing. — [armadillo-docs (unofficial)](https://armadillo-docs.pages.dev/packs/dns/squarespace-dns), [Squarespace reseller](https://reseller.squarespace.com), [Entri help](https://help.entri.com/articles/3708348786-squarespace-how-to-manage-individual-dns-records-added-by-entri), [Squarespace help: DNS records](https://support.squarespace.com/hc/en-us/articles/360002101888-Adding-custom-DNS-records-to-your-Squarespace-managed-domain)
  - Squarespace has no lego, DNSControl or Caddy provider; the Caddy google-domains module is archived. — [lego DNS providers](https://go-acme.github.io/lego/dns/), [DNSControl providers](https://docs.dnscontrol.org/provider/index), [caddy-dns org](https://github.com/caddy-dns)

### Inferences
- Squarespace Domains (the successor to Google Domains) is unsuitable for this use case: no owner-facing DNS API and no ACME client support. If it were the registrar, DNS would have to be delegated elsewhere.
- Bunny's move to free DNS makes it the cheapest API-capable DNS host here, but it has the least evidence of fine-grained token scoping, and its third-party tooling (certbot, octoDNS) is less maintained. Its 2025–2026 incident record includes DNS-specific failures.
- DNSimple's 2026 repricing makes the cheap path (Solo) usable for DNS but leaves the Pi with an all-powerful token. The safe path (Solo Pro) costs about 20 times more than Route 53 or Cloud DNS for this scale.

### Gaps
- No official DNSimple 2026 announcement post was found; the timing of the Solo/Solo Pro restructure rests on its support page plus third-party trackers.
- No 2025–2026 DNSimple outage reports were found (not specifically searched beyond pricing).
- No Google Cloud DNS-specific 2025–2026 outage was researched.
- No official publication date was found for the Route 53 change-based throttling launch.
