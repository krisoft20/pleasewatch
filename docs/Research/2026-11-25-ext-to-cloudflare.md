# ext.to behind Cloudflare: speed and captcha

## Findings

- FlareSolverr handles only the automatic Cloudflare JS challenge. Its README says none of its captcha solvers work, so an interactive Turnstile challenge is never solved and the request runs until `maxTimeout`.
- Byparr is an API-compatible FlareSolverr replacement (same `/v1` endpoint, swap the URL). It also handles only automatic challenges, not interactive captchas. Some seedbox guides recommend it over FlareSolverr now; not confirmed on the FlareSolverr repo.
- Trawl (germondai/trawl) claims to be a drop-in replacement with an optional 2Captcha fallback. Claims come from its own README, untested.
- Interactive challenges show up more often for datacenter IPs. A residential exit IP lowers the rate; a rotating proxy breaks the clearance cookie because it is tied to the IP.
- The `cf_clearance` cookie can be reused outside the browser only with the exact User-Agent FlareSolverr reports (FlareSolverr removed the custom UA option because Cloudflare detects it). The TLS fingerprint of the client may also be checked, so a plain reqwest/rustls client can be rejected where a browser-impersonating client is accepted. Single source for the TLS part.

- Checked on 2026-11-25 from a home connection in a normal browser: `ext.to/browse/?q=...` returns HTTP 403 with the Cloudflare "Performing security verification" page (Turnstile, `challenges.cloudflare.com/turnstile`). It stayed on "Verifying..." for 8+ s without passing on its own. The captcha comes up on every link clicked in a normal browser too. So the interactive challenge is ext.to's Cloudflare setting for everyone, not a side effect of our VPS IP, and a residential proxy or Byparr will not remove it.

## Rules for our use

- Treat ext.to as unreliable by design: it must never hold up the other sources, and every request to it counts.

- Do not wait 60 s on a captcha page. Fail fast and stop calling ext.to for a while after a failure.
- Keep the FlareSolverr session alive on ordinary HTTP errors (404); only drop it when Cloudflare blocks.
- Cache search results and resolved magnets so the same query does not go through the browser twice.
- Any fast path that reuses `solution.cookies` + `solution.userAgent` from a plain HTTP client must fall back to FlareSolverr on 403 or a challenge page. Test it against ext.to from the VPS before relying on it.
- Try Byparr by changing `FLARESOLVERR_URL` before writing any captcha-service code.

## Sources

- https://github.com/FlareSolverr/FlareSolverr/blob/master/CHANGELOG.md
- https://browserlessapi.com/flaresolverr-alternative/
- https://bytesized-hosting.com/guides/flaresolverr-on-a-seedbox-cloudflare-bypass-for-indexers
- https://github.com/germondai/trawl
- https://github.com/topics/byparr
- https://dev.to/bshahin/cloudflare-cfclearance-why-it-expires-and-how-to-stop-the-re-challenge-loop-do9
- https://scrapfly.io/blog/how-to-bypass-cloudflare-with-flaresolverr/
