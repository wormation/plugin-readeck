# Readeck for Wormation

Save links, search a reading list, work with highlights and collections, or
download an article for offline reading. The package adds two nodes to
**Integrations**: **Readeck** for API operations and **Readeck Files** for
imports and downloads. Both use the same saved account.

## Connect

1. Install `readeck-0.1.0.wormation-plugin` as a tenant plugin. Use a server,
   editor and workers with protocol 0.3.0 enabled and support for declared
   lookups and form-data uploads. Local checks use Wormation 0.69.0.
2. Approve the Readeck credential and destination policy. For a private
   instance, the installation administrator must also allow its address for
   the tenant. Approve only the lookups and file transfer permissions needed.
3. Generate an API token in your Readeck profile with the appropriate
   permissions. In Wormation create a **Readeck API** credential. Enter the
   full HTTPS API base URL, e.g. `https://reader.example.org/reading/api`,
   and the token without the `Bearer` prefix. **Test** calls `GET /profile`
   under that base. Wormation adds authentication to each request.
4. Choose **Connection → Resource → Operation**. Start with **Instance →
   Get my profile and permissions** to see what the account can do. A page
   URL on a bookmark or cookbook operation is content for Readeck to fetch.
   The plugin sends API requests only to the saved connection.

## Common workflows

| Goal | Configuration | Output |
|---|---|---|
| Save each incoming link | **Bookmark → Save bookmark**, Page URL `{{ $json.url }}`, optionally set title, labels or HTML | The acceptance message and `id` from `Bookmark-Id` when available. Readeck processes the page asynchronously. |
| Find unread articles | **Bookmark → List or search bookmarks**, Reading status `unread`, select a label or collection. Choose **All filters** for language, site, dates, types and other filters. | One item per bookmark. Start with 25 per page, skip 0, maximum 1 page. |
| Archive a result | **Bookmark → Update bookmark**, Bookmark `{{ $json.id }}`, Archived **Yes** | Changed properties. **Leave unset** preserves an existing flag. |
| Recolor a highlight | **Highlight → Change highlight color**, select the bookmark first, then find the highlight by its text | Updated highlight. Creation needs start and end XPath selectors and character offsets. |
| Read article text | **Article → Read as Markdown** or **Read as HTML** | `markdown` or `html` on each item |
| Download a book | **Readeck Files → Export → Download EPUB** | A run-local `binary` reference, format and media type |
| Import a browser export | Feed a file item to **Readeck Files → Import → Browser bookmarks**, then confirm | Import acceptance, one request per input file |
| Sync selected bookmarks | **Sync → List changed bookmarks** with a timestamp, then **Fetch bookmark content** with `{{ $json.id }}` | One item per MIME part with `id`, `type`, `filename` and `content` |

Pickers are optional. Search bookmarks by title, pick collections and labels
by name, or supply IDs, names and expressions directly. Readeck uses offsets,
so bookmark and collection lookups request up to 100 results per search.
Use list operations with explicit pagination for larger collections. For list
inputs use comma-separated text or a JSON array, e.g. `["Read, later","Work"]`.
Replacing labels with `[]` clears them. Add or remove individual labels to keep
the others. Type `null` in Published to clear a publication date.

The node splits a JSON array once, preserves nested objects and wraps scalar
elements in `value`. An empty list produces no items. An empty successful
response produces `{}`. **Raw data (full response)** keeps the status, safe
headers and body together; multiple pages use first-page metadata. Raw sync
returns the multipart text. Public client registration returns only public
client fields. Cookie and authorization headers are excluded.

## Coverage and limits

See [the operation inventory](PLAN.md) for all 43 OpenAPI operations.
**39 are runnable.** OAuth device authorization, token exchange, revocation
and Wallabag import require protected worker bindings unavailable in the
current host. Use a pre-created Readeck token. Never put secrets into a flow.

- API calls allow up to 2 MiB per body, 10 pages per input, 8 MiB of combined
  page data and 1,024 requests per execution. Split larger lists into runs.
  Sync requires selected IDs and supports JSON, HTML and Markdown parts.
  Authenticated HTTP requires UTF-8, excluding binary sync resources.
- Files accepts at most 16 inputs per execution. The worker streams up to
  64 MiB of downloads in total. Imports use one `data` part of up to
  5,000,000 bytes and Readeck's default import flags. Supported sources:
  browser HTML, CSV, GoodLinks, Pinboard, Linkwarden, Pocket HTML, Readwise
  and plain text. Supply `binary.id` from a file in the same run.
- Public links, email, deletion, scheduled deletion, imports and client
  registration require confirmation. Automatic retries are disabled. After a
  transport failure, check the instance for changes before repeating a write.

## Build and verification

Use Rust with `wasm32-unknown-unknown`, `wasm-tools`, Python 3.11+ and
`wormation-server` on `PATH` or an absolute `WORMATION_SERVER` path.

```sh
sh build.sh
python3 check.py
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

`check.py` runs the request fixtures and mocked transfers, checks operation
coverage and grants, packs a temporary bundle and verifies both artifacts
reject a missing connection. For additional WASM execution tests use
`uv run /path/to/wormation-plugin-development/scripts/plugin_lab.py test cases.py`.
The original `openapi-spec.json` stays local because it contains an installation
URL. If present, `check.py` compares it with `api.json`. To review an upgrade,
run `python3 project_api.py`, inspect the diff, update the catalog, plan and
fixtures, then rebuild. Neither CI nor the guest needs the original file.

Before release, exercise a disposable account in both editor layouts. Check
connection-first tab order, operation changes, saved drafts, denied and
granted lookups, highlight parent changes, and real file content. Verify a
save → get → update → delete cycle on a test bookmark and inspect the output
of each node. Offline tests cannot establish tenant permissions or API behavior.

GitHub CI and the release workflow pin `wormation/plugin-release-action`
v1.17.0. A tag matching the manifest, initially `v0.1.0`, triggers the
reusable workflow to build, independently verify and publish the unsigned
tenant bundle. Use the `wormation-plugin` repository topic for public
discovery. Bump Cargo and manifest versions together and keep previous
versions available for pinned workflows.
