"""Synthetic requests and replies for the Wormation plugin lab. No network."""
import json

ORIGIN = "https://reader.example.org"
BASE = ORIGIN + "/proxy/api"
CONNECTION = {"origin": ORIGIN, "connection": {"origin": ORIGIN, "url": BASE + "/"}}
URL = "https://example.org/a?x=1&y=2"
BOOK = {"bookmarkId": "b1"}
NOTE = {**BOOK, "annotationId": "a1"}
COLL = {"collectionId": "c1"}
LABEL = {"labelName": "R&D + café"}
LABEL_PATH = "/bookmarks/labels?name=R%26D%20%2B%20caf%C3%A9"
cases = []


def case(name, resource, op, config, http, expect, **extra):
    cases.append(dict(name=name, kind="readeck.api", credential=CONNECTION,
                      config=dict(resource=resource, operation=op, **config),
                      http=http, expect=expect) | extra)


def route(resource, op, request, config=None, *, body=None, response=None,
          output=None, accept="application/json", status=200, headers=None, text=None):
    method, path = request.split()
    step = dict(method=method, url=BASE + path, status=status, expect_headers={"accept": accept})
    if body is not None:
        step.update(expect_json=body)
        step["expect_headers"]["content-type"] = "application/json"
    if headers:
        step["headers"] = headers
    if text is not None:
        step["body"] = text
    elif status != 204:
        step["json"] = response if response is not None else {"ok": True}
    if output is None:
        output = [step.get("json", {})]
    case(op, resource, op, config or {}, [step], dict(items=output, requests=1))


route("bookmark", "list", "GET /bookmarks?is_marked=false&limit=25&offset=0&search=x%26y&sort=-created&sort=title",
      dict(filter_is_marked="false", search="x&y", sort="-created,title", bookmarkId="stale", site="hidden"),
      response=[{"id": 1}, {"id": 2}], output=[{"id": 1}, {"id": 2}])
route("bookmark", "save", "POST /bookmarks", dict(url=URL, labels="x,y", html="<p>Hi"),
      body=dict(url=URL, labels=["x", "y"], html="<p>Hi"), status=202,
      headers={"Bookmark-Id": "b1"}, output=[{"ok": True, "id": "b1"}])
route("bookmark", "get", "GET /bookmarks/b1", BOOK)
route("bookmark", "update", "PATCH /bookmarks/b1",
      dict(**BOOK, is_archived="false", labels="[]", read_progress=0, published="null"),
      body=dict(is_archived=False, labels=[], read_progress=0, published=None))
route("bookmark", "delete", "DELETE /bookmarks/b1", dict(**BOOK, confirm_delete="delete"), status=204)
route("article", "article", "GET /bookmarks/b1/article", BOOK, text="<p>Test",
      accept="text/html", output=[{"html": "<p>Test"}])
route("article", "markdown", "GET /bookmarks/b1/article.md", BOOK, text="# Test",
      accept="text/markdown", output=[{"markdown": "# Test"}])
route("sharing", "link", "GET /bookmarks/b1/share/link?with_notes=true",
      dict(**BOOK, with_notes="true", confirm_link="link"))
route("sharing", "email", "POST /bookmarks/b1/share/email",
      dict(**BOOK, confirm_email="email", email="alice@example.org"),
      body=dict(email="alice@example.org", format="html"))
route("label", "labels", "GET /bookmarks/labels", response=[], output=[])
route("label", "label", "GET " + LABEL_PATH, LABEL)
route("label", "rename", "PATCH " + LABEL_PATH, dict(**LABEL, newName="Go"), body={"name": "Go"})
route("label", "remove", "DELETE " + LABEL_PATH, dict(**LABEL, confirm_remove="remove"), status=204)
route("highlight", "highlights", "GET /bookmarks/annotations?limit=25&offset=0")
route("highlight", "byBookmark", "GET /bookmarks/b1/annotations", BOOK)
span = dict(start_selector="/p", start_offset=0, end_selector="/p", end_offset=8, color="blue")
route("highlight", "highlight", "POST /bookmarks/b1/annotations", BOOK | span, body=span, status=201)
route("highlight", "recolor", "PATCH /bookmarks/b1/annotations/a1",
      dict(**NOTE, color="yellow"), body={"color": "yellow"})
route("highlight", "erase", "DELETE /bookmarks/b1/annotations/a1",
      dict(**NOTE, confirm_erase="erase"), status=204)
route("collection", "collections", "GET /bookmarks/collections?limit=25&offset=0")
route("collection", "createCollection", "POST /bookmarks/collections",
      dict(collectionName="Later", collection_read_status="unread,reading", is_pinned=True, is_deleted="true"),
      body=dict(name="Later", read_status=["unread", "reading"], is_pinned=True), status=201)
route("collection", "collection", "GET /bookmarks/collections/c1", COLL)
route("collection", "updateCollection", "PATCH /bookmarks/collections/c1",
      dict(**COLL, collectionName="Work"), body={"name": "Work"})
route("collection", "deleteCollection", "DELETE /bookmarks/collections/c1",
      dict(**COLL, confirm_deleteCollection="deleteCollection"), status=204)
route("instance", "info", "GET /info")
route("instance", "profile", "GET /profile")
client = dict(client_name="Example", software_id="sample", software_version="1",
              client_uri="https://example.org")
route("oauth", "register", "POST /oauth/client", dict(**client, confirm_register="register",
      redirect_uris="https://example.org/cb"), body=dict(**client, redirect_uris=["https://example.org/cb"]),
      response={"client_id": "id1"}, status=201)
route("cookbook", "testUrls", "GET /cookbook/urls")
route("cookbook", "extract", "GET /cookbook/extract?url=https%3A%2F%2Fexample.org%2Fa%3Fx%3D1%26y%3D2",
      dict(url=URL))
route("cookbook", "extractHtml", "POST /cookbook/extract", dict(url=URL, sourceHtml="page", accept="html"),
      body=dict(url=URL, html="page"), text="article", accept="text/html", output=[{"html": "article"}])
route("sync", "changes", "GET /bookmarks/sync?since=2026-01-01T00%3A00%3A00Z", dict(since="2026-01-01T00:00:00Z"))
route("sync", "sync", "POST /bookmarks/sync", dict(syncIds="b1", with_markdown=True),
      body=dict(id=["b1"], with_json=True, with_markdown=True), accept="multipart/mixed",
      headers={"Content-Type": 'multipart/mixed; boundary="ab"'},
      text='--ab\r\nBookmark-Id: b1\r\nType: json\r\n\r\n{"id":"b1"}\r\n'
           '--ab\r\nBookmark-Id: b1\r\nType: markdown\r\nFilename: a.md\r\n\r\n# A\r\n--ab--\r\n',
      output=[dict(id="b1", type="json", filename=None, content={"id": "b1"}),
              dict(id="b1", type="markdown", filename="a.md", content="# A")])

case("two pages", "bookmark", "list", dict(limit=2, pages=4),
     [dict(url=BASE + "/bookmarks?limit=2&offset=0", json=[1, 2]),
      dict(url=BASE + "/bookmarks?limit=2&offset=2", json=[3])],
     dict(items=[{"value": i} for i in [1, 2, 3]], origins=[0, 0, 0]))
case("advanced filters", "bookmark", "list", dict(filters="all", site="example.org", type="photo,video"),
     [dict(url=BASE + "/bookmarks?limit=25&offset=0&site=example.org&type=photo&type=video", json=[])],
     dict(items=[]))
case("confirmed scheduling", "bookmark", "update", dict(**BOOK, is_deleted="true", schedule_update="update"),
     [dict(method="PATCH", url=BASE + "/bookmarks/b1", expect_json=dict(is_deleted=True), json={"id":"b1"})],
     dict(items=[{"id":"b1"}]))
case("raw response", "bookmark", "list", dict(useRawData=True), [dict(json=[1, 2])],
     dict(items=[dict(status=200, headers={"content-type": "application/json"}, body=[1, 2])]))
items = [{"id": f"b{i}"} for i in range(17)]
case("second batch", "bookmark", "get", dict(bookmarkId="{{ $json.id }}"),
     [dict(url=BASE + "/bookmarks/" + item["id"], json=item) for item in items],
     dict(items=items, origins=list(range(17))), items=items)
for keep in (False, True):
    failure = dict(contains="403", excludes="private")
    case(f"second denied, continue={keep}", "bookmark", "get", BOOK,
         [dict(json={"id": 1}), dict(status=403, body="private")],
         dict(items=[{"id": 1}], item_errors=[dict(index=1, **failure)]) if keep
         else dict(error=dict(type="execution", **failure)), items=[{}, {}], continue_on_item_errors=keep)
case("unknown write", "bookmark", "save", dict(url=URL), [dict(error="lost", expect_json=dict(url=URL))],
     dict(requests=1, error=dict(type="execution", contains="unknown")))
case("missing connection", "bookmark", "get", BOOK, [], dict(requests=0, error=dict(type="config")),
     credential=None)
case("empty input", "bookmark", "list", {}, [], dict(requests=0, items=[]), items=[])
case("malformed response", "instance", "profile", {}, [dict(body="not JSON")],
     dict(requests=1, error=dict(type="execution", contains="Invalid Readeck JSON")))
case("truncated sync", "sync", "sync", dict(syncIds="b1"),
     [dict(body="--a\r\nType: html\r\n\r\ntruncated", headers={"content-type":"multipart/mixed; boundary=a"},
           expect_json=dict(id=["b1"], with_json=True))],
     dict(requests=1, error=dict(type="execution", contains="Incomplete sync")))
for name, op, fields, kind in [
    ("blank id", "get", {}, "execution"),
    ("path traversal", "get", dict(bookmarkId="../profile"), "execution"),
    ("bad filter", "list", dict(filters="all", type="other"), "execution"),
    ("bad page count", "list", dict(pages=11), "config"),
    ("bad raw switch", "list", dict(useRawData="false"), "config"),
    ("bad progress", "update", dict(**BOOK, read_progress=101), "execution"),
    ("stale confirmation", "delete", dict(**BOOK, confirm_delete="erase"), "config"),
    ("unconfirmed scheduling", "update", dict(**BOOK, is_deleted="true"), "config"),
    ("wrong resource", "profile", {}, "config"),
]:
    case(name, "bookmark", op, fields, [], dict(requests=0, error=dict(type=kind)))

if __name__ == "__main__":
    print(json.dumps(cases))
