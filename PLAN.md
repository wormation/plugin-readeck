# Readeck integration

Status: in progress · Milestone: first GitHub release · Scope: `plugin-readeck` only

Connect one or more Readeck installations using a saved Wormation credential.
Keep the original `openapi-spec.json` local: the supplied snapshot contains a
specific installation URL. Track a reproducible projection of its operations
and input constraints so CI can check coverage without publishing that URL.
This plan is local to the plugin; it does not allocate a platform plan number.

## Operation inventory

The supplied Readeck API 1.0.0 describes 43 method/path pairs on 31 paths.
Paths below are relative to the credential's API base URL, including `/api`.

| Resource | Method and path | Behavior |
|---|---|---|
| Instance | GET `/info`, GET `/profile` | Server information and current account |
| OAuth client | POST `/oauth/client` | Register a public client; no client secrets |
| Bookmark | GET, POST `/bookmarks` | Filter and page; save a link or supplied HTML |
| Bookmark | GET, PATCH, DELETE `/bookmarks/{id}` | Inspect, change selected properties or delete |
| Article | GET `/bookmarks/{id}/article`, GET `/bookmarks/{id}/article.{format}` | HTML, Markdown or EPUB file |
| Sharing | GET `/bookmarks/{id}/share/link`, POST `/bookmarks/{id}/share/email` | Explicit public link or email, optionally include notes |
| Label | GET `/bookmarks/labels`, GET, PATCH, DELETE `/bookmarks/labels?name={name}` | List, inspect, rename or remove by encoded query value |
| Highlight | GET `/bookmarks/annotations`, GET, POST `/bookmarks/{id}/annotations`, PATCH, DELETE `/bookmarks/{id}/annotations/{annotation_id}` | Global or per-bookmark list, create from XPath range, recolor or delete |
| Collection | GET, POST `/bookmarks/collections`, GET, PATCH, DELETE `/bookmarks/collections/{id}` | Page, create, inspect, edit filters or delete |
| Import | POST `/bookmarks/import/{source}` for `browser`, `csv`, `goodlinks`, `pinboard`, `linkwarden`, `pocket-file`, `readwise`, `text` | Upload one run-local file as `data`; host supports one part, so use service defaults for import flags |
| Sync | GET, POST `/bookmarks/sync` | Change list since a timestamp; bounded multipart text export for selected IDs. Authenticated fetch requires UTF-8, so exclude embedded binary resources |
| Cookbook | GET, POST `/cookbook/extract`, GET `/cookbook/urls` | Extract from URL or supplied HTML, JSON or HTML output; list test URLs |

### Protected operations awaiting host support

The [protected HTTP decision](../../specs/adr/adr-protected-plugin-http-transfers.md)
requires reviewed worker bindings. Wormation 0.69 has no Readeck profiles.
Do not expose these four operations as runnable options, allow arbitrary
requests or ask users to put secrets in workflow data. Any host work needs
separate approval.

| Route | Required worker behavior and acceptance check |
|---|---|
| POST `/oauth/device` | Bind public client and scopes; seal device code, return only the user verification instructions and expiry. Test expiry and denial. |
| POST `/oauth/token` | Consume a bound device code or authorization code and PKCE verifier. Capture the access token directly into an empty credential slot; handle pending/slow-down and denial. |
| POST `/oauth/revoke` | Supply the same bound token as bearer and JSON `token`, require confirmation and return a receipt. Reject mismatches before dispatch. |
| POST `/bookmarks/import/wallabag` | Bind the Wallabag URL, username, password, client ID and client secret to an approved Readeck target. Inject secrets at dispatch, return only import status. |

Before enabling any of these, verify missing bindings send no requests, grants
are enforced and synthetic secrets stay out of guest memory, logs, errors,
outputs and exports. Do not retry an uncertain write.

## Implementation and verification

1. Use Rust SDK 0.8.0, protocol 0.3.0 and a required, host-managed Bearer
   credential. Preserve path prefixes, test `/profile`, and never inherit the
   OpenAPI server or take a node URL override. Ship a bookmark icon.
2. Provide searchable Resource → Operation selectors, operation-specific inputs,
   per-item expressions, explicit confirmations and editable GET lookups
   following the [lookup decision](../../specs/adr/adr-plugin-declared-lookups.md).
   Separate batched API calls from non-batched file operations.
3. Validate active values, encode paths and queries, preserve false and zero,
   map response items with their source indices, and support raw HTTP metadata.
   Surface sanitized failures. Test pagination, missing inputs, stale settings,
   conditional lookups, transfer limits, unknown outcomes and malformed replies.
4. Compare the inventory with the original snapshot, validate descriptors,
   run offline request/response tests, build `plugin.wasm`, and pack a tenant
   bundle. Use the same pinned `wormation/plugin-release-action` in pull
   requests and the tag-triggered GitHub release workflow.
5. Before publication, verify both editor layouts, restricted grants and
   manual fallback, real API requests and file transfers against a disposable
   account. Review each new version separately; keep older versions for pinned
   flows. No live writes, repository creation on GitHub or publishing here.

## Verification record · 2026-12-26

- The local OpenAPI projection matches the supplied file. The build accounts
  for all 43 operations: 39 runnable and four awaiting protected profiles.
- `cargo fmt --check`, strict Clippy, `actionlint`, SDK form validation and
  the protocol 0.3.0 manifest comparison passed. The compiled component passed
  52 scripted HTTP scenarios. Native tests exercised all eight upload routes
  and both download formats against simulated host functions.
- Wormation 0.69.0 packed the unsigned 0.1.0 bundle, rejected a deliberately
  missing lookup requirement and rejected credential-free execution of both
  nodes. Running the v1.17.0 release action's build script locally on a clean
  source copy produced a byte-identical package without the original schema.
- Open: protected operations, live tenant and editor checks, actual network
  transfers and the GitHub-hosted verification and publication jobs.
