# Moving a Google Workspace .com (plus an unused .net) away from ChangeIP without mail downtime: requirements, transfer rules, migration order, and registrar/DNS split

Research date: 2026-12-04. Anything older than 2025 is flagged "(pre-2025, possibly outdated)". "Direct measurement" means a query I ran on 2026-12-04 (dig against the .com/.net TLD servers, RDAP, or the IANA registrar-ID registry). No personal domain was searched for; ChangeIP's own domains, example.com/.net, and google.com/cloudflare.com were used as probes only.

---

## (a) Google Workspace DNS requirements in 2026, and what breaks if a record is missing during a move

### Takeaway
Workspace mail needs one MX record (`smtp.google.com`, priority 1; the legacy `aspmx…` sets still work), one SPF TXT record (`v=spf1 include:_spf.google.com ~all`), the DKIM TXT record at `<selector>._domainkey` (a 2048-bit key longer than 255 characters, entered as several quoted strings), a DMARC TXT record at `_dmarc` (start with `p=none` plus `rua`), and the `google-site-verification=` TXT record. Google's sender rules (since Feb 2024, enforced harder from Nov 2025) require every sender to pass SPF or DKIM, and bulk senders (about 5,000 or more messages a day to personal Gmail) to pass both and publish DMARC. A small domain is not a bulk sender, but if the MX is lost, mail stops arriving; if SPF or DKIM is lost, outbound mail to Gmail and others can be rejected or sent to spam. MTA-STS and TLS-RPT are optional.

### Cited Findings
**MX**
- Current value: "The Google Workspace MX record value is `smtp.google.com`", priority `1`. TTL: "Use your domain registrar's default value, or enter `1`." Instruction: "Remove any other MX records". Email "might not work correctly if you keep old or incorrect MX records." Propagation: "It can take up to 72 hours for the new MX records to be recognized." — [Google: Set up MX records](https://knowledge.workspace.google.com/admin/domains/set-up-mx-records-for-google-workspace)
- Legacy values: accounts from before 2023 may have MX values that begin with "aspmx". "If your email is working, no changes are required." "Any account can use the new single MX record value, but the legacy MX record values are still supported." — [Google: Set up MX records](https://knowledge.workspace.google.com/admin/domains/set-up-mx-records-for-google-workspace)
- Google's own domain publishes the single-host form (`10 smtp.google.com.`), which shows the single-record model in production. — direct measurement (`dig MX google.com`, 2026-12-04)
- Google's help pages moved from support.google.com/a to knowledge.workspace.google.com in 2026. Old `support.google.com/a/answer/...` links now return 301 redirects. — observed while fetching [support.google.com/a/answer/174125](https://support.google.com/a/answer/174125) (redirected)

**SPF**
- For a domain that sends only through Workspace: `v=spf1 include:_spf.google.com ~all`. "Each domain must have its own SPF record." Subdomains need their own. "Google recommends you use ~all." "An SPF record can have up to 10 include: tags." Without a correct record, "messages from new senders could be marked as spam." — [Google: Set up SPF](https://knowledge.workspace.google.com/admin/security/set-up-spf)
- Google's current `_spf.google.com` TXT record is a flat list of ip4 and ip6 ranges ending `~all`. — direct measurement (`dig TXT _spf.google.com`, 2026-12-04)

**DKIM (2048-bit, 255-character strings)**
- "You can not enter a 2048-bit key as a single text string with a 255-character TXT record limit." Google's fix: split the key into multiple strings, put each in quotes, and enter them one after another in the TXT Value field. Alternatives: generate a 1024-bit key instead, or ask the DNS host whether it accepts TXT values longer than 255 characters. The page uses `google._domainkey` as its example record name. It also warns that "your domain provider might limit the number of characters allowed in the DNS TXT record". — [Google: Troubleshoot DKIM issues](https://knowledge.workspace.google.com/admin/security/troubleshoot-dkim-issues) (redirect target of support.google.com/a/answer/11613097)
- The 255-byte limit applies to each character-string within a TXT record, not to the whole record. Resolvers and DKIM verifiers join the strings back together. — [cPanel: Why are DKIM TXT records split](https://support.cpanel.net/hc/en-us/articles/4402114117911-Why-are-DKIM-TXT-records-split); [PowerDMARC: How to split a DKIM record](https://powerdmarc.com/split-dkim-record/)
- Hosts and UIs that handle long keys poorly: Route 53 requires long values to be entered as multiple quoted strings and errors otherwise. AWS advises checking with dig that the record resolves as one entry. — [AWS Knowledge Center: Route 53 DKIM TXT error](https://aws.amazon.com/premiumsupport/knowledge-center/route53-resolve-dkim-text-record-error/). Some appliances or providers fail with 1536- or 2048-bit keys. — [Broadcom KB 152120](https://knowledge.broadcom.com/external/article/152120/dkim-authentication-of-valid-email-fails.html) (date unknown, possibly outdated). One community thread reports that Cloudflare splits values over 255 bytes into several strings on its own, and calls this expected behaviour (anecdotal). — [AnswerOverflow thread](https://www.answeroverflow.com/m/1440033281272971334)
- Google: DKIM keys must be at least 1024 bits, and 2048 is recommended. — [Google: Email sender guidelines FAQ](https://support.google.com/a/answer/14229414) (search snippet; the page was also fetched for enforcement dates)

**DMARC**
- Start with `p=none`, then move toward quarantine or reject. SPF and DKIM should authenticate "for at least 48 hours before turning on DMARC". The `rua` tag is optional "but Google recommends you always include it". Example record: `v=DMARC1; p=none; rua=mailto:dmarc@example.com`. — [Google: Set up DMARC](https://knowledge.workspace.google.com/admin/security/set-up-dmarc); [Google: Recommended DMARC rollout](https://support.google.com/a/answer/10032473)

**Google sender rules (2024 to 2025) and small domains**
- All senders, effective 1 Feb 2024: "Set up SPF or DKIM email authentication for your sending domains", valid forward and reverse DNS, TLS, spam rate below 0.3% (0.1% recommended), RFC 5322 formatting. — [Google: Email sender guidelines](https://support.google.com/mail/answer/81126)
- Bulk senders (about 5,000 or more messages a day to personal Gmail accounts) must also have SPF and DKIM, DMARC (`p=none` is enough), From-domain alignment, and one-click unsubscribe. — [Google: Email sender guidelines](https://support.google.com/mail/answer/81126)
- "Starting November 2025, Gmail is ramping up its enforcement on non-compliant traffic". Non-compliant messages "will experience disruptions, including temporary and permanent rejections" (4.7.x and 5.7.x codes). "All senders, including Google Workspace users, must meet the requirements" when sending to personal Gmail accounts. The guidelines "don't apply to messages sent to Google Workspace accounts." — [Google: Email sender guidelines FAQ](https://support.google.com/a/answer/14229414)

**MTA-STS / TLS-RPT (optional)**
- Pieces needed: a policy file named `mta-sts.txt` served over HTTPS, an `_mta-sts` TXT record, and an `_smtp._tls` TXT record for TLS reporting. The policy needs an `mx` line for each MX record. Start in testing mode for about two weeks with `max_age` of 604800 to 1209600 seconds, then move to enforce. Update the file whenever mail servers change. — [Google: Create an MTA-STS policy](https://knowledge.workspace.google.com/admin/gmail/advanced/create-an-mta-sts-policy); [Google: Check your MTA-STS configuration](https://knowledge.workspace.google.com/admin/gmail/advanced/check-your-mta-sts-configuration); [Google: Increase email security with MTA-STS and TLS reporting](https://support.google.com/a/answer/9276511)

**Verification TXT**
- Format: `google-site-verification=…` at host `@` (blank). "The unique TXT record must stay in your domain's DNS settings until Google detects it and verifies ownership." "Once verified, the TXT record can be safely removed." Detection can take up to 72 hours. — [Google: Verify your domain with a TXT record](https://knowledge.workspace.google.com/admin/domains/verify-your-domain-with-a-txt-record)
- Google's guide to changing DNS host: "You must copy all DNS records for your domain to stay fully functional." "Your email and website aren't affected, but you must move all of your DNS records to your new DNS host." It gives "up to 24 hours" for record updates, while the MX and TXT pages say 72 hours. — [Google: Set up Google Workspace with a third-party DNS host](https://knowledge.workspace.google.com/admin/domains/set-up-google-workspace-with-a-third-party-dns-host)
- Recommendation: add no more than 49 TXT records, the maximum most providers support. — [Google: Troubleshoot DKIM issues](https://knowledge.workspace.google.com/admin/security/troubleshoot-dkim-issues)

### Inferences
- What breaks if each record is missing after the nameserver switch:
  - MX missing: inbound mail is not delivered. Sending servers retry for a while and then bounce.
  - SPF and DKIM both missing: outbound mail to Gmail fails the all-senders "SPF or DKIM" rule, and since Nov 2025 that can mean rejection.
  - DKIM missing or truncated (a mangled split string): DKIM fails. Delivery still passes on SPF if the SPF record is intact.
  - DMARC missing: little immediate effect for a small sender, but spoofing protection and reporting are lost.
  - Verification TXT missing after the domain was verified: Google says it can be removed, so there is no immediate effect. Copy it anyway, to be safe and to re-verify if ever needed.
  - MTA-STS: an `enforce` policy whose `mx` lines no longer match could block TLS delivery from strict senders. This matters only if MTA-STS was set up.
- The DKIM key does not change when the DNS host changes. The private key stays in the Admin console, so copying the exact TXT value is enough. After the switch, check with `dig TXT google._domainkey.<domain> @<new-ns>` (or the actual selector) that the joined string is byte-identical to the old one.
- Unused .net: a sensible hardening, not covered by Google's docs, is to publish a "null MX" (`MX 0 .`, per [RFC 7505](https://www.rfc-editor.org/rfc/rfc7505), not fetched this session), `v=spf1 -all`, and `_dmarc` with `p=reject`, so the parked domain cannot be spoofed. These records also make a low-risk dry run of the whole migration.

### Gaps
- The legacy five-record set (ASPMX.L.GOOGLE.COM priority 1; ALT1/ALT2 priority 5; ALT3/ALT4 priority 10) is long-standing Google documentation. The current Google page confirms only that values starting with "aspmx" are still supported, and does not list them.
- I found no Google statement on whether removing the verification TXT can later un-verify a domain. The page says only "can be safely removed".
- I found no documentation on how ChangeIP's DNS UI handles TXT values over 255 characters, or whether it lets you set per-record TTLs. Inspect the live zone with `dig` before the move.

---

## (b) ICANN Transfer Policy and .com/.net transfer mechanics as of December 2026

### Takeaway
The transfer rules in force on 2026-12-04 are still the Transfer Policy as updated 21 Feb 2024 (mandatory since 21 Aug 2025):
- The losing registrar must hand over the auth code within 5 calendar days.
- It may deny a transfer within 60 days of creation or of a previous transfer.
- It must apply a 60-day lock after a Change of Registrant, but may offer an opt-out.
- A transfer is approved automatically after 5 calendar days without a NACK.

The ICANN Board adopted all 47 Transfer Policy Review (TPR) recommendations on 7 June 2026, resolution 2026.06.07.04:
- a mandatory 30-day (720 h) lock after creation and after a transfer
- removal of the 60-day Change of Registrant lock
- a one-time-use TAC valid for 14 days (336 h)

These are not yet in force, and no effective date has been published. A .com or .net transfer adds one year to the expiry, except that a transfer during the 45-day auto-renew grace period cancels the auto-renew year. The transfer does not change nameservers. DNS keeps working provided the nameservers do not belong to the losing registrar, which may switch its DNS off.

### Cited Findings
**Policy in force**
- Transfer Policy (2024-02-21): contracted parties "may implement this updated Policy beginning on 21 August 2024 and must implement no later than 21 August 2025". The 2016 version is listed as effective "1 December 2016 through 20 August 2025". — [ICANN: Domain Name Transfers](https://www.icann.org/en/contracted-parties/accredited-registrars/resources/domain-name-transfers)
- Sections of the 2024 Transfer Policy:
  - Auth code within five calendar days, and ClientTransferProhibited removed (I.A.5.2). A payment dispute is not grounds to withhold the code (I.A.5.4).
  - The registrar "may" deny a transfer within 60 days of creation (I.A.3.7.5) or within 60 days after a transfer (I.A.3.7.6).
  - After a Change of Registrant the registrar "must impose a 60-day inter-registrar transfer lock" and "may allow the Registered Name Holder to opt out" (II.C.2).
  - If the registrar of record does not respond within five calendar days, the transfer is approved by default (I.A.3.5). The registry completes it unless it receives a NACK within five days (I.A.6.2).
  - The Registered Name Holder "is the only party that has the authority to approve or deny a transfer request" (I.A.1.1).
  - "Nonpayment for a pending or future registration period" is not a valid denial reason (I.A.3.9.1).
  - Enforcement of the Gaining-registrar FOA (I.A.2.1) has been deferred since a 2020 Board resolution.
  - Source: [ICANN Transfer Policy 2024-02-21](https://www.icann.org/resources/pages/transfer-policy-2024-02-21-en); [ICANN: Domain Name Transfers](https://www.icann.org/en/contracted-parties/accredited-registrars/resources/domain-name-transfers)
- Registrar implementation of registrant-only authorization: Realtime Register says that on 4 August 2026 transfer authorization moves from the Admin Contact to the Registered Name Holder, and the Admin Contact is no longer used. — [Realtime Register, 2 Jul 2026](https://realtimeregister.com/blogs/icann-updates-gtld-transfer-policy-from-4-august-2026). Conflicting: some blogs say registrant-only authorization has applied since 21 Aug 2025. — [web.z.com blog](https://web.z.com/ph/blogs/4260); [monstadomains](https://monstadomains.com/blog/icann-transfer-policy/) (secondary sources)

**TPR revision: adopted, not yet in force**
- Board resolution 2026.06.07.04 (7 June 2026): "adopts the Recommendations" (all 47, none excluded). It directs ICANN org to implement them "subject to prioritization", with an Implementation Review Team and a separate Change of Registrant Data (CORD) policy. No timeline is given. The Board summary mentions converting "optional security locks to mandatory locks" and new registrant notices. — [ICANN Board approved resolutions, 7 Jun 2026](https://www.icann.org/en/board-activities-and-meetings/materials/approved-resolutions-regular-meeting-of-the-icann-board-07-06-2026-en)
- Final report text (TPR WG, 4 Feb 2025):
  - Rec 3: the registrar "MUST restrict the RNH from transferring a domain name to a new Registrar for 720 hours from the Creation Date".
  - Rec 18: the same 720 hours "from the completion of an inter-Registrar transfer".
  - Rec 6: TAC issued within five calendar days, restated as "120 hours", described as "the maximum and not the standard".
  - Rec 9.1: "The TAC MUST be valid for 336 hours from the time it is set at the Registry, enforced by the Registry".
  - Rec 11: "Notification of TAC Issuance" sent no later than 10 minutes after the TAC is issued.
  - Rec 13: the TAC MUST be "one-time use".
  - Rec 15: the Gaining FOA is eliminated.
  - The Losing FOA is renamed "Transfer Confirmation".
  - Rec 26.4: the 60-day lock after a Change of Registrant is eliminated, along with the opt-out text.
  - Source: [TPR Final Report PDF](https://gnso.icann.org/sites/default/files/policy/2025/correspondence/tpr-team-to-gnso-council-04feb25-en.pdf) (text extracted locally from the PDF)
- Status: "As of 4 November 2026, the project remains in ICANN's implementation queue". No effective date has been published, and the current 60-day restrictions still apply. — [dchost: ICANN domain policy dates](https://www.dchost.com/blog/en/icann-domain-policy-dates-status/) (secondary, but it links the ICANN primaries above). I found no ICANN page giving an effective date.
- The GNSO Council recommendations report reportedly proposed an 18-month implementation window. — [GNSO Council Recommendations Report, 31 Mar 2025](https://gnso.icann.org/sites/default/files/policy/2025/draft/gnso-council-recommendations-report-to-icann-board-tpr-wg-31mar25-en.pdf) (from a search summary, not verified in the PDF)

**+1 year, and the 45-day auto-renew grace exception**
- "For most TLDs, when you transfer a domain, the registration is automatically extended by one year". The exceptions listed are ccTLDs such as .ch and .uk, not .com or .net. — [AWS Route 53: Transferring registration to Route 53](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-transfer-to-route-53.html)
- Cloudflare: for most generic TLDs the transfer price "includes a one-year extension from the current expiration date". "If a domain recently expired and was renewed, wait at least 45 days after the original expiration before transferring." — [Cloudflare: Transfer your domain to Cloudflare](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)
- If a transfer happens inside the 45-day Auto-Renew Grace Period, "The losing Registrar is credited with the Auto-Renew charge and the year added by the Auto-Renew operation is cancelled". The gaining registrar is charged for one year. — [ICANN Registrar Advisory, 6 Jun 2002](https://www.icann.org/en/announcements/details/registrar-advisory-concerning-registration-transfers-within-the-auto-renew-grace-period-6-6-2002-en) (pre-2025, possibly outdated, but the mechanism is consistent with current registrar docs). Registrar notes say the same: if a domain is transferred within 45 days after auto-renewal, it "will not be renewed for an additional year after the transfer". — [Dynadot help](https://www.dynadot.com/help/question/domain-not-renewed); [ResellerClub](https://www.resellerclub.com/help/article/Why-a-Domain-Loses-One-Year-During-Transfer)

**Duration**
- ICANN default: approval after 5 calendar days without a NACK (I.A.3.5 / I.A.6.2 above).
- Route 53: gTLDs take "up to seven days". "If your current registrar doesn't reply… the transfer happens automatically." For .com, .net and .org, no registrant authorization email is needed at the gaining side (this is AWS practice). — [AWS Route 53 transfer guide](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-transfer-to-route-53.html)
- Cloudflare: about 30 minutes of active work and "up to 10 days total", with most registrars approving within 5 business days. — [Cloudflare transfer guide](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)

**DNS during the transfer**
- When you keep the existing DNS service, Route 53 "get[s] the names of the name servers for you automatically". The delegation is carried over.
- "Some registrars provide free DNS service that might be disabled as soon as they receive a request from Route 53 to transfer the domain's registration."
- "If the registrar for your domain is also the DNS service provider for the domain, transfer your DNS service… *before* you continue". Doing both at once means "your website, email… might become unavailable."
- Source: [AWS Route 53 transfer guide](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-transfer-to-route-53.html)
- AWS troubleshooting describes the failure: "the previous registrar canceled DNS service for the domain as soon as the domain was transferred". — [AWS: My domain is unavailable on the internet](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/troubleshooting-domain-unavailable.html)
- Pre-transfer checks: the domain must not carry clientTransferProhibited, pendingDelete, pendingTransfer, redemptionPeriod or serverTransferProhibited, and the registrant email must be current. — [AWS Route 53 transfer guide](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-transfer-to-route-53.html). Changing the registrant name, organization or email triggers a 60-day lock, though some registrars allow an opt-out. — [Cloudflare transfer guide](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)

### Inferences
- The rules that apply in practice through the migration window are the current 60-day ones. Even if the TPR changes land later, no step in this plan depends on them.
- Do not edit the registrant name, organization or email at ChangeIP before the transfer. Doing so can start a 60-day lock. Correct contact data at the new registrar afterwards.
- Make sure the registrant email is an address outside the domain being moved, or at least one that keeps working. Transfer notices (and, under TPR, the TAC-issuance notice) go there.
- Transfer the .com well before its expiry date, and never in the 45 days after an expiry or auto-renew, or the year paid at the old registrar is lost.

### Gaps
- No ICANN primary source gives an effective date for the TPR changes, and I found no IRT status page dated after the Board vote.
- I could not reconcile whether registrant-only authorization was required from 21 Aug 2025 or was phased in by individual registrars, such as Realtime Register on 4 Aug 2026.
- I did not find a current Verisign page restating the auto-renew grace transfer rule. The ICANN advisory is from 2002.

---

## DNSSEC during the move

### Takeaway
DNSSEC appears to be off at ChangeIP. ChangeIP documents no DNSSEC support, and its own domains are unsigned and serve no DNSKEY, so the simplest safe path is:
1. Confirm via RDAP that no DS record exists.
2. Move DNS, then move the registrar.
3. Enable DNSSEC last: sign at the new DNS host, then add the DS at the new registrar.

If a DS record does exist, either remove it and wait at least the DS TTL (86,400 s at .com, with AWS and Cloudflare saying 24 hours or more) before changing nameservers, or use multi-signer (RFC 8901 Model 2). Multi-signer requires the old provider to accept foreign DNSKEYs, which ChangeIP almost certainly does not.

### Cited Findings
- DS TTL in the .com zone is 86400 s. Delegation NS TTL for .com and .net is 172800 s (48 h). The .com SOA negative-caching TTL is 900 s. — direct measurement (`dig +norec DS cloudflare.com @a.gtld-servers.net`; `dig +norec NS example.com|example.net @a.gtld-servers.net`; `dig SOA com.`, 2026-12-04)
- AWS: "you must remove the DS records for your domain at your current registrar before transferring. After removing the DS records, wait at least 24 hours". If DNS moves to a provider without DNSSEC while keys remain, "DNS resolution fails intermittently". — [AWS Route 53 transfer guide](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-transfer-to-route-53.html)
- Cloudflare: disable DNSSEC at the current registrar before changing nameservers, wait at least 24 hours, and re-enable it through Cloudflare after the transfer. Otherwise resolution can fail. — [Cloudflare transfer guide](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)
- Cloudflare's signed-to-signed path (without disabling DNSSEC):
  1. Enable multi-signer DNSSEC at the new provider.
  2. Cross-import each provider's ZSK as a DNSKEY at the other, and confirm both providers serve both flag-256 keys.
  3. Add the new DS record and the new nameservers at the registrar.
  4. Remove the old DS record and nameservers, wait at least 1.5 times the old DS TTL, then delete the old ZSK.
  - Requirement: the old provider must let you add DNSKEY records at the apex. — [Cloudflare: Migrate to Cloudflare DNSSEC without disabling it](https://developers.cloudflare.com/dns/dnssec/dnssec-active-migration/)
- RFC 8901 (2020, pre-2025 but a standard):
  - Model 1 (§2.1.1): a shared KSK, with a separate ZSK at each provider.
  - Model 2 (§2.1.2): each provider has its own KSK and ZSK. Each provider's DNSKEY RRset must include every other provider's ZSK, and the parent holds one DS per provider KSK.
  - §8: CDS/CDNSKEY automation.
  - The RFC has no dedicated section on migrating between providers. — [RFC 8901](https://www.rfc-editor.org/rfc/rfc8901.html)
- ChangeIP's own .com and .net delegations show `secureDNS: delegationSigned: false`. — direct measurement (RDAP: [rdap.verisign.com/com/v1/domain/changeip.com](https://rdap.verisign.com/com/v1/domain/changeip.com), [rdap.verisign.com/net/v1/domain/changeip.net](https://rdap.verisign.com/net/v1/domain/changeip.net)). `dig DNSKEY changeip.com @ns1.changeip.com` returns NOERROR with an empty answer. — direct measurement, 2026-12-04
- deSEC signs zones automatically, publishes DS values (SHA-256 and SHA-384) for the user to give to the registrar, and manages CDS/CDNSKEY automatically. DNSSEC records are ignored on zonefile import. — [deSEC docs: Domains](https://desec.readthedocs.io/en/latest/dns/domains.html)
- If registration and DNS stay together, DS handling is automatic. DNSimple notes that matching the DS to the DNSKEY "would need no manual steps", and cites a historical outage caused by a DS/DNSKEY mismatch. — [DNSimple blog, 2015](https://blog.dnsimple.com/2015/03/benefits-and-drawbacks-of-keeping-registration-and-dns-together/) (pre-2025, possibly outdated)

### Inferences
- If DNSSEC is off now, enable it after (1) the nameserver switch has fully settled (more than 48 h) and (2) the registrar transfer has completed. Adding a DS through ChangeIP's UI is undocumented, and doing it at the new registrar avoids a DS being lost or mangled in the transfer.
- When registrar and DNS host are separate, the DS must be entered by hand at the registrar. Copy the exact key tag, algorithm (13 is typical), digest type 2, and digest. Check with `dig DS <domain> @a.gtld-servers.net` and a DNSSEC debugger before relying on it.
- At any future DNS-host change, remove the DS first, wait at least 24 h (more than the 86,400 s TTL), switch nameservers, wait at least 48 h, and re-add the new DS. Use multi-signer only if both hosts support foreign DNSKEYs.

### Gaps
- I found no ChangeIP statement, for or against, on DNSSEC for customer zones or on DS submission. The evidence is indirect: ChangeIP's own domains are unsigned and the knowledgebase has no DNSSEC article.
- I did not research which registrars support CDS/CDNSKEY scanning for .com/.net, which would automate DS updates when using deSEC.

---

## (c) Safe migration order (step by step), with pitfalls

### Takeaway
Move DNS first and the registrar second, with each step separately verified:
1. Inventory the live zone.
2. Lower TTLs at ChangeIP.
3. Recreate the zone at the new DNS host and verify it record by record with `dig @new-ns`.
4. Change nameservers at ChangeIP. Its UI requires disabling Registrar Lock to do this.
5. Keep ChangeIP's zone untouched while the old delegation expires from caches (48 h parent NS TTL; wait several days to be safe).
6. Unlock the domain, get the EPP code, and start the transfer at the new registrar, keeping the same nameservers.
7. After completion, re-lock, set auto-renew, and enable DNSSEC.

Do the unused .net first as a rehearsal.

### Cited Findings
- AWS step order: move DNS first if the registrar is also the DNS provider; then confirm the registrant email, unlock, check the status codes, remove DS, and get the auth code; then request the transfer; afterwards re-enable the transfer lock and configure DNSSEC. — [AWS Route 53 transfer guide](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-transfer-to-route-53.html)
- Google's order for a new DNS host: create the zone, copy all records, replace the NS records, wait, verify services, then confirm the Workspace TXT, MX, SPF and DKIM at the new host. "If you switch your NS records back to your domain host, your domain's email stops working with Google Workspace." — [Google: third-party DNS host](https://knowledge.workspace.google.com/admin/domains/set-up-google-workspace-with-a-third-party-dns-host)
- The parent NS TTL for .com and .net is 172800 s (48 h). — direct measurement (dig, 2026-12-04, above). AWS similarly says resolvers may take "up to 48 hours" to use new name servers. — [AWS troubleshooting](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/troubleshooting-domain-unavailable.html)
- At ChangeIP, changing nameservers requires: My Domain Registration → domain → under Registrar Lock, untick "Enable Registrar Lock" and save; "Wait up to 1 minute"; choose "Use custom nameservers"; change the nameservers one at a time, saving after each; re-enable the lock. — [ChangeIP KB 56: Changing Name Servers](https://www.changeip.com/accounts/index.php?rp=/knowledgebase/56/Changing-Name-Servers-for-Domains-Registered-at-ChangeIP.com.html)
- Cloudflare's automatic record scan "may not find every record". Check the records yourself to avoid downtime. — [Cloudflare transfer guide](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)
- Request the auth code only when you are ready to use it, because codes are usually valid for a limited time. — [Cloudflare transfer guide](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)
- Cloudflare Registrar needs the zone active on Cloudflare DNS (full setup) before the auth code can be entered. — [Cloudflare transfer guide](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)
- deSEC sets a minimum TTL per domain (the example shows 900 s). Lower TTLs need a support exception. — [deSEC docs: Domains](https://desec.readthedocs.io/en/latest/dns/domains.html)
- Failure mode reported in community threads: mail stops after a nameserver change because records were not copied. — [Zoho community thread](https://help.zoho.com/portal/en/community/topic/zoho-settings-after-tansfering-the-website-to-another-host-and-changing-the-nameservers?page=1) (anecdotal). A recreated or deleted zone can cause SOA and NS mismatch for more than 24 h. — [Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/1723745/i-deleted-my-dns-zone-in-azure-and-recreated-it-no) (anecdotal)

### Inferences: concrete runbook (synthesised from the sources above; times are conservative)
- **T−7 days: inventory.** Export or list every record at ChangeIP: apex and www A/AAAA, MX, all TXT (SPF, `google-site-verification=`, any other verifications), `google._domainkey` (or the actual selector), `_dmarc`, any `_mta-sts` / `_smtp._tls` / `mta-sts` host, and CNAMEs such as `mail`/`calendar` → `ghs.googlehosted.com` if used. Use `dig @ns1.changeip.com <name> <type>` for each one, because the UI may hide default records.
  - Note any registrar-default parking or redirect A records and decide whether to keep them.
  - Confirm no CNAME sits at the apex. The apex must hold SOA, NS and MX, so a CNAME there is invalid. If an apex "redirect" is ChangeIP's URL-forwarding feature, it will not survive the move and needs replacing (an A record to a redirect service, or the new host's ALIAS/flattening).
- **T−7 days: lower TTLs** at ChangeIP on MX, TXT and A records to 300 s (if the UI allows), so that any correction after the switch spreads quickly. This does not shorten the 48 h parent-NS caching. It only matters for records that change. Ideally nothing changes, and the zone is copied byte for byte.
- **T−6 days: build the zone at the new host.** Paste the DKIM value with the same string splits. Verify every record against the new nameservers: `dig @<new-ns> MX|TXT|A …`, and check that the DKIM TXT joins to the same string. Use Google's Admin Toolbox Dig. The new host's zone must not contain default records that clash with the copied ones, such as extra MX or parking A records.
- **T0: switch nameservers at ChangeIP.** Unlock, set the custom nameservers, re-lock. Watch the change at the TLD: `dig +norec NS <domain> @a.gtld-servers.net`. Both old and new hosts now serve identical data, so resolvers hitting either one get correct answers. Mail continues throughout.
- **T0 to T+3 days or more: soak.** Send and receive test mail, and check SPF, DKIM and DMARC headers ("Show original" in Gmail). Do not delete the ChangeIP zone. Restore TTLs to normal values (for example 3600) once stable.
- **T+3 to T+7: start the registrar transfer.**
  1. Check that the expiry date is not inside the 45-day post-expiry window.
  2. Check the registrant email works.
  3. Untick Registrar Lock at ChangeIP and get the EPP/auth code.
  4. Start the transfer at the new registrar, choosing to keep the existing nameservers.
  5. The transfer finishes within 5 days by default, or sooner if the losing registrar approves early.
  - The delegation already points at the new DNS host, so ChangeIP disabling its own DNS has no effect.
- **After transfer:**
  1. Confirm the registrar in RDAP and the nameservers unchanged.
  2. Enable the transfer lock and auto-renew.
  3. Enable DNSSEC: sign at the DNS host, then add the DS at the registrar.
  4. Verify with `dig +dnssec` and a DNSSEC analyzer.
  5. Optionally, after a further two weeks or more, move DMARC towards quarantine or reject and set up MTA-STS in testing mode.
- **.net:** rehearse the same steps first, with the null-MX and `-all` records, as a low-risk dry run.

### Gaps
- Whether ChangeIP's DNS UI exposes TTL editing, and whether ChangeIP deletes a customer zone on NS change or on transfer-out, is not documented.
- Whether ChangeIP adds default A, MX or parking records to zones is not documented. Inspect the live zone with `dig`.

---

## (d) Registrar and DNS host: same company or separate?

### Takeaway
Keeping them together is simpler, makes DNSSEC DS handling automatic, and gives one bill, but one account lockout or provider failure then takes out both. Cloudflare Registrar goes further and requires Cloudflare DNS, so you cannot point the domain elsewhere while registered there. Keeping them separate (for example a free, API-driven, DNSSEC-by-default DNS host such as deSEC or Cloudflare DNS, plus a plain registrar elsewhere) avoids lock-in and keeps DNS answering if the registrar account has trouble, at the cost of entering DS records by hand and running two accounts. Most of these sources are vendor blogs or forum posts.

### Cited Findings
- Cloudflare Registrar requires Cloudflare's authoritative DNS (full setup): "You cannot use another DNS provider while registered with Cloudflare." Pricing is "at-cost with no markup fees". — [Cloudflare transfer guide](https://developers.cloudflare.com/registrar/get-started/transfer-domain-to-cloudflare/)
- Together:
  - Benefits are "ease of management", automatic delegation changes, and DNSSEC DS matching with "no manual steps".
  - "The primary drawback of this option is the risk of outages". Some registrar DNS offerings are basic.
  - Mitigations: choose a DNS-focused provider, anycast, and secondary DNS.
  - Source: [DNSimple blog, 2015](https://blog.dnsimple.com/2015/03/benefits-and-drawbacks-of-keeping-registration-and-dns-together/) (vendor, pre-2025, possibly outdated)
- Separate: if a registrar fails or goes "off the air", the registry still points to your independent DNS, whereas registrar-hosted DNS leaves you stuck "until the registrar mess is dealt-with". — [WebmasterWorld forum](https://www.webmasterworld.com/domain_names/3475215.htm) (forum, old, opinion). Further opinion pieces: [no-ip blog: reasons not to use your registrar's DNS](https://blog.noip.com/thinking-using-registrars-dns-think) (vendor; not fetched); [DigiCert: registrar vs DNS hosting](https://www.digicert.com/blog/distinction-domain-registrar-vs-dns-hosting) (vendor; not fetched)
- Registrar-provided free DNS can be switched off as soon as a transfer request arrives, which is a structural risk of bundling. — [AWS Route 53 transfer guide](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/domain-transfer-to-route-53.html)
- deSEC: automatic DNSSEC with DS values supplied, CDS/CDNSKEY managed, an API with rate limits, a minimum TTL policy (example 900 s), and a cap on domains per account (raised for securely delegated domains). — [deSEC docs: Domains](https://desec.readthedocs.io/en/latest/dns/domains.html)

### Inferences
- For one .com carrying business mail plus a parked .net, either model works. The decisive factors are account security (MFA on both accounts) and avoiding a situation where one company can strand both registration and DNS.
- A separate DNS host makes future registrar changes trivial: only the transfer happens, and DNS never moves again. Separation also means the DS record must be maintained by hand. Same-company DNS makes DNSSEC one click but ties the next move to a DNS migration again, as is happening now with ChangeIP.
- If Cloudflare is the registrar, the DNS host is fixed as Cloudflare. That is the clearest lock-in case.

### Gaps
- No neutral, recent (2025–2026) study compares outage or lockout incidence between bundled and split setups. The evidence is opinion and anecdote.
- Specific registrar recommendations (price, Swiss payment options, 2FA quality, DNSSEC DS UI, CDS support) were outside this note's searches.

---

## ChangeIP as a registrar and DNS host

### Takeaway
ChangeIP (ChangeIP, Inc.) is not an ICANN-accredited registrar. No ChangeIP entry appears in IANA's registrar-ID registry, and its own .com and .net are registered through PDR Ltd (PublicDomainRegistry, IANA #303). It appears to be a reseller. A third-party record links it to Rethem Hosting LLC (IANA #1658), whose accreditation ICANN terminated in 2018, with its domains bulk-transferred to PDR; that link is unconfirmed. ChangeIP documents a "Registrar Lock" toggle, which must be off even to change nameservers, but no transfer-out or EPP-code article and nothing on DNSSEC. Its own zones are unsigned. I found no public reports of transfer-out problems.

### Cited Findings
- IANA registrar-ID registry (4,510 records) has no "ChangeIP" entry. It does list "1658 Rethem Hosting LLC, Terminated" (updated 2018-02-08). — direct measurement of [IANA registrar-ids.xml](https://www.iana.org/assignments/registrar-ids/registrar-ids.xml), 2026-12-04
- RDAP for changeip.com (created 2000-03-02, last changed 2025-12-27) and changeip.net (created 2002-01-09): registrar "PDR Ltd. d/b/a PublicDomainRegistry.com", IANA ID 303. Nameservers NS1 to NS6.CHANGEIP.COM. `delegationSigned: false`. The registrant org is "changeip.com". — direct measurement: [Verisign RDAP changeip.com](https://rdap.verisign.com/com/v1/domain/changeip.com); [PDR RDAP](https://rdapserver.net/domain/CHANGEIP.COM). Consistent with [whois.com snapshot](https://www.whois.com/whois/changeip.com).
- Rethem Hosting LLC (IANA #1658): ICANN terminated its RAA on 2 Jan 2018, effective 1 Feb 2018, for WHOIS-accuracy failures, no interactive WHOIS, missing renewal-fee disclosures, and unpaid fees. The notice is addressed to Rethem Hosting in Miami and does not mention ChangeIP. — [ICANN termination notice](https://www.icann.org/uploads/compliance_notice/attachment/993/serad-to-munson-2jan18.pdf) (pre-2025, historical). Its domains went to "PDR Ltd. d/b/a PublicDomainRegistry.com (IANA #303)". — [ICANN bulk transfers list](https://www.icann.org/en/contracted-parties/accredited-registrars/resources/bulk-transfers)
- A third-party snapshot reportedly showed changeip.net as "ChangeIP.com as a reseller of Rethem Hosting, LLC". — [hypestat changeip.net](https://hypestat.com/info/changeip.net) (seen only in a search summary; the page returned 403 on fetch; dated, unverified)
- ChangeIP domain offering: registrations "Starting at $15 USD", transfers in "as low as $12 USD", over 200 TLDs, "ALL DOMAINS COME WITH FREE DNS HOSTING". Transfers in require the domain to be registered at least 60 days and unlocked, with an authorization code. A "Domain lock prevents unauthorized transfer" feature is listed. No registrar of record is named. — [ChangeIP: Domains](https://www.changeip.com/domains/); [ChangeIP llms.txt](https://www.changeip.com/llms.txt)
- The knowledgebase "Domain Registrations" category has 12 articles: nameservers, ID Protection / Whois Privacy, renewal, redemption, a transfer-in refund policy, a .uk IPS tag article, registrar/WHOIS info updates, and others. None covers transfer-out, EPP codes or DNSSEC. — [ChangeIP KB: Domain Registrations](https://www.changeip.com/accounts/index.php?rp=/knowledgebase/4/Domain-Registrations). A search summary claimed a ChangeIP "transfer-away" article mentioning EPP codes, but the category listing does not show one. Treat this as unconfirmed.
- Registrar Lock procedure: see KB 56 above. The toggle is on the domain's configuration page, and the lock must be disabled to change nameservers. — [ChangeIP KB 56](https://www.changeip.com/accounts/index.php?rp=/knowledgebase/56/Changing-Name-Servers-for-Domains-Registered-at-ChangeIP.com.html)
- ChangeIP's own zone serves no DNSKEY, and its delegations are unsigned. — direct measurement (dig and RDAP, 2026-12-04)
- ChangeIP has discontinued its changeip.com DDNS subdomains. This is separate from domain registration. — [ChangeIP announcement 46](https://www.changeip.com/accounts/index.php/announcements/46/Discontinuation-of-Changeip.com-DDNS-Domains.html) (seen in search results only, not fetched)

### Inferences
- The `/accounts/clientarea.php`, `cart.php?a=add&domain=transfer` and `knowledgebase.php` URL patterns suggest the client area runs on WHMCS. In WHMCS the domain-management page normally has a "Get EPP Code" option next to the Registrar Lock toggle. Expect to find the EPP code there, or to open a ticket. If the code is not provided within 5 calendar days, the Transfer Policy (I.A.5.2) entitles you to it, and an ICANN complaint goes against the registrar of record (likely PDR, which is ICANN-accredited), not ChangeIP.
- Customer domains bought via ChangeIP are probably held at PDR, but this is unconfirmed. The user should check their own domain's RDAP via lookup.icann.org for the registrar of record, the status codes (look for clientTransferProhibited and clientUpdateProhibited), the expiry date, and `delegationSigned`.
- Since ChangeIP's DNSSEC support is undocumented, assume DNSSEC is off and confirm with RDAP before starting.

### Gaps
- No primary statement from ChangeIP on which registrar it resells for customer domains today.
- No ChangeIP documentation on transfer-out timing, whether it approves early, or EPP-code delivery.
- No public complaints or reports, for or against, about ChangeIP transfer-outs. Searches returned nothing ChangeIP-specific.
- No documentation of the DNS manager's TXT length handling, TTL controls, or API.

---

## Swiss angle (Swiss private individual)

### Takeaway
A foreign registrar or DNS service with at least CHF 100,000 worldwide turnover that sells to Swiss private individuals must register for Swiss VAT and charge 8.1% (the standard rate since 1 Jan 2024), so expect Swiss VAT, not EU VAT, on invoices from larger providers. The revised Swiss data protection act (FADP), in force since 1 Sep 2023, binds the provider, not the individual registrant; transfers to the US are allowed to companies certified under the Swiss–US Data Privacy Framework. In registration data (RDAP), personal fields are redacted where the law requires it, registrars may redact more, and they must offer consent-to-publish. ICANN dropped the requirement for registrars to run WHOIS in Jan 2025.

### Cited Findings
- Foreign companies supplying services in Switzerland become VAT-liable at "a worldwide turnover of at least CHF 100 000 p. a.", must register within 30 days, and must appoint a Swiss tax representative. — [ESTV: VAT liability of foreign companies](https://www.estv.admin.ch/en/vat-liability-foreign-companies). There is no reverse charge for B2C electronic services, and the threshold counts worldwide sales. — [Avalara VATlive: Swiss VAT on e-services](https://www.avalara.com/vatlive/en/country-guides/europe/switzerland/swiss-vat-electronic-services.html) (secondary)
- Standard VAT rate is 8.1% from 1 Jan 2024. — [ESTV: VAT rates Switzerland](https://www.estv.admin.ch/en/vat-rates-switzerland); [KMU portal notice](https://www.kmu.admin.ch/kmu/en/home/new/news/2023/increase-in-vat-as-of-january-1-2024.html)
- Revised FADP in force on 1 Sep 2023. Cross-border disclosure is allowed to countries on the Federal Council's adequacy list (Annex 1 of the Data Protection Ordinance). The US is listed on the basis of companies certified under the Swiss–US DPF. — [Goodwin, 2023](https://www.goodwinlaw.com/en/insights/blogs/2023/01/new-swiss-data-protection-law-will-become-effective-september-1st-2023--what-you-need-to-know) (pre-2025); [BJ: Recognition of states with adequate protection](https://www.bj.admin.ch/bj/en/home/staat/datenschutz/internationales/anerkennung-staaten.html); [Federal Council media release on Swiss–US DPF](https://admin.ch/gov/en/start/documentation/media-releases.msg-id-102054.html)
- ICANN Registration Data Policy:
  - Effective 21 Aug 2025, last updated 12 May 2026 (urgent-request timelines).
  - Redaction is required where applicable law requires it, and permitted for commercially reasonable purposes.
  - Registrars that redact must offer the registrant a way to consent to publication (§9.2.4).
  - Registrant Organization is published if the registrant agrees (§9.2.6).
  - Source: [ICANN: Registration Data Policy](https://www.icann.org/en/contracted-parties/consensus-policies/registration-data-policy)
- As of 28 January 2025, ICANN removed the requirement for gTLD registrars, and most gTLD registries, to run a WHOIS service. RDAP replaces it. — [DNSimple: Domain privacy after GDPR](https://support.dnsimple.com/articles/domain-privacy-after-gdpr/)

### Inferences
- A Swiss individual is not a data controller for their own registration data, so the FADP gives rights against the provider but imposes no duties for this move. Pick a provider whose default RDAP output redacts natural-person data. Avoid entering an organization name unless you want it published, since §9.2.6 allows it to be shown.
- Invoices from US or EU registrars above the threshold should carry 8.1% Swiss VAT. Smaller providers may charge no VAT at all.

### Gaps
- Not checked: whether specific candidate registrars charge Swiss VAT, or which Swiss-based registrars offer .com/.net with DNSSEC and 2FA.
- Swiss consultations on extending platform VAT rules to electronic services were mentioned in secondary sources. I did not confirm whether anything was enacted by Dec 2026.
